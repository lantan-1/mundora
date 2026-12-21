# gltf-import

独立的 Rust 2024 静态网格导入库，只依赖标准库。输入为 glTF 2.0，输出为
`Result<Vec<DrawItem>, String>`。导入只在 CPU 上进行，无需 UE、GPU 或联网。

## 使用

在本目录运行 `cargo test --offline --locked`。测试在内存里拼装 GLB，并在临时目录
创建外部缓冲文件。以下示例也随测试执行。

```rust
use gltf_import::{from_bytes, load, DrawItem};

fn read_asset(path: &str) -> Result<Vec<DrawItem>, String> {
    load(path) // 支持 .gltf 和 .glb
}

let json = br#"{"asset":{"version":"2.0"},"scenes":[{}]}"#;
assert!(from_bytes(json)?.is_empty());
# Ok::<(), String>(())
```

- `load(path)` 按文件内容识别 JSON 或 GLB。相对 URI 以模型所在目录为基准，
  支持 UTF-8 百分号转义、多缓冲混用。只读取该目录及子目录中的文件，不请求远程 URI。
- `from_bytes(bytes)` 适合已经载入内存的 GLB 或内嵌 JSON，遇到外部缓冲会报错。
  两个入口均接受带标准填充的 base64 data URI。GLB 的第一个无 URI 缓冲使用 BIN，
  按声明长度排除末尾的对齐字节。

## 输出约定

按 [Khronos glTF 2.0 规范](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html)
处理以下子集。

| 项目 | 行为 |
| --- | --- |
| 场景选择 | 优先使用 `scene`，省略时取第一个场景。没有 `scenes` 时推断无父节点的根。连节点也没有时，每个 mesh 按单位矩阵导入一次。 |
| 层级 | 按根和子节点声明顺序深度优先遍历。每个节点实例的每个 primitive 输出一个独立的 `DrawItem`，复用同一 mesh 会复制顶点。 |
| 变换 | 列主序 matrix 或 `T × R × S`，四元数为 xyzw。世界矩阵为父世界矩阵乘局部矩阵。保留右手、Y 向上、米制坐标。 |
| 顶点 | `POSITION` 和 `NORMAL` 为 f32 VEC3，`TEXCOORD_0` 为 f32 VEC2。支持两级 byteOffset 和交错 byteStride。缺少法线或 UV 时对应字段为 None。 |
| 法线和绕序 | 法线乘世界矩阵线性部分的逆转置并归一化。行列式为负时交换每个三角形的后两个索引。有法线但变换不可逆时返回错误。 |
| 索引 | 只处理 TRIANGLES。u16 和 u32 统一输出 u32，未提供索引时按顶点顺序生成。索引相对于本条目的顶点数组。 |
| PBR | 读取 `baseColorFactor`、`metallicFactor`、`roughnessFactor`、`emissiveFactor`。默认值依次为线性 RGBA 全 1、1、1、黑。省略材质时使用同一默认值；无 `pbrMetallicRoughness` 时仍读取法线/遮蔽/自发光槽。 |
| 纹理 | 五个槽（baseColor/metallicRoughness/normal/occlusion/emissive）各保存 `textures` 下标、texCoord 与 `KHR_texture_transform`（offset/rotation/scale，`TextureTransform::apply` 按规范公式变换 UV；导入器不烘焙进顶点，消费方采样或打包时应用）。纹理编号只在原资产中有效。不会读取图片，也不输出其他 UV 集。 |

这是静态几何子集。动画、蒙皮、形变权重和额外材质通道不参与计算。遇到 `KHR_texture_transform` 以外的必需扩展、
稀疏访问器、归一化整数属性或不支持的图元会报错。导入器检查访问范围、索引和选中
场景的节点环，未实施完整 schema 校验。大型重复实例场景需留意摊平后的内存占用。

## 与 UE5 导入管线的差距

Epic 的 [glTF 导入说明](https://dev.epicgames.com/documentation/en-us/unreal-engine/importing-gltf-files-into-unreal-engine)
区分 Content Browser 单资产导入和 Import Into Level 整场景导入。
[Interchange 框架](https://dev.epicgames.com/documentation/en-us/unreal-engine/interchange-framework-in-unreal-engine)
支持异步处理和可定制的导入流程。

| 环节 | 本原型 | 接近 UE5 工作流还需要什么 |
| --- | --- | --- |
| 资产导入 | 同步解析后直接返回内存数据 | 增加后台任务、可配置导入选项、资产标识和重新导入记录 |
| 场景放置 | 静态几何已烘焙到世界空间 | 保留原始节点树、局部变换和共享网格，支持编辑实例及动画 |
| 渲染资源 | 提取几何、PBR 常量和纹理引用 | 解析图片及采样器、构建材质与 GPU 资源，补充切线、碰撞和 LOD 构建 |

## 主引擎接入方案

2026-12-17 已完成第 1 步的依赖接入与无头校验：主引擎 `--check-glb <model.glb>` 输出条目/顶点/三角/贴图统计，未修改的 Everest 客机 GLB 原生导入 2770 条目、1,057,480 三角。后续按以下顺序接入渲染。

1. 在 `engine/Cargo.toml` 的依赖表增加 `gltf-import = { path = "../prototypes/gltf-import" }`。
   在 `build_scene` 附近按资产路径缓存载入结果，用 `MeshHandle` 关联引擎绘制项和 GPU 缓冲。
   保留 `cube_vertices()` 作为灰盒资源。
2. 将顶点打包成位置、法线、UV 共 8 个 f32，缺法线时按面拆点补平面法线，缺 UV 时填零。
   主绘制和阴影管线的顶点步长都从 24 调为 32 字节。两个 pass 都要按网格绑定缓冲、
   使用 `wgpu::IndexFormat::Uint32` 和各自的索引范围。同步核对 `max_items` 和 uniform 容量。
3. 资产内变换已经烘焙，直接预览时用单位 model。规格里的 Actor 放置变换单独叠加，
   `to_engine` 只处理规格坐标，避免对 glTF 顶点再换一次轴。若 Actor 有非均匀缩放，
   还需将 WGSL 中的法线变换改为对应的逆转置。
4. 将 RGB 和粗糙度写入 `color_rough`，金属度写入 `cam_metal.w`。后续扩展返回值，
   保存 textures、images 和 samplers 表，按资产与纹理下标缓存 sRGB 基色图，
   在 WGSL 里用 UV 采样并乘基色因子，另行处理透明度。
5. 先用带镜像和多材质的三角形场景核对剔除、阴影与颜色，再用项目计划中的客机 GLB
   测导入耗时、峰值内存和帧率。高实例数场景可在摊平前拆分共享 mesh 与实例矩阵。
