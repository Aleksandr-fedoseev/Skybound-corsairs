// Живая молния: тонкая раскалённая нить с мягким свечением, рядом бьются побочные; дрожит и гаснет.
struct Bolt {
    // прожито 0…1, зерно, длина в полуширинах, запас
    a: vec4<f32>,
    glow: vec4<f32>,
    core: vec4<f32>,
};
@group(2) @binding(0) var<uniform> bolt: Bolt;

struct In {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    // x — вдоль 0…1, y — поперёк −1…1
    @location(2) uv: vec2<f32>,
};

fn hash(p: f32) -> f32 {
    return fract(sin(p * 127.1) * 43758.5453);
}

fn noise(x: f32) -> f32 {
    let i = floor(x);
    let f = fract(x);
    return mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f));
}

// Изгиб нити: крупные зигзаги и мелкая дрожь; к концам сходит на нет — нить держится за обе точки.
fn path(x: f32, seed: f32) -> f32 {
    let l = bolt.a.z;
    let pin = pow(max(sin(3.14159 * x), 0.0), 0.6);
    let big = noise(x * l * 0.55 + seed * 13.7) - 0.5;
    let mid = noise(x * l * 1.7 + seed * 31.1) - 0.5;
    let tiny = noise(x * l * 5.1 + seed * 57.3) - 0.5;
    return pin * (0.85 * big + 0.42 * mid + 0.16 * tiny);
}

@fragment
fn fragment(in: In) -> @location(0) vec4<f32> {
    let age = bolt.a.x;
    let x = in.uv.x;
    let v = in.uv.y;
    // Молния бьёт несколько раз подряд, каждый раз чуть иначе.
    let beat = floor(age * 5.0);
    let seed = bolt.a.y + beat * 0.37;
    let main = abs(v - path(x, seed));
    let side = abs(v - 1.35 * path(x, seed + 4.0));
    let third = abs(v - 1.5 * path(x, seed + 9.0));
    let gaps = smoothstep(0.35, 0.6, noise(x * bolt.a.z * 0.9 + seed * 7.0));
    let head = smoothstep(0.0, 0.06, age * 9.0 - x);
    let edge = smoothstep(1.0, 0.75, abs(v));
    let core = smoothstep(0.055, 0.012, main) + 0.55 * gaps * smoothstep(0.03, 0.005, side) + 0.4 * (1.0 - gaps) * smoothstep(0.025, 0.004, third);
    let halo = 0.75 * exp(-main * 9.0) + 0.28 * exp(-main * 3.2) + 0.22 * gaps * exp(-side * 14.0);
    let flick = 0.72 + 0.28 * hash(beat + bolt.a.y * 3.0);
    let fade = (1.0 - age * age) * flick * head * edge;
    let alpha = clamp(core + halo, 0.0, 1.0) * fade;
    let color = mix(bolt.glow.rgb, bolt.core.rgb, clamp(core + 0.35 * halo * halo, 0.0, 1.0));
    return vec4<f32>(color, alpha * bolt.core.a);
}
