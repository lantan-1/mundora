//! Host-side, two-sided center-ray queries against the actual static draw buffer.
//! The index retains triangle numbers and source ownership. It never ticks the game.
use crate::engine::{
    architecture, archive::{Project, Res}, frame::Camera, math::*, rig::Track,
    runtime::{scenery_indexed, StaticSource}, sim::Sim, spec::Scene, ue_math::Box3,
};
use crate::quote;

const BATCH: usize = 32;
const EPSILON: f32 = 0.002;

#[derive(Clone, Copy)]
struct Ray {
    eye: V,
    direction: V,
    limit: f32,
}

impl Ray {
    // Parallel slabs, including rays exactly on a boundary, must not produce NaN.
    fn intersects(self, bounds: Box3, nearest: f32) -> bool {
        let mut near = 0f32;
        let mut far = nearest;
        let p = self.eye.arr();
        let d = self.direction.arr();
        let lo = bounds.min.arr();
        let hi = bounds.max.arr();
        for axis in 0..3 {
            let a = lo[axis] - p[axis] - 0.0001;
            let b = hi[axis] - p[axis] + 0.0001;
            if d[axis] == 0. {
                if a > 0. || b < 0. { return false; }
            } else {
                let x = a / d[axis];
                let y = b / d[axis];
                near = near.max(x.min(y));
                far = far.min(x.max(y));
                if far < near { return false; }
            }
        }
        true
    }

    fn triangle(self, a: V, b: V, c: V) -> Option<f32> {
        let ab = b - a;
        let ac = c - a;
        let h = self.direction.cross(ac);
        let det = ab.dot(h);
        if det.abs() < 1e-7 { return None; }
        let inv = 1. / det;
        let s = self.eye - a;
        let u = inv * s.dot(h);
        if !(0.0..=1.0).contains(&u) { return None; }
        let q = s.cross(ab);
        let v = inv * self.direction.dot(q);
        if v < 0. || u + v > 1. { return None; }
        let t = inv * ac.dot(q);
        (t > EPSILON && t < self.limit - EPSILON).then_some(t)
    }
}

#[derive(Clone, Copy)]
struct Batch {
    bounds: Box3,
    source: StaticSource,
    first: usize,
    end: usize,
}

enum Node {
    Branch { bounds: Box3, skip: usize },
    Leaf(Batch),
}

// Median splits of short consecutive draw ranges keep memory proportional to
// batches, not to the number of triangles. A miss skips a whole subtree.
fn partition(groups: &mut [Batch], tree: &mut Vec<Node>) {
    if groups.is_empty() { return; }
    if groups.len() == 1 {
        tree.push(Node::Leaf(groups[0]));
        return;
    }
    let mut bounds = groups[0].bounds;
    for g in &groups[1..] {
        bounds.min = bounds.min.min(g.bounds.min);
        bounds.max = bounds.max.max(g.bounds.max);
    }
    let d = bounds.extent();
    let axis = if d.x >= d.y && d.x >= d.z { 0 } else if d.y >= d.z { 1 } else { 2 };
    let mid = groups.len() / 2;
    groups.select_nth_unstable_by(mid, |a, b| {
        a.bounds.center().arr()[axis].total_cmp(&b.bounds.center().arr()[axis])
            .then(a.first.cmp(&b.first))
    });
    let root = tree.len();
    tree.push(Node::Branch { bounds, skip: 0 });
    let (left, right) = groups.split_at_mut(mid);
    partition(left, tree);
    partition(right, tree);
    tree[root] = Node::Branch { bounds, skip: tree.len() };
}

pub struct StaticScene {
    positions: Vec<V>,
    indices: Vec<u32>,
    tree: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub source: StaticSource,
    pub triangle: usize,
    pub distance: f32,
}

impl StaticScene {
    pub fn new(project: &Project) -> Res<Self> {
        let mut ranges = vec![];
        let geometry = scenery_indexed(project, |source, end| ranges.push((source, end)))?;
        let positions: Vec<_> = geometry.verts.into_iter().map(|v| v.p).collect();
        let indices = geometry.idx;
        let mut batches = Vec::new();
        let mut first = 0;
        for (source, limit) in ranges {
            while first < limit {
                let end = limit.min(first + BATCH);
                let p = positions[indices[3 * first] as usize];
                let mut bounds = Box3 { min: p, max: p };
                for &index in &indices[3 * first..3 * end] {
                    let v = positions[index as usize];
                    bounds.min = bounds.min.min(v);
                    bounds.max = bounds.max.max(v);
                }
                batches.push(Batch { bounds, source, first, end });
                first = end;
            }
        }
        if first * 3 != indices.len() { return Err("静态三角形来源表不完整"); }
        let mut tree = Vec::with_capacity(batches.len().saturating_mul(2));
        partition(&mut batches, &mut tree);
        Ok(Self { positions, indices, tree })
    }

    pub fn triangles(&self) -> usize { self.indices.len() / 3 }

    fn nearest(&self, ray: Ray, target: usize) -> Option<Hit> {
        let mut best = None;
        let mut limit = ray.limit;
        let mut cursor = 0;
        while cursor < self.tree.len() {
            let node = &self.tree[cursor];
            cursor += 1;
            match *node {
                Node::Branch { bounds, skip } => {
                    if !ray.intersects(bounds, limit) { cursor = skip; }
                }
                Node::Leaf(batch) => {
                    if batch.source == StaticSource::Part(target) || !ray.intersects(batch.bounds, limit) {
                        continue;
                    }
                    for triangle in batch.first..batch.end {
                        let point = |i: usize| self.positions[self.indices[3 * triangle + i] as usize];
                        if let Some(distance) = ray.triangle(point(0), point(1), point(2)) {
                            if distance < limit || distance == limit && best.is_some_and(|h: Hit| triangle < h.triangle) {
                                limit = distance;
                                best = Some(Hit { source: batch.source, triangle, distance });
                            }
                        }
                    }
                }
            }
        }
        best
    }
}

pub struct Target<'a> {
    scene: &'a Scene,
    pub index: usize,
    center: V,
    tracks: Vec<&'a Track>,
}

impl<'a> Target<'a> {
    pub fn new(project: &'a Project, id: &str) -> Res<Self> {
        let scene = &project.scene;
        let index = scene.pieces.iter().position(|p| p.id == id).ok_or("遮挡目标部件不存在")?;
        let p = &scene.pieces[index];
        if matches!(p.shape.as_str(), "#collision" | "collider") { return Err("纯碰撞体没有可见网格"); }
        let mut center = Z * (p.size.z * 0.5);
        if let Some(asset) = scene.assets.iter().position(|a| a.id == p.shape) {
            let (lo, hi) = project.assets.meshes[asset].bounds();
            // Use the same bind-space center as placed() / imported_with_bounds().
            // A bone pose is not a change to the object's rigid frame.
            if let Some(source) = p.source {
                center = source.point((V::from(lo) + V::from(hi)) * 0.5);
            } else if (hi[2] - lo[2]).abs() < 1e-6 {
                center.z = (hi[2] - lo[2]) * 0.5;
            }
        }
        let tracks = scene.tracks.iter().filter(|t| t.part == index).collect();
        Ok(Self { scene, index, center, tracks })
    }

    pub fn sample(&self, world: &StaticScene, sim: &Sim, camera: Camera) -> Res<Sample> {
        let (pose, _) = architecture::placement(self.scene, self.index, Some(sim), sim.time(), &self.tracks)
            .ok_or("目标门已完全打开，当前帧没有可见网格")?;
        let center = pose.point(self.center);
        let delta = center - camera.eye;
        let distance = delta.len();
        if !distance.is_finite() || distance <= EPSILON { return Err("遮挡目标与机位重合，无法建立视线"); }
        let ray = Ray { eye: camera.eye, direction: delta / distance, limit: distance };
        let screen = camera.screen(center);
        let depth = camera.dir.dot(delta);
        let in_frame = (0.09..=640.).contains(&depth)
            && screen.is_some_and(|[x, y]| (0.0..=1600.).contains(&x) && (0.0..=900.).contains(&y));
        Ok(Sample { center, distance, screen, in_frame, hit: world.nearest(ray, self.index) })
    }
}

pub struct Sample {
    pub center: V,
    pub distance: f32,
    pub screen: Option<[f32; 2]>,
    pub in_frame: bool,
    pub hit: Option<Hit>,
}

pub fn origin(scene: &Scene, source: StaticSource) -> (&'static str, Option<&str>, usize) {
    match source {
        StaticSource::Terrain => ("terrain", None, 0),
        StaticSource::Scatter(i) => ("scatter", Some(&scene.scatters[i].style), scene.scatters[i].line),
        StaticSource::Part(i) => ("part", Some(&scene.pieces[i].id), scene.pieces[i].line),
    }
}

pub fn hit_fields(scene: &Scene, hit: Hit) -> String {
    let (kind, name, line) = origin(scene, hit.source);
    format!(r#""triangle":{},"hit_distance":{:.5},"blocker_kind":"{kind}","blocker":{},"blocker_line":{line}"#,
            hit.triangle, hit.distance, name.map(quote).unwrap_or_else(||"null".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{archive::Assets, geo::Geo, pilot, sim::Run};
    use crate::geometry::Mesh;

    fn project(parts: &str) -> Project {
        let src = format!("spec 2\ntitle 光路\nstage 0 6C889A\nspawn 0 -7 0\n{parts}\ntimer finish 3\non finish win\nroute finish");
        let scene = Scene::parse(&src).unwrap();
        let tape = pilot::verify(&scene).unwrap().1;
        Project { scene, assets: Assets::default(), tape }
    }

    #[test]
    fn nearest_matches_flat_scan_and_preserves_draw_ids() {
        let mut parts = "part target box FFFFFF 0 8 0 3 3 3 0 none\n".to_owned();
        let mut rng = Rng(4521);
        for i in 0..55 {
            parts.push_str(&format!("part p{i} box ABCDEF {:.4} {:.4} 0 1 2 4 {} none\n",
                                    rng.range(-10.,10.), rng.range(-5.,8.), i * 3));
        }
        let p = project(&parts);
        let world = StaticScene::new(&p).unwrap();
        let geo = crate::engine::runtime::scenery(&p).unwrap();
        assert_eq!(world.indices, geo.idx);
        assert_eq!(world.triangles(), 57 * 12);
        for i in 0..300 {
            let eye = v(rng.range(-12., 12.), -11., rng.range(0.25, 8.));
            let direction = match i % 9 {
                0 => Y, 1 => -Z, 2 => X,
                _ => (v(rng.range(-9.,9.), 6., rng.range(-3.,5.)) - eye).norm(),
            };
            let ray = Ray { eye, direction, limit: rng.range(0.1, 40.) };
            let mut flat: Option<(usize, f32)> = None;
            for (n, tri) in geo.idx.chunks_exact(3).enumerate() {
                if (12..24).contains(&n) { continue; } // Skip only the target's own geometry.
                let at = |j: usize| geo.verts[tri[j] as usize].p;
                if let Some(d) = ray.triangle(at(0), at(1), at(2)) {
                    if flat.is_none_or(|(_, old)| d < old) { flat = Some((n, d)); }
                }
            }
            assert_eq!(world.nearest(ray, 0).map(|h| (h.triangle, h.distance)), flat);
        }
    }

    #[test]
    fn own_mesh_is_ignored_and_nearest_blocker_wins_even_if_drawn_last() {
        let target = "part target box FFFFFF 0 2 0 2 2 2 0 none";
        let cam = Camera::look(v(0., -8., 1.), v(0., 2., 1.), 1., 16./9.);
        for blocked in [false, true] {
            let parts = if blocked { format!("{target}\npart far box FFAACC 0 -1 0 2 1 2 0 none\npart near box CCAAFF 0 -5 0 2 1 2 0 none") }
                        else { target.into() };
            let p = project(&parts);
            let world = StaticScene::new(&p).unwrap();
            let run = Run::new(&p.scene);
            let sample = Target::new(&p, "target").unwrap().sample(&world, &run.sim, cam).unwrap();
            assert!(sample.in_frame);
            assert_eq!(sample.screen, Some([800.,450.]));
            assert_eq!(sample.hit.is_some(), blocked);
            if let Some(h) = sample.hit {
                assert_eq!(origin(&p.scene, h.source), ("part", Some("near"), 7));
                assert!((h.distance-2.5).abs() < 1e-5 && (sample.distance-10.).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn local_animation_and_native_pivots_match_emitted_vertices() {
        let mut p = project("asset wedge project/A.uasset\nuepart target wedge FFCCAA 100 200 300 0 90 0 -1 2 1\ntrack target x once linear 0:0 2:4\ntrack target pitch once linear 0:0 2:30");
        p.assets.meshes.push(Mesh {
            points: vec![[10.,20.,30.],[40.,20.,30.],[40.,60.,80.],[10.,60.,80.]],
            index: vec![0,1,2,3], triangles: vec![[0,1,2],[0,2,3]], normals: vec![[0.,0.,1.];4],
            uv: vec![[0.,0.];4], slots: vec![],
        });
        let world = StaticScene::new(&p).unwrap();
        let target = Target::new(&p,"target").unwrap();
        for tick in [0, 60, 120] {
            let sim = pilot::replay(&p.scene, &p.tape[..tick]).sim;
            let cam = Camera::follow(&p.scene, &sim, 16./9.);
            let sample = target.sample(&world, &sim, cam).unwrap();
            let mut geo = Geo::default();
            architecture::parts(&mut geo, &p.scene, &p.assets, Some(&sim), sim.time());
            let center = geo.verts.iter().fold(O, |sum, v| sum + v.p) / 4.;
            assert!(center.dist(sample.center) < 1e-5);
        }
    }

    #[test]
    fn behind_camera_and_clipped_targets_are_out_of_frame() {
        let p = project("part target box FFFFFF 0 2 0 2 2 2 0 none");
        let target = Target::new(&p, "target").unwrap();
        let world = StaticScene::new(&p).unwrap();
        let run = Run::new(&p.scene);
        let center = v(0.,2.,1.);
        for eye in [center + Y, center - Y * 0.05, center - Y * 642., center - Y + X * 22.] {
            let cam = Camera::look(eye, eye+Y, 1., 16./9.);
            assert!(!target.sample(&world, &run.sim, cam).unwrap().in_frame);
        }
        assert!(target.sample(&world, &run.sim, Camera::look(center,center+Y,1.,1.)).is_err());
    }
}
