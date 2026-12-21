//! 方向光 clipmap 分级（对应 UE5 的 Clipmap 职责）。
//!
//! 方向光没有透视衰减，单张阴影图无法同时覆盖近处细节与远处范围。
//! Clipmap 把覆盖范围分成若干级：最细一级覆盖相机附近的小范围、
//! texel 世界尺寸最小；每升一级覆盖边长翻倍、texel 世界尺寸翻倍。
//! 采样时取「包含该点」的最细一级。
//!
//! 本原型中**每一级对应一张独立的虚拟阴影图**（一个
//! [`crate::VsmCache`] 实例），每级都有完整的 16k×16k 虚拟地址空间；
//! 级内 mip 则用于按屏幕 texel 密度选更粗的页。级与 mip 是两个维度：
//! 级决定世界覆盖范围，mip 决定单页覆盖的世界尺寸。
//!
//! 原点对齐（texel snapping）：每级原点在光源空间中向下取整对齐到
//! texel 网格。这样相机小幅移动时，阴影 texel 在世界中的位置保持不变，
//! 影子边缘不会逐帧爬行闪烁。[`SnapMode::Page`] 是更强的对齐
//! （对齐到页网格，同样满足 texel 对齐）：原点移动时以整页为步长，
//! 已缓存页内容可原样保留、只需补新露出的边缘条带，代价是覆盖中心
//! 偏移可达半页世界尺寸，配置范围时需留余量。
//!
//! 光源空间：以光线传播方向为深度轴，另取两个正交轴 `right` / `up`
//! 张成投影平面。世界点投影为 `(u, v) = (dot(p, right), dot(p, up))`，
//! 深度不影响正交投影的页归属。内部用 `f64` 计算，避免大世界坐标下
//! `f32` 把 texel 对齐精度吃掉。

use crate::address::VirtualPageCoord;
use crate::{VsmError, MAX_MIP_LEVELS, PAGE_SIZE_TEXELS, VIRTUAL_TEXELS_PER_AXIS};

/// 简单三维向量（世界坐标，单位：米）。本 crate 不引入数学库依赖。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn dot(self, other: Vec3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// 归一化；零向量或非有限值返回 `None`。
    pub fn normalized(self) -> Option<Vec3> {
        if !self.is_finite() {
            return None;
        }
        let len = self.length();
        if len <= f32::EPSILON {
            return None;
        }
        Some(Vec3::new(self.x / len, self.y / len, self.z / len))
    }

    fn to_f64(self) -> [f64; 3] {
        [self.x as f64, self.y as f64, self.z as f64]
    }
}

/// 原点对齐粒度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapMode {
    /// 对齐到 texel 网格（默认）：防闪烁的标准做法，覆盖中心偏移 < 1 texel。
    #[default]
    Texel,
    /// 对齐到页网格（128 texel）：原点以整页步进，已缓存页可保留复用，
    /// 覆盖中心偏移可达半页。集成时若页缓存命中率重要可改用此模式。
    Page,
}

/// Clipmap 配置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipmapConfig {
    /// 级数。默认 6 级（覆盖边长逐级翻倍，共 32 倍范围）。
    pub level_count: u32,
    /// 最细一级的覆盖边长（世界单位）。默认 64 米：
    /// texel 世界尺寸 = 64 / 16384 ≈ 3.9 毫米，页世界尺寸 = 0.5 米。
    pub finest_extent_world: f32,
    /// 每升一级覆盖边长的倍率，须 > 1。默认 2。
    pub extent_scale: f32,
    pub snap_mode: SnapMode,
}

impl Default for ClipmapConfig {
    fn default() -> Self {
        Self {
            level_count: 6,
            finest_extent_world: 64.0,
            extent_scale: 2.0,
            snap_mode: SnapMode::Texel,
        }
    }
}

/// 一级 clipmap 的覆盖范围（光源空间坐标，`f64`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipmapLevel {
    pub level: u32,
    /// 本级覆盖边长（世界单位），u/v 两轴相同。
    pub extent_world: f64,
    /// 单个虚拟 texel 的世界尺寸 = `extent / 16384`。
    pub texel_world_size: f64,
    /// 单个虚拟页（mip 0）的世界尺寸 = `extent / 128`。
    pub page_world_size: f64,
    /// 覆盖范围左下角在光源空间的坐标（已按 snap 模式对齐）。
    pub origin_u: f64,
    pub origin_v: f64,
    /// 相机投影中心（未对齐的理想中心），供调试与余量计算。
    pub center_u: f64,
    pub center_v: f64,
}

impl ClipmapLevel {
    pub fn min_u(&self) -> f64 {
        self.origin_u
    }
    pub fn min_v(&self) -> f64 {
        self.origin_v
    }
    pub fn max_u(&self) -> f64 {
        self.origin_u + self.extent_world
    }
    pub fn max_v(&self) -> f64 {
        self.origin_v + self.extent_world
    }

    /// 光源空间点是否在本级覆盖内（左闭右开，与 texel 索引约定一致）。
    pub fn contains_light_uv(&self, u: f64, v: f64) -> bool {
        u >= self.min_u() && u < self.max_u() && v >= self.min_v() && v < self.max_v()
    }

    /// 原点是否对齐到 texel 网格（`origin / texel_world_size` 为整数）。
    pub fn is_texel_aligned(&self) -> bool {
        is_multiple(self.origin_u, self.texel_world_size)
            && is_multiple(self.origin_v, self.texel_world_size)
    }

    /// 原点是否对齐到页网格。
    pub fn is_page_aligned(&self) -> bool {
        is_multiple(self.origin_u, self.page_world_size)
            && is_multiple(self.origin_v, self.page_world_size)
    }
}

fn is_multiple(value: f64, unit: f64) -> bool {
    let ratio = value / unit;
    (ratio - ratio.round()).abs() < 1e-6
}

/// 世界点落入的 clipmap 页：级 + 该级虚拟图内的页坐标（mip 可非 0，
/// 见 [`Clipmap::world_to_page_at_mip`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClipmapPageCoord {
    pub level: u32,
    pub page: VirtualPageCoord,
}

/// 方向光 clipmap：光源空间基 + 各级覆盖范围。
///
/// 相机或光源方向变化时调用 [`Clipmap::update`] 重算；
/// 返回值逐级报告原点是否变化，上层据此决定哪些级的页需要失效/补需求。
pub struct Clipmap {
    config: ClipmapConfig,
    /// 光线传播方向（单位向量，f64）。
    light_dir: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    levels: Vec<ClipmapLevel>,
}

impl Clipmap {
    /// 由相机位置、光线传播方向（从光源指向场景，如太阳光方向）与配置构建。
    pub fn new(
        camera_pos: Vec3,
        light_direction: Vec3,
        config: ClipmapConfig,
    ) -> Result<Self, VsmError> {
        validate_config(&config)?;
        let (light_dir, right, up) = light_basis(light_direction)?;
        if !camera_pos.is_finite() {
            return Err(VsmError::InvalidConfig("camera position must be finite"));
        }
        let levels = compute_levels(&config, camera_pos, right, up);
        Ok(Self {
            config,
            light_dir,
            right,
            up,
            levels,
        })
    }

    /// 由总覆盖范围反推最细一级：`finest = total / scale^(levels-1)`，
    /// 倍率固定 2。适合「世界范围已知、级数已知」的配置方式。
    pub fn from_total_extent(
        camera_pos: Vec3,
        light_direction: Vec3,
        total_extent_world: f32,
        level_count: u32,
        snap_mode: SnapMode,
    ) -> Result<Self, VsmError> {
        if level_count == 0 {
            return Err(VsmError::InvalidConfig("level_count must be > 0"));
        }
        let finest = total_extent_world / 2f32.powi(level_count as i32 - 1);
        Self::new(
            camera_pos,
            light_direction,
            ClipmapConfig {
                level_count,
                finest_extent_world: finest,
                extent_scale: 2.0,
                snap_mode,
            },
        )
    }

    /// 相机/光源变化后重算各级覆盖。返回逐级「原点或光源基是否变化」：
    /// 光源方向变化会使全部级为 `true`（所有缓存页内容失效）；
    /// 相机移动时只有原点跨过对齐网格的级为 `true`。
    pub fn update(
        &mut self,
        camera_pos: Vec3,
        light_direction: Vec3,
    ) -> Result<Vec<bool>, VsmError> {
        let (light_dir, right, up) = light_basis(light_direction)?;
        if !camera_pos.is_finite() {
            return Err(VsmError::InvalidConfig("camera position must be finite"));
        }
        let basis_changed = light_dir != self.light_dir;
        let new_levels = compute_levels(&self.config, camera_pos, right, up);
        let changed = new_levels
            .iter()
            .zip(self.levels.iter())
            .map(|(new, old)| {
                basis_changed || new.origin_u != old.origin_u || new.origin_v != old.origin_v
            })
            .collect();
        self.light_dir = light_dir;
        self.right = right;
        self.up = up;
        self.levels = new_levels;
        Ok(changed)
    }

    pub fn config(&self) -> ClipmapConfig {
        self.config
    }

    pub fn levels(&self) -> &[ClipmapLevel] {
        &self.levels
    }

    pub fn level(&self, level: u32) -> Option<&ClipmapLevel> {
        self.levels.get(level as usize)
    }

    /// 光线传播方向（单位向量）。
    pub fn light_direction(&self) -> Vec3 {
        vec3_from_f64(self.light_dir)
    }

    /// 光源空间 u 轴（投影平面右方向）。
    pub fn light_right(&self) -> Vec3 {
        vec3_from_f64(self.right)
    }

    /// 光源空间 v 轴（投影平面上方向）。
    pub fn light_up(&self) -> Vec3 {
        vec3_from_f64(self.up)
    }

    /// 世界点投影到光源空间 `(u, v)`（绝对坐标，未减原点）。
    pub fn world_to_light_uv(&self, world_pos: Vec3) -> (f64, f64) {
        let p = world_pos.to_f64();
        (dot3(p, self.right), dot3(p, self.up))
    }

    /// 世界点在某一级内的虚拟 texel 坐标（mip 0）。
    /// 点在本级覆盖外或级不存在时返回 `None`。
    pub fn world_to_texel(&self, level: u32, world_pos: Vec3) -> Option<(u32, u32)> {
        let lvl = self.level(level)?;
        let (u, v) = self.world_to_light_uv(world_pos);
        if !lvl.contains_light_uv(u, v) {
            return None;
        }
        let tx = ((u - lvl.origin_u) / lvl.texel_world_size).floor();
        let ty = ((v - lvl.origin_v) / lvl.texel_world_size).floor();
        // 覆盖检查已保证范围，钳制仅防浮点边界误差。
        let max = (VIRTUAL_TEXELS_PER_AXIS - 1) as f64;
        Some((tx.clamp(0.0, max) as u32, ty.clamp(0.0, max) as u32))
    }

    /// 世界点在某一级内的虚拟页坐标（mip 0）。
    pub fn world_to_page(&self, level: u32, world_pos: Vec3) -> Option<ClipmapPageCoord> {
        self.world_to_page_at_mip(level, 0, world_pos)
    }

    /// 世界点在某一级、某 mip 下的虚拟页坐标。
    /// mip 每升一级，单页覆盖的世界边长翻倍（页数减半、范围不变）。
    pub fn world_to_page_at_mip(
        &self,
        level: u32,
        mip: u8,
        world_pos: Vec3,
    ) -> Option<ClipmapPageCoord> {
        if mip >= MAX_MIP_LEVELS {
            return None;
        }
        let lvl = self.level(level)?;
        let (u, v) = self.world_to_light_uv(world_pos);
        if !lvl.contains_light_uv(u, v) {
            return None;
        }
        let page_world = lvl.page_world_size * (1u32 << mip) as f64;
        let pages = VirtualPageCoord::pages_per_axis(mip)? as f64;
        let px = ((u - lvl.origin_u) / page_world).floor().clamp(0.0, pages - 1.0);
        let py = ((v - lvl.origin_v) / page_world).floor().clamp(0.0, pages - 1.0);
        Some(ClipmapPageCoord {
            level,
            page: VirtualPageCoord::new(mip, px as u32, py as u32),
        })
    }

    /// 包含该世界点的最细一级（采样选级）。所有级都不覆盖时返回 `None`
    /// （超出阴影范围，上层应按无阴影处理）。
    pub fn select_level(&self, world_pos: Vec3) -> Option<u32> {
        let (u, v) = self.world_to_light_uv(world_pos);
        self.levels
            .iter()
            .find(|lvl| lvl.contains_light_uv(u, v))
            .map(|lvl| lvl.level)
    }

    /// 某一级中与世界球（投影为光源平面上的圆盘）相交的全部 mip0 页，
    /// 行优先、已裁剪到地址空间。典型用途：
    /// - 动态物体移动后，对其新旧位置各调用一次，标脏相关页；
    /// - 可见表面包围球 → 本帧需求页集合。
    pub fn pages_overlapping_disc(
        &self,
        level: u32,
        center: Vec3,
        radius_world: f32,
    ) -> Result<Vec<VirtualPageCoord>, VsmError> {
        let lvl = self
            .level(level)
            .ok_or(VsmError::InvalidConfig("clipmap level out of range"))?;
        if !center.is_finite() || !radius_world.is_finite() || radius_world < 0.0 {
            return Err(VsmError::InvalidConfig(
                "disc center must be finite and radius >= 0",
            ));
        }
        let (cu, cv) = self.world_to_light_uv(center);
        let r = radius_world as f64;
        let pages_per_axis = (VIRTUAL_TEXELS_PER_AXIS / PAGE_SIZE_TEXELS) as i64;
        let to_page = |value: f64, origin: f64| -> i64 {
            ((value - origin) / lvl.page_world_size).floor() as i64
        };
        let x0 = to_page(cu - r, lvl.origin_u).clamp(0, pages_per_axis - 1);
        let x1 = to_page(cu + r, lvl.origin_u).clamp(0, pages_per_axis - 1);
        let y0 = to_page(cv - r, lvl.origin_v).clamp(0, pages_per_axis - 1);
        let y1 = to_page(cv + r, lvl.origin_v).clamp(0, pages_per_axis - 1);
        // 圆盘与覆盖范围完全不相交时，上面的钳制会伪造出一页，需先排除。
        if cu + r < lvl.min_u() || cu - r >= lvl.max_u() || cv + r < lvl.min_v() || cv - r >= lvl.max_v()
        {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.push(VirtualPageCoord::new(0, x as u32, y as u32));
            }
        }
        Ok(out)
    }
}

fn validate_config(config: &ClipmapConfig) -> Result<(), VsmError> {
    if config.level_count == 0 || config.level_count > 16 {
        return Err(VsmError::InvalidConfig("level_count must be in 1..=16"));
    }
    if !config.finest_extent_world.is_finite() || config.finest_extent_world <= 0.0 {
        return Err(VsmError::InvalidConfig(
            "finest_extent_world must be finite and > 0",
        ));
    }
    if !config.extent_scale.is_finite() || config.extent_scale <= 1.0 {
        return Err(VsmError::InvalidConfig(
            "extent_scale must be finite and > 1",
        ));
    }
    Ok(())
}

/// 由光线传播方向构建正交基 `(dir, right, up)`，满足 `right × up = -dir`
/// （与相机约定一致：从光源看向场景时 right 向右、up 向上）。
/// up 参考取世界 +Y（投影到光源平面后归一化），使 u/v 轴向符合直觉：
/// 光沿 -Z 时 right=+X、up=+Y。光向接近竖直（与 +Y 近平行）时参考
/// 改取 -Z，此时 right≈+X、up≈-Z，相当于俯视地图的朝向。
/// 注意：光向跨过参考轴切换边界（|dir.y|≈0.9）时 right/up 会跳变；
/// 太阳缓慢移动的场景集成时应加迟滞，本原型未做。
fn light_basis(light_direction: Vec3) -> Result<([f64; 3], [f64; 3], [f64; 3]), VsmError> {
    let dir = light_direction
        .normalized()
        .ok_or(VsmError::InvalidConfig(
            "light direction must be finite and non-zero",
        ))?
        .to_f64();
    let ref_up = if dir[1].abs() <= 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, -1.0]
    };
    // 把参考 up 投影到与光向垂直的平面上。
    let d = dot3(ref_up, dir);
    let up = normalize3([
        ref_up[0] - dir[0] * d,
        ref_up[1] - dir[1] * d,
        ref_up[2] - dir[2] * d,
    ]);
    let right = cross3(up, [-dir[0], -dir[1], -dir[2]]);
    Ok((dir, right, up))
}

fn compute_levels(
    config: &ClipmapConfig,
    camera_pos: Vec3,
    right: [f64; 3],
    up: [f64; 3],
) -> Vec<ClipmapLevel> {
    let cam = camera_pos.to_f64();
    let center_u = dot3(cam, right);
    let center_v = dot3(cam, up);
    (0..config.level_count)
        .map(|level| {
            let extent = config.finest_extent_world as f64
                * (config.extent_scale as f64).powi(level as i32);
            let texel_world_size = extent / VIRTUAL_TEXELS_PER_AXIS as f64;
            let page_world_size = texel_world_size * PAGE_SIZE_TEXELS as f64;
            let snap_unit = match config.snap_mode {
                SnapMode::Texel => texel_world_size,
                SnapMode::Page => page_world_size,
            };
            // 理想原点 = 中心 - 半边长；向下取整对齐到 snap 网格。
            // 对齐后覆盖范围相对理想位置偏移 < 1 个 snap 单位，
            // 相机仍在本级覆盖内（偏移远小于半边长）。
            let origin_u = ((center_u - extent / 2.0) / snap_unit).floor() * snap_unit;
            let origin_v = ((center_v - extent / 2.0) / snap_unit).floor() * snap_unit;
            ClipmapLevel {
                level,
                extent_world: extent,
                texel_world_size,
                page_world_size,
                origin_u,
                origin_v,
                center_u,
                center_v,
            }
        })
        .collect()
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(a: [f64; 3]) -> [f64; 3] {
    let len = dot3(a, a).sqrt();
    [a[0] / len, a[1] / len, a[2] / len]
}

fn vec3_from_f64(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32)
}
