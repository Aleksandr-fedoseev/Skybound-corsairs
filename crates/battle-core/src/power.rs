//! Мощь — одно число, по которому видно, насколько боец, отряд или корабль силён.
//!
//! Это оценка, а не симуляция: живучесть (здоровье с поправкой на защиту) и натиск (атака,
//! скорость и множители умений) сводятся в √(живучесть × натиск). Число растёт почти
//! линейно с уровнем, поэтому его удобно сравнивать: «нужно 7 000 · у вас 7 400».
//! Рекомендуемая мощь боя считается тем же способом — по эталонному отряду на рекомендуемом уровне.

use crate::BROADSIDE_MAX;
use crate::unit::{Ability, Effect, StatusKind, Target, UnitDef};

/// Чтобы герой 1-го уровня был около тысячи.
const SCALE: f32 = 2.4;
/// Удар по всем стоит, как по стольким целям сразу.
const AREA_TARGETS: f32 = 2.5;
/// Лечение 30% — как удар с множителем 1.2.
const HEAL_WORTH: f32 = 4.0;
/// Ульта выходит примерно раз в столько ходов.
const ULT_EVERY: f32 = 6.0;
/// Сколько врагов в среднем под залпом.
const BROADSIDE_TARGETS: f32 = 4.0;

/// Пассивка стоит, как столько натиска сверху (у всех героев примерно равна — решение #77).
const PASSIVE_WORTH: f32 = 1.1;

/// Насколько сильно действие: сумма множителей урона и лечения с учётом числа целей.
/// Статусы и прочее — грубые веса: оценка, а не симуляция.
fn ability_worth(a: &Ability) -> f32 {
    a.effects
        .iter()
        .map(|e| {
            let area = match e.target {
                Target::AllEnemies | Target::AllAllies => AREA_TARGETS,
                Target::OtherEnemies => AREA_TARGETS - 1.0,
                _ => 1.0,
            };
            match e.effect {
                Effect::Damage { multiplier } => multiplier * area,
                Effect::Blast {
                    multiplier,
                    burning,
                } => multiplier * (1.0 + burning) / 2.0 * area,
                Effect::Chain { multiplier } => multiplier * 1.3,
                Effect::Barrage { hits, multiplier } => multiplier * hits as f32,
                Effect::Waltz { multiplier, finale } => multiplier * (AREA_TARGETS - 1.0 + finale),
                Effect::Volley {
                    waves,
                    multiplier,
                    burning,
                } => multiplier * waves as f32 * (1.0 + burning) / 2.0 * area,
                Effect::Heal { percent }
                | Effect::Mend { percent }
                | Effect::Shield { percent } => percent * HEAL_WORTH * area,
                Effect::Status {
                    status,
                    turns,
                    power,
                } => {
                    let turns = turns as f32;
                    area * match status {
                        StatusKind::Burn => power * turns * 0.8,
                        StatusKind::Regen => power * turns * HEAL_WORTH,
                        StatusKind::Blind => power * turns * 0.5,
                        StatusKind::Mark | StatusKind::Knocked => power,
                        StatusKind::Empower | StatusKind::Fortify => power * turns * 0.8,
                        StatusKind::Poison => power * turns * 1.2,
                        StatusKind::Sunder => power * turns * 0.6,
                        StatusKind::Taunt => turns * 0.3,
                        StatusKind::Ward => turns * 0.5,
                        // Вешается только хваткой (`Effect::Grab`).
                        StatusKind::Grabbed => 0.0,
                    }
                }
                Effect::Energy { amount } => amount as f32 / 40.0 * area,
                Effect::Revive { percent } => percent * HEAL_WORTH * 2.0,
                Effect::Detonate { multiplier } => multiplier * area,
                Effect::Drain { multiplier, share } => multiplier * (1.0 + share) * area,
                Effect::Whirl {
                    spins,
                    multiplier,
                    share,
                } => multiplier * spins as f32 * (1.0 + share) * area,
                Effect::Strip => 0.4 * area,
                Effect::Grab { turns, .. } => turns as f32 * 0.5,
                _ => 0.0,
            }
        })
        .sum()
}

/// Мощь одного бойца.
pub fn unit_power(u: &UnitDef) -> u32 {
    let s = &u.stats;
    let m = &u.mods;
    let toughness = s.max_hp as f32
        * (1.0 + s.def as f32 / 100.0)
        * (1.0 + m.start_shield * 0.5 + m.dmg_cut + m.cheat_death_shield * 0.4);
    let mut per_turn = ability_worth(&u.basic);
    if let Some(skill) = &u.skill {
        // Умение заменяет обычную атаку раз в `cooldown` ходов.
        let every = skill.cooldown.max(1) as f32;
        per_turn += (ability_worth(skill) - ability_worth(&u.basic)).max(0.0) / every;
    }
    if let Some(ult) = &u.ultimate {
        per_turn += ability_worth(ult) / ULT_EVERY;
    }
    if u.passive.is_some() {
        per_turn *= PASSIVE_WORTH;
    }
    let off_bonus = 1.0
        + m.crit_bonus * 0.5
        + m.crit_dmg_bonus * 0.2
        + m.armor_pen * 0.4
        + m.lifesteal * 0.4
        + m.heal_shield_bonus * 0.3
        + m.start_energy as f32 / 400.0
        + m.kill_energy as f32 / 500.0
        + m.reflect_bonus * 0.5
        + if m.ult_seize_wind { 0.08 } else { 0.0 };
    let pressure = s.atk as f32 * per_turn * off_bonus * s.spd as f32 / 100.0;
    ((toughness * pressure).sqrt() * SCALE).round() as u32
}

/// Мощь отряда — сумма бойцов.
pub fn team_power(units: &[UnitDef]) -> u32 {
    units.iter().map(unit_power).sum()
}

/// Мощь корабля: залп бьёт по всем врагам раз в несколько действий отряда.
pub fn ship_power(broadside_power: u32) -> u32 {
    let volleys_per_turn = crate::BROADSIDE_PER_ACTION as f32 / BROADSIDE_MAX as f32;
    (broadside_power as f32 * BROADSIDE_TARGETS * volleys_per_turn * SCALE * 2.0).round() as u32
}
