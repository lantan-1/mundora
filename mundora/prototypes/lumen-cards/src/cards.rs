use crate::{Aabb, CaptureError, Rect, Shelf, Vec3};

/// Origin at face center, right-handed orthonormal frame. Resolution is
/// (rect.width, rect.height), with no padding inside the rectangle.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub origin: Vec3,
    pub normal: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub half_extent: [f32; 2],
    pub rect: Rect,
}

impl Card {
    pub fn texel_center(&self, x: usize, y: usize) -> Vec3 {
        let u = (x as f32 + 0.5) / self.rect.width as f32;
        let v = (y as f32 + 0.5) / self.rect.height as f32;
        self.origin
            + self.u * ((2.0 * u - 1.0) * self.half_extent[0])
            + self.v * ((2.0 * v - 1.0) * self.half_extent[1])
    }

    /// Unclamped normalized coordinates and signed plane distance in metres.
    pub fn project(&self, p: Vec3) -> ([f32; 2], f32) {
        let d = p - self.origin;
        let u = 0.5 + 0.5 * d.dot(self.u) / self.half_extent[0];
        let v = 0.5 + 0.5 * d.dot(self.v) / self.half_extent[1];
        ([u, v], d.dot(self.normal))
    }

    pub(crate) fn ray_origins(&self) -> impl Iterator<Item = (usize, usize, Vec3)> + '_ {
        let bias = self.normal * (4.0 * crate::scene::EPSILON);
        (0..self.rect.height).flat_map(move |y| {
            (0..self.rect.width).map(move |x| (x, y, self.texel_center(x, y) + bias))
        })
    }
}

#[derive(Debug)]
pub struct MeshCards {
    /// +X, -X, +Y, -Y, +Z, -Z.
    pub faces: [Card; 6],
}

impl MeshCards {
    pub(crate) fn build(b: &Aabb, density: f32, shelf: &mut Shelf) -> Result<Self, CaptureError> {
        let mut face = |normal: Vec3, u: Vec3| {
            let v = normal.cross(u);
            let extent = |axis: Vec3| b.half.dot(axis.abs());
            let pixels = |h: f32| (2.0 * h * density).ceil().max(1.0) as usize;
            let (hu, hv) = (extent(u), extent(v));
            Ok(Card {
                origin: b.center + normal * extent(normal),
                normal,
                u,
                v,
                half_extent: [hu, hv],
                rect: shelf.allocate(pixels(hu), pixels(hv))?,
            })
        };
        use Vec3 as V;
        Ok(Self {
            faces: [
                face(V::X, V::Y)?,
                face(-V::X, V::Y)?,
                face(V::Y, V::Z)?,
                face(-V::Y, V::Z)?,
                face(V::Z, V::X)?,
                face(-V::Z, V::X)?,
            ],
        })
    }

    // For an AABB the dominant signed plane distance identifies the hit
    // face even when sphere tracing stops slightly outside the surface.
    pub(crate) fn hit_face(&self, p: Vec3) -> &Card {
        let distance = |c: &Card| (p - c.origin).dot(c.normal);
        self.faces
            .iter()
            .max_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap()
    }
}
