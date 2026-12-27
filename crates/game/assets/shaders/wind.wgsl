// Струя целебного ветра: по ленте бегут рваные пряди, края и концы прозрачные.
struct Wind {
    // время, непрозрачность, резкость прядей (0 — ветер, 1 — сталь)
    a: vec4<f32>,
    // цвет в тени и на свету
    low: vec4<f32>,
    high: vec4<f32>,
};
@group(2) @binding(0) var<uniform> wind: Wind;

struct In {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    // x — номер струи + место вдоль неё (0 — хвост, 1 — голова), y — поперёк −1…1
    @location(2) uv: vec2<f32>,
};

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let top = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let low = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(top, low, u.y);
}

@fragment
fn fragment(in: In) -> @location(0) vec4<f32> {
    let t = wind.a.x;
    let id = floor(in.uv.x);
    let q = fract(in.uv.x);
    // Пряди слегка гуляют поперёк струи.
    let v = in.uv.y + 0.35 * (noise(vec2<f32>(q * 3.0 - t * 1.6, id * 5.3)) - 0.5);
    let soft = noise(vec2<f32>(q * 3.5 - t * 3.0 + id * 7.1, v * 2.2 + id * 3.7));
    let thin = noise(vec2<f32>(q * 5.0 - t * 5.0 + id * 2.3, v * 7.0 + id * 11.9));
    let hair = noise(vec2<f32>(q * 7.0 - t * 7.0 + id * 4.9, v * 15.0 + id * 6.1));
    let edge = pow(max(1.0 - v * v, 0.0), 1.6) * smoothstep(1.0, 0.8, abs(in.uv.y));
    let body = sin(3.14159 * pow(q, 1.5));
    let strand = smoothstep(0.52, 0.86, thin) + 0.7 * smoothstep(0.62, 0.9, hair);
    let mist = mix(0.34, 0.2, wind.a.z) * smoothstep(0.25, 0.8, soft);
    let alpha = clamp((mist + strand) * edge * body, 0.0, 1.0) * wind.a.y;
    let color = mix(wind.low.rgb, wind.high.rgb, clamp(strand * (0.35 + 0.65 * q) * (1.0 + wind.a.z), 0.0, 1.0));
    return vec4<f32>(color, alpha);
}
