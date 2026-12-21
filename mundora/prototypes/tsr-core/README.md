# tsr-core

纯 Rust 标准库的 TSR 单像素 CPU 参考实现。渲染器提供当前帧样本和历史纹理，本库计算抖动、历史采样位置、历史权重与输出颜色。可独立运行 `cargo test --offline`，下面的示例也参与测试。

## 两帧示例

用 2×2 历史缓冲演示一次相机平移。当前左上像素在上一帧位于右上，历史深度应与**上一帧预测深度**比较。示例用最近点读取历史，真实渲染器可为颜色使用更好的滤波。

```rust
use tsr_core::{reproject, BlendSettings, Mat4};

let identity: Mat4 = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];
let settings = BlendSettings::default();
let size = [2, 2];
let background = settings.resolve_pixel(&[[0.; 3]; 9], 0.1, None, size);
let mut history = [background.next; 4];
history[1] = settings.resolve_pixel(&[[0.4; 3]; 9], 0.5, None, size).next;

let mut prev = identity;
prev[0][3] = 1.0;
prev[2][3] = 0.25;
let previous = reproject([0.25, 0.25], 0.25, &prev, &identity).map(|hit| {
    let [x, y] = hit.uv.map(|u| ((u * 2.0) as usize).min(1));
    (hit, history[2 * y + x])
});
let mut patch = [[0.5; 3]; 9];
patch[5] = [0.4; 3];
let result = settings.resolve_pixel(&patch, 0.25, previous, size);
assert!((result.history_weight - 0.4).abs() < 1e-6);
assert!((result.next.color[0] - 0.46).abs() < 1e-6);
assert_eq!(result.next.samples, 2);
assert_eq!(result.next.depth, 0.25);
```

## 坐标和算法

- `halton_2_3(frame)` 从帧号 0 开始，取 Halton(2, 3) 的第 `frame % 32 + 1` 项。`jitter_pixels` 减去 0.5，得到以输入像素中心为原点的采样偏移。`jitter_uv` 分别除以内渲宽、高，任意维度为零返回 `None`。
- UV 左上为原点，向右、向下为正，像素中心为 `(xy + 0.5) / size`。矩阵按行存放，乘列向量。深度为 [0, 1] 设备深度，可用反向 Z。使用去抖动的矩阵和对应的采样坐标。
- `reproject` 计算 `prevVP × invCurrentVP × [2u−1, 1−2v, depth, 1]`，保留齐次坐标到最后再除以 w。历史 UV 为 `[(x/w+1)/2, (1−y/w)/2]`，预测深度为 `z/w`。屏外、深度越界、无效或非正 w 返回 `None`。运动矢量为历史 UV 减当前 UV。
- `resolve_pixel` 接收按行排列的 3×3 当前帧线性 RGB，索引 4 是待混合的中心样本。调用方负责边界复制、提供有限值并统一曝光。历史颜色逐通道钳制到这九点的最小值和最大值之间，保留 HDR 范围。这是简化的 AABB 钳制，没有计算均值或方差。
- 先比较原始历史与当前中心的 Rec. 709 亮度，再钳制。默认绝对亮度差超过 0.2 或历史深度与预测深度之差超过 0.01 时丢弃历史。无历史、拒绝或镜头切换时直接输出当前色，样本数重置为 1。镜头切换由调用方传入 `None`。
- 有效历史连续累积 n 帧，运动长度为 m 个输出像素时，默认历史权重为 `min(n/(n+1), 0.95) / (1+m/4)`。静止时先做累计平均，再保留 5% 新样本，运动 4 像素时历史权重减半。输出为 `current + weight × (clamped_history − current)`。这些阈值是原型参数，可通过 `BlendSettings` 调整。

## 与 UE5 TSR 的差距

对照 [Epic 的 TSR 技术说明](https://dev.epicgames.com/documentation/en-us/unreal-engine/temporal-super-resolution-in-unreal-engine)，本库只覆盖时域重建的逐像素运算，尚未实现整帧空间重建与 GPU 调度。

| 环节 | UE5 TSR | 本原型的限制 |
|---|---|---|
| 历史重建 | 支持高于输出分辨率的历史和降采样 | 调用方提供当前中心样本和已取回的历史，库内不分配纹理 |
| 遮挡变化 | 结合深度和速度分析视差及新显露区域 | 单点设备深度差，远近精度不均，薄物体边缘易误判 |
| 运动 | 依赖几何体提供正确速度 | 相机矩阵只能追踪世界位置固定的点，无法还原蒙皮、形变或独立运动 |
| 着色变化 | 有着色拒绝、闪烁分析等专门处理 | 固定亮度阈值与 RGB 包围盒可能漏掉等亮度变色，或过度拒绝高光历史 |

## GPU 接入建议

1. **输入与抖动**。例如以 1280×720 内渲、1920×1080 输出。每帧将采样偏移 J 施加到投影，若 J 表示采样点相对像素中心的 UV 偏移，投影几何的 NDC 平移为 `(-2J.x, +2J.y)`。GBuffer 阶段输出设备深度、法线、速度缓冲（如 RG16F），光照后提供线性 HDR 场景色。法线可用于额外的边缘拒绝。
2. **重投影**。以无抖动输出 UV 调度计算着色器，在当前输入纹理的 `uv − J` 附近重建中心颜色、深度和 3×3 邻域。静态几何可走矩阵路径。运动物体用前后帧变换和顶点形变生成去抖动的完整速度，令 `history_uv = uv + motion_uv`，不要重复叠加相机运动。运动物体还需提供对应点的上一帧预测深度，二维速度本身无法恢复它。
3. **取样和混合**。历史按输出分辨率双缓冲，分别保存颜色、深度和样本数。颜色可双线性取样，深度和计数先用最近点，避免跨边缘混合。曝光变化时把历史转换到当前曝光空间。用上述规则拒绝、钳制、混合，将 `next` 写到另一组纹理，帧末交换。首帧、切镜和历史尺寸改变时清空有效性。
4. **验证**。输出运动方向、预测深度误差和历史权重调试图。用静止细线、横移遮挡边缘和突变光源逐像素比对 CPU 与 GPU，再评估整帧清晰度、闪烁和拖影。
