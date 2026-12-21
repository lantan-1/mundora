use crate::{Result, json::Json};

// glTF stores columns consecutively. Use f64 for products along deep hierarchies.
#[derive(Clone, Copy)]
pub struct Matrix([[f64; 4]; 4]);

impl Matrix {
    pub const IDENTITY: Self = Self([
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ]);

    pub fn local(node: &Json) -> Result<Self> {
        let translation = node.get("translation")?;
        let rotation = node.get("rotation")?;
        let scale = node.get("scale")?;
        if let Some(matrix) = node.get("matrix")? {
            if translation.or(rotation).or(scale).is_some() {
                return Err("matrix and TRS are mutually exclusive".into());
            }
            let m = matrix.vector::<16>()?.map(f64::from);
            if [m[3], m[7], m[11], m[15]] != [0., 0., 0., 1.] {
                return Err("expected affine node matrix".into());
            }
            return Ok(Self(std::array::from_fn(|i| std::array::from_fn(|j| m[i * 4 + j]))));
        }

        let [tx, ty, tz] = translation.map(Json::vector).transpose()?.unwrap_or([0.; 3]).map(f64::from);
        let s = scale.map(Json::vector).transpose()?.unwrap_or([1.; 3]).map(f64::from);
        let q = rotation.map(Json::vector).transpose()?.unwrap_or([0., 0., 0., 1.]).map(f64::from);
        let length = q.iter().map(|v| v * v).sum::<f64>().sqrt();
        if length == 0. {
            return Err("zero quaternion".into());
        }
        let [x, y, z, w] = q.map(|v| v / length);
        let mut m = [
            [1. - 2. * (y * y + z * z), 2. * (x * y + w * z), 2. * (x * z - w * y), 0.],
            [2. * (x * y - w * z), 1. - 2. * (x * x + z * z), 2. * (y * z + w * x), 0.],
            [2. * (x * z + w * y), 2. * (y * z - w * x), 1. - 2. * (x * x + y * y), 0.],
            [tx, ty, tz, 1.],
        ];
        // T * R * S scales the basis columns, leaving translation unchanged.
        for (column, scale) in m.iter_mut().zip(s) {
            for v in column {
                *v *= scale;
            }
        }
        Ok(Self(m))
    }

    fn apply(&self, v: [f64; 4]) -> [f64; 4] {
        std::array::from_fn(|i| (0..4).map(|j| self.0[j][i] * v[j]).sum())
    }

    pub fn compose(&self, local: Self) -> Result<Self> {
        let m = local.0.map(|col| self.apply(col));
        if !m.iter().flatten().all(|x| x.is_finite()) {
            return Err("matrix overflow".into());
        }
        Ok(Self(m))
    }

    pub fn point(&self, p: [f32; 3]) -> Result<[f32; 3]> {
        let [x, y, z] = p.map(f64::from);
        let [x, y, z, _] = self.apply([x, y, z, 1.]);
        let point = [x, y, z].map(|v| v as f32);
        if !point.iter().all(|v| v.is_finite()) {
            return Err("world position overflow".into());
        }
        Ok(point)
    }

    pub fn normals(&self) -> NormalMatrix {
        let [a, b, c, _] = self.0;
        let columns = [cross(b, c), cross(c, a), cross(a, b)];
        let det = (0..3).map(|i| a[i] * columns[0][i]).sum();
        NormalMatrix { columns, det }
    }
}

fn cross([a, b, c, _]: [f64; 4], [x, y, z, _]: [f64; 4]) -> [f64; 3] {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}

pub struct NormalMatrix {
    columns: [[f64; 3]; 3],
    pub det: f64,
}

impl NormalMatrix {
    pub fn apply(&self, n: [f32; 3]) -> Result<[f32; 3]> {
        if self.det == 0. || !self.det.is_finite() {
            return Err("non-invertible normal transform".into());
        }
        // Cofactor = det(M) * inverse-transpose(M). Normalization removes |det|.
        let v: [f64; 3] = std::array::from_fn(|i| {
            (0..3).map(|j| self.columns[j][i] * n[j] as f64).sum()
        });
        let length = v[0].hypot(v[1]).hypot(v[2]);
        if length == 0. || !length.is_finite() {
            return Err("invalid normal".into());
        }
        Ok(v.map(|x| (x / length * self.det.signum()) as f32))
    }
}
