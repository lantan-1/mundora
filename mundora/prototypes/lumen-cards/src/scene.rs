use crate::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub center: Vec3,
    pub half: Vec3,
    pub albedo: Vec3,
}

impl Aabb {
    pub fn sdf(&self, p: Vec3) -> f32 {
        let q = (p - self.center).abs() - self.half;
        let outside = Vec3::new(q.x.max(0.0), q.y.max(0.0), q.z.max(0.0));
        outside.length() + q.x.max(q.y).max(q.z).min(0.0)
    }

    pub(crate) fn valid(&self) -> bool {
        self.center.finite()
            && self.half.finite()
            && self.half.x.min(self.half.y).min(self.half.z) > 0.0
            && self.albedo.nonnegative()
            && (Vec3::ONE - self.albedo).nonnegative()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DirectionalLight {
    pub to_light: Vec3,
    /// Incident irradiance on a surface facing the light, in linear RGB.
    pub irradiance: Vec3,
}

#[derive(Default, Debug)]
pub struct Scene {
    pub objects: Vec<Aabb>,
    pub lights: Vec<DirectionalLight>,
}

pub(crate) const EPSILON: f32 = 0.0001;

impl Scene {
    /// Minimum box distance, or infinity in an empty scene.
    pub fn sdf(&self, p: Vec3) -> f32 {
        self.nearest(p, None).0
    }

    fn nearest(&self, p: Vec3, skip: Option<usize>) -> (f32, usize) {
        let mut best = (f32::INFINITY, 0);
        for (index, object) in self.objects.iter().enumerate() {
            if Some(index) != skip {
                let distance = object.sdf(p);
                if distance < best.0 {
                    best = (distance, index);
                }
            }
        }
        best
    }

    // All capture rays leave a convex face into its outer hemisphere.
    // Excluding the owner also avoids tiny steps along its tangent plane.
    pub(crate) fn trace(
        &self,
        owner: usize,
        origin: Vec3,
        dir: Vec3,
        limit: f32,
    ) -> Option<(usize, Vec3)> {
        let mut t = 0.0;
        for _ in 0..128 {
            let p = origin + dir * t;
            let (step, index) = self.nearest(p, Some(owner));
            if step <= EPSILON {
                return Some((index, p));
            }
            t += step;
            if t > limit {
                break;
            }
        }
        None
    }
}
