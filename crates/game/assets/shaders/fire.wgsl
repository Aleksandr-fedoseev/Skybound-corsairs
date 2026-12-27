// Живое пламя на горящем бойце: шум течёт вверх, края мягкие, цвет — от светлого ядра к тёмно-красным языкам.
struct Fire {
    // время, своё зерно, высота 0…1 (взбегает и гаснет), вспышка от урона
    a: vec4<f32>,
    // непрозрачность, ширина, запас
    b: vec4<f32>,
};
@group(2) @binding(0) var<uniform> fire: Fire;

struct In {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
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
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let top = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let low = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(top, low, u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var k = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += k * noise(q);
        q = vec2<f32>(q.x * 1.6 + q.y * 1.2, q.y * 1.6 - q.x * 1.2) + 7.3;
        k *= 0.5;
    }
    return sum;
}

@fragment
fn fragment(in: In) -> @location(0) vec4<f32> {
    let t = fire.a.x;
    let seed = fire.a.y;
    let flare = fire.a.w;
    let x = (in.uv.x - 0.5) * 2.0 / fire.b.y;
    let y = 1.0 - in.uv.y;
    let h = y / max(fire.a.z, 0.02);
    // Языки гнёт медленным вихрем: у основания почти нет, к верху сильнее.
    let bend = (fbm(vec2<f32>(x * 0.9 + seed, y * 1.7 - t * 0.9)) - 0.47) * 1.5 * h;
    let sx = x + bend;
    let n = fbm(vec2<f32>(sx * 2.3 + seed * 1.7, y * 2.6 - t * 1.85));
    let fine = fbm(vec2<f32>(sx * 5.5 - seed, y * 5.0 - t * 3.1));
    // Силуэт: круглый низ, шире у четверти высоты, к верху сходится.
    let hh = clamp(h, 0.0, 1.0);
    let side = abs(sx) / (0.50 + 0.42 * sin(3.14159 * clamp(hh * 1.25 + 0.14, 0.0, 1.0)) - 0.12 * hh);
    let body = 1.45 * (n - 0.13) + 0.45 * fine + 0.62 * (1.0 - h) - 0.75 * h * h - 0.85 * side * side + 0.18 * flare;
    // Основание — мягкая дуга по палубе, а не срез.
    let ground = smoothstep(0.0, 0.13, y - 0.17 * x * x);
    let alpha = smoothstep(0.28, 0.72, body) * ground * fire.b.x;
    let heat = clamp((body - 0.3) / 1.0 + 0.12 * flare, 0.0, 1.0);
    var color = mix(vec3<f32>(0.42, 0.02, 0.0), vec3<f32>(1.0, 0.16, 0.01), smoothstep(0.0, 0.38, heat));
    color = mix(color, vec3<f32>(1.0, 0.50, 0.06), smoothstep(0.32, 0.68, heat));
    color = mix(color, vec3<f32>(1.0, 0.86, 0.45), smoothstep(0.66, 1.0, heat));
    return vec4<f32>(color, alpha);
}
