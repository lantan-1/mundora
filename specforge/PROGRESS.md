# SpecForge 云端续接记录

按 UTC 记录。最新里程碑见文末。工作目录为 `UE5/Engine/Source/Programs/SpecForge`，本机产物另存 `Build/Cloud`，不改迁移过来的存档和旧包。

## 2026-12-20 04:44 UTC · M0 迁移校验

- **当前阶段**　接续 0.3.0 多材质分区。目标是让外部 AI 写规格、编译器验证、同一份 Rust 玩法实际通关并输出可运行游戏。UE5 完整重写和商业 3A 仍未实现。
- **已完成**　读过 CLOUD_GPU_RESOURCES.md、仓库约定、README 和中断点源码。迁移快照 `Build/Cloud/baseline/SpecForge-migrated.tar.gz` 的 SHA-256 为 `c477ce0e4aef0573bfb291772585e34d592b15bc52171e898895198542c530da`。当前目录没有可用的 Git 元数据。保留 UE 许可和版权。旧机器的 4 章自动通关和 UE 样本测试尚未在云端复验。
- **已实测**　Rust 1.100.1，已装 x86_64 Linux、x86_64 Windows GNU、wasm32-unknown-unknown 标准库。Node 24.22.1、Python、Pillow、ffmpeg、Xvfb、Mesa swrast、SDL2、Cairo、Noto CJK、GdkPixbuf 可用。编译会话仅加入 ~/.cargo/bin，CARGO_BUILD_JOBS=2，离线锁定依赖。首次 `cargo check --offline --locked` 因 agent 和 forge 引用 Windows 专属 capture 失败，见 `Build/Cloud/checks/baseline.log`。
- **正在做**　打通材质槽从 MeshDescription、GLB 到规格、归档、渲染与回读验证的链路。恢复 Linux 无头构建能力。
- **下一步**　小样本先验，随后验证四章、跨端确定性、打包后的独立可用性。所有新产物与迁移前资料隔离。
- **资源缺口**　主机探针找不到 nvidia-smi、vulkaninfo、/dev/dri 或 NVIDIA 设备。资源说明显示 Colab T4 只有 CUDA 计算驱动，未申请会话，不占用免费额度。OpenGL 硬件性能需要具备图形驱动的 GPU，建议有需要时在作者的 RTX 3060 上复测。另缺 Linux 原生 Oodle、Windows GNU 链接工具、Wine 和 rustfmt。先用可用的本机软件图形栈和 Rust 工具，分别记录未验项。未开通任何新服务。

## 2026-12-20 04:54 UTC · M1 材质槽数据与图形环境探针

- **当前阶段**　从迁移中断的多材质分区接续，在 Linux 上补齐可重复测试和无头渲染。
- **已完成**　保留 UE PolygonGroupIndex 和 GLB 图元分组，加入实例级 `slot` 语法、真实槽号校验、逐顶点覆材及 SFR3 数据版本 3 的稀疏网格槽表，保留前两版读入。共享运行时的 47 项原测试通过，WASM 元数据检查通过。专门的材质槽测试仍在补。
- **图形探针**　系统 Vulkan 加载器指定本机已装的 `/opt/meta-chromium/vk_swiftshader_icd.json` 后，枚举出 Vulkan 1.3 CPU 软件设备 SwiftShader Device (Subzero)。离线探针用 wgpu 31.0.1 和 pollster 1.0.3 首编约 62 秒，确认纹理边长上限 8192，日志为 `Build/Cloud/checks/wgpu.probe`。这只能验证软件路径，尚未在此设备绘制游戏。
- **正在做**　验证同一网格的不同实例、UV 和骨骼权重、损坏归档与 OBJ 多材质，接入 UE 地图材质覆盖。
- **下一步**　Linux 离屏渲染、网页运行时打包及独立运行检查，复验旧版存档和四章回放。
- **资源缺口**　仍缺真实 Vulkan/DirectX 图形显卡、Linux Oodle 和 Windows 工具链。没有消耗云 GPU 时长，现有 CPU 足以完成小规模图形功能校验。

## 2026-12-20 04:57 UTC · M2 Linux 核心恢复与多材质验收

- **当前阶段**　已恢复 Linux 非图形命令，开始做跨平台模拟与 UE 材质实测。
- **已完成**　新增 5 项共享分区回归，52 项共享核心测试全部通过。OBJ 的 usemtl 按首次出现有效面的顺序分槽，支持多边形和负索引，不打开 mtllib。模型、网格和构建报告列出真实使用槽号。增加损坏槽表、实例隔离、稀疏槽号、共点 UV 和骨骼权重测试。主编译器 `cargo test --offline --locked` **90/90** 通过，`cargo build --offline --locked` 成功，日志在 `Build/Cloud/checks/core-m2.log`。Linux 可读未压缩块，遇到压缩块明确报 Oodle 缺失。
- **已验证**　云端重新生成四章包（`checks/voyage-m2.sfp`），92,671 字节，CRC a5773810。四章均胜利，帧数 874 / 1950 / 2092 / 3741 与旧记录相同。GLB 青鸢实读 12,052 三角形、7 骨骼、1 张内嵌图。
- **正在做**　发现 Linux 第 2、4 章终态摘要为 f3b63cc6、312c6de1，与旧机 d0363371、38f5a520 不一致。游戏包 CRC 没变，定位数值路径及存档兼容性，保留原验证标准。
- **下一步**　实测 WASM、UE 组件及材质，利用 Vulkan 后端完成截图和游戏包。独立 linux/Cargo.toml 已离线锁定依赖，原 Windows 构建仍只需要 Rust 标准库。
- **资源缺口**　GPU 和 Oodle 情况同 M1。实测 BasicShapes/Cube.uasset 包含需 Oodle 的压缩块，不能把读取包表算成已重解网格。

## 2026-12-20 05:03 UTC · M3 跨端逐帧一致与旧档回归

- **当前阶段**　四章玩法已在 Linux 和 WASM 复验，进入 UE 地图覆材与 Linux 纹理、图形路径。
- **已完成**　用 `tests/support/trace.rs` 和 `trace.mjs` 比较相同输入。原先敌人巡逻坐标在第 2 章第 172 帧、第 4 章第 513 帧首次分歧。将航向 sin/cos 改为 f64 求值后统一舍入为 f32，重新生成输入。新包 `Build/Cloud/checks/voyage-m3.sfp` 在 **8657 帧** 的模拟摘要、玩家位置与速度等采样字段、实体 XY 和血量完全一致。终态 **3f4fdbd2 / d0363371 / 7a90c428 / 38f5a520** 与迁移前的 Win64 验证记录一致。查看 `trace-base.json` 和 `trace-fixed.json`。未修改摘要算法与精度要求。
- **重要修正**　嵌套章节均自带 CRC，等长内容改动可能不影响外层 CRC。保留原档版本兼容，增加基于有序章节长度和校验值的 content_id（当前四章 1cbd8594）。新 SFS4 与旧 SFS3 分开存，演示切换到下一章不再覆盖真人进度。旧文件仅在内存读回，未复制进发行物。
- **已实测**　93 项 Rust 测试通过。Node 直接运行新编译的 WASM，完成四章、音频、暂停、手动接管、切章、坏包拒绝和旧存档恢复（第 4 章第 3113 帧，3 次重试），见 `checks/wasm-m3.json`。本次仅测试运行时，未声称浏览器绘图。Windows GNU CLI 和原生播放器分别通过 cargo check 与 rustc 元数据检查（未启动 Win64）。核对 UE MaterialShared.cpp 的字段后，BasicShapeMaterial.uasset 实读底色 F3F3F3、粗糙度 0.6407。
- **正在做**　让地图覆盖保留原槽号、报告缺失通道和替代色，接入 Linux PNG/JPEG/BMP 解码。
- **下一步**　用原始 .umap 和先前已有的本地 .sfp 网格分别验收元数据与几何复用，完成无头图形版构建和游戏包。
- **资源缺口**　无新增需求，仍缺真实图形 GPU、Win64 运行环境及 Linux Oodle。

## 2026-12-20 05:08 UTC · M4 UE 地图覆盖与 Linux 资产导入

- **当前阶段**　地图和资产子集已实测，正在实现 Linux 无窗口绘图。
- **已完成**　新增受限的内存图片解码，明确检查 PNG / JPEG / BMP 头和尺寸，调用本机 GdkPixbuf。内嵌 GLB PNG 与独立 PNG 的《织日庭》重新从源文件打包并以 583 帧通关。新增 `map-info`、空槽保留、逐槽材质匹配、未映射原因和回退通道报告。未用到的模型不写入最终规格。显式 `--reuse 单章.sfp` 可复用包内 ue/ 和 project/ 资产，严格按原相对路径匹配，报告标明旧包版本未经源资产复核，默认不会自动复用。
- **已实测**　98 项 Rust 测试通过。新脚本 `tests/ue_samples.py` 重新读取 61 个真实编辑器包、681/681 项导出属性表。四张原始地图的组件和材质从源文件读取，几何来自迁移前已烘焙的 .sfp。转换后的枢轴、包围盒与旧机逐项比对，Template_Default / TimeOfDay_Default / VR-Basic / FourCubes 分别 1 / 2 / 16 / 6 个静态组件，均严格烘焙并自动通关。FourCubes 读到 8 个外置对象包，有 2 个材质覆盖成功应用。详见 `Build/Cloud/checks/maps-m4/`。
- **保真限制**　四图共应用 3 处直接参数覆盖。另有 3 处未还原，分别是程序网格复杂材质、旧版单槽网格缺少第 2 槽及未迁移的 M_Floor_01。跳过两处超出当前世界范围的对象。未执行蓝图或材质表达式图，碰撞使用近似代理，试玩目标为自动生成。未在 Linux 重新解压 Oodle。
- **正在做**　Vulkan 离屏渲染使用与原生和网页相同的 Rust 场景、动作与 HUD 数据，移植光照、阴影、后处理和文字。
- **下一步**　小分辨率检查底色、槽号、读回行对齐与中文字形，再构建可独立运行的网页包。
- **资源缺口**　缺少硬件 Vulkan 环境、匹配的 Linux Oodle、完整源材质库和 Win64 运行环境。本机不需额外工具即可继续。

## 2026-12-20 05:19 UTC · M5 Linux Vulkan 真实读回与首个网页成品

- **当前阶段**　已在这台无硬件显卡的机器完成一键打包和游戏截图，正在扩展到完整四章、浏览器与原创多材质样例。
- **已完成**　Linux 独立清单使用离线 wgpu 31.0.1、pollster 1.0.3。新增 9 个 WGSL 入口，Naga 解析、校验和 SPIR-V 生成通过。移植阳光阴影、动态植被与水、材质和纹理、天空、局部光、屏幕空间遮蔽、泛光和抗锯齿。Cairo 使用本机 Noto Sans CJK SC Bold 生成 HUD。Linux 默认只宣告网页目标，Win64 入口保留。运行时版本、目标目录和设备检查通过后才建临时目录，错误自动清理本次的临时输出。
- **已实测**　SwiftShader Device (Subzero) / Vulkan / CPU 成功绘制并读回 641×361 非对齐图像（FourCubes，230 级亮度）、1120×630 青鸢和风望原（231 / 234 级亮度）。已查看截图，方向、纹理和中文 HUD 正常。首屏加入 P 自动试玩，最终章显示旅途完成。无 VK 环境变量时自动识别本机无系统驱动及无设备，使用已装的软件 ICD，用户或系统有驱动时优先采用其配置。
- **产出**　`Build/Cloud/checks/skyloom-web/` 由单次 `build examples/skyloom.game … --strict --size 800x450` 生成。Node 直接提取 play.html 的内嵌资源，确认与 game.sfp 逐字节一致且 583 帧通关、音频非空。该测试未绘制 WebGL。
- **正在做**　图形版完整测试、离线浏览器首帧和操作验证、四章发行版。
- **下一步**　加入可重建的 Linux 脚本、AI 文本接口、完整规格文档和多材质示例。分开交付工具、游戏和测试报告。
- **资源缺口**　真实显卡帧率仍未验证。当前只使用 CPU 软件 Vulkan，不占用 Colab 时长。

## 2026-12-20 05:28 UTC · M6 首次四章发行构建与网页着色器实测

- **当前阶段**　`./build.sh -- examples/voyage.spec 新目录 --strict` 已跑通，进入 AI 操作接口和增量玩法。
- **已完成**　Linux 图形版 100/100 测试通过。离线 release 首编 2 分 28 秒，最多两个编译任务。完整输出 `Build/Cloud/voyage-review/`，含自包含 play.html、game.sfp、四张 1600×900 预览、report.json、events.jsonl、inputs.jsonl 与许可。检查拼图 `Build/Cloud/checks/voyage-sheet.jpg`。Node 从成品网页中取出游戏和 WASM，确认逐字节匹配、四章达成胜利、音频非空、暂停接管与旧档恢复通过，见 `checks/release-wasm.json`。
- **另一图形路径**　主机已有的 Playwright 浏览器缓存 1228 提供标准 EGL，探针显示 ANGLE 2.1.27736、OpenGL ES 3.1、SwiftShader CPU。新增测试工具 `tests/support/angle.rs`，直接读取《织日庭》成品 HTML 的 5 组 GLSL ES 3.00，编译、链接、上传场景和绘图成功。与独立 Vulkan 后端 800×450 截图按 RGB 比较，平均绝对通道差 1.23 / 255，像素相关性 0.99687，约 0.16% 像素任一通道差大于 20。见 `checks/browser/skyloom-angle.png` 和 `checks/skyloom-web/preview.png`。
- **正在做**　扩充面向 AI 的命令、错行反馈、JSONL 请求与回放能力。
- **下一步**　让新玩法、材质与可编辑规格配套交付，加入成品数据检查和重建文档。
- **资源缺口**　本机定制 Chromium 启动要求平台 WebGL 域策略，另一个已安装的 Headless Shell 在进程初始化时被系统拒绝 shutdown。日志在 `checks/browser/{start,pw}.log`。未修改主机策略。已分别验证真实 WASM 和真实 GLSL 渲染，仍需可启动的浏览器做 DOM、键鼠/触屏、WebAudio 与合成显示验收。真实 GPU 帧率与 Win64 运行验证仍需作者的图形电脑。

## 2026-12-20 05:33 UTC · M7 AI 会话协议及成品输入回放

- **当前阶段**　从“能打包”推进到 AI 可执行、可观测、可独立复核。
- **已完成**　`agent` 保留原文本动作，同时支持带字符串或整数 id 的 JSONL。新增 step / input / goto / run 的 dry_run，预测结果后恢复模拟和检查点。支持逐条输入的原始按键与增量、跨章切换、从事件游标续读、查看路线与朝向、无 HUD 可定尺寸截图。错误参数在执行前拒绝，4 KiB 命令上限按流读取，超长或错误 UTF-8 不会破坏后续请求。
- **已实测**　图形版 105/105 测试通过。`tests/agent.py` 对四章发行包完成 2,209 次带编号请求，逐条回灌 2,172 条 inputs.jsonl 记录，216 个事件逐项匹配，四章终态与构建报告完全一致。包含干跑隔离、错误恢复和带空格路径的 641×361 截图，证据 `checks/agent-voyage.json`、`checks/AI shot.png`。
- **正在做**　补全机器可读语法、错误修复建议、工具链自检和从包复核命令。
- **下一步**　原创可玩的多材质场景、事件驱动动画与渲染回归，更新使用文档及本地交付包。
- **资源缺口**　无新增需求。浏览器完整交互、Windows 真机和 GPU 性能待验。

## 2026-12-20 05:39 UTC · M8 编译器自检及错误恢复

- **当前阶段**　AI 可用命令读本机语法、做无输出的资源预检和独立成品复核。当前仍是引擎原型。
- **已完成**　补齐 `doctor [--render]`、`check SPEC --assets [--strict]`、`verify GAME.sfp [--strict]`、`prompt`、`schema 1|2`、5 个 init 模板及完整帮助。所有命令已经编入 Linux release。规格文档中的形状表和最小通关示例用解析器实测。
- **已实测**　图形版 109/109 测试通过，包含非连续 GLB 图元材质号 3 / 1 / 3、非法槽拒绝及发布时目标被占用后的清理。发布版 `tests/cli.py` 实际启动 37 次命令，覆盖标准输入、严格路线、资源错误章节和行号、缺失或错版运行时、已有输出保护、321×181 软件图形读回及损坏包拒绝。见 `Build/Cloud/checks/m8-cli.json`。Windows GNU 编译器 cargo check 与原生玩家 rustc 元数据验证通过，未在 Windows 执行。
- **正在做**　增加由玩家事件触发的分区模型动画，实现可重放、可恢复的模拟帧时钟与 AI 观测。
- **下一步**　原创多材质可玩关卡、跨后端画面与逐帧复验、独立工具包和文档。
- **资源缺口**　仍需可运行浏览器、真实 GPU 图形驱动及 Windows 环境验证。没有消耗云 GPU 额度。


## 2026-12-20 05:44 UTC · M9 事件控制骨骼轨道及实例换材质

- **当前阶段**　事件规则已接入模拟、绘制、存档复原和 AI 观测。正在制作原创关卡《潮钟港》。
- **已完成**　`on 条件 play 部件` 控制部件及骨骼的本地时间，未触发保持首帧，多条规则可重启。环境动画保留原行为。`on 条件 paint 部件 槽号 材质` 在不改动源模型或其他实例的前提下切换完整材质。只有动态实例进入每帧绘制，按相同预算检查。轨道触发帧和运行时材质参加摘要。agent inspect 的 parts 返回采样和有效覆材。同步更新 schema 2、prompt、HTML 及 WASM 版本标记。
- **已实测**　112/112 Rust 测试通过。回归覆盖第 30 帧启动、第 90 帧重新启动、同一网格独立实例、非零环境时间、检查点重试、SFS4 存取、错误槽号、无轨道目标及仅换色实例。四章 Linux 校验、AI 输入回灌、3.5 接口 WASM 四章和旧档第 3113 帧恢复全部通过，见 `checks/m9-{verify,agent,doctor,current-wasm}.json`。
- **工具记录**　首次重建 WASM 进程收到 SIGTERM 时旧 WASM 被保留。build.sh 将 rustc codegen-units 降至 2，增量重建成功，已确认新标记 specforge_abi_3_5 和 489171 字节。之前的 `m9-wasm.json` 仍是旧版辅助对照，以 current-wasm 为准。
- **正在做**　用标准库 Python 构造有 6 个真实图元分区、4 个骨骼和独立 UV 的 GLB 天文潮钟。将同一个模型绑定多种色彩和机关事件。
- **下一步**　小图检查后迭代关卡节奏与构图，严格打包及跨端回放。
- **资源缺口**　不需要额外的 CUDA 会话。浏览器、Windows、硬件显卡和 Linux Oodle 验证条件同前。


## 2026-12-20 05:48 UTC · M10 原创潮钟关卡及双路线验收

- **当前阶段**　有可玩的首版原创样例，正在做镜头、任务反馈和实机录制。
- **已完成**　`tools/make_tideclock.py` 仅用 Python 标准库制作原创 GLB，884048 字节、15856 顶点、8336 个三角形、4 骨骼、6 材质图元和 1 张内嵌 PNG。`examples/tideclock.game` 的三座钟分别覆材，提供双向触发、巡卫战、引水台、180 帧开门机关、过桥、营火和首领战。
- **已实测**　首包 `Build/Cloud/checks/tideclock-v1/` 严格构建并通关，1367 帧、摘要 c97d8a32，实际网页 WASM 完整回放和音频正常。349 次 AI 请求复核 336 条输入和 47 个事件。另见 `tests/tideclock.py` 的 44 次请求，西钟优先及东钟优先均经检查点重试后获胜，确认受控时钟、5 次局部换材质和第 179 / 180 帧门状态。证据 `checks/clock-{wasm,agent,solutions}-v1.json` 和 `clock-session-v1.jpg`。
- **正在做**　移动遮挡小钟的旗帜，给敲钟事件添加可接管的演出镜头，令任务短句随关卡进展变化。
- **下一步**　读取 UE 5.9 AlphaBlend.cpp 的插值模式，移植到共享 Rust 相机，补中途接管与逐帧回放测试。
- **资源缺口**　软件渲染可继续用于功能与短片验证。尚缺硬件 GPU 的实机帧率和可用浏览器。


## 2026-12-20 05:53 UTC · M11 UE 缓动移植与可接管演出

- **当前阶段**　已完成镜头与任务更新的第一轮演出验证。下一阶段是无头导出带游戏原声的录像。
- **已完成**　依据 5.9.0 的 AlphaBlend.cpp 和 UnrealMathUtility.h，在 `engine/ue_blend.rs` 移植 14 种非自定义归一化缓动，保留 Epic 许可头。新增 shot、on … shot、on … task，支持固定和移动镜头。编译时核对全路径视线，按模拟帧重播。移动、转向及战斗输入可立即接管，仍处理该帧输入。AI 可观测镜头、起始帧、机位、朝向、视场与当前任务。演出期间保留简洁的任务短句。
- **已实测**　116/116 Rust 测试通过，含参考数值、14 种曲线单调性与边界、路径中段退化、重试及接管。已构建 `checks/tideclock-v2/`，四个机位检查见 preview.png 和 `checks/clock-cine-{436,512,615}.png`。实测第 436 帧切入，持续 180 帧。双顺序重试和接管干跑均通过。新版网页 WASM 和 336 条输入、57 个事件对齐，1367 帧，摘要 abf5546a。见 `checks/m11-*.json`。3.6 接口避免与无镜头功能的运行时误配。
- **正在做**　调整演出中遮挡钟盘的交互光柱，设计按输入带真实回放、固定帧输出和同步原声音轨的 record 命令。
- **下一步**　小分辨率抽样对照 render，检查编码、时长和声画同步。完成全关录像和打包回归。
- **资源缺口**　当前使用 CPU 软件 Vulkan，不能由录像生成速度推断真实显卡 FPS。浏览器、Windows、Linux Oodle 情况同前。


## 2026-12-20 05:57 UTC · M12 无头录像及同步声音

- **当前阶段**　`record` 在同一个渲染设备上连续回放游戏包，录制实际几何、动画、音效和 HUD。全章 960×540、24 fps、终幕停留 96 个模拟帧的任务已经启动。
- **已完成**　支持章节、起止帧、停留长度、1 到 60 fps、尺寸和隐藏 HUD。默认输出 PNG 序列、24 kHz WAV、逐帧 JSONL、报告。--mp4 通过本机 FFmpeg 生成 H.264 / AAC，保留无损首尾帧与 WAV。帧序列估算超过 4 GB 时要求分段或流式编码。失效输出仅清理本次暂存目录。验证了宿主已安装的 FFmpeg、ffprobe、libx264 和 AAC，没有下载新工具。
- **已实测**　119/119 测试通过，包括截取音频与整段对应采样完全一致。初测 `checks/clock-clip-smoke/` 从第 503 到 530 帧，480×270，12 fps，7 帧 H.264 和 14000 个原始 PCM 样点。首帧与同一版本独立 render 出图按字节一致。压缩后首帧相对原图平均绝对通道差 6.35/255，相关性 0.9844。ffprobe 读到视频 0.583333 秒、音频 0.583 秒，见 `checks/m12-{smoke,probe}.json`。
- **正在做**　跟进整章编码，探测本机 SDL2 Linux 玩家及输入、音频、存档验证路径。
- **下一步**　把录像、现有四章、六分区关卡、AI 文本与最新工具放入可独立验证的交付物。
- **资源缺口**　7 帧含初始化用时 13.294 秒，仅表示这台主机的离屏软件工作负载，不能推断硬件实时性。未占用外部 GPU 会话。


## 2026-12-20 06:09 UTC · M13 Linux 原生玩家与工具许可

- **当前阶段**　Linux 一条构建命令可以同时产出网页和本地玩家。开始扩展 UE 骨骼网格多分区读取并复验真实编辑器资产。
- **已完成**　`build … --native` 添加 Linux x64 的 Voyager，保留网页默认路径。Linux 玩家与 Windows 共用输入、存档、关卡、声音和回放；新增 SDL2 键鼠、窗口事件和 PCM 队列。默认尝试桌面 OpenGL 3.3，备用路径把 Vulkan 读回提交给 SDL2。无桌面时可运行 `Voyager --smoke` 与 `Voyager --verify 新文件.json`。编译器检查运行时版本。工具链新增系统 libSDL2-2.0.so.0 和 Cairo 的动态链接，不含驱动或外部库二进制。`tools/notices.py` 用离线 Cargo 元数据核对 65 个 Linux 依赖，生成 54 段去重的许可证和清单；profiling 及 spirv 的 crate 顶层没有附带许可，已按声明附上系统 Apache-2.0 全文。
- **已实测**　119 项测试通过。成品 `checks/tideclock-m13/Voyager` 单独启动，通过 SDL2 虚拟设备事件队列、0.393 米移动、同帧按下松开、暂停、接管、焦点清键和退出，收到 3072 字节 PCM，480×270 显示缓冲区和 Vulkan 图像 RGB 逐像素一致。独立 --verify 输出 4 张 1280×720 帧统计，通关 1367 帧，摘要 abf5546a，与网页一致。见 `checks/m13-{build,doctor,smoke,native}.json`。Win64 原生玩家只做了元数据编译。
- **正在做**　已实扫迁移来的 27 个 StaticMesh、1 个 SkeletalMesh、3 个 Texture2D 及 6 个材质。SkeletalCube 与两张未压缩图片可直接从源读取，27 个静态网格和一张纹理需要 Oodle。材质可读不代表复杂节点图可执行。
- **下一步**　移植 FSkelMeshSection 的分区参数、节内骨骼映射和材质槽，建立单独的纯源资产验收场景，不把官方独立资产打入交付包。
- **资源缺口**　无 DISPLAY，系统没有默认 EGL 库，已有 ANGLE 也不提供 SDL2 离屏驱动所需的 eglQueryDevicesEXT。当前真实桌面 OpenGL、扬声器输出、物理输入设备及硬件帧率仍未验证。完整 UE5.9 上游未迁入，现有 Runtime 只有 87 个源文件，约 6.2 MiB，适用小范围逐项移植。后续更广模块需要已授权的完整源码和配套开发组件。

## 2026-12-20 09:17 UTC · M14 · 只读验收记录补录

- **当前阶段**　恢复可写工作区。M13 后已保存的多分区读取器仍在，以下是上一轮用保留的调试版和 WASM 做的内存验证，未算作新增源码通过了编译。
- **已实测**　5 组合成 UE 1004 编辑器包通过，31 组异常输入被拒绝。含反序索引跨度、稀疏槽 1 / 3、同槽分块及 16 位节内骨号。真实 SkeletalCube 仍只有一个节、24 顶点、12 三角形、2 根骨骼。
- **纯源验收**　《双灯渡》直接读取 SkeletalCube、DefaultTexture 和 WhiteSquareTexture，三者来源均为 file，未使用 --reuse。313 帧、14 事件、摘要 ded754e9、内容编号 64cf0b1d。WASM 顶点缓冲中两实例各 12 个顶点随骨移动、12 个固定，UV 保持。第 75 帧左灯换材质，第 165 帧石门开启。用 ANGLE / SwiftShader CPU 软件渲染复看，已在规格中消除开门后的机关遮挡。既有三份原创成品均核对了文件和内嵌归档，纯源场景不得作为交付成品。
- **正在做**　保存规格和测试，修正 UE 原始分区设置按 OriginalDataSectionIndex 同步到多个骨骼分块的遗漏。原修订稿生成过 Rust 中间表示，因只读临时目录无法完成测试构建。
- **下一步**　先跑骨骼小测试，再做完整纯源烘焙、回读、WASM、绘制与交付隔离回归。随后推进下一里程碑。
- **资源缺口**　需要具备相同序列化布局的真实多分区 SkeletalMesh 样本，现有真实样本无法证明多节兼容性。未占用外部 GPU。真机帧率、Linux Oodle、完整上游源码仍缺。

### 2026-12-20 10:01 UTC · M14 分块同步修正已编译

- **已完成**　核对 examples/ue-source.game 的 SHA-256 为 8cda9f1abc38993d9c3fbc594808ac843e353f88817e965e45f78ad9f888e90d。上轮 src/skeletal.rs 修订已落盘，本轮补齐 src/skeletal_tests.rs。离线 Rust 骨骼小测试 8/8 通过，含源节设置同步至两个分块、稀疏槽反序索引、绑定和变形、实例覆材、原始点表、截断与越界。见 Build/Cloud/checks/m14-skeletal-tests.log。
- **正在做**　Linux 图形编译、合成包端到端检查、真实 UE 纯源验收及发行包隔离。机器无 nvidia-smi、vulkaninfo 和 /dev/dri，已复核 CLOUD_GPU_RESOURCES.md，继续使用本机的 CPU SwiftShader。

### 2026-12-20 10:04 UTC · M14 纯源场景回归已落盘

- **已完成**　核实 Build/Cloud/checks/m14-compile.log 的 126/126 项测试与 Linux release 构建。src/skeletal.rs 按 OriginalDataSectionIndex 同步同源分块设置，skeleton 报告材质、节范围、骨骼映射、活动骨骼、原始点表和设置来源。投影与光追标志目前只报告。真实单节 SkeletalCube 已应用源设置，槽 MaterialSlot、2 骨、24 顶点、12 三角形。
- **已实测**　tests/ue_source.py 和 tests/ue_pose.mjs 已落盘。三份真实 UE 文件全部直接读取，严格检查、烘焙、回读、AI 回放、WASM 顶点及 CPU Vulkan 四张测试图通过。双灯渡 313 帧、14 事件、摘要 ded754e9，包内容编号 64cf0b1d。两实例各 12 个顶点移动、12 个固定，法线随动，UV 保持。临时归档和画面测试后自动移除，见 checks/m14-source.json。
- **正在做**　补存整包合成测试和三套原创交付物隔离测试。真实多节样本、硬件渲染和 Linux Oodle 缺口同前。

### 2026-12-20 10:06 UTC · M14 骨骼分区与交付隔离验收完成

- **当前阶段**　已完成多节读取、原始节同步及本地纯源验收。接下来完善 AI 接口和可中断恢复的离屏录像。
- **已完成**　保存 tests/ue_sections.py 和 tests/release_assets.py。前者从零构造完整编辑器包，后者按原创输入清单验证成品目录、链接、网页内嵌包、每章规格与校验值、内容编号、资源来源及全新严格烘焙的逐字节一致性。
- **已实测**　Linux release 合成包 7 组通过、47 组异常正确返回 E_SKELETAL，覆盖 16 位节内骨号、同源不同分块、过时设置、活动骨和源点表。三套原创成品共 6 章与独立重烘焙完全相同，内容编号 1cbd8594 / f45a6b30 / 98009c21。《双灯渡》的 UE 输入被交付检查拒绝。见 checks/m14-sections.json 和 checks/m14-release-assets.json。
- **正在做**　M15 评估中断恢复录像、说明文档、AI 指令和协议测试。
- **下一步**　先验证短录像的恢复和音画对齐，再制作完整《潮钟港》录像，整理可独立使用的 Linux 工具和原创游戏。
- **资源缺口**　仅有一个真实单节骨骼样本。多节验收以合成包为准。没有占用云 GPU，真机图形、Windows、Linux Oodle 和完整 UE 源码仍缺。

## 2026-12-20 10:26 UTC · M15 录像中断恢复与 AI 说明

- **当前阶段**　已确认 M14 结项和捕获接口改动在盘。给 record 增加可选 --resume，重新启动时按模拟帧和像素校验恢复绘图，音轨与编码重新生成，不依赖先前残留的 MP4。旧的 .tideclock-film.4.partial 保持不动。
- **已完成**　保存 src/record_cache.rs 和 src/record.rs。断点文件位于成品目录之外，带排他文件锁、编译器和输入包标识、参数、设备、帧摘要及像素 CRC，单次断点预算 4 GB。暂存目录避开旧进程同 PID 的路径。schema2.json 与 AI-PROMPT.txt 补录骨骼节、Linux 原生包和录像接口。
- **已实测**　离线小测试 4/4 通过，含文件锁、不同标识、尾帧截断、坏帧重画、声音相位和视频时钟。见 checks/m15-record-small.log。
- **正在做**　Linux 图形版发布编译、真实进程中断测试和 README 更新。
- **下一步**　短片恢复逐字节比对通过后录制《潮钟港》，继续独立工具和原创游戏交付。
- **资源缺口**　复核 CLOUD_GPU_RESOURCES.md 和本机设备。没有 nvidia-smi、vulkaninfo 或 /dev/dri，使用本地 SwiftShader，不申请云 GPU。

### 2026-12-20 10:28 UTC · M15 短片恢复实测通过，整章开录

- **已实测**　tests/record_resume.py 在第 3 张画面写入后对自建进程组发出 SIGKILL，再损坏第 2 张。错参数按 E_RECORD_CACHE 拒绝并保留断点，恢复时复用其余 2 帧。8 帧短片覆盖 436 帧切镜，12800 样点，视频 0.533333 秒、音频 0.533 秒，首尾 PNG、WAV、JSONL 与 MP4 均与全新录制逐字节相同。绝不覆盖已存在的成品。见 checks/m15-interruption.json。
- **正在做**　使用已单独保留的编译器在 Build/Cloud 内录制《潮钟港》。如进程再次中断，在 Build/Cloud 目录运行以下相同命令即可继续，先检查 tideclock-film/report.json 是否已完成。旧 .partial 保留，不得混入最终包。断点 .tideclock-film.sfrec 预计约 1.1 GB，在成功发布后清除。

```sh
./checks/m15-recorder/specforge record checks/tideclock-m13/game.sfp tideclock-film 1 --size 960x540 --fps 24 --hold 96 --mp4 --resume > checks/m15-film.json
```

### 2026-12-20 10:31 UTC · M15 命令和文档验收完成

- **已完成**　README.md 更新为当前第三人称引擎的制作、游玩、验收、录制和 UE 兼容说明。旧版文档另存 README-spec1.md。完成 schema 2、prompt 和 tests/cli.py 的录制、Linux 原生包与多节资料更新。
- **已实测**　图形版 Rust 测试 127/127 通过。45 次真实命令调用通过，含 5 模板、JSON 错误、单帧 PNG 录像、严格通关、回读、断点清理与已有输出保护。doctor 实测 SwiftShader 321×181 像素读回。Windows GNU cargo check 和玩家元数据检查通过，未在 Windows 执行。见 checks/m15-{linux-tests,win-check,release}.log 与 m15-{doctor,cli,interruption}.json。
- **正在做**　整章录像在后台持续写入独立断点。M16 开始制作带许可和校验清单的独立 Linux 工具包及三套原创成品。
- **下一步**　从解包目录重新做 AI 试玩、WASM、原生虚拟设备和交付隔离测试。随后核验整章录像视频帧、声音、终态及播放内容。
- **资源缺口**　整章录制使用本机 CPU Vulkan，速度不能用于推断实际设备 FPS。未启用外部服务。

## 2026-12-20 10:33 UTC · M16 Linux 独立工具和游戏归档生成

- **当前阶段**　在 Build/Cloud/Delivery-M16 生成本机授权开发工具 SpecForge-Linux-x64.tar.gz（5277787 字节）与原创游戏 SpecForge-Games.zip（10645597 字节），均留在项目内，未外发。目录中有两包的 SHA256SUMS。
- **已完成**　tools/bundle_linux.py 使用明确文件清单，固定归档时间和模式，附 UE 许可、Rust 标准库版权、Linux 依赖清单及许可。工具含原创规格与资产和纯源验收的文字说明与规格，不含 UE 二进制资产、Oodle、存档、断点、源码或编译缓存。游戏包含三份独立网页、《潮钟港》Linux 玩家、控制指南和实机预览，另有包内文件校验清单。
- **已实测**　固定 M16-work/bin 的工具重建三套成品 6 章，严格回读和 tests/release_assets.py 全部通过，网页运行时逐字节匹配本次 WASM，游戏包与重新烘焙完全相同。两包外层 sha256sum 校验通过。见 checks/m16-{originals,bundle}.json。
- **正在做**　tests/linux_bundle.py 从独立临时目录解包验证。整章《潮钟港》录像继续写入断点。
- **下一步**　用解包工具复现 README 的一条命令，做输入、WASM、Linux 原生玩家和包内文件一致性检查。继续按 5.9 曲线源码扩充可控动画。
- **资源缺口**　CPU 软件渲染、虚拟音频和键盘事件不替代真实显卡、声音、浏览器和 Windows 体验验证。

### 2026-12-20 10:36 UTC · M16 独立解包验收完成

- **已实测**　tests/linux_bundle.py 在独立临时目录解开两包，核对 51 个载荷文件及两份包内清单。解包后的工具通过 doctor 图形读回，三套原创规格从包内资产严格检查后与游戏内容编号一致。六章 AI 回灌 2847 条输入记录、289 个事件，实际网页载荷 WASM 完成全部 10607 个模拟帧。README 首条构建命令重新生成的游戏包、HTML、Voyager 和许可文件与交付版逐字节相等。两种敲钟顺序、玩家虚拟输入和音频、1280×720 四次原生图形取样均通过，最终摘要 abf5546a。完整报告 checks/m16-installed.json。
- **正在做**　M17 对照 UE 5.9 CurveEvaluation.cpp 扩展 FRichCurve 加权切线和 AI 采样反馈。保留 M16 独立工具，后续运行时更新另行打包。M15 长录像仍在单独运行。
- **下一步**　先跑局部数学和解析测试，使用本地 UE C++ 函数体作数值对照，再做动画事件、WASM 顶点和旧关卡兼容验收。
- **资源缺口**　原生 smoke 使用的是 SDL2 虚拟设备，网页验收运行内嵌 WASM。两者都不代表物理设备、浏览器 DOM 或硬件帧率已验证。

## 2026-12-20 10:37 UTC · M17 UE 加权动画曲线

- **当前阶段**　src/engine/ue_curve.rs、ue_anim.rs、rig.rs 已接通加权 cubic 轨道。按 UE 5.9 CurveEvaluation.cpp 的切线长度、时间归一化、三次求根和多解选择进行移植，对时间多项式退化的线性、二次及病态情况增加分段求根。普通未加权轨道保留原运算。
- **已完成**　文本支持 时间:值:入斜率:出斜率:入权重:出权重，单侧可写 auto。agent 的轨道返回 curve 和 weighted。打包运行时标记升级到 3.7，防止包含新规格的包误用旧网页和原生玩家，M16 归档不变。
- **已实测**　离线局部数学与解析测试 5/5 通过，含交叉手柄、单侧设置、零权重、退化多项式和错误参数。见 checks/m17-curve-small.log。
- **正在做**　构造本机数值对照，直接编译已授权的 CurveEvaluation.cpp，用最小数学适配层补足未迁移的头文件，不外发源码或参考二进制。
- **下一步**　验证原生 CLI、网页 WASM 顶点和事件启动的一致性。检查旧关卡和 3.6 运行时误配。录像仍在运行。
- **资源缺口**　适配层只能用于局部函数数值比对，完整的 UE 模块构建需要缺失的上游源树和配套工具。

### 2026-12-20 10:42 UTC · M17 曲线数值对照，整章录像实际恢复中

- **已实测**　tests/ue_curves.py 用本地 g++ 13.3 编译真实 5.9 CurveEvaluation.cpp，缺失头文件以临时类型和标准数学函数适配，11 条轨道、649 个内部采样，Rust 核心最大绝对误差 7.14×10⁻⁷。见 checks/m17-cpp-core.json。图形版测试已过 131/131，发布编译器已生成，原生和 WASM 继续构建。
- **中断续录**　M15 录像首次任务退出码 143，.tideclock-film.sfrec 中有 127 条完整帧，未出现半条记录，已用固定版本和原参数重启。两份隐藏 .partial 目录仍保留，均不视为成品。继续跟进直到全章验证完成。

### 2026-12-20 10:44 UTC · M17 原生和 WASM 动画验收完成

- **已完成**　新 ABI 3.7 的编译器、Voyager、voyager.wasm 均已构建，固定副本在 checks/m17-bin。图形版 131/131 测试通过。相同场景在第 15 帧触发 11 条轨道，90 帧结束，摘要 a8942c80。发布版与 UE 函数体对照仍为 649 点、最大误差 7.14×10⁻⁷。tests/weighted.mjs 比对 693 次原生采样与实际 WASM 绘制缓冲的 16632 个顶点，最大误差约 1.36×10⁻⁶ 米。见 checks/m17-weighted.json。
- **已实测**　四章新运行时通关与第 4 章第 3113 帧旧档恢复、三次重试、《潮钟港》两条路线均通过。混入任一旧版 3.6 原生或网页运行时时明确拒绝，未生成成品。见 checks/m17-{wasm-voyage,wasm-tideclock,solutions,runtimes}.json。
- **正在做**　M18 参考 SplineComponent.cpp 的五点高斯积分和按距离重参数化，新增样条移动与可接管的轨道分镜。M15 录像已越过第 127 张中断处，继续录制。
- **下一步**　验证弧长与连续视线安全，再接入文本解析、绘制、agent 和跨端回放。
- **资源缺口**　同前。使用主机 CPU，没有开通外部服务。

## 2026-12-20 10:47 UTC · M18 路径和分镜小样

- **当前阶段**　已接入 spline、travel、railshot 三条文本指令，运行时版本更新为 3.8。早期直线镜头和普通轨道继续保留。
- **已完成**　src/engine/ue_spline.rs 参考 FSplineCurves 的五点高斯积分、10 步重参数化表，支持开放、闭合、线性、三次路径。移动装饰实例可朝向切线，与局部动画组合。新增定点或移动目标的轨道镜头，检查整段水平视线，支持现有事件、重试和玩家接管。agent 报告路径和当前位置。
- **已实测**　独立样条数学测试 4/4 通过。连入场景后 7/7 通过，含长度数值积分、非均匀控制点、闭合接缝、采样点之间的视线穿越、装饰物位姿、接管、重试和非法参数。见 checks/m18-spline-{small,scene}.log。
- **正在做**　构建 Linux 和 WASM，用实际 C++ 弧长函数交叉校验，并构造原创飞行关卡。
- **下一步**　检查 AI 观测、顶点和镜头逐帧一致性，再做原创关卡实测和视觉调整。M15 录像已恢复到超过 180 张，仍在录制。
- **资源缺口**　装饰样条不驱动碰撞体，镜头的数学检查不能证明实景中无遮挡。真实硬件渲染仍缺。

### 2026-12-20 10:53 UTC · M18 参考弧长与逐帧跨端验收

- **已实测**　Linux 图形版 138/138 测试通过。tests/ue_splines.py 从授权的 SplineComponent.cpp 在本机内存中取出 FSplineCurves::GetSegmentLength 函数体，以临时双精度向量和独立查表适配。20.02086 米机位路径、13.95545 米目标路径在 121 帧中完成 363 个位置对照，包括 4 位小数文本舍入的最大误差 0.000077 米。tests/splines.mjs 直接检查 121 帧 WASM 相机视场、方向和 2904 个物体顶点，位置最大差 0.000076 米，180 帧通关，摘要 8b7373fd。重试和中途接管通过。见 checks/m18-{cpp-spline,spline-wasm}.json 和 m18-full-build.log。
- **正在做**　M19 原创样例《星鲸归航》，用有多关节连续权重和独立材质分区的飞鲸验证航线、镜头、任务和战斗组合。此前游戏和压缩包保留不改。整章录像已累计超过 240 张完整画面。
- **下一步**　先做 GLB 生成器、网格实读和变形小测，再写可玩路线与分镜并检查画面。
- **资源缺口**　仍未验证硬件显卡和完整 UE 模块。局部 C++ 数值比对的用途与适配范围见 tests/ue_splines.py。

## 2026-12-20 11:00 UTC · M19 原创飞鲸模型落盘

- **当前阶段**　原创关卡《星鲸归航》制作中。M18 的加权曲线、双路线和四章旧档跨端回归也已完成。
- **已完成**　tools/make_starwhale.py 只用 Python 标准库生成 examples/assets/starwhale.glb，含连续躯干蒙皮、独立胸鳍和尾鳍、七个材质图元、星图及内嵌程序纹理。1666504 字节，SHA-256 c1b8e02f81cb03bc492e07246632acc8e65fef4f2c60554d9a850623f0e47e5a。
- **已实测**　model 命令读取 25850 顶点、40686 三角形、8 骨骼、1 图片、槽 0 到 6。隔离模型小样烘焙、回读并实际绘制第 0 和第 69 帧。见 checks/m19-mesh.json、checks/m19-study/{side,below}.png。模型小样是限时渲染测试，不是可玩关卡。
- **正在做**　写巡航航线、近景分镜、海岛探索与战斗。整章《潮钟港》仍在 CPU 上录制。
- **下一步**　校验交互路线和关键镜头，调整视觉遮挡，检查变形、存档和跨端回放。
- **资源缺口**　当前不需外部额度。硬件帧率、真实浏览器与 Windows 运行尚未完成。

### 2026-12-20 11:13 UTC · M19 原创关卡首次通关

- **已完成**　examples/starwhale.game 已保存。两条同步的三维轨迹驱动飞鲸与相机注视点，第三条路径驱动机位。飞鲸的 8 骨角色配有躯干、胸鳍和尾鳍轨道，起航、星光换色、射击破锁、过桥、营火、斥候、首领及归航出口均有任务反馈。
- **已实测**　严格含资产校验和首次 Linux 原生与网页打包通过。首版 1329 个模拟帧，41 个事件，摘要 64ad4292，内容编号 fa9d446d。见 checks/m19-check-v1.json、m19-build-v1.json 与 starwhale-v1/。尚待镜头和交互验收。
- **正在做**　检查起始、起航、切回、桥头和首领战画面。M15 整章录像断点已超过 400 张独立画面，进程仍在运行。

### 2026-12-20 11:17 UTC · M19 镜头问题复现与第二版

- **发现**　第一版虽能通关，但第 88 帧机位进入树冠，第 188 帧仍有大块枝叶，第 403 帧屋顶挡住飞鲸。参考 checks/m19-v1-{0088,0188,0403}.png。仅靠数学视线校验和获胜回放不足以检查构图。
- **已修正**　换用黄昏光线，调整树、旗帜和高塔，重排机位样条。二版相同输入仍以 1329 帧、64ad4292 获胜，见 checks/starwhale-v2.sfp、m19-check-v2.json 与 m19-v2-*.png。重看起飞和屋顶段，飞鲸主体已可见，正在核对其余帧。M15 第二轮进程退出码 143，已按原参数在同一断点继续。
- **正在做**　新增基于实际静态三角形的无头镜头检查，给出遮挡者、行号和时间范围。之后继续关卡成品验收。

### 2026-12-20 12:54 UTC · M19 实际三角形镜头检查与跨端交付回归完成

- **已完成**　`specforge occlusion` 现在只验收目标轨道镜头仍在播放的帧，读取实际静态 `Geo` 三角形并报告三角形编号、距离和跳过的非镜头帧。第二版《星鲸归航》在 1329 帧、每 15 帧取样中有 28 个有效镜头采样，61 个镜头结束后的玩家跟随帧明确跳过，755388 个静态三角形全部无阻挡。当前交付包又逐帧检查了 421 个有效镜头采样，909 个非镜头帧跳过，仍为零阻挡。完整报告见 `Build/Cloud/checks/m19-occlusion-v2.json`、`m19-v3-occlusion-full.json`，脚本回归见 `m19-occlusion-test.log` 和 `m19-v3-occlusion-test.log`。
- **已实测**　以源码当前版本重新完成 Linux Vulkan 软件渲染构建，生成 `Build/Cloud/checks/starwhale-v3/`。严格烘焙、回读和通关仍为 1329 帧、41 事件、摘要 `64ad4292`、内容编号 `6d975ee9`。Linux 图形 crate 138/138 测试通过。`verify --strict`、WASM 逐帧运行（755388 静态三角形、PCM 峰值 12130）、原生 AI agent（169 请求、153 条输入）和 SwiftShader 绘制均通过。报告见 `m19-v3-build.log`、`m19-v3-linux-tests.log`、`m19-v3-verify.json`、`m19-v3-wasm.json`、`m19-v3-agent.json`、`m19-v3-render.json`、`m19-v3-occlusion.json`。
- **交付隔离**　`tests/m19_release.py` 核对 9 个载荷文件、网页内嵌游戏和 WASM 逐字节一致、全新严格 cook 逐字节一致，排除 UE `.uasset`、SkeletalCube、Oodle 和录像断点。见 `m19-v3-release.json`。本次构建使用本机 SwiftShader CPU Vulkan，不能代表真实 GPU 帧率，真实浏览器、Windows 和完整 UE 模块仍未验证。
- **下一步**　M15 长录像已在后续记录中发布。接下来评估把 M19 的镜头遮挡检查接入默认严格验收流程，并继续扩展 AI 文本协议和 UE 资产覆盖。资源缺口仍为真实多节 UE 样本、硬件显卡、Windows、Linux Oodle 和完整 UE 源码。

### 2026-12-20 13:16 UTC · M15《潮钟港》长录像恢复发布完成

- **已完成**　使用原始 M15 录制编译器从 `.tideclock-film.sfrec` 恢复并发布 `Build/Cloud/tideclock-film/`。成品报告为 587 帧、1367 末帧、24.458333 秒、H.264/AAC，终态摘要 `abf5546a`。录像断点参数与原编译器保持一致，恢复了 454 次绘制，完成后自动删除断点；5 个旧 `.partial` 目录保留且未混入成品。
- **已验收**　`m15-film-verify.json` 核对帧索引、首尾 PNG、587000 个 24 kHz 单声道音频样点、MP4 轨道、尺寸 960×540、时长和终态。`ffprobe` 识别 H.264 视频与 AAC 音频，视频字节 SHA-256 为 `548b9babdf0a686a7f3074a362089eb3d597f8dd85983d62ef9a28bc51e00f5f`。
- **当前阶段**　M19 已完成原创关卡、逐帧实际三角形镜头检查、Linux/WASM/原生回归和交付隔离。M15 长录像也已发布。下一步可把 `occlusion` 检查纳入严格构建选项，并继续扩展 AI 文本协议和 UE 资产覆盖。

### 2026-12-20 13:20 UTC · M20 AI 镜头验收说明接入完成

- **已完成**　将 `occlusion GAME.sfp CHAPTER TARGET_PART FROM TO STEP` 的逐帧静态三角形检查写入 `AI-PROMPT.txt`、README 和 schema 2。文档明确 `blocked_samples` 必须为零，以及镜头结束后的 `skipped_non_shot` 含义。核心测试 136/136 通过，Linux 图形版此前 138/138 通过。
- **已实测**　新图形工具重新构建到 `Build/Cloud/checks/starwhale-v4/`。提示词和 schema 均能从编译器查询到遮挡命令，`doctor --render` 的 SwiftShader 读回通过，原创包 9 文件隔离、嵌入 WASM、全新严格 cook 和静态三角形抽样均通过。见 `m20-docs-build.log`、`m20-docs-core-tests.log`、`m20-doctor.json`、`m20-prompt-occlusion.log`、`m20-schema-occlusion.log`、`m20-release.json` 和 `m20-occlusion.json`。
- **下一步**　继续扩展 AI 文本协议与 UE 资产覆盖，优先补齐真实多分区 SkeletalMesh 样本，再评估把逐帧遮挡检查作为 `build --strict` 的可选验收阶段。硬件 GPU、真实浏览器、Windows、Linux Oodle 和完整 UE 模块仍缺。

### 2026-12-20 14:55 UTC · M21 严格构建镜头遮挡验收完成

- **已完成**　`build --strict --occlusion TARGET_PART` 已可选接入逐帧静态三角形检查，旧的普通严格构建保持兼容。只有使用 `build` 且同时启用 `--strict` 才接受该参数，缺少目标、目标 ID 不存在和遮挡会分别给出可读诊断。遮挡失败返回 `E_OCCLUSION`，不会发布半成品目录。`report.json` 在成功时附带每章 `occlusion` 结果。
- **已实测**　中断前源码完整落盘，经单任务 `cargo check`、核心 136/136 测试和新二进制参数错误路径验证。故意遮挡的无碰撞墙体实际触发 `E_OCCLUSION`。`tests/build_occlusion.py` 验证原构建兼容、120 个逐帧镜头采样通过、故意遮挡拒绝、目标不存在拒绝、缺少 `--strict` 拒绝。见 `m21-cargo-check.log`、`m21-core-tests.log`、`m21-build-occlusion-test.json`。
- **已实测**　`Build/Cloud/checks/starwhale-v5/` 通过图形版完整构建、421 个有效镜头帧零遮挡、严格回读、WASM、AI agent 169 请求和 9 文件原创交付隔离，摘要 `64ad4292`、内容编号 `6d975ee9` 未变。`doctor --render` 软件 Vulkan 读回通过。见 `m21-starwhale-build.log`、`m21-v5-{verify,wasm,agent,release}.json` 和 `m21-doctor.json`。
- **下一步**　继续 AI 文本协议和 UE 资产覆盖，优先真实多分区 SkeletalMesh 样本。当前为低内存主机，长编译继续限制并行度。硬件 GPU、真实浏览器、Windows、Linux Oodle 和完整 UE 模块仍缺。

### 2026-12-20 15:01 UTC · M22 真实多分区样本已定位，正在验收

- **已核对**　M21 的源码、单任务检查和回归报告已保存。上次中断前的样本探测进程正常退出。依据本地 `UE5/Engine/Build/Commit.gitdeps.xml` 的官方依赖清单，在 `Build/Cloud/checks/ue-local/` 单独校验压缩长度、解包长度与包哈希、资产长度与哈希。
- **已实测**　`Templates/TemplateResources/Standard/Vehicles/Content/OffroadCar/SKM_Offroad.uasset`（SHA-1 `afdd8eee66f594fff522680a625f19585fb7c502`）为 UE5 文件版本 1004。现有读取器实际解析 3 个分区、3 个材质槽、46 根骨骼、35788 顶点、52620 三角形。节内 BoneMap 长度分别为 21、4、8。报告见 `m22-ue-sample-probe.log`、`m22-offroad-skeleton.json`。版本 1010 和 1011 的另外三个候选仍会显式拒绝。
- **正在做**　将这个样本变成可复验的独立本地测试，检查严格烘焙、回读、运行时分区与形变，并确认原创交付没有引入官方资产。当前可用内存较少，保持单任务。

### 2026-12-20 15:05 UTC · M22 真实三分区骨骼资产全链路验收完成

- **已完成**　`tools/ue_fixture.py` 按授权源码树的依赖清单核对选定样本，默认离线，可显式读取本地依赖包或下载指定官方依赖。限制来源与大小，核对包及资产哈希和固定 SHA-256。验收场景放在 `tests/fixtures/ue-offroad.game`，测试的 UE 项目、归档和截图只存在于临时目录。README 已更新。
- **已实测**　真实 SKM_Offroad 三个分区的骨号表、材质名和索引边界逐项通过。删除临时项目源网格后，严格回读、原生 agent 和 WASM 均在 120 帧通关，摘要 `18c1f7b0`、内容编号 `f016df74`。第 30 帧仅左车车轮槽换色，第 90 帧 HUB_FR 转向结束。实际 WASM 顶点流中三节分别有 2559、735、0 个位置和法线变化，UV 及静态对照车未变，52620 个三角形全部在各自槽内。两次 640×360 SwiftShader CPU Vulkan 读回通过。无效材质、骨骼和项目路径共 4 例拒绝，损坏依赖 5 例拒绝。报告见 `m22-offroad-{source,native,full}.json`、`m22-default-source.json`、`m22-source-errors.json`。
- **交付隔离**　将《星鲸归航》的原创 GLB 哈希和路径加入统一白名单，9 文件、内嵌归档、WASM 和全新烘焙逐字节通过。《双灯渡》和三分区场景均被拒绝进入原创交付，见 `m22-release.json`。
- **下一步**　扩展 AI 的逐帧镜头观测协议，纠正静态目标自遮挡、局部轨道位姿、空分镜验收和错误定位，降低长回放开销。继续研究 1010、1011 真实资产的自定义版本和软顶点精度。资源缺口仍为硬件 GPU、真实浏览器、Windows、Linux Oodle 和完整 UE 模块。

### 2026-12-20 15:09 UTC · M23 镜头检查核心小测通过，正在接入协议

- **已完成**　抽取绘制与观测共用的部件姿态，静态绘制记录地形、散布和部件的三角形范围。新 `src/visibility.rs` 用每批至多 32 个连续三角形的包围盒层次索引，排除目标自身、保留原编号并取最近命中。
- **已实测**　单任务 `cargo check` 和 4 项小测通过。300 条射线与直接遍历对照一致，验证近远遮挡、自遮挡、镜头外目标、UE 负缩放及局部轨道与实际绘制中心一致。见 `m23-placement-check.log`、`m23-visibility-small.log`。
- **正在做**　切换为单次顺序重放，接入构建和 agent。新模块当前尚未接入用户命令，完成后会另记验收结果。

### 2026-12-20 15:17 UTC · M23 只读镜头协议和严格分镜验收完成

- **已完成**　新增协议 2 文本与 JSONL `visibility TARGET_PART [WIDTH HEIGHT]`。复用本章静态三角形索引，切章清空，返回当前机位、中心、屏幕投影、分镜名、画面内状态、最近阻挡者及行号。独立 `occlusion` 与严格构建支持 `--shot`，改为单次顺序回放，省略无关动态网格。严格模式无有效帧报 `E_NO_SHOT`，遮挡报 `E_OCCLUSION` 和章节、目标、最近阻挡者及首段帧范围。单独检查返回完整阻挡帧和区间，非数字参数、零步长和重复参数均拒绝。README、schema 2、AI 提示词已同步。
- **已实测**　核心 140/140，Linux 图形版 142/142。三章小场景 90 帧中有 60 帧被近墙阻挡，检测到第 6 行、第 6–65 帧、2.5 米远的近墙，另一个机位 30 帧全过。20 条 agent 请求验证 ID 回显、失败不推进、只读及跨章缓存。旧严格构建与启用验收的归档相同，失败不发布。见 `m23-core-tests.log`、`m23-linux-build.log`、`m23-visibility-release.json` 和 `m23-build-occlusion.json`。
- **交付回归**　SwiftShader 软件 Vulkan、Linux 原生玩家与 WASM 已重新编译。新 `Build/Cloud/checks/starwhale-v6/` 和 v5 的 game.sfp 字节相同。1329 帧、摘要 `64ad4292`、内容编号 `6d975ee9`，755388 个静态三角形，421 个分镜帧均在画面内且无遮挡。发布版一次独立全扫描约 0.58 秒，仅为该主机的无头检查耗时。严格回读、旧包、agent、WASM、交付隔离见 `m23-{timing,verify,old-archive,agent,wasm,release}.json`。
- **限制与下一步**　静态射线只检查参考姿势中心，不覆盖动态遮挡、材质透明度和骨骼形变轮廓。M24 按包内自定义版本扩展 UE 骨骼读取。已核对本地 5.9 序列化代码与 Epic 5.5 API 枚举。UE5MainStream 的 IncreasedSkinWeightPrecision 为 90，UE5ReleaseStream 的 AddClothMappingLODBias 为 15。硬件 GPU、真实浏览器、Windows、Linux Oodle 和完整 UE 模块仍缺。

### 2026-12-20 15:20 UTC · M24 自定义版本与真实样本解码小测通过

- **已完成**　包头读取并保留自定义 GUID 版本表，拒绝重复键。按版本选择 124 或 136 字节软顶点，区分空的逐级衣料映射和实际衣料数据。1010、1011 另校验导出表的属性段边界。仍只读取受支持的未烘焙单 LOD 布局。
- **已实测**　8 项已有骨骼单测通过。6 份真实样本解码成功，其中 DefaultSkeletalMesh 有一层空衣料映射；1010 的 ValveIndex 与 OculusTouch 分别为 7447/11418 顶点、8933/13232 三角形。1011 Biped 模板有 161 根参考骨骼，但只有 6 个顶点和 2 个三角形，不能算作完整角色资产。见 `m24-small.log`、`m24-probe.log` 和 `m24-*-skeleton.json`。
- **正在做**　合成包验证版本边界、16 位权重保真、异常衣料和脚本段，真实资产做烘焙回读及跨端形变。已在清单定位 Linux x64 Oodle，稍后仅在本地开发机验证，不随工具或游戏交付。

### 2026-12-20 15:25 UTC · M24 UE5 自定义版本及 16 位蒙皮权重验收完成

- **已完成**　`probe.asset.custom_versions` 返回按 UE FGuid 四个小端整数解读的版本表。骨骼读取器增加 1010、1011 的受支持布局，`skeleton` 返回 `streams`、`skin_weight_bits`、步长和空衣料映射层数。读取旧权重遵循 FSoftSkinVertex 的双字节复制规则，新权重完整保留。没有放开未验证的线框流、多 LOD、非空衣料或禁用节。
- **已实测**　核心 141/141 通过，新增精度单测覆盖 1/65535、65534/65535、所有非零 u8 权重及 24 个截断位置。版本化合成包 8 个通过、33 个异常拒绝，旧合成包 7 个通过、47 个异常拒绝。见 `m24-core-tests.log`、`m24-versions-release.json`、`m24-sections-release.json`。
- **跨端与隔离**　图形编译器重新构建，真实四网格场景原生与 WASM 同为 90 帧、摘要 `ef5bdc26`、内容编号 `0d314aa6`。两份 1010 控制器的扳机分别带动 289 和 313 个顶点，其他顶点和 UV 未变。两次 640×360 SwiftShader 软件绘制通过。三节车和《双灯渡》复验摘要仍为 `18c1f7b0`、`ded754e9`。原创白名单拒绝三份 UE 场景，见 `m24-{streams-full,offroad,source,release}.json`。
- **下一步**　M25 按官方清单核对 Linux 2.9.10 开发组件及加载路径，验证真实压缩静态网格、纯源地图和不带该组件的交付物。完整包与切片哈希已验证，尚未在编译器内加载。其他资源缺口为硬件 GPU、真实浏览器、Windows 和完整 UE 模块。

### 2026-12-20 15:29 UTC · M25 Linux 开发组件与源网格实测检查点

- **已完成**　官方清单的 Linux x64 2.9.10 开发库已按 `tools/ue_codec.py` 还原到指定 UE 树的 Shared/EpicGames.Oodle 路径，长度 685360、SHA-256 `ed7e98f70be1254a80644efd3ae442ff61f854a2fe9debb0b978b95289884e9c`。仅主机导入器按需加载，验证 GLib SHA-256 后将副本加写入/增减/封印锁，再由动态加载器打开该内存文件。无压缩的资源不需要库。新增 `doctor --ue UE_ROOT` 可选自检。未改变账号配置或系统共享库路径。
- **已实测**　两项小测通过。27 份真实 StaticMesh 全部解码，3 份 Texture2D 全部解码。用缺库的临时根目录对照，27 份网格和 1 份 2048×2048 纹理确需 Oodle。4 张地图无需 --reuse 即可转换到文本并通过严格玩法检查，共 25 组件。FourCubes 通过严格地图转换，另 3 张仍因天空尺寸、变换范围或材质覆盖有明确拒绝。见 `m25-{installed,installed-verify,cube-debug,cone-debug,corpus}.json`。
- **正在做**　将单次探测固化为回归，核验损坏开发库、纯源烘焙与 Windows 旧报告的几何一致性、真实 WASM 和绘制。继续保持交付包不包含开发组件或 UE 独立资产。

### 2026-12-20 15:33 UTC · M25 Linux Oodle 与纯源地图回归完成

- **已完成**　Linux x86-64 glibc 编译器按需从指定 UE 开发树读取并校验 EpicGames.Oodle 2.9.10。仅本机该目录增加已验证开发文件。新增 `doctor --ue UE_ROOT` 与 `E_CODEC`，不传该参数时不加载库。工具包和玩家不携带该库。开发依赖检查器、恢复方法和 AI 提示已落盘。此项资源缺口已解决。
- **已实测**　143/143 核心测试通过。图形发布版 `doctor --ue ... --render` 通过，`tests/ue_compressed.py` 覆盖 27 个真实压缩网格（合计 211576 三角形，3 个多材质）、3 个纹理（含 2048×2048 压缩源图），以及缺失、截短、等长篡改和符号链接的库。导入无需旧 SFP。四张地图的 25 个实例与旧 Windows JSON 的资产、枢轴和包围盒逐项匹配，原生与 WASM 均在 62 帧通关，四次 481×271 软件 Vulkan 读回成功。见 `m25-core-tests.log`、`m25-linux-build.log`、`m25-doctor.json`、`m25-compressed-{core,full}.json`、`m25-release.json`。
- **边界**　严格地图导入只通过 FourCubes（8 个外部包，6 个实例，2 项材质覆盖）。Template_Default、TimeOfDay_Default、VR-Basic 分别仍有天空尺寸、变换范围或复合材质覆盖问题。三者的非严格转换结果均通过严格玩法回放。以上仅验证静态组件、简化碰撞与新生成的试玩路线，不含原地图蓝图或完整材质图。
- **下一步**　复核浏览器运行条件。继续调查 VR-Basic 地板材质，清单中的 M_Floor_01 已验证并缓存，直接输入提取报告显示底色、粗糙度和自发光均为复合表达式。其余资源缺口为真实显卡、完整浏览器显示与输入、Windows 运行环境以及完整 UE 模块。

### 2026-12-20 15:36 UTC · M26 浏览器条件核验

- **已实测**　本机 Chromium Headless Shell 探针通过，真实页面返回 WebGL 2、ANGLE Vulkan 1.3 和 SwiftShader Device (Subzero)。新增 `tests/browser_probe.py`，只验证这一无网络探针。
- **未完成项**　打开 `starwhale-v6/play.html` 后 WASM 和 WebGL 初始化开始，持续软件 `ReadPixels` 造成 GPU stall，Headless Shell 最终销毁渲染器，未生成截图。该结果保留在 `checks/browser/m26-run-23346`、`m26-shot-23653` 和 `m26-browser-probe.json`，不能算完整浏览器 DOM、输入、WebAudio 或合成显示验收。未改浏览器策略、未开端口。
- **正在做**　补齐 M26 的纯源地图与材质图边界报告，保持复杂材质显式回退，不把复合表达式误写成常量。

### 2026-12-20 15:46 UTC · M26 材质图边界与低并行回归完成

- **已核对中断改动**　`forge.rs` 的 `build --strict --occlusion` 改动完整落盘。低并行 `cargo check`、Linux debug 构建和 `tests/build_occlusion.py` 均通过，普通严格构建仍兼容，120 个分镜采样通过，故意阻挡、缺目标和缺少 `--strict` 均给出明确错误且不发布输出。
- **已修订**　`src/material.rs` 的只读材质图清单原先用 Rust 集合调试格式，不能作为 JSON 读取。现输出稳定的 `graph_nodes` JSON 数组，并增加回归断言。授权 `M_Floor_01.uasset` 报告 7 类节点（`LinearInterpolate`、`Multiply`、`ScalarParameter`、`TextureCoordinate`、`TextureSample`、`VectorParameter`、`VertexColor`），`computed_graph` 仍为 `false`，BaseColor、Roughness 和 EmissiveColor 继续明确报告复杂表达式未转换，未伪造常量。见 `Build/Cloud/checks/m26-floor-material-v3.json`、`m26-material-tests-v3.log`。
- **已实测**　核心测试 144/144 通过，Linux debug 编译器、Voyager 和 WASM 构建通过。浏览器探针仍返回 WebGL 2、ANGLE Vulkan 1.3、SwiftShader，游戏页持续软件 `ReadPixels` 会触发 renderer stall，未把它记作完整 DOM、输入、WebAudio 或截图验收。交付隔离重新通过，原创 `starwhale-v6` 仍为 9 文件，内嵌游戏、WASM 和全新严格 cook 一致，官方资产排除。见 `m26-core-tests-v3.log`、`m26-linux-build-v2.log`、`m26-browser-probe-test-v2.json`、`m26-release-isolation-v2.json`。
- **当前阶段**　M27 评估把材质图节点清单透传到纯源地图的 `material_library`，并继续扩展 AI 文本协议与真实 UE 资产覆盖。复杂图保持只读、可解释回退，不实现未经验证的完整 shader 求值。
- **资源缺口**　仍无真实硬件 GPU、完整浏览器显示与输入、Windows 运行环境和完整 UE 模块。当前图形回归使用 SwiftShader CPU Vulkan，不能推断硬件帧率。官方 UE 资产只在本地授权验收，不进入原创交付包。

### 2026-12-20 15:48 UTC · M27 材质检查协议和 AI 文档完成

- **已完成**　把 `specforge material MATERIAL.uasset` 的只读合同写入 `schema2.json`、`AI-PROMPT.txt` 和 README。协议明确 `graph_nodes` 只代表表达式类别，`computed_graph=false`、`unresolved` 和 `fallback_channels` 必须保留，AI 不得把复杂 UE 材质图当成已求值常量。
- **已实测**　新增 `tests/material_report.py`，对授权 `M_Floor_01.uasset` 验证 JSON 可解析、节点数组排序稳定、7 类节点完整、复杂表达式显式回退。schema JSON 读取通过，核心测试仍为 144/144。报告见 `Build/Cloud/checks/m27-material-report.json` 和 `m27-core-tests.log`。
- **正在做**　继续做 M28 的真实 UE 资产覆盖和协议回归，优先把材质清单纳入 `map-info`/`import-map` 的纯源报告，并验证无材质图求值时的严格错误路径。
- **资源缺口**　与 M26 相同。没有真实 GPU、稳定完整浏览器显示/输入、Windows 和完整 UE 模块。SwiftShader 结果只用于功能读回，官方资产只留在本地授权验收目录。

### 2026-12-20 15:51 UTC · M28 纯源地图材质图透传与严格回退完成

- **已实测**　用本地授权 UE `VR-Basic.umap` 和隔离的开发根目录回归 `import-map`。16 个静态网格组件、14 个碰撞代理和玩家起点成功转换。`material_library` 透传 `M_Floor_01` 的 7 类 `graph_nodes`、`computed_graph=false` 及 3 条复杂表达式 `unresolved`，未生成伪造材质声明。非严格报告的 `override_fallbacks=1` 与材质回退原因一致。
- **严格边界**　同一来源运行 `import-map --strict` 返回 `E_MAP`，明确拒绝 1 个无法映射的材质覆盖且不留下目标文件。新增 `tests/map_material.py` 固化成功报告和严格失败路径，见 `Build/Cloud/checks/m28-map-material-test.json`、`m28-vrbasic-material-v4.json` 和 `m28-vrbasic-material-strict.json`。
- **交付隔离**　隔离根目录、Oodle 和 UE `.uasset` 仅用于本地检查，未写入原创游戏包。下一步 M29 继续扩展真实 UE 资产覆盖，优先把纯源地图的材质回退信息接入 AI 可读的错误行定位，并复验旧包兼容。
- **资源缺口**　仍没有真实硬件 GPU、稳定完整浏览器显示/输入、Windows 或完整 UE 模块。当前地图读回使用本机 CPU Vulkan，不能推断 3A 硬件性能。

### 2026-12-20 15:55 UTC · M29 材质回退位置诊断与旧包回归完成

- **已修订**　`import-map` 新增 `override_fallback_details`，每项包含地图组件、生成部件、槽位、UE 材质路径和回退原因。`--strict` 的 `E_MAP` 诊断直接嵌入首项结构化位置，AI 可以定位到 `frozen_Room_0` 的槽 0，而无需扫描整份地图报告。
- **已实测**　VR-Basic 纯源转换仍为 16 个组件、14 个碰撞代理，材质清单 7 个节点保持稳定。非严格报告回退详情准确指向 `/Engine/VREditor/BasicMeshes/M_Floor_01`。严格转换返回 `E_MAP`，消息含组件、部件、槽位和材质路径，目标文件不存在。见 `m29-vrbasic.json`、`m29-vrbasic-strict.json`、`m29-map-material.json`。
- **回归**　低并行 `cargo check`、Linux debug 编译器/Voyager/WASM、核心 144/144、`build_occlusion.py`、材质合同和地图材质脚本均通过。`starwhale-v6` 9 文件交付隔离、内嵌 WASM、全新严格 cook 和旧包字节一致仍通过，见 `m29-release-isolation.json`。
- **下一步**　M30 继续覆盖另一个真实多分区或压缩 UE 样本，补齐回退项的稳定排序和协议版本说明，再做完整交付包回归。官方源资产仍只在隔离验收目录使用。
- **资源缺口**　真实硬件 GPU、稳定完整浏览器显示/输入、Windows 和完整 UE 模块仍缺。CPU Vulkan 和 SwiftShader 只能证明功能路径，不能代表 3A 硬件性能。

### 2026-12-20 15:56 UTC · M30 回退协议版本化说明与三分区样本复验完成

- **已完成**　`schema2.json` 和 `AI-PROMPT.txt` 记录 `override_fallback_details` 合同。详情按地图顺序提供 `component`、`part`、`slot`、`asset`、`reason`，严格错误带出第一项，便于 AI 直接定位材质覆盖失败。
- **已实测**　当前编译器再次读取真实 `SKM_Offroad`，3 节、3 槽、46 根骨骼、35,788 蒙皮顶点、52,620 三角形与既有结果一致。schema JSON 合法，核心 144/144 通过。见 `Build/Cloud/checks/m30-offroad-skeleton.json`、`m30-core-tests.log`。
- **正在做**　M31 继续复验压缩 StaticMesh/Oodle 与旧原创包兼容，并把新回退字段纳入最终发布前的全套检查。官方资产、隔离 Oodle 和临时地图根目录保持在本地检查范围。
- **资源缺口**　真实硬件 GPU、稳定完整浏览器显示/输入、Windows 和完整 UE 模块仍缺。所有图形结果继续标记为 CPU Vulkan/SwiftShader 功能验证。

### 2026-12-20 15:57 UTC · M31 Oodle 压缩资产与旧包兼容回归完成

- **已实测**　`tests/ue_compressed.py` 在当前编译器上重新覆盖 27 个真实 StaticMesh、211,576 个三角形、3 个多材质网格、3 个 Texture2D（含 1 个压缩纹理），并拒绝缺失、截短、篡改和符号链接的 Oodle 库。4 张纯源地图仍全部完成严格玩法回放，FourCubes 严格转换通过，其他地图的天空、变换或材质边界继续明确记录。
- **协议回归**　测试现在检查 `override_fallback_details` 数量与每项的 `component`、`part`、`slot`、`asset`、`reason` 字段，未改变旧 `override_fallbacks` 数值或旧包格式。
- **交付边界**　Oodle 与官方 UE 资产只用于本地授权验收，未进入原创交付包。下一步 M32 做一次完整发布前检查，核对 schema、AI 提示、Linux/WASM 产物和 `starwhale-v6` 旧归档的字节兼容。
- **资源缺口**　真实硬件 GPU、稳定完整浏览器显示/输入、Windows 和完整 UE 模块仍缺。压缩资产检查证明导入路径，不代表硬件解压或 3A 帧率。

### 2026-12-20 15:59 UTC · M32 发布前全套检查完成

- **文档与二进制一致性**　发现 Linux debug 成品曾落后于 schema/提示词修改，已用最新源码重建 `build.sh --skip-tests --debug`。`specforge schema 2` 与 `schema2.json`、`specforge prompt` 与 `AI-PROMPT.txt` 逐字节一致，分别为 15,213 和 3,070 字节，见 `m32-docs-match.json`。这是构建产物问题，已在发布前修正。
- **最终回归**　`build_occlusion.py` 的普通构建兼容、120 个采样、阻挡拒绝、缺目标和 strict 参数错误全部通过。`starwhale-v6` 交付包仍为 9 个文件，归档 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8`，全新严格 cook、内嵌 WASM、旧包和官方编辑器资产隔离均通过。见 `m32-build-occlusion-final.json`、`m32-release-isolation-final.json`、`m32-release-assets-final.json`。
- **浏览器边界**　本机 Chromium Headless Shell 探针通过 WebGL 2、ANGLE Vulkan 1.3 和 SwiftShader，但成品持续 `ReadPixels` 仍触发 renderer stall。因此没有声称完整浏览器 DOM、输入、WebAudio 或截图验收。见 `m32-browser-probe-final.json`。
- **下一步**　M33 做最终状态快照和交付目录清洁检查，确认临时 UE 根、官方资产、Oodle、浏览器缓存和半成品均不在原创交付包中，并继续保留可复现的本地验收报告。
- **资源缺口**　真实 GPU、稳定完整浏览器显示/输入、Windows 和完整 UE 模块仍缺。CPU Vulkan/SwiftShader 结果只用于功能路径验证。

### 2026-12-20 16:00 UTC · M33 交付目录清洁检查完成

- **已核对**　`Build/Cloud/checks/starwhale-v6` 恰好包含 9 个预期文件，全部为独立非链接非空文件。归档内容编号 `6d975ee9`、游戏包 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8` 未变。目录不含 `.uasset`、Oodle、录像断点或临时源项目，`report.json` 的 `ue_packaged=false`。见 `m33-clean-final.json`。
- **结论**　官方 UE 资产、隔离 Oodle、浏览器缓存和临时地图根目录仍在交付目录之外。`release_assets.py`、`m19_release.py`、文档逐字节匹配、核心测试和遮挡严格构建均已在 M32/M33 复验。
- **当前阶段**　M34 可继续做真实浏览器替代路径或更多 UE 材质/骨骼样本，但完整浏览器显示、硬件 GPU、Windows 和完整 UE 模块仍是外部资源依赖。当前可复现交付包与本地验收边界已稳定。
- **资源缺口**　没有真实 GPU、稳定完整浏览器 DOM/输入/WebAudio、Windows 或完整 UE 模块。不能把当前 CPU Vulkan/SwiftShader 结果表述为 3A 性能。

### 2026-12-20 16:02 UTC · M34 严格材质错误顶层结构完成

- **已修订**　`import-map --strict` 的 `E_MAP` 响应新增顶层 `fallback` 对象，同时保留中文 `message`。AI 可以直接读取 `fallback.component`、`part`、`slot`、`asset` 和 `reason`，无需从转义字符串中二次解析。
- **已实测**　VR-Basic 严格回退脚本验证顶层对象准确指向 `frozen_Room_0`、`instance15`、槽 0 和 `M_Floor_01`，目标文件不存在。核心 144/144、Linux debug/Voyager/WASM 构建、遮挡可选验收和 `starwhale-v6` 9 文件交付回归均通过。见 `m34-map-material.json`、`m34-core-tests.log`、`m34-linux-build.log`、`m34-build-occlusion.json`、`m34-release.json`。
- **当前阶段**　M35 做最终版本快照，核对源码、文档、测试、构建产物和 PROGRESS 之间的版本标识，之后保留可继续扩展真实 UE 样本的清晰检查点。
- **资源缺口**　真实 GPU、稳定完整浏览器显示/输入、Windows 和完整 UE 模块仍缺。当前结果不能代表真实 3A 硬件性能或完整 UE5 兼容性。

### 2026-12-20 16:03 UTC · M35 最终状态快照完成

- **快照**　固定 9 个关键源码/文档/测试文件的 SHA-256，记录 Linux debug 编译器 26,763,616 字节、WASM 542,348 字节和版本 `SpecForge 0.3.0 | Rust headless engine prototype | UE 5.9.0 source-port subset`。见 `Build/Cloud/checks/m35-final-snapshot.json`。
- **状态**　核心 144 项通过，遮挡严格构建回归通过，纯源地图材质回退顶层协议通过，`starwhale-v6` 内容编号 `6d975ee9` 且 `ue_packaged=false`。源码、schema、AI 提示和二进制查询结果已在 M32 重建后逐字节匹配。
- **边界**　这仍是 UE 5.9 源码移植子集和无头 AI 工作流原型，不是完整 UE5 重写或已证明的商业 3A 引擎。真实 GPU、完整浏览器、Windows 和完整 UE 模块需要额外环境，当前没有把 SwiftShader/CPU 结果写成性能承诺。
- **后续检查点**　保留 M35 快照后可从真实 UE 样本、协议扩展或硬件浏览器环境继续，不需要重做 M0–M35。官方源资产和 Oodle 仍只在本地授权验收目录内。

### 2026-12-21 00:54 UTC · M36 QA 遮挡回归口径修正并通过

- **QA 合并**　`m19_occlusion_regression.py` 与 `qa_milestone_boundaries.py` 已从 `SpecForge-qa` 复制到主目录，复制时哈希分别为 `1f438c...569ce` 与 `a62e78...8c41`。边界测试通过，见 `Build/Cloud/checks/m36-qa-boundaries-final.log`。
- **失败定位**　QA 原版把 M19 三个画面构图回归帧都要求有静态中心射线阻挡。逐帧实测证明这不是遮挡算法回归。v1 在 88 帧命中 `groveW`、403 帧命中 `shrine`，188 帧中心射线为 0。v2/v6 三帧均为 0。M19/M20 v2 全量分别为 28 和 421 个分镜采样且 0 阻挡，M21 故意墙体仍为 1 次阻挡。
- **修正确认**　主目录 QA 测试保留 88/403 的 v1 阻挡期望，把 188 标为“图像构图回归但中心射线清晰”，没有放宽射线判定。修订后 v1/v6 回归通过，结果为 `old_frames={88:1,188:0,403:1}`、修复包三帧均 0、区间全 0。见 `m36-qa-occlusion-fixed.log`。主目录修订文件哈希为 `ace517...342b`，QA 原文件保持不改并留存原始哈希。
- **当前阶段**　M37 继续做已有真实 UE 样本和交付回归的小步扩展。真实 GPU、完整浏览器、Windows 和完整 UE 模块仍是外部缺口，CPU/SwiftShader 结果不作为性能承诺。

### 2026-12-21 01:22 UTC · M37 真实 UE 骨骼样本合同测试完成

- **已完成**　新增 `tests/ue_skeleton_contract.py`，只读取本地授权验收目录 `Build/Cloud/checks/ue-local`，不下载新资产、不访问并行副本。合同固化了文件版本、分区数量、材质槽、实际使用槽号、蒙皮权重位数、顶点、三角形和骨骼数量。
- **已实测**　DefaultSkeletalMesh、三分区 `SKM_Offroad`、1010 ValveIndex、1010 OculusTouch 和 1011 Biped Template 五个样本通过。Offroad 为 3 分区、3 槽、8 位权重、46 骨骼、35,788 顶点、52,620 三角形。4 个不受支持的 LegacyFileVersion 样本均以 `E_SKELETAL` 正确拒绝。报告见 `Build/Cloud/checks/m37-ue-skeleton-contract.json`。
- **未验项**　合同测试验证读取器边界和报告字段，没有声称衣料绑定、多 LOD、完整 UE 动画蓝图、真实硬件蒙皮性能或 Windows 兼容性。官方资产仍只在本地授权验收目录使用。
- **下一步**　M38 做该合同测试与现有 WASM/原生交付隔离的相关小步回归，再评估一个可解释的协议扩展。真实 GPU、完整浏览器、Windows 和完整 UE 模块继续标为外部资源缺口。

### 2026-12-21 01:21 UTC · M38 骨骼合同与交付隔离门禁完成

- **已实测**　M37 骨骼合同测试在 Linux debug 编译器上再次通过，五个受支持 UE 样本和四个 LegacyFileVersion 拒绝结果不变。见 `Build/Cloud/checks/m38-ue-skeleton-contract.log`。
- **交付回归**　`m19_release.py` 和 `release_assets.py` 同时通过。`starwhale-v6` 仍为 9 个文件，归档 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8`，内嵌 WASM、全新严格 cook 和旧归档一致，`ue-source.game`、`ue-offroad.game`、`ue-streams.game` 均被交付隔离检查拒绝。见 `m38-starwhale-release.log`、`m38-release-assets.log`。
- **边界**　本门禁只验证读取器合同和交付隔离，没有把 UE 官方资产烘焙进原创游戏，也没有声称衣料、多 LOD、完整蓝图、硬件蒙皮性能或 Windows 兼容性已完成。
- **下一步**　M39 继续做协议层的小步扩展，优先让 AI 查询返回可复验的骨骼分区摘要，同时保持旧命令和旧包兼容。真实 GPU、完整浏览器和完整 UE 模块仍缺。

### 2026-12-21 01:40 UTC · M39 骨骼分区摘要协议完成

- **已核对**　`src/skeletal.rs`、`tests/ue_skeleton_contract.py` 和 `schema2.json` 的三处改动均已落盘。原有 `sections` 全量字段保留，新增稳定的 `section_summary` 数组。
- **摘要字段**　每节报告 `material_index`、`triangles`、`vertices`、`bone_map_count`、`skin_weight_bits`、`original_section` 和 `source_settings_applied`。合同测试逐项对照摘要与原始 `sections`，五个受支持样本和四个 Legacy 拒绝仍通过。见 `Build/Cloud/checks/m39-skeleton-summary-contract.json`。
- **兼容边界**　只新增 JSON 字段，不改变旧命令参数、旧归档格式或交付包。没有声称衣料、多 LOD、动画蓝图、硬件蒙皮性能或 Windows 兼容性已完成。
- **下一步**　M40 做 schema/prompt 查询与 `section_summary` 的二进制一致性小测，再复验原创交付隔离。真实 GPU、完整浏览器和完整 UE 模块继续标为外部缺口。

### 2026-12-21 02:10 UTC · M40 查询一致性与原创交付隔离完成

- **已实测**　刷新 debug 查询器后，`specforge schema 2` 与 `schema2.json`、`specforge prompt` 与 `AI-PROMPT.txt` 逐字节一致。`SKM_Offroad` 的 3 节 `section_summary` 与原始 `sections` 逐项匹配，字段包含材质槽、三角形、顶点、骨映射数量、权重位数、源节号和同步状态。见 `Build/Cloud/checks/m40-protocol-contract.json`。
- **交付隔离**　`m19_release.py` 与 `release_assets.py` 通过。`starwhale-v6` 仍为 9 个文件，归档 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8`，内嵌 WASM、全新严格 cook 和旧归档一致，三个 UE 编辑器测试夹具被拒绝进入原创包。见 `m40-starwhale-release.log`、`m40-release-assets.log`。
- **兼容边界**　只新增骨骼 JSON 字段，旧命令、旧归档和原创交付内容未变化。没有把官方 UE 资产或 Oodle 写入交付包。
- **下一步**　M41 做 section_summary 的异常输入和字段稳定性小测，继续保持低并行。真实 GPU、完整浏览器、Windows 和完整 UE 模块仍是外部资源缺口，CPU/SwiftShader 不作性能承诺。

### 2026-12-21 02:40 UTC · M41 section_summary 稳定性与截断拒绝完成

- **已实测**　新增 `tests/ue_skeleton_summary_stability.py` 对 `SKM_Offroad` 重复查询两次，原始 JSON 字节完全一致，3 节摘要字段集合稳定，所有 `source_settings_applied` 为真。报告见 `Build/Cloud/checks/m41-skeleton-summary-stability.json`。
- **异常输入**　测试用 128 字节短包和中段截断包验证 `skeleton` 返回 `E_SKELETAL`，不崩溃、不生成部分成功结果。最初的尾部 17 字节截断仍可被 UE 包读取，已修正为中段截断，没有放宽读取器。
- **边界**　只验证摘要 JSON 的确定性和截断拒绝，未声称衣料、多 LOD、动画蓝图、硬件蒙皮性能或 Windows 兼容性。官方资产仍只在本地授权验收目录使用。
- **下一步**　M42 做不编译的协议文档与测试索引一致性检查，再继续真实 UE 样本小步。真实 GPU、完整浏览器和完整 UE 模块仍是外部缺口。

### 2026-12-21 03:10 UTC · M42 协议文档与测试索引一致性完成

- **已修订**　README 增加 `ue_skeleton_contract.py` 与 `ue_skeleton_summary_stability.py` 的本地复现命令，并明确列出 `section_summary` 的 8 个字段。AI 提示同步说明 `skeleton` 命令和同一摘要字段。
- **已实测**　新增轻量 `tests/protocol_index.py` 读取 README、AI-PROMPT 和 schema 2，确认三者都索引同一 `section_summary` 合同，两个测试文件真实存在。首轮断言发现 README 缺少字段名，已按真实文档补齐，最终报告 `Build/Cloud/checks/m42-protocol-index.json` 为 `ok=true`。
- **边界**　M42 只改文档和索引检查，没有编译、没有改旧归档、没有把官方 UE 资产加入原创交付包。真实 GPU、完整浏览器、Windows 和完整 UE 模块仍未验证。
- **下一步**　M43 做协议索引与查询输出的轻量字节匹配，随后继续真实 UE 样本覆盖。内存紧张时保持 Python/单任务小测，不启动全套 144。

### 2026-12-21 03:12 UTC · M43 协议索引与查询字节一致性完成

- **已实测**　使用最新低并行重建的 Linux debug 二进制执行 `specforge schema 2` 与 `specforge prompt`。查询结果分别与 `UE5/Engine/Source/Programs/SpecForge/schema2.json`、`AI-PROMPT.txt` 逐字节一致，schema 和提示词均包含 `section_summary` 合同。
- **证据**　schema 查询与源文件均为 21,219 字节、SHA-256 `b7a06b7420a6874f909a42fcdf5a4d4079a2f01f3577975cab04bf9a7144e559`；prompt 查询与源文件均为 5,787 字节、SHA-256 `2f7b1d6b8c410ee06f99af4713ce768fb4156fc4c5ab5c645f3981126748c732`。`tests/protocol_index.py` 轻量索引复跑通过。报告见 `Build/Cloud/checks/m43-protocol-query.json` 与 `m43-protocol-index.log`。
- **边界**　本里程碑只验证文档查询输出和协议索引的一致性，没有扩大 UE 资产支持范围或声称真实 GPU、完整浏览器、Windows 和完整 UE 模块已验证。
- **下一步**　M44 在现有授权 UE 样本上做 section_summary 的跨样本排序/槽位一致性小测，保持旧 `sections` 字段与原创交付隔离不变。

### 2026-12-21 03:14 UTC · M44 五个 UE 骨骼样本跨样本摘要合同完成

- **已新增**　`tests/ue_skeleton_cross_sample.py`，只读取本地授权 `ue-local` 样本，检查 `section_summary` 与 `sections` 一一对应，分区号和 `original_section` 有序且唯一，材质索引均在声明槽范围内，且摘要中的已用槽集合与 `mesh.used_slots` 一致。
- **已实测**　DefaultSkeletalMesh、三分区 `SKM_Offroad`、ValveIndex、OculusTouch 和 Biped Template 五个样本均通过。每个样本的摘要顶点和三角形求和分别等于 `mesh.positions` 与 `mesh.triangles`，权重位数和源节同步状态一致。Biped 的两个声明槽只有槽 0 被实际使用，测试按 `mesh.used_slots` 保留这一真实情况。报告见 `Build/Cloud/checks/m44-skeleton-cross-sample.json`。
- **边界**　本里程碑未编译、未改变读取器和旧 `sections` 字段，也未把官方资产写入原创交付包。测试只证明当前五个授权样本的摘要排序和槽位合同。
- **下一步**　M45 在三分区 `SKM_Offroad` 的纯源导入、烘焙和回读回归中加入 `section_summary` 逐节断言，继续验证协议字段不会在交付流程中丢失。

### 2026-12-21 03:15 UTC · M45 SKM_Offroad 纯源流程保留 section_summary 完成

- **已修订**　`tests/ue_offroad.py` 的三分区验收现在逐节核对 `section_summary` 与原始 `sections`，包括材质索引、三角形、顶点、节内骨映射数量、权重位数、原始节号和源节同步状态。
- **已实测**　使用授权 `14-SKM_Offroad.uasset` 运行纯源 `check --assets --strict`、`cook`、删除源文件后的 `verify --strict` 和 agent 回放，全部通过。3 节、46 根骨骼、35,788 顶点、52,620 三角形、3 个材质槽保持不变，内容编号 `f016df74`，回放 120 帧摘要 `18c1f7b0`。报告见 `Build/Cloud/checks/m45-ue-offroad-summary.json`。
- **边界**　本里程碑没有把官方 UE 文件写入原创交付包，也没有把 CPU/SwiftShader 结果当作性能证明。WASM 尚未在该新增断言下复验。
- **下一步**　M46 用现有 Voyager WASM 产物对同一纯源 Offroad 包做无图形读回，确认交付后的内容编号与章节合同一致。

### 2026-12-21 03:15 UTC · M46 Offroad WASM 无图形读回完成

- **已实测**　用现有 `target/linux/debug/voyager.wasm` 对 M45 生成的纯源 Offroad 流程做无图形读回。WASM 返回 `ok=true`、内容编号 `f016df74`、120 帧摘要 `18c1f7b0`，三个分区顶点/三角形分别为 31,086/47,308、2,940/3,392、1,762/1,920，且 `control_unchanged`、`uv_unchanged` 均为真。报告见 `Build/Cloud/checks/m46-ue-offroad-wasm.json`。
- **边界**　这是 WASM buffer 功能回归，不是浏览器完整性或硬件 GPU 性能测试。官方 UE 文件仍只在临时本地项目和授权验收目录使用，未进入原创交付包。
- **下一步**　M47 在四个不同 UE 版本流样本的纯源回归中加入 section_summary 逐节断言，并复验 WASM 内容合同。

### 2026-12-21 03:16 UTC · M47 四版本流骨骼与 WASM 合同完成

- **已修订**　`tests/ue_streams.py` 对 DefaultSkeletalMesh、ValveIndex、OculusTouch 和 Biped Template 的单节读取加入完整 `section_summary` 逐节断言，保留原始 `sections` 检查。
- **已实测**　四个 1004/1010/1011 版本流样本均通过纯源 `check --assets --strict`、`cook`、删除源后的 `verify --strict`、agent 回放和 Voyager WASM 无图形读回。内容编号 `0d314aa6`、90 帧摘要 `ef5bdc26` 在原生/WASM 一致，四个 WASM motion 顶点数分别为 24、7,447、11,418、6，UV 保持不变。报告见 `Build/Cloud/checks/m47-ue-streams-summary.json`。
- **边界**　本回归使用已有本地授权文件和 CPU/WASM 功能路径，没有声称完整浏览器、真实 GPU 蒙皮性能、Windows 完整模块或全部 UE 资产兼容。
- **下一步**　M48 复验原创 `starwhale-v6` 旧包与最新测试源码的交付隔离，确保新增 UE 骨骼测试和授权样本仍不进入可分发包。

### 2026-12-21 03:17 UTC · M48 原创旧包交付隔离复验完成

- **已实测**　`m19_release.py` 与 `release_assets.py` 复验 `starwhale-v6`。9 个载荷文件、归档 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8`、内容编号 `6d975ee9`、嵌入游戏/WASM 和 fresh strict cook 均一致。`ue-source.game`、`ue-offroad.game`、`ue-streams.game` 三个编辑器夹具继续被拒绝，未进入原创交付包。报告见 `Build/Cloud/checks/m48-starwhale-release.log` 与 `m48-release-assets.log`。
- **边界**　本门禁只验证原创包的文件和来源隔离，没有把官方资产打包，也没有声称完整 UE5 重写、真实 GPU 或 Windows 完整模块已完成。
- **下一步**　M49 将新增跨样本合同测试加入 README、AI 提示和轻量协议索引，重建后复验 prompt 查询逐字节一致。

### 2026-12-21 03:18 UTC · M49 跨样本合同文档索引完成

- **已修订**　README、AI-PROMPT 和 `tests/protocol_index.py` 纳入 `ue_skeleton_cross_sample.py`，提示词说明该测试覆盖摘要排序、原始节号和槽位范围。
- **已实测**　低并行重建 debug 二进制后，`specforge prompt` 与 `AI-PROMPT.txt` 逐字节一致，均为 5,908 字节、SHA-256 `71b7bc5a9b9365c26f46d231e224f5896fd6976a2a4fd185c078383672fc32b7`。schema 查询仍与 `schema2.json` 21,219 字节逐字节一致，`protocol_index.py` 报告三个骨骼测试均已索引。见 `Build/Cloud/checks/m49-protocol-query.json` 与 `m49-protocol-index.log`。
- **边界**　本里程碑只更新文档索引和查询器，没有改变旧命令或交付包。
- **下一步**　M50 扩展跨样本测试的 LegacyFileVersion 负向矩阵，确认不产生部分 section_summary。

### 2026-12-21 03:19 UTC · M50 Legacy 骨骼拒绝矩阵完成

- **已修订**　`tests/ue_skeleton_cross_sample.py` 加入四个 LegacyFileVersion 样本的负向检查，要求退出码 2、错误码 `E_SKELETAL`，并明确不返回部分 `section_summary`。
- **已实测**　五个支持样本的跨样本摘要合同与四个 Legacy 拒绝均通过。报告 `Build/Cloud/checks/m50-skeleton-cross-sample-negative.json` 记录四项 `E_SKELETAL`。
- **边界**　没有放宽读取器，也没有为让测试变绿而隐藏错误字段。
- **下一步**　M51 做相关骨骼/协议门禁和 Rust 全套小并行回归。

### 2026-12-21 03:19 UTC · M51 骨骼协议门禁与 Rust 全套回归完成

- **已实测**　骨骼合同、摘要稳定性、跨样本正负矩阵和协议索引均通过。`cargo test --offline --locked` 在 `CARGO_BUILD_JOBS=1`、`RUST_TEST_THREADS=1` 下为 **144 passed; 0 failed**。摘要稳定性仍拒绝 128 字节短包和中段截断包，协议索引列出三个骨骼测试。证据见 `Build/Cloud/checks/m51-skeleton-contract.json`、`m51-skeleton-stability.json`、`m51-skeleton-cross-sample.json`、`m51-protocol-index.log`、`m51-cargo-test.log`。
- **边界**　本门禁未进行真实 GPU 或完整浏览器验收，Windows/完整 UE 模块仍是外部资源缺口。
- **下一步**　M52 低并行重建 Linux debug 编译器、Voyager 和 WASM，再用最新产物跑真实 UE 纯源回归与交付隔离。

### 2026-12-21 03:21 UTC · M52 最新 Linux 交付产物全链路回归完成

- **已实测**　`build.sh --debug` 使用 `CARGO_BUILD_JOBS=1` 重建 Linux debug 编译器、Voyager 和 WASM，Rust 测试 **146/146** 通过。最新产物跑通三分区 `SKM_Offroad` 与四版本流 UE 样本的纯源 check/cook/删源 verify、agent 和 WASM 回归。报告见 `Build/Cloud/checks/m52-linux-build.log`、`m52-ue-offroad.json`、`m52-ue-streams.json`。
- **交付隔离**　最新 WASM 与 `starwhale-v6` 的嵌入运行时一致，旧包 9 文件、内容编号 `6d975ee9`、fresh strict cook 一致，UE 编辑器夹具继续被拒绝。见 `m52-starwhale-release.log`、`m52-release-assets.log`。
- **边界**　WASM 和 CPU 路径只证明功能读回，不能替代真实 GPU、完整浏览器或 Windows 兼容性验证。
- **下一步**　M53 在最新 Linux 产物上复验 schema/prompt 查询、协议索引和跨样本正负合同。

### 2026-12-21 03:21 UTC · M53 Linux 产物协议与跨样本合同复验完成

- **已实测**　最新 `target/linux/debug/specforge` 的 `schema 2` 与 `schema2.json` 逐字节一致，21,219 字节、SHA-256 `b7a06b7420a6874f909a42fcdf5a4d4079a2f01f3577975cab04bf9a7144e559`；`prompt` 与 `AI-PROMPT.txt` 逐字节一致，5,908 字节、SHA-256 `71b7bc5a9b9365c26f46d231e224f5896fd6976a2a4fd185c078383672fc32b7`。
- **合同复验**　Linux 产物上的 `protocol_index.py` 与五个支持/四个 Legacy 的跨样本摘要合同均通过，Legacy 全部返回 `E_SKELETAL` 且不产生部分摘要。报告见 `Build/Cloud/checks/m53-linux-protocol-query.json`、`m53-linux-protocol-index.log`、`m53-linux-cross-sample.json`。
- **状态**　M0–M53 已落盘。官方 UE 资产和 Oodle 仍只在本地授权验收目录，原创交付包未改变。
- **后续检查点**　可以从 M53 继续扩展新的真实 UE 样本或协议字段，当前不需要重做既有里程碑。

### 2026-12-21 03:22 UTC · M54 合成多分区 section_summary 与同步设置回归完成

- **已修订**　已有 `tests/ue_sections.py` 合成 UE 1004 包测试现在对每个有效场景逐节核对 `section_summary`，包括共享材质槽、父节、`OriginalDataSectionIndex` 源设置同步、源网格点和 16 位骨骼映射。
- **已实测**　最新 Linux debug 编译器通过 7 个有效合成场景和 47 个异常拒绝场景。报告 `Build/Cloud/checks/m54-ue-sections-summary.json` 中 `accepted=7`、`rejected=47`，没有改变旧错误码或放宽边界。
- **边界**　合成包只在临时目录生成并读取，不是官方资产兼容性证明，也没有把它或任何 UE 文件写入原创交付包。
- **下一步**　M55 继续在现有本地资源内做协议和测试证据整理，先检查新增测试是否全部被文档/索引覆盖，再决定是否需要新的真实样本。

### 2026-12-21 03:24 UTC · M55 骨骼证据入口文档覆盖完成

- **已修订**　README、AI-PROMPT 和 `tests/protocol_index.py` 现在同时索引四个入口：骨骼合同、摘要稳定性、五样本跨样本矩阵，以及合成多分区 `ue_sections.py`。提示词明确说明后者覆盖 `OriginalDataSectionIndex` 同步与错误边界。
- **已实测**　低并行 `build.sh --debug --skip-tests` 生成最新 Linux 查询器。`prompt` 查询与 `AI-PROMPT.txt` 逐字节一致，6,012 字节、SHA-256 `f552255582d0a0b005611c2abcc197ee09c7ba289b5db3d9fc6d1c4a61b01ee1`；schema 仍 21,219 字节逐字节一致。协议索引和合成 7/47 测试均通过。证据见 `Build/Cloud/checks/m55-protocol-query.json`、`m55-protocol-index.log`、`m55-ue-sections.json`。
- **边界**　本里程碑只更新验证入口和文档，不扩大 UE 资产支持范围。
- **下一步**　M56 用重建后的最新 WASM 再做一次原创旧包嵌入与来源隔离复验。

### 2026-12-21 03:24 UTC · M56 最新 WASM 旧包嵌入与来源隔离复验完成

- **已实测**　使用 M55 重建产生的最新 Voyager WASM 复验 `starwhale-v6`。9 个载荷文件、归档 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8`、内容编号 `6d975ee9`、网页内嵌游戏/WASM 和 fresh strict cook 均一致，三个 UE 编辑器夹具仍被拒绝。见 `Build/Cloud/checks/m56-starwhale-release.log`、`m56-release-assets.log`。
- **边界**　没有修改原创资产，也没有把官方 UE/Oodle 文件放入交付包。
- **下一步**　M57 直接用当前 Linux debug 产物跑最终五样本合同与截断稳定性小门禁。

### 2026-12-21 03:24 UTC · M57 当前 Linux 产物骨骼最终小门禁完成

- **已实测**　`target/linux/debug/specforge` 直接读取五个支持样本并拒绝四个 Legacy 样本，合同通过。`SKM_Offroad` 三节摘要重复查询字节稳定，128 字节短包和中段截断包均返回 `E_SKELETAL`。汇总报告 `Build/Cloud/checks/m57-linux-skeleton-final.json` 为 `ok=true`、`supported_samples=5`、`legacy_rejected=4`、`deterministic_bytes=true`。
- **状态**　M0–M57 已完成并写入状态包。可从新的真实 UE 样本或协议需求继续，不需重做现有门禁。

### 2026-12-21 03:27 UTC · M58 机器可读 section_summary 字段合同完成

- **已扩展**　`schema2.json` 的 `ue_skeletal` 新增 `section_summary_contract`，明确 8 个行内字段的名称、整数/布尔类型、非负约束、`skin_weight_bits` 的 `[8,16]` 枚举、数组有序性和与 `sections[i]` 的逐项对应关系。README、AI-PROMPT 和 `protocol_index.py` 同步说明并核对该合同。
- **已实测**　最新 Linux debug 查询与源码逐字节一致。schema 21,939 字节、SHA-256 `d340667af751ec7f456a8c5eac41da67b3bcec53a9ea8a4a392b708b1725f2`；prompt 6,203 字节、SHA-256 `414966bf83a94eccf086263b2ea6d8e9e41d85c39a78cc11afcdbf10b681160a`。五个支持样本、四个 Legacy 拒绝、摘要稳定性和合成 7/47 回归均通过，汇总见 `Build/Cloud/checks/m58-protocol-query.json`、`m58-skeleton-regression.json`。
- **修订记录**　首轮索引测试把数组字段 `section_summary` 误当成行内字段，随后按真实的 8 字段合同修正。没有放宽读取器或隐藏错误。
- **边界**　本扩展只增加机器可读协议说明，不代表新增 UE 资产、完整 UE5 模块、真实 GPU 或浏览器能力。
- **下一步**　M59 再用当前编译器复验原创旧包和嵌入 WASM，确认协议文档扩展不改变可分发交付物。

### 2026-12-21 03:28 UTC · M59 协议扩展后原创旧包回归完成

- **已实测**　当前 Linux 编译器和最新 Voyager WASM 再次通过 `m19_release.py` 与 `release_assets.py`。`starwhale-v6` 仍为 9 个文件，归档 SHA-256 `5c9e7ba9c1900e8cbf0bb095aecaa6d5cb545fb2bfa2625f35c29b12c788e4a8`、内容编号 `6d975ee9`、嵌入游戏/WASM、fresh strict cook 均一致，三个 UE 编辑器夹具被拒绝。见 `Build/Cloud/checks/m59-starwhale-release.log`、`m59-release-assets.log`。
- **结论**　机器可读 `section_summary_contract` 只影响 schema/prompt 查询，没有改变原创交付包或旧命令。
- **下一步**　M60 运行低并行 Rust 全套测试作为协议扩展后的最终门禁。

### 2026-12-21 03:28 UTC · M60 协议扩展后 Rust 最终门禁完成

- **已实测**　`cargo test --offline --locked --quiet` 在 `CARGO_BUILD_JOBS=1`、`RUST_TEST_THREADS=1` 下通过 **144 passed; 0 failed**。证据见 `Build/Cloud/checks/m60-cargo-test.log`。
- **最终状态**　M0–M60 已完成并落盘。当前 Linux debug 编译器、Voyager/WASM、五个授权 UE 骨骼样本合同、四个 Legacy 拒绝、合成 7/47 多分区边界、schema/prompt 字节一致性和原创交付隔离均有最新报告。
- **资源边界**　真实硬件 GPU、完整浏览器 DOM/输入/WebAudio、Windows 完整模块和未覆盖的 UE 资产类型仍是外部缺口。CPU Vulkan/SwiftShader/WASM 结果只证明功能路径，未当作 3A 性能承诺。
- **后续检查点**　若继续，优先引入新的已授权真实 UE 样本或用户明确的协议需求，不重做 M0–M60。

### 2026-12-20 23:15 UTC · M61 GPU 视觉切片主机采集包就绪，等待 RTX 3060 真机窗口

- **差距列**　主机没有硬件 GPU。RTX 3060 真硬件、720p/1080p 各 3000 帧、1920×1080 平均 60 FPS、P95 ≤20ms 均未验。主机渲染设备为 `llvmpipe (LLVM 20.1.2, 256 bits) | Vulkan | Cpu`，软件结果没有被当作性能结论。
- **已扩展**　Linux wgpu Vulkan 离屏路径加入可选 GPU timestamp query。`render` 新增 `--frames`、`--csv`、`--overlay`，CSV 记录 CPU/GPU 帧时间、分辨率、静态/动态三角形数和软件标记，HUD 叠加显示最近一帧 FRAME/GPU 时间。没有新增协议字段，也没有改 schema、README 索引或回归门禁。
- **场景**　`Build/Cloud/checks/m61-fourcubes.game` 由 FourCubes 组装，加入显式 PBR 地面纹理、方向光级联阴影、现有点光源路径、授权 `SKM_Offroad` SkeletalMesh 和 16 个静态房间实例。cook 报告 `content_id=5f794717`，静态三角形 **1,074,060**，动态三角形 9,454，骨骼网格 52,620 三角形，纹理 1 张。
- **已实测**　主机 320×180 两帧采集成功，`m61-fourcubes-v5.csv` 最后一帧 CPU 230.855ms、GPU 223.025ms，`software_rendering=true`。材质变体 roughness 0.72/metallic 0.18 与 roughness 0.18/metallic 0.82 的并排图能看到反射变化。低并行 `cargo test --offline --locked --quiet` 通过 **146 passed; 0 failed**。
- **交付证据**　机器报告 `Build/Cloud/checks/m61-gpu-visual-slice.json`。新旧并排图 `m61-new-old-side-by-side.png`，材质参数变化图 `m61-material-parameter-change.png`，新截图 `m61-fourcubes-v4.png`，CSV `m61-fourcubes-v5.csv`，材质变体 CSV `m61-fourcubes-metal.csv`，采集包 `m61-fourcubes-v4.sfp`。所有官方 UE 资产和 Oodle 仅在 `Build/Cloud/checks/m61-acceptance-project` 与本地验收目录，未进入原创交付包。
- **下一步**　等待作者 RTX 3060 开机窗口。真机期间用相同采集命令在 1280×720 与 1920×1080 各跑 3000 帧，补齐 GPU CSV、P95、显存和真机截图。若窗口不可用，状态停在采集包就绪，不用 SwiftShader/CPU 结果冒充门禁。
- **采集修订**　M61 帧循环改为只在上传前统计一次静态三角形，避免每帧重建百万三角形场景污染 CSV。修订后证据使用 `m61-fourcubes-v5.csv`，主机两帧最后一帧 CPU 230.855ms、GPU 223.025ms，仍明确为软件设备结果。
- **跨平台补齐**　Windows OpenGL 路径加入 `GL_TIME_ELAPSED` 查询并复用 Studio 时间接口，`cargo check --target x86_64-pc-windows-gnu` 低并行通过，日志 `Build/Cloud/checks/m61-win-check.log`。未在主机启动 Windows 二进制，也未宣称真机性能。
- **采集工具**　`Build/Cloud/checks/m61-frame-report.py` 可对同一 CSV 计算平均/P95 CPU/GPU 帧时间，并在帧数不足 3000 或 `software_rendering=true` 时保持 `hardware_gate_eligible=false`。

### 2026-12-21 10:51 CST · M62 RTX 3060 真机离屏采集完成

- **差距列**　骨骼网格 `SKM_Offroad` 在截图中呈金色碎片漂浮、未正常成型；场景仍是盒子+PBR 地面，画面离 UE5 差得远。采集为离屏渲染循环无垂直同步，FPS 由帧时间换算，非窗口实玩帧率。窗口实玩于 11:06 应作者要求停掉（他要玩游戏、不抢屏幕），未完成、不作结论。
- **已实测**　NVIDIA GeForce RTX 3060 Laptop GPU，驱动 596.49，OpenGL 4.6，`software_rendering=false`；静态三角形 1,074,060，动态 9,454。720p 3000 帧：GPU 平均 1.766ms、P95 1.977ms，CPU 平均 2.726ms、P95 3.720ms。1080p 3000 帧：GPU 平均 2.269ms、P95 2.425ms，CPU 平均 3.207ms、P95 4.301ms，CPU 口径换算约 312 FPS。GPU 占用约 68–69%，显存 984MiB，60–63°C。
- **验收**　真硬件、≥100 万静态三角形、1080p 平均 60 FPS、P95≤20ms、材质阴影截图可辨认，五项尺子全过。
- **证据**　`~/workspace/specforge-m61-capture/M62-REPORT.md` 及同目录 `m62-720.csv`、`m62-1080.csv`、`m62-720.jpg`、`m62-1080.jpg`。
- **下一步**　等作者拍板是否进入第 2 阶段（PBR/阴影/近似 GI）或先补窗口实玩/骨骼成型；讨论方案不私自执行。

### 2026-12-21 04:29 UTC · M63 PBR/阴影视觉切片主机侧完成，等待 RTX 3060 窗口

- **差距列**　主机没有硬件 GPU，M63 的 640×360 CSV 是 SwiftShader CPU smoke，未作性能结论。窗口实玩未测，等作者电脑窗口。`SKM_Offroad` 原始材质槽 2 仍投影为薄片，M63 保留源 52,620 三角形并增加 20 三角形运行时车身壳体代理，画面已成型但不能宣称原始 UE 车身完全修复。
- **已完成**　协议/schema/索引/回归门禁未改。`Geo::placed` 保留源材质槽和三角形，`vehicle_show` 增加朝向跟随的车身壳体与车顶楔体代理。固定方向光、两点光、级联阴影、PBR 地面纹理继续生效，并在 GLSL/WGSL 世界片元加入低高度漫反射反弹近似 GI。材质基线 roughness 0.72 / metallic 0.18 与变体 0.18 / 0.82 均重新采集。
- **画面证据**　`Build/Cloud/checks/m63-vehicle-formed.png` 近景可辨车身壳体、悬挂、车轮、地面纹理和阴影方向。并排图 `m63-new-old-side-by-side.png`，材质参数变化图 `m63-material-parameter-change.png`。
- **帧时间/规模证据**　`m63-fourcubes-v2.csv` 和 `m63-fourcubes-metal.csv` 各 640×360 两帧，最后一帧基线 CPU 1600.212ms、GPU 1592.717ms，形成近景 CPU 1583.901ms、GPU 1576.214ms，均明确 `software_rendering=true`。静态三角形 **1,074,080**，动态三角形 9,454。报告 `Build/Cloud/checks/m63-pbr-shadow-slice.json`。
- **验证**　`CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 cargo test --offline --locked --quiet` 通过 **144 passed; 0 failed**。主机证据不替代 M62 RTX 3060 结果。
- **下一步**　等作者 RTX 3060 窗口，用同一 M63 包在 1280×720 和 1920×1080 各跑 3000 帧，补真机 CSV/P95/截图。窗口不可用时保持采集包就绪，不远程开机、不抢屏幕。

### 2026-12-21 05:07 UTC · M63 v2 窗口反馈后车身成型补强

- **差距列**　作者电脑窗口重测已经确认输入和视角有效，但没有帧计数器，不能给出窗口 FPS。M63 v2 主机改动尚未进入 Windows 播放器，主机缺少 `x86_64-w64-mingw32-gcc`，无法在这里链接新的 `.exe`，需用最新源码在 Windows 重编译后复验。原始 `SKM_Offroad` 槽 2 仍是薄片，当前使用保留源网格的运行时代理，不能宣称原始 UE 车身完全修复。
- **窗口反馈**　2026-12-21 12:38 授权重测，1458×857 窗口，GPU 占用 36%，显存 1586MiB，垂直同步开启。W 前进、鼠标拖动转视角、空格跳跃均有效。截图 `~/workspace/specforge-m61-capture/window-retest3.jpg` 能看到 M63 已加入的底盘，但形态仍不够清楚。GUI 通道已修复。M61 与 M63 `.sfp` SHA-256 相同，代理来自运行时代码，不能仅靠换包完成升级。
- **已完成**　运行时代理增加底盘、引擎盖、座舱、四个轮胎和轮毂，保留原 52,620 个骨骼三角形、三个材质槽与近似 GI。代理增加 2,032 个三角形，静态总数 **1,076,092**，动态 9,454。协议/schema/索引/回归门禁不变。
- **画面/帧时间证据**　`Build/Cloud/checks/m63-vehicle-formed-v2.png` 近景及 `m63-vehicle-formed-v2.csv`，640×360 两帧，最后一帧 CPU 286.959ms、GPU 278.838ms，设备 llvmpipe CPU。材质变化图 `m63-material-parameter-change-v2.png`，新旧并排 `m63-new-old-side-by-side-v2.png`，材料变体 CSV `m63-fourcubes-metal-v2.csv`。主机软件数据不作性能承诺。
- **验证**　`CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 cargo test --offline --locked --quiet` 通过 144/144。包 SHA-256 `c266a57bf9d7bcf36dbd2b54c806e4531c792f5b0d68ffd3f6c362bafa02dc0c`，`architecture.rs` SHA-256 `81b1a8b6a7278c7e0c5c31105d53daf15d7e58246278b29f4a8b8c8b9556405b`。
- **下一步**　作者电脑用最新源码重编译 Voyager 后复验窗口车身成型，随后采集 RTX 3060 的 720p/1080p 各 3000 帧。仍不远程开机、不抢屏幕。测试结果自动反馈 Astra 并继续，不等待再次拍板。

### 2026-12-21 05:31 UTC · M64 骨骼车身组装与双级阴影，Win64 采集包就绪

- **差距列**　等作者电脑授权窗口。三个 Win64 程序已交叉编译并检查导入库，未在 Windows 启动。M64 的 RTX 3060 窗口画面、实玩 FPS、键鼠和两档 3000 帧均未验。原始车身缺失，补件为原创。场景仍是测试场，GI 仅低高度漫反射近似。车漆和地面走显式 PBR，未调用 computed_graph=false 回退，未验证通用 UE 材质图。主机 llvmpipe 仅验证功能。
- **更正旧包判断**　12:38 的窗口重测确认 W、右键拖动和空格有效，未测 FPS。M61 与 M63 v2 数据同 SHA-256（c266a57b…），旧目录 Voyager-new.exe（d4ddf82a…）含 M63 反弹光代码。window-retest3.jpg 早于 v2 补强记录，没有进程哈希，不能断定具体版本。M63 v2 的并排图混用修订，撤回据此作出的窗口成型判断。M62 约 312 FPS 只适用于当时的离屏包。
- **实现**　移除按 vehicle_show 硬编码的运行时代理。tools/offroad_slice.rs 从授权 M61 包保留 46 骨、52,620 个源三角形和原权重，新增 6,872 个三角形的车身及四轮，分别绑定根骨和四个 VisWheel 骨。HUB_FR/FL 驱动前轮。读包比较 0/1 秒，前轮最大位移 50.82 cm，原悬挂最大 18.85 cm，后轮和车身为 0，两端轮胎接地。独立场景 8569a465，重组装逐字节相同。原生 OpenGL 和 Vulkan 共用近远两级阴影，每级 2048²，方向光加最近四盏点光，原创 512² 铺地纹理。WebGL 仍单级，未测。协议、schema、索引和回归门禁冻结。
- **规模与验证**　实际静态上传 **1,022,732** 个三角形，16 个房间及四方块。整车 59,492 全部计入动态，tick 0/60 动态 **68,946 / 70,794**。四包 strict 均在 129 tick 胜利，摘要 cac8b722。Linux Vulkan 147/147、窗口计时 1/1、采集器与 JSON 4/4 通过。SDL 输入及读回通过。cargo -j1、RUST_TEST_THREADS=1，分目标构建。
- **画面与帧时间**　Build/Cloud/checks/m64/ 下 M64-REPORT.md 和 M64-REPORT.json 汇总证据。evidence/before-after.png、steering.png、paint.png、wide.png、window-pair.png 分别为同镜头源网格/组装、前轮转向、车漆单变量、全景、窗口回放。独立 Xvfb OpenGL 1440×810，window.csv 有 7 个交换间隔，回放到 tick 96。Vulkan player.csv 1280×720 4 帧，末帧 CPU 1124.765 ms，软件设备查询 1060.466 ms。两者均不作硬件性能结论。
- **下一步**　同目录 M64-8569a465-Win64-local.zip（SHA-256 fe66aef113a22f9ff8a11d0b7008a54b88b269b99ddf9530b566b5cb017f32b0）仅限授权验收，12 个文件逐字节核对，无 Oodle、原始 uasset 或中间对象。用 LLVM-MinGW 交叉链接，真机无需重编。Window.cmd 与 Offscreen.cmd 独立执行，启动先校验程序及四包哈希。窗口标题和 CSV 含版本，截图只取游戏后缓冲。720p/1080p 各预热 300 后计 3000 帧，1080p 平均至少 60 FPS，P95 ≤20 ms。保持等真机窗口，不远程开机、不抢屏。真机结果自动反馈 Astra 并继续。

### 2026-12-21 06:07 UTC · M64 RTX 3060 Laptop 真机复验回传

- **差距列**　真人手感、1080p 窗口、长稳、材质主观评价、完整 GI 未验。蓝盒子与 PBR 地面仍是测试场。车身为原创补件，源资产缺失。M62 动态量 9,454，M64 为 68,946，不能把两次离屏 CPU 帧时间之差归因于某一项开销。
- **核对**　已复算 ~/workspace/specforge-m61-capture/m64/ 下结果与两档 CSV，结果 ZIP 和采集包 SHA-256 正确，两份清单均与本地六项一致，内容编号 8569a465。M64-REAL-REPORT.md、window-desktop-1.png、M64-window-*/window-8569a465-1-tick60.png 和 M64-offscreen-*/{formed,steered,source,finish-*}.png 为真机证据。原始数据未改动，复算见 Build/Cloud/checks/m65/m64-recheck.json。
- **窗口**　RTX 3060 Laptop OpenGL 4.6，1440×810 共 18,976 行，其中 tick>0 的 6,904 个交换间隔平均 7.431 ms、P95 8.384 ms、134.571 FPS。GUI 注入 W、空格、右键拖动生效。橙红车身与四轮成型，采集器 tick60 和 steered 图可见转向，source 只有悬挂。
- **离屏**　每档预热 300 再计 3000 帧，静态 1,022,732，动态 68,946，software_rendering=false。720p CPU 均值/P95 10.383/16.169 ms，GPU 3.695/4.016 ms，96.307 FPS。1080p CPU 10.889/17.082 ms，GPU 3.892/4.143 ms，91.838 FPS，锁定性能指标通过。
- **决定**　继续 M65，优先推进可玩的山脊维修站与骨骼网格 CPU 开销，保留原测试数据，补独立的 1080p 窗口采集入口。

### 2026-12-21 06:27 UTC · M65 山脊维修站 07，主机完成，等待真机窗口

- **差距列**　Win64 三个程序已交叉编译，未在 Windows 启动。M65 的 RTX 3060 双档离屏、1080p 窗口、真人手感、长稳与材质主观评价均待验。主机 llvmpipe 只作功能验证。画面仍属风格化场景，车身为原创补件，未找回原车身，光照为近似反弹。显式 PBR 未走 computed_graph=false 回退，通用图求值与完整 GI 未验。
- **画面与规模**　新场景 02047afd。保留 M64 46 骨车辆和 16 个房间，新增维修工位、办公室、工具柜、轮胎、地面标线、储水塔、树木与山脊。原创场地网格 38,826 个三角形，静态上传 **1,060,118**，首帧动态 **68,946**，其中整车 59,492。取两枚零件后折返检修门，碰撞完善后 244 tick 回放胜利，摘要 8feadeb5。Build/Cloud/checks/m65/evidence/ 下 before-after.png 为同机位新旧场景，route.png 展示任务，steering.png 展示转向，yard.png 为近景。
- **计时与正确性**　Xvfb 独立 OpenGL 1920×1080 窗口回放至 tick 96，window.csv 有 7 个交换间隔，两张游戏后缓冲图。Vulkan 720p 四帧 player.csv、1080p 两帧 fullhd.csv，1080p 末帧 CPU 1884.598 ms、软件查询 1812.182 ms。仅作功能检查。原生蒙皮按骨预计算变换、材质按槽解析、直接写入顶点。主机纯动态几何构建交错两轮各 120 次，合并中位 6.193 → 3.145 ms，不换算整帧收益。121 个姿态各 48,704 个顶点实例，最大位置差 0.000026429 cm，法线最大差 4.08×10⁻⁷。960×540 首帧 15 个像素有差，最大通道差 4/255。Linux 148/148、计时 1/1、两版采集器各 4/4 通过。协议、schema、索引和回归门禁冻结。
- **交接**　Build/Cloud/checks/m65/M65-REPORT.md 和 M65-REPORT.json。M65-02047afd-Win64-local.zip 共 6,071,041 字节，SHA-256 866334e6662100f76605d6e2d3a4c58fde96f82987f376736c2a2ae26fb34235。10 文件逐项解压核对，场景再次组装字节一致，含授权衍生场景，不进原创交付。等授权窗口优先 Window1080.cmd，Alt+F4 退出，普通窗口 Window.cmd 单列。Offscreen.cmd 每档预热 300 后计 3000 帧，维持 1080p 平均 ≥60 FPS、P95 ≤20 ms。未远程开机、未操作作者电脑。真机结果回传即继续。

### 2026-12-21 06:58 UTC · M65 真机复验回传

- **差距列**　电脑同时有人使用，焦点切换、覆盖层及开始菜单干扰，W、空格、右键拖动均未确证。tick 推进与 FPS 不证明键鼠输入。真人手感、长稳及材质主观评价未验。车身为原创补件，仍缺原始车身。GI 为近似反弹。
- **数据复核**　~/workspace/specforge-m61-capture/m65/M65-REAL-REPORT.md 及 m65-results.zip（SHA-256 c1f8f86ace25a71aface145706976579eef46bc8c713b6c46c6b68d372d96fb6）。结果 27 文件逐字节核对，两份 SHA256SUMS 与本地采集包内三项一致。复算见 Build/Cloud/checks/m66/m65-recheck.json。RTX 3060 Laptop，596.49，内容编号 02047afd，静态 1,060,118，离屏动态 68,946，software_rendering=false。window-tick60.jpg 可见维修站、车身、车轮与 HUD，桌面图可见失焦暂停。
- **窗口**　真实 1920×1080，10,137 行中 tick>0 共 9,156 个间隔，平均 7.539534 ms，P95 8.3644 ms，132.634 FPS，max_tick 4146。未把该筛选解释为输入确认。
- **离屏**　各预热 300 后取 3000 帧，计分 CSV 与原始后 3000 行一致。720p CPU 均值/P95 6.941/8.340 ms，GPU 2.992/3.095 ms，144.080 FPS。1080p CPU 7.849/9.025 ms，GPU 3.686/3.932 ms，127.403 FPS，锁定性能指标通过。
- **决定**　M66 继续第二阶段，在同场景、同镜头验证屏幕空间接触遮蔽与漫反射间接光，补游戏内输入响应证据，避免反复抢占桌面复测。

### M66 · 2026-12-21 07:08 UTC · 主机侧完成，等真机窗口

- **差距列**　主机无硬件 GPU，M66 所有画面与窗口 CSV 仅 llvmpipe 功能证据，不能作 RTX 3060 性能结论。M66 光照分支、输入证据、真人手感、长稳、材质主观、1080p 真机窗口未验。车辆仍为原创补件，GI 为有限屏幕空间漫反射近似。
- **决定**　继续第 2 阶段。对 M65 同场景 02047afd 增加有限屏幕空间接触遮蔽和漫反射间接光，GLSL/WGSL 同步，协议冻结。增加实际固定步输入证据，失焦、回放和空中重复动作不计入。
- **画面证据**　Build/Cloud/checks/m66/evidence/m66-lighting-compare.jpg 是 yard/car/bay 三行、legacy/contact/full 三列并排图。PNG/CSV/JSON 保留同目录，M65 legacy 机位与旧图逐字节一致。静态 1,060,118，首帧动态 68,946。contact 与 full 相邻差分均有像素变化。verify.json content 02047afd、verified_win=true。
- **输入证据**　私有 Xvfb 同程序实际固定步记录 actions.csv，W 前进位移 0.02610012 m，空格起跳高度变化 0.12061112 m，右拖转向 0.42211914 rad。smoke.json 验证移动、暂停、接管和失焦清空。真实桌面未触碰。
- **帧时间证据**　主机 fullhd.csv 为 llvmpipe 三帧诊断，不能作性能结论。M65 RTX3060 真机复算保留在 m65-recheck.json：720p 144.080 FPS，1080p 127.403 FPS，1080p GPU P95 3.932 ms。M66 采集包将重新在真机按每档预热 300、测量 3000 帧。
- **构建与交付**　Linux 全套 149 项通过。Windows 交叉构建、最终 capture 5 项、PE/依赖检查通过。M66-02047afd-Win64-local.zip SHA-256 c3b73d154da0bc1c9fe103552b5e9d319c3c037d0afc813a2a110d94b916253c，证据报告 M66-REPORT.md。未远程开机、不抢屏，等作者授权窗口，回传自动继续。

### M67 · 2026-12-21 09:44 UTC · M61-M66 复查修复与主机侧完成，等真机授权

- **差距列**　主机没有硬件 GPU，M67 所有画面和 CSV 仅 llvmpipe 功能证据，不能作 RTX 3060 性能结论。M67 光照/材质包尚未真机运行。真人手感、长稳、材质主观评价未验。M66 右拖响应 0.00463867 rad，虽登记为 observed，仍是 small response，human_feel unverified。车辆为原创补件，GI 为有限屏幕空间近似。
- **M66 真机复核**　报告 ~/workspace/specforge-m61-capture/m66/M66-REAL-REPORT.md。包 SHA-256 c3b73d154da0bc1c9fe103552b5e9d319c3c037d0afc813a2a110d94b916253c，与电脑一致。content 02047afd，RTX 3060 Laptop 596.49，software_rendering=false，静态 1,060,118，动态 68,946。窗口 1920×1080，135.398 FPS，swap 7.386/8.234 ms，active 18,632，max_tick 8259，focus_losses 0。离屏 300 预热加 3000 测量，720p 134.567 FPS、GPU P95 3.453 ms，1080p 120.166 FPS、GPU P95 4.327 ms，targets 通过。
- **逐里程碑审计**　Build/Cloud/checks/m67/M61-M66-AUDIT.md 记录 M61-M66 的场景、真机/主机边界和不可直接比较的动态量。
- **发现的坑与修复**　M66 输入 CSV 曾把 W/空格 input 强行写成 1，M67 改成真实固定步位掩码并在采集器拒绝 DOWN/DASH 冲突、检查 JUMP 位。M67 增加 right_drag_quality，小于 0.02 rad 标 small_response。M67 首次 Vulkan 编译暴露 WGSL metal 不可变，改为 var 后重新渲染通过。M66 缺少材质参数诊断，M67 增加 rough-low/high、metal-low/high 的本地 uniform 诊断参数，协议、schema、场景文件不变。
- **画面/CSV/规模证据**　Build/Cloud/checks/m67/evidence/m67-material-light-compare.jpg 为 legacy/contact/full 与四档材质同机位并排图。lighting-study.csv 和 material-study.csv 记录 PNG、luma、CRC、帧时间、静动态规模和软件标记。材质四档 mean_luma 为 106.87、103.22、110.77、77.30，CRC 均变化。verify.json 为 content 02047afd、verified_win=true，静态 1,060,118，首帧动态 68,946。fullhd.csv 是主机 llvmpipe 三帧诊断。
- **验证/交付**　Linux 全套 149/149。M67 capture-tests-final.log 5/5，含真实位掩码和小拖动质量测试。Windows 交叉构建、PE/依赖检查通过。M67-02047afd-Win64-local.zip SHA-256 ea40529afc075aec6a03f87f13b82b83f4bbd5621c9a4d675e89e6ff1618eb2e，含 Studies.cmd。报告 M67-REPORT.md 与 M67-REPORT.json。
- **下一步**　先等作者对下一次上电脑测试明确点头。授权后运行 M67 Window1080，再运行 Offscreen，重新验 RTX 3060、非软件渲染、静态至少 1,000,000、1080p 平均至少 60 FPS、P95 不超过 20 ms，并收集材质/光照截图。回传自动复核并继续，不远程开机、不抢屏。


### M68 · 2026-12-21 10:05 UTC · 深度门控修复与主机侧交付完成，等真机授权

- **差距列**　作者电脑已关机，本轮没有上电脑、远程开机或抢屏。M67、M68 尚未在 RTX 3060 真机运行。M68 的图像和 CSV 来自主机 llvmpipe，只作功能证据，不能作硬件性能结论。真人手感、长稳、材质主观评价、完整 GI 和 1080p 真机窗口未验。车辆仍为原创补件，原始车身资产缺失，GI 仍是有限近似。
- **M68 决定与修复**　继续第 2 阶段，优先修补屏幕空间接触遮蔽的真实深度门控缺口。GLSL `post.frag` 与 Voyager WGSL 的 contact/full 分支加入 0.001 到 0.12 米有界深度前后门控，只接受更靠近相机的采样。协议、schema、文档索引和回归门禁冻结，没有新增协议字段。
- **画面、CSV、规模**　`Build/Cloud/checks/m68/evidence/m68-contact-material-compare.jpg` 为同机位 legacy/contact/full 与四档材质对照。`occlusion-study.csv` 记录三种光照图、M67 对照 CRC、RGB 平均绝对差、帧时间、静动态规模和软件标记。legacy CRC 与 M67 一致，contact/full 相对 M67 的 RGB 平均绝对差为 `0.953506/0.744678`，对应 changed RGB pixels 为 `308444/295321`。`material-study.csv` 记录 rough-low/high、metal-low/high，mean_luma 为 `107.50/103.81/111.33/77.91`，四档 CRC 均不同。`fullhd.csv` 是 1920×1080 三帧主机 llvmpipe 诊断，不能代替真机帧时间。
- **规模核对**　`verify.json` content_id `02047afd`，静态三角形 `1,060,118`，首帧动态三角形 `68,946`，最终动态三角形 `70,362`。M68 legacy 图与 M67 逐像素一致。
- **测试与交付**　Linux 全套 `149/149`，capture `5/5`，meter `1/1` 通过。Windows 交叉构建、PE/依赖检查和 Win64 ZIP 11 文件逐项核对通过。包 `M68-02047afd-Win64-local.zip` SHA-256 `b76bb7ca175eba0ecae94d1c7e76262573a219afc4d050038b8a42bd10dc0760`。入口为 `win/Window1080.cmd`、`win/Window.cmd`、`win/Offscreen.cmd`、`win/Studies.cmd`。报告为 `Build/Cloud/checks/m68/M68-REPORT.md` 与 `.json`。
- **下一步**　停在等作者明确点头的真机检查点。获授权后可将 M67+M68 合并测试，先运行 M68 `Window1080.cmd`，再运行 `Offscreen.cmd` 和 `Studies.cmd`，核对 RTX 3060、非软件渲染、静态至少 1,000,000、1080p 平均至少 60 FPS、P95 不超过 20 ms，并保留截图、window/actions CSV、离屏 CSV 和材质/光照 JSON。测试完自动反馈并继续。


### M69 · 2026-12-21 12:08 UTC · 长稳采集路径与漂移门禁主机侧完成，等真机授权

- **差距列**　M69 新包尚未在 RTX 3060 真机运行。新增 `Soak.cmd` 的 6000 帧长稳入口未验。主机 llvmpipe 只作固定步、画面和规模功能证据，不能作性能结论。真人手感、长稳、材质主观评价、完整 GI 未验。M68 右拖 `small_response=0.00463867 rad`，actions 数值来自固定步脚本，不代表真人操作。车辆仍为原创补件，原始车身资产缺失。
- **决定与实现**　M68 真机窗口、离屏和 Studies 均通过后，M69 选择补长稳真实缺口。`tools/slice_capture.rs` 新增 `soak` 模式，未来真机运行时在 1920×1080 预热 300 帧并测量 6000 帧。逐行校验设备、content、帧号、尺寸、静态三角形、动态三角形，任何动态三角形数量漂移即失败。没有新增协议字段，协议/schema/索引/回归门禁冻结。
- **主机画面/CSV/规模证据**　`Build/Cloud/checks/m69/evidence/m69-soak-full.png` 是 1280×720 full 光照最终帧，`m69-soak-full.csv` 有 60 帧 0–59，`m69-soak-summary.json` 标记 `software_rendering=true`、llvmpipe、静态 `1,060,118`、动态集合 `[68,946]`，无几何漂移。`m69-fullhd.png/.csv/.json` 为 1920×1080 三帧功能 smoke。主机帧时间不作性能结论。
- **测试/交付**　Linux 全套 `149/149`，M69 capture `6/6`，meter `1/1` 通过。Windows PE、依赖检查和 Win64 ZIP 12 文件逐项核对通过。包 `Build/Cloud/checks/m69/M69-02047afd-Win64-local.zip` SHA-256 `0192c975b57be0efbf3ed1d90d91c923cae441595b16990be12a81cef5978711`。入口 `win/Window1080.cmd`、`win/Offscreen.cmd`、`win/Studies.cmd`、新增 `win/Soak.cmd`。报告 `Build/Cloud/checks/m69/M69-REPORT.md/.json`。
- **M68 真机已验基线**　`~/workspace/specforge-m61-capture/m68/M67-M68-REAL-REPORT.md`：M68 包 SHA-256 `b76bb7ca175eba0ecae94d1c7e76262573a219afc4d050038b8a42bd10dc0760`，RTX 3060 Laptop 596.49、`software_rendering=false`、静态 `1,060,118`，Window1080 `137.188 FPS`、swap mean/P95 `7.289/8.060 ms`，720p/1080p `144.858/123.446 FPS`、1080p GPU P95 `4.356 ms`，Studies CRC 均不同。
- **下一步**　停在等作者明确点头的真机检查点。获授权后依次运行 M69 `Window1080.cmd`、`Offscreen.cmd`、`Studies.cmd`、`Soak.cmd`，核对哈希、RTX 3060、非软件渲染、静态至少 1,000,000，并保留窗口、离屏、材质/光照和 6000 帧长稳证据。不上机前不远程开机、不抢屏。


### M70 · 2026-12-21 13:21 UTC · 延长稳定性采集入口主机侧完成，等真机授权

- **差距列**　M70 新包尚未在 RTX 3060 真机运行，`LongSoak.cmd` 的 36,000 帧入口未验。M69 真机 Soak 只有 6000 帧、约 50 秒量级，不能代表数小时长稳。真人手感、右拖、材质主观评价、完整 GI 未验。M69 真机仅确认 W/空格 observed，右拖与 `human_feel` unverified。车辆仍为原创补件，原始车身资产缺失。
- **决定与实现**　M69 无几何漂移后，M70 将稳定性观察延长到 36,000 帧。`tools/slice_capture.rs` 新增 `longsoak`，1920×1080 预热 300 帧、测量 36,000 帧，保留 6000 帧 `soak`。两个入口逐行检查设备、content、帧号、尺寸、静态/动态三角形，任何动态数量漂移即失败。没有新增协议字段，协议/schema/索引/回归门禁冻结。
- **主机画面/CSV/规模证据**　`Build/Cloud/checks/m70/evidence/m70-longsoak-functional.png` 是 1280×720 full 光照最终帧，`m70-longsoak-functional.csv` 有 30 帧 0–29，`m70-longsoak-summary.json` 标记 `software_rendering=true`、llvmpipe、静态 `1,060,118`、动态 `[68,946]`，无几何漂移。`m70-fullhd.png/.csv/.json` 为 1920×1080 三帧功能 smoke。主机帧时间不作性能结论。
- **测试/交付**　Linux 全套 `149/149`，M70 capture `6/6`，meter `1/1` 通过。Windows PE、依赖检查和 Win64 ZIP 13 文件逐项核对通过。包 `Build/Cloud/checks/m70/M70-02047afd-Win64-local.zip` SHA-256 `472d5d67b9a4318778dfab13dd9e89f19f880e610b9dbe254b9d080bdf7d385c`。入口 `win/Window1080.cmd`、`win/Offscreen.cmd`、`win/Studies.cmd`、`win/Soak.cmd`、新增 `win/LongSoak.cmd`。报告 `Build/Cloud/checks/m70/M70-REPORT.md/.json`。
- **M69 真机已验基线**　`~/workspace/specforge-m61-capture/m69/M69-REAL-REPORT.md`：M69 包 SHA-256 `0192c975b57be0efbf3ed1d90d91c923cae441595b16990be12a81cef5978711`，RTX 3060 Laptop 596.49、`software_rendering=false`、静态 `1,060,118`，Window1080 `137.259 FPS`、swap P95 `8.140 ms`，720p/1080p `139.710/119.047 FPS`、1080p GPU P95 `4.410 ms`，Soak 6000 帧 `119.605 FPS`、GPU P95 `4.451 ms`，无几何漂移，约 50 秒量级。W/空格 observed，右拖与真人手感未验。
- **下一步**　停在等作者明确点头的真机检查点。获授权后运行 M70 `Window1080.cmd`、`Offscreen.cmd`、`Studies.cmd`、`Soak.cmd`，最后运行 `LongSoak.cmd`，核对哈希、RTX 3060、非软件渲染、静态至少 1,000,000，并保留 36,000 帧长稳 CSV。不上机前不远程开机、不抢屏。


### M71 · 2026-12-21 14:49 UTC · Capture 子进程超时/挂死修复，等真机复验

- **差距列**　M71 尚未真机复验。M70 Window1080 在 300 秒观察中超时，LongSoak 超过 10 分钟未收敛，均无结果 JSON。M70 Offscreen 1080p 仅 `74.061 FPS`，低于 M69，需复核。真人手感、右拖、材质主观评价、完整 GI 未验。主机无硬件 GPU，M71 新鲜 SwiftShader smoke 只作功能记录。
- **根因与修复**　Capture 原先对窗口使用阻塞式 `Command::status()`，对 render 使用 `Command::output()`。M71 改为轮询 `Child::try_wait()`，stdout/stderr 重定向到结果目录。窗口超时 300 秒，3000/6000/36000 帧 render 超时 300/600/900 秒。超时主动 kill、wait，写 `.timeout.txt`，Capture 返回失败码。没有改渲染器、场景、协议或 schema。
- **画面/CSV/规模证据**　`Build/Cloud/checks/m71/evidence/m71-runner-fix.png/.csv/.json` 是 M70 同场景 llvmpipe 功能证据的字节继承副本，`m71-runner-fix-summary.json` 标记 `fresh_host_render=false`，30 帧 0–29 完整，静态 `1,060,118`，动态 `[68,946]`。`m71-fullhd.png/.csv/.json` 同样标明来源。新鲜 `m71-host-render-attempt.json` 为 SwiftShader smoke，不作性能结论。
- **测试/交付**　Linux 全套 `149/149`，capture `7/7`，meter `1/1` 通过，新增 stuck-child timeout kill 测试。Windows PE、依赖检查和 Win64 ZIP 13 文件逐项核对。包 `Build/Cloud/checks/m71/M71-02047afd-Win64-local.zip` SHA-256 `7e958e5fb9c505a5d3c66ff4eb4331737ef220a95c37d0bc095052eb9e7f08ca`。入口 `win/Window1080.cmd`、`win/Offscreen.cmd`、`win/Studies.cmd`、`win/Soak.cmd`、`win/LongSoak.cmd`。
- **M70 真机已验/未验**　M70 包 SHA-256 `472d5d67b9a4318778dfab13dd9e89f19f880e610b9dbe254b9d080bdf7d385c`，RTX 3060 非软件渲染。Offscreen 720p/1080p `92.858/74.061 FPS`，Studies 全部 rc0，Soak 6000 帧 `74.444 FPS`。Window1080 超时未验，LongSoak 超过 10 分钟未验，无结果 JSON。该口径已写入 `Build/Cloud/checks/m71/M71-REPORT.md/.json`。
- **下一步**　停在等作者明确点头的真机检查点。获授权后运行 M71 五个入口，重点确认 Window/LongSoak 在子进程退出或超时后正常返回，保留 `.stdout`、`.stderr`、`.timeout.txt`，并复核 1080p 性能下降是否可复现。不远程开机、不抢屏。


### M72 · 2026-12-21 14:57 UTC · Capture 进程树与入口脚本加固，等待真机复验

- **差距列**　M72 尚未在 RTX 3060 真机复验。Window1080、Soak、LongSoak 的修复后行为未验，M70 Window1080/LongSoak 无结果 JSON。M70 真机 1080p 仅 `74.061 FPS`，需用 M72 同口径复核。真人手感、右拖、材质主观评价、完整 GI 未验，车辆仍为原创补件。主机无硬件 GPU，M72 主机证据不作性能结论。
- **根因与修复**　M70 Capture 的阻塞式 `Command::status()`/`Command::output()` 可能在异常消失、驱动挂起或后代持有句柄时长期等待。M71 已改为 `Child::try_wait()` 轮询、文件重定向和超时 kill。M72 增加 Windows `taskkill /T /F` 进程树终止，正常/失败写 `.exit.txt`，超时写 `.timeout.txt`，并移除五个入口脚本的 `pause`，避免 Capture 返回后假性挂起。协议/schema/索引/回归门禁未改。
- **证据**　`Build/Cloud/checks/m72/evidence/m72-runner-fix.png/.csv/.json` 是 M70 llvmpipe 继承功能证据，30 帧、静态 `1,060,118`、动态 `[68,946]`、`fresh_host_render=false`。主机没有新硬件帧时间。报告 `Build/Cloud/checks/m72/M72-REPORT.md/.json`。
- **验证/交付**　Linux `149/149`、capture `7/7`、meter `1/1` 通过。Win64 ZIP 13 文件逐项核对，包 `Build/Cloud/checks/m72/M72-02047afd-Win64-local.zip`，SHA-256 `1b142397ae8b1e19142ab7c24be5904cf37edd69c9496a85d731dbab89468b29`。入口 `Window1080.cmd`、`Offscreen.cmd`、`Studies.cmd`、`Soak.cmd`、`LongSoak.cmd`。
- **下一步检查点**　等作者当次明确点头后运行五个 M72 入口，重点确认 Window/LongSoak 正常返回或按上限产生 `.timeout.txt`，保留退出状态、截图、CSV 和规模字段。不上机前不远程开机、不抢屏。

### M73 · 2026-12-21 16:39 UTC · 四项长期缺口主机收尾，等待 A/B 拍板与真机/真人窗口

- **差距列**　真人手感仍未验，脚本只证明 Runtime 消费了 W、空格和大角度右拖。材质/光照主观观感仍未在 RTX 3060 窗口验收。完整 Lumen 级 GI 未实现，当前能力与天花板见 `Build/Cloud/checks/m73-human-gaps/GI-CEILING.md`。曲面车身尚未在 RTX 3060 窗口验证。主机无硬件 GPU，M73 PNG/CSV 只作功能证据，不作性能结论。作者尚未选择 A（恢复 UE5 源码逐模块移植）或 B（继续近似独立引擎），不私自转向。
- **右拖/试玩**　`evidence/input/input-study-summary.json` 报告 `meaningful_response=true`、`max_abs_drag_rad=0.11718750`、`w_forward=true`、`space_jump=true`、`turn_key=true`、`right_drag=true`，`human_feel=unverified`。`evidence/input/actions.csv` 保留真实位掩码和 `drag_dx`，哈希 `b00b31ffa6889cca3213234c6d21620ffe53fb4cc29d888430176d3d58416d1d`。新增 `PLAY-HUMAN.cmd`、`PLAY-HUMAN.txt`，入口使用同目录 `human-play/game.sfp` 与 `Voyager.exe`。真人试玩包 `M73-human-play-Win64-local.zip` SHA-256 `5f2d4c21820506c94043ff2a11bf82c2bb22d8ed285c97a38c4f43862a930e40`，未在本机 Windows 启动，等作者授权窗口。
- **材质/光照**　`M73-material-light-board.png` 是同机位 `legacy/contact/full` 加四档 roughness/metalness 参数大图，主机 llvmpipe 功能证据，哈希 `cf0edeafb4ac24062e81b90a32029a0b26cb158285ac17b820c78f032833f609`。真机主观评价仍未验。
- **GI**　M73 增加四个固定 analytic irradiance probes，保留接触遮蔽和漫反射反弹。`evidence/gi/gi-study.json` 三档 CRC `9374d554/199ae395/226f2b26`，mean luma `107.46/105.70/106.66`，静态 `1,060,118`，`fresh_host_render=true`、`performance_conclusion=false`。`GI-CEILING.md` 明确缺少场景辐照度缓存、无限多反弹、硬件光追、时域历史和全局反射架构，Lumen 级工作等 A/B 拍板。
- **车身**　`tools/offroad_slice.rs` 的原创曲面车身已组装到 `M73-m65.sfp`。严格验证 `content_id=46de9064`、`vehicle_triangles=75,332`、`bones=46`、`static_triangles=1,060,118`、`verified_win=true`。同机位截图 `evidence/car/m73-m65-curved.png` 哈希 `904ce7899d6b9ff9573fd3f5ed9efcfa52df2d9a661d5271fba8b87e72cd1323`，对应 `m73-m65-curved.csv`、`.json`，设备 `llvmpipe | Vulkan | Cpu`、`software_rendering=true`、1280×720、动态 `84,786`，只作画面/路径功能证据。截图可辨车漆、玻璃、轮拱、轮胎、轮毂、灯组、格栅和车顶灯条。
- **构建**　已用项目 `build.sh --debug --skip-tests`、`CARGO_BUILD_JOBS=1`、`RUST_TEST_THREADS=1` 刷新 Linux Vulkan `target/linux/debug/specforge`，二进制哈希 `d20ae38659171d04c429673bc9bab6da51bcfea9f381f9efc9b4fa018705e5f3`。协议、schema、文档索引和回归门禁未改。
- **下一步检查点**　先等作者选择 A/B。获当次明确窗口授权后，优先解压 `M73-human-play-Win64-local.zip` 双击 `PLAY-HUMAN.cmd`，由作者亲自判定手感，再用对应验证包出具材质/车身真机报告。验证遵循 STATE 顶部 2026-12-22 00:06 折中口径，`run-*/REPORT.md + report.json` 原样回传。
