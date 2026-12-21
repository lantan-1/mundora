//! Demo: build a hierarchy for a 20k-triangle sphere, print level stats
//! and cut sizes at several camera distances.
//! Run: cargo run --release --example demo

use nanite_clusters::gen;
use nanite_clusters::{BuildConfig, ClusterHierarchy};
use std::time::Instant;

fn main() {
    let mesh = gen::icosphere(1.0, 5); // 20480 triangles
    let start = Instant::now();
    let h = ClusterHierarchy::build(&mesh, &BuildConfig::default()).expect("build");
    println!(
        "built hierarchy for {} input triangles in {:?}",
        mesh.triangles.len(),
        start.elapsed()
    );
    println!(
        "{:>5} {:>9} {:>10} {:>11} {:>13}",
        "level", "clusters", "triangles", "max_error", "tris/cluster"
    );
    for s in h.stats() {
        println!(
            "{:>5} {:>9} {:>10} {:>11.5} {:>6}..{:<6}",
            s.level,
            s.cluster_count,
            s.triangle_count,
            s.max_error,
            s.min_cluster_triangles,
            s.max_cluster_triangles
        );
    }
    println!("total clusters in DAG: {}", h.clusters.len());
    println!("\ncut selection (fov 60deg, 1080p, 1px threshold):");
    for d in [1.5f32, 2.0, 3.0, 5.0, 10.0, 20.0, 50.0, 200.0] {
        let cut = h.cut([0.0, 0.0, d], std::f32::consts::FRAC_PI_3, 1080.0);
        println!(
            "  distance {:>6.1}: {:>4} clusters, {:>6} triangles",
            d,
            cut.cluster_ids.len(),
            cut.triangle_count
        );
    }
}
