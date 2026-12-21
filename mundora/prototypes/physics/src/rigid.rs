use crate::{Aabb, Vec3, DT, GRAVITY};

const REST_TICKS: u32 = 60;
const REST_SPEED: f64 = 0.015;

#[derive(Clone, Debug)]
pub struct Body {
    pub bounds: Aabb,
    pub friction: f64,
    pub restitution: f64,
    velocity: Vec3,
    inv_mass: f64,
    quiet: u32,
}

impl Body {
    pub fn fixed(bounds: Aabb) -> Self {
        Self {
            bounds,
            friction: 0.6,
            restitution: 0.0,
            velocity: Vec3::ZERO,
            inv_mass: 0.0,
            quiet: 0,
        }
    }

    pub fn dynamic(bounds: Aabb, mass: f64) -> Self {
        assert!(mass > 0.0 && mass.is_finite());
        Self { inv_mass: mass.recip(), ..Self::fixed(bounds) }
    }

    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }

    pub fn sleeping(&self) -> bool {
        self.quiet >= REST_TICKS
    }

    pub fn apply_impulse(&mut self, impulse: Vec3) {
        self.quiet = 0;
        self.velocity += impulse * self.inv_mass;
    }

    fn weight(&self) -> f64 {
        if self.sleeping() { 0.0 } else { self.inv_mass }
    }
}

struct Pair {
    i: usize,
    j: usize,
    normal: Vec3,
    bounce: f64,
    normal_impulse: f64,
    friction_impulse: Vec3,
}

impl Pair {
    fn solve(&mut self, bodies: &mut [Body]) {
        let (left, right) = bodies.split_at_mut(self.j);
        let (a, b) = (&mut left[self.i], &mut right[0]);
        let (wa, wb) = (a.weight(), b.weight());
        let mass = (wa + wb).recip();
        let n = self.normal;

        // Position correction is separate from velocity to avoid adding energy.
        let depth = (a.bounds.half + b.bounds.half).dot(n.abs())
            - (a.bounds.center - b.bounds.center).dot(n);
        let push = n * (depth.max(0.0) * mass);
        a.bounds.center += push * wa;
        b.bounds.center -= push * wb;

        let relative = a.velocity - b.velocity;
        let vn = relative.dot(n);
        let normal = (self.normal_impulse + (self.bounce - vn) * mass).max(0.0);
        let mut tangent = self.friction_impulse - (relative - n * vn) * mass;
        let limit = (a.friction * b.friction).sqrt() * normal;
        let length = tangent.length();
        if length > limit {
            tangent = tangent * (limit / length);
        }
        let impulse = n * (normal - self.normal_impulse) + (tangent - self.friction_impulse);
        self.normal_impulse = normal;
        self.friction_impulse = tangent;
        a.velocity += impulse * wa;
        b.velocity -= impulse * wb;
    }
}

fn supported(bodies: &[Body], i: usize) -> bool {
    bodies.iter().enumerate().any(|(j, other)| {
        i != j && bodies[i].bounds.contact(other.bounds).is_some_and(|c| c.normal.y > 0.0)
    })
}

/// One fixed tick. Include floor and wall boxes as fixed bodies.
pub fn step_boxes(bodies: &mut [Body]) {
    for i in 0..bodies.len() {
        if bodies[i].sleeping() && !supported(bodies, i) {
            bodies[i].quiet = 0;
        }
        let b = &mut bodies[i];
        if b.weight() > 0.0 {
            b.velocity.y -= GRAVITY * DT;
            b.bounds.center += b.velocity * DT;
        }
    }

    let mut pairs = Vec::new();
    for j in 1..bodies.len() {
        let (left, right) = bodies.split_at_mut(j);
        let b = &mut right[0];
        for (i, a) in left.iter_mut().enumerate() {
            let Some(c) = a.bounds.contact(b.bounds) else { continue };
            let closing = (b.velocity - a.velocity).dot(c.normal);
            // Ignore small resting loads on sleeping bodies.
            if closing > 0.2 || c.depth > 0.005 {
                if a.sleeping() {
                    a.quiet = 0;
                }
                if b.sleeping() {
                    b.quiet = 0;
                }
            }
            if a.weight() + b.weight() == 0.0 {
                continue;
            }
            let bounce = if closing > 0.5 {
                closing * a.restitution.max(b.restitution)
            } else {
                0.0
            };
            pairs.push(Pair {
                i, j, normal: c.normal, bounce,
                normal_impulse: 0.0, friction_impulse: Vec3::ZERO,
            });
        }
    }
    for _ in 0..32 {
        for pair in &mut pairs {
            pair.solve(bodies);
        }
    }

    for i in 0..bodies.len() {
        if bodies[i].weight() == 0.0 {
            continue;
        }
        if bodies[i].velocity.length() < REST_SPEED && supported(bodies, i) {
            bodies[i].quiet += 1;
            if bodies[i].sleeping() {
                bodies[i].velocity = Vec3::ZERO;
            }
        } else {
            bodies[i].quiet = 0;
        }
    }
}
