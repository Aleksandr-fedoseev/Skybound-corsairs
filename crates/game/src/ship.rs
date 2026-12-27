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

/// Корабль верфи. Рисунки — `<art>/exterior.png` (снаружи), `hull.png` (разрез), `locked.png`
/// (разрез с заколоченными комнатами): одна поза, сторона `SHIP_ART` px.
#[derive(Deserialize)]
pub struct ShipDef {
    pub id: String,
    pub name: String,
    /// Строка о корабле на верфи.
    pub about: String,
    /// Отсеки с рангом не выше этого — на корабле.
    pub rank: u32,
    /// Потолок уровня отсеков на этом корабле.
    pub max_level: u32,
    /// Продаётся после этой главы (0 — сразу).
    #[serde(default)]
    pub after_chapter: u32,
    /// Цена: ресурсы (основные корабли) или дублоны (особые). Ни того ни другого — стартовый.
    #[serde(default)]
    pub price: Option<Price>,
    #[serde(default)]
    pub doubloons: Option<u32>,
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

/// Специализация корабля в бою: прибавки героям своих стихий (пусто — всем), залп, серебро.
#[derive(Deserialize, Clone)]
pub struct ShipBonus {
    /// Короткое имя специализации: «Быстрый натиск».
    pub title: String,
    #[serde(default)]
    pub elements: Vec<battle_core::Element>,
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
            elements: Vec::new(),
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
    /// Прибавка герою этой стихии.
    pub fn boost_for(&self, element: battle_core::Element) -> Boost {
        if self.elements.is_empty() || self.elements.contains(&element) {
            self.boost
        } else {
            Boost::default()
        }
    }

    /// Кому достаётся прибавка: «всем героям» или «ветер и молния».
    pub fn who(&self) -> String {
        if self.elements.is_empty() {
            return "Всем героям".to_string();
        }
        let names: Vec<&str> = self
            .elements
            .iter()
            .map(|e| crate::crew::element_label(*e))
            .collect();
        let mut line = names.join(" и ");
        if let Some(first) = line.get(..line.chars().next().map_or(0, char::len_utf8)) {
            line = first.to_uppercase() + &line[first.len()..];
        }
        line
    }

    /// Что даёт корабль — по строке: «+15% скорости», «залп ×1,5», «+20% серебра за бои».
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

/// Тюнинг корабля: орудия, паруса и носовая фигура (Волна 1.5, сохраняется).
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ShipTuning {
    /// 0: обычные, 1: зажигательные, 2: гарпунные (+15% залпа), 3: эфирные (+10 энергии).
    pub cannon: usize,
    /// 0: полотняные, 1: штормовые (+6% скор.), 2: бронированные (+8% HP), 3: эфирные (+8% атаки).
    pub sail: usize,
    /// 0: стандарт, 1: крылатая (+10% старт. щит), 2: грозовая (+15% крит. урон), 3: золотая (+15% серебра).
    pub figurehead: usize,
    /// Купленные модули: `"cannon:1"`, `"sail:2"`, `"fig:3"`.
    pub unlocked: Vec<String>,
}

pub struct TuningOpt {
    pub key: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
}

pub const CANNON_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "cannon:0", name: "Обычные", desc: "Стандартный залп", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "cannon:1", name: "Зажигательные", desc: "Залп поджигает врагов (2 х.)", silver: 1200, planks: 300, ether: 0 },
    TuningOpt { key: "cannon:2", name: "Гарпунные", desc: "+15% к урону залпа", silver: 1800, planks: 400, ether: 0 },
    TuningOpt { key: "cannon:3", name: "Эфирные", desc: "+10 энергии отряду при залпе", silver: 2500, planks: 0, ether: 150 },
];

pub const SAIL_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "sail:0", name: "Полотняные", desc: "Базовый ход", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "sail:1", name: "Штормовые", desc: "+6% скорости отряду", silver: 1200, planks: 300, ether: 0 },
    TuningOpt { key: "sail:2", name: "Бронированные", desc: "+8% HP отряду", silver: 1500, planks: 400, ether: 0 },
    TuningOpt { key: "sail:3", name: "Эфирные", desc: "+8% атаки отряду", silver: 2200, planks: 0, ether: 150 },
];

pub const FIG_OPTS: [TuningOpt; 4] = [
    TuningOpt { key: "fig:0", name: "Бушприт", desc: "Без бонуса", silver: 0, planks: 0, ether: 0 },
    TuningOpt { key: "fig:1", name: "Крылатая", desc: "+10% стартовый щит отряду", silver: 1600, planks: 0, ether: 100 },
    TuningOpt { key: "fig:2", name: "Грозовая", desc: "+15% крит. урона отряду", silver: 2000, planks: 0, ether: 120 },
    TuningOpt { key: "fig:3", name: "Золотая", desc: "+15% серебра с боёв", silver: 2400, planks: 0, ether: 150 },
];

impl ShipTuning {
    pub fn is_unlocked(&self, idx: usize, key: &str) -> bool {
        idx == 0 || self.unlocked.iter().any(|u| u == key)
    }

    pub fn cannon_mod(&self) -> battle_core::CannonMod {
        match self.cannon {
            1 => battle_core::CannonMod::Incendiary,
            2 => battle_core::CannonMod::Harpoon,
            3 => battle_core::CannonMod::Aether,
            _ => battle_core::CannonMod::Standard,
        }
    }

    pub fn sail_pct(&self) -> crate::gear::StatPct {
        let mut p = crate::gear::StatPct::default();
        match self.sail {
            1 => p.spd += 0.06,
            2 => p.hp += 0.08,
            3 => p.atk += 0.08,
            _ => {}
        }
        p
    }

    pub fn figurehead_mods(&self) -> battle_core::UnitMods {
        let mut m = battle_core::UnitMods::default();
        match self.figurehead {
            1 => m.start_shield += 0.10,
            2 => m.crit_dmg_bonus += 0.15,
            _ => {}
        }
        m
    }

    pub fn silver_bonus(&self) -> f32 {
        if self.figurehead == 3 { 0.15 } else { 0.0 }
    }
}

/// Уровни отсеков, купленные корабли и стройка. Пока на клиенте; сохраняются в файл (`save.rs`).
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
    /// Обвес и тюнинг корабля (орудия, паруса, носовая фигура).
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
                "Потолок «{}» — ур. {}: выше — на корабле крупнее (Верфь)",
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
    app.insert_resource(Ship::new(&data))
        .insert_resource(data)
        .init_resource::<OpenCompartment>()
        .init_resource::<ShipyardPick>()
        .insert_resource(ShipyardTab {
            tuning: matches!(std::env::var("SKYBOUND_MODAL").as_deref(), Ok("tuning")),
            slot: 0,
            idx: 0,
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
            "Вмещает: серебро {} · доски {} · эфир {}",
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
            format!("Создаёт снаряжение до редкости: {name}")
        }
    }
}

/// Панель отсека поверх корабля: польза сейчас и на следующем уровне, цена, кнопки.
#[allow(clippy::too_many_arguments)]
pub fn panel(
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
    let level = ship.level(id);
    let step = ship.next_step(data, id);
    let building_here = ship.build.as_ref().is_some_and(|b| b.id == id);

    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            // Внизу, поверх ряда отсеков и похода: корабль над панелью остаётся виден.
            bottom: px(90),
            width: px(520),
            padding: UiRect::axes(px(32), px(30)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        },
        Skin(Skins::Tile),
        GlobalZIndex(10),
        crate::style::UiPopIn::modal(),
    ))
    .with_children(|p| {
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn(heading(
                fonts,
                if level == 0 {
                    format!("{} · не построен", compartment.name)
                } else {
                    format!("{} · ур. {level}", compartment.name)
                },
                23.0,
                BRIGHT,
            ));
            close_button(row, fonts);
        });

        // Польза отсека сейчас и на следующем уровне — в витражной ячейке.
        if let Some(effect) = &compartment.effect {
            p.spawn((
                Node {
                    padding: UiRect::axes(px(14), px(10)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|card| {
                if level > 0 {
                    card.spawn(text(
                        fonts,
                        format!("Сейчас: {}", effect_line(effect, level)),
                        true,
                        15.0,
                        PARCHMENT,
                    ));
                }
                if level < data.max_level.min(ship.current(data).max_level) {
                    card.spawn(text(
                        fonts,
                        format!("На ур. {}: {}", level + 1, effect_line(effect, level + 1)),
                        true,
                        15.0,
                        Color::srgb(0.46, 0.92, 0.56),
                    ));
                }
            });
        }

        if building_here {
            p.spawn((BuildTimer, text(fonts, "", true, 15.0, GOLD)));
        }
        match &step {
            Ok(cost) => {
                // Цена иконками; чего не хватает — красным.
                let lack = |have: u32, need: u32| if have >= need { BRIGHT } else { LACKING };
                p.spawn(Node {
                    column_gap: px(16),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    let mut items = vec![
                        ("silver", cost.silver, lack(profile.silver, cost.silver)),
                        ("planks", cost.planks, lack(profile.planks, cost.planks)),
                    ];
                    if cost.ether > 0 {
                        items.push(("ether", cost.ether, lack(profile.ether, cost.ether)));
                    }
                    for (kind, n, color) in items {
                        row.spawn(Node {
                            column_gap: px(5),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|item| {
                            item.spawn(icon(assets, kind, 26.0));
                            item.spawn(heading(fonts, n.to_string(), 19.0, color));
                        });
                    }
                    row.spawn(text(
                        fonts,
                        format!("время {}", clock(cost.seconds)),
                        false,
                        14.0,
                        MUTED,
                    ));
                });
            }
            Err(reason) if !building_here => {
                p.spawn(text(fonts, reason.clone(), false, 14.0, MUTED));
            }
            Err(_) => {}
        }

        p.spawn(Node {
            margin: UiRect::top(px(6)),
            column_gap: px(10),
            ..default()
        })
        .with_children(|buttons| {
            if building_here {
                let left = ship.build.as_ref().map_or(0.0, |b| b.left);
                let price = speedup_price(data, left);
                action_button(
                    buttons,
                    fonts,
                    "Ускорить",
                    format!("{price} дублонов"),
                    profile.doubloons >= price,
                    Action::Speedup,
                );
            } else {
                let ready = step.as_ref().is_ok_and(|c| {
                    profile.silver >= c.silver
                        && profile.planks >= c.planks
                        && profile.ether >= c.ether
                });
                action_button(
                    buttons,
                    fonts,
                    if level == 0 {
                        "Построить"
                    } else {
                        "Улучшить"
                    },
                    match &step {
                        Ok(_) => format!("до ур. {}", level + 1),
                        Err(_) => "недоступно".to_string(),
                    },
                    ready,
                    Action::Upgrade(id.to_string()),
                );
            }
            if compartment.opens.as_deref() == Some("tavern") && level > 0 {
                action_button(
                    buttons,
                    fonts,
                    "В Таверну",
                    "нанять героев".to_string(),
                    true,
                    Action::Open(Screen::Tavern),
                );
            }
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
    heroes: &[game_data::HeroDef],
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
        // Имя, специализация и точки карусели.
        p.spawn(heading(
            fonts,
            format!("«{}»", def.name),
            32.0,
            Color::WHITE,
        ));
        p.spawn(heading(fonts, def.bonus.title.clone(), 17.0, GOLD));
        p.spawn(Node {
            column_gap: px(8),
            margin: UiRect::top(px(6)),
            ..default()
        })
        .with_children(|dots| {
            for (k, other) in data.ships.iter().enumerate() {
                let color = if k == pick {
                    GOLD
                } else if other.id == current.id {
                    PARCHMENT
                } else {
                    Color::srgba(1.0, 1.0, 1.0, 0.35)
                };
                dots.spawn((
                    Node {
                        width: px(if k == pick { 12.0 } else { 9.0 }),
                        height: px(if k == pick { 12.0 } else { 9.0 }),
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
                    left: px(40),
                    top: px(-30),
                    width: px(460),
                    height: px(460),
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
                if tint == Color::WHITE {
                    crate::menu::propellers(deck, assets, def);
                }
            });
            for (left, step, glyph) in [(true, count - 1, "‹"), (false, 1, "›")] {
                let mut arrow = st.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(170),
                        left: if left { px(10) } else { auto() },
                        right: if left { auto() } else { px(10) },
                        width: px(56),
                        height: px(64),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Skins::Dark),
                ));
                arrow.with_child(heading(fonts, glyph, 40.0, PARCHMENT));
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
        // Карточка: бой, база, кнопка.
        p.spawn((
            Node {
                width: px(520),
                margin: UiRect::bottom(px(14)),
                padding: UiRect::axes(px(24), px(20)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            Skin(Skins::Tile),
        ))
        .with_children(|card| {
            card.spawn(heading(fonts, "В бою", 18.0, BRIGHT));
            card.spawn(text(
                fonts,
                format!("{}: {}", def.bonus.who(), def.bonus.lines().join(" · ")),
                true,
                15.0,
                GOLD,
            ));
            let suits: Vec<&str> = heroes
                .iter()
                .filter(|h| def.bonus.elements.contains(&h.element))
                .map(|h| h.name.as_str())
                .collect();
            let suits = if def.bonus.elements.is_empty() {
                "Подходит любой отряд".to_string()
            } else if suits.is_empty() {
                "Подходящих героев пока нет".to_string()
            } else {
                format!("Подходит: {}", suits.join(", "))
            };
            card.spawn(text(fonts, suits, false, 13.0, PARCHMENT));
            card.spawn(Node {
                height: px(6),
                ..default()
            });
            card.spawn(heading(fonts, "На базе", 18.0, BRIGHT));
            let rooms = |d: &ShipDef| {
                d.rooms
                    .iter()
                    .filter(|r| data.compartment(&r.id).is_some_and(|c| c.rank <= d.rank))
                    .count() as i32
            };
            let (more, cap) = (
                rooms(def) - rooms(current),
                def.max_level as i32 - current.max_level as i32,
            );
            card.spawn(text(
                fonts,
                format!(
                    "Отсеков: {} · потолок отсеков ур. {}",
                    rooms(def),
                    def.max_level
                ),
                true,
                14.0,
                PARCHMENT,
            ));
            if !here && (more != 0 || cap != 0) {
                let sign = |v: i32| {
                    if v > 0 {
                        format!("+{v}")
                    } else {
                        v.to_string()
                    }
                };
                card.spawn(text(
                    fonts,
                    format!(
                        "По сравнению с «{}»: отсеков {}, потолок ур. {}",
                        current.name,
                        sign(more),
                        sign(cap)
                    ),
                    false,
                    13.0,
                    if more >= 0 && cap >= 0 {
                        Color::srgb(0.46, 0.92, 0.56)
                    } else {
                        LACKING
                    },
                ));
            }
            card.spawn(text(fonts, def.about.clone(), false, 13.0, MUTED));
            // Уникальный залп этого корабля (одной чистой строкой, без перегруза).
            card.spawn(text(
                fonts,
                format!("Залп: {}", broadside_desc(&def.id)),
                true,
                12.5,
                Color::srgb(0.54, 0.88, 0.96),
            ));
            // Кнопка: на борту / пересесть / купить / когда откроется.
            let affordable = match (&def.price, def.doubloons) {
                (Some(c), _) => {
                    profile.silver >= c.silver
                        && profile.planks >= c.planks
                        && profile.ether >= c.ether
                }
                (None, Some(d)) => profile.doubloons >= d,
                (None, None) => true,
            };
            let (title, sub, ready) = if here {
                (
                    "На борту".to_string(),
                    "вы на этом корабле".to_string(),
                    false,
                )
            } else if mine {
                // На корабле меньшего ранга часть построенных отсеков не помещается.
                let left: Vec<&str> = data
                    .compartments
                    .iter()
                    .filter(|c| c.rank > def.rank && ship.level(&c.id) > 0)
                    .map(|c| c.name.as_str())
                    .collect();
                let sub = if left.is_empty() {
                    "отсеки переедут с вами".to_string()
                } else {
                    format!("не поместятся: {}", left.join(", "))
                };
                ("Пересесть".to_string(), sub, true)
            } else {
                match &offer {
                    Err(why) => ("Закрыт".to_string(), why.clone(), false),
                    Ok(()) => {
                        let sub = match (&def.price, def.doubloons) {
                            (Some(c), _) => format!(
                                "{} серебра · {} досок{}",
                                c.silver,
                                c.planks,
                                if c.ether > 0 {
                                    format!(" · {} эфира", c.ether)
                                } else {
                                    String::new()
                                }
                            ),
                            (None, Some(d)) => format!("{d} дублонов"),
                            (None, None) => String::new(),
                        };
                        ("Купить".to_string(), sub, affordable)
                    }
                }
            };
            let mut button = card.spawn((
                Node {
                    margin: UiRect::top(px(8)),
                    min_height: px(62),
                    padding: UiRect::axes(px(10), px(6)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if ready { Skins::Go } else { Skins::Off }),
            ));
            button.with_children(|b| {
                b.spawn(heading(fonts, title, 20.0, Color::WHITE));
                if !sub.is_empty() {
                    b.spawn(text(fonts, sub, false, 12.0, PARCHMENT));
                }
            });
            if !here && (mine || offer.is_ok()) {
                let action = if mine {
                    Action::Board(def.id.clone())
                } else {
                    Action::Buy(def.id.clone())
                };
                pressable(&mut button);
                button.observe(move |_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached_with(act, action.clone());
                });
            }
        });
    });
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

pub fn speedup_price(data: &ShipData, left: f32) -> u32 {
    (left / 60.0).ceil().max(1.0) as u32 * data.speedup_doubloons_per_minute
}

#[derive(Clone)]
enum Action {
    Upgrade(String),
    Speedup,
    Open(Screen),
    Buy(String),
    Board(String),
    Tune(u8, usize),
}

fn action_button(
    buttons: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    title: &str,
    sub: String,
    ready: bool,
    action: Action,
) {
    let mut button = buttons.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(62),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if ready { Skins::Go } else { Skins::Off }),
    ));
    button.with_children(|b| {
        b.spawn(heading(fonts, title, 21.0, Color::WHITE));
        b.spawn(text(fonts, sub, false, 12.0, PARCHMENT));
    });
    pressable(&mut button);
    button.observe(move |_: On<PointerClick>, mut commands: Commands| {
        commands.run_system_cached_with(act, action.clone());
    });
}

/// Нажатие в панели отсека: начать стройку, ускорить или открыть экран.
#[allow(clippy::too_many_arguments)]
fn act(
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
                    toast.show("Не хватает ресурсов — добудьте в боях и соберите эфир");
                    return;
                }
                profile.silver -= cost.silver;
                profile.planks -= cost.planks;
                profile.ether -= cost.ether;
                ship.build = Some(Build {
                    id,
                    to: cost.level,
                    left: cost.seconds,
                });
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
            // Закончится на следующем кадре в `tick_build`.
            build.left = 0.0;
        }
        Action::Open(screen) => next.set(screen),
        Action::Board(id) => {
            ship.board(&id);
            sfx.write(Sfx("click"));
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
                    {
                        toast.show("Не хватает ресурсов — добудьте в боях и соберите эфир");
                        return;
                    }
                    profile.silver -= c.silver;
                    profile.planks -= c.planks;
                    profile.ether -= c.ether;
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
            toast.show(&format!("Новый корабль: «{}»! Отсеки переехали", def.name));
            sfx.write(Sfx("done"));
            rebuild.0 = true;
        }
        Action::Tune(slot, idx) => {
            let opts: &[TuningOpt; 4] = match slot {
                0 => &CANNON_OPTS,
                1 => &SAIL_OPTS,
                _ => &FIG_OPTS,
            };
            let next = idx % opts.len();
            let opt = &opts[next];
            if !ship.tuning.is_unlocked(next, opt.key) {
                if profile.silver < opt.silver
                    || profile.planks < opt.planks
                    || profile.ether < opt.ether
                {
                    toast.show(&format!(
                        "Для «{}» нужно: {} сер.{}{}",
                        opt.name,
                        opt.silver,
                        if opt.planks > 0 { format!(", {} дос.", opt.planks) } else { String::new() },
                        if opt.ether > 0 { format!(", {} эф.", opt.ether) } else { String::new() },
                    ));
                    return;
                }
                profile.silver -= opt.silver;
                profile.planks -= opt.planks;
                profile.ether -= opt.ether;
                ship.tuning.unlocked.push(opt.key.to_string());
                sfx.write(Sfx("hammer"));
            } else {
                sfx.write(Sfx("click"));
            }
            match slot {
                0 => ship.tuning.cannon = next,
                1 => ship.tuning.sail = next,
                _ => ship.tuning.figurehead = next,
            }
            rebuild.0 = true;
        }
    }
}

pub fn broadside_kind_for(ship_id: &str) -> battle_core::BroadsideKind {
    match ship_id {
        "lastochka" => battle_core::BroadsideKind::GrapeshotHaste,
        "petrel" => battle_core::BroadsideKind::StormShock,
        "leviathan" => battle_core::BroadsideKind::IronRamShield,
        "falcon" => battle_core::BroadsideKind::AetherBeamWind,
        _ => battle_core::BroadsideKind::GrapeshotHaste,
    }
}

pub fn broadside_desc(ship_id: &str) -> &'static str {
    match ship_id {
        "lastochka" => "Картечь по всем + ускорение отряда на 15%",
        "petrel" => "Молниевый залп + отброс врагов 20% и разрыв брони",
        "leviathan" => "Таран ×1.15 + щит 15% макс. HP всему отряду",
        "falcon" => "Эфирный луч + ветер в стихию отряда и +15 энергии",
        _ => "Залп по всем врагам",
    }
}

/// Полноценная вкладка «Обвес корабля» на Верфи с прокруткой и карточками модулей.
fn tuning_icon_id(slot: u8, idx: usize) -> &'static str {
    match (slot, idx) {
        (0, 0) => "tuning_cannon_heavy",
        (0, 1) => "tuning_cannon_fire",
        (0, 2) => "tuning_cannon_storm",
        (0, _) => "tuning_cannon_heavy",
        (1, 0 | 1) => "tuning_sail_storm",
        (1, _) => "tuning_sail_gold",
        _ => "tuning_figurehead",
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
    let slot = yard_tab.slot.min(2);
    let opts: &[TuningOpt; 4] = match slot {
        0 => &CANNON_OPTS,
        1 => &SAIL_OPTS,
        _ => &FIG_OPTS,
    };
    let equipped_idx = match slot {
        0 => tuning.cannon,
        1 => tuning.sail,
        _ => tuning.figurehead,
    };
    let sel_idx = yard_tab.idx.min(opts.len() - 1);
    let sel = &opts[sel_idx];
    let sel_active = sel_idx == equipped_idx;
    let sel_open = tuning.is_unlocked(sel_idx, sel.key);
    let sel_can_buy = sel_open
        || (profile.silver >= sel.silver
            && profile.planks >= sel.planks
            && profile.ether >= sel.ether);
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
            row_gap: px(12),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        BackgroundColor(crate::style::GLASS_BG),
        BorderColor::all(crate::style::GLASS_BORDER),
        crate::style::UiPopIn::modal(),
    ))
    .with_children(|panel| {
        // 1. ВЕРХНЯЯ СЦЕНА КУЗНИЦЫ ВЕРФИ (выбранный модуль парит над пьедесталом в луче!)
        panel
            .spawn((
                Node {
                    width: percent(100),
                    height: px(256),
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
                BorderColor::all(if sel_active {
                    Color::srgb(0.36, 0.88, 0.58)
                } else {
                    GOLD.with_alpha(0.75)
                }),
            ))
            .with_children(|stage| {
                // Имя флагмана в левом верхнем углу
                stage
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            top: px(8),
                            left: px(10),
                            padding: UiRect::axes(px(9), px(3)),
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.06, 0.12, 0.78)),
                        Pickable::IGNORE,
                    ))
                    .with_child(heading(fonts, format!("«{}»", current.name), 13.0, GOLD));

                // Парящий над пьедесталом крупный арт выбранного модуля!
                stage.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(108),
                        top: px(58),
                        width: px(116),
                        height: px(116),
                        ..default()
                    },
                    ImageNode::new(
                        assets.load(format!("ui/icon_{}.png", tuning_icon_id(slot, sel_idx))),
                    ),
                    crate::style::UiFloat::new(0.4, 4.5),
                    Pickable::IGNORE,
                ));

                // Правая колонка предпросмотра на тёмной стене мастерской
                stage
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(258),
                        right: px(14),
                        top: px(28),
                        bottom: px(14),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|info| {
                        info.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            ..default()
                        })
                        .with_children(|txt| {
                            txt.spawn((
                                Text::new(sel.name),
                                fonts.display(18.0),
                                TextColor(GOLD),
                                TextShadow {
                                    offset: Vec2::new(0.0, 2.0),
                                    color: Color::srgba(0.0, 0.0, 0.0, 0.90),
                                },
                            ));
                            txt.spawn(text(fonts, sel.desc, false, 12.5, PARCHMENT));
                        });

                        if sel_active {
                            crate::style::tag(
                                info,
                                fonts,
                                "Надето",
                                Color::srgba(0.16, 0.48, 0.30, 0.92),
                                Color::srgb(0.36, 0.88, 0.56),
                                Color::WHITE,
                            );
                        } else if sel_open {
                            let mut b = crate::style::action_button(
                                info,
                                fonts,
                                "Надеть",
                                Skins::Go,
                                40.0,
                                14.0,
                            );
                            pressable(&mut b);
                            b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached_with(act, Action::Tune(slot, sel_idx));
                            });
                        } else {
                            let mut b = info.spawn((
                                Node {
                                    height: px(40),
                                    padding: UiRect::horizontal(px(8)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                Skin(if sel_can_buy { Skins::Go } else { Skins::Off }),
                            ));
                            b.with_children(|c| {
                                crate::style::cost_capsule(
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
                                pressable(&mut b);
                                b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached_with(act, Action::Tune(slot, sel_idx));
                                });
                            }
                        }
                    });
            });

        // 2. 3 ВКЛАДКИ КАТЕГОРИЙ: ОРУДИЯ | ПАРУСА | ФИГУРЫ
        panel
            .spawn(Node {
                column_gap: px(8),
                ..default()
            })
            .with_children(|tabs| {
                for (s_id, ico, label) in [
                    (0u8, "tuning_cannon_fire", "Орудия"),
                    (1u8, "tuning_sail_gold", "Паруса"),
                    (2u8, "tuning_figurehead", "Фигуры"),
                ] {
                    let on = s_id == slot;
                    let mut b = tabs.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            height: px(42),
                            column_gap: px(6),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Skin(if on { Skins::TabOn } else { Skins::TabOff }),
                    ));
                    b.with_children(|c| {
                        c.spawn(crate::style::icon(assets, ico, 24.0));
                        c.spawn(heading(
                            fonts,
                            label,
                            13.5,
                            if on { Color::WHITE } else { PARCHMENT },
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

        // 3. 2×2 СЕТКА РИСОВАННЫХ ГАЧА-КАРТОЧЕК МОДУЛЕЙ (БЕЗ ОПИСАНИЙ — ВЫБОР ПО ТАПУ!)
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
                        let tier = tuning_tier(idx);

                        let mut card = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                height: px(164),
                                padding: UiRect::new(px(8), px(8), px(10), px(10)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(if is_sel { 2.5 } else { 0.0 })),
                                border_radius: BorderRadius::all(px(12)),
                                ..default()
                            },
                            ImageNode {
                                image: assets.load(tier.file()),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            BorderColor::all(if is_sel { GOLD } else { Color::NONE }),
                        ));
                        card.with_children(|c| {
                            if is_eq {
                                c.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        top: px(7),
                                        right: px(8),
                                        padding: UiRect::axes(px(6), px(1)),
                                        border_radius: BorderRadius::all(px(6)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.10, 0.36, 0.22, 0.90)),
                                    Pickable::IGNORE,
                                ))
                                .with_child(heading(fonts, "ОК", 11.0, Color::srgb(0.46, 0.96, 0.62)));
                            }
                            c.spawn(crate::style::icon(
                                assets,
                                tuning_icon_id(slot, idx),
                                84.0,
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
    fn ship_bonus_goes_to_its_elements() {
        use battle_core::Element;
        let data = ShipData::bundled();
        let petrel = &data.ship("petrel").unwrap().bonus;
        assert!(petrel.boost_for(Element::Wind).spd > 0.0);
        assert_eq!(petrel.boost_for(Element::Steel), Boost::default());
        // Универсал — всем.
        let lastochka = &data.ship("lastochka").unwrap().bonus;
        assert!(lastochka.boost_for(Element::Mist).atk > 0.0);
        let mut stats = battle_core::Stats {
            max_hp: 1000,
            atk: 100,
            def: 50,
            spd: 100,
        };
        petrel.boost_for(Element::Lightning).apply(&mut stats);
        assert_eq!((stats.max_hp, stats.spd), (1000, 115));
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
}
