# SpecForge 0.3 · 用文本做一款第三人称动作游戏

把创意交给外部 AI。AI 读取本机语法，写下场景、交互、战斗和一条验收路线。SpecForge 用同一套 Rust 玩法模拟玩家输入，校验后烘焙资产、回读游戏包、重放、渲染和打包。制作过程无需打开编辑器，生成的游戏可以手动操作。

当前版本是实验性引擎原型，移植了 UE 5.9.0 的部分数学、动画和资产读取逻辑。尚未完成完整 UE 重写、通用 UE 项目兼容或商业 3A 生产验证。旧版 `spec 1` 滑行解谜工具的说明保存在源码的 `README-spec1.md`。

## 先做出一个能玩的游戏

在 Linux 工具包解压目录运行以下命令。保留 `specforge`、`voyager.wasm` 和 `Voyager` 的相对位置。编译器可从其他工作目录调用。

```sh
./specforge build examples/tideclock.game first-game --strict --native
```

成功后在支持 WebGL 2 和 WebAssembly 的浏览器中打开 `first-game/play.html`，或在 Linux 桌面上运行 `./first-game/Voyager`。网页包含运行时代码和数据，离线即可游玩。每次构建都使用新目录。去掉 `--native` 可以只生成网页和制作记录。

《潮钟港》有两座可按任意顺序校准的潮钟。靠近后按 E，观察指针、灯色和任务提示。敲响主钟，等闸门打开，过桥补给并迎战守卫。按 P 观看实际输入回放，移动即可接管。

| 操作 | 按键 |
| --- | --- |
| 移动、疾跑、跳跃、闪避 | WASD、Shift、空格、Q |
| 观察和瞄准 | 鼠标右键拖动或方向键 |
| 射击、斩击、共鸣 | 鼠标左键或 J、K、F |
| 交互、继续下一章 | E、Enter |
| 恢复检查点、重新开始、读取进度 | R、T、L |
| 暂停与帮助、回放、静音、隐藏界面 | F1、P、M、H |

还可以构建四章旅程 `examples/voyage.spec`，或体验用骨骼驱动机关鸟的 `examples/skyloom.game`。这些原创游戏都不依赖 UE 编辑器资产。

## 给 AI 的制作流程

```sh
./specforge doctor --render
./specforge prompt
./specforge schema 2
./specforge init my-game.game minimal
```

把 `prompt` 的内容和创意交给 AI。由它改写 `my-game.game`。也可以直接用下面这份完整规格。每行一条指令，单位为米和度，Z 向上，初始朝向 0 面向 +Y。

```text
spec 2
title 晨光
spawn 0 -8 0
node sun relic 0 0 1.5 日轮
node end exit 0 9 2 终点
dormant end
on sun enable end
on sun+end win
route sun end
```

```sh
./specforge check my-game.game --assets --strict
./specforge build my-game.game my-game-01 --strict --size 1280x720
./specforge verify my-game-01/game.sfp --strict
```

- `check` 验证语法、引用和给定路线。加 `--assets` 会实际读入资源并在内存中完成烘焙和回读。规格路径可用 `-` 从标准输入读入 UTF-8。
- `--strict` 要求每章都用可重放的玩家输入获胜。路线只是一次通过的证据。其他分支、节奏、可读性和视觉遮挡需要独立试玩。
- 检查现有归档可运行 `specforge occlusion game.sfp 1 whale 0 1329 1 --shot crossing`。起止帧都包括在内，省略范围时从第 0 帧至回放末尾，每 15 帧采样一次。省略 `--shot` 会检查所有播放中的 `shot` 和 `railshot`。关注 `checked`、`blocked_samples` 和 `offscreen_samples`。无有效采样时 `checked=false`。跟随镜头和其他分镜分别计入 `skipped_non_shot`、`skipped_other_shot`。
- 在构建中运行 `specforge build examples/starwhale.game out --strict --occlusion whale --shot crossing`，要求每章至少有一帧选中分镜，逐帧检查静态遮挡。无分镜返回 `E_NO_SHOT`，有遮挡返回 `E_OCCLUSION`、章节、阻挡者、行号和首段连续帧范围，失败时不发布目录。成功时 `report.json` 增加每章的 `occlusion` 结果。单独运行 `occlusion` 可查看全部区间和逐帧命中。两个命令均可用 `--size 960x540` 指定画幅。
- 检查以目标部件的参考姿势中心为准，叠加路径、刚体轨道及 UE 实例变换。射线忽略自身几何，取最近的静态三角形。`distance` 是到中心的距离，`hit_distance` 是到阻挡面的距离，单位均为米。地形的行号为 0。检查不覆盖动态遮挡、骨骼形变后轮廓或材质透明度。离开画面单独计数，构建只因遮挡或无有效采样而拒绝镜头。
- `cook` 可以只生成 `.sfp`，适合没有可用图形驱动的机器。正常的 `build` 还要实际绘制预览。Linux 需要 Vulkan，声明为软件设备的渲染结果不代表硬件帧率。
- 机器可读的命令成功时向标准输出写 JSON，失败时以退出码 2 向标准错误写诊断。按 `chapter`、`line`、`code` 和 `fix` 修正规格。第 0 行表示与具体行无关。说明、版本和提示词命令输出文本。

| 构建文件 | 内容 |
| --- | --- |
| `play.html` | 单文件 WebGL 2 游戏 |
| `game.sfp` | 自包含的规格、网格、纹理、骨架和验收输入 |
| `Voyager` | 可选 Linux 玩家，和 `game.sfp` 放在一起 |
| `preview.png`、`chapter-02.png` 等 | 各章实际渲染预览 |
| `report.json` | 内容编号、每章通关摘要、资源来源、三角形和渲染设备 |
| `inputs.jsonl`、`events.jsonl` | 验收输入和按模拟帧记录的事件 |
| `LICENSE.txt`、原生包的 `THIRD-PARTY.txt` | 使用和再分发前应核对的许可文件 |

## 无头试玩与录像

```sh
./specforge agent first-game/game.sfp <<'JSONL'
{"id":1,"cmd":"inspect"}
{"id":2,"cmd":"step","keys":["W","shift"],"frames":30,"dry_run":true}
{"id":3,"cmd":"replay","tick":436}
{"id":4,"cmd":"inspect"}
{"id":5,"cmd":"quit"}
JSONL

./specforge render first-game/game.sfp clock.png 1 512 --size 960x540
./specforge record first-game/game.sfp film 1 --fps 24 --size 960x540 --hold 96 --mp4 --resume
```

`agent` 首行给出 ready，随后一行一个 JSON 请求和响应。模拟固定为每秒 60 帧。用 `dry_run` 先预测一次操作，再读出原状态。用 `inspect` 看目标距离、任务、机位、实体和动画采样。协议字段见 `schema 2` 的 `agent`。

用 `visibility whale` 或 `{"id":7,"cmd":"visibility","target":"whale","width":960,"height":540}` 查询当前机位到部件中心的视线。此操作无需 GPU，不推进模拟。返回的 `visibility` 包含世界坐标、左上角为原点的屏幕像素坐标、分镜名、遮挡者与规格行号。`visible` 同时要求 `in_frame=true` 和 `occluded=false`。这与 `inspect.entities` 的玩法碰撞视线是两种检查。

`record` 从验收输入生成画面和 24 kHz 单声道音轨。章号从 1 开始，模拟帧从 0 开始，`--from` 和 `--to` 均包含端点。用 `--hold` 让最后画面停留指定的模拟帧数，`--clean` 隐藏界面。默认输出 PNG 序列、WAV、逐帧 JSONL 和报告。加 `--mp4` 需要 FFmpeg 支持 libx264 与 AAC，尺寸必须为偶数，仍会保留首尾 PNG 和 WAV。

第一次就加 `--resume` 可以保存离屏绘图断点。进程中断后，用相同的编译器、设备、游戏包、输出路径和参数重新执行。每张画面按模拟摘要和像素 CRC 校验，缺失或损坏的画面重画。声音和视频重新编码。成功后移除同级的 `.film.sfrec`。断点需要约 `宽 × 高 × 4 × 不重复画面数` 字节，预算为 4 GB。中断遗留的隐藏 `.partial` 目录不会被当作成品或恢复源。发布时只选最终输出目录。

## 本地资源与 UE 兼容范围

资源路径相对于规格文件。支持 OBJ、部分 GLB 2.0、内嵌图片、PNG、JPEG 和 BMP。模型用 `model` 检查后写入 `asset`。通过 `slot 实例名 槽号 材质` 指定实例的分区材质，通过 `on 条件 paint 实例名 槽号 材质` 切换。骨骼轨道显式写成 `track 部件名.骨名`，用 `on 条件 play 部件名` 启动。参考两个带模型的原创示例。

```sh
./specforge model examples/assets/tideclock.glb
./specforge skeleton "$UE_ROOT/Engine/Content/EngineMeshes/SkeletalCube.uasset"
./specforge check examples/ue-source.game --assets "$UE_ROOT" --strict
```

后两条是可选本地验收，需要已获授权且有对应文件的 UE 根目录。规格中的 `ue/` 映射到 `Engine/Content`，`project/` 映射到 `--project` 指定项目的 `Content`。静态网格、Texture2D、材质属性和地图只支持特定编辑器布局。压缩的 UE 编辑器数据依赖开发机上合法安装的 Oodle 2.9.10。Linux x64 glibc 和 Win64 可以从指定引擎根目录加载经过 SHA-256 校验的官方组件。游戏运行时不依赖该组件。`--reuse` 显式选择旧单章归档内的匹配资源，无法核实源文件修订，报告会标明 `packed_asset`。

`./specforge doctor --ue "$UE_ROOT" --render` 同时核对图形读回和开发库，结果分别见 `graphics` 和 `ue_import`。未请求 `--ue` 时不会探测该库。在获授权的 Linux x64 UE 源码树内，`python3 tools/ue_codec.py` 默认只检查本地文件。缺失时可显式执行 `python3 tools/ue_codec.py --fetch --install` 从该树的官方依赖清单还原单个开发组件，已有文件不会被覆盖。也可给出 `--source 本地文件 --install`。不应把开发库或独立编辑器资产随游戏分发。

```sh
./specforge mesh "$UE_ROOT/Engine/Content/BasicShapes/Cube.uasset" "$UE_ROOT"
./specforge import-map "$UE_ROOT/Engine/Content/WorldPartition/UnitTests/FourCubes.umap" local.game "$UE_ROOT" --strict
./specforge check local.game --assets "$UE_ROOT" --strict
```

`import-map --strict` 要求没有被跳过的组件和未映射的材质覆盖。`check --assets --strict` 验证生成规格、资源和可获胜路线。转换器只读取支持的编辑器数据，生成新的试玩目标和简化碰撞，不执行原地图蓝图或恢复完整玩法。若内容不完整，请查看 `skipped`、`override_fallbacks` 和 `material_library`。

可用 `./specforge material "$UE_ROOT/Engine/Content/.../M_Floor_01.uasset"` 单独查看材质。报告中的 `graph_nodes` 是编辑器表达式的类别清单，`computed_graph` 固定为 `false`。复杂连接会出现在 `unresolved`，对应通道保留在 `fallback_channels`。这份结果帮助 AI 选择明确的替代材质，不表示已完成 UE shader 求值或硬件渲染。


骨骼读取器当前针对文件版本 1004、1010、1011 的部分未烘焙、单 LOD 数据。用 `probe` 查询自定义版本表，用 `skeleton` 读取实际版本流、权重位数和顶点步长。主流版本 90 起，12 个权重各占 16 位，软顶点从 124 字节变为 136 字节。支持空的逐级衣料映射数组，仍拒绝非空衣料数据。节内骨号经过 BoneMap 映射，材质槽沿用 MaterialIndex，可能不连续。使用 `skeleton` 输出中的 `mesh.used_slots`。同源分块按 OriginalDataSectionIndex 同步设置。衣料、禁用节尚不支持，光追和投影标志仅报告元数据。真实样本包括单节 SkeletalCube、默认骨骼网格、两份 1010 控制器网格、1011 骨架模板和三节 SKM_Offroad。最后一份具有 46 根骨骼、三个独立的节内骨号映射和 52,620 个三角形。官方源资产与生成的测试包只用于本地验收。

骨骼 JSON 保留完整的 `sections`，并附带面向 AI 的稳定 `section_summary`。摘要逐节包含 `material_index`、`triangles`、`vertices`、`bone_map_count`、`skin_weight_bits`、`original_section` 和 `source_settings_applied`。`schema 2` 的 `ue_skeletal.section_summary_contract` 还给出字段类型、非负约束、8/16 权重位枚举和与 `sections` 的逐项对应关系。可在已授权的本地样本上运行以下小测，验证分区摘要字段和截断拒绝。它们只读取输入，不把 UE 资产写入原创交付包。

```sh
python3 tests/ue_skeleton_contract.py target/linux/debug/specforge Build/Cloud/checks/ue-local
python3 tests/ue_skeleton_summary_stability.py target/debug/specforge Build/Cloud/checks/ue-local/14-SKM_Offroad.uasset
python3 tests/ue_skeleton_cross_sample.py target/debug/specforge Build/Cloud/checks/ue-local
python3 tests/ue_sections.py target/debug/specforge
```

在已获授权的完整源码树中，可单独复验三分区样本。工具默认离线，读取本地 UE 依赖清单和已安装的文件或缓存。缺文件时，在确认许可后可给第一条命令加 `--fetch`，仅下载所选样本的官方依赖包。也可传 `--source 已有文件`。以输出 JSON 的 `path` 作为第二条命令的 `$ASSET`。测试会在临时项目中操作，退出时删除项目、游戏包和截图。没有图形设备时省略 `--render`。

```sh
python3 tools/ue_fixture.py offroad
python3 tests/ue_offroad.py target/linux/release/specforge "$ASSET" --wasm target/linux/release/voyager.wasm --render
```

按同一方法分别选择 `default`、`index`、`touch`、`biped`，用四个本地文件测试不同的版本流。Biped 样本只含 2 个三角形，主要用于检验 161 根骨骼的层级。测试按实际使用的槽号校验。

```sh
python3 tests/ue_streams.py target/linux/release/specforge --default "$DEFAULT" --index "$INDEX" --touch "$TOUCH" --biped "$BIPED" --wasm target/linux/release/voyager.wasm --render
```

## 构建环境和验证

Linux x86-64 工具依赖系统的 glibc、Cairo、GdkPixbuf 和中文字体。离屏图形需要 Vulkan 加载器和驱动，原生玩家另需 SDL2，桌面路径优先尝试 OpenGL 3.3。命令行诊断可用 `./specforge doctor --render`。在无桌面环境中，`./first-game/Voyager --smoke` 可检查虚拟输入、声音队列和显示缓冲，不能代替真实设备体验。

在源码目录构建需要 Rust、`wasm32-unknown-unknown` 标准库、已缓存的 `linux/Cargo.lock` 依赖和系统开发库。构建脚本默认离线运行。以下命令可在源码目录直接执行。

```sh
./build.sh -- examples/tideclock.game from-source --strict --native
python3 tests/cli.py target/linux/release/specforge
python3 tests/ue_sections.py target/linux/release/specforge
python3 tests/ue_versions.py target/linux/release/specforge
python3 tests/visibility.py target/linux/release/specforge
python3 tests/build_occlusion.py target/linux/release/specforge
python3 tests/tideclock.py target/linux/release/specforge from-source
node tests/wasm.mjs from-source/play.html
```

自定义 `CARGO_TARGET_DIR` 后请相应调整二进制路径。Windows 使用 `build.ps1`。Node 测试会真正执行网页内嵌 WASM，浏览器的图形、输入和声音需要另行验证。

本机可用的 Chromium Headless Shell 探针可用 `python3 tests/browser_probe.py` 验证 WebGL 2 和 SwiftShader。它不等价于完整浏览器验收。当前成品页面在持续软件 `ReadPixels` 时会触发渲染器销毁，真实浏览器的 DOM、输入、WebAudio 和合成显示仍需另一个可稳定运行的浏览器环境。

## 许可

SpecForge 独立维护，与 Epic 官方产品无隶属关系。源自 UE 5.9.0 的代码及相应修改受 UE 根目录 `LICENSE.txt` 约束。工具随附 `UE-LICENSE.txt`，请在使用和分发前阅读。下载或使用 Unreal Engine 表示接受相关条款，按用途可能涉及 Epic 版税或席位订阅费。第三方依赖另有许可。本地开发工具和游戏样包请先在已获授权的环境内使用，不要直接公开上传引擎工具、上游源码或受限资产。
