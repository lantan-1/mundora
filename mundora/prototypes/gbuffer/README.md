# GBuffer 延迟光照原型

独立 Rust 库，只用标准库。运行 `cargo test --offline` 可验证打包、解码、反投影、光照与下面的示例。两个独立的 WGSL 模块由 `GEOMETRY_WGSL` 和 `LIGHTING_WGSL` 导出。Cargo 测试不需要 GPU，也不编译 WGSL。

## 一个像素的 CPU 参考

测试三角形顶点为 `(-1,-1,0.5)、(3,-1,0.5)、(-1,3,0.5)`，覆盖 1×1 视口，测试点在像素中心。当前 MVP、法线矩阵和逆 VP 均为单位阵，上一帧 MVP 额外平移 `(-0.25, -0.5, 0)`。用相同输入渲染时，可比对三张 RT 和色调映射之前的 HDR 值。

```rust
use gbuffer::{pack, unpack, shade, world_position, DirectionalLight, PointLight, Surface};

let g = pack(Surface {
    albedo: [0.2, 0.4, 0.8], roughness: 0.31, metallic: 0.7,
    normal: [0.2, -0.1, 1.0], velocity: [-0.125, 0.25], depth: 0.5,
});
let s = unpack(g).unwrap();
let inv_vp = [
    [1., 0., 0., 0.], [0., 1., 0., 0.],
    [0., 0., 1., 0.], [0., 0., 0., 1.],
];
let world = world_position([0.5, 0.5], s.depth, &inv_vp).unwrap();
let sun = DirectionalLight { direction: [0.2, 0.1, 0.95], radiance: [1.2, 0.5, 1.3] };
let points = [
    PointLight { position: [0.1, 0.3, 1.5], intensity: [1., 0., 1.] },
    PointLight { position: [-0.2, -0.4, 2.5], intensity: [0., 4., 0.] },
];
let rgb = shade(&s, world, [0., 0., 2.], sun, &points);
// 用 Vulkan 软件渲染器 llvmpipe 运行两个 pass，读回 Rgba32Float。
let reference = [0.12688106, 0.14062274, 0.42989296];
for i in 0..3 {
    assert!((rgb[i] - reference[i]).abs() < 1e-4);
}
```

## 三张颜色附件

| 位置 | wgpu 格式 | R / G | B | A |
|---|---|---|---|---|
| RT0 | `Rgba8Unorm` | 线性 albedo.rg | albedo.b | 感知粗糙度 |
| RT1 | `Rgb10a2Unorm` | 世界法线八面体坐标，映射到 `[0,1]` | 金属度 | 保留，写 0 |
| RT2 | `Rgba32Float` | 有符号 UV 速度 | `[0,1]` 设备深度 | 覆盖标记 |

- 合计 24 字节/像素，另配硬件深度附件。RT2 用浮点全精度保留远景反投影精度，代价是它占 16 字节。三张都清零，几何片元写 RT2.a = 1。CPU 对背景返回 `None`，光照片元丢弃背景，保留 HDR 清屏色。深度端点 0 和 1 都可表示几何体。
- CPU `pack` 模拟 UNORM 钳制和最近整数取整。RT1 从低位到高位依次占 10、10、10、2 位。WGSL 直接写浮点，由附件格式量化，恰好半格时硬件舍入可能差一格。法线按 L1 长度投影，负 Z 半球折叠，零分量符号取正。解码恢复单位向量。零法线回退至 +Z。测试检查量化前后的单位向量欧氏距离。
- 输入应为有限值。速度为 `previous_uv - current_uv`，左上原点，Y 向下。当前和上一帧的裁剪坐标经过透视正确插值后分别除以 w，上一帧 w 非正或过小时写零速度。反投影使用像素中心和列主序逆 VP，计算 `inv_vp × (2u−1, 1−2v, depth, 1)` 再除以 w。无效 w 的像素跳过。使用透视相机，视口覆盖整张纹理。

## 光照与数值验证

Rust 和 WGSL 的 `response` 均返回单束单位白光的 `BRDF × max(N·L, 0)`。N、V、L 是从表面向外的世界空间单位向量。视线或光线位于背面时返回零。高光采用单次散射 GGX，粗糙度 r 限制在 `[0.05,1]`，α = r²，Schlick-GGX 几何项的 k = (r+1)²/8。

- Schlick 菲涅耳使用 `F₀ = mix(0.04, albedo, metallic)`。镜面项用 F(V·H)，Lambert 漫反射乘以 `(1−metallic)(1−F(N·L))(1−F(N·V))`，近似光线穿入、穿出介质的透射损耗。全金属没有漫反射。
- 方向光输入指向光源的方向和线性辐亮度。最多累加前 64 盏点光，线性 RGB 强度除以 `max(距离², 0.01)`，距离平方 ≤ 1e−8 时跳过。输出为线性 HDR，不做曝光或截断。阴影接口 `sample_shadow` 暂时返回 1，ID 0 代表太阳，1 到 64 对应点光。
- 白炉测试对单位白色入射半球按立体角积分，覆盖三种粗糙度、三种金属度和三个视角。用 0.001 的积分容差检查反射能量上界，允许单次散射损耗。单个方向的峰值可以大于 1。离散测试不能证明所有参数都严格守恒。

## 与 UE5 桌面延迟管线的对应

按经典非 Substrate 路径作语义对照。A–C 参见 Epic 的 [Pixel Inspector](https://dev.epicgames.com/documentation/unreal-engine/pixel-inspector-in-unreal-engine?lang=en-US)，材质扩展和预计算阴影参见 [EGBufferSlot](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/RenderCore/EGBufferSlot) 和 [着色器派生配置](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/RenderCore/FShaderMaterialDerivedDefines)。实际分配会随版本、平台、静态光照和[渲染设置](https://dev.epicgames.com/documentation/unreal-engine/rendering-settings-in-the-unreal-engine?lang=en-US)改变，表中各项不保证同时存在。

| UE5 常见用途 | 本原型与差距 |
|---|---|
| GBufferA 世界法线、逐物体数据 | RT1.rg 八面体法线，省略物体标记 |
| GBufferB 金属度、高光、粗糙度、着色模型 ID 和选择性输出掩码 | RT1.b 和 RT0.a，仅一种模型，介质 F₀ 固定 0.04 |
| GBufferC 基色、AO 或间接辐照度 | RT0.rgb 无 AO 和间接光 |
| GBufferD 着色模型专用数据，如次表面、清漆 | 无对应附件 |
| GBufferE 可选预计算阴影因子 | 无烘焙阴影，实时阴影只留接口 |

UE5 的 SceneDepth 和 Velocity 有各自的资源与写入策略。本原型把设备深度副本与速度放入 RT2，保留独立深度测试。暂不覆盖贴花、材质分层、GI、灯光剔除或透明物体。

## 主引擎接入顺序

以 [engine/src/main.rs](../../engine/src/main.rs) 的前向路径为基准，以下是迁移建议，原型不修改引擎。

1. 在 `new`、`resize` 中参照 `make_hdr` 建三张同尺寸、单采样的 `RENDER_ATTACHMENT | TEXTURE_BINDING` 纹理及视图，重建光照绑定组。保留 `Depth32Float`、`hdr_view` 和原有独立提交的 shadow pass。
2. 将 `render` 的 main 不透明绘制改成 `vs_geometry / fs_geometry`，三附件关闭混合，开启深度测试和写入。复用位置、法线两个 Float32x3 顶点属性。组 0 绑定 0 的 Draw uniform 占 224 字节，当前 MVP、上一帧 MVP、模型逆转置矩阵分别位于 0、64、128，`color_rough` 位于 192，metallic 位于 208。按设备要求对齐动态偏移，首帧、切镜或新物体用当前 MVP 填历史。
3. 几何 pass 结束后，把原先直接写 HDR 的 `fs` 拆出为 `vs_full / fs_lighting`。组 0 绑定 0–2 分别读 RT0–2，使用 `textureLoad`，RT2 声明为不可过滤浮点纹理。绑定 3 的 Frame uniform 占 2160 字节，逆 VP、眼位 xyz、u32 灯数、太阳方向和辐亮度分别位于 0、64、76、80、96。点光从 112 开始，每灯两个 vec4，分别填位置和强度，w 保留。独立 pass 清 HDR 为天空色，关闭深度和混合，无顶点缓冲绘制 `draw(0..3, 0..1)`。
4. 将原 `shadow_factor` 的光源 VP、深度图和比较采样器移到光照侧，用恢复的世界位置投影。可用 `textureSampleCompareLevel` 在分支内实现 PCF。原顶灯是经验衰减，换成点光阵列后需重调强度。原漫反射只按半角菲涅耳分配能量，本实现采用双向透射。迁移时补回半球环境光、高度雾，再接原有 Bloom、曝光和色调映射。透明物体可继续走前向。
5. 目前 MVP 不带抖动。接入 [tsr-core](../tsr-core/README.md) 时，把光栅位置与速度用的两帧无抖动裁剪坐标分开，反投影仍匹配光栅矩阵。切镜清空历史，运动物体还需上一帧变换或形变数据以预测历史深度。浏览器版另同步 [engine-wasm/src/lib.rs](../../engine-wasm/src/lib.rs) 的管线和资源。
