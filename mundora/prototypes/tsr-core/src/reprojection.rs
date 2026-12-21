/// Row-major storage, multiplied by a column vector.
pub type Mat4 = [[f32; 4]; 4];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reprojection {
    /// Position in the previous frame, top-left origin.
    pub uv: [f32; 2],
    /// Predicted device depth in the previous frame.
    pub depth: f32,
    /// Previous UV minus current UV, excluding projection jitter.
    pub motion_uv: [f32; 2],
}

impl Reprojection {
    /// Motion magnitude in output pixels per frame.
    pub fn motion_pixels(self, [width, height]: [u32; 2]) -> f32 {
        let [x, y] = self.motion_uv;
        (x * width as f32).hypot(y * height as f32)
    }
}

fn transform(matrix: &Mat4, [x, y, z, w]: [f32; 4]) -> [f32; 4] {
    matrix.map(|[a, b, c, d]| a * x + b * y + c * z + d * w)
}

pub(crate) fn visible([u, v]: [f32; 2], depth: f32) -> bool {
    [u, v, depth].into_iter().all(|x| (0.0..=1.0).contains(&x))
}

/// Reproject a stationary world point with unjittered matrices and [0, 1] NDC depth.
/// Returns None for invalid inputs, points at infinity or missing screen coverage.
pub fn reproject(
    uv: [f32; 2],
    depth: f32,
    prev_view_proj: &Mat4,
    inv_current_view_proj: &Mat4,
) -> Option<Reprojection> {
    if !visible(uv, depth) {
        return None;
    }
    let [u, v] = uv;
    let ndc = [2.0 * u - 1.0, 1.0 - 2.0 * v, depth, 1.0];
    let world = transform(inv_current_view_proj, ndc);
    // Keep the homogeneous scale through both transforms. For a visible
    // point it is positive, so the previous clip W retains its sign.
    if !world[3].is_finite() || world[3] <= 0.0 {
        return None;
    }
    let [x, y, z, w] = transform(prev_view_proj, world);
    if !w.is_finite() || w <= 0.0 {
        return None;
    }
    let prev_uv = [0.5 * (x / w + 1.0), 0.5 * (1.0 - y / w)];
    let prev_depth = z / w;
    visible(prev_uv, prev_depth).then_some(Reprojection {
        uv: prev_uv,
        depth: prev_depth,
        motion_uv: [prev_uv[0] - u, prev_uv[1] - v],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Mat4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    #[test]
    fn identity_preserves_uv_and_device_depth() {
        for depth in [0.0, 0.25, 1.0] {
            let hit = reproject([0.25, 0.75], depth, &ID, &ID).unwrap();
            assert_eq!(hit.uv, [0.25, 0.75]);
            assert_eq!(hit.depth, depth);
            assert_eq!(hit.motion_uv, [0.0; 2]);
        }
    }

    #[test]
    fn translation_flips_y_and_measures_output_pixels() {
        let mut prev = ID;
        prev[0][3] = 0.5;
        prev[1][3] = 0.25;
        let hit = reproject([0.5; 2], 0.25, &prev, &ID).unwrap();
        assert_eq!(hit.uv, [0.75, 0.375]);
        assert_eq!(hit.motion_uv, [0.25, -0.125]);
        assert_eq!(hit.motion_pixels([16, 24]), 5.0);
    }

    #[test]
    fn inverse_precedes_projection_and_perspective_divide() {
        let mut inv = ID;
        inv[0][3] = 0.5;
        inv[3][2] = 2.0;
        let mut prev = ID;
        prev[0][0] = 2.0;
        prev[3][2] = 4.0;
        // Current center -> world (0.5, 0, 0.5, 2) -> clip (1, 0, 0.5, 4).
        let hit = reproject([0.5; 2], 0.5, &prev, &inv).unwrap();
        assert_eq!(hit.uv, [0.625, 0.5]);
        assert_eq!(hit.depth, 0.125);
    }

    #[test]
    fn rejects_invalid_depth_offscreen_and_behind_camera() {
        let uv = [0.5; 2];
        assert!(reproject(uv, f32::NAN, &ID, &ID).is_none());
        assert!(reproject([-0.1, 0.5], 0.5, &ID, &ID).is_none());
        for axis in 0..3 {
            let mut prev = ID;
            prev[axis][3] = 2.0;
            assert!(reproject(uv, 0.5, &prev, &ID).is_none());
        }
        for w in [0.0, -1.0, f32::INFINITY] {
            let mut bad = ID;
            bad[3][3] = w;
            assert!(reproject(uv, 0.0, &bad, &ID).is_none());
            assert!(reproject(uv, 0.0, &ID, &bad).is_none());
        }
    }
}
