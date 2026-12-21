use crate::{Aabb, Capsule, Contact, Plane, Vec3, DT, EPS, GRAVITY};

/// Borrowed static collision geometry for one tick.
#[derive(Default)]
pub struct Scene<'a> {
    pub boxes: &'a [Aabb],
    pub planes: &'a [Plane],
}

impl Scene<'_> {
    fn contacts(&self, c: Capsule) -> impl Iterator<Item = Contact> + '_ {
        self.planes.iter().filter_map(move |&p| c.contact_plane(p))
            .chain(self.boxes.iter().filter_map(move |&b| c.contact_box(b)))
    }

    fn floor(&self, c: Capsule, flat_base: bool) -> Option<Vec3> {
        // Allow a flat foot disk at a ledge while walking. Otherwise a step
        // would immediately drop the rounded toe back below the tread.
        if flat_base && self.boxes.iter().any(|b| {
            let feet = c.feet();
            (feet.y - b.center.y - b.half.y).abs() <= EPS
                && (feet - b.closest(feet)).horizontal().length() < c.radius
        }) {
            return Some(Vec3::Y);
        }
        self.contacts(c).map(|hit| hit.normal)
            .filter(|n| n.y > EPS)
            .max_by(|a, b| a.y.total_cmp(&b.y))
    }

    fn step_up(&self, start: Capsule, delta: Vec3, max_step: f64) -> Option<Capsule> {
        let mut forward = start;
        forward.center += delta;
        let mut lift: f64 = 0.0;
        for &b in self.boxes {
            let Some(hit) = forward.contact_box(b) else { continue };
            if hit.depth <= EPS || delta.horizontal().dot(hit.normal) >= 0.0 {
                continue;
            }
            let rise = b.center.y + b.half.y - start.feet().y;
            // A 0.4 m tread decoded as f32 is slightly taller in f64.
            if rise > max_step + 1e-6 {
                return None;
            }
            lift = lift.max(rise);
        }
        if lift <= EPS {
            return None;
        }

        // Check headroom over the start AND clearance at the destination.
        let mut raised = start;
        raised.center.y += lift;
        forward.center.y = raised.center.y;
        if [raised, forward].iter().any(|&c| self.contacts(c).any(|h| h.depth > EPS)) {
            return None;
        }
        Some(forward)
    }
}

#[derive(Debug)]
pub struct Character {
    pub capsule: Capsule,
    pub velocity: Vec3,
    pub grounded: bool,
    pub max_step: f64,
    pub max_slope_deg: f64,
    pub jump_speed: f64,
    // Inertial velocity is independent of the requested walking velocity.
    fall: Vec3,
}

impl Character {
    pub fn new(feet: Vec3) -> Self {
        Self {
            capsule: Capsule::new(feet, 0.32, 1.8),
            velocity: Vec3::ZERO,
            grounded: false,
            max_step: 0.4,
            max_slope_deg: 45.0,
            jump_speed: 5.0,
            fall: Vec3::ZERO,
        }
    }

    /// Advance one DT. Pass world-space horizontal speed and a jump press.
    pub fn tick(&mut self, scene: &Scene<'_>, wish: Vec3, jump: bool) {
        let min_y = self.max_slope_deg.to_radians().cos();
        let floor = scene.floor(self.capsule, self.grounded);
        let walking = floor.is_some_and(|n| n.y + EPS >= min_y) && self.fall.y <= EPS;
        if walking {
            self.fall = Vec3::ZERO;
            if jump {
                self.fall.y = self.jump_speed;
            }
        }
        let mut drive = wish.horizontal();
        if walking && !jump {
            let n = floor.unwrap();
            drive.y = -drive.dot(n) / n.y;
        } else {
            self.fall.y -= GRAVITY * DT;
        }

        // Limit travel per collision pass to a quarter-radius.
        let count = ((drive.length() + self.fall.length()) * DT * 4.0 / self.capsule.radius)
            .ceil().max(1.0) as usize;
        let mut supported = walking && !jump;
        for _ in 0..count {
            if let Some(n) = scene.floor(self.capsule, supported) {
                if n.y + EPS < min_y {
                    drive = drive.horizontal().slide(n.horizontal().normalized());
                    self.fall = self.fall.slide(n);
                }
            }
            let delta = (drive + self.fall) * (DT / count as f64);
            let step = if supported && drive.horizontal() != Vec3::ZERO {
                scene.step_up(self.capsule, delta, self.max_step)
            } else {
                None
            };
            if let Some(raised) = step {
                self.capsule = raised;
            } else {
                self.capsule.center += delta;
            }

            // Re-query after each correction, including inside wall corners.
            for _ in 0..8 {
                let hit = scene.contacts(self.capsule)
                    .filter(|h| h.depth > EPS)
                    .max_by(|a, b| a.depth.total_cmp(&b.depth));
                let Some(hit) = hit else { break };
                let n = hit.normal;
                self.capsule.center += n * hit.depth;
                self.fall = self.fall.slide(n);
                drive = if n.y > EPS && n.y + EPS < min_y {
                    drive.horizontal().slide(n.horizontal().normalized())
                } else {
                    drive.slide(n)
                };
            }
            supported = self.fall.y <= EPS && scene.floor(self.capsule, supported)
                .is_some_and(|n| n.y + EPS >= min_y);
            if supported {
                self.fall = Vec3::ZERO;
            }
        }
        self.grounded = supported;
        self.velocity = drive + self.fall;
    }
}
