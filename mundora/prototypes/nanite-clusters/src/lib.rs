//! Nanite-style cluster hierarchy builder (prototype, std only).
//!
//! Pipeline, mirroring the structure of UE5 Nanite's import-time build
//! (parameters learned from the reference, code written from scratch):
//!
//! 1. **Cluster cutting** — the input mesh is cut into clusters of at most
//!    [`BuildConfig::max_triangles_per_cluster`] triangles (128 by default,
//!    same as Nanite) by greedy adjacency growth: BFS over the triangle
//!    adjacency graph, seeded in Morton order so patches stay spatially
//!    compact and connected.
//! 2. **Grouped simplification** — neighbouring clusters are grouped
//!    (target 16, always within 8..=32 except for the final small level),
//!    each group is simplified to roughly half its triangle count, and the
//!    simplified group mesh is re-cut into ≤128-triangle parent clusters.
//!    Vertices on the group boundary (shared with a neighbouring group, or
//!    on an open / non-manifold edge) are **locked**: they keep their exact
//!    position and identity, so neighbouring groups still share the same
//!    boundary polyline after simplification — this is what keeps the LOD
//!    transition crack-free at group borders. Simplification itself is
//!    vertex clustering with an adaptively searched cell size (see README
//!    for why not QEM edge collapse yet).
//! 3. **Hierarchy DAG** — repeat until a single root cluster remains.
//!    Parent clusters of one group all reference the whole group as their
//!    children, so the hierarchy is a DAG, not a tree.
//! 4. **Error-driven cut** — every cluster stores `error` (geometric error
//!    of this cluster vs. the original mesh) and `parent_error` (error of
//!    the group it was simplified into; `f32::INFINITY` for roots).
//!    A cluster is selected iff
//!    `projected(error) <= threshold < projected(parent_error)`.
//!    Because all clusters of a group share one `parent_error` and the
//!    parent clusters carry exactly that value as their `error`, this
//!    per-cluster test yields a consistent, hole-free cut without any
//!    tree traversal — and it is exactly the test a GPU compute shader
//!    would run per cluster. Tree descent would double-select children
//!    shared by several parent clusters of the same group.

pub mod gen;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

pub type ClusterId = u32;

/// Input triangle mesh: positions + indexed triangles.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn new(vertices: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>) -> Self {
        Self {
            vertices,
            triangles,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundingSphere {
    pub center: [f32; 3],
    pub radius: f32,
}

/// One cluster in the hierarchy DAG.
#[derive(Clone, Debug)]
pub struct Cluster {
    pub id: ClusterId,
    /// 0 = leaf level (original mesh), increasing towards the root.
    pub level: u32,
    /// Local vertex positions (deduplicated within the cluster).
    pub vertices: Vec<[f32; 3]>,
    /// Global vertex-pool ids parallel to `vertices`. Leaf clusters keep the
    /// input mesh indices; locked boundary vertices keep their identity
    /// across levels, merged interior vertices get fresh ids. This is what
    /// lets boundary detection work between clusters of different groups.
    pub vertex_ids: Vec<u32>,
    /// Triangles indexing into `vertices`.
    pub triangles: Vec<[u32; 3]>,
    pub bounds: BoundingSphere,
    /// Sphere over which `error` applies: the whole simplified group area,
    /// not just this cluster's patch. Evaluating `error` and a child's
    /// `parent_error` over the *same* sphere is what makes the cut rule
    /// exactly complementary (no overlap, no hole); using each cluster's
    /// own bounds breaks that, because a nearer child would project the
    /// shared group error larger than its parent does.
    pub error_bounds: BoundingSphere,
    /// Sphere over which `parent_error` applies (the group this cluster
    /// was simplified into). Equals every parent cluster's `error_bounds`.
    pub parent_error_bounds: BoundingSphere,
    /// Geometric error vs. the original mesh (world units). 0 at leaves,
    /// monotonically increasing towards the root.
    pub error: f32,
    /// Error of the group this cluster was simplified into.
    /// `f32::INFINITY` for root clusters. Always `> error` otherwise.
    pub parent_error: f32,
    /// Child clusters (the group this cluster was simplified from).
    /// Empty for leaves. Sibling parent clusters share the same children.
    pub children: Vec<ClusterId>,
    /// Parent clusters that reference this cluster as a child.
    pub parents: Vec<ClusterId>,
}

impl Cluster {
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
    pub fn is_root(&self) -> bool {
        self.parent_error.is_infinite()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BuildConfig {
    /// Max triangles per cluster. Nanite uses 128.
    pub max_triangles_per_cluster: usize,
    /// Target clusters per simplification group (clamped to 2..=32;
    /// the last level may form a smaller group). Nanite groups ~8-32.
    pub group_target: usize,
    /// Fraction of triangles to keep per simplification step (~0.5).
    pub simplify_ratio: f32,
    pub max_levels: u32,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            max_triangles_per_cluster: 128,
            group_target: 16,
            simplify_ratio: 0.5,
            max_levels: 64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    EmptyMesh,
    IndexOutOfBounds { triangle: usize, index: u32 },
    NonFiniteVertex { vertex: usize },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::EmptyMesh => write!(f, "mesh has no triangles"),
            BuildError::IndexOutOfBounds { triangle, index } => {
                write!(f, "triangle {triangle} references missing vertex {index}")
            }
            BuildError::NonFiniteVertex { vertex } => {
                write!(f, "vertex {vertex} is not finite")
            }
        }
    }
}

impl std::error::Error for BuildError {}

#[derive(Clone, Copy, Debug)]
pub struct LevelStats {
    pub level: u32,
    pub cluster_count: usize,
    pub triangle_count: usize,
    pub max_error: f32,
    pub min_cluster_triangles: usize,
    pub max_cluster_triangles: usize,
}

/// Result of a cut selection: the clusters to draw for one viewpoint.
#[derive(Clone, Debug)]
pub struct Cut {
    pub cluster_ids: Vec<ClusterId>,
    pub triangle_count: usize,
}

#[derive(Clone, Debug)]
pub struct ClusterHierarchy {
    pub clusters: Vec<Cluster>,
    pub levels: Vec<LevelStats>,
    /// Clusters of the top level (usually exactly one).
    pub root_ids: Vec<ClusterId>,
    pub leaf_triangle_count: usize,
}

// ---------------------------------------------------------------------------
// Small vec helpers (std only, no glam)
// ---------------------------------------------------------------------------

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    dot(sub(a, b), sub(a, b)).sqrt()
}
fn centroid3(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    [
        (a[0] + b[0] + c[0]) / 3.0,
        (a[1] + b[1] + c[1]) / 3.0,
        (a[2] + b[2] + c[2]) / 3.0,
    ]
}

fn bounding_sphere(points: &[[f32; 3]]) -> BoundingSphere {
    if points.is_empty() {
        return BoundingSphere {
            center: [0.0; 3],
            radius: 0.0,
        };
    }
    let mut lo = points[0];
    let mut hi = points[0];
    for p in points {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let center = [
        (lo[0] + hi[0]) * 0.5,
        (lo[1] + hi[1]) * 0.5,
        (lo[2] + hi[2]) * 0.5,
    ];
    let radius = points.iter().map(|p| dist(*p, center)).fold(0.0, f32::max);
    BoundingSphere { center, radius }
}

/// 30-bit Morton code of a point normalized into [lo, hi].
fn morton_code(p: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> u32 {
    fn part1by2(mut x: u32) -> u32 {
        x &= 0x3ff;
        x = (x | (x << 16)) & 0x0300_00ff;
        x = (x | (x << 8)) & 0x0300_f00f;
        x = (x | (x << 4)) & 0x030c_30c3;
        x = (x | (x << 2)) & 0x0924_9249;
        x
    }
    let mut q = [0u32; 3];
    for i in 0..3 {
        let extent = hi[i] - lo[i];
        let t = if extent > 0.0 {
            ((p[i] - lo[i]) / extent).clamp(0.0, 1.0)
        } else {
            0.0
        };
        q[i] = (t * 1023.0) as u32;
    }
    part1by2(q[0]) | (part1by2(q[1]) << 1) | (part1by2(q[2]) << 2)
}

fn edge_key(a: u32, b: u32) -> (u32, u32) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

// ---------------------------------------------------------------------------
// Cluster cutting: adjacency BFS, Morton-seeded
// ---------------------------------------------------------------------------

/// Partition `tris` (global vertex ids) into connected patches of at most
/// `max_tris` triangles. Connectivity is preferred; if a connected component
/// runs out before the patch is full, the patch is topped up from the next
/// Morton-ordered unassigned triangle so clusters stay full except the last.
fn partition_triangles(
    tris: &[[u32; 3]],
    positions: &[[f32; 3]],
    max_tris: usize,
) -> Vec<Vec<usize>> {
    let n = tris.len();
    if n == 0 {
        return Vec::new();
    }
    if n <= max_tris {
        return vec![(0..n).collect()];
    }
    // Balance cluster sizes: 900 tris at cap 128 become 8 clusters of ~113,
    // not 7 full clusters plus a 4-triangle runt.
    let cluster_count = n.div_ceil(max_tris);
    let max_tris = n.div_ceil(cluster_count);

    // Edge -> incident triangles.
    let mut edge_map: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (ti, tri) in tris.iter().enumerate() {
        for e in 0..3 {
            let a = tri[e];
            let b = tri[(e + 1) % 3];
            if a != b {
                edge_map.entry(edge_key(a, b)).or_default().push(ti);
            }
        }
    }

    // Morton order of triangle centroids for seeding / neighbour ordering.
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    let centroids: Vec<[f32; 3]> = tris
        .iter()
        .map(|t| {
            centroid3(
                positions[t[0] as usize],
                positions[t[1] as usize],
                positions[t[2] as usize],
            )
        })
        .collect();
    for c in &centroids {
        for i in 0..3 {
            lo[i] = lo[i].min(c[i]);
            hi[i] = hi[i].max(c[i]);
        }
    }
    let codes: Vec<u32> = centroids.iter().map(|c| morton_code(*c, lo, hi)).collect();
    let mut seed_order: Vec<usize> = (0..n).collect();
    seed_order.sort_by_key(|&i| codes[i]);
    let mut order_pos = vec![0usize; n];
    for (pos, &ti) in seed_order.iter().enumerate() {
        order_pos[ti] = pos;
    }

    let mut assigned = vec![false; n];
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    let mut seed_ptr = 0usize;

    let next_seed = |assigned: &[bool], seed_ptr: &mut usize| -> Option<usize> {
        while *seed_ptr < n {
            let cand = seed_order[*seed_ptr];
            *seed_ptr += 1;
            if !assigned[cand] {
                return Some(cand);
            }
        }
        None
    };

    while let Some(seed) = next_seed(&assigned, &mut seed_ptr) {
        let mut cluster: Vec<usize> = Vec::with_capacity(max_tris);
        let mut queue: VecDeque<usize> = VecDeque::new();
        assigned[seed] = true;
        queue.push_back(seed);

        while cluster.len() < max_tris {
            let Some(ti) = queue.pop_front() else {
                // Component exhausted: top up from next Morton seed.
                match next_seed(&assigned, &mut seed_ptr) {
                    Some(extra) => {
                        assigned[extra] = true;
                        queue.push_back(extra);
                        continue;
                    }
                    None => break,
                }
            };
            cluster.push(ti);
            if cluster.len() >= max_tris {
                break;
            }
            // Enqueue unassigned neighbours, Morton-ordered for compactness.
            let mut neighbours: Vec<usize> = Vec::new();
            let tri = tris[ti];
            for e in 0..3 {
                let a = tri[e];
                let b = tri[(e + 1) % 3];
                if a == b {
                    continue;
                }
                if let Some(incident) = edge_map.get(&edge_key(a, b)) {
                    for &other in incident {
                        if other != ti && !assigned[other] && !neighbours.contains(&other) {
                            neighbours.push(other);
                        }
                    }
                }
            }
            neighbours.sort_by_key(|&i| (codes[i], i));
            for nb in neighbours {
                if !assigned[nb] {
                    assigned[nb] = true;
                    queue.push_back(nb);
                }
            }
        }
        // Triangles enqueued but not taken (cluster filled up) must be
        // released so the next cluster can claim them; rewind the seed
        // pointer so a released triangle can seed a later cluster.
        for ti in queue {
            assigned[ti] = false;
            seed_ptr = seed_ptr.min(order_pos[ti]);
        }
        clusters.push(cluster);
    }
    clusters
}

// ---------------------------------------------------------------------------
// Grouping neighbouring clusters
// ---------------------------------------------------------------------------

/// Group level-local cluster indices into spatially neighbouring groups.
/// `cluster_adj` is edge-adjacency between clusters, `centers` their bounds
/// centers (used to top up a group from the nearest cluster when the
/// connected component runs out).
fn group_clusters(
    count: usize,
    cluster_adj: &[Vec<usize>],
    centers: &[[f32; 3]],
    group_target: usize,
) -> Vec<Vec<usize>> {
    let mut grouped = vec![false; count];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut remaining = count;

    while remaining > 0 {
        // Keep groups near the target and never leave a 1-cluster remainder:
        // a remainder of 17..=32 is split into two balanced groups.
        let target = if remaining <= group_target {
            remaining
        } else if remaining <= group_target * 2 {
            remaining.div_ceil(2)
        } else {
            group_target
        };

        let seed = (0..count).find(|&i| !grouped[i]).expect("remaining > 0");
        let mut group: Vec<usize> = Vec::with_capacity(target);
        let mut queue: VecDeque<usize> = VecDeque::new();
        grouped[seed] = true;
        queue.push_back(seed);

        while group.len() < target {
            let Some(ci) = queue.pop_front() else {
                // Component exhausted: take nearest ungrouped cluster.
                let anchor = centers[*group.last().unwrap_or(&seed)];
                let nearest = (0..count)
                    .filter(|&i| !grouped[i])
                    .min_by(|&a, &b| {
                        dist(centers[a], anchor)
                            .partial_cmp(&dist(centers[b], anchor))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                match nearest {
                    Some(extra) => {
                        grouped[extra] = true;
                        queue.push_back(extra);
                        continue;
                    }
                    None => break,
                }
            };
            group.push(ci);
            if group.len() >= target {
                break;
            }
            for &nb in &cluster_adj[ci] {
                if !grouped[nb] {
                    grouped[nb] = true;
                    queue.push_back(nb);
                }
            }
        }
        for ci in queue {
            grouped[ci] = false;
        }
        remaining -= group.len();
        groups.push(group);
    }
    groups
}

// ---------------------------------------------------------------------------
// Vertex-clustering simplification of one group
// ---------------------------------------------------------------------------

#[derive(PartialEq, Eq, Hash)]
enum RepKey {
    /// Boundary-locked vertex: never merged, keeps id and position.
    Locked(u32),
    Cell(i64, i64, i64),
}

struct Simplified {
    /// Triangles over representative indices.
    triangles: Vec<[u32; 3]>,
    /// Representative positions, parallel to the indices above.
    rep_positions: Vec<[f32; 3]>,
    /// For each representative: (source vertex count, first source id).
    /// Count 1 representatives keep their original vertex id.
    rep_sources: Vec<(usize, u32)>,
    /// Max distance any original vertex moved to its representative.
    displacement: f32,
}

fn simplify_once(
    tris: &[[u32; 3]],
    positions: &[[f32; 3]],
    locked: &HashSet<u32>,
    cell_size: f32,
    bbox_lo: [f32; 3],
) -> Simplified {
    // Unique source vertices.
    let mut unique: Vec<u32> = Vec::new();
    let mut seen: HashSet<u32> = HashSet::new();
    for tri in tris {
        for &v in tri {
            if seen.insert(v) {
                unique.push(v);
            }
        }
    }

    // Assign each source vertex to a representative cell.
    let mut rep_index: HashMap<RepKey, usize> = HashMap::new();
    let mut rep_sum: Vec<[f32; 3]> = Vec::new();
    let mut rep_sources: Vec<(usize, u32)> = Vec::new();
    let mut vertex_rep: HashMap<u32, u32> = HashMap::new();

    for &v in &unique {
        let p = positions[v as usize];
        let key = if locked.contains(&v) {
            RepKey::Locked(v)
        } else {
            RepKey::Cell(
                ((p[0] - bbox_lo[0]) / cell_size).floor() as i64,
                ((p[1] - bbox_lo[1]) / cell_size).floor() as i64,
                ((p[2] - bbox_lo[2]) / cell_size).floor() as i64,
            )
        };
        let idx = *rep_index.entry(key).or_insert_with(|| {
            rep_sum.push([0.0; 3]);
            rep_sources.push((0, v));
            rep_sum.len() - 1
        });
        rep_sum[idx][0] += p[0];
        rep_sum[idx][1] += p[1];
        rep_sum[idx][2] += p[2];
        rep_sources[idx].0 += 1;
        vertex_rep.insert(v, idx as u32);
    }

    // Representative position: the source vertex nearest the cell centroid
    // (medoid), not the centroid itself. Centroids of a curved patch sit
    // inside the surface and shrink the mesh a little more every level;
    // a medoid stays on the original surface.
    let centroids: Vec<[f32; 3]> = rep_sum
        .iter()
        .zip(&rep_sources)
        .map(|(sum, (count, _))| {
            let inv = 1.0 / *count as f32;
            [sum[0] * inv, sum[1] * inv, sum[2] * inv]
        })
        .collect();
    let mut rep_positions = centroids.clone();
    let mut rep_best = vec![f32::INFINITY; centroids.len()];
    for &v in &unique {
        let ri = vertex_rep[&v] as usize;
        let d = dist(positions[v as usize], centroids[ri]);
        if d < rep_best[ri] {
            rep_best[ri] = d;
            rep_positions[ri] = positions[v as usize];
        }
    }

    let displacement = unique
        .iter()
        .map(|&v| {
            dist(
                positions[v as usize],
                rep_positions[vertex_rep[&v] as usize],
            )
        })
        .fold(0.0, f32::max);

    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut seen_tris: HashSet<[u32; 3]> = HashSet::new();
    for tri in tris {
        let t = [
            vertex_rep[&tri[0]],
            vertex_rep[&tri[1]],
            vertex_rep[&tri[2]],
        ];
        if t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
            continue; // collapsed to an edge/point
        }
        let mut key = t;
        key.sort_unstable();
        if seen_tris.insert(key) {
            triangles.push(t);
        }
    }

    Simplified {
        triangles,
        rep_positions,
        rep_sources,
        displacement,
    }
}

/// Simplify a group to about `ratio` of its triangles by searching the
/// vertex-clustering cell size. Returns `None` if no cell size strictly
/// reduces the triangle count (pathological group; caller stops the
/// hierarchy there instead of looping forever).
fn simplify_group(
    tris: &[[u32; 3]],
    positions: &[[f32; 3]],
    locked: &HashSet<u32>,
    ratio: f32,
) -> Option<Simplified> {
    if tris.len() < 2 {
        return None;
    }
    let target = ((tris.len() as f32 * ratio).ceil() as usize).clamp(1, tris.len() - 1);

    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for tri in tris {
        for &v in tri {
            let p = positions[v as usize];
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    let diag = dist(lo, hi).max(1e-12);

    // Try with boundary locking first; if locking alone prevents any
    // reduction (e.g. a group that is all boundary), retry unlocked so the
    // hierarchy still terminates — cracks at that border are preferable to
    // no LOD at all, and the case is rare for closed meshes.
    let mut fallback: Option<Simplified> = None;
    for attempt_locked in [locked.clone(), HashSet::new()] {
        let mut best: Option<(f32, Simplified)> = None;
        // Cell sizes diag / 2^(k/2), k = 0..=28 (half-octave steps so the
        // triangle count does not jump over the target in one step).
        for k in 0..=28u32 {
            let cell = diag / 2.0f32.powf(k as f32 * 0.5);
            let cand = simplify_once(tris, positions, &attempt_locked, cell, lo);
            let count = cand.triangles.len();
            if count == 0 || count >= tris.len() {
                continue;
            }
            let mut score = (count as f32 - target as f32).abs() / target as f32;
            if count > target {
                score += 0.05; // slight preference for at/under target
            }
            // Reject degenerate wins: a huge cell that technically reduces
            // the count by merging across the whole group has enormous
            // displacement and must lose to a sane cell (or to the
            // unlocked retry below).
            score += cand.displacement / diag;
            if best.as_ref().map_or(true, |(s, _)| score < *s) {
                best = Some((score, cand));
            }
        }
        if let Some((score, simplified)) = best {
            if score < 0.6 {
                return Some(simplified);
            }
            // Poor locked result: keep it as a fallback but try unlocked.
            if attempt_locked.is_empty() {
                return Some(simplified);
            }
            fallback = Some(simplified);
        }
    }
    fallback
}

/// Distance from point `p` to triangle `a,b,c` (standard closest-point).
fn point_triangle_distance(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    fn closest_on_segment(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        let ab = sub(b, a);
        let denom = dot(ab, ab);
        let t = if denom > 0.0 {
            (dot(sub(p, a), ab) / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t]
    }
    // Project onto the triangle plane; if the projection is inside
    // (barycentric test), that is the closest point, else check edges.
    let ab = sub(b, a);
    let ac = sub(c, a);
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let n_len = dot(n, n).sqrt();
    if n_len > 0.0 {
        let unit = [n[0] / n_len, n[1] / n_len, n[2] / n_len];
        let signed = dot(sub(p, a), unit);
        let proj = [
            p[0] - unit[0] * signed,
            p[1] - unit[1] * signed,
            p[2] - unit[2] * signed,
        ];
        // Barycentric coordinates of proj.
        let v0 = ab;
        let v1 = ac;
        let v2 = sub(proj, a);
        let d00 = dot(v0, v0);
        let d01 = dot(v0, v1);
        let d11 = dot(v1, v1);
        let d20 = dot(v2, v0);
        let d21 = dot(v2, v1);
        let denom = d00 * d11 - d01 * d01;
        if denom.abs() > 1e-20 {
            let v = (d11 * d20 - d01 * d21) / denom;
            let w = (d00 * d21 - d01 * d20) / denom;
            if v >= -1e-6 && w >= -1e-6 && v + w <= 1.0 + 1e-6 {
                return signed.abs();
            }
        }
    }
    let d1 = dist(p, closest_on_segment(p, a, b));
    let d2 = dist(p, closest_on_segment(p, b, c));
    let d3 = dist(p, closest_on_segment(p, c, a));
    d1.min(d2).min(d3)
}

/// Sampled one-sided Hausdorff estimate: max distance from sampled source
/// vertices to the simplified surface. This measures how far the surface
/// actually moved, unlike raw vertex displacement which also counts
/// tangential sliding along the surface and wildly overestimates error
/// on curved meshes.
fn sampled_surface_error(
    source_tris: &[[u32; 3]],
    positions: &[[f32; 3]],
    simplified: &Simplified,
) -> f32 {
    let mut unique: Vec<u32> = Vec::new();
    let mut seen: HashSet<u32> = HashSet::new();
    for tri in source_tris {
        for &v in tri {
            if seen.insert(v) {
                unique.push(v);
            }
        }
    }
    let stride = (unique.len() / 256).max(1);
    // Simplified triangle AABBs for a cheap lower-bound reject.
    let tri_bounds: Vec<([f32; 3], [f32; 3])> = simplified
        .triangles
        .iter()
        .map(|t| {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for &ri in t {
                let p = simplified.rep_positions[ri as usize];
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
            (lo, hi)
        })
        .collect();

    let mut worst = 0.0f32;
    for &v in unique.iter().step_by(stride) {
        let p = positions[v as usize];
        let mut best = f32::INFINITY;
        for (t, (lo, hi)) in simplified.triangles.iter().zip(&tri_bounds) {
            // AABB distance lower bound.
            let mut lb2 = 0.0f32;
            for i in 0..3 {
                let d = if p[i] < lo[i] {
                    lo[i] - p[i]
                } else if p[i] > hi[i] {
                    p[i] - hi[i]
                } else {
                    0.0
                };
                lb2 += d * d;
            }
            if lb2 >= best * best {
                continue;
            }
            let d = point_triangle_distance(
                p,
                simplified.rep_positions[t[0] as usize],
                simplified.rep_positions[t[1] as usize],
                simplified.rep_positions[t[2] as usize],
            );
            if d < best {
                best = d;
            }
        }
        if best.is_finite() {
            worst = worst.max(best);
        }
    }
    worst
}

// ---------------------------------------------------------------------------
// Hierarchy construction
// ---------------------------------------------------------------------------

/// A chunk of triangles at the next level that share children + error:
/// one simplified group (or the whole input mesh at the leaf level).
struct Segment {
    tris: Vec<[u32; 3]>,
    children: Vec<ClusterId>,
    error: f32,
    /// Group-area sphere the segment's error applies over; inherited by
    /// every cluster cut from this segment as `error_bounds`.
    error_bounds: BoundingSphere,
}

impl ClusterHierarchy {
    pub fn build(mesh: &Mesh, config: &BuildConfig) -> Result<Self, BuildError> {
        if mesh.triangles.is_empty() {
            return Err(BuildError::EmptyMesh);
        }
        for (i, v) in mesh.vertices.iter().enumerate() {
            if !v.iter().all(|c| c.is_finite()) {
                return Err(BuildError::NonFiniteVertex { vertex: i });
            }
        }
        for (ti, tri) in mesh.triangles.iter().enumerate() {
            for &idx in tri {
                if idx as usize >= mesh.vertices.len() {
                    return Err(BuildError::IndexOutOfBounds {
                        triangle: ti,
                        index: idx,
                    });
                }
            }
        }

        let max_tris = config.max_triangles_per_cluster.max(1);
        let group_target = config.group_target.clamp(2, 32);
        let ratio = config.simplify_ratio.clamp(0.05, 0.95);

        // Global vertex pool: input vertices first, merged representatives
        // appended as levels are built. Ids are stable across levels.
        let mut positions: Vec<[f32; 3]> = mesh.vertices.clone();
        let mut clusters: Vec<Cluster> = Vec::new();
        let mut levels: Vec<LevelStats> = Vec::new();

        let mut segments = vec![Segment {
            tris: mesh.triangles.clone(),
            children: Vec::new(),
            error: 0.0,
            error_bounds: bounding_sphere(&mesh.vertices),
        }];
        let leaf_triangle_count = mesh.triangles.len();
        let mut root_ids: Vec<ClusterId> = Vec::new();

        for level in 0..=config.max_levels {
            // --- Cut this level's segments into clusters -------------------
            let level_start = clusters.len();
            // Per level-triangle bookkeeping for grouping / boundary tests.
            let mut level_tris: Vec<[u32; 3]> = Vec::new();
            let mut tri_cluster: Vec<usize> = Vec::new(); // level-local index

            for segment in &segments {
                let parts = partition_triangles(&segment.tris, &positions, max_tris);
                for part in parts {
                    let id = clusters.len() as ClusterId;
                    let local_idx = clusters.len() - level_start;

                    // Local vertex remap.
                    let mut local_of: HashMap<u32, u32> = HashMap::new();
                    let mut vertices: Vec<[f32; 3]> = Vec::new();
                    let mut vertex_ids: Vec<u32> = Vec::new();
                    let mut triangles: Vec<[u32; 3]> = Vec::with_capacity(part.len());
                    for &ti in &part {
                        let tri = segment.tris[ti];
                        let mut local_tri = [0u32; 3];
                        for (slot, &gid) in tri.iter().enumerate() {
                            local_tri[slot] = *local_of.entry(gid).or_insert_with(|| {
                                vertices.push(positions[gid as usize]);
                                vertex_ids.push(gid);
                                (vertices.len() - 1) as u32
                            });
                        }
                        triangles.push(local_tri);
                        level_tris.push(tri);
                        tri_cluster.push(local_idx);
                    }

                    let bounds = bounding_sphere(&vertices);
                    for &child in &segment.children {
                        clusters[child as usize].parents.push(id);
                    }
                    let error_bounds = if level == 0 {
                        bounds
                    } else {
                        segment.error_bounds
                    };
                    clusters.push(Cluster {
                        id,
                        level,
                        vertices,
                        vertex_ids,
                        triangles,
                        bounds,
                        error_bounds,
                        parent_error_bounds: bounds,
                        error: segment.error,
                        parent_error: f32::INFINITY, // patched below if grouped
                        children: segment.children.clone(),
                        parents: Vec::new(),
                    });
                }
            }

            let level_cluster_count = clusters.len() - level_start;
            let level_tri_count = level_tris.len();
            levels.push(LevelStats {
                level,
                cluster_count: level_cluster_count,
                triangle_count: level_tri_count,
                max_error: clusters[level_start..]
                    .iter()
                    .map(|c| c.error)
                    .fold(0.0, f32::max),
                min_cluster_triangles: clusters[level_start..]
                    .iter()
                    .map(|c| c.triangle_count())
                    .min()
                    .unwrap_or(0),
                max_cluster_triangles: clusters[level_start..]
                    .iter()
                    .map(|c| c.triangle_count())
                    .max()
                    .unwrap_or(0),
            });

            let finish = |clusters: &mut Vec<Cluster>| -> Vec<ClusterId> {
                // Current level becomes the root level (forest if > 1).
                (level_start..clusters.len())
                    .map(|i| {
                        clusters[i].parent_error = f32::INFINITY;
                        i as ClusterId
                    })
                    .collect()
            };

            if level_cluster_count == 1 || level == config.max_levels {
                root_ids = finish(&mut clusters);
                break;
            }

            // Whole level fits in one cluster but was split by connectivity:
            // merge without simplification into a single root next level.
            if level_tri_count <= max_tris {
                let child_max = clusters[level_start..]
                    .iter()
                    .map(|c| c.error)
                    .fold(0.0, f32::max);
                let group_error = child_max + 1e-6 + child_max * 1e-4;
                let children: Vec<ClusterId> = (level_start..clusters.len())
                    .map(|i| i as ClusterId)
                    .collect();
                let group_bounds = bounding_sphere(
                    &level_tris
                        .iter()
                        .flat_map(|t| t.iter().map(|&v| positions[v as usize]))
                        .collect::<Vec<_>>(),
                );
                for &child in &children {
                    clusters[child as usize].parent_error = group_error;
                    clusters[child as usize].parent_error_bounds = group_bounds;
                }
                segments = vec![Segment {
                    tris: level_tris,
                    children,
                    error: group_error,
                    error_bounds: group_bounds,
                }];
                continue;
            }

            // --- Group neighbouring clusters -------------------------------
            // Edge -> incident (triangle, cluster) for adjacency + boundary.
            let mut edge_incidents: HashMap<(u32, u32), Vec<(usize, usize)>> = HashMap::new();
            for (ti, tri) in level_tris.iter().enumerate() {
                for e in 0..3 {
                    let a = tri[e];
                    let b = tri[(e + 1) % 3];
                    if a != b {
                        edge_incidents
                            .entry(edge_key(a, b))
                            .or_default()
                            .push((ti, tri_cluster[ti]));
                    }
                }
            }
            let mut cluster_adj: Vec<Vec<usize>> = vec![Vec::new(); level_cluster_count];
            for incidents in edge_incidents.values() {
                for &(_, ca) in incidents {
                    for &(_, cb) in incidents {
                        if ca != cb && !cluster_adj[ca].contains(&cb) {
                            cluster_adj[ca].push(cb);
                        }
                    }
                }
            }
            // Deterministic grouping regardless of HashMap iteration order.
            for adj in &mut cluster_adj {
                adj.sort_unstable();
            }
            let centers: Vec<[f32; 3]> = clusters[level_start..]
                .iter()
                .map(|c| c.bounds.center)
                .collect();
            let groups = group_clusters(level_cluster_count, &cluster_adj, &centers, group_target);

            // Triangle indices per level-local cluster.
            let mut cluster_tris: Vec<Vec<usize>> = vec![Vec::new(); level_cluster_count];
            for (ti, &ci) in tri_cluster.iter().enumerate() {
                cluster_tris[ci].push(ti);
            }

            // --- Simplify each group into the next level's segments --------
            let mut next_segments: Vec<Segment> = Vec::with_capacity(groups.len());
            let mut failed = false;
            for group in &groups {
                let in_group: HashSet<usize> = group.iter().copied().collect();
                let group_tris: Vec<[u32; 3]> = group
                    .iter()
                    .flat_map(|&ci| cluster_tris[ci].iter().map(|&ti| level_tris[ti]))
                    .collect();

                // Lock vertices on edges that leave the group or are
                // open / non-manifold.
                let mut locked: HashSet<u32> = HashSet::new();
                for ((a, b), incidents) in &edge_incidents {
                    let touches_group = incidents.iter().any(|&(_, ci)| in_group.contains(&ci));
                    if !touches_group {
                        continue;
                    }
                    let leaves_group = incidents.iter().any(|&(_, ci)| !in_group.contains(&ci));
                    // Open / non-manifold edges are locked only at the leaf
                    // level, where they are true mesh boundaries. At upper
                    // levels most open edges are simplification artefacts;
                    // locking them freezes nearly every vertex and stalls
                    // further simplification.
                    let open_edge = level == 0 && incidents.len() != 2;
                    if leaves_group || open_edge {
                        locked.insert(*a);
                        locked.insert(*b);
                    }
                }

                let Some(simplified) =
                    simplify_group(&group_tris, &positions, &locked, ratio)
                else {
                    failed = true;
                    break;
                };

                // Materialize representatives into the global vertex pool.
                // Single-source reps (incl. all locked vertices) keep their
                // original id; merged reps get a fresh id.
                let mut rep_global: Vec<u32> = Vec::with_capacity(simplified.rep_positions.len());
                for (pos, &(count, first_id)) in simplified
                    .rep_positions
                    .iter()
                    .zip(&simplified.rep_sources)
                {
                    if count == 1 {
                        rep_global.push(first_id);
                    } else {
                        positions.push(*pos);
                        rep_global.push((positions.len() - 1) as u32);
                    }
                }
                let parent_tris: Vec<[u32; 3]> = simplified
                    .triangles
                    .iter()
                    .map(|t| {
                        [
                            rep_global[t[0] as usize],
                            rep_global[t[1] as usize],
                            rep_global[t[2] as usize],
                        ]
                    })
                    .collect();

                let children: Vec<ClusterId> =
                    group.iter().map(|&ci| (level_start + ci) as ClusterId).collect();
                let child_max = children
                    .iter()
                    .map(|&id| clusters[id as usize].error)
                    .fold(0.0, f32::max);
                // Accumulated error: max of child error and this step's
                // sampled surface deviation (summing would double-count
                // maxima at unrelated locations and overestimate badly).
                // The epsilon bump keeps parent_error strictly
                // greater than every child error, which the cut rule needs
                // to never leave a hole at exact-threshold viewpoints.
                let surface_error =
                    sampled_surface_error(&group_tris, &positions, &simplified);
                let group_error = child_max
                    .max(surface_error)
                    .max(child_max + 1e-6 + child_max * 1e-4);
                let group_bounds = bounding_sphere(
                    &group_tris
                        .iter()
                        .flat_map(|t| t.iter().map(|&v| positions[v as usize]))
                        .collect::<Vec<_>>(),
                );
                for &child in &children {
                    clusters[child as usize].parent_error = group_error;
                    clusters[child as usize].parent_error_bounds = group_bounds;
                }
                next_segments.push(Segment {
                    tris: parent_tris,
                    children,
                    error: group_error,
                    error_bounds: group_bounds,
                });
            }

            if failed {
                // A group could not be reduced at all: stop here, current
                // level becomes a root forest. Roll back parent_error of
                // groups already processed this level.
                root_ids = finish(&mut clusters);
                break;
            }

            // Safety net: never build a level that does not shrink.
            let next_tri_count: usize = next_segments.iter().map(|s| s.tris.len()).sum();
            if next_tri_count >= level_tri_count {
                root_ids = finish(&mut clusters);
                break;
            }
            segments = next_segments;
        }

        Ok(Self {
            clusters,
            levels,
            root_ids,
            leaf_triangle_count,
        })
    }

    /// Projected size of a world-space error, in pixels.
    ///
    /// `distance_to_center` is camera-to-bounds-center distance; the
    /// effective distance subtracts the bounds radius (nearest point of
    /// the sphere), clamped so a camera inside the sphere yields a huge
    /// projected error and therefore selects the finest clusters.
    pub fn projected_error_px(
        error: f32,
        distance_to_center: f32,
        bounds_radius: f32,
        fov_y_radians: f32,
        screen_height_px: f32,
    ) -> f32 {
        if error <= 0.0 {
            return 0.0;
        }
        if !error.is_finite() {
            return f32::INFINITY;
        }
        let dist = (distance_to_center - bounds_radius).max(1e-4);
        let half_tan = (fov_y_radians * 0.5).tan().max(1e-6);
        error * screen_height_px / (2.0 * dist * half_tan)
    }

    /// Select the cut for a viewpoint with the Nanite-standard 1-pixel
    /// error threshold. `fov_y_radians` is the vertical field of view.
    pub fn cut(&self, camera: [f32; 3], fov_y_radians: f32, screen_height_px: f32) -> Cut {
        self.cut_with_threshold(camera, fov_y_radians, screen_height_px, 1.0)
    }

    /// Select clusters whose projected error is within `threshold_px`
    /// while their parent group's projected error is not. See the crate
    /// docs for why this per-cluster rule gives a consistent DAG cut.
    pub fn cut_with_threshold(
        &self,
        camera: [f32; 3],
        fov_y_radians: f32,
        screen_height_px: f32,
        threshold_px: f32,
    ) -> Cut {
        let mut cluster_ids = Vec::new();
        let mut triangle_count = 0usize;
        for cluster in &self.clusters {
            // Error and parent error are each projected over their own
            // group-area sphere; a parent cluster's `error_bounds` is
            // identical to its children's `parent_error_bounds`, which is
            // what makes the two tests exactly complementary.
            let err_px = Self::projected_error_px(
                cluster.error,
                dist(camera, cluster.error_bounds.center),
                cluster.error_bounds.radius,
                fov_y_radians,
                screen_height_px,
            );
            if err_px > threshold_px {
                continue;
            }
            let parent_px = Self::projected_error_px(
                cluster.parent_error,
                dist(camera, cluster.parent_error_bounds.center),
                cluster.parent_error_bounds.radius,
                fov_y_radians,
                screen_height_px,
            );
            if parent_px > threshold_px {
                triangle_count += cluster.triangle_count();
                cluster_ids.push(cluster.id);
            }
        }
        Cut {
            cluster_ids,
            triangle_count,
        }
    }

    pub fn stats(&self) -> &[LevelStats] {
        &self.levels
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn projected_error_formula() {
        // error 1, dist 10 (radius 0), fov 90deg (tan(45)=1), height 1000
        // => 1 * 1000 / (2 * 10 * 1) = 50 px.
        let px = ClusterHierarchy::projected_error_px(
            1.0,
            10.0,
            0.0,
            std::f32::consts::FRAC_PI_2,
            1000.0,
        );
        assert!((px - 50.0).abs() < 1e-3, "px={px}");
        // Zero error never projects; infinite (root parent) always does.
        assert_eq!(
            ClusterHierarchy::projected_error_px(0.0, 1.0, 0.0, 1.0, 1080.0),
            0.0
        );
        assert!(
            ClusterHierarchy::projected_error_px(f32::INFINITY, 1e6, 0.0, 1.0, 1080.0)
                .is_infinite()
        );
        // Doubling distance halves projected error.
        let near = ClusterHierarchy::projected_error_px(0.1, 5.0, 0.0, 1.0, 1080.0);
        let far = ClusterHierarchy::projected_error_px(0.1, 10.0, 0.0, 1.0, 1080.0);
        assert!((near - 2.0 * far).abs() < 1e-3);
    }

    #[test]
    fn morton_order_is_spatial() {
        let lo = [0.0; 3];
        let hi = [1.0; 3];
        // Origin corner < center < far corner along the diagonal.
        assert!(morton_code([0.0; 3], lo, hi) < morton_code([0.5; 3], lo, hi));
        assert!(morton_code([0.5; 3], lo, hi) < morton_code([1.0; 3], lo, hi));
    }
}
