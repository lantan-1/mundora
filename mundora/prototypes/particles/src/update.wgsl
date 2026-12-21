struct Particle {
    position: vec3f,
    age: f32,
    velocity: vec3f,
    lifetime: f32,
    color: vec4f,
    size: f32,
    phase: f32,
    reserved: vec2f,
}

struct Update {
    gravity: vec3f,
    drag: f32,
    turbulence: f32,
    frequency: f32,
    ground_y: f32,
    restitution: f32,
    sizes: vec3f,
    dt: f32,
    colors: array<vec4f, 3>,
}

@group(0) @binding(0) var<storage, read_write> slots: array<Particle>;
@group(0) @binding(1) var<uniform> params: Update;

fn wave(x: vec3f) -> vec3f {
    let t = 4.0 * abs(fract(x) - 0.5) - 1.0;
    return t * (1.5 - 0.5 * t * t);
}

@compute @workgroup_size(64)
fn update(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= arrayLength(&slots)) {
        return;
    }
    var p = slots[id.x];
    let dt = params.dt;
    if (p.age >= p.lifetime || dt == 0.0) {
        return;
    }
    p.age = min(p.age + dt, p.lifetime);
    if (p.age >= p.lifetime) {
        slots[id.x].age = p.age;
        return;
    }

    let time = p.phase + p.age;
    let noise = wave(p.position.yzx * params.frequency + time * vec3f(1.0, 1.37, 1.73));
    let a = params.gravity + params.turbulence * noise;
    p.velocity = (p.velocity + a * dt) / (1.0 + params.drag * dt);
    p.position += p.velocity * dt;
    if (params.restitution >= 0.0 && p.position.y <= params.ground_y) {
        p.position.y = params.ground_y;
        if (p.velocity.y < 0.0) {
            p.velocity.y *= -params.restitution;
        }
    }

    let x = clamp(p.age / p.lifetime, 0.0, 1.0) * 2.0;
    let i = select(0u, 1u, x >= 1.0);
    let u = x - f32(i);
    let c = params.colors[i];
    let s = params.sizes[i];
    p.color = c + (params.colors[i + 1u] - c) * u;
    p.size = s + (params.sizes[i + 1u] - s) * u;
    slots[id.x] = p;
}
