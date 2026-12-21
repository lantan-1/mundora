# 改虚幻 5 源码瘦身成 AI 版 —— 执行计划

定版：2026-12-16 20:20，用户亲选「改虚幻5源码瘦身成AI版」。
此前三版（工具链遥控器 / 独立重写小引擎）均作废，以本文件为准。
已建成的规格格式、校验器保留，作为 AI 入口的输入格式。

## 底子

- 虚幻 5.9 源码，公开仓库 github.com/UnrealEngine/UnrealEngine，release/5.9 分支。
  5.9 新 EULA（2026-12-10 生效）允许公开分发修改版源码：须附 EULA、
  界面/README/下载页标注「独立维护的 Unreal Engine 修改版 fork」、
  引擎代码不得改授 MIT/GPL、游戏收入超 100 万美元后 5% 版税。
- 构建机：用户电脑（i7-11800H、RTX 3060 6GB、内存 16GB、E 盘空闲 473GB）。
  主机无 GPU、内存 7.8GB，只能写规格/脚本，不能编译引擎。
- 前置缺口（2026-12-16 实测）：git 已装；Visual Studio 未装
  （需 VS2022 17.14+ 或 VS2026，含 C++ 游戏开发组件，约 10–20GB，
  安装需管理员确认，用户接力）；Epic/GitHub 账号关联可能仍需用户登录一次。

## 体积与耗时实话

- 源码克隆约 26GB（浅克隆更小）+ Setup.bat 下载二进制 18GB+；
  完整源码构建后目录 100–200GB 量级，E 盘放得下。
- 首次全量编译：强机 10–40 分钟；16GB 内存笔记本实测案例约 2 小时，
  内存是瓶颈（并行度被压低）。升 32GB 内存收益最大，待用户决定。
- **瘦不到 2MB。** Sculta 2MB 是因为它只有几何内核；
  UE5 的渲染器+物理+着色器本身就是几百 MB 量级。
  现实目标：编辑器安装从约 100GB 瘦到 20–35GB，
  AI 运行时（打包游戏）控制在 300–800MB，启动与生成速度数量级提升。

## 瘦身清单

保留（引擎核心，AI 出游戏要用的）：
- Runtime 核心、Renderer（Nanite/Lumen 先保留，测体积后再议）、
  Chaos 物理、Animation、Audio、Input、Slate 基础（无头命令需要最小集）
- Python 脚本插件、Remote Control（AI 入口通道）
- Commandlet 无头模式：UnrealEditor-Cmd，不开 GUI 生成关卡/截图/打包
- glTF 导入（Interchange 核心部分）、基础材质系统

砍掉/禁用（人用工作流与非核心）：
- 编辑器 GUI 大部分：关卡编辑器界面、蓝图编辑器、材质编辑器、Sequencer 界面
  （保留其运行时数据格式，AI 用规格生成，不用界面编辑）
- Marketplace/Launcher 集成、Datasmith、USD、Alembic、MetaHuman、
  Control Rig 编辑器、Modeling Tools、Landscape/Foliage 编辑工具、
  Take Recorder、Virtual Production、Hair/Groom 编辑、Water 编辑工具
- 全部目标平台 SDK 只留 Win64；示例内容、模板、Starter Content 全删
- PDB 调试符号默认关（省几十 GB）；DerivedDataCache 设上限

实现手段（按侵入性从小到大，逐步验证）：
1. 插件禁用清单 + 目标配置（Target.cs 里关 bCompileEditor 等）——不动源码先量体积
2. InstalledEngineBuild 裁剪图：只打需要的模块
3. 源码级删除/条件编译：Editor 模块拆分、无头专用目标 `UESC-Cmd`
4. 加入 AI 层：规格解析 Commandlet（读 .game.yaml → 生成关卡 → 截图 → 报告），
   对外一条命令 `uesc eval --strict --out 车站 --render 预览.png 车站.game.yaml`

## 里程碑

- M0 地基：E 盘浅克隆 5.9 源码 + 装 VS + Setup.bat + 原版 Development Editor
  编译成功并能无头跑一条 Python 脚本生成方块关卡截图。验收：截图回主机。
- M1 第一刀：插件禁用清单 + 关 PDB + 只留 Win64，重编并量体积/启动时间，
  与原版对比出表。验收：关卡生成脚本仍跑通。
- M2 AI 入口：规格 Commandlet 进源码，车站规格一条命令生成关卡+截图。
  验收：与网页灰盒同规格，UE5 画质出图。
- M3 深瘦身：编辑器 GUI 模块源码级裁剪，无头专用目标，体积压到目标区间。
- M4 产品化：fork 仓库整理（EULA、独立 fork 标注、README），
  城际车站垂直切片作为演示游戏打包。

## 风险

- 16GB 内存编译慢、可能爆内存：限并行度、关其他大软件、夜间跑。
- 砍模块易连环断依赖：每刀一编译一验收，不批量砍。
- Epic 更新合并成本：锁定 5.9 分支，不追主线，安全补丁按需 cherry-pick。
- 账号与登录：GitHub/Epic 关联、VS 安装确认等敏感步用户接力，助手不代输密码。
