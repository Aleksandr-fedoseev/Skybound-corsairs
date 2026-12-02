//! Темы врагов (решение #171): в Бездне, Руинах и Блокаде прежние враги заменяются врагами
//! следующих глав равной силы. Замена — новый враг и множитель уровня: при нём бой так же труден.
//! Числа — `data/themes.json`.

use std::collections::HashMap;

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Themes {
    pub themes: Vec<Theme>,
    /// С какого этажа Бездны начинаются темы и сколько этажей держится каждая (дальше по кругу).
    pub abyss_from: u32,
    pub abyss_floors: u32,
    pub blockade_theme: String,
    pub blockade_from_cleared: usize,
}

#[derive(Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    /// В недельных режимах тема появляется, когда пройдено столько этапов.
    pub from_cleared: usize,
    pub swap: HashMap<String, (String, f32)>,
}

impl Theme {
    pub fn apply(&self, enemies: &mut [(String, u32)]) {
        for (id, level) in enemies {
            if let Some((to, k)) = self.swap.get(id) {
                *id = to.clone();
                *level = ((*level as f32 * k).round() as u32).max(1);
            }
        }
    }
}

impl Themes {
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Тема этажа Бездны; первые этажи — без темы.
    pub fn abyss(&self, floor: u32) -> Option<&Theme> {
        let deep = floor.checked_sub(self.abyss_from)?;
        self.themes
            .get((deep / self.abyss_floors) as usize % self.themes.len())
    }

    /// Тема Руин на неделе: прежние враги и открытые темы по кругу.
    pub fn ruins(&self, week: u64, cleared: usize) -> Option<&Theme> {
        let open = self
            .themes
            .iter()
            .filter(|t| t.from_cleared <= cleared)
            .count();
        (week as usize % (open + 1))
            .checked_sub(1)
            .map(|i| &self.themes[i])
    }

    pub fn blockade(&self, cleared: usize) -> Option<&Theme> {
        self.themes
            .iter()
            .find(|t| t.id == self.blockade_theme)
            .filter(|_| cleared >= self.blockade_from_cleared)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;

    fn bundled() -> Themes {
        Themes::parse(include_str!("../../../data/themes.json"))
            .expect("data/themes.json корректен")
    }

    #[test]
    fn swaps_name_real_enemies() {
        let data = GameData::bundled().unwrap();
        for t in &bundled().themes {
            for (from, (to, k)) in &t.swap {
                assert!(data.enemy(from).is_some(), "{}: нет {from}", t.id);
                assert!(data.enemy(to).is_some(), "{}: нет {to}", t.id);
                assert!(*k > 0.0);
            }
        }
    }

    #[test]
    fn themes_open_with_progress() {
        let t = bundled();
        assert!(
            (0..20).all(|w| t.ruins(w, 20).is_none()),
            "до главы 3 — как раньше"
        );
        let seen: std::collections::HashSet<_> = (0..20)
            .filter_map(|w| t.ruins(w, 60))
            .map(|x| &x.id)
            .collect();
        assert_eq!(seen.len(), t.themes.len());
        assert!(t.abyss(30).is_none());
        assert_eq!(t.abyss(31).unwrap().id, "depths");
        assert!(t.abyss(500).is_some());
    }
}
