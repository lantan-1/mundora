//! L1 spherical harmonics (4 coefficients × RGB) for directional irradiance.
//!
//! A probe stores the incident radiance field projected onto the first two
//! SH bands. That is enough to answer "how much indirect light lands on a
//! surface with normal `n` here?" with directionality (a red wall on the
//! left tints left-facing surfaces more than right-facing ones), while
//! staying tiny: 12 floats per probe, trivially packable into 3D textures.
//!
//! Basis (real SH, orthonormal), coefficient order `[0, y, z, x]`:
//! ```text
//! Y00  = 0.282095            (= 1 / (2*sqrt(pi)))
//! Y1-1 = 0.488603 * y        (= sqrt(3/(4*pi)) * y)
//! Y10  = 0.488603 * z
//! Y11  = 0.488603 * x
//! ```
//! Projection: `c_i = ∫ L(w) Y_i(w) dw` over the sphere.
//! Irradiance for normal `n` convolves with the clamped cosine lobe, whose
//! SH band weights are `A0 = pi`, `A1 = 2*pi/3`:
//! `E(n) = sum_l A_l * sum_m c_lm * Y_lm(n)`, clamped at zero (L1 ringing
//! can otherwise produce small negative values opposite a bright source).
//!
//! Convention check: uniform radiance `L0` gives `E = pi * L0`, as it must.
//! Diffuse outgoing radiance is then `albedo / pi * E`; the scene's light
//! intensities already fold in a `1/pi` (see `scene` module docs), so in
//! practice `albedo * E / pi` lands in the same range as direct lighting.

use crate::math::{Rgb, Vec3};
use std::f32::consts::PI;

pub const SH_BASIS_0: f32 = 0.282_094_8; // 1 / (2 sqrt(pi))
pub const SH_BASIS_1: f32 = 0.488_602_5; // sqrt(3 / (4 pi))

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShL1 {
    /// `[c0, c_y, c_z, c_x]`, each an RGB triple.
    pub coeffs: [Rgb; 4],
}

impl ShL1 {
    pub const ZERO: ShL1 = ShL1 {
        coeffs: [Rgb::ZERO; 4],
    };

    /// Basis values for a unit direction, in coefficient order.
    pub fn basis(dir: Vec3) -> [f32; 4] {
        [
            SH_BASIS_0,
            SH_BASIS_1 * dir.y,
            SH_BASIS_1 * dir.z,
            SH_BASIS_1 * dir.x,
        ]
    }

    /// Accumulate one radiance sample: `coeffs += L * Y(dir) * solid_angle`.
    /// With `N` uniform directions, `solid_angle = 4*pi / N` per sample.
    pub fn accumulate(&mut self, dir: Vec3, radiance: Rgb, solid_angle: f32) {
        let y = ShL1::basis(dir.normalized());
        for i in 0..4 {
            self.coeffs[i] += radiance * (y[i] * solid_angle);
        }
    }

    /// Irradiance on a surface with the given normal (clamped ≥ 0).
    pub fn irradiance(&self, normal: Vec3) -> Rgb {
        let n = normal.normalized();
        let a0 = PI;
        let a1 = 2.0 * PI / 3.0;
        let e = self.coeffs[0] * (a0 * SH_BASIS_0)
            + self.coeffs[1] * (a1 * SH_BASIS_1 * n.y)
            + self.coeffs[2] * (a1 * SH_BASIS_1 * n.z)
            + self.coeffs[3] * (a1 * SH_BASIS_1 * n.x);
        e.clamp_components(0.0, f32::INFINITY)
    }

    /// Direction-averaged irradiance (`pi * mean radiance`); a handy scalar
    /// summary of how bright a probe is overall.
    pub fn mean_irradiance(&self) -> Rgb {
        // E averaged over normals keeps only the L0 term: pi * c0 * Y00.
        (self.coeffs[0] * (PI * SH_BASIS_0)).clamp_components(0.0, f32::INFINITY)
    }

    pub fn scaled(&self, s: f32) -> ShL1 {
        ShL1 {
            coeffs: [
                self.coeffs[0] * s,
                self.coeffs[1] * s,
                self.coeffs[2] * s,
                self.coeffs[3] * s,
            ],
        }
    }

    pub fn add_assign_scaled(&mut self, other: &ShL1, s: f32) {
        for i in 0..4 {
            self.coeffs[i] += other.coeffs[i] * s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::fibonacci_directions;

    #[test]
    fn uniform_radiance_gives_pi_times_l() {
        // Project constant radiance L0 from many directions; irradiance must
        // be pi * L0 for every normal (analytic result).
        let l0 = Rgb::new(0.3, 0.5, 0.8);
        let dirs = fibonacci_directions(1024);
        let solid_angle = 4.0 * PI / dirs.len() as f32;
        let mut sh = ShL1::ZERO;
        for d in &dirs {
            sh.accumulate(*d, l0, solid_angle);
        }
        for n in [Vec3::Y, Vec3::X, Vec3::new(1.0, 2.0, 3.0)] {
            let e = sh.irradiance(n);
            let expected = l0 * PI;
            assert!(
                (e - expected).length() < 0.01,
                "normal {n:?}: got {e:?}, expected {expected:?}"
            );
        }
        assert!((sh.mean_irradiance() - l0 * PI).length() < 0.01);
    }

    #[test]
    fn directional_source_tints_facing_surfaces() {
        // Radiance only from +x hemisphere-ish: samples weighted by max(dir.x,0).
        let dirs = fibonacci_directions(1024);
        let solid_angle = 4.0 * PI / dirs.len() as f32;
        let mut sh = ShL1::ZERO;
        for d in &dirs {
            let w = d.x.max(0.0);
            sh.accumulate(*d, Rgb::splat(w), solid_angle);
        }
        let facing = sh.irradiance(Vec3::X).x;
        let away = sh.irradiance(Vec3::new(-1.0, 0.0, 0.0)).x;
        let side = sh.irradiance(Vec3::Y).x;
        assert!(facing > side && side > away, "{facing} {side} {away}");
        assert!(away >= 0.0, "irradiance is clamped non-negative");
    }
}
