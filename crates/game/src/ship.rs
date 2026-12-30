//! Корабль-база: отсеки с уровнями, стройка по таймеру и то, что отсеки дают игре.
//!
//! Корабли покупаются на верфи (решения 57–58, 64): у каждого свой ранг (какие отсеки на нём
//! есть) и потолок уровня отсеков. Отсеки и их уровни переезжают на новый корабль. Один слот
//! стройки; ускорение — за дублоны. Каждый отсек меняет бой или сессию: залп, вместимость, доход
//! эфира и журналов, бесплатные наймы.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::contracts::Deed;
use crate::menu::{GOLD, MUTED, MenuRebuild, PARCHMENT, Profile, Progress, Toast, pressable, text};
use crate::style::{self, Look as Skins, Skin, heading, icon};
use crate::view::Fonts;

const LACKING: Color = Color::srgb(1.0, 0.45, 0.38);
const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);

/// Данные корабля: `data/ship.json`.
#[derive(Resource, Deserialize)]
pub struct ShipData {
    pub max_level: u32,
    pub speedup_doubloons_per_minute: u32,
    /// Цена и время перехода на уровень `level` (1 — постройка отсека).
    pub levels: Vec<LevelCost>,
    pub compartments: Vec<Compartment>,
    /// Корабли верфи; первый — стартовый.
    pub ships: Vec<ShipDef>,
    pub scene: Scene,
}

/// Общее для всех кораблей на главной: небо, облака, птицы, леса стройки, как корабль стоит.
#[derive(Deserialize)]
pub struct Scene {
    pub look: Look,
    /// Панорама неба за кораблём: едет влево по кругу.
    pub backdrop: Backdrop,
    /// Стайка птиц изредка обгоняет корабль.
    #[serde(default)]
    pub birds: Option<Birds>,
    /// Облака фона главной: плывут мимо корабля.
    #[serde(default)]
    pub clouds: Vec<CloudDef>,
    /// Леса на комнате, где идёт стройка.
    pub scaffold: String,
}

/// Ранг корабля: `R < SR < SSR < UR` (задел на будущие UR-архетипы и тир LR).
#[derive(Deserialize, Serialize, Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum ShipRank {
    #[default]
    R,
    Sr,
    Ssr,
    Ur,
}

impl ShipRank {
    pub fn label(self) -> &'static str {
        match self {
            ShipRank::R => "R",
            ShipRank::Sr => "SR",
            ShipRank::Ssr => "SSR",
            ShipRank::Ur => "UR",
        }
    }

    pub fn is_ur(self) -> bool {
        self == ShipRank::Ur
    }

    pub fn colors(self) -> (Color, Color, Color) {
        match self {
            ShipRank::R => (
                Color::srgba(0.14, 0.22, 0.34, 0.94),
                Color::srgba(0.46, 0.78, 0.96, 0.90),
                Color::srgb(0.76, 0.92, 1.0),
            ),
            ShipRank::Sr => (
                Color::srgba(0.24, 0.12, 0.36, 0.94),
                Color::srgba(0.78, 0.48, 0.98, 0.92),
                Color::srgb(0.92, 0.78, 1.0),
            ),
            ShipRank::Ssr => (
                Color::srgba(0.28, 0.20, 0.06, 0.95),
                style::GLASS_GOLD,
                style::GLASS_GOLD,
            ),
            ShipRank::Ur => (
                Color::srgba(0.54, 0.10, 0.14, 0.96),
                style::RANK_UR_BORDER,
                Color::WHITE,
            ),
        }
    }
}

fn default_ship_cap() -> u32 {
    15
}

/// Корабль верфи. Рисунки — `<art>/exterior.png` (снаружи), `hull.png` (разрез), `locked.png`
/// (разрез с заколоченными комнатами): одна поза, сторона `SHIP_ART` px.
#[derive(Deserialize)]
pub struct ShipDef {
    pub id: String,
    pub name: String,
    /// Короткий тег о корабле.
    #[allow(dead_code)]
    pub about: String,
    /// Ранг редкости корабля (`R / SR / SSR / UR`).
    #[serde(default)]
    pub tier: ShipRank,
    /// Отсеки с рангом не выше этого — на корабле.
    pub rank: u32,
    /// Потолок уровня отсеков на этом корабле.
    pub max_level: u32,
    /// Потолок прокачки уровня самого корабля на Верфи.
    #[serde(default = "default_ship_cap")]
    pub ship_level_cap: u32,
    /// Продаётся после этой главы (0 — сразу).
    #[serde(default)]
    pub after_chapter: u32,
    /// Цена: ресурсы (основные корабли) или дублоны (особые). Ни того ни другого — стартовый.
    #[serde(default)]
    pub price: Option<Price>,
    #[serde(default)]
    pub doubloons: Option<u32>,
    /// Постоянный бонус коллекции флота за владение этим кораблём.
    #[serde(default)]
    pub collection: Boost,
    pub art: String,
    /// Где корабль на рисунке (x0, y0, x1, y1 в px рисунка): по нему он стоит на главной.
    pub bounds: [f32; 4],
    /// Пузырь эфира: точка на рисунке (над ветроловами).
    pub bubble: [f32; 2],
    /// Паруса снаружи: раскатываются, когда корабль идёт в полёт.
    #[serde(default)]
    pub sails: Option<Sails>,
    /// Винты за кормой: на рисунках стёрты, в игре крутятся отдельными спрайтами.
    #[serde(default)]
    pub propellers: Vec<Propeller>,
    /// Комнаты: отсеки и просто жилые (без отсека — для красоты, не нажимаются).
    pub rooms: Vec<Room>,
    /// Чем корабль хорош в бою и под какой отряд.
    #[serde(default)]
    pub bonus: ShipBonus,
}

/// Характер корабля в бою: прибавка всему отряду, залп, серебро. Героев под корабль не подбирают (решение №250).
#[derive(Deserialize, Clone)]
pub struct ShipBonus {
    /// Короткое имя специализации: «Быстрый натиск».
    pub title: String,
    #[serde(default)]
    pub boost: Boost,
    /// Множитель силы залпа.
    #[serde(default = "one")]
    pub broadside: f32,
    /// Прибавка к серебру за победы (доля).
    #[serde(default)]
    pub silver: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for ShipBonus {
    fn default() -> Self {
        Self {
            title: String::new(),
            boost: Boost::default(),
            broadside: 1.0,
            silver: 0.0,
        }
    }
}

/// Прибавки к характеристикам (доли: 0.15 — +15%).
#[derive(Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Boost {
    #[serde(default)]
    pub hp: f32,
    #[serde(default)]
    pub atk: f32,
    #[serde(default)]
    pub def: f32,
    #[serde(default)]
    pub spd: f32,
}

impl Boost {
    pub fn add(&mut self, other: &Boost) {
        self.hp += other.hp;
        self.atk += other.atk;
        self.def += other.def;
        self.spd += other.spd;
    }

    /// Характеристики бойца с прибавкой.
    pub fn apply(&self, stats: &mut battle_core::Stats) {
        let up = |v: u32, k: f32| (v as f32 * (1.0 + k)).round() as u32;
        stats.max_hp = up(stats.max_hp, self.hp);
        stats.atk = up(stats.atk, self.atk);
        stats.def = up(stats.def, self.def);
        stats.spd = up(stats.spd, self.spd);
    }
}

impl ShipBonus {
    /// Что даёт корабль — по строке: «+15% скорости», «залп ×1,5», «+20% серебра за бои».
    #[allow(dead_code)]
    pub fn lines(&self) -> Vec<String> {
        let pct = |k: f32| (k * 100.0).round() as i32;
        let b = self.boost;
        let mut stats: Vec<(i32, &str)> = Vec::new();
        for (k, name) in [
            (b.hp, "здоровья"),
            (b.atk, "атаки"),
            (b.def, "защиты"),
            (b.spd, "скорости"),
        ] {
            if k != 0.0 {
                stats.push((pct(k), name));
            }
        }
        let mut lines = Vec::new();
        // Одинаковые прибавки — одной строкой: «+15% здоровья и защиты».
        let mut i = 0;
        while i < stats.len() {
            let same: Vec<&str> = stats[i..]
                .iter()
                .take_while(|(v, _)| *v == stats[i].0)
                .map(|(_, n)| *n)
                .collect();
            let names = if same.len() == 4 {
                "ко всем характеристикам".to_string()
            } else {
                match same.split_last() {
                    Some((last, rest)) if !rest.is_empty() => {
                        format!("{} и {last}", rest.join(", "))
                    }
                    _ => same.join(""),
                }
            };
            lines.push(format!("+{}% {names}", stats[i].0));
            i += same.len();
        }
        if self.broadside != 1.0 {
            lines.push(format!(
                "залп ×{}",
                format!("{:.1}", self.broadside).replace('.', ",")
            ));
        }
        if self.silver > 0.0 {
            lines.push(format!("+{}% серебра за бои", pct(self.silver)));
        }
        lines
    }
}

#[derive(Deserialize, Clone, Copy)]
pub struct Price {
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
    #[serde(default)]
    pub storm_cores: u32,
}

/// Сторона рисунков корабля (px): рамки комнат даны в его пикселях.
pub const SHIP_ART: f32 = 1024.0;

impl ShipDef {
    pub fn exterior(&self) -> String {
        format!("{}/exterior.png", self.art)
    }
    pub fn hull(&self) -> String {
        format!("{}/hull.png", self.art)
    }
    pub fn locked(&self) -> String {
        format!("{}/locked.png", self.art)
    }
    /// Рамка всех комнат: на осмотре она целиком по ширине экрана.
    pub fn rooms_bounds(&self) -> [f32; 4] {
        self.rooms.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[x0, y0, x1, y1], r| {
                let [x, y, w, h] = r.rect;
                [x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h)]
            },
        )
    }
}

#[derive(Deserialize)]
pub struct CloudDef {
    pub image: String,
    /// Высота над верхом экрана и ширина (логические px), скорость (px/с), где на пути в начале (0–1).
    pub top: f32,
    pub width: f32,
    pub speed: f32,
    pub phase: f32,
    pub alpha: f32,
    /// Перед кораблём (иначе — за ним).
    #[serde(default)]
    pub front: bool,
}

/// Паруса снаружи: падают с рей и наполняются ветром, когда корабль снова идёт в полёт (при
/// старте и после осмотра), а на осмотре сворачиваются. Каждый следующий — на `stagger` позже.
#[derive(Deserialize)]
pub struct Sails {
    /// Сколько секунд парус раскатывается и сворачивается.
    pub unfurl: f32,
    pub furl: f32,
    pub stagger: f32,
    /// На сколько полос резать парус: каждая колышется сама, волна бежит вниз по полотну.
    pub slices: usize,
    /// Размах ряби у нижней кромки — доля ширины полосы.
    pub ripple: f32,
    pub layers: Vec<SailLayer>,
}

/// Как корабль стоит на экране: снаружи (главная) и на осмотре (весь разрез по ширине экрана).
#[derive(Deserialize)]
pub struct Look {
    /// Сколько секунд длится приближение и отдаление.
    pub seconds: f32,
    /// Снаружи: ширина корабля на экране (px) и куда встаёт его середина.
    pub outside_width: f32,
    pub outside_center: [f32; 2],
    /// На осмотре все комнаты влезают в эту рамку экрана (x0, y0, x1, y1), середина — по её центру.
    pub inside_frame: [f32; 4],
}

/// Кадр корабля: сторона рисунка на экране (px) и в какую точку экрана `center` попадает точка
/// рисунка `focus`.
pub struct Shot {
    pub side: f32,
    pub focus: Vec2,
    pub center: Vec2,
}

impl Look {
    pub fn outside(&self, ship: &ShipDef) -> Shot {
        let [x0, y0, x1, y1] = ship.bounds;
        Shot {
            side: self.outside_width * SHIP_ART / (x1 - x0),
            focus: Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            center: Vec2::from(self.outside_center),
        }
    }

    pub fn inside(&self, ship: &ShipDef) -> Shot {
        let [x0, y0, x1, y1] = ship.rooms_bounds();
        let [fx0, fy0, fx1, fy1] = self.inside_frame;
        let k = ((fx1 - fx0) / (x1 - x0)).min((fy1 - fy0) / (y1 - y0));
        Shot {
            side: k * SHIP_ART,
            focus: Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            center: Vec2::new((fx0 + fx1) / 2.0, (fy0 + fy1) / 2.0),
        }
    }
}

/// Парус: скатка и раскрытый парус в одной рамке (x, y, ширина, высота в px рисунка).
#[derive(Deserialize)]
pub struct SailLayer {
    pub furled: String,
    pub open: String,
    pub rect: [f32; 4],
}

#[derive(Deserialize)]
pub struct Backdrop {
    pub image: String,
    /// Ширина кольца панорамы (логические px при высоте экрана) и скорость (px/с).
    pub width: f32,
    pub speed: f32,
    /// Живые места панорамы (координаты — px панорамы, она во всю высоту экрана): едут вместе с ней.
    #[serde(default)]
    pub waterfall: Option<Waterfall>,
    #[serde(default)]
    pub mills: Vec<Mill>,
}

/// Водопад: кадры в листе по `columns` в ряд, окно `rect` (x, y, ширина, высота) на панораме.
#[derive(Deserialize)]
pub struct Waterfall {
    pub image: String,
    pub rect: [f32; 4],
    pub frames: u32,
    pub columns: u32,
    pub fps: f32,
}

/// Крылья мельницы вокруг втулки `at`; `size` — размах.
#[derive(Deserialize)]
pub struct Mill {
    pub image: String,
    pub at: [f32; 2],
    pub size: f32,
    pub turns_per_second: f32,
}

#[derive(Deserialize)]
pub struct Birds {
    pub image: String,
    pub count: usize,
    /// Скорость (px/с), раз в сколько секунд пролетает стайка, высота полёта (px от верха).
    pub speed: f32,
    pub every: f32,
    pub top: f32,
}

/// Винт за кормой: центр втулки и размах лопастей — в пикселях рисунка корпуса.
#[derive(Deserialize)]
pub struct Propeller {
    pub at: [f32; 2],
    pub size: f32,
}

/// Комната отсека: рамка на рисунке корпуса и облики по уровням.
#[derive(Deserialize)]
pub struct Room {
    pub id: String,
    /// x, y, ширина, высота — в пикселях рисунка корпуса.
    pub rect: [f32; 4],
    /// С какого уровня какой рисунок; ниже первого — то, что нарисовано на корпусе.
    #[serde(default)]
    pub tiers: Vec<RoomTier>,
    /// Где плашка уровня — левый нижний угол в долях рамки; нет — внизу слева.
    #[serde(default)]
    pub tag: [f32; 2],
    /// Комната видна и снаружи (над палубой): её облик рисуется и на главной.
    #[serde(default)]
    pub outside: bool,
}

#[derive(Deserialize)]
pub struct RoomTier {
    pub from: u32,
    pub image: String,
}

impl Room {
    /// Рисунок комнаты на этом уровне; `None` — облик с корпуса.
    pub fn image(&self, level: u32) -> Option<&str> {
        self.tiers
            .iter()
            .filter(|t| level >= t.from)
            .max_by_key(|t| t.from)
            .map(|t| t.image.as_str())
    }
}

#[derive(Deserialize, Clone, Copy)]
pub struct LevelCost {
    pub level: u32,
    pub seconds: f32,
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
}

#[derive(Deserialize)]
pub struct Compartment {
    pub id: String,
    pub name: String,
    /// Подпись под иконкой, если полное имя не влезает.
    #[allow(dead_code)]
    #[serde(default)]
    pub short: Option<String>,
    pub icon: String,
    /// На кораблях какого ранга отсек есть (1 — на любом).
    pub rank: u32,
    /// Уровень в начале игры (0 — ещё не построен).
    pub start_level: u32,
    /// Экран, который открывает отсек (`"tavern"`).
    #[serde(default)]
    pub opens: Option<String>,
    /// Что даёт отсек; без него отсек пока только на картинке.
    #[serde(default)]
    pub effect: Option<Effect>,
}

/// Польза отсека по уровням: значение `values[уровень − 1]`.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Effect {
    Broadside {
        values: Vec<u32>,
    },
    Hold {
        silver: Vec<u32>,
        planks: Vec<u32>,
        ether: Vec<u32>,
    },
    EtherPerMinute {
        values: Vec<u32>,
    },
    FreeHires {
        values: Vec<u32>,
    },
    JournalsPerHour {
        values: Vec<u32>,
    },
    /// Дополнительные шлюпки для экспедиций.
    Boats {
        values: Vec<u32>,
    },
    /// Высшая редкость, которую создаёт Мастерская (1 — обычная).
    Workshop {
        values: Vec<u32>,
    },
    /// Камбуз: припасов в час.
    SuppliesPerHour {
        values: Vec<u32>,
    },
    /// Штурманская рубка: усиление залпа корабля (%).
    BroadsideCharge {
        values: Vec<u32>,
    },
    /// Лазарет: восстановление HP отряда после боёв в Руинах и Дрейфе (%).
    RecoveryHeal {
        values: Vec<u32>,
    },
    /// Подзорная башня: бонус серебра с боёв, конвоев и экспедиций (%).
    PlunderBonus {
        values: Vec<u32>,
    },
}

/// Значение по уровню: на уровне 0 (не построен) — ноль, выше таблицы — последнее.
fn at(values: &[u32], level: u32) -> u32 {
    if level == 0 {
        return 0;
    }
    values
        .get(level as usize - 1)
        .or(values.last())
        .copied()
        .unwrap_or(0)
}

/// Вместимость Трюма.
#[derive(Clone, Copy)]
pub struct Capacity {
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
}

impl ShipData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/ship.json"))
            .expect("data/ship.json корректен")
    }

    pub fn compartment(&self, id: &str) -> Option<&Compartment> {
        self.compartments.iter().find(|c| c.id == id)
    }

    pub fn ship(&self, id: &str) -> Option<&ShipDef> {
        self.ships.iter().find(|s| s.id == id)
    }

    /// Первый основной корабль нужного ранга — его называем, когда отсеку тесно.
    pub fn ship_of_rank(&self, rank: u32) -> Option<&ShipDef> {
        self.ships
            .iter()
            .find(|s| s.rank >= rank && s.doubloons.is_none())
    }

    /// Цена перехода отсека на уровень `to`.
    pub fn cost(&self, to: u32) -> Option<LevelCost> {
        self.levels.iter().find(|l| l.level == to).copied()
    }
}

/// Идущая стройка.
#[derive(Clone, Serialize, Deserialize)]
pub struct Build {
    pub id: String,
    pub to: u32,
    pub left: f32,
}

/// Максимальный уровень прокачки модуля обвеса корабля.
pub const MAX_MODULE_LEVEL: u32 = 5;

/// Тюнинг корабля: орудия, паруса, носовая фигура и UR-ядро эфира (сохраняется).
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ShipTuning {
    /// 0: обычные, 1: зажигательные, 2: гарпунные (+15% залпа), 3: эфирные (+10 энергии).
    pub cannon: usize,
    /// 0: полотняные, 1: штормовые (+6% скор.), 2: бронированные (+8% HP), 3: эфирные (+8% атаки).
    pub sail: usize,
    /// 0: стандарт, 1: крылатая (+10% старт. щит), 2: грозовая (+15% крит. урон), 3: золотая (+15% серебра).
    pub figurehead: usize,
    /// 4-й слот (активен на UR-кораблях): 0: нет, 1: Импульс (+эн.), 2: Бастион (+щит), 3: Шторм (+крит/броня).
    pub core: usize,
    /// Купленные модули: `"cannon:1"`, `"sail:2"`, `"fig:3"`, `"core:1"`.
    pub unlocked: Vec<String>,
    /// Уровни прокачки купленных модулей (`1..=5`), ключ — `opt.key`.
    pub module_levels: HashMap<String, u32>,
}

pub struct TuningOpt {
    pub key: &'static str,
    pub name: &'static str,
    #[allow(dead_code)]
    pub desc: &'static str,
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
}

pub const CANNON_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "cannon:0", name: "Обычные", desc: "Стандартный залп", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "cannon:1", name: "Зажигательные", desc: "Ожог на 2 хода и урон залпа", silver: 1200, planks: 300, ether: 0 },
    TuningOpt { key: "cannon:2", name: "Гарпунные", desc: "+15% к урону залпа", silver: 1800, planks: 400, ether: 0 },
    TuningOpt { key: "cannon:3", name: "Эфирные", desc: "+10 энергии при залпе", silver: 2500, planks: 0, ether: 150 },
];

pub const SAIL_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "sail:0", name: "Полотняные", desc: "Базовый ход", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "sail:1", name: "Штормовые", desc: "Скорость отряда", silver: 1200, planks: 300, ether: 0 },
    TuningOpt { key: "sail:2", name: "Бронированные", desc: "Здоровье отряда", silver: 1500, planks: 400, ether: 0 },
    TuningOpt { key: "sail:3", name: "Эфирные", desc: "Атака отряда", silver: 2200, planks: 0, ether: 150 },
];

pub const FIG_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "fig:0", name: "Бушприт", desc: "Без бонуса", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "fig:1", name: "Крылатая", desc: "Стартовый щит отряду", silver: 1600, planks: 0, ether: 100 },
    TuningOpt { key: "fig:2", name: "Грозовая", desc: "Критический урон отряду", silver: 2000, planks: 0, ether: 120 },
    TuningOpt { key: "fig:3", name: "Золотая", desc: "Серебро с боёв", silver: 2400, planks: 0, ether: 150 },
];

pub const CORE_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "core:0", name: "Пусто", desc: "Слот UR-флагмана", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "core:1", name: "Ядро Импульса", desc: "Стартовая энергия отряду", silver: 4000, planks: 0, ether: 400 },
    TuningOpt { key: "core:2", name: "Ядро Бастиона", desc: "Стартовый щит отряду", silver: 4500, planks: 0, ether: 450 },
    TuningOpt { key: "core:3", name: "Ядро Бури", desc: "Критический урон и защита", silver: 5500, planks: 0, ether: 550 },
];

impl ShipTuning {
    pub fn is_unlocked(&self, idx: usize, key: &str) -> bool {
        idx == 0 || self.unlocked.iter().any(|u| u == key)
    }

    pub fn module_level(&self, key: &str) -> u32 {
        self.module_levels.get(key).copied().unwrap_or(1).clamp(1, MAX_MODULE_LEVEL)
    }

    /// Множитель силы модуля от его уровня (`1.0` на ур. 1 → `2.0` на ур. 5).
    pub fn level_scale(level: u32) -> f32 {
        1.0 + 0.25 * level.saturating_sub(1) as f32
    }

    /// Цена улучшения модуля на следующий уровень: `(серебро, детали, эфир)`.
    pub fn upgrade_cost(cur_level: u32) -> (u32, u32, u32) {
        (500 * cur_level, 25 * cur_level, 40 * cur_level)
    }

    pub fn cannon_mod(&self) -> battle_core::CannonMod {
        match self.cannon {
            1 => battle_core::CannonMod::Incendiary,
            2 => battle_core::CannonMod::Harpoon,
            3 => battle_core::CannonMod::Aether,
            _ => battle_core::CannonMod::Standard,
        }
    }

    /// Прибавка к мощи залпа от уровня прокачки выбранных орудий (`+6%` за уровень сверх 1).
    pub fn cannon_broadside_pct(&self) -> f32 {
        if self.cannon == 0 {
            return 0.0;
        }
        let lvl = self.module_level(CANNON_OPTS[self.cannon].key);
        0.06 * lvl.saturating_sub(1) as f32
    }

    pub fn sail_pct(&self) -> crate::gear::StatPct {
        let mut p = crate::gear::StatPct::default();
        if self.sail == 0 {
            return p;
        }
        let k = Self::level_scale(self.module_level(SAIL_OPTS[self.sail].key));
        match self.sail {
            1 => p.spd += 0.06 * k,
            2 => p.hp += 0.08 * k,
            3 => p.atk += 0.08 * k,
            _ => {}
        }
        p
    }

    pub fn figurehead_mods(&self) -> battle_core::UnitMods {
        let mut m = battle_core::UnitMods::default();
        if self.figurehead == 0 {
            return m;
        }
        let k = Self::level_scale(self.module_level(FIG_OPTS[self.figurehead].key));
        match self.figurehead {
            1 => m.start_shield += 0.10 * k,
            2 => m.crit_dmg_bonus += 0.15 * k,
            _ => {}
        }
        m
    }

    pub fn core_mods(&self) -> battle_core::UnitMods {
        let mut m = battle_core::UnitMods::default();
        if self.core == 0 {
            return m;
        }
        let k = Self::level_scale(self.module_level(CORE_OPTS[self.core].key));
        match self.core {
            1 => m.start_energy += (16.0 * k).round() as u32,
            2 => m.start_shield += 0.12 * k,
            3 => {
                m.crit_dmg_bonus += 0.12 * k;
                m.dmg_cut += 0.06 * k;
            }
            _ => {}
        }
        m
    }

    pub fn silver_bonus(&self) -> f32 {
        if self.figurehead == 3 {
            0.15 * Self::level_scale(self.module_level(FIG_OPTS[3].key))
        } else {
            0.0
        }
    }
}

/// Уровни отсеков, купленные корабли, уровни кораблей и обвес (сохраняются).
#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct Ship {
    levels: HashMap<String, u32>,
    pub build: Option<Build>,
    /// Журналы Тренировочной палубы, которые ещё не дошли до целого.
    journals_pending: f32,
    /// Купленные корабли и тот, на котором команда сейчас.
    #[serde(default)]
    pub owned: Vec<String>,
    #[serde(default)]
    current: String,
    /// Уровни прокачки каждого купленного корабля (по умолчанию 1).
    #[serde(default)]
    pub ship_levels: HashMap<String, u32>,
    /// Обвес и тюнинг корабля (орудия, паруса, носовая фигура, UR-ядро).
    #[serde(default)]
    pub tuning: ShipTuning,
}

/// Старые сохранения: уровень Корпуса превращается в корабли (Корпус 3+ — второй ранг, 6+ — третий).
const HULL: &str = "hull";

impl Ship {
    pub fn new(data: &ShipData) -> Self {
        let mut ship = Self {
            levels: data
                .compartments
                .iter()
                .map(|c| (c.id.clone(), c.start_level))
                .collect(),
            build: None,
            journals_pending: 0.0,
            owned: Vec::new(),
            current: String::new(),
            ship_levels: HashMap::new(),
            tuning: ShipTuning::default(),
        };
        ship.migrate(data);
        ship
    }

    /// Привести сохранение к кораблям: Корпус — в купленные корабли, пустой список — стартовый.
    pub fn migrate(&mut self, data: &ShipData) {
        if self.build.as_ref().is_some_and(|b| b.id == HULL) {
            self.finish_build();
        }
        if let Some(hull) = self.levels.remove(HULL) {
            let rank = match hull {
                0..=2 => 1,
                3..=5 => 2,
                _ => 3,
            };
            for def in data
                .ships
                .iter()
                .filter(|s| s.doubloons.is_none() && s.rank <= rank)
            {
                if !self.owned.contains(&def.id) {
                    self.owned.push(def.id.clone());
                }
            }
        }
        if let Some(first) = data.ships.first()
            && !self.owned.contains(&first.id)
        {
            self.owned.insert(0, first.id.clone());
        }
        self.owned.retain(|id| data.ship(id).is_some());
        if data.ship(&self.current).is_none() || !self.owned.contains(&self.current) {
            // На лучший из купленных.
            self.current = self
                .owned
                .iter()
                .filter_map(|id| data.ship(id))
                .max_by_key(|s| (s.rank, s.max_level))
                .map(|s| s.id.clone())
                .unwrap_or_default();
        }
    }

    pub fn level(&self, id: &str) -> u32 {
        self.levels.get(id).copied().unwrap_or(0)
    }

    /// Корабль, на котором команда сейчас.
    pub fn current<'a>(&self, data: &'a ShipData) -> &'a ShipDef {
        data.ship(&self.current).unwrap_or(&data.ships[0])
    }

    /// Уникальный залп текущего корабля в бою.
    pub fn broadside_kind(&self, data: &ShipData) -> battle_core::BroadsideKind {
        broadside_kind_for(&self.current(data).id)
    }

    pub fn owns(&self, id: &str) -> bool {
        self.owned.iter().any(|o| o == id)
    }

    pub fn buy(&mut self, id: &str) {
        if !self.owns(id) {
            self.owned.push(id.to_string());
        }
        self.current = id.to_string();
    }

    /// Перейти на другой купленный корабль.
    pub fn board(&mut self, id: &str) {
        if self.owns(id) {
            self.current = id.to_string();
        }
    }

    /// Закончить стройку: отсек получает уровень. Возвращает, что достроено.
    pub fn finish_build(&mut self) -> Option<(String, u32)> {
        let build = self.build.take()?;
        self.levels.insert(build.id.clone(), build.to);
        Some((build.id, build.to))
    }

    /// Тестовая клавиша: все корабли верфи без покупки, команда остаётся на текущем.
    #[cfg(feature = "dev")]
    pub fn dev_own_all(&mut self, data: &ShipData) {
        let current = self.current.clone();
        for s in &data.ships {
            self.buy(&s.id);
        }
        self.board(&current);
    }

    /// Тестовая клавиша: следующий корабль верфи без покупки (по кругу).
    #[cfg(feature = "dev")]
    pub fn dev_next_ship(&mut self, data: &ShipData) {
        let at = data
            .ships
            .iter()
            .position(|s| s.id == self.current)
            .unwrap_or(0);
        let next = &data.ships[(at + 1) % data.ships.len()];
        self.buy(&next.id);
    }

    /// Сумма действия отсеков. Отсек выше ранга текущего корабля не помещается — не действует.
    fn value(&self, data: &ShipData, pick: impl Fn(&Effect) -> Option<&Vec<u32>>) -> u32 {
        let rank = self.current(data).rank;
        data.compartments
            .iter()
            .filter(|c| c.rank <= rank)
            .filter_map(|c| {
                let values = c.effect.as_ref().and_then(&pick)?;
                Some(at(values, self.level(&c.id)))
            })
            .sum()
    }

    pub fn broadside(&self, data: &ShipData) -> u32 {
        self.value(data, |e| match e {
            Effect::Broadside { values } => Some(values),
            _ => None,
        })
    }

    pub fn ether_per_minute(&self, data: &ShipData) -> u32 {
        self.value(data, |e| match e {
            Effect::EtherPerMinute { values } => Some(values),
            _ => None,
        })
    }

    pub fn journals_per_hour(&self, data: &ShipData) -> u32 {
        self.value(data, |e| match e {
            Effect::JournalsPerHour { values } => Some(values),
            _ => None,
        })
    }

    pub fn supplies_per_hour(&self, data: &ShipData) -> u32 {
        self.value(data, |e| match e {
            Effect::SuppliesPerHour { values } => Some(values),
            _ => None,
        })
    }

    /// Шлюпок сверх базовых (отсек «Шлюпки»).
    pub fn extra_boats(&self, data: &ShipData) -> u32 {
        self.value(data, |e| match e {
            Effect::Boats { values } => Some(values),
            _ => None,
        })
    }

    /// Высшая редкость в Мастерской (индекс), `None` — Мастерская не построена.
    pub fn workshop_rarity(&self, data: &ShipData) -> Option<usize> {
        let v = self.value(data, |e| match e {
            Effect::Workshop { values } => Some(values),
            _ => None,
        });
        (v > 0).then(|| v as usize - 1)
    }

    pub fn free_hires(&self, data: &ShipData) -> u32 {
        self.value(data, |e| match e {
            Effect::FreeHires { values } => Some(values),
            _ => None,
        })
    }

    /// Усиление залпа от Штурманской рубки (доля: `0.12` = +12%).
    pub fn broadside_charge_pct(&self, data: &ShipData) -> f32 {
        self.value(data, |e| match e {
            Effect::BroadsideCharge { values } => Some(values),
            _ => None,
        }) as f32
            / 100.0
    }

    /// Лечение выживших после боя в Руинах и Дрейфе от Лазарета (доля: `0.15` = +15% HP).
    pub fn recovery_heal_pct(&self, data: &ShipData) -> f32 {
        self.value(data, |e| match e {
            Effect::RecoveryHeal { values } => Some(values),
            _ => None,
        }) as f32
            / 100.0
    }

    /// Бонус добычи серебра от Подзорной башни (доля: `0.20` = +20%).
    pub fn plunder_bonus_pct(&self, data: &ShipData) -> f32 {
        self.value(data, |e| match e {
            Effect::PlunderBonus { values } => Some(values),
            _ => None,
        }) as f32
            / 100.0
    }

    /// Уровень прокачки конкретного корабля (`1..=ship_level_cap`).
    pub fn ship_level(&self, id: &str) -> u32 {
        self.ship_levels.get(id).copied().unwrap_or(1).max(1)
    }

    /// Цена следующего уровня корабля `(серебро, доски, эфир)`, или `None` на потолке.
    pub fn ship_level_cost(&self, id: &str, data: &ShipData) -> Option<(u32, u32, u32)> {
        let def = data.ship(id)?;
        let cur = self.ship_level(id);
        if cur >= def.ship_level_cap {
            return None;
        }
        let next = cur + 1;
        let silver = 220 * next;
        let planks = 55 * next;
        let ether = if next >= 5 { 14 * next } else { 0 };
        Some((silver, planks, ether))
    }

    /// Прибавка к статам отряда от уровня корабля (`+0.5%` HP/ATK/DEF за каждый уровень выше 1).
    pub fn ship_level_boost(&self, id: &str) -> Boost {
        let extra = self.ship_level(id).saturating_sub(1) as f32 * 0.005;
        Boost {
            hp: extra,
            atk: extra,
            def: extra,
            spd: 0.0,
        }
    }

    /// Постоянный бонус коллекции флота — складывается со всех купленных кораблей в ангаре.
    pub fn collection_boost(&self, data: &ShipData) -> Boost {
        let mut total = Boost::default();
        for id in &self.owned {
            if let Some(def) = data.ship(id) {
                total.add(&def.collection);
            }
        }
        total
    }

    /// Итоговый бонус характеристик от корабля в бою: активный флагман + его уровень + коллекция флота.
    pub fn total_squad_boost(&self, data: &ShipData) -> Boost {
        let cur = self.current(data);
        let mut total = cur.bonus.boost;
        total.add(&self.ship_level_boost(&cur.id));
        total.add(&self.collection_boost(data));
        total
    }

    /// Итоговые боевые модификаторы от корабля и обвеса (включая UR-слот «Ядро» на UR-кораблях).
    pub fn total_mods(&self, data: &ShipData) -> battle_core::UnitMods {
        let cur = self.current(data);
        let mut mods = self.tuning.figurehead_mods();
        if cur.id == "phantom" {
            mods.crit_bonus += 0.10;
        }
        if cur.tier.is_ur() {
            mods.add(&self.tuning.core_mods());
        }
        mods
    }

    /// Итоговая сила залпа корабля с учётом отсеков (Пушки + Рубка), уровня корабля и уровня орудий.
    pub fn total_broadside(&self, data: &ShipData) -> f32 {
        let cur = self.current(data);
        let lvl_mult = 1.0 + 0.04 * self.ship_level(&cur.id).saturating_sub(1) as f32;
        let mult = cur.bonus.broadside
            * lvl_mult
            * (1.0 + self.broadside_charge_pct(data) + self.tuning.cannon_broadside_pct());
        self.broadside(data) as f32 * mult
    }

    pub fn capacity(&self, data: &ShipData) -> Capacity {
        let level = self.level("hold");
        match data.compartment("hold").and_then(|c| c.effect.as_ref()) {
            Some(Effect::Hold {
                silver,
                planks,
                ether,
            }) => Capacity {
                silver: at(silver, level),
                planks: at(planks, level),
                ether: at(ether, level),
            },
            _ => Capacity {
                silver: u32::MAX,
                planks: u32::MAX,
                ether: u32::MAX,
            },
        }
    }

    /// Почему нельзя улучшить отсек прямо сейчас (не считая ресурсов), или цена.
    pub fn next_step(&self, data: &ShipData, id: &str) -> Result<LevelCost, String> {
        let Some(compartment) = data.compartment(id) else {
            return Err("Нет такого отсека".into());
        };
        if compartment.effect.is_none() {
            return Err("Отсек появится в следующих обновлениях".into());
        }
        let current = self.current(data);
        if compartment.rank > current.rank {
            return Err(match data.ship_of_rank(compartment.rank) {
                Some(bigger) => format!(
                    "Нет места на «{}» — нужен корабль «{}»",
                    current.name, bigger.name
                ),
                None => format!("Нет места на «{}»", current.name),
            });
        }
        let to = self.level(id) + 1;
        if to > data.max_level {
            return Err("Максимальный уровень".into());
        }
        if to > current.max_level {
            return Err(format!(
                "Потолок «{}» — уровень {}: выше — на корабле крупнее (Верфь)",
                current.name, current.max_level
            ));
        }
        if let Some(build) = &self.build {
            let name = data.compartment(&build.id).map_or("", |c| c.name.as_str());
            return Err(format!("Слот стройки занят: {name}"));
        }
        data.cost(to).ok_or_else(|| "Нет цены уровня".into())
    }
}

/// Отсек, открытый в панели на корабле.
#[derive(Resource, Default)]
pub struct OpenCompartment(pub Option<String>);

#[derive(Component)]
struct BuildTimer;

/// Таймер стройки на комнате корабля: только время.
#[derive(Component)]
pub(crate) struct RoomTimer;

pub fn plugin(app: &mut App) {
    let data = ShipData::bundled();
    let mut ship = Ship::new(&data);
    let mut initial_open = OpenCompartment::default();
    if std::env::var_os("SKYBOUND_SCREENSHOT").is_some()
        && std::env::var("SKYBOUND_INSPECT").as_deref() == Ok("1")
    {
        if let Ok(sid) = std::env::var("SKYBOUND_SHIP")
            && data.ship(&sid).is_some()
        {
            if !ship.owns(&sid) {
                ship.owned.push(sid.clone());
            }
            ship.current = sid;
        }
        ship.levels.insert("cannon_deck".into(), 2);
        ship.levels.insert("hold".into(), 3);
        ship.levels.insert("tavern".into(), 2);
        initial_open.0 = Some("cannon_deck".into());
    }
    app.insert_resource(ship)
        .insert_resource(data)
        .insert_resource(initial_open)
        .insert_resource(ShipyardPick(
            if std::env::var_os("SKYBOUND_SCREENSHOT").is_some() {
                std::env::var("SKYBOUND_SHIP_PICK")
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0)
            } else {
                0
            },
        ))
        .insert_resource(ShipyardTab {
            tuning: matches!(std::env::var("SKYBOUND_MODAL").as_deref(), Ok("tuning")),
            slot: if std::env::var_os("SKYBOUND_SCREENSHOT").is_some() {
                std::env::var("SKYBOUND_TUNE_SLOT")
                    .ok()
                    .and_then(|v| v.parse::<u8>().ok())
                    .unwrap_or(0)
            } else {
                0
            },
            idx: if std::env::var_os("SKYBOUND_SCREENSHOT").is_some() {
                std::env::var("SKYBOUND_TUNE_IDX")
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0)
            } else {
                0
            },
        })
        .add_systems(Update, (tick_build, income, refresh_timer));
}

pub fn clock(seconds: f32) -> String {
    let s = seconds.ceil().max(0.0) as u32;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Стройка идёт всегда, даже во время боя.
fn tick_build(
    time: Res<Time>,
    data: Res<ShipData>,
    mut ship: ResMut<Ship>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(build) = &mut ship.build else {
        return;
    };
    build.left -= time.delta_secs();
    if build.left > 0.0 {
        return;
    }
    let Some((id, to)) = ship.finish_build() else {
        return;
    };
    let name = data.compartment(&id).map_or("", |c| c.name.as_str());
    toast.show(&format!("Готово: {name} — уровень {to}"));
    sfx.write(Sfx("done"));
    rebuild.0 = true;
}

/// Ветроловы копят эфир (собирается тапом), Тренировочная палуба — журналы (сразу в запас).
fn income(
    time: Res<Time>,
    data: Res<ShipData>,
    mut ship: ResMut<Ship>,
    mut profile: ResMut<Profile>,
) {
    let minutes = time.delta_secs() / 60.0;
    let cap = ship.capacity(&data).ether as f32;
    let ether = ship.ether_per_minute(&data) as f32;
    profile.ether_pending = (profile.ether_pending + ether * minutes).min(cap);
    ship.journals_pending += ship.journals_per_hour(&data) as f32 * minutes / 60.0;
    let whole = ship.journals_pending.floor();
    if whole >= 1.0 {
        ship.journals_pending -= whole;
        profile.journals += whole as u32;
    }
}

fn refresh_timer(
    ship: Res<Ship>,
    mut texts: Query<&mut Text, (With<BuildTimer>, Without<RoomTimer>)>,
    mut rooms: Query<&mut Text, With<RoomTimer>>,
) {
    let Some(build) = &ship.build else {
        return;
    };
    for mut text in &mut texts {
        text.0 = format!("Строится: осталось {}", clock(build.left));
    }
    for mut text in &mut rooms {
        text.0 = clock(build.left);
    }
}

/// Строка «что даёт отсек» на уровне `level`.
fn effect_line(effect: &Effect, level: u32) -> String {
    match effect {
        Effect::Broadside { values } => format!("Сила залпа в бою: {}", at(values, level)),
        Effect::Hold {
            silver,
            planks,
            ether,
        } => format!(
            "Вмещает:\nсеребро {}\nдоски {}\nэфир {}",
            at(silver, level),
            at(planks, level),
            at(ether, level)
        ),
        Effect::EtherPerMinute { values } => format!("Эфир: {} в минуту", at(values, level)),
        Effect::FreeHires { values } => {
            format!("Бесплатных наймов в день: {}", at(values, level))
        }
        Effect::SuppliesPerHour { values } => format!("Припасы: {} в час", at(values, level)),
        Effect::JournalsPerHour { values } => {
            format!("Судовые журналы: {} в час", at(values, level))
        }
        Effect::Boats { values } => {
            format!("Шлюпок для экспедиций: +{}", at(values, level))
        }
        Effect::Workshop { values } => {
            let name = ["обычное", "редкое", "эпическое"]
                .get(at(values, level).saturating_sub(1) as usize)
                .copied()
                .unwrap_or("обычное");
            format!("Ковка до: {name}")
        }
        Effect::BroadsideCharge { values } => format!("Мощь залпа: +{}%", at(values, level)),
        Effect::RecoveryHeal { values } => format!("Лечение после боя: +{}% здоровья", at(values, level)),
        Effect::PlunderBonus { values } => format!("Добыча серебра: +{}%", at(values, level)),
    }
}

/// Отсеки, присутствующие на текущем корабле (в порядке расположения комнат на разрезе).
pub fn ship_compartments<'a>(data: &'a ShipData, ship: &Ship) -> Vec<&'a Compartment> {
    let current = ship.current(data);
    let mut out: Vec<&'a Compartment> = Vec::new();
    for room in &current.rooms {
        if let Some(c) = data.compartment(&room.id)
            && !out.iter().any(|x| x.id == c.id)
        {
            out.push(c);
        }
    }
    if out.is_empty() {
        out.extend(data.compartments.iter());
    }
    out
}

/// Можно ли прямо сейчас построить или улучшить отсек (хватает ресурсов и стройка свободна).
pub fn can_afford_room(data: &ShipData, ship: &Ship, profile: &Profile, id: &str) -> bool {
    ship.next_step(data, id).is_ok_and(|c| {
        profile.silver >= c.silver && profile.planks >= c.planks && profile.ether >= c.ether
    })
}

/// Отсек по умолчанию при открытии осмотра корабля: первый доступный к улучшению,
/// иначе Пушечная палуба, иначе первый отсек на корабле.
pub fn default_compartment(data: &ShipData, ship: &Ship, profile: &Profile) -> Option<String> {
    let list = ship_compartments(data, ship);
    if let Some(c) = list.iter().find(|c| can_afford_room(data, ship, profile, &c.id)) {
        return Some(c.id.clone());
    }
    if let Some(c) = list.iter().find(|c| c.id == "cannon_deck") {
        return Some(c.id.clone());
    }
    list.first().map(|c| c.id.clone())
}

/// Постоянная витражная карточка-инспектор выбранного отсека внизу экрана осмотра (Вариант A).
/// Переключается одним тапом по комнатам на корабле или стрелками ‹ ›.
#[allow(clippy::too_many_arguments)]
pub fn inspector_card(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ShipData,
    ship: &Ship,
    profile: &Profile,
    id: &str,
    extra: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let Some(compartment) = data.compartment(id) else {
        return;
    };
    let list = ship_compartments(data, ship);
    let idx = list.iter().position(|c| c.id == id).unwrap_or(0);
    let prev_id = if list.len() > 1 {
        Some(list[(idx + list.len() - 1) % list.len()].id.clone())
    } else {
        None
    };
    let next_id = if list.len() > 1 {
        Some(list[(idx + 1) % list.len()].id.clone())
    } else {
        None
    };

    let current_ship = ship.current(data);
    let cramped = compartment.rank > current_ship.rank;
    let level = ship.level(id);
    let max_cap = data.max_level.min(current_ship.max_level);
    let step = ship.next_step(data, id);
    let building_here = ship.build.as_ref().is_some_and(|b| b.id == id);

    let mut card = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            right: px(10),
            bottom: px(94),
            padding: UiRect::axes(px(16), px(13)),
            flex_direction: FlexDirection::Column,
            row_gap: px(9),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(16)),
            ..default()
        },
        BackgroundGradient(vec![
            LinearGradient::to_bottom(vec![
                ColorStop::new(Color::srgba(0.08, 0.13, 0.24, 0.96), percent(0)),
                ColorStop::new(Color::srgba(0.04, 0.07, 0.14, 0.98), percent(100)),
            ])
            .into(),
        ]),
        BorderColor::all(style::GLASS_BORDER),
        BoxShadow::new(
            Color::srgba(0.0, 0.0, 0.0, 0.56),
            px(0),
            px(6),
            px(0),
            px(18),
        ),
    ));
    // Останавливаем всплытие клика, чтобы тап внутри карточки не закрывал инспектор.
    card.observe(|mut ev: On<PointerClick>| ev.propagate(false));
    card.with_children(|p| {
        // 1. Шапка: иконка отсека, название + уровень, и стрелки ‹ › для листания.
        p.spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            row.spawn(Node {
                column_gap: px(10),
                align_items: AlignItems::Center,
                flex_grow: 1.0,
                flex_shrink: 1.0,
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Node {
                        width: px(60),
                        height: px(46),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode::new(assets.load(compartment.icon.clone())),
                    Pickable::IGNORE,
                ));
                left.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: px(4),
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|title| {
                    title.spawn(heading(fonts, compartment.name.clone(), 19.0, GOLD));
                    let (badge_txt, badge_bg, badge_border, badge_fg) = if cramped {
                        (
                            "Нужен корабль крупнее".to_string(),
                            Color::srgba(0.28, 0.12, 0.14, 0.85),
                            LACKING.with_alpha(0.70),
                            Color::srgb(1.0, 0.72, 0.68),
                        )
                    } else if level == 0 {
                        (
                            "Не построен".to_string(),
                            Color::srgba(0.24, 0.18, 0.06, 0.85),
                            GOLD.with_alpha(0.70),
                            GOLD,
                        )
                    } else {
                        (
                            format!("Уровень {level}"),
                            Color::srgba(0.06, 0.20, 0.28, 0.88),
                            style::GLASS_CYAN.with_alpha(0.80),
                            Color::srgb(0.82, 0.96, 1.0),
                        )
                    };
                    style::tag(title, fonts, badge_txt, badge_bg, badge_border, badge_fg);
                });
            });

            row.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|controls| {
                if let (Some(pid), Some(nid)) = (prev_id, next_id) {
                    for (target, glyph) in [(pid, "‹"), (nid, "›")] {
                        let mut b = controls.spawn((
                            Node {
                                width: px(34),
                                height: px(34),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.06, 0.10, 0.19, 0.92)),
                            BorderColor::all(style::GLASS_BORDER),
                        ));
                        b.with_child(heading(fonts, glyph, 22.0, GOLD));
                        pressable(&mut b);
                        b.observe(
                            move |mut ev: On<PointerClick>,
                                  mut open: ResMut<OpenCompartment>,
                                  mut rebuild: ResMut<MenuRebuild>| {
                                ev.propagate(false);
                                open.0 = Some(target.clone());
                                rebuild.0 = true;
                            },
                        );
                    }
                }
                let mut close = controls.spawn((
                    Node {
                        width: px(34),
                        height: px(34),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.10, 0.19, 0.92)),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ));
                close.with_child(heading(fonts, "×", 19.0, PARCHMENT));
                pressable(&mut close);
                close.observe(
                    |mut ev: On<PointerClick>,
                     mut open: ResMut<OpenCompartment>,
                     mut rebuild: ResMut<MenuRebuild>| {
                        ev.propagate(false);
                        open.0 = None;
                        rebuild.0 = true;
                    },
                );
            });
        });

        // 2. Витражный блок характеристик: «Сейчас» и «Уровень N+1».
        if let Some(effect) = &compartment.effect {
            p.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(12), px(9)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.06, 0.13, 0.80)),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|card| {
                if level > 0 {
                    card.spawn(text(
                        fonts,
                        format!("Сейчас: {}", effect_line(effect, level)),
                        true,
                        14.0,
                        PARCHMENT,
                    ));
                }
                if !cramped && level < max_cap {
                    card.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|next_row| {
                        next_row.spawn((
                            Node {
                                width: px(15),
                                height: px(15),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            ImageNode::new(assets.load("ui/room_pin_upgrade.png")),
                            Pickable::IGNORE,
                        ));
                        next_row.spawn(text(
                            fonts,
                            format!("Уровень {}: {}", level + 1, effect_line(effect, level + 1)),
                            true,
                            14.0,
                            Color::srgb(0.46, 0.94, 0.60),
                        ));
                    });
                }
            });
        }

        if building_here {
            p.spawn((BuildTimer, text(fonts, "", true, 14.0, GOLD)));
        }

        // 3. Нижняя строка: стоимость слева и кнопка действия справа.
        p.spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|foot| {
            // Левая часть: цена или статус.
            foot.spawn(Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(12),
                row_gap: px(4),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|left| match &step {
                Ok(cost) if !building_here => {
                    let lack = |have: u32, need: u32| if have >= need { BRIGHT } else { LACKING };
                    let mut items = vec![
                        ("silver", cost.silver, lack(profile.silver, cost.silver)),
                        ("planks", cost.planks, lack(profile.planks, cost.planks)),
                    ];
                    if cost.ether > 0 {
                        items.push(("ether", cost.ether, lack(profile.ether, cost.ether)));
                    }
                    for (kind, n, color) in items {
                        left.spawn(Node {
                            column_gap: px(4),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|item| {
                            item.spawn(icon(assets, kind, 24.0));
                            item.spawn(heading(fonts, n.to_string(), 16.5, color));
                        });
                    }
                    if cost.seconds > 0.0 {
                        left.spawn(text(fonts, clock(cost.seconds), false, 13.0, MUTED));
                    }
                }
                Err(reason) if !building_here => {
                    left.spawn(text(
                        fonts,
                        reason.clone(),
                        true,
                        13.0,
                        if level >= max_cap && !cramped {
                            GOLD
                        } else {
                            MUTED
                        },
                    ));
                }
                _ => {}
            });

            // Правая часть: кнопки.
            foot.spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|buttons| {
                if id == "workshop" && level > 0 {
                    let mut craft = buttons.spawn((
                        Node {
                            height: px(44),
                            padding: UiRect::horizontal(px(14)),
                            column_gap: px(6),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Skin(Skins::Dark),
                    ));
                    craft.with_children(|b| {
                        b.spawn(icon(assets, "gear_weapon", 20.0));
                        b.spawn(heading(fonts, "Ковка", 15.0, GOLD));
                    });
                    pressable(&mut craft);
                    craft.observe(
                        |mut ev: On<PointerClick>,
                         mut open: ResMut<OpenCompartment>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            ev.propagate(false);
                            open.0 = Some(WORKSHOP_CRAFT.to_string());
                            rebuild.0 = true;
                        },
                    );
                }
                if compartment.opens.as_deref() == Some("tavern") && level > 0 {
                    action_button(
                        buttons,
                        fonts,
                        "В Таверну".into(),
                        true,
                        Skins::Dark,
                        Action::Open(Screen::Tavern),
                    );
                }
                if building_here {
                    let left = ship.build.as_ref().map_or(0.0, |b| b.left);
                    let price = speedup_price(data, left);
                    action_button(
                        buttons,
                        fonts,
                        format!("Ускорить ({price})"),
                        profile.doubloons >= price,
                        if profile.doubloons >= price {
                            Skins::Go
                        } else {
                            Skins::Off
                        },
                        Action::Speedup,
                    );
                } else if let Ok(cost) = &step {
                    let ready = profile.silver >= cost.silver
                        && profile.planks >= cost.planks
                        && profile.ether >= cost.ether;
                    let label = if level == 0 {
                        "Построить".to_string()
                    } else {
                        format!("Улучшить до уровня {}", level + 1)
                    };
                    action_button(
                        buttons,
                        fonts,
                        label,
                        ready,
                        if ready { Skins::Go } else { Skins::Off },
                        Action::Upgrade(id.to_string()),
                    );
                }
            });
        });

        extra(p);
    });
}

/// Сколько глав пройдено целиком: глава N пройдена, когда пройдены все её этапы (`N-…`).
pub fn chapters_done(stages: &[game_data::StageDef], cleared: usize) -> u32 {
    let mut done = 0;
    for n in 1.. {
        let prefix = format!("{n}-");
        let Some(last) = stages.iter().rposition(|s| s.id.starts_with(&prefix)) else {
            break;
        };
        if last >= cleared {
            break;
        }
        done = n;
    }
    done
}

/// Можно ли купить корабль: цена, не купленная ли уже, пройдена ли глава.
fn ship_offer(def: &ShipDef, ship: &Ship, chapters: u32) -> Result<(), String> {
    if ship.owns(&def.id) {
        return Err("уже ваш".into());
    }
    if def.after_chapter > chapters {
        return Err(format!("после главы {}", def.after_chapter));
    }
    Ok(())
}

/// Какой корабль листается на верфи (номер в `ShipData::ships`).
#[derive(Resource, Default)]
pub struct ShipyardPick(pub usize);

/// Вкладка Верфи: `tuning = false` — корабли, `tuning = true` — Кузница обвеса (выбранный слот и модуль).
#[derive(Resource, Default, Clone, Copy)]
pub struct ShipyardTab {
    pub tuning: bool,
    pub slot: u8,
    pub idx: usize,
}

/// Верфь: экран с каруселью кораблей и отдельной вкладкой «Обвес» (орудия, паруса, фигура).
#[allow(clippy::too_many_arguments)]
pub fn shipyard(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ShipData,
    ship: &Ship,
    profile: &Profile,
    chapters: u32,
    pick: usize,
    yard_tab: ShipyardTab,
) {
    let tuning_tab = yard_tab.tuning;
    let current = ship.current(data);
    let count = data.ships.len();
    let pick = pick % count;
    let def = &data.ships[pick];
    let mine = ship.owns(&def.id);
    let here = def.id == current.id;
    let offer = ship_offer(def, ship, chapters);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(56),
            left: px(0),
            width: percent(100),
            bottom: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        GlobalZIndex(10),
    ))
    .with_children(|p| {
        // Заголовок и крестик.
        p.spawn(Node {
            width: px(520),
            margin: UiRect::top(px(8)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn(Node {
                width: px(46),
                ..default()
            });
            row.spawn(heading(fonts, "Верфь", 28.0, BRIGHT));
            close_button(row, fonts);
        });
        // Переключатель «Корабли | Обвес» прямо под заголовком.
        p.spawn((
            Node {
                width: px(320),
                height: px(38),
                margin: UiRect::top(px(6)),
                padding: UiRect::all(px(3)),
                column_gap: px(4),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(crate::style::GLASS_BG),
            BorderColor::all(crate::style::GLASS_BORDER),
        ))
        .with_children(|bar| {
            for (is_t, label) in [(false, "Корабли"), (true, "Обвес корабля")] {
                let active = is_t == tuning_tab;
                let mut b = bar.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: percent(100),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(if active { Skins::TabOn } else { Skins::TabOff }),
                ));
                b.with_child(heading(
                    fonts,
                    label,
                    13.5,
                    if active { Color::WHITE } else { PARCHMENT },
                ));
                pressable(&mut b);
                b.observe(
                    move |_: On<PointerClick>,
                          mut tab: ResMut<ShipyardTab>,
                          mut rebuild: ResMut<MenuRebuild>| {
                        if tab.tuning != is_t {
                            tab.tuning = is_t;
                            rebuild.0 = true;
                        }
                    },
                );
            }
        });
        if tuning_tab {
            shipyard_tuning_panel(p, assets, fonts, &ship.tuning, profile, current, yard_tab);
            return;
        }
        // Плашка постоянной коллекции флота (иконки + проценты, минимум текста).
        let coll = ship.collection_boost(data);
        p.spawn((
            Node {
                margin: UiRect::top(px(6)),
                padding: UiRect::axes(px(12), px(4)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(style::GLASS_SUB),
            BorderColor::all(style::GLASS_BORDER_SOFT),
        ))
        .with_children(|bar| {
            bar.spawn(heading(
                fonts,
                format!("Флот {}/{}", ship.owned.len(), count),
                12.5,
                GOLD,
            ));
            boost_stat_chips(bar, assets, fonts, coll, 12.0, Color::srgb(0.56, 0.96, 0.68));
        });

        // Ранг + Имя + Уровень корабля и точки карусели.
        let ship_lvl = ship.ship_level(&def.id);
        p.spawn(Node {
            margin: UiRect::top(px(6)),
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|hdr| {
            ship_rank_badge(hdr, fonts, def.tier, 12.5);
            hdr.spawn(heading(fonts, format!("«{}»", def.name), 26.0, Color::WHITE));
            if mine {
                style::tag(
                    hdr,
                    fonts,
                    format!("Уровень {ship_lvl}/{}", def.ship_level_cap),
                    style::GLASS_SUB,
                    style::GLASS_BORDER,
                    BRIGHT,
                );
            }
        });
        p.spawn(Node {
            column_gap: px(8),
            margin: UiRect::top(px(5)),
            ..default()
        })
        .with_children(|dots| {
            for (k, other) in data.ships.iter().enumerate() {
                let color = if k == pick {
                    GOLD
                } else if other.id == current.id {
                    PARCHMENT
                } else if ship.owns(&other.id) {
                    Color::srgba(0.46, 0.90, 0.62, 0.72)
                } else {
                    Color::srgba(1.0, 1.0, 1.0, 0.30)
                };
                dots.spawn((
                    Node {
                        width: px(if k == pick { 12.0 } else { 8.0 }),
                        height: px(if k == pick { 12.0 } else { 8.0 }),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(color),
                ));
            }
        });
        // Корабль на небе; закрытый — тёмным силуэтом. Свайп влево-вправо листает.
        let mut stage = p.spawn(Node {
            width: percent(100),
            flex_grow: 1.0,
            ..default()
        });
        stage.with_children(|st| {
            st.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(55),
                    top: px(-24),
                    width: px(430),
                    height: px(430),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|deck| {
                let tint = if mine || offer.is_ok() {
                    Color::WHITE
                } else {
                    Color::srgba(0.30, 0.30, 0.40, 0.95)
                };
                deck.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    ImageNode {
                        color: tint,
                        ..ImageNode::new(assets.load(def.exterior()))
                    },
                    Pickable::IGNORE,
                ));
                if tint == Color::WHITE && !def.propellers.is_empty() {
                    crate::menu::propellers(deck, assets, def);
                }
            });
            for (left, step, glyph) in [(true, count - 1, "‹"), (false, 1, "›")] {
                let mut arrow = st.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(155),
                        left: if left { px(10) } else { auto() },
                        right: if left { auto() } else { px(10) },
                        width: px(52),
                        height: px(60),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Skins::Dark),
                ));
                arrow.with_child(heading(fonts, glyph, 38.0, PARCHMENT));
                pressable(&mut arrow);
                arrow.observe(
                    move |_: On<PointerClick>,
                          mut pick: ResMut<ShipyardPick>,
                          mut rebuild: ResMut<MenuRebuild>| {
                        pick.0 = (pick.0 + step) % count;
                        rebuild.0 = true;
                    },
                );
            }
        });
        stage.observe(
            move |drag: On<PointerDragEnd>,
                  mut pick: ResMut<ShipyardPick>,
                  mut rebuild: ResMut<MenuRebuild>| {
                let dx = drag.distance.x;
                if dx.abs() > 50.0 {
                    let step = if dx < 0.0 { 1 } else { count - 1 };
                    pick.0 = (pick.0 + step) % count;
                    rebuild.0 = true;
                }
            },
        );
        // Минималистичная карточка корабля: иконки статов, компактные теги, кнопки.
        let mut active_boost = def.bonus.boost;
        if mine {
            active_boost.add(&ship.ship_level_boost(&def.id));
        }
        let lvl_broadside = def.bonus.broadside
            * (1.0 + 0.04 * if mine { ship_lvl.saturating_sub(1) } else { 0 } as f32);
        let rooms_count = def
            .rooms
            .iter()
            .filter(|r| data.compartment(&r.id).is_some_and(|c| c.rank <= def.rank))
            .count();

        p.spawn((
            Node {
                width: px(520),
                margin: UiRect::bottom(px(14)),
                padding: UiRect::axes(px(18), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundColor(style::GLASS_BG),
            BorderColor::all(if def.tier.is_ur() {
                style::RANK_UR_BORDER
            } else {
                style::GLASS_BORDER
            }),
        ))
        .with_children(|card| {
            // Строка 1: специализация + иконки активных боевых статов.
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|top| {
                top.spawn(heading(fonts, def.bonus.title.clone(), 16.0, GOLD));
                top.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|tags| {
                    if def.tier.is_ur() {
                        tags.spawn(icon(assets, "tuning_core", 28.0));
                    }
                    style::tag(
                        tags,
                        fonts,
                        format!("Отсеки {rooms_count}"),
                        style::GLASS_SUB,
                        style::GLASS_BORDER_SOFT,
                        PARCHMENT,
                    );
                    style::tag(
                        tags,
                        fonts,
                        format!("До уровня {}", def.max_level),
                        style::GLASS_SUB,
                        style::GLASS_BORDER_SOFT,
                        PARCHMENT,
                    );
                });
            });

            // Строка 2: иконки статов, множитель залпа и бонус серебра.
            card.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(7)),
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(12),
                    row_gap: px(4),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|row| {
                boost_stat_chips(row, assets, fonts, active_boost, 14.0, Color::WHITE);
                if (lvl_broadside - 1.0).abs() > 0.01 {
                    row.spawn(Node {
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(icon(assets, "tuning_cannon_heavy", 17.0));
                        c.spawn(heading(
                            fonts,
                            format!("×{:.2}", lvl_broadside),
                            13.5,
                            style::GLASS_CYAN,
                        ));
                    });
                }
                if def.id == "phantom" {
                    style::tag(
                        row,
                        fonts,
                        "Крит +10%",
                        Color::srgba(0.24, 0.12, 0.36, 0.88),
                        Color::srgba(0.78, 0.48, 0.98, 0.9),
                        Color::srgb(0.92, 0.80, 1.0),
                    );
                }
                if def.bonus.silver > 0.0 {
                    row.spawn(Node {
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(icon(assets, "silver", 16.0));
                        c.spawn(heading(
                            fonts,
                            format!("+{}%", (def.bonus.silver * 100.0).round() as u32),
                            13.5,
                            GOLD,
                        ));
                    });
                }
            });

            // Строка 3: Залп + бонус в коллекцию флота (компактно).
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|meta| {
                meta.spawn(text(
                    fonts,
                    broadside_desc(&def.id),
                    false,
                    12.0,
                    style::GLASS_CYAN,
                ));
                meta.spawn(Node {
                    column_gap: px(5),
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_children(|col_box| {
                    col_box.spawn(text(fonts, "Флот:", false, 11.5, style::TEXT_DIM));
                    boost_stat_chips(
                        col_box,
                        assets,
                        fonts,
                        def.collection,
                        11.5,
                        Color::srgb(0.56, 0.96, 0.68),
                    );
                });
            });

            // Строка 4: Действия — Купить (с подтверждением) / Выбрать + Улучшить уровень корабля.
            if mine {
                let next_cost = ship.ship_level_cost(&def.id, data);
                card.spawn(Node {
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|btns| {
                    if !here {
                        let bid = def.id.clone();
                        let mut board_btn = btns.spawn((
                            Node {
                                width: px(136),
                                height: px(56),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                flex_shrink: 0.0,
                                ..default()
                            },
                            Skin(Skins::Dark),
                        ));
                        board_btn.with_child(heading(fonts, "Выбрать", 17.0, BRIGHT));
                        pressable(&mut board_btn);
                        board_btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(act, Action::Board(bid.clone()));
                        });
                    }

                    if let Some((s, pl, eth)) = next_cost {
                        let can_up = profile.silver >= s && profile.planks >= pl && profile.ether >= eth;
                        let mut up_costs: Vec<(&str, u32)> = vec![("silver", s), ("planks", pl)];
                        if eth > 0 {
                            up_costs.push(("ether", eth));
                        }
                        let uid = def.id.clone();
                        let mut up_btn = btns.spawn((
                            Node {
                                flex_grow: 1.0,
                                height: px(56),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                row_gap: px(2),
                                ..default()
                            },
                            Skin(if can_up { Skins::Go } else { Skins::Off }),
                        ));
                        up_btn.with_children(|b| {
                            b.spawn(heading(
                                fonts,
                                format!("Улучшить до уровня {}", ship_lvl + 1),
                                15.5,
                                Color::WHITE,
                            ));
                            style::costs(
                                b,
                                assets,
                                fonts,
                                &up_costs,
                                12.5,
                                if can_up { BRIGHT } else { style::COST_RED },
                            );
                        });
                        if can_up {
                            pressable(&mut up_btn);
                            up_btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached_with(
                                    act,
                                    Action::LevelUpShip(uid.clone()),
                                );
                            });
                        }
                    } else {
                        let mut maxed = btns.spawn((
                            Node {
                                flex_grow: 1.0,
                                height: px(56),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Skin(Skins::Off),
                        ));
                        maxed.with_child(heading(fonts, "Максимальный уровень", 15.5, GOLD));
                    }
                });
            } else {
                let mut costs: Vec<(&'static str, u32)> = Vec::new();
                let affordable = match (&def.price, def.doubloons) {
                    (Some(c), _) => {
                        if c.silver > 0 {
                            costs.push(("silver", c.silver));
                        }
                        if c.planks > 0 {
                            costs.push(("planks", c.planks));
                        }
                        if c.ether > 0 {
                            costs.push(("ether", c.ether));
                        }
                        if c.storm_cores > 0 {
                            costs.push(("storm_cores", c.storm_cores));
                        }
                        profile.silver >= c.silver
                            && profile.planks >= c.planks
                            && profile.ether >= c.ether
                            && profile.storm_cores >= c.storm_cores
                    }
                    (None, Some(d)) => {
                        costs.push(("doubloons", d));
                        profile.doubloons >= d
                    }
                    (None, None) => true,
                };
                let ready = offer.is_ok() && affordable;
                let mut button = card.spawn((
                    Node {
                        height: px(56),
                        padding: UiRect::axes(px(12), px(4)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        row_gap: px(2),
                        ..default()
                    },
                    Skin(if ready { Skins::Go } else { Skins::Off }),
                ));
                button.with_children(|b| match &offer {
                    Err(why) => {
                        b.spawn(Node {
                            column_gap: px(6),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(icon(assets, "lock", 18.0));
                            r.spawn(heading(fonts, why.clone(), 16.0, PARCHMENT));
                        });
                    }
                    Ok(()) => {
                        b.spawn(heading(fonts, "Купить", 17.0, Color::WHITE));
                        style::costs(
                            b,
                            assets,
                            fonts,
                            &costs,
                            12.5,
                            if affordable { BRIGHT } else { style::COST_RED },
                        );
                    }
                });
                if ready {
                    let ship_id = def.id.clone();
                    let ship_name = format!("«{}» ({})", def.name, def.tier.label());
                    let ship_img = def.exterior();
                    let confirm_costs = costs.clone();
                    pressable(&mut button);
                    button.observe(
                        move |_: On<PointerClick>,
                              mut pending: ResMut<crate::confirm::PendingPurchase>| {
                            pending.ask(crate::confirm::PurchasePrompt {
                                title: ship_name.clone(),
                                preview: crate::confirm::Preview::Image(ship_img.clone()),
                                qty: None,
                                costs: confirm_costs.clone(),
                                confirm_label: "Купить",
                                action: crate::confirm::PurchaseAction::ShipBuy(ship_id.clone()),
                            });
                        },
                    );
                }
            }
        });
    });
}

fn ship_rank_badge(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    tier: ShipRank,
    size: f32,
) {
    let (bg, border, fg) = tier.colors();
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(7), px(2)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            Pickable::IGNORE,
        ))
        .with_child(heading(fonts, tier.label(), size, fg));
}

/// Иконки бонусов статов корабля (`[❤]+10%  [⚔]+14%  [🛡]+10%  [👢]+6%`).
fn boost_stat_chips(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    b: Boost,
    font_size: f32,
    color: Color,
) {
    let pct = |k: f32| (k * 100.0).round() as i32;
    for (ico, val) in [
        ("hp", pct(b.hp)),
        ("atk", pct(b.atk)),
        ("def", pct(b.def)),
        ("spd", pct(b.spd)),
    ] {
        if val == 0 {
            continue;
        }
        row.spawn(Node {
            column_gap: px(3),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|c| {
            c.spawn((
                Node {
                    width: px(font_size + 2.0),
                    height: px(font_size + 2.0),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/stat_{ico}.png"))),
                Pickable::IGNORE,
            ));
            c.spawn(heading(fonts, format!("+{val}%"), font_size, color));
        });
    }
}

/// Крестик панели: закрыть отсек или верфь.
fn close_button(row: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let mut close = row.spawn((
        Node {
            width: px(46),
            height: px(40),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Skins::Dark),
    ));
    close.with_child(heading(fonts, "×", 22.0, PARCHMENT));
    pressable(&mut close);
    close.observe(
        |_: On<PointerClick>,
         mut open: ResMut<OpenCompartment>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = None;
            rebuild.0 = true;
        },
    );
}

/// Особый id в `OpenCompartment`: открыта верфь, а не отсек.
pub const SHIPYARD: &str = "shipyard";
/// Особый id в `OpenCompartment`: открыто модальное окно ковки Мастерской.
pub const WORKSHOP_CRAFT: &str = "workshop_craft";

pub fn speedup_price(data: &ShipData, left: f32) -> u32 {
    (left / 60.0).ceil().max(1.0) as u32 * data.speedup_doubloons_per_minute
}

#[derive(Clone)]
pub(crate) enum Action {
    Upgrade(String),
    Speedup,
    Open(Screen),
    Buy(String),
    Board(String),
    LevelUpShip(String),
    Tune(u8, usize),
    TuneUpgrade(u8, usize),
}

fn action_button(
    buttons: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: String,
    ready: bool,
    skin: Skins,
    action: Action,
) {
    let mut button = buttons.spawn((
        Node {
            height: px(44),
            padding: UiRect::horizontal(px(16)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(skin),
    ));
    button.with_child(heading(
        fonts,
        title,
        15.0,
        if ready { Color::WHITE } else { style::TEXT_DIM },
    ));
    pressable(&mut button);
    button.observe(
        move |_: On<PointerClick>,
              mut commands: Commands,
              data: Res<ShipData>,
              ship: Res<Ship>,
              profile: Res<Profile>,
              mut pending: ResMut<crate::confirm::PendingPurchase>| {
            if matches!(action, Action::Speedup)
                && let Some(build) = &ship.build
            {
                let price = speedup_price(&data, build.left);
                if profile.doubloons >= price {
                    pending.ask(crate::confirm::PurchasePrompt {
                        title: "Ускорить стройку?".into(),
                        preview: crate::confirm::Preview::Icon("doubloons"),
                        qty: None,
                        costs: vec![("doubloons", price)],
                        confirm_label: "Ускорить",
                        action: crate::confirm::PurchaseAction::ShipSpeedup,
                    });
                    return;
                }
            }
            commands.run_system_cached_with(act, action.clone());
        },
    );
}

/// Нажатие в панели отсека: начать стройку, ускорить или открыть экран.
#[allow(clippy::too_many_arguments)]
pub(crate) fn act(
    In(action): In<Action>,
    data: Res<ShipData>,
    mut ship: ResMut<Ship>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
    progress: Res<Progress>,
    screen: Res<crate::battle_screen::BattleScreen>,
) {
    match action {
        Action::Upgrade(id) => match ship.next_step(&data, &id) {
            Err(reason) => toast.show(&reason),
            Ok(cost) => {
                if profile.silver < cost.silver
                    || profile.planks < cost.planks
                    || profile.ether < cost.ether
                {
                    toast.show("Не хватает ресурсов");
                    return;
                }
                profile.silver -= cost.silver;
                profile.planks -= cost.planks;
                profile.ether -= cost.ether;
                // Мгновенное улучшение без часов ожидания.
                ship.levels.insert(id, cost.level);
                sfx.write(Sfx("hammer"));
                deeds.write(Deed("build"));
                rebuild.0 = true;
            }
        },
        Action::Speedup => {
            let Some(build) = &mut ship.build else {
                return;
            };
            let price = speedup_price(&data, build.left);
            if profile.doubloons < price {
                toast.show(&format!("Не хватает дублонов: нужно {price}"));
                return;
            }
            profile.doubloons -= price;
            build.left = 0.0;
        }
        Action::Open(screen) => next.set(screen),
        Action::Board(id) => {
            ship.board(&id);
            sfx.write(Sfx("click"));
            rebuild.0 = true;
        }
        Action::LevelUpShip(id) => {
            if !ship.owns(&id) {
                return;
            }
            let Some((silver, planks, ether)) = ship.ship_level_cost(&id, &data) else {
                return;
            };
            if profile.silver < silver || profile.planks < planks || profile.ether < ether {
                toast.show("Не хватает ресурсов");
                return;
            }
            profile.silver -= silver;
            profile.planks -= planks;
            profile.ether -= ether;
            let next_lvl = ship.ship_level(&id) + 1;
            ship.ship_levels.insert(id, next_lvl);
            sfx.write(Sfx("levelup"));
            deeds.write(Deed("build"));
            rebuild.0 = true;
        }
        Action::Buy(id) => {
            let Some(def) = data.ship(&id) else {
                return;
            };
            let chapters = chapters_done(&screen.data.stages, progress.cleared);
            if let Err(why) = ship_offer(def, &ship, chapters) {
                toast.show(&format!("«{}»: {why}", def.name));
                return;
            }
            match (&def.price, def.doubloons) {
                (Some(c), _) => {
                    if profile.silver < c.silver
                        || profile.planks < c.planks
                        || profile.ether < c.ether
                        || profile.storm_cores < c.storm_cores
                    {
                        toast.show("Не хватает ресурсов");
                        return;
                    }
                    profile.silver -= c.silver;
                    profile.planks -= c.planks;
                    profile.ether -= c.ether;
                    profile.storm_cores -= c.storm_cores;
                }
                (None, Some(d)) => {
                    if profile.doubloons < d {
                        toast.show(&format!("Не хватает дублонов: нужно {d}"));
                        return;
                    }
                    profile.doubloons -= d;
                }
                (None, None) => {}
            }
            ship.buy(&id);
            toast.show(&format!("Новый корабль: «{}»!", def.name));
            sfx.write(Sfx("ssr"));
            rebuild.0 = true;
        }
        Action::Tune(slot, idx) => {
            let opts: &[TuningOpt; 4] = tuning_opts(slot);
            let next = idx % opts.len();
            let opt = &opts[next];
            if !ship.tuning.is_unlocked(next, opt.key) {
                if profile.silver < opt.silver
                    || profile.planks < opt.planks
                    || profile.ether < opt.ether
                {
                    toast.show("Не хватает ресурсов");
                    return;
                }
                profile.silver -= opt.silver;
                profile.planks -= opt.planks;
                profile.ether -= opt.ether;
                ship.tuning.unlocked.push(opt.key.to_string());
                ship.tuning.module_levels.entry(opt.key.to_string()).or_insert(1);
                sfx.write(Sfx("hammer"));
            } else {
                sfx.write(Sfx("click"));
            }
            match slot {
                0 => ship.tuning.cannon = next,
                1 => ship.tuning.sail = next,
                2 => ship.tuning.figurehead = next,
                _ => ship.tuning.core = next,
            }
            rebuild.0 = true;
        }
        Action::TuneUpgrade(slot, idx) => {
            let opts: &[TuningOpt; 4] = tuning_opts(slot);
            let next = idx % opts.len();
            let opt = &opts[next];
            if next == 0 || !ship.tuning.is_unlocked(next, opt.key) {
                return;
            }
            let cur_lvl = ship.tuning.module_level(opt.key);
            if cur_lvl >= MAX_MODULE_LEVEL {
                return;
            }
            let (silver, details, ether) = ShipTuning::upgrade_cost(cur_lvl);
            if profile.silver < silver || profile.details < details || profile.ether < ether {
                toast.show("Не хватает ресурсов");
                return;
            }
            profile.silver -= silver;
            profile.details -= details;
            profile.ether -= ether;
            ship.tuning.module_levels.insert(opt.key.to_string(), cur_lvl + 1);
            sfx.write(Sfx("levelup"));
            rebuild.0 = true;
        }
    }
}

fn tuning_opts(slot: u8) -> &'static [TuningOpt; 4] {
    match slot {
        0 => &CANNON_OPTS,
        1 => &SAIL_OPTS,
        2 => &FIG_OPTS,
        _ => &CORE_OPTS,
    }
}

pub fn broadside_kind_for(ship_id: &str) -> battle_core::BroadsideKind {
    match ship_id {
        "lastochka" => battle_core::BroadsideKind::GrapeshotHaste,
        "petrel" | "phantom" => battle_core::BroadsideKind::StormShock,
        "leviathan" => battle_core::BroadsideKind::IronRamShield,
        "falcon" | "stormlord" => battle_core::BroadsideKind::AetherBeamWind,
        _ => battle_core::BroadsideKind::GrapeshotHaste,
    }
}

pub fn broadside_desc(ship_id: &str) -> &'static str {
    match ship_id {
        "lastochka" => "Картечь + ускорение 15%",
        "petrel" => "Молния + отброс и разрыв брони",
        "leviathan" => "Таран и щит 15% здоровья отряду",
        "falcon" => "Эфирный луч, ветер и +15 энергии",
        "phantom" => "Теневой залп + пробой брони",
        "stormlord" => "Грозовой шквал ×1.75 + энергия",
        _ => "Залп по всем врагам",
    }
}

/// Иконка модуля обвеса (`ui/icon_<id>.png`).
fn tuning_icon_id(slot: u8, idx: usize) -> &'static str {
    match (slot, idx) {
        (0, 0) => "tuning_cannon_heavy",
        (0, 1) => "tuning_cannon_fire",
        (0, 2) => "tuning_cannon_storm",
        (0, _) => "tuning_cannon_heavy",
        (1, 0 | 1) => "tuning_sail_storm",
        (1, _) => "tuning_sail_gold",
        (2, _) => "tuning_figurehead",
        _ => "tuning_core",
    }
}

fn tuning_stat_lines(slot: u8, idx: usize, level: u32) -> Vec<String> {
    let k = ShipTuning::level_scale(level);
    let pct = |base: f32| (base * k * 100.0).round() as u32;
    match (slot, idx) {
        (0, 0) => vec!["Базовый залп".into()],
        (0, 1) => {
            let b = 6 * level.saturating_sub(1);
            let mut out = vec!["Ожог на 2 хода".into()];
            if b > 0 {
                out.push(format!("Урон залпа +{b}%"));
            }
            out
        }
        (0, 2) => vec![format!("Урон залпа +{}%", 15 + 6 * level.saturating_sub(1))],
        (0, _) => {
            let b = 6 * level.saturating_sub(1);
            let mut out = vec!["+10 энергии при залпе".into()];
            if b > 0 {
                out.push(format!("Урон залпа +{b}%"));
            }
            out
        }
        (1, 0) => vec!["Базовый ход".into()],
        (1, 1) => vec![format!("Скорость +{}%", pct(0.06))],
        (1, 2) => vec![format!("Здоровье +{}%", pct(0.08))],
        (1, _) => vec![format!("Атака +{}%", pct(0.08))],
        (2, 0) => vec!["Без бонуса".into()],
        (2, 1) => vec![format!("Стартовый щит +{}%", pct(0.10))],
        (2, 2) => vec![format!("Критический урон +{}%", pct(0.15))],
        (2, _) => vec![format!("Серебро +{}%", pct(0.15))],
        (_, 0) => vec!["Слот UR-корабля".into()],
        (_, 1) => vec![format!("Стартовая энергия +{}", (16.0 * k).round() as u32)],
        (_, 2) => vec![format!("Стартовый щит +{}%", pct(0.12))],
        (_, _) => vec![
            format!("Критический урон +{}%", pct(0.12)),
            format!("−{}% получаемого урона", pct(0.06)),
        ],
    }
}

fn tuning_tier(idx: usize) -> crate::style::CardTier {
    match idx {
        0 => crate::style::CardTier::Common,
        1 => crate::style::CardTier::Rare,
        2 => crate::style::CardTier::Epic,
        _ => crate::style::CardTier::Legendary,
    }
}

fn shipyard_tuning_panel(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tuning: &ShipTuning,
    profile: &Profile,
    current: &ShipDef,
    yard_tab: ShipyardTab,
) {
    let slot = yard_tab.slot.min(3);
    let opts: &[TuningOpt; 4] = tuning_opts(slot);
    let equipped_idx = match slot {
        0 => tuning.cannon,
        1 => tuning.sail,
        2 => tuning.figurehead,
        _ => tuning.core,
    };
    let is_ur_slot = slot == 3;
    let slot_locked = is_ur_slot && !current.tier.is_ur();
    let sel_idx = yard_tab.idx.min(opts.len() - 1);
    let sel = &opts[sel_idx];
    let sel_active = sel_idx == equipped_idx;
    let sel_open = tuning.is_unlocked(sel_idx, sel.key);
    let sel_lvl = tuning.module_level(sel.key);
    let sel_can_buy = !slot_locked
        && (sel_open
            || (profile.silver >= sel.silver
                && profile.planks >= sel.planks
                && profile.ether >= sel.ether));
    let mut sel_costs: Vec<(&str, u32)> = Vec::new();
    if sel.silver > 0 {
        sel_costs.push(("silver", sel.silver));
    }
    if sel.planks > 0 {
        sel_costs.push(("planks", sel.planks));
    }
    if sel.ether > 0 {
        sel_costs.push(("ether", sel.ether));
    }

    p.spawn((
        Node {
            width: px(516),
            flex_grow: 1.0,
            min_height: px(0),
            margin: UiRect::axes(px(0), px(10)),
            padding: UiRect::axes(px(12), px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        BackgroundColor(crate::style::GLASS_BG),
        BorderColor::all(crate::style::GLASS_BORDER),
        crate::style::UiPopIn::modal(),
    ))
    .with_children(|panel| {
        // 1. ВЕРХНЯЯ СЦЕНА КУЗНИЦЫ ВЕРФИ (выбранный модуль + уровень + улучшение)
        panel
            .spawn((
                Node {
                    width: percent(100),
                    height: px(236),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(12)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                ImageNode {
                    image: assets.load("ui/banner_shipyard_tuning.jpg"),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                BorderColor::all(if is_ur_slot {
                    style::RANK_UR_BORDER
                } else if sel_active {
                    Color::srgb(0.36, 0.88, 0.58)
                } else {
                    GOLD.with_alpha(0.75)
                }),
            ))
            .with_children(|stage| {
                // Имя флагмана и ранг в левом верхнем углу
                stage
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            top: px(8),
                            left: px(10),
                            padding: UiRect::axes(px(8), px(3)),
                            column_gap: px(6),
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.06, 0.12, 0.82)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|h| {
                        ship_rank_badge(h, fonts, current.tier, 9.5);
                        h.spawn(heading(fonts, format!("«{}»", current.name), 12.5, GOLD));
                    });

                // Парящий над пьедесталом крупный арт выбранного модуля!
                stage.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(84),
                        top: px(54),
                        width: px(112),
                        height: px(112),
                        ..default()
                    },
                    ImageNode::new(
                        assets.load(format!("ui/icon_{}.png", tuning_icon_id(slot, sel_idx))),
                    ),
                    crate::style::UiFloat::new(0.4, 4.5),
                    Pickable::IGNORE,
                ));

                // Правая колонка предпросмотра: имя, уровень, эффект и кнопки.
                stage
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(236),
                        right: px(12),
                        top: px(16),
                        bottom: px(12),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        row_gap: px(6),
                        ..default()
                    })
                    .with_children(|info| {
                        info.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            ..default()
                        })
                        .with_children(|txt| {
                            txt.spawn(Node {
                                column_gap: px(6),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|title_row| {
                                title_row.spawn((
                                    Text::new(sel.name),
                                    fonts.display(17.0),
                                    TextColor(GOLD),
                                    TextShadow {
                                        offset: Vec2::new(0.0, 2.0),
                                        color: Color::srgba(0.0, 0.0, 0.0, 0.90),
                                    },
                                ));
                                if sel_idx > 0 && sel_open {
                                    style::tag(
                                        title_row,
                                        fonts,
                                        format!("Уровень {sel_lvl}/{MAX_MODULE_LEVEL}"),
                                        style::GLASS_SUB,
                                        style::GLASS_BORDER,
                                        BRIGHT,
                                    );
                                }
                            });
                            for line in tuning_stat_lines(slot, sel_idx, sel_lvl) {
                                txt.spawn(heading(
                                    fonts,
                                    line,
                                    13.5,
                                    Color::srgb(0.60, 0.96, 0.72),
                                ));
                            }
                        });

                        // Кнопки действия: Замок UR / Купить / Надеть + Улучшить (+1)
                        info.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            ..default()
                        })
                        .with_children(|acts| {
                            if slot_locked {
                                style::tag(
                                    acts,
                                    fonts,
                                    "Нужен UR-корабль",
                                    Color::srgba(0.42, 0.10, 0.14, 0.92),
                                    style::RANK_UR_BORDER,
                                    Color::WHITE,
                                );
                            } else if !sel_open {
                                let mut b = acts.spawn((
                                    Node {
                                        height: px(38),
                                        padding: UiRect::horizontal(px(8)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    Skin(if sel_can_buy { Skins::Go } else { Skins::Off }),
                                ));
                                b.with_children(|c| {
                                    crate::style::costs(
                                        c,
                                        assets,
                                        fonts,
                                        &sel_costs,
                                        12.0,
                                        if sel_can_buy {
                                            Color::WHITE
                                        } else {
                                            crate::style::COST_RED
                                        },
                                    );
                                });
                                if sel_can_buy {
                                    let tune_name = sel.name.to_string();
                                    let tune_icon = tuning_icon_id(slot, sel_idx);
                                    let tune_costs = sel_costs.clone();
                                    pressable(&mut b);
                                    b.observe(
                                        move |_: On<PointerClick>,
                                              mut pending: ResMut<crate::confirm::PendingPurchase>| {
                                            pending.ask(crate::confirm::PurchasePrompt {
                                                title: tune_name.clone(),
                                                preview: crate::confirm::Preview::Icon(tune_icon),
                                                qty: None,
                                                costs: tune_costs.clone(),
                                                confirm_label: "Купить",
                                                action: crate::confirm::PurchaseAction::ShipTune {
                                                    slot,
                                                    idx: sel_idx,
                                                },
                                            });
                                        },
                                    );
                                }
                            } else {
                                // Строка статуса/надевания + кнопка прокачки модуля (+1)
                                if !sel_active {
                                    let mut b = crate::style::action_button(
                                        acts,
                                        fonts,
                                        "Надеть",
                                        Skins::Go,
                                        34.0,
                                        13.5,
                                    );
                                    pressable(&mut b);
                                    b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                        commands.run_system_cached_with(
                                            act,
                                            Action::Tune(slot, sel_idx),
                                        );
                                    });
                                } else {
                                    crate::style::tag(
                                        acts,
                                        fonts,
                                        "Надето",
                                        Color::srgba(0.16, 0.48, 0.30, 0.92),
                                        Color::srgb(0.36, 0.88, 0.56),
                                        Color::WHITE,
                                    );
                                }

                                if sel_idx > 0 && sel_lvl < MAX_MODULE_LEVEL {
                                    let (s, d, e) = ShipTuning::upgrade_cost(sel_lvl);
                                    let can_up = profile.silver >= s
                                        && profile.details >= d
                                        && profile.ether >= e;
                                    let up_costs = vec![("silver", s), ("details", d), ("ether", e)];
                                    let mut up = acts.spawn((
                                        Node {
                                            height: px(38),
                                            padding: UiRect::horizontal(px(6)),
                                            column_gap: px(6),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        Skin(if can_up { Skins::Captain } else { Skins::Off }),
                                    ));
                                    up.with_children(|u| {
                                        u.spawn(heading(fonts, "+1", 13.0, Color::WHITE));
                                        style::costs(
                                            u,
                                            assets,
                                            fonts,
                                            &up_costs,
                                            10.5,
                                            if can_up { BRIGHT } else { style::COST_RED },
                                        );
                                    });
                                    if can_up {
                                        let tune_name = format!("{} (уровень {})", sel.name, sel_lvl + 1);
                                        let tune_icon = tuning_icon_id(slot, sel_idx);
                                        pressable(&mut up);
                                        up.observe(
                                            move |_: On<PointerClick>,
                                                  mut pending: ResMut<
                                                crate::confirm::PendingPurchase,
                                            >| {
                                                pending.ask(crate::confirm::PurchasePrompt {
                                                    title: tune_name.clone(),
                                                    preview: crate::confirm::Preview::Icon(
                                                        tune_icon,
                                                    ),
                                                    qty: Some(format!("Уровень {}", sel_lvl + 1)),
                                                    costs: up_costs.clone(),
                                                    confirm_label: "Улучшить",
                                                    action: crate::confirm::PurchaseAction::ShipTuneUpgrade {
                                                        slot,
                                                        idx: sel_idx,
                                                    },
                                                });
                                            },
                                        );
                                    }
                                }
                            }
                        });
                    });
            });

        // 2. 4 ВКЛАДКИ КАТЕГОРИЙ: ОРУДИЯ | ПАРУСА | ФИГУРЫ | ЯДРО (UR)
        panel
            .spawn(Node {
                column_gap: px(6),
                ..default()
            })
            .with_children(|tabs| {
                for (s_id, ico, label) in [
                    (0u8, "tuning_cannon_fire", "Орудия"),
                    (1u8, "tuning_sail_gold", "Паруса"),
                    (2u8, "tuning_figurehead", "Фигуры"),
                    (3u8, "tuning_core", "Ядро"),
                ] {
                    let on = s_id == slot;
                    let mut b = tabs.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            height: px(40),
                            column_gap: px(4),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Skin(if on { Skins::TabOn } else { Skins::TabOff }),
                    ));
                    b.with_children(|c| {
                        c.spawn(crate::style::icon(assets, ico, 20.0));
                        c.spawn(heading(
                            fonts,
                            label,
                            12.0,
                            if on {
                                Color::WHITE
                            } else if s_id == 3 {
                                style::RANK_UR_BORDER
                            } else {
                                PARCHMENT
                            },
                        ));
                    });
                    pressable(&mut b);
                    b.observe(
                        move |_: On<PointerClick>,
                              mut tab: ResMut<ShipyardTab>,
                              mut rebuild: ResMut<MenuRebuild>| {
                            tab.slot = s_id;
                            tab.idx = 0;
                            rebuild.0 = true;
                        },
                    );
                }
            });

        // 3. 2×2 СЕТКА СИММЕТРИЧНЫХ КАРТОЧЕК МОДУЛЕЙ
        for pair in [0usize, 2usize] {
            panel
                .spawn(Node {
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|row| {
                    for idx in pair..(pair + 2) {
                        let opt = &opts[idx];
                        let is_sel = idx == sel_idx;
                        let is_eq = idx == equipped_idx;
                        let is_open = tuning.is_unlocked(idx, opt.key);
                        let lvl = tuning.module_level(opt.key);
                        let tier = tuning_tier(idx);
                        let (grad_top, grad_bot, tier_border) = match tier {
                            style::CardTier::Legendary => (
                                Color::srgba(0.32, 0.22, 0.08, 0.94),
                                Color::srgba(0.14, 0.09, 0.04, 0.96),
                                style::GLASS_GOLD,
                            ),
                            style::CardTier::Epic => (
                                Color::srgba(0.24, 0.12, 0.34, 0.94),
                                Color::srgba(0.10, 0.06, 0.18, 0.96),
                                Color::srgba(0.76, 0.48, 0.96, 0.92),
                            ),
                            style::CardTier::Rare => (
                                Color::srgba(0.10, 0.22, 0.34, 0.94),
                                Color::srgba(0.05, 0.10, 0.18, 0.96),
                                Color::srgba(0.42, 0.78, 0.96, 0.88),
                            ),
                            style::CardTier::Common => (
                                Color::srgba(0.14, 0.17, 0.24, 0.92),
                                Color::srgba(0.07, 0.09, 0.14, 0.95),
                                Color::srgba(0.62, 0.68, 0.78, 0.75),
                            ),
                        };

                        let mut card = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                height: px(164),
                                padding: UiRect::all(px(10)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(if is_sel { 2.5 } else { 1.5 })),
                                border_radius: BorderRadius::all(px(12)),
                                ..default()
                            },
                            BackgroundGradient(vec![
                                LinearGradient::to_bottom(vec![
                                    ColorStop::new(grad_top, percent(0)),
                                    ColorStop::new(grad_bot, percent(100)),
                                ])
                                .into(),
                            ]),
                            BorderColor::all(if is_sel { GOLD } else { tier_border }),
                        ));
                        card.with_children(|c| {
                            // Верх: уровень модуля слева, ОК справа.
                            c.spawn(Node {
                                width: percent(100),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|top| {
                                if idx > 0 && is_open {
                                    top.spawn((
                                        Node {
                                            padding: UiRect::axes(px(5), px(1)),
                                            border_radius: BorderRadius::all(px(5)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.80)),
                                        Pickable::IGNORE,
                                    ))
                                    .with_child(heading(fonts, format!("Уровень {lvl}"), 10.5, GOLD));
                                } else {
                                    top.spawn(Node::default());
                                }
                                if is_eq {
                                    top.spawn((
                                        Node {
                                            padding: UiRect::axes(px(6), px(1)),
                                            border_radius: BorderRadius::all(px(6)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.10, 0.36, 0.22, 0.90)),
                                        Pickable::IGNORE,
                                    ))
                                    .with_child(heading(
                                        fonts,
                                        "ОК",
                                        10.5,
                                        Color::srgb(0.46, 0.96, 0.62),
                                    ));
                                }
                            });

                            c.spawn(crate::style::icon(
                                assets,
                                tuning_icon_id(slot, idx),
                                74.0,
                            ));
                            c.spawn((
                                Text::new(opt.name),
                                fonts.display(13.5),
                                TextColor(if is_sel { GOLD } else { Color::WHITE }),
                                TextShadow {
                                    offset: Vec2::new(0.0, 1.5),
                                    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                                },
                                Pickable::IGNORE,
                            ));
                        });
                        pressable(&mut card);
                        crate::style::hover_lift(&mut card);
                        card.observe(
                            move |_: On<PointerClick>,
                                  mut tab: ResMut<ShipyardTab>,
                                  mut rebuild: ResMut<MenuRebuild>| {
                                tab.idx = idx;
                                rebuild.0 = true;
                            },
                        );
                    }
                });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ship_bonus_goes_to_whole_squad() {
        let data = ShipData::bundled();
        let mut stats = battle_core::Stats { max_hp: 1000, atk: 100, def: 50, spd: 100 };
        data.ship("petrel").unwrap().bonus.boost.apply(&mut stats);
        assert_eq!((stats.max_hp, stats.atk, stats.spd), (1000, 100, 110));
    }

    #[test]
    fn compartment_off_on_smaller_ship() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        ship.buy("petrel");
        ship.levels.insert("boats".into(), 2);
        assert!(ship.extra_boats(&data) > 0);
        // Пересели на «Ласточку» — Шлюпки (ранг 2) не помещаются и не действуют.
        ship.board("lastochka");
        assert_eq!(ship.extra_boats(&data), 0);
    }

    #[test]
    fn compartment_capped_by_ship() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        // На «Ласточке» потолок ур. 3: до 3 можно, дальше — нужен корабль крупнее.
        ship.levels.insert("cannon_deck".into(), 2);
        assert!(ship.next_step(&data, "cannon_deck").is_ok());
        ship.levels.insert("cannon_deck".into(), 3);
        assert!(ship.next_step(&data, "cannon_deck").is_err());
        ship.buy("leviathan");
        assert!(ship.next_step(&data, "cannon_deck").is_ok());
    }

    #[test]
    fn cramped_compartment_needs_bigger_ship() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        // Шлюпки — второго ранга: на «Ласточке» их нет.
        assert!(ship.next_step(&data, "boats").is_err());
        ship.buy("petrel");
        assert!(ship.next_step(&data, "boats").is_ok());
    }

    #[test]
    fn old_save_hull_becomes_ships() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        ship.owned.clear();
        ship.current.clear();
        ship.levels.insert(HULL.into(), 4);
        ship.levels.insert("hold".into(), 4);
        ship.migrate(&data);
        assert!(ship.owns("lastochka") && ship.owns("petrel") && !ship.owns("leviathan"));
        // Особый корабль за дублоны не выдаётся.
        assert!(!ship.owns("falcon"));
        assert_eq!(ship.current(&data).id, "petrel");
        assert_eq!(ship.level("hold"), 4);
        assert_eq!(ship.level(HULL), 0);
    }

    #[test]
    fn one_build_slot() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        ship.build = Some(Build {
            id: "hold".into(),
            to: 2,
            left: 10.0,
        });
        assert!(ship.next_step(&data, "cannon_deck").is_err());
    }

    #[test]
    fn effects_follow_levels() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        let before = ship.broadside(&data);
        ship.levels.insert("cannon_deck".into(), 2);
        assert!(ship.broadside(&data) > before);
        // Тренировочная палуба не построена — журналов нет.
        assert_eq!(ship.journals_per_hour(&data), 0);
    }

    #[test]
    fn ship_levels_collection_ur_core_and_revived_compartments_work() {
        let data = ShipData::bundled();
        let mut ship = Ship::new(&data);
        assert_eq!(data.ships.len(), 6);
        assert_eq!(data.ship("stormlord").unwrap().tier, ShipRank::Ur);
        assert_eq!(data.ship("phantom").unwrap().tier, ShipRank::Ssr);

        // Прокачка уровня корабля повышает статы и залп.
        let base_boost = ship.total_squad_boost(&data);
        let base_bs = ship.total_broadside(&data);
        ship.ship_levels.insert("lastochka".into(), 5);
        assert!(ship.total_squad_boost(&data).atk > base_boost.atk);
        assert!(ship.total_broadside(&data) > base_bs);

        // Покупка новых кораблей добавляет постоянный бонус коллекции.
        let col_before = ship.collection_boost(&data);
        ship.buy("petrel");
        ship.buy("stormlord");
        let col_after = ship.collection_boost(&data);
        assert!(col_after.spd > col_before.spd && col_after.atk > col_before.atk);

        // 4-й слот «Ядро» работает только на UR-корабле и масштабируется от уровня модуля.
        ship.tuning.unlocked.push("core:1".into());
        ship.tuning.core = 1;
        let ur_en_lvl1 = ship.total_mods(&data).start_energy;
        assert!(ur_en_lvl1 > 0);
        ship.tuning.module_levels.insert("core:1".into(), 5);
        assert!(ship.total_mods(&data).start_energy > ur_en_lvl1);
        ship.board("petrel");
        assert_eq!(ship.total_mods(&data).start_energy, 0);

        // Ожившие отсеки: Рубка, Лазарет, Подзорная башня.
        ship.board("stormlord");
        ship.levels.insert("navigation".into(), 3);
        ship.levels.insert("infirmary".into(), 3);
        ship.levels.insert("lookout".into(), 3);
        assert!(ship.broadside_charge_pct(&data) > 0.0);
        assert!(ship.recovery_heal_pct(&data) > 0.0);
        assert!(ship.plunder_bonus_pct(&data) > 0.0);
    }
}
