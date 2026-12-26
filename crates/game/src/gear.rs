//! Снаряжение: четыре слота, четыре редкости, усиление и Мастерская.
//!
//! Предмет даёт основную характеристику своего слота и доп. свойства (их число зависит от
//! редкости). Усиление +0…+15 без провала: растёт основная характеристика, каждые +3 —
//! одно доп. свойство. Создание и разбор — в Мастерской (её уровень открывает редкости до
//! эпической). Легендарное куют из буревых ядер (`forge`) — слот на выбор, без удачи.
//! Числа — `data/gear.json`.

use std::collections::HashMap;

use battle_core::{Rng, Stats, UnitMods};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::contracts::Deed;
use crate::menu::{MenuRebuild, PARCHMENT, Profile, Toast, pressable, text};
use crate::save::now;
use crate::storage::{SLOT_ICONS, rarity_color};
use crate::style::{Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct GearData {
    pub slots: Vec<SlotDef>,
    pub rarities: Vec<RarityDef>,
    /// Значение одного доп. свойства по характеристикам.
    pub extras: HashMap<String, u32>,
    pub craft: CraftCost,
    /// Цена легендарного предмета: главный расход буревых ядер.
    pub forge: CraftCost,
    pub enhance: EnhanceRules,
    /// Правила слияния снаряжения: 3 одинаковых по слоту и редкости » 1 следующей редкости.
    #[serde(default)]
    pub merge: MergeRules,
    /// Сколько деталей даёт разбор по редкости.
    pub dismantle_details: Vec<u32>,
    /// Сеты снаряжения (2/4 предмета).
    #[serde(default)]
    pub sets: Vec<GearSetDef>,
}

/// Процентные бонусы характеристик от сетов снаряжения.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct StatPct {
    pub hp: f32,
    pub atk: f32,
    pub def: f32,
    pub spd: f32,
}

impl StatPct {
    pub fn add(&mut self, other: &StatPct) {
        self.hp += other.hp;
        self.atk += other.atk;
        self.def += other.def;
        self.spd += other.spd;
    }

    pub fn apply(&self, stats: &mut Stats) {
        let up = |v: u32, p: f32| (v as f32 * (1.0 + p)).round() as u32;
        stats.max_hp = up(stats.max_hp, self.hp);
        stats.atk = up(stats.atk, self.atk);
        stats.def = up(stats.def, self.def);
        stats.spd = up(stats.spd, self.spd);
    }
}

/// Описание сета снаряжения из `data/gear.json`.
#[derive(Clone, Debug, Deserialize)]
pub struct GearSetDef {
    pub id: String,
    pub name: String,
    pub color: [f32; 3],
    pub two_desc: String,
    pub four_desc: String,
    #[serde(default)]
    pub two_pct: StatPct,
    #[serde(default)]
    pub two_mods: UnitMods,
    #[serde(default)]
    pub four_mods: UnitMods,
}

impl GearSetDef {
    pub fn bevy_color(&self) -> Color {
        Color::srgb(self.color[0], self.color[1], self.color[2])
    }
}

/// Строка активного/частичного сета на герое (для отображения в UI).
#[derive(Clone, Debug)]
pub struct ActiveSetBonus {
    pub name: String,
    pub color: Color,
    pub count: usize,
    pub two_desc: String,
    pub four_desc: String,
}

/// Сводка всех сетовых бонусов героя.
#[derive(Clone, Debug, Default)]
pub struct SetBonusSummary {
    pub pct: StatPct,
    pub mods: UnitMods,
    pub active: Vec<ActiveSetBonus>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(default)]
pub struct MergeRules {
    /// Сколько предметов одного слота и редкости нужно для слияния.
    pub need: usize,
    /// Сколько буревых ядер требуется при слиянии в легендарное (0 — без ядер).
    pub legendary_cores: u32,
}

impl Default for MergeRules {
    fn default() -> Self {
        Self {
            need: 3,
            legendary_cores: 0,
        }
    }
}

#[derive(Deserialize)]
pub struct SlotDef {
    pub name: String,
    pub main: String,
    pub base: u32,
    pub per_level: u32,
}

#[derive(Deserialize)]
pub struct RarityDef {
    pub name: String,
    pub extras: usize,
    pub power: f32,
    pub weight: u32,
}

#[derive(Deserialize, Clone, Copy)]
pub struct CraftCost {
    #[serde(default)]
    pub storm_cores: u32,
    pub details: u32,
    pub ether: u32,
    pub silver: u32,
}

impl CraftCost {
    fn items(&self) -> Vec<(&'static str, u32)> {
        [
            ("storm_cores", self.storm_cores),
            ("details", self.details),
            ("ether", self.ether),
            ("silver", self.silver),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect()
    }

    fn affordable(&self, p: &Profile) -> bool {
        p.storm_cores >= self.storm_cores
            && p.details >= self.details
            && p.ether >= self.ether
            && p.silver >= self.silver
    }

    fn pay(&self, p: &mut Profile) {
        p.storm_cores -= self.storm_cores;
        p.details -= self.details;
        p.ether -= self.ether;
        p.silver -= self.silver;
    }
}

#[derive(Deserialize)]
pub struct EnhanceRules {
    pub max: u32,
    pub silver_per_level: u32,
    pub details_per_level: u32,
    pub extra_every: u32,
}

/// Индекс легендарной редкости.
pub const LEGENDARY: usize = 3;

const STATS: [&str; 4] = ["atk", "hp", "def", "spd"];

/// Индекс по весам: `[70, 25, 5]` — первый в 70% случаев.
fn pick(weights: &[u32], rng: &mut Rng) -> usize {
    let total: u32 = weights.iter().sum();
    let mut roll = (rng.next_f32() * total as f32) as u32;
    for (i, &w) in weights.iter().enumerate() {
        if roll < w {
            return i;
        }
        roll -= w;
    }
    0
}

impl GearData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/gear.json"))
            .expect("data/gear.json корректен")
    }

    /// Создать предмет слота; редкость случайна, но не выше `max_rarity` (индекс).
    pub fn craft(&self, slot: usize, max_rarity: usize, rng: &mut Rng, id: u32) -> Item {
        let allowed = &self.rarities[..=max_rarity.min(self.rarities.len() - 1)];
        let weights: Vec<u32> = allowed.iter().map(|r| r.weight).collect();
        let mut item = self.make(slot, pick(&weights, rng), rng);
        item.id = id;
        item
    }

    /// Легендарный предмет слота — за буревые ядра.
    pub fn forge(&self, slot: usize, rng: &mut Rng) -> Item {
        self.make(slot, LEGENDARY, rng)
    }

    /// Предмет из сундука: слот случайный, редкость — по весам сундука (по одному на редкость).
    pub fn loot(&self, weights: &[u32], rng: &mut Rng) -> Item {
        let n = self.slots.len();
        let slot = (rng.next_f32() * n as f32) as usize % n;
        let rarity = pick(weights, rng).min(self.rarities.len() - 1);
        self.make(slot, rarity, rng)
    }

    pub fn set_def(&self, id: &str) -> Option<&GearSetDef> {
        self.sets.iter().find(|s| s.id == id)
    }

    pub fn make_with_set(
        &self,
        slot: usize,
        rarity: usize,
        set: Option<String>,
        rng: &mut Rng,
    ) -> Item {
        let main = &self.slots[slot].main;
        let pool: Vec<&str> = STATS.iter().copied().filter(|s| s != main).collect();
        let extras = (0..self.rarities[rarity].extras)
            .map(|_| {
                (
                    pool[(rng.next_f32() * pool.len() as f32) as usize % pool.len()].to_string(),
                    1,
                )
            })
            .collect();
        let set = set.or_else(|| {
            (!self.sets.is_empty()).then(|| {
                let i = (rng.next_f32() * self.sets.len() as f32) as usize % self.sets.len();
                self.sets[i].id.clone()
            })
        });
        Item {
            id: 0,
            slot,
            rarity,
            level: 0,
            extras,
            set,
        }
    }

    pub fn make(&self, slot: usize, rarity: usize, rng: &mut Rng) -> Item {
        self.make_with_set(slot, rarity, None, rng)
    }

    /// Что даёт предмет: основная характеристика и доп. свойства.
    pub fn stats(&self, item: &Item) -> Stats {
        let slot = &self.slots[item.slot];
        let power = self.rarities[item.rarity].power;
        let mut out = Stats {
            max_hp: 0,
            atk: 0,
            def: 0,
            spd: 0,
        };
        let mut add = |stat: &str, v: u32| match stat {
            "atk" => out.atk += v,
            "hp" => out.max_hp += v,
            "def" => out.def += v,
            _ => out.spd += v,
        };
        add(
            &slot.main,
            ((slot.base + slot.per_level * item.level) as f32 * power).round() as u32,
        );
        for (stat, rank) in &item.extras {
            let v = self.extras.get(stat).copied().unwrap_or(0) * rank;
            add(stat, (v as f32 * power).round() as u32);
        }
        out
    }

    #[allow(dead_code)]
    pub fn enhance_cost(&self, item: &Item) -> (u32, u32) {
        self.enhance_cost_discounted(item, 0.0)
    }

    pub fn enhance_cost_discounted(&self, item: &Item, discount: f32) -> (u32, u32) {
        let next = item.level + 1;
        let k = (1.0 - discount).clamp(0.5, 1.0);
        (
            ((self.enhance.silver_per_level * next) as f32 * k).round() as u32,
            ((self.enhance.details_per_level * next) as f32 * k)
                .round()
                .max(1.0) as u32,
        )
    }

    /// Сколько деталей вложено в усиление предмета до его текущего уровня.
    pub fn invested_details(&self, item: &Item) -> u32 {
        self.enhance.details_per_level * item.level * (item.level + 1) / 2
    }

    /// Сколько серебра вложено в усиление предмета до его текущего уровня.
    pub fn invested_silver(&self, item: &Item) -> u32 {
        self.enhance.silver_per_level * item.level * (item.level + 1) / 2
    }

    /// Строка предмета: «Шторм · Редкая · атака +18 · защита +5 · +3».
    pub fn describe(&self, item: &Item) -> String {
        let s = self.stats(item);
        let mut parts = Vec::new();
        if let Some(set_id) = item.set.as_deref()
            && let Some(set) = self.set_def(set_id)
        {
            parts.push(set.name.clone());
        }
        parts.push(self.rarities[item.rarity].name.clone());
        for (v, name) in [
            (s.atk, "атака"),
            (s.max_hp, "здоровье"),
            (s.def, "защита"),
            (s.spd, "скорость"),
        ] {
            if v > 0 {
                parts.push(format!("{name} +{v}"));
            }
        }
        if item.level > 0 {
            parts.push(format!("+{}", item.level));
        }
        parts.join(" · ")
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: u32,
    pub slot: usize,
    pub rarity: usize,
    /// Усиление +0…+15.
    pub level: u32,
    /// Доп. свойства: характеристика и её ранг (растёт при усилении).
    pub extras: Vec<(String, u32)>,
    /// Принадлежность сету (`storm`, `corsair`, `aether`, `powder`, `bastion`).
    #[serde(default)]
    pub set: Option<String>,
}

/// Склад снаряжения и кто что носит (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Gear {
    pub next_id: u32,
    pub items: Vec<Item>,
    /// Герой → id предметов по слотам.
    pub worn: HashMap<String, [Option<u32>; 4]>,
}

impl Gear {
    pub fn item(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn wearer(&self, id: u32) -> Option<&str> {
        self.worn
            .iter()
            .find(|(_, slots)| slots.contains(&Some(id)))
            .map(|(h, _)| h.as_str())
    }

    pub fn worn_by(&self, hero: &str) -> [Option<u32>; 4] {
        self.worn.get(hero).copied().unwrap_or([None; 4])
    }

    pub fn add(&mut self, mut item: Item) -> u32 {
        self.next_id += 1;
        item.id = self.next_id;
        self.items.push(item);
        self.next_id
    }

    /// Надеть на героя лучшие свободные предметы (по сумме характеристик).
    pub fn equip_best(&mut self, hero: &str, data: &GearData) {
        let mut slots = self.worn_by(hero);
        for (slot, current) in slots.iter_mut().enumerate() {
            let score = |id: u32| {
                self.item(id).map_or(0, |i| {
                    let s = data.stats(i);
                    s.atk * 10 + s.max_hp + s.def * 10 + s.spd * 15
                })
            };
            let best = self
                .items
                .iter()
                .filter(|i| i.slot == slot)
                .filter(|i| self.wearer(i.id).is_none_or(|w| w == hero))
                .max_by_key(|i| score(i.id))
                .map(|i| i.id);
            if let Some(best) = best
                && current.is_none_or(|c| score(best) > score(c))
            {
                *current = Some(best);
            }
        }
        self.worn.insert(hero.to_string(), slots);
    }

    pub fn unequip_all(&mut self, hero: &str) {
        self.worn.remove(hero);
    }

    /// Сколько прибавляет всё надетое на героя.
    pub fn bonus(&self, hero: &str, data: &GearData) -> Stats {
        let mut out = Stats {
            max_hp: 0,
            atk: 0,
            def: 0,
            spd: 0,
        };
        for id in self.worn_by(hero).into_iter().flatten() {
            if let Some(item) = self.item(id) {
                let s = data.stats(item);
                out.max_hp += s.max_hp;
                out.atk += s.atk;
                out.def += s.def;
                out.spd += s.spd;
            }
        }
        out
    }

    /// Бонусы сетов (2 и 4 предмета) на герое.
    pub fn set_summary(&self, hero: &str, data: &GearData) -> SetBonusSummary {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for id in self.worn_by(hero).into_iter().flatten() {
            if let Some(item) = self.item(id)
                && let Some(set_id) = item.set.as_deref()
            {
                *counts.entry(set_id).or_default() += 1;
            }
        }
        let mut out = SetBonusSummary::default();
        for def in &data.sets {
            let count = counts.get(def.id.as_str()).copied().unwrap_or(0);
            if count == 0 {
                continue;
            }
            if count >= 2 {
                out.pct.add(&def.two_pct);
                out.mods.add(&def.two_mods);
            }
            if count >= 4 {
                out.mods.add(&def.four_mods);
            }
            out.active.push(ActiveSetBonus {
                name: def.name.clone(),
                color: def.bevy_color(),
                count,
                two_desc: def.two_desc.clone(),
                four_desc: def.four_desc.clone(),
            });
        }
        out.active.sort_by(|a, b| b.count.cmp(&a.count));
        out
    }

    /// Усилить на +1; каждые `extra_every` уровней растёт одно доп. свойство.
    pub fn enhance(&mut self, id: u32, data: &GearData) -> bool {
        let Some(item) = self.items.iter_mut().find(|i| i.id == id) else {
            return false;
        };
        if item.level >= data.enhance.max {
            return false;
        }
        item.level += 1;
        if item.level.is_multiple_of(data.enhance.extra_every) && !item.extras.is_empty() {
            let n = item.extras.len();
            let k = ((item.level / data.enhance.extra_every) as usize - 1) % n;
            item.extras[k].1 += 1;
        }
        true
    }

    /// Разобрать все не надетые предметы, кроме легендарных. Возвращает детали (усиление возвращается целиком).
    pub fn dismantle_spare(&mut self, data: &GearData) -> (u32, usize) {
        let worn: Vec<u32> = self
            .worn
            .values()
            .flat_map(|s| s.iter().flatten().copied())
            .collect();
        let mut details = 0;
        let mut count = 0;
        self.items.retain(|i| {
            if worn.contains(&i.id) || i.rarity >= LEGENDARY {
                return true;
            }
            details += data.dismantle_details.get(i.rarity).copied().unwrap_or(0);
            details += data.invested_details(i);
            count += 1;
            false
        });
        (details, count)
    }

    /// Свободные (не надетые) предметы, готовые к слиянию: `(слот, редкость, количество)`.
    pub fn mergeable_groups(&self, data: &GearData) -> Vec<(usize, usize, usize)> {
        let need = data.merge.need.max(2);
        let max_r = data.rarities.len().saturating_sub(1);
        let mut groups = Vec::new();
        for rarity in 0..max_r {
            for slot in 0..data.slots.len() {
                let count = self
                    .items
                    .iter()
                    .filter(|i| i.slot == slot && i.rarity == rarity && self.wearer(i.id).is_none())
                    .count();
                if count >= need {
                    groups.push((slot, rarity, count));
                }
            }
        }
        groups
    }

    /// Слить `need` свободных предметов одного `slot` и `rarity` в 1 предмет следующей редкости.
    /// Сохраняет максимальный уровень усиления среди слитых (остальные вложенные детали и серебро
    /// возвращаются целиком).
    pub fn merge_one(
        &mut self,
        slot: usize,
        rarity: usize,
        data: &GearData,
        rng: &mut Rng,
    ) -> Option<MergeResult> {
        let need = data.merge.need.max(2);
        if rarity + 1 >= data.rarities.len() {
            return None;
        }
        let mut candidates: Vec<(usize, u32)> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.slot == slot && i.rarity == rarity && self.wearer(i.id).is_none())
            .map(|(idx, i)| (idx, i.level))
            .collect();
        if candidates.len() < need {
            return None;
        }
        candidates.sort_by_key(|&(_, lvl)| lvl);
        let mut sorted_idx: Vec<usize> = candidates[..need].iter().map(|&(idx, _)| idx).collect();
        sorted_idx.sort_unstable_by(|a, b| b.cmp(a));
        let mut removed = Vec::with_capacity(need);
        for idx in sorted_idx {
            removed.push(self.items.remove(idx));
        }

        let keep_level = removed.iter().map(|i| i.level).max().unwrap_or(0);
        let mut refund_details = 0u32;
        let mut refund_silver = 0u32;
        let mut kept_used = false;
        for item in &removed {
            if !kept_used && item.level == keep_level {
                kept_used = true;
            } else {
                refund_details += data.invested_details(item);
                refund_silver += data.invested_silver(item);
            }
        }

        // Сохраняем преобладающий сет среди слитых предметов (удобно собирать нужный сет).
        let mut set_counts: HashMap<String, usize> = HashMap::new();
        for item in &removed {
            if let Some(s) = &item.set {
                *set_counts.entry(s.clone()).or_default() += 1;
            }
        }
        let majority_set = set_counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(s, _)| s);

        let mut forged = data.make_with_set(slot, rarity + 1, majority_set, rng);
        let id = self.add(forged.clone());
        for _ in 0..keep_level {
            self.enhance(id, data);
        }
        if let Some(updated) = self.item(id) {
            forged = updated.clone();
        }
        Some(MergeResult {
            item: forged,
            refund_details,
            refund_silver,
        })
    }

    /// «Слить всё»: последовательно сливает все доступные тройки свободных предметов (включая каскад).
    pub fn merge_all(&mut self, data: &GearData, rng: &mut Rng) -> MergeBatch {
        let mut batch = MergeBatch::default();
        loop {
            let groups = self.mergeable_groups(data);
            let Some(&(slot, rarity, _)) = groups.first() else {
                break;
            };
            if rarity + 1 >= LEGENDARY && data.merge.legendary_cores > 0 {
                if let Some(&(s, r, _)) = groups.iter().find(|&&(_, r, _)| r + 1 < LEGENDARY)
                    && let Some(res) = self.merge_one(s, r, data, rng)
                {
                    batch.push(res);
                    continue;
                }
                break;
            }
            if let Some(res) = self.merge_one(slot, rarity, data, rng) {
                batch.push(res);
            } else {
                break;
            }
        }
        batch
    }

    /// Предпросмотр каскадного «Слить всё» без изменения `self`: шаги по `(слот, редкость)` и возврат.
    pub fn preview_merge_all(&self, data: &GearData) -> MergePreview {
        let mut sim = self.clone();
        let mut rng = Rng::new(1);
        let need = data.merge.need.max(2);
        let mut counts: Vec<(usize, usize, usize)> = Vec::new();
        let mut refund_details = 0u32;
        let mut refund_silver = 0u32;
        let mut total_created = 0usize;
        loop {
            let groups = sim.mergeable_groups(data);
            let Some(&(mut slot, mut rarity, _)) = groups.first() else {
                break;
            };
            if rarity + 1 >= LEGENDARY && data.merge.legendary_cores > 0 {
                if let Some(&(s, r, _)) = groups.iter().find(|&&(_, r, _)| r + 1 < LEGENDARY) {
                    slot = s;
                    rarity = r;
                } else {
                    break;
                }
            }
            let Some(res) = sim.merge_one(slot, rarity, data, &mut rng) else {
                break;
            };
            total_created += 1;
            refund_details += res.refund_details;
            refund_silver += res.refund_silver;
            if let Some(entry) = counts.iter_mut().find(|(s, r, _)| *s == slot && *r == rarity) {
                entry.2 += 1;
            } else {
                counts.push((slot, rarity, 1));
            }
        }
        let steps = counts
            .into_iter()
            .map(|(slot, from_rarity, merges)| MergeStep {
                slot,
                from_rarity,
                consumed: merges * need,
                created: merges,
            })
            .collect();
        MergePreview {
            steps,
            total_created,
            refund_details,
            refund_silver,
        }
    }
}

/// Итог одного слияния.
pub struct MergeResult {
    pub item: Item,
    pub refund_details: u32,
    pub refund_silver: u32,
}

/// Итог массового «Слить всё».
#[derive(Default)]
pub struct MergeBatch {
    pub created: Vec<Item>,
    pub refund_details: u32,
    pub refund_silver: u32,
}

impl MergeBatch {
    fn push(&mut self, res: MergeResult) {
        self.created.push(res.item);
        self.refund_details += res.refund_details;
        self.refund_silver += res.refund_silver;
    }
}

/// Один шаг предпросмотра слияния: `consumed` предметов `from_rarity` » `created` следующей.
pub struct MergeStep {
    pub slot: usize,
    pub from_rarity: usize,
    pub consumed: usize,
    pub created: usize,
}

/// Предпросмотр того, что именно сольётся при нажатии «Слить всё».
pub struct MergePreview {
    pub steps: Vec<MergeStep>,
    pub total_created: usize,
    pub refund_details: u32,
    pub refund_silver: u32,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(GearData::bundled())
        .init_resource::<Gear>();
}

/// Мастерская в панели отсека: обычное создание, ковка легендарного из ядер, разбор лишнего.
pub fn workshop_section(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GearData,
    max_rarity: usize,
    profile: &Profile,
) {
    let rows = [
        (data.craft, max_rarity, None),
        (data.forge, LEGENDARY, Some(LEGENDARY)),
    ];
    for (cost, best, forge) in rows {
        let can = cost.affordable(profile);
        let color = rarity_color(best);
        p.spawn((
            Node {
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(color.with_alpha(0.16)),
            BorderColor::all(color),
        ))
        .with_children(|card| {
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|line| {
                let name = if forge.is_some() || best == 0 {
                    data.rarities[best].name.clone()
                } else {
                    format!("{} – {}", data.rarities[0].name, data.rarities[best].name)
                };
                line.spawn(crate::style::heading(fonts, name, 15.0, PARCHMENT));
                line.spawn(Node {
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|c| {
                    // Чего не хватает — красным, отдельно по каждому ресурсу.
                    for (kind, n) in cost.items() {
                        let enough = match kind {
                            "storm_cores" => profile.storm_cores >= n,
                            "details" => profile.details >= n,
                            "ether" => profile.ether >= n,
                            _ => profile.silver >= n,
                        };
                        let color = if enough {
                            PARCHMENT
                        } else {
                            Color::srgb(1.0, 0.6, 0.5)
                        };
                        crate::style::costs(c, assets, fonts, &[(kind, n)], 13.0, color);
                    }
                });
            });
            card.spawn(Node {
                column_gap: px(6),
                ..default()
            })
            .with_children(|row| {
                for (slot, icon) in SLOT_ICONS.iter().enumerate() {
                    let act = match forge {
                        Some(_) => GearAct::Forge(slot),
                        None => GearAct::Craft(slot, max_rarity),
                    };
                    let mut b = gear_button(row, can, act);
                    b.with_child(crate::style::icon(assets, icon, 36.0));
                }
            });
        });
    }
    let mut b = gear_button(p, true, GearAct::Dismantle);
    b.with_child(text(fonts, "Разобрать лишнее", true, 13.0, PARCHMENT));
}

#[derive(Clone)]
pub enum GearAct {
    Craft(usize, usize),
    Forge(usize),
    Dismantle,
}

fn gear_button<'a>(
    row: &'a mut ChildSpawnerCommands,
    active: bool,
    act: GearAct,
) -> EntityCommands<'a> {
    let mut button = row.spawn((
        Node {
            flex_grow: 1.0,
            height: px(46),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if active { Look::Dark } else { Look::Off }),
    ));
    if active {
        pressable(&mut button);
        button.observe(move |_: On<PointerClick>, mut commands: Commands| {
            commands.run_system_cached_with(gear_act, act.clone());
        });
    }
    button
}

fn gear_act(
    In(act): In<GearAct>,
    data: Res<GearData>,
    mut gear: ResMut<Gear>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
) {
    match act {
        GearAct::Craft(..) | GearAct::Forge(_) => {
            let mut rng = Rng::new(now() ^ ((gear.next_id as u64) << 20));
            let (cost, item) = match act {
                GearAct::Forge(slot) => (data.forge, data.forge(slot, &mut rng)),
                GearAct::Craft(slot, max) => (data.craft, data.craft(slot, max, &mut rng, 0)),
                GearAct::Dismantle => unreachable!(),
            };
            if !cost.affordable(&profile) {
                return;
            }
            cost.pay(&mut profile);
            let epic = item.rarity >= 2;
            toast.show(&format!(
                "{}: {}",
                data.slots[item.slot].name,
                data.describe(&item)
            ));
            gear.add(item);
            deeds.write(Deed("craft"));
            sfx.write(Sfx(if epic { "ssr" } else { "done" }));
        }
        GearAct::Dismantle => {
            let (details, count) = gear.dismantle_spare(&data);
            if count == 0 {
                toast.show("Разбирать нечего: всё снаряжение надето");
                return;
            }
            profile.details += details;
            toast.show(&format!(
                "Разобрано предметов: {count} · +{details} деталей"
            ));
            sfx.write(Sfx("hammer"));
        }
    }
    rebuild.0 = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crafted_item_respects_rarity_cap_and_slot() {
        let data = GearData::bundled();
        let mut rng = Rng::new(1);
        for _ in 0..50 {
            let item = data.craft(0, 0, &mut rng, 0);
            assert_eq!(item.rarity, 0);
            assert!(data.stats(&item).atk > 0);
        }
    }

    #[test]
    fn enhance_raises_main_stat_and_caps() {
        let data = GearData::bundled();
        let mut gear = Gear::default();
        let id = gear.add(data.craft(1, 0, &mut Rng::new(2), 0));
        let before = data.stats(gear.item(id).unwrap()).max_hp;
        for _ in 0..data.enhance.max {
            assert!(gear.enhance(id, &data));
        }
        assert!(!gear.enhance(id, &data));
        assert!(data.stats(gear.item(id).unwrap()).max_hp > before);
    }

    #[test]
    fn equip_best_and_dismantle_spare() {
        let data = GearData::bundled();
        let mut gear = Gear::default();
        let mut rng = Rng::new(3);
        gear.add(data.craft(0, 2, &mut rng, 0));
        gear.add(data.craft(0, 2, &mut rng, 0));
        gear.equip_best("ren", &data);
        assert!(gear.bonus("ren", &data).atk > 0);
        let (details, count) = gear.dismantle_spare(&data);
        assert_eq!(count, 1);
        assert!(details > 0);
        assert_eq!(gear.items.len(), 1);
    }

    #[test]
    fn legendary_beats_epic_and_is_never_dismantled() {
        let data = GearData::bundled();
        let mut rng = Rng::new(4);
        let epic = data.make(0, 2, &mut rng);
        let legend = data.forge(0, &mut rng);
        assert!(data.stats(&legend).atk > data.stats(&epic).atk);
        assert_eq!(legend.extras.len(), 4);
        // Мастерская с любым уровнем легендарное не даёт — только ядра.
        assert!((0..200).all(|_| data.craft(0, 9, &mut rng, 0).rarity < LEGENDARY));
        let mut gear = Gear::default();
        gear.add(legend);
        assert_eq!(gear.dismantle_spare(&data), (0, 0));
    }

    #[test]
    fn merge_three_same_slot_and_rarity_preserves_level_and_refunds() {
        let data = GearData::bundled();
        let mut gear = Gear::default();
        let mut rng = Rng::new(7);
        let a = gear.add(data.make(0, 0, &mut rng));
        let b = gear.add(data.make(0, 0, &mut rng));
        let c = gear.add(data.make(0, 0, &mut rng));
        gear.enhance(a, &data);
        gear.enhance(a, &data);
        gear.enhance(a, &data); // +3
        gear.enhance(b, &data); // +1
        let _ = c;
        let expected_refund_details = data.invested_details(gear.item(b).unwrap());
        let expected_refund_silver = data.invested_silver(gear.item(b).unwrap());

        let res = gear
            .merge_one(0, 0, &data, &mut rng)
            .expect("3 обычных сливаются");
        assert_eq!(res.item.slot, 0);
        assert_eq!(res.item.rarity, 1);
        assert_eq!(res.item.level, 3);
        assert_eq!(res.refund_details, expected_refund_details);
        assert_eq!(res.refund_silver, expected_refund_silver);
        assert_eq!(gear.items.len(), 1);
    }

    #[test]
    fn merge_all_cascades_up_to_legendary_and_skips_worn() {
        let data = GearData::bundled();
        let mut gear = Gear::default();
        let mut rng = Rng::new(9);
        for _ in 0..9 {
            gear.add(data.make(1, 0, &mut rng));
        }
        for _ in 0..2 {
            gear.add(data.make(1, 2, &mut rng));
        }
        let worn_id = gear.add(data.make(1, 0, &mut rng));
        gear.worn
            .insert("ren".into(), [None, Some(worn_id), None, None]);

        let preview = gear.preview_merge_all(&data);
        assert!(preview.total_created >= 5);
        assert!(!preview.steps.is_empty());

        let batch = gear.merge_all(&data, &mut rng);
        assert_eq!(batch.created.len(), preview.total_created);
        assert!(batch.created.iter().any(|i| i.rarity == LEGENDARY));
        assert!(gear.item(worn_id).is_some(), "надетый предмет не тронут");
        assert_eq!(gear.items.len(), 2, "остались надетый и 1 легендарный");
    }

    #[test]
    fn gear_sets_activate_two_and_four_piece_and_keep_majority_on_merge() {
        let data = GearData::bundled();
        let mut gear = Gear::default();
        let mut rng = Rng::new(11);
        let mut ids = [None; 4];
        for slot in 0..4 {
            let item = data.make_with_set(slot, 1, Some("corsair".into()), &mut rng);
            ids[slot] = Some(gear.add(item));
        }
        gear.worn.insert("ren".into(), ids);
        let summary = gear.set_summary("ren", &data);
        assert!((summary.pct.atk - 0.15).abs() < 1e-5);
        assert!((summary.mods.lifesteal - 0.15).abs() < 1e-5);

        // Слияние 2 «Шторм» + 1 «Эфир» сохраняет сет «Шторм».
        let mut g2 = Gear::default();
        g2.add(data.make_with_set(0, 0, Some("storm".into()), &mut rng));
        g2.add(data.make_with_set(0, 0, Some("storm".into()), &mut rng));
        g2.add(data.make_with_set(0, 0, Some("aether".into()), &mut rng));
        let merged = g2.merge_one(0, 0, &data, &mut rng).unwrap();
        assert_eq!(merged.item.set.as_deref(), Some("storm"));
    }
}
