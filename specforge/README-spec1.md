# SpecForge 0.2.0 · 从文本生成三维小游戏

**这是独立维护的 Unreal Engine 5.9.0 源码分支中的实验工具，与 Epic 官方产品无隶属关系。** 本地分支为 `ai/rust-spec`，基线为 `5.9.0-release`。上游代码及相应修改受 UE 根目录的 `LICENSE.txt` 约束。工具包附有原始许可，仅供本机开发验证。

## 先玩《潮生庭》

工具包内打开 `demo/play.html`，或在 Windows 游戏包中解压后运行 `SpecPlayer.exe`，保留同目录的 `world.sfg`。网页把 Rust WebAssembly 和关卡数据都嵌入了文件，使用支持 WebAssembly 的现代浏览器打开。游玩不需要 UE、Rust 或联网。

控制小机器人沿直线滑行，借石台和海岸停下。经过金色晶石即可收集，集齐后要正好停在红色鸟居下。方向键或 WASD 滑行，Q / E 旋转视角，H 查看下一步，Z 撤销，R 重来，Windows 窗口按 Esc 退出。网页还可以点按钮或在画面上滑动。

## 一条命令做一个关卡

解压工具包，在包含 `specforge.exe` 的目录打开 PowerShell。把 `SpecPlayer.exe` 和 `specplayer.wasm` 留在编译器旁边。以下命令使用本机已准备好的 E 盘 UE 源码和开发组件，每次指定一个新目录。

```powershell
.\specforge.exe make3d .\examples\shrine.game .\run-01 E:\SpecForge\UE5
```

命令依次校验规格、求解、读入 UE 网格、生成世界数据、重新读取并回放解法、渲染预览、输出两个可玩版本。这个过程不打开制作界面。运行时已预编译，制作新关卡无需每次重编译 Rust。

| 输出 | 用法 |
| --- | --- |
| `play.html` | 单文件网页游戏，包含三维运行时和场景 |
| `SpecPlayer.exe` 和 `world.sfg` | Windows x64 播放器和关卡数据，两者放在一起 |
| `preview.bmp` | 从同一份三维数据渲染的起始画面，1600 × 1000 像素，不含界面 |
| `report.json` | 目标、最短解、回放结果、场景参数和每个网格的统计 |

要马上看到规格对画面的影响，可以把示例中的 `view 17 46` 改为 `view -25 58`，再输出到 `run-02`。棋盘和解法不变，相机方位和俯角会改变。更换地图可试 `examples/cove.game`。

## AI 怎样写规格

人把创意交给外部 AI。AI 读取 `schema`，写 UTF-8 的 .game 文件，再读取编译器 JSON 诊断进行修正。编译器本身不调用模型，不要求账户。可以直接给 AI 这条任务。

> 按 specforge schema 输出的格式，为“在海边收集灯火后滑回鸟居”写一关。保留 glide 规则，摆放两枚晶石和一盏岸灯。先用 check 验证，可解后执行 make3d，再检查 report.json 和 preview.bmp。若画面遮挡路线，移动装饰并重建。不要用替换通关要求的方式处理不可解关卡。

```powershell
.\specforge.exe schema
.\specforge.exe check .\examples\shrine.game
.\specforge.exe mesh E:\SpecForge\UE5\Engine\Content\BasicShapes\Cube.uasset E:\SpecForge\UE5
```

文件参数用 `-` 可从标准输入读取 UTF-8 文本。校验与构建成功时退出码为 0，stdout 返回 JSON。失败时返回 2，stderr 包含 `code`、`line`、`message`、`fix`。行号从 1 开始，0 代表与具体行无关。已有输出目录会被拒绝，旧成果得以保留。以下示例可直接复制。

```text
spec 1
title 初航
rules glide
view 17 46
prop Cone -2.8 0 0 0.5 0.5 1.4 0 FFC744
board
S.*E
.##.
end
```

| 指令或符号 | 含义 |
| --- | --- |
| `S`、`E` | 起点和终点，各一个 |
| `.`、`*` | 地面、晶石，晶石共 1 至 6 枚 |
| `#`、`~` | 挡块、空洞，都能使角色停下 |
| `view yaw pitch` | 可选，水平角 −38° 至 38°，俯角 38° 至 70° |
| `prop 模型 x y z sx sy sz yaw RRGGBB` | 可选，模型名区分大小写。三个位置分量、三个尺寸分量、绕 Z 轴转角、六位十六进制颜色 |

`view`、`prop` 放在 `board` 之前，只有 `check` 和 `make3d` 接受这些扩展。每格一米，棋盘中心为原点，未旋转时 +X 向右，+Y 向下，+Z 向上。装饰模型只参与画面，碰撞由棋盘决定。规格上限为 32 KiB，标题最多 20 个字符，等宽地图为 3 至 16 列、2 至 12 行，装饰最多 128 个。具体范围见 `schema.json`、`src/level.rs` 和 `src/build3d.rs`。求解器在位置与收集状态组成的图上反向广度优先搜索，方向编码为 `URDL`。

## UE 资产与边界

`make3d` 实际使用 Rust 软件三角形渲染器、深度缓冲和阴影贴图。Win64、网页和无头预览共享渲染与玩法代码。本版支持滑行解谜这一种规则和海岛场景。材质用程序配色，未重建 UE 材质图。画面、关卡和玩法仍需人或 AI 迭代，尚未具备通用 3A 制作能力。

- `mesh` 对本地 UE 5.9 的未烘焙、单内联数据块、密集 MeshDescription 做有限解码。实测对象为 `Engine/Content/BasicShapes` 下的 Cube、Cylinder、Cone、Sphere、Plane。读取位置、顶点实例、三角形、法线和 UV0。渲染器使用几何和法线，当前没有贴图采样。
- 编译时使用 UE 源码树内的官方 Win64 Oodle 2.9.10 开发组件，路径及固定 SHA-256 见 `src/oodle.rs`。工具包没有携带该 DLL 或单独的上游 .uasset 文件。换机器重新制作需要准备同版本获许可的 UE 文件。玩法运行时不调用 Oodle。
- 已有的 `probe` 只读传统 UE 包的部分头信息与名称表。引用名称不能当作完整依赖。任意项目的资产、骨骼、动画、蓝图、材质、Nanite、分离数据、多个 LOD 和已烘焙容器均未验证兼容。

## 旧接口和原生 UE 适配

```powershell
.\specforge.exe make .\examples\tide.game .\svg-01
.\specforge.exe probe E:\SpecForge\UE5\Engine\Content\BasicShapes\Cube.uasset
.\specforge.exe ue .\examples\tide.game .\ue-source-01
```

`make` 生成 SVG 版网页、预览、移动表和报告。`ue` 额外生成 `Native/Relay.uproject`、C++ 适配层和 `RelayData.h`。该实验适配层使用简化布局。只有给 `ue` 追加完整的 UE 5.9 根目录，才会尝试构建编辑器目标、离屏截图和 UAT BuildCookRun。本机稀疏检出缺少完整编辑器与 C++ 工具链，原生 Cook 和打包未完成。确认原生结果要同时检查退出码、`ue-report.json` 中的 `ue_packaged` 和实际可执行文件。`make3d` 的报告明确标记 `ue_packaged: false`。

## 开发和复测

当前无第三方 Rust crate。开发环境为 Windows x64、Rust 1.100.1 GNU 以及匹配的 `wasm32-unknown-unknown` 标准库。以下命令在源码目录运行，PATH 只在当前会话内生效。

```powershell
$env:Path = 'E:\SpecForge\DevTools\rust-1.100.1\bin;' + $env:Path
cargo fmt --all --check
rustfmt --edition 2021 --check src\player.rs src\web.rs
.\build.ps1
```

`build.ps1` 执行 `cargo test --offline --locked`，编译 release 工具和两个运行时，输出在 `target/release` 或环境变量 `CARGO_TARGET_DIR` 对应的 release 目录。游戏可执行文件支持 `--verify 新报告文件名`，用于无窗口验证移动、提示、相机、撤销、重开和通关。在游戏目录运行以下命令。

```powershell
$p = Start-Process .\SpecPlayer.exe -ArgumentList '--verify','replay-01.json' -WindowStyle Hidden -Wait -PassThru
$p.ExitCode
Get-Content .\replay-01.json
```

## 许可

上游为 [5.9.0-release](https://github.com/UnrealEngine/UnrealEngine/tree/5.9.0-release)，适用随附的 [UE 许可](https://www.unrealengine.com/eula/unreal)。下载或使用 UE，包括委托 AI 操作，表示接受许可。根据用途可能涉及版税、席位费或两者。将 Epic 代码改写成 Rust 仍受协议约束。对外分发前请核对协议第 1、3、4、7、20 节，以及第三方资产的授权、非 C++ 集成、源码分发和 Release Form 等要求。本次只做本地开发验证，未公开发布。
