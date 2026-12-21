# nanite-gpu

独立 Rust 库，用标准库把 [nanite-clusters](../nanite-clusters/README.md) 的层级摊平。
每帧由 WGSL 逐簇执行 LOD cut、视锥剔除和法线锥剔除，输出可见簇 ID。
CPU 参考实现读相同的记录。库不创建设备，不依赖上游 crate、图形 API 或序列化库。

```bash
cd ~/workspace/ue5-ai-toolchain/prototypes/nanite-gpu
cargo test --offline --locked
```

## 从层级打包

下面的适配函数放在同时引用两个 crate 的调用方。按原始顺序传入所有层级，
使记录下标等于上游的 `Cluster.id`。无需复制 DAG 的父子边。

```rust
use nanite_clusters::{BoundingSphere, ClusterHierarchy};
use nanite_gpu::{ClusterInput, GpuBuffers, PackError};

fn pack(h: &ClusterHierarchy) -> Result<GpuBuffers, PackError> {
    let sphere = |s: BoundingSphere| {
        let [x, y, z] = s.center;
        [x, y, z, s.radius]
    };
    GpuBuffers::flatten(h.clusters.iter().map(|c| ClusterInput {
        vertices: &c.vertices,
        triangles: &c.triangles,
        bounds: sphere(c.bounds),
        error_bounds: sphere(c.error_bounds),
        parent_error_bounds: sphere(c.parent_error_bounds),
        error: c.error,
        parent_error: c.parent_error,
    }))
}
```

`GpuBuffers` 提供 `cluster_bytes()`、`vertex_bytes()`、`index_bytes()`，均为小端。
顶点池每项为 `[x, y, z, 1]`，步长 16 字节。索引池每项为局部 `u32`，步长 4 字节。
偏移和计数均以元素为单位。打包检查局部索引及 u32 范围，假设输入几何有限、球正确包围几何、
半径和误差非负。根的父误差允许为正无穷。

## 80 字节记录

Rust 对齐值必须是 2 的幂。这里用 `#[repr(C, align(16))]`，与 WGSL 的 `vec4<f32>`
对齐一致。`GpuCluster` 大小和数组步长均为 80 字节。逐字段序列化，无隐式填充或 unsafe。

| 字节偏移 | 字段 | 格式与用途 |
|---:|---|---|
| 0 | bounds | xyzr，几何包围球 |
| 16 | error_bounds | xyzr，本组误差球 |
| 32 | parent_error_bounds | xyzr，父组误差球 |
| 48 / 52 | error / parent_error | 两个 f32，WGSL 用 u32 读取父误差位模式，先识别根 0x7f800000 再转换有限值 |
| 56 / 60 | vertex_offset / vertex_count | 两个 u32 |
| 64 / 68 | index_offset / index_count | 两个 u32，索引数为三角形数的三倍 |
| 72 / 76 | cone_axis / cone_cutoff | snorm8x4 打包轴，低三字节为 xyz，另一个 f32 存半角正弦 |

## CPU 与 WGSL 的共同判定

1. **Cut** 使用 `View::new(camera, fov_y_radians, screen_height_px)`，默认阈值 1 px。
   输入正屏高、有效垂直视场角及有限非负阈值。对每个误差取对应球的最近距离
   `d = max(length(camera - center) - radius, 1e-4)`。投影值为
   `e * screen_height_px / (2 * d * max(tan(fov_y / 2), 1e-6))`。
   保留 `project(error) <= threshold_px < project(parent_error)`。根跳过父项。
   父的本组球等于子的父组球，两侧恰好在等号处切换。用各自的几何球会破坏互补关系。
2. **视锥** 使用同一空间内六个朝内的单位平面 `[nx, ny, nz, d]`。
   任一平面满足 `dot(n, center) + d < -radius` 即排除，相切保留。默认全零平面不剔除。
3. **单面法线锥** 用绕序叉积得到各面单位法线，平均方向量化后重新解码并归一化，
   再取最大偏角的正弦并留出舍入余量。令 `v = center - camera`，
   仅当 `dot(axis, v) > cone_cutoff * length(v) + radius` 才剔除。
   半径项覆盖球内不同观察方向。退化面、轴不确定或法线跨度超出可用半球时禁用。
   双面材质应将记录的 `cone_axis` 置零。镜像、非均匀缩放和变形需额外处理绕序与包围体。

## 每帧集成

`CULL_WGSL` 由 `include_str!("cull.wgsl")` 引入 [独立着色器](src/cull.wgsl)，入口为 `main`。
绑定组 0 如下。

| binding | 类型 | 绑定范围 |
|---:|---|---|
| 0 | storage，只读 | 精确绑定 N × 80 字节，着色器通过 arrayLength 取 N |
| 1 | uniform | `View::to_le_bytes()` 共 128 字节，0 相机、12 阈值、16 屏高、20 半角正切、24 补齐、32 起六个 vec4 平面 |
| 2 | storage，读写 | 至少 4 × (N + 1) 字节，首个 u32 为原子计数，随后为 N 个 u32 ID |

1. 导入时打包并上传三个池。每帧更新视图，调度前清零输出计数。N 为零时直接跳过调度。
2. 一维调度 `(N.div_ceil(WORKGROUP_SIZE), 1, 1)`，每组 64 线程，每线程处理一簇。
   尾部线程提前退出，输出容量不足时整批跳过。大场景需按设备绑定和调度上限分批，合并时加回批次基址。
3. 在后续 pass 读取计数及对应前缀。原子追加顺序不固定，调试时排序后与
   `visible_indices(&buffers.clusters, &view)` 比较。跨设备浮点舍入可能影响极接近阈值的样本。
4. 后续可用第二个 compute pass 将 ID 转成 indexed indirect 参数，分别取
   `index_count`、`first_index = index_offset`、`base_vertex = vertex_offset`。
   检查 base_vertex 能装入有符号 i32。当前只生成 ID 列表。

## 对照 UE5 Nanite CullRaster 的两遍 HZB

依据 Epic 的 [SIGGRAPH 2021 Nanite 讲义，第 75–77 页](https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf#page=75)。
HZB 是分层深度缓冲。两遍的关键是为上一帧被挡住、本帧新露出的几何保留重测机会。

| 阶段 | Nanite 公开方案 | 本版差距及接入顺序 |
|---|---|---|
| Main | 以上一帧变换和上一帧 HZB 测遮挡，用当前视图光栅化通过的几何 | 当前全量扫描常驻簇。先增加历史变换和 HZB 采样，将疑似遮挡者写入待复测队列。无历史或切镜时跳过历史遮挡 |
| 构建 HZB | 从主遍光栅深度建立本帧深度金字塔 | 先接光栅和深度输出，再逐级保留最远深度，普通 Z 取 max，反向 Z 取 min |
| Post | 用当前变换和新 HZB 复测待定项，补画新可见部分 | 增加第二次调度与补绘，保留主遍结果，完成后更新供下一帧使用的深度历史 |

当前无实例与层级遍历、流式驻留、软硬件光栅分流、可见性缓冲或材质分桶。法线锥是此原型的单面几何优化。

## 验证范围

`cargo test` 使用标准库，覆盖字段偏移与字节往返、池偏移、WGSL 声明、投影边界、
六个平面、法线锥和跨工作组构造数据。67 簇用例保留了排序后的着色器回读值。
常规单测无需 GPU，不会启动图形后端。

另在工程外用 Tint 编译 WGSL，并用 wgpu 和 Vulkan llvmpipe 软件适配器回读验证。
构造用例及上游 `gen::icosphere(1.0, 4)` 共 48 次调度均与 CPU 匹配。
球体共 5120 个三角形、78 簇，分别在 Z 轴距离 0、1.5、2、3、5、10、20、50、200、1000 测试。
关闭锥和视锥时对照上游 `cut`，打开锥及一个裁剪平面时对照本库。未测实体 GPU 性能。
