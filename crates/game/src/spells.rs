//! Эффекты умений: у умения свой рисунок вместо общего снаряда.
//!
//! Порыв — серп ветра летит в одну цель. Вихрь — смерч идёт от бойца по вражеской линии и
//! задевает цели по очереди (урон каждой — когда смерч до неё дошёл). Буря — над врагами
//! сгущается туча, льёт дождь, в каждого бьёт молния. Клинки (Рэн): укол, круговой удар (кольцо
//! взмаха крутится вокруг бойца и бежит с ним к цели, потом разрез по цели), грозовой вальс —
//! молния в поднятые сабли, боец молнией перескакивает от врага к врагу и режет каждого. Юна: ноты аккорда
//! волной во врага, шанти — ноты к союзникам, соло — огненное кольцо и пламя над отрядом. Ива:
//! медуза бьёт фиолетовой молнией, пускает пузыри-щиты к союзникам, на ульте вспыхивает маяком —
//! столбы света на отряд. Какое умение каким эффектом показано и его темп — в `data/spells.json`.

use std::collections::HashMap;
use std::f32::consts::TAU;

use battle_core::{AbilityKind, Event, UnitId};
use bevy::prelude::*;
use serde::Deserialize;

use crate::bolt::{BoltMaterial, LiveBolt, strip};
use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{Rig, UnitModel, Z_FLOATING};

const Z_TORNADO: f32 = Z_FLOATING - 6.0;
const Z_CLOUD: f32 = Z_FLOATING - 5.0;
const Z_RAIN: f32 = Z_FLOATING - 4.5;
const Z_BOLT: f32 = Z_FLOATING - 4.0;
const LEAVES: usize = 9;
/// Ширина рисунка стены ветра к высоте (fx/wind_wall.png).
const WALL_ASPECT: f32 = 0.78;
const LEAF: Color = Color::srgb(0.55, 0.9, 0.45);
const RAIN: Color = Color::srgba(0.78, 0.86, 1.0, 0.55);
const DUSK_GLOW: Color = Color::srgba(0.62, 0.34, 1.0, 0.6);
const BOLT_GLOW: Color = Color::srgba(0.55, 0.75, 1.0, 0.5);
const BOLT_CORE: Color = Color::srgb(0.95, 0.97, 1.0);
const GLOW_BLUE: Color = Color::srgb(0.8, 0.9, 1.0);
/// Огонь Юны (порох) и золото её шанти.
const FIRE: Color = Color::srgb(1.0, 0.62, 0.25);
const GOLD: Color = Color::srgb(1.0, 0.86, 0.45);
/// Молния медузы Ивы: сиреневое свечение, бело-сиреневая сердцевина.
const JELLY_GLOW: Color = Color::srgba(0.72, 0.5, 1.0, 0.55);
const JELLY_CORE: Color = Color::srgb(0.96, 0.9, 1.0);
const JELLY: Color = Color::srgb(0.75, 0.65, 1.0);
/// Сталь мельницы Яроша; огонь его ярости и пыль палубы под ударом.
const STEEL: Color = Color::srgb(0.85, 0.89, 0.95);
const RAGE: Color = Color::srgb(1.0, 0.55, 0.18);
const DUST: Color = Color::srgba(0.86, 0.76, 0.6, 0.85);
/// Свет маяка Ивы.
const BEACON: Color = Color::srgb(0.85, 0.95, 1.0);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SpellFx {
    Gust,
    Whirlwind,
    Storm,
    Thrust,
    WhirlSlash,
    /// Рэн: грозовой вальс — исчезает, возникает у каждого врага к его удару, режет и
    /// возвращается (сам боец — `waltz.rs`, молнии и разрезы — здесь).
    StormWaltz,
    /// Тэсс: «Тысяча теней» — в дыму возникает у каждого врага со своим ударом (waltz.rs).
    ThousandShadows,
    /// Ярош: мельница — бросается в середину врагов и неистово крутится с мечом, режет каждого
    /// по очереди и возвращается (сам боец, диск и пыль — `blade_fury.rs`, разрезы — здесь).
    BladeFury,
    /// Ярош: «Раскол неба» — рывок к цели, меч над головой, удар плашмя в палубу: ударная волна,
    /// пыль, трещины к задетым (боец — `blade_fury.rs`, разрез и трещины — здесь).
    SkySplit,
    WindWall,
    /// Эфирный купол Дрейка: та же стена, другой рисунок.
    AetherWall,
    /// Юна: аккорд — три ноты волной летят в цель и разрываются огненным кольцом.
    Chord,
    /// Юна: шанти — ноты взлетают над ней и разлетаются к каждому союзнику.
    Shanty,
    /// Юна: огненное соло — кольцо огня от неё по палубе, веер нот, пламя над отрядом.
    Solo,
    /// Ива: медуза бьёт сиреневой молнией.
    JellyZap,
    /// Ива: медуза пускает пузыри, у союзников они раздуваются в щиты.
    BubbleWard,
    /// Ива: медуза вспыхивает маяком, на отряд падают столбы света, павший встаёт.
    Beacon,
    /// Кая: «Свинцовый ливень» — шквал трассеров волнами по вражеской палубе (lead_rain.rs).
    LeadRain,
    /// Кая: «Картечь» — веер раскалённой дроби от бедра, враги загораются волной (grapeshot.rs).
    Grapeshot,
    /// Тэсс: шаг в тень — исчезает в дыму, бьёт из-за спины цели, возвращается (shadow_step.rs).
    ShadowStep,
    /// Мэй: «Перевязка» — светящийся бинт летит к союзнику и обвивает его (healing.rs).
    Bandage,
    /// Мэй: «Целебный бриз» — колба лопается, зелёный вихрь с листьями обходит отряд (healing.rs).
    Breeze,
    /// Тарас: грозовой шар — разряды от удара.
    Flail,
    /// Тарас: «Вытянуть силы» — цепь держит врага, на каждом рывке к Тарасу бегут молнии и сгустки сил.
    FlailDrain,
    /// Тарас: «Грозовые оковы» — от пролома в палубе к каждому врагу бьют молнии-цепи.
    Shackles,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Spell {
    /// Свой эффект; нет — общий снаряд стрелка (склянка, пуля), но со своим замахом и броском.
    #[serde(default)]
    pub fx: Option<SpellFx>,
    /// Когда снаряд покидает руку (с от начала клипа): кадр броска в рисованном клипе.
    #[serde(default)]
    pub release: Option<f32>,
    /// Откуда летит снаряд: вперёд и вверх, в ростах бойца.
    #[serde(default)]
    pub hand: Option<[f32; 2]>,
    /// Второй выстрел обычной атаки (Кая): через сколько секунд после первого; вспышка и пуля свои,
    /// урон приходит со второй пулей.
    #[serde(default)]
    pub second: Option<f32>,
    /// Боец действует на месте (рёв, аура): риг не бежит к цели, всё в кадрах клипа.
    #[serde(default)]
    pub stay: bool,
    /// Бросок крюка на цепи с места (Борг): крюк летит к цели, вонзается, цепь тянет обратно.
    #[serde(default)]
    pub hook: bool,
    /// Удар ботинком в палубу к концу замаха: волна и трещины от ноги (ульта Борга).
    #[serde(default)]
    pub stomp: bool,
    /// Пока держится щит, вокруг бойца стальной купол (ульта Борга).
    #[serde(default)]
    pub dome: bool,
    /// Замах до первого попадания (с); нет — как у прочих умений этого вида.
    #[serde(default)]
    pub windup: Option<f32>,
    /// Пауза между попаданиями по целям (с); нет — общая.
    #[serde(default)]
    pub hit_gap: Option<f32>,
    /// Ближний бой: разбег к цели и отскок по кадрам клипа; нет — общий рывок рига.
    #[serde(default)]
    pub approach: Option<Approach>,
    /// Во сколько раз сильнее обычного отбрасывает цель (тяжёлое оружие).
    #[serde(default)]
    pub push: Option<f32>,
    /// Волны по всем врагам (ливень Каи): волна не короче стольких секунд, даже если цель одна.
    #[serde(default)]
    pub wave: Option<f32>,
}

/// Подход к цели и возврат: секунды от начала клипа, когда боец в нём бежит и отскакивает.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Approach {
    pub dash: [f32; 2],
    pub back: [f32; 2],
    /// Где встаёт: расстояние до цели в ростах бойца (длина руки с оружием).
    pub reach: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Tuning {
    /// Длина серпа порыва — в ростах бойца.
    pub gust_length: f32,
    /// Высота смерча — в ростах бойца; оборотов в секунду; сколько уходит за последнюю цель (с).
    pub tornado_height: f32,
    pub tornado_spin_hz: f32,
    pub tornado_exit: f32,
    /// Туча бури: ширина и высота центра на поле, сколько висит после последней молнии (с).
    pub storm_cloud_width: f32,
    pub storm_cloud_y: f32,
    pub storm_linger: f32,
    pub rain_drops: usize,
    pub bolt_time: f32,
    /// Сколько живёт разрез клинка (с); откуда бьёт молния с неба (высота на поле).
    pub slash_time: f32,
    pub sky_y: f32,
    /// Стена ветра: высота купола в ростах бойца, сколько живёт (с), оборотов вихря в секунду.
    /// Тысяча теней: как вальс (уход, появление до удара, сколько стоит после, приземление, окна ударов и финал
    /// в секундах клипа), расстояние до цели в её ростах.
    pub shade_vanish: f32,
    pub shade_appear: f32,
    pub shade_stay: f32,
    pub shade_land: f32,
    pub shade_reach: f32,
    pub shade_cuts: Vec<[f32; 2]>,
    pub shade_finale: f32,
    pub wall_height: f32,
    pub wall_time: f32,
    pub wall_spin_hz: f32,
    /// Грозовой вальс: когда исчезает с места (с), за сколько до удара возникает у цели и
    /// сколько стоит после, через сколько после последнего удара возникает дома и сколько
    /// стоит в позе ульты; на каком расстоянии от цели (в её ростах); сколько тает послеобраз;
    /// какой отрезок клипа удара играет у цели (доли).
    pub waltz_vanish: f32,
    pub waltz_appear: f32,
    pub waltz_stay: f32,
    pub waltz_back: f32,
    pub waltz_land: f32,
    pub waltz_reach: f32,
    pub waltz_ghost: f32,
    /// Куски клипа ульты (с от его начала): по удару на врага, по кругу; с какой секунды — финал дома.
    pub waltz_cuts: Vec<[f32; 2]>,
    pub waltz_finale: f32,
    /// Мельница: бросок к врагам (с), сколько крутится после последнего удара и возвращается
    /// (с); сколько раз в секунду разворачивается, оборотов диска в секунду, проходов клипа
    /// умения в секунду; размер диска в ростах бойца.
    pub fury_dash: f32,
    pub fury_linger: f32,
    pub fury_back: f32,
    pub fury_flip_hz: f32,
    pub fury_spin_hz: f32,
    pub fury_loop_hz: f32,
    pub fury_disk: f32,
    /// Ярость перед броском: глаза вспыхивают дома (с); ореол в ростах; где глаза в кадре
    /// (доли ширины и высоты снизу); углей в секунду; отрезок клипа ульты, который крутится,
    /// пока вертится мельница (доли; ролик со своим вращением — и `fury_flip_hz` 0).
    pub fury_ignite: f32,
    pub fury_glow: f32,
    pub fury_eyes: [[f32; 2]; 2],
    pub fury_embers: f32,
    pub fury_loop: [f32; 2],
    /// «Раскол неба» Яроша: рывок к цели (с) и где встаёт перед ней (в её ростах); на сколько
    /// ростов взлетает с мечом над головой, падение до удара (с); сколько стоит после удара и
    /// возвращается (с); клубов пыли в кольце; тряска (с, px).
    pub slam_dash: f32,
    pub slam_reach: f32,
    pub slam_lift: f32,
    pub slam_drop: f32,
    pub slam_hold: f32,
    pub slam_back: f32,
    pub slam_dust: usize,
    pub slam_shake: [f32; 2],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Spells {
    pub tuning: Tuning,
    /// Боец → вид умения (basic, skill, ultimate) → эффект.
    pub units: HashMap<String, HashMap<String, Spell>>,
}

impl Spells {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/spells.json"))
            .expect("data/spells.json корректен")
    }

    pub fn get(&self, unit: &str, kind: AbilityKind) -> Option<&Spell> {
        let key = match kind {
            AbilityKind::Basic => "basic",
            AbilityKind::Skill => "skill",
            AbilityKind::Ultimate => "ultimate",
        };
        self.units.get(unit)?.get(key)
    }
}

/// Корень любого эффекта умения: убирается при выходе из боя.
#[derive(Component)]
pub struct SpellRoot;

/// Серп порыва: летит от руки к цели, у цели расходится и гаснет.
#[derive(Component)]
pub struct GustFx {
    timer: Timer,
    from: Vec2,
    to: Vec2,
    size: Vec2,
}

/// Расходящийся след порыва у цели.
#[derive(Component)]
pub struct Puff {
    timer: Timer,
}

/// Смерч: путь — точки со временем прихода (с от начала).
#[derive(Component)]
pub struct Tornado {
    age: f32,
    /// Размер рисунка смерча.
    size: Vec2,
    path: Vec<(Vec2, f32)>,
    spin_hz: f32,
}

/// Половина смерча (рисунок или зеркальный): попеременно проявляются — смерч крутится.
#[derive(Component)]
pub struct TornadoLayer {
    mirrored: bool,
}

#[derive(Component)]
pub struct Leaf {
    /// Высота на смерче (доля), начальный угол, скорость (оборотов за оборот смерча).
    level: f32,
    phase: f32,
    speed: f32,
}

/// Буря: туча над целями, дождь и молнии в каждую цель в своё время.
#[derive(Component)]
pub struct Storm {
    age: f32,
    windup: f32,
    end: f32,
    strikes: Vec<(Vec2, f32, bool)>,
    cloud_bottom: f32,
    /// Середина и ширина тучи; когда сверкнуть в ней следующей молнией (без цели).
    center_x: f32,
    width: f32,
    next_flicker: f32,
    seed: u32,
}

#[derive(Component)]
pub struct StormCloud;

#[derive(Component)]
pub struct Raindrop {
    x: f32,
    phase: f32,
    top: f32,
    bottom: f32,
}

/// Вспышка: свечение в месте удара молнии или белый проблеск на весь экран.
#[derive(Component)]
pub struct Spark {
    timer: Timer,
    /// Насколько вырастает за жизнь и начальная непрозрачность.
    grow: f32,
    alpha: f32,
}

/// Удар клинком: кусочки эффекта по расписанию (с от начала умения).
#[derive(Component)]
pub struct Blades {
    age: f32,
    steps: Vec<(f32, Piece)>,
    seed: u32,
}

#[derive(Clone, Copy)]
enum Piece {
    /// Разрез (серп) или укол (веретено) — рисунок, угол, размер.
    Slash {
        at: Vec2,
        angle: f32,
        size: Vec2,
        thrust: bool,
        flip: bool,
    },
    /// Молния с неба в точку; толщина — множитель.
    SkyBolt { to: Vec2, width: f32 },
    /// Свечение в точке.
    Glow { at: Vec2, size: f32, color: Color },
    /// Летящий рисунок (нота, пузырь, искра): по дуге (`arc` — подъём середины), с волной поперёк
    /// пути (`wave`), крутится (`spin` оборотов за полёт).
    Fly {
        image: &'static str,
        from: Vec2,
        to: Vec2,
        size: f32,
        flight: f32,
        arc: f32,
        wave: f32,
        spin: f32,
        color: Color,
    },
    /// Молния своего цвета от точки к точке.
    Zap {
        from: Vec2,
        to: Vec2,
        width: f32,
        glow: Color,
        core: Color,
    },
    /// Рисунок в точке: проявляется за `fade_in` (доля), растёт на `grow`, колышется (`wobble`),
    /// тает к концу (пузырь, столб света, кольцо).
    Pulse {
        image: &'static str,
        at: Vec2,
        size: Vec2,
        seconds: f32,
        grow: f32,
        fade_in: f32,
        wobble: f32,
        color: Color,
    },
    /// Короткие разряды во все стороны.
    Arcs { at: Vec2, radius: f32 },
    /// Белый проблеск на весь экран и тряска.
    Flash,
    /// Кольцо кругового взмаха вокруг бойца: держится за его риг и бежит вместе с ним.
    Whirl {
        rig: Entity,
        height: f32,
        seconds: f32,
    },
}

/// Стена ветра: вихревой купол вокруг союзника — поднимается, крутится и тает.
#[derive(Component)]
pub struct WindWallFx {
    age: f32,
    /// Пауза до появления (замах), с.
    delay: f32,
    life: f32,
    spin_hz: f32,
}

/// Слой купола; второй — отражённый, вместе они дают вращение.
#[derive(Component)]
pub struct WindWallLayer {
    mirrored: bool,
}

/// Круговой взмах: эллипс вокруг пояса, внутри крутится кольцо-комета.
#[derive(Component)]
pub struct WhirlFx {
    timer: Timer,
    turns: f32,
}

/// Разрез: быстро прочерчивается и гаснет.
#[derive(Component)]
pub struct SlashFx {
    timer: Timer,
    size: Vec2,
}

/// Летящий рисунок (Piece::Fly).
#[derive(Component)]
pub struct Flyer {
    age: f32,
    flight: f32,
    from: Vec2,
    to: Vec2,
    arc: f32,
    wave: f32,
    spin: f32,
}

/// Рисунок на месте (Piece::Pulse).
#[derive(Component)]
pub struct PulseFx {
    timer: Timer,
    grow: f32,
    fade_in: f32,
    wobble: f32,
    alpha: f32,
}

fn once(seconds: f32) -> Timer {
    Timer::from_seconds(seconds.max(0.01), TimerMode::Once)
}

/// Цели умения по порядку попаданий: ближайшие события урона от этого бойца.
fn targets(queue: &std::collections::VecDeque<Event>, actor: UnitId) -> Vec<UnitId> {
    let mut out = Vec::new();
    for event in queue {
        match *event {
            Event::Damage {
                source: Some(source),
                target,
                ..
            } if source == actor => {
                if !out.contains(&target) {
                    out.push(target);
                }
            }
            Event::AbilityUsed { .. } | Event::TurnStarted { .. } | Event::BattleEnded { .. } => {
                break;
            }
            _ => {}
        }
    }
    out
}

/// Цели по порядку и время удара по каждой (с от начала умения): замах и паузы событий до него
/// в очереди (между ударами бывают лечение и падения). Уклонился — тоже цель: удар был.
fn hit_times(screen: &BattleScreen, actor: UnitId, windup: f32) -> Vec<(UnitId, f32)> {
    let side = screen.battle.unit(actor).side;
    let mut out: Vec<(UnitId, f32)> = Vec::new();
    let mut at = windup;
    for event in &screen.queue {
        let target = match *event {
            Event::Damage {
                source: Some(source),
                target,
                ..
            } if source == actor => Some(target),
            Event::Dodged { unit } if screen.battle.unit(unit).side != side => Some(unit),
            Event::AbilityUsed { .. } | Event::TurnStarted { .. } | Event::BattleEnded { .. } => {
                break;
            }
            _ => None,
        };
        if let Some(t) = target
            && !out.iter().any(|(u, _)| *u == t)
        {
            out.push((t, at));
        }
        at += screen.delay_after(event);
    }
    out
}

/// Кому досталось усиление умения: статусы сразу после него.
pub(crate) fn buffed(queue: &std::collections::VecDeque<Event>) -> Vec<UnitId> {
    let mut out = Vec::new();
    for event in queue {
        match *event {
            Event::StatusApplied { unit, .. } if !out.contains(&unit) => out.push(unit),
            Event::AbilityUsed { .. } | Event::TurnStarted { .. } | Event::BattleEnded { .. } => {
                break;
            }
            _ => {}
        }
    }
    out
}

/// Кого умение бойца прикрыло щитом, вылечило или подняло (`true` — поднятый павший).
pub(crate) fn helped(queue: &std::collections::VecDeque<Event>, actor: UnitId) -> Vec<(UnitId, bool)> {
    let mut out: Vec<(UnitId, bool)> = Vec::new();
    for event in queue {
        match *event {
            Event::Shielded { source, target, .. } | Event::Healed { source, target, .. }
                if source == actor =>
            {
                if !out.iter().any(|(u, _)| *u == target) {
                    out.push((target, false));
                }
            }
            Event::Revived { unit, by, .. } if by == actor => {
                out.retain(|(u, _)| *u != unit);
                out.insert(0, (unit, true));
            }
            Event::AbilityUsed { .. } | Event::TurnStarted { .. } | Event::BattleEnded { .. } => {
                break;
            }
            _ => {}
        }
    }
    out
}

/// Дешёвый генератор для формы молний: эффект, а не бой — детерминизм не нужен.
fn next(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// Молния от точки к точке: зигзаг и два коротких ответвления.
fn zigzag(from: Vec2, to: Vec2, steps: usize, jitter: f32, seed: &mut u32) -> Vec<Vec<Vec2>> {
    let mut points = vec![from];
    for i in 1..steps {
        let k = i as f32 / steps as f32;
        let across = (to - from).perp().normalize_or(Vec2::X);
        points.push(from.lerp(to, k) + across * (next(seed) - 0.5) * jitter);
    }
    points.push(to);
    let down = (to - from).normalize_or(Vec2::NEG_Y);
    let mut lines = vec![points.clone()];
    for (i, side) in [(steps / 3, 0.7_f32), (steps * 2 / 3, -0.6)] {
        let mut p = points[i];
        let dir = Vec2::from_angle(side).rotate(down);
        let mut branch = vec![p];
        for _ in 0..3 {
            p += dir * 24.0 + Vec2::new((next(seed) - 0.5) * 18.0, 0.0);
            branch.push(p);
        }
        lines.push(branch);
    }
    lines
}

/// Молния: широкое голубое свечение и белая сердцевина, мерцает и гаснет (Bolt).
fn spawn_bolt(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<BoltMaterial>,
    lines: &[Vec<Vec2>],
    width: f32,
    seconds: f32,
) {
    spawn_bolt_colored(commands, meshes, materials, lines, width, seconds, BOLT_GLOW, BOLT_CORE);
}

/// Молния своих цветов: свечение и сердцевина.
#[allow(clippy::too_many_arguments)]
fn spawn_bolt_colored(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<BoltMaterial>,
    lines: &[Vec<Vec2>],
    width: f32,
    seconds: f32,
    glow_color: Color,
    core_color: Color,
) {
    // Каждая линия — полоса, где нить рисует шейдер (bolt.rs); ответвления тоньше ствола.
    for (i, line) in lines.iter().enumerate() {
        let (Some(&from), Some(&to)) = (line.first(), line.last()) else {
            continue;
        };
        let long = (to - from).length().max(1.0);
        let half = (long * 0.2).clamp(12.0, 46.0) * width.sqrt() * if i == 0 { 1.0 } else { 0.7 };
        let material = BoltMaterial {
            a: Vec4::new(0.0, (from.x * 0.137 + to.y * 0.211 + i as f32 * 3.1).rem_euclid(97.0), long / half, 0.0),
            glow: glow_color.to_linear(),
            core: core_color.to_linear(),
        };
        commands.spawn((
            SpellRoot,
            LiveBolt { timer: once(seconds) },
            Mesh2d(meshes.add(strip(from, to, half))),
            MeshMaterial2d(materials.add(material)),
            Transform::from_xyz(0.0, 0.0, Z_BOLT + 0.01 * i as f32),
        ));
    }
}

/// Свечение в точке: вспыхивает и расходится (Spark).
fn glow_sprite(assets: &AssetServer, at: Vec2, size: f32, seconds: f32, color: Color) -> impl Bundle {
    (
        SpellRoot,
        Spark {
            timer: once(seconds),
            grow: 1.2,
            alpha: 1.0,
        },
        Sprite {
            image: assets.load("fx/glow.png"),
            custom_size: Some(Vec2::splat(size)),
            color,
            ..default()
        },
        Transform::from_xyz(at.x, at.y, Z_BOLT + 0.2),
    )
}

/// Запускает эффект умения, если у этого бойца и вида умения он есть.
#[allow(clippy::too_many_arguments)]
pub fn spawn_spells(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    models: Query<(Entity, &UnitModel, &Children)>,
    rigs: Query<(), With<Rig>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    time: Res<Time>,
) {
    let tune = &screen.field.spells.tuning;
    let place = |id: UnitId| {
        models
            .iter()
            .find(|(_, m, _)| m.id == id)
            .map(|(_, m, _)| (m.home, m.height, m.facing))
    };
    let rig_of = |id: UnitId| {
        models
            .iter()
            .find(|(_, m, _)| m.id == id)
            .and_then(|(_, _, children)| children.iter().find(|c| rigs.contains(*c)))
    };
    let model_of = |id: UnitId| models.iter().find(|(_, m, _)| m.id == id).map(|(e, _, _)| e);
    for Shown { event, .. } in shown.read() {
        let Event::AbilityUsed { unit, kind, .. } = event else {
            continue;
        };
        let actor = screen.battle.unit(*unit);
        let Some(spell) = screen.field.spells.get(&actor.def.id, *kind) else {
            continue;
        };
        let Some(fx) = spell.fx else {
            continue;
        };
        let Some((home, height, facing)) = place(*unit) else {
            continue;
        };
        let windup = screen.windup(*unit, *kind);
        let gap = spell.hit_gap.unwrap_or(screen.look.hit_gap);
        // Эфир Дрейка — свой модуль aether_wall.rs.
        if fx == SpellFx::WindWall {
            let image = assets.load("fx/wind_wall.png");
            for (i, ally) in buffed(&screen.queue).into_iter().enumerate() {
                let Some((at, h, _)) = place(ally) else {
                    continue;
                };
                let wall_h = h * tune.wall_height;
                let size = Vec2::new(wall_h * WALL_ASPECT, wall_h);
                commands
                    .spawn((
                        SpellRoot,
                        WindWallFx {
                            age: 0.0,
                            delay: windup + i as f32 * 0.08,
                            life: tune.wall_time,
                            spin_hz: tune.wall_spin_hz,
                        },
                        // Низ купола — на палубе под бойцом.
                        Transform::from_xyz(at.x, at.y - h * 0.06, Z_TORNADO)
                            .with_scale(Vec3::ZERO),
                        Visibility::default(),
                    ))
                    .with_children(|w| {
                        for mirrored in [false, true] {
                            w.spawn((
                                WindWallLayer { mirrored },
                                Sprite {
                                    image: image.clone(),
                                    custom_size: Some(size),
                                    flip_x: mirrored,
                                    ..default()
                                },
                                Transform::from_xyz(
                                    0.0,
                                    wall_h * 0.5,
                                    if mirrored { 0.1 } else { 0.0 },
                                ),
                            ));
                        }
                    });
            }
            continue;
        }
        // Рост нарисованной фигуры (рисованный боец бывает выше своего слота) и откуда летит
        // эффект: гитара Юны, медуза Ивы (`hand` в spells.json, в ростах фигуры).
        let stature = screen
            .field
            .animated
            .get(&actor.def.id)
            .map_or(height, |art| (art.top - art.foot) * art.height * height);
        let [ahead, up] = spell.hand.unwrap_or([0.3, 0.55]);
        let hand = home + Vec2::new(facing * stature * ahead, stature * up);
        let release = spell.release.unwrap_or(0.3);
        let mut seed = (time.elapsed_secs() * 1000.0) as u32 | 1;
        if matches!(fx, SpellFx::Shanty | SpellFx::Solo | SpellFx::BubbleWard | SpellFx::Beacon) {
            // Союзники: у Юны — весь живой отряд (энергия и ускорение без своих событий), у Ивы —
            // кого прикрыла, вылечила или подняла.
            let allies: Vec<(Vec2, f32, bool)> = if matches!(fx, SpellFx::Shanty | SpellFx::Solo) {
                screen
                    .battle
                    .units()
                    .iter()
                    .filter(|u| u.side == actor.side && screen.shown_hp[u.id.0] > 0)
                    .filter_map(|u| place(u.id).map(|(at, h, _)| (at, h, false)))
                    .collect()
            } else {
                helped(&screen.queue, *unit)
                    .into_iter()
                    .filter_map(|(u, up)| place(u).map(|(at, h, _)| (at, h, up)))
                    .collect()
            };
            let steps = match fx {
                SpellFx::Shanty => shanty(hand, stature, release, &allies, &mut seed),
                SpellFx::Solo => solo(hand, home, stature, release, &allies, &mut seed),
                SpellFx::BubbleWard => bubble_ward(hand, stature, release, &allies, &mut seed),
                _ => beacon(hand, stature, release, &allies, &mut seed),
            };
            commands.spawn(blades(steps, &time));
            continue;
        }
        let hits: Vec<(Vec2, f32)> = targets(&screen.queue, *unit)
            .into_iter()
            .filter_map(|t| place(t).map(|(at, h, _)| (at, h)))
            .collect();
        let Some(&(first, first_h)) = hits.first() else {
            continue;
        };
        match fx {
            // Стена ветра и умения на союзников запущены выше: у них цели — союзники.
            SpellFx::WindWall
            | SpellFx::AetherWall
            | SpellFx::Shanty
            | SpellFx::Solo
            | SpellFx::BubbleWard
            | SpellFx::Beacon => {}
            // Ливень Каи запускает свой модуль lead_rain.rs.
            SpellFx::LeadRain | SpellFx::Grapeshot => {}
            // Шаг в тень Тэсс — свой модуль shadow_step.rs.
            SpellFx::ShadowStep => {}
            // Лечение Мэй — свой модуль healing.rs.
            SpellFx::Bandage | SpellFx::Breeze => {}
            SpellFx::Chord => {
                let hit = first + Vec2::new(0.0, first_h * 0.55);
                commands.spawn(blades(chord(hand, hit, first_h, stature, release, windup, &mut seed), &time));
            }
            SpellFx::JellyZap => {
                let hit = first + Vec2::new(0.0, first_h * 0.55);
                commands.spawn(blades(jelly_zap(hand, hit, first_h, stature, release, windup), &time));
            }
            SpellFx::Gust => {
                let hand = home + Vec2::new(facing * height * 0.3, height * 0.55);
                let length = height * tune.gust_length;
                commands.spawn((
                    SpellRoot,
                    GustFx {
                        timer: once(windup),
                        from: hand,
                        to: first + Vec2::new(0.0, first_h * 0.5),
                        size: Vec2::new(length, length * 0.43),
                    },
                    Sprite {
                        image: assets.load("fx/gust.png"),
                        custom_size: Some(Vec2::new(length, length * 0.43)),
                        ..default()
                    },
                    Transform::from_xyz(hand.x, hand.y, Z_FLOATING - 1.0),
                ));
            }
            SpellFx::Whirlwind => {
                // От бойца — к каждой цели к её попаданию — и дальше за последнюю.
                let start = home + Vec2::new(facing * height * 0.7, 0.0);
                let mut path = vec![(start, 0.0)];
                for (i, (at, _)) in hits.iter().enumerate() {
                    path.push((*at, windup + i as f32 * gap));
                }
                let (last, last_t) = *path.last().unwrap();
                let away = (last - start).normalize_or(Vec2::X) * height * 0.9;
                path.push((last + away, last_t + tune.tornado_exit));
                let h = height * tune.tornado_height;
                let size = Vec2::new(h * 371.0 / 512.0, h);
                let image = assets.load("fx/tornado.png");
                let leaf = meshes.add(Ellipse::new(4.0, 2.2));
                commands
                    .spawn((
                        SpellRoot,
                        Tornado {
                            age: 0.0,
                            size,
                            path,
                            spin_hz: tune.tornado_spin_hz,
                        },
                        Transform::from_xyz(start.x, start.y, Z_TORNADO).with_scale(Vec3::ZERO),
                        Visibility::default(),
                    ))
                    .with_children(|t| {
                        for mirrored in [false, true] {
                            t.spawn((
                                TornadoLayer { mirrored },
                                Sprite {
                                    image: image.clone(),
                                    custom_size: Some(size),
                                    flip_x: mirrored,
                                    ..default()
                                },
                                // Низ рисунка — в точке на палубе.
                                Transform::from_xyz(0.0, h * 0.5, if mirrored { 0.1 } else { 0.0 }),
                            ));
                        }
                        for i in 0..LEAVES {
                            let k = i as f32 / LEAVES as f32;
                            t.spawn((
                                Leaf {
                                    level: 0.15 + 0.8 * ((k * 7.0) % 1.0),
                                    phase: k * TAU * 3.0,
                                    speed: 0.8 + 0.6 * ((k * 13.0) % 1.0),
                                },
                                Mesh2d(leaf.clone()),
                                MeshMaterial2d(materials.add(LEAF)),
                                Transform::from_xyz(0.0, 0.0, 0.2),
                            ));
                        }
                    });
            }
            SpellFx::Storm => {
                let strikes: Vec<(Vec2, f32, bool)> = hits
                    .iter()
                    .enumerate()
                    .map(|(i, (at, h))| {
                        (
                            *at + Vec2::new(0.0, h * 0.45),
                            windup + i as f32 * gap,
                            false,
                        )
                    })
                    .collect();
                let end = strikes.last().map_or(windup, |s| s.1) + tune.storm_linger;
                let cx = hits.iter().map(|(at, _)| at.x).sum::<f32>() / hits.len() as f32;
                let top = hits.iter().map(|(at, h)| at.y + h).fold(f32::MIN, f32::max);
                let cy = tune.storm_cloud_y.max(top + 60.0);
                let cloud = Vec2::new(
                    tune.storm_cloud_width,
                    tune.storm_cloud_width * 420.0 / 1024.0,
                );
                let bottom = cy - cloud.y * 0.25;
                let deck = hits.iter().map(|(at, _)| at.y).fold(f32::MAX, f32::min) - 30.0;
                let rain = meshes.add(Rectangle::new(2.2, 30.0));
                let rain_color = materials.add(RAIN);
                let seed = (time.elapsed_secs() * 1000.0) as u32 | 1;
                commands
                    .spawn((
                        SpellRoot,
                        Storm {
                            age: 0.0,
                            windup,
                            end,
                            strikes,
                            cloud_bottom: bottom,
                            center_x: cx,
                            width: cloud.x,
                            next_flicker: windup * 0.35,
                            seed,
                        },
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .with_children(|s| {
                        s.spawn((
                            StormCloud,
                            Sprite {
                                image: assets.load("fx/storm_cloud.png"),
                                custom_size: Some(cloud),
                                color: Color::WHITE.with_alpha(0.0),
                                ..default()
                            },
                            Transform::from_xyz(cx, cy, Z_CLOUD),
                        ));
                        let mut r = seed;
                        for _ in 0..tune.rain_drops {
                            let x = cx + (next(&mut r) - 0.5) * cloud.x * 0.85;
                            s.spawn((
                                Raindrop {
                                    x,
                                    phase: next(&mut r),
                                    top: bottom,
                                    bottom: deck,
                                },
                                Mesh2d(rain.clone()),
                                MeshMaterial2d(rain_color.clone()),
                                Transform::from_xyz(x, bottom, Z_RAIN)
                                    .with_rotation(Quat::from_rotation_z(0.18))
                                    .with_scale(Vec3::ZERO),
                            ));
                        }
                    });
            }
            SpellFx::Flail => {
                let hit = first + Vec2::new(0.0, first_h * 0.3);
                commands.spawn(blades(
                    vec![
                        (windup - 0.02, Piece::Glow { at: hit, size: first_h * 1.5, color: GLOW_BLUE }),
                        (windup, Piece::Arcs { at: hit, radius: first_h * 0.55 }),
                        (windup + 0.09, Piece::Arcs { at: first + Vec2::new(0.0, first_h * 0.08), radius: first_h * 0.7 }),
                        (windup + 0.2, Piece::Arcs { at: hit, radius: first_h * 0.35 }),
                    ],
                    &time,
                ));
            }
            // Поток силы по цепи — drain.rs; здесь только разряд, когда цепь обвила врага.
            SpellFx::FlailDrain => {
                let hit = first + Vec2::new(0.0, first_h * 0.5);
                commands.spawn(blades(vec![(windup - 0.17, Piece::Arcs { at: hit, radius: first_h * 0.5 })], &time));
            }
            SpellFx::Shackles => {
                // Пролом — там, где в клипе лёг шар; гроза копится над головой, потом бьёт по палубе.
                let above = home + Vec2::new(0.0, height * 1.35);
                let hole = home + Vec2::new(facing * height * 0.46, height * 0.12);
                let mut steps = vec![
                    (windup * 0.45, Piece::Arcs { at: above, radius: height * 0.35 }),
                    (windup * 0.7, Piece::Arcs { at: above, radius: height * 0.5 }),
                    (windup - 0.14, Piece::SkyBolt { to: above, width: 1.0 }),
                    (windup - 0.02, Piece::Glow { at: hole, size: height * 1.8, color: GLOW_BLUE }),
                    (windup - 0.02, Piece::Flash),
                    (windup, Piece::Arcs { at: hole, radius: height * 0.8 }),
                ];
                for &(target, at_time) in &hit_times(&screen, *unit, windup) {
                    let Some((at, h, _)) = place(target) else {
                        continue;
                    };
                    let feet = at + Vec2::new(0.0, h * 0.06);
                    let body = at + Vec2::new(0.0, h * 0.5);
                    // Цепь бежит по палубе, обвивает и ещё раз дёргает.
                    steps.extend([
                        (at_time - 0.04, Piece::Zap { from: hole, to: feet, width: 0.9, glow: BOLT_GLOW, core: BOLT_CORE }),
                        (at_time, Piece::Zap { from: feet, to: body + Vec2::new(0.0, h * 0.35), width: 0.7, glow: BOLT_GLOW, core: BOLT_CORE }),
                        (at_time, Piece::Glow { at: body, size: h * 1.4, color: GLOW_BLUE }),
                        (at_time + 0.05, Piece::Arcs { at: body, radius: h * 0.5 }),
                        (at_time + 0.24, Piece::Zap { from: hole, to: body, width: 0.5, glow: BOLT_GLOW, core: BOLT_CORE }),
                        (at_time + 0.3, Piece::Arcs { at: feet, radius: h * 0.4 }),
                    ]);
                }
                commands.spawn(blades(steps, &time));
            }
            SpellFx::Thrust => {
                // Укол: веретено света вдоль выпада, остриё — в цели.
                // Добежал сам — клинок горизонтален, на высоте вытянутой руки; иначе — от дома к цели.
                let (hit, dir) = if spell.approach.is_some() {
                    (first + Vec2::new(0.0, height * 0.59), Vec2::X * facing)
                } else {
                    let hit = first + Vec2::new(0.0, first_h * 0.5);
                    (hit, (hit - (home + Vec2::new(0.0, height * 0.5))).normalize_or(Vec2::X))
                };
                let size = Vec2::new(height * 1.3, height * 0.32);
                commands.spawn(blades(
                    vec![
                        (
                            windup - 0.05,
                            Piece::Slash {
                                at: hit - dir * size.x * 0.3,
                                angle: dir.y.atan2(dir.x),
                                size,
                                thrust: true,
                                flip: false,
                            },
                        ),
                        (
                            windup,
                            Piece::Glow {
                                at: hit,
                                size: first_h * 0.9,
                                color: GLOW_BLUE,
                            },
                        ),
                        (
                            windup,
                            Piece::Arcs {
                                at: hit,
                                radius: first_h * 0.35,
                            },
                        ),
                    ],
                    &time,
                ));
            }
            SpellFx::WhirlSlash => {
                // Оборот на бегу (кадры листа), кольцо взмаха вокруг бойца; к удару — широкий
                // разрез по цели. Клип ближнего боя растянут так, что к замаху боец у цели.
                let clip = windup / crate::fx::MELEE_ARRIVE;
                let hit = first + Vec2::new(0.0, first_h * 0.5);
                let w = first_h * 1.8;
                let size = Vec2::new(w, w * 200.0 / 512.0);
                let flip = facing < 0.0;
                let cut = |angle: f32, k: f32| Piece::Slash {
                    at: hit,
                    angle: angle * facing,
                    size: size * k,
                    thrust: false,
                    flip,
                };
                let mut steps = vec![
                    (windup - gap.max(0.1), cut(0.25, 0.8)),
                    (windup, cut(-0.2, 1.0)),
                    (
                        windup,
                        Piece::Glow {
                            at: hit,
                            size: first_h * 1.2,
                            color: GLOW_BLUE,
                        },
                    ),
                    (
                        windup,
                        Piece::Arcs {
                            at: hit,
                            radius: first_h * 0.45,
                        },
                    ),
                ];
                // Кольцо — по росту рисунка (рисованный боец бывает выше своего слота).
                let stature = screen
                    .field
                    .animated
                    .get(&actor.def.id)
                    .map_or(height, |art| (art.top - art.foot) * art.height * height);
                // Со своим разбегом кольца рисует blade_ring.rs.
                if spell.approach.is_some() {
                    steps.clear();
                } else if let Some(rig) = rig_of(*unit) {
                    steps.push((
                        clip * 0.06,
                        Piece::Whirl {
                            rig,
                            height: stature,
                            seconds: windup - clip * 0.06 + 0.12,
                        },
                    ));
                }
                commands.spawn(blades(steps, &time));
            }
            SpellFx::BladeFury => {
                // Бросок в середину врагов, вращение на все обороты; каждое попадание (по всем
                // врагам в каждом обороте) — к своему событию, с разрезом стали.
                let strikes = crate::lead_rain::hit_times(&screen, *unit, windup);
                let Some(&(_, last_t)) = strikes.last() else {
                    continue;
                };
                let spots: Vec<(Vec2, f32, f32)> = strikes
                    .iter()
                    .filter_map(|&(t, at_time)| place(t).map(|(at, h, _)| (at, h, at_time)))
                    .collect();
                let mut foes: Vec<Vec2> = Vec::new();
                for &(at, _, _) in &spots {
                    if !foes.contains(&at) {
                        foes.push(at);
                    }
                }
                let middle = foes.iter().sum::<Vec2>() / foes.len().max(1) as f32;
                let mut steps = Vec::new();
                for (i, &(at, h, at_time)) in spots.iter().enumerate() {
                    let hit = at + Vec2::new(0.0, h * 0.5);
                    let w = h * 1.6;
                    let angle = if i % 2 == 0 { 0.35 } else { -0.35 };
                    let color = if i % 2 == 0 { STEEL } else { RAGE };
                    steps.extend([
                        (
                            at_time - 0.04,
                            Piece::Slash {
                                at: hit,
                                angle: angle * facing,
                                size: Vec2::new(w, w * 200.0 / 512.0),
                                thrust: false,
                                flip: i % 2 == 1,
                            },
                        ),
                        (at_time, Piece::Glow { at: hit, size: h * 0.9, color }),
                    ]);
                }
                commands.spawn(blades(steps, &time));
                if let Some(model) = model_of(*unit) {
                    // Чуть ближе к зрителю, чем середина строя: голова не под чужими полосками.
                    commands.entity(model).insert(crate::blade_fury::Fury::new(
                        middle - home - Vec2::Y * stature * 0.12,
                        last_t,
                        stature,
                        tune,
                    ));
                }
            }
            SpellFx::SkySplit => {
                // Первое попадание — клинок по цели, остальные — ударная волна по всем. Боец
                // встаёт перед целью; удар — плашмя в палубу у её ног: трещины бегут к задетым.
                let strikes = crate::lead_rain::hit_times(&screen, *unit, windup);
                let Some(&(target, blow)) = strikes.first() else {
                    continue;
                };
                let Some((at, h, _)) = place(target) else {
                    continue;
                };
                let spot = at - Vec2::new(facing * h * tune.slam_reach, 0.0);
                let impact = at - Vec2::new(facing * h * 0.12, h * 0.04);
                let rise = tune.slam_dash;
                let sword = spot + Vec2::new(0.0, stature * (1.15 + tune.slam_lift));
                let w = h * 2.1;
                let mut steps = vec![
                    // Меч над головой: блик набирает силу к удару.
                    (rise, Piece::Glow { at: sword, size: stature * 0.4, color: Color::WHITE }),
                    (blow - tune.slam_drop - 0.08, Piece::Glow { at: sword, size: stature * 0.7, color: RAGE }),
                    // Клинок сверху вниз — разрез по цели.
                    (
                        blow - tune.slam_drop * 0.6,
                        Piece::Slash {
                            at: at + Vec2::new(0.0, h * 0.5),
                            angle: -1.35 * facing,
                            size: Vec2::new(w, w * 200.0 / 512.0),
                            thrust: false,
                            flip: facing < 0.0,
                        },
                    ),
                    // Удар: вспышка, ударная волна и кольцо пыли по палубе.
                    (blow, Piece::Glow { at: impact + Vec2::Y * h * 0.15, size: h * 2.4, color: RAGE }),
                    (blow, Piece::Glow { at: impact + Vec2::Y * h * 0.1, size: h * 1.1, color: Color::WHITE }),
                    (blow, pulse("fx/fire_ring.png", impact, Vec2::new(h * 0.7, h * 0.2), 0.45, 4.5, RAGE)),
                    (blow, pulse("fx/fire_ring.png", impact, Vec2::new(h * 0.9, h * 0.26), 0.75, 3.2, DUST)),
                ];
                // Трещины-вспышки во все стороны по доскам.
                for k in 0..6 {
                    let a = k as f32 / 6.0 * TAU + next(&mut seed) * 0.6;
                    let r = h * (0.8 + 0.6 * next(&mut seed));
                    let to = impact + Vec2::new(a.cos() * r, a.sin() * r * 0.28);
                    steps.push((blow, Piece::Zap { from: impact, to, width: 0.5, glow: RAGE.with_alpha(0.6), core: GOLD }));
                }
                // Волна доходит до каждого задетого к его удару: трещина к ногам и вспышка.
                let mut bursts = Vec::new();
                for &(t, at_time) in strikes.iter().skip(1) {
                    let Some((foe, fh, _)) = place(t) else {
                        continue;
                    };
                    if foe != at {
                        steps.push((
                            (at_time - 0.05).max(blow),
                            Piece::Zap { from: impact, to: foe, width: 0.6, glow: RAGE.with_alpha(0.6), core: GOLD },
                        ));
                    }
                    steps.push((at_time, Piece::Glow { at: foe + Vec2::Y * fh * 0.2, size: fh * 1.1, color: RAGE }));
                    bursts.push((at_time, foe, fh));
                }
                commands.spawn(blades(steps, &time));
                if let Some(model) = model_of(*unit) {
                    commands.entity(model).insert(crate::blade_fury::Slam::new(
                        spot - home,
                        (impact, h),
                        blow,
                        bursts,
                        stature,
                        tune,
                    ));
                }
            }
            SpellFx::ThousandShadows => {
                // Уходит в дым и возникает у каждой цели к её удару; разрезы — лиловые, наискось по очереди.
                let stops = hit_times(&screen, *unit, windup);
                let Some(&(_, last_t)) = stops.last() else {
                    continue;
                };
                let mut steps = Vec::new();
                let mut spots = Vec::new();
                for (i, &(target, at_time)) in stops.iter().enumerate() {
                    let Some((at, h, _)) = place(target) else {
                        continue;
                    };
                    let hit = at + Vec2::new(0.0, h * 0.5);
                    let w = h * if at_time == last_t { 1.9 } else { 1.5 };
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    steps.push((
                        at_time - 0.03,
                        Piece::Slash { at: hit, angle: 0.7 * side * facing, size: Vec2::new(w, w * 200.0 / 512.0), thrust: false, flip: facing < 0.0 },
                    ));
                    steps.push((at_time, Piece::Glow { at: hit, size: h * 1.4, color: DUSK_GLOW }));
                    // Через раз — из-за спины: тени со всех сторон.
                    let from = if i % 2 == 0 { -1.0 } else { 1.0 };
                    spots.push((at + Vec2::new(from * facing * h * tune.shade_reach, 0.0) - home, at_time));
                }
                commands.spawn(blades(steps, &time));
                if let Some(model) = model_of(*unit) {
                    commands.entity(model).insert(crate::waltz::Waltz::shadows(spots, last_t + tune.shade_stay + 0.12, tune));
                }
            }
            SpellFx::StormWaltz => {
                // Молния в поднятые сабли, вспышка — и боец исчезает; у каждой цели возникает к её
                // удару (время — по событиям в очереди: между ударами бывают падения), режет; в
                // конце — молнией домой.
                let stops = hit_times(&screen, *unit, windup);
                let Some(&(_, last_t)) = stops.last() else {
                    continue;
                };
                let chest = |p: Vec2| p + Vec2::new(0.0, stature * 0.5);
                let sabers = home + Vec2::new(0.0, stature * 1.05);
                let mut steps = vec![
                    (0.04, Piece::SkyBolt { to: sabers, width: 0.8 }),
                    (0.04, Piece::Glow { at: sabers, size: stature * 0.8, color: GLOW_BLUE }),
                    (tune.waltz_vanish, Piece::Glow { at: chest(home), size: stature * 1.2, color: GLOW_BLUE }),
                    (tune.waltz_vanish, Piece::Arcs { at: chest(home), radius: stature * 0.4 }),
                ];
                let mut spots = Vec::new();
                let mut from = chest(home);
                for (i, &(target, at_time)) in stops.iter().enumerate() {
                    let Some((at, h, _)) = place(target) else {
                        continue;
                    };
                    // Встаёт перед целью со своей стороны.
                    let spot = at - Vec2::new(facing * h * tune.waltz_reach, 0.0);
                    let hit = at + Vec2::new(0.0, h * 0.5);
                    let come = (at_time - tune.waltz_appear).max(tune.waltz_vanish);
                    let w = h * 1.7;
                    // Разрезы по очереди наискось вверх и вниз — клинки ходят «восьмёркой».
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let cut = |angle: f32, k: f32| Piece::Slash {
                        at: hit,
                        angle: angle * facing,
                        size: Vec2::new(w, w * 200.0 / 512.0) * k,
                        thrust: false,
                        flip: facing < 0.0,
                    };
                    steps.extend([
                        (come, Piece::Zap { from, to: chest(spot), width: 0.6, glow: BOLT_GLOW, core: BOLT_CORE }),
                        (come, Piece::Glow { at: chest(spot), size: stature * 0.8, color: GLOW_BLUE }),
                        (at_time - 0.05, cut(0.6 * side, 1.0)),
                        (at_time, Piece::Glow { at: hit, size: h * 1.3, color: GLOW_BLUE }),
                        (at_time, Piece::Arcs { at: hit, radius: h * 0.45 }),
                    ]);
                    if at_time == last_t {
                        // Последний — самый раненый: крест, молния с неба и вспышка.
                        steps.extend([
                            (at_time - 0.06, Piece::SkyBolt { to: hit, width: 1.2 }),
                            (at_time, cut(-0.6 * side, 1.15)),
                            (at_time, Piece::Glow { at: hit, size: h * 1.8, color: GLOW_BLUE }),
                            (at_time, Piece::Flash),
                        ]);
                    }
                    from = chest(spot);
                    spots.push((spot - home, at_time));
                }
                let back = last_t + tune.waltz_stay + tune.waltz_back;
                steps.extend([
                    (back, Piece::Zap { from, to: chest(home), width: 0.6, glow: BOLT_GLOW, core: BOLT_CORE }),
                    (back, Piece::Glow { at: chest(home), size: stature * 1.1, color: GLOW_BLUE }),
                    (back, Piece::Arcs { at: chest(home), radius: stature * 0.35 }),
                ]);
                commands.spawn(blades(steps, &time));
                if let Some(model) = model_of(*unit) {
                    commands.entity(model).insert(crate::waltz::Waltz::new(spots, back, tune));
                }
            }
        }
    }
}

/// Нота: летит волной, чуть покачиваясь.
fn note(from: Vec2, to: Vec2, size: f32, flight: f32, arc: f32, wave: f32, color: Color) -> Piece {
    Piece::Fly {
        image: "fx/note.png",
        from,
        to,
        size,
        flight,
        arc,
        wave,
        spin: 0.0,
        color,
    }
}

/// Искра или светлячок: маленькое свечение, летит и гаснет.
fn mote(from: Vec2, to: Vec2, size: f32, flight: f32, wave: f32, color: Color) -> Piece {
    Piece::Fly {
        image: "fx/glow.png",
        from,
        to,
        size,
        flight,
        arc: 0.0,
        wave,
        spin: 0.0,
        color,
    }
}

fn pulse(image: &'static str, at: Vec2, size: Vec2, seconds: f32, grow: f32, color: Color) -> Piece {
    Piece::Pulse {
        image,
        at,
        size,
        seconds,
        grow,
        fade_in: 0.0,
        wobble: 0.0,
        color,
    }
}

/// Аккорд Юны: вспышка у гитары, три ноты волной в цель, к удару — огненное кольцо.
fn chord(hand: Vec2, hit: Vec2, target_h: f32, s: f32, release: f32, windup: f32, seed: &mut u32) -> Vec<(f32, Piece)> {
    let mut steps = vec![(release - 0.03, Piece::Glow { at: hand, size: s * 0.55, color: FIRE })];
    for i in 0..3 {
        let start = release + i as f32 * 0.07;
        let jitter = Vec2::new((next(seed) - 0.5) * target_h * 0.3, (next(seed) - 0.5) * target_h * 0.3);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        steps.push((
            start,
            note(hand, hit + jitter, s * (0.34 - i as f32 * 0.04), windup - start + i as f32 * 0.04, s * 0.2, s * 0.13 * side, Color::WHITE),
        ));
    }
    steps.extend([
        (windup, pulse("fx/fire_ring.png", hit, Vec2::splat(target_h * 0.5), 0.4, 1.4, Color::WHITE)),
        (windup, Piece::Glow { at: hit, size: target_h * 1.0, color: FIRE }),
        (windup + 0.08, Piece::Glow { at: hit, size: target_h * 0.6, color: GOLD }),
    ]);
    steps
}

/// Шанти Юны: золотое кольцо вокруг неё, ноты взлетают и разлетаются к каждому союзнику.
fn shanty(hand: Vec2, s: f32, release: f32, allies: &[(Vec2, f32, bool)], seed: &mut u32) -> Vec<(f32, Piece)> {
    let mut steps = vec![
        (release, Piece::Glow { at: hand, size: s * 1.0, color: GOLD }),
        (release, pulse("fx/fire_ring.png", hand, Vec2::splat(s * 0.6), 0.7, 2.2, GOLD)),
        (release + 0.12, pulse("fx/fire_ring.png", hand, Vec2::splat(s * 0.4), 0.6, 2.0, Color::WHITE)),
    ];
    for i in 0..10 {
        let dx = (next(seed) - 0.5) * s * 0.9;
        steps.push((
            release + i as f32 * 0.05,
            note(hand, hand + Vec2::new(dx, s * (0.7 + next(seed) * 0.5)), s * 0.28, 0.6, 0.0, s * 0.1, GOLD),
        ));
    }
    let top = hand + Vec2::Y * s * 0.8;
    for (j, (at, h, _)) in allies.iter().enumerate() {
        let start = release + 0.4 + j as f32 * 0.09;
        let chest = *at + Vec2::Y * h * 0.6;
        steps.extend([
            (start, note(top, chest, s * 0.32, 0.45, s * 0.35, s * 0.08, Color::WHITE)),
            (start + 0.08, note(top, chest, s * 0.24, 0.45, s * 0.5, -s * 0.08, GOLD)),
            (start + 0.5, Piece::Glow { at: chest, size: h * 1.3, color: GOLD }),
            (start + 0.5, pulse("fx/fire_ring.png", chest, Vec2::splat(h * 0.5), 0.5, 1.4, GOLD)),
        ]);
    }
    steps
}

/// Огненное соло Юны: вспышка, кольцо огня расходится по палубе, веер нот, пламя над отрядом.
fn solo(hand: Vec2, home: Vec2, s: f32, release: f32, allies: &[(Vec2, f32, bool)], seed: &mut u32) -> Vec<(f32, Piece)> {
    let center = home + Vec2::Y * s * 0.5;
    let mut steps = vec![
        (release, Piece::Flash),
        (release, Piece::Glow { at: hand, size: s * 1.5, color: FIRE }),
        (release, pulse("fx/fire_ring.png", center, Vec2::splat(s * 0.8), 0.8, 3.5, Color::WHITE)),
        (release + 0.15, pulse("fx/fire_ring.png", center, Vec2::splat(s * 0.6), 0.7, 2.5, FIRE)),
    ];
    for i in 0..12 {
        let dir = Vec2::from_angle(i as f32 * TAU / 12.0 + next(seed) * 0.3);
        steps.push((
            release + 0.05,
            note(hand, hand + dir * s * (1.3 + next(seed) * 0.6), s * 0.3, 0.65, 0.0, s * 0.06, if i % 3 == 0 { GOLD } else { Color::WHITE }),
        ));
    }
    for (j, (at, h, _)) in allies.iter().enumerate() {
        let start = release + 0.35 + j as f32 * 0.08;
        let body = *at + Vec2::Y * h * 0.45;
        steps.extend([
            (start, Piece::Pulse {
                image: "fx/glow.png",
                at: body,
                size: Vec2::new(h * 1.4, h * 1.9),
                seconds: 1.1,
                grow: 0.15,
                fade_in: 0.2,
                wobble: 0.06,
                color: FIRE,
            }),
            (start, pulse("fx/fire_ring.png", *at + Vec2::Y * h * 0.1, Vec2::new(h * 0.9, h * 0.3), 0.6, 0.8, FIRE)),
        ]);
        for k in 0..4 {
            let x = (next(seed) - 0.5) * h * 0.6;
            steps.push((
                start + k as f32 * 0.12,
                mote(*at + Vec2::new(x, h * 0.1), *at + Vec2::new(x * 0.5, h * 1.3), h * 0.3, 0.7, h * 0.1, FIRE),
            ));
        }
    }
    steps
}

/// Разряд медузы Ивы: медуза копит свет, сиреневая молния в цель и вторая, тоньше, следом.
fn jelly_zap(hand: Vec2, hit: Vec2, target_h: f32, s: f32, release: f32, windup: f32) -> Vec<(f32, Piece)> {
    let zap = |width: f32| Piece::Zap { from: hand, to: hit, width, glow: JELLY_GLOW, core: JELLY_CORE };
    vec![
        (release, Piece::Glow { at: hand, size: s * 0.45, color: JELLY }),
        (windup - 0.15, Piece::Glow { at: hand, size: s * 0.6, color: JELLY }),
        (windup - 0.06, zap(1.0)),
        (windup, Piece::Glow { at: hit, size: target_h * 1.1, color: JELLY }),
        (windup, Piece::Arcs { at: hit, radius: target_h * 0.4 }),
        (windup + 0.1, zap(0.55)),
    ]
}

/// Оберег Ивы: медуза пускает пузыри, у каждого союзника пузырь раздувается в щит.
fn bubble_ward(hand: Vec2, s: f32, release: f32, allies: &[(Vec2, f32, bool)], seed: &mut u32) -> Vec<(f32, Piece)> {
    let mut steps = vec![(release, Piece::Glow { at: hand, size: s * 0.6, color: JELLY })];
    for (j, (at, h, _)) in allies.iter().enumerate() {
        let start = release + 0.1 + j as f32 * 0.09;
        let chest = *at + Vec2::Y * h * 0.5;
        let flight = 0.45 + next(seed) * 0.1;
        steps.extend([
            (start, Piece::Fly {
                image: "fx/bubble.png",
                from: hand,
                to: chest,
                size: s * 0.2,
                flight,
                arc: s * 0.35,
                wave: s * 0.05,
                spin: 0.3,
                color: Color::WHITE,
            }),
            (start + flight, Piece::Pulse {
                image: "fx/bubble.png",
                at: chest,
                size: Vec2::splat(h * 1.3),
                seconds: 1.5,
                grow: 0.08,
                fade_in: 0.12,
                wobble: 0.04,
                color: Color::WHITE.with_alpha(0.9),
            }),
            (start + flight, Piece::Glow { at: chest, size: h * 0.7, color: JELLY }),
        ]);
    }
    steps
}

/// Маяк Ивы: медуза вспыхивает, на каждого союзника падает столб света и поднимаются искры;
/// поднятого павшего — столб шире и ярче.
fn beacon(hand: Vec2, s: f32, release: f32, allies: &[(Vec2, f32, bool)], seed: &mut u32) -> Vec<(f32, Piece)> {
    let mut steps = vec![
        (release, Piece::Glow { at: hand, size: s * 2.0, color: BEACON }),
        (release, pulse("fx/glow.png", hand, Vec2::splat(s * 1.2), 1.2, 1.8, JELLY)),
        (release + 0.1, pulse("fx/fire_ring.png", hand, Vec2::splat(s * 0.5), 0.7, 2.5, BEACON)),
    ];
    for (j, (at, h, revived)) in allies.iter().enumerate() {
        let start = release + 0.3 + j as f32 * 0.1;
        // Свет полупрозрачный: за ним видно и Иву, и тех, кого лечит.
        let (w, k) = if *revived { (2.0, 0.55) } else { (1.4, 0.34) };
        let beam_h = h * 4.5;
        steps.extend([
            (start, Piece::Pulse {
                image: "fx/beam.png",
                at: *at + Vec2::Y * (beam_h * 0.5 - h * 0.1),
                size: Vec2::new(h * w, beam_h),
                seconds: 1.3,
                grow: 0.0,
                fade_in: 0.2,
                wobble: 0.02,
                color: BEACON.with_alpha(k),
            }),
            (start + 0.15, Piece::Glow { at: *at + Vec2::Y * h * 0.5, size: h * w * 1.1, color: BEACON }),
            (start + 0.15, pulse("fx/glow.png", *at + Vec2::Y * h * 0.05, Vec2::new(h * 1.6, h * 0.5), 1.0, 0.3, BEACON)),
        ]);
        if *revived {
            steps.push((start + 0.15, pulse("fx/fire_ring.png", *at + Vec2::Y * h * 0.15, Vec2::new(h * 1.2, h * 0.4), 0.7, 1.0, BEACON)));
        }
        for m in 0..5 {
            let x = (next(seed) - 0.5) * h * 0.7;
            steps.push((
                start + 0.1 + m as f32 * 0.12,
                mote(*at + Vec2::new(x, h * 0.05), *at + Vec2::new(x * 0.6, h * 1.3), h * 0.16, 0.8, h * 0.06, BEACON),
            ));
        }
    }
    steps
}

fn blades(steps: Vec<(f32, Piece)>, time: &Time) -> impl Bundle {
    (
        SpellRoot,
        Blades {
            age: 0.0,
            steps,
            seed: (time.elapsed_secs() * 1000.0) as u32 | 1,
        },
    )
}

/// Удары клинком: по расписанию появляются разрезы, молнии, свечение, проблеск.
#[allow(clippy::too_many_arguments)]
pub fn animate_blades(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut list: Query<(Entity, &mut Blades)>,
    mut slashes: Query<(Entity, &mut SlashFx, &mut Transform, &mut Sprite)>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BoltMaterial>>,
    mut screen_fx: ResMut<crate::fx::ScreenFx>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let tune = &screen.field.spells.tuning;
    for (entity, mut blades) in &mut list {
        blades.age += dt;
        let age = blades.age;
        let mut seed = blades.seed;
        let due: Vec<Piece> = blades
            .steps
            .iter()
            .filter(|(at, _)| *at <= age)
            .map(|(_, p)| *p)
            .collect();
        blades.steps.retain(|(at, _)| *at > age);
        for piece in due {
            match piece {
                Piece::Slash {
                    at,
                    angle,
                    size,
                    thrust,
                    flip,
                } => {
                    let image = if thrust {
                        "fx/thrust.png"
                    } else {
                        "fx/slash.png"
                    };
                    commands.spawn((
                        SpellRoot,
                        SlashFx {
                            timer: once(tune.slash_time),
                            size,
                        },
                        Sprite {
                            image: assets.load(image),
                            custom_size: Some(size),
                            flip_x: flip,
                            ..default()
                        },
                        Transform::from_xyz(at.x, at.y, Z_BOLT + 0.3)
                            .with_rotation(Quat::from_rotation_z(angle)),
                    ));
                }
                Piece::SkyBolt { to, width } => {
                    let from = Vec2::new(to.x + (next(&mut seed) - 0.5) * 60.0, tune.sky_y);
                    let lines = zigzag(from, to, 12, 40.0, &mut seed);
                    spawn_bolt(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &lines,
                        width,
                        tune.bolt_time,
                    );
                }
                Piece::Glow { at, size, color } => {
                    commands.spawn(glow_sprite(&assets, at, size, 0.35, color));
                }
                Piece::Fly {
                    image,
                    from,
                    to,
                    size,
                    flight,
                    arc,
                    wave,
                    spin,
                    color,
                } => {
                    commands.spawn((
                        SpellRoot,
                        Flyer {
                            age: 0.0,
                            flight,
                            from,
                            to,
                            arc,
                            wave,
                            spin,
                        },
                        Sprite {
                            image: assets.load(image),
                            custom_size: Some(Vec2::splat(size)),
                            color,
                            ..default()
                        },
                        Transform::from_xyz(from.x, from.y, Z_BOLT + 0.25)
                            .with_scale(Vec3::splat(0.3)),
                    ));
                }
                Piece::Zap {
                    from,
                    to,
                    width,
                    glow,
                    core,
                } => {
                    let steps = ((to - from).length() / 40.0).clamp(4.0, 12.0) as usize;
                    let lines = zigzag(from, to, steps, 30.0, &mut seed);
                    spawn_bolt_colored(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &lines,
                        width,
                        tune.bolt_time,
                        glow,
                        core,
                    );
                }
                Piece::Pulse {
                    image,
                    at,
                    size,
                    seconds,
                    grow,
                    fade_in,
                    wobble,
                    color,
                } => {
                    commands.spawn((
                        SpellRoot,
                        PulseFx {
                            timer: once(seconds),
                            grow,
                            fade_in,
                            wobble,
                            alpha: color.alpha(),
                        },
                        Sprite {
                            image: assets.load(image),
                            custom_size: Some(size),
                            color: color.with_alpha(0.0),
                            ..default()
                        },
                        Transform::from_xyz(at.x, at.y, Z_BOLT - 0.5),
                    ));
                }
                Piece::Arcs { at, radius } => {
                    let lines: Vec<Vec<Vec2>> = (0..4)
                        .map(|i| {
                            let dir =
                                Vec2::from_angle(i as f32 * TAU / 4.0 + next(&mut seed) * 1.2);
                            let mut p = at + dir * radius * 0.3;
                            let mut line = vec![p];
                            for _ in 0..3 {
                                p += dir * radius * 0.25
                                    + dir.perp() * (next(&mut seed) - 0.5) * radius * 0.35;
                                line.push(p);
                            }
                            line
                        })
                        .collect();
                    spawn_bolt(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &lines,
                        0.45,
                        tune.bolt_time * 0.8,
                    );
                }
                Piece::Flash => {
                    commands.spawn((
                        SpellRoot,
                        Spark {
                            timer: once(0.2),
                            grow: 0.0,
                            alpha: 0.45,
                        },
                        Sprite::from_color(Color::WHITE.with_alpha(0.45), Vec2::new(1400.0, 2400.0)),
                        Transform::from_xyz(0.0, 0.0, Z_CLOUD - 1.0),
                    ));
                    screen_fx.shake(0.3, 12.0);
                }
                Piece::Whirl {
                    rig,
                    height,
                    seconds,
                } => {
                    // Риг мог исчезнуть (конец боя) — тогда без кольца.
                    if let Ok(mut rig) = commands.get_entity(rig) {
                        rig.with_children(|p| {
                            p.spawn((
                                WhirlFx {
                                    timer: once(seconds),
                                    turns: 2.0,
                                },
                                Transform::from_xyz(0.0, height * 0.45, 0.05)
                                    .with_scale(Vec3::new(1.0, 0.32, 1.0)),
                                Visibility::default(),
                            ))
                            .with_child((
                                Sprite {
                                    image: assets.load("fx/whirl.png"),
                                    custom_size: Some(Vec2::splat(height * 1.35)),
                                    color: Color::WHITE.with_alpha(0.0),
                                    ..default()
                                },
                                Transform::default(),
                            ));
                        });
                    }
                }
            }
        }
        blades.seed = seed;
        if blades.steps.is_empty() {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut slash, mut transform, mut sprite) in &mut slashes {
        slash.timer.tick(std::time::Duration::from_secs_f32(dt));
        let t = slash.timer.fraction();
        // Прочерчивается за первую треть (растёт вдоль), потом сужается и гаснет.
        let draw = (t / 0.3).min(1.0);
        let fade = ((t - 0.3) / 0.7).clamp(0.0, 1.0);
        transform.scale = Vec3::new(0.35 + 0.65 * draw, 1.0 - 0.5 * fade, 1.0);
        sprite.custom_size = Some(slash.size);
        sprite.color = Color::WHITE.with_alpha(1.0 - fade * fade);
        if slash.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Стена ветра: вырастает из палубы, крутится (два слоя сменяют друг друга) и тает.
pub fn animate_wind_walls(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut walls: Query<(Entity, &mut WindWallFx, &mut Transform, &Children)>,
    mut layers: Query<(&WindWallLayer, &mut Sprite)>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    for (entity, mut wall, mut transform, children) in &mut walls {
        wall.age += dt;
        let t = (wall.age - wall.delay) / wall.life;
        if t < 0.0 {
            continue;
        }
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Быстро поднимается из палубы, в конце расходится шире и гаснет.
        let rise = (t / 0.2).min(1.0);
        let rise = 1.0 - (1.0 - rise).powi(3);
        let fade = ((1.0 - t) / 0.35).min(1.0);
        let spread = 1.0 + 0.15 * (1.0 - fade);
        transform.scale = Vec3::new(spread * (0.7 + 0.3 * rise), rise * spread, 1.0);
        let turn = (wall.age * wall.spin_hz * TAU).sin() * 0.5 + 0.5;
        for child in children.iter() {
            if let Ok((layer, mut sprite)) = layers.get_mut(child) {
                let share = if layer.mirrored { turn } else { 1.0 - turn };
                sprite.color = Color::WHITE.with_alpha(fade * (0.45 + 0.55 * share));
            }
        }
    }
}

/// Круговой взмах: кольцо крутится, голова спереди — перед бойцом, сзади — за ним.
pub fn animate_whirls(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut whirls: Query<(Entity, &mut WhirlFx, &mut Transform, &Children)>,
    mut rings: Query<(&mut Transform, &mut Sprite), Without<WhirlFx>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen);
    for (entity, mut whirl, mut transform, children) in &mut whirls {
        whirl.timer.tick(dt);
        let t = whirl.timer.fraction();
        let angle = t * whirl.turns * TAU;
        // Нижняя половина эллипса ближе к зрителю.
        transform.translation.z = if angle.sin() < 0.0 { 0.05 } else { -0.05 };
        let grow = 0.85 + 0.2 * t;
        transform.scale = Vec3::new(grow, 0.32 * grow, 1.0);
        let alpha = (t / 0.12).min(1.0) * ((1.0 - t) / 0.25).min(1.0);
        for child in children.iter() {
            if let Ok((mut ring, mut sprite)) = rings.get_mut(child) {
                ring.rotation = Quat::from_rotation_z(angle);
                sprite.color = Color::WHITE.with_alpha(alpha);
            }
        }
        if whirl.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Эффекты умений во времени: полёт, движение смерча, туча, дождь и молнии.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate_spells(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut gusts: Query<(Entity, &mut GustFx, &mut Transform, &mut Sprite), Without<Puff>>,
    mut puffs: Query<(Entity, &mut Puff, &mut Transform, &mut Sprite), Without<GustFx>>,
    mut tornados: Query<
        (Entity, &mut Tornado, &mut Transform, &Children),
        (
            Without<GustFx>,
            Without<Puff>,
            Without<Leaf>,
            Without<TornadoLayer>,
        ),
    >,
    mut layers: Query<(&TornadoLayer, &mut Sprite), (Without<GustFx>, Without<Puff>)>,
    mut leaves: Query<
        (&Leaf, &mut Transform),
        (
            Without<GustFx>,
            Without<Puff>,
            Without<Tornado>,
            Without<Raindrop>,
        ),
    >,
    mut storms: Query<(Entity, &mut Storm, &Children)>,
    mut clouds: Query<
        &mut Sprite,
        (
            With<StormCloud>,
            Without<TornadoLayer>,
            Without<GustFx>,
            Without<Puff>,
        ),
    >,
    mut drops: Query<
        (&Raindrop, &mut Transform),
        (
            Without<GustFx>,
            Without<Puff>,
            Without<Tornado>,
            Without<Leaf>,
        ),
    >,
    mut sparks: Query<
        (Entity, &mut Spark, &mut Transform, &mut Sprite),
        (
            Without<GustFx>,
            Without<Puff>,
            Without<Tornado>,
            Without<Leaf>,
            Without<Raindrop>,
            Without<TornadoLayer>,
            Without<StormCloud>,
        ),
    >,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BoltMaterial>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let now = time.elapsed_secs();
    let tune = &screen.field.spells.tuning;

    for (entity, mut gust, mut transform, mut sprite) in &mut gusts {
        gust.timer.tick(std::time::Duration::from_secs_f32(dt));
        let t = gust.timer.fraction();
        let at = gust.from.lerp(gust.to, t * t * (3.0 - 2.0 * t));
        let dir = (gust.to - gust.from).normalize_or(Vec2::X);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
        transform.rotation = Quat::from_rotation_z(dir.y.atan2(dir.x));
        // Разгоняется из узкого в полный серп.
        let grow = 0.5 + 0.5 * (t * 2.0).min(1.0);
        sprite.custom_size = Some(gust.size * grow);
        if gust.timer.is_finished() {
            let mut puff = sprite.clone();
            puff.custom_size = Some(gust.size);
            commands.spawn((SpellRoot, Puff { timer: once(0.3) }, puff, *transform));
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut puff, mut transform, mut sprite) in &mut puffs {
        puff.timer.tick(std::time::Duration::from_secs_f32(dt));
        let t = puff.timer.fraction();
        transform.scale = Vec3::splat(1.0 + 0.8 * t);
        sprite.color = Color::WHITE.with_alpha(1.0 - t);
        if puff.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut tornado, mut transform, children) in &mut tornados {
        tornado.age += dt;
        let age = tornado.age;
        let end = tornado.path.last().map_or(0.0, |p| p.1);
        // Где смерч сейчас: между точками пути по времени.
        let mut at = tornado.path[0].0;
        for pair in tornado.path.windows(2) {
            let ((a, ta), (b, tb)) = (pair[0], pair[1]);
            if age >= ta {
                let k = ((age - ta) / (tb - ta).max(0.01)).min(1.0);
                at = a.lerp(b, k);
            }
        }
        transform.translation.x = at.x;
        transform.translation.y = at.y;
        // Вырастает из ветра в начале и тает в конце.
        let appear = (age / 0.25).min(1.0);
        let fade = ((end - age) / 0.3).clamp(0.0, 1.0);
        let wobble = (now * 7.0).sin() * 0.06;
        transform.scale = Vec3::new(appear * (1.0 + wobble), appear, 1.0);
        transform.rotation = Quat::from_rotation_z((now * 5.0).sin() * 0.05);
        // Рисунок и его отражение сменяют друг друга — так смерч крутится.
        let turn = (age * tornado.spin_hz * TAU).sin() * 0.5 + 0.5;
        let size = tornado.size;
        for child in children.iter() {
            if let Ok((layer, mut sprite)) = layers.get_mut(child) {
                let a = if layer.mirrored {
                    turn
                } else {
                    1.0 - turn * 0.6
                };
                sprite.color = Color::WHITE.with_alpha(a * fade);
            }
            if let Ok((leaf, mut leaf_t)) = leaves.get_mut(child) {
                let angle = leaf.phase + age * tornado.spin_hz * leaf.speed * TAU;
                // Радиус смерча растёт кверху.
                let radius = size.x * (0.12 + 0.36 * leaf.level);
                let depth = angle.sin();
                leaf_t.translation = Vec3::new(
                    angle.cos() * radius,
                    size.y * leaf.level,
                    0.2 * depth.signum(),
                );
                leaf_t.rotation = Quat::from_rotation_z(angle * 1.7);
                leaf_t.scale = Vec3::splat((1.0 + 0.35 * depth) * fade);
            }
        }
        if age >= end {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut storm, children) in &mut storms {
        storm.age += dt;
        let age = storm.age;
        // Туча сгущается за замах и уходит после последней молнии.
        let gather = (age / (storm.windup * 0.7).max(0.05)).min(1.0);
        let leave = ((storm.end - age) / 0.5).clamp(0.0, 1.0);
        let presence = gather.min(leave);
        // Свечение тучи изнутри сразу после удара молнии.
        let lit = storm
            .strikes
            .iter()
            .filter(|s| s.2)
            .map(|s| (1.0 - (age - s.1) / 0.15).clamp(0.0, 1.0))
            .fold(0.0, f32::max);
        for child in children.iter() {
            if let Ok(mut sprite) = clouds.get_mut(child) {
                let k = 1.0 + 1.6 * lit;
                sprite.color = Color::linear_rgba(k, k, k * 1.1, presence);
            }
            if let Ok((drop, mut t)) = drops.get_mut(child) {
                let span = drop.top - drop.bottom;
                let fall = (drop.phase + age * 2.2) % 1.0;
                t.translation.x = drop.x - fall * span * 0.18;
                t.translation.y = drop.top - fall * span;
                t.scale = Vec3::splat(presence);
            }
        }
        let bottom = storm.cloud_bottom;
        let mut seed = storm.seed;
        // Пока туча висит, в ней то и дело сверкает: короткие молнии вниз, ни в кого.
        if age >= storm.next_flicker && age < storm.end - 0.4 {
            storm.next_flicker = age + 0.2 + next(&mut seed) * 0.3;
            let x = storm.center_x + (next(&mut seed) - 0.5) * storm.width * 0.8;
            let mut p = Vec2::new(x, bottom + 30.0);
            let mut line = vec![p];
            for _ in 0..4 {
                p += Vec2::new(
                    (next(&mut seed) - 0.5) * 40.0,
                    -22.0 - next(&mut seed) * 18.0,
                );
                line.push(p);
            }
            spawn_bolt(&mut commands, &mut meshes, &mut materials, &[line], 0.4, tune.bolt_time * 0.7);
        }
        for strike in storm.strikes.iter_mut() {
            if strike.2 || age < strike.1 {
                continue;
            }
            strike.2 = true;
            // Ломаная от тучи к цели: зигзаг, чуть отклоняясь от прямой.
            let to = strike.0;
            let from = Vec2::new(to.x + (next(&mut seed) - 0.5) * 80.0, bottom);
            let lines = zigzag(from, to, 9, 34.0, &mut seed);
            spawn_bolt(
                &mut commands,
                &mut meshes,
                &mut materials,
                &lines,
                1.0,
                tune.bolt_time,
            );
            // Свечение в месте удара и белый проблеск на весь экран.
            commands.spawn(glow_sprite(&assets, to, 150.0, 0.3, GLOW_BLUE));
            commands.spawn((
                SpellRoot,
                Spark {
                    timer: once(0.14),
                    grow: 0.0,
                    alpha: 0.3,
                },
                Sprite::from_color(Color::WHITE.with_alpha(0.3), Vec2::new(1400.0, 2400.0)),
                Transform::from_xyz(0.0, 0.0, Z_CLOUD - 1.0),
            ));
        }
        storm.seed = seed;
        if age >= storm.end {
            commands.entity(entity).despawn();
        }
    }

    for (entity, mut spark, mut transform, mut sprite) in &mut sparks {
        spark.timer.tick(std::time::Duration::from_secs_f32(dt));
        let t = spark.timer.fraction();
        transform.scale = Vec3::splat(1.0 + spark.grow * t);
        sprite.color = sprite.color.with_alpha(spark.alpha * (1.0 - t));
        if spark.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Летящие рисунки (ноты, пузыри, искры) и рисунки на месте (пузырь-щит, столб света, кольцо).
pub fn animate_flyers(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut flyers: Query<(Entity, &mut Flyer, &mut Transform), Without<PulseFx>>,
    mut pulses: Query<(Entity, &mut PulseFx, &mut Transform, &mut Sprite), Without<Flyer>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    for (entity, mut fly, mut transform) in &mut flyers {
        fly.age += dt;
        let t = (fly.age / fly.flight.max(0.01)).min(1.0);
        let path = fly.to - fly.from;
        let across = path.perp().normalize_or(Vec2::Y);
        // Дуга вверх и волна поперёк пути, к цели волна сходит на нет.
        let at = fly.from + path * t
            + Vec2::Y * fly.arc * 4.0 * t * (1.0 - t)
            + across * fly.wave * (t * TAU * 1.5).sin() * (1.0 - t);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
        transform.rotation = Quat::from_rotation_z(fly.spin * TAU * t + (fly.age * 9.0).sin() * 0.15);
        // Вылетает из точки, у цели чуть сжимается.
        let pop = (t / 0.15).min(1.0);
        transform.scale = Vec3::splat(0.3 + 0.7 * pop - 0.25 * (t - 0.8).max(0.0) / 0.2);
        if t >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut pulse, mut transform, mut sprite) in &mut pulses {
        pulse.timer.tick(std::time::Duration::from_secs_f32(dt));
        let t = pulse.timer.fraction();
        let appear = if pulse.fade_in > 0.0 {
            (t / pulse.fade_in).min(1.0)
        } else {
            1.0
        };
        let fade = ((1.0 - t) / 0.4).min(1.0);
        let wob = (pulse.timer.elapsed_secs() * 8.0).sin() * pulse.wobble;
        let k = (0.7 + 0.3 * appear) * (1.0 + pulse.grow * t);
        transform.scale = Vec3::new(k * (1.0 + wob), k * (1.0 - wob), 1.0);
        sprite.color = sprite.color.with_alpha(pulse.alpha * appear * fade);
        if pulse.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}
