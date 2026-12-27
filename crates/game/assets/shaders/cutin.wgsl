// Врезка поперёк экрана: косая полоса стихии с острым концом, бегущие блики, золотые кромки;
// у ульты слева — портрет героя в косой золотой раме, выше самой полосы.
struct Cut {
    // время (с), раскрытие 0…1, непрозрачность, есть ли портрет
    a: vec4<f32>,
    // ширина/высота полосы, высота/ширина портрета, зерно
    b: vec4<f32>,
    low: vec4<f32>,
    high: vec4<f32>,
};
@group(1) @binding(0) var<uniform> cut: Cut;
@group(1) @binding(1) var art: texture_2d<f32>;
@group(1) @binding(2) var art_sampler: sampler;

struct In {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
};

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21) + cut.b.z);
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

const GOLD: vec3<f32> = vec3<f32>(1.0, 0.78, 0.36);

// Двойной золотой кант внутри фигуры: `d` — расстояние до края (в высотах врезки), больше 0 — внутри.
fn rim(d: f32, thick: f32) -> f32 {
    let outer = smoothstep(0.0, 0.006, d) * smoothstep(thick + 0.006, thick, d);
    let inner = smoothstep(thick * 1.9, thick * 1.9 + 0.005, d) * smoothstep(thick * 2.4 + 0.005, thick * 2.4, d);
    return max(outer, inner * 0.7);
}

@fragment
fn fragment(in: In) -> @location(0) vec4<f32> {
    let t = cut.a.x;
    let open = cut.a.y;
    let hero = cut.a.w > 0.5;
    // Меряем в высотах врезки: по x — 0…ratio.
    let ratio = cut.b.x;
    let p = vec2<f32>(in.uv.x * ratio, in.uv.y);

    // Косая полоса: справа выше; концы острые (у ульты левый конец — под портретом).
    let top = select(mix(0.16, 0.04, in.uv.x), mix(0.44, 0.26, in.uv.x), hero);
    let bottom = select(mix(0.96, 0.84, in.uv.x), mix(0.99, 0.81, in.uv.x), hero);
    let v = (p.y - top) / (bottom - top);
    let tip = select(0.30, 0.16, hero) * abs(v * 2.0 - 1.0);
    let right = ratio * mix(0.05, 1.0, open) - 0.06 - tip - p.x;
    let left = select(p.x - 0.06 - tip, 1.0, hero);
    let edge = min(min(p.y - top, bottom - p.y), min(right, left) * 0.8);
    let inside = smoothstep(0.0, 0.010, edge);

    // Блики несутся вдоль полосы: длинные пряди двух скоростей.
    let slow = noise(vec2<f32>(p.x * 0.9 - t * 3.2, v * 9.0));
    let fast = noise(vec2<f32>(p.x * 1.5 - t * 9.0, v * 34.0));
    let streak = smoothstep(0.62, 0.95, fast) * 0.8 + smoothstep(0.5, 0.95, slow) * 0.45;
    let core = 1.0 - abs(v * 2.0 - 1.0);
    var color = mix(vec3<f32>(0.012, 0.022, 0.06), cut.low.rgb, 0.10 + 0.85 * core * (0.35 + 0.65 * slow));
    color += cut.high.rgb * streak * (0.18 + 0.5 * core);
    let glint = 0.62 + 0.55 * smoothstep(0.78, 1.0, sin(p.x * 1.4 - t * 7.0));
    color = mix(color, GOLD * glint, rim(edge, 0.022));
    let halo = exp(min(edge, 0.0) * 30.0) * 0.5 * (1.0 - inside);
    color = mix(color, cut.high.rgb, 1.0 - inside);
    var alpha = max(inside * 0.97, halo);

    if hero {
        // Портрет 3:4 в косой раме: въезжает слева, чуть наезжает на зрителя.
        let half = vec2<f32>(0.36, 0.48);
        let ease = 1.0 - pow(1.0 - open, 2.0);
        let c = vec2<f32>(mix(-0.5, 0.49, ease), 0.5);
        let q = vec2<f32>(p.x - c.x + 0.16 * (p.y - 0.5), p.y - c.y);
        let d = min((half.x - abs(q.x)) * 0.985, half.y - abs(q.y));
        // Тень рамы на полосе и сияние стихии вокруг.
        let near = exp(min(d + 0.0, 0.0) * 14.0) * (1.0 - smoothstep(-0.004, 0.004, d));
        color = mix(color, color * 0.25, near * inside * 0.9);
        let aura = near * near * 0.75 * (1.0 - inside);
        color = mix(color, cut.high.rgb, aura * (1.0 - alpha));
        alpha = max(alpha, aura);
        let zoom = 0.96 - 0.035 * t;
        let uv = vec2<f32>(0.5, 0.42) + (q / (2.0 * half) - vec2<f32>(0.0, -0.08)) * zoom;
        var face = textureSample(art, art_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
        // Свет пробегает по портрету наискось.
        let sweep = q.x + q.y * 0.5 + 0.9 - t * 1.9;
        face += vec3<f32>(1.0, 0.96, 0.85) * exp(-sweep * sweep * 90.0) * 0.35;
        face = mix(face, cut.low.rgb * 0.7, smoothstep(0.26, 0.48, q.y) * 0.55);
        let shine = 0.70 + 0.5 * smoothstep(0.7, 1.0, sin((q.x + q.y) * 5.0 - t * 6.0));
        face = mix(face, vec3<f32>(0.03, 0.03, 0.08), smoothstep(0.062, 0.050, d));
        face = mix(face, GOLD * shine, rim(d, 0.024));
        let mask = smoothstep(0.0, 0.006, d);
        color = mix(color, face, mask);
        alpha = max(alpha, mask);
    }
    return vec4<f32>(color, alpha * cut.a.z);
}
