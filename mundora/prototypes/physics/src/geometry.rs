use crate::{Vec3, EPS};

/// Move the queried shape by normal * depth to separate the pair.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub normal: Vec3,
    pub depth: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub center: Vec3,
    pub half: Vec3,
}

impl Aabb {
    pub fn new(center: Vec3, half: Vec3) -> Self {
        assert!(half.x >= 0.0 && half.y >= 0.0 && half.z >= 0.0);
        Self { center, half }
    }

    pub fn closest(self, p: Vec3) -> Vec3 {
        let lo = self.center - self.half;
        let hi = self.center + self.half;
        Vec3::new(p.x.clamp(lo.x, hi.x), p.y.clamp(lo.y, hi.y), p.z.clamp(lo.z, hi.z))
    }

    pub fn contact(self, other: Self) -> Option<Contact> {
        let delta = self.center - other.center;
        let overlap = self.half + other.half - delta.abs();
        let mut depth = f64::INFINITY;
        let mut normal = Vec3::ZERO;
        for axis in Vec3::AXES {
            let d = overlap.dot(axis);
            if d < -EPS {
                return None;
            }
            if d < depth {
                depth = d;
                normal = if delta.dot(axis) < 0.0 { -axis } else { axis };
            }
        }
        Some(Contact { normal, depth: depth.max(0.0) })
    }
}

/// Solid half-space below the plane, with outward normal.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub(crate) normal: Vec3,
    offset: f64,
}

impl Plane {
    pub fn new(point: Vec3, normal: Vec3) -> Self {
        let normal = normal.normalized();
        Self { normal, offset: point.dot(normal) }
    }

    pub fn ground(height: f64) -> Self {
        Self::new(Vec3::Y * height, Vec3::Y)
    }
}

/// Upright capsule. Height includes both hemispheres.
#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    pub center: Vec3,
    pub(crate) radius: f64,
    pub(crate) segment_half: f64,
}

impl Capsule {
    pub fn new(feet: Vec3, radius: f64, height: f64) -> Self {
        assert!(radius > 0.0 && height >= 2.0 * radius);
        Self {
            center: feet + Vec3::Y * (height * 0.5),
            radius,
            segment_half: height * 0.5 - radius,
        }
    }

    pub fn feet(self) -> Vec3 {
        self.center - Vec3::Y * (self.segment_half + self.radius)
    }

    pub fn contact_plane(self, plane: Plane) -> Option<Contact> {
        let normal = plane.normal;
        let reach = self.radius + self.segment_half * normal.y.abs();
        let depth = reach + plane.offset - self.center.dot(normal);
        (depth >= -EPS).then_some(Contact { normal, depth: depth.max(0.0) })
    }

    pub fn contact_box(self, mut b: Aabb) -> Option<Contact> {
        // Minkowski sum with the axial segment leaves a sphere vs box query.
        b.half.y += self.segment_half;
        let delta = self.center - b.closest(self.center);
        let distance = delta.length();
        if distance > self.radius + EPS {
            return None;
        }
        if distance <= EPS {
            // Embedded axis: choose the shortest exit even for deep overlap.
            let mut c = Aabb::new(self.center, Vec3::ZERO).contact(b)?;
            c.depth += self.radius;
            return Some(c);
        }
        Some(Contact {
            normal: delta * distance.recip(),
            depth: (self.radius - distance).max(0.0),
        })
    }
}
