# 空间音频 CPU 参考

独立 Rust 工作区，仅使用标准库，禁止 unsafe。项目提供离线列车进站场景和可逐块调用的立体声混音器。
在 `prototypes/audio/` 下执行以下命令，无需声卡、音频素材或网络。

```sh
cargo test --offline --locked
cargo run --offline --locked --release
```

两条命令都会生成或覆盖本工程的 `target/train_arrival.wav`。默认输出为 8 秒、48 kHz、双声道、
16 位小端 PCM，共 384000 帧。程序重新打开文件，检查格式和帧数，逐声道打印峰值和均方根振幅
（RMS）。任一声道 RMS 不超过 0.001 或峰值达到 PCM 正满幅即报错。测试还检查三条独立音轨的
起止时间、左右声道能量变化、128 个同相信号叠加时的限幅、遮挡滤波和混响尾音。

## 如何试听和调参

| 默认时间 | 可听事件 | 生成方式与参数 |
| --- | --- | --- |
| 0 至 5.5 秒 | 列车从左侧进站，短暂经过柱子后方，停在右前方 | `Train::approach_mps` 和 `stop_s` 决定匀减速轨迹。固定种子的噪声经带通处理，带宽和包络随剩余速度比例下降 |
| 约 2 至 5.5 秒 | 刹车声先增强，停车前淡出 | 高频摩擦噪声叠加降调振荡器、颤音和二次谐波，`brake_hz` 控制基频 |
| 5.72 和 6.08 秒 | 左前方站台扬声器依次发出两音 | `notes_hz` 指定频率，叠加非整数泛音，9 毫秒起音后指数衰减 |

在 `src/main.rs` 中修改 `Train::default()` 的参数即可重新渲染。`Train::synthesize` 返回
`wind`、`brake`、`chime` 三路单声道浮点数据。`Train::render` 将前两路绑定到列车，
末路绑定到固定扬声器，按 128 帧一块推进。使用相同种子可复现实验。

## 游戏层接入

下面的示例让一个右侧声源播放三个样本，作为文档测试运行。

```rust
use audio::{Listener, Mixer, Source, Voice};

let clip = [0.25, -0.25, 0.0];
let src = Source { position: [1.0, 0.0, 0.0], ..Source::default() };
let mut voices = [Voice::new(src, &clip, 48_000)];
let mut mixer = Mixer::new(48_000);
mixer.master_gain = 0.5;
let mut block = [[0.0; 2]; 128];
mixer.render(Listener::default(), &mut voices, &[], &[], &mut block);
assert_eq!(block[0], [0.0, 0.125]);
assert!(voices[0].finished());
```

1. 游戏线程从相机和实体获取世界位置、速度和相机右向量。约定 Y 向上，默认右方为 +X，
   使用米、秒、米每秒和 Hz。静态遮挡物和混响区用世界空间 AABB，按轴保证 min ≤ max。
   所有输入取有限值，采样率、停车时间为正，衰减半径满足 `0 < near < far`。
2. 在加载阶段用 `wav::read` 解码或生成素材。WAV 支持单声道和交错立体声 PCM16，
   解析 RIFF 分块及奇数长度填充。空间声源需要单声道，立体声素材可先逐帧求左右平均值。
3. 让素材在播放期保持有效。每个声源保留一个 `Voice`，每块更新 `voice.source` 和听者快照。
   `Mixer::render` 覆写传入的左右声道帧，跨块保留重采样游标、低通和混响状态。
   回收已结束的声源后继续渲染空声源列表即可保留尾音。
4. 将 `block.as_flattened()` 交给宿主音频设备或 `wav::write`。本工程未接主引擎，
   实时接入还需设备回调、游戏线程到音频线程的快照传递和播放生命周期管理。
   文件读写和整段合成应放在音频回调之外。

## 数值约定

- 距离为 d，内外半径为 a、b。内圈增益为 1，外圈及以外为 0。令 `t = (d-a)/(b-a)`，
  线性增益为 `1-t`，对数增益为 `ln(b/d)/ln(b/a)`。反平方直接作用于振幅，取
  `(a/d)²`，在衰减区间最后 10% 再线性淡出，避免远端跳变。
- 听者指向声源的单位向量与听者单位右向量点乘得到 p。左右增益为
  `cos((p+1)π/4)`、`sin((p+1)π/4)`，平方和为 1。位置重合时居中且无频移。
  同方向的径向速度代入 `(343 + v_listener)/(343 + v_source)`，两项分别保底 1，
  频率比限制在 0.5 至 2，乘素材与输出采样率之比后驱动线性插值重采样。
- 沿听者到声源的有限线段做逐轴求交，擦边算命中。各障碍的透射率相乘，取最低截止频率。
  一阶低通按 `y += α(x-y)` 更新，`α = 1-exp(-2πf/fs)`，无阻挡时为 1。
  声源增益、声像对应的左右系数、频率比和低通系数在相邻块间插值。
- 听者进入混响盒后，权重随到最近面的距离从 0 增至 1，宽度由 `fade_m` 控制。
  宽度为零时立即生效。湿声权重和不足 1 的部分保留干声，超过 1 时归一化。
  RT60 按权重求平均，表示尾音衰减 60 dB 所需秒数。四路反馈梳状滤波器分配到左右声道。
- 累加所有声源、混合干湿声、应用主增益，最后逐声道软削波。绝对振幅不超过 0.8 时保持线性，
  其余平滑趋近满幅。限幅依据离散样本，未做过采样真峰值检测。

## 与 UE5 的对应和差距

| Epic 参考 | 本工程入口 | 尚缺能力或差异 |
| --- | --- | --- |
| [MetaSounds](https://dev.epicgames.com/documentation/en-us/unreal-engine/metasounds-in-unreal-engine) | `train::Train` 的参数、振荡器、滤波和包络 | 固定 Rust 合成流程，无可编辑节点图、图编译或运行时触发调度 |
| [Sound Attenuation](https://dev.epicgames.com/documentation/en-us/unreal-engine/sound-attenuation-in-unreal-engine) | `Source::spatialize` 输出左右增益、频率比和遮挡低通系数 | 仅球形距离模型、立体声声像和直线盒体检测，无 HRTF、复杂碰撞或绕射 |
| [Audio Volumes](https://dev.epicgames.com/documentation/en-us/unreal-engine/audio-volumes-in-unreal-engine) | `blend_zones` 与 `Mixer` 产生空间过渡和混响尾音 | 重叠区使用距离加权，未实现 UE 的优先级选择、按时长过渡和混响预设 |
| [Audio Mixer](https://dev.epicgames.com/documentation/en-us/unreal-engine/audio-mixer-overview-in-unreal-engine) | `Voice` 和 `Mixer::render` 完成单线程分块混音 | 无设备后端、流式解码、子混音图或并发声源调度，线性重采样未做抗混叠 |

测试依据解析值和合成波形，未与 UE5 做逐样本比对或听感评测。
