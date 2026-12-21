# 车站粒子系统 · Rust CPU 参考与 WGSL 更新核

独立 Cargo 工作区，只用标准库，禁止 unsafe。CPU 负责发射、回收和透明排序。
旧粒子更新可选 Rust 的 `Update::apply` 或 `UPDATE_WGSL` 的 `update` 入口。
本库不创建设备，不包含绘制管线。坐标沿用车站灰盒的 Y 向上，单位为米、秒，颜色为线性 RGBA。

在本目录运行 `cargo test --locked --offline`，包含下面的示例、模拟和布局测试。
Cargo 测试无需 GPU，也不编译着色器。安装了 Naga CLI 的宿主可另运行 `naga src/update.wgsl`。

## 从一次接触事件发射火花

```rust
use particles::{Emitter, Particle, depth_indices, station};

let (mut spawn, mut params) = station::sparks();
spawn.origin = [2., 0.15, -1.];
params.dt = 1. / 60.;
let mut emitter = Emitter::new(spawn, 42);
let mut slots = vec![Particle::default(); 128];
assert_eq!(emitter.step(&mut slots, &params, 48), 48);
for _ in 0..12 {
    emitter.step(&mut slots, &params, 0);
}
let indices = depth_indices(&slots, [0., 1.6, 3.], [0., 0., -1.]);
assert_eq!(indices.len(), 48);
let bytes: Vec<u8> = slots.iter().flat_map(Particle::to_le_bytes).collect();
assert_eq!(bytes.len(), 128 * 64);
```

每个发射器使用独立的固定容量槽池。宿主累积帧时间，按固定步长调用 `step`，
把爆发数只传给事件所在的那一步。参数应为有限值，时间步、发射速率、阻力和形状尺寸非负，
寿命下界为正，各范围从小到大。默认步长为 1/60 秒。

1. 先更新存活槽。年龄达到或超过寿命就钳到寿命，停止运动。空槽全零，存活条件为 `age < lifetime`。
2. 计算每步 `rate * dt`，以 f64 累积小数，取整数部分加当步爆发数。按槽号递增填入空槽，可复用当步死亡槽。
   新生粒子年龄为零，采用曲线首键。满池时丢弃放不下的整数份额，不预支随机数。返回值是实际出生数。
3. `dt = 0` 时只响应爆发。每个发射器单独保存 SplitMix64 状态。相同构建、种子、容量、参数和调用序列可重放。
   球体和圆锥采样含超越函数，浮点运算在不同设备上可能有舍入差异，跨后端比较应使用容差。

## 车站示例参数

[station.rs](src/station.rs) 的函数均返回 `(Spawn, Update)`。下表给出起调值，尺寸是精灵全宽的三个键。
蒸汽和火花的原点由宿主跟随阀门或接触点设置。雨雪盒中心默认在 (0, 8, 0)，半尺寸为 (10, 0.25, 5)。

| 调用 | 形状与发射 | 寿命 s | 初始速度下界 → 上界 m/s | 尺寸 m | 加速度 Y / 阻力 / 湍流 | 地面 |
|---|---|---|---|---|---|---|
| `station::steam()` | 球半径 0.12，每秒 30 | 2–3 | (−0.15,0.6,−0.15) → (0.15,1.2,0.15) | 0.1 / 0.55 / 1 | +0.6 / 0.8 / 0.7 | 关闭 |
| `station::sparks()` | 锥半径 0.05、高 0.1，每事件 48 | 0.4–1 | (−2,1,−2) → (2,4,2) | 0.04 / 0.025 / 0 | −9.81 / 0.3 / 0 | 恢复系数 0.45 |
| `station::rain()` | 盒，每秒 1200 | 0.6–0.7 | (0,−11,0) → (1,−9,0) | 0.015 / 0.015 / 0 | −9.81 / 0 / 0 | 不反弹 |
| `station::snow()` | 盒，每秒 120 | 7–9 | (−0.2,−1.2,−0.2) → (0.2,−0.8,0.2) | 0.025 / 0.05 / 0 | −1 / 1 / 0.8 | 不反弹 |

雨雪触地后钳制高度，寿命到期才回收。单个无限平面无法表达站台与轨道的高差。
室外发射盒需要宿主避开顶棚。雨丝沿速度拉伸、蒸汽软边和火花加色混合均交给渲染器。

## 更新公式与缓冲区

CPU 与 WGSL 使用相同的 f32 运算顺序。对未到期的粒子，以新年龄和旧位置采样简化周期噪声。

```text
q = position.yzx * frequency + (phase + age) * (1, 1.37, 1.73)
t = 4 * abs(fract(q) - 0.5) - 1
a = gravity + turbulence * (t * (1.5 - 0.5 * t * t))
velocity = (velocity + a * dt) / (1 + drag * dt)
position = position + velocity * dt
```

这里的 `fract(q) = q - floor(q)`。恢复系数小于零时禁用碰撞，启用时取 0 到 1。
若中心到达或低于 `ground_y`，将 Y 钳到平面，仅对向下的速度执行 `vy *= -restitution`。
最后以 `age / lifetime` 在 0、0.5、1 三个键上分段线性插值，越界采样取端点，RGB 允许 HDR。

两种结构均为 `repr(C, align(16))`，提供小端 `to_le_bytes()`，偏移和长度均以字节计。
[update.wgsl](src/update.wgsl) 绑定在 group 0。

| binding | 类型和长度 | 偏移与字段 |
|---|---|---|
| 0 | 读写 storage，`array<Particle>`，步幅 64 | 0 position.xyz，12 age，16 velocity.xyz，28 lifetime，32 color.rgba，48 size，52 phase，56 reserved.xy |
| 1 | uniform，`Update`，96 | 0 gravity.xyz，12 drag，16 turbulence，20 frequency，24 ground_y，28 restitution，32 sizes.xyz，44 dt，48 / 64 / 80 三个 RGBA 键 |

## 主引擎接入建议

1. 在 [engine/src/main.rs](../../engine/src/main.rs) 的设备初始化阶段为每池分配 `64 * capacity` 字节的 storage，
   清零并绑定精确范围。创建更新管线，每步写入 96 字节 uniform。对非空池派发
   `(capacity.div_ceil(WORKGROUP_SIZE), 1, 1)`，工作组宽度 64，末组依靠 `arrayLength` 跳过越界线程。
2. **CPU 路径**直接调用 `step`。**GPU 对照路径**先派发更新，复制 storage 到暂存缓冲，映射后用
   `Particle::from_le_bytes` 按 64 字节读回，再调用 `emit` 并上传新生槽。两个路径每步只更新一次。
   读回用于验证，会造成同步等待。高吞吐实现还需把空闲列表、发射、存活压缩和排序迁到 GPU。
3. `depth_indices` 以 `dot(position - eye, forward)` 降序返回存活槽号，同深度按槽号升序。
   forward 指向相机前方。排序不做视锥剔除，不移动槽，耗时 O(容量 + 存活数 × log 存活数)。
   多池相互穿插时需跨池合并深度顺序。上传 u32 槽号供实例着色器查表，在不透明绘制后、Bloom 前绘制到
   `hdr_view`，复用深度测试并关闭深度写入。普通透明用直通 Alpha，纯加色火花可跳过排序。

## 与 Niagara 的游戏层对应

按 Epic 的 [Emitter Update](https://dev.epicgames.com/documentation/en-us/unreal-engine/emitter-update-group-reference-for-niagara-effects-in-unreal-engine)
和 [Particle Update](https://dev.epicgames.com/documentation/en-us/unreal-engine/particle-update-group-reference-for-niagara-effects-in-unreal-engine)
模块职责对照。本原型使用自定义参数和积分公式，未与 UE5 逐帧比对。

| Niagara 需求 | 本原型覆盖 | 仍有差距 |
|---|---|---|
| Spawn Rate、Spawn Burst Instantaneous | 连续速率和事件爆发叠加 | 循环、延迟与事件时间表由宿主控制 |
| 初始化位置、寿命、速度 | 点、实体球、轴对齐盒、沿 +Y 的实体圆锥，体积均匀采样。寿命与各速度分量独立均匀分布 | 形状仅影响出生位置，未实现骨骼、网格表面和样条采样 |
| Gravity、Drag、Curl Noise Force、Collision | 半隐式更新、平滑周期扰动、平面反弹 | 无旋度噪声场、场景深度、距离场和连续碰撞 |
| 颜色、精灵大小、渲染 | 三键曲线、透明实例索引 | 无曲线编辑器、材质、精灵绘制、Ribbon、Mesh Renderer |
| GPU 模拟 | 每槽一个线程，就地更新 | 无 Niagara 图编译、数据接口、GPU 事件或间接绘制，未测百万粒子吞吐 |
