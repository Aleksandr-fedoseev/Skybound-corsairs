//! «Удар из тени» Тэсс: она растворяется в клубе тёмно-фиолетового дыма, возникает за спиной
//! цели лицом к ней, бьёт кинжалами в спину и тем же дымом возвращается на место. Бой не
//! меняется — только показ: риг Тэсс переносится за цель поверх обычного рывка. Время — от
//! замаха умения (data/spells.json), остальное — data/shadow_step.json.

use std::sync::LazyLock;

use battle_core::{AbilityKind, Event, UnitId};
use bevy::prelude::*;
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{Clip, ModelAnim, Rig, UnitModel, Z_FLOATING};
use crate::lead_rain::{image, mote};
use crate::spells::{SpellFx, SpellRoot};

const Z_SMOKE: f32 = Z_FLOATING - 3.0;
/// Дым тени и свечение удара.
const SHADOW: Color = Color::srgba(0.32, 0.18, 0.48, 0.9);
const DUSK: Color = Color::srgb(0.55, 0.3, 0.85);
const EDGE: Color = Color::srgb(0.9, 0.82, 1.0);

#[derive(Deserialize)]
struct Tune {
    /// За сколько она стягивается в дым (с) и когда возникает за целью.
    vanish: f32,
    appear_at: f32,
    /// Сколько стоит за целью после удара и сколько её нет по пути назад (с).
    stay_after: f32,
    away: f32,
    /// Насколько за спиной цели (в её ростах), клуб дыма и крест-разрез (в ростах).
    behind: f32,
    smoke: f32,
    slash: f32,
}

static TUNE: LazyLock<Tune> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/shadow_step.json"))
        .expect("data/shadow_step.json корректен")
});

/// Тэсс сейчас «в тени»: где она и что будет дальше.
#[derive(Component)]
pub struct ShadowStep {
    age: f32,
    actor: UnitId,
    /// Смещение рига за спину цели и слой поверх цели (локально, от места Тэсс).
    behind: Vec3,
    /// Слой рига до ухода — вернуть.
    rig_z: f32,
    /// Удар, уход из-за цели, возвращение на место, конец.
    strike: f32,
    leave: f32,
    back: f32,
    end: f32,
    /// Что уже показано: дым на месте, дым у цели, удар, дым при уходе, дым по возвращении.
    done: [bool; 5],
    home: Vec2,
    spot: Vec2,
    size: f32,
    target_h: f32,
    target_at: Vec2,
}

/// Клуб дыма тени на слое `z`: тёмные клубы расходятся, в середине — фиолетовая вспышка.
pub(crate) fn puff(commands: &mut Commands, assets: &AssetServer, at: Vec2, z: f32, h: f32, seed: &mut u32) {
    let tune = &*TUNE;
    let size = h * tune.smoke;
    commands.spawn(mote(image(assets, "fx/glow.png", Vec2::splat(size * 0.9), DUSK), at, z - 0.1, 0.3, Vec2::ZERO, 0.0, 0.5, 0.0, false));
    for k in 0..6 {
        let a = k as f32 * 1.05 + next(seed) * 0.6;
        let dir = Vec2::from_angle(a);
        let at = at + dir * size * 0.12;
        let vel = dir * (40.0 + 50.0 * next(seed)) + Vec2::Y * 25.0;
        let s = size * (0.45 + 0.25 * next(seed));
        commands.spawn(mote(image(assets, "fx/vfx/smoke.png", Vec2::splat(s), SHADOW), at, z, 0.45 + 0.15 * next(seed), vel, 0.0, 0.7, (next(seed) - 0.5) * 2.0, false));
    }
}

fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// Запускает шаг в тень, когда экран показал умение с этим эффектом.
pub fn spawn_shadow_step(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    models: Query<(&UnitModel, &Children)>,
    rigs: Query<&Transform, With<Rig>>,
) {
    let tune = &*TUNE;
    for Shown { event, focus } in shown.read() {
        let Event::AbilityUsed { unit, kind, .. } = event else {
            continue;
        };
        let id = &screen.battle.unit(*unit).def.id;
        let Some(spell) = screen.field.spells.get(id, *kind) else {
            continue;
        };
        if spell.fx != Some(SpellFx::ShadowStep) || *kind == AbilityKind::Ultimate {
            continue;
        }
        let model = |u: UnitId| models.iter().find(|(m, _)| m.id == u);
        let (Some((me, children)), Some((foe, _))) = (model(*unit), focus.and_then(model)) else {
            continue;
        };
        let Some(rig_z) = children.iter().find_map(|c| rigs.get(c).ok()).map(|t| t.translation.z) else {
            continue;
        };
        let windup = screen.windup(*unit, *kind);
        // За спину — с дальней от нашего отряда стороны, ноги на той же палубе, слой чуть
        // ближе к зрителю, чем у цели.
        let spot = foe.home + Vec2::new(me.facing * foe.body_h * tune.behind, -4.0);
        let z = |at: Vec2| 10.0 - at.y / 100.0;
        let behind = (spot - me.home).extend(z(spot) - z(me.home) + 0.05 + rig_z);
        commands.spawn((
            SpellRoot,
            ShadowStep {
                age: 0.0,
                actor: *unit,
                behind,
                rig_z,
                strike: windup,
                leave: windup + tune.stay_after,
                back: windup + tune.stay_after + tune.away,
                end: windup + tune.stay_after + tune.away + tune.vanish,
                done: [false; 5],
                home: me.home,
                spot,
                size: me.body_h,
                target_h: foe.body_h,
                target_at: foe.home,
            },
        ));
    }
}

/// Шаг в тень во времени: дым, перенос рига за цель (отражённым), удар, возвращение.
/// Идёт после анимации моделей и правит риг поверх неё.
#[allow(clippy::type_complexity)]
pub fn animate_shadow_step(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut steps: Query<(Entity, &mut ShadowStep)>,
    mut models: Query<(&UnitModel, &mut ModelAnim, &Children)>,
    mut rigs: Query<(&mut Transform, &mut Visibility), With<Rig>>,
) {
    let tune = &*TUNE;
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let mut seed = (time.elapsed_secs() * 4513.0) as u32 | 1;
    for (entity, mut step) in &mut steps {
        step.age += dt;
        let age = step.age;
        // Дым там, где она исчезает и появляется; удар — крест-разрез и тёмная вспышка.
        let chest = |at: Vec2| at + Vec2::Y * step.size * 0.4;
        // Уходит — дым поверх неё (прячет), появляется — дым за ней (выходит из него).
        let under = |at: Vec2| 10.0 - at.y / 100.0 - 0.3;
        let marks = [
            (0.0, chest(step.home), Z_SMOKE),
            (tune.appear_at - 0.04, chest(step.spot), under(step.spot)),
            (step.strike, step.target_at + Vec2::Y * step.target_h * 0.5, Z_SMOKE),
            (step.leave, chest(step.spot), Z_SMOKE),
            (step.back - 0.04, chest(step.home), under(step.home)),
        ];
        for (i, (at_time, at, z)) in marks.into_iter().enumerate() {
            if step.done[i] || age < at_time {
                continue;
            }
            step.done[i] = true;
            if i == 2 {
                let w = step.target_h * tune.slash;
                for angle in [0.75_f32, -0.75] {
                    let sprite = image(&assets, "fx/slash.png", Vec2::new(w, w * 200.0 / 512.0), EDGE);
                    commands
                        .spawn(mote(sprite, at, Z_SMOKE + 0.5, 0.3, Vec2::ZERO, 0.0, 0.15, 0.0, false))
                        .insert(Transform::from_xyz(at.x, at.y, Z_SMOKE + 0.5).with_rotation(Quat::from_rotation_z(angle)));
                }
                commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(step.target_h * 1.3), DUSK), at, Z_SMOKE + 0.4, 0.3, Vec2::ZERO, 0.0, 0.6, 0.0, false));
            } else {
                puff(&mut commands, &assets, at, z, step.size, &mut seed);
            }
        }
        // Где риг и насколько он «собран»: стягивается в дым (узкий и высокий) и обратно.
        let pinch = |t: f32| (t / tune.vanish).clamp(0.0, 1.0);
        let (offset, k, away) = if age < tune.appear_at {
            (Vec3::new(0.0, 0.0, step.rig_z), 1.0 - pinch(age), age >= tune.vanish)
        } else if age < step.leave {
            (step.behind, pinch(age - tune.appear_at), false)
        } else if age < step.back {
            (step.behind, 1.0 - pinch(age - step.leave), age >= step.leave + tune.vanish)
        } else {
            (Vec3::new(0.0, 0.0, step.rig_z), pinch(age - step.back), false)
        };
        let finished = age >= step.end;
        if let Some((_, mut anim, children)) = models.iter_mut().find(|(m, _, _)| m.id == step.actor) {
            // Вернулась — сразу в стойку, без позы удара на месте.
            if age >= step.back && matches!(anim.clip, Clip::Attack { .. }) {
                anim.clip = Clip::Idle;
            }
            for child in children.iter() {
                let Ok((mut rig, mut visible)) = rigs.get_mut(child) else {
                    continue;
                };
                if finished {
                    rig.translation.z = step.rig_z;
                    *visible = Visibility::Inherited;
                    continue;
                }
                rig.translation = offset;
                let flip = if age >= tune.appear_at && age < step.back { -1.0 } else { 1.0 };
                rig.scale.x *= flip * (0.15 + 0.85 * k);
                rig.scale.y *= 1.0 + 0.25 * (1.0 - k);
                *visible = if away { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
        if finished {
            commands.entity(entity).despawn();
        }
    }
}
