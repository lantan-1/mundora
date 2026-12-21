struct PointLight {
    position: vec4f,
    intensity: vec4f,
}
struct Frame {
    inv_vp: mat4x4f,
    eye: vec3f,
    point_count: u32,
    sun_direction: vec4f,
    sun_radiance: vec4f,
    points: array<PointLight, 64>,
}
@group(0) @binding(0) var rt0: texture_2d<f32>;
@group(0) @binding(1) var rt1: texture_2d<f32>;
@group(0) @binding(2) var rt2: texture_2d<f32>;
@group(0) @binding(3) var<uniform> frame: Frame;

@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corners = array(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
    return vec4f(corners[i], 0.0, 1.0);
}

fn unit(v: vec3f) -> vec3f {
    return v / sqrt(max(dot(v, v), 1e-20));
}

fn oct_decode(uv: vec2f) -> vec3f {
    var p = uv * 2.0 - 1.0;
    let z = 1.0 - abs(p.x) - abs(p.y);
    if z < 0.0 {
        let signs = select(vec2f(1.0), vec2f(-1.0), p < vec2f(0.0));
        p = (1.0 - abs(p.yx)) * signs;
    }
    return unit(vec3f(p, z));
}

struct Surface {
    albedo: vec3f,
    roughness: f32,
    normal: vec3f,
    metallic: f32,
}

fn schlick(f0: vec3f, cosine: f32) -> vec3f {
    let t = 1.0 - saturate(cosine);
    return f0 + (1.0 - f0) * (t * t * t * t * t);
}

// Same unit-radiance response as src/lighting.rs, including N dot L.
fn response(s: Surface, v: vec3f, l: vec3f) -> vec3f {
    let nv = dot(s.normal, v);
    let nl = dot(s.normal, l);
    if nv <= 0.0 || nl <= 0.0 { return vec3f(0.0); }
    let h = unit(v + l);
    let nh = saturate(dot(s.normal, h));
    let r = clamp(s.roughness, 0.05, 1.0);
    let a2 = r * r * r * r;
    let denom = (1.0 - nh * nh) + a2 * nh * nh;
    let pi = 3.14159265359;
    let d = a2 / (pi * denom * denom);
    let k = (r + 1.0) * (r + 1.0) / 8.0;
    let spec = d / (4.0 * (nv * (1.0 - k) + k) * (nl * (1.0 - k) + k));
    let f0 = vec3f(0.04) + (s.albedo - 0.04) * s.metallic;
    let transmission = (1.0 - schlick(f0, nl)) * (1.0 - schlick(f0, nv));
    let diffuse = (1.0 - s.metallic) * transmission * s.albedo / pi;
    return (diffuse + spec * schlick(f0, dot(v, h))) * nl;
}

// ID 0 is the sun, 1..64 are point lights. Replace with PCF/VSM visibility.
fn sample_shadow(light_id: u32, world: vec3f, normal: vec3f) -> f32 {
    return 1.0;
}

@fragment fn fs_lighting(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let xy = vec2i(pixel.xy);
    let motion_depth = textureLoad(rt2, xy, 0);
    if motion_depth.a < 0.5 { discard; } // Preserve HDR sky clear.
    let uv = pixel.xy / vec2f(textureDimensions(rt2));
    let ndc = vec2f(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y);
    let p = frame.inv_vp * vec4f(ndc, motion_depth.z, 1.0);
    if p.w <= 1e-8 { discard; }
    let world = p.xyz / p.w;
    let base = textureLoad(rt0, xy, 0);
    let material = textureLoad(rt1, xy, 0);
    let s = Surface(base.rgb, base.a, oct_decode(material.xy), material.z);
    let v = unit(frame.eye - world);
    var color = response(s, v, unit(frame.sun_direction.xyz))
        * frame.sun_radiance.rgb * sample_shadow(0u, world, s.normal);
    for (var i = 0u; i < min(frame.point_count, 64u); i++) {
        let light = frame.points[i];
        let delta = light.position.xyz - world;
        let dist2 = dot(delta, delta);
        if dist2 <= 1e-8 { continue; }
        color += response(s, v, unit(delta)) * light.intensity.rgb
            / max(dist2, 0.01) * sample_shadow(i + 1u, world, s.normal);
    }
    return vec4f(color, 1.0);
}
