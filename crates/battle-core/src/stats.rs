//! Итоги боя по бойцам: сколько нанёс урона, сколько вылечил (с поглощённым его щитами) и
//! сколько принял на себя. Считается по событиям боя — тем же, что показывает экран.

use crate::battle::{Battle, Event};
use crate::unit::UnitId;

/// Итоги одного бойца.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitStats {
    /// Урон по врагам: удары, шипы, горение и яд, которые он наложил. Без перебора по
    /// добитой цели — только снятое здоровье и щит.
    pub dealt: u32,
    /// Лечение (сколько здоровья реально вернулось), поднятые павшие и урон, который
    /// поглотили его щиты.
    pub healed: u32,
    /// Урон, который пришёлся в него, вместе с принятым на щит.
    pub taken: u32,
}

#[derive(Clone, Debug, Default)]
pub struct BattleStats {
    units: Vec<UnitStats>,
    /// Здоровье бойцов по ходу боя: урон сверх него — перебор, он не засчитывается.
    hp: Vec<u32>,
    /// Чей щит сейчас на бойце и сколько его осталось: щиты не складываются, держится
    /// больший, поэтому поглощённое засчитывается тому, кто повесил нынешний.
    shields: Vec<(Option<UnitId>, u32)>,
    /// Урон залпа корабля.
    pub broadside: u32,
}

impl BattleStats {
    /// Счёт с начала боя.
    pub fn new(battle: &Battle) -> Self {
        Self {
            hp: battle.units().iter().map(|u| u.hp).collect(),
            ..Self::default()
        }
    }

    pub fn get(&self, id: UnitId) -> UnitStats {
        self.units.get(id.0).copied().unwrap_or_default()
    }

    fn unit(&mut self, id: UnitId) -> &mut UnitStats {
        if self.units.len() <= id.0 {
            self.units.resize(id.0 + 1, UnitStats::default());
        }
        &mut self.units[id.0]
    }

    fn shield(&mut self, id: UnitId) -> &mut (Option<UnitId>, u32) {
        if self.shields.len() <= id.0 {
            self.shields.resize(id.0 + 1, (None, 0));
        }
        &mut self.shields[id.0]
    }

    pub fn record(&mut self, event: &Event) {
        match *event {
            Event::Damage {
                source,
                target,
                amount,
                absorbed,
                ..
            } => {
                let hp = self.hp.get(target.0).copied().unwrap_or(u32::MAX);
                let lost = (amount - absorbed.min(amount)).min(hp);
                if let Some(h) = self.hp.get_mut(target.0) {
                    *h -= lost;
                }
                let amount = lost + absorbed;
                match source {
                    Some(s) => self.unit(s).dealt += amount,
                    None => self.broadside += amount,
                }
                self.unit(target).taken += amount;
                if absorbed > 0 {
                    let (owner, left) = *self.shield(target);
                    let credited = absorbed.min(left);
                    *self.shield(target) = (owner, left - credited);
                    if let Some(owner) = owner {
                        self.unit(owner).healed += credited;
                    }
                }
            }
            Event::Shielded {
                source,
                target,
                amount,
            } => {
                let shield = self.shield(target);
                if amount > shield.1 {
                    *shield = (Some(source), amount);
                }
            }
            Event::ShieldBroken { unit } => *self.shield(unit) = (None, 0),
            Event::Healed {
                source,
                target,
                amount,
            } => {
                if let Some(h) = self.hp.get_mut(target.0) {
                    *h += amount;
                }
                self.unit(source).healed += amount;
            }
            Event::Revived { unit, by, hp } => {
                if let Some(h) = self.hp.get_mut(unit.0) {
                    *h = hp;
                }
                *self.shield(unit) = (None, 0);
                self.unit(by).healed += hp;
            }
            Event::Burned {
                unit,
                amount,
                source,
            }
            | Event::Poisoned {
                unit,
                amount,
                source,
            } => {
                if let Some(h) = self.hp.get_mut(unit.0) {
                    *h = h.saturating_sub(amount);
                }
                self.unit(source).dealt += amount;
                self.unit(unit).taken += amount;
            }
            _ => {}
        }
    }
}
