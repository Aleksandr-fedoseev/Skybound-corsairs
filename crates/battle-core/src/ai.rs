//! Решения автобоя. Те же функции выбирают цель по умолчанию при ручном управлении.

use crate::battle::{Action, Battle};
use std::cmp::Reverse;

use crate::unit::{Aim, Effect, Role, Side, StatusKind, Unit, UnitId};

/// Лечащее умение используется, если у кого-то из своих здоровья меньше этой доли.
const HEAL_SKILL_THRESHOLD: f32 = 0.6;
/// Лечащая ульта используется, если у кого-то из своих здоровья меньше этой доли.
const HEAL_ULT_THRESHOLD: f32 = 0.7;

/// Умение — как только перезарядилось. Лечение ждёт, пока кто-то из своих не будет ранен:
/// оно остаётся готовым и срабатывает в нужный момент.
pub fn choose_action(battle: &Battle, actor: UnitId) -> Action {
    let unit = battle.unit(actor);
    let enemy_target = pick_enemy_target(battle, actor);
    // Пока держит — сжимает того, кого схватил; новая хватка подождёт.
    let holding = battle.holds(actor).is_some();
    let Some(skill) = unit
        .def
        .skill
        .as_ref()
        .filter(|s| unit.skill_ready() && !(holding && s.grabs()))
    else {
        return Action::basic(enemy_target);
    };
    if skill.heals() {
        let wounded = most_wounded(battle, unit.side)
            .filter(|&id| battle.unit(id).hp_ratio() < HEAL_SKILL_THRESHOLD);
        return match wounded {
            Some(id) => Action::skill(Some(id)),
            None => Action::basic(enemy_target),
        };
    }
    Action::skill(enemy_target)
}

/// Цель обычной атаки по умолчанию (`Aim::Line`).
pub fn pick_enemy_target(battle: &Battle, actor: UnitId) -> Option<UnitId> {
    aim_target(battle, actor, Aim::Line)
}

/// Цель удара «один враг» по правилу умения (решение #140).
pub fn aim_target(battle: &Battle, actor: UnitId, aim: Aim) -> Option<UnitId> {
    let foes: Vec<&Unit> = battle
        .alive(battle.unit(actor).side.opposite())
        .collect();
    aim_among(battle, actor, aim, foes)
}

/// То же, но только среди тех, кого никто не держит (цель хватки).
pub fn aim_free(battle: &Battle, actor: UnitId, aim: Aim) -> Option<UnitId> {
    let foes: Vec<&Unit> = battle
        .alive(battle.unit(actor).side.opposite())
        .filter(|u| u.held_by().is_none())
        .collect();
    aim_among(battle, actor, aim, foes)
}

fn aim_among(battle: &Battle, actor: UnitId, aim: Aim, foes: Vec<&Unit>) -> Option<UnitId> {
    let attacker = battle.unit(actor);
    let weakest = |list: &[&Unit]| {
        list.iter()
            .min_by(|a, b| {
                a.hp_ratio()
                    .total_cmp(&b.hp_ratio())
                    .then(a.hp.cmp(&b.hp))
                    .then(a.id.cmp(&b.id))
            })
            .map(|u| u.id)
    };
    match aim {
        Aim::Line => line_target(battle, attacker, &foes),
        // Самый раненый; у всех поровну — самый хрупкий.
        Aim::Weakest => weakest(&foes),
        Aim::Strongest => foes
            .iter()
            .max_by_key(|u| (u.def.stats.atk, Reverse(u.id)))
            .map(|u| u.id),
        Aim::Tank => foes
            .iter()
            .max_by_key(|u| {
                (
                    u.def.role == Some(Role::Boarder),
                    u.def.stats.max_hp,
                    Reverse(u.id),
                )
            })
            .map(|u| u.id),
        Aim::Support => {
            let support: Vec<&Unit> = foes
                .iter()
                .copied()
                .filter(|u| u.def.role.is_some_and(Role::supports))
                .collect();
            weakest(if support.is_empty() { &foes } else { &support })
        }
    }
}

/// Удар по построению. Враг бьёт отряд: боец фронта попадает под удар в `FRONT_WEIGHT` раз
/// чаще бойца тыла (бросок хода — `Battle::line_roll`). Герой (и бой без линий): сначала тот,
/// кто замахивается (его удар можно сорвать), затем тот, кто держит своего, затем со слабостью к стихии атакующего, затем
/// с наименьшим здоровьем.
fn line_target(battle: &Battle, attacker: &Unit, foes: &[&Unit]) -> Option<UnitId> {
    // Провокация: удар по построению идёт в провоцирующего.
    if let Some(taunt) = foes.iter().find(|u| u.status(StatusKind::Taunt).is_some()) {
        return Some(taunt.id);
    }
    if attacker.side == Side::Enemy
        && let Some((front, roll)) = battle.line_roll()
    {
        let weight = |u: &Unit| if battle.in_front(u.id) { front } else { 1.0 };
        let total: f32 = foes.iter().map(|u| weight(u)).sum();
        let mut left = roll * total;
        for u in foes {
            left -= weight(u);
            if left < 0.0 {
                return Some(u.id);
            }
        }
        return foes.last().map(|u| u.id);
    }
    foes.iter()
        .min_by_key(|u| {
            (
                u.charging.is_none(),
                battle.holds(u.id).is_none(),
                !attacker.def.element.is_strong_against(u.def.element),
                u.hp,
                u.id,
            )
        })
        .map(|u| u.id)
}

/// Союзник с наименьшей долей здоровья.
pub fn most_wounded(battle: &Battle, side: Side) -> Option<UnitId> {
    battle
        .alive(side)
        .min_by(|a, b| a.hp_ratio().total_cmp(&b.hp_ratio()).then(a.id.cmp(&b.id)))
        .map(|u| u.id)
}

pub fn should_use_ultimate(battle: &Battle, id: UnitId) -> bool {
    let Some(ult) = &battle.unit(id).def.ultimate else {
        return false;
    };
    // Схваченный вырывается ультой, какой бы она ни была.
    if battle.unit(id).held_by().is_some() {
        return true;
    }
    // Воскрешение — как только есть павший.
    let side = battle.unit(id).side;
    let fallen = battle
        .units()
        .iter()
        .any(|u| u.side == side && !u.is_alive());
    if fallen
        && ult
            .effects
            .iter()
            .any(|e| matches!(e.effect, Effect::Revive { .. }))
    {
        return true;
    }
    let deals_damage = ult.effects.iter().any(|e| e.effect.deals_damage());
    if ult.heals() && !deals_damage {
        return most_wounded(battle, battle.unit(id).side)
            .is_some_and(|w| battle.unit(w).hp_ratio() < HEAL_ULT_THRESHOLD);
    }
    true
}
