//! «Мельница» Яроша (умение): бросается в середину вражеской палубы и неистово крутится с
//! мечом — стальной диск и кольцо ветра вокруг, пыль у ног; удары по врагам по очереди во время
//! вращения, потом — назад на место. Вращение: риг сжимается по ширине и разворачивается
//! (`fury_flip_hz` раз в секунду), клип умения идёт по кругу — крутится и одна поза, и ролик.
//! Темп — `fury_*` в `data/spells.json`; разрезы по целям — расписание в `spells.rs`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::battle_screen::BattleScreen;
use crate::battlefield::{Clip, Flipbook, Rig, UnitModel};
use crate::spells::Tuning;

/// Части вихря: высота центра (доля роста), размер (доля диска), скорость вращения (доля
/// оборотов диска, минус — в другую сторону), непрозрачность, рисунок, цвет.
const PARTS: [(f32, f32, f32, f32, &str, Color); 4] = [
    // Стальной диск клинка на уровне пояса.
    (0.45, 1.0, 1.0, 1.0, "fx/whirl.png", Color::srgb(0.9, 0.94, 1.0)),
    // Второй след клинка выше — меч ходит то выше, то ниже.
    (0.68, 0.8, 1.3, 0.7, "fx/whirl.png", Color::srgb(0.92, 0.95, 1.0)),
    // Кольцо ветра пониже и пошире, крутится навстречу.
    (0.18, 1.35, -0.6, 0.7, "fx/whirl.png", Color::srgb(0.8, 0.84, 0.9)),
    // Пыль с палубы у ног.
    (0.02, 1.6, 0.25, 0.75, "fx/vfx/smoke.png", Color::srgb(0.78, 0.7, 0.6)),
];
/// Номер пыли в `PARTS`: она всегда за бойцом.
const DUST: usize = 3;

/// Мельница на корне модели бойца: пока висит, риг двигает она.
#[derive(Component)]
pub struct Fury {
    age: f32,
    /// Куда бросается: смещение от дома (середина врагов).
    center: Vec2,
    /// Добежал; кончил крутиться; вернулся (с от начала умения).
    arrive: f32,
    stop: f32,
    end: f32,
    stature: f32,
    flip_hz: f32,
    spin_hz: f32,
    loop_hz: f32,
    disk: f32,
    /// Части вихря (сплюснутая основа, внутри — крутящийся рисунок).
    parts: Vec<Entity>,
}

impl Fury {
    pub fn new(center: Vec2, last_hit: f32, stature: f32, tune: &Tuning) -> Self {
        let stop = last_hit + tune.fury_linger;
        Self {
            age: 0.0,
            center,
            arrive: tune.fury_dash,
            stop,
            end: stop + tune.fury_back,
            stature,
            flip_hz: tune.fury_flip_hz,
            spin_hz: tune.fury_spin_hz,
            loop_hz: tune.fury_loop_hz,
            disk: tune.fury_disk * stature,
            parts: Vec::new(),
        }
    }
}

/// Сплюснутая основа части вихря (номер в `PARTS`).
#[derive(Component)]
pub struct FuryPart(usize);

/// Рисунок части: крутится внутри основы.
#[derive(Component)]
pub struct FuryRing;

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate_fury(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut models: Query<(Entity, &mut UnitModel, &mut Fury, Option<&Flipbook>, &Children), Without<Rig>>,
    mut rigs: Query<&mut Transform, (With<Rig>, Without<FuryPart>, Without<FuryRing>)>,
    mut bases: Query<(&FuryPart, &mut Transform, &Children), (Without<Rig>, Without<FuryRing>)>,
    mut rings: Query<(&mut Transform, &mut Sprite), (With<FuryRing>, Without<Rig>, Without<FuryPart>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    for (entity, mut model, mut fury, book, children) in &mut models {
        fury.age += dt;
        let t = fury.age;
        if t >= fury.end {
            // Вернулся: риг снова у обычных клипов.
            for part in fury.parts.drain(..) {
                commands.entity(part).despawn();
            }
            model.away = Vec2::ZERO;
            commands.entity(entity).remove::<Fury>();
            continue;
        }
        if fury.parts.is_empty() {
            for (i, &(_, size, _, _, image, color)) in PARTS.iter().enumerate() {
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
        }
        let spin = (t - fury.arrive).max(0.0);
        let spinning = t >= fury.arrive && t < fury.stop;
        let offset = if t < fury.arrive {
            fury.center * ease_out(t / fury.arrive.max(0.01))
        } else if spinning {
            fury.center
        } else {
            let k = ((t - fury.stop) / (fury.end - fury.stop).max(0.01)).min(1.0);
            fury.center * (1.0 - k * k * (3.0 - 2.0 * k))
        };
        model.away = offset;
        // Клип умения по кругу; одна поза — просто стоит.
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
            let k = if spinning { (spin * fury.loop_hz).fract() } else { 0.0 };
            if let Some((m, _, _)) = book.show(&mut materials, &name, k) {
                mirror = m;
            }
        }
        // Вращение: ширина ходит по косинусу (ребром — узкий), знак — разворот.
        let turn = if spinning {
            let c = (spin * fury.flip_hz * PI).cos();
            c.signum() * c.abs().max(0.22)
        } else {
            1.0
        };
        let bob = if spinning { fury.stature * 0.025 * (spin * TAU * 5.0).sin() } else { 0.0 };
        // В броске — наклон вперёд.
        let lean = if spinning { 0.0 } else { -0.12 * model.facing };
        if let Some(rig) = children.iter().find(|c| rigs.contains(*c))
            && let Ok(mut transform) = rigs.get_mut(rig)
        {
            transform.translation.x = offset.x;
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
            let (up, _, speed, opacity, _, color) = PARTS[*i];
            let angle = spin * fury.spin_hz * speed * TAU;
            let grow = 0.85 + 0.15 * alpha;
            // Ближняя половина диска — перед бойцом, дальняя — за ним.
            let z = if *i == DUST { 0.01 } else if angle.sin() < 0.0 { 0.05 } else { -0.05 };
            base.translation = Vec3::new(offset.x, offset.y + fury.stature * up, z);
            base.scale = Vec3::new(grow, 0.3 * grow, 1.0);
            for kid in kids.iter() {
                if let Ok((mut ring, mut sprite)) = rings.get_mut(kid) {
                    ring.rotation = Quat::from_rotation_z(angle);
                    sprite.color = color.with_alpha(opacity * alpha);
                }
            }
        }
    }
}
