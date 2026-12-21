//! 虚拟阴影页表（Virtual Shadow Map, VSM）原型。
//!
//! 本 crate 只实现 CPU 侧的页管理逻辑，不依赖任何图形 API，也不依赖第三方 crate：
//!
//! - [`address`]：虚拟页 / 虚拟 texel / 物理页 / 物理图集 texel 之间的坐标换算，
//!   以及可直接上传 GPU 的 32 位页表项编码。
//! - [`cache`]：页表 + 物理页池。按本帧需求分配物理页、跨帧缓存复用、
//!   LRU 淘汰（本帧钉住的页不淘汰）、脏标记与区域失效。
//! - [`clipmap`]：方向光 clipmap 分级。由相机位置、光源方向和世界范围算出
//!   每级覆盖范围，并把原点对齐到 texel 网格（texel snapping）防闪烁。
//!
//! 参数与实测的 UE5 VSM 一致：页大小 128×128 texel，虚拟地址空间
//! 16384×16384 texel，即 mip 0 有 128×128 个虚拟页；每升一级 mip，
//! 虚拟 texel 数与虚拟页数各减半。
//!
//! # 示例
//!
//! ```
//! use vsm_pages::{VirtualPageCoord, VsmCache};
//!
//! let mut cache = VsmCache::default(); // 1024 个物理页，8 级 mip
//! cache.begin_frame(1).unwrap();
//!
//! let needed = [VirtualPageCoord::new(0, 10, 20), VirtualPageCoord::new(0, 11, 20)];
//! let demand = cache.process_demand(&needed).unwrap();
//! assert_eq!(demand.to_render.len(), 2); // 首次需求：两页都要新渲染
//! assert!(demand.reusable.is_empty());
//!
//! // 渲染完成后清除脏标记，下一帧同样的需求直接复用缓存。
//! cache.mark_rendered(&needed).unwrap();
//! cache.begin_frame(2).unwrap();
//! let demand = cache.process_demand(&needed).unwrap();
//! assert_eq!(demand.reusable.len(), 2);
//! assert!(demand.to_render.is_empty());
//! ```

pub mod address;
pub mod cache;
pub mod clipmap;

pub use address::{
    AtlasLayout, PageEntry, PageRect, PhysicalPageId, PhysicalTexelCoord, TexelRect,
    VirtualPageCoord, VirtualTexelCoord,
};
pub use cache::{
    DemandItem, DemandReason, DemandResult, EnsureOutcome, ReusableItem, VsmCache, VsmConfig,
    VsmStats,
};
pub use clipmap::{
    Clipmap, ClipmapConfig, ClipmapLevel, ClipmapPageCoord, SnapMode, Vec3,
};

/// 单个物理页的边长（texel）。与 UE5 实测参数一致，固定不变。
pub const PAGE_SIZE_TEXELS: u32 = 128;

/// mip 0 虚拟地址空间的边长（texel）：16k。
pub const VIRTUAL_TEXELS_PER_AXIS: u32 = 16_384;

/// mip 0 每轴虚拟页数：16384 / 128 = 128。
pub const VIRTUAL_PAGES_PER_AXIS_MIP0: u32 = VIRTUAL_TEXELS_PER_AXIS / PAGE_SIZE_TEXELS;

/// mip 级数上限：128 → 64 → … → 1 页，共 8 级（mip 0..=7）。
pub const MAX_MIP_LEVELS: u8 = 8;

/// 默认 mip 级数（用满 8 级；任务要求至少 4 级）。
pub const DEFAULT_MIP_LEVELS: u8 = MAX_MIP_LEVELS;

/// 默认物理页总数。1024 页在图集里排成 32×32 页，即 4096×4096 texel。
pub const DEFAULT_PHYSICAL_PAGES: usize = 1024;

/// 本 crate 的错误类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VsmError {
    /// 配置非法（物理页数为 0、mip 级数越界、clipmap 范围非正等）。
    InvalidConfig(&'static str),
    /// 虚拟页坐标超出该 mip 的页数范围，或 mip 本身越界。
    InvalidPageCoord { coord: VirtualPageCoord },
    /// 虚拟 texel 坐标超出该 mip 的虚拟地址空间。
    InvalidTexelCoord { coord: VirtualTexelCoord },
    /// 帧号没有严格递增。帧号倒退会让已过期的钉住标记“复活”，故拒绝。
    NonMonotonicFrame { current: u64, requested: u64 },
    /// 物理池已满且所有页都被本帧钉住，无页可淘汰。
    PoolExhaustedAllPinned { coord: VirtualPageCoord },
}

impl std::fmt::Display for VsmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VsmError::InvalidConfig(msg) => write!(f, "invalid VSM config: {msg}"),
            VsmError::InvalidPageCoord { coord } => {
                write!(f, "invalid virtual page coord: {coord:?}")
            }
            VsmError::InvalidTexelCoord { coord } => {
                write!(f, "invalid virtual texel coord: {coord:?}")
            }
            VsmError::NonMonotonicFrame { current, requested } => write!(
                f,
                "frame id must increase: current {current}, requested {requested}"
            ),
            VsmError::PoolExhaustedAllPinned { coord } => write!(
                f,
                "physical page pool exhausted and every page is pinned this frame; \
                 cannot allocate for {coord:?}"
            ),
        }
    }
}

impl std::error::Error for VsmError {}
