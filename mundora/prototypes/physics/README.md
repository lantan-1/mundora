# 游戏物理 CPU 参考实现

独立 Rust 库，只用标准库，禁止 unsafe。无渲染、资源加载或 UE 运行时依赖。
在 `prototypes/physics/` 运行 `cargo test --offline --locked`。下面的示例也由 Cargo 测试。

## 车站场景接入

坐标与 `engine/src/main.rs` 的灰盒一致，Y 向上。长度用米，时间用秒，质量用千克。
规格输入为 f32，内部计算为 f64。每次 `tick` 或 `step_boxes` 推进 1/120 秒。
宿主累积帧时间，每够一个 `DT` 就执行一次物理更新，余量留给下一帧。
跳跃按下事件保留到第一个物理步并只消费一次，移动输入可连续复用。

```rust
use physics::{actor_box, to_engine, Character, Ray, Scene, Vec3, DT};

// spec/station_demo.yaml 中的 platform_floor 与 player.spawn.position
let floor = actor_box("static_mesh", [0.0, 0.0, -0.1], [60.0, 12.0, 0.2], true).unwrap();
let scene = Scene { boxes: &[floor], planes: &[] };
let mut player = Character::new(to_engine([-18.0, 0.0, 0.0]));
let mut remaining = 1.0 / 60.0;
while remaining >= DT {
    player.tick(&scene, Vec3::X * 3.0, false);
    remaining -= DT;
}
assert!(player.grounded);
assert!((player.capsule.feet().x + 17.95).abs() < 1e-7);
let ray = Ray::new(player.capsule.center, -Vec3::Y, 2.0);
assert!((ray.cast_box(floor).unwrap().distance - 0.9).abs() < 1e-7);
```

宿主负责解析 YAML。遍历 `spec.actors`，调用
`actor_box(&a.kind, a.position, a.scale, a.solid)`，保留返回值与 actor id 的对应关系。
下表遵循当前灰盒的约定，真实网格需另给局部碰撞尺寸和中心偏移。

| 规格字段或类型 | 物理表示与更新 |
| --- | --- |
| `solid: false` 或省略 | 宿主将缺省值设为 false，映射返回 None。需要交互的非实体可另建仅查询列表 |
| `solid: true` 的静态网格 | 中心从 (x,y,z) 转为 (x,z,−y)，半尺寸为 abs(sx,sz,sy)/2，缺省 scale 为 [1,1,1] |
| `interactable` 屏蔽门 | 关闭时为实体盒，滑开时按门的位置更新盒，完全打开可从阻挡列表移除 |
| `vehicle` 列车 | 沿用灰盒特例，中心 (x,1.5,−y)，全尺寸 (92,3.6,3)。宿主插值到 arrival_position 后逐步刷新 |
| `player.spawn.position`、`npcs[].spawn` | `to_engine` 转换后作为脚底。玩家用 Character，NPC 可用高 1.7、半径 0.32 的 Capsule |
| 可推箱子 | 现有 solid 字段只标记阻挡。宿主另给质量后用 Body::dynamic 创建，地板和墙用 Body::fixed |

站台和低处轨道用各自的有限盒。添加全局 `Plane::ground(0.0)` 会填平台阶和轨道落差。
角色读取 `Scene` 中当步的盒和平面，刚体单独用 `step_boxes` 更新。可将更新后的
`Body::bounds` 快照传给角色，当前没有反向推力、移动平台随动或角色间解算。
返回规格坐标时将引擎位置 (x,y,z) 转为 (x,−z,y)。

## 算法与 UE5 对照

Epic 的 [Chaos 物理概览](https://dev.epicgames.com/documentation/en-us/unreal-engine/physics-in-unreal-engine)
涵盖刚体、碰撞、约束、破坏、布料和联网物理等系统。
[可行走坡度](https://dev.epicgames.com/documentation/en-us/unreal-engine/walkable-slope-in-unreal-engine)
由角色移动组件判断。这里把碰撞查询、角色控制和刚体更新分别实现，参数由本原型选定。

| 游戏层需求 | CPU 实现 | 与 UE5 的差距 |
| --- | --- | --- |
| 阻挡与接触 | 竖直胶囊轴段扩展盒的 Y 范围，再用球到盒最近点求法线和深度。轴心嵌入时按最短轴推出。平面用有向距离 | 仅轴对齐盒、直立胶囊和无限平面，无网格、旋转凸体、碰撞通道或事件分发 |
| 行走和跳跃 | 默认身高 1.8、半径 0.32。重力 9.81，起跳速度 5。移除指向墙内的法向速度，保留切向速度 | 直接给定水平速度，无加减速曲线、蹲伏、根运动或网络预测 |
| 台阶与斜坡 | 落地后尝试抬高并前移，检查起点上方和终点净空。上限 0.4 米，容差 1 微米。行走时允许脚底圆盘支撑边缘。默认 45° 可走，更陡时阻止上爬，重力沿坡加速 | 坡为无限平面，未实现逐物体坡度覆盖。脚底越过边缘最多一个半径后离地 |
| 刚体 | 半隐式欧拉，盒对最小重叠轴，32 轮累积法向冲量和库仑摩擦，位置单独修正 | 仅平动，无角动量、关节、破坏、布料或联网同步。全对检查 O(n²)，用于小场景 |
| 射线 | 盒用分轴区间相交，胶囊取有限圆柱与两端球的最早命中。返回距离、点和外法线 | 单形状查询，宿主过滤自身和通道，并按最短距离找 actor。无空间索引、材质或三角面信息 |

`Ray::new` 要求非零方向并自动归一化，最大距离含端点。起点在内部或表面时返回距离 0，
法线约定为反向射线。碰撞法线指向被查询形状应移出的方向，相切的穿透深度为 0。

刚体默认摩擦系数 0.6、恢复系数 0。接触摩擦取几何平均，恢复取较大值，
闭合速度不超过 0.5 m/s 时禁用回弹。受支撑且速度低于 0.015 m/s 持续 60 步后休眠。
外部冲量、明显碰撞或失去支撑会唤醒。输入应使用有限数值，质量为正，摩擦非负，恢复系数在 [0,1]。

角色按最多四分之一半径的位移细分，每次最多处理 8 次穿透修正。两套求解均为离散检测，
没有完整连续碰撞检测，高速刚体可能穿透薄墙，深度重叠或极端质量比可能影响堆叠。
本目录未接入主引擎，也没有与 UE5 进行逐帧数值比对。

## 回归入口

- `tests/movement.rs` 覆盖落地和单跳、顶棚、贴墙、台阶及规格精度、上下坡与陡坡下滑。
- `tests/boxes.rs` 检查不等质量碰撞、摩擦、唤醒，以及正反插入顺序的六层堆叠。5 秒内应休眠，单盒高度误差低于 1 mm，随后 10 秒位置不变。
- `tests/queries.rs` 覆盖规格映射、圆角、嵌入、射线相切、平行、起点在内部和距离截断。
