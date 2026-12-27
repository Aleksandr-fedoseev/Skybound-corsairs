//! Эффекты боя: клипы моделей по событиям, всплывающие цифры и названия умений над головами,
//! полоса через экран, тряска камеры и затемнение неба на ульте и залпе. Размах и длительность — в
//! `data/presentation.json`.

use std::f32::consts::PI;

use battle_core::{AbilityKind, Event, Side};
use bevy::prelude::*;
use bevy::sprite::Text2dShadow;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{Act, Clip, ModelAnim, Shot, SkyDim, UnitModel, Z_DIM, Z_FLOATING};
use crate::callout::{Callout, Callouts};
use crate::view::Fonts;

/// Урон по врагу и по своим.
const DAMAGE: Color = Color::srgb(1.0, 0.93, 0.74);
const DAMAGE_OURS: Color = Color::srgb(1.0, 0.50, 0.42);
const WEAKNESS: Color = Color::srgb(1.0, 0.85, 0.30);
const BROADSIDE: Color = Color::srgb(1.0, 0.55, 0.20);
const HEAL: Color = Color::srgb(0.45, 1.0, 0.55);
/// Щит — серая сталь, как на полоске здоровья.
const SHIELD_TEXT: Color = Color::srgb(0.80, 0.83, 0.88);
const BURN: Color = Color::srgb(1.0, 0.55, 0.2);
const POISON: Color = Color::srgb(0.6, 0.95, 0.3);
/// «Уклон!» и прочие редкие слова.
const SHIFT: Color = Color::srgb(0.70, 0.85, 1.0);
/// Имя умения врага — тёплое, чтобы не путать со своими.
const FOE_LABEL: Color = Color::srgb(1.0, 0.68, 0.52);
const SKILL_LABEL: Color = Color::srgb(0.80, 0.93, 1.0);
/// Цифры подряд по одной цели разъезжаются в стороны, чтобы не слипаться.
const DAMAGE_JITTER: [f32; 4] = [0.0, 22.0, -22.0, 11.0];
/// Склянка Мэй: размер рисунка, высота дуги (в ростах стрелка) и обороты за полёт.
/// Замирание в момент ближнего удара (с).
const HIT_STOP: f32 = 0.07;
const FLASK_SIZE: f32 = 0.3;
const FLASK_ARC: f32 = 0.45;
const FLASK_SPIN: f32 = 1.25;
/// Трассер пули: толщина и длина в ростах стрелка.
const TRACER_WIDTH: f32 = 0.13;
const TRACER_LENGTH: f32 = 0.7;
/// Доля клипа ближнего боя, к которой боец добежал до цели (рывок кончается на 0.35, держится до
/// 0.5): удар своего эффекта (spells.rs) приходится сюда.
pub const MELEE_ARRIVE: f32 = 0.42;
const DAMAGE_SIZE: f32 = 28.0;
/// Победная анимация идёт, пока игрок не начнёт новый бой.
const VICTORY_SECONDS: f32 = 3600.0;
/// Если цель не найдена (например, лечение себя), рывок — к центру поля.
const FIELD_CENTER: Vec2 = Vec2::new(0.0, -20.0);

#[derive(Component)]
pub struct Floating {
    timer: Timer,
    from: Vec3,
    rise: f32,
    pop: f32,
    color: Color,
}

/// Снаряд дальнобойного бойца: летит от руки к цели за время замаха, к удару долетает.
#[derive(Component)]
pub struct Projectile {
    /// Сколько ещё ждать в руке (с), невидимым: снаряд вылетает на кадре броска.
    delay: f32,
    timer: Timer,
    from: Vec2,
    to: Vec2,
    /// Высота дуги в пикселях (склянка летит навесом).
    arc: f32,
    /// Вращение в оборотах за полёт (склянка кувыркается).
    spin: f32,
}

/// Рисованный эффект (искры, дуга удара, брызги, молния): появляется рывком, растёт и тает.
/// Картинки — `assets/fx/vfx/` (Nano Banana Pro в Meshy, вырезаны с чёрного фона).
#[derive(Component)]
pub struct Burst {
    timer: Timer,
    grow: f32,
    rise: f32,
    from: Vec3,
}

/// Эффект `image` высотой `size` px в точке `at`, повёрнутый на `angle`, на `seconds` с.
#[allow(clippy::too_many_arguments)]
fn burst(
    commands: &mut Commands,
    assets: &AssetServer,
    image: &str,
    at: Vec2,
    size: f32,
    angle: f32,
    flip: bool,
    seconds: f32,
    grow: f32,
    rise: f32,
) -> Entity {
    let from = at.extend(Z_FLOATING - 2.0);
    commands.spawn((
        Sprite {
            image: assets.load(format!("fx/vfx/{image}.png")),
            custom_size: Some(Vec2::splat(size)),
            flip_x: flip,
            ..default()
        },
        Transform::from_translation(from).with_rotation(Quat::from_rotation_z(angle)).with_scale(Vec3::splat(0.6)),
        Burst { timer: once(seconds), grow, rise, from },
    ))
    .id()
}

/// Вспышка под бойцами, а не поверх них: волна по палубе, сияние за спиной.
fn under_units(commands: &mut Commands, burst: Entity) {
    commands.entity(burst).entry::<Burst>().and_modify(|mut b| b.from.z = Z_DIM + 0.5);
}

/// Эффект ждёт столько секунд невидимым (вспышка ствола — на кадре выстрела в клипе).
#[derive(Component)]
pub struct Wait(f32);

type BurstParts = (
    Entity,
    &'static mut Burst,
    &'static mut Transform,
    &'static mut Sprite,
    &'static mut Visibility,
    Option<&'static mut Wait>,
);

/// Рисованные эффекты: быстрый рост до полного размера, потом ещё чуть растут и тают.
pub fn animate_bursts(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut bursts: Query<BurstParts>,
) {
    let dt = fx_delta(&time, &screen);
    for (entity, mut b, mut tf, mut sprite, mut visible, wait) in &mut bursts {
        if let Some(mut wait) = wait {
            wait.0 -= dt.as_secs_f32();
            if wait.0 > 0.0 {
                *visible = Visibility::Hidden;
                continue;
            }
            *visible = Visibility::Inherited;
            commands.entity(entity).remove::<Wait>();
        }
        b.timer.tick(dt);
        let t = b.timer.fraction();
        let pop = (t / 0.15).min(1.0);
        tf.scale = Vec3::splat(0.6 + 0.4 * pop + b.grow * t);
        tf.translation = b.from + Vec3::Y * b.rise * t;
        let fade = if t < 0.4 { 1.0 } else { 1.0 - (t - 0.4) / 0.6 };
        sprite.color = Color::WHITE.with_alpha(fade.clamp(0.0, 1.0));
        if b.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Короткая вспышка у ствола: гаснет и растёт.
#[derive(Component)]
pub struct Flash {
    timer: Timer,
    color: Color,
}

#[derive(Component)]
pub struct FloatIcon {
    timer: Timer,
    from: Vec3,
}

/// Тряска камеры и затемнение неба — для ульт и залпа.
#[derive(Resource, Default)]
pub struct ScreenFx {
    shake: Option<(Timer, f32)>,
    /// Затемнение неба: срок, сила, до какой доли срока держится.
    dim: Option<(Timer, f32, f32)>,
}

impl ScreenFx {
    /// Тряхнуть камеру: на столько секунд, на столько пикселей.
    pub fn shake(&mut self, seconds: f32, px: f32) {
        self.shake = Some((once(seconds), px));
    }

    /// Затемнить небо на всё действие: быстро темнеет, держится, в конце светлеет.
    pub fn darken(&mut self, seconds: f32, alpha: f32) {
        self.dim = Some((once(seconds), alpha, 0.8));
    }
}

fn once(seconds: f32) -> Timer {
    Timer::from_seconds(seconds.max(0.01), TimerMode::Once)
}

/// Запускает клипы моделей и эффекты по событиям, которые экран только что показал.
#[allow(clippy::too_many_arguments)]
pub fn spawn_effects(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    fonts: Res<Fonts>,
    mut models: Query<(&UnitModel, &mut ModelAnim)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut calls: ResMut<Callouts>,
    mut screen_fx: ResMut<ScreenFx>,
    mut hits: Local<usize>,
    assets: Res<AssetServer>,
) {
    let look = &screen.look;
    // Где стоит модель и какого она роста.
    let place = |models: &Query<(&UnitModel, &mut ModelAnim)>, id| {
        models
            .iter()
            .find(|(m, _)| m.id == id)
            .map(|(m, _)| (m.home + m.away, m.body_h))
    };
    // Надпись над головой: цифра урона, лечение или название умения.
    let float = |commands: &mut Commands,
                 from: Vec3,
                 label: String,
                 color: Color,
                 size: f32,
                 seconds: f32,
                 rise: f32,
                 pop: f32| {
        commands.spawn((
            Floating {
                timer: once(seconds),
                from,
                rise,
                pop,
                color,
            },
            // Цифры — плотным Rubik, слова — капителью.
            if label.contains(|c: char| c.is_ascii_digit()) { fonts.text(true, size) } else { fonts.fancy(size * 1.2) },
            Text2d::new(label),
            TextColor(color),
            Text2dShadow {
                offset: Vec2::new(2.0, -2.0),
                color: Color::srgba(0.0, 0.0, 0.0, 0.85),
            },
            TextLayout::justify(Justify::Center),
            Transform::from_translation(from).with_scale(Vec3::splat(pop)),
        ));
    };
    let head =
        |at: Vec2, height: f32, dx: f32| Vec3::new(at.x + dx, at.y + height * 0.95, Z_FLOATING);
    // Врезка события: значок, крупное слово и строка помельче.
    let notice = |calls: &mut Callouts, icon: Option<String>, title: String, sub: String, color: Color, seconds: f32| {
        calls.band(Callout { art: None, icon, crystal: None, title, sub, color, seconds });
    };
    // Значок состояния выскакивает над бойцом вместо слова.
    let pop = |commands: &mut Commands, at: Vec2, height: f32, image: &str, slot: f32| {
        let from = Vec3::new(at.x + slot * 36.0, at.y + height * 0.72, Z_FLOATING + 0.5);
        commands.spawn((
            FloatIcon { timer: once(look.float_time * 1.1), from },
            Sprite { image: assets.load(image.to_string()), custom_size: Some(Vec2::splat(46.0)), ..default() },
            Transform::from_translation(from).with_scale(Vec3::ZERO),
        ));
    };

    for Shown { event, focus } in shown.read() {
        match event {
            Event::AbilityUsed { unit, kind, name } => {
                let actor = screen.battle.unit(*unit);
                let who = &actor.def.name;
                let big = *kind == AbilityKind::Ultimate;
                match kind {
                    // Ульта — событие: полоса через экран, тряска, затемнение неба.
                    AbilityKind::Ultimate => {
                        if let Some((at, h)) = place(&models, *unit) {
                            let glow = burst(&mut commands, &assets, "ult_burst", at + Vec2::Y * h * 0.5, h * 1.9, 0.0, false, 0.8, 0.5, 0.0);
                            // Движение видно с первых кадров: сияние — за спиной.
                            under_units(&mut commands, glow);
                            // Удар ботинком — на кадре удара: волна по палубе и пыль из-под ноги.
                            if screen.field.spells.get(&actor.def.id, *kind).is_some_and(|s| s.stomp) {
                                let facing = models.iter().find(|(m, _)| m.id == *unit).map_or(1.0, |(m, _)| m.facing);
                                let foot = at + Vec2::new(facing * h * 0.3, h * 0.03);
                                let hit = screen.windup(*unit, *kind);
                                for (image, dx, size, seconds, grow) in [
                                    ("stomp", 0.0, 3.0, 0.8, 0.5),
                                    ("smoke", -0.35, 0.45, 0.6, 0.6),
                                    ("smoke", 0.35, 0.5, 0.65, 0.6),
                                ] {
                                    let puff = foot + Vec2::X * dx * h;
                                    let puff = burst(&mut commands, &assets, image, puff, h * size, 0.0, false, seconds, grow, 0.0);
                                    commands.entity(puff).insert((Wait(hit), Visibility::Hidden));
                                    under_units(&mut commands, puff);
                                }
                            }
                        }
                        let hero = screen.data.hero(&actor.def.id).is_some();
                        let id = &actor.def.id;
                        calls.band(Callout {
                            art: hero.then(|| format!("ui/battle/portraits/{id}.jpg")),
                            icon: (!hero).then(|| format!("ui/unit_{id}.png")),
                            crystal: Some(crate::view::crystal(actor.def.element)),
                            title: name.clone(),
                            sub: who.clone(),
                            color: crate::view::element_glow(actor.def.element),
                            seconds: look.banner_ult,
                        });
                        screen_fx.dim = Some((once(look.dim_time), look.dim_alpha, 0.15));
                        screen_fx.shake =
                            Some((once(look.screen_shake_time), look.screen_shake_px));
                    }
                    // Умение — плашка со значком слева под очередью ходов; обычная атака — без слов.
                    AbilityKind::Skill => {
                        let id = &actor.def.id;
                        let ally = actor.side == Side::Ally;
                        calls.plate(Callout {
                            art: None,
                            icon: Some(if screen.data.hero(id).is_some() {
                                format!("ui/battle/skills/{id}_1.jpg")
                            } else {
                                format!("ui/unit_{id}.png")
                            }),
                            crystal: None,
                            title: name.clone(),
                            sub: String::new(),
                            color: if ally { SKILL_LABEL } else { FOE_LABEL },
                            seconds: look.banner_skill,
                        });
                    }
                    AbilityKind::Basic => {}
                }
                // Рывок к первой цели; к своим (лечение) — короче, к центру поля — если цели нет.
                let stay = screen
                    .field
                    .spells
                    .get(&actor.def.id, *kind)
                    .is_some_and(|s| s.stay);
                let to = if stay {
                    place(&models, *unit).map_or(FIELD_CENTER, |(at, _)| at)
                } else {
                    focus
                        .and_then(|t| place(&models, t))
                        .map(|(at, _)| at)
                        .unwrap_or(FIELD_CENTER)
                };
                let seconds = match kind {
                    AbilityKind::Basic => look.attack_time,
                    AbilityKind::Skill => look.attack_time * 1.3,
                    AbilityKind::Ultimate => look.ult_time,
                };
                // Дальнобойный: снаряд от руки к цели за время замаха (урон покажется к прилёту).
                let shooter = models
                    .iter()
                    .find(|(m, _)| m.id == *unit)
                    .and_then(|(m, _)| m.shot.map(|shot| (shot, m.home, m.body_h, m.facing)));
                let mut seconds = seconds;
                // Ближний бой со своим эффектом (spells.rs): клип растягивается на замах — к удару
                // боец уже у цели и стоит там, пока эффект бьёт.
                let spell = screen.field.spells.get(&actor.def.id, *kind);
                // Клип из ролика идёт своё время: рывок рига растягивается на него, чтобы удар в
                // кадрах пришёлся на приход к цели (замах — в spells.json).
                if shooter.is_none()
                    && let Some(art) = screen.field.animated.get(&actor.def.id)
                {
                    let clip = Clip::Attack {
                        to: Vec2::ZERO,
                        big,
                        skill: *kind == AbilityKind::Skill,
                    };
                    if let Some(own) = art.clips.get(art.clip_name(clip)).and_then(|c| c.seconds) {
                        seconds = seconds.max(own);
                    }
                }
                // Колдует с места (ноты Юны, медуза Ивы) — бега нет, клип идёт своё время.
                if shooter.is_none() && spell.is_some_and(|s| s.fx.is_some() && !s.stay) {
                    let arrive = if big { 0.62 } else { MELEE_ARRIVE };
                    seconds = seconds.max(screen.windup(*unit, *kind) / arrive);
                }
                // Крюк на цепи: летит из руки на кадре броска, к удару вонзается, потом возвращается.
                if let Some(spell) = spell.filter(|s| s.hook)
                    && let Some((home, height, facing)) = models
                        .iter()
                        .find(|(m, _)| m.id == *unit)
                        .map(|(m, _)| (m.home, m.body_h, m.facing))
                    && let Some((target, target_h)) = focus.and_then(|t| place(&models, t))
                {
                    let release = spell.release.unwrap_or(0.0);
                    let flight = (screen.windup(*unit, *kind) - release).max(0.1);
                    let [ahead, up] = spell.hand.unwrap_or([0.3, 0.55]);
                    let hand = home + Vec2::new(facing * height * ahead, height * up);
                    let aim = target + Vec2::new(0.0, target_h * 0.5);
                    spawn_hook(&mut commands, &assets, hand, aim, release, flight, height);
                    seconds = seconds.max(release + flight + HOOK_BACK);
                }
                if let Some((shot, home, height, facing)) = shooter
                    && let Some((target, target_h)) = focus.and_then(|t| place(&models, t))
                {
                    // Снаряд покидает руку на кадре броска (release) и долетает к урону (windup).
                    let release = spell.and_then(|s| s.release).unwrap_or(0.0);
                    // Два выстрела подряд: к урону долетает второй, первый — раньше на столько же.
                    let second = spell.and_then(|s| s.second);
                    let flight = (screen.windup(*unit, *kind) - release - second.unwrap_or(0.0)).max(0.1);
                    let [ahead, up] = spell.and_then(|s| s.hand).unwrap_or([0.28, 0.55]);
                    let hand = home + Vec2::new(facing * height * ahead, height * up);
                    let aim = target + Vec2::new(0.0, target_h * 0.5);
                    // У умения свой эффект (spells.rs) — общий снаряд не нужен.
                    let own_fx = spell.is_some_and(|s| s.fx.is_some());
                    for release in [Some(release), second.map(|s| release + s)].into_iter().flatten() {
                    if !own_fx && shot == Shot::Bullet {
                        // Вспышка с дымом у ствола, по направлению выстрела.
                        let d = aim - hand;
                        let angle = if facing > 0.0 { d.y.atan2(d.x) } else { (-d.y).atan2(-d.x) };
                        let flash = burst(&mut commands, &assets, "muzzle", hand + d.normalize_or_zero() * height * 0.18, height * 0.55, angle, facing < 0.0, 0.2, 0.25, 0.0);
                        if release > 0.0 {
                            commands.entity(flash).insert((Wait(release), Visibility::Hidden));
                        }
                    }
                    if !own_fx {
                        spawn_shot(
                            &mut commands,
                            &mut meshes,
                            &mut materials,
                            &assets,
                            ShotPath {
                                shot,
                                from: hand,
                                to: aim,
                                delay: release,
                                flight,
                                height,
                            },
                        );
                    }
                    }
                    // Выстрел виден дольше рывка: клип спрайта не сжимается в мелькание.
                    seconds = seconds.max(release + second.unwrap_or(0.0) + flight + 0.35);
                }
                // Нарисованный подход: пыль на толчке, у цели при торможении и на приземлении дома.
                let approach = spell.and_then(|s| s.approach);
                if let Some(a) = approach
                    && let Some((home, h, facing)) = models.iter().find(|(m, _)| m.id == *unit).map(|(m, _)| (m.home, m.body_h, m.facing))
                {
                    let spot = to - Vec2::X * facing * a.reach * h;
                    for (at, wait, size) in [(home, a.dash[0], 0.42), (spot, a.dash[1], 0.36), (home, a.back[1] + HIT_STOP, 0.34)] {
                        for side in [-0.5, 0.5] {
                            let puff = burst(&mut commands, &assets, "mist", at + Vec2::new(side * h * 0.3, h * 0.06), h * size, side, false, 0.45, 0.7, h * 0.12);
                            commands.entity(puff).insert((Wait(wait), Visibility::Hidden));
                            under_units(&mut commands, puff);
                        }
                    }
                }
                if let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *unit) {
                    anim.play(
                        Clip::Attack {
                            to,
                            big,
                            skill: *kind == AbilityKind::Skill,
                        },
                        seconds,
                    );
                    anim.approach = approach;
                }
            }
            Event::WindChanged { wind, by } => {
                // Кто развернул ветер — видно по нему самому; здесь — какой теперь ветер.
                let _ = by;
                notice(
                    &mut calls,
                    Some(crate::view::crystal(*wind)),
                    crate::crew::element_label(*wind).to_string(),
                    "ветер меняется".into(),
                    crate::view::element_glow(*wind),
                    look.banner_ult,
                );
            }
            Event::Charging { name, .. } => {
                notice(
                    &mut calls,
                    None,
                    name.clone(),
                    "сорвите замах ультами!".into(),
                    Color::srgb(1.0, 0.35, 0.25),
                    look.banner_ult * 1.5,
                );
            }
            Event::ChargeBroken { unit } => {
                notice(
                    &mut calls,
                    None,
                    "Замах сорван!".into(),
                    screen.battle.unit(*unit).def.name.clone(),
                    crate::menu::GOLD,
                    look.banner_ult,
                );
                screen_fx.shake = Some((once(look.screen_shake_time), look.screen_shake_px));
            }
            Event::Grabbed { unit, .. } => {
                let unit = screen.battle.unit(*unit);
                // Врага в хватке игроку спасать не надо.
                if unit.side == Side::Ally {
                    notice(
                        &mut calls,
                        Some("ui/battle/status/grabbed.png".into()),
                        format!("{} в хватке!", unit.def.name),
                        "ульта вырвет".into(),
                        Color::srgb(0.35, 0.9, 0.85),
                        look.banner_ult * 1.5,
                    );
                }
                screen_fx.shake = Some((once(look.screen_shake_time), look.screen_shake_px));
            }
            Event::Struggled { unit } => {
                if let Some((at, height)) = place(&models, *unit) {
                    pop(&mut commands, at, height, "ui/battle/status/skip.png", 0.0);
                }
            }
            Event::Freed { unit, .. } => {
                if let Some((at, height)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "smoke", at + Vec2::Y * height * 0.5, height * 0.9, 0.0, false, 0.5, 0.3, 0.0);
                    pop(&mut commands, at, height, "ui/battle/status/freed.png", 0.0);
                }
            }
            Event::BroadsideFired => {
                notice(&mut calls, None, "Залп корабля!".into(), String::new(), BROADSIDE, look.banner_ult);
                screen_fx.shake = Some((once(look.screen_shake_time), look.screen_shake_px * 1.3));
            }
            Event::Damage {
                source,
                target,
                amount,
                weakness,
                crit,
                absorbed,
            } => {
                let Some((at, height)) = place(&models, *target) else {
                    continue;
                };
                // Отброс — от атакующего; залп корабля бьёт «с нашей стороны».
                let from = source
                    .and_then(|s| place(&models, s))
                    .map(|(p, _)| p)
                    .unwrap_or(Vec2::new(-270.0, -480.0));
                let dir = (at - from).normalize_or_zero();
                // Крюк не толкает, а дёргает цель к бросившему.
                let dir = if screen.spell.as_ref().is_some_and(|s| s.hook) { -dir } else { dir };
                // Контакт: ближний боец и цель замирают на миг, крит — дольше.
                let stop = if *crit { HIT_STOP * 1.6 } else { HIT_STOP };
                let mut contact = false;
                if let Some(s) = source
                    && let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *s)
                    && anim.approach.is_some()
                {
                    // Удар по нескольким: сам боец замирает только на последнем, иначе вращение спотыкается.
                    let more = screen
                        .queue
                        .iter()
                        .take_while(|e| !matches!(e, Event::AbilityUsed { .. } | Event::TurnStarted { .. }))
                        .any(|e| matches!(e, Event::Damage { source: Some(by), .. } if by == s));
                    if !more {
                        anim.freeze = stop;
                    }
                    contact = true;
                }
                let dir = dir * screen.spell.as_ref().and_then(|s| s.push).unwrap_or(1.0);
                if let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *target) {
                    // Весь удар ушёл в щит — закрылся, а не отшатнулся.
                    let hero = &screen.battle.unit(*target).def.id;
                    let blocked = *absorbed > 0 && absorbed >= amount;
                    if blocked && screen.field.animated.get(hero).is_some_and(|a| a.has(Act::Guard)) {
                        anim.play(Clip::Act(Act::Guard), 0.0);
                    } else {
                        anim.play(
                            Clip::Hit { dir },
                            look.hit_time * if *crit || *weakness { 1.4 } else { 1.0 },
                        );
                    }
                    anim.flash = 1.0;
                    if contact {
                        anim.freeze = stop;
                    }
                }
                let color = match (source, weakness) {
                    (None, _) => BROADSIDE,
                    (_, true) => WEAKNESS,
                    _ if screen.battle.unit(*target).side == Side::Ally => DAMAGE_OURS,
                    _ => DAMAGE,
                };
                let size = if *crit {
                    DAMAGE_SIZE * look.crit_scale
                } else {
                    DAMAGE_SIZE
                };
                // Слабость — золотая цифра, крит — крупная с «!».
                let label = if *crit {
                    format!("-{amount}!")
                } else {
                    format!("-{amount}")
                };
                *hits += 1;
                // Рисованные эффекты на цели: искры всегда; дуга — ближний удар, молния — разряд,
                // брызги — склянка.
                let center = at + Vec2::new(0.0, height * 0.5);
                let tilt = (*hits as f32 * 1.7).sin() * 0.5;
                let k = if *crit { 1.4 } else { 1.0 };
                if source.is_none() {
                    // Залп корабля: ядро разрывается огнём.
                    burst(&mut commands, &assets, "cannon", center, height * 1.1, -0.6, false, 0.5, 0.3, 0.0);
                } else {
                    burst(&mut commands, &assets, "impact", center, height * 0.75 * k, tilt, false, 0.32, 0.35, 0.0);
                }
                if *crit {
                    burst(&mut commands, &assets, "crit", center + Vec2::Y * height * 0.15, height * 1.0, tilt, false, 0.4, 0.4, 0.0);
                }
                let shot = source.and_then(|s| models.iter().find(|(m, _)| m.id == s)).map(|(m, _)| m.shot);
                // Своё заклинание с места (ноты, медуза) — у него свой удар, сабельной дуги нет.
                // Укол, вращение и вальс — тоже без дуги: след дают сами эффекты.
                let own_cast = screen.spell.as_ref().is_some_and(|s| {
                    s.fx.is_some() && (s.stay || s.approach.is_some() || matches!(s.fx, Some(crate::spells::SpellFx::StormWaltz | crate::spells::SpellFx::ThousandShadows)))
                });
                match shot {
                    Some(None) if !own_cast => {
                        let angle = dir.y.atan2(dir.x) - 0.6 + tilt * 0.4;
                        burst(&mut commands, &assets, "slash", center, height * 1.05 * k, angle, dir.x < 0.0, 0.3, 0.2, 0.0);
                    }
                    Some(Some(Shot::Spark)) => {
                        burst(&mut commands, &assets, "lightning", center + Vec2::Y * height * 0.2, height * 0.9, tilt * 0.3, false, 0.35, 0.15, 0.0);
                    }
                    Some(Some(Shot::Wind)) => {
                        burst(&mut commands, &assets, "wind_slash", center, height * 1.0, tilt, dir.x < 0.0, 0.4, 0.25, 0.0);
                    }
                    Some(Some(Shot::Flask)) => {
                        burst(&mut commands, &assets, "splash", at + Vec2::Y * height * 0.3, height * 0.8, 0.0, false, 0.45, 0.25, 0.0);
                        let mut seed = (*hits as u32).wrapping_mul(2_654_435_761) | 1;
                        crate::healing::acid(&mut commands, &assets, at, height, &mut seed);
                    }
                    _ => {}
                }
                let dx = DAMAGE_JITTER[*hits % DAMAGE_JITTER.len()];
                float(
                    &mut commands,
                    head(at, height, dx),
                    label,
                    color,
                    size,
                    look.float_time,
                    look.float_px,
                    look.pop_scale,
                );
            }
            Event::Shielded { target, amount, .. } => {
                if let Some((at, height)) = place(&models, *target) {
                    float(
                        &mut commands,
                        head(at, height, 0.0),
                        format!("+{amount}"),
                        SHIELD_TEXT,
                        DAMAGE_SIZE * 0.85,
                        look.float_time,
                        look.float_px,
                        look.pop_scale,
                    );
                }
            }
            Event::ShieldBroken { unit } => {
                if let Some((at, height)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "impact", at + Vec2::Y * height * 0.5, height * 0.9, 0.0, false, 0.35, 0.4, 0.0);
                    float(
                        &mut commands,
                        head(at, height, 0.0),
                        "щит сбит".into(),
                        SHIELD_TEXT,
                        DAMAGE_SIZE * 0.8,
                        look.float_time,
                        look.float_px,
                        look.pop_scale,
                    );
                }
            }
            // Лечение впустую (все целы) не показываем: брызги склянки Мэй лечат каждый ход.
            Event::Healed { target, amount, .. } if *amount > 0 => {
                if let Some((at, height)) = place(&models, *target) {
                    burst(&mut commands, &assets, "heal", at + Vec2::Y * height * 0.45, height * 0.9, 0.0, false, 0.9, 0.15, height * 0.35);
                    let from = head(at, height, 0.0);
                    float(
                        &mut commands,
                        from,
                        format!("+{amount}"),
                        HEAL,
                        DAMAGE_SIZE * 0.9,
                        look.float_time,
                        look.float_px,
                        look.pop_scale,
                    );
                }
            }
            Event::Advanced { unit, .. } | Event::Delayed { unit, .. } => {
                let icon = if matches!(event, Event::Advanced { .. }) { "haste" } else { "slow" };
                if let Some((at, height)) = place(&models, *unit) {
                    pop(&mut commands, at, height, &format!("ui/battle/status/{icon}.png"), 0.0);
                }
            }
            // Статус лёг — его значок; горение — оранжевая цифра.
            Event::StatusApplied { unit, status, .. } => {
                if let Some((at, height)) = place(&models, *unit) {
                    // Второй и третий статус того же удара — рядом, а не поверх первого.
                    let n = screen.shown_status.get(unit.0).map_or(0, |s| s.len());
                    pop(&mut commands, at, height, crate::status_icons::icon(*status), [0.0, 1.0, -1.0][n.saturating_sub(1) % 3]);
                }
            }
            Event::Burned { unit, amount, .. } => {
                if let Some((at, height)) = place(&models, *unit) {
                    // Само пламя на бойце вспыхивает выше (grapeshot.rs).
                    float(&mut commands, head(at, height, 0.0), format!("-{amount}"), BURN, DAMAGE_SIZE * 0.85, look.float_time, look.float_px, look.pop_scale);
                }
                if let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *unit) {
                    anim.flash = 1.0;
                }
            }
            Event::Poisoned { unit, amount, .. } => {
                if let Some((at, height)) = place(&models, *unit) {
                    float(&mut commands, head(at, height, 0.0), format!("-{amount}"), POISON, DAMAGE_SIZE * 0.85, look.float_time, look.float_px, look.pop_scale);
                }
                if let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *unit) {
                    anim.flash = 1.0;
                }
            }
            Event::Revived { unit, .. } => {
                let up = &screen.battle.unit(*unit).def.name;
                notice(&mut calls, None, "Второе дыхание!".into(), format!("{up} снова в строю"), HEAL, look.banner_ult);
                if let Some((at, h)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "heal", at + Vec2::Y * h * 0.45, h * 1.3, 0.0, false, 1.0, 0.2, h * 0.35);
                }
                // Поза поражения сбрасывается: боец снова стоит.
                if let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *unit) {
                    anim.clip = Clip::Idle;
                    anim.elapsed = 0.0;
                }
            }
            Event::Dodged { unit } => {
                let hero = &screen.battle.unit(*unit).def.id;
                if screen.field.animated.get(hero).is_some_and(|a| a.has(Act::Dodge))
                    && let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *unit)
                {
                    anim.play(Clip::Act(Act::Dodge), 0.0);
                }
                if let Some((at, height)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "smoke", at + Vec2::Y * height * 0.5, height * 0.8, 0.0, false, 0.5, 0.3, 0.0);
                    float(&mut commands, head(at, height, 0.0), "уклон!".into(), SHIFT, DAMAGE_SIZE * 0.9, look.float_time, look.float_px, look.pop_scale);
                }
            }
            Event::Warded { unit } => {
                if let Some((at, height)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "impact", at + Vec2::Y * height * 0.55, height * 0.7, 0.0, false, 0.4, 0.2, 0.0);
                    pop(&mut commands, at, height, "ui/battle/status/ward.png", 0.0);
                }
            }
            Event::Saved { unit, .. } => {
                let saved = &screen.battle.unit(*unit).def.name;
                notice(&mut calls, None, "Не сегодня!".into(), format!("{saved} остаётся в строю"), HEAL, look.banner_ult);
                if let Some((at, h)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "heal", at + Vec2::Y * h * 0.45, h * 1.3, 0.0, false, 1.0, 0.2, h * 0.35);
                }
            }
            Event::Defeated { unit } => {
                if let Some((at, h)) = place(&models, *unit) {
                    burst(&mut commands, &assets, "smoke", at + Vec2::Y * h * 0.35, h * 1.1, 0.0, false, 1.1, 0.5, h * 0.2);
                }
                if let Some((_, mut anim)) = models.iter_mut().find(|(m, _)| m.id == *unit) {
                    anim.play(Clip::Death, look.death_time);
                }
            }
            Event::BattleEnded { outcome } => {
                // Победители радуются.
                let winners = if *outcome == battle_core::Outcome::Victory {
                    Side::Ally
                } else {
                    Side::Enemy
                };
                for (model, mut anim) in &mut models {
                    if screen.battle.unit(model.id).side == winners
                        && screen.shown_hp[model.id.0] > 0
                    {
                        anim.play(Clip::Victory, VICTORY_SECONDS);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Время эффектов идёт вместе со скоростью боя и стоит на паузе.
pub fn fx_delta(time: &Time, screen: &BattleScreen) -> std::time::Duration {
    if screen.paused {
        std::time::Duration::ZERO
    } else {
        time.delta().mul_f32(screen.speed as f32)
    }
}

/// Снаряд и вспышка у ствола. Простые формы — это эффекты, а не персонажи.
/// Крюк Борга на цепи: ждёт в руке, летит к цели, держится миг и тянется обратно.
#[derive(Component)]
pub struct HookThrow {
    delay: f32,
    out: f32,
    t: f32,
    from: Vec2,
    to: Vec2,
}

#[derive(Component)]
pub struct HookTip;

#[derive(Component)]
pub struct HookChain;

/// Крюк: высота рисунка и толщина цепи (в ростах бойца), сколько держится и возвращается (с).
const HOOK_SIZE: f32 = 0.48;
const HOOK_ASPECT: f32 = 340.0 / 900.0;
const HOOK_CHAIN: f32 = 0.05;
const HOOK_HOLD: f32 = 0.1;
const HOOK_BACK: f32 = 0.3;

fn spawn_hook(commands: &mut Commands, assets: &AssetServer, from: Vec2, to: Vec2, delay: f32, out: f32, height: f32) {
    let thick = height * HOOK_CHAIN;
    let hook = Vec2::new(height * HOOK_SIZE * HOOK_ASPECT, height * HOOK_SIZE);
    commands
        .spawn((
            HookThrow { delay, out, t: 0.0, from, to },
            Transform::from_xyz(0.0, 0.0, Z_FLOATING - 1.0),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                HookChain,
                Sprite {
                    image: assets.load("fx/vfx/chain_strip.png"),
                    custom_size: Some(Vec2::new(1.0, thick)),
                    image_mode: SpriteImageMode::Tiled {
                        tile_x: true,
                        tile_y: false,
                        stretch_value: thick / 170.0,
                    },
                    ..default()
                },
                bevy::sprite::Anchor::CENTER_LEFT,
                Transform::from_xyz(from.x, from.y, 0.0),
            ));
            p.spawn((
                HookTip,
                Sprite {
                    image: assets.load("fx/vfx/hook.png"),
                    custom_size: Some(hook),
                    ..default()
                },
                // Кольцо крюка — у цепи, острие — к цели.
                bevy::sprite::Anchor(Vec2::new(0.0, 0.445)),
                Transform::from_xyz(from.x, from.y, 0.01),
            ));
        });
}

type ChainQuery<'w, 's> =
    Query<'w, 's, (&'static mut Transform, &'static mut Sprite), (With<HookChain>, Without<HookTip>)>;

/// Крюк летит, держится в цели и возвращается; цепь тянется от руки до кольца крюка.
pub fn animate_hooks(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut hooks: Query<(Entity, &mut HookThrow, &mut Visibility, &Children)>,
    mut tips: Query<&mut Transform, (With<HookTip>, Without<HookChain>)>,
    mut chains: ChainQuery,
) {
    let dt = fx_delta(&time, &screen).as_secs_f32();
    for (entity, mut hook, mut visible, children) in &mut hooks {
        if hook.delay > 0.0 {
            hook.delay -= dt;
            continue;
        }
        *visible = Visibility::Inherited;
        hook.t += dt;
        let (out, hold) = (hook.out, hook.out + HOOK_HOLD);
        let k = if hook.t < out {
            // Летит с замедлением к концу — бросок тяжёлый.
            let x = hook.t / out;
            1.0 - (1.0 - x) * (1.0 - x)
        } else if hook.t < hold {
            1.0
        } else {
            let x = ((hook.t - hold) / HOOK_BACK).min(1.0);
            1.0 - x * x
        };
        // Летит чуть навесом.
        let at = hook.from.lerp(hook.to, k) + Vec2::Y * 30.0 * (PI * k).sin() * (hook.t < out) as u8 as f32;
        let d = at - hook.from;
        let angle = d.y.atan2(d.x);
        for child in children.iter() {
            if let Ok(mut tf) = tips.get_mut(child) {
                tf.translation.x = at.x;
                tf.translation.y = at.y;
                // Верх картинки (кольцо) смотрит назад, к руке.
                tf.rotation = Quat::from_rotation_z(angle + PI / 2.0);
            }
            if let Ok((mut tf, mut sprite)) = chains.get_mut(child) {
                tf.translation.x = hook.from.x;
                tf.translation.y = hook.from.y;
                tf.rotation = Quat::from_rotation_z(angle);
                if let Some(size) = sprite.custom_size.as_mut() {
                    size.x = d.length().max(1.0);
                }
            }
        }
        if hook.t >= hold + HOOK_BACK {
            commands.entity(entity).despawn();
        }
    }
}

/// Полёт снаряда: откуда, куда, через сколько после начала замаха и сколько летит.
struct ShotPath {
    shot: Shot,
    from: Vec2,
    to: Vec2,
    delay: f32,
    flight: f32,
    /// Рост стрелка — по нему размер рисованного снаряда.
    height: f32,
}

fn spawn_shot(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    assets: &AssetServer,
    path: ShotPath,
) {
    let ShotPath { shot, from, to, delay, flight, height } = path;
    let hidden = if delay > 0.0 { Visibility::Hidden } else { Visibility::Inherited };
    if shot == Shot::Bullet {
        // Пуля — трассер: белое ядро и тающий золотой хвост, летит носом вперёд.
        commands.spawn((
            Projectile {
                delay,
                timer: once(flight),
                from,
                to,
                arc: 0.0,
                spin: 0.0,
            },
            Sprite {
                image: assets.load("fx/vfx/tracer.png"),
                custom_size: Some(Vec2::new(height * TRACER_WIDTH, height * TRACER_LENGTH)),
                // Голова картинки вверху; якорь у головы — хвост тянется за пулей.
                ..default()
            },
            bevy::sprite::Anchor(Vec2::new(0.0, 0.4)),
            Transform::from_xyz(from.x, from.y, Z_FLOATING - 1.0),
            hidden,
        ));
        return;
    }
    if shot == Shot::Flask {
        // Склянка — рисунок из позы броска Мэй, крупно, кувыркается, с зелёным сиянием.
        let size = height * FLASK_SIZE;
        commands
            .spawn((
                Projectile {
                    delay,
                    timer: once(flight),
                    from,
                    to,
                    arc: height * FLASK_ARC,
                    spin: FLASK_SPIN,
                },
                Sprite {
                    image: assets.load("fx/vfx/flask.png"),
                    custom_size: Some(Vec2::new(size, size * 160.0 / 109.0)),
                    ..default()
                },
                Transform::from_xyz(from.x, from.y, Z_FLOATING - 1.0),
                hidden,
            ))
            .with_child((
                Sprite {
                    image: assets.load("fx/glow.png"),
                    color: Color::srgba(0.45, 1.0, 0.5, 0.55),
                    custom_size: Some(Vec2::splat(size * 2.0)),
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, -0.1),
            ));
        return;
    }
    let (mesh, color, arc, spin, flash): (Mesh, Color, f32, f32, Option<Color>) = match shot {
        // Вспышка у ствола — рисованная (burst «muzzle»).
        Shot::Bullet => (Capsule2d::new(2.5, 16.0).into(), Color::srgb(1.0, 0.92, 0.55), 0.0, 0.0, None),
        Shot::Flask => (
            Circle::new(7.0).into(),
            Color::srgb(0.45, 1.0, 0.5),
            60.0,
            1.5,
            None,
        ),
        Shot::Wind => (
            Ellipse::new(16.0, 5.0).into(),
            Color::srgba(0.8, 1.0, 0.95, 0.85),
            10.0,
            0.0,
            None,
        ),
        Shot::Spark => (
            Capsule2d::new(2.0, 20.0).into(),
            Color::srgb(0.6, 0.9, 1.0),
            0.0,
            0.0,
            Some(Color::srgb(0.6, 0.9, 1.0)),
        ),
    };
    commands.spawn((
        Projectile {
            delay,
            timer: once(flight),
            from,
            to,
            arc,
            spin,
        },
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(materials.add(color)),
        Transform::from_xyz(from.x, from.y, Z_FLOATING - 1.0),
        hidden,
    ));
    if let Some(color) = flash {
        commands.spawn((
            Flash {
                timer: once(0.12),
                color,
            },
            Mesh2d(meshes.add(Circle::new(9.0))),
            MeshMaterial2d(materials.add(color)),
            Transform::from_xyz(from.x, from.y, Z_FLOATING - 1.0),
        ));
    }
}

/// Полёт снарядов и угасание вспышек.
pub fn animate_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut shots: Query<(Entity, &mut Projectile, &mut Transform, &mut Visibility), Without<Flash>>,
    mut flashes: Query<(
        Entity,
        &mut Flash,
        &mut Transform,
        &MeshMaterial2d<ColorMaterial>,
    )>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let dt = fx_delta(&time, &screen);
    for (entity, mut shot, mut transform, mut visible) in &mut shots {
        if shot.delay > 0.0 {
            shot.delay -= dt.as_secs_f32();
            if shot.delay > 0.0 {
                continue;
            }
            *visible = Visibility::Inherited;
        }
        shot.timer.tick(dt);
        let t = shot.timer.fraction();
        let at = shot.from.lerp(shot.to, t) + Vec2::Y * shot.arc * 4.0 * t * (1.0 - t);
        // Направление полёта с учётом дуги — пуля смотрит носом вперёд.
        let ahead = shot.from.lerp(shot.to, (t + 0.02).min(1.0))
            + Vec2::Y * shot.arc * 4.0 * (t + 0.02) * (1.0 - t - 0.02);
        let dir = (ahead - at).normalize_or(shot.to - shot.from);
        let angle = if shot.spin != 0.0 {
            t * shot.spin * 2.0 * PI
        } else {
            dir.y.atan2(dir.x) - PI / 2.0
        };
        transform.translation.x = at.x;
        transform.translation.y = at.y;
        transform.rotation = Quat::from_rotation_z(angle);
        if shot.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut flash, mut transform, material) in &mut flashes {
        flash.timer.tick(dt);
        let t = flash.timer.fraction();
        transform.scale = Vec3::splat(1.0 + t);
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.color = flash.color.with_alpha(1.0 - t);
        }
        if flash.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

pub fn animate_floating(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut texts: Query<(Entity, &mut Floating, &mut Transform, &mut TextColor, Option<&mut Text2dShadow>)>,
) {
    let dt = fx_delta(&time, &screen);
    for (entity, mut float, mut transform, mut color, shadow) in &mut texts {
        float.timer.tick(dt);
        let t = float.timer.fraction();
        // Цифра «выстреливает» крупной и быстро садится в обычный размер, затем всплывает.
        let pop = (t / 0.15).min(1.0);
        transform.scale = Vec3::splat(float.pop + (1.0 - float.pop) * pop);
        transform.translation = float.from + Vec3::Y * float.rise * t;
        let alpha = 1.0 - t.powi(3);
        color.0 = float.color.with_alpha(alpha);
        if let Some(mut shadow) = shadow {
            shadow.color = shadow.color.with_alpha(0.85 * alpha);
        }
        if float.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Значок состояния: выскакивает крупнее своего размера, садится, всплывает и тает.
pub fn animate_float_icons(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut icons: Query<(Entity, &mut FloatIcon, &mut Transform, &mut Sprite)>,
) {
    let dt = fx_delta(&time, &screen);
    for (entity, mut icon, mut tf, mut sprite) in &mut icons {
        icon.timer.tick(dt);
        let t = icon.timer.fraction();
        let k = (t / 0.22).min(1.0);
        tf.scale = Vec3::splat(k * (1.0 + 1.1 * (1.0 - k)));
        tf.translation = icon.from + Vec3::Y * 34.0 * (1.0 - (1.0 - t).powi(2));
        sprite.color.set_alpha(((1.0 - t) / 0.3).min(1.0));
        if icon.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

pub fn animate_screen(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut fx: ResMut<ScreenFx>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
    mut dim: Query<&mut Sprite, With<SkyDim>>,
) {
    let dt = fx_delta(&time, &screen);
    let mut offset = Vec2::ZERO;
    if let Some((timer, size)) = &mut fx.shake {
        timer.tick(dt);
        let t = timer.fraction();
        let amp = *size * (1.0 - t);
        offset = Vec2::new(
            amp * (t * 7.0 * 2.0 * PI).sin(),
            amp * 0.6 * (t * 5.0 * 2.0 * PI).cos(),
        );
        if timer.is_finished() {
            fx.shake = None;
        }
    }
    let mut alpha = 0.0;
    if let Some((timer, strength, hold)) = &mut fx.dim {
        timer.tick(dt);
        let t = timer.fraction();
        // Быстро темнеет, плавно светлеет.
        alpha = *strength
            * if t < 0.15 {
                t / 0.15
            } else {
                1.0 - ((t - *hold) / (1.0 - *hold)).max(0.0)
            };
        if timer.is_finished() {
            fx.dim = None;
        }
    }
    for mut transform in &mut camera {
        transform.translation.x = offset.x;
        transform.translation.y = offset.y;
    }
    for mut sprite in &mut dim {
        sprite.color = Color::srgba(0.02, 0.04, 0.12, alpha);
    }
}
