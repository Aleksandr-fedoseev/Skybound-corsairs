//! Логика пошагового боя Skybound Corsairs.
//!
//! Крейт не зависит от движка: его можно тестировать в терминале, прогонять баланс
//! тысячами автобоёв и запускать на сервере для проверки результатов.
//!
//! Основной цикл использования:
//! 1. [`Battle::new`] — создать бой.
//! 2. [`Battle::current`] — чей ход.
//! 3. [`Battle::act`] / [`Battle::use_ultimate`] / [`Battle::auto_step`] — действия.
//! 4. Проиграть полученные [`Event`] как анимации.

pub mod ai;
mod battle;
pub mod power;
mod rng;
mod stats;
mod unit;

pub use battle::{
    AbilityKind, Action, ActionKind, Battle, BattleError, BroadsideKind, CannonMod, Event, Outcome,
    Ship, fury_bonus,
};
pub use power::{ship_power, team_power, unit_power};
pub use rng::Rng;
pub use stats::{BattleStats, UnitStats};
pub use unit::{
    Ability, Aim, Effect, Element, Passive, PassiveDef, Reach, Role, Side, Stats, Status,
    StatusKind, Target, TargetedEffect, Unit, UnitDef, UnitId, UnitMods,
};

/// Полная шкала хода. Длина хода бойца = `ACTION_GAUGE / скорость`.
pub const ACTION_GAUGE: f32 = 10_000.0;

pub const ENERGY_MAX: u32 = 100;
pub const ENERGY_BASIC: u32 = 20;
pub const ENERGY_SKILL: u32 = 30;
/// Энергия за полученный удар (если союзник выжил).
pub const ENERGY_ON_HIT: u32 = 5;

pub const BROADSIDE_MAX: u32 = 100;
/// Заряд залпа за каждое действие союзника.
pub const BROADSIDE_PER_ACTION: u32 = 15;

/// Темп боя: весь урон и лечение умножаются на это число, пороги срыва замаха — тоже.
/// Доли от здоровья (а значит, и расклад сил) не меняются — бой просто короче по ходам.
pub const DAMAGE_SCALE: f32 = 2.0;

pub const CRIT_CHANCE: f32 = 0.10;
pub const CRIT_MULTIPLIER: f32 = 1.5;
pub const WEAKNESS_MULTIPLIER: f32 = 1.5;
/// Ветер боя: бойцы стихии ветра бьют сильнее на эту долю (обе стороны, залп — нет).
pub const WIND_BONUS: f32 = 0.25;
/// Ветер боя меняется на другую стихию раз в столько ходов (если у боя есть ветер).
pub const WIND_SHIFT_TURNS: u32 = 6;
/// Замах сорван, если за время замаха боец получил урон не меньше этой доли здоровья.
pub const CHARGE_BREAK: f32 = 0.12;
/// Замах длится столько обычных ходов бойца — окно, чтобы его сорвать.
pub const CHARGE_TIME: f32 = 1.6;
/// Сорванный замах оглушает: боец отброшен по шкале ходов на эту долю своего хода.
pub const CHARGE_STUN: f32 = 0.6;
/// Фронт отряда по умолчанию — первые столько мест «Расстановки» (построение «Клин» 2–2).
pub const FRONT_SLOTS: usize = 2;
/// Удар врага «по построению» попадает в бойца фронта во столько раз чаще, чем в бойца тыла.
pub const FRONT_WEIGHT: f32 = 2.0;
/// «Стена» (3–1): бойцы фронта получают от ударов меньше урона на эту долю.
pub const WALL_GUARD: f32 = 0.08;
/// «Клин» (2–2): энергия ульт отряда копится быстрее на эту долю.
pub const WEDGE_ENERGY: f32 = 0.1;
/// Сколько зарядов яда может висеть на бойце.
pub const POISON_STACKS: u32 = 5;
/// «Остриё» (1–3): бойцы тыла бьют сильнее на эту долю.
pub const SPEAR_POWER: f32 = 0.15;
