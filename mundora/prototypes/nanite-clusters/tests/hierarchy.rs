use nanite_clusters::gen;
use nanite_clusters::{BuildConfig, BuildError, ClusterHierarchy, Mesh};
use std::collections::HashSet;

const FOV: f32 = std::f32::consts::FRAC_PI_3; // 60 degrees vertical
const SCREEN_H: f32 = 1080.0;

fn build(mesh: &Mesh) -> ClusterHierarchy {
    ClusterHierarchy::build(mesh, &BuildConfig::default()).expect("build should succeed")
}

#[test]
fn icosphere_hierarchy_invariants() {
    let mesh = gen::icosphere(1.0, 4); // 5120 triangles
    assert_eq!(mesh.triangles.len(), 5120);
    let h = build(&mesh);

    // Leaf level conserves the input triangle count exactly.
    assert_eq!(h.levels[0].triangle_count, mesh.triangles.len());
    assert_eq!(h.leaf_triangle_count, mesh.triangles.len());
    let leaf_sum: usize = h
        .clusters
        .iter()
        .filter(|c| c.level == 0)
        .map(|c| c.triangle_count())
        .sum();
    assert_eq!(leaf_sum, mesh.triangles.len());

    // Every cluster respects the 128-triangle cap and is non-empty.
    for c in &h.clusters {
        assert!(
            (1..=128).contains(&c.triangle_count()),
            "cluster {} level {} has {} tris",
            c.id,
            c.level,
            c.triangle_count()
        );
        // Bounds actually contain the cluster vertices.
        for v in &c.vertices {
            let d = ((v[0] - c.bounds.center[0]).powi(2)
                + (v[1] - c.bounds.center[1]).powi(2)
                + (v[2] - c.bounds.center[2]).powi(2))
            .sqrt();
            assert!(d <= c.bounds.radius + 1e-5);
        }
        // Error strictly increases towards the parent (cut-rule invariant),
        // roots carry infinite parent error.
        assert!(c.parent_error > c.error, "cluster {}", c.id);
        // Parent/child references are symmetric.
        for &child in &c.children {
            assert!(h.clusters[child as usize].parents.contains(&c.id));
            assert_eq!(h.clusters[child as usize].level + 1, c.level);
            assert!(h.clusters[child as usize].error < c.error);
            // The shared group error must be projected over the identical
            // sphere from both sides, or the cut can overlap / leave holes.
            assert_eq!(
                h.clusters[child as usize].parent_error_bounds, c.error_bounds,
                "child {child} parent_error_bounds != parent {} error_bounds",
                c.id
            );
            assert_eq!(h.clusters[child as usize].parent_error, c.error);
        }
    }

    // Triangle count strictly decreases per level, ending in one root.
    assert!(h.levels.len() >= 3, "levels: {:?}", h.levels);
    for w in h.levels.windows(2) {
        assert!(
            w[1].triangle_count < w[0].triangle_count,
            "level {} {} tris -> level {} {} tris",
            w[0].level,
            w[0].triangle_count,
            w[1].level,
            w[1].triangle_count
        );
        assert!(w[1].max_error > w[0].max_error);
    }
    assert_eq!(h.root_ids.len(), 1);
    let root = &h.clusters[h.root_ids[0] as usize];
    assert!(root.is_root());
    assert_eq!(root.level as usize, h.levels.len() - 1);

    // First simplification step lands near half the triangles.
    let ratio = h.levels[1].triangle_count as f32 / h.levels[0].triangle_count as f32;
    assert!(
        (0.35..=0.65).contains(&ratio),
        "level1/level0 ratio {ratio}"
    );
}

#[test]
fn cube_is_single_root_cluster() {
    let mesh = gen::cube(2.0);
    assert_eq!(mesh.triangles.len(), 12);
    let h = build(&mesh);
    assert_eq!(h.clusters.len(), 1);
    assert_eq!(h.root_ids.len(), 1);
    assert_eq!(h.levels[0].triangle_count, 12);

    for d in [3.0f32, 10.0, 1000.0] {
        let cut = h.cut([0.0, 0.0, d], FOV, SCREEN_H);
        assert_eq!(cut.cluster_ids.len(), 1);
        assert_eq!(cut.triangle_count, 12);
    }
}

#[test]
fn cut_triangle_count_monotonic_with_distance() {
    let mesh = gen::icosphere(1.0, 4);
    let h = build(&mesh);

    let distances = [1.5f32, 2.0, 3.0, 5.0, 10.0, 20.0, 50.0, 200.0, 1000.0];
    let mut prev = usize::MAX;
    for d in distances {
        let cut = h.cut([0.0, 0.0, d], FOV, SCREEN_H);
        assert!(cut.triangle_count > 0, "empty cut at distance {d}");
        assert!(
            cut.triangle_count <= prev,
            "cut grew with distance: {prev} -> {} at d={d}",
            cut.triangle_count
        );
        assert!(cut.triangle_count <= h.leaf_triangle_count);
        prev = cut.triangle_count;
    }
    // Very close: most of the detail (far-side clusters are farther from
    // the camera, so they legitimately select a coarser level).
    // Very far: just the root cluster.
    let near = h.cut([0.0, 0.0, 1.5], FOV, SCREEN_H);
    assert!(near.triangle_count > h.leaf_triangle_count / 2);
    let far = h.cut([0.0, 0.0, 1000.0], FOV, SCREEN_H);
    assert_eq!(far.cluster_ids, h.root_ids);
    assert!(far.triangle_count <= 128);
}

#[test]
fn cut_covers_without_overlap() {
    // No-hole / no-overlap proxy for the DAG cut:
    //  - no selected cluster has a selected child (no double-draw), and
    //  - every leaf cluster has a selected ancestor-or-self (no hole).
    let mesh = gen::icosphere(1.0, 4);
    let h = build(&mesh);

    for d in [1.5f32, 2.5, 4.0, 8.0, 20.0, 100.0] {
        let cut = h.cut([d * 0.6, d * 0.3, d * 0.74], FOV, SCREEN_H);
        let selected: HashSet<u32> = cut.cluster_ids.iter().copied().collect();
        assert_eq!(selected.len(), cut.cluster_ids.len(), "duplicate in cut");

        for &id in &cut.cluster_ids {
            for &child in &h.clusters[id as usize].children {
                assert!(
                    !selected.contains(&child),
                    "d={d}: cluster {id} and its child {child} both selected"
                );
            }
        }

        for leaf in h.clusters.iter().filter(|c| c.is_leaf()) {
            // Walk up through all parents (DAG) looking for a selected node.
            let mut stack = vec![leaf.id];
            let mut seen: HashSet<u32> = HashSet::new();
            let mut covered = false;
            while let Some(id) = stack.pop() {
                if selected.contains(&id) {
                    covered = true;
                    break;
                }
                if seen.insert(id) {
                    stack.extend(h.clusters[id as usize].parents.iter().copied());
                }
            }
            assert!(covered, "d={d}: leaf {} not covered by cut", leaf.id);
        }
    }
}

#[test]
fn open_grid_plane_builds_and_cuts() {
    // Open boundary exercises boundary locking.
    let mesh = gen::grid_plane(10.0, 64); // 8192 triangles
    let h = build(&mesh);
    assert_eq!(h.levels[0].triangle_count, mesh.triangles.len());
    for w in h.levels.windows(2) {
        assert!(w[1].triangle_count < w[0].triangle_count);
    }
    for c in &h.clusters {
        assert!(c.triangle_count() <= 128);
    }
    let mut prev = usize::MAX;
    for d in [12.0f32, 25.0, 60.0, 200.0, 1000.0] {
        let cut = h.cut([0.0, d, 0.0], FOV, SCREEN_H);
        assert!(cut.triangle_count > 0 && cut.triangle_count <= prev);
        prev = cut.triangle_count;
    }
}

#[test]
fn uv_sphere_and_custom_config() {
    let mesh = gen::uv_sphere(2.0, 48, 96);
    let config = BuildConfig {
        max_triangles_per_cluster: 32,
        group_target: 8,
        ..BuildConfig::default()
    };
    let h = ClusterHierarchy::build(&mesh, &config).expect("build");
    assert_eq!(h.levels[0].triangle_count, mesh.triangles.len());
    for c in &h.clusters {
        assert!(c.triangle_count() <= 32, "cluster {} too big", c.id);
    }
    for w in h.levels.windows(2) {
        assert!(w[1].triangle_count < w[0].triangle_count);
    }
    assert_eq!(h.root_ids.len(), 1);
}

#[test]
fn larger_mesh_scales() {
    // 20480 triangles: still fast, still one root, levels ~log2.
    let mesh = gen::icosphere(5.0, 5);
    assert_eq!(mesh.triangles.len(), 20480);
    let h = build(&mesh);
    assert_eq!(h.levels[0].triangle_count, 20480);
    assert_eq!(h.root_ids.len(), 1);
    assert!(h.levels.len() >= 4 && h.levels.len() <= 12);
    let cut = h.cut([0.0, 0.0, 30.0], FOV, SCREEN_H);
    assert!(cut.triangle_count > 0 && cut.triangle_count < 20480);
}

#[test]
fn invalid_meshes_are_rejected() {
    assert_eq!(
        ClusterHierarchy::build(&Mesh::default(), &BuildConfig::default()).unwrap_err(),
        BuildError::EmptyMesh
    );
    let oob = Mesh::new(vec![[0.0; 3]], vec![[0, 1, 2]]);
    assert!(matches!(
        ClusterHierarchy::build(&oob, &BuildConfig::default()),
        Err(BuildError::IndexOutOfBounds { .. })
    ));
    let nan = Mesh::new(
        vec![[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        vec![[0, 1, 2]],
    );
    assert!(matches!(
        ClusterHierarchy::build(&nan, &BuildConfig::default()),
        Err(BuildError::NonFiniteVertex { .. })
    ));
}
