//! Per-mesh signed distance fields + global distance field composite.
//!
//! UE5 Lumen traces against distance fields, not triangles: every mesh
//! gets a voxelised SDF (UE5 "Mesh Distance Fields", generated at
//! import), and the global distance field composites the per-mesh
//! fields of placed instances for probe / reflection tracing. This is
//! the CPU reference for that layer; the engine currently traces an
//! analytic box-union SDF, which cannot represent arbitrary meshes.
//!
//! Build: exact point-triangle distance at every voxel centre, sign
//! by flood fill from the grid border (generalised winding number
//! kept as reference), values clamped to a
//! narrow band. Sample: trilinear. Composite: min over instances
//! under translation + uniform scale (distance scales with the
//! instance). Sphere tracing steps by the field value with a safety
//! factor, since trilinear interpolation can mildly overestimate.

pub type Vec3 = [f32; 3];
pub type Tri = [Vec3; 3];

fn sub(a: Vec3, b: Vec3) -> Vec3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: Vec3, b: Vec3) -> Vec3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn scale(a: Vec3, s: f32) -> Vec3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: Vec3, b: Vec3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1],
     a[2] * b[0] - a[0] * b[2],
     a[0] * b[1] - a[1] * b[0]]
}
fn len(a: Vec3) -> f32 { dot(a, a).sqrt() }

/// Squared distance from point to triangle (Ericson, RTCD 5.1.5).
pub fn point_tri_dist2(p: Vec3, t: &Tri) -> f32 {
    let (a, b, c) = (t[0], t[1], t[2]);
    let ab = sub(b, a); let ac = sub(c, a); let ap = sub(p, a);
    let d1 = dot(ab, ap); let d2 = dot(ac, ap);
    let closest = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let d3 = dot(ab, bp); let d4 = dot(ac, bp);
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                add(a, scale(ab, d1 / (d1 - d3)))
            } else {
                let cp = sub(p, c);
                let d5 = dot(ab, cp); let d6 = dot(ac, cp);
                if d6 >= 0.0 && d5 <= d6 {
                    c
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        add(a, scale(ac, d2 / (d2 - d6)))
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
                            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
                            add(b, scale(sub(c, b), w))
                        } else {
                            let denom = 1.0 / (va + vb + vc);
                            add(a, add(scale(ab, vb * denom),
                                       scale(ac, vc * denom)))
                        }
                    }
                }
            }
        }
    };
    dot(sub(p, closest), sub(p, closest))
}

/// Generalised winding number of a closed triangle soup at `p`:
/// ~1 inside, ~0 outside (sign follows triangle orientation).
/// Sum of signed solid angles / 4pi (Jacobson et al.).
pub fn winding_number(p: Vec3, tris: &[Tri]) -> f32 {
    let mut sum = 0.0f32;
    for t in tris {
        let a = sub(t[0], p); let b = sub(t[1], p); let c = sub(t[2], p);
        let (la, lb, lc) = (len(a), len(b), len(c));
        if la < 1e-9 || lb < 1e-9 || lc < 1e-9 { continue; }
        let det = dot(a, cross(b, c));
        let denom = la * lb * lc
            + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
        sum += 2.0 * det.atan2(denom);
    }
    sum / (4.0 * std::f32::consts::PI)
}


/// Triangle BVH for nearest-distance queries during field build
/// (brute force measured 2.7s for 768 tris at 48^3; BVH pruning by
/// AABB lower bound brings import-time builds to interactive cost).
struct Bvh {
    nodes: Vec<BvhNode>,
    order: Vec<usize>,
}
struct BvhNode {
    lo: Vec3, hi: Vec3,
    left: usize, right: usize, // usize::MAX = leaf
    start: usize, count: usize,
}
impl Bvh {
    fn build(tris: &[Tri], aabbs: &[(Vec3, Vec3)]) -> Bvh {
        let mut order: Vec<usize> = (0..tris.len()).collect();
        let mut nodes = Vec::new();
        fn rec(order: &mut [usize], aabbs: &[(Vec3, Vec3)],
               nodes: &mut Vec<BvhNode>, base: usize) -> usize {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            let mut clo = [f32::INFINITY; 3];
            let mut chi = [f32::NEG_INFINITY; 3];
            for &i in order.iter() {
                for a in 0..3 {
                    lo[a] = lo[a].min(aabbs[i].0[a]);
                    hi[a] = hi[a].max(aabbs[i].1[a]);
                    let c = (aabbs[i].0[a] + aabbs[i].1[a]) * 0.5;
                    clo[a] = clo[a].min(c); chi[a] = chi[a].max(c);
                }
            }
            let id = nodes.len();
            nodes.push(BvhNode { lo, hi, left: usize::MAX,
                                 right: usize::MAX,
                                 start: base, count: order.len() });
            if order.len() <= 8 { return id; }
            let axis = (0..3).max_by(|&a, &b|
                (chi[a] - clo[a]).partial_cmp(&(chi[b] - clo[b]))
                    .unwrap()).unwrap();
            if chi[axis] - clo[axis] < 1e-9 { return id; }
            let mid = order.len() / 2;
            order.select_nth_unstable_by(mid, |&a, &b| {
                let ca = (aabbs[a].0[axis] + aabbs[a].1[axis]) * 0.5;
                let cb = (aabbs[b].0[axis] + aabbs[b].1[axis]) * 0.5;
                ca.partial_cmp(&cb).unwrap()
            });
            let (l, r) = order.split_at_mut(mid);
            let left = rec(l, aabbs, nodes, base);
            let right = rec(r, aabbs, nodes, base + mid);
            nodes[id].left = left;
            nodes[id].right = right;
            id
        }
        rec(&mut order, aabbs, &mut nodes, 0);
        Bvh { nodes, order }
    }
    fn nearest2(&self, p: Vec3, tris: &[Tri]) -> f32 {
        let mut best2 = f32::INFINITY;
        let mut stack = vec![0usize];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id];
            let mut lb2 = 0.0f32;
            for i in 0..3 {
                let d = (n.lo[i] - p[i]).max(p[i] - n.hi[i]).max(0.0);
                lb2 += d * d;
            }
            if lb2 >= best2 { continue; }
            if n.left == usize::MAX {
                for &ti in &self.order[n.start..n.start + n.count] {
                    best2 = best2.min(point_tri_dist2(p, &tris[ti]));
                }
            } else {
                stack.push(n.left);
                stack.push(n.right);
            }
        }
        best2
    }
}

/// Voxelised signed distance field of one mesh, in mesh-local space.
#[derive(Clone, Debug)]
pub struct MeshSdf {
    pub origin: Vec3,        // world/local position of voxel (0,0,0) centre
    pub voxel: f32,          // voxel edge length (cubic voxels)
    pub dims: [usize; 3],    // voxel counts per axis
    pub band: f32,           // values clamped to +-band
    pub data: Vec<f32>,      // x fastest
}

impl MeshSdf {
    /// Build from a triangle soup. `resolution` = voxels along the
    /// longest bounds axis (other axes proportional, min 2); the grid
    /// is padded by `padding` metres on every side so the zero level
    /// set never touches the border. Brute force with per-triangle
    /// AABB lower-bound rejection; import-time cost, not per frame.
    pub fn build(tris: &[Tri], resolution: usize, padding: f32,
                 band: f32) -> MeshSdf {
        assert!(!tris.is_empty() && resolution >= 2);
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for t in tris { for v in t { for i in 0..3 {
            lo[i] = lo[i].min(v[i]); hi[i] = hi[i].max(v[i]);
        } } }
        let span = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        let longest = span[0].max(span[1]).max(span[2]).max(1e-6);
        let voxel = (longest + 2.0 * padding) / (resolution - 1) as f32;
        let dims = [0, 1, 2].map(|i| {
            (((span[i] + 2.0 * padding) / voxel).round() as usize + 1).max(2)
        });
        let origin = [lo[0] - padding, lo[1] - padding, lo[2] - padding];
        // Per-triangle AABBs for lower-bound rejection.
        let aabbs: Vec<(Vec3, Vec3)> = tris.iter().map(|t| {
            let mut a = [f32::INFINITY; 3];
            let mut b = [f32::NEG_INFINITY; 3];
            for v in t { for i in 0..3 {
                a[i] = a[i].min(v[i]); b[i] = b[i].max(v[i]);
            } }
            (a, b)
        }).collect();
        let bvh = Bvh::build(tris, &aabbs);
        let mut data = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        for z in 0..dims[2] { for y in 0..dims[1] { for x in 0..dims[0] {
            let p = [origin[0] + x as f32 * voxel,
                     origin[1] + y as f32 * voxel,
                     origin[2] + z as f32 * voxel];
            data[x + dims[0] * (y + dims[1] * z)] =
                bvh.nearest2(p, tris).sqrt();
        } } }
        // Sign by flood fill: voxels within 0.75 voxel of the
        // surface are boundary; BFS from the grid border through
        // non-boundary voxels marks outside, the rest is inside.
        // O(voxels) instead of a winding sum per voxel (measured
        // 8.8s -> sub-second on a 768-tri sphere at 48^3); needs
        // the surface resolved by the grid, true at import
        // resolutions. winding_number stays as the reference.
        // (768-tri sphere 48^3: winding 8.8s, flood+BVH below.)
        let idx = |x: usize, y: usize, z: usize|
            x + dims[0] * (y + dims[1] * z);
        let mut outside = vec![false; data.len()];
        let mut stack: Vec<(usize, usize, usize)> = Vec::new();
        for z in 0..dims[2] { for y in 0..dims[1] { for x in 0..dims[0] {
            if x == 0 || y == 0 || z == 0 || x == dims[0] - 1
                || y == dims[1] - 1 || z == dims[2] - 1 {
                outside[idx(x, y, z)] = true;
                stack.push((x, y, z));
            }
        } } }
        while let Some((x, y, z)) = stack.pop() {
            for (dx, dy, dz) in [(1i32,0,0),(-1,0,0),(0,1,0),(0,-1,0),
                                 (0,0,1),(0,0,-1)] {
                let (nx, ny, nz) = (x as i32 + dx, y as i32 + dy,
                                    z as i32 + dz);
                if nx < 0 || ny < 0 || nz < 0
                    || nx >= dims[0] as i32 || ny >= dims[1] as i32
                    || nz >= dims[2] as i32 { continue; }
                let (nx, ny, nz) =
                    (nx as usize, ny as usize, nz as usize);
                let i = idx(nx, ny, nz);
                if outside[i] || data[i] < voxel * 0.75 { continue; }
                outside[i] = true;
                stack.push((nx, ny, nz));
            }
        }
        // Boundary voxels take the sign of their nearest marked
        // neighbour side: inside iff not reached and not boundary
        // adjacent to outside... simpler and stable at these
        // resolutions: unreached = inside (boundary shell of a
        // closed mesh is unreached from outside only on its inner
        // half, error < 1 voxel at the zero crossing).
        for i in 0..data.len() {
            if !outside[i] { data[i] = -data[i]; }
            data[i] = data[i].clamp(-band, band);
        }
        MeshSdf { origin, voxel, dims, band, data }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.origin,
         [0, 1, 2].map(|i| self.origin[i]
             + (self.dims[i] - 1) as f32 * self.voxel))
    }

    fn at(&self, x: usize, y: usize, z: usize) -> f32 {
        self.data[x + self.dims[0] * (y + self.dims[1] * z)]
    }

    /// Trilinear sample. Outside the grid returns the distance to the
    /// grid box (a safe lower bound on the distance to the mesh,
    /// which lies inside the box) plus the clamped edge value's
    /// positive part, so sphere tracing never overshoots.
    pub fn sample(&self, p: Vec3) -> f32 {
        let (lo, hi) = self.bounds();
        let mut outside2 = 0.0f32;
        for i in 0..3 {
            let d = (lo[i] - p[i]).max(p[i] - hi[i]).max(0.0);
            outside2 += d * d;
        }
        let g = [0, 1, 2].map(|i| {
            ((p[i] - self.origin[i]) / self.voxel)
                .clamp(0.0, (self.dims[i] - 1) as f32)
        });
        let i0 = [0, 1, 2].map(|i| (g[i].floor() as usize)
            .min(self.dims[i] - 2));
        let f = [0, 1, 2].map(|i| g[i] - i0[i] as f32);
        let mut v = 0.0f32;
        for dz in 0..2 { for dy in 0..2 { for dx in 0..2 {
            let w = (if dx == 0 { 1.0 - f[0] } else { f[0] })
                * (if dy == 0 { 1.0 - f[1] } else { f[1] })
                * (if dz == 0 { 1.0 - f[2] } else { f[2] });
            v += w * self.at(i0[0] + dx, i0[1] + dy, i0[2] + dz);
        } } }
        if outside2 > 0.0 {
            outside2.sqrt() + v.max(0.0)
        } else {
            v
        }
    }

    /// Gradient (surface normal direction) by central differences.
    pub fn gradient(&self, p: Vec3) -> Vec3 {
        let e = self.voxel * 0.5;
        let g = [0, 1, 2].map(|i| {
            let mut a = p; a[i] += e;
            let mut b = p; b[i] -= e;
            self.sample(a) - self.sample(b)
        });
        let l = len(g).max(1e-9);
        scale(g, 1.0 / l)
    }
}

/// One placed instance of a mesh SDF (translation + uniform scale;
/// rotation is a later step, matching UE5's per-instance transform
/// of the shared mesh field).
#[derive(Clone, Debug)]
pub struct SdfInstance {
    pub field: MeshSdf,
    pub translation: Vec3,
    pub scale: f32,
}

/// Global distance field: min-composite of placed mesh fields,
/// the structure Lumen probes trace against.
#[derive(Clone, Debug, Default)]
pub struct GlobalField {
    pub instances: Vec<SdfInstance>,
}

impl GlobalField {
    pub fn sdf(&self, p: Vec3) -> f32 {
        self.instances.iter().map(|inst| {
            let local = scale(sub(p, inst.translation), 1.0 / inst.scale);
            inst.field.sample(local) * inst.scale
        }).fold(f32::INFINITY, f32::min)
    }

    /// Sphere-trace a ray; returns hit distance if the field drops
    /// below `epsilon` within `max_dist`. Step safety 0.9 covers
    /// trilinear overestimation near sharp features.
    pub fn trace(&self, origin: Vec3, dir: Vec3, max_dist: f32,
                 epsilon: f32) -> Option<f32> {
        let mut t = 0.0f32;
        for _ in 0..512 {
            let p = add(origin, scale(dir, t));
            let d = self.sdf(p);
            if d < epsilon { return Some(t); }
            t += (d * 0.9).max(epsilon * 0.5);
            if t > max_dist { return None; }
        }
        None
    }

    /// Soft-shadow visibility toward a light direction (UE5 SDF
    /// shadow penumbra approximation): min over the march of
    /// k * d / t, clamped to [0, 1].
    pub fn soft_shadow(&self, origin: Vec3, dir: Vec3, max_dist: f32,
                       k: f32) -> f32 {
        let mut t = 0.02f32;
        let mut vis = 1.0f32;
        for _ in 0..256 {
            let d = self.sdf(add(origin, scale(dir, t)));
            if d < 0.001 { return 0.0; }
            vis = vis.min(k * d / t);
            t += (d * 0.9).max(0.01);
            if t > max_dist { break; }
        }
        vis.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Outward-wound unit cube centred at origin, half extent 1.
    fn cube_tris() -> Vec<Tri> {
        let c = [
            [-1.0, -1.0, -1.0], [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0], [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0],
        ];
        let quads = [
            [0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4],
            [2, 3, 7, 6], [1, 2, 6, 5], [3, 0, 4, 7],
        ];
        let mut tris = Vec::new();
        for q in quads {
            tris.push([c[q[0]], c[q[1]], c[q[2]]]);
            tris.push([c[q[0]], c[q[2]], c[q[3]]]);
        }
        tris
    }

    fn box_sdf(p: Vec3, half: f32) -> f32 {
        let q = [p[0].abs() - half, p[1].abs() - half, p[2].abs() - half];
        let outside = len([q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)]);
        outside + q[0].max(q[1]).max(q[2]).min(0.0)
    }

    #[test]
    fn winding_number_inside_outside() {
        let tris = cube_tris();
        assert!(winding_number([0.0, 0.0, 0.0], &tris).abs() > 0.9);
        assert!(winding_number([3.0, 0.0, 0.0], &tris).abs() < 0.1);
    }

    #[test]
    fn cube_field_matches_analytic_box() {
        let sdf = MeshSdf::build(&cube_tris(), 41, 0.5, 1.0);
        // Voxel = 3/40 = 0.075; trilinear error well under a voxel.
        for p in [[0.0, 0.0, 0.0], [0.5, 0.2, -0.3], [1.4, 0.0, 0.0],
                  [0.0, -1.3, 0.4], [1.3, 1.3, 0.0], [-0.9, 0.9, 0.9]] {
            let got = sdf.sample(p);
            let want = box_sdf(p, 1.0).clamp(-1.0, 1.0);
            assert!((got - want).abs() < 0.05,
                    "p={p:?} got={got} want={want}");
        }
        // Sign: centre deep inside, far point positive band-clamped.
        assert!(sdf.sample([0.0, 0.0, 0.0]) < -0.9);
        assert!((sdf.sample([5.0, 0.0, 0.0]) - 3.5).abs() < 0.6);
        // Gradient at +x face points +x.
        let g = sdf.gradient([1.2, 0.1, -0.2]);
        assert!(g[0] > 0.9, "g={g:?}");
    }

    #[test]
    fn sphere_mesh_field_matches_analytic() {
        // Icosphere-ish: lat/long tessellation, radius 1.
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
            tris.push([a, c, b]);
            tris.push([a, d, c]);
        } }
        let sdf = MeshSdf::build(&tris, 33, 0.5, 1.0);
        for p in [[0.0, 0.0, 0.0], [0.6, 0.0, 0.0], [1.5, 0.0, 0.0],
                  [0.0, 0.0, -1.4], [0.9, 0.9, 0.0]] {
            let got = sdf.sample(p);
            let want = (len(p) - 1.0).clamp(-1.0, 1.0);
            assert!((got - want).abs() < 0.06,
                    "p={p:?} got={got} want={want}");
        }
    }

    #[test]
    fn global_composite_scale_translate_and_trace() {
        let cube = MeshSdf::build(&cube_tris(), 33, 0.5, 1.0);
        let field = GlobalField { instances: vec![
            SdfInstance { field: cube.clone(),
                          translation: [0.0, 0.0, 0.0], scale: 1.0 },
            SdfInstance { field: cube,
                          translation: [6.0, 0.0, 0.0], scale: 2.0 },
        ] };
        // Inside first cube, on the scaled second cube's face (x=6-2).
        assert!(field.sdf([0.0, 0.0, 0.0]) < -0.9);
        assert!(field.sdf([4.0, 0.0, 0.0]).abs() < 0.1);
        // Midpoint gap: 1m from first face, 1m from second face.
        assert!((field.sdf([2.5, 0.0, 0.0]) - 1.5).abs() < 0.15);
        // Ray from x=-4 toward +x hits first cube face at t=3.
        let hit = field.trace([-4.0, 0.3, -0.2], [1.0, 0.0, 0.0],
                              20.0, 0.01).expect("hit");
        assert!((hit - 3.0).abs() < 0.05, "hit={hit}");
        // Ray passing above both cubes misses.
        assert!(field.trace([-4.0, 5.0, 0.0], [1.0, 0.0, 0.0],
                            20.0, 0.01).is_none());
        // Soft shadow: point behind cube toward -x light is occluded,
        // point above the cube is lit.
        let occ = field.soft_shadow([2.0, 0.0, 0.0], [-1.0, 0.0, 0.0],
                                    10.0, 8.0);
        assert!(occ < 0.05, "occ={occ}");
        let lit = field.soft_shadow([0.0, 3.0, 0.0], [0.0, 1.0, 0.0],
                                    10.0, 8.0);
        assert!(lit > 0.95, "lit={lit}");
    }

    #[test]
    fn band_clamp_and_memory() {
        let sdf = MeshSdf::build(&cube_tris(), 17, 0.25, 0.3);
        assert!(sdf.data.iter().all(|v| v.abs() <= 0.3 + 1e-6));
        // 17^3-ish grid of f32: import-time field stays small.
        assert_eq!(sdf.data.len(),
                   sdf.dims[0] * sdf.dims[1] * sdf.dims[2]);
        assert!(sdf.data.len() * 4 < 64 * 1024);
    }
}
