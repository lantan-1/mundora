#![doc = include_str!("../README.md")]
mod accessor;
mod buffer;
mod json;
mod transform;

use accessor::Document;
use json::Json;
use std::{fs, path::Path};
use transform::Matrix;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: Option<[f32; 3]>,
    pub texcoord_0: Option<[f32; 2]>,
}

/// KHR_texture_transform values. The importer exposes them without baking
/// them into `Vertex::texcoord_0`; the consumer applies
/// `offset + R(rotation) * (scale * uv)` when sampling (or packing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureTransform {
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
}

impl Default for TextureTransform {
    fn default() -> Self {
        Self { offset: [0., 0.], rotation: 0., scale: [1., 1.] }
    }
}

impl TextureTransform {
    pub fn apply(&self, uv: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.rotation.sin_cos();
        let x = self.scale[0] * uv[0];
        let y = self.scale[1] * uv[1];
        [self.offset[0] + cos * x - sin * y, self.offset[1] + sin * x + cos * y]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureRef {
    /// Index into this asset's textures array, not an image index.
    pub index: usize,
    pub tex_coord: usize,
    pub transform: TextureTransform,
}

/// glTF alphaMode：OPAQUE 忽略 alpha；MASK 低于 alpha_cutoff
/// 的片元 discard（镂空）；BLEND 走透明混合。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlphaMode {
    #[default]
    Opaque,
    Mask,
    Blend,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub base_color_factor: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub base_color_texture: Option<TextureRef>,
    pub metallic_roughness_texture: Option<TextureRef>,
    pub normal_texture: Option<TextureRef>,
    pub occlusion_texture: Option<TextureRef>,
    pub emissive_texture: Option<TextureRef>,
    pub emissive_factor: [f32; 3],
    pub alpha_mode: AlphaMode,
    /// MASK 阈值（glTF 默认 0.5）；OPAQUE/BLEND 不用。
    pub alpha_cutoff: f32,
    /// glTF doubleSided（缺省 false）：false 时背面剔除，
    /// true 时双面绘制且背面法线翻转（引擎侧 orient）。
    pub double_sided: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color_factor: [1.; 4],
            metallic: 1.,
            roughness: 1.,
            base_color_texture: None,
            metallic_roughness_texture: None,
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            emissive_factor: [0., 0., 0.],
            alpha_mode: AlphaMode::Opaque,
            alpha_cutoff: 0.5,
            double_sided: false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct DrawItem {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub material: Material,
}

/// One glTF `skins[]` entry. `joints` are node indices; JOINTS_n values
/// index into this array. `inverse_bind_matrices` is column-major as
/// stored, one per joint (identity-filled when the asset omits them).
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub name: Option<String>,
    pub joints: Vec<usize>,
    pub skeleton: Option<usize>,
    pub inverse_bind_matrices: Vec<[f32; 16]>,
}

/// Per-vertex skinning attributes of one primitive, parallel to
/// `DrawItem::vertices`. `skin` indexes `SkinnedScene::skins` when the
/// referencing node declared one.
#[derive(Clone, Debug, PartialEq)]
pub struct Skinning {
    /// 8 影响：前 4 为 JOINTS_0/WEIGHTS_0，后 4 为
    /// JOINTS_1/WEIGHTS_1（缺省补零，MetaHuman 权重常 >4）。
    pub joints: Vec<[u16; 8]>,
    pub weights: Vec<[f32; 8]>,
    pub skin: Option<usize>,
}

/// A primitive plus its optional skinning. Skinned primitives keep
/// bind-space positions/normals (the mesh node's world transform is not
/// baked, per glTF skinning semantics); unskinned ones are world-baked
/// exactly as `load`/`from_bytes` have always returned them.
#[derive(Debug, PartialEq)]
pub struct SkinnedDrawItem {
    pub item: DrawItem,
    pub skinning: Option<Skinning>,
}

/// Node table entry for building a skeleton hierarchy. `translation`/
/// `rotation` (xyzw)/`scale` carry the authored TRS (defaults when
/// absent); when the node was authored with `matrix`, that is in
/// `matrix` (column-major) and the TRS fields stay at defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeInfo {
    pub name: Option<String>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub matrix: Option<[f32; 16]>,
    pub mesh: Option<usize>,
    pub skin: Option<usize>,
}

#[derive(Debug, PartialEq)]
pub struct SkinnedScene {
    pub items: Vec<SkinnedDrawItem>,
    pub skins: Vec<Skin>,
    pub nodes: Vec<NodeInfo>,
}

/// Import JSON or GLB with external buffers resolved under the file's directory.
/// Skinning attributes are dropped; skinned primitives come back in bind
/// pose. Use `load_skinned` to keep JOINTS_0/WEIGHTS_0 and skins.
pub fn load(path: impl AsRef<Path>) -> Result<Vec<DrawItem>> {
    Ok(load_skinned(path)?.items.into_iter().map(|i| i.item).collect())
}

/// Import self-contained JSON or GLB without filesystem access.
pub fn from_bytes(bytes: &[u8]) -> Result<Vec<DrawItem>> {
    Ok(from_bytes_skinned(bytes)?.items.into_iter().map(|i| i.item).collect())
}

/// Like `load`, keeping skinning attributes, skins and the node table.
pub fn load_skinned(path: impl AsRef<Path>) -> Result<SkinnedScene> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let base = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    import(&bytes, Some(base)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Like `from_bytes`, keeping skinning attributes, skins and the node table.
pub fn from_bytes_skinned(bytes: &[u8]) -> Result<SkinnedScene> {
    import(bytes, None)
}

fn import(bytes: &[u8], base: Option<&Path>) -> Result<SkinnedScene> {
    let (text, bin) = buffer::split(bytes)?;
    let root = json::parse(text)?;
    if root.field("asset")?.field("version")?.string()? != "2.0" {
        return Err("expected glTF 2.0".into());
    }
    // KHR_texture_transform is parsed into TextureRef::transform below.
    // Any other required extension stays a hard error: silently dropping
    // required data would render a wrong scene that looks successful.
    for ext in root.list("extensionsRequired")? {
        if ext.string()? != "KHR_texture_transform" {
            return Err(format!("required glTF extension unsupported: {}", ext.string()?));
        }
    }
    let buffers = buffer::read(&root, bin, base)?;
    Document { root: &root, buffers }.scene()
}

impl Document<'_> {
    fn texture_ref(&self, tex: &Json) -> Result<TextureRef> {
        let index = tex.field("index")?.index()?;
        self.root.at("textures", index)?;
        let mut transform = TextureTransform::default();
        let mut tex_coord = tex.uint("texCoord", 0)?;
        if let Some(ext) = tex.get("extensions")?.and_then(|e| e.get("KHR_texture_transform").ok().flatten()) {
            if let Some(v) = ext.get("offset")? { transform.offset = v.vector()?; }
            if let Some(v) = ext.get("rotation")? { transform.rotation = v.float()?; }
            if let Some(v) = ext.get("scale")? { transform.scale = v.vector()?; }
            // The extension may override which UV set is sampled.
            tex_coord = ext.uint("texCoord", tex_coord)?;
        }
        Ok(TextureRef { index, tex_coord, transform })
    }

    fn material(&self, primitive: &Json) -> Result<Material> {
        let mut m = Material::default();
        let Some(id) = primitive.get("material")? else {
            return Ok(m);
        };
        let material = self.root.at("materials", id.index()?)?;
        if let Some(pbr) = material.get("pbrMetallicRoughness")? {
            if let Some(color) = pbr.get("baseColorFactor")? {
                m.base_color_factor = color.vector()?;
            }
            if let Some(v) = pbr.get("metallicFactor")? {
                m.metallic = v.float()?;
            }
            if let Some(v) = pbr.get("roughnessFactor")? {
                m.roughness = v.float()?;
            }
            if let Some(tex) = pbr.get("baseColorTexture")? {
                m.base_color_texture = Some(self.texture_ref(tex)?);
            }
            if let Some(tex) = pbr.get("metallicRoughnessTexture")? {
                m.metallic_roughness_texture = Some(self.texture_ref(tex)?);
            }
        }
        for (slot, dst) in [
            ("normalTexture", &mut m.normal_texture),
            ("occlusionTexture", &mut m.occlusion_texture),
            ("emissiveTexture", &mut m.emissive_texture),
        ] {
            if let Some(tex) = material.get(slot)? {
                *dst = Some(self.texture_ref(tex)?);
            }
        }
        if let Some(v) = material.get("emissiveFactor")? {
            m.emissive_factor = v.vector()?;
        }
        if let Some(v) = material.get("alphaMode")? {
            m.alpha_mode = match v.string()? {
                "OPAQUE" => AlphaMode::Opaque,
                "MASK" => AlphaMode::Mask,
                "BLEND" => AlphaMode::Blend,
                other => return Err(format!("unsupported alphaMode: {other}")),
            };
        }
        if let Some(v) = material.get("doubleSided")? {
            // 非布尔报错，不静默当单面（与 alphaMode 同纪律）。
            m.double_sided = v.boolean()?;
        }
        if let Some(v) = material.get("alphaCutoff")? {
            m.alpha_cutoff = v.float()?;
            if !(0.0..=1.0).contains(&m.alpha_cutoff) {
                return Err(format!("alphaCutoff out of range: {}", m.alpha_cutoff));
            }
        }
        Ok(m)
    }

    fn primitive(&self, p: &Json, world: Matrix, skin: Option<usize>,
                 skins: &[Skin]) -> Result<SkinnedDrawItem> {
        if p.uint("mode", 4)? != 4 {
            return Err("only TRIANGLES supported".into());
        }
        let material = self.material(p)?;
        let attrs = p.field("attributes")?;
        let positions = self.attribute::<3>(attrs.field("POSITION")?)?;
        let normals = attrs.get("NORMAL")?.map(|id| self.attribute::<3>(id)).transpose()?;
        let uvs = attrs.get("TEXCOORD_0")?.map(|id| self.attribute::<2>(id)).transpose()?;
        let count = positions.count();
        if normals.as_ref().is_some_and(|a| a.count() != count)
            || uvs.as_ref().is_some_and(|a| a.count() != count)
        {
            return Err("attribute counts differ".into());
        }
        if attrs.get("JOINTS_2")?.is_some() || attrs.get("WEIGHTS_2")?.is_some() {
            return Err("JOINTS_2/WEIGHTS_2 (more than 8 influences) unsupported".into());
        }
        let skinning = match (attrs.get("JOINTS_0")?, attrs.get("WEIGHTS_0")?,
                              attrs.get("JOINTS_1")?, attrs.get("WEIGHTS_1")?) {
            (None, None, None, None) => {
                if skin.is_some() {
                    return Err("node declares a skin but primitive has no JOINTS_0/WEIGHTS_0".into());
                }
                None
            }
            (Some(j0), Some(w0), j1, w1) => {
                let (j1, w1) = match (j1, w1) {
                    (None, None) => (None, None),
                    (Some(j), Some(w)) => (Some(j), Some(w)),
                    _ => return Err("JOINTS_1 and WEIGHTS_1 must appear together".into()),
                };
                let joints0 = self.joints(j0)?;
                let weights0 = self.weights(w0)?;
                let joints1 = j1.map(|j| self.joints(j)).transpose()?;
                let weights1 = w1.map(|w| self.weights(w)).transpose()?;
                if joints0.len() != count || weights0.len() != count
                    || joints1.as_ref().is_some_and(|j| j.len() != count)
                    || weights1.as_ref().is_some_and(|w| w.len() != count) {
                    return Err("attribute counts differ".into());
                }
                let mut joints = Vec::with_capacity(count);
                let mut weights = Vec::with_capacity(count);
                for i in 0..count {
                    let mut j = [0u16; 8];
                    let mut w = [0f32; 8];
                    j[..4].copy_from_slice(&joints0[i]);
                    w[..4].copy_from_slice(&weights0[i]);
                    if let (Some(j1), Some(w1)) = (&joints1, &weights1) {
                        j[4..].copy_from_slice(&j1[i]);
                        w[4..].copy_from_slice(&w1[i]);
                    }
                    if w.iter().sum::<f32>() <= 0.0 {
                        return Err("skin weights sum to zero".into());
                    }
                    joints.push(j);
                    weights.push(w);
                }
                if let Some(skin) = skin {
                    let limit = skins[skin].joints.len();
                    // 零权重槽的关节下标可为任意填充值，不校验。
                    let bad = joints.iter().zip(&weights).any(|(j, w)|
                        j.iter().zip(w).any(|(&jj, &ww)|
                            ww > 0.0 && jj as usize >= limit));
                    if bad {
                        return Err(format!("JOINTS index outside skin joints ({limit})"));
                    }
                }
                Some(Skinning { joints, weights, skin })
            }
            _ => return Err("JOINTS_0 and WEIGHTS_0 must appear together".into()),
        };
        // Skinned vertices stay in bind space; joint matrices place them.
        let world = if skinning.is_some() { Matrix::IDENTITY } else { world };
        let mut indices = self.indices(p.get("indices")?, count)?;
        if !indices.len().is_multiple_of(3) {
            return Err("incomplete triangle".into());
        }
        let normal_matrix = world.normals();
        if normal_matrix.det < 0. {
            for triangle in indices.chunks_exact_mut(3) {
                triangle.swap(1, 2);
            }
        }
        let mut vertices = Vec::with_capacity(count);
        for i in 0..count {
            vertices.push(Vertex {
                position: world.point(positions.read(i)?)?,
                normal: normals.as_ref().map(|a| normal_matrix.apply(a.read(i)?)).transpose()?,
                texcoord_0: uvs.as_ref().map(|a| a.read(i)).transpose()?,
            });
        }
        Ok(SkinnedDrawItem { item: DrawItem { vertices, indices, material }, skinning })
    }

    fn mesh(&self, mesh: usize, world: Matrix, skin: Option<usize>,
            skins: &[Skin], out: &mut Vec<SkinnedDrawItem>) -> Result<()> {
        let primitives = self.root.at("meshes", mesh)?.field("primitives")?.array()?;
        for (i, p) in primitives.iter().enumerate() {
            let item = self.primitive(p, world, skin, skins)
                .map_err(|e| format!("meshes[{mesh}].primitives[{i}]: {e}"))?;
            out.push(item);
        }
        Ok(())
    }

    fn skins(&self, node_count: usize) -> Result<Vec<Skin>> {
        let mut out = Vec::new();
        for (i, skin) in self.root.list("skins")?.iter().enumerate() {
            let parse = |skin: &Json| -> Result<Skin> {
                let joints: Vec<usize> = skin.field("joints")?.array()?.iter()
                    .map(Json::index).collect::<Result<_>>()?;
                if joints.is_empty() {
                    return Err("skin has no joints".into());
                }
                if joints.iter().any(|&j| j >= node_count) {
                    return Err("skin joint node out of range".into());
                }
                let mut sorted = joints.clone();
                sorted.sort_unstable();
                if sorted.windows(2).any(|w| w[0] == w[1]) {
                    return Err("duplicate skin joint".into());
                }
                let skeleton = skin.get("skeleton")?.map(Json::index).transpose()?;
                if skeleton.is_some_and(|s| s >= node_count) {
                    return Err("skin skeleton node out of range".into());
                }
                let inverse_bind_matrices = match skin.get("inverseBindMatrices")? {
                    Some(id) => {
                        let m = self.matrices(id)?;
                        if m.len() != joints.len() {
                            return Err("inverseBindMatrices count != joints count".into());
                        }
                        m
                    }
                    None => vec![[1., 0., 0., 0., 0., 1., 0., 0.,
                                  0., 0., 1., 0., 0., 0., 0., 1.]; joints.len()],
                };
                Ok(Skin {
                    name: skin.get("name")?.map(Json::string).transpose()?.map(str::to_owned),
                    joints, skeleton, inverse_bind_matrices,
                })
            };
            out.push(parse(skin).map_err(|e| format!("skins[{i}]: {e}"))?);
        }
        Ok(out)
    }

    fn node_infos(&self, skin_count: usize) -> Result<Vec<NodeInfo>> {
        let nodes = self.root.list("nodes")?;
        let mut parents = vec![None; nodes.len()];
        for (i, node) in nodes.iter().enumerate() {
            for child in node.list("children")? {
                let child = child.index()?;
                let slot = parents.get_mut(child).ok_or("invalid child node")?;
                if slot.is_some() {
                    return Err(format!("node {child} has two parents"));
                }
                *slot = Some(i);
            }
        }
        nodes.iter().enumerate().map(|(i, node)| {
            let skin = node.get("skin")?.map(Json::index).transpose()?;
            if skin.is_some_and(|s| s >= skin_count) {
                return Err(format!("nodes[{i}].skin out of range"));
            }
            Ok(NodeInfo {
                name: node.get("name")?.map(Json::string).transpose()?.map(str::to_owned),
                parent: parents[i],
                children: node.list("children")?.iter().map(Json::index).collect::<Result<_>>()?,
                translation: node.get("translation")?.map(Json::vector).transpose()?.unwrap_or([0.; 3]),
                rotation: node.get("rotation")?.map(Json::vector).transpose()?.unwrap_or([0., 0., 0., 1.]),
                scale: node.get("scale")?.map(Json::vector).transpose()?.unwrap_or([1.; 3]),
                matrix: node.get("matrix")?.map(Json::vector).transpose()?,
                mesh: node.get("mesh")?.map(Json::index).transpose()?,
                skin,
            })
        }).collect()
    }

    fn scene(&self) -> Result<SkinnedScene> {
        let nodes = self.root.list("nodes")?;
        let skins = self.skins(nodes.len())?;
        let infos = self.node_infos(skins.len())?;
        let mut out = Vec::new();
        let explicit = self.root.get("scene")?.is_some() || self.root.get("scenes")?.is_some();
        let mut stack = Vec::new();
        if explicit {
            let scene = self.root.at("scenes", self.root.uint("scene", 0)?)?;
            for id in scene.list("nodes")?.iter().rev() {
                stack.push((id.index()?, Matrix::IDENTITY));
            }
        } else if nodes.is_empty() {
            // Mesh-only assets have no placement information.
            for i in 0..self.root.list("meshes")?.len() {
                self.mesh(i, Matrix::IDENTITY, None, &skins, &mut out)?;
            }
        } else {
            let mut is_root = vec![true; nodes.len()];
            for node in nodes {
                for child in node.list("children")? {
                    *is_root.get_mut(child.index()?).ok_or("invalid child node")? = false;
                }
            }
            for (i, root) in is_root.into_iter().enumerate().rev() {
                if root {
                    stack.push((i, Matrix::IDENTITY));
                }
            }
        }
        // Iterative preorder handles long node chains without recursive stack growth.
        let mut visited = vec![false; nodes.len()];
        while let Some((id, parent)) = stack.pop() {
            let node = nodes.get(id).ok_or_else(|| format!("nodes[{id}] out of range"))?;
            if visited[id] {
                return Err(format!("cycle or repeated node {id}"));
            }
            visited[id] = true;
            let world = parent.compose(Matrix::local(node)?)?;
            if let Some(mesh) = node.get("mesh")? {
                self.mesh(mesh.index()?, world, infos[id].skin, &skins, &mut out)
                    .map_err(|e| format!("nodes[{id}]: {e}"))?;
            }
            for child in node.list("children")?.iter().rev() {
                stack.push((child.index()?, world));
            }
        }
        if !explicit && visited.contains(&false) {
            return Err("node cycle without root".into());
        }
        Ok(SkinnedScene { items: out, skins, nodes: infos })
    }
}

#[cfg(test)]
mod tests;
