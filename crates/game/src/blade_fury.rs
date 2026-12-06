//! Ярош. «Мельница» (ульта): глаза вспыхивают яростью, тёплый ореол и угли вокруг — бросается в
//! середину вражеской палубы и неистово крутится с мечом на все обороты (стальной диск, огненное
//! кольцо, ветер, пыль), потом — назад на место. Вращение: риг сжимается по ширине и
//! разворачивается (`fury_flip_hz` раз в секунду), отрезок клипа ульты (`fury_loop`) идёт по
//! кругу — крутится и одна поза, и ролик.
//! «Раскол неба» (умение): рывок к цели, взлёт с мечом над головой, удар плашмя в палубу —
//! присед, тряска, кольцо пыли, щепки и искры; волна доходит до задетых.
//! Темп — `fury_*` и `slam_*` в `data/spells.json`; разрезы, вспышки и трещины — расписание в
//! `spells.rs`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::battle_screen::BattleScreen;
use crate::battlefield::{Clip, Flipbook, Rig, UnitModel, Z_FLOATING};
use crate::lead_rain::{image, mote};
use crate::spells::Tuning;

/// Части вихря: высота центра (доля роста), размер (доля диска), скорость вращения (доля
/// оборотов диска, минус — в другую сторону), непрозрачность, рисунок, цвет, сдвиг угла.
const PARTS: [(f32, f32, f32, f32, &str, Color, f32); 7] = [
    // Стальной диск клинка на уровне пояса: две половины — сплошной круг.
    (0.45, 1.0, 1.0, 1.0, "fx/whirl.png", Color::WHITE, 0.0),
    (0.45, 1.0, 1.0, 0.95, "fx/whirl.png", Color::srgb(0.94, 0.97, 1.0), PI),
    // Второй след клинка выше — меч ходит то выше, то ниже.
    (0.68, 0.8, 1.3, 0.9, "fx/whirl.png", Color::srgb(1.0, 0.93, 0.8), 0.5),
    // Огненная кромка диска — ярость.
    (0.45, 1.12, -0.8, 0.85, "fx/fire_ring.png", Color::srgb(1.0, 0.72, 0.38), 0.0),
    // Свет диска.
    (0.45, 1.15, 0.0, 0.6, "fx/glow.png", Color::srgb(1.0, 0.78, 0.5), 0.0),
    // Кольцо ветра пониже и пошире, крутится навстречу.
    (0.18, 1.35, -0.6, 0.7, "fx/whirl.png", Color::srgb(0.85, 0.86, 0.9), 0.0),
    // Пыль с палубы у ног.
    (0.02, 1.6, 0.25, 0.75, "fx/vfx/smoke.png", Color::srgb(0.78, 0.7, 0.6), 0.0),
];
/// Номер пыли и света диска в `PARTS`: они всегда за бойцом.
const DUST: usize = 6;
const DISK_GLOW: usize = 4;

/// Огонь ярости, раскалённая сердцевина глаз, угли, дерево палубы, пыль.
const RAGE: Color = Color::srgb(1.0, 0.5, 0.15);
const EYE_GLOW: Color = Color::srgb(1.0, 0.62, 0.12);
const EYE_CORE: Color = Color::srgb(1.0, 0.97, 0.75);
const EMBER: Color = Color::srgb(1.0, 0.66, 0.25);
const WOOD: Color = Color::srgb(0.55, 0.38, 0.22);
const DUST_COLOR: Color = Color::srgba(0.82, 0.74, 0.62, 0.7);
const GOLD: Color = Color::srgb(1.0, 0.86, 0.5);
/// Угли и щепки — над бойцами, под цифрами.
const Z_MOTES: f32 = Z_FLOATING - 3.5;
/// Пока Ярош в чужом строю, он поверх всех бойцов (и их полосок здоровья).
const Z_STAR: f32 = Z_FLOATING - 9.0;

/// Мельница на корне модели бойца: пока висит, риг двигает она.
#[derive(Component)]
pub struct Fury {
    age: f32,
    /// Куда бросается: смещение от дома (середина врагов).
    center: Vec2,
    /// Вспыхнул; добежал; кончил крутиться; вернулся (с от начала ульты).
    ignite: f32,
    arrive: f32,
    stop: f32,
    end: f32,
    stature: f32,
    flip_hz: f32,
    spin_hz: f32,
    loop_hz: f32,
    loop_span: [f32; 2],
    disk: f32,
    glow: f32,
    eyes: [[f32; 2]; 2],
    embers: f32,
    /// Сколько углей задолжали (дробная часть копится между кадрами).
    ember_debt: f32,
    seed: u32,
    /// Части вихря (сплюснутая основа, внутри — крутящийся рисунок) и свет ярости.
    parts: Vec<Entity>,
    lights: Vec<Entity>,
    /// Слой модели до мельницы: вернуть, когда кончится.
    z: Option<f32>,
}

impl Fury {
    pub fn new(center: Vec2, last_hit: f32, stature: f32, tune: &Tuning) -> Self {
        let stop = last_hit + tune.fury_linger;
        Self {
            age: 0.0,
            center,
            ignite: tune.fury_ignite,
            arrive: tune.fury_ignite + tune.fury_dash,
            stop,
            end: stop + tune.fury_back,
            stature,
            flip_hz: tune.fury_flip_hz,
            spin_hz: tune.fury_spin_hz,
            loop_hz: tune.fury_loop_hz,
            loop_span: tune.fury_loop,
            disk: tune.fury_disk * stature,
            glow: tune.fury_glow * stature,
            eyes: tune.fury_eyes,
            embers: tune.fury_embers,
            ember_debt: 0.0,
            seed: (center.x.abs() * 131.0 + last_hit * 977.0) as u32 | 1,
            parts: Vec::new(),
            lights: Vec::new(),
            z: None,
        }
    }
}

/// Сплюснутая основа части вихря (номер в `PARTS`).
#[derive(Component)]
pub struct FuryPart(usize);

/// Рисунок части: крутится внутри основы.
#[derive(Component)]
pub struct FuryRing;

/// Свет ярости: ореол, свет под ногами, глаза (свечение и сердцевина, номер глаза), блик —
/// полоса огня поперёк глаз.
#[derive(Component, Clone, Copy)]
pub enum FuryLight {
    Halo,
    Floor,
    Eye(usize),
    EyeCore(usize),
    Glint,
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Дешёвый генератор для разброса углей и щепок: эффект, а не бой — детерминизм не нужен.
fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// Длина клипа листа (с): своя, по кадрам и темпу или запасная.
fn clip_len(book: &Flipbook, name: &str, fallback: f32) -> f32 {
    match book.art.clips.get(name) {
        Some(clip) => clip
            .seconds
            .or(clip.fps.map(|fps| clip.frames.max(1) as f32 / fps.max(1.0)))
            .unwrap_or(fallback),
        None => fallback,
    }
    .max(0.05)
}

/// Где в кадре точка (доли ширины и высоты снизу) — от ног бойца, в пикселях поля.
fn in_frame(book: &Flipbook, slot_h: f32, at: [f32; 2]) -> Vec2 {
    let art = &book.art;
    let size = Vec2::new(art.frame[0] / art.frame[1], 1.0) * art.height * slot_h;
    Vec2::new((at[0] - 0.5) * size.x, (at[1] - art.foot) * size.y)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate_fury(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut models: Query<(Entity, &mut UnitModel, &mut Fury, &mut Transform, Option<&Flipbook>, &Children), Without<Rig>>,
    mut rigs: Query<&mut Transform, (With<Rig>, Without<UnitModel>, Without<FuryPart>, Without<FuryRing>, Without<FuryLight>)>,
    mut bases: Query<(&FuryPart, &mut Transform, &Children), (Without<Rig>, Without<UnitModel>, Without<FuryRing>, Without<FuryLight>)>,
    mut rings: Query<(&mut Transform, &mut Sprite), (With<FuryRing>, Without<Rig>, Without<UnitModel>, Without<FuryPart>, Without<FuryLight>)>,
    mut lights: Query<(&FuryLight, &mut Transform, &mut Sprite), (Without<Rig>, Without<UnitModel>, Without<FuryPart>, Without<FuryRing>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    for (entity, mut model, mut fury, mut root, book, children) in &mut models {
        fury.age += dt;
        let t = fury.age;
        if fury.z.is_none() {
            fury.z = Some(root.translation.z);
            root.translation.z = Z_STAR;
        }
        if t >= fury.end {
            // Вернулся: риг снова у обычных клипов.
            root.translation.z = fury.z.unwrap_or(root.translation.z);
            let fury = &mut *fury;
            let gone: Vec<Entity> = fury.parts.drain(..).chain(fury.lights.drain(..)).collect();
            for part in gone {
                commands.entity(part).despawn();
            }
            model.away = Vec2::ZERO;
            commands.entity(entity).remove::<Fury>();
            continue;
        }
        if fury.parts.is_empty() {
            for (i, &(_, size, _, _, image, color, _)) in PARTS.iter().enumerate() {
                let side = fury.disk * size;
                let part = commands
                    .spawn((
                        FuryPart(i),
                        Transform::from_scale(Vec3::ZERO),
                        Visibility::default(),
                    ))
                    .with_child((
                        FuryRing,
                        Sprite {
                            image: assets.load(image),
                            custom_size: Some(Vec2::splat(side)),
                            color: color.with_alpha(0.0),
                            ..default()
                        },
                        Transform::default(),
                    ))
                    .id();
                commands.entity(entity).add_child(part);
                fury.parts.push(part);
            }
            let s = fury.stature;
            for (light, size) in [
                (FuryLight::Halo, Vec2::new(fury.glow * 0.75, fury.glow)),
                (FuryLight::Floor, Vec2::new(s * 1.7, s * 0.42)),
                (FuryLight::Eye(0), Vec2::splat(s * 0.24)),
                (FuryLight::Eye(1), Vec2::splat(s * 0.24)),
                (FuryLight::Glint, Vec2::new(s * 0.42, s * 0.05)),
                (FuryLight::EyeCore(0), Vec2::new(s * 0.08, s * 0.045)),
                (FuryLight::EyeCore(1), Vec2::new(s * 0.08, s * 0.045)),
            ] {
                let id = commands
                    .spawn((
                        light,
                        image(&assets, "fx/glow.png", size, RAGE.with_alpha(0.0)),
                        Transform::default(),
                    ))
                    .id();
                commands.entity(entity).add_child(id);
                fury.lights.push(id);
            }
        }
        let spin = (t - fury.arrive).max(0.0);
        let spinning = t >= fury.arrive && t < fury.stop;
        let offset = if t < fury.ignite {
            Vec2::ZERO
        } else if t < fury.arrive {
            fury.center * ease_out((t - fury.ignite) / (fury.arrive - fury.ignite).max(0.01))
        } else if spinning {
            fury.center
        } else {
            fury.center * (1.0 - smooth((t - fury.stop) / (fury.end - fury.stop).max(0.01)))
        };
        model.away = offset;
        // Клип ульты: до броска — к началу петли, пока крутится — петля, потом — до конца.
        let mut mirror = 1.0;
        if let Some(book) = book {
            let name = book
                .art
                .clip_name(Clip::Attack {
                    to: Vec2::ZERO,
                    big: true,
                    skill: false,
                })
                .to_string();
            let len = clip_len(book, &name, 1.0 / fury.loop_hz.max(0.1));
            let [from, to] = fury.loop_span;
            let k = if t < fury.arrive {
                from * t / fury.arrive.max(0.01)
            } else if spinning {
                let span = (to - from).max(0.0);
                if span > 0.0 { from + (spin / len) % span } else { from }
            } else {
                to + (1.0 - to) * ((t - fury.stop) / (fury.end - fury.stop).max(0.01))
            };
            if let Some((m, _, _)) = book.show(&mut materials, &name, k) {
                mirror = m;
            }
        }
        // Вращение: ширина ходит по косинусу (ребром — узкий), знак — разворот.
        let turn = if spinning && fury.flip_hz > 0.0 {
            let c = (spin * fury.flip_hz * PI).cos();
            c.signum() * c.abs().max(0.22)
        } else {
            1.0
        };
        let bob = if spinning { fury.stature * 0.025 * (spin * TAU * 5.0).sin() } else { 0.0 };
        // Вспыхнул — дрожит от ярости; в броске — наклон вперёд.
        let tremble = if t < fury.ignite { fury.stature * 0.01 * (t * 90.0).sin() } else { 0.0 };
        let lean = if spinning || t < fury.ignite { 0.0 } else { -0.12 * model.facing };
        if let Some(rig) = children.iter().find(|c| rigs.contains(*c))
            && let Ok(mut transform) = rigs.get_mut(rig)
        {
            transform.translation.x = offset.x + tremble;
            transform.translation.y = offset.y + bob;
            transform.rotation = Quat::from_rotation_z(lean);
            transform.scale = Vec3::new(model.facing * mirror * turn, 1.0, 1.0);
        }
        // Вихрь проявляется, пока крутится, и тает к концу.
        let alpha = if t < fury.arrive {
            0.0
        } else {
            (spin / 0.12).min(1.0) * ((fury.stop - t) / 0.2).clamp(0.0, 1.0)
        };
        for &part in &fury.parts {
            let Ok((FuryPart(i), mut base, kids)) = bases.get_mut(part) else {
                continue;
            };
            let (up, _, speed, opacity, _, color, phase) = PARTS[*i];
            let angle = spin * fury.spin_hz * speed * TAU + phase;
            let grow = 0.85 + 0.15 * alpha;
            // Ближняя половина диска — перед бойцом, дальняя — за ним.
            let z = match *i {
                DUST => 0.01,
                DISK_GLOW => -0.07,
                _ if angle.sin() < 0.0 => 0.05,
                _ => -0.05,
            };
            base.translation = Vec3::new(offset.x, offset.y + fury.stature * up, z);
            base.scale = Vec3::new(grow, 0.3 * grow, 1.0);
            for kid in kids.iter() {
                if let Ok((mut ring, mut sprite)) = rings.get_mut(kid) {
                    ring.rotation = Quat::from_rotation_z(angle);
                    sprite.color = color.with_alpha(opacity * alpha);
                }
            }
        }
        // Ярость: вспыхивает сразу, держится, пока крутится, гаснет на обратном пути.
        let rage = (t / 0.15).min(1.0) * (1.0 - ((t - fury.stop) / (fury.end - fury.stop).max(0.01)).clamp(0.0, 1.0));
        let flicker = 0.85 + 0.15 * (t * 23.0).sin() * (t * 7.0).cos();
        // Вспышка глаз в начале — ярче и больше.
        let flare = 1.0 + 0.8 * (1.0 - (t / fury.ignite.max(0.01)).min(1.0)) * (t / 0.08).min(1.0);
        let s = fury.stature;
        let eyes = book.map(|b| fury.eyes.map(|e| in_frame(b, model.height, e)));
        for &id in &fury.lights {
            let Ok((light, mut transform, mut sprite)) = lights.get_mut(id) else {
                continue;
            };
            let (at, z, color, opacity, scale) = match *light {
                FuryLight::Halo => (Vec2::new(0.0, s * 0.5), -0.09, RAGE, 0.8, flicker),
                FuryLight::Floor => (Vec2::ZERO, 0.005, RAGE, 0.5, 1.0),
                FuryLight::Eye(_) | FuryLight::EyeCore(_) | FuryLight::Glint => {
                    let Some(eyes) = eyes else {
                        sprite.color = sprite.color.with_alpha(0.0);
                        continue;
                    };
                    let e = match *light {
                        FuryLight::Eye(n) | FuryLight::EyeCore(n) => eyes[n],
                        _ => (eyes[0] + eyes[1]) * 0.5,
                    };
                    // Глаза идут за разворотом и наклоном рига.
                    let at = Vec2::from_angle(lean).rotate(Vec2::new(e.x * model.facing * mirror * turn, e.y)) + Vec2::Y * bob;
                    match *light {
                        FuryLight::Eye(_) => (at, 0.12, EYE_GLOW, 1.0, flicker * flare),
                        FuryLight::Glint => (at, 0.125, EYE_GLOW, 0.9, flicker * flare),
                        _ => (at, 0.13, EYE_CORE, 1.0, flare),
                    }
                }
            };
            transform.translation = Vec3::new(offset.x + tremble + at.x, offset.y + at.y, z);
            transform.scale = Vec3::splat(scale);
            sprite.color = color.with_alpha(opacity * rage);
        }
        // Угли: летят вверх от бойца, пока он в ярости.
        if rage > 0.3 {
            fury.ember_debt += fury.embers * dt * if spinning { 1.0 } else { 0.5 };
            while fury.ember_debt >= 1.0 {
                fury.ember_debt -= 1.0;
                let r = if spinning { fury.disk * 0.45 } else { s * 0.35 };
                let seed = &mut fury.seed;
                let local = Vec2::new((next(seed) - 0.5) * 2.0 * r, s * (0.1 + 0.85 * next(seed)));
                let at = model.home + offset + local;
                // Во вращении угли сносит по кругу — в сторону от центра.
                let out = if spinning { local.x.signum() * (60.0 + 120.0 * next(seed)) } else { (next(seed) - 0.5) * 70.0 };
                let vel = Vec2::new(out, 50.0 + 110.0 * next(seed));
                let size = 5.0 + 7.0 * next(seed);
                let color = if next(seed) < 0.6 { EMBER } else { GOLD };
                let life = 0.45 + 0.5 * next(seed);
                commands.spawn(mote(
                    image(&assets, "fx/glow.png", Vec2::splat(size * 2.2), color),
                    at,
                    Z_MOTES,
                    life,
                    vel,
                    -140.0,
                    -0.7,
                    0.0,
                    false,
                ));
            }
        }
    }
}

/// «Раскол неба» на корне модели бойца: пока висит, риг двигает он.
#[derive(Component)]
pub struct Slam {
    age: f32,
    /// Где встаёт перед целью: смещение от дома.
    spot: Vec2,
    /// Куда бьёт клинок (на поле) и рост цели.
    impact: Vec2,
    impact_h: f32,
    /// Рывок; удар; сколько падает к удару; когда идёт домой; конец (с от начала умения).
    dash: f32,
    blow: f32,
    drop: f32,
    back: f32,
    end: f32,
    lift: f32,
    dust: usize,
    shake: [f32; 2],
    struck: bool,
    /// Волна у задетых: когда, где (ноги) и их рост.
    bursts: Vec<(f32, Vec2, f32)>,
    seed: u32,
    z: Option<f32>,
}

impl Slam {
    pub fn new(
        spot: Vec2,
        (impact, impact_h): (Vec2, f32),
        blow: f32,
        bursts: Vec<(f32, Vec2, f32)>,
        stature: f32,
        tune: &Tuning,
    ) -> Self {
        let back = blow + tune.slam_hold;
        Self {
            age: 0.0,
            spot,
            impact,
            impact_h,
            dash: tune.slam_dash.min(blow - tune.slam_drop),
            blow,
            drop: tune.slam_drop,
            back,
            end: back + tune.slam_back,
            lift: tune.slam_lift * stature,
            dust: tune.slam_dust,
            shake: tune.slam_shake,
            struck: false,
            bursts,
            seed: (impact.x.abs() * 173.0 + blow * 911.0) as u32 | 1,
            z: None,
        }
    }
}

/// Пыль кольцом по палубе, щепки и искры из точки удара.
fn deck_burst(commands: &mut Commands, assets: &AssetServer, at: Vec2, h: f32, puffs: usize, chips: usize, seed: &mut u32) {
    for i in 0..puffs {
        let a = i as f32 / puffs as f32 * TAU + next(seed) * 0.4;
        // Палуба в перспективе: кольцо сплюснуто.
        let dir = Vec2::new(a.cos(), a.sin() * 0.3);
        let speed = h * (1.4 + 1.2 * next(seed));
        let size = h * (0.28 + 0.2 * next(seed));
        commands.spawn(mote(
            image(assets, "fx/vfx/smoke.png", Vec2::splat(size), DUST_COLOR),
            at + dir * h * 0.15 + Vec2::Y * size * 0.25,
            Z_MOTES - 0.2,
            0.65 + 0.35 * next(seed),
            dir * speed + Vec2::Y * 12.0,
            0.0,
            1.4,
            (next(seed) - 0.5) * 2.0,
            false,
        ));
    }
    for _ in 0..chips {
        let vel = Vec2::new((next(seed) - 0.5) * 2.0 * h * 2.6, h * (2.4 + 2.2 * next(seed)));
        let chip = Vec2::new(5.0 + 7.0 * next(seed), 3.0 + 2.5 * next(seed));
        commands.spawn(mote(
            Sprite::from_color(WOOD, chip),
            at + Vec2::Y * 4.0,
            Z_MOTES,
            0.55 + 0.3 * next(seed),
            vel,
            1300.0,
            0.0,
            (next(seed) - 0.5) * 30.0,
            false,
        ));
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate_slam(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut models: Query<(Entity, &mut UnitModel, &mut Slam, &mut Transform, Option<&Flipbook>, &Children), Without<Rig>>,
    mut rigs: Query<&mut Transform, (With<Rig>, Without<UnitModel>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut screen_fx: ResMut<crate::fx::ScreenFx>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    for (entity, mut model, mut slam, mut root, book, children) in &mut models {
        slam.age += dt;
        let t = slam.age;
        if slam.z.is_none() {
            slam.z = Some(root.translation.z);
            root.translation.z = Z_STAR;
        }
        if t >= slam.end {
            root.translation.z = slam.z.unwrap_or(root.translation.z);
            model.away = Vec2::ZERO;
            commands.entity(entity).remove::<Slam>();
            continue;
        }
        let facing = model.facing;
        let fall = slam.blow - slam.drop;
        // Смещение, наклон (плюс — назад), растяжение по ширине и высоте.
        let (offset, lean, sx, sy) = if t < slam.dash {
            (slam.spot * ease_out(t / slam.dash.max(0.01)), -0.1, 1.0, 1.0)
        } else if t < fall {
            let r = ease_out((t - slam.dash) / (fall - slam.dash).max(0.01));
            (slam.spot + Vec2::Y * slam.lift * r, 0.24 * r, 1.0 - 0.04 * r, 1.0 + 0.06 * r)
        } else if t < slam.blow {
            let f = (t - fall) / slam.drop.max(0.01);
            (slam.spot + Vec2::Y * slam.lift * (1.0 - f * f), 0.24 - 0.46 * f, 0.96, 1.08)
        } else if t < slam.back {
            // Присел от удара и медленно выпрямляется.
            let q = (1.0 - (t - slam.blow) / (slam.back - slam.blow).max(0.01)).powi(2);
            (slam.spot, -0.22 * q, 1.0 + 0.12 * q, 1.0 - 0.14 * q)
        } else {
            let k = smooth((t - slam.back) / (slam.end - slam.back).max(0.01));
            (slam.spot * (1.0 - k), 0.0, 1.0, 1.0)
        };
        model.away = offset;
        let mut mirror = 1.0;
        if let Some(book) = book {
            let name = book
                .art
                .clip_name(Clip::Attack {
                    to: Vec2::ZERO,
                    big: false,
                    skill: true,
                })
                .to_string();
            let len = clip_len(book, &name, slam.end);
            if let Some((m, _, _)) = book.show(&mut materials, &name, t / len) {
                mirror = m;
            }
        }
        if let Some(rig) = children.iter().find(|c| rigs.contains(*c))
            && let Ok(mut transform) = rigs.get_mut(rig)
        {
            transform.translation.x = offset.x;
            transform.translation.y = offset.y;
            transform.rotation = Quat::from_rotation_z(lean * facing);
            transform.scale = Vec3::new(facing * mirror * sx, sy, 1.0);
        }
        let mut seed = slam.seed;
        if !slam.struck && t >= slam.blow {
            slam.struck = true;
            let [seconds, px] = slam.shake;
            screen_fx.shake(seconds, px);
            let (at, h) = (slam.impact, slam.impact_h);
            deck_burst(&mut commands, &assets, at, h, slam.dust, 16, &mut seed);
            // Искры от стали о палубу.
            for _ in 0..10 {
                let a = PI * (0.1 + 0.8 * next(&mut seed));
                let vel = Vec2::from_angle(a) * h * (3.0 + 3.0 * next(&mut seed));
                commands.spawn(mote(Sprite::from_color(GOLD, Vec2::new(12.0, 2.5)), at + Vec2::Y * 6.0, Z_MOTES + 0.1, 0.3, vel, 900.0, 0.0, 0.0, true));
            }
        }
        let due: Vec<(f32, Vec2, f32)> = slam.bursts.iter().copied().filter(|b| b.0 <= t).collect();
        slam.bursts.retain(|b| b.0 > t);
        for (_, at, h) in due {
            deck_burst(&mut commands, &assets, at, h, 5, 4, &mut seed);
        }
        slam.seed = seed;
    }
}
