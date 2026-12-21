use gbuffer::*;
use std::f32::consts::TAU;

const Z: Vec3 = [0.0, 0.0, 1.0];
const WHITE: Surface = Surface {
    albedo: [1.0; 3],
    roughness: 0.5,
    normal: Z,
    metallic: 0.0,
    velocity: [-0.125, 0.25],
    depth: 0.9876543,
};
const SUN: DirectionalLight = DirectionalLight {
    direction: Z,
    radiance: [1.0; 3],
};

fn error(a: Vec3, b: Vec3) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

#[test]
fn layout_and_precision() {
    let s = Surface {
        albedo: [0.2, 0.4, 0.8],
        roughness: 0.31,
        metallic: 0.7,
        normal: [1.0, 0.0, 0.0],
        ..WHITE
    };
    let g = pack(s);
    assert_eq!(g.rt0, [51, 102, 204, 79]);
    assert_eq!(g.rt1, 1023 | (512 << 10) | (716 << 20));
    assert_eq!(g.rt2, [-0.125, 0.25, s.depth, 1.0]);
    let out = unpack(g).unwrap();
    assert_eq!(out.albedo, s.albedo);
    assert!((out.roughness - s.roughness).abs() <= 0.5 / 255.0);
    assert!((out.metallic - s.metallic).abs() <= 0.5 / 1023.0);
    assert_eq!(out.velocity, s.velocity);
    assert_eq!(out.depth, s.depth);
}

#[test]
fn coverage_is_independent_of_depth_and_unorm_saturates() {
    assert_eq!(unpack(GBuffer::default()), None);
    for depth in [0.0, 1.0] {
        let g = pack(Surface {
            albedo: [-1.0, 2.0, 0.0],
            roughness: -0.5,
            metallic: 2.0,
            depth,
            ..WHITE
        });
        assert_eq!(g.rt0, [0, 255, 0, 0]);
        let s = unpack(g).unwrap();
        assert_eq!(s.depth, depth);
        assert_eq!(s.metallic, 1.0);
    }
}

#[test]
fn octahedral_axes_and_seams() {
    assert_eq!(oct_encode([0.0; 3]), [0.5; 2]);
    assert_eq!(oct_encode([-0.0, 0.0, -1.0]), [1.0; 2]);
    for x in [-1.0, 0.0, 1.0] {
        for y in [-1.0, 0.0, 1.0] {
            for z in [-1.0, 0.0, 1.0] {
                let v: Vec3 = [x, y, z];
                let len = error(v, [0.0; 3]);
                if len == 0.0 {
                    continue;
                }
                let n = v.map(|c| c / len);
                assert!(error(n, oct_decode(oct_encode(v))) < 1e-6);
                let packed = pack(Surface { normal: v, ..WHITE });
                assert!(error(n, unpack(packed).unwrap().normal) < 0.01);
            }
        }
    }
}

#[test]
fn quantized_normals_across_sphere() {
    let mut peak = 0.0_f32;
    for i in 0..65536 {
        let z = (i as f32 + 0.5) / 32768.0 - 1.0;
        let radius = (1.0 - z * z).sqrt();
        let (sin, cos) = (i as f32 * 2.3999631).sin_cos();
        let normal = [radius * cos, radius * sin, z];
        let out = unpack(pack(Surface { normal, ..WHITE })).unwrap();
        let distance = error(normal, out.normal);
        assert!(distance < 0.01, "{normal:?} -> {:?}", out.normal);
        peak = peak.max(distance);
    }
    println!("max normal L2 error (10-bit): {peak:.7}");
}

#[test]
fn reconstruct_top_left_uv_and_divide_by_w() {
    let mut inv = [
        [2.0, 0.0, 0.0, 0.0],
        [0.0, 4.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 2.0],
        [3.0, 1.0, 0.0, 1.0],
    ];
    assert_eq!(world_position([0.25; 2], 0.5, &inv), Some([1.0, 1.5, 0.25]));
    inv[3][3] = -1.0;
    assert_eq!(world_position([0.25; 2], 0.5, &inv), None);
}

#[test]
fn roughness_broadens_and_lowers_the_highlight() {
    let smooth = Surface { metallic: 1.0, roughness: 0.2, ..WHITE };
    let rough = Surface { roughness: 0.7, ..smooth };
    let off_axis = [0.8, 0.0, 0.6];
    assert!(response(&smooth, Z, Z)[0] > response(&rough, Z, Z)[0]);
    assert!(response(&smooth, Z, off_axis)[0] < response(&rough, Z, off_axis)[0]);
}

#[test]
fn metal_tints_the_specular_lobe_and_has_no_diffuse() {
    let copper = Surface { albedo: [0.9, 0.45, 0.18], metallic: 1.0, ..WHITE };
    // At normal incidence F = base and G = 1.
    let expected = copper.albedo.map(|c| c / (4.0 * std::f32::consts::PI * 0.5_f32.powi(4)));
    assert!(error(response(&copper, Z, Z), expected) < 1e-6);
    let black = Surface { albedo: [0.0; 3], ..copper };
    assert_eq!(response(&black, Z, Z), [0.0; 3]);
    let glass = Surface { metallic: 0.0, ..black };
    assert!(response(&glass, Z, Z)[0] > 0.0);
}

#[test]
fn directional_and_point_lights_add_with_inverse_square_falloff() {
    let points = [
        PointLight { position: [0.0, 0.0, 2.0], intensity: [4.0, 0.0, 0.0] },
        PointLight { position: [0.0, 0.0, 4.0], intensity: [0.0, 4.0, 0.0] },
    ];
    let base = shade(&WHITE, [0.0; 3], Z, SUN, &[])[0];
    let color = shade(&WHITE, [0.0; 3], Z, SUN, &points);
    assert!(error(color, [2.0 * base, 1.25 * base, base]) < 1e-6);
    let many = [points[0]; MAX_POINTS + 1];
    assert_eq!(
        shade(&WHITE, [0.0; 3], Z, SUN, &many),
        shade(&WHITE, [0.0; 3], Z, SUN, &many[..MAX_POINTS])
    );
}

#[test]
fn backfaces_and_degenerate_lights_are_dark() {
    let back = [0.0, 0.0, -1.0];
    assert_eq!(response(&WHITE, Z, back), [0.0; 3]);
    assert_eq!(response(&WHITE, back, Z), [0.0; 3]);
    let sun = DirectionalLight { direction: [0.0; 3], ..SUN };
    let point = PointLight { position: Z, intensity: [1.0; 3] };
    assert_eq!(shade(&WHITE, Z, [0.0, 0.0, 2.0], sun, &[point]), [0.0; 3]);
}

// Integrate BRDF * N·L over a white hemisphere. μ = 1 - t² gives
// extra resolution around the narrow normal-incidence highlight.
fn furnace(s: &Surface, v: Vec3) -> [f64; 3] {
    const STEPS: usize = 256;
    let slices = if v == Z { 1 } else { 128 };
    let mut sum = [0.0; 3];
    for i in 0..STEPS {
        let t = (i as f32 + 0.5) / STEPS as f32;
        let mu = 1.0 - t * t;
        let radius = (1.0 - mu * mu).sqrt();
        let weight = 2.0 * t * TAU / (STEPS * slices) as f32;
        for j in 0..slices {
            let (sin, cos) = ((j as f32 + 0.5) * TAU / slices as f32).sin_cos();
            let rgb = response(s, v, [radius * cos, radius * sin, mu]);
            for c in 0..3 {
                sum[c] += f64::from(rgb[c] * weight);
            }
        }
    }
    sum
}

#[test]
fn white_furnace_reflectance_does_not_exceed_incident_energy() {
    for metallic in [0.0, 0.5, 1.0] {
        for roughness in [0.3, 0.6, 1.0] {
            let s = Surface { metallic, roughness, ..WHITE };
            for view in [Z, [0.8, 0.0, 0.6], [0.96, 0.0, 0.28]] {
                let energy = furnace(&s, view);
                for e in energy {
                    assert!((0.1..=1.001).contains(&e), "{s:?} {view:?}: {e}");
                }
            }
        }
    }
}

#[test]
fn smooth_limit_and_near_point_stay_finite() {
    let mirror = Surface {
        metallic: 1.0,
        roughness: 0.0,
        ..WHITE
    };
    let near = PointLight {
        position: [0.0, 0.0, 0.001],
        intensity: [1.0; 3],
    };
    let hdr = shade(&mirror, [0.0; 3], Z, SUN, &[near]);
    let peak = 1.0 / (4.0 * std::f32::consts::PI * 0.05_f32.powi(4));
    for c in hdr {
        assert!((c / peak - 101.0).abs() < 1e-4);
    }
}
