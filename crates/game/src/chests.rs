//! Сундуки: у каждого источника свой (решение #126). Копятся на Складе и открываются там.
//!
//! В сундуке — снаряжение (число и шансы редкости у каждого сундука свои) и немного ресурсов.
//! Кто какой сундук даёт: этапы глав и боссы (`data/chests.json`), Арена — по лиге в конце
//! недели (`data/arena.json`), ивенты — последний порог (`data/events.json`), контракты дня,
//! экспедиции, Бездна и Руины — в своих данных. Числа — `data/chests.json`.

use std::collections::BTreeMap;

use battle_core::Rng;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::events::Bundle;
use crate::gear::{Gear, GearData, Item};
use crate::menu::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chest {
    Voyage,
    Contracts,
    Expedition,
    Abyss,
    Ruins,
    Arena,
    Event,
}

impl Chest {
    /// Имя иконки: `ui/icon_chest_<id>.png` — так сундук встаёт в строки наград рядом с ресурсами.
    pub fn icon(self) -> &'static str {
        match self {
            Chest::Voyage => "chest_voyage",
            Chest::Contracts => "chest_contracts",
            Chest::Expedition => "chest_expedition",
            Chest::Abyss => "chest_abyss",
            Chest::Ruins => "chest_ruins",
            Chest::Arena => "chest_arena",
            Chest::Event => "chest_event",
        }
    }
}

/// Сундук в награде: `"chest": { "kind": "event" }` или `{ "kind": "arena", "n": 2 }`.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ChestDrop {
    pub kind: Chest,
    #[serde(default = "one")]
    pub n: u32,
}

fn one() -> u32 {
    1
}

impl ChestDrop {
    pub fn new(kind: Chest, n: u32) -> Option<Self> {
        (n > 0).then_some(Self { kind, n })
    }

    /// Для строки наград: иконка и сколько.
    pub fn item(drop: Option<Self>) -> Option<(&'static str, u32)> {
        drop.map(|d| (d.kind.icon(), d.n))
    }

    /// Положить на Склад.
    pub fn put(drop: Option<Self>, p: &mut Profile) {
        if let Some(d) = drop {
            *p.chests.entry(d.kind).or_default() += d.n;
        }
    }
}

#[derive(Deserialize)]
pub struct ChestDef {
    pub id: Chest,
    pub name: String,
    /// Откуда берётся — подпись на Складе.
    pub from: String,
    /// Сколько предметов снаряжения внутри.
    pub gear: u32,
    /// Веса редкостей: обычная, редкая, эпическая.
    pub rarity: Vec<u32>,
    #[serde(default)]
    pub bonus: Bundle,
}

#[derive(Resource, Deserialize)]
pub struct ChestData {
    pub chests: Vec<ChestDef>,
    /// Сундуков похода за новый этап главы и за босса главы.
    pub stage_chests: u32,
    pub boss_chests: u32,
    /// Сундук Бездны — на каждом таком этаже.
    pub abyss_every: u32,
}

impl ChestData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/chests.json"))
            .expect("data/chests.json корректен")
    }

    pub fn def(&self, kind: Chest) -> &ChestDef {
        self.chests
            .iter()
            .find(|c| c.id == kind)
            .expect("каждый сундук описан в data/chests.json")
    }

    /// Сундуки похода за первую победу на этапе: у босса главы (`…-boss`) их больше.
    pub fn stage(&self, stage_id: &str) -> Option<ChestDrop> {
        let n = if stage_id.ends_with("-boss") {
            self.boss_chests
        } else {
            self.stage_chests
        };
        ChestDrop::new(Chest::Voyage, n)
    }

    /// Сундук Бездны за новый этаж.
    pub fn abyss(&self, floor: u32) -> Option<ChestDrop> {
        ChestDrop::new(
            Chest::Abyss,
            (self.abyss_every > 0 && floor.is_multiple_of(self.abyss_every)) as u32,
        )
    }

    /// Открыть сундук: снаряжение и ресурсы. Предметы ещё не на складе — их кладёт `open`.
    pub fn roll(&self, kind: Chest, gear_data: &GearData, rng: &mut Rng) -> (Vec<Item>, Bundle) {
        let def = self.def(kind);
        let items = (0..def.gear)
            .map(|_| gear_data.loot(&def.rarity, rng))
            .collect();
        (items, def.bonus)
    }
}

/// Что выпало из открытых сундуков — показывает окно открытия (`chest_reveal.rs`).
#[derive(Default)]
pub struct Opened {
    /// Сколько сундуков открыто.
    pub n: u32,
    pub items: Vec<u32>,
    pub bonus: Vec<(&'static str, u32)>,
}

/// Открыть `count` сундуков вида `kind` (сколько есть, не больше). Нечего открыть — `None`.
pub fn open(
    kind: Chest,
    count: u32,
    data: &ChestData,
    gear_data: &GearData,
    gear: &mut Gear,
    profile: &mut Profile,
    rng: &mut Rng,
) -> Option<Opened> {
    let have = profile.chests.get(&kind).copied().unwrap_or(0);
    let n = count.min(have);
    if n == 0 {
        return None;
    }
    let mut opened = Opened { n, ..default() };
    let mut bonus: BTreeMap<&'static str, u32> = BTreeMap::new();
    for _ in 0..n {
        let (items, b) = data.roll(kind, gear_data, rng);
        for item in items {
            opened.items.push(gear.add(item));
        }
        b.put(profile);
        for (k, v) in b.items() {
            *bonus.entry(k).or_default() += v;
        }
    }
    if let Some(left) = profile.chests.get_mut(&kind) {
        *left -= n;
        if *left == 0 {
            profile.chests.remove(&kind);
        }
    }
    opened.bonus = bonus.into_iter().collect();
    Some(opened)
}

pub fn plugin(app: &mut App) {
    app.insert_resource(ChestData::bundled());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn every_chest_is_described_and_opens() {
        let data = ChestData::bundled();
        let gear_data = GearData::bundled();
        let mut gear = Gear::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let mut rng = Rng::new(7);
        for kind in [
            Chest::Voyage,
            Chest::Contracts,
            Chest::Expedition,
            Chest::Abyss,
            Chest::Ruins,
            Chest::Arena,
            Chest::Event,
        ] {
            let def = data.def(kind);
            assert_eq!(def.rarity.len(), gear_data.rarities.len(), "{kind:?}");
            ChestDrop::put(ChestDrop::new(kind, 2), &mut profile);
            let before = gear.items.len();
            let opened = open(
                kind,
                5,
                &data,
                &gear_data,
                &mut gear,
                &mut profile,
                &mut rng,
            )
            .expect("сундуки есть");
            assert_eq!(
                opened.items.len(),
                (def.gear * 2) as usize,
                "открывается сколько есть"
            );
            assert_eq!(gear.items.len() - before, opened.items.len());
            assert!(
                open(
                    kind,
                    1,
                    &data,
                    &gear_data,
                    &mut gear,
                    &mut profile,
                    &mut rng
                )
                .is_none()
            );
            assert!(!profile.chests.contains_key(&kind));
        }
    }

    #[test]
    fn boss_gives_more_voyage_chests_and_abyss_every_fifth() {
        let data = ChestData::bundled();
        assert_eq!(data.stage("1-3").unwrap().n, data.stage_chests);
        assert_eq!(data.stage("1-boss").unwrap().n, data.boss_chests);
        assert!(data.abyss(data.abyss_every).is_some());
        assert!(data.abyss(data.abyss_every + 1).is_none());
    }
}
