//! 坐标与地址换算：虚拟页、虚拟 texel、物理页、物理图集 texel。
//!
//! 地址空间布局（固定参数，见 crate 根常量）：
//!
//! ```text
//! mip    虚拟 texel/轴   虚拟页/轴   单页覆盖的 mip0 texel
//! 0      16384           128         128×128
//! 1      8192            64          256×256
//! 2      4096            32          512×512
//! 3      2048            16          1024×1024
//! ...    每级减半        每级减半    每级翻倍
//! 7      128             1           16384×16384
//! ```
//!
//! 物理页在图集（atlas）纹理里按行优先排成近似正方形的网格，
//! 物理 texel 坐标 = 页在图集中的原点 + 页内偏移。

use crate::{MAX_MIP_LEVELS, PAGE_SIZE_TEXELS, VIRTUAL_PAGES_PER_AXIS_MIP0, VIRTUAL_TEXELS_PER_AXIS};

/// 虚拟页坐标：`(mip, x, y)`，`x`/`y` 以页为单位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VirtualPageCoord {
    pub mip: u8,
    pub x: u32,
    pub y: u32,
}

impl VirtualPageCoord {
    pub const fn new(mip: u8, x: u32, y: u32) -> Self {
        Self { mip, x, y }
    }

    /// 某一级 mip 每轴的虚拟页数。`mip >= 8` 时返回 `None`（页数减半到 0）。
    pub fn pages_per_axis(mip: u8) -> Option<u32> {
        if mip >= MAX_MIP_LEVELS {
            None
        } else {
            Some(VIRTUAL_PAGES_PER_AXIS_MIP0 >> mip)
        }
    }

    /// 某一级 mip 每轴的虚拟 texel 数。
    pub fn texels_per_axis(mip: u8) -> Option<u32> {
        if mip >= MAX_MIP_LEVELS {
            None
        } else {
            Some(VIRTUAL_TEXELS_PER_AXIS >> mip)
        }
    }

    /// 在给定 mip 级数配置下坐标是否合法。
    pub fn is_valid(&self, mip_levels: u8) -> bool {
        if self.mip >= mip_levels {
            return false;
        }
        match Self::pages_per_axis(self.mip) {
            Some(pages) => self.x < pages && self.y < pages,
            None => false,
        }
    }

    /// 该页在所属 mip 页表数组中的行优先下标（`y * pages + x`）。
    /// 调用前应先确认坐标合法。
    pub fn index_in_mip(&self) -> usize {
        let pages = Self::pages_per_axis(self.mip).unwrap_or(0);
        (self.y * pages + self.x) as usize
    }

    /// 该页左上角的虚拟 texel 坐标（本 mip 的 texel 空间）。
    pub fn texel_origin(&self) -> (u32, u32) {
        (self.x * PAGE_SIZE_TEXELS, self.y * PAGE_SIZE_TEXELS)
    }

    /// 由虚拟 texel 坐标求所在虚拟页。texel 越界时返回 `None`。
    pub fn from_virtual_texel(mip: u8, texel_x: u32, texel_y: u32) -> Option<Self> {
        let texels = Self::texels_per_axis(mip)?;
        if texel_x >= texels || texel_y >= texels {
            return None;
        }
        Some(Self::new(
            mip,
            texel_x / PAGE_SIZE_TEXELS,
            texel_y / PAGE_SIZE_TEXELS,
        ))
    }

    /// 本 mip 的某个虚拟 texel 是否落在本页内。
    pub fn contains_texel(&self, texel_x: u32, texel_y: u32) -> bool {
        let (ox, oy) = self.texel_origin();
        texel_x >= ox
            && texel_x < ox + PAGE_SIZE_TEXELS
            && texel_y >= oy
            && texel_y < oy + PAGE_SIZE_TEXELS
    }

    /// 父页：上一级 mip 中覆盖本页的页（坐标各除以 2）。
    /// mip 7 已是最后一页，没有父页，返回 `None`。
    pub fn parent(&self) -> Option<Self> {
        if self.mip + 1 >= MAX_MIP_LEVELS {
            None
        } else {
            Some(Self::new(self.mip + 1, self.x / 2, self.y / 2))
        }
    }

    /// 四个子页：下一级 mip 中被本页覆盖的 2×2 页（顺序：左上、右上、左下、右下）。
    /// mip 0 没有更细的子页，返回 `None`。
    pub fn children(&self) -> Option<[Self; 4]> {
        if self.mip == 0 {
            return None;
        }
        let (mip, x, y) = (self.mip - 1, self.x * 2, self.y * 2);
        Some([
            Self::new(mip, x, y),
            Self::new(mip, x + 1, y),
            Self::new(mip, x, y + 1),
            Self::new(mip, x + 1, y + 1),
        ])
    }

    /// 换算到另一级 mip 中覆盖同一区域的页坐标。
    /// 向粗一级是整除，向细一级取左上角子页（区域对齐时无歧义）。
    pub fn to_mip(&self, target_mip: u8) -> Option<Self> {
        Self::pages_per_axis(target_mip)?;
        if target_mip >= self.mip {
            let shift = target_mip - self.mip;
            Some(Self::new(target_mip, self.x >> shift, self.y >> shift))
        } else {
            let shift = self.mip - target_mip;
            Some(Self::new(target_mip, self.x << shift, self.y << shift))
        }
    }
}

/// 虚拟 texel 坐标：`(mip, x, y)`，`x`/`y` 以该 mip 的 texel 为单位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VirtualTexelCoord {
    pub mip: u8,
    pub x: u32,
    pub y: u32,
}

impl VirtualTexelCoord {
    pub const fn new(mip: u8, x: u32, y: u32) -> Self {
        Self { mip, x, y }
    }

    pub fn is_valid(&self, mip_levels: u8) -> bool {
        if self.mip >= mip_levels {
            return false;
        }
        match VirtualPageCoord::texels_per_axis(self.mip) {
            Some(texels) => self.x < texels && self.y < texels,
            None => false,
        }
    }

    /// 所在虚拟页（坐标合法时）。
    pub fn page(&self) -> Option<VirtualPageCoord> {
        VirtualPageCoord::from_virtual_texel(self.mip, self.x, self.y)
    }

    /// 页内偏移，范围 `0..128`。
    pub fn offset_in_page(&self) -> (u32, u32) {
        (self.x % PAGE_SIZE_TEXELS, self.y % PAGE_SIZE_TEXELS)
    }
}

/// 物理页索引（物理池中的槽位号）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhysicalPageId(pub u32);

impl std::fmt::Display for PhysicalPageId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "phys#{}", self.0)
    }
}

/// 物理 texel 坐标：所在物理页、页内偏移、以及在图集纹理中的绝对 texel 坐标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalTexelCoord {
    pub physical_page: PhysicalPageId,
    pub x_in_page: u32,
    pub y_in_page: u32,
    pub atlas_x: u32,
    pub atlas_y: u32,
}

/// 页表项：有效位 + 脏标记 + 物理页索引。
///
/// GPU 上传编码（[`PageEntry::encode_u32`]）：bit31 = valid，bit30 = dirty，
/// bit29..0 = 物理页索引。着色器里一次整数纹理采样即可解出全部信息。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageEntry {
    pub valid: bool,
    pub dirty: bool,
    pub physical_page: Option<PhysicalPageId>,
}

impl PageEntry {
    pub const INVALID: Self = Self {
        valid: false,
        dirty: false,
        physical_page: None,
    };

    pub fn mapped(physical_page: PhysicalPageId, dirty: bool) -> Self {
        Self {
            valid: true,
            dirty,
            physical_page: Some(physical_page),
        }
    }

    /// 编码为 32 位整数，供 GPU 页表纹理（`R32Uint`）上传。
    pub fn encode_u32(&self) -> u32 {
        let mut bits = 0u32;
        if self.valid {
            bits |= 1 << 31;
        }
        if self.dirty {
            bits |= 1 << 30;
        }
        if let Some(page) = self.physical_page {
            bits |= page.0 & 0x3FFF_FFFF;
        }
        bits
    }

    /// [`PageEntry::encode_u32`] 的逆操作。valid=0 时物理页一律解为 `None`。
    pub fn decode_u32(bits: u32) -> Self {
        let valid = bits & (1 << 31) != 0;
        Self {
            valid,
            dirty: bits & (1 << 30) != 0,
            physical_page: if valid {
                Some(PhysicalPageId(bits & 0x3FFF_FFFF))
            } else {
                None
            },
        }
    }
}

/// 物理页在图集纹理中的排布：行优先网格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasLayout {
    pub pool_pages: u32,
    pub pages_per_row: u32,
    pub pages_per_column: u32,
}

impl AtlasLayout {
    /// `pages_per_row = None` 时自动取近似正方形（`ceil(sqrt(pool))` 列）。
    /// 1024 页 → 32×32 页 → 图集 4096×4096 texel。
    pub fn new(pool_pages: u32, pages_per_row: Option<u32>) -> Self {
        let per_row = match pages_per_row {
            Some(n) => n.max(1),
            None => ceil_sqrt(pool_pages.max(1)),
        };
        let per_column = pool_pages.div_ceil(per_row).max(1);
        Self {
            pool_pages,
            pages_per_row: per_row,
            pages_per_column: per_column,
        }
    }

    /// 图集纹理的 texel 尺寸 `(宽, 高)`。
    pub fn atlas_texel_size(&self) -> (u32, u32) {
        (
            self.pages_per_row * PAGE_SIZE_TEXELS,
            self.pages_per_column * PAGE_SIZE_TEXELS,
        )
    }

    /// 某物理页左上角在图集中的 texel 坐标。页号越界返回 `None`。
    pub fn page_origin_texel(&self, page: PhysicalPageId) -> Option<(u32, u32)> {
        if page.0 >= self.pool_pages {
            return None;
        }
        let col = page.0 % self.pages_per_row;
        let row = page.0 / self.pages_per_row;
        Some((col * PAGE_SIZE_TEXELS, row * PAGE_SIZE_TEXELS))
    }

    /// 图集 texel 坐标 → (物理页, 页内偏移)。落在图集外或空槽位（池大小
    /// 不是网格整数倍时的尾部空格）返回 `None`。
    pub fn atlas_texel_to_page(&self, atlas_x: u32, atlas_y: u32) -> Option<(PhysicalPageId, u32, u32)> {
        let col = atlas_x / PAGE_SIZE_TEXELS;
        let row = atlas_y / PAGE_SIZE_TEXELS;
        if col >= self.pages_per_row || row >= self.pages_per_column {
            return None;
        }
        let page = row * self.pages_per_row + col;
        if page >= self.pool_pages {
            return None;
        }
        Some((
            PhysicalPageId(page),
            atlas_x % PAGE_SIZE_TEXELS,
            atlas_y % PAGE_SIZE_TEXELS,
        ))
    }
}

fn ceil_sqrt(n: u32) -> u32 {
    let mut r = (n as f64).sqrt().ceil() as u32;
    while r.saturating_mul(r) < n {
        r += 1;
    }
    while r > 1 && (r - 1).saturating_mul(r - 1) >= n {
        r -= 1;
    }
    r.max(1)
}

/// 以页为单位的矩形区域（同一 mip 内），用于区域脏标记 / 失效。
/// 区域可以部分伸出地址空间，处理时自动裁剪。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRect {
    pub mip: u8,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PageRect {
    pub fn new(mip: u8, x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            mip,
            x,
            y,
            width,
            height,
        }
    }

    /// 裁剪到该 mip 的页范围后逐页迭代（行优先）。
    pub fn pages_clipped(&self) -> Vec<VirtualPageCoord> {
        let Some(pages) = VirtualPageCoord::pages_per_axis(self.mip) else {
            return Vec::new();
        };
        let x_end = self.x.saturating_add(self.width).min(pages);
        let y_end = self.y.saturating_add(self.height).min(pages);
        let mut out = Vec::new();
        for y in self.y.min(pages)..y_end {
            for x in self.x.min(pages)..x_end {
                out.push(VirtualPageCoord::new(self.mip, x, y));
            }
        }
        out
    }
}

/// 以 texel 为单位的矩形区域（同一 mip 内），用于把动态物体的投影包围盒
/// 换算成需要失效的页。区域可以部分伸出地址空间，处理时自动裁剪。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TexelRect {
    pub mip: u8,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl TexelRect {
    pub fn new(mip: u8, x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            mip,
            x,
            y,
            width,
            height,
        }
    }

    /// 覆盖本 texel 矩形的页矩形（向外取整到页边界）。
    /// 矩形为空或完全在地址空间外时返回 `None`。
    pub fn covering_page_rect(&self) -> Option<PageRect> {
        let texels = VirtualPageCoord::texels_per_axis(self.mip)?;
        if self.width == 0 || self.height == 0 || self.x >= texels || self.y >= texels {
            return None;
        }
        let x_end = self.x.saturating_add(self.width).min(texels); // 独占上界
        let y_end = self.y.saturating_add(self.height).min(texels);
        let page_x = self.x / PAGE_SIZE_TEXELS;
        let page_y = self.y / PAGE_SIZE_TEXELS;
        let page_x_end = (x_end - 1) / PAGE_SIZE_TEXELS;
        let page_y_end = (y_end - 1) / PAGE_SIZE_TEXELS;
        Some(PageRect::new(
            self.mip,
            page_x,
            page_y,
            page_x_end - page_x + 1,
            page_y_end - page_y + 1,
        ))
    }
}
