# nanite-clusters — Nanite 簇构建原型

全复刻 UE5 引擎项目 R2（Nanite 虚拟几何）阶段的并行原型模块：独立 cargo 库 crate，
只用 std、零依赖。实现 Nanite 的**导入期簇构建 + 误差驱动 LOD 选簇**核心链路，
不碰主引擎。结构与参数参照 UE5 Nanite 子系统学习，代码全部自研，未复制 UE5 代码。

## 运行

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test                      # 10 个测试（2 单元 + 8 集成）
cargo run --release --example demo
```

## API

```rust
use nanite_clusters::{BuildConfig, ClusterHierarchy, Mesh};

let mesh = Mesh::new(vertices /* Vec<[f32;3]> */, triangles /* Vec<[u32;3]> */);
let hierarchy = ClusterHierarchy::build(&mesh, &BuildConfig::default())?;

for level in hierarchy.stats() {
    println!("level {}: {} clusters, {} tris, max_error {}",
        level.level, level.cluster_count, level.triangle_count, level.max_error);
}

// 按屏幕误差选簇：相机位置、垂直 FOV（弧度）、屏幕高度（像素），阈值 1 像素
let cut = hierarchy.cut(camera_pos, fov_y_radians, 1080.0);
println!("{} clusters, {} triangles", cut.cluster_ids.len(), cut.triangle_count);
```

`BuildConfig` 默认值对齐 Nanite：每簇 ≤128 三角、分组目标 16 簇（范围 8–32）、
每层简化保留约 50% 三角。

每个 `Cluster` 记录：局部顶点/三角、`vertex_ids`（全局顶点池 id，跨层稳定）、
包围球 `bounds`、误差球 `error_bounds` / `parent_error_bounds`、
几何误差 `error` / `parent_error`、层级 `level`、子簇 `children`、父簇 `parents`。

## 设计

### 1. 切簇（≤128 三角，邻接连通）

三角邻接图（共享边）上贪心 BFS 生长，种子与邻居都按质心 Morton 码排序，
簇因此既连通又空间紧凑。连通分量耗尽时用下一个 Morton 顺序的三角补满，
所以除最后一簇外簇都接近满额；簇大小还做了均衡（900 三角切 8 簇×~113，
而不是 7×128 + 一簇 4 个的零头）。

### 2. 分组简化（层级 DAG）

相邻簇按邻接 BFS 分组（目标 16，余量 17–32 时对半分，永不留 1 簇零头），
组内简化到约一半三角，再切回 ≤128 三角的父簇，逐层重复到单个根簇。
同一组的父簇共享整组子簇——层级是 **DAG 不是树**，和 Nanite 一致。

**边界锁定**：组边界上的顶点（与邻组共享的边、以及叶层的开放/非流形边）
不参与合并，位置与 id 原样保留。相邻组简化后仍共享同一条边界折线，
LOD 切换在组边界不裂缝。组内部的簇间边界不锁定，可以跨簇简化，
这正是 Nanite 分组简化的关键。注意一个实测教训：上层里绝大多数开放边是
简化产物而非真边界，若一律锁定会冻结几乎所有顶点、简化直接停滞，
所以开放边只在叶层锁定。

**简化算法**：顶点聚类（vertex clustering），格子尺寸半倍频程搜索
（diag/2^(k/2)，k=0..28），按「三角数接近目标 + 位移惩罚」打分选最优；
代表点取格内离质心最近的原顶点（medoid）而非质心，避免曲面逐层内缩。
锁定状态下若结果太差（全是边界的组），自动退到不锁定重试，保证层级终止；
任何一组都无法减面时停在当前层、该层成根森林，不死循环。

### 3. 误差估计（采样表面偏差）

组误差 = 源顶点采样（≤256 个）到简化后表面的最大点-三角距离，
即单向 Hausdorff 近似。它测的是**表面实际移动了多少**；
若用顶点位移最大值，沿曲面切向滑动也算误差，球面根簇误差会被高估一个
数量级（实测 2.5 vs 采样口径 0.18），远距离永远选不到根簇。
层间累积取 `max(子误差, 本步采样误差)` 并加 epsilon 严格递增，
不做求和（求和会把不同位置的最大值重复计数）。

### 4. Cut 选择（误差 < 1 像素）

不做树遍历，逐簇判定——这正是将来 GPU compute shader 每簇跑的测试：

```
选中  <=>  project(error) <= 1px < project(parent_error)
project(e) = e * screen_height / (2 * dist * tan(fov_y/2))
```

其中 `dist` 是相机到误差球最近点的距离。关键细节：`error` 与子簇的
`parent_error` 必须在**同一个组面积球**上投影（`error_bounds` 与子簇的
`parent_error_bounds` 恒等），两个测试才严格互补、无洞无重叠。
若各用簇自身包围球，离相机更近的子簇会把共享的组误差投影得比父簇更大，
父子同时被选中（实测踩过，测试 `cut_covers_without_overlap` 锁死此不变量：
无父子同选、每个叶簇都有被选中的祖先）。
树下降式遍历在 DAG 上会重复选中被多个父簇共享的子簇，所以不用。

## 实测（demo，20480 三角细分二十面体球，release）

构建约 0.6 秒。层级统计与选簇结果：

| level | clusters | triangles | max_error | tris/cluster |
|------:|---------:|----------:|----------:|-------------:|
| 0 | 160 | 20480 | 0.00000 | 128 |
| 1 | 76 | 9215 | 0.00241 | 110–128 |
| 2 | 36 | 4182 | 0.00813 | 110–127 |
| 3 | 17 | 1987 | 0.02608 | 113–121 |
| 4 | 9 | 991 | 0.03496 | 103–114 |
| 5 | 5 | 551 | 0.03530 | 107–111 |
| 6 | 3 | 284 | 0.05985 | 94–95 |
| 7 | 2 | 155 | 0.11506 | 77–78 |
| 8 | 1 | 72 | 0.18132 | 72 |

cut（FOV 60°、1080p、1px 阈值）：距离 1.5 → 20480 三角（全叶层）；
5 → 9215；10 → 4182；20 → 2629；50 → 551；200 → 72（仅根簇）。
三角数随距离单调不增，构建结果确定性（同输入同输出）。

## 与 UE5 Nanite 子系统的结构对照

| Nanite 机制 | 本原型 | 状态 |
|---|---|---|
| 簇大小 ≤128 三角 | `max_triangles_per_cluster=128`，均衡切分 | ✅ 已做 |
| 邻接连通切簇 | Morton 种子 + 邻接 BFS | ✅ 已做 |
| 分组简化（8–32 簇/组，约减半） | 目标 16 簇/组，顶点聚类减半 | ✅ 已做 |
| 边界锁定防裂缝 | 组边界顶点锁定位置+id | ✅ 已做 |
| 层级 DAG | 父簇共享整组子簇，children/parents 双向引用 | ✅ 已做 |
| 每簇包围球 + 误差 | bounds / error_bounds / parent_error_bounds + error / parent_error | ✅ 已做 |
| 误差驱动 LOD（投影误差 <1px） | CPU 版 cut，逐簇判定（GPU 可直接照搬） | ✅ 已做（CPU） |
| 简化质量 | UE5 用带属性的边折叠（QEM 类）；本原型顶点聚类+medoid | ⚠️ 简化版，下一步换 QEM 边折叠 |
| 属性保留（UV/法线/材质） | 输入只有位置 | ❌ 未做 |
| 法线锥背面剔除（cluster cone culling） | 未记录法线锥 | ❌ 未做 |
| GPU 层级遍历选簇 | 只有 CPU cut 雏形 | ❌ 未做 |
| HZB 两遍遮挡剔除 | — | ❌ 未做 |
| 软件光栅小三角 + 可见性缓冲 | — | ❌ 未做 |
| 分材质延迟着色 | — | ❌ 未做 |
| 流式加载簇页（streaming pages） | 全部驻留内存 | ❌ 未做 |
| 顶点量化/簇压缩 | f32 原样 | ❌ 未做 |
| 实例化 / 蒙皮 / WPO | — | ❌ 未做 |

## 集成进主引擎的设想

1. **依赖方式**：主引擎 `Cargo.toml` 加路径依赖
   `nanite-clusters = { path = "../prototypes/nanite-clusters" }`，
   glTF 导入时对每个网格 `ClusterHierarchy::build` 一次（导入期成本，
   不进帧循环）。本 crate 零依赖，不会给主引擎引入新传递依赖。
2. **GPU 上传**：把所有簇的顶点/索引摊平成两个大 buffer（顶点池 + 索引池），
   每簇一条定长记录，例如：

   ```rust
   #[repr(C)]
   struct GpuCluster {
       bounds_center_radius: [f32; 4],        // 视锥剔除
       error_bounds: [f32; 4],                // 投影 error
       parent_error_bounds: [f32; 4],         // 投影 parent_error
       error: f32,
       parent_error: f32,
       vertex_offset: u32,
       vertex_count: u32,
       index_offset: u32,
       triangle_count: u32,
   } // 80 字节，可直接 bytemuck 上传为 storage buffer
   ```

3. **选簇 compute shader**：每簇一个线程，跑与 CPU `cut` 完全相同的
   误差测试 + 视锥剔除（后续加 HZB 两遍），通过的簇 id 原子追加到
   可见簇列表，生成 indirect draw 参数。CPU `cut` 保留作调试/验收对照。
4. **可见性缓冲**：硬件光栅先行版可直接 indirect draw 选中簇；
   软件光栅版把选中簇三角写入 64 位可见性缓冲（cluster id + triangle id），
   再按材质分桶延迟着色——与 R0 的 GBuffer 延迟管线衔接。
5. **流式**：簇按层级天然可分页，根层常驻、细层按 cut 需求加载；
   `vertex_ids` 跨层稳定 id 可作页内去重键。原型未实现，接口已预留。

## 局限与下一步

- 简化是顶点聚类，质量弱于 QEM 边折叠：细长结构、硬边、UV 接缝都会糊。
  换边折叠时保持现有接口（组进、简化三角+误差出）即可，边界锁定逻辑复用。
- 误差采样是单向、抽样的，极端情况下会低估；可加反向采样或 BVH 加速后全量。
- 构建是单线程；百万面网格需并行化（组间天然独立）并实测耗时后再定优化点。
- 无属性通道：接 glTF 后顶点需扩展为位置+法线+UV，简化时属性一并插值/锁定。

## 文件

- `src/lib.rs` — 核心：切簇、分组、简化、误差、层级构建、cut
- `src/gen.rs` — 程序化测试网格（二十面体球 / UV 球 / 立方体 / 网格平面）
- `tests/hierarchy.rs` — 集成测试：守恒、≤128、逐层递减、cut 单调/覆盖/不重叠
- `examples/demo.rs` — 层级统计 + 多距离 cut 演示
