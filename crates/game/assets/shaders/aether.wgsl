// Эфирная стена: соты вырастают от щита Дрейка в стороны, по ним бежит свет, в конце гаснут вразнобой.
struct Aether {
    // время (с), раскрытие 0…1, угасание 0…1, вспышка удара 0…1
    a: vec4<f32>,
    // место щита вдоль стены 0…1, длина в высотах, сот на высоту, зерно
    b: vec4<f32>,
    low: vec4<f32>,
    high: vec4<f32>,
    gold: vec4<f32>,
};
@group(2) @binding(0) var<uniform> wall: Aether;

struct In {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    // x — вдоль стены 0…1, y — −1 (палуба) … 1 (верх)
    @location(2) uv: vec2<f32>,
};

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21) + wall.b.w);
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
    let t = wall.a.x;
    let high = in.uv.y * 0.5 + 0.5;
    let p = vec2<f32>(in.uv.x * wall.b.y, high) * wall.b.z;
    // Две решётки прямоугольников: ближайший центр — центр соты.
    let r = vec2<f32>(1.7320508, 1.0);
    let ga = floor(p / r) + 0.5;
    let gb = floor((p - r * 0.5) / r) + 1.0;
    let da = p - ga * r;
    let db = p - gb * r;
    let near_a = dot(da, da) < dot(db, db);
    let d = select(db, da, near_a);
    let cell = select(gb, ga, near_a);
    let q = abs(d);
    let rim = max(q.y, dot(q, vec2<f32>(0.8660254, 0.5))) * 2.0; // 0 — середина, 1 — грань
    let rnd = hash(cell);

    // Сота загорается, когда до неё дошла волна от щита; верхние и дальние — позже.
    let c = cell * r / wall.b.z;
    let far = abs(c.x / wall.b.y - wall.b.x) / max(wall.b.x, 1.0 - wall.b.x);
    let start = 0.62 * far + 0.22 * c.y + 0.10 * rnd;
    let born = clamp((wall.a.y * 1.06 - start) / 0.12, 0.0, 1.0);
    let gone = smoothstep(rnd * 0.6, rnd * 0.6 + 0.4, wall.a.z);
    let spark = born * (1.0 - born) * 4.0;

    let line = smoothstep(0.80, 0.97, rim);
    let halo = smoothstep(0.35, 1.0, rim);
    // Свет бежит вдоль стены широкими полосами.
    let flow = noise(vec2<f32>(in.uv.x * wall.b.y * 1.6 - t * 1.4, high * 1.3 + t * 0.5));
    let sheen = smoothstep(0.55, 0.9, flow);
    let pulse = 0.5 + 0.5 * sin(t * 3.0 + rnd * 6.28318);
    // К верху и концам стена тает, у палубы — плотная полоса света.
    let ends = smoothstep(0.0, 0.10, in.uv.x) * smoothstep(1.0, 0.90, in.uv.x);
    let top = 1.0 - smoothstep(0.55, 1.0, high + 0.22 * (rnd - 0.5));
    let base = exp(-high * 9.0);

    let glass = 0.07 + 0.07 * pulse * rnd + 0.16 * sheen + 0.10 * halo;
    let body = glass + line * (0.42 + 0.4 * sheen) + base * 0.45 + spark * 0.55 + wall.a.w * (0.18 + 0.5 * line);
    let alpha = clamp(body, 0.0, 0.95) * born * (1.0 - gone) * ends * max(top, 0.0);
    var color = mix(wall.low.rgb, wall.high.rgb, clamp(line * 0.7 + sheen * 0.5 + spark + wall.a.w * 0.6, 0.0, 1.0));
    color = mix(color, wall.gold.rgb, clamp(base * 1.1 + line * (1.0 - high) * 0.25, 0.0, 0.85));
    return vec4<f32>(color, alpha);
}
