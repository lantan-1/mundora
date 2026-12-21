use super::*;
use std::f32::consts::FRAC_PI_2;
use std::mem::{align_of, offset_of, size_of};

fn triangle() -> ClusterInput<'static> {
    let bounds = [0.0, 0.0, 0.0, 1.0];
    ClusterInput {
        vertices: &[[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: &[[0, 1, 2]],
        bounds,
        error_bounds: bounds,
        parent_error_bounds: bounds,
        error: 0.0,
        parent_error: f32::INFINITY,
    }
}

fn record() -> GpuCluster {
    GpuBuffers::flatten([triangle()]).unwrap().clusters[0]
}

fn camera(z: f32) -> View {
    View::new([0.0, 0.0, z], FRAC_PI_2, 100.0)
}

#[test]
fn storage_layout_and_shader_fields() {
    assert_eq!((size_of::<GpuCluster>(), align_of::<GpuCluster>()), (80, 16));
    let offsets = [
        offset_of!(GpuCluster, bounds),
        offset_of!(GpuCluster, error_bounds),
        offset_of!(GpuCluster, parent_error_bounds),
        offset_of!(GpuCluster, error),
        offset_of!(GpuCluster, parent_error),
        offset_of!(GpuCluster, vertex_offset),
        offset_of!(GpuCluster, vertex_count),
        offset_of!(GpuCluster, index_offset),
        offset_of!(GpuCluster, index_count),
        offset_of!(GpuCluster, cone_axis),
        offset_of!(GpuCluster, cone_cutoff),
    ];
    assert_eq!(offsets, [0, 16, 32, 48, 52, 56, 60, 64, 68, 72, 76]);
    let (_, body) = CULL_WGSL.split_once("struct GpuCluster {").unwrap();
    let (body, _) = body.split_once('}').unwrap();
    let fields: Vec<_> = body
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("//"))
        .collect();
    assert_eq!(fields, [
        "bounds: vec4<f32>,", "error_bounds: vec4<f32>,", "parent_error_bounds: vec4<f32>,",
        "error: f32,", "parent_error_bits: u32,", "vertex_offset: u32,", "vertex_count: u32,",
        "index_offset: u32,", "index_count: u32,", "cone_axis: u32,", "cone_cutoff: f32,",
    ]);
    assert!(CULL_WGSL.contains(&format!("@workgroup_size({WORKGROUP_SIZE})")));
}

#[test]
fn record_round_trip_preserves_each_word() {
    let c = GpuCluster {
        bounds: [1.0, 2.0, 3.0, 4.0],
        error_bounds: [5.0, 6.0, 7.0, 8.0],
        parent_error_bounds: [9.0, 10.0, 11.0, 12.0],
        error: 13.0,
        parent_error: f32::INFINITY,
        vertex_offset: 0x12345678,
        vertex_count: 16,
        index_offset: 17,
        index_count: 18,
        cone_axis: 0x00fe7f11,
        cone_cutoff: 0.25,
    };
    let mut bytes = c.to_le_bytes();
    let mut expected: Vec<u8> = (1..=13).flat_map(|v| (v as f32).to_le_bytes()).collect();
    let tail = [0x7f800000u32, 0x12345678, 16, 17, 18, 0x00fe7f11, 0x3e800000];
    expected.extend(tail.into_iter().flat_map(u32::to_le_bytes));
    assert_eq!(bytes.as_slice(), expected);
    assert_eq!(GpuCluster::from_le_bytes(bytes), c);
    bytes[..4].copy_from_slice(&0x7fc01234u32.to_le_bytes());
    assert_eq!(GpuCluster::from_le_bytes(bytes).to_le_bytes(), bytes);
}

#[test]
fn flatten_preserves_local_indices_and_element_offsets() {
    let quad = ClusterInput {
        vertices: &[[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]],
        triangles: &[[0, 1, 2], [0, 3, 1]],
        ..triangle()
    };
    let b = GpuBuffers::flatten([quad, triangle()]).unwrap();
    assert_eq!(b.indices, [0, 1, 2, 0, 3, 1, 0, 1, 2]);
    assert_eq!(b.vertices[4], [-1.0, 0.0, 0.0, 1.0]);
    let c = b.clusters[1];
    assert_eq!((c.vertex_offset, c.vertex_count, c.index_offset, c.index_count), (4, 3, 6, 3));
    let bytes = b.cluster_bytes();
    assert_eq!(bytes.len(), 160);
    assert_eq!(bytes[80..], c.to_le_bytes());
    assert_eq!(b.vertex_bytes().len(), 7 * 16);
    assert_eq!(b.index_bytes().len(), 9 * 4);
    assert_eq!(b.vertex_bytes()[64..68], (-1f32).to_le_bytes());
    assert_eq!(b.index_bytes()[32..], 2u32.to_le_bytes());
}

#[test]
fn invalid_local_index_is_rejected_even_if_global_vertex_exists() {
    let bad = ClusterInput { triangles: &[[0, 1, 3]], ..triangle() };
    let err = GpuBuffers::flatten([triangle(), bad]).unwrap_err();
    assert_eq!(err, PackError::InvalidIndex { cluster: 1, index: 3 });
}

#[test]
fn uniform_layout() {
    let mut view = camera(3.0);
    view.camera = [1.0, 2.0, 3.0];
    view.threshold_px = 4.;
    view.planes[5] = [0.0, 0.0, -1.0, 8.0];
    let bytes = view.to_le_bytes();
    let floats: Vec<_> = bytes
        .chunks_exact(4)
        .map(|p| f32::from_le_bytes(p.try_into().unwrap()))
        .collect();
    assert_eq!(&floats[..8], &[1.0, 2.0, 3.0, 4.0, 100.0, 1.0, 0.0, 0.0]);
    assert_eq!(&floats[28..], &view.planes[5]);
}

#[test]
fn projection_inside_sphere_and_root() {
    let view = camera(0.0);
    let c = record();
    assert_eq!(view.projected_error_px(0.0, c.bounds), 0.0);
    assert!((view.projected_error_px(1.0, c.bounds) - 500_000.0).abs() < 0.1);
    assert!(view.visible(&c));
    assert!(!view.in_cut(&GpuCluster { error: 0.01, ..c }));
}

#[test]
fn shared_group_switches_at_equality_without_overlap() {
    let group = [0.0, 0.0, 0.0, 2.0];
    let child = GpuCluster {
        parent_error: 0.125,
        parent_error_bounds: group,
        ..record()
    };
    let parent = GpuCluster {
        error: 0.125,
        error_bounds: group,
        ..record()
    };
    for (z, id) in [(9.5, 0), (10.0, 1), (10.5, 1)] {
        let mut view = camera(z);
        view.screen_height_px = 128.0;
        assert_eq!(visible_indices(&[child, parent], &view), [id]);
    }
}

#[test]
fn all_six_planes_keep_tangency_and_reject_outside() {
    let mut view = camera(10.0);
    for i in 0..6 {
        view.planes[i][i / 2] = if i % 2 == 0 { 1.0 } else { -1.0 };
        view.planes[i][3] = 2.0;
    }
    for i in 0..6 {
        let mut c = record();
        c.bounds[i / 2] = -3.0 * view.planes[i][i / 2];
        assert!(view.visible(&c));
        c.bounds[i / 2] *= 1.01;
        assert!(!view.visible(&c));
    }
}

#[test]
fn cone_accounts_for_winding_radius_and_grazing_angles() {
    let c = record();
    assert_eq!(c.cone_axis, 0x007f0000);
    assert!(camera(10.0).visible(&c));
    assert!(!camera(-10.0).visible(&c));
    assert!(camera(-0.5).visible(&c));
    assert!(View::new([50.0, 0.0, -1.0], FRAC_PI_2, 100.0).visible(&c));
    let reverse = ClusterInput {
        triangles: &[[0, 2, 1]],
        ..triangle()
    };
    let b = GpuBuffers::flatten([reverse]).unwrap();
    assert!(!camera(10.0).visible(&b.clusters[0]));
    assert!(camera(-10.0).visible(&b.clusters[0]));
}

#[test]
fn divergent_and_degenerate_normals_disable_cone() {
    let opposed = ClusterInput {
        triangles: &[[0, 1, 2], [0, 2, 1]],
        ..triangle()
    };
    let flat = ClusterInput {
        triangles: &[[0, 0, 0]],
        ..triangle()
    };
    let b = GpuBuffers::flatten([opposed, flat]).unwrap();
    assert!(b.clusters.iter().all(|c| c.cone_axis == 0));
    assert_eq!(visible_indices(&b.clusters, &camera(-10.0)), [0, 1]);
}

#[test]
fn nonplanar_cone_keeps_partially_facing_cluster() {
    let fold = ClusterInput {
        vertices: &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        triangles: &[[0, 1, 2], [0, 2, 3]],
        ..triangle()
    };
    let c = GpuBuffers::flatten([fold]).unwrap().clusters[0];
    assert!((c.cone_cutoff - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.0001);
    assert!(View::new([1.0, 0.0, -100.0], FRAC_PI_2, 100.0).visible(&c));
    assert!(!View::new([-100.0, 0.0, -100.0], FRAC_PI_2, 100.0).visible(&c));
}

#[test]
fn mixed_dispatch_including_partial_workgroup() {
    let mut view = camera(10.0);
    view.planes[5] = [-1.0, 0.0, 0.0, 2.0];
    let mut records = [record(); 67];
    for (id, c) in records.iter_mut().enumerate() {
        match id % 5 {
            1 => c.bounds[0] = 4.0,
            2 => c.error = 1.0,
            3 => c.parent_error = 0.01,
            4 => c.cone_axis = 0x00810000,
            _ => (),
        }
    }
    // Sorted atomic output read back from cull.wgsl on Vulkan (llvmpipe).
    let shader_ids = [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65];
    assert_eq!(visible_indices(&records, &view), shader_ids);
    assert!(visible_indices(&[], &view).is_empty());
}

#[test]
fn custom_threshold_uses_distinct_offset_error_spheres() {
    let mut view = camera(16.0);
    view.threshold_px = 2.0;
    view.screen_height_px = 256.0;
    let c = GpuCluster {
        error: 0.125,
        error_bounds: [0.0, 0.0, 7.0, 1.0], // distance 8, exactly 2 px
        parent_error: 0.25,
        parent_error_bounds: [0.0, 0.0, -1.0, 2.0], // distance 15, over 2 px
        ..record()
    };
    assert!(view.visible(&c));
    let farther = GpuCluster {
        parent_error_bounds: [0.0, 0.0, -2.0, 2.0], // distance 16, exactly 2 px
        ..c
    };
    assert!(!view.visible(&farther));
}
