use crate::{cone, GpuCluster, Sphere};

pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn length(v: [f32; 3]) -> f32 {
    dot(v, v).sqrt()
}

/// Uniform data. Planes point inward, with unit normals. All-zero planes are inactive.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub camera: [f32; 3],
    pub threshold_px: f32,
    pub screen_height_px: f32,
    pub half_tan: f32,
    pub planes: [[f32; 4]; 6],
}

impl View {
    pub fn new(camera: [f32; 3], fov_y_radians: f32, screen_height_px: f32) -> Self {
        Self {
            camera,
            threshold_px: 1.0,
            screen_height_px,
            half_tan: (fov_y_radians * 0.5).tan().max(1e-6),
            planes: [[0.0; 4]; 6],
        }
    }

    pub fn to_le_bytes(&self) -> [u8; 128] {
        let [x, y, z] = self.camera;
        let mut data = [0.0f32; 32];
        data[..6].copy_from_slice(&[x, y, z, self.threshold_px, self.screen_height_px, self.half_tan]);
        data[8..].copy_from_slice(self.planes.as_flattened());
        data.map(f32::to_le_bytes).as_flattened().try_into().unwrap()
    }

    pub fn projected_error_px(&self, error: f32, [x, y, z, r]: Sphere) -> f32 {
        if error <= 0.0 {
            return 0.0;
        }
        if error == f32::INFINITY {
            return error;
        }
        let dist = (length(sub(self.camera, [x, y, z])) - r).max(1e-4);
        error * self.screen_height_px / (2.0 * dist * self.half_tan)
    }

    pub fn in_cut(&self, c: &GpuCluster) -> bool {
        self.projected_error_px(c.error, c.error_bounds) <= self.threshold_px
            && self.projected_error_px(c.parent_error, c.parent_error_bounds) > self.threshold_px
    }

    pub fn visible(&self, c: &GpuCluster) -> bool {
        if !self.in_cut(c) {
            return false;
        }
        let [x, y, z, r] = c.bounds;
        let center = [x, y, z];
        for [nx, ny, nz, d] in self.planes {
            if dot([nx, ny, nz], center) + d < -r {
                return false;
            }
        }
        if c.cone_axis != 0 {
            let v = sub(center, self.camera);
            // Add the sphere radius to cover all possible triangle positions.
            if dot(v, cone::decode(c.cone_axis)) > c.cone_cutoff * length(v) + r {
                return false;
            }
        }
        true
    }
}

/// Stable input order on CPU. Compare GPU output as a sorted list.
pub fn visible_indices(clusters: &[GpuCluster], view: &View) -> Vec<u32> {
    clusters
        .iter()
        .enumerate()
        .filter(|(_, c)| view.visible(c))
        .map(|(i, _)| i as u32)
        .collect()
}
