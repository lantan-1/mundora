# 骨骼动画 CPU 参考

独立 Rust 库，仅用标准库，禁止 unsafe。在本目录执行 `cargo test --offline --locked`。
示例也随测试执行。库只接收内存数据，未连接引擎、资源解析器或 GPU。

## 从速度到顶点

用单关节在半秒内的位移代表三个动作的差别，便于手算。采样速度 4 m/s 落在
walk 和 run 的正中间，两段位移分别为 1 和 3 米，顶点的 X 坐标从 1 变为 3。
实际角色可把这些轨道换成髋部和四肢的运动，角色整体位移由宿主单独处理。

```rust
use animation::*;

fn stride(distance: f32) -> Result<Clip> {
    let translation = Track::new(
        vec![(0.0, [0.0; 3]), (0.5, [distance, 0.0, 0.0]), (1.0, [0.0; 3])],
        Interpolation::Linear,
    )?;
    let joint = JointTrack { translation: Some(translation), ..JointTrack::default() };
    Clip::new(1.0, Playback::Loop, vec![joint])
}

let rig = Skeleton::new(vec![None], vec![Trs::default()])?;
let (idle, walk, run) = (stride(0.0)?, stride(1.0)?, stride(3.0)?);
let space = BlendSpace1D::new(vec![(0.0, &idle), (2.0, &walk), (6.0, &run)])?;
let states = vec![
    State { name: "idle", motion: Motion::Clip(&idle) },
    State { name: "locomotion", motion: Motion::BlendSpace(space) },
];
let edges = vec![
    Transition { from: 0, to: 1, when: Condition::SpeedAtLeast(0.2), duration: 0.25 },
    Transition { from: 1, to: 0, when: Condition::SpeedBelow(0.1), duration: 0.15 },
];
let mut player = StateMachine::new(states, edges, 0)?;
let pose = player.tick(rig.rest(), 4.0, 0.5)?;
let palette = rig.skin_matrices(&pose)?;
let p = skin_vertex([1.0, 0.0, 0.0], &[(0, 1.0)], &palette)?;
assert_eq!(p, [3.0, 0.0, 0.0]);
# Ok::<(), &'static str>(())
```

## 求值约定

- 使用 f32、秒、米、右手系和 Y 向上。输入使用有限值。关节按父先子后排列，
  根的父索引是 None。骨架、姿势、轨道和遮罩共享关节顺序，调用方保证同名骨骼对齐。
- 每个关节的平移、旋转、缩放独立采样。关键帧时间非负且严格递增，二分查找区间。
  STEP 在键时刻切换。LINEAR 对向量线性插值，对 xyzw 单位四元数做最短弧 slerp，
  近重合时改用归一化线性插值。缺通道沿用局部静止值，轨道外保持端点。
  Once 钳制到首尾，Loop 按时长取欧几里得余数，整周期回到零。零时长固定采样零秒。
- `crossfade` 混合两段已采样姿势。`additive` 将层相对参考姿势的平移差、缩放差
  乘权后加到基础姿势，旋转用 `base * slerp(I, inverse(reference) * layer, w)`。
  两者的局部权重均为全局权重乘逐骨遮罩，各输入在 [0, 1]。遮罩为 None 时全开。
  遮罩为零的子骨仍会继承父骨的世界运动。
- `BlendSpace1D` 按速度查相邻样本，区间外取端点。各片段共享经过秒数，独立循环。
  `tick` 在帧首按声明顺序选择首条满足条件的边，每帧最多切换一次。过渡不可中断，
  源继续播放，目标从零开始，两者都推进 dt。线性淡入结束后保留目标已播放时间。
  零时长立即切换。速度阈值可分别设置来避免临界点反复切换。
- 矩阵按行存储，点为行向量，局部矩阵为 `S * R * T`，世界矩阵为 `local * parent_world`。
  `Skeleton::new` 从静止姿势推导逆绑定矩阵，绑定缩放不能为零。
  按矩阵连乘保留非均匀缩放产生的剪切。每骨蒙皮矩阵为 `inverse_bind * world`。
  `skin_vertex` 计算各骨变换后的位置加权平均，忽略零权重，拒绝负值及零总权重。

## 与 UE5 游戏层的对应关系

| 参考 | 本库的运行时入口 | 尚缺能力 |
| --- | --- | --- |
| [AnimBlueprint 状态机](https://dev.epicgames.com/documentation/en-us/unreal-engine/state-machines-in-unreal-engine) | 每角色持有一个 StateMachine，宿主传入水平速度和帧时长，输出局部 Pose。可直接将 idle、walk、run 设为三个状态，见 tests/locomotion.rs | 无蓝图图表、任意条件表达式、过渡中断、通知、蒙太奇或根运动提取 |
| [Blend Space](https://dev.epicgames.com/documentation/en-us/unreal-engine/blend-spaces-in-unreal-engine) | 一个状态也可连续混合三个速度样本，再在输出上叠加带遮罩的上身动作 | 无二维空间、同步标记、步态相位匹配或网格空间加法 |
| [Control Rig](https://dev.epicgames.com/documentation/en-us/unreal-engine/control-rig-in-unreal-engine) | 预留的处理位置在姿势混合之后、蒙皮之前。可读取 world_matrices 求目标，再把修改写回局部 Trs | 未实现控制器、约束图、IK 求解或编辑器 |

这是逐帧分配姿势和矩阵的单线程参考实现。CPU 蒙皮仅处理位置，未处理法线、切线、
LOD 或 GPU 上传。数值测试使用手算结果，未与 UE5 做逐帧比对。

## glTF 2.0 接入点

相邻的 `../gltf-import` 已将静态顶点烘焙到世界空间。后续应在烘焙前保留原始
POSITION、节点局部变换及层级。按照 [Khronos 规范的 skins、animations 和附录 C](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html) 转换。

1. 遍历关节和必要的祖先节点，保留非关节中间节点。构建节点编号到骨架下标的映射，
   按父先子后排布局部 TRS。节点给出 matrix 时先分解。不要假定 skin.joints 已按层级排序。
2. 按 skin.joints 对应顺序读取 inverseBindMatrices，再重排到骨架顺序。
   glTF 列向量矩阵在本库使用其转置，原始列主序的每连续四个数可直接作为 Mat4 的一行。
   属性缺失时按规范填单位矩阵，辅助节点也填单位矩阵，调用 `Skeleton::with_inverse_bind`。
3. 将 JOINTS_n 的值先映射到 skin.joints 中的节点，再查骨架下标。将 WEIGHTS_n
   解码成浮点权重，合并各组后送入 `skin_vertex`。骨骼世界矩阵已包含祖先变换，
   不再给蒙皮结果重复乘网格节点的世界矩阵。外部角色放置变换只应用一次。
4. 每个 animation 建一个 Clip。按 channel 的目标节点和 path 填 JointTrack，
   将 sampler 的 input 秒数与 output 配对，旋转调用 `Quat::from_xyzw`。
   时长取所有轨道末键的最大值。支持 STEP 和 LINEAR。CUBICSPLINE 需要先重采样
   或另加插值实现，形变权重需独立管线。播放模式由宿主指定。
