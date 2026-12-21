//! 页表 + 物理页池 + 按需求分配（对应 UE5 的 Array + CacheManager 职责）。
//!
//! 核心流程（每帧）：
//!
//! 1. [`VsmCache::begin_frame`] 开始新帧，上一帧的钉住标记自动过期。
//! 2. 上层根据可见表面算出本帧需要的虚拟页集合，调用
//!    [`VsmCache::process_demand`]。返回三类结果：
//!    - `to_render`：未映射（新分配物理页）或已脏的页，需要渲染阴影内容；
//!    - `reusable`：已缓存且干净的页，直接复用，不花渲染成本；
//!    - `failed`：物理池满且全部被本帧钉住、无页可淘汰的页。
//!    本帧需求过的页全部被钉住，保证同帧后续分配不会把它们淘汰掉。
//! 3. 渲染完 `to_render` 后调用 [`VsmCache::mark_rendered`] 清脏。
//! 4. 动态物体移动时，用 [`VsmCache::mark_region_dirty`] /
//!    [`VsmCache::mark_texel_region_dirty`] 失效其投影覆盖的页；
//!    这些页下次被需求时进入 `to_render`（物理页不变，只重绘内容）。
//!
//! 淘汰策略：物理池耗尽时淘汰「最久未用（LRU）且未被本帧钉住」的页。
//! LRU 以单调递增的访问序号计量（需求命中、分配、渲染完成都会刷新），
//! 因此淘汰顺序完全确定、可测试。
//!
//! 实现取舍：淘汰候选靠线性扫描物理槽位（池默认 1024 页，每帧需求至多
//! 数百页，扫描成本可忽略），换来简单与确定性。GPU 化时这一步对应
//! UE5 的页管理 compute shader，见 README 的集成说明。

use std::collections::HashSet;

use crate::address::{
    AtlasLayout, PageEntry, PageRect, PhysicalPageId, PhysicalTexelCoord, TexelRect,
    VirtualPageCoord, VirtualTexelCoord,
};
use crate::{VsmError, DEFAULT_MIP_LEVELS, DEFAULT_PHYSICAL_PAGES, MAX_MIP_LEVELS, PAGE_SIZE_TEXELS};

/// [`VsmCache`] 配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VsmConfig {
    /// 物理页总数。默认 1024（图集 4096×4096 texel）。
    pub physical_page_count: usize,
    /// mip 级数，1..=8。默认 8（128 页/轴减半到 1 页/轴）。
    pub mip_levels: u8,
    /// 图集中每行物理页数；`None` 自动取近似正方形。
    pub atlas_pages_per_row: Option<u32>,
}

impl Default for VsmConfig {
    fn default() -> Self {
        Self {
            physical_page_count: DEFAULT_PHYSICAL_PAGES,
            mip_levels: DEFAULT_MIP_LEVELS,
            atlas_pages_per_row: None,
        }
    }
}

/// 累计统计（自创建以来；`clear` 不清零统计）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VsmStats {
    /// 需求命中干净缓存页的次数（复用）。
    pub demand_hits: u64,
    /// 需求命中已脏页的次数（需重绘，物理页不变）。
    pub demand_dirty: u64,
    /// 需求未映射页、新分配物理页的次数。
    pub demand_new_allocations: u64,
    /// 因物理池耗尽而淘汰旧页的次数。
    pub evictions: u64,
    /// 需求因物理池全钉住而失败的次数。
    pub demand_failures: u64,
}

/// 一页需要（重新）渲染的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemandReason {
    /// 此前未映射，本次新分配了物理页。
    NewlyAllocated,
    /// 已映射但被标记为脏（动态物体移动等），物理页不变、只需重绘内容。
    Dirty,
}

/// 需要渲染的一页及其物理页落点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemandItem {
    pub coord: VirtualPageCoord,
    pub physical_page: PhysicalPageId,
    pub reason: DemandReason,
    /// 本次分配淘汰掉的旧页（物理池耗尽时），供上层做失效通知/调试可视化。
    pub evicted: Option<VirtualPageCoord>,
}

/// 可直接复用缓存的一页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReusableItem {
    pub coord: VirtualPageCoord,
    pub physical_page: PhysicalPageId,
}

/// [`VsmCache::process_demand`] 的分类结果。输入中的重复页只出现一次，
/// 三个列表内部均保持输入顺序。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemandResult {
    pub to_render: Vec<DemandItem>,
    pub reusable: Vec<ReusableItem>,
    pub failed: Vec<VirtualPageCoord>,
}

/// [`VsmCache::ensure_page`] 单页结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureOutcome {
    Reusable {
        physical_page: PhysicalPageId,
    },
    NeedsRender {
        physical_page: PhysicalPageId,
        reason: DemandReason,
        evicted: Option<VirtualPageCoord>,
    },
}

/// 一个物理槽位的状态。
#[derive(Debug, Clone, Copy)]
struct PhysicalSlot {
    owner: Option<VirtualPageCoord>,
    /// 最近一次被需求/渲染的访问序号，越小越久未用。
    last_used_seq: u64,
    /// 钉住的帧纪元；与当前纪元相等表示本帧钉住、不可淘汰。
    pinned_epoch: Option<u64>,
}

/// 页表 + 物理页池。一个实例对应一张虚拟阴影图
/// （方向光 clipmap 的每一级、或每盏局部光，各持一个实例）。
pub struct VsmCache {
    config: VsmConfig,
    atlas: AtlasLayout,
    /// 页表：`table[mip][y * pages + x]`。
    table: Vec<Vec<PageEntry>>,
    slots: Vec<PhysicalSlot>,
    /// 空闲物理页栈。初始化为逆序，使首次分配依次拿到 0, 1, 2, …。
    free_list: Vec<PhysicalPageId>,
    /// 单调递增访问序号（LRU 时钟）。
    access_seq: u64,
    current_frame: u64,
    frame_started: bool,
    /// 帧纪元：每次 begin/end frame 递增，旧钉住标记随之过期，
    /// 无需逐槽位清理。
    pin_epoch: u64,
    dirty_count: usize,
    stats: VsmStats,
}

impl Default for VsmCache {
    fn default() -> Self {
        Self::new(VsmConfig::default()).expect("default VSM config is valid")
    }
}

impl VsmCache {
    pub fn new(config: VsmConfig) -> Result<Self, VsmError> {
        if config.physical_page_count == 0 {
            return Err(VsmError::InvalidConfig("physical_page_count must be > 0"));
        }
        // 页表项编码只留 30 位给物理页索引。
        if config.physical_page_count > (1usize << 30) {
            return Err(VsmError::InvalidConfig(
                "physical_page_count exceeds 30-bit page-table encoding",
            ));
        }
        if config.mip_levels == 0 || config.mip_levels > MAX_MIP_LEVELS {
            return Err(VsmError::InvalidConfig("mip_levels must be in 1..=8"));
        }
        if config.atlas_pages_per_row == Some(0) {
            return Err(VsmError::InvalidConfig("atlas_pages_per_row must be > 0"));
        }

        let table = (0..config.mip_levels)
            .map(|mip| {
                let pages = VirtualPageCoord::pages_per_axis(mip).unwrap_or(0) as usize;
                vec![PageEntry::INVALID; pages * pages]
            })
            .collect();
        let slots = vec![
            PhysicalSlot {
                owner: None,
                last_used_seq: 0,
                pinned_epoch: None,
            };
            config.physical_page_count
        ];
        let free_list = (0..config.physical_page_count as u32)
            .rev()
            .map(PhysicalPageId)
            .collect();

        Ok(Self {
            atlas: AtlasLayout::new(
                config.physical_page_count as u32,
                config.atlas_pages_per_row,
            ),
            config,
            table,
            slots,
            free_list,
            access_seq: 0,
            current_frame: 0,
            frame_started: false,
            pin_epoch: 0,
            dirty_count: 0,
            stats: VsmStats::default(),
        })
    }

    pub fn config(&self) -> VsmConfig {
        self.config
    }

    pub fn atlas_layout(&self) -> AtlasLayout {
        self.atlas
    }

    pub fn stats(&self) -> VsmStats {
        self.stats
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn free_page_count(&self) -> usize {
        self.free_list.len()
    }

    pub fn allocated_page_count(&self) -> usize {
        self.config.physical_page_count - self.free_list.len()
    }

    pub fn dirty_page_count(&self) -> usize {
        self.dirty_count
    }

    // ---- 帧管理 -------------------------------------------------------

    /// 开始新帧：上一帧的钉住标记全部过期。帧号必须严格递增
    /// （第一帧可为任意值，包括 0）。
    pub fn begin_frame(&mut self, frame_id: u64) -> Result<(), VsmError> {
        if self.frame_started && frame_id <= self.current_frame {
            return Err(VsmError::NonMonotonicFrame {
                current: self.current_frame,
                requested: frame_id,
            });
        }
        self.current_frame = frame_id;
        self.frame_started = true;
        self.pin_epoch += 1;
        Ok(())
    }

    /// 结束本帧：立即释放全部钉住标记（不等下一帧）。
    pub fn end_frame(&mut self) {
        self.pin_epoch += 1;
    }

    /// 手动钉住一个已映射页（本帧不可淘汰）。未映射返回 `Ok(false)`。
    /// 需求处理会自动钉住，一般无需手动调用。
    pub fn pin_page(&mut self, coord: VirtualPageCoord) -> Result<bool, VsmError> {
        self.validate(coord)?;
        match self.lookup(coord).and_then(|e| e.physical_page) {
            Some(page) => {
                self.slots[page.0 as usize].pinned_epoch = Some(self.pin_epoch);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// 解除某页本帧的钉住（允许它在本帧被淘汰）。
    pub fn unpin_page(&mut self, coord: VirtualPageCoord) -> Result<bool, VsmError> {
        self.validate(coord)?;
        match self.lookup(coord).and_then(|e| e.physical_page) {
            Some(page) => {
                let slot = &mut self.slots[page.0 as usize];
                let was_pinned = slot.pinned_epoch == Some(self.pin_epoch);
                if was_pinned {
                    slot.pinned_epoch = None;
                }
                Ok(was_pinned)
            }
            None => Ok(false),
        }
    }

    pub fn is_pinned(&self, coord: VirtualPageCoord) -> bool {
        match self.lookup(coord).and_then(|e| e.physical_page) {
            Some(page) => self.slots[page.0 as usize].pinned_epoch == Some(self.pin_epoch),
            None => false,
        }
    }

    // ---- 查询 ---------------------------------------------------------

    /// 查页表。坐标非法或未映射都返回 `None`；
    /// 需要区分非法坐标时先用 [`VirtualPageCoord::is_valid`] 检查。
    pub fn lookup(&self, coord: VirtualPageCoord) -> Option<PageEntry> {
        if !coord.is_valid(self.config.mip_levels) {
            return None;
        }
        let entry = self.table[coord.mip as usize][coord.index_in_mip()];
        entry.valid.then_some(entry)
    }

    pub fn is_mapped(&self, coord: VirtualPageCoord) -> bool {
        self.lookup(coord).is_some()
    }

    pub fn is_dirty(&self, coord: VirtualPageCoord) -> bool {
        self.lookup(coord).map(|e| e.dirty).unwrap_or(false)
    }

    /// 某物理页当前被哪个虚拟页占用。
    pub fn physical_page_owner(&self, page: PhysicalPageId) -> Option<VirtualPageCoord> {
        self.slots.get(page.0 as usize).and_then(|s| s.owner)
    }

    /// 某一级 mip 的全部页表项（行优先），供整表上传 GPU。
    pub fn page_table_entries(&self, mip: u8) -> Result<&[PageEntry], VsmError> {
        self.table
            .get(mip as usize)
            .map(|v| v.as_slice())
            .ok_or(VsmError::InvalidConfig("mip out of range for this cache"))
    }

    /// 某一级 mip 的页表编码为 `u32` 数组（见 [`PageEntry::encode_u32`]），
    /// 可直接写入 `R32Uint` 页表纹理。长度为该级页数平方（mip0 为 16384）。
    pub fn encode_page_table(&self, mip: u8) -> Result<Vec<u32>, VsmError> {
        Ok(self
            .page_table_entries(mip)?
            .iter()
            .map(|e| e.encode_u32())
            .collect())
    }

    /// 全部已映射页（按 mip、行优先），供调试可视化与失效通知。
    pub fn mapped_pages(&self) -> Vec<(VirtualPageCoord, PageEntry)> {
        let mut out = Vec::with_capacity(self.allocated_page_count());
        for (mip, entries) in self.table.iter().enumerate() {
            let pages = VirtualPageCoord::pages_per_axis(mip as u8).unwrap_or(0);
            for (i, entry) in entries.iter().enumerate() {
                if entry.valid {
                    let coord = VirtualPageCoord::new(
                        mip as u8,
                        (i as u32) % pages,
                        (i as u32) / pages,
                    );
                    out.push((coord, *entry));
                }
            }
        }
        out
    }

    // ---- 地址换算 -----------------------------------------------------

    /// 虚拟 texel → 物理 texel（查页表 + 图集布局）。
    /// 未映射返回 `Ok(None)`，坐标非法返回 `Err`。
    pub fn translate_virtual_texel(
        &self,
        mip: u8,
        texel_x: u32,
        texel_y: u32,
    ) -> Result<Option<PhysicalTexelCoord>, VsmError> {
        let vtexel = VirtualTexelCoord::new(mip, texel_x, texel_y);
        if !vtexel.is_valid(self.config.mip_levels) {
            return Err(VsmError::InvalidTexelCoord { coord: vtexel });
        }
        let page_coord = vtexel.page().expect("valid texel has a page");
        let Some(entry) = self.lookup(page_coord) else {
            return Ok(None);
        };
        let physical_page = entry.physical_page.expect("valid entry has a page");
        let (origin_x, origin_y) = self
            .atlas
            .page_origin_texel(physical_page)
            .expect("allocated page is inside the atlas");
        let (x_in_page, y_in_page) = vtexel.offset_in_page();
        Ok(Some(PhysicalTexelCoord {
            physical_page,
            x_in_page,
            y_in_page,
            atlas_x: origin_x + x_in_page,
            atlas_y: origin_y + y_in_page,
        }))
    }

    /// 物理图集 texel → 虚拟 texel（逆换算）。图集坐标落在空闲页、
    /// 空槽位或图集外时返回 `None`。虚拟 texel 的 mip 取占用页的 mip。
    pub fn physical_atlas_texel_to_virtual(
        &self,
        atlas_x: u32,
        atlas_y: u32,
    ) -> Option<VirtualTexelCoord> {
        let (page, x_in_page, y_in_page) = self.atlas.atlas_texel_to_page(atlas_x, atlas_y)?;
        let owner = self.physical_page_owner(page)?;
        let (origin_x, origin_y) = owner.texel_origin();
        Some(VirtualTexelCoord::new(
            owner.mip,
            origin_x + x_in_page,
            origin_y + y_in_page,
        ))
    }

    // ---- 需求处理 -----------------------------------------------------

    /// 确保单页可用：已缓存干净则复用，已脏或未映射则给出待渲染落点。
    /// 物理池满且全钉住时返回 `Err(PoolExhaustedAllPinned)`。
    /// 无论哪种结果，该页都会被本帧钉住并刷新 LRU。
    pub fn ensure_page(&mut self, coord: VirtualPageCoord) -> Result<EnsureOutcome, VsmError> {
        self.validate(coord)?;
        self.ensure_page_inner(coord)
            .ok_or(VsmError::PoolExhaustedAllPinned { coord })
    }

    /// 批量处理本帧需求（见模块文档）。任一坐标非法时整体返回 `Err`
    /// 且不做任何修改（先全量校验，再逐页处理）。
    pub fn process_demand(
        &mut self,
        needed: &[VirtualPageCoord],
    ) -> Result<DemandResult, VsmError> {
        for &coord in needed {
            self.validate(coord)?;
        }
        let mut result = DemandResult::default();
        let mut seen = HashSet::with_capacity(needed.len());
        for &coord in needed {
            if !seen.insert(coord) {
                continue;
            }
            match self.ensure_page_inner(coord) {
                Some(EnsureOutcome::Reusable { physical_page }) => {
                    result.reusable.push(ReusableItem {
                        coord,
                        physical_page,
                    });
                }
                Some(EnsureOutcome::NeedsRender {
                    physical_page,
                    reason,
                    evicted,
                }) => {
                    result.to_render.push(DemandItem {
                        coord,
                        physical_page,
                        reason,
                        evicted,
                    });
                }
                None => result.failed.push(coord),
            }
        }
        Ok(result)
    }

    /// 渲染完成：清除这些页的脏标记，并刷新 LRU。
    /// 返回实际清掉脏标记的页数；未映射或本来干净的页不计。
    /// 任一坐标非法时整体返回 `Err` 且不做修改。
    pub fn mark_rendered(&mut self, coords: &[VirtualPageCoord]) -> Result<usize, VsmError> {
        for &coord in coords {
            self.validate(coord)?;
        }
        let mut cleared = 0;
        for &coord in coords {
            let entry = &mut self.table[coord.mip as usize][coord.index_in_mip()];
            if entry.valid && entry.dirty {
                entry.dirty = false;
                cleared += 1;
                if let Some(page) = entry.physical_page {
                    self.touch(page);
                }
            }
        }
        self.dirty_count -= cleared;
        Ok(cleared)
    }

    // ---- 脏标记 / 失效 --------------------------------------------------

    /// 把单个已映射页标脏。返回是否新标脏（未映射或已脏返回 `false`）。
    /// 未映射页本来就需要渲染，无需标脏。
    pub fn mark_dirty(&mut self, coord: VirtualPageCoord) -> Result<bool, VsmError> {
        self.validate(coord)?;
        let entry = &mut self.table[coord.mip as usize][coord.index_in_mip()];
        if entry.valid && !entry.dirty {
            entry.dirty = true;
            self.dirty_count += 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// 把页矩形区域内已映射的页标脏（动态物体移动时失效其投影覆盖页）。
    /// 区域自动裁剪到地址空间；返回新标脏的页数。
    pub fn mark_region_dirty(&mut self, rect: PageRect) -> Result<usize, VsmError> {
        if rect.mip >= self.config.mip_levels {
            return Err(VsmError::InvalidPageCoord {
                coord: VirtualPageCoord::new(rect.mip, rect.x, rect.y),
            });
        }
        let mut newly = 0;
        for coord in rect.pages_clipped() {
            if self.mark_dirty(coord)? {
                newly += 1;
            }
        }
        Ok(newly)
    }

    /// 把 texel 矩形覆盖到的页标脏（包围盒向外取整到页边界）。
    /// 返回新标脏的页数；矩形为空或完全在空间外时返回 0。
    pub fn mark_texel_region_dirty(&mut self, rect: TexelRect) -> Result<usize, VsmError> {
        if rect.mip >= self.config.mip_levels {
            return Err(VsmError::InvalidTexelCoord {
                coord: VirtualTexelCoord::new(rect.mip, rect.x, rect.y),
            });
        }
        match rect.covering_page_rect() {
            Some(page_rect) => self.mark_region_dirty(page_rect),
            None => Ok(0),
        }
    }

    /// 失效并回收单页：解除映射、物理页回到空闲池。未映射返回 `Ok(false)`。
    pub fn invalidate(&mut self, coord: VirtualPageCoord) -> Result<bool, VsmError> {
        self.validate(coord)?;
        let entry = self.table[coord.mip as usize][coord.index_in_mip()];
        let Some(page) = entry.physical_page.filter(|_| entry.valid) else {
            return Ok(false);
        };
        self.release_slot(page);
        self.table[coord.mip as usize][coord.index_in_mip()] = PageEntry::INVALID;
        if entry.dirty {
            self.dirty_count -= 1;
        }
        Ok(true)
    }

    /// 失效页矩形区域内全部已映射页并回收物理页。返回回收的页数。
    pub fn invalidate_region(&mut self, rect: PageRect) -> Result<usize, VsmError> {
        if rect.mip >= self.config.mip_levels {
            return Err(VsmError::InvalidPageCoord {
                coord: VirtualPageCoord::new(rect.mip, rect.x, rect.y),
            });
        }
        let mut released = 0;
        for coord in rect.pages_clipped() {
            if self.invalidate(coord)? {
                released += 1;
            }
        }
        Ok(released)
    }

    /// 全部失效：所有物理页回到空闲池（光源跳变、场景切换时用）。
    /// 统计不清零。
    pub fn clear(&mut self) {
        for entries in &mut self.table {
            for entry in entries.iter_mut() {
                *entry = PageEntry::INVALID;
            }
        }
        for slot in &mut self.slots {
            slot.owner = None;
            slot.pinned_epoch = None;
            slot.last_used_seq = 0;
        }
        self.free_list = (0..self.config.physical_page_count as u32)
            .rev()
            .map(PhysicalPageId)
            .collect();
        self.dirty_count = 0;
    }

    // ---- 内部 ---------------------------------------------------------

    fn validate(&self, coord: VirtualPageCoord) -> Result<(), VsmError> {
        if coord.is_valid(self.config.mip_levels) {
            Ok(())
        } else {
            Err(VsmError::InvalidPageCoord { coord })
        }
    }

    fn touch(&mut self, page: PhysicalPageId) {
        self.access_seq += 1;
        self.slots[page.0 as usize].last_used_seq = self.access_seq;
    }

    fn touch_and_pin(&mut self, page: PhysicalPageId) {
        self.touch(page);
        self.slots[page.0 as usize].pinned_epoch = Some(self.pin_epoch);
    }

    fn release_slot(&mut self, page: PhysicalPageId) {
        let slot = &mut self.slots[page.0 as usize];
        slot.owner = None;
        slot.pinned_epoch = None;
        slot.last_used_seq = 0;
        self.free_list.push(page);
    }

    /// 取一个物理页给 `coord`：优先空闲页，否则淘汰 LRU 且未钉住的页。
    /// 返回 `(物理页, 被淘汰的旧虚拟页)`；无页可给时返回 `None`。
    fn allocate_physical(
        &mut self,
        coord: VirtualPageCoord,
    ) -> Option<(PhysicalPageId, Option<VirtualPageCoord>)> {
        if let Some(page) = self.free_list.pop() {
            self.claim_slot(page, coord);
            return Some((page, None));
        }
        // 池已满：线性扫描找最久未用且未被本帧钉住的槽位。
        // 并列时取物理页号小者，保证淘汰顺序确定。
        let victim = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| {
                slot.owner.is_some() && slot.pinned_epoch != Some(self.pin_epoch)
            })
            .min_by_key(|(index, slot)| (slot.last_used_seq, *index))
            .map(|(index, _)| PhysicalPageId(index as u32))?;
        let evicted = self.slots[victim.0 as usize]
            .owner
            .expect("victim slot has an owner");
        let victim_entry = self.table[evicted.mip as usize][evicted.index_in_mip()];
        if victim_entry.dirty {
            self.dirty_count -= 1;
        }
        self.table[evicted.mip as usize][evicted.index_in_mip()] = PageEntry::INVALID;
        self.stats.evictions += 1;
        self.claim_slot(victim, coord);
        Some((victim, Some(evicted)))
    }

    fn claim_slot(&mut self, page: PhysicalPageId, coord: VirtualPageCoord) {
        self.slots[page.0 as usize].owner = Some(coord);
        self.touch_and_pin(page);
    }

    /// `ensure_page` 的内部版：池满全钉住时返回 `None` 而非错误，
    /// 供批量需求把失败页收集起来继续处理其余页。
    fn ensure_page_inner(&mut self, coord: VirtualPageCoord) -> Option<EnsureOutcome> {
        let entry = self.table[coord.mip as usize][coord.index_in_mip()];
        if entry.valid {
            let page = entry.physical_page.expect("valid entry has a page");
            self.touch_and_pin(page);
            if entry.dirty {
                self.stats.demand_dirty += 1;
                Some(EnsureOutcome::NeedsRender {
                    physical_page: page,
                    reason: DemandReason::Dirty,
                    evicted: None,
                })
            } else {
                self.stats.demand_hits += 1;
                Some(EnsureOutcome::Reusable {
                    physical_page: page,
                })
            }
        } else {
            match self.allocate_physical(coord) {
                Some((page, evicted)) => {
                    // 新页内容未渲染，出生即脏，mark_rendered 后才可复用。
                    self.table[coord.mip as usize][coord.index_in_mip()] =
                        PageEntry::mapped(page, true);
                    self.dirty_count += 1;
                    self.stats.demand_new_allocations += 1;
                    Some(EnsureOutcome::NeedsRender {
                        physical_page: page,
                        reason: DemandReason::NewlyAllocated,
                        evicted,
                    })
                }
                None => {
                    self.stats.demand_failures += 1;
                    None
                }
            }
        }
    }
}

/// 单页 texel 数（128×128），供上层估算图集内存：
/// 深度格式 R32Float 时每页 64 KiB，1024 页共 64 MiB。
pub const PAGE_TEXEL_COUNT: u32 = PAGE_SIZE_TEXELS * PAGE_SIZE_TEXELS;
