use crate::{Aabb, Capsule, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f64,
    pub point: Vec3,
    pub normal: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    origin: Vec3,
    dir: Vec3,
    limit: f64,
}

impl Ray {
    pub fn new(origin: Vec3, direction: Vec3, max_distance: f64) -> Self {
        assert!(max_distance >= 0.0);
        Self { origin, dir: direction.normalized(), limit: max_distance }
    }

    fn hit(self, distance: f64, normal: Vec3) -> Hit {
        Hit { distance, point: self.origin + self.dir * distance, normal }
    }

    pub fn cast_box(self, b: Aabb) -> Option<Hit> {
        let (mut enter, mut exit) = (0.0, self.limit);
        let mut normal = -self.dir;
        for axis in Vec3::AXES {
            let p = (self.origin - b.center).dot(axis);
            let d = self.dir.dot(axis);
            let h = b.half.dot(axis);
            if d == 0.0 {
                if p.abs() > h {
                    return None;
                }
                continue;
            }
            let near = (-d.signum() * h - p) / d;
            let far = (d.signum() * h - p) / d;
            if near > enter {
                enter = near;
                normal = axis * -d.signum();
            }
            exit = exit.min(far);
            if enter > exit {
                return None;
            }
        }
        Some(self.hit(enter, normal))
    }

    pub fn cast_capsule(self, c: Capsule) -> Option<Hit> {
        let p = self.origin - c.center;
        let h = c.segment_half;
        let to_axis = |v: Vec3| v - Vec3::Y * v.y.clamp(-h, h);
        if to_axis(p).length() <= c.radius {
            return Some(self.hit(0.0, -self.dir));
        }

        // First intersection with the union of a finite cylinder and two balls.
        let entry = |offset: Vec3, direction: Vec3| {
            let a = direction.dot(direction);
            let b = offset.dot(direction);
            let k = offset.dot(offset) - c.radius * c.radius;
            let disc = b * b - a * k;
            if a == 0.0 || disc < 0.0 {
                return None;
            }
            let t = (-b - disc.sqrt()) / a;
            (t >= 0.0 && t <= self.limit).then_some(t)
        };
        let mut best = entry(p.horizontal(), self.dir.horizontal())
            .filter(|t| (p.y + self.dir.y * t).abs() <= h);
        for y in [-h, h] {
            if let Some(t) = entry(p - Vec3::Y * y, self.dir) {
                best = Some(best.map_or(t, |prev| prev.min(t)));
            }
        }
        best.map(|t| self.hit(t, to_axis(p + self.dir * t).normalized()))
    }
}
