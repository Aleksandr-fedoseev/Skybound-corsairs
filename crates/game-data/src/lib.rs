//! Данные игры: герои, враги и этапы из папки `data/`.
//!
//! Баланс живёт в JSON, а не в коде: его можно менять без пересборки логики,
//! а позже — загружать с сервера.

pub mod abyss;
pub mod themes;

use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use battle_core::{Ability, Element, PassiveDef, Role, Stats, UnitDef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroDef {
    pub id: String,
    pub name: String,
    /// Короткое прозвище для карточки героя.
    pub title: String,
    /// Ранг героя: SSR — основной экипаж, UR — редкие флагманские герои.
    #[serde(default)]
    pub rank: HeroRank,
    pub role: Role,
    /// Класс для игрока: танк, урон или поддержка (решение #125). На бой не влияет.
    pub class: HeroClass,
    pub element: Element,
    pub base_stats: Stats,
    /// Прибавка к характеристикам за каждый уровень после первого.
    pub growth: Stats,
    /// Пассивка: действует всегда, с 1★ (решения #135, #136).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passive: Option<PassiveDef>,
    pub basic: Ability,
    pub skill: Ability,
    pub ultimate: Ability,
}

/// Ранг героя (SSR / UR). Определяет редкость в Таверне, оформление карточек и прибавку статов.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroRank {
    #[default]
    Ssr,
    Ur,
}

impl HeroRank {
    pub fn label(self) -> &'static str {
        match self {
            HeroRank::Ssr => "SSR",
            HeroRank::Ur => "UR",
        }
    }

    pub fn is_ur(self) -> bool {
        matches!(self, HeroRank::Ur)
    }
}

/// Класс героя: значок в карточке и фильтр в Экипаже.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroClass {
    Tank,
    Damage,
    Support,
}

impl HeroClass {
    pub const ALL: [HeroClass; 3] = [HeroClass::Tank, HeroClass::Damage, HeroClass::Support];

    /// Имя картинки значка: `ui/class_<id>.png`.
    pub fn id(self) -> &'static str {
        match self {
            HeroClass::Tank => "tank",
            HeroClass::Damage => "damage",
            HeroClass::Support => "support",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HeroClass::Tank => "Танк",
            HeroClass::Damage => "Урон",
            HeroClass::Support => "Поддержка",
        }
    }
}

impl HeroDef {
    pub fn to_unit(&self, level: u32) -> UnitDef {
        UnitDef {
            id: self.id.clone(),
            name: self.name.clone(),
            element: self.element,
            role: Some(self.role),
            stats: scale(self.base_stats, self.growth, level),
            basic: self.basic.clone(),
            skill: Some(self.skill.clone()),
            ultimate: Some(self.ultimate.clone()),
            passive: self.passive.clone(),
            mods: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnemyDef {
    pub id: String,
    pub name: String,
    pub element: Element,
    pub base_stats: Stats,
    pub growth: Stats,
    pub basic: Ability,
    #[serde(default)]
    pub skill: Option<Ability>,
    /// Роль: по ней герои находят танка и поддержку врага (`Aim`).
    #[serde(default)]
    pub role: Option<Role>,
    /// Пассивка врага (решение #145) — те же, что у героев, без роста со звёздами.
    #[serde(default)]
    pub passive: Option<PassiveDef>,
}

impl EnemyDef {
    pub fn to_unit(&self, level: u32) -> UnitDef {
        UnitDef {
            id: self.id.clone(),
            name: self.name.clone(),
            element: self.element,
            role: self.role,
            stats: scale(self.base_stats, self.growth, level),
            basic: self.basic.clone(),
            skill: self.skill.clone(),
            ultimate: None,
            passive: self.passive.clone(),
            mods: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageEnemy {
    pub enemy: String,
    pub level: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageDef {
    pub id: String,
    pub name: String,
    /// Уровень отряда, с которым этап проходится уверенно (показывается игроку).
    #[serde(default = "first_level")]
    pub recommended_level: u32,
    /// Ветер боя: стихия, которая на этом этапе бьёт сильнее (`Battle::set_wind`).
    #[serde(default)]
    pub wind: Option<Element>,
    pub enemies: Vec<StageEnemy>,
    /// Цели звёзд этапа (решение #156): обычно победа и две особые — каждая даёт звезду.
    #[serde(default)]
    pub goals: Vec<Goal>,
}

/// Цель звезды этапа. Одни проверяются по бою (павшие, ходы), другие — по составу отряда и
/// построению: их видно ещё до боя, и они подталкивают менять отряд.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "goal", rename_all = "snake_case")]
pub enum Goal {
    Win,
    /// Никто из героев не пал.
    NoLosses,
    /// Победить до этого хода (число в кристалле боя).
    Turns {
        n: u32,
    },
    /// Не меньше `n` героев этой стихии в отряде.
    Element {
        element: Element,
        n: u32,
    },
    /// Без героев этого класса.
    Without {
        class: HeroClass,
    },
    /// Не больше `n` героев в отряде.
    MaxHeroes {
        n: u32,
    },
    /// Построение: сколько героев во фронте (3 — Стена, 1 — Остриё).
    Formation {
        front: usize,
    },
    /// Этот герой в отряде.
    Hero {
        id: String,
    },
}

fn first_level() -> u32 {
    1
}

fn scale(base: Stats, growth: Stats, level: u32) -> Stats {
    let n = level.saturating_sub(1);
    Stats {
        max_hp: base.max_hp + growth.max_hp * n,
        atk: base.atk + growth.atk * n,
        def: base.def + growth.def * n,
        spd: base.spd + growth.spd * n,
    }
}

#[derive(Debug)]
pub enum DataError {
    Io {
        file: String,
        source: std::io::Error,
    },
    Json {
        file: String,
        source: serde_json::Error,
    },
    DuplicateId(String),
    UnknownEnemy {
        stage: String,
        enemy: String,
    },
    UnknownStage(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DataError::Io { file, source } => write!(f, "не удалось прочитать {file}: {source}"),
            DataError::Json { file, source } => write!(f, "ошибка в {file}: {source}"),
            DataError::DuplicateId(id) => write!(f, "id «{id}» встречается дважды"),
            DataError::UnknownEnemy { stage, enemy } => {
                write!(
                    f,
                    "этап «{stage}» ссылается на неизвестного врага «{enemy}»"
                )
            }
            DataError::UnknownStage(id) => write!(f, "нет этапа «{id}»"),
        }
    }
}

impl std::error::Error for DataError {}

#[derive(Clone, Debug, PartialEq)]
pub struct GameData {
    pub heroes: Vec<HeroDef>,
    pub enemies: Vec<EnemyDef>,
    pub stages: Vec<StageDef>,
}

const HEROES_FILE: &str = "heroes.json";
const ENEMIES_FILE: &str = "enemies.json";
const STAGES_FILE: &str = "stages.json";

impl GameData {
    /// Данные, вшитые в бинарник при сборке. Удобно для телефонов: не нужен доступ к файлам.
    pub fn bundled() -> Result<Self, DataError> {
        Self::from_json(
            include_str!("../../../data/heroes.json"),
            include_str!("../../../data/enemies.json"),
            include_str!("../../../data/stages.json"),
        )
    }

    /// Загрузка из папки (для быстрой правки баланса без пересборки).
    pub fn load_dir(dir: &Path) -> Result<Self, DataError> {
        let read = |name: &str| {
            std::fs::read_to_string(dir.join(name)).map_err(|source| DataError::Io {
                file: name.into(),
                source,
            })
        };
        Self::from_json(
            &read(HEROES_FILE)?,
            &read(ENEMIES_FILE)?,
            &read(STAGES_FILE)?,
        )
    }

    pub fn from_json(heroes: &str, enemies: &str, stages: &str) -> Result<Self, DataError> {
        fn parse<T: for<'de> Deserialize<'de>>(file: &str, text: &str) -> Result<T, DataError> {
            serde_json::from_str(text).map_err(|source| DataError::Json {
                file: file.into(),
                source,
            })
        }
        let data = GameData {
            heroes: parse(HEROES_FILE, heroes)?,
            enemies: parse(ENEMIES_FILE, enemies)?,
            stages: parse(STAGES_FILE, stages)?,
        };
        data.validate()?;
        Ok(data)
    }

    fn validate(&self) -> Result<(), DataError> {
        let mut seen = HashSet::new();
        let ids = self
            .heroes
            .iter()
            .map(|h| &h.id)
            .chain(self.enemies.iter().map(|e| &e.id))
            .chain(self.stages.iter().map(|s| &s.id));
        for id in ids {
            if !seen.insert(id) {
                return Err(DataError::DuplicateId(id.clone()));
            }
        }
        for stage in &self.stages {
            for e in &stage.enemies {
                if self.enemy(&e.enemy).is_none() {
                    return Err(DataError::UnknownEnemy {
                        stage: stage.id.clone(),
                        enemy: e.enemy.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn hero(&self, id: &str) -> Option<&HeroDef> {
        self.heroes.iter().find(|h| h.id == id)
    }

    pub fn enemy(&self, id: &str) -> Option<&EnemyDef> {
        self.enemies.iter().find(|e| e.id == id)
    }

    pub fn stage(&self, id: &str) -> Option<&StageDef> {
        self.stages.iter().find(|s| s.id == id)
    }

    /// Враги этапа, готовые к бою.
    pub fn stage_enemies(&self, stage_id: &str) -> Result<Vec<UnitDef>, DataError> {
        let stage = self
            .stage(stage_id)
            .ok_or_else(|| DataError::UnknownStage(stage_id.into()))?;
        stage
            .enemies
            .iter()
            .map(|e| {
                self.enemy(&e.enemy)
                    .map(|def| def.to_unit(e.level))
                    .ok_or_else(|| DataError::UnknownEnemy {
                        stage: stage.id.clone(),
                        enemy: e.enemy.clone(),
                    })
            })
            .collect()
    }
}
