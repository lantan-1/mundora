# MetaHuman 角色接入评估（2026-12-19，只评估未下载）

## 差距排最前（结论先行）
1. **创建端卡在 UE 本体**：MetaHuman Creator 自 UE 5.6 起在引擎内运行，
   需装 UE 5.6+ 并勾 MetaHuman Creator Core Data、启用插件（Epic FAQ）。
   主机无 GPU、用户电脑未装 UE5——**造角色这一步必须在装了 UE 的机器上做**，
   这是全链最大前置成本（UE 本体数十 GB，用户电脑 E 盘可装，需用户点头）。
2. **导出格式无官方 glTF 直出确认**：Epic 明说角色与动画可用于任何引擎，
   但未查到 5.6+ 官方 FBX/glTF 导出路径文档。现实路径是 UE 内导出 FBX
   （骨骼网格+贴图）→ Blender 转 glTF，或 Maya/Houdini 插件（Fab 标准许可证
   免费）。FBX 解析器已有（道具包 pack_fab_props），glTF 导入已有。
3. **骨骼规模差两个数量级**：现角色 15 关节程序化人形；MetaHuman 面部约
   875 骨、身体约 342 骨、LOD0 约 700 个 corrective blendshape（外部资料，
   非 Epic 官方数）。palette storage buffer 可变关节数已于 2026-12-19 完成
   （描述符表+65536 矩阵容量，1217 骨场景验收）；骨骼 LOD
   （远距离只跑身体骨）未做，千骨每具每帧约 156KB 双帧上传。
4. **面部驱动是 RigLogic/DNA，不是普通动画曲线**：表情由 DNA 文件 +
   RigLogic 求解（OpenRigLogic MIT 开源可移植）。不接 RigLogic 就只有
   静态脸+身体动画；接则需移植 DNA 解析与求解（C++ 库，Rust FFI 或重写）。
   降级路：ARKit 52 blendshape 路线（外部工具转换）或只烘焙表情 morph。
5. **头发是 groom 发丝**：LOD0 发丝渲染（UE 内每角色约 2–4ms 外部估计），
   本引擎无发丝管线；LOD1+ 是 hair cards（贴图卡片），可走现有
   MASK/BLEND+双面管线——**首版只接 cards，发丝不做**。
6. **皮肤材质**：MetaHuman 皮肤是分层材质+次表面散射（SSS）+微细节法线+
   皱纹图。本引擎 PBR GGX 无 SSS，近看会塑料感；需补 wrap lighting/
   预积分 SSS 近似 + 皮肤贴图通道（albedo/normal/roughness/cavity）。
7. **许可证口径冲突未决（needs-review）**：MetaHuman 官网/FAQ 明说可用于
   任何引擎、无版税（Non-Engine Product）、年收入超 100 万美元在 UE 外
   渲染需 UE 席位；但 Epic Content License 的 MetaHuman 附加条款仍有
   「acquired MetaHuman Content 只能 UE-Only」措辞。稳妥读法：自己在
   UE 5.6+ 工具里造的角色走 UE EULA 可出 UE；Fab 买/领的现成
   MetaHuman 内容包不碰。另：不得用 MetaHuman 角色/动画曲线训练 AI；
   名称商标无授权（宣传别蹭名）；源文件不得进公开仓库（同 Fab 口径）。
8. **服装**：MetaHuman 本体不含日常服装（Chaos Cloth 另配），站台乘客
   需另找 Fab 标准许可证服装或程序化衣服套新骨骼——重定向 （retarget）
   管线未建。

## 现有底子（可直接复用）
- glTF 导入：JOINTS_0/WEIGHTS_0、skins、inverseBindMatrices
  已解析；JOINTS_1 八影响已于 2026-12-19 全链扩完（导入/CPU/
  GPU 三路 LBS、skin8 场景验收，见 engine-wasm README）。
- GPU palette 蒙皮 + 速度缓冲 + 探针低模代理 + 角色贴图层已通；
  动画原型（TRS/slerp/混合/状态机）已有，身体动画可重定向到现有
  idle/walk/run 曲线（骨骼命名映射表要做）。
- Nanite 簇管线可吃身体网格（面部/头发 UE 内也不走 Nanite，照此分工）；
  MASK/BLEND/双面/半透明影管线可吃 hair cards 与服装镂空。
- 贴图管线：三槽+法线 mip+RMS 校准已通，皮肤 4K 贴图需纹理流式评估
  （现全量常驻，单角色贴图集数十 MB 量级，10 乘客同款共享可接受）。

## 接入方案（分阶段，每段可验收）
- **P0 前置（需用户拍板）**：用户电脑装 UE 5.6+（E 盘）+ MetaHuman
  Creator Core Data，造 1 个角色，Optimized/High 组装（面部 LOD1 约
  6.9K 三角甜点档），导出 FBX（身体+面部+cards 头发+贴图）。
  验收：导出文件清单+面数/骨数/贴图尺寸实测登记 ASSETS.md。
- **P1 静态接入**：FBX→glTF（Blender 无头或自研 FBX 解析扩蒙皮），
  引擎加载绑定姿势站进站台，皮肤贴图三槽，hair cards MASK。
  验收：截图对照现人偶，面数/显存/帧 encode 量化。
- **P2 身体动画**：骨骼重定向表（MetaHuman 身体骨→现有曲线），
  palette storage buffer 已于 2026-12-19 先行完成（同 8 影响）。
  验收：walk/idle 截图序列+速度缓冲 TSR 无拖影。
- **P3 皮肤材质**：wrap/预积分 SSS 近似、微细节法线、cavity AO。
  验收：近景截图两轮迭代，塑料感量化（高光峰/红润透光区）。
- **P4 面部（可选大头）**：二选一——(a) OpenRigLogic 移植（DNA 求解，
  表情全功能，工作量最大）；(b) ARKit 52 morph 转换（需 morph target
  管线新建，表情够用）。验收：眨眼/微笑/说话口型截图序列。
- **P5 服装与量产**：Fab 标准服装重定向或程序化服装套骨，
  骨骼/网格 LOD 分档（近 LOD1 面、远身体骨+低模），10 乘客实例化。
  验收：同屏 10 人帧成本量化。

## 成本估计（粗）
- P0：用户电脑下载安装 UE（数十 GB，时间看网速）+ 造角色人工。
- P1–P3：约 3–5 个增量件（每件半天内子代理量级）。
- P4a：独立大件（DNA 格式+RigLogic 求解移植，多日）；P4b 约 2 件。
- 不花钱：UE/MetaHuman 免费档（收入门槛内），Blender 免费。

## 来源
- Epic MetaHuman 许可证/FAQ：https://www.metahuman.com/license 、
  https://www.metahuman.com/faq （2026-12-19 网页搜索核实）
- 面部 LOD 面数/骨数/blendshape 数：外部资料（Accent Game Dev、
  Nautilus GS 文档），非 Epic 官方，P0 实测后以导出文件为准。
