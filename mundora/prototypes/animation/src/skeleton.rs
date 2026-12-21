use crate::{Mat4, Pose, Result, Trs, Vec3};

#[derive(Debug, Clone)]
pub struct Skeleton {
    parents: Vec<Option<usize>>,
    rest: Pose,
    inverse_bind: Vec<Mat4>,
}

impl Skeleton {
    /// Derive inverse bind matrices from the local rest pose.
    pub fn new(parents: Vec<Option<usize>>, rest: Pose) -> Result<Self> {
        Self::build(parents, rest, None)
    }

    /// Imported inverse binds need not correspond to the default node transforms.
    pub fn with_inverse_bind(
        parents: Vec<Option<usize>>,
        rest: Pose,
        inverse_bind: Vec<Mat4>,
    ) -> Result<Self> {
        Self::build(parents, rest, Some(inverse_bind))
    }

    fn build(
        parents: Vec<Option<usize>>,
        rest: Pose,
        imported: Option<Vec<Mat4>>,
    ) -> Result<Self> {
        if rest.is_empty() || parents.len() != rest.len() || rest.iter().any(|t| !t.valid()) {
            return Err("invalid rest pose");
        }
        for (i, parent) in parents.iter().enumerate() {
            if parent.is_some_and(|p| p >= i) {
                return Err("each parent must precede its children");
            }
        }
        let inverse_bind = if let Some(matrices) = imported {
            matrices
        } else {
            let mut matrices = Vec::with_capacity(rest.len());
            for (joint, &parent) in rest.iter().zip(&parents) {
                // world = local * parent, inverse = parent^-1 * local^-1
                let local_inverse = joint.inverse_matrix()?;
                matrices.push(parent.map_or(local_inverse, |p| matrices[p] * local_inverse));
            }
            matrices
        };
        if inverse_bind.len() != rest.len() || inverse_bind.iter().any(|m| !m.valid()) {
            return Err("invalid inverse bind matrices");
        }
        Ok(Self { parents, rest, inverse_bind })
    }

    pub fn rest(&self) -> &[Trs] {
        &self.rest
    }

    pub fn parents(&self) -> &[Option<usize>] {
        &self.parents
    }

    pub fn inverse_bind(&self) -> &[Mat4] {
        &self.inverse_bind
    }

    pub fn world_matrices(&self, pose: &[Trs]) -> Result<Vec<Mat4>> {
        if pose.len() != self.rest.len() || pose.iter().any(|t| !t.valid()) {
            return Err("invalid local pose");
        }
        let mut world = Vec::with_capacity(pose.len());
        for (joint, &parent) in pose.iter().zip(&self.parents) {
            let local = joint.matrix();
            world.push(parent.map_or(local, |p| local * world[p]));
        }
        Ok(world)
    }

    pub fn skin_matrices(&self, pose: &[Trs]) -> Result<Vec<Mat4>> {
        let mut palette = self.world_matrices(pose)?;
        for (matrix, &inverse) in palette.iter_mut().zip(&self.inverse_bind) {
            *matrix = inverse * *matrix;
        }
        Ok(palette)
    }
}

/// Linear blend skinning for positions. Weights are normalized per vertex.
pub fn skin_vertex(position: Vec3, influences: &[(usize, f32)], palette: &[Mat4]) -> Result<Vec3> {
    let mut sum = [0.0; 3];
    let mut total = 0.0;
    for &(joint, weight) in influences {
        if !weight.is_finite() || weight < 0.0 {
            return Err("invalid skin weight");
        }
        if weight == 0.0 {
            continue;
        }
        let matrix = palette.get(joint).ok_or("invalid joint index")?;
        let point = matrix.transform_point(position);
        for i in 0..3 {
            sum[i] += point[i] * weight;
        }
        total += weight;
    }
    if total == 0.0 || !total.is_finite() {
        return Err("invalid total skin weight");
    }
    Ok(sum.map(|x| x / total))
}
