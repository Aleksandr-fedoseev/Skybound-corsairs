//! Экипаж: герои на борту, их уровни и отряд из четырёх на бой.
//!
//! Уровень покупается за судовые журналы и серебро — так добыча из боёв превращается в силу.
//! Потолок уровня пока один для всех (1★); звёзды и слияние будут позже.

use std::collections::HashMap;

use battle_core::{Element, FRONT_SLOTS, Role, UnitDef};
use bevy::prelude::*;
use game_data::{GameData, HeroClass, HeroDef, HeroRank};
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::BattleScreen;
use crate::contracts::Deed;
use crate::gear::{Gear, GearData};
use crate::menu::{
    GOLD, MUTED, PARCHMENT, Profile, Toast, bottom_nav, pressable, spawn_toast, text,
};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

/// Медальон героя в ленте отряда.
const CHIP: f32 = 60.0;
/// Иконка умения в латунном кольце.
const SKILL_RING: f32 = 76.0;
/// Верх области героя: под заголовком экрана.
const HERO_TOP: f32 = 108.0;
const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);
const BETTER: Color = Color::srgb(0.55, 0.88, 0.55);

/// Настройки экипажа: `data/crew.json`.
#[derive(Resource, Deserialize, Clone)]
pub struct CrewData {
    pub start_team: Vec<String>,
    /// Кто за какую главу приходит в команду (решение №76); вступает он сценой после босса.
    #[serde(default)]
    pub arrivals: HashMap<String, u32>,
    pub team_size: usize,
    /// Прибавка к базовым HP, атаке и защите героев ранга UR (например, 0.1 = +10%).
    #[serde(default)]
    pub ur_stat_bonus: f32,
    /// Опорные точки «уровень → журналов за следующий уровень» (из концепта); между ними
    /// цена растёт плавно, в одно и то же число раз за уровень.
    pub journal_steps: Vec<(u32, f32)>,
    /// Серебро за уровень: `silver_per_level × текущий уровень`.
    pub silver_per_level: u32,
    /// Звёзды 1★–6★: потолок уровня, цена слияния, прибавка к характеристикам.
    pub stars: Vec<StarRule>,
    /// С этой звезды ульта сильнее во столько раз.
    pub ult_boost_from_star: u32,
    pub ult_boost: f32,
    /// С этой звезды перезарядка спецатаки на ход короче (но не меньше минимума).
    pub skill_cut_from_star: u32,
    pub skill_min_cooldown: u32,
    /// Пассивка сильнее со звёздами (решение #136): «с этой звезды — во столько раз».
    #[serde(default)]
    pub passive_boost: Vec<(u32, f32)>,
    pub skills: SkillRules,
}

impl CrewData {
    /// Прибавка к характеристикам за ранг героя (SSR: 0, UR: `ur_stat_bonus`).
    pub fn rank_stat_bonus(&self, rank: HeroRank) -> f32 {
        match rank {
            HeroRank::Ssr => 0.0,
            HeroRank::Ur => self.ur_stat_bonus,
        }
    }

    /// Во сколько раз пассивка сильнее на этих звёздах.
    pub fn passive_power(&self, stars: u32) -> f32 {
        self.passive_boost
            .iter()
            .rev()
            .find(|(from, _)| stars >= *from)
            .map_or(1.0, |(_, k)| *k)
    }
}

/// Умения: атака, спецатака, ульта — уровни 1–10.
#[derive(Deserialize, Clone)]
pub struct SkillRules {
    /// Прибавка силы за уровень: атака, спецатака, ульта.
    pub bonus_per_level: [f32; 3],
    /// На этих уровнях спецатака перезаряжается на ход быстрее.
    pub cooldown_cut_at: Vec<u32>,
    /// Лоций за переход с уровня N на N+1 (индекс N−1).
    pub charts: Vec<u32>,
    pub silver_per_level: u32,
}

#[derive(Deserialize, Clone, Copy)]
pub struct StarRule {
    pub star: u32,
    pub level_cap: u32,
    /// Сколько копий самого героя нужно, чтобы дойти до этой звезды.
    pub copies: u32,
    /// Сколько копий других героев той же стихии (корма).
    pub fodder: u32,
    /// Прибавка ко всем характеристикам (0.2 = +20%).
    pub stat_bonus: f32,
    /// Потолок уровня умений.
    pub skill_cap: u32,
}

/// Что уйдёт на слияние: свои копии и копии других героев той же стихии.
#[derive(Debug, PartialEq, Eq)]
pub struct MergePlan {
    pub to: u32,
    pub own: u32,
    pub fodder: Vec<(String, u32)>,
    /// Носовые фигуры вместо недостающего корма — их списывает тот, кто сливает.
    pub figureheads: u32,
}

/// Слияние на следующую звезду глазами игрока: сколько мест и чем они заполнены.
#[derive(Debug, Clone)]
pub struct MergeView {
    pub to: u32,
    /// Своих копий нужно и есть.
    pub own_need: u32,
    pub own_have: u32,
    /// Мест под корм и кто их займёт (id героя на каждую копию; лишние свои — тоже).
    pub fodder_need: u32,
    pub fodder: Vec<String>,
    /// Устаревшее поле (фигуры больше не используются в слиянии).
    pub figureheads: u32,
    #[allow(dead_code)]
    pub figureheads_have: u32,
    pub element: Element,
    #[allow(dead_code)]
    pub candidates: Vec<(String, u32)>,
}

impl MergeView {
    pub fn ready(&self) -> bool {
        self.own_have >= self.own_need && self.fodder_have() >= self.fodder_need
    }

    pub fn fodder_have(&self) -> u32 {
        self.fodder.len() as u32 + self.figureheads
    }

    /// Сколько мест заполнено и сколько всего: «3/5».
    pub fn progress(&self) -> (u32, u32) {
        (
            self.own_have.min(self.own_need) + self.fodder_have(),
            self.own_need + self.fodder_need,
        )
    }
}

/// Цена перехода на следующий уровень.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelCost {
    pub journals: u32,
    pub silver: u32,
}

impl CrewData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/crew.json"))
            .expect("data/crew.json корректен")
    }

    pub fn max_stars(&self) -> u32 {
        self.stars.last().map_or(1, |r| r.star)
    }

    pub fn rule(&self, star: u32) -> StarRule {
        self.stars
            .iter()
            .find(|r| r.star == star)
            .or(self.stars.last())
            .copied()
            .expect("в data/crew.json есть звёзды")
    }

    pub fn level_cap(&self, stars: u32) -> u32 {
        self.rule(stars).level_cap
    }

    pub fn skill_cap(&self, stars: u32) -> u32 {
        self.rule(stars).skill_cap
    }

    /// Цена умения с уровня `level` на следующий: лоции и серебро.
    pub fn skill_cost(&self, level: u32) -> (u32, u32) {
        let charts = self
            .skills
            .charts
            .get(level.saturating_sub(1) as usize)
            .or(self.skills.charts.last())
            .copied()
            .unwrap_or(1);
        (charts, self.skills.silver_per_level * level)
    }

    /// Боец для боя: уровень, затем звёзды — прибавка к характеристикам, ульта, перезарядка.
    pub fn hero_unit(&self, hero: &HeroDef, level: u32, stars: u32, skills: [u32; 3]) -> UnitDef {
        let mut unit = hero.to_unit(level);
        let power =
            |i: usize| 1.0 + self.skills.bonus_per_level[i] * skills[i].saturating_sub(1) as f32;
        scale_ability(&mut unit.basic, power(0));
        if let Some(skill) = &mut unit.skill {
            scale_ability(skill, power(1));
            let cuts = self
                .skills
                .cooldown_cut_at
                .iter()
                .filter(|l| skills[1] >= **l)
                .count() as u32;
            skill.cooldown = skill
                .cooldown
                .saturating_sub(cuts)
                .max(self.skill_min_cooldown);
        }
        if let Some(ult) = &mut unit.ultimate {
            scale_ability(ult, power(2));
        }
        let k = (1.0 + self.rank_stat_bonus(hero.rank)) * (1.0 + self.rule(stars).stat_bonus);
        let boost = |v: u32| (v as f32 * k).round() as u32;
        unit.stats.max_hp = boost(unit.stats.max_hp);
        unit.stats.atk = boost(unit.stats.atk);
        unit.stats.def = boost(unit.stats.def);
        if stars >= self.ult_boost_from_star
            && let Some(ult) = &mut unit.ultimate
        {
            for e in &mut ult.effects {
                if let Some(multiplier) = e.effect.damage_mut() {
                    *multiplier *= self.ult_boost;
                }
            }
        }
        if let Some(p) = &mut unit.passive {
            p.passive.scale(self.passive_power(stars));
        }
        if stars >= self.skill_cut_from_star
            && let Some(skill) = &mut unit.skill
        {
            skill.cooldown = skill
                .cooldown
                .saturating_sub(1)
                .max(self.skill_min_cooldown);
        }
        unit
    }

    /// Сколько стоит поднять героя с уровня `level` на `level + 1`.
    pub fn level_cost(&self, level: u32) -> LevelCost {
        let steps = &self.journal_steps;
        let journals = match steps.windows(2).find(|w| level <= w[1].0) {
            Some(w) => {
                let ((l0, j0), (l1, j1)) = (w[0], w[1]);
                let t = (level.max(l0) - l0) as f32 / (l1 - l0) as f32;
                j0 * (j1 / j0).powf(t)
            }
            None => steps.last().map_or(0.0, |s| s.1),
        };
        LevelCost {
            journals: journals.round() as u32,
            silver: self.silver_per_level * level,
        }
    }
}

/// Сила урона и лечения умения растёт в `k` раз.
fn scale_ability(ability: &mut battle_core::Ability, k: f32) {
    for e in &mut ability.effects {
        if let Some(v) = e.effect.damage_mut() {
            *v *= k;
        }
        if let Some(v) = e.effect.heal_mut() {
            *v *= k;
        }
    }
}

/// Нанятый герой: уровень, звёзды, умения и лишние копии (идут на слияние).
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Owned {
    level: u32,
    copies: u32,
    #[serde(default = "first_star")]
    stars: u32,
    /// Уровни умений: атака, спецатака, ульта.
    #[serde(default = "first_skills")]
    skills: [u32; 3],
}

fn first_skills() -> [u32; 3] {
    [1, 1, 1]
}

fn first_star() -> u32 {
    1
}

/// Боец отряда для боя.
#[derive(Clone, Debug)]
pub struct Member {
    pub id: String,
    pub level: u32,
    pub stars: u32,
    pub skills: [u32; 3],
    /// Прибавка от надетого снаряжения.
    pub gear: battle_core::Stats,
    /// Процентные бонусы от сетов снаряжения (2/4).
    pub set_pct: crate::gear::StatPct,
    /// Боевые модификаторы (сеты, реликвии, пробуждение).
    pub mods: battle_core::UnitMods,
    /// Прибавка от корабля, если стихия героя — его.
    pub ship_boost: crate::ship::Boost,
}

/// Герои на борту и отряд. Стартовый отряд уже в команде, остальных нанимают в Таверне.
#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct Roster {
    heroes: HashMap<String, Owned>,
    pub team: Vec<String>,
    /// Построение: сколько первых мест отряда — фронт (решение #140).
    #[serde(default = "default_front")]
    pub front: usize,
}

fn default_front() -> usize {
    FRONT_SLOTS
}

/// Построения отряда: фронт, название, подпись.
/// Краткий бонус построения — в тонкой плашке над палубой (решение #141, макет A1).
fn shape_bonus(front: usize) -> String {
    let pct = |x: f32| (x * 100.0).round() as u32;
    match front {
        3 => format!("Стена: фронт −{}% урона", pct(battle_core::WALL_GUARD)),
        1 => format!("Остриё: тыл +{}% урона", pct(battle_core::SPEAR_POWER)),
        _ => format!("Клин: ульты отряда +{}%", pct(battle_core::WEDGE_ENERGY)),
    }
}

pub const SHAPES: [(usize, &str, &str); 3] = [
    (3, "Стена", "3–1"),
    (2, "Клин", "2–2"),
    (1, "Остриё", "1–3"),
];

impl Roster {
    /// Забыть героев, которых больше нет в игре (Вик убран, решение #209): иначе бой с ними не соберётся.
    pub fn forget_removed(&mut self, data: &game_data::GameData) {
        self.heroes.retain(|id, _| data.hero(id).is_some());
        self.team.retain(|id| data.hero(id).is_some());
    }

    pub fn new(crew: &CrewData) -> Self {
        Self {
            heroes: crew
                .start_team
                .iter()
                .map(|id| {
                    (
                        id.clone(),
                        Owned {
                            level: 1,
                            copies: 0,
                            stars: 1,
                            skills: [1, 1, 1],
                        },
                    )
                })
                .collect(),
            team: crew.start_team.clone(),
            front: FRONT_SLOTS,
        }
    }

    /// Герои в команде, по алфавиту id (порядок не зависит от HashMap).
    pub fn owned(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.heroes.keys().cloned().collect();
        ids.sort();
        ids
    }

    /// Копий хватает на следующую звезду (корм для 3★+ проверяет `merge_plan`).
    pub fn star_copies_ready(&self, id: &str, crew: &CrewData) -> bool {
        let stars = self.stars(id);
        stars < crew.max_stars() && self.copies(id) >= crew.rule(stars + 1).copies
    }

    pub fn owns(&self, id: &str) -> bool {
        self.heroes.contains_key(id)
    }

    pub fn level(&self, id: &str) -> u32 {
        self.heroes.get(id).map_or(1, |h| h.level)
    }

    pub fn copies(&self, id: &str) -> u32 {
        self.heroes.get(id).map_or(0, |h| h.copies)
    }

    pub fn take_copies(&mut self, id: &str, n: u32) {
        if let Some(h) = self.heroes.get_mut(id) {
            h.copies = h.copies.saturating_sub(n);
        }
    }

    /// Герой из Таверны: новый — в команду, уже нанятый — копией. `true`, если новый.
    pub fn recruit(&mut self, id: &str) -> bool {
        match self.heroes.get_mut(id) {
            Some(hero) => {
                hero.copies += 1;
                false
            }
            None => {
                self.heroes.insert(
                    id.to_string(),
                    Owned {
                        level: 1,
                        copies: 0,
                        stars: 1,
                        skills: [1, 1, 1],
                    },
                );
                true
            }
        }
    }

    pub fn stars(&self, id: &str) -> u32 {
        self.heroes.get(id).map_or(1, |h| h.stars)
    }

    pub fn skills(&self, id: &str) -> [u32; 3] {
        self.heroes.get(id).map_or([1, 1, 1], |h| h.skills)
    }

    fn raise_skill(&mut self, id: &str, i: usize) {
        if let Some(h) = self.heroes.get_mut(id) {
            h.skills[i] += 1;
        }
    }

    pub fn team_members(&self) -> Vec<Member> {
        self.members(&self.team)
    }

    /// Герои по списку — как они выйдут в бой (без бонусов снаряжения).
    pub fn members(&self, ids: &[String]) -> Vec<Member> {
        ids.iter()
            .map(|id| Member {
                id: id.clone(),
                level: self.level(id),
                stars: self.stars(id),
                skills: self.skills(id),
                gear: battle_core::Stats {
                    max_hp: 0,
                    atk: 0,
                    def: 0,
                    spd: 0,
                },
                set_pct: crate::gear::StatPct::default(),
                mods: battle_core::UnitMods::default(),
                ship_boost: crate::ship::Boost::default(),
            })
            .collect()
    }

    /// Что нужно на следующую звезду и что из этого уже есть: свои копии и копии других героев
    /// (сначала герои той же стихии, затем остальные герои, затем лишние свои; без «кораблей»/фигур).
    /// `None` — звёзд больше нет.
    pub fn merge_view(
        &self,
        data: &GameData,
        crew: &CrewData,
        id: &str,
        _figureheads: u32,
    ) -> Option<MergeView> {
        let hero = data.hero(id)?;
        let stars = self.stars(id);
        if stars >= crew.max_stars() {
            return None;
        }
        let rule = crew.rule(stars + 1);
        let own = self.copies(id);
        let mut others: Vec<(&String, bool, u32)> = data
            .heroes
            .iter()
            .filter(|h| h.id != id)
            .filter_map(|h| {
                let copies = self.copies(&h.id);
                (copies > 0).then_some((&h.id, h.element == hero.element, copies))
            })
            .collect();
        // Сначала герои той же стихии, потом остальные; внутри группы — у кого копий больше.
        others.sort_by_key(|(hid, same_el, copies)| (!*same_el, u32::MAX - copies, (*hid).clone()));
        let mut fodder = Vec::new();
        for (other, _, copies) in others {
            for _ in 0..copies {
                if fodder.len() < rule.fodder as usize {
                    fodder.push(other.clone());
                }
            }
        }
        let spare = own.saturating_sub(rule.copies);
        for _ in 0..spare {
            if fodder.len() < rule.fodder as usize {
                fodder.push(id.to_string());
            }
        }
        let candidates = data
            .heroes
            .iter()
            .filter_map(|h| {
                let n = if h.id == id {
                    spare
                } else {
                    self.copies(&h.id)
                };
                (n > 0).then_some((h.id.clone(), n))
            })
            .collect();
        Some(MergeView {
            to: stars + 1,
            own_need: rule.copies,
            own_have: own,
            fodder_need: rule.fodder,
            fodder,
            figureheads: 0,
            figureheads_have: 0,
            element: hero.element,
            candidates,
        })
    }

    pub fn merge_plan(
        &self,
        data: &GameData,
        crew: &CrewData,
        id: &str,
        figureheads: u32,
    ) -> Result<MergePlan, String> {
        let view = self
            .merge_view(data, crew, id, figureheads)
            .ok_or("Максимум звёзд или нет такого героя")?;
        if view.own_have < view.own_need {
            return Err(format!(
                "Нужно копий героя: {}, есть {}",
                view.own_need, view.own_have
            ));
        }
        if !view.ready() {
            return Err(format!(
                "Не хватает корма: ещё {} копий героев стихии «{}» или своих",
                view.fodder_need - view.fodder_have(),
                element_label(view.element)
            ));
        }
        let mut fodder: Vec<(String, u32)> = Vec::new();
        let mut own = view.own_need;
        for f in &view.fodder {
            if f == id {
                own += 1;
            } else if let Some((_, n)) = fodder.iter_mut().find(|(g, _)| g == f) {
                *n += 1;
            } else {
                fodder.push((f.clone(), 1));
            }
        }
        Ok(MergePlan {
            to: view.to,
            own,
            fodder,
            figureheads: view.figureheads,
        })
    }

    /// Построить план слияния из выбранных вручную копий корма.
    pub fn merge_plan_with_fodder(
        &self,
        crew: &CrewData,
        id: &str,
        chosen_fodder: &[String],
    ) -> Result<MergePlan, String> {
        let stars = self.stars(id);
        if stars >= crew.max_stars() {
            return Err("Максимум звёзд".into());
        }
        let rule = crew.rule(stars + 1);
        let own_have = self.copies(id);
        if own_have < rule.copies {
            return Err(format!(
                "Нужно копий героя: {}, есть {}",
                rule.copies, own_have
            ));
        }
        if chosen_fodder.len() != rule.fodder as usize {
            return Err(format!(
                "Выберите ещё {} героев для слияния",
                (rule.fodder as usize).saturating_sub(chosen_fodder.len())
            ));
        }
        let mut own = rule.copies;
        let mut fodder: Vec<(String, u32)> = Vec::new();
        for f in chosen_fodder {
            if f == id {
                own += 1;
            } else if let Some((_, n)) = fodder.iter_mut().find(|(g, _)| g == f) {
                *n += 1;
            } else {
                fodder.push((f.clone(), 1));
            }
        }
        if own > own_have {
            return Err("Не хватает копий этого героя".into());
        }
        for (other, need) in &fodder {
            if self.copies(other) < *need {
                return Err("Не хватает копий выбранного героя".into());
            }
        }
        Ok(MergePlan {
            to: stars + 1,
            own,
            fodder,
            figureheads: 0,
        })
    }

    /// Провести слияние по плану.
    pub fn merge(&mut self, id: &str, plan: &MergePlan) {
        if let Some(hero) = self.heroes.get_mut(id) {
            hero.copies -= plan.own;
            hero.stars = plan.to;
        }
        for (other, n) in &plan.fodder {
            if let Some(h) = self.heroes.get_mut(other) {
                h.copies -= n;
            }
        }
    }
}

/// Герой, открытый в карточке.
#[derive(Resource, Default)]
pub(crate) struct Selected(pub Option<String>);

/// Фильтр сетки героев по классу (решение #125); `None` — все.
#[derive(Resource, Default)]
struct ClassFilter(Option<HeroClass>);

/// Открытое окно умения в карточке героя: 0 — атака, 1 — умение, 2 — ульта.
#[derive(Resource, Default)]
struct SkillOpen(Option<usize>);

/// Выбранные вручную герои-копии для слотов слияния в Алтаре возвышения.
#[derive(Resource, Default, Clone)]
struct MergePicks {
    hero: Option<String>,
    fodder: Vec<String>,
}

/// Экран надо собрать заново: уровень вырос или отряд изменился.
#[derive(Resource, Default)]
struct CrewDirty(bool);

/// Экран расстановки открыт; `slot` — выбранное место в отряде (0–3).
#[derive(Resource, Default)]
pub(crate) struct Formation {
    open: bool,
    slot: Option<usize>,
    /// Прокрутка экрана: держится, пока экран пересобирается после перестановки.
    scroll: f32,
}

impl Formation {
    /// Открыть расстановку (с карты — из окна целей этапа).
    pub(crate) fn open_now(&mut self) {
        *self = Formation {
            open: true,
            ..default()
        };
    }
}

/// Прокручиваемая область расстановки.
#[derive(Component)]
struct FormationScroll;

/// Архив героев открыт: все герои игры, и те, кто ещё не пришёл в команду.
#[derive(Resource, Default)]
struct Archive {
    open: bool,
    /// Прокрутка сетки: держится, пока смотрят карточку героя из архива.
    scroll: f32,
}

/// Прокручиваемая сетка архива.
#[derive(Component)]
struct ArchiveScroll;

/// Прокручиваемая сетка резерва на экране Экипажа.
#[derive(Component)]
struct ReserveScroll;

/// Прокрутка резерва на экране Экипажа: держится при возврате со страницы героя.
#[derive(Resource, Default)]
struct ReserveScrollY(f32);

/// Сколько палец прошёл с нажатия по сетке героев — протяжка не открывает карточку.
#[derive(Resource, Default)]
struct TileDrag(f32);

/// Дальше этого (px) — прокрутка, а не нажатие на героя.
const TAP_SLOP: f32 = 12.0;

/// Вертикальная прокрутка списков (архив, резерв).
type VerticalScrolled = Or<(With<ArchiveScroll>, With<ReserveScroll>)>;

fn formation_wheel(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut v_lists: Query<&mut ScrollPosition, (VerticalScrolled, Without<FormationScroll>)>,
    mut h_lists: Query<&mut ScrollPosition, With<FormationScroll>>,
) {
    for ev in wheel.read() {
        let step = match ev.unit {
            bevy::input::mouse::MouseScrollUnit::Line => ev.y * 40.0,
            bevy::input::mouse::MouseScrollUnit::Pixel => ev.y,
        };
        for mut pos in &mut v_lists {
            pos.0.y = (pos.0.y - step).max(0.0);
        }
        for mut pos in &mut h_lists {
            pos.0.x = (pos.0.x - step).max(0.0);
        }
    }
}

fn remember_archive_scroll(
    lists: Query<&ScrollPosition, With<ArchiveScroll>>,
    mut archive: ResMut<Archive>,
) {
    for pos in &lists {
        if archive.scroll != pos.0.y {
            archive.scroll = pos.0.y;
        }
    }
}

fn remember_formation_scroll(
    lists: Query<&ScrollPosition, With<FormationScroll>>,
    mut formation: ResMut<Formation>,
) {
    for pos in &lists {
        if formation.scroll != pos.0.x {
            formation.scroll = pos.0.x;
        }
    }
}

fn remember_reserve_scroll(
    lists: Query<&ScrollPosition, With<ReserveScroll>>,
    mut scroll: ResMut<ReserveScrollY>,
) {
    for pos in &lists {
        if scroll.0 != pos.0.y {
            scroll.0 = pos.0.y;
        }
    }
}

#[derive(Component)]
struct CrewRoot;

/// Живой герой на карточке и странице: едва заметно дышит (у каждого свой ритм).
#[derive(Component)]
struct Alive {
    phase: f32,
    /// Высота картинки: дыхание тянет вверх от ног, ноги стоят на месте.
    height: f32,
    still: bool,
}

impl Alive {
    fn new(id: &str, height: f32, owned: bool) -> Self {
        let phase = id.bytes().map(f32::from).sum::<f32>() * 0.37;
        Self {
            phase,
            height,
            still: !owned,
        }
    }
}

/// Насколько вытягивается фигура на вдохе (доля роста).
const BREATH: f32 = 0.004;

fn breathe(time: Res<Time>, mut heroes: Query<(&Alive, &mut UiTransform)>) {
    let t = time.elapsed_secs();
    for (alive, mut transform) in &mut heroes {
        if alive.still {
            continue;
        }
        // Едва заметно: сильнее — и большой портрет «подпрыгивает». Живые стойки — потом из видео.
        let b = (t * 1.2 + alive.phase).sin();
        let scale = Vec2::new(1.0 - 0.0015 * b, 1.0 + BREATH * b);
        transform.scale = scale;
        transform.translation = Val2::px(0.0, -(scale.y - 1.0) * alive.height * 0.5);
    }
}

pub fn plugin(app: &mut App) {
    let mut initial_formation = Formation::default();
    if std::env::var("SKYBOUND_SCREEN").as_deref() == Ok("formation") {
        initial_formation.open = true;
    }
    let initial_selected = Selected(std::env::var("SKYBOUND_HERO").ok());
    let initial_skill = SkillOpen(
        if std::env::var_os("SKYBOUND_SCREENSHOT").is_some()
            && std::env::var("SKYBOUND_MERGE").as_deref() == Ok("1")
        {
            Some(MERGE_SLOT)
        } else {
            None
        },
    );
    let initial_tab = match std::env::var("SKYBOUND_CREW_TAB").as_deref() {
        Ok("gear") => CrewTab::Gear,
        _ => CrewTab::Hero,
    };
    app.insert_resource(initial_selected)
        .init_resource::<CrewDirty>()
        .insert_resource(initial_formation)
        .init_resource::<Archive>()
        .init_resource::<ReserveScrollY>()
        .init_resource::<TileDrag>()
        .init_resource::<LevelHold>()
        .init_resource::<Dragging>()
        .insert_resource(initial_tab)
        .init_resource::<ClassFilter>()
        .insert_resource(initial_skill)
        .init_resource::<MergePicks>()
        .add_systems(OnEnter(Screen::Crew), spawn_crew)
        .add_systems(
            OnExit(Screen::Crew),
            |mut f: ResMut<Formation>, mut a: ResMut<Archive>, mut r: ResMut<ReserveScrollY>| {
                *f = Formation::default();
                *a = Archive::default();
                r.0 = 0.0;
            },
        )
        .add_systems(
            Update,
            (
                rebuild_crew,
                breathe,
                formation_wheel,
                remember_formation_scroll,
                remember_archive_scroll,
                remember_reserve_scroll,
                hold_level_up,
            )
                .run_if(in_state(Screen::Crew)),
        );
}

pub(crate) fn role_label(role: Role) -> &'static str {
    match role {
        Role::Gunner => "Канонир",
        Role::Duelist => "Дуэлянт",
        Role::Boarder => "Абордажник",
        Role::Navigator => "Штурман",
        Role::Medic => "Корабельный врач",
        Role::WindShaman => "Шаманка ветров",
        Role::Saboteur => "Саботажник",
        Role::Bard => "Бард",
        Role::Berserker => "Берсерк",
    }
}

pub(crate) fn element_label(element: Element) -> &'static str {
    match element {
        Element::Wind => "ветер",
        Element::Lightning => "молния",
        Element::Powder => "порох",
        Element::Steel => "сталь",
        Element::Mist => "туман",
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_crew(
    mut commands: Commands,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    crew: Res<CrewData>,
    roster: Res<Roster>,
    profile: Res<Profile>,
    screen: Res<BattleScreen>,
    mut selected: ResMut<Selected>,
    extras: CrewExtras,
    power: crate::power::Power,
) {
    // Экипаж открывается сеткой героев; страница героя — по тапу (кроме dev-переменной).
    if std::env::var("SKYBOUND_HERO").is_err() {
        selected.0 = None;
    }
    build(
        &mut commands,
        &assets,
        &fonts,
        &crew,
        &roster,
        &profile,
        &screen.data,
        selected.0.as_deref(),
        &extras,
        &extras.formation,
        &|id: &str| extras.exps.is_away(id),
        &PowerInfo::new(&power, &roster, profile.figureheads),
    );
}

/// Для экрана Экипажа: мощь отряда с кораблём и каждого нанятого героя, фигуры для слияния.
struct PowerInfo {
    figureheads: u32,
    /// Сила отряда — уже вместе с кораблём.
    team: u32,
    heroes: HashMap<String, u32>,
}

impl PowerInfo {
    fn new(power: &crate::power::Power, roster: &Roster, figureheads: u32) -> Self {
        Self {
            figureheads,
            team: power.team(),
            heroes: roster
                .owned()
                .into_iter()
                .map(|id| {
                    let p = power.hero(&id);
                    (id, p)
                })
                .collect(),
        }
    }

    fn hero(&self, id: &str) -> u32 {
        self.heroes.get(id).copied().unwrap_or(0)
    }
}

/// Дополнительные ресурсы для экрана Экипажа и карточки героя.
#[derive(bevy::ecs::system::SystemParam)]
struct CrewExtras<'w> {
    gear: Res<'w, Gear>,
    gear_data: Res<'w, GearData>,
    tab: Res<'w, CrewTab>,
    filter: Res<'w, ClassFilter>,
    skill_open: Res<'w, SkillOpen>,
    merge_picks: Res<'w, MergePicks>,
    formation: Res<'w, Formation>,
    archive: Res<'w, Archive>,
    reserve_scroll: Res<'w, ReserveScrollY>,
    exps: Res<'w, crate::expeditions::Expeditions>,
    relics: (Res<'w, crate::relics::Relics>, Res<'w, crate::relics::RelicData>),
    captain: (Res<'w, crate::captain::Captain>, Res<'w, crate::captain::CaptainData>),
}

/// Вкладка карточки героя.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
enum CrewTab {
    #[default]
    Hero,
    Gear,
}

/// Надетый предмет для компактного иконочного отображения во вкладке «Снаряжение».
struct WornItem {
    id: u32,
    stats: battle_core::Stats,
    level: u32,
    rarity: usize,
    set: Option<(String, Color)>,
    cost: (u32, u32),
    maxed: bool,
}

/// Снаряжение героя для вкладки.
struct GearInfo {
    tab: CrewTab,
    /// По слотам: имя слота и надетый предмет.
    slots: Vec<(String, Option<WornItem>)>,
    /// Активные и частичные бонусы сетов снаряжения.
    sets: Vec<crate::gear::ActiveSetBonus>,
    /// Реликвия (5-й слот): (id, имя, описание), если надета; и сколько всего реликвий открыто.
    relic: Option<(String, String, String)>,
    relics_owned: usize,
    /// Строка пробуждения на звёздах 3★/5★/6★.
    awakening: String,
    silver: u32,
    details: u32,
    stock: usize,
}

fn gear_info(
    view: &CrewExtras,
    profile: &Profile,
    roster: &Roster,
    game: &GameData,
    hero: &str,
) -> GearInfo {
    let worn = view.gear.worn_by(hero);
    let data = &view.gear_data;
    let summary = view.gear.set_summary(hero, data);
    let discount = view.captain.0.perks(&view.captain.1).enhance_discount;
    let relic = view
        .relics
        .0
        .worn_by(hero)
        .and_then(|rid| view.relics.1.get(rid))
        .map(|r| (r.id.clone(), r.name.clone(), r.desc.clone()));
    let awakening = game
        .hero(hero)
        .map(|h| crate::relics::awakening_summary(h.role, roster.stars(hero)))
        .unwrap_or_default();
    GearInfo {
        tab: *view.tab,
        slots: data
            .slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let item = worn[i].and_then(|id| view.gear.item(id)).map(|item| {
                    let set = item
                        .set
                        .as_deref()
                        .and_then(|sid| data.set_def(sid))
                        .map(|s| (s.name.clone(), s.bevy_color()));
                    WornItem {
                        id: item.id,
                        stats: data.stats(item),
                        level: item.level,
                        rarity: item.rarity,
                        set,
                        cost: data.enhance_cost_discounted(item, discount),
                        maxed: item.level >= data.enhance.max,
                    }
                });
                (slot.name.clone(), item)
            })
            .collect(),
        sets: summary.active,
        relic,
        relics_owned: view.relics.0.owned.len(),
        awakening,
        silver: profile.silver,
        details: profile.details,
        stock: view.gear.items.len(),
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_crew(
    mut commands: Commands,
    mut dirty: ResMut<CrewDirty>,
    roots: Query<Entity, With<CrewRoot>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    crew: Res<CrewData>,
    roster: Res<Roster>,
    profile: Res<Profile>,
    screen: Res<BattleScreen>,
    selected: Res<Selected>,
    extras: CrewExtras,
    power: crate::power::Power,
) {
    if !dirty.0 {
        return;
    }
    dirty.0 = false;
    for root in &roots {
        commands.entity(root).despawn();
    }
    build(
        &mut commands,
        &assets,
        &fonts,
        &crew,
        &roster,
        &profile,
        &screen.data,
        selected.0.as_deref(),
        &extras,
        &extras.formation,
        &|id: &str| extras.exps.is_away(id),
        &PowerInfo::new(&power, &roster, profile.figureheads),
    );
}

#[allow(clippy::too_many_arguments)]
fn build(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    crew: &CrewData,
    roster: &Roster,
    profile: &Profile,
    data: &GameData,
    selected: Option<&str>,
    extras: &CrewExtras,
    formation: &Formation,
    away: &dyn Fn(&str) -> bool,
    power: &PowerInfo,
) {
    commands
        .spawn((
            CrewRoot,
            DespawnOnExit(Screen::Crew),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|root| {
            if formation.open {
                // Полноэкранный фон палубы корабля под верхней и нижней панелями (макет A1).
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(0),
                        left: px(0),
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    ImageNode::new(assets.load("battle/deck.jpg")),
                    Pickable::IGNORE,
                ));
            }
            style::top_bar(
                root,
                assets,
                fonts,
                &[
                    ("journals", profile.journals),
                    ("charts", profile.charts),
                    ("silver", profile.silver),
                ],
            );
            if formation.open {
                formation_view(
                    root,
                    assets,
                    fonts,
                    data,
                    roster,
                    power,
                    (formation.slot, formation.scroll),
                    away,
                );
                bottom_nav(root, assets, fonts, Screen::Crew);
                spawn_toast(root, fonts);
                return;
            }
            let hero = selected.and_then(|id| data.hero(id));
            if hero.is_none() && extras.archive.open {
                archive_view(
                    root,
                    assets,
                    fonts,
                    data,
                    roster,
                    crew,
                    power,
                    (extras.filter.0, extras.archive.scroll),
                );
                bottom_nav(root, assets, fonts, Screen::Crew);
                spawn_toast(root, fonts);
                return;
            }
            let Some(hero) = hero else {
                // Вариант C: боевой отряд крупными карточками сверху + резерв на небе ниже.
                style::title(root, fonts, "Экипаж", 56.0);
                hero_grid(
                    root,
                    assets,
                    fonts,
                    data,
                    roster,
                    crew,
                    power,
                    (extras.filter.0, extras.reserve_scroll.0),
                );
                crate::help::corner(root, fonts, "crew", 60.0, 12.0);
                bottom_nav(root, assets, fonts, Screen::Crew);
                spawn_toast(root, fonts);
                return;
            };
            style::title(root, fonts, "Экипаж", 56.0);
            crate::help::corner(root, fonts, "hero", 60.0, 12.0);
            back_button(
                root,
                fonts,
                if extras.archive.open {
                    "« Архив"
                } else {
                    "« Экипаж"
                },
            );
            {
                let merge = roster.merge_view(data, crew, &hero.id, profile.figureheads);
                let gear = gear_info(extras, profile, roster, data, &hero.id);
                let skill_open = extras.skill_open.0;
                let picked_fodder: Vec<String> = if extras.merge_picks.hero.as_deref() == Some(hero.id.as_str()) {
                    extras.merge_picks.fodder.clone()
                } else {
                    Vec::new()
                };
                details(
                    root,
                    assets,
                    fonts,
                    data,
                    crew,
                    roster,
                    profile,
                    hero,
                    merge,
                    &picked_fodder,
                    gear,
                    power.hero(&hero.id),
                    skill_open,
                );
            }
            // Лента героев над нижней панелью: тап — выбрать.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(86),
                    left: px(6),
                    right: px(6),
                    height: px(80),
                    padding: UiRect::horizontal(px(14)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Tile),
            ))
            .with_children(|rail| {
                for hero in data.heroes.iter().filter(|h| roster.owns(&h.id)) {
                    roster_chip(
                        rail,
                        assets,
                        hero,
                        roster,
                        selected == Some(hero.id.as_str()),
                    );
                }
            });
            bottom_nav(root, assets, fonts, Screen::Crew);
            spawn_toast(root, fonts);
        });
}

/// Карточки на небе (вариант C): тонкая панель отряда, 4 крупные карточки боевого отряда
/// (модели строго в рамках) и прокручиваемый резерв команды с фильтром классов ниже.
#[allow(clippy::too_many_arguments)]
fn hero_grid(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    roster: &Roster,
    crew: &CrewData,
    power: &PowerInfo,
    (filter, scroll): (Option<HeroClass>, f32),
) {
    // 1. Тонкая плавающая панель отряда прямо под заголовком.
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(108),
            left: px(10),
            right: px(10),
            height: px(46),
            padding: UiRect::horizontal(px(12)),
            column_gap: px(8),
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.11, 0.18, 0.88)),
        BorderColor::all(Color::srgb(0.86, 0.68, 0.30)),
        BoxShadow::new(
            Color::srgba(0.0, 0.0, 0.0, 0.42),
            px(0),
            px(3),
            px(0),
            px(8),
        ),
    ))
    .with_children(|bar| {
        bar.spawn(style::heading(fonts, "ОТРЯД", 15.0, BRIGHT));
        crate::power::badge(bar, assets, fonts, power.team, 17.5, GOLD);
        bar.spawn(Node {
            margin: UiRect::left(Val::Auto),
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|buttons| {
            let mut open = buttons.spawn((
                Node {
                    height: px(32),
                    padding: UiRect::horizontal(px(12)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Go),
            ));
            open.with_child(style::heading(fonts, "Расстановка", 13.5, Color::WHITE));
            pressable(&mut open);
            open.observe(
                |_: On<PointerClick>,
                 mut formation: ResMut<Formation>,
                 mut dirty: ResMut<CrewDirty>| {
                    *formation = Formation {
                        open: true,
                        ..default()
                    };
                    dirty.0 = true;
                },
            );
            let mut archive = buttons.spawn((
                Node {
                    height: px(32),
                    padding: UiRect::horizontal(px(12)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Dark),
            ));
            archive.with_child(style::heading(fonts, "Архив", 13.5, BRIGHT));
            pressable(&mut archive);
            archive.observe(
                |_: On<PointerClick>,
                 mut archive: ResMut<Archive>,
                 mut dirty: ResMut<CrewDirty>| {
                    *archive = Archive {
                        open: true,
                        ..default()
                    };
                    dirty.0 = true;
                },
            );
        });
    });

    // 2. Зона боевого отряда: 4 высокие карточки с золотой рамкой на живом небе.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(162),
        left: px(10),
        right: px(10),
        column_gap: px(8),
        ..default()
    })
    .with_children(|row| {
        for slot in 0..crew.team_size {
            if let Some(hero) = roster.team.get(slot).and_then(|id| data.hero(id)) {
                hero_tile(
                    row,
                    assets,
                    fonts,
                    hero,
                    roster,
                    power.hero(&hero.id),
                    None,
                    roster
                        .merge_view(data, crew, &hero.id, power.figureheads)
                        .is_some_and(|v| v.ready()),
                    CardKind::Squad,
                );
            } else {
                empty_squad_tile(row, fonts);
            }
        }
    });

    // 3. Зона резерва: показываем фильтр и сетку, когда на борту есть герои сверх боевого отряда.
    let reserve: Vec<&HeroDef> = data
        .heroes
        .iter()
        .filter(|h| roster.owns(&h.id) && !roster.team.contains(&h.id))
        .collect();
    if reserve.is_empty() {
        return;
    }

    class_filter_row(root, assets, fonts, filter, 438.0);
    let mut list = root.spawn((
        ReserveScroll,
        Node {
            position_type: PositionType::Absolute,
            top: px(486),
            left: px(10),
            right: px(10),
            bottom: px(86),
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::FlexStart,
            column_gap: px(8),
            row_gap: px(10),
            padding: UiRect::bottom(px(8)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        ScrollPosition(Vec2::new(0.0, scroll)),
    ));
    list.observe(
        |ev: On<PointerDrag>,
         mut lists: Query<&mut ScrollPosition, With<ReserveScroll>>,
         mut drag: ResMut<TileDrag>| {
            drag.0 += ev.delta.length();
            for mut pos in &mut lists {
                pos.0.y = (pos.0.y - ev.delta.y).max(0.0);
            }
        },
    );
    list.with_children(|grid| {
        for hero in reserve
            .into_iter()
            .filter(|h| filter.is_none_or(|c| h.class == c))
        {
            hero_tile(
                grid,
                assets,
                fonts,
                hero,
                roster,
                power.hero(&hero.id),
                None,
                roster
                    .merge_view(data, crew, &hero.id, power.figureheads)
                    .is_some_and(|v| v.ready()),
                CardKind::Reserve,
            );
        }
    });
}

/// Пустое место в боевом отряде: тап открывает «Расстановку».
fn empty_squad_tile(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let mut tile = parent.spawn((
        Node {
            width: px(124),
            height: px(266),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(6),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.11, 0.18, 0.62)),
        BorderColor::all(Color::srgba(0.86, 0.68, 0.30, 0.55)),
    ));
    tile.with_children(|t| {
        t.spawn(style::heading(fonts, "+", 38.0, PARCHMENT));
        t.spawn(text(fonts, "в отряд", false, 12.0, MUTED));
    });
    pressable(&mut tile);
    tile.observe(
        |_: On<PointerClick>, mut formation: ResMut<Formation>, mut dirty: ResMut<CrewDirty>| {
            *formation = Formation {
                open: true,
                ..default()
            };
            dirty.0 = true;
        },
    );
}

/// Архив героев: все герои игры сеткой. Кто ещё не в команде — притушен, с главой, за которую
/// придёт; тап — карточка героя с умениями и пассивкой.
#[allow(clippy::too_many_arguments)]
fn archive_view(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    roster: &Roster,
    crew: &CrewData,
    power: &PowerInfo,
    (filter, scroll): (Option<HeroClass>, f32),
) {
    let owned = data.heroes.iter().filter(|h| roster.owns(&h.id)).count();
    style::title(
        root,
        fonts,
        &format!("Архив героев · {owned}/{}", data.heroes.len()),
        56.0,
    );
    let mut back = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(58),
            left: px(10),
            height: px(42),
            padding: UiRect::horizontal(px(14)),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
    ));
    back.with_child(style::heading(fonts, "« Экипаж", 16.0, BRIGHT));
    pressable(&mut back);
    back.observe(
        |_: On<PointerClick>, mut archive: ResMut<Archive>, mut dirty: ResMut<CrewDirty>| {
            *archive = Archive::default();
            dirty.0 = true;
        },
    );
    class_filter_row(root, assets, fonts, filter, 112.0);
    // Сначала команда, затем UR выше SSR и по главе прихода.
    let mut heroes: Vec<&HeroDef> = data
        .heroes
        .iter()
        .filter(|h| filter.is_none_or(|c| h.class == c))
        .collect();
    heroes.sort_by_key(|h| {
        (
            !roster.owns(&h.id),
            !h.rank.is_ur(),
            crew.arrivals.get(&h.id).copied().unwrap_or(0),
        )
    });
    let mut list = root.spawn((
        ArchiveScroll,
        Node {
            position_type: PositionType::Absolute,
            top: px(164),
            left: px(10),
            right: px(10),
            bottom: px(90),
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::FlexStart,
            column_gap: px(8),
            row_gap: px(10),
            padding: UiRect::bottom(px(8)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        ScrollPosition(Vec2::new(0.0, scroll)),
    ));
    list.observe(
            |ev: On<PointerDrag>,
             mut lists: Query<&mut ScrollPosition, With<ArchiveScroll>>,
             mut drag: ResMut<TileDrag>| {
                drag.0 += ev.delta.length();
                for mut pos in &mut lists {
                    pos.0.y = (pos.0.y - ev.delta.y).max(0.0);
                }
            },
        );
    list.with_children(|grid| {
        for hero in heroes {
            hero_tile(
                grid,
                assets,
                fonts,
                hero,
                roster,
                power.hero(&hero.id),
                crew.arrivals.get(&hero.id).copied(),
                roster.owns(&hero.id)
                    && roster
                        .merge_view(data, crew, &hero.id, power.figureheads)
                        .is_some_and(|v| v.ready()),
                CardKind::Archive,
            );
        }
    });
}

/// Цвет фронта на палубе расстановки — тёплое золото.
const FRONT_RIM: Color = Color::srgb(0.96, 0.78, 0.30);
/// Цвет тыла на палубе расстановки — небесно-голубой.
const BACK_RIM: Color = Color::srgb(0.42, 0.80, 0.98);

/// Позиция одного места на палубе (макет A1 — шахматный строй).
#[derive(Clone, Copy)]
struct DeckSpot {
    slot: usize,
    x: f32,
    pad_y: f32,
    pad_w: f32,
    pad_h: f32,
    hero_h: f32,
    front: bool,
}

/// Координаты четырёх мест на палубе 540×960 для каждого построения (шахматный строй без
/// перекрытия героев и табличек).
fn deck_spots(front: usize) -> [DeckSpot; 4] {
    match front {
        // Стена (3–1): тройка фронта на носовой части палубы, тыл по центру ближе к зрителю.
        3 => [
            DeckSpot {
                slot: 0,
                x: 92.0,
                pad_y: 500.0,
                pad_w: 128.0,
                pad_h: 40.0,
                hero_h: 174.0,
                front: true,
            },
            DeckSpot {
                slot: 1,
                x: 270.0,
                pad_y: 438.0,
                pad_w: 128.0,
                pad_h: 40.0,
                hero_h: 168.0,
                front: true,
            },
            DeckSpot {
                slot: 2,
                x: 448.0,
                pad_y: 500.0,
                pad_w: 128.0,
                pad_h: 40.0,
                hero_h: 174.0,
                front: true,
            },
            DeckSpot {
                slot: 3,
                x: 270.0,
                pad_y: 650.0,
                pad_w: 146.0,
                pad_h: 44.0,
                hero_h: 168.0,
                front: false,
            },
        ],
        // Остриё (1–3): один боец во фронте на носу, тройка тыла веером по палубе.
        1 => [
            DeckSpot {
                slot: 0,
                x: 270.0,
                pad_y: 448.0,
                pad_w: 144.0,
                pad_h: 44.0,
                hero_h: 172.0,
                front: true,
            },
            DeckSpot {
                slot: 1,
                x: 92.0,
                pad_y: 632.0,
                pad_w: 132.0,
                pad_h: 42.0,
                hero_h: 180.0,
                front: false,
            },
            DeckSpot {
                slot: 2,
                x: 270.0,
                pad_y: 652.0,
                pad_w: 132.0,
                pad_h: 42.0,
                hero_h: 166.0,
                front: false,
            },
            DeckSpot {
                slot: 3,
                x: 448.0,
                pad_y: 632.0,
                pad_w: 132.0,
                pad_h: 42.0,
                hero_h: 180.0,
                front: false,
            },
        ],
        // Клин (2–2): двое фронта на палубе ближе к центру, двое тыла шире по краям ниже.
        _ => [
            DeckSpot {
                slot: 0,
                x: 186.0,
                pad_y: 506.0,
                pad_w: 142.0,
                pad_h: 44.0,
                hero_h: 184.0,
                front: true,
            },
            DeckSpot {
                slot: 1,
                x: 354.0,
                pad_y: 506.0,
                pad_w: 142.0,
                pad_h: 44.0,
                hero_h: 184.0,
                front: true,
            },
            DeckSpot {
                slot: 2,
                x: 92.0,
                pad_y: 646.0,
                pad_w: 148.0,
                pad_h: 46.0,
                hero_h: 192.0,
                front: false,
            },
            DeckSpot {
                slot: 3,
                x: 448.0,
                pad_y: 646.0,
                pad_w: 148.0,
                pad_h: 46.0,
                hero_h: 192.0,
                front: false,
            },
        ],
    }
}

/// Расстановка (макет A1 — «Шахматный строй + витраж»): живая палуба во весь экран,
/// герои в полный рост на овальных подставках фронта/тыла и лента витражных карточек резерва.
#[allow(clippy::too_many_arguments)]
fn formation_view(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    roster: &Roster,
    power: &PowerInfo,
    (picked, scroll): (Option<usize>, f32),
    away: &dyn Fn(&str) -> bool,
) {
    style::title(root, fonts, "Расстановка", 56.0);
    crate::help::corner(root, fonts, "formation", 60.0, 12.0);

    // Кнопка «« Экипаж» слева от заголовка.
    let mut back = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(58),
            left: px(10),
            height: px(42),
            padding: UiRect::horizontal(px(14)),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
    ));
    back.with_child(style::heading(fonts, "« Экипаж", 15.5, BRIGHT));
    pressable(&mut back);
    back.observe(
        |_: On<PointerClick>, mut formation: ResMut<Formation>, mut dirty: ResMut<CrewDirty>| {
            *formation = Formation::default();
            dirty.0 = true;
        },
    );

    // Переключатель построений: Стена (3–1), Клин (2–2), Остриё (1–3).
    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(108),
        left: px(10),
        right: px(10),
        column_gap: px(8),
        ..default()
    })
    .with_children(|row| {
        for (front, name, _) in SHAPES {
            let on = roster.front == front;
            let mut b = row.spawn((
                Node {
                    height: px(42),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    padding: UiRect::horizontal(px(12)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(if on {
                    Color::srgb(0.85, 0.48, 0.14)
                } else {
                    Color::srgba(0.07, 0.10, 0.17, 0.90)
                }),
                BorderColor::all(if on {
                    Color::srgb(0.98, 0.82, 0.42)
                } else {
                    Color::srgb(0.86, 0.68, 0.30)
                }),
                BoxShadow::new(
                    Color::srgba(0.0, 0.0, 0.0, if on { 0.38 } else { 0.28 }),
                    px(0),
                    px(2),
                    px(0),
                    px(6),
                ),
            ));
            b.with_children(|c| {
                c.spawn(style::heading(
                    fonts,
                    name,
                    15.5,
                    if on { Color::WHITE } else { BRIGHT },
                ));
                shape_dots_styled(c, front, on);
            });
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut roster: ResMut<Roster>,
                      mut formation: ResMut<Formation>,
                      mut dirty: ResMut<CrewDirty>| {
                    roster.front = front;
                    formation.slot = None;
                    dirty.0 = true;
                },
            );
        }
    });

    // Тонкая плашка бонуса построения и общей силы отряда.
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(156),
            left: px(10),
            right: px(10),
            height: px(30),
            padding: UiRect::horizontal(px(12)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(9)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.07, 0.10, 0.17, 0.90)),
        BorderColor::all(Color::srgb(0.86, 0.68, 0.30)),
        BoxShadow::new(
            Color::srgba(0.0, 0.0, 0.0, 0.35),
            px(0),
            px(2),
            px(0),
            px(6),
        ),
    ))
    .with_children(|bar| {
        bar.spawn(text(fonts, shape_bonus(roster.front), true, 12.5, BRIGHT));
        crate::power::badge(bar, assets, fonts, power.team, 15.5, GOLD);
    });

    // Сцена палубы: 4 места в шахматном строе, отсортированы по глубине (верхние рисуются раньше).
    let mut spots = deck_spots(roster.front);
    spots.sort_by(|a, b| a.pad_y.total_cmp(&b.pad_y));
    for spot in spots {
        formation_slot(
            root,
            assets,
            fonts,
            data,
            roster,
            spot,
            picked == Some(spot.slot),
        );
    }

    // Мягкое затемнение у нижнего края палубы, чтобы витражные карточки резерва чётко читались.
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(686),
            left: px(0),
            right: px(0),
            bottom: px(86),
            ..default()
        },
        BackgroundGradient(vec![
            LinearGradient::to_bottom(vec![
                ColorStop::new(Color::srgba(0.04, 0.05, 0.09, 0.0), percent(0)),
                ColorStop::new(Color::srgba(0.04, 0.05, 0.09, 0.68), percent(35)),
                ColorStop::new(Color::srgba(0.04, 0.05, 0.09, 0.88), percent(100)),
            ])
            .into(),
        ]),
        Pickable::IGNORE,
    ));

    // Нижняя лента резерва (витражные карточки). Героя с палубы можно бросить сюда — уйдёт в резерв.
    let reserve: Vec<&HeroDef> = data
        .heroes
        .iter()
        .filter(|h| roster.owns(&h.id) && !roster.team.contains(&h.id))
        .collect();

    let mut bench_strip = root.spawn((
        FormationScroll,
        Node {
            position_type: PositionType::Absolute,
            top: px(704),
            left: px(10),
            right: px(10),
            height: px(160),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
            overflow: Overflow::scroll_x(),
            ..default()
        },
        ScrollPosition(Vec2::new(scroll, 0.0)),
    ));
    bench_strip.observe(
        |ev: On<PointerDrag>,
         dragging: Res<Dragging>,
         mut lists: Query<&mut ScrollPosition, With<FormationScroll>>| {
            if dragging.0.is_some() {
                return;
            }
            for mut pos in &mut lists {
                pos.0.x = (pos.0.x - ev.delta.x).max(0.0);
            }
        },
    );
    bench_strip.observe(
        |_: On<PointerDragDrop>,
         mut dragging: ResMut<Dragging>,
         mut roster: ResMut<Roster>,
         mut toast: ResMut<Toast>,
         mut dirty: ResMut<CrewDirty>| {
            let Some((id, Some(_))) = dragging.0.take() else {
                return;
            };
            if roster.team.len() <= 1 {
                toast.show("В отряде нужен хотя бы один герой");
                return;
            }
            roster.team.retain(|h| *h != id);
            dirty.0 = true;
        },
    );
    bench_strip.with_children(|bench| {
        if reserve.is_empty() {
            bench
                .spawn((
                    Node {
                        width: percent(100),
                        height: px(152),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(14)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.08, 0.13, 0.56)),
                    BorderColor::all(Color::srgba(0.86, 0.68, 0.30, 0.40)),
                    Pickable::IGNORE,
                ))
                .with_child(text(
                    fonts,
                    "Все герои в отряде · перетащите героя сюда, чтобы снять",
                    false,
                    12.5,
                    MUTED,
                ));
            return;
        }
        for hero in reserve {
            formation_bench_card(bench, assets, fonts, hero, away(&hero.id));
        }
    });
}

/// Витражная карточка героя в ленте резерва расстановки (макет A1).
fn formation_bench_card(
    bench: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    hero: &HeroDef,
    busy: bool,
) {
    let id = hero.id.clone();
    let glow = crate::view::element_color(hero.element);
    let glass = element_glass(hero.element);
    let rim = if busy {
        Color::srgba(0.62, 0.54, 0.38, 0.65)
    } else if hero.rank.is_ur() {
        style::RANK_UR_BORDER
    } else {
        Color::srgb(0.88, 0.70, 0.32)
    };
    let border_w = 2.0;

    let mut card = bench.spawn((
        Node {
            width: px(124),
            height: px(156),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BoxShadow::new(
            Color::srgba(0.0, 0.0, 0.0, 0.42),
            px(0),
            px(3),
            px(0),
            px(8),
        ),
    ));
    card.with_children(|t| {
        // Тёмно-витражная подложка с мягким сиянием стихии.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(border_w),
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.13, 0.82)),
            Pickable::IGNORE,
        ));
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(border_w),
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_bottom(vec![
                    ColorStop::new(glass.with_alpha(if busy { 0.18 } else { 0.42 }), percent(0)),
                    ColorStop::new(glass.with_alpha(if busy { 0.06 } else { 0.16 }), percent(55)),
                    ColorStop::new(Color::srgba(0.04, 0.05, 0.09, 0.0), percent(100)),
                ])
                .into(),
            ]),
            Pickable::IGNORE,
        ));

        // Фигура героя строго внутри рамки карточки.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(border_w),
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                height: px(208),
                margin: UiRect::top(px(4)),
                flex_shrink: 0.0,
                ..default()
            },
            Alive::new(&hero.id, 208.0, !busy),
            ImageNode {
                image: assets.load(format!("ui/full_{}.png", hero.id)),
                color: if busy {
                    Color::srgba(0.42, 0.44, 0.50, 0.85)
                } else {
                    Color::WHITE
                },
                ..default()
            },
            Pickable::IGNORE,
        ));

        // Нижняя градиентная подложка под имя.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                padding: UiRect::new(px(4), px(4), px(16), px(5)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(1),
                border_radius: BorderRadius::bottom(px(10)),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_bottom(vec![
                    ColorStop::new(Color::srgba(0.05, 0.05, 0.08, 0.0), percent(0)),
                    ColorStop::new(Color::srgba(0.05, 0.05, 0.08, 0.78), percent(48)),
                    ColorStop::new(Color::srgba(0.05, 0.05, 0.08, 0.94), percent(100)),
                ])
                .into(),
            ]),
            Pickable::IGNORE,
        ))
        .with_children(|info| {
            info.spawn(style::heading(
                fonts,
                hero.name.clone(),
                14.5,
                if busy { MUTED } else { BRIGHT },
            ));
            if busy {
                info.spawn(text(fonts, "в экспедиции", false, 10.5, MUTED));
            }
        });

        // Скруглённая золотая рамка поверх обрезанного контента.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                right: px(0),
                bottom: px(0),
                border: UiRect::all(px(border_w)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BorderColor::all(rim),
            Pickable::IGNORE,
        ));

        // Значок стихии в левом верхнем углу.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(5),
                left: px(5),
                width: px(22),
                height: px(22),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.13, 0.88)),
            BorderColor::all(glow.with_alpha(if busy { 0.45 } else { 0.85 })),
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                width: px(14),
                height: px(14),
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/element_{}.png", element_id(hero.element)))),
            Pickable::IGNORE,
        ));

        // Значок класса в правом верхнем углу.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(5),
                right: px(5),
                width: px(24),
                height: px(24),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.13, 0.88)),
            BorderColor::all(rim),
            Pickable::IGNORE,
        ))
        .with_child(class_icon(assets, hero.class, 16.0));

        // Значок ранга (UR / SSR) по центру сверху.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(6),
                left: px(0),
                right: px(0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| style::rank_badge(row, fonts, hero.rank, 9.5));
    });
    pressable(&mut card);
    if !busy {
        draggable(&mut card, assets, &id, None);
    }
    card.observe(
        move |_: On<PointerClick>,
              exps: Res<crate::expeditions::Expeditions>,
              crew: Res<CrewData>,
              mut roster: ResMut<Roster>,
              mut formation: ResMut<Formation>,
              mut toast: ResMut<Toast>,
              mut dirty: ResMut<CrewDirty>| {
            if exps.is_away(&id) {
                toast.show("Герой в экспедиции — вернётся, тогда поставим");
                return;
            }
            let team = &mut roster.team;
            let at = team.iter().position(|h| *h == id);
            match (formation.slot, at) {
                (Some(slot), Some(j)) if slot < team.len() => team.swap(slot, j),
                (Some(slot), None) if slot < team.len() => team[slot] = id.clone(),
                (Some(_), Some(_)) => {}
                (_, None) if team.len() < crew.team_size => team.push(id.clone()),
                (None, Some(j)) => {
                    formation.slot = Some(j);
                    dirty.0 = true;
                    return;
                }
                _ => {
                    toast.show("Отряд полон — выберите место на палубе или перетащите героя");
                    return;
                }
            }
            formation.slot = None;
            dirty.0 = true;
        },
    );
}

/// Светлая палитра «витражного стекла» по стихии (единая для Экипажа и резерва Расстановки).
fn element_glass(element: Element) -> Color {
    match element {
        Element::Wind => Color::srgb(0.46, 0.88, 0.66),
        Element::Lightning => Color::srgb(0.56, 0.68, 0.98),
        Element::Powder => Color::srgb(0.98, 0.62, 0.34),
        Element::Steel => Color::srgb(0.88, 0.72, 0.44),
        Element::Mist => Color::srgb(0.76, 0.88, 1.0),
    }
}

/// Схема построения на кнопке: ряд фронта сверху (золотом), ряд тыла снизу.
pub(crate) fn shape_dots(parent: &mut ChildSpawnerCommands, front: usize) {
    shape_dots_styled(parent, front, false);
}

fn shape_dots_styled(parent: &mut ChildSpawnerCommands, front: usize, active: bool) {
    let front_color = if active {
        Color::srgb(1.0, 0.93, 0.58)
    } else {
        GOLD
    };
    let back_color = if active {
        Color::srgba(0.95, 0.92, 0.85, 0.72)
    } else {
        Color::srgba(0.78, 0.76, 0.72, 0.78)
    };
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(3),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|rows| {
            for (count, color) in [(front, front_color), (4 - front, back_color)] {
                rows.spawn((
                    Node {
                        column_gap: px(4),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    for _ in 0..count {
                        row.spawn((
                            Node {
                                width: px(7),
                                height: px(7),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(color),
                            Pickable::IGNORE,
                        ));
                    }
                });
            }
        });
}

/// Место на палубе в расстановке: светящийся овал (золото — фронт, голубой — тыл),
/// герой в полный рост и табличка с классом, именем и меткой «Ф»/«Т».
#[allow(clippy::too_many_arguments)]
fn formation_slot(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    roster: &Roster,
    spot: DeckSpot,
    picked: bool,
) {
    let slot = spot.slot;
    let hero = roster.team.get(slot).and_then(|id| data.hero(id));
    let rim = if spot.front { FRONT_RIM } else { BACK_RIM };
    let pad_fill = if picked {
        rim.with_alpha(0.32)
    } else if spot.front {
        Color::srgba(0.16, 0.12, 0.06, 0.46)
    } else {
        Color::srgba(0.06, 0.14, 0.22, 0.48)
    };
    // Ноги героя стоят чуть ниже центра овала — естественная перспектива на палубе.
    let feet_offset = 4.0;
    let hero_top = spot.pad_y + feet_offset - spot.hero_h;
    let pad_local_top = spot.hero_h - feet_offset - spot.pad_h * 0.5;
    let tag_local_top = pad_local_top + spot.pad_h + 4.0;
    let total_h = tag_local_top + 26.0;

    let mut cell = root.spawn(Node {
        position_type: PositionType::Absolute,
        left: px(spot.x - spot.pad_w * 0.5),
        top: px(hero_top),
        width: px(spot.pad_w),
        height: px(total_h),
        ..default()
    });
    cell.with_children(|c| {
        // 1. Светящаяся овальная подставка на досках палубы.
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(pad_local_top),
                left: px(0),
                width: px(spot.pad_w),
                height: px(spot.pad_h),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(if picked { 3.0 } else { 2.0 })),
                border_radius: BorderRadius::MAX_ELLIPTICAL,
                ..default()
            },
            BackgroundColor(pad_fill),
            BorderColor::all(if picked { Color::WHITE } else { rim }),
            BoxShadow::new(
                rim.with_alpha(if picked { 0.72 } else { 0.42 }),
                px(0),
                px(0),
                px(if picked { 4 } else { 1 }),
                px(if picked { 16 } else { 10 }),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|pad| {
            // Тонкое внутреннее кольцо для объёма.
            pad.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(4),
                    left: px(6),
                    right: px(6),
                    bottom: px(4),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::MAX_ELLIPTICAL,
                    ..default()
                },
                BorderColor::all(rim.with_alpha(if picked { 0.65 } else { 0.35 })),
                Pickable::IGNORE,
            ));
            if hero.is_none() {
                pad.spawn(style::heading(fonts, "+", 28.0, rim));
            }
        });

        // 2. Герой в полный рост поверх овала (широкое оружие не обрезается по краям).
        if let Some(h) = hero {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(0),
                    left: px(-48),
                    right: px(-48),
                    height: px(spot.hero_h),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_child((
                Node {
                    height: px(spot.hero_h),
                    flex_shrink: 0.0,
                    ..default()
                },
                Alive::new(&h.id, spot.hero_h, true),
                ImageNode::new(assets.load(format!("ui/full_{}.png", h.id))),
                Pickable::IGNORE,
            ));
        }

        // 3. Табличка под овалом: класс + имя + круглый значок «Ф» / «Т».
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(tag_local_top),
                left: px(-26),
                right: px(-26),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    height: px(24),
                    padding: UiRect::new(px(7), px(4), px(0), px(0)),
                    column_gap: px(5),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.09, 0.15, 0.92)),
                BorderColor::all(if picked { Color::WHITE } else { rim }),
                BoxShadow::new(
                    Color::srgba(0.0, 0.0, 0.0, 0.45),
                    px(0),
                    px(2),
                    px(0),
                    px(5),
                ),
                Pickable::IGNORE,
            ))
            .with_children(|pill| {
                if let Some(h) = hero {
                    pill.spawn(class_icon(assets, h.class, 15.0));
                    pill.spawn(style::heading(fonts, h.name.clone(), 13.0, BRIGHT));
                } else {
                    pill.spawn(text(fonts, "Пусто", true, 12.0, MUTED));
                }
                // Значок ряда: золотой «Ф» или голубой «Т».
                pill.spawn((
                    Node {
                        width: px(17),
                        height: px(17),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rim),
                    Pickable::IGNORE,
                ))
                .with_child((
                    Text::new(if spot.front { "Ф" } else { "Т" }),
                    fonts.serif(10.5),
                    TextColor(Color::srgb(0.07, 0.06, 0.05)),
                    Pickable::IGNORE,
                ));
            });
        });
    });
    pressable(&mut cell);
    if let Some(h) = hero {
        draggable(&mut cell, assets, &h.id, Some(slot));
    }
    cell.observe(
        move |_: On<PointerDragDrop>,
              mut dragging: ResMut<Dragging>,
              exps: Res<crate::expeditions::Expeditions>,
              crew: Res<CrewData>,
              mut roster: ResMut<Roster>,
              mut formation: ResMut<Formation>,
              mut toast: ResMut<Toast>,
              mut dirty: ResMut<CrewDirty>| {
            let Some((id, _)) = dragging.0.take() else {
                return;
            };
            if exps.is_away(&id) {
                toast.show("Герой в экспедиции — вернётся, тогда поставим");
                return;
            }
            put_in_slot(&mut roster.team, crew.team_size, &id, slot);
            formation.slot = None;
            dirty.0 = true;
        },
    );
    cell.observe(
        move |_: On<PointerClick>,
              mut roster: ResMut<Roster>,
              mut formation: ResMut<Formation>,
              mut toast: ResMut<Toast>,
              mut dirty: ResMut<CrewDirty>| {
            let len = roster.team.len();
            match formation.slot {
                // Повторный тап — убрать героя с места (один в отряде остаётся).
                Some(s) if s == slot => {
                    if slot < len && len > 1 {
                        roster.team.remove(slot);
                    } else if slot < len {
                        toast.show("В отряде нужен хотя бы один герой");
                    }
                    formation.slot = None;
                }
                Some(s) if s < len && slot < len => {
                    roster.team.swap(s, slot);
                    formation.slot = None;
                }
                _ => formation.slot = Some(slot),
            }
            dirty.0 = true;
        },
    );
}

/// Кого сейчас тащат: герой и место в отряде, откуда (`None` — со скамейки).
#[derive(Resource, Default)]
pub(crate) struct Dragging(Option<(String, Option<usize>)>);

/// Медальон, который едет за пальцем, пока героя тащат.
#[derive(Component)]
struct DragGhost;

const GHOST: f32 = 84.0;

/// Героя можно тащить: за пальцем едет его медальон, бросить — на место в отряде или на скамейку.
fn draggable(cell: &mut EntityCommands, assets: &AssetServer, id: &str, from: Option<usize>) {
    let image = assets.load(format!("ui/hero_{id}.png"));
    let id = id.to_string();
    cell.observe(
        move |ev: On<PointerDragStart>, mut commands: Commands, mut dragging: ResMut<Dragging>| {
            dragging.0 = Some((id.clone(), from));
            let at = ev.pointer.position - Vec2::splat(GHOST / 2.0);
            commands.spawn((
                DragGhost,
                DespawnOnExit(Screen::Crew),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(at.x),
                    top: px(at.y),
                    width: px(GHOST),
                    height: px(GHOST),
                    ..default()
                },
                ImageNode::new(image.clone()),
                GlobalZIndex(50),
                Pickable::IGNORE,
            ));
        },
    );
    cell.observe(
        |ev: On<PointerDrag>, mut ghosts: Query<&mut Node, With<DragGhost>>| {
            let at = ev.pointer.position - Vec2::splat(GHOST / 2.0);
            for mut node in &mut ghosts {
                node.left = px(at.x);
                node.top = px(at.y);
            }
        },
    );
    // Бросок обрабатывает цель (место или скамейка) раньше; здесь только убираем медальон.
    cell.observe(
        |_: On<PointerDragEnd>,
         mut commands: Commands,
         ghosts: Query<Entity, With<DragGhost>>,
         mut dragging: ResMut<Dragging>| {
            for ghost in &ghosts {
                commands.entity(ghost).despawn();
            }
            dragging.0 = None;
        },
    );
}

/// Поставить героя на место `slot`: из отряда — поменять местами, со скамейки — заменить
/// стоящего там (или встать в конец, если место пустое).
fn put_in_slot(team: &mut Vec<String>, size: usize, id: &str, slot: usize) {
    match team.iter().position(|h| h == id) {
        Some(j) if slot < team.len() => team.swap(j, slot),
        Some(j) => {
            let h = team.remove(j);
            team.push(h);
        }
        None if slot < team.len() => team[slot] = id.to_string(),
        None if team.len() < size => team.push(id.to_string()),
        None => {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CardKind {
    Squad,
    Reserve,
    Archive,
}

#[allow(clippy::too_many_arguments)]
fn hero_tile(
    grid: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    hero: &HeroDef,
    roster: &Roster,
    power: u32,
    arrival: Option<u32>,
    merge_ready: bool,
    kind: CardKind,
) {
    let owned = roster.owns(&hero.id);
    let in_team = roster.team.contains(&hero.id);
    let glow = crate::view::element_color(hero.element);
    let id = hero.id.clone();

    let is_squad = kind == CardKind::Squad;
    let is_ur = hero.rank.is_ur();
    let card_h = if is_squad { 266.0 } else { 214.0 };
    let art_h = if is_squad { 320.0 } else { 264.0 };
    let gold_rim = is_squad || (kind == CardKind::Archive && in_team);
    let rim = if is_ur && owned {
        style::RANK_UR_BORDER
    } else if is_ur {
        Color::srgba(0.86, 0.42, 0.34, 0.72)
    } else if gold_rim {
        Color::srgb(0.92, 0.76, 0.34)
    } else if owned {
        Color::srgb(0.72, 0.56, 0.30)
    } else {
        Color::srgba(0.55, 0.48, 0.38, 0.55)
    };

    let border_w = if gold_rim || (is_ur && owned) { 2.5 } else { 2.0 };
    // Светлая палитра «витражного стекла» по стихии — сквозь карточку мягко просвечивает небо.
    let glass = element_glass(hero.element);

    // Модель героя всегда строго внутри рамки карточки (`Overflow::clip()`).
    // Рамку рисуем верхним слоем, чтобы скруглённые углы не перекрывались прямоугольным клипом потомков.
    let mut tile = grid.spawn((
        Node {
            width: px(124),
            height: px(card_h),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        BoxShadow::new(
            if is_ur && owned {
                Color::srgba(0.96, 0.30, 0.24, 0.42)
            } else if gold_rim {
                Color::srgba(0.95, 0.74, 0.26, 0.28)
            } else {
                Color::srgba(0.08, 0.06, 0.04, 0.32)
            },
            px(0),
            px(4),
            px(0),
            px(if is_ur && owned { 13 } else { 10 }),
        ),
    ));
    tile.with_children(|t| {
        // Лёгкий светящийся фон цвета стихии: сквозь него мягко видно живое небо.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(border_w),
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_bottom(if owned {
                    vec![
                        ColorStop::new(glass.with_alpha(0.68), percent(0)),
                        ColorStop::new(glass.with_alpha(0.36), percent(52)),
                        ColorStop::new(glass.with_alpha(0.18), percent(100)),
                    ]
                } else {
                    vec![
                        ColorStop::new(Color::srgba(0.14, 0.16, 0.22, 0.72), percent(0)),
                        ColorStop::new(Color::srgba(0.09, 0.11, 0.16, 0.62), percent(100)),
                    ]
                })
                .into(),
            ]),
            Pickable::IGNORE,
        ));

        // Окно обрезки модели: строго внутри рамки карточки.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(border_w),
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                height: px(art_h),
                margin: UiRect::top(px(if is_squad { 6 } else { 4 })),
                flex_shrink: 0.0,
                ..default()
            },
            Alive::new(&hero.id, art_h, owned),
            ImageNode {
                image: assets.load(format!("ui/full_{}.png", hero.id)),
                color: if owned {
                    Color::WHITE
                } else {
                    Color::srgba(0.32, 0.34, 0.40, 0.90)
                },
                ..default()
            },
            Pickable::IGNORE,
        ));

        // Мягкое затемнение только у самого низа — под имя, звёзды и силу.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(border_w),
                right: px(border_w),
                bottom: px(border_w),
                padding: UiRect::new(px(4), px(4), px(18), px(6)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(2),
                border_radius: BorderRadius::bottom(px(12)),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_bottom(vec![
                    ColorStop::new(Color::srgba(0.06, 0.05, 0.08, 0.0), percent(0)),
                    ColorStop::new(Color::srgba(0.06, 0.05, 0.08, 0.72), percent(40)),
                    ColorStop::new(Color::srgba(0.06, 0.05, 0.08, 0.90), percent(100)),
                ])
                .into(),
            ]),
            Pickable::IGNORE,
        ))
        .with_children(|info| {
            info.spawn(style::heading(
                fonts,
                hero.name.clone(),
                if is_squad { 16.0 } else { 15.0 },
                if owned { BRIGHT } else { PARCHMENT },
            ));
            if owned {
                stars_row(info, assets, roster.stars(&hero.id), 10.5);
                info.spawn(Node {
                    column_gap: px(5),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text(
                        fonts,
                        format!("ур. {}", roster.level(&hero.id)),
                        true,
                        11.5,
                        PARCHMENT,
                    ));
                    crate::power::badge(row, assets, fonts, power, 12.0, GOLD);
                });
            } else {
                let when =
                    arrival.map_or("в Таверне".into(), |c| format!("Таверна\nГлава {c}"));
                info.spawn(text(fonts, when, false, 11.5, MUTED));
            }
        });

        // Скруглённая золотая/латунная рамка поверх содержимого карточки.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                right: px(0),
                bottom: px(0),
                border: UiRect::all(px(border_w)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BorderColor::all(rim),
            Pickable::IGNORE,
        ));

        // Значок стихии в левом верхнем углу карточки.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(6),
                left: px(6),
                width: px(24),
                height: px(24),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.13, 0.86)),
            BorderColor::all(glow.with_alpha(if owned { 0.85 } else { 0.35 })),
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                width: px(16),
                height: px(16),
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/element_{}.png", element_id(hero.element)))),
            Pickable::IGNORE,
        ));

        // Значок класса в правом верхнем углу.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(6),
                right: px(6),
                width: px(28),
                height: px(28),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.13, 0.88)),
            BorderColor::all(rim),
            Pickable::IGNORE,
        ))
        .with_child(class_icon(assets, hero.class, 20.0));

        // Значок ранга (UR / SSR) по центру вверху между стихией и классом.
        t.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                left: px(0),
                right: px(0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| style::rank_badge(row, fonts, hero.rank, 10.5));

        // Звезда собрана — светящаяся звезда над нижней плашкой: пора на слияние.
        if merge_ready {
            t.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(64),
                    right: px(6),
                    width: px(30),
                    height: px(30),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.86, 0.45, 0.12)),
                BorderColor::all(Color::srgb(1.0, 0.85, 0.45)),
                Pickable::IGNORE,
            ))
            .with_child(star_icon(assets, 20.0, true));
        }
    });
    pressable(&mut tile);
    tile.observe(|_: On<PointerPress>, mut drag: ResMut<TileDrag>| drag.0 = 0.0);
    tile.observe(
        move |_: On<PointerClick>,
              drag: Res<TileDrag>,
              mut selected: ResMut<Selected>,
              mut skill: ResMut<SkillOpen>,
              mut dirty: ResMut<CrewDirty>| {
            if drag.0 > TAP_SLOP {
                return;
            }
            selected.0 = Some(id.clone());
            skill.0 = None;
            dirty.0 = true;
        },
    );
}

/// «« Экипаж»: со страницы героя — обратно к сетке.
fn back_button(root: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str) {
    let mut back = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(58),
            left: px(10),
            height: px(42),
            padding: UiRect::horizontal(px(14)),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
    ));
    back.with_child(style::heading(fonts, label.to_string(), 16.0, BRIGHT));
    pressable(&mut back);
    back.observe(
        |_: On<PointerClick>,
         mut selected: ResMut<Selected>,
         mut skill: ResMut<SkillOpen>,
         mut dirty: ResMut<CrewDirty>| {
            selected.0 = None;
            skill.0 = None;
            dirty.0 = true;
        },
    );
}

fn roster_chip(
    rail: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    hero: &HeroDef,
    roster: &Roster,
    selected: bool,
) {
    let in_team = roster.team.contains(&hero.id);
    let owned = roster.owns(&hero.id);
    let id = hero.id.clone();
    let mut chip = rail.spawn(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(2),
        ..default()
    });
    chip.with_children(|c| {
        let mut medal = c.spawn((
            Node {
                width: px(CHIP),
                height: px(CHIP),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            Pickable::IGNORE,
        ));
        if selected {
            medal.insert(Outline::new(px(3), px(1), GOLD));
        }
        medal.with_children(|m| {
            m.spawn(style::medallion(assets, &hero.id, CHIP, !owned));
            if in_team {
                // Метка «в отряде» — латунная бляшка в углу.
                m.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(-2),
                        right: px(-2),
                        width: px(16),
                        height: px(16),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.95, 0.62, 0.20)),
                    BorderColor::all(Color::srgb(0.47, 0.32, 0.11)),
                    Pickable::IGNORE,
                ));
            }
        });
        if owned {
            stars_row(c, assets, roster.stars(&hero.id), 9.0);
        }
    });
    pressable(&mut chip);
    chip.observe(
        move |_: On<PointerClick>,
              mut selected: ResMut<Selected>,
              mut skill: ResMut<SkillOpen>,
              mut dirty: ResMut<CrewDirty>| {
            selected.0 = Some(id.clone());
            skill.0 = None;
            dirty.0 = true;
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn details(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    crew: &CrewData,
    roster: &Roster,
    profile: &Profile,
    hero: &HeroDef,
    merge: Option<MergeView>,
    picked_fodder: &[String],
    gear: GearInfo,
    hero_power: u32,
    skill_open: Option<usize>,
) {
    let level = roster.level(&hero.id);
    let stars = roster.stars(&hero.id);
    let cap = crew.level_cap(stars);
    let at_cap = level >= cap;
    let owned = roster.owns(&hero.id);
    let display_stars = if owned { stars } else { 1 };
    let now = crew.hero_unit(hero, level, display_stars, [1, 1, 1]).stats;
    let next = crew
        .hero_unit(hero, level + 1, display_stars, [1, 1, 1])
        .stats;
    let cost = crew.level_cost(level);
    let affordable = profile.journals >= cost.journals && profile.silver >= cost.silver;
    // Вкладка «Снаряжение»: стеклянная панель с прокруткой, не наезжает на нижний бар.
    if owned && gear.tab == CrewTab::Gear {
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(HERO_TOP),
                bottom: px(164),
                left: px(12),
                right: px(12),
                padding: UiRect::axes(px(14), px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundColor(style::GLASS_BG),
            BorderColor::all(style::GLASS_BORDER),
            BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.5), px(0), px(4), px(0), px(14)),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    style::rank_badge(row, fonts, hero.rank, 12.5);
                    row.spawn(style::heading(fonts, hero.name.clone(), 22.0, BRIGHT));
                    row.spawn(text(fonts, hero.title.clone(), false, 13.0, MUTED));
                });
            tabs_row(panel, fonts, gear.tab);
            style::scroll_area(panel, 7.0).with_children(|list| {
                gear_tab(list, assets, fonts, gear);
            });
        });
        return;
    }

    // Сияние стихии за героем.
    let glow = crate::view::element_color(hero.element);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(HERO_TOP + 40.0),
            left: px(-40),
            width: px(340),
            height: px(440),
            ..default()
        },
        BackgroundGradient(vec![
            RadialGradient::new(
                UiPosition::CENTER,
                RadialGradientShape::ClosestSide,
                vec![
                    ColorStop::auto(glow.with_alpha(if owned { 0.7 } else { 0.15 })),
                    ColorStop::auto(glow.with_alpha(0.0)),
                ],
            )
            .into(),
        ]),
        Pickable::IGNORE,
    ));
    // Герой во весь рост в едином масштабе для всего экипажа (`~400px` высоты),
    // правый край никогда не заходит за `x = 286` (карточка статов начинается с `x = 290`).
    let (hero_w, hero_h, left_offset) = hero_showcase_layout(&hero.id);
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(HERO_TOP + 6.0),
            left: px(left_offset),
            width: px(hero_w),
            height: px(468),
            padding: UiRect::bottom(px(14)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_child((
        Node {
            width: px(hero_w),
            height: px(hero_h),
            ..default()
        },
        Alive::new(&hero.id, hero_h, owned),
        ImageNode {
            image: assets.load(format!("ui/full_{}.png", hero.id)),
            color: if owned {
                Color::WHITE
            } else {
                Color::srgba(0.38, 0.40, 0.46, 0.90)
            },
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Справа — витражная карточка характеристик и вкладки под ней (x = 290..530).
    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(HERO_TOP + 6.0),
        right: px(10),
        width: px(240),
        flex_direction: FlexDirection::Column,
        row_gap: px(8),
        ..default()
    })
    .with_children(|col| {
        let mut card_ent = if hero.rank.is_ur() {
            style::glass_card_styled(
                col,
                style::RANK_UR_BORDER,
                Color::srgba(0.96, 0.30, 0.24, 0.42),
            )
        } else {
            style::glass_card(col)
        };
        card_ent.with_children(|card| {
            card.spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn(style::heading(fonts, hero.name.clone(), 27.0, style::GLASS_GOLD));
                style::rank_badge(row, fonts, hero.rank, 13.0);
            });
            card.spawn(text(fonts, hero.title.clone(), false, 14.0, style::TEXT_DIM));
            stars_row(card, assets, if owned { stars } else { 0 }, 16.0);
            if owned {
                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    crate::power::badge(row, assets, fonts, hero_power, 18.0, style::GLASS_GOLD);
                    row.spawn(style::heading(
                        fonts,
                        format!("Уровень {level}/{cap}"),
                        15.0,
                        PARCHMENT,
                    ));
                });
                // Полоса уровня до потолка звёзд.
                card.spawn((
                    Node {
                        height: px(7),
                        margin: UiRect::bottom(px(3)),
                        border_radius: BorderRadius::all(px(4)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                ))
                .with_child((
                    Node {
                        width: percent(100.0 * level as f32 / cap.max(1) as f32),
                        height: percent(100),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.88, 0.62, 0.20)),
                ));
            } else {
                card.spawn(text(fonts, "Ещё не в команде", false, 15.0, style::TEXT_DIM));
            }
            let growing = owned && !at_cap;
            for (icon, name, a, b) in [
                ("hp", "Здоровье", now.max_hp, next.max_hp),
                ("atk", "Атака", now.atk, next.atk),
                ("def", "Защита", now.def, next.def),
                ("spd", "Скорость", now.spd, next.spd),
            ] {
                card.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: px(22),
                            height: px(22),
                            ..default()
                        },
                        ImageNode::new(assets.load(format!("ui/stat_{icon}.png"))),
                    ));
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                        text(fonts, name, false, 15.5, style::TEXT_DIM),
                    ));
                    row.spawn(style::heading(fonts, a.to_string(), 17.5, Color::WHITE));
                    if growing && b > a {
                        row.spawn(style::heading(
                            fonts,
                            format!("+{}", b - a),
                            13.0,
                            Color::srgb(0.46, 0.92, 0.56),
                        ));
                    }
                });
            }
            card.spawn((
                Node {
                    margin: UiRect::top(px(4)),
                    padding: UiRect::axes(px(8), px(5)),
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|row| {
                row.spawn(class_icon(assets, hero.class, 24.0));
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(style::heading(fonts, hero.class.label(), 15.0, PARCHMENT));
                    c.spawn(text(fonts, role_label(hero.role), false, 11.5, style::TEXT_DIM));
                    c.spawn(text(fonts, element_label(hero.element), false, 11.5, element_glass(hero.element)));
                });
            });
        });
        if owned {
            tabs_row(col, fonts, gear.tab);
        }
    });

    // Умения в латунных кольцах — с чёткими тёмными капсулами цен.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(584),
        left: px(12),
        right: px(12),
        column_gap: px(8),
        justify_content: JustifyContent::FlexStart,
        ..default()
    })
    .with_children(|row| skills_row(row, assets, fonts, crew, roster, profile, hero, owned));

    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(704),
        left: px(12),
        right: px(12),
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        ..default()
    })
    .with_children(|col| {
        col.spawn(Node {
            column_gap: px(10),
            ..default()
        })
        .with_children(|buttons| {
            if owned {
                level_button(
                    buttons, assets, fonts, cost, profile, at_cap, affordable, cap,
                );
                merge_button(buttons, assets, fonts, merge.as_ref());
            } else {
                // Нового героя можно найти в Таверне; сюжетный ещё и придёт сам за главу.
                to_tavern_button(buttons, fonts, crew.arrivals.get(&hero.id).copied());
            }
        });
    });

    match skill_open {
        Some(PASSIVE_SLOT) => passive_popup(root, assets, fonts, crew, roster, hero),
        Some(MERGE_SLOT) => {
            if let Some(view) = &merge {
                merge_popup(
                    root,
                    assets,
                    fonts,
                    data,
                    crew,
                    roster,
                    hero,
                    view,
                    picked_fodder,
                    hero_power,
                );
            }
        }
        Some(i) => skill_popup(root, assets, fonts, crew, roster, profile, hero, owned, i),
        None => {}
    }
}

fn tabs_row(panel: &mut ChildSpawnerCommands, fonts: &Fonts, tab: CrewTab) {
    panel
        .spawn(Node {
            column_gap: px(6),
            ..default()
        })
        .with_children(|row| {
            for (label, t) in [("Герой", CrewTab::Hero), ("Снаряжение", CrewTab::Gear)]
            {
                let active = t == tab;
                let mut button = row.spawn((
                    Node {
                        min_height: px(34),
                        padding: UiRect::axes(px(16), px(6)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(if active { Look::TabOn } else { Look::TabOff }),
                ));
                button.with_child(style::heading(
                    fonts,
                    label,
                    15.0,
                    if active { Color::WHITE } else { MUTED },
                ));
                pressable(&mut button);
                button.observe(
                    move |_: On<PointerClick>,
                          mut tab: ResMut<CrewTab>,
                          mut dirty: ResMut<CrewDirty>| {
                        *tab = t;
                        dirty.0 = true;
                    },
                );
            }
        });
}

/// Вкладка «Снаряжение»: минималистичные карточки с иконками характеристик и цен (без текстовых стен).
fn gear_tab(panel: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, info: GearInfo) {
    // Компактная строка запасов иконками: Детали + Склад.
    panel
        .spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|bar| {
            for (ico, val) in [("details", info.details), ("hold", info.stock as u32)] {
                bar.spawn((
                    Node {
                        padding: UiRect::axes(px(9), px(4)),
                        column_gap: px(5),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|p| {
                    p.spawn(style::icon(assets, ico, 16.0));
                    p.spawn(style::heading(fonts, val.to_string(), 13.0, PARCHMENT));
                });
            }
        });

    for (slot, (name, item)) in info.slots.into_iter().enumerate() {
        panel
            .spawn((
                Node {
                    padding: UiRect::axes(px(10), px(8)),
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(
                    item.as_ref().map_or(style::GLASS_BORDER_SOFT, |i| {
                        crate::storage::rarity_color(i.rarity).with_alpha(0.75)
                    }),
                ),
            ))
            .with_children(|row| {
                // Иконка слота в рисованной гача-рамке редкости (+ уровень усиления в углу).
                let slot_tier = item.as_ref().map_or(style::CardTier::Common, |i| match i.rarity {
                    0 => style::CardTier::Common,
                    1 => style::CardTier::Rare,
                    2 => style::CardTier::Epic,
                    _ => style::CardTier::Legendary,
                });
                row.spawn((
                    Node {
                        width: px(48),
                        height: px(56),
                        flex_shrink: 0.0,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(slot_tier.file()),
                        image_mode: NodeImageMode::Stretch,
                        visual_box: VisualBox::BorderBox,
                        color: if item.is_some() {
                            Color::WHITE
                        } else {
                            Color::srgba(0.55, 0.58, 0.66, 0.65)
                        },
                        ..default()
                    },
                ))
                .with_children(|frame| {
                    frame.spawn((
                        Node {
                            width: px(34),
                            height: px(34),
                            ..default()
                        },
                        Pickable::IGNORE,
                        ImageNode {
                            image: assets
                                .load(format!("ui/icon_{}.png", crate::storage::SLOT_ICONS[slot])),
                            color: Color::WHITE.with_alpha(if item.is_some() { 1.0 } else { 0.35 }),
                            ..default()
                        },
                    ));
                    if let Some(it) = &item
                        && it.level > 0
                    {
                        frame
                            .spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: px(3),
                                    bottom: px(3),
                                    padding: UiRect::axes(px(4), px(0)),
                                    border_radius: BorderRadius::all(px(5)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.88)),
                                Pickable::IGNORE,
                            ))
                            .with_child(style::heading(
                                fonts,
                                format!("+{}", it.level),
                                10.0,
                                GOLD,
                            ));
                    }
                });

                // Центр: имя слота (+ тег сета) и иконки статов вместо текстовой строки.
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5),
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(style::heading(fonts, name, 14.5, Color::WHITE));
                        if let Some(it) = &item
                            && let Some((set_name, set_col)) = &it.set
                        {
                            style::tag(
                                hdr,
                                fonts,
                                set_name,
                                set_col.with_alpha(0.22),
                                *set_col,
                                *set_col,
                            );
                        }
                    });
                    if let Some(it) = &item {
                        c.spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: px(10),
                            row_gap: px(3),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|stats_row| {
                            for (ico, val) in [
                                ("atk", it.stats.atk),
                                ("hp", it.stats.max_hp),
                                ("def", it.stats.def),
                                ("spd", it.stats.spd),
                            ] {
                                if val == 0 {
                                    continue;
                                }
                                stats_row
                                    .spawn(Node {
                                        column_gap: px(3),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|st| {
                                        st.spawn((
                                            Node {
                                                width: px(15),
                                                height: px(15),
                                                ..default()
                                            },
                                            ImageNode::new(assets.load(format!("ui/stat_{ico}.png"))),
                                            Pickable::IGNORE,
                                        ));
                                        st.spawn(style::heading(
                                            fonts,
                                            format!("+{val}"),
                                            13.0,
                                            Color::srgb(0.62, 0.96, 0.72),
                                        ));
                                    });
                            }
                        });
                    } else {
                        c.spawn(text(fonts, "—", false, 13.0, style::TEXT_DIM));
                    }
                });

                // Справа: кнопка +1 с иконками валют вместо «сер., дет.».
                if let Some(it) = item {
                    let (silver, details) = it.cost;
                    let can = !it.maxed && info.silver >= silver && info.details >= details;
                    let mut btn = row.spawn((
                        Node {
                            min_width: px(104),
                            height: px(46),
                            padding: UiRect::axes(px(8), px(4)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            row_gap: px(2),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Skin(if can { Look::Go } else { Look::Off }),
                    ));
                    btn.with_children(|b| {
                        if it.maxed {
                            b.spawn(style::heading(fonts, "МАКС", 12.0, style::TEXT_DIM));
                        } else {
                            b.spawn(style::heading(
                                fonts,
                                "+1",
                                13.0,
                                if can { Color::WHITE } else { PARCHMENT },
                            ));
                            b.spawn(Node {
                                column_gap: px(6),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|cost_row| {
                                for (ico, need, have) in [
                                    ("silver", silver, info.silver),
                                    ("details", details, info.details),
                                ] {
                                    cost_row
                                        .spawn(Node {
                                            column_gap: px(2),
                                            align_items: AlignItems::Center,
                                            ..default()
                                        })
                                        .with_children(|ci| {
                                            ci.spawn(style::icon(assets, ico, 13.0));
                                            ci.spawn(style::heading(
                                                fonts,
                                                need.to_string(),
                                                11.0,
                                                if have >= need {
                                                    BRIGHT
                                                } else {
                                                    style::COST_RED
                                                },
                                            ));
                                        });
                                }
                            });
                        }
                    });
                    if !it.maxed {
                        let id = it.id;
                        pressable(&mut btn);
                        btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(hero_gear_act, HeroGear::Enhance(id));
                        });
                    }
                }
            });
    }
    if !info.sets.is_empty() {
        panel
            .spawn((
                Node {
                    padding: UiRect::axes(px(10), px(7)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|box_node| {
                for s in &info.sets {
                    let active2 = s.count >= 2;
                    let active4 = s.count >= 4;
                    let header_color = if active2 { s.color } else { style::TEXT_DIM };
                    let desc = if active4 {
                        format!("{} 4/4 · {} · {}", s.name, s.two_desc, s.four_desc)
                    } else if active2 {
                        format!("{} {}/4 · {}", s.name, s.count, s.two_desc)
                    } else {
                        format!("{} 1/4 · [2] {}", s.name, s.two_desc)
                    };
                    box_node.spawn(text(fonts, desc, active2, 11.5, header_color));
                }
            });
    }
    // 5-й слот: Реликвия Старого мира + компактный тег пробуждения.
    panel
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.16, 0.10, 0.26, 0.84)),
            BorderColor::all(Color::srgba(0.76, 0.46, 0.94, 0.72)),
        ))
        .with_children(|rbox| {
            rbox.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                let relic_tier = if info.relic.is_some() {
                    style::CardTier::Legendary
                } else {
                    style::CardTier::Epic
                };
                row.spawn((
                    Node {
                        width: px(48),
                        height: px(56),
                        flex_shrink: 0.0,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(relic_tier.file()),
                        image_mode: NodeImageMode::Stretch,
                        visual_box: VisualBox::BorderBox,
                        color: if info.relic.is_some() {
                            Color::WHITE
                        } else {
                            Color::srgba(0.68, 0.62, 0.78, 0.75)
                        },
                        ..default()
                    },
                ))
                .with_child((
                    Node {
                        width: px(34),
                        height: px(34),
                        ..default()
                    },
                    Pickable::IGNORE,
                    ImageNode {
                        image: assets.load(match &info.relic {
                            Some((rid, _, _)) => format!("ui/relic_{rid}.png"),
                            None => "ui/icon_relic.png".to_string(),
                        }),
                        color: Color::WHITE.with_alpha(if info.relic.is_some() { 1.0 } else { 0.55 }),
                        ..default()
                    },
                ));

                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|c| {
                    let title = match &info.relic {
                        Some((_, name, _)) => name.clone(),
                        None => "Реликвия".to_string(),
                    };
                    c.spawn(style::heading(fonts, title, 14.0, GOLD));
                    if let Some((_, _, desc)) = &info.relic {
                        c.spawn(text(fonts, desc.clone(), false, 11.5, PARCHMENT));
                    } else if info.relics_owned > 0 {
                        c.spawn(style::heading(
                            fonts,
                            format!("+{}", info.relics_owned),
                            12.0,
                            style::GLASS_CYAN,
                        ));
                    } else {
                        c.spawn(text(fonts, "—", false, 12.0, style::TEXT_DIM));
                    }
                });
                gear_hero_button(
                    row,
                    fonts,
                    if info.relic.is_some() { "Сменить" } else { "Надеть" },
                    info.relics_owned > 0,
                    HeroGear::CycleRelic,
                );
            });
            if !info.awakening.is_empty() {
                rbox.spawn(Node {
                    column_gap: px(5),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|aw| {
                    aw.spawn(star_icon(assets, 13.0, true));
                    aw.spawn(text(
                        fonts,
                        info.awakening,
                        false,
                        11.5,
                        Color::srgb(0.62, 0.92, 0.98),
                    ));
                });
            }
        });
    panel
        .spawn(Node {
            margin: UiRect::top(px(4)),
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            gear_hero_button(row, fonts, "Надеть лучшее", true, HeroGear::Best);
            gear_hero_button(row, fonts, "Снять всё", true, HeroGear::Clear);
        });
}

#[derive(Clone, Copy)]
enum HeroGear {
    Best,
    Clear,
    Enhance(u32),
    CycleRelic,
}

fn gear_hero_button(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
    active: bool,
    act: HeroGear,
) {
    let mut button = row.spawn((
        Node {
            min_height: px(34),
            padding: UiRect::axes(px(12), px(6)),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if active { Look::Go } else { Look::Off }),
    ));
    button.with_child(text(fonts, label, true, 12.0, Color::WHITE));
    if active {
        pressable(&mut button);
        button.observe(move |_: On<PointerClick>, mut commands: Commands| {
            commands.run_system_cached_with(hero_gear_act, act);
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn hero_gear_act(
    In(act): In<HeroGear>,
    selected: Res<Selected>,
    data: Res<GearData>,
    mut gear: ResMut<Gear>,
    mut relics: ResMut<crate::relics::Relics>,
    captain: (Res<crate::captain::Captain>, Res<crate::captain::CaptainData>),
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
) {
    let Some(hero) = selected.0.clone() else {
        return;
    };
    match act {
        HeroGear::Best => {
            gear.equip_best(&hero, &data);
            if gear.worn_by(&hero).iter().all(|s| s.is_none()) {
                toast.show("Надеть нечего — откройте сундуки на Складе или создайте в Мастерской");
            } else {
                sfx.write(Sfx("done"));
            }
        }
        HeroGear::Clear => gear.unequip_all(&hero),
        HeroGear::Enhance(id) => {
            let Some(item) = gear.item(id) else {
                return;
            };
            let discount = captain.0.perks(&captain.1).enhance_discount;
            let (silver, details) = data.enhance_cost_discounted(item, discount);
            if profile.silver < silver || profile.details < details {
                toast.show(&format!("Нужно {silver} серебра и {details} деталей"));
                return;
            }
            if gear.enhance(id, &data) {
                profile.silver -= silver;
                profile.details -= details;
                sfx.write(Sfx("hammer"));
                deeds.write(Deed("enhance"));
            }
        }
        HeroGear::CycleRelic => {
            if relics.cycle_for(&hero).is_some() {
                sfx.write(Sfx("done"));
            } else {
                sfx.write(Sfx("click"));
            }
        }
    }
    dirty.0 = true;
}

#[allow(clippy::too_many_arguments)]
fn level_button(
    buttons: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    cost: LevelCost,
    profile: &Profile,
    at_cap: bool,
    affordable: bool,
    cap: u32,
) {
    let ready = !at_cap && affordable;
    let mut button = buttons.spawn((
        Node {
            flex_grow: 1.0,
            height: px(68),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(2),
            ..default()
        },
        Skin(if ready { Look::Go } else { Look::Off }),
    ));
    button.with_children(|b| {
        if at_cap {
            b.spawn(style::heading(
                fonts,
                format!("Потолок: уровень {cap}"),
                18.0,
                Color::WHITE,
            ));
            b.spawn(text(fonts, "дальше — звёзды героя", false, 12.0, PARCHMENT));
        } else {
            b.spawn(style::heading(
                fonts,
                "Повысить уровень",
                20.0,
                Color::WHITE,
            ));
            // Цена крупно, под ней — сколько есть; чего не хватает — красным.
            b.spawn(Node {
                column_gap: px(14),
                ..default()
            })
            .with_children(|row| {
                for (kind, need, have) in [
                    ("journals", cost.journals, profile.journals),
                    ("silver", cost.silver, profile.silver),
                ] {
                    let short = have < need;
                    row.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(4),
                        ..default()
                    })
                    .with_children(|item| {
                        item.spawn(style::icon(assets, kind, 24.0));
                        item.spawn(style::heading(
                            fonts,
                            if short {
                                format!("{need} (есть {have})")
                            } else {
                                need.to_string()
                            },
                            17.0,
                            if short {
                                Color::srgb(1.0, 0.62, 0.55)
                            } else {
                                Color::WHITE
                            },
                        ));
                    });
                }
            });
        }
    });
    pressable(&mut button);
    button.observe(level_up);
    button.observe(|_: On<PointerPress>, mut hold: ResMut<LevelHold>| {
        hold.0 = Some(HOLD_DELAY);
    });
}

/// Поднять уровень героя в карточке, если хватает журналов и серебра.
#[allow(clippy::too_many_arguments)]
fn level_up(
    _: On<PointerClick>,
    crew: Res<CrewData>,
    selected: Res<Selected>,
    mut roster: ResMut<Roster>,
    mut profile: ResMut<Profile>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
) {
    if let Some(id) = selected.0.clone()
        && raise_level(&crew, &id, &mut roster, &mut profile)
    {
        sfx.write(Sfx("levelup"));
        deeds.write(Deed("levelup"));
        dirty.0 = true;
    }
}

/// Поднять уровень героя, если не потолок и хватает журналов и серебра. Чего не хватает — видно
/// на кнопке красным, поэтому без подписей.
fn raise_level(crew: &CrewData, id: &str, roster: &mut Roster, profile: &mut Profile) -> bool {
    let level = roster.level(id);
    if level >= crew.level_cap(roster.stars(id)) {
        return false;
    }
    let cost = crew.level_cost(level);
    if profile.journals < cost.journals || profile.silver < cost.silver {
        return false;
    }
    profile.journals -= cost.journals;
    profile.silver -= cost.silver;
    if let Some(hero) = roster.heroes.get_mut(id) {
        hero.level += 1;
    }
    true
}

/// Кнопку уровня держат — уровни идут подряд (после короткой паузы), пока хватает журналов.
#[derive(Resource, Default)]
struct LevelHold(Option<f32>);

/// Пауза перед повтором и шаг повтора, с.
const HOLD_DELAY: f32 = 0.45;
const HOLD_STEP: f32 = 0.12;

#[allow(clippy::too_many_arguments)]
fn hold_level_up(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut hold: ResMut<LevelHold>,
    crew: Res<CrewData>,
    selected: Res<Selected>,
    mut roster: ResMut<Roster>,
    mut profile: ResMut<Profile>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
) {
    let Some(left) = hold.0.as_mut() else {
        return;
    };
    // Отпустили где угодно — повтор кончился.
    if !mouse.pressed(MouseButton::Left) && touches.iter().next().is_none() {
        hold.0 = None;
        return;
    }
    *left -= time.delta_secs();
    if *left > 0.0 {
        return;
    }
    *left = HOLD_STEP;
    match selected.0.clone() {
        Some(id) if raise_level(&crew, &id, &mut roster, &mut profile) => {
            sfx.write(Sfx("levelup"));
            deeds.write(Deed("levelup"));
            dirty.0 = true;
        }
        _ => hold.0 = None,
    }
}

/// Три умения героя: уровень, потолок от звёзд, цена следующего уровня; тап — повысить.
#[allow(clippy::too_many_arguments)]
fn skills_row(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    crew: &CrewData,
    roster: &Roster,
    profile: &Profile,
    hero: &HeroDef,
    owned: bool,
) {
    let levels = roster.skills(&hero.id);
    let cap = crew.skill_cap(roster.stars(&hero.id));
    for (i, &level) in levels.iter().enumerate() {
        let (charts, silver) = crew.skill_cost(level);
        let can = owned && level < cap && profile.charts >= charts && profile.silver >= silver;
        let mut slot = row.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            max_width: px(124),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(4),
            ..default()
        });
        slot.with_children(|c| {
            let mut ring = c.spawn((
                Node {
                    width: px(SKILL_RING),
                    height: px(SKILL_RING),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/skill_{}_{i}.png", hero.id))),
                Pickable::IGNORE,
            ));
            if can {
                ring.insert(Outline::new(px(2), px(1), GOLD));
            }
            // Табличка уровня под кольцом.
            c.spawn((
                Node {
                    margin: UiRect::top(px(-12)),
                    padding: UiRect::axes(px(10), px(1)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.16, 0.10, 0.06)),
                BorderColor::all(Color::srgb(0.72, 0.55, 0.26)),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(
                fonts,
                if level >= cap && owned {
                    format!("Уровень {level}\nМаксимум")
                } else {
                    format!("Уровень {level}")
                },
                12.5,
                BRIGHT,
            ));
            if owned && level < cap {
                // Тёмная контрастная капсула цены, чтобы цифры читались поверх облаков.
                c.spawn((
                    Node {
                        padding: UiRect::axes(px(7), px(3)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.07, 0.14, 0.90)),
                    BorderColor::all(if can {
                        GOLD.with_alpha(0.78)
                    } else {
                        style::GLASS_BORDER_SOFT
                    }),
                    Pickable::IGNORE,
                ))
                .with_children(|pill| {
                    style::costs(
                        pill,
                        assets,
                        fonts,
                        &[("charts", charts), ("silver", silver)],
                        11.5,
                        if can {
                            Color::srgb(0.54, 0.98, 0.66)
                        } else {
                            BRIGHT
                        },
                    );
                });
            }
        });
        // Тап — окно умения: что делает и кнопка улучшения.
        pressable(&mut slot);
        slot.observe(
            move |_: On<PointerClick>,
                  mut open: ResMut<SkillOpen>,
                  mut dirty: ResMut<CrewDirty>| {
                open.0 = Some(i);
                dirty.0 = true;
            },
        );
    }
    if hero.passive.is_some() {
        let mut slot = row.spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            max_width: px(124),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(4),
            ..default()
        });
        slot.with_children(|c| {
            c.spawn((
                Node {
                    width: px(SKILL_RING),
                    height: px(SKILL_RING),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/passive_{}.png", hero.id))),
                Pickable::IGNORE,
            ));
            c.spawn((
                Node {
                    margin: UiRect::top(px(-10)),
                    padding: UiRect::axes(px(10), px(1)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.16, 0.10, 0.06)),
                BorderColor::all(Color::srgb(0.72, 0.55, 0.26)),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(fonts, "пассивка", 13.0, BRIGHT));
        });
        pressable(&mut slot);
        slot.observe(
            |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
                open.0 = Some(PASSIVE_SLOT);
                dirty.0 = true;
            },
        );
    }
}

/// `SkillOpen` для окна пассивки (0–2 — умения).
const PASSIVE_SLOT: usize = 3;
/// Окно слияния открыто (то же место, что окна умений).
const MERGE_SLOT: usize = 4;

/// Окно пассивки: что делает сейчас и насколько сильнее на следующих звёздах.
fn passive_popup(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    crew: &CrewData,
    roster: &Roster,
    hero: &HeroDef,
) {
    let Some(def) = &hero.passive else {
        return;
    };
    let stars = roster.stars(&hero.id);
    let at = |stars: u32| {
        let mut p = def.clone();
        p.passive.scale(crew.passive_power(stars));
        crate::skill_text::passive(&p)
    };
    let next = crew
        .passive_boost
        .iter()
        .find(|(from, _)| *from > stars)
        .map(|(from, _)| (*from, at(*from)));
    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.48)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
            open.0 = None;
            dirty.0 = true;
        },
    );
    shade.with_children(|bg| {
        let mut panel = bg.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(300),
                left: px(18),
                right: px(18),
                padding: UiRect::axes(px(20), px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            Skin(Look::Tile),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
        p.spawn(Node {
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    width: px(64),
                    height: px(64),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/passive_{}.png", hero.id))),
            ));
            row.spawn(Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|c| {
                c.spawn(style::heading(fonts, def.name.clone(), 21.0, BRIGHT));
                c.spawn(text(fonts, "Пассивка\nДействует всегда", true, 13.0, GOLD));
            });
            let mut close = row.spawn((
                Node {
                    width: px(40),
                    height: px(36),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Dark),
            ));
            close.with_child(style::heading(fonts, "×", 22.0, PARCHMENT));
            pressable(&mut close);
            close.observe(
                |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
                    open.0 = None;
                    dirty.0 = true;
                },
            );
        });
        effect_line(p, fonts, &at(stars), PARCHMENT);
        if let Some((from, line)) = next {
            p.spawn((
                Node {
                    margin: UiRect::top(px(4)),
                    ..default()
                },
                style::heading(fonts, format!("На {from} звёздах"), 14.0, BETTER),
            ));
            effect_line(p, fonts, &line, BETTER);
        }
        });
    });
}

/// Значок класса героя (`ui/class_<id>.png`).
fn class_icon(assets: &AssetServer, class: HeroClass, size: f32) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(assets.load(format!("ui/class_{}.png", class.id()))),
        Pickable::IGNORE,
    )
}

/// Фильтр сетки героев: все или один класс.
fn class_filter_row(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    on: Option<HeroClass>,
    top: f32,
) {
    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(top),
        left: px(10),
        right: px(10),
        column_gap: px(6),
        ..default()
    })
    .with_children(|row| {
        let options = std::iter::once(None).chain(HeroClass::ALL.map(Some));
        for class in options {
            let mut b = row.spawn((
                Node {
                    height: px(40),
                    flex_grow: 1.0,
                    column_gap: px(4),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if class == on {
                    Look::TabOn
                } else {
                    Look::TabOff
                }),
            ));
            b.with_children(|c| {
                if let Some(class) = class {
                    c.spawn(class_icon(assets, class, 26.0));
                }
                c.spawn(style::heading(
                    fonts,
                    class.map_or("Все", |c| c.label()),
                    15.0,
                    PARCHMENT,
                ));
            });
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut filter: ResMut<ClassFilter>,
                      mut dirty: ResMut<CrewDirty>| {
                    filter.0 = class;
                    dirty.0 = true;
                },
            );
        }
    });
}

/// Окно умения: кольцо, имя, когда срабатывает, что делает (числа с уровнем умения и звёздами),
/// что даст следующий уровень и кнопка улучшения.
#[allow(clippy::too_many_arguments)]
fn skill_popup(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    crew: &CrewData,
    roster: &Roster,
    profile: &Profile,
    hero: &HeroDef,
    owned: bool,
    i: usize,
) {
    use crate::skill_text::{self, Kind};
    let kind = Kind::from_index(i);
    let levels = roster.skills(&hero.id);
    let level = levels[i];
    let stars = roster.stars(&hero.id);
    let cap = crew.skill_cap(stars);
    let lvl = roster.level(&hero.id);
    let pick = |u: &UnitDef| -> battle_core::Ability {
        match kind {
            Kind::Basic => u.basic.clone(),
            Kind::Skill => u.skill.clone().expect("у героя есть умение"),
            Kind::Ultimate => u.ultimate.clone().expect("у героя есть ульта"),
        }
    };
    let now = pick(&crew.hero_unit(hero, lvl, stars, levels));
    let mut up = levels;
    up[i] += 1;
    let next = pick(&crew.hero_unit(hero, lvl, stars, up));
    let now_lines = skill_text::lines(&now);
    let next_lines: Vec<String> = skill_text::lines(&next)
        .into_iter()
        .zip(&now_lines)
        .filter(|(n, c)| n != *c)
        .map(|(n, _)| n)
        .chain(
            (next.cooldown < now.cooldown)
                .then(|| format!("Срабатывает чаще: на каждом {}-м ходу", next.cooldown)),
        )
        .collect();
    let (charts, silver) = crew.skill_cost(level);
    let can = owned && level < cap && profile.charts >= charts && profile.silver >= silver;

    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.48)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
            open.0 = None;
            dirty.0 = true;
        },
    );
    shade.with_children(|bg| {
        let mut panel = bg.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(300),
                left: px(18),
                right: px(18),
                padding: UiRect::axes(px(20), px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            Skin(Look::Tile),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
        p.spawn(Node {
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    width: px(64),
                    height: px(64),
                    flex_shrink: 0.0,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/skill_{}_{i}.png", hero.id))),
            ));
            row.spawn(Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|c| {
                c.spawn(style::heading(fonts, now.name.clone(), 21.0, BRIGHT));
                c.spawn(text(
                    fonts,
                    if owned {
                        format!("Уровень {level} из {cap}")
                    } else {
                        "Уровень 1".to_string()
                    },
                    true,
                    13.0,
                    GOLD,
                ));
            });
            let mut close = row.spawn((
                Node {
                    width: px(40),
                    height: px(36),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Dark),
            ));
            close.with_child(style::heading(fonts, "×", 22.0, PARCHMENT));
            pressable(&mut close);
            close.observe(
                |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
                    open.0 = None;
                    dirty.0 = true;
                },
            );
        });
        p.spawn(text(
            fonts,
            skill_text::when(kind, &now),
            false,
            13.0,
            MUTED,
        ));
        for line in &now_lines {
            effect_line(p, fonts, line, PARCHMENT);
        }
        if owned && level < cap && !next_lines.is_empty() {
            p.spawn((
                Node {
                    margin: UiRect::top(px(4)),
                    ..default()
                },
                style::heading(fonts, format!("На уровне {}", level + 1), 14.0, BETTER),
            ));
            for line in &next_lines {
                effect_line(p, fonts, line, BETTER);
            }
        }
        if !owned {
            return;
        }
        p.spawn(Node {
            margin: UiRect::top(px(6)),
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            if level >= cap {
                row.spawn(text(
                    fonts,
                    "Потолок умений — поднимите звёзды героя",
                    false,
                    13.0,
                    MUTED,
                ));
                return;
            }
            let mut b = row.spawn((
                Node {
                    height: px(44),
                    padding: UiRect::horizontal(px(18)),
                    column_gap: px(10),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if can { Look::Go } else { Look::Off }),
            ));
            b.with_children(|c| {
                c.spawn(style::heading(fonts, "Улучшить", 16.0, Color::WHITE));
                style::costs(
                    c,
                    assets,
                    fonts,
                    &[("charts", charts), ("silver", silver)],
                    12.0,
                    Color::WHITE,
                );
            });
            pressable(&mut b);
            b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached_with(upgrade_skill, i);
            });
        });
        });
    });
}

/// Строка эффекта с золотой точкой слева (в шрифте нет «•»).
fn effect_line(p: &mut ChildSpawnerCommands, fonts: &Fonts, line: &str, color: Color) {
    p.spawn(Node {
        column_gap: px(8),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Node {
                width: px(7),
                height: px(7),
                flex_shrink: 0.0,
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(GOLD),
        ));
        row.spawn((
            Node {
                flex_shrink: 1.0,
                ..default()
            },
            text(fonts, line, false, 15.0, color),
        ));
    });
}

/// Повысить умение героя из карточки за лоции и серебро.
#[allow(clippy::too_many_arguments)]
fn upgrade_skill(
    In(i): In<usize>,
    crew: Res<CrewData>,
    selected: Res<Selected>,
    screen: Res<BattleScreen>,
    mut roster: ResMut<Roster>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(id) = selected.0.clone() else {
        return;
    };
    let level = roster.skills(&id)[i];
    let cap = crew.skill_cap(roster.stars(&id));
    if level >= cap {
        toast.show("Потолок умений — поднимите звёзды героя");
        return;
    }
    let (charts, silver) = crew.skill_cost(level);
    if profile.charts < charts || profile.silver < silver {
        toast.show(&format!(
            "Нужно {charts} лоций и {silver} серебра. Лоции дают Бездна облаков и контракты"
        ));
        return;
    }
    profile.charts -= charts;
    profile.silver -= silver;
    roster.raise_skill(&id, i);
    let hero = screen.data.hero(&id);
    let name = hero.map_or("", |h| match i {
        0 => h.basic.name.as_str(),
        1 => h.skill.name.as_str(),
        _ => h.ultimate.name.as_str(),
    });
    toast.show(&format!("{name}: уровень {}", level + 1));
    sfx.write(Sfx("levelup"));
    dirty.0 = true;
}

/// Звёзды героя картинками (в шрифте нет символа звезды).
fn stars_row(parent: &mut ChildSpawnerCommands, assets: &AssetServer, stars: u32, size: f32) {
    parent
        .spawn((
            Node {
                column_gap: px(1),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for i in 1..=6 {
                let icon = if i <= stars {
                    "ui/star.png"
                } else {
                    "ui/star_empty.png"
                };
                row.spawn((
                    Node {
                        width: px(size),
                        height: px(size),
                        ..default()
                    },
                    ImageNode::new(assets.load(icon)),
                    Pickable::IGNORE,
                ));
            }
        });
}

/// Кнопка слияния в едином золочёном стиле с кнопкой «Повысить уровень» и мини-шкалой прогресса.
fn merge_button(
    buttons: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    view: Option<&MergeView>,
) {
    let ready = view.is_some_and(MergeView::ready);
    let mut button = buttons.spawn((
        Node {
            width: px(152),
            height: px(68),
            padding: UiRect::axes(px(12), px(6)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(4),
            flex_shrink: 0.0,
            ..default()
        },
        Skin(if ready { Look::Captain } else { Look::Dark }),
    ));
    button.with_children(|b| {
        b.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(5),
            ..default()
        })
        .with_children(|row| {
            row.spawn(star_icon(assets, 24.0, true));
            row.spawn(style::heading(
                fonts,
                view.map_or("6".into(), |v| format!("{}", v.to)),
                20.0,
                if ready { Color::WHITE } else { GOLD },
            ));
        });
        match view {
            Some(v) => {
                let (have, need) = v.progress();
                let frac = (have as f32 / need.max(1) as f32).clamp(0.0, 1.0);
                b.spawn(Node {
                    width: percent(100),
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    ..default()
                })
                .with_children(|bar_row| {
                    bar_row
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                height: px(7),
                                border_radius: BorderRadius::all(px(4)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.78)),
                            Pickable::IGNORE,
                        ))
                        .with_child((
                            Node {
                                width: percent(frac * 100.0),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BackgroundColor(if ready {
                                Color::WHITE
                            } else {
                                GOLD
                            }),
                        ));
                    bar_row.spawn(style::heading(
                        fonts,
                        format!("{have}/{need}"),
                        12.5,
                        if ready { Color::WHITE } else { BRIGHT },
                    ));
                });
            }
            None => {
                b.spawn(style::heading(fonts, "МАКС", 13.0, style::TEXT_DIM));
            }
        }
    });
    pressable(&mut button);
    if view.is_some() {
        button.observe(
            |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
                open.0 = Some(MERGE_SLOT);
                dirty.0 = true;
            },
        );
    }
}

/// Единый рост героев в левой витрине (`(width, height, left)`), чтобы все герои выглядели
/// одного масштаба и правый край не пересекал карточку статов (`x = 290`).
fn hero_showcase_layout(id: &str) -> (f32, f32, f32) {
    let aspect = hero_full_aspect(id);
    // У Тараса и Рэна широкое оружие/плащ слева: даём небольшой выход влево, сохраняя единый рост.
    let (h, left) = match id {
        "taras" => (354.0, -34.0),
        "ren" => (392.0, -20.0),
        _ => {
            let h = 400.0;
            let w = h * aspect;
            let left = ((286.0 - w) * 0.5).max(2.0);
            return (w, h, left);
        }
    };
    let w = h * aspect;
    (w, h, left)
}

/// Пропорции `ui/full_<id>.png` (`width / height`).
fn hero_full_aspect(id: &str) -> f32 {
    match id {
        "taras" => 470.0 / 519.0,
        "ren" => 467.0 / 600.0,
        "borg" => 424.0 / 600.0,
        "sora" => 375.0 / 600.0,
        "drake" => 364.0 / 600.0,
        "tess" => 326.0 / 600.0,
        "lira" => 323.0 / 600.0,
        "iva" => 300.0 / 600.0,
        "kaya" => 297.0 / 600.0,
        "yarosh" => 289.0 / 600.0,
        "vik" => 286.0 / 600.0,
        "mei" => 285.0 / 600.0,
        "yuna" => 278.0 / 600.0,
        "zara" => 272.0 / 600.0,
        _ => 0.56,
    }
}

/// Звезда-картинка (в шрифте нет «★»).
fn star_icon(assets: &AssetServer, size: f32, lit: bool) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(assets.load(if lit {
            "ui/star.png"
        } else {
            "ui/star_empty.png"
        })),
        Pickable::IGNORE,
    )
}

/// Имя файла значка стихии: `ui/element_<id>.png`.
pub(crate) fn element_id(element: Element) -> &'static str {
    match element {
        Element::Wind => "wind",
        Element::Lightning => "lightning",
        Element::Powder => "powder",
        Element::Steel => "steel",
        Element::Mist => "mist",
    }
}

/// Пустой или заполненный кружок-слот слияния.
fn merge_slot(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    image: Option<String>,
    full: bool,
) {
    const SLOT: f32 = 58.0;
    parent
        .spawn((
            Node {
                width: px(SLOT + 8.0),
                height: px(SLOT + 8.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.11, 0.72)),
            BorderColor::all(if full {
                GOLD
            } else {
                Color::srgba(1.0, 1.0, 1.0, 0.22)
            }),
            Pickable::IGNORE,
        ))
        .with_children(|slot| {
            if let Some(img) = image {
                slot.spawn((
                    Node {
                        width: px(SLOT),
                        height: px(SLOT),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(img),
                        color: if full {
                            Color::WHITE
                        } else {
                            Color::srgba(0.55, 0.55, 0.60, 0.45)
                        },
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            } else {
                slot.spawn(style::heading(fonts, "+", 24.0, style::TEXT_DIM));
            }
        });
}

/// Алтарь возвышения (Sky-Aether): аура стихии, интерактивные слоты копий и ручной выбор
/// героев для слияния («слива»), прирост мощи и кнопка возвышения.
#[allow(clippy::too_many_arguments)]
fn merge_popup(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    crew: &CrewData,
    roster: &Roster,
    hero: &HeroDef,
    view: &MergeView,
    picked_fodder: &[String],
    hero_power: u32,
) {
    let stars = roster.stars(&hero.id);
    let (lvl, skills) = (roster.level(&hero.id), roster.skills(&hero.id));
    let power_at = |s: u32| battle_core::unit_power(&crew.hero_unit(hero, lvl, s, skills));
    let power_next = hero_power + power_at(view.to).saturating_sub(power_at(stars));
    let (now, next) = (crew.rule(stars), crew.rule(view.to));
    let el_col = element_glass(hero.element);
    let el_icon = format!("ui/element_{}.png", element_id(hero.element));

    // Сколько копий каждого героя уже занято в слотах слияния.
    let mut used_counts: HashMap<&str, u32> = HashMap::new();
    for fid in picked_fodder {
        *used_counts.entry(fid.as_str()).or_insert(0) += 1;
    }

    // Кандидаты на слив: сначала герои той же стихии, затем остальные, потом лишние свои.
    let mut candidates: Vec<(&HeroDef, u32, bool)> = data
        .heroes
        .iter()
        .filter_map(|h| {
            let total_spare = if h.id == hero.id {
                roster.copies(&h.id).saturating_sub(view.own_need)
            } else {
                roster.copies(&h.id)
            };
            let used = used_counts.get(h.id.as_str()).copied().unwrap_or(0);
            let rem = total_spare.saturating_sub(used);
            (total_spare > 0).then_some((h, rem, h.element == hero.element))
        })
        .collect();
    candidates.sort_by_key(|(h, rem, same_el)| (h.id == hero.id, !*same_el, u32::MAX - *rem, h.id.clone()));

    let picked_count = picked_fodder.len() as u32;
    let own_met = view.own_have >= view.own_need;
    let fodder_met = picked_count >= view.fodder_need;
    let ready = own_met && fodder_met;
    let can_autofill = picked_count < view.fodder_need && candidates.iter().any(|(_, rem, _)| *rem > 0);

    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.02, 0.06, 0.74)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
            open.0 = None;
            dirty.0 = true;
        },
    );
    shade.with_children(|bg| {
        let mut panel = bg.spawn((
            Node {
                width: percent(100),
                max_width: px(508),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(18)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_bottom(vec![
                    ColorStop::new(Color::srgba(0.07, 0.11, 0.22, 0.98), percent(0)),
                    ColorStop::new(Color::srgba(0.03, 0.05, 0.11, 0.99), percent(100)),
                ])
                .into(),
            ]),
            BorderColor::all(if ready {
                GOLD
            } else {
                el_col.with_alpha(0.75)
            }),
            BoxShadow::new(
                Color::srgba(0.0, 0.0, 0.0, 0.65),
                px(0),
                px(10),
                px(0),
                px(24),
            ),
            style::UiPopIn::modal(),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
            // 1. ШАПКА АЛТАРЯ С АУРОЙ СТИХИИ, ПОРТРЕТОМ И ПЕРЕХОДОМ ЗВЁЗД
            p.spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::new(px(16), px(14), px(14), px(14)),
                    column_gap: px(14),
                    align_items: AlignItems::Center,
                    border: UiRect::bottom(px(1)),
                    ..default()
                },
                BackgroundGradient(vec![
                    LinearGradient::to_right(vec![
                        ColorStop::new(el_col.with_alpha(0.24), percent(0)),
                        ColorStop::new(Color::srgba(0.05, 0.08, 0.16, 0.20), percent(75)),
                    ])
                    .into(),
                ]),
                BorderColor::all(el_col.with_alpha(0.32)),
            ))
            .with_children(|hdr| {
                // Портрет героя в сияющей ауре стихии + значок стихии в углу.
                hdr.spawn(Node {
                    width: px(72),
                    height: px(72),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|av| {
                    av.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(96),
                            height: px(96),
                            ..default()
                        },
                        ImageNode::new(assets.load("fx/glow.png"))
                            .with_color(el_col.with_alpha(0.55)),
                        style::UiGlowPulse::new(0.2),
                        Pickable::IGNORE,
                    ));
                    av.spawn(style::medallion(assets, &hero.id, 66.0, false));
                    av.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            right: px(-2),
                            bottom: px(-2),
                            width: px(26),
                            height: px(26),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.04, 0.06, 0.12, 0.94)),
                        BorderColor::all(el_col),
                        Pickable::IGNORE,
                    ))
                    .with_child((
                        Node {
                            width: px(18),
                            height: px(18),
                            ..default()
                        },
                        ImageNode::new(assets.load(el_icon.clone())),
                        Pickable::IGNORE,
                    ));
                });

                // Имя, ранг, стихия и дуга звёзд `★★★ › ★★★★`.
                hdr.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|mid| {
                    mid.spawn(Node {
                        column_gap: px(7),
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    })
                    .with_children(|title| {
                        style::rank_badge(title, fonts, hero.rank, 11.0);
                        title.spawn(style::heading(fonts, &hero.name, 20.0, Color::WHITE));
                        style::tag(
                            title,
                            fonts,
                            element_label(hero.element),
                            el_col.with_alpha(0.18),
                            el_col.with_alpha(0.65),
                            el_col,
                        );
                    });
                    mid.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(7),
                        ..default()
                    })
                    .with_children(|st| {
                        stars_row(st, assets, stars, 17.0);
                        st.spawn(style::heading(fonts, "›", 24.0, GOLD));
                        stars_row(st, assets, view.to, 17.0);
                    });
                });

                let mut close = hdr.spawn((
                    Node {
                        width: px(36),
                        height: px(34),
                        flex_shrink: 0.0,
                        align_self: AlignSelf::FlexStart,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Dark),
                ));
                close.with_child(style::heading(fonts, "×", 20.0, PARCHMENT));
                pressable(&mut close);
                close.observe(
                    |_: On<PointerClick>, mut open: ResMut<SkillOpen>, mut dirty: ResMut<CrewDirty>| {
                        open.0 = None;
                        dirty.0 = true;
                    },
                );
            });

            // 2. ТЕЛО АЛТАРЯ: СЛОТЫ + ВЫБОР КОРМА + ПРИРОСТ + КНОПКИ
            p.spawn(Node {
                width: percent(100),
                padding: UiRect::axes(px(16), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(11),
                ..default()
            })
            .with_children(|body| {
                // Два витражных блока слотов в один ряд (или один по центру на 2★).
                let own_image = format!("ui/hero_{}.png", hero.id);
                body.spawn(Node {
                    width: percent(100),
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|slots_row| {
                    // Блок А: копии самого героя.
                    if view.own_need > 0 {
                        let own_have = view.own_have.min(view.own_need);
                        slots_row
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: px(0),
                                    padding: UiRect::axes(px(10), px(9)),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    row_gap: px(8),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(12)),
                                    ..default()
                                },
                                BackgroundColor(style::GLASS_SUB),
                                BorderColor::all(if own_met {
                                    GOLD.with_alpha(0.75)
                                } else {
                                    style::GLASS_BORDER_SOFT
                                }),
                            ))
                            .with_children(|blk| {
                                blk.spawn(Node {
                                    width: percent(100),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|h| {
                                    h.spawn(style::heading(fonts, &hero.name, 13.0, PARCHMENT));
                                    h.spawn(style::heading(
                                        fonts,
                                        format!("{own_have}/{}", view.own_need),
                                        14.0,
                                        if own_met {
                                            BETTER
                                        } else {
                                            Color::srgb(1.0, 0.56, 0.48)
                                        },
                                    ));
                                });
                                blk.spawn(Node {
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    column_gap: px(8),
                                    flex_wrap: FlexWrap::Wrap,
                                    row_gap: px(6),
                                    ..default()
                                })
                                .with_children(|row| {
                                    for i in 0..view.own_need {
                                        merge_slot(
                                            row,
                                            assets,
                                            fonts,
                                            Some(own_image.clone()),
                                            i < view.own_have,
                                        );
                                    }
                                });
                            });
                    }

                    // Блок Б: интерактивные слоты героев для слияния.
                    if view.fodder_need > 0 {
                        slots_row
                            .spawn((
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: px(0),
                                    padding: UiRect::axes(px(10), px(9)),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    row_gap: px(8),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(12)),
                                    ..default()
                                },
                                BackgroundColor(style::GLASS_SUB),
                                BorderColor::all(if fodder_met {
                                    GOLD.with_alpha(0.75)
                                } else {
                                    el_col.with_alpha(0.45)
                                }),
                            ))
                            .with_children(|blk| {
                                blk.spawn(Node {
                                    width: percent(100),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|h| {
                                    h.spawn(Node {
                                        column_gap: px(5),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|lbl| {
                                        lbl.spawn((
                                            Node {
                                                width: px(16),
                                                height: px(16),
                                                ..default()
                                            },
                                            ImageNode::new(assets.load(el_icon.clone())),
                                            Pickable::IGNORE,
                                        ));
                                        lbl.spawn(style::heading(
                                            fonts,
                                            "Для слияния",
                                            13.0,
                                            PARCHMENT,
                                        ));
                                    });
                                    h.spawn(style::heading(
                                        fonts,
                                        format!("{picked_count}/{}", view.fodder_need),
                                        14.0,
                                        if fodder_met {
                                            BETTER
                                        } else {
                                            Color::srgb(1.0, 0.56, 0.48)
                                        },
                                    ));
                                });
                                blk.spawn(Node {
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    column_gap: px(8),
                                    flex_wrap: FlexWrap::Wrap,
                                    row_gap: px(6),
                                    ..default()
                                })
                                .with_children(|row| {
                                    for i in 0..view.fodder_need as usize {
                                        let picked = picked_fodder.get(i).cloned();
                                        let full = picked.is_some();
                                        let mut slot = row.spawn((
                                            Node {
                                                width: px(60),
                                                height: px(60),
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                border: UiRect::all(px(2)),
                                                border_radius: BorderRadius::MAX,
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.03, 0.05, 0.11, 0.78)),
                                            BorderColor::all(if full {
                                                GOLD
                                            } else {
                                                el_col.with_alpha(0.45)
                                            }),
                                        ));
                                        slot.with_children(|s| {
                                            if let Some(fid) = &picked {
                                                s.spawn((
                                                    Node {
                                                        width: px(52),
                                                        height: px(52),
                                                        ..default()
                                                    },
                                                    ImageNode::new(
                                                        assets.load(format!("ui/hero_{fid}.png")),
                                                    ),
                                                    Pickable::IGNORE,
                                                ));
                                                s.spawn((
                                                    Node {
                                                        position_type: PositionType::Absolute,
                                                        top: px(-3),
                                                        right: px(-3),
                                                        width: px(20),
                                                        height: px(20),
                                                        justify_content: JustifyContent::Center,
                                                        align_items: AlignItems::Center,
                                                        border: UiRect::all(px(1)),
                                                        border_radius: BorderRadius::MAX,
                                                        ..default()
                                                    },
                                                    BackgroundColor(Color::srgba(0.58, 0.14, 0.16, 0.96)),
                                                    BorderColor::all(Color::srgba(1.0, 0.72, 0.68, 0.85)),
                                                    Pickable::IGNORE,
                                                ))
                                                .with_child(style::heading(
                                                    fonts,
                                                    "×",
                                                    12.0,
                                                    Color::WHITE,
                                                ));
                                            } else {
                                                s.spawn((
                                                    Node {
                                                        position_type: PositionType::Absolute,
                                                        width: px(30),
                                                        height: px(30),
                                                        ..default()
                                                    },
                                                    ImageNode::new(assets.load(el_icon.clone()))
                                                        .with_color(Color::srgba(1.0, 1.0, 1.0, 0.24)),
                                                    Pickable::IGNORE,
                                                ));
                                                s.spawn(style::heading(fonts, "+", 24.0, el_col));
                                            }
                                        });
                                        if full {
                                            pressable(&mut slot);
                                            slot.observe(
                                                move |_: On<PointerClick>, mut commands: Commands| {
                                                    commands.run_system_cached_with(unpick_fodder, i);
                                                },
                                            );
                                        }
                                    }
                                });
                            });
                    }
                });

                // 3. ПАНЕЛЬ РУЧНОГО ВЫБОРА КОПИЙ ДЛЯ СЛИЯНИЯ («КОГО СЛИТЬ»)
                if view.fodder_need > 0 {
                    body.spawn((
                        Node {
                            width: percent(100),
                            padding: UiRect::axes(px(11), px(9)),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(12)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.03, 0.05, 0.11, 0.72)),
                        BorderColor::all(style::GLASS_BORDER_SOFT),
                    ))
                    .with_children(|tray| {
                        tray.spawn(Node {
                            width: percent(100),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|th| {
                            th.spawn(style::heading(
                                fonts,
                                "Кого использовать для слияния",
                                12.5,
                                PARCHMENT,
                            ));
                            let mut auto_btn = style::action_button(
                                th,
                                fonts,
                                "Автовыбор",
                                if can_autofill { Look::Dark } else { Look::Off },
                                28.0,
                                11.5,
                            );
                            if can_autofill {
                                pressable(&mut auto_btn);
                                auto_btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached(auto_pick_fodder);
                                });
                            }
                        });

                        if candidates.is_empty() {
                            tray.spawn((
                                Node {
                                    align_self: AlignSelf::Center,
                                    padding: UiRect::vertical(px(6)),
                                    ..default()
                                },
                                text(
                                    fonts,
                                    "Нет свободных копий — загляните в Таверну",
                                    false,
                                    12.0,
                                    style::TEXT_DIM,
                                ),
                            ));
                        } else {
                            tray.spawn(Node {
                                display: Display::Grid,
                                width: percent(100),
                                grid_template_columns: vec![RepeatedGridTrack::flex(5, 1.0)],
                                column_gap: px(7),
                                row_gap: px(7),
                                ..default()
                            })
                            .with_children(|grid| {
                                for (cand, rem, same_el) in candidates.iter().take(10) {
                                    let active = *rem > 0 && !fodder_met;
                                    let c_el = element_glass(cand.element);
                                    let mut cell = grid.spawn((
                                        Node {
                                            width: percent(100),
                                            height: px(82),
                                            padding: UiRect::new(px(4), px(4), px(6), px(4)),
                                            flex_direction: FlexDirection::Column,
                                            justify_content: JustifyContent::SpaceBetween,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(px(if *same_el { 1.5 } else { 1.0 })),
                                            border_radius: BorderRadius::all(px(10)),
                                            ..default()
                                        },
                                        BackgroundColor(if active {
                                            if *same_el {
                                                c_el.with_alpha(0.14)
                                            } else {
                                                style::GLASS_SUB
                                            }
                                        } else {
                                            Color::srgba(0.04, 0.05, 0.09, 0.65)
                                        }),
                                        BorderColor::all(if active {
                                            if *same_el {
                                                c_el.with_alpha(0.85)
                                            } else {
                                                style::GLASS_BORDER
                                            }
                                        } else {
                                            style::GLASS_BORDER_SOFT
                                        }),
                                    ));
                                    cell.with_children(|c| {
                                        c.spawn((
                                            Node {
                                                width: px(48),
                                                height: px(48),
                                                ..default()
                                            },
                                            ImageNode {
                                                image: assets.load(format!("ui/hero_{}.png", cand.id)),
                                                color: if active {
                                                    Color::WHITE
                                                } else {
                                                    Color::srgba(0.45, 0.45, 0.50, 0.55)
                                                },
                                                ..default()
                                            },
                                            Pickable::IGNORE,
                                        ));
                                        // Значок стихии в левом верхнем углу.
                                        c.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                top: px(3),
                                                left: px(3),
                                                width: px(18),
                                                height: px(18),
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                border_radius: BorderRadius::MAX,
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.86)),
                                            Pickable::IGNORE,
                                        ))
                                        .with_child((
                                            Node {
                                                width: px(14),
                                                height: px(14),
                                                ..default()
                                            },
                                            ImageNode::new(assets.load(format!(
                                                "ui/element_{}.png",
                                                element_id(cand.element)
                                            ))),
                                            Pickable::IGNORE,
                                        ));
                                        // Остаток свободных копий в правом верхнем углу.
                                        c.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                top: px(3),
                                                right: px(3),
                                                padding: UiRect::axes(px(4), px(0)),
                                                border_radius: BorderRadius::all(px(5)),
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.86)),
                                            Pickable::IGNORE,
                                        ))
                                        .with_child(style::heading(
                                            fonts,
                                            format!("×{rem}"),
                                            10.5,
                                            if active { GOLD } else { style::TEXT_DIM },
                                        ));
                                        c.spawn(style::heading(
                                            fonts,
                                            &cand.name,
                                            10.5,
                                            if active { Color::WHITE } else { style::TEXT_DIM },
                                        ));
                                    });
                                    if active {
                                        let cid = cand.id.clone();
                                        pressable(&mut cell);
                                        style::hover_lift(&mut cell);
                                        cell.observe(
                                            move |_: On<PointerClick>, mut commands: Commands| {
                                                commands.run_system_cached_with(
                                                    pick_fodder,
                                                    cid.clone(),
                                                );
                                            },
                                        );
                                    }
                                }
                            });
                        }
                    });
                }

                // 4. ЧТО ПРИБАВИТ ЗВЕЗДА: МОЩЬ + ПОТОЛКИ + УСИЛЕНИЯ (БЕЗ СОКРАЩЕНИЙ)
                body.spawn((
                    Node {
                        width: percent(100),
                        padding: UiRect::axes(px(12), px(9)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(7),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|stats| {
                    stats
                        .spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: px(8),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(style::icon(assets, "power", 30.0));
                            row.spawn(style::heading(
                                fonts,
                                crate::power::format(hero_power),
                                19.0,
                                PARCHMENT,
                            ));
                            row.spawn(style::heading(fonts, "›", 24.0, GOLD));
                            row.spawn(style::heading(
                                fonts,
                                crate::power::format(power_next),
                                22.0,
                                BETTER,
                            ));
                        });
                    stats
                        .spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            column_gap: px(8),
                            row_gap: px(6),
                            ..default()
                        })
                        .with_children(|gains| {
                            let gain_pill = |gains: &mut ChildSpawnerCommands,
                                             image: Option<String>,
                                             line: String| {
                                gains
                                    .spawn((
                                        Node {
                                            padding: UiRect::axes(px(8), px(4)),
                                            align_items: AlignItems::Center,
                                            column_gap: px(5),
                                            border: UiRect::all(px(1)),
                                            border_radius: BorderRadius::all(px(8)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.05, 0.14, 0.10, 0.72)),
                                        BorderColor::all(BETTER.with_alpha(0.45)),
                                    ))
                                    .with_children(|g| {
                                        if let Some(image) = image {
                                            g.spawn((
                                                Node {
                                                    width: px(22),
                                                    height: px(22),
                                                    ..default()
                                                },
                                                ImageNode::new(assets.load(image)),
                                                Pickable::IGNORE,
                                            ));
                                        }
                                        g.spawn(style::heading(fonts, line, 13.0, BETTER));
                                    });
                            };
                            gain_pill(
                                gains,
                                None,
                                format!("Уровень {} › {}", now.level_cap, next.level_cap),
                            );
                            if next.skill_cap > now.skill_cap {
                                gain_pill(
                                    gains,
                                    Some(format!("ui/skill_{}_0.png", hero.id)),
                                    format!("Умения {} › {}", now.skill_cap, next.skill_cap),
                                );
                            }
                            if hero.passive.is_some()
                                && let Some((_, k)) =
                                    crew.passive_boost.iter().find(|(from, _)| *from == view.to)
                            {
                                gain_pill(
                                    gains,
                                    Some(format!("ui/passive_{}.png", hero.id)),
                                    format!("Пассивка +{}%", ((k - 1.0) * 100.0).round()),
                                );
                            }
                            if view.to == crew.ult_boost_from_star {
                                gain_pill(
                                    gains,
                                    Some(format!("ui/skill_{}_2.png", hero.id)),
                                    format!("Ульта +{}%", ((crew.ult_boost - 1.0) * 100.0).round()),
                                );
                            }
                            if view.to == crew.skill_cut_from_star {
                                gain_pill(
                                    gains,
                                    Some(format!("ui/skill_{}_1.png", hero.id)),
                                    "Перезарядка −1 ход".into(),
                                );
                            }
                        });
                });

                // 5. КНОПКИ ВНИЗУ: ТАВЕРНА + «ВОЗВЫСИТЬ»
                body.spawn(Node {
                    width: percent(100),
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    let mut tavern = row.spawn((
                        Node {
                            width: px(60),
                            height: px(52),
                            flex_shrink: 0.0,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Skin(Look::Dark),
                    ));
                    tavern.with_child((
                        Node {
                            width: px(40),
                            height: px(40),
                            ..default()
                        },
                        ImageNode::new(assets.load("ui/nav_tavern.png")),
                        Pickable::IGNORE,
                    ));
                    pressable(&mut tavern);
                    tavern.observe(|_: On<PointerClick>, mut next: ResMut<NextState<Screen>>| {
                        next.set(Screen::Tavern);
                    });
                    let mut go = row.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: px(52),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            column_gap: px(8),
                            ..default()
                        },
                        Skin(if ready { Look::Go } else { Look::Off }),
                    ));
                    go.with_children(|b| {
                        b.spawn(star_icon(assets, 26.0, ready));
                        b.spawn(style::heading(
                            fonts,
                            "Возвысить",
                            19.0,
                            if ready { Color::WHITE } else { style::TEXT_DIM },
                        ));
                    });
                    if ready {
                        pressable(&mut go);
                        go.observe(merge_hero);
                    }
                });
            });
        });
    });
}

/// Добавить копию выбранного героя в слот слияния.
fn pick_fodder(
    In(cand_id): In<String>,
    crew: Res<CrewData>,
    selected: Res<Selected>,
    roster: Res<Roster>,
    mut picks: ResMut<MergePicks>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(hero_id) = selected.0.clone() else {
        return;
    };
    let stars = roster.stars(&hero_id);
    if stars >= crew.max_stars() {
        return;
    }
    let rule = crew.rule(stars + 1);
    if picks.hero.as_deref() != Some(hero_id.as_str()) {
        picks.hero = Some(hero_id.clone());
        picks.fodder.clear();
    }
    if picks.fodder.len() >= rule.fodder as usize {
        return;
    }
    let total_spare = if cand_id == hero_id {
        roster.copies(&cand_id).saturating_sub(rule.copies)
    } else {
        roster.copies(&cand_id)
    };
    let used = picks.fodder.iter().filter(|x| *x == &cand_id).count() as u32;
    if used < total_spare {
        picks.fodder.push(cand_id);
        sfx.write(Sfx("click"));
        dirty.0 = true;
    }
}

/// Убрать копию из слота слияния по тапу.
fn unpick_fodder(
    In(slot_idx): In<usize>,
    mut picks: ResMut<MergePicks>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
) {
    if slot_idx < picks.fodder.len() {
        picks.fodder.remove(slot_idx);
        sfx.write(Sfx("click"));
        dirty.0 = true;
    }
}

/// Автоматически заполнить пустые слоты слияния (сначала та же стихия).
fn auto_pick_fodder(
    crew: Res<CrewData>,
    selected: Res<Selected>,
    screen: Res<BattleScreen>,
    roster: Res<Roster>,
    mut picks: ResMut<MergePicks>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(hero_id) = selected.0.clone() else {
        return;
    };
    let Some(hero) = screen.data.hero(&hero_id) else {
        return;
    };
    let stars = roster.stars(&hero_id);
    if stars >= crew.max_stars() {
        return;
    }
    let rule = crew.rule(stars + 1);
    if picks.hero.as_deref() != Some(hero_id.as_str()) {
        picks.hero = Some(hero_id.clone());
        picks.fodder.clear();
    }
    let need = rule.fodder as usize;
    if picks.fodder.len() >= need {
        return;
    }
    let mut others: Vec<(&String, bool, u32)> = screen
        .data
        .heroes
        .iter()
        .filter(|h| h.id != hero_id)
        .filter_map(|h| {
            let total = roster.copies(&h.id);
            let used = picks.fodder.iter().filter(|x| *x == &h.id).count() as u32;
            let rem = total.saturating_sub(used);
            (rem > 0).then_some((&h.id, h.element == hero.element, rem))
        })
        .collect();
    others.sort_by_key(|(hid, same_el, rem)| (!*same_el, u32::MAX - *rem, (*hid).clone()));
    for (oid, _, rem) in others {
        for _ in 0..rem {
            if picks.fodder.len() < need {
                picks.fodder.push(oid.clone());
            }
        }
    }
    let own_spare = roster.copies(&hero_id).saturating_sub(rule.copies);
    let own_used = picks.fodder.iter().filter(|x| *x == &hero_id).count() as u32;
    for _ in 0..own_spare.saturating_sub(own_used) {
        if picks.fodder.len() < need {
            picks.fodder.push(hero_id.clone());
        }
    }
    sfx.write(Sfx("click"));
    dirty.0 = true;
}

/// Слить выбранные копии в звезду героя из Алтаря возвышения.
#[allow(clippy::too_many_arguments)]
fn merge_hero(
    _: On<PointerClick>,
    crew: Res<CrewData>,
    selected: Res<Selected>,
    mut roster: ResMut<Roster>,
    mut picks: ResMut<MergePicks>,
    mut dirty: ResMut<CrewDirty>,
    mut sfx: MessageWriter<Sfx>,
    mut open: ResMut<SkillOpen>,
) {
    let Some(id) = selected.0.clone() else {
        return;
    };
    let chosen = if picks.hero.as_deref() == Some(id.as_str()) {
        picks.fodder.as_slice()
    } else {
        &[]
    };
    if let Ok(plan) = roster.merge_plan_with_fodder(&crew, &id, chosen) {
        roster.merge(&id, &plan);
        picks.hero = None;
        picks.fodder.clear();
        open.0 = None;
        sfx.write(Sfx("ssr"));
        dirty.0 = true;
    }
}

/// Героя ещё нет — кнопка ведёт в Таверну.
fn to_tavern_button(buttons: &mut ChildSpawnerCommands, fonts: &Fonts, chapter: Option<u32>) {
    let mut button = buttons.spawn((
        Node {
            flex_grow: 1.0,
            height: px(56),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Go),
    ));
    button.with_children(|b| {
        b.spawn(style::heading(
            fonts,
            "Нанять в Таверне",
            20.0,
            Color::WHITE,
        ));
        b.spawn(text(
            fonts,
            match chapter {
                Some(c) => format!("или придёт сам за главу {c}"),
                None => "герой выпадает при найме".to_string(),
            },
            false,
            12.0,
            PARCHMENT,
        ));
    });
    pressable(&mut button);
    button.observe(|_: On<PointerClick>, mut next: ResMut<NextState<Screen>>| {
        next.set(Screen::Tavern);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use battle_core::Effect;

    fn crew() -> CrewData {
        CrewData::bundled()
    }

    fn data() -> GameData {
        GameData::bundled().expect("данные корректны")
    }

    #[test]
    fn merge_needs_copies() {
        let (data, crew) = (data(), crew());
        let mut roster = Roster::new(&crew);
        assert!(roster.merge_plan(&data, &crew, "ren", 0).is_err());
        roster.recruit("ren"); // копия
        let plan = roster
            .merge_plan(&data, &crew, "ren", 0)
            .expect("до 2★ хватает одной копии");
        roster.merge("ren", &plan);
        assert_eq!(roster.stars("ren"), 2);
        assert_eq!(roster.copies("ren"), 0);
    }

    #[test]
    fn fodder_comes_from_same_element_first() {
        let (data, crew) = (data(), crew());
        let mut roster = Roster::new(&crew);
        // Мэй и Сора — ветер. Мэй до 2★, потом до 3★: 1 своя копия + 2 корма.
        roster.recruit("mei");
        let p = roster.merge_plan(&data, &crew, "mei", 0).unwrap();
        roster.merge("mei", &p);
        roster.recruit("sora");
        roster.recruit("sora");
        roster.recruit("sora"); // у Соры 2 копии
        roster.recruit("mei");
        let plan = roster.merge_plan(&data, &crew, "mei", 0).unwrap();
        assert_eq!(plan.own, 1);
        assert_eq!(plan.fodder, vec![("sora".to_string(), 2)]);
        roster.merge("mei", &plan);
        assert_eq!(roster.stars("mei"), 3);
        assert_eq!(roster.copies("sora"), 0);
    }

    #[test]
    fn spare_own_copies_replace_fodder() {
        let (data, crew) = (data(), crew());
        let mut roster = Roster::new(&crew);
        roster.recruit("borg");
        let p = roster.merge_plan(&data, &crew, "borg", 0).unwrap();
        roster.merge("borg", &p);
        // У стали других героев нет: 3★ — 1 копия + 2 своих вместо корма.
        for _ in 0..3 {
            roster.recruit("borg");
        }
        let plan = roster.merge_plan(&data, &crew, "borg", 0).unwrap();
        assert_eq!(plan.own, 3);
        assert!(plan.fodder.is_empty());
    }

    #[test]
    fn other_heroes_fill_fodder_without_figureheads() {
        let (data, crew) = (data(), crew());
        let mut roster = Roster::new(&crew);
        roster.recruit("mei");
        let p = roster.merge_plan(&data, &crew, "mei", 9).unwrap();
        assert_eq!(p.figureheads, 0, "фигуры не используются");
        roster.merge("mei", &p);
        // Своей копии нет — улучшить нельзя.
        assert!(roster.merge_plan(&data, &crew, "mei", 9).is_err());
        roster.recruit("mei");
        // Без копий других героев улучшить нельзя, даже если figureheads = 9.
        assert!(roster.merge_plan(&data, &crew, "mei", 9).is_err());
        // Добавляем копии других героев (Сора — ветер, Рэн — молния): оба подходят.
        roster.recruit("sora");
        roster.recruit("sora");
        roster.recruit("ren");
        let plan = roster.merge_plan(&data, &crew, "mei", 9).unwrap();
        assert_eq!(plan.figureheads, 0);
        assert_eq!(plan.fodder.len(), 2);
        assert_eq!(plan.fodder[0], ("sora".to_string(), 1));
    }

    #[test]
    fn stars_make_hero_stronger() {
        let (data, crew) = (data(), crew());
        let ren = data.hero("ren").unwrap();
        let one = crew.hero_unit(ren, 10, 1, [1, 1, 1]);
        let three = crew.hero_unit(ren, 10, 3, [1, 1, 1]);
        assert!(three.stats.atk > one.stats.atk && three.stats.max_hp > one.stats.max_hp);
    }

    #[test]
    fn ur_rank_gives_stat_bonus() {
        let (data, crew) = (data(), crew());
        assert!(crew.ur_stat_bonus > 0.0);
        for id in ["tess", "borg", "mei"] {
            let h = data.hero(id).unwrap();
            assert_eq!(h.rank, HeroRank::Ur, "{id} должен быть UR");
            let raw = h.to_unit(10).stats;
            let unit = crew.hero_unit(h, 10, 1, [1, 1, 1]).stats;
            assert!(unit.max_hp > raw.max_hp && unit.atk > raw.atk && unit.def > raw.def);
            assert_eq!(unit.spd, raw.spd);
        }
        for id in ["ren", "zara"] {
            let h = data.hero(id).unwrap();
            assert_eq!(h.rank, HeroRank::Ssr);
            assert_eq!(crew.hero_unit(h, 10, 1, [1, 1, 1]).stats, h.to_unit(10).stats);
        }
    }

    #[test]
    fn skills_raise_power_and_cut_cooldown() {
        let (data, crew) = (data(), crew());
        let ren = data.hero("ren").unwrap();
        let base = crew.hero_unit(ren, 1, 1, [1, 1, 1]);
        let up = crew.hero_unit(ren, 1, 1, [3, 5, 2]);
        let dmg = |u: &UnitDef| match u.basic.effects[0].effect {
            Effect::Damage { multiplier } => multiplier,
            _ => 0.0,
        };
        assert!(dmg(&up) > dmg(&base));
        let cd = |u: &UnitDef| u.skill.as_ref().unwrap().cooldown;
        assert_eq!(cd(&up), cd(&base) - 1);
    }

    #[test]
    fn first_level_costs_base() {
        let crew = crew();
        let cost = crew.level_cost(1);
        assert_eq!(cost.journals, crew.journal_steps[0].1.round() as u32);
        assert_eq!(cost.silver, crew.silver_per_level);
    }

    #[test]
    fn each_level_costs_more() {
        let crew = crew();
        for level in 1..crew.level_cap(crew.max_stars()) {
            let (a, b) = (crew.level_cost(level), crew.level_cost(level + 1));
            assert!(
                b.journals > a.journals && b.silver > a.silver,
                "уровень {level}"
            );
        }
    }
}

#[cfg(test)]
mod drag_tests {
    use super::put_in_slot;

    fn team(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn drop_swaps_or_replaces() {
        let mut t = team(&["a", "b", "c", "d"]);
        put_in_slot(&mut t, 4, "d", 0);
        assert_eq!(t, team(&["d", "b", "c", "a"]));
        put_in_slot(&mut t, 4, "e", 1);
        assert_eq!(t, team(&["d", "e", "c", "a"]));
        let mut t = team(&["a", "b"]);
        put_in_slot(&mut t, 4, "c", 3);
        assert_eq!(t, team(&["a", "b", "c"]));
    }
}
