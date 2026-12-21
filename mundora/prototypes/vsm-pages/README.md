# vsm-pages：虚拟阴影页表原型

全复刻 UE5 引擎项目 R1 阶段（VSM 虚拟阴影图）的 CPU 侧原型模块。
独立 cargo 库 crate，只依赖 std，不碰主引擎；主引擎集成时作为 path 依赖引入，
或把三个模块整体搬入。

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd ~/workspace/ue5-ai-toolchain/prototypes/vsm-pages
cargo test   # 28 个集成测试 + 1 个文档测试
```

## 参数（与 UE5 实测一致）

| 参数 | 值 |
|---|---|
| 页大小 | 128×128 texel（固定） |
| 虚拟地址空间（mip 0） | 16384×16384 texel = 128×128 个虚拟页 |
| mip 级数 | 默认 8 级（128→64→…→1 页/轴），可配置 1..=8 |
| 物理页池 | 默认 1024 页，可配置；图集排布 32×32 页 = 4096×4096 texel |
| 页表项 | 32 位：bit31 valid、bit30 dirty、bit29..0 物理页索引 |

内存估算（默认配置、单张虚拟图）：页表全 mip 共 21845 项 × 4 B ≈ 85 KiB
（mip 0 单级 64 KiB，整表上传也无压力）；物理图集 4096² texel，
R32Float/D32 深度为 64 MiB。物理池大小即显存预算旋钮：512 页 → 图集
约 4096×2048、32 MiB。

## 设计

### 模块划分

- `src/address.rs` — 坐标与地址换算。`VirtualPageCoord(mip,x,y)`、
  `VirtualTexelCoord`、`PhysicalPageId`、`PhysicalTexelCoord`（含图集绝对坐标）、
  `AtlasLayout`（物理页在图集中的行优先排布）、`PageEntry` 及其 32 位
  GPU 编码/解码、`PageRect`/`TexelRect` 区域类型。父/子页、跨 mip 换算
  都在这里。
- `src/cache.rs` — 页表 + 物理页池 + 按需求分配（`VsmCache`）。
  一个实例对应一张虚拟阴影图。
- `src/clipmap.rs` — 方向光 clipmap 分级（`Clipmap`）：光源空间基、
  每级覆盖范围与原点对齐、世界坐标 → 虚拟页/texel 换算、选级、
  圆盘覆盖页枚举。

### 核心流程（每帧）

1. `begin_frame(frame_id)`：帧号须严格递增；上一帧钉住标记自动过期
   （内部用帧纪元计数，过期无需逐槽清理）。
2. 上层算出本帧需要的虚拟页集合（可见表面投影、包围圆盘等），
   `process_demand(&needed)` 返回三类：
   - `to_render`：未映射（新分配物理页，原因 `NewlyAllocated`）或已脏
     （原因 `Dirty`，物理页不变只重绘）的页，附物理页落点；
     若分配时淘汰了旧页，`evicted` 字段报告被淘汰者；
   - `reusable`：已缓存且干净，直接复用，零渲染成本；
   - `failed`：物理池满且全部被本帧钉住、无页可淘汰的页
     （上层应回退到更粗 clipmap 级或无阴影，并考虑加大物理池）。
   输入自动去重、保持顺序；任一坐标非法则整体报错且不做任何修改。
   本帧需求过的页全部被钉住，同帧后续分配不会淘汰它们。
3. 渲染 `to_render` 的页内容进物理图集对应子矩形，完成后
   `mark_rendered(&coords)` 清脏。新分配页出生即脏，未渲染完不清脏，
   不会被误当缓存复用。
4. 动态物体移动：`mark_region_dirty(PageRect)` /
   `mark_texel_region_dirty(TexelRect)` / 配合
   `Clipmap::pages_overlapping_disc` 失效其投影覆盖的页；
   下次被需求时进 `to_render`。`invalidate`/`clear` 则直接回收物理页
   （光源跳变、场景切换）。

### 淘汰策略

物理池耗尽时淘汰**最久未用（LRU）且未被本帧钉住**的页。
LRU 以单调递增访问序号计量：需求命中、分配、渲染完成都会刷新序号，
淘汰顺序完全确定、可测试（见 `lru_eviction_order`、
`pinned_pages_are_not_evicted` 测试）。候选靠线性扫描槽位
（池默认 1024 页，每帧需求至多几百页，成本可忽略），换简单与确定性；
GPU 化时这一步对应页管理 compute shader。

### Clipmap 分级

- 每级覆盖边长逐级翻倍（倍率可配），texel 世界尺寸同步翻倍；
  采样取包含该点的最细一级（`select_level`）。
- **每一级是一张独立的虚拟图**（一个 `VsmCache`），级内 mip 是另一个维度：
  级决定世界覆盖范围，mip 决定单页覆盖的世界尺寸
  （`world_to_page_at_mip`）。这与 UE5 方向光 clipmap 的组织方式一致。
- 原点对齐（texel snapping）：每级原点在光源空间向下取整对齐到 texel
  网格，相机小幅移动时原点只以整 texel 步进，阴影 texel 在世界中的
  位置稳定，边缘不爬行闪烁。另提供 `SnapMode::Page`（对齐到页网格，
  同样满足 texel 对齐）：原点以整页步进，已缓存页内容可原样保留、
  只需补新露出的边缘条带，代价是覆盖中心偏移可达半页，配置范围需留余量。
  默认 `Texel`；集成时若缓存命中率重要可切 `Page` 对比。
- `update(camera, light_dir)` 重算并逐级报告原点是否变化，
  上层据此决定哪些级要补需求/失效；光源方向变化则全部级失效。
- 光源空间内部用 `f64` 计算，避免大世界坐标下 `f32` 吃掉 texel 对齐精度。
  up 参考取世界 +Y（光向近竖直时换 -Z）；光向跨参考切换边界时基会跳变，
  太阳缓慢移动的场景集成时需加迟滞（原型未做）。

## 与 UE5 VirtualShadowMaps 子系统的结构对照

参照 `ue5-reference` 中 `Renderer/Private/VirtualShadowMaps/` 的
Array / CacheManager / Clipmap / Projection 四件套（只学结构与参数，
未复制代码）：

| UE5 组件 | 职责 | 本原型状态 |
|---|---|---|
| `VirtualShadowMapArray` | 管理全部虚拟图、共享物理页池纹理与页表纹理、页分配 | ⚠️ 部分：单图页表 + 物理池 + 图集布局 + 页表 32 位编码已做；**多图共享同一物理池未做**（当前每实例自带池，clipmap 多级实例化会成倍占显存，集成第一步应把物理池抽出共享、owner 带 map id）；GPU 纹理本体在主引擎侧 |
| `VirtualShadowMapCacheManager` | 跨帧页缓存、场景变化驱动的失效、页需求收集与预算 | ⚠️ 部分：跨帧缓存、LRU 淘汰+帧钉住、脏标记/区域失效、需求三分类、统计已做；场景图元自动失效追踪、GPU 页标记回读、每帧渲染预算与需求优先级未做 |
| `VirtualShadowMapClipmap` | 方向光分级覆盖、原点更新 | ✅ 主体已做：分级范围、texel/page snapping、选级、世界→页换算、原点变化报告；级间过渡淡化、基迟滞未做 |
| `VirtualShadowMapProjection` | 着色器侧采样：查页表、物理图集采样、过滤与偏移 | ❌ 未做（CPU 原型）：只有 CPU 侧地址换算与页表编码，WGSL 采样为下节设想；PCF 跨页过滤、深度偏移、回退策略待主引擎实现 |
| 页管理/标记 shaders | GPU 页标记（可见性→需求页）、页表更新 compute | ❌ 未做：需求集合目前由 CPU 上层以页坐标/圆盘形式给出 |

另：局部光（聚光/点光立方体 VSM）未做——`VsmCache` 本身与光源类型无关，
可直接复用，缺的是投影与需求生成；Nanite 可见性缓冲驱动的页标记
（UE5 的一条主要需求来源）待 R2 落地后对接。

## 集成进主引擎（wgpu）设想

### GPU 资源

1. **物理页图集纹理**：`4096×4096`（1024 页时）`Depth32Float`，
   或需要可采样深度做 PCF 时用 `R32Float` + 手动比较。
   每页 128×128 子矩形，`AtlasLayout::page_origin_texel` 给出落点。
2. **页表纹理**：每张虚拟图一张 `128×128 R32Uint`（mip 0）；
   需要 shader 内回退粗 mip 时再加各级小纹理或打包成一张图集。
   每帧把 `encode_page_table(0)`（64 KiB）整表 `write_texture` 上传即可；
   后续可优化为只上传脏行。解码：valid=bit31，物理页=低 30 位，
   页在图集中的原点由物理页号除/模 `pages_per_row` 算出
   （与 `AtlasLayout` 一致，`pages_per_row` 走 uniform）。
3. **每级 uniform**：clipmap 原点 `(origin_u, origin_v)`、覆盖边长、
   光源基 `right/up/dir`、深度范围。世界点 → 光源空间 uv →
   虚拟 texel → 页坐标 → 查页表 → 物理 texel。

### 页内容渲染

对 `to_render` 每页：以该页世界范围构造正交投影
（原点 + 页坐标 × 页世界尺寸，深度沿光向取场景包围范围），
viewport/scissor 设为图集子矩形，先清深度再画投射物。
同级多页可合并为一次 instanced/多 viewport 绘制优化；
原型阶段逐页 draw call、只画包围盒与该页相交的投射物即可验收。
渲染完 `mark_rendered`，下一帧静止场景应接近零页重绘——
这是 R1 验收「影子边缘稳定无闪烁 + 缓存复用」的核心指标，
用 `stats()` 的 hits/new/dirty 计数即可量化。

### 着色器采样（WGSL 伪代码）

```wgsl
// world_pos: 接收面世界坐标; level: select_level 的结果(或逐级尝试)
let u = dot(world_pos, light_right) - origin_u;
let v = dot(world_pos, light_up)    - origin_v;
let vtexel = vec2<i32>(vec2<f32>(u, v) / texel_world_size);
let page = vtexel / 128;
let entry = textureLoad(page_table, page, 0).r;
if ((entry & 0x80000000u) == 0u) {
    // 未映射:回退更粗一级 clipmap / 粗 mip,或按无阴影处理
}
let phys_page = entry & 0x3fffffffu;
let atlas_origin = vec2<i32>(i32(phys_page % pages_per_row),
                             i32(phys_page / pages_per_row)) * 128;
let atlas_texel = atlas_origin + (vtexel % 128);
let shadow_depth = textureLoad(atlas, atlas_texel, 0).r;
// 与接收面光源空间深度比较,加深度偏移防自阴影痤疮
```

注意点：

- **跨页过滤**：PCF 抽头跨出本页时，相邻 texel 可能在另一物理页
  （甚至未映射）。原型页无 gutter（边框填充），逐抽头查页表最正确但贵；
  常见折中是每页渲染时多画 1 圈 gutter 或钳制抽头在本页内，
  集成时按画面验收决定。
- **需求生成**：第一版 CPU 侧用可见投射/接收物包围圆盘
  （`pages_overlapping_disc`）生成需求；正式版应从深度预通道/GBuffer
  重建世界坐标逐像素标记页（GPU compute + 原子标记 + 回读去重），
  与 UE5 的页标记路线一致，也是本原型与真做法的主要差距。
- **失败回退**：`failed` 页与 shader 未映射页统一回退更粗级，
  保证物理池不足时只是变糊、不出黑块。
- **共享物理池**：集成第一步把 `VsmCache` 内的池抽成多图共享
  （clipmap 各级 + 局部光共用 1024 页预算），淘汰跨图全局 LRU；
  本原型的槽位/owner 结构已为此预留（owner 需加 map 标识）。

## 测试覆盖

`tests/vsm_pages.rs` 共 28 个测试：mip 几何与父/子页换算、页表编码往返、
图集布局（含非完全平方池）、分配/回收复用、配置与非法需求的原子性、
帧号单调、LRU 淘汰顺序、本帧钉住不淘汰（含手动 pin/unpin）、
脏页淘汰时计数一致性、需求三分类与脏标记全流程、页/texel 区域脏标记
与裁剪、虚拟↔物理 texel 往返（含多 mip）、GPU 页表编码表、
clipmap 分级/选级/已知坐标换算、任意相机与光向下原点 texel 对齐、
snapping 步进、page 对齐模式、圆盘覆盖页、非法输入拒绝，
以及 clipmap+cache 的完整一帧集成场景（需求→渲染→复用→动态失效→局部重绘）。
