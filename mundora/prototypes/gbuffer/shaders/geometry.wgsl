// Per-draw data, column-major. Use the current transform as history on cuts.
struct Draw {
    mvp: mat4x4f,
    prev_mvp: mat4x4f,
    normal_matrix: mat4x4f,
    color_rough: vec4f,
    metallic: f32,
}
@group(0) @binding(0) var<uniform> draw: Draw;

struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) current: vec4f,
    @location(2) previous: vec4f,
}

@vertex fn vs_geometry(@location(0) position: vec3f, @location(1) normal: vec3f) -> VertexOut {
    let p = vec4f(position, 1.0);
    let clip = draw.mvp * p;
    let n = (draw.normal_matrix * vec4f(normal, 0.0)).xyz;
    return VertexOut(clip, n, clip, draw.prev_mvp * p);
}

fn oct_encode(n: vec3f) -> vec2f {
    let sum = dot(abs(n), vec3f(1.0));
    if sum < 1e-10 { return vec2f(0.5); }
    var p = n.xy / sum;
    if n.z < 0.0 {
        let signs = select(vec2f(1.0), vec2f(-1.0), p < vec2f(0.0));
        p = (1.0 - abs(p.yx)) * signs;
    }
    return p * 0.5 + 0.5;
}

struct GBuffer {
    @location(0) rt0: vec4f,
    @location(1) rt1: vec4f,
    @location(2) rt2: vec4f,
}

@fragment fn fs_geometry(in: VertexOut) -> GBuffer {
    // Divide after perspective interpolation, including the previous clip W.
    var velocity = vec2f(0.0);
    if in.previous.w > 1e-8 && in.current.w > 1e-8 {
        let ndc_delta = in.previous.xy / in.previous.w - in.current.xy / in.current.w;
        velocity = ndc_delta * vec2f(0.5, -0.5);
    }
    return GBuffer(
        draw.color_rough,
        vec4f(oct_encode(in.normal), draw.metallic, 0.0),
        vec4f(velocity, in.position.z, 1.0)
    );
}
