use crate::Result;
use std::array::from_fn;
use std::ops::Mul;

pub type Vec3 = [f32; 3];

pub(crate) fn lerp(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    from_fn(|i| a[i] * (1.0 - t) + b[i] * t)
}

/// Unit quaternion, Hamilton product, xyzw storage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quat([f32; 4]);

impl Quat {
    pub const IDENTITY: Self = Self([0.0, 0.0, 0.0, 1.0]);

    pub fn from_xyzw(v: [f32; 4]) -> Result<Self> {
        // Accumulate in f64 so finite f32 components can be squared even at the extremes.
        let length = v.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>().sqrt();
        if !length.is_finite() || length == 0.0 {
            return Err("invalid quaternion length");
        }
        Ok(Self(v.map(|x| (f64::from(x) / length) as f32)))
    }

    pub fn xyzw(self) -> [f32; 4] {
        self.0
    }

    pub fn inverse(self) -> Self {
        let [x, y, z, w] = self.0;
        Self([-x, -y, -z, w])
    }

    /// Shortest arc. Near coincident endpoints use normalized lerp.
    pub fn slerp(self, other: Self, t: f32) -> Self {
        if t == 0.0 {
            return self;
        }
        if t == 1.0 {
            return other;
        }
        let a = self.0;
        let mut b = other.0;
        let mut dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        if dot < 0.0 {
            b = b.map(|v| -v);
            dot = -dot;
        }
        let (left, right) = if dot > 0.9995 {
            (1.0 - t, t)
        } else {
            let theta = dot.acos();
            let denom = theta.sin();
            (((1.0 - t) * theta).sin() / denom, (t * theta).sin() / denom)
        };
        Self::from_xyzw(from_fn(|i| a[i] * left + b[i] * right))
            .expect("slerp requires a finite interpolation factor in [0, 1]")
    }
}

impl Mul for Quat {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        let [x, y, z, w] = self.0;
        let [a, b, c, d] = rhs.0;
        Self::from_xyzw([
            w * a + x * d + y * c - z * b,
            w * b - x * c + y * d + z * a,
            w * c + x * b - y * a + z * d,
            w * d - x * a - y * b - z * c,
        ])
        .expect("product of unit quaternions")
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trs {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Trs {
    fn default() -> Self {
        Self {
            translation: [0.0; 3],
            rotation: Quat::IDENTITY,
            scale: [1.0; 3],
        }
    }
}

impl Trs {
    pub(crate) fn valid(&self) -> bool {
        self.translation.iter().chain(&self.scale).all(|v| v.is_finite())
    }

    /// Row vectors: scale, then rotate, then translate.
    pub fn matrix(self) -> Mat4 {
        let [x, y, z, w] = self.rotation.0;
        let [sx, sy, sz] = self.scale;
        let [tx, ty, tz] = self.translation;
        let x_axis = [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y), 0.0];
        let y_axis = [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x), 0.0];
        let z_axis = [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y), 0.0];
        Mat4([
            x_axis.map(|v| v * sx),
            y_axis.map(|v| v * sy),
            z_axis.map(|v| v * sz),
            [tx, ty, tz, 1.0],
        ])
    }

    // Invert each local transform before composing, preserving shear in the chain.
    pub(crate) fn inverse_matrix(self) -> Result<Mat4> {
        let reciprocal = self.scale.map(f32::recip);
        if !reciprocal.iter().all(|v| v.is_finite()) {
            return Err("singular bind scale");
        }
        let mut inverse = Trs {
            rotation: self.rotation.inverse(),
            ..Trs::default()
        }.matrix();
        for row in &mut inverse.0[..3] {
            for i in 0..3 {
                row[i] *= reciprocal[i];
            }
        }
        let offset = inverse.transform_point(self.translation.map(|x| -x));
        inverse.0[3][..3].copy_from_slice(&offset);
        Ok(inverse)
    }
}

/// Affine matrix stored by rows. Translation lives in the last row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4(pub [[f32; 4]; 4]);

impl Mat4 {
    pub const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    pub fn transform_point(self, point: Vec3) -> Vec3 {
        from_fn(|j| {
            self.0[3][j] + (0..3).map(|i| point[i] * self.0[i][j]).sum::<f32>()
        })
    }

    pub(crate) fn valid(&self) -> bool {
        self.0.iter().flatten().all(|v| v.is_finite())
            && self.0.map(|row| row[3]) == [0.0, 0.0, 0.0, 1.0]
    }
}

impl Mul for Mat4 {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        Self(from_fn(|i| {
            from_fn(|j| (0..4).map(|k| self.0[i][k] * rhs.0[k][j]).sum())
        }))
    }
}
