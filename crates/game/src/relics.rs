//! Реликвии Старого мира (5-й слот героя) и Пробуждение на звёздах 3★/5★/6★ (Волна 2).
//!
//! Реликвии дают герою уникальную боевую механику (смена ветра при ульте, спасение от гибели,
//! энергия за добивание, вампиризм и т.д.). Ковка — за буревые ядра и осколки Бездны, либо
//! награда в «Журнале корсара» и Стихийных испытаниях.

use std::collections::HashMap;

use battle_core::{Role, UnitMods};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::gear::StatPct;

#[derive(Resource, Deserialize)]
pub struct RelicData {
    pub forge_cores: u32,
    pub forge_shards: u32,
    pub relics: Vec<RelicDef>,
}

#[derive(Clone, Deserialize)]
pub struct RelicDef {
    pub id: String,
    pub name: String,
    pub desc: String,
    #[serde(default)]
    pub pct: StatPct,
    #[serde(default)]
    pub mods: UnitMods,
}

impl RelicData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/relics.json"))
            .expect("data/relics.json корректен")
    }

    pub fn get(&self, id: &str) -> Option<&RelicDef> {
        self.relics.iter().find(|r| r.id == id)
    }
}

/// Открытые реликвии и кто какую носит (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Relics {
    /// Список id открытых реликвий (уникальные).
    pub owned: Vec<String>,
    /// Герой → id надетой реликвии.
    pub worn: HashMap<String, String>,
}

impl Relics {
    pub fn owns(&self, id: &str) -> bool {
        self.owned.iter().any(|x| x == id)
    }

    pub fn unlock(&mut self, id: &str) -> bool {
        if self.owns(id) {
            return false;
        }
        self.owned.push(id.to_string());
        true
    }

    pub fn worn_by(&self, hero: &str) -> Option<&str> {
        self.worn.get(hero).map(String::as_str)
    }

    pub fn wearer(&self, relic_id: &str) -> Option<&str> {
        self.worn
            .iter()
            .find(|(_, r)| r.as_str() == relic_id)
            .map(|(h, _)| h.as_str())
    }

    /// Надеть реликвию на героя (снимает её с предыдущего носителя, если была надета).
    pub fn equip(&mut self, hero: &str, relic_id: &str) -> bool {
        if !self.owns(relic_id) {
            return false;
        }
        self.worn.retain(|_, r| r != relic_id);
        self.worn.insert(hero.to_string(), relic_id.to_string());
        true
    }

    pub fn unequip(&mut self, hero: &str) {
        self.worn.remove(hero);
    }

    pub fn bonus(&self, hero: &str, data: &RelicData) -> (StatPct, UnitMods) {
        let Some(id) = self.worn_by(hero) else {
            return (StatPct::default(), UnitMods::default());
        };
        let Some(def) = data.get(id) else {
            return (StatPct::default(), UnitMods::default());
        };
        (def.pct, def.mods)
    }

    /// Переключить реликвию на герое на следующую свободную/открытую (или снять).
    pub fn cycle_for(&mut self, hero: &str) -> Option<String> {
        if self.owned.is_empty() {
            return None;
        }
        let cur = self.worn.get(hero).cloned();
        let next = match cur {
            None => Some(self.owned[0].clone()),
            Some(c) => {
                let idx = self.owned.iter().position(|r| r == &c).unwrap_or(0);
                if idx + 1 < self.owned.len() {
                    Some(self.owned[idx + 1].clone())
                } else {
                    None
                }
            }
        };
        match next {
            Some(id) => {
                self.equip(hero, &id);
                Some(id)
            }
            None => {
                self.unequip(hero);
                None
            }
        }
    }
}

/// Пробуждение героя на порогах звёзд 3★ / 5★ / 6★ — качественные боевые бонусы по роли.
pub fn awakening_mods(role: Role, stars: u32) -> UnitMods {
    let mut m = UnitMods::default();
    match role {
        Role::Boarder => {
            if stars >= 3 {
                m.start_shield += 0.10;
            }
            if stars >= 5 {
                m.dmg_cut += 0.08;
            }
            if stars >= 6 {
                m.reflect_bonus += 0.10;
            }
        }
        Role::Duelist | Role::Gunner | Role::Berserker | Role::Saboteur => {
            if stars >= 3 {
                m.crit_bonus += 0.08;
            }
            if stars >= 5 {
                m.armor_pen += 0.15;
            }
            if stars >= 6 {
                m.kill_energy += 20;
            }
        }
        Role::Medic | Role::Navigator | Role::WindShaman | Role::Bard => {
            if stars >= 3 {
                m.start_energy += 15;
            }
            if stars >= 5 {
                m.heal_shield_bonus += 0.15;
            }
            if stars >= 6 {
                m.start_shield += 0.10;
                m.dmg_cut += 0.06;
            }
        }
    }
    m
}

/// Краткое описание открытых пробуждений героя для карточки в Экипаже.
pub fn awakening_summary(role: Role, stars: u32) -> String {
    let tiers: [(&str, u32); 3] = match role {
        Role::Boarder => [
            ("3 зв. щит +10%", 3),
            ("5 зв. броня −8% ур.", 5),
            ("6 зв. отражение 10%", 6),
        ],
        Role::Duelist | Role::Gunner | Role::Berserker | Role::Saboteur => [
            ("3 зв. крит +8%", 3),
            ("5 зв. пробитие 15%", 5),
            ("6 зв. +20 эн. за убийство", 6),
        ],
        Role::Medic | Role::Navigator | Role::WindShaman | Role::Bard => [
            ("3 зв. +15 старт. эн.", 3),
            ("5 зв. щиты/хил +15%", 5),
            ("6 зв. щит +10%, −6% ур.", 6),
        ],
    };
    let active: Vec<&str> = tiers
        .iter()
        .filter(|(_, s)| stars >= *s)
        .map(|(t, _)| *t)
        .collect();
    if active.is_empty() {
        format!("Пробуждение с 3 зв.: {}", tiers[0].0)
    } else {
        format!("Пробуждение: {}", active.join(" · "))
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(RelicData::bundled())
        .init_resource::<Relics>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relics_unlock_equip_and_apply_mods() {
        let data = RelicData::bundled();
        let mut r = Relics::default();
        assert!(r.unlock("wind_compass"));
        assert!(!r.unlock("wind_compass"));
        assert!(r.equip("ren", "wind_compass"));
        let (pct, mods) = r.bonus("ren", &data);
        assert!(pct.spd > 0.0);
        assert!(mods.ult_seize_wind);
        // Передача другому герою снимает с прежнего.
        assert!(r.equip("sora", "wind_compass"));
        assert!(r.worn_by("ren").is_none());
        assert_eq!(r.worn_by("sora"), Some("wind_compass"));
    }

    #[test]
    fn awakening_scales_with_stars_and_role() {
        let low = awakening_mods(Role::Boarder, 2);
        assert!(low.is_zero());
        let high = awakening_mods(Role::Boarder, 6);
        assert!(high.start_shield > 0.0 && high.dmg_cut > 0.0 && high.reflect_bonus > 0.0);
        let dps = awakening_mods(Role::Duelist, 6);
        assert!(dps.crit_bonus > 0.0 && dps.armor_pen > 0.0 && dps.kill_energy == 20);
    }
}
