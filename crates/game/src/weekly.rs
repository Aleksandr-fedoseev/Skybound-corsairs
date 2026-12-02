//! Правило недели в Бездне и Руинах (решение #167): каждую неделю у режима одно правило из
//! `data/weekly.json` — ветер стихии (её герои бьют сильнее), быстрые ульты, заряженный залп,
//! сильное лечение или крепкие враги. Режимы смещены, чтобы правила у них различались. Правило —
//! плашкой на карточке режима и действует во всех его боях: подталкивает менять отряд.

use std::sync::OnceLock;

use battle_core::Element;
use bevy::prelude::*;
use game_data::themes::Themes;
use serde::Deserialize;

use crate::battle_screen::CustomFight;
use crate::events::week;

/// Темы врагов для Бездны, Руин и Блокады (`data/themes.json`).
pub fn themes() -> &'static Themes {
    static THEMES: OnceLock<Themes> = OnceLock::new();
    THEMES.get_or_init(|| {
        Themes::parse(include_str!("../../../data/themes.json"))
            .expect("data/themes.json корректен")
    })
}

#[derive(Deserialize, Clone)]
pub struct Rule {
    /// Подпись плашки: коротко, что меняется.
    pub chip: String,
    #[serde(default)]
    pub wind: Option<Element>,
    #[serde(default)]
    pub energy_rate: Option<u32>,
    #[serde(default)]
    pub charged: bool,
    /// Прибавка к силе залпа (доля).
    #[serde(default)]
    pub broadside: f32,
    /// Прибавка к лечению и щитам героев (доля).
    #[serde(default)]
    pub heal: f32,
    #[serde(default)]
    pub enemy_hp: Option<f32>,
}

#[derive(Resource, Deserialize)]
pub struct WeeklyRules {
    pub rules: Vec<Rule>,
    pub abyss_offset: usize,
    pub ruins_offset: usize,
}

/// Плашка ветра: цвет стихии, притемнённый под белую подпись.
pub fn wind_color(wind: Element) -> Color {
    crate::view::element_color(wind).mix(&Color::BLACK, 0.4)
}

/// Режим с правилом недели.
#[derive(Clone, Copy)]
pub enum Mode {
    Abyss,
    Ruins,
}

impl WeeklyRules {
    pub fn current(&self, mode: Mode) -> &Rule {
        let offset = match mode {
            Mode::Abyss => self.abyss_offset,
            Mode::Ruins => self.ruins_offset,
        };
        &self.rules[(week() as usize + offset) % self.rules.len()]
    }

    /// Плашка правила для карточки режима: подпись и цвет (у ветра — цвет стихии).
    pub fn chip(&self, mode: Mode) -> (String, Color) {
        let rule = self.current(mode);
        let color = rule.wind.map_or(Color::srgb(0.3, 0.22, 0.45), |w| {
            wind_color(w)
        });
        (rule.chip.clone(), color)
    }

    /// Применить правило к бою режима.
    pub fn apply(&self, mode: Mode, fight: &mut CustomFight) {
        let rule = self.current(mode);
        if rule.wind.is_some() {
            fight.wind = rule.wind;
        }
        if let Some(rate) = rule.energy_rate {
            fight.energy_rate = fight.energy_rate.max(rate);
        }
        fight.charged |= rule.charged;
        fight.boost.broadside += rule.broadside;
        fight.boost.heal += rule.heal;
        if let Some(k) = rule.enemy_hp {
            fight.enemy_hp *= k;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(
        serde_json::from_str::<WeeklyRules>(include_str!("../../../data/weekly.json"))
            .expect("data/weekly.json корректен"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_get_different_rules_and_rules_apply() {
        let rules: WeeklyRules =
            serde_json::from_str(include_str!("../../../data/weekly.json")).unwrap();
        assert_ne!(
            rules.current(Mode::Abyss).chip,
            rules.current(Mode::Ruins).chip,
            "у Бездны и Руин разные правила"
        );
        let tough = rules.rules.iter().find(|r| r.enemy_hp.is_some()).unwrap();
        assert!(tough.enemy_hp.unwrap() > 1.0);
        let storm = rules
            .rules
            .iter()
            .find(|r| r.energy_rate.is_some())
            .unwrap();
        assert!(storm.energy_rate.unwrap() > 1);
    }
}
