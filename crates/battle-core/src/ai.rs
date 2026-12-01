//! Решения автобоя. Те же функции выбирают цель по умолчанию при ручном управлении.

use crate::battle::{Action, Battle};
use crate::unit::{Side, Unit, UnitId};

/// Лечащее умение используется, если у кого-то из своих здоровья меньше этой доли.
const HEAL_SKILL_THRESHOLD: f32 = 0.6;
/// Лечащая ульта используется, если у кого-то из своих здоровья меньше этой доли.
const HEAL_ULT_THRESHOLD: f32 = 0.7;

/// Умение — как только перезарядилось. Лечение ждёт, пока кто-то из своих не будет ранен:
/// оно остаётся готовым и срабатывает в нужный момент.
pub fn choose_action(battle: &Battle, actor: UnitId) -> Action {
    let unit = battle.unit(actor);
    let enemy_target = pick_enemy_target(battle, actor);
    let Some(skill) = unit.def.skill.as_ref().filter(|_| unit.skill_ready()) else {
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

/// Цель атаки: сначала тот, кто замахивается (его удар можно сорвать), затем те, у кого слабость
/// к стихии атакующего, затем с наименьшим здоровьем. Враг выбирает так внутри одной линии
/// отряда: фронта или тыла — смотря куда бьёт в этот ход (`Battle::aim_front`).
pub fn pick_enemy_target(battle: &Battle, actor: UnitId) -> Option<UnitId> {
    let attacker = battle.unit(actor);
    let foes = || battle.alive(attacker.side.opposite());
    let aimed = |u: &&Unit| Some(battle.in_front(u.id)) == battle.aim_front();
    let by_line = attacker.side == Side::Enemy && foes().any(|u| aimed(&u));
    foes()
        .filter(|u| !by_line || aimed(u))
        .min_by_key(|u| {
            (
                u.charging.is_none(),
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
    let deals_damage = ult.effects.iter().any(|e| e.effect.deals_damage());
    if ult.heals() && !deals_damage {
        return most_wounded(battle, battle.unit(id).side)
            .is_some_and(|w| battle.unit(w).hp_ratio() < HEAL_ULT_THRESHOLD);
    }
    true
}
