// Build/trace cost probe: 24x16 sphere (768 tris) at 48^3, then
// 200k global-field samples + 20k sphere traces.
use mesh_sdf::*;
use std::time::Instant;
fn main() {
    let (nu, nv) = (24usize, 16usize);
    let pt = |u: usize, v: usize| -> Vec3 {
        let th = u as f32 / nu as f32 * std::f32::consts::TAU;
        let ph = v as f32 / nv as f32 * std::f32::consts::PI;
        [ph.sin() * th.cos(), ph.cos(), ph.sin() * th.sin()]
    };
    let mut tris = Vec::new();
    for u in 0..nu { for v in 0..nv {
        let (a, b) = (pt(u, v), pt(u + 1, v));
        let (c, d) = (pt(u + 1, v + 1), pt(u, v + 1));
        tris.push([a, c, b]); tris.push([a, d, c]);
    } }
    let t = Instant::now();
    let sdf = MeshSdf::build(&tris, 48, 0.5, 1.0);
    println!("build {} tris dims={:?} voxel={:.3} in {:?}, field {} KiB",
             tris.len(), sdf.dims, sdf.voxel, t.elapsed(),
             sdf.data.len() * 4 / 1024);
    let field = GlobalField { instances: (0..8).map(|i| SdfInstance {
        field: sdf.clone(),
        translation: [i as f32 * 4.0, 0.0, 0.0], scale: 1.0,
    }).collect() };
    let t = Instant::now();
    let mut acc = 0.0f32;
    for i in 0..200_000 {
        let x = (i % 1000) as f32 * 0.03 - 2.0;
        acc += field.sdf([x, (i % 97) as f32 * 0.02 - 1.0, 0.5]);
    }
    println!("200k composite samples (8 instances) in {:?} acc={acc:.1}",
             t.elapsed());
    let t = Instant::now();
    let mut hits = 0;
    for i in 0..20_000 {
        let y = (i % 200) as f32 * 0.01 - 1.0;
        if field.trace([-4.0, y, 0.0], [1.0, 0.0, 0.0], 40.0, 0.01)
            .is_some() { hits += 1; }
    }
    println!("20k traces in {:?} hits={hits}", t.elapsed());
}
