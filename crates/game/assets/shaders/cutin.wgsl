// Врезка поперёк экрана: косая полоса стихии, бегущие блики, золотые кромки, слева — портрет героя.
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

@fragment
fn fragment(in: In) -> @location(0) vec4<f32> {
    let t = cut.a.x;
    let uv = in.uv;
    // Косая полоса: справа выше, чем слева.
    let top = mix(0.24, 0.08, uv.x);
    let bottom = mix(0.94, 0.78, uv.x);
    let v = (uv.y - top) / (bottom - top);
    let edge = min(uv.y - top, bottom - uv.y); // > 0 — внутри
    let inside = smoothstep(0.0, 0.012, edge);
    let along = uv.x * cut.b.x;

    // Блики несутся вдоль полосы: длинные пряди двух скоростей.
    let slow = noise(vec2<f32>(along * 0.9 - t * 3.2, v * 9.0));
    let fast = noise(vec2<f32>(along * 1.5 - t * 9.0, v * 34.0));
    let streak = smoothstep(0.62, 0.95, fast) * 0.8 + smoothstep(0.5, 0.95, slow) * 0.45;
    let core = 1.0 - abs(v * 2.0 - 1.0);
    var color = mix(vec3<f32>(0.012, 0.022, 0.06), cut.low.rgb, 0.10 + 0.85 * core * (0.35 + 0.65 * slow));
    color += cut.high.rgb * streak * (0.18 + 0.5 * core);

    // Портрет слева: въезжает, срезан наискось, край светится стихией.
    if cut.a.w > 0.5 {
        let slide = 0.05 * t + 0.35 * (1.0 - cut.a.y);
        let wide = 0.46;
        let p = vec2<f32>((uv.x + slide) / wide, 0.0);
        let tall = wide * cut.b.x * cut.b.y; // высота портрета в высотах полосы
        let q = vec2<f32>(p.x, 0.15 + (uv.y - 0.10) / tall);
        let side = wide * 0.93 - 0.10 * uv.y - uv.x - slide * 0.5;
        let mask = smoothstep(0.0, 0.10, side);
        let face = textureSample(art, art_sampler, clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
        color = mix(color, face.rgb * 1.06, mask * face.a);
        color += cut.high.rgb * exp(-abs(side - 0.03) * 38.0) * 0.55;
    }

    // Золотые кромки с пробегающим светом и сияние за краем.
    let glint = 0.55 + 0.45 * smoothstep(0.75, 1.0, sin(along * 1.4 - t * 7.0));
    let rim = exp(-abs(edge - 0.018) * 130.0);
    color = mix(color, vec3<f32>(1.0, 0.78, 0.36) * (0.8 + 0.7 * glint), clamp(rim, 0.0, 1.0));
    let halo = exp(min(edge, 0.0) * 34.0) * 0.55 * (1.0 - inside);
    color = mix(color, cut.high.rgb, 1.0 - inside);

    // Раскрывается слева направо рваным краем.
    let wipe = smoothstep(0.0, 0.08, cut.a.y * 1.25 - uv.x + 0.10 * (noise(vec2<f32>(uv.y * 14.0, t * 4.0)) - 0.5));
    let tail = smoothstep(0.0, 0.05, uv.x + 0.05) * smoothstep(1.03, 0.90, uv.x);
    let alpha = (inside * 0.96 + halo) * wipe * tail * cut.a.z;
    return vec4<f32>(color, alpha);
}
