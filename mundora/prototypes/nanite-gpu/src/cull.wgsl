// Group 0. Bind exactly N records and clear output.count before dispatch.
struct GpuCluster {
    bounds: vec4<f32>,
    error_bounds: vec4<f32>,
    parent_error_bounds: vec4<f32>,
    error: f32,
    // Read the root sentinel as bits so +inf never enters WGSL arithmetic.
    parent_error_bits: u32,
    vertex_offset: u32,
    vertex_count: u32,
    index_offset: u32,
    index_count: u32,
    cone_axis: u32,
    cone_cutoff: f32,
}

struct View {
    camera: vec3<f32>,
    threshold_px: f32,
    screen_height_px: f32,
    half_tan: f32,
    padding: vec2<f32>,
    planes: array<vec4<f32>, 6>,
}

struct Visible {
    count: atomic<u32>,
    ids: array<u32>,
}

@group(0) @binding(0) var<storage, read> clusters: array<GpuCluster>;
@group(0) @binding(1) var<uniform> view: View;
@group(0) @binding(2) var<storage, read_write> output: Visible;

fn projected_error_px(error: f32, sphere: vec4<f32>) -> f32 {
    if (error <= 0.0) { return 0.0; }
    let dist = max(length(view.camera - sphere.xyz) - sphere.w, 1e-4);
    return error * view.screen_height_px / (2.0 * dist * view.half_tan);
}

fn visible(c: GpuCluster) -> bool {
    if (projected_error_px(c.error, c.error_bounds) > view.threshold_px) {
        return false;
    }
    if (c.parent_error_bits != 0x7f800000u) {
        let parent_error = bitcast<f32>(c.parent_error_bits);
        if (projected_error_px(parent_error, c.parent_error_bounds) <= view.threshold_px) {
            return false;
        }
    }
    for (var i = 0u; i < 6u; i++) {
        let plane = view.planes[i];
        if (dot(plane.xyz, c.bounds.xyz) + plane.w < -c.bounds.w) {
            return false;
        }
    }
    if (c.cone_axis != 0u) {
        let axis = normalize(unpack4x8snorm(c.cone_axis).xyz);
        let v = c.bounds.xyz - view.camera;
        if (dot(v, axis) > c.cone_cutoff * length(v) + c.bounds.w) {
            return false;
        }
    }
    return true;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let id = gid.x;
    let n = arrayLength(&clusters);
    if (id >= n || arrayLength(&output.ids) < n) { return; }
    if (visible(clusters[id])) {
        let slot = atomicAdd(&output.count, 1u);
        output.ids[slot] = id;
    }
}
