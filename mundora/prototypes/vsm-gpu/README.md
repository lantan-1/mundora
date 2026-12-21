# vsm-gpu

多张虚拟阴影图共用一份物理页预算。这个独立 crate 只用 Rust 标准库，
提供 CPU 页管理、投影和采样参考实现，以及可通过 `vsm_gpu::WGSL` 取得的着色器。
宿主负责创建设备、上传资源和绘制阴影投射物。

```bash
cd ~/workspace/ue5-ai-toolchain/prototypes/vsm-gpu
cargo test --offline --locked
```

## 一帧示例

用一个像素请求两张图的中心页，模拟写入两种阴影深度，下一帧复用两页。

```rust
use vsm_gpu::{mark_pages, requested_pages, sample_shadow, Cache, GBuffer, ShadowMap};

let identity = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
let n = [0.0, 0.0, -1.0];
let maps = [ShadowMap { world_to_clip: identity, to_light: n, bias: 0.0 }; 2];
let g = GBuffer {
    size: [1, 1], depth: &[0.5], normals: &[n], clip_to_world: identity,
};
let mut cache = Cache::new(2, 2, 2); // 图数、总槽数、图集每行槽数
let [w, h] = cache.atlas_size();
let mut atlas = vec![1.0; (w * h) as usize];

cache.begin_frame();
let words = mark_pages(&g, &maps);
let demand = cache.process(requested_pages(&words));
assert_eq!(demand.to_render.len(), 2);
for job in &demand.to_render {
    let [x, y] = cache.origin(job.slot);
    // 此例只读取页内 (0, 0)，实际渲染要清空并绘制整个页。
    atlas[(y * w + x) as usize] = if job.page.map == 0 { 0.25 } else { 0.75 };
    cache.mark_rendered(job);
}
let world = [0.0, 0.0, 0.5];
assert_eq!(sample_shadow(&cache, &atlas, &maps, 0, world, n), 0.0);
assert_eq!(sample_shadow(&cache, &atlas, &maps, 1, world, n), 1.0);

cache.begin_frame();
let next = cache.process(requested_pages(&words));
assert_eq!(next.reusable.len(), 2);
assert!(next.to_render.is_empty());
```

## 数据与坐标

- 每图固定 mip 0，128 × 128 页，每页 128 × 128 texel，虚拟边长 16384。
  页表按图连续存储，索引为 `(map * 128 + y) * 128 + x`。
  每项一个 `u32`，bit 31 表示驻留，bit 30 表示脏，低 30 位为物理槽号。
  每图页表 64 KiB，需求位图 512 个 `u32`，共 2 KiB。
- 位图第 `i / 32` 个字的第 `i % 32` 位对应页索引 i，最低位在前。
  物理槽按行排布，图集宽高由 `Cache::atlas_size` 给出。1024 槽、32 列时，
  所有图共享 4096 × 4096 图集，单通道 32 位深度占 64 MiB。
- 输入使用有限浮点数，矩阵按列排列，矩阵左乘列向量。屏幕和阴影 UV 原点均在左上，
  像素中心加 0.5，NDC 的 Y 向上。屏幕深度范围为 `[0,1)`，清屏值 1 跳过。
  逆投影和光源投影各做一次齐次除法，跳过 w ≤ 0、光源深度超出 `[0,1]`、
  UV 超出 `[0,1)` 或世界法线与指向光源的向量点积 ≤ 0 的接收点。
  使用反向 Z 的宿主需同时转换深度、清屏约定、矩阵和比较方向。

## WGSL 接入

| 组 / 绑定 | 资源 | 宿主约定 |
|---|---|---|
| 0 / 0 | maps | 只读 storage，按图号排列的 ShadowMap，步长 80 B。矩阵占 64 B，to_light 占 12 B，bias 占 4 B |
| 0 / 1 | clip_to_world | 64 B uniform，相机逆视投影矩阵 |
| 0 / 2、3 | scene_depth、normals | 同尺寸单采样浮点纹理，分别读 R 和 XYZ，可用 R32Float 与 RGBA32Float |
| 0 / 4 | requested | 可写 storage，按图数分配，每帧先清零 |
| 1 / 0 | page_table | 只读 storage，上传完整的 `Cache::table()` |
| 1 / 1、2 | atlas、nearest_sampler | 单通道浮点图集与最近邻采样器。R16Float 可直接采样，R32Float 可显式指定不可过滤纹理与非过滤采样器 |

1. 每帧调用一次 `begin_frame()` 解锁槽位，再对移动投射物调用 `moved(&maps, old, new)`。
   输入为世界空间 AABB。分别投影新旧盒的八角，裁剪到页网格，只标脏相交的驻留页。
   投影跨 w=0 时保守覆盖全图。包围盒相同但几何或材质变化时手动调用
   `invalidate(map_id, &maps[i], bounds)`。图号和投影须稳定，重排或换光时重建缓存。
2. 绑定组 0，按 `(ceil(width/8), ceil(height/8), maps.len())` 派发 `mark_pages`。
   每个线程处理一张图的一个像素，使用 `atomicOr` 合并请求。CPU 可用同名函数生成位图。
3. 读回位图，调用 `cache.process(requested_pages(&words))`。建议整帧一次提交，
   让所有命中先受保护。新请求按输入顺序去重，缺槽时跨图淘汰最久未请求的未锁定页，
   清除旧图表项。帧内多次提交仍保留已锁定页。全部锁定时新增需求进入 `failed`。
4. 保留 `reusable`，按 `to_render` 中的槽号在图集设置 viewport 和 scissor，
   清深度后绘制投射物。确保写入在采样前完成，再对每个完成的任务调用
   `mark_rendered` 清脏并上传页表。未完成的任务保持脏状态，下次请求时重试。
   任务采用同步确认，不能跨失效操作或跨帧迟交。
5. 在着色入口调用 `sample_shadow(id, world, normal)`，使用组 0 的 maps 和组 1。
   从槽号和页内 texel 得到图集 texel 中心 UV，读取 LOD 0。
   接收深度减 bias 小于等于存储深度时返回 1，否则返回 0。
   未驻留、未完成、越界或背面统一返回 1，池不足时可能漏光。

## 与 UE5 VSM 的差距

沿用 [vsm-pages 的子系统对照](../vsm-pages/README.md) 和页表编码。两个原型独立编译。

| 子系统 | 本原型 | 集成还需处理 |
|---|---|---|
| VirtualShadowMapArray | 多图共享物理槽和全局 LRU，CPU 线性扫描选牺牲页 | GPU 页分配、需求压缩、优先级与预算，避免同步回读 |
| VirtualShadowMapCacheManager | 手动通知新旧 AABB、脏页重绘、静态跨帧复用 | 场景变化追踪、变形投射物和异步渲染完成管理 |
| VirtualShadowMapClipmap | 外部传入每图矩阵与固定光向，每图仅一层 | 可由 vsm-pages 提供方向光分级参数，另做选级、滚动复用、粗级回退和局部光投影 |
| 页标记与 Projection | 逐图遍历深度和法线，单点硬阴影比较 | 可见光筛选、Nanite 可见性接入、跨页过滤和软阴影 |

## 验证范围

`cargo test` 运行 15 个集成测试和上面的文档示例，离线覆盖跨图淘汰、帧内保护、
深度和法线小图、齐次除法、位图布局、物理槽寻址、回退、移动失效与静态复用。
四像素双图场景首帧绘制 8 页，静态帧复用 8 页，移动后只重绘新旧位置的 4 页。

着色器另用 Naga 和 Tint 校验，并通过外部 wgpu 验证程序在 Vulkan SwiftShader
软件后端运行。对 `tests/vsm.rs` 的 `two_map_fixture` 派发一个 8 × 8 工作组的两个 Z 层，
1024 个字中只有下标 128、131、385、643、897 的值为 65536，其余为零。
采样验证使用额外 compute 入口逐个调用 `sample_shadow`，10 个结果保存在
`samples_match_swiftshader_readback`。常规测试只对照已记录结果，不启动 GPU。
