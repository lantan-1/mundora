# Mundora 原生引擎

共享管线（GBuffer/VSM/Lumen/TSR，engine-wasm 同一实现）的原生
窗口呈现层：窗口 surface 的 device 注入 `InteractiveSession`，
tonemap 输出直写 surface 呈现，不回读。旧前向窗口管线已删除。

## 用法

- `mundora <spec.yaml>` 开窗口游玩：点击锁定鼠标转向，WASD 移动，
  Shift 奔跑，空格跳跃，方向键转向，Esc 退出；逐秒帧率日志。
  `MUNDORA_TSR=1` 开时域超分（60% 内渲）。
- `mundora <spec.yaml> --check` 规格加载校验。
- `mundora <spec.yaml> --shot <out.png> [--scene X]` 共享管线离屏出图。
- `mundora <spec.yaml> --play-script <prefix>` 无头输入脚本验收：
  物理快进 30 秒脚本（奔跑/转向/门前等待/上车），标记帧出图
  `<prefix>-<label>.png` 并断言上车任务完成。
- `mundora --check-glb <model.glb>` glTF 导入统计校验。
