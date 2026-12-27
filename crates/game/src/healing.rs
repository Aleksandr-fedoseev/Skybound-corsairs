//! Эффекты Мэй. «Перевязка» — светящийся бинт летит из её руки к союзнику, обвивает его витками и
//! тает искрами. «Целебный бриз» — над головой лопается колба, и зелёный вихрь с листьями обходит
//! весь отряд. «Едкая склянка» — на враге остаётся шипящее облако и капли.
//! Кого лечит и когда — по событиям боя (`release` и `hand` — в data/spells.json), остальное — в
//! data/healing.json.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use battle_core::{Event, UnitId};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{UnitModel, Z_FLOATING};
use crate::lead_rain::{image, mote};
use crate::spells::{SpellFx, SpellRoot, helped};
use crate::wind::WindMaterial;

const Z_FRONT: f32 = Z_FLOATING - 6.0;
/// За бойцами, над палубой и затемнением неба.
const Z_BEHIND: f32 = 3.0;
const GREEN: Color = Color::srgb(0.45, 1.0, 0.55);
const MINT: Color = Color::srgb(0.8, 1.0, 0.86);
const ACID: Color = Color::srgb(0.62, 0.95, 0.25);
const GLASS: Color = Color::srgba(0.85, 1.0, 0.95, 0.9);
/// Насколько круги на палубе сплющены: смотрим сверху-сбоку.
pub(crate) const FLAT: f32 = 0.32;

#[derive(Deserialize)]
struct Tune {
    /// Бинт: полёт, обвивание, сколько держится и тает (с); витков; ширина и волна в ростах.
    bandage_fly: f32,
    bandage_turns: f32,
    bandage_wrap: f32,
    bandage_hold: f32,
    bandage_fade: f32,
    bandage_width: f32,
    bandage_wave: f32,
    /// Вихрь: длительность (с), оборотов в секунду, струй, длина струи (рад), ширина и высота в ростах.
    breeze_time: f32,
    breeze_spin: f32,
    breeze_streams: usize,
    breeze_arc: f32,
    breeze_width: f32,
    breeze_height: f32,
    leaves: usize,
    leaf_size: f32,
    /// Осколков у колбы; клубов у едкого облака и сколько оно висит (с).
    shards: usize,
    acid_puffs: usize,
    acid_time: f32,
}

static TUNE: LazyLock<Tune> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/healing.json")).expect("data/healing.json корректен")
});

fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

pub(crate) fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Бинт одному союзнику: лента одна, ближняя половина витков перед бойцом, дальняя — за ним.
#[derive(Component)]
pub struct Bandage {
    age: f32,
    from: Vec2,
    unit: UnitId,
    feet: Vec2,
    h: f32,
    near: Entity,
    far: Entity,
    sparkled: bool,
}

/// Вихрь вокруг отряда.
#[derive(Component)]
pub struct Breeze {
    age: f32,
    center: Vec2,
    radius: f32,
    h: f32,
    flask: Vec2,
    burst: bool,
    near: Entity,
    far: Entity,
    allies: Vec<(Vec2, f32)>,
    debt: f32,
}

/// Лист в вихре: свой круг, высота и вращение.
#[derive(Component)]
pub struct Leaf {
    breeze: Entity,
    phase: f32,
    orbit: f32,
    lift: f32,
    speed: f32,
    spin: f32,
    size: f32,
}

/// Поперечный профиль: место от оси (−1…1) и непрозрачность.
const CLOTH: [(f32, f32); 4] = [(-1.0, 0.0), (-0.72, 1.0), (0.72, 1.0), (1.0, 0.0)];

/// Лента: точки оси, ширина поперёк, цвет; рвётся там, где часть ушла за бойца.
#[derive(Default)]
pub(crate) struct Ribbon {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    /// Для ветра: номер струи и место вдоль неё, поперёк −1…1 (цвет считает шейдер).
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Ribbon {
    /// Лоскут между двумя сечениями; `edge` — профиль поперёк: ткань плотная, ветер тает к краям.
    fn quad(&mut self, a: (Vec2, Vec2, [f32; 4]), b: (Vec2, Vec2, [f32; 4]), edge: &[(f32, f32)]) {
        let i = self.positions.len() as u32;
        for (at, side, color) in [a, b] {
            for &(k, alpha) in edge {
                let p = at + side * k;
                self.positions.push([p.x, p.y, 0.0]);
                self.colors.push([color[0], color[1], color[2], color[3] * alpha]);
            }
        }
        let n = edge.len() as u32;
        for s in 0..n - 1 {
            let (p, q) = (i + s, i + n + s);
            self.indices.extend_from_slice(&[p, q, p + 1, p + 1, q, q + 1]);
        }
    }

    /// Кусок струи ветра: сечения с местом вдоль струи.
    pub(crate) fn gust(&mut self, a: (Vec2, Vec2, f32), b: (Vec2, Vec2, f32)) {
        let i = self.positions.len() as u32;
        for (at, side, along) in [a, b] {
            for k in [-1.0, 1.0] {
                let p = at + side * k;
                self.positions.push([p.x, p.y, 0.0]);
                self.colors.push([1.0; 4]);
                self.uvs.push([along, k]);
            }
        }
        self.indices.extend_from_slice(&[i, i + 2, i + 1, i + 1, i + 2, i + 3]);
    }

    pub(crate) fn mesh(mut self) -> Mesh {
        let count = self.positions.len();
        self.uvs.resize(count, [0.0; 2]);
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Пустая лента: пока нечего рисовать, у сетки один прозрачный лоскут.
pub(crate) fn blank() -> Mesh {
    let mut r = Ribbon::default();
    r.quad((Vec2::ZERO, Vec2::ZERO, [0.0; 4]), (Vec2::ZERO, Vec2::ZERO, [0.0; 4]), &CLOTH);
    r.mesh()
}

pub(crate) fn or_blank(r: Ribbon) -> Mesh {
    if r.positions.is_empty() { blank() } else { r.mesh() }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_healing(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    models: Query<&UnitModel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut winds: ResMut<Assets<WindMaterial>>,
    time: Res<Time>,
) {
    let tune = &*TUNE;
    for Shown { event, .. } in shown.read() {
        let Event::AbilityUsed { unit, kind, .. } = event else {
            continue;
        };
        let actor = screen.battle.unit(*unit);
        let Some(spell) = screen.field.spells.get(&actor.def.id, *kind) else {
            continue;
        };
        let place = |id: UnitId| models.iter().find(|m| m.id == id).map(|m| (m.home, m.body_h, m.facing));
        let Some((home, s, facing)) = place(*unit) else {
            continue;
        };
        let release = spell.release.unwrap_or(0.5);
        let [ahead, up] = spell.hand.unwrap_or([0.3, 0.7]);
        let hand = home + Vec2::new(facing * s * ahead, s * up);
        let paint = materials.add(Color::WHITE);
        let mut layer = |commands: &mut Commands, z: f32| {
            commands
                .spawn((SpellRoot, Mesh2d(meshes.add(blank())), MeshMaterial2d(paint.clone()), Transform::from_xyz(0.0, 0.0, z)))
                .id()
        };
        match spell.fx {
            Some(SpellFx::Bandage) => {
                for (id, _) in helped(&screen.queue, *unit) {
                    let Some((feet, h, _)) = place(id) else {
                        continue;
                    };
                    let (near, far) = (layer(&mut commands, Z_FRONT), layer(&mut commands, Z_BEHIND));
                    commands.spawn((
                        SpellRoot,
                        Bandage { age: -release, from: hand, unit: id, feet, h, near, far, sparkled: false },
                    ));
                }
            }
            Some(SpellFx::Breeze) => {
                let allies: Vec<(Vec2, f32)> = models
                    .iter()
                    .filter(|m| screen.battle.unit(m.id).side == actor.side && screen.shown_hp[m.id.0] > 0)
                    .map(|m| (m.home, m.body_h))
                    .collect();
                let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
                for (at, _) in &allies {
                    lo = lo.min(*at);
                    hi = hi.max(*at);
                }
                let center = (lo + hi) * 0.5;
                let radius = ((hi.x - lo.x) * 0.5 + s * 0.55).max((hi.y - lo.y) * 0.5 / FLAT * 0.62).max(s);
                let air = winds.add(WindMaterial::healing());
                let mut stream = |z: f32| {
                    commands
                        .spawn((SpellRoot, Mesh2d(meshes.add(blank())), MeshMaterial2d(air.clone()), Transform::from_xyz(0.0, 0.0, z)))
                        .id()
                };
                let (near, far) = (stream(Z_FRONT), stream(Z_BEHIND));
                let breeze = commands
                    .spawn((
                        SpellRoot,
                        Breeze { age: -release, center, radius, h: s, flask: hand, burst: false, near, far, allies, debt: 0.0 },
                    ))
                    .id();
                let mut seed = (time.elapsed_secs() * 1000.0) as u32 | 1;
                for _ in 0..tune.leaves {
                    let size = s * tune.leaf_size * (0.6 + 0.7 * next(&mut seed));
                    commands.spawn((
                        SpellRoot,
                        Leaf {
                            breeze,
                            phase: TAU * next(&mut seed),
                            orbit: 0.45 + 0.65 * next(&mut seed),
                            lift: next(&mut seed),
                            speed: 0.8 + 0.5 * next(&mut seed),
                            spin: 3.0 + 6.0 * next(&mut seed),
                            size,
                        },
                        image(&assets, "fx/vfx/leaf.png", Vec2::new(size, size * 0.5), Color::NONE),
                        Transform::from_xyz(center.x, center.y, Z_FRONT + 0.2),
                    ));
                }
            }
            _ => {}
        }
    }
}

/// Точка бинта: `u` от 0 (рука) до 1 (бок союзника), дальше до 2 — витки снизу вверх.
/// Возвращает ось, полуширину и лежит ли виток за бойцом.
fn bandage_at(b: &Bandage, u: f32, t: f32) -> (Vec2, Vec2, bool) {
    let tune = &*TUNE;
    let half = tune.bandage_width * b.h * 0.5;
    let start = b.feet + Vec2::new(-0.27 * b.h, 0.26 * b.h);
    if u < 1.0 {
        let along = (start - b.from).normalize_or(Vec2::X);
        let across = along.perp();
        let wave = (u * 9.0 - t * 14.0).sin() * tune.bandage_wave * b.h * (PI * u).sin();
        let at = b.from.lerp(start, u) + Vec2::Y * (PI * u).sin() * b.h * 0.35 + across * wave;
        // Лента перекручивается в полёте, у цели ложится ровно.
        let twist = 0.45 + 0.55 * (u * 7.0 - t * 9.0).cos().abs();
        return (at, across.lerp(Vec2::Y, smooth(u * 2.0 - 1.0)) * half * twist, false);
    }
    let k = u - 1.0;
    let angle = PI + k * tune.bandage_turns * TAU;
    let wide = b.h * (0.27 - 0.05 * k);
    let at = b.feet + Vec2::new(angle.cos() * wide, b.h * (0.26 + 0.5 * k) + angle.sin() * wide * FLAT);
    (at, Vec2::Y * half * (0.55 + 0.45 * angle.sin().abs()), angle.sin() > 0.0)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate_healing(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    models: Query<&UnitModel>,
    mut bandages: Query<(Entity, &mut Bandage)>,
    mut breezes: Query<(Entity, &mut Breeze), Without<Leaf>>,
    mut leaves: Query<(Entity, &Leaf, &mut Transform, &mut Sprite)>,
    handles: Query<&Mesh2d>,
    airs: Query<&MeshMaterial2d<WindMaterial>>,
    mut stores: (ResMut<Assets<Mesh>>, ResMut<Assets<WindMaterial>>),
    mut screen_fx: ResMut<crate::fx::ScreenFx>,
) {
    let tune = &*TUNE;
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let mut seed = (time.elapsed_secs() * 7873.0) as u32 | 1;
    let (meshes, winds) = (&mut stores.0, &mut stores.1);
    let mut put = |entity: Entity, mesh: Mesh| {
        if let Ok(handle) = handles.get(entity) {
            let _ = meshes.insert(&handle.0, mesh);
        }
    };
    for (entity, mut b) in &mut bandages {
        b.age += dt;
        if b.age < 0.0 {
            continue;
        }
        if let Some(m) = models.iter().find(|m| m.id == b.unit) {
            b.feet = m.home + m.away;
        }
        let t = b.age;
        let wrapped = tune.bandage_fly + tune.bandage_wrap;
        let head = if t < tune.bandage_fly { smooth(t / tune.bandage_fly) } else { 1.0 + ((t - tune.bandage_fly) / tune.bandage_wrap).min(1.0) };
        let tail = smooth((t - tune.bandage_fly * 0.7) / tune.bandage_wrap);
        let fade = 1.0 - smooth((t - wrapped - tune.bandage_hold) / tune.bandage_fade);
        const STEPS: usize = 96;
        let (mut near, mut far) = (Ribbon::default(), Ribbon::default());
        let point = |u: f32| {
            let (at, side, behind) = bandage_at(&b, u, t);
            let light = if behind { 0.62 } else { 1.0 };
            let glow = 0.5 + 0.5 * (u * 11.0 - t * 10.0).sin();
            (at, side, [light * (0.93 - 0.18 * glow), light, light * (0.93 - 0.12 * glow), fade], behind)
        };
        for i in 0..STEPS {
            let u = |k: usize| tail + (head - tail) * k as f32 / STEPS as f32;
            let (p, q) = (point(u(i)), point(u(i + 1)));
            let part = if p.3 { &mut far } else { &mut near };
            part.quad((p.0, p.1, p.2), (q.0, q.1, q.2), &CLOTH);
        }
        put(b.near, or_blank(near));
        put(b.far, or_blank(far));
        // Кончик бинта роняет искры.
        if t < wrapped && next(&mut seed) < dt * 45.0 {
            let (at, ..) = bandage_at(&b, head, t);
            let size = b.h * (0.06 + 0.06 * next(&mut seed));
            commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 1.6), GREEN), at, Z_FRONT + 0.3, 0.5, Vec2::new(0.0, b.h * 0.3), 0.0, -0.5, 0.0, false));
        }
        if t >= wrapped && !b.sparkled {
            b.sparkled = true;
            let center = b.feet + Vec2::Y * b.h * 0.5;
            commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(b.h * 1.5), GREEN.with_alpha(0.7)), center, Z_FRONT - 0.2, 0.5, Vec2::ZERO, 0.0, 0.4, 0.0, false));
            for _ in 0..6 {
                let at = b.feet + Vec2::new((next(&mut seed) - 0.5) * b.h * 0.6, b.h * (0.2 + 0.5 * next(&mut seed)));
                cross(&mut commands, at, b.h * (0.07 + 0.05 * next(&mut seed)), b.h);
            }
        }
        if fade <= 0.0 {
            for e in [b.near, b.far, entity] {
                commands.entity(e).despawn();
            }
        }
    }
    for (entity, mut b) in &mut breezes {
        b.age += dt;
        let t = b.age;
        if t < 0.0 {
            continue;
        }
        let h = b.h;
        if !b.burst {
            b.burst = true;
            screen_fx.shake(0.18, 5.0);
            screen_fx.darken(tune.breeze_time, 0.35);
            commands.spawn(mote(image(&assets, "fx/vfx/splash.png", Vec2::splat(h * 1.0), Color::WHITE), b.flask, Z_FRONT + 0.5, 0.45, Vec2::ZERO, 0.0, 0.7, 0.0, false));
            commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(h * 2.4), MINT), b.flask, Z_FRONT + 0.4, 0.35, Vec2::ZERO, 0.0, 0.7, 0.0, false));
            for _ in 0..tune.shards {
                let v = Vec2::from_angle(TAU * next(&mut seed)) * h * (1.2 + 1.8 * next(&mut seed)) + Vec2::Y * h;
                let size = Vec2::new(h * (0.03 + 0.05 * next(&mut seed)), h * 0.03);
                commands.spawn(mote(Sprite::from_color(GLASS, size), b.flask, Z_FRONT + 0.6, 0.7, v, h * 5.0, 0.0, 14.0 * (next(&mut seed) - 0.5), false));
            }
        }
        let grow = smooth(t / 0.4);
        let fade = 1.0 - smooth((t - tune.breeze_time + 0.5) / 0.5);
        let (mut near, mut far) = (Ribbon::default(), Ribbon::default());
        const STEPS: usize = 30;
        for i in 0..tune.breeze_streams {
            let k = i as f32 / tune.breeze_streams as f32;
            let lead = TAU * (k * 1.618 + t * tune.breeze_spin * (0.85 + 0.3 * k));
            let point = |j: usize| {
                let q = j as f32 / STEPS as f32;                     // 0 — хвост, 1 — голова струи
                let angle = lead - tune.breeze_arc * (1.0 - q);
                let wide = b.radius * (0.7 + 0.35 * k) * (0.35 + 0.65 * grow);
                let high = h * tune.breeze_height * (0.06 + 0.94 * k) * grow + h * 0.10 * (angle * 2.0 + t * 3.0).sin();
                let at = b.center + Vec2::new(angle.cos() * wide, angle.sin() * wide * FLAT + high);
                let body = 0.35 + 0.65 * (PI * q.powf(1.5)).sin();
                (at, Vec2::Y * h * tune.breeze_width * 0.5 * body, i as f32 + q * 0.999, angle.sin() > 0.0)
            };
            for j in 0..STEPS {
                let (p, q) = (point(j), point(j + 1));
                let part = if p.3 { &mut far } else { &mut near };
                part.gust((p.0, p.1, p.2), (q.0, q.1, q.2));
            }
        }
        put(b.near, or_blank(near));
        put(b.far, or_blank(far));
        if let Some(mut m) = airs.get(b.near).ok().and_then(|air| winds.get_mut(&air.0)) {
            m.a = Vec4::new(t, fade * grow, 0.0, 0.0);
        }
        // Над каждым союзником поднимаются кресты и искры.
        b.debt += dt * 5.0 * b.allies.len() as f32 * fade * grow;
        while b.debt >= 1.0 {
            b.debt -= 1.0;
            let (at, size) = b.allies[(next(&mut seed) * b.allies.len() as f32) as usize % b.allies.len()];
            let p = at + Vec2::new((next(&mut seed) - 0.5) * size * 0.7, size * 0.5 * next(&mut seed));
            if next(&mut seed) < 0.45 {
                cross(&mut commands, p, size * (0.06 + 0.05 * next(&mut seed)), size);
            } else {
                commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 0.13), GREEN), p, Z_FRONT + 0.3, 0.8, Vec2::Y * size * 0.6, 0.0, -0.4, 0.0, false));
            }
        }
        if fade <= 0.0 {
            for e in [b.near, b.far, entity] {
                commands.entity(e).despawn();
            }
        }
    }
    for (entity, leaf, mut transform, mut sprite) in &mut leaves {
        let Ok((_, b)) = breezes.get(leaf.breeze) else {
            commands.entity(entity).despawn();
            continue;
        };
        let t = b.age;
        if t <= 0.0 {
            continue;
        }
        let grow = smooth(t / 0.45);
        let fade = 1.0 - smooth((t - tune.breeze_time + 0.45) / 0.45);
        let angle = leaf.phase + TAU * tune.breeze_spin * leaf.speed * t;
        let wide = b.radius * leaf.orbit * (0.25 + 0.75 * grow);
        let high = b.h * tune.breeze_height * (leaf.lift + 0.25 * t) * grow;
        transform.translation = (b.center + Vec2::new(angle.cos() * wide, angle.sin() * wide * FLAT + high))
            .extend(if angle.sin() > 0.0 { Z_BEHIND + 0.2 } else { Z_FRONT + 0.2 });
        // Лист кувыркается: поворот и «ребро» к зрителю.
        transform.rotation = Quat::from_rotation_z(angle + 0.6 * (t * leaf.spin).sin());
        sprite.custom_size = Some(Vec2::new(leaf.size, leaf.size * 0.5 * (0.25 + 0.75 * (t * leaf.spin).cos().abs())));
        sprite.color = Color::WHITE.with_alpha(grow * fade);
    }
}

/// Маленький зелёный крест: всплывает и тает.
fn cross(commands: &mut Commands, at: Vec2, size: f32, h: f32) {
    for bar in [Vec2::new(size, size * 0.34), Vec2::new(size * 0.34, size)] {
        commands.spawn(mote(Sprite::from_color(MINT, bar), at, Z_FRONT + 0.5, 0.9, Vec2::Y * h * 0.45, 0.0, 0.1, 0.0, false));
    }
}

/// Склянка разбилась о врага: едкое облако оседает и шипит, брызжут капли и осколки.
pub(crate) fn acid(commands: &mut Commands, assets: &AssetServer, feet: Vec2, h: f32, seed: &mut u32) {
    let tune = &*TUNE;
    for k in 0..tune.acid_puffs {
        let x = (k as f32 / (tune.acid_puffs.max(2) - 1) as f32 - 0.5) * h * 0.8;
        let at = feet + Vec2::new(x, h * (0.1 + 0.4 * next(seed)));
        let size = h * (0.32 + 0.24 * next(seed));
        let v = Vec2::new(x * 0.5, h * (0.10 + 0.22 * next(seed)));
        commands.spawn(mote(image(assets, "fx/vfx/mist.png", Vec2::splat(size), ACID.with_alpha(0.55)), at, Z_FRONT - 0.5 + 0.01 * k as f32, tune.acid_time * (0.7 + 0.5 * next(seed)), v, 0.0, 0.8, next(seed) - 0.5, false));
    }
    for _ in 0..9 {
        let v = Vec2::from_angle(0.4 + 2.3 * next(seed)) * h * (1.4 + 1.6 * next(seed));
        let size = h * (0.035 + 0.035 * next(seed));
        commands.spawn(mote(image(assets, "fx/glow.png", Vec2::splat(size * 2.4), ACID), feet + Vec2::Y * h * 0.45, Z_FRONT, 0.5, v, h * 6.0, -0.3, 0.0, false));
        let v = Vec2::from_angle(0.4 + 2.3 * next(seed)) * h * (1.0 + 1.4 * next(seed));
        commands.spawn(mote(Sprite::from_color(GLASS, Vec2::new(size, size * 0.5)), feet + Vec2::Y * h * 0.45, Z_FRONT, 0.5, v, h * 6.0, 0.0, 12.0, false));
    }
}
