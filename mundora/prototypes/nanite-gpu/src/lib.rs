//! Flat cluster buffers and a CPU reference for the bundled compute shader.
#![forbid(unsafe_code)]

mod cone;

/// 法线锥构建（单面口径）：轴打包 snorm8x4 + cutoff=sin(最大偏角)；
/// 法线发散/退化时 axis=0 禁用。双面簇调用方须禁用（axis 置 0）。
pub fn build_cone(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> (u32, f32) {
    cone::build(vertices, triangles)
}
mod cull;

pub use cull::{visible_indices, View};

pub const CULL_WGSL: &str = include_str!("cull.wgsl");
pub const WORKGROUP_SIZE: u32 = 64;

/// xyz = center, w = radius. All geometry and view data share one space.
pub type Sphere = [f32; 4];

/// Borrowed subset of nanite_clusters::Cluster, in hierarchy.clusters order.
#[derive(Clone, Copy, Debug)]
pub struct ClusterInput<'a> {
    pub vertices: &'a [[f32; 3]],
    pub triangles: &'a [[u32; 3]],
    pub bounds: Sphere,
    pub error_bounds: Sphere,
    pub parent_error_bounds: Sphere,
    pub error: f32,
    pub parent_error: f32,
}

/// Storage array element. Offsets and counts are in elements, not bytes.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuCluster {
    pub bounds: Sphere,
    pub error_bounds: Sphere,
    pub parent_error_bounds: Sphere,
    pub error: f32,
    pub parent_error: f32,
    pub vertex_offset: u32,
    pub vertex_count: u32,
    pub index_offset: u32,
    pub index_count: u32,
    /// Packed snorm8x4 axis (xyz, unused). Zero disables backface culling.
    pub cone_axis: u32,
    /// Sine of the maximum deviation from the decoded axis, rounded outward.
    pub cone_cutoff: f32,
}

pub const CLUSTER_STRIDE: usize = 80;
const _: () = assert!(size_of::<GpuCluster>() == CLUSTER_STRIDE);

impl GpuCluster {
    /// Preserve exact float bits, including the root's +infinity sentinel.
    pub fn to_le_bytes(self) -> [u8; CLUSTER_STRIDE] {
        let mut words = [0u32; 20];
        words[0..4].copy_from_slice(&self.bounds.map(f32::to_bits));
        words[4..8].copy_from_slice(&self.error_bounds.map(f32::to_bits));
        words[8..12].copy_from_slice(&self.parent_error_bounds.map(f32::to_bits));
        words[12..].copy_from_slice(&[
            self.error.to_bits(),
            self.parent_error.to_bits(),
            self.vertex_offset,
            self.vertex_count,
            self.index_offset,
            self.index_count,
            self.cone_axis,
            self.cone_cutoff.to_bits(),
        ]);
        words.map(u32::to_le_bytes).as_flattened().try_into().unwrap()
    }

    pub fn from_le_bytes(bytes: [u8; CLUSTER_STRIDE]) -> Self {
        let words: [u32; 20] = std::array::from_fn(|i| {
            u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
        });
        let sphere = |start: usize| std::array::from_fn(|i| f32::from_bits(words[start + i]));
        Self {
            bounds: sphere(0),
            error_bounds: sphere(4),
            parent_error_bounds: sphere(8),
            error: f32::from_bits(words[12]),
            parent_error: f32::from_bits(words[13]),
            vertex_offset: words[14],
            vertex_count: words[15],
            index_offset: words[16],
            index_count: words[17],
            cone_axis: words[18],
            cone_cutoff: f32::from_bits(words[19]),
        }
    }
}

#[derive(Debug, Default)]
pub struct GpuBuffers {
    pub clusters: Vec<GpuCluster>,
    pub vertices: Vec<[f32; 4]>,
    /// Local indices. Draw with base_vertex = vertex_offset.
    pub indices: Vec<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PackError {
    TooLarge,
    InvalidIndex { cluster: u32, index: u32 },
}

impl GpuBuffers {
    pub fn flatten<'a>(
        inputs: impl IntoIterator<Item = ClusterInput<'a>>,
    ) -> Result<Self, PackError> {
        let mut out = Self::default();
        let count = |n: usize| u32::try_from(n).map_err(|_| PackError::TooLarge);
        for c in inputs {
            let cluster = count(out.clusters.len())?;
            let vertex_offset = count(out.vertices.len())?;
            let vertex_count = count(c.vertices.len())?;
            let index_offset = count(out.indices.len())?;
            let index_count = count(c.triangles.len())?.checked_mul(3).ok_or(PackError::TooLarge)?;
            if cluster == u32::MAX
                || vertex_offset.checked_add(vertex_count).is_none()
                || index_offset.checked_add(index_count).is_none()
            {
                return Err(PackError::TooLarge);
            }
            for &index in c.triangles.as_flattened() {
                if index >= vertex_count {
                    return Err(PackError::InvalidIndex { cluster, index });
                }
                out.indices.push(index);
            }
            out.vertices.extend(c.vertices.iter().map(|&[x, y, z]| [x, y, z, 1.0]));
            let (cone_axis, cone_cutoff) = cone::build(c.vertices, c.triangles);
            out.clusters.push(GpuCluster {
                bounds: c.bounds,
                error_bounds: c.error_bounds,
                parent_error_bounds: c.parent_error_bounds,
                error: c.error,
                parent_error: c.parent_error,
                vertex_offset,
                vertex_count,
                index_offset,
                index_count,
                cone_axis,
                cone_cutoff,
            });
        }
        Ok(out)
    }

    pub fn cluster_bytes(&self) -> Vec<u8> {
        self.clusters.iter().flat_map(|c| c.to_le_bytes()).collect()
    }

    pub fn vertex_bytes(&self) -> Vec<u8> {
        self.vertices
            .as_flattened()
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    pub fn index_bytes(&self) -> Vec<u8> {
        self.indices.iter().flat_map(|i| i.to_le_bytes()).collect()
    }
}

#[cfg(test)]
mod tests;
