// Matrices are column-major. Clip depth is 0..1, increasing away from the light.
struct ShadowMap {
    world_to_clip: mat4x4<f32>,
    to_light: vec3<f32>,
    bias: f32,
}

@group(0) @binding(0) var<storage, read> maps: array<ShadowMap>;
@group(0) @binding(1) var<uniform> clip_to_world: mat4x4<f32>;
@group(0) @binding(2) var scene_depth: texture_2d<f32>;
@group(0) @binding(3) var normals: texture_2d<f32>;
@group(0) @binding(4) var<storage, read_write> requested: array<atomic<u32>>;

@group(1) @binding(0) var<storage, read> page_table: array<u32>;
@group(1) @binding(1) var atlas: texture_2d<f32>;
@group(1) @binding(2) var nearest_sampler: sampler;

const GRID = 128u;
const PAGE_SIZE = 128u;
const VALID = 0x80000000u;
const DIRTY = 0x40000000u;
const SLOT_MASK = 0x3fffffffu;

struct Receiver {
    index: u32,
    local: vec2<u32>,
    depth: f32,
}

const INVALID = Receiver(0u, vec2<u32>(0u), -1.0);

fn project_receiver(id: u32, world: vec3<f32>, normal: vec3<f32>) -> Receiver {
    let light = maps[id];
    let clip = light.world_to_clip * vec4<f32>(world, 1.0);
    if dot(normal, light.to_light) <= 0.0 || clip.w <= 0.0 {
        return INVALID;
    }
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + 0.5;
    if any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) ||
       ndc.z < 0.0 || ndc.z > 1.0 {
        return INVALID;
    }
    let texel = vec2<u32>(uv * f32(GRID * PAGE_SIZE));
    let page = texel / PAGE_SIZE;
    let index = (id * GRID + page.y) * GRID + page.x;
    return Receiver(index, texel % PAGE_SIZE, ndc.z);
}

// Clear requested before dispatch. One z slice per map.
@compute @workgroup_size(8, 8, 1)
fn mark_pages(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(scene_depth);
    if any(gid.xy >= size) || gid.z >= arrayLength(&maps) {
        return;
    }
    let pixel = vec2<i32>(gid.xy);
    let depth = textureLoad(scene_depth, pixel, 0).r;
    if depth < 0.0 || depth >= 1.0 {
        return;
    }
    let uv = (vec2<f32>(gid.xy) + 0.5) / vec2<f32>(size);
    let xy = uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let pos = clip_to_world * vec4<f32>(xy, depth, 1.0);
    if pos.w <= 0.0 {
        return;
    }
    let normal = textureLoad(normals, pixel, 0).xyz;
    let r = project_receiver(gid.z, pos.xyz / pos.w, normal);
    if r.depth >= 0.0 {
        atomicOr(&requested[r.index / 32u], 1u << (r.index % 32u));
    }
}

// Callable from a fragment or compute pass. Never read an unfinished slot.
fn sample_shadow(id: u32, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if id >= arrayLength(&maps) {
        return 1.0;
    }
    let r = project_receiver(id, world, normal);
    if r.depth < 0.0 {
        return 1.0;
    }
    let entry = page_table[r.index];
    if (entry & (VALID | DIRTY)) != VALID {
        return 1.0;
    }
    let slot = entry & SLOT_MASK;
    let size = textureDimensions(atlas);
    let columns = size.x / PAGE_SIZE;
    let origin = vec2<u32>(slot % columns, slot / columns) * PAGE_SIZE;
    let uv = (vec2<f32>(origin + r.local) + 0.5) / vec2<f32>(size);
    let stored = textureSampleLevel(atlas, nearest_sampler, uv, 0.0).r;
    return select(0.0, 1.0, r.depth - maps[id].bias <= stored);
}
