//! Враги этажей Бездны: игра и утилиты баланса собирают этаж одним правилом.
//! Числа — `data/abyss.json`; таблицу уровней пересчитывает `--example abyss`.

use serde::Deserialize;

use crate::themes::Themes;

#[derive(Clone, Deserialize)]
pub struct AbyssFloors {
    pub enemy_pool: Vec<String>,
    pub boss: String,
    /// Босс этажей с темой (до замены по теме).
    pub deep_boss: String,
    /// Во сколько раз уровень такого босса выше уровня этажа.
    pub deep_boss_times: f32,
    pub boss_every: u32,
    pub base_count: u32,
    /// Каждые столько этажей — на одного врага больше (до `max_count`).
    pub more_every: u32,
    pub max_count: u32,
    /// Рекомендуемый уровень отряда: с 1-го, столько за этаж и ещё столько на боссе.
    pub squad_per_floor: f32,
    pub squad_boss_plus: u32,
    /// Уровень врагов по этажам с первого — подобран под рекомендуемый уровень отряда.
    pub levels: Vec<u32>,
    /// Глубже таблицы повторяются последние `levels_cycle` этажей (круг тем), и за каждый круг
    /// уровень растёт на `cycle_growth`.
    pub levels_cycle: u32,
    pub cycle_growth: u32,
}

impl AbyssFloors {
    pub fn is_boss(&self, floor: u32) -> bool {
        floor.is_multiple_of(self.boss_every)
    }

    /// Уровень отряда, с которым этаж проходится уверенно (80% побед автобоем).
    pub fn squad_level(&self, floor: u32) -> u32 {
        let boss = if self.is_boss(floor) {
            self.squad_boss_plus
        } else {
            0
        };
        1 + ((floor - 1) as f32 * self.squad_per_floor) as u32 + boss
    }

    /// Уровень врагов этажа (этажи — с первого).
    pub fn level(&self, floor: u32) -> u32 {
        let known = self.levels.len() as u32;
        let cycles = floor.saturating_sub(known).div_ceil(self.levels_cycle);
        let floor = floor - cycles * self.levels_cycle;
        self.levels[floor as usize - 1] + cycles * self.cycle_growth
    }

    /// Враги этажа: на каждом `boss_every`-м — босс со свитой, в глубине — враги темы.
    pub fn enemies(&self, floor: u32, themes: &Themes) -> Vec<(String, u32)> {
        self.enemies_at(floor, self.level(floor), themes)
    }

    /// Состав этажа с врагами уровня `level` (подбор уровней).
    pub fn enemies_at(&self, floor: u32, level: u32, themes: &Themes) -> Vec<(String, u32)> {
        let count = (self.base_count + (floor - 1) / self.more_every).min(self.max_count);
        let theme = themes.abyss(floor);
        let pool = &self.enemy_pool;
        let mut out: Vec<(String, u32)> = (0..count)
            .map(|i| (pool[((floor + i) as usize) % pool.len()].clone(), level))
            .collect();
        if self.is_boss(floor) {
            // Босс в центре, по бокам — его свита.
            out.truncate(2);
            let boss = match theme {
                Some(_) => (
                    self.deep_boss.clone(),
                    (level as f32 * self.deep_boss_times) as u32,
                ),
                None => (self.boss.clone(), level.saturating_sub(3).max(1)),
            };
            out.insert(1, boss);
        }
        if let Some(theme) = theme {
            theme.apply(&mut out);
        }
        out
    }
}
