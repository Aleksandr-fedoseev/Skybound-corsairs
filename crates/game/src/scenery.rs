//! Живой фон боя: слои с качкой и креном (бойцы на палубе двигаются вместе с ней), облака,
//! лучи заката, пылинки в свете, порывы ветра и стайки птиц. Настройки — у фона этапа в
//! `data/battlefield.json` (`stage_backgrounds`), текстуры — `tools/sprites/scenery_fx.py`.

use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use crate::battlefield::UnitModel;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Scenery {
    pub layers: Vec<BgLayer>,
    pub clouds: Vec<Cloud>,
    pub rays: Option<Rays>,
    pub motes: Option<Motes>,
    pub wind: Option<Wind>,
    pub birds: Option<Birds>,
    pub rain: Option<Rain>,
    pub lightning: Option<Lightning>,
}

/// Дождь: капли-черточки падают под углом `angle` (градусы от вертикали, + — влево).
#[derive(Clone, Debug, Deserialize)]
pub struct Rain {
    pub image: String,
    pub count: u32,
    pub speed: [f32; 2],
    pub angle: f32,
    pub length: [f32; 2],
    pub alpha: f32,
    pub z: f32,
}

/// Молния: вспышка на весь экран раз в `every` с (между), с двойным мерцанием.
#[derive(Clone, Debug, Deserialize)]
pub struct Lightning {
    pub every: [f32; 2],
    pub color: [f32; 3],
    pub alpha: f32,
    pub z: f32,
}

/// Слой во весь экран. Волны — [размах, период с].
#[derive(Clone, Debug, Deserialize)]
pub struct BgLayer {
    pub image: String,
    /// Глубина: бойцы — около 8–12 (ниже на экране — ближе), цифры — 50.
    pub z: f32,
    /// Качка вверх-вниз, px.
    #[serde(default)]
    pub bob: [f32; 2],
    /// Крен вокруг `pivot`, градусы.
    #[serde(default)]
    pub roll: [f32; 2],
    /// Снос в сторону, px.
    #[serde(default)]
    pub pan: [f32; 2],
    #[serde(default)]
    pub pivot: [f32; 2],
    /// Сдвиг фазы, с.
    #[serde(default)]
    pub phase: f32,
    /// Слой крупнее экрана, чтобы при движении не открывался край.
    #[serde(default = "one")]
    pub grow: f32,
    /// Бойцы стоят на этом слое и двигаются вместе с ним.
    #[serde(default)]
    pub carries: bool,
}

/// Облако плывёт вправо и возвращается слева.
#[derive(Clone, Debug, Deserialize)]
pub struct Cloud {
    pub image: String,
    pub y: f32,
    pub speed: f32,
    pub z: f32,
    pub scale: f32,
    #[serde(default = "one")]
    pub alpha: f32,
    #[serde(default)]
    pub x: f32,
    /// Оттенок (грозовые облака темнее).
    #[serde(default = "white")]
    pub tint: [f32; 3],
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

/// Лучи солнца во весь экран, яркость дышит между `alpha[0]` и `alpha[1]`.
#[derive(Clone, Debug, Deserialize)]
pub struct Rays {
    pub image: String,
    pub z: f32,
    pub alpha: [f32; 2],
    pub period: f32,
}

/// Пылинки в свете: всплывают и мерцают в области [x0, y0, x1, y1].
#[derive(Clone, Debug, Deserialize)]
pub struct Motes {
    pub image: String,
    pub count: u32,
    pub area: [f32; 4],
    pub size: [f32; 2],
    pub speed: f32,
    pub alpha: f32,
    pub z: f32,
    /// Цвет: тёплая пыль на солнце, под облаками — бирюзовый планктон.
    #[serde(default = "dust")]
    pub tint: [f32; 3],
}

fn dust() -> [f32; 3] {
    [1.0, 0.92, 0.75]
}

/// Порывы ветра: тонкие полосы слева направо.
#[derive(Clone, Debug, Deserialize)]
pub struct Wind {
    pub image: String,
    pub count: u32,
    pub speed: [f32; 2],
    pub y: [f32; 2],
    pub length: [f32; 2],
    pub alpha: f32,
    pub z: f32,
}

/// Стайка птиц раз в `every` с пролетает по небу.
#[derive(Clone, Debug, Deserialize)]
pub struct Birds {
    pub image: String,
    pub every: f32,
    pub flock: [u32; 2],
    pub y: [f32; 2],
    pub speed: f32,
    pub size: f32,
    pub z: f32,
}

fn one() -> f32 {
    1.0
}

fn wave(t: f32, [amp, period]: [f32; 2]) -> f32 {
    if period <= 0.0 { 0.0 } else { amp * (TAU * t / period).sin() }
}

/// Движение слоя: качка, крен, снос.
#[derive(Component, Clone, Copy)]
pub struct Sway {
    z: f32,
    bob: [f32; 2],
    roll: [f32; 2],
    pan: [f32; 2],
    pivot: Vec2,
    phase: f32,
}

impl Sway {
    /// Куда уходит точка слоя `p` и угол слоя.
    fn apply(&self, t: f32, p: Vec2) -> (Vec2, f32) {
        let t = t + self.phase;
        let angle = wave(t, self.roll).to_radians();
        let shift = Vec2::new(wave(t, self.pan), wave(t, self.bob));
        (self.pivot + Vec2::from_angle(angle).rotate(p - self.pivot) + shift, angle)
    }
}

/// Бойцы двигаются вместе с палубой: движение слоя с `carries` (висит на корне поля).
#[derive(Component)]
pub struct DeckSway(Sway);

#[derive(Component)]
pub struct Drift {
    speed: f32,
}

/// Ширина картинки облака не больше этой (px).
const CLOUD_PX: f32 = 640.0;

#[derive(Component)]
pub struct Pulse {
    alpha: [f32; 2],
    period: f32,
}

#[derive(Component)]
pub struct Mote {
    vel: Vec2,
    area: Rect,
    alpha: f32,
    phase: f32,
}

#[derive(Component)]
pub struct Streak {
    cfg: Wind,
}

#[derive(Component)]
pub struct Drop {
    vel: Vec2,
}

/// Вспышка молнии: `wait` — до следующей, `t` — сколько длится текущая.
#[derive(Component)]
pub struct Flash {
    cfg: Lightning,
    wait: f32,
    t: f32,
}

/// Раз в `every` с выпускает стайку; живёт на корне поля.
#[derive(Component)]
pub struct BirdSpawner {
    cfg: Birds,
    timer: Timer,
}

#[derive(Component)]
pub struct Bird {
    speed: f32,
    size: f32,
    phase: f32,
}

/// Случайное 0..1 без внешних зависимостей (картинка, не бой — детерминизм не нужен).
fn rand(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

fn between(seed: &mut u64, [lo, hi]: [f32; 2]) -> f32 {
    lo + (hi - lo) * rand(seed)
}

pub fn spawn(commands: &mut Commands, assets: &AssetServer, root: Entity, sc: &Scenery) {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let add = |commands: &mut Commands, bundle: (Sprite, Transform)| commands.spawn(bundle).id();
    let full = Vec2::new(crate::WIDTH, crate::HEIGHT);

    for layer in &sc.layers {
        let sway = Sway {
            z: layer.z,
            bob: layer.bob,
            roll: layer.roll,
            pan: layer.pan,
            pivot: Vec2::from(layer.pivot),
            phase: layer.phase,
        };
        if layer.carries {
            commands.entity(root).insert(DeckSway(sway));
        }
        let sprite = Sprite { image: assets.load(layer.image.clone()), custom_size: Some(full * layer.grow), ..default() };
        let id = add(commands, (sprite, Transform::from_xyz(0.0, 0.0, layer.z)));
        commands.entity(id).insert(sway);
        commands.entity(root).add_child(id);
    }
    for c in &sc.clouds {
        let [r, g, b] = c.tint;
        let sprite = Sprite { image: assets.load(c.image.clone()), color: Color::srgba(r, g, b, c.alpha), ..default() };
        // Картинки — под экран 1080 px шириной, мир — 540.
        let tf = Transform::from_xyz(c.x, c.y, c.z).with_scale(Vec3::splat(c.scale * 0.5));
        let id = add(commands, (sprite, tf));
        commands.entity(id).insert(Drift { speed: c.speed });
        commands.entity(root).add_child(id);
    }
    if let Some(r) = &sc.rays {
        let sprite = Sprite { image: assets.load(r.image.clone()), custom_size: Some(full), ..default() };
        let id = add(commands, (sprite, Transform::from_xyz(0.0, 0.0, r.z)));
        commands.entity(id).insert(Pulse { alpha: r.alpha, period: r.period });
        commands.entity(root).add_child(id);
    }
    if let Some(m) = &sc.motes {
        let area = Rect::new(m.area[0], m.area[1], m.area[2], m.area[3]);
        for _ in 0..m.count {
            let at = Vec2::new(between(&mut seed, [area.min.x, area.max.x]), between(&mut seed, [area.min.y, area.max.y]));
            let size = between(&mut seed, m.size);
            let sprite = Sprite {
                image: assets.load(m.image.clone()),
                custom_size: Some(Vec2::splat(size)),
                color: Color::srgb_from_array(m.tint),
                ..default()
            };
            let id = add(commands, (sprite, Transform::from_xyz(at.x, at.y, m.z)));
            let vel = Vec2::new(between(&mut seed, [-0.4, 0.6]), between(&mut seed, [0.3, 1.0])) * m.speed;
            let phase = rand(&mut seed) * TAU;
            commands.entity(id).insert(Mote { vel, area, alpha: m.alpha, phase });
            commands.entity(root).add_child(id);
        }
    }
    if let Some(w) = &sc.wind {
        for _ in 0..w.count {
            // Стартуют левее экрана с разным запасом — вылетают вразнобой.
            let x = -crate::WIDTH / 2.0 - between(&mut seed, [0.0, 900.0]);
            let sprite = Sprite { image: assets.load(w.image.clone()), color: Color::WHITE.with_alpha(w.alpha), ..default() };
            let tf = Transform::from_xyz(x, between(&mut seed, w.y), w.z)
                .with_scale(Vec3::new(between(&mut seed, w.length) / 256.0, 0.5, 1.0));
            let id = add(commands, (sprite, tf));
            commands.entity(id).insert(Streak { cfg: w.clone() });
            commands.entity(root).add_child(id);
        }
    }
    if let Some(r) = &sc.rain {
        let dir = Vec2::new(-r.angle.to_radians().sin(), -r.angle.to_radians().cos());
        for _ in 0..r.count {
            let at = Vec2::new(between(&mut seed, [-full.x * 0.7, full.x * 0.9]), between(&mut seed, [-full.y / 2.0, full.y / 2.0 + 100.0]));
            let sprite = Sprite { image: assets.load(r.image.clone()), color: Color::srgba(0.8, 0.85, 1.0, r.alpha), ..default() };
            // Черта текстуры — вдоль x: поворачиваем по направлению падения.
            let tf = Transform::from_xyz(at.x, at.y, r.z)
                .with_rotation(Quat::from_rotation_z(dir.to_angle()))
                .with_scale(Vec3::new(between(&mut seed, r.length) / 256.0, 0.35, 1.0));
            let id = add(commands, (sprite, tf));
            commands.entity(id).insert(Drop { vel: dir * between(&mut seed, r.speed) });
            commands.entity(root).add_child(id);
        }
    }
    if let Some(l) = &sc.lightning {
        let sprite = Sprite { color: Color::NONE, custom_size: Some(full * 1.2), ..default() };
        let id = add(commands, (sprite, Transform::from_xyz(0.0, 0.0, l.z)));
        commands.entity(id).insert(Flash { cfg: l.clone(), wait: l.every[0] * 0.5, t: -1.0 });
        commands.entity(root).add_child(id);
    }
    if let Some(b) = &sc.birds {
        let mut timer = Timer::from_seconds(b.every, TimerMode::Repeating);
        // Первая стайка — вскоре после начала боя.
        timer.set_elapsed(std::time::Duration::from_secs_f32(b.every * 0.7));
        commands.entity(root).insert(BirdSpawner { cfg: b.clone(), timer });
    }
}

type SwayQuery<'w, 's> = Query<'w, 's, (&'static Sway, &'static mut Transform), Without<UnitModel>>;
type ModelQuery<'w, 's> = Query<'w, 's, (&'static UnitModel, &'static mut Transform), Without<Sway>>;
type FlyQuery<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Drift>,
        Option<&'static Mote>,
        Option<&'static Streak>,
        Option<&'static Drop>,
        &'static mut Sprite,
        &'static mut Transform,
    ),
    (Without<Sway>, Without<UnitModel>, Without<Bird>, Without<Pulse>, Without<Flash>),
>;

type LightQuery<'w, 's> = Query<
    'w,
    's,
    (Option<&'static Pulse>, Option<&'static mut Flash>, &'static mut Sprite),
    Or<(With<Pulse>, With<Flash>)>,
>;

/// Движение живого фона.
pub fn animate_scenery(
    time: Res<Time>,
    deck: Query<&DeckSway>,
    mut layers: SwayQuery,
    mut models: ModelQuery,
    mut fly: FlyQuery,
    mut lights: LightQuery,
    mut seed: Local<u64>,
) {
    if *seed == 0 {
        *seed = 0x2545_F491_4F6C_DD1D;
    }
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    let half = crate::WIDTH / 2.0;

    for (sway, mut tf) in &mut layers {
        let (at, angle) = sway.apply(t, Vec2::ZERO);
        tf.translation = at.extend(sway.z);
        tf.rotation = Quat::from_rotation_z(angle);
    }
    if let Ok(DeckSway(sway)) = deck.single() {
        for (model, mut tf) in &mut models {
            let (at, _) = sway.apply(t, model.home);
            tf.translation.x = at.x;
            tf.translation.y = at.y;
        }
    }
    for (pulse, flash, mut sprite) in &mut lights {
        if let Some(pulse) = pulse {
            let k = 0.5 + 0.5 * (TAU * t / pulse.period).sin();
            sprite.color = Color::WHITE.with_alpha(pulse.alpha[0] + (pulse.alpha[1] - pulse.alpha[0]) * k);
        }
        if let Some(mut f) = flash {
            if f.t < 0.0 {
                f.wait -= dt;
                if f.wait <= 0.0 {
                    f.t = 0.0;
                    f.wait = between(&mut seed, f.cfg.every);
                }
            } else {
                f.t += dt;
                // Двойная вспышка: яркая, провал, слабее, затухание.
                let k = match f.t {
                    x if x < 0.06 => 1.0,
                    x if x < 0.12 => 0.25,
                    x if x < 0.2 => 0.8,
                    x if x < 0.6 => 0.8 * (1.0 - (x - 0.2) / 0.4),
                    _ => {
                        f.t = -1.0;
                        0.0
                    }
                };
                let [r, g, b] = f.cfg.color;
                sprite.color = Color::srgba(r, g, b, f.cfg.alpha * k);
            }
        }
    }
    for (drift, mote, streak, drop, mut sprite, mut tf) in &mut fly {
        if let Some(drift) = drift {
            // Картинки облаков не шире CLOUD_PX: уходит целиком — возвращается слева.
            let width = CLOUD_PX * tf.scale.x;
            tf.translation.x += drift.speed * dt;
            if tf.translation.x - width / 2.0 > half {
                tf.translation.x = -half - width / 2.0;
            }
        } else if let Some(m) = mote {
            // Всплывают, чуть виляя; ушли за область — снова снизу.
            tf.translation.x += (m.vel.x + 4.0 * (t * 0.7 + m.phase).sin()) * dt;
            tf.translation.y += m.vel.y * dt;
            if tf.translation.y > m.area.max.y || tf.translation.x > m.area.max.x || tf.translation.x < m.area.min.x {
                tf.translation.y = m.area.min.y;
                tf.translation.x = m.area.min.x + (m.area.max.x - m.area.min.x) * rand(&mut seed);
            }
            let twinkle = 0.35 + 0.65 * (0.5 + 0.5 * (t * 2.3 + m.phase).sin());
            sprite.color = sprite.color.with_alpha(m.alpha * twinkle);
        } else if let Some(d) = drop {
            tf.translation += (d.vel * dt).extend(0.0);
            if tf.translation.y < -crate::HEIGHT / 2.0 - 60.0 || tf.translation.x < -crate::WIDTH {
                tf.translation.y = crate::HEIGHT / 2.0 + between(&mut seed, [20.0, 120.0]);
                tf.translation.x = between(&mut seed, [-crate::WIDTH * 0.5, crate::WIDTH * 0.9]);
            }
        } else if let Some(s) = streak {
            let w = &s.cfg;
            tf.translation.x += between(&mut seed, w.speed) * dt;
            if tf.translation.x - 128.0 * tf.scale.x > half {
                tf.translation.x = -half - between(&mut seed, [100.0, 900.0]);
                tf.translation.y = between(&mut seed, w.y);
                tf.scale.x = between(&mut seed, w.length) / 256.0;
            }
        }
    }
}

/// Стайки птиц: появляются у края, летят через небо, машут крыльями, улетают.
pub fn spawn_birds(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<AssetServer>,
    mut spawners: Query<(Entity, &mut BirdSpawner)>,
    mut birds: Query<(Entity, &Bird, &mut Transform)>,
    mut seed: Local<u64>,
) {
    if *seed == 0 {
        *seed = 0x6A09_E667_F3BC_C909;
    }
    let t = time.elapsed_secs();
    for (root, mut spawner) in &mut spawners {
        if !spawner.timer.tick(time.delta()).just_finished() {
            continue;
        }
        let b = &spawner.cfg;
        let n = between(&mut seed, [b.flock[0] as f32, b.flock[1] as f32 + 0.99]) as u32;
        let leftward = rand(&mut seed) < 0.5;
        let dir = if leftward { -1.0 } else { 1.0 };
        let y0 = between(&mut seed, b.y);
        for i in 0..n {
            // Клин: каждая следующая чуть позади и в стороне, дальние мельче.
            let size = b.size * between(&mut seed, [0.7, 1.1]);
            let x = -dir * (crate::WIDTH / 2.0 + 30.0 + i as f32 * between(&mut seed, [18.0, 32.0]));
            let y = y0 + between(&mut seed, [-25.0, 25.0]);
            let id = commands
                .spawn((
                    Sprite { image: assets.load(b.image.clone()), ..default() },
                    Transform::from_xyz(x, y, b.z).with_scale(Vec3::splat(size / 64.0)),
                    Bird { speed: dir * b.speed * between(&mut seed, [0.9, 1.15]), size, phase: rand(&mut seed) * TAU },
                ))
                .id();
            commands.entity(root).add_child(id);
        }
    }
    for (id, bird, mut tf) in &mut birds {
        tf.translation.x += bird.speed * time.delta_secs();
        tf.translation.y += 6.0 * (t * 1.3 + bird.phase).sin() * time.delta_secs();
        // Взмах: крылья то вверх, то вниз (сжатие по вертикали через ноль).
        let flap = (t * 9.0 + bird.phase).sin();
        tf.scale = Vec3::new(bird.size / 64.0, bird.size / 64.0 * (0.25 + 0.75 * flap), 1.0);
        if tf.translation.x.abs() > crate::WIDTH / 2.0 + 200.0 {
            commands.entity(id).despawn();
        }
    }
}
