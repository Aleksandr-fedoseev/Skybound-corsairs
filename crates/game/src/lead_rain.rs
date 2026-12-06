//! «Свинцовый ливень» — ульта Каи. Она стоит в позе с двумя пистолетами, из её стороны над
//! вражеской палубой раскрывается тёплый сектор огня, и волнами летят десятки трассеров: в
//! каждого врага и мимо, по доскам. Попадания — искры и вспышки, промахи — щепки и дымки; на
//! каждую волну — вспышки у стволов, гильзы, лёгкая тряска. Урон показывается по событиям боя,
//! эффект подстраивается под их время (замах и `hit_gap` — в data/spells.json, остальное —
//! в data/lead_rain.json).

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::LazyLock;
use std::time::Duration;

use battle_core::{Event, UnitId};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{Clip, ModelAnim, UnitModel, Z_FLOATING};
use crate::spells::{SpellFx, SpellRoot};

/// Сектор — тёплая дымка поверх бойцов, под трассерами, искрами и цифрами.
const Z_FAN: f32 = Z_FLOATING - 8.0;
const Z_SHOTS: f32 = Z_FLOATING - 3.0;
/// Тёплый свет выстрелов, золото трассеров, медь гильз, дерево щепок, порох дыма.
const FIRE: Color = Color::srgb(1.0, 0.62, 0.25);
const GOLD: Color = Color::srgb(1.0, 0.88, 0.5);
const BRASS: Color = Color::srgb(0.9, 0.7, 0.3);
const WOOD: Color = Color::srgb(0.55, 0.38, 0.22);
const SMOKE: Color = Color::srgba(0.85, 0.82, 0.78, 0.7);
/// Поза держится, пока t клипа ульты не дальше этой доли (после приседа и рывка, без свечения).
const POSE_HOLD: f32 = 0.68;
/// Доля клипа «отдачи»: на каждую волну поза чуть дёргается.
const POSE_KICK: f32 = 0.5;

#[derive(Deserialize)]
struct Tune {
    /// Трассеров на каждое попадание и мимо — по палубе за волну.
    tracers_per_hit: usize,
    strays_per_wave: usize,
    /// Полёт трассера (с); толщина — в ростах Каи; на сколько секунд хвост отстаёт от головы
    /// (длина полосы огня) и сколько полоса гаснет после попадания.
    flight: f32,
    tracer_width: f32,
    tracer_trail: f32,
    tracer_fade: f32,
    /// Второй пистолет относительно первого (`hand` в spells.json), в ростах.
    second_pistol: [f32; 2],
    /// Сектор огня: ровная яркость и прибавка на каждую волну.
    fan_alpha: f32,
    fan_flash: f32,
    /// Тряска на волну: пиксели и секунды.
    shake_px: f32,
    shake_time: f32,
    /// Сколько поза и сектор держатся после последнего попадания (с).
    hold_after: f32,
    linger: f32,
}

static TUNE: LazyLock<Tune> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/lead_rain.json"))
        .expect("data/lead_rain.json корректен")
});

/// Расписание ульты: кусочки по времени от её начала.
#[derive(Component)]
pub struct LeadRain {
    age: f32,
    steps: Vec<(f32, Bit)>,
    actor: UnitId,
    /// Рост Каи (px): по нему размер трассеров.
    stature: f32,
    hold_until: f32,
}

#[derive(Clone, Copy)]
enum Bit {
    Tracer { from: Vec2, to: Vec2, warm: bool },
    Muzzle { at: Vec2, facing: f32, size: f32 },
    /// Пуля в бойце: вспышка и искры веером назад к стрелку.
    Hit { at: Vec2, size: f32, back: Vec2 },
    /// Пуля в доски: щепки, дымок, искорка.
    Deck { at: Vec2, size: f32 },
    /// Начало волны: тряска, вспышка сектора, отдача позы.
    Wave,
}

/// Трассер: голова летит от ствола к точке, хвост догоняет — полоса огня; у цели гаснет.
#[derive(Component)]
pub struct Streak {
    age: f32,
    flight: f32,
    trail: f32,
    fade: f32,
    width: f32,
    from: Vec2,
    to: Vec2,
}

/// Частица: летит, падает, растёт, крутится и тает.
#[derive(Component)]
pub struct Mote {
    age: f32,
    life: f32,
    vel: Vec2,
    gravity: f32,
    grow: f32,
    alpha: f32,
    spin: f32,
    /// Вытянута вдоль полёта (искра), а не крутится.
    align: bool,
}

/// Сектор огня над вражеской палубой.
#[derive(Component)]
pub struct Fan {
    age: f32,
    start: f32,
    end: f32,
    waves: Vec<f32>,
}

/// Дешёвый генератор для разброса пуль: эффект, а не бой — детерминизм не нужен.
fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// Когда покажется каждое попадание бойца: те же паузы, что у очереди событий экрана.
fn hit_times(screen: &BattleScreen, actor: UnitId, windup: f32) -> Vec<(UnitId, f32)> {
    let mut t = windup;
    let mut out = Vec::new();
    for event in &screen.queue {
        match *event {
            Event::AbilityUsed { .. } | Event::TurnStarted { .. } | Event::BattleEnded { .. } => {
                break;
            }
            Event::Damage {
                source: Some(source),
                target,
                ..
            } if source == actor => out.push((target, t)),
            _ => {}
        }
        t += screen.delay_after(event);
    }
    out
}

/// Попадания по волнам: новая волна — когда цель уже была в этой.
fn waves(hits: &[(UnitId, f32)]) -> Vec<Vec<(UnitId, f32)>> {
    let mut out: Vec<Vec<(UnitId, f32)>> = Vec::new();
    for &hit in hits {
        match out.last_mut() {
            Some(wave) if !wave.iter().any(|(t, _)| *t == hit.0) => wave.push(hit),
            _ => out.push(vec![hit]),
        }
    }
    out
}

/// Сектор: сетка от вершины (стволы) до дальней дуги; ярче у середины и ближе к стволам,
/// края и даль тают (цвет вершин множится на цвет материала).
fn fan_mesh(apex: Vec2, from_angle: f32, to_angle: f32, radius: f32) -> Mesh {
    const RINGS: usize = 9;
    const RAYS: usize = 16;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for i in 0..=RINGS {
        let r = i as f32 / RINGS as f32;
        let near = (r / 0.1).min(1.0);
        let far = 1.0 - ((r - 0.8) / 0.2).clamp(0.0, 1.0);
        let radial = near * (0.45 + 0.55 * (1.0 - r)) * far;
        for j in 0..=RAYS {
            let u = j as f32 / RAYS as f32;
            let angle = from_angle + (to_angle - from_angle) * u;
            let p = apex + Vec2::from_angle(angle) * radius * r;
            let across = (PI * u).sin().powf(0.8);
            positions.push([p.x, p.y, 0.0]);
            colors.push([1.0, 0.84, 0.5, radial * across]);
        }
    }
    let mut indices = Vec::new();
    let row = (RAYS + 1) as u32;
    for i in 0..RINGS as u32 {
        for j in 0..RAYS as u32 {
            let a = i * row + j;
            let b = a + row;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let count = positions.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Запускает «Свинцовый ливень», когда экран показал ульту с этим эффектом.
#[allow(clippy::too_many_arguments)]
pub fn spawn_lead_rain(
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
        if spell.fx != Some(SpellFx::LeadRain) {
            continue;
        }
        let place = |id: UnitId| models.iter().find(|m| m.id == id).map(|m| (m.home, m.body_h, m.facing));
        let Some((home, s, facing)) = place(*unit) else {
            continue;
        };
        let windup = screen.windup(*unit, *kind);
        let hits = hit_times(&screen, *unit, windup);
        let Some(&(_, last)) = hits.last() else {
            continue;
        };
        let [ahead, up] = spell.hand.unwrap_or([0.25, 0.77]);
        let [dx, dy] = tune.second_pistol;
        let guns = [
            home + Vec2::new(facing * s * ahead, s * up),
            home + Vec2::new(facing * s * (ahead + dx), s * (up + dy)),
        ];
        let apex = (guns[0] + guns[1]) * 0.5;
        let mut seed = (time.elapsed_secs() * 1000.0) as u32 | 1;
        let mut steps: Vec<(f32, Bit)> = Vec::new();
        // Куда летит пуля: от ствола к точке, долетает к `land`.
        let shot = |steps: &mut Vec<(f32, Bit)>, gun: Vec2, to: Vec2, land: f32, warm: bool| {
            steps.push(((land - tune.flight).max(0.0), Bit::Tracer { from: gun, to, warm }));
        };
        // Вражеская палуба: где стоят цели (для промахов и сектора).
        let mut foes: Vec<(Vec2, f32)> = Vec::new();
        for &(t, _) in &hits {
            if let Some((at, h, _)) = place(t)
                && !foes.iter().any(|(p, _)| *p == at)
            {
                foes.push((at, h));
            }
        }
        let mut wave_times = Vec::new();
        let mut gun_i = 0usize;
        for wave in waves(&hits) {
            let start = wave[0].1;
            wave_times.push(start);
            steps.push((start - tune.flight, Bit::Wave));
            for gun in guns {
                steps.push((start - tune.flight - 0.02, Bit::Muzzle { at: gun, facing, size: s }));
            }
            for &(target, at_time) in &wave {
                let Some((at, h, _)) = place(target) else {
                    continue;
                };
                for k in 0..tune.tracers_per_hit {
                    let p = at + Vec2::new((next(&mut seed) - 0.5) * h * 0.5, h * (0.2 + 0.65 * next(&mut seed)));
                    let land = at_time + (k as f32 - 1.0) * 0.035 + (next(&mut seed) - 0.5) * 0.02;
                    gun_i += 1;
                    let gun = guns[gun_i % 2];
                    shot(&mut steps, gun, p, land, k % 2 == 0);
                    steps.push((land, Bit::Hit { at: p, size: h, back: (gun - p).normalize_or(-Vec2::X) }));
                }
            }
            // Мимо: по доскам вокруг целей, вперемешку с попаданиями.
            let end = wave.last().map_or(start, |w| w.1);
            for _ in 0..tune.strays_per_wave {
                let (at, h) = foes[(next(&mut seed) * foes.len() as f32) as usize % foes.len()];
                let p = at + Vec2::new((next(&mut seed) - 0.5) * h * 1.3, (next(&mut seed) - 0.6) * h * 0.25);
                let land = start + (end - start + 0.05) * next(&mut seed);
                gun_i += 1;
                shot(&mut steps, guns[gun_i % 2], p, land, true);
                steps.push((land, Bit::Deck { at: p, size: h }));
            }
        }
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        commands.spawn((
            SpellRoot,
            LeadRain {
                age: 0.0,
                steps,
                actor: *unit,
                stature: s,
                hold_until: last + tune.hold_after,
            },
        ));
        // Сектор от стволов на всю вражескую палубу с запасом.
        let mut angles: Vec<f32> = Vec::new();
        let mut radius: f32 = 0.0;
        for (at, h) in &foes {
            for p in [
                *at + Vec2::new(-h * 0.6, -h * 0.15),
                *at + Vec2::new(h * 0.6, -h * 0.15),
                *at + Vec2::new(0.0, h * 1.05),
            ] {
                let d = p - apex;
                angles.push(d.y.atan2(d.x));
                radius = radius.max(d.length());
            }
        }
        let lo = angles.iter().copied().fold(f32::MAX, f32::min) - 0.06;
        let hi = angles.iter().copied().fold(f32::MIN, f32::max) + 0.06;
        commands.spawn((
            SpellRoot,
            Fan {
                age: 0.0,
                start: windup - tune.flight - 0.15,
                end: last + tune.linger,
                waves: wave_times,
            },
            Mesh2d(meshes.add(fan_mesh(apex, lo, hi, radius * 1.12))),
            MeshMaterial2d(materials.add(Color::WHITE.with_alpha(0.0))),
            Transform::from_xyz(0.0, 0.0, Z_FAN),
        ));
    }
}

/// Частица-картинка или цветной прямоугольник.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mote(
    sprite: Sprite,
    at: Vec2,
    z: f32,
    life: f32,
    vel: Vec2,
    gravity: f32,
    grow: f32,
    spin: f32,
    align: bool,
) -> impl Bundle {
    let alpha = sprite.color.alpha();
    (
        SpellRoot,
        Mote {
            age: 0.0,
            life,
            vel,
            gravity,
            grow,
            alpha,
            spin,
            align,
        },
        sprite,
        Transform::from_xyz(at.x, at.y, z),
    )
}

pub(crate) fn image(assets: &AssetServer, path: &'static str, size: Vec2, color: Color) -> Sprite {
    Sprite {
        image: assets.load(path),
        custom_size: Some(size),
        color,
        ..default()
    }
}

/// Ливень во времени: трассеры, вспышки, искры, щепки, дым, сектор и поза Каи.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate_lead_rain(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut rains: Query<(Entity, &mut LeadRain)>,
    mut streaks: Query<(Entity, &mut Streak, &mut Transform, &mut Sprite), Without<Mote>>,
    mut motes: Query<(Entity, &mut Mote, &mut Transform, &mut Sprite), Without<Streak>>,
    mut fans: Query<(Entity, &mut Fan, &MeshMaterial2d<ColorMaterial>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut anims: Query<(&UnitModel, &mut ModelAnim)>,
    mut screen_fx: ResMut<crate::fx::ScreenFx>,
) {
    let tune = &*TUNE;
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let mut seed = (time.elapsed_secs() * 7919.0) as u32 | 1;
    for (entity, mut rain) in &mut rains {
        rain.age += dt;
        let age = rain.age;
        let due: Vec<Bit> = rain.steps.iter().filter(|(t, _)| *t <= age).map(|(_, b)| *b).collect();
        rain.steps.retain(|(t, _)| *t > age);
        let mut kick = false;
        for bit in due {
            match bit {
                Bit::Tracer { from, to, warm } => {
                    let width = tune.tracer_width * rain.stature;
                    let color = if warm { GOLD } else { Color::srgb(1.0, 0.97, 0.85) };
                    let dir = (to - from).normalize_or(Vec2::X);
                    commands.spawn((
                        SpellRoot,
                        Streak {
                            age: 0.0,
                            flight: tune.flight,
                            trail: tune.tracer_trail,
                            fade: tune.tracer_fade,
                            width,
                            from,
                            to,
                        },
                        image(&assets, "fx/vfx/tracer.png", Vec2::new(width, 1.0), color),
                        Transform::from_xyz(from.x, from.y, Z_SHOTS + 0.2)
                            .with_rotation(Quat::from_rotation_z(dir.y.atan2(dir.x) - FRAC_PI_2)),
                    ));
                }
                Bit::Muzzle { at, facing, size } => {
                    // Вспышка ствола (огонь у ствола, дым — дальше по выстрелу), свечение, гильза.
                    let w = size * 0.42;
                    let mut flash = image(&assets, "fx/vfx/muzzle.png", Vec2::new(w, w * 192.0 / 407.0), Color::WHITE);
                    flash.flip_x = facing > 0.0;
                    commands.spawn(mote(flash, at + Vec2::X * facing * w * 0.35, Z_SHOTS + 0.3, 0.12, Vec2::ZERO, 0.0, 0.4, 0.0, false));
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 0.5), FIRE), at, Z_SHOTS + 0.25, 0.14, Vec2::ZERO, 0.0, 0.6, 0.0, false));
                    let vel = Vec2::new(-facing * (60.0 + 80.0 * next(&mut seed)), 160.0 + 90.0 * next(&mut seed));
                    commands.spawn(mote(Sprite::from_color(BRASS, Vec2::new(6.0, 3.0)), at, Z_SHOTS + 0.1, 0.55, vel, 900.0, 0.0, 18.0 * facing, false));
                    commands.spawn(mote(image(&assets, "fx/vfx/smoke.png", Vec2::splat(size * 0.22), SMOKE.with_alpha(0.45)), at + Vec2::X * facing * size * 0.12, Z_SHOTS, 0.6, Vec2::new(facing * 25.0, 30.0), 0.0, 1.2, 0.0, false));
                }
                Bit::Hit { at, size, back } => {
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 0.42), GOLD), at, Z_SHOTS + 0.4, 0.16, Vec2::ZERO, 0.0, 0.7, 0.0, false));
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 0.16), Color::WHITE), at, Z_SHOTS + 0.45, 0.1, Vec2::ZERO, 0.0, 0.3, 0.0, false));
                    for _ in 0..3 {
                        // Искры отскакивают к стрелку и вверх, веером.
                        let spread = (next(&mut seed) - 0.5) * 1.6;
                        let speed = 220.0 + 260.0 * next(&mut seed);
                        let vel = Vec2::from_angle(spread).rotate(back) * speed + Vec2::Y * 80.0;
                        commands.spawn(mote(Sprite::from_color(GOLD, Vec2::new(10.0, 2.5)), at, Z_SHOTS + 0.35, 0.22, vel, 700.0, 0.0, 0.0, true));
                    }
                }
                Bit::Deck { at, size } => {
                    commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size * 0.3), FIRE), at, Z_SHOTS + 0.3, 0.14, Vec2::ZERO, 0.0, 0.6, 0.0, false));
                    for _ in 0..3 {
                        let vel = Vec2::new((next(&mut seed) - 0.5) * 260.0, 150.0 + 200.0 * next(&mut seed));
                        let chip = Vec2::new(4.0 + 5.0 * next(&mut seed), 2.5 + 2.0 * next(&mut seed));
                        commands.spawn(mote(Sprite::from_color(WOOD, chip), at, Z_SHOTS + 0.2, 0.5, vel, 1100.0, 0.0, (next(&mut seed) - 0.5) * 30.0, false));
                    }
                    let puff = size * (0.22 + 0.12 * next(&mut seed));
                    commands.spawn(mote(image(&assets, "fx/vfx/smoke.png", Vec2::splat(puff), SMOKE), at + Vec2::Y * puff * 0.2, Z_SHOTS, 0.7, Vec2::new(0.0, 35.0), 0.0, 1.0, 0.0, false));
                }
                Bit::Wave => {
                    screen_fx.shake(tune.shake_time, tune.shake_px);
                    kick = true;
                }
            }
        }
        // Поза с пистолетами держится до конца ливня; на волну — короткая отдача.
        if age < rain.hold_until
            && let Some((_, mut anim)) = anims.iter_mut().find(|(m, _)| m.id == rain.actor)
            && matches!(anim.clip, Clip::Attack { big: true, .. })
        {
            let d = anim.timer.duration().as_secs_f32();
            let t = anim.timer.fraction();
            if kick && t >= POSE_KICK {
                anim.timer.set_elapsed(Duration::from_secs_f32(d * POSE_KICK));
            } else if t > POSE_HOLD {
                anim.timer.set_elapsed(Duration::from_secs_f32(d * POSE_HOLD));
            }
        }
        if rain.steps.is_empty() && age >= rain.hold_until {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut streak, mut transform, mut sprite) in &mut streaks {
        streak.age += dt;
        let flight = streak.flight.max(0.01);
        let head = streak.from.lerp(streak.to, (streak.age / flight).min(1.0));
        let tail = streak.from.lerp(streak.to, ((streak.age - streak.trail) / flight).clamp(0.0, 1.0));
        let mid = (head + tail) * 0.5;
        transform.translation.x = mid.x;
        transform.translation.y = mid.y;
        sprite.custom_size = Some(Vec2::new(streak.width, (head - tail).length().max(streak.width)));
        // После попадания полоса тает.
        let after = (streak.age - flight).max(0.0) / streak.fade.max(0.01);
        sprite.color = sprite.color.with_alpha((1.0 - after).max(0.0));
        if after >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut m, mut transform, mut sprite) in &mut motes {
        m.age += dt;
        let t = (m.age / m.life).min(1.0);
        m.vel.y -= m.gravity * dt;
        transform.translation.x += m.vel.x * dt;
        transform.translation.y += m.vel.y * dt;
        if m.align {
            transform.rotation = Quat::from_rotation_z(m.vel.y.atan2(m.vel.x));
        } else {
            transform.rotate_z(m.spin * dt);
        }
        transform.scale = Vec3::splat(1.0 + m.grow * t);
        sprite.color = sprite.color.with_alpha(m.alpha * (1.0 - t * t));
        if t >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut fan, material) in &mut fans {
        fan.age += dt;
        let age = fan.age;
        let appear = ((age - fan.start) / 0.15).clamp(0.0, 1.0);
        let leave = ((fan.end - age) / 0.35).clamp(0.0, 1.0);
        // Каждая волна вспыхивает и быстро гаснет до ровного света.
        let flash = fan
            .waves
            .iter()
            .map(|w| {
                let since = age - (w - tune.flight);
                if since < 0.0 { 0.0 } else { (-since / 0.09).exp() }
            })
            .fold(0.0, f32::max);
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.color = Color::WHITE.with_alpha((tune.fan_alpha + tune.fan_flash * flash) * appear.min(leave));
        }
        if age >= fan.end {
            commands.entity(entity).despawn();
        }
    }
}
