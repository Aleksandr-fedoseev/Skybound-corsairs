//! «Картечь» — умение Каи, и живой огонь на горящих бойцах.
//!
//! На пируэте она выхватывает картечницу — короткое ружьё с раструбом — и бьёт одним залпом: сноп
//! огня и дыма из ствола, веер раскалённой картечи через всю вражескую палубу, враги вспыхивают по
//! очереди. Горение видно, пока держится статус: живое пламя обнимает бойца (слой за ним и слой у
//! ног), летят искры; урон от огня — вспышка, погас — дымок.
//! Время попаданий — по событиям боя, остальное — в data/grapeshot.json.

use std::sync::LazyLock;

use battle_core::{Event, StatusKind, UnitId};
use bevy::prelude::*;
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{Rig, UnitModel, Z_FLOATING};
use crate::fire::FireMaterial;
use crate::lead_rain::{fan_mesh, hit_times, image, mote, streak};
use crate::spells::{SpellFx, SpellRoot};

const Z_FX: f32 = Z_FLOATING - 3.0;
const Z_CONE: f32 = Z_FLOATING - 8.0;
/// Раскалённая дробь, её белое ядро, жар, дым пороха, дерево палубы.
const HOT: Color = Color::srgb(1.0, 0.72, 0.3);
const CORE: Color = Color::srgb(1.0, 0.96, 0.8);
const HEAT: Color = Color::srgb(1.0, 0.45, 0.12);
const SMOKE: Color = Color::srgba(0.42, 0.38, 0.38, 0.62);
const WOOD: Color = Color::srgb(0.55, 0.38, 0.22);

#[derive(Deserialize)]
struct Tune {
    /// Дробин в бойца и мимо; полёт (с); за сколько веер проходит палубу; толщина — в ростах Каи.
    pellets: usize,
    strays: usize,
    flight: f32,
    sweep: f32,
    width: f32,
    cone_alpha: f32,
    cone_time: f32,
    shake_px: f32,
    shake_time: f32,
    /// Сколько подожжённый полыхает сразу после попадания (дальше горит статус).
    ignite: f32,
    /// Пламя: высота в ростах бойца, скорость течения; искр в секунду.
    fire_size: f32,
    /// На сколько выше пламя в первый миг (доля) — потом оседает; непрозрачность.
    fire_burst: f32,
    fire_alpha: f32,
    fire_speed: f32,
    embers: f32,
}

static TUNE: LazyLock<Tune> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/grapeshot.json")).expect("data/grapeshot.json корректен")
});

#[derive(Clone, Copy)]
enum Bit {
    Blast { gun: Vec2, dir: Vec2 },
    Pellet { from: Vec2, to: Vec2, core: bool },
    /// Дробь в бойце: вспышка, искры, он загорается.
    Hit { unit: UnitId },
    Deck { at: Vec2, size: f32 },
}

/// Расписание залпа от начала умения.
#[derive(Component)]
pub struct Grapeshot {
    age: f32,
    steps: Vec<(f32, Bit)>,
    stature: f32,
    muzzle: Vec2,
}

/// Жаркая дымка веера: вспыхивает и быстро тает.
#[derive(Component)]
pub struct Cone {
    age: f32,
    start: f32,
}

/// Горит на модели бойца: статус или только что поймал картечь.
#[derive(Component)]
pub struct Aflame {
    /// Ещё сколько секунд полыхает от попадания и сколько уже горит.
    fresh: f32,
    age: f32,
    /// Вспышка от урона огнём: 1 → 0.
    flare: f32,
    /// Долг по искрам: дробная часть копится между кадрами.
    debt: f32,
    layers: Vec<Entity>,
}

/// Слой пламени на горящем: за бойцом или у ног перед ним.
#[derive(Component)]
pub struct FireLayer {
    front: bool,
    phase: f32,
}

fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// Запускает «Картечь», когда экран показал умение с этим эффектом.
pub fn spawn_grapeshot(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    models: Query<&UnitModel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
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
        if spell.fx != Some(SpellFx::Grapeshot) {
            continue;
        }
        let place = |id: UnitId| models.iter().find(|m| m.id == id).map(|m| (m.home, m.body_h, m.facing));
        let Some((home, s, facing)) = place(*unit) else {
            continue;
        };
        let windup = screen.windup(*unit, *kind);
        let hits: Vec<(UnitId, f32, Vec2, f32)> = hit_times(&screen, *unit, windup)
            .into_iter()
            .filter_map(|(id, t)| place(id).map(|(at, h, _)| (id, t, at, h)))
            .collect();
        if hits.is_empty() {
            continue;
        }
        let release = spell.release.unwrap_or(windup - tune.flight);
        let [ahead, up] = spell.hand.unwrap_or([0.5, 0.45]);
        let muzzle = home + Vec2::new(facing * s * ahead, s * up);
        let mut seed = (time.elapsed_secs() * 1000.0) as u32 | 1;
        let mut steps: Vec<(f32, Bit)> = Vec::new();
        let left = hits.iter().map(|h| h.2.x - h.3 * 0.7).fold(f32::MAX, f32::min);
        let right = hits.iter().map(|h| h.2.x + h.3 * 0.7).fold(f32::MIN, f32::max);
        let low = hits.iter().map(|h| h.2.y).fold(f32::MAX, f32::min);
        let high = hits.iter().map(|h| h.2.y).fold(f32::MIN, f32::max);
        let aim = Vec2::new((left + right) * 0.5, (low + high) * 0.5 + s * 0.35);
        steps.push((release, Bit::Blast { gun: muzzle, dir: (aim - muzzle).normalize_or(Vec2::X * facing) }));
        for &(id, t, at, h) in &hits {
            for k in 0..tune.pellets {
                let p = at + Vec2::new((next(&mut seed) - 0.5) * h * 0.6, h * (0.12 + 0.78 * next(&mut seed)));
                let land = t + (next(&mut seed) - 0.5) * 0.06;
                steps.push(((land - tune.flight).max(release), Bit::Pellet { from: muzzle, to: p, core: k % 3 == 0 }));
            }
            steps.push((t, Bit::Hit { unit: id }));
        }
        // Мимо — по доскам вокруг.
        for i in 0..tune.strays {
            let k = (i as f32 + next(&mut seed)) / tune.strays as f32;
            let p = Vec2::new(left + (right - left) * k, low - s * 0.1 + (high - low + s * 0.15) * next(&mut seed));
            let start = release + tune.sweep * next(&mut seed);
            steps.push((start, Bit::Pellet { from: muzzle, to: p, core: i % 5 == 0 }));
            steps.push((start + tune.flight, Bit::Deck { at: p, size: s }));
        }
        // Веер жара от раструба на всю палубу.
        let mut angles: Vec<f32> = Vec::new();
        let mut radius: f32 = 0.0;
        for &(_, _, at, h) in &hits {
            for p in [at + Vec2::new(-h * 0.7, 0.0), at + Vec2::new(h * 0.7, -h * 0.1), at + Vec2::Y * h * 1.05] {
                let d = p - muzzle;
                angles.push(d.to_angle());
                radius = radius.max(d.length());
            }
        }
        let lo = angles.iter().copied().fold(f32::MAX, f32::min) - 0.08;
        let hi = angles.iter().copied().fold(f32::MIN, f32::max) + 0.08;
        commands.spawn((
            SpellRoot,
            Cone { age: 0.0, start: release },
            Mesh2d(meshes.add(fan_mesh(muzzle, lo, hi, radius * 1.1))),
            MeshMaterial2d(materials.add(Color::WHITE.with_alpha(0.0))),
            Transform::from_xyz(0.0, 0.0, Z_CONE),
        ));
        commands.spawn((SpellRoot, Grapeshot { age: 0.0, steps, stature: s, muzzle }));
    }
}

/// Залп во времени: искры пируэта, вспышки стволов, дробь, попадания, щепки, дымка веера.
#[allow(clippy::too_many_arguments)]
pub fn animate_grapeshot(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut shots: Query<(Entity, &mut Grapeshot)>,
    mut cones: Query<(Entity, &mut Cone, &MeshMaterial2d<ColorMaterial>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut models: Query<(Entity, &UnitModel, Option<&mut Aflame>)>,
    mut screen_fx: ResMut<crate::fx::ScreenFx>,
) {
    let tune = &*TUNE;
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let mut seed = (time.elapsed_secs() * 7907.0) as u32 | 1;
    for (entity, mut shot) in &mut shots {
        shot.age += dt;
        let age = shot.age;
        let due: Vec<Bit> = shot.steps.iter().filter(|(t, _)| *t <= age).map(|(_, b)| *b).collect();
        shot.steps.retain(|(t, _)| *t > age);
        let s = shot.stature;
        for bit in due {
            match bit {
                Bit::Blast { gun, dir } => {
                    screen_fx.shake(tune.shake_time, tune.shake_px);
                    // Сноп огня: рисунок вспышки (пламя остриём влево) развёрнут по стволу, слоями.
                    for (len, wide, life, push) in [(1.35, 0.8, 0.2, 0.9), (0.85, 0.62, 0.13, 0.4)] {
                        let len = s * len;
                        let mut flash = image(&assets, "fx/vfx/muzzle.png", Vec2::new(len, len * wide), Color::WHITE);
                        flash.rect = Some(Rect::new(0.0, 0.0, 238.0, 192.0));
                        flash.flip_x = true;
                        let at = gun + dir * len * 0.46;
                        commands
                            .spawn(mote(flash, at, Z_FX + 0.5, life, dir * s * push, 0.0, 0.5, 0.0, false))
                            .insert(Transform::from_xyz(at.x, at.y, Z_FX + 0.5 - len * 0.001).with_rotation(Quat::from_rotation_z(dir.to_angle())));
                    }
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(s * 2.0), HOT), gun + dir * s * 0.3, Z_FX + 0.4, 0.24, Vec2::ZERO, 0.0, 0.6, 0.0, false));
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(s * 0.8), CORE), gun, Z_FX + 0.55, 0.12, Vec2::ZERO, 0.0, 0.6, 0.0, false));
                    for k in 0..9 {
                        let v = Vec2::from_angle((next(&mut seed) - 0.5) * 0.8).rotate(dir) * s * (0.3 + 0.12 * k as f32);
                        let size = s * (0.3 + 0.25 * next(&mut seed));
                        commands.spawn(mote(image(&assets, "fx/vfx/smoke.png", Vec2::splat(size), SMOKE), gun + v * 0.5, Z_FX - 0.4, 0.8 + 0.5 * next(&mut seed), v + Vec2::Y * s * 0.2, 0.0, 1.3, next(&mut seed) - 0.5, false));
                    }
                    for _ in 0..18 {
                        let v = Vec2::from_angle((next(&mut seed) - 0.5) * 1.1).rotate(dir) * s * (2.0 + 3.4 * next(&mut seed));
                        commands.spawn(mote(Sprite::from_color(HOT, Vec2::new(s * 0.11, 2.4)), gun, Z_FX + 0.45, 0.36, v, 480.0, 0.0, 0.0, true));
                    }
                }
                Bit::Pellet { from, to, core } => {
                    let color = if core { CORE } else { HOT };
                    commands.spawn(streak(&assets, from, to, tune.flight, tune.width * s * if core { 1.25 } else { 0.9 }, color));
                }
                Bit::Hit { unit } => {
                    let Some((model, m, burning)) = models.iter_mut().find(|(_, m, _)| m.id == unit) else {
                        continue;
                    };
                    let (h, at) = (m.body_h, m.home + m.away);
                    let center = at + Vec2::Y * h * 0.45;
                    commands.spawn(mote(image(&assets, "fx/vfx/cannon.png", Vec2::splat(h * 0.95), Color::WHITE), center, Z_FX + 0.2, 0.34, Vec2::Y * h * 0.2, 0.0, 0.45, 0.0, false));
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(h * 1.3), HEAT), center, Z_FX + 0.15, 0.3, Vec2::ZERO, 0.0, 0.5, 0.0, false));
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(h * 0.5), CORE), center, Z_FX + 0.3, 0.12, Vec2::ZERO, 0.0, 0.6, 0.0, false));
                    let back = (shot.muzzle - center).normalize_or(-Vec2::X);
                    for _ in 0..7 {
                        let vel = Vec2::from_angle((next(&mut seed) - 0.5) * 2.4).rotate(back) * h * (1.8 + 2.6 * next(&mut seed)) + Vec2::Y * h * 0.8;
                        commands.spawn(mote(Sprite::from_color(HOT, Vec2::new(h * 0.09, 2.4)), center, Z_FX + 0.35, 0.36, vel, 650.0, 0.0, 0.0, true));
                    }
                    match burning {
                        Some(mut b) => b.fresh = tune.ignite,
                        None => {
                            commands.entity(model).insert(Aflame::new(tune.ignite));
                        }
                    }
                }
                Bit::Deck { at, size } => {
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 0.26), HEAT), at, Z_FX + 0.1, 0.18, Vec2::ZERO, 0.0, 0.6, 0.0, false));
                    for _ in 0..3 {
                        let vel = Vec2::new((next(&mut seed) - 0.5) * size * 2.6, size * (1.2 + 1.8 * next(&mut seed)));
                        let chip = Vec2::new(4.0 + 4.0 * next(&mut seed), 2.5);
                        commands.spawn(mote(Sprite::from_color(WOOD, chip), at, Z_FX, 0.45, vel, 1000.0, 0.0, (next(&mut seed) - 0.5) * 30.0, false));
                    }
                }
            }
        }
        if shot.steps.is_empty() {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut cone, material) in &mut cones {
        cone.age += dt;
        let k = (cone.age - cone.start) / tune.cone_time;
        let alpha = if (0.0..1.0).contains(&k) { tune.cone_alpha * (1.0 - k) * (1.0 - k) } else { 0.0 };
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.color = Color::WHITE.with_alpha(alpha);
        }
        if k >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
}

impl Aflame {
    fn new(fresh: f32) -> Self {
        Self { fresh, age: 0.0, flare: 1.0, debt: 0.0, layers: Vec::new() }
    }
}

/// Пламя на горящих: взбегает от ног к плечам, обнимает бойца, вспыхивает от урона и гаснет дымком.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate_burning(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut shown: MessageReader<Shown>,
    mut models: Query<(Entity, &UnitModel, &Children, Option<&mut Aflame>)>,
    rigs: Query<&Transform, (With<Rig>, Without<FireLayer>)>,
    mut layers: Query<(&FireLayer, &mut Transform, &MeshMaterial2d<FireMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fires: ResMut<Assets<FireMaterial>>,
) {
    let tune = &*TUNE;
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let mut seed = (time.elapsed_secs() * 6997.0) as u32 | 1;
    let hurt: Vec<UnitId> = shown
        .read()
        .filter_map(|s| match s.event {
            Event::Burned { unit, .. } => Some(unit),
            _ => None,
        })
        .collect();
    for (entity, model, children, aflame) in &mut models {
        let alive = screen.shown_hp.get(model.id.0).is_some_and(|hp| *hp > 0);
        let status = screen.shown_status.get(model.id.0).is_some_and(|s| s.contains(&StatusKind::Burn));
        let h = model.body_h;
        let Some(mut a) = aflame else {
            if alive && status {
                commands.entity(entity).insert(Aflame::new(0.0));
            }
            continue;
        };
        if hurt.contains(&model.id) {
            a.flare = 1.0;
        }
        a.age += dt;
        a.fresh = (a.fresh - dt).max(0.0);
        a.flare = (a.flare - dt / 0.6).max(0.0);
        // Огонь держится за риг: бежит вместе с бойцом в атаку и отлетает от удара.
        let rig = children.iter().find(|c| rigs.contains(*c));
        let feet = model.home + rig.and_then(|r| rigs.get(r).ok()).map_or(model.away, |t| t.translation.truncate());
        if !alive || (!status && a.fresh <= 0.0) {
            for layer in a.layers.drain(..) {
                commands.entity(layer).despawn();
            }
            for k in 0..3 {
                let at = feet + Vec2::new((k as f32 - 1.0) * h * 0.18, h * 0.35);
                commands.spawn(mote(image(&assets, "fx/vfx/smoke.png", Vec2::splat(h * 0.4), Color::srgba(0.3, 0.27, 0.28, 0.5)), at, Z_FX - 1.0, 0.9, Vec2::Y * h * 0.5, 0.0, 0.9, 0.4, false));
            }
            commands.entity(entity).remove::<Aflame>();
            continue;
        }
        if a.layers.is_empty() {
            // Большое пламя за спиной, пониже — у ног спереди; фазы разные, чтобы не мигали вместе.
            for (front, x, phase) in [(false, 0.0, 0.0), (true, -0.17, 3.0), (true, 0.18, 5.5)] {
                let z = if front { 0.3 } else { -0.3 };
                let id = commands
                    .spawn((
                        FireLayer { front, phase: phase + model.slot.x * 0.05 },
                        Mesh2d(meshes.add(Rectangle::new(1.0, 1.0))),
                        MeshMaterial2d(fires.add(FireMaterial::default())),
                        Transform::from_xyz(x * h, 0.0, z),
                    ))
                    .id();
                commands.entity(rig.unwrap_or(entity)).add_child(id);
                a.layers.push(id);
            }
        }
        // Взбегает за треть секунды с перехлёстом, потом живёт своим дыханием.
        let k = (a.age / 0.32).min(1.0);
        let rise = 1.0 - (1.0 - k).powi(3) + 0.18 * (k * std::f32::consts::PI).sin();
        for &layer in &a.layers {
            let Ok((fire, mut tf, material)) = layers.get_mut(layer) else {
                continue;
            };
            let part = if fire.front { 0.36 } else { 1.0 };
            let high = h * tune.fire_size * part * (1.0 + 0.25 * a.flare + tune.fire_burst * (-a.age / 0.45).exp());
            let wide = h * if fire.front { 0.52 } else { 1.12 };
            let x = if fire.front { if fire.phase > 4.0 { 0.18 } else { -0.17 } } else { 0.0 };
            tf.translation.x = x * h;
            tf.translation.y = high * 0.5 - h * if fire.front { 0.09 } else { 0.05 };
            tf.scale = Vec3::new(wide, high, 1.0);
            if let Some(mut m) = fires.get_mut(&material.0) {
                m.a = Vec4::new(a.age * tune.fire_speed + fire.phase * 9.0, fire.phase * 3.7, rise, a.flare);
                m.b = Vec4::new(tune.fire_alpha * if fire.front { 0.9 } else { 1.0 }, 1.0, 0.0, 0.0);
            }
        }
        a.debt += dt * tune.embers * (1.0 + 2.0 * a.flare);
        while a.debt >= 1.0 {
            a.debt -= 1.0;
            let at = feet + Vec2::new((next(&mut seed) - 0.5) * h * 0.7, h * (0.1 + 0.6 * next(&mut seed)));
            let v = Vec2::new((next(&mut seed) - 0.5) * h * 0.6, h * (0.7 + 0.8 * next(&mut seed)));
            commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(h * (0.05 + 0.05 * next(&mut seed))), HOT), at, Z_FX - 0.9, 0.8, v, -40.0, -0.4, 0.0, false));
            if next(&mut seed) < 0.3 {
                commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(h * 1.3), HEAT.with_alpha(0.16)), feet + Vec2::Y * h * 0.3, 3.1, 0.45, Vec2::ZERO, 0.0, 0.1, 0.0, false));
            }
            if next(&mut seed) < 0.16 {
                commands.spawn(mote(image(&assets, "fx/vfx/smoke.png", Vec2::splat(h * 0.28), Color::srgba(0.25, 0.22, 0.24, 0.32)), feet + Vec2::Y * h * 0.8, Z_FX - 1.2, 1.0, Vec2::Y * h * 0.45, 0.0, 1.0, 0.3, false));
            }
        }
    }
}
