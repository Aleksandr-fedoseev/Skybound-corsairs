//! Пиратские кланы (гильдии) и Клановые боссы (решение #224).
//!
//! 4 вкладки в едином витражном окне Sky-Aether:
//! - **Клан** — обзор, уровень клана (общий боевой бонус +1%..+10% к HP/ATK/DEF), ежедневная
//!   отметка, вклад в казну (3/день) и состав соклановцев.
//! - **Босс клана** — общая полоса HP на весь клан, 4 циклических тира боссов, 2 попытки в день,
//!   сундуки за убийство босса и таблица урона участников клана за неделю.
//! - **Лавка клана** — недельный магазин за клановые монеты (`guild_coins`), включая ротацию
//!   копии UR-героя (Тэсс / Борг / Мэй).
//! - **Рейтинг** — недельная таблица 10 небесных кланов.

use std::collections::HashMap;

use battle_core::Element;
use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::{CustomFight, FightKind};
use crate::contracts::Deed;
use crate::crew::Roster;
use crate::events::week;
use crate::menu::{
    GOLD, MenuRebuild, PARCHMENT, Profile, Progress, RED_DOT, Toast, Voyage, pressable, text,
};
use crate::save::{now, today};
use crate::story::VoyageRequest;
use crate::style::{self, CardTier, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);
const GREEN: Color = Color::srgb(0.46, 0.94, 0.62);

#[derive(Resource, Deserialize)]
pub struct GuildData {
    pub create_silver: u32,
    pub max_level: u32,
    pub xp_base: u32,
    pub xp_per_level: u32,
    pub stat_pct_per_level: f32,
    pub checkin_xp: u32,
    pub checkin_coins: u32,
    pub checkin_supplies: u32,
    pub donations_per_day: u32,
    pub donations: Vec<DonationDef>,
    pub boss_attempts_per_day: u32,
    pub boss_turn_limit: u32,
    pub boss_level_offset: i32,
    pub attempt_coins_base: u32,
    pub attempt_silver_base: u32,
    pub attempt_journals_base: u32,
    pub presets: Vec<PresetClan>,
    pub bosses: Vec<ClanBossDef>,
    pub shop: Vec<ClanShopOffer>,
    pub rival_clans: Vec<RivalClan>,
}

#[derive(Clone, Deserialize)]
pub struct DonationDef {
    pub id: String,
    pub currency: String,
    pub cost: u32,
    pub xp: u32,
    pub coins: u32,
}

#[derive(Clone, Deserialize)]
pub struct PresetClan {
    pub id: String,
    pub name: String,
    pub motto: String,
    pub emblem: String,
    pub start_level: u32,
    pub members: Vec<ClanMateDef>,
}

#[derive(Clone, Deserialize)]
pub struct ClanMateDef {
    pub name: String,
    pub hero: String,
    pub power_factor: f32,
    pub dmg_factor: f32,
}

#[derive(Clone, Deserialize)]
pub struct ClanBossDef {
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub boss: String,
    #[serde(default)]
    pub adds: Vec<String>,
    #[serde(default)]
    pub wind: Option<Element>,
    pub hp_mult: f32,
    pub kill_coins: u32,
    pub kill_doubloons: u32,
    pub kill_details: u32,
    pub kill_cores: u32,
}

#[derive(Clone, Deserialize)]
pub struct ClanShopOffer {
    pub id: String,
    pub kind: String,
    pub amount: u32,
    pub price: u32,
    pub limit: u32,
}

#[derive(Clone, Deserialize)]
pub struct RivalClan {
    pub name: String,
    pub level: u32,
    pub kills: u32,
    pub base_damage: u64,
}

impl GuildData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/guild.json"))
            .expect("data/guild.json корректен")
    }

    pub fn preset(&self, id: &str) -> Option<&PresetClan> {
        self.presets.iter().find(|p| p.id == id)
    }

    /// Уровень клана, текущий опыт внутри уровня и сколько нужно до следующего.
    pub fn level_progress(&self, xp: u32) -> (u32, u32, u32) {
        let mut lvl = 1u32;
        let mut left = xp;
        while lvl < self.max_level {
            let need = self.xp_base + (lvl - 1) * self.xp_per_level;
            if left < need {
                return (lvl, left, need);
            }
            left -= need;
            lvl += 1;
        }
        let cap = self.xp_base + (self.max_level.saturating_sub(1)) * self.xp_per_level;
        (self.max_level, cap, cap)
    }

    /// Опыт, необходимый, чтобы сразу быть на уровне `target_level`.
    pub fn xp_for_level(&self, target_level: u32) -> u32 {
        let mut total = 0;
        for lvl in 1..target_level.min(self.max_level) {
            total += self.xp_base + (lvl - 1) * self.xp_per_level;
        }
        total
    }

    pub fn boss_for_tier(&self, tier: u32) -> &ClanBossDef {
        &self.bosses[tier as usize % self.bosses.len()]
    }

    /// Максимальное HP кланового босса на данном тире и уровне.
    pub fn boss_max_hp(&self, game: &GameData, tier: u32, level: u32) -> u64 {
        let def = self.boss_for_tier(tier);
        let loop_scale = 1.0 + (tier as usize / self.bosses.len()) as f32 * 0.45;
        let base = game
            .enemy(&def.boss)
            .map_or(2000, |e| e.to_unit(level).stats.max_hp);
        ((base as f32 * def.hp_mult * loop_scale).round() as u64).max(1000)
    }

    pub fn boss_fight(&self, tier: u32, level: u32) -> CustomFight {
        let def = self.boss_for_tier(tier);
        let mut enemies = vec![(def.boss.clone(), level)];
        enemies.extend(def.adds.iter().map(|a| (a.clone(), level)));
        CustomFight {
            title: format!("Клан · {}", def.title),
            kind: FightKind::ClanBoss,
            enemies,
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: Vec::new(),
            charged: false,
            boost: Default::default(),
            wind: def.wind,
            enemy_hp: def.hp_mult,
            turn_limit: Some(self.boss_turn_limit),
            extra_mods: Default::default(),
            fixed_allies: Vec::new(),
            fixed_seed: None,
            fixed_front: None,
            force_manual: false,
        }
    }

    /// Какой UR-герой продаётся в Лавке клана на этой неделе.
    pub fn weekly_ur_hero<'a>(&self, week_num: u64, game: &'a GameData) -> Option<&'a game_data::HeroDef> {
        let urs: Vec<&game_data::HeroDef> = game.heroes.iter().filter(|h| h.rank.is_ur()).collect();
        if urs.is_empty() {
            return game.heroes.first();
        }
        Some(urs[week_num as usize % urs.len()])
    }
}

/// Состояние клана и прогресс по клановому боссу (сохраняется в save.rs).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuildState {
    /// ID пресета клана (`Some("custom")` — свой клан). `None` — игрок не в клане.
    pub clan_id: Option<String>,
    pub name: String,
    pub motto: String,
    pub emblem: String,
    pub xp: u32,
    /// День последней ежедневной отметки.
    pub checkin_day: u64,
    /// День и число вкладов в казну.
    pub donate_day: u64,
    pub donations_today: u32,
    /// Неделя текущего цикла кланового босса и лавки.
    pub week: u64,
    /// Уровень кланового босса (фиксируется на неделю от прогресса).
    pub boss_level: u32,
    /// Текущий тир босса (0 = Тир I, 1 = Тир II, ... — растёт после каждого убийства!).
    pub boss_tier: u32,
    /// Суммарный урон по текущему боссу (игрок + соклановцы).
    pub boss_damage: u64,
    /// Урон самого игрока за эту неделю (для рейтинга внутри клана).
    pub player_week_damage: u64,
    /// Сколько раз клан убил боссов на этой неделе.
    pub bosses_killed_week: u32,
    /// Незабранные сундуки за убийства клановых боссов (тиры убитых боссов).
    pub pending_kill_chests: Vec<u32>,
    /// День и число попыток боя с боссом.
    pub boss_day: u64,
    pub boss_attempts: u32,
    /// Последний день, за который начислен вклад соклановцев.
    pub sim_day: u64,
    /// Покупки в Лавке клана на этой неделе.
    pub shop_bought: HashMap<String, u32>,
}

impl GuildState {
    pub fn in_clan(&self) -> bool {
        self.clan_id.is_some()
    }

    /// Боевой бонус клана (+1% к HP/ATK/DEF за уровень клана).
    pub fn stat_bonus(&self, data: &GuildData) -> f32 {
        if !self.in_clan() {
            return 0.0;
        }
        let (lvl, _, _) = data.level_progress(self.xp);
        lvl as f32 * data.stat_pct_per_level
    }

    pub fn join_preset(&mut self, preset: &PresetClan, data: &GuildData, recommended: u32) {
        let w = week();
        let d = today();
        self.clan_id = Some(preset.id.clone());
        self.name = preset.name.clone();
        self.motto = preset.motto.clone();
        self.emblem = preset.emblem.clone();
        self.xp = data.xp_for_level(preset.start_level);
        if self.week != w {
            self.reset_week(w, recommended, data);
        }
        self.sim_day = d;
    }

    pub fn create_custom(&mut self, data: &GuildData, recommended: u32) {
        let w = week();
        let d = today();
        self.clan_id = Some("custom".into());
        self.name = "Чёрная Ласточка".into();
        self.motto = "Наш ветер — наша воля".into();
        self.emblem = "ui/emblem_captain.png".into();
        self.xp = 0;
        if self.week != w {
            self.reset_week(w, recommended, data);
        }
        self.sim_day = d;
    }

    pub fn leave(&mut self) {
        self.clan_id = None;
        self.name.clear();
        self.motto.clear();
        self.emblem.clear();
        self.xp = 0;
        self.boss_damage = 0;
        self.pending_kill_chests.clear();
    }

    fn reset_week(&mut self, w: u64, recommended: u32, data: &GuildData) {
        self.week = w;
        self.boss_level = (recommended as i32 + data.boss_level_offset).max(1) as u32;
        self.boss_tier = 0;
        self.boss_damage = 0;
        self.player_week_damage = 0;
        self.bosses_killed_week = 0;
        self.pending_kill_chests.clear();
        self.shop_bought.clear();
    }

    pub fn roll(&mut self, data: &GuildData, game: &GameData, recommended: u32) {
        let w = week();
        let d = today();
        if self.week != w {
            self.reset_week(w, recommended, data);
            self.sim_day = d;
        }
        if self.donate_day != d {
            self.donate_day = d;
            self.donations_today = 0;
        }
        if self.boss_day != d {
            self.boss_day = d;
            self.boss_attempts = 0;
        }
        // Если наступил новый день и игрок в клане — соклановцы за ночь внесли часть урона
        // (до 65% HP босса, чтобы решающий удар и добивание оставались за игроком).
        if self.in_clan() && self.sim_day != d {
            self.sim_day = d;
            let max_hp = data.boss_max_hp(game, self.boss_tier, self.boss_level);
            let cap = (max_hp as f32 * 0.65) as u64;
            let mate_hit = (max_hp as f32 * 0.28) as u64;
            if self.boss_damage < cap {
                self.boss_damage = (self.boss_damage + mate_hit).min(cap);
            }
        }
    }

    pub fn checkin_ready(&self) -> bool {
        self.in_clan() && self.checkin_day != today()
    }

    pub fn do_checkin(&mut self, data: &GuildData, profile: &mut Profile) -> bool {
        if !self.checkin_ready() {
            return false;
        }
        self.checkin_day = today();
        self.xp += data.checkin_xp;
        profile.guild_coins += data.checkin_coins;
        profile.supplies += data.checkin_supplies;
        true
    }

    pub fn donations_left(&self, data: &GuildData) -> u32 {
        if self.donate_day == today() {
            data.donations_per_day.saturating_sub(self.donations_today)
        } else {
            data.donations_per_day
        }
    }

    pub fn donate(&mut self, def: &DonationDef, data: &GuildData, profile: &mut Profile) -> bool {
        if !self.in_clan() || self.donations_left(data) == 0 {
            return false;
        }
        let ok = match def.currency.as_str() {
            "silver" if profile.silver >= def.cost => {
                profile.silver -= def.cost;
                true
            }
            "ether" if profile.ether >= def.cost => {
                profile.ether -= def.cost;
                true
            }
            "doubloons" if profile.doubloons >= def.cost => {
                profile.doubloons -= def.cost;
                true
            }
            _ => false,
        };
        if !ok {
            return false;
        }
        let d = today();
        if self.donate_day != d {
            self.donate_day = d;
            self.donations_today = 0;
        }
        self.donations_today += 1;
        self.xp += def.xp;
        profile.guild_coins += def.coins;
        true
    }

    pub fn attempts_left(&self, data: &GuildData) -> u32 {
        if !self.in_clan() {
            return 0;
        }
        if self.boss_day == today() {
            data.boss_attempts_per_day.saturating_sub(self.boss_attempts)
        } else {
            data.boss_attempts_per_day
        }
    }

    pub fn spend_boss_attempt(&mut self, data: &GuildData, game: &GameData, recommended: u32) -> bool {
        self.roll(data, game, recommended);
        if self.attempts_left(data) == 0 {
            return false;
        }
        self.boss_attempts += 1;
        true
    }

    /// Записать урон по клановому боссу; выдать награду за попытку и проверить убийство босса!
    pub fn record_boss_damage(
        &mut self,
        damage: u32,
        data: &GuildData,
        game: &GameData,
        profile: &mut Profile,
    ) -> Summary {
        let max_hp = data.boss_max_hp(game, self.boss_tier, self.boss_level).max(1);
        let dmg = damage as u64;
        self.player_week_damage += dmg;
        self.boss_damage += dmg;
        self.xp += 35;

        // Награда за саму попытку зависит от доли снятого HP.
        let share = (dmg as f32 / max_hp as f32).clamp(0.05, 1.0);
        let mult = 1.0 + share * 1.4;
        let coins = (data.attempt_coins_base as f32 * mult).round() as u32;
        let silver = (data.attempt_silver_base as f32 * mult).round() as u32;
        let journals = (data.attempt_journals_base as f32 * mult).round() as u32;
        profile.guild_coins += coins;
        profile.silver += silver;
        profile.journals += journals;

        let mut kills_now = 0u32;
        while self.boss_damage >= data.boss_max_hp(game, self.boss_tier, self.boss_level) {
            let hp = data.boss_max_hp(game, self.boss_tier, self.boss_level);
            self.boss_damage -= hp;
            self.pending_kill_chests.push(self.boss_tier);
            self.boss_tier += 1;
            self.bosses_killed_week += 1;
            self.xp += 120;
            kills_now += 1;
        }

        let mut sum = Summary::new(format!("Урон клановому боссу: {}", style::compact(damage)))
            .gain("guild_coins", coins as i64)
            .gain("silver", silver as i64)
            .gain("journals", journals as i64);
        if kills_now > 0 {
            sum = sum.chip(
                format!("Босс повержен! Сундук клана ждёт (×{kills_now})"),
                Tone::Gold,
            );
        } else {
            let hp_now = data.boss_max_hp(game, self.boss_tier, self.boss_level).max(1);
            let left_pct = ((hp_now.saturating_sub(self.boss_damage)) as f32 / hp_now as f32 * 100.0)
                .clamp(0.0, 100.0)
                .round();
            sum = sum.chip(format!("У босса осталось {left_pct}% здоровья"), Tone::Info);
        }
        sum
    }

    /// Забрать все сундуки за убитых клановых боссов.
    pub fn claim_kill_chests(&mut self, data: &GuildData, profile: &mut Profile) -> (u32, u32, u32, u32) {
        let mut coins = 0;
        let mut doubloons = 0;
        let mut details = 0;
        let mut cores = 0;
        for tier in self.pending_kill_chests.drain(..) {
            let def = data.boss_for_tier(tier);
            coins += def.kill_coins;
            doubloons += def.kill_doubloons;
            details += def.kill_details;
            cores += def.kill_cores;
        }
        profile.guild_coins += coins;
        profile.doubloons += doubloons;
        profile.details += details;
        profile.storm_cores += cores;
        (coins, doubloons, details, cores)
    }

    pub fn bought_count(&self, id: &str) -> u32 {
        if self.week == week() {
            self.shop_bought.get(id).copied().unwrap_or(0)
        } else {
            0
        }
    }

    pub fn buy_offer(
        &mut self,
        offer: &ClanShopOffer,
        data: &GuildData,
        game: &GameData,
        roster: &mut Roster,
        profile: &mut Profile,
    ) -> Result<String, &'static str> {
        let cur = self.bought_count(&offer.id);
        if cur >= offer.limit {
            return Err("Лимит на неделю исчерпан");
        }
        if profile.guild_coins < offer.price {
            return Err("Не хватает клановых монет");
        }
        profile.guild_coins -= offer.price;
        *self.shop_bought.entry(offer.id.clone()).or_insert(0) += 1;
        let msg = match offer.kind.as_str() {
            "ur_copy" => {
                if let Some(h) = data.weekly_ur_hero(week(), game) {
                    let is_new = roster.recruit(&h.id);
                    if is_new {
                        format!("Новый UR-герой в команде: {}!", h.name)
                    } else {
                        format!("UR-герой получен: {}!", h.name)
                    }
                } else {
                    "UR-герой получен".into()
                }
            }
            "letters" => {
                profile.letters += offer.amount;
                format!("Получено вербовочных листов: +{}", offer.amount)
            }
            "doubloons" => {
                profile.doubloons += offer.amount;
                format!("Получено дублонов: +{}", offer.amount)
            }
            "figureheads" => {
                profile.figureheads += offer.amount;
                format!("Получено носовых фигур: +{}", offer.amount)
            }
            "storm_cores" => {
                profile.storm_cores += offer.amount;
                format!("Получено буревых ядер: +{}", offer.amount)
            }
            "charts" => {
                profile.charts += offer.amount;
                format!("Получено лоций: +{}", offer.amount)
            }
            "details" => {
                profile.details += offer.amount;
                format!("Получено деталей: +{}", offer.amount)
            }
            _ => "Покупка совершена".into(),
        };
        Ok(msg)
    }

    /// Красная точка на кнопке «Клан» на главной.
    pub fn ready_count(&self, data: &GuildData) -> usize {
        if !self.in_clan() {
            return 1;
        }
        usize::from(self.checkin_ready())
            + self.pending_kill_chests.len()
            + usize::from(self.attempts_left(data) > 0)
    }

    /// Соклановцы выбранного клана (для пресета или кастомного клана).
    fn mates<'a>(&self, data: &'a GuildData) -> &'a [ClanMateDef] {
        self.clan_id
            .as_deref()
            .and_then(|id| data.preset(id))
            .map(|p| p.members.as_slice())
            .unwrap_or_else(|| data.presets[0].members.as_slice())
    }

    /// Таблица урона соклановцев за неделю (включая игрока), отсортированная по убыванию.
    fn member_damage_board(
        &self,
        data: &GuildData,
        best_power: u32,
        lead_hero: &str,
    ) -> Vec<(String, String, u32, u64, bool)> {
        let base_pwr = best_power.max(4500) as f32;
        let day_in_week = (now() / 86_400 + 3) % 7 + 1;
        let mut rows: Vec<(String, String, u32, u64, bool)> = self
            .mates(data)
            .iter()
            .map(|m| {
                let pwr = (base_pwr * m.power_factor).round() as u32;
                let dmg = ((base_pwr * 1.65) * m.dmg_factor * day_in_week as f32).round() as u64;
                (m.name.clone(), m.hero.clone(), pwr, dmg, false)
            })
            .collect();
        rows.push((
            "Вы (Капитан)".into(),
            lead_hero.to_string(),
            best_power.max(1000),
            self.player_week_damage,
            true,
        ));
        rows.sort_by_key(|r| std::cmp::Reverse(r.3));
        rows
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GuildTab {
    Home,
    Boss,
    Shop,
    Rank,
}

#[derive(Resource, Default)]
pub struct GuildOpen(pub Option<GuildTab>);

pub fn plugin(app: &mut App) {
    let initial = match std::env::var("SKYBOUND_MODAL").as_deref() {
        Ok("guild") => Some(GuildTab::Home),
        Ok("guild_boss") => Some(GuildTab::Boss),
        Ok("guild_shop") => Some(GuildTab::Shop),
        Ok("guild_rank") => Some(GuildTab::Rank),
        _ => None,
    };
    let mut state = GuildState::default();
    if matches!(
        std::env::var("SKYBOUND_MODAL").as_deref(),
        Ok("guild_boss") | Ok("guild_shop") | Ok("guild_rank")
    ) {
        let data = GuildData::bundled();
        state.join_preset(&data.presets[0], &data, 10);
        state.boss_damage = 14_200;
        state.player_week_damage = 9_400;
        state.pending_kill_chests.push(0);
    }
    app.insert_resource(GuildData::bundled())
        .insert_resource(state)
        .insert_resource(GuildOpen(initial));
}

/// Кнопка «Клан» на главной (справа под Кладами — 4×4 симметрия с левой колонкой).
pub fn button(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    ready: usize,
) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(292),
            right: px(10),
            width: px(84),
            height: px(62),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::TabOff),
    ));
    b.with_children(|c| {
        c.spawn(style::icon(assets, "guild", 32.0));
        c.spawn(style::heading(fonts, "Клан", 12.5, GOLD));
        if ready > 0 {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-6),
                    right: px(-6),
                    min_width: px(20),
                    height: px(20),
                    padding: UiRect::horizontal(px(4)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(RED_DOT),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(fonts, ready.to_string(), 12.0, Color::WHITE));
        }
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<GuildOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(GuildTab::Home);
            rebuild.0 = true;
        },
    );
}

/// Главная панель «Пиратский клан» (модальное окно Sky-Aether).
#[allow(clippy::too_many_arguments)]
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: GuildTab,
    data: &GuildData,
    guild: &GuildState,
    profile: &Profile,
    roster: &Roster,
    game: &GameData,
    progress: &Progress,
) {
    let rec = crate::boss::recommended(game, progress);
    let mut view = guild.clone();
    view.roll(data, game, rec);

    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(12), px(12), px(64), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.66)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>,
         mut open: ResMut<GuildOpen>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = None;
            rebuild.0 = true;
        },
    );
    shade.with_children(|shade| {
        let mut panel = shade.spawn((
            Node {
                flex_grow: 1.0,
                min_height: px(0),
                padding: UiRect::axes(px(14), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                ..default()
            },
            Skin(Look::Tile),
            style::UiPopIn::modal(),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
                // Шапка окна
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|t| {
                        t.spawn(style::icon(assets, "guild", 28.0));
                        let title = if view.in_clan() {
                            format!("Клан «{}»", view.name)
                        } else {
                            "Пиратские кланы".into()
                        };
                        t.spawn(style::heading(fonts, title, 18.0, style::GLASS_GOLD));
                    });
                    hdr.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|r| {
                        style::cost_capsule(
                            r,
                            assets,
                            fonts,
                            &[("guild_coins", profile.guild_coins)],
                            12.5,
                            BRIGHT,
                        );
                        let mut close = style::action_button(r, fonts, "×", Look::Dark, 34.0, 19.0);
                        pressable(&mut close);
                        close.observe(
                            |_: On<PointerClick>,
                             mut open: ResMut<GuildOpen>,
                             mut rebuild: ResMut<MenuRebuild>| {
                                open.0 = None;
                                rebuild.0 = true;
                            },
                        );
                    });
                });

                if !view.in_clan() {
                    lobby_view(p, assets, fonts, data, profile);
                    return;
                }

                // 4 вкладки клана
                let boss_badges = view.pending_kill_chests.len()
                    + usize::from(view.attempts_left(data) > 0);
                p.spawn(Node {
                    column_gap: px(5),
                    ..default()
                })
                .with_children(|row| {
                    for (t, label, badge) in [
                        (GuildTab::Home, "Клан", usize::from(view.checkin_ready())),
                        (GuildTab::Boss, "Босс", boss_badges),
                        (GuildTab::Shop, "Лавка", 0),
                        (GuildTab::Rank, "Рейтинг", 0),
                    ] {
                        let active = t == tab;
                        let mut b = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                height: px(36),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Skin(if active { Look::TabOn } else { Look::TabOff }),
                        ));
                        b.with_children(|c| {
                            c.spawn(style::heading(
                                fonts,
                                label,
                                13.0,
                                if active { Color::WHITE } else { PARCHMENT },
                            ));
                            if badge > 0 {
                                c.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        top: px(-4),
                                        right: px(-3),
                                        min_width: px(18),
                                        height: px(18),
                                        padding: UiRect::horizontal(px(4)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border_radius: BorderRadius::MAX,
                                        ..default()
                                    },
                                    BackgroundColor(RED_DOT),
                                    Pickable::IGNORE,
                                ))
                                .with_child(style::heading(
                                    fonts,
                                    badge.to_string(),
                                    10.5,
                                    Color::WHITE,
                                ));
                            }
                        });
                        pressable(&mut b);
                        b.observe(
                            move |_: On<PointerClick>,
                                  mut open: ResMut<GuildOpen>,
                                  mut rebuild: ResMut<MenuRebuild>| {
                                open.0 = Some(t);
                                rebuild.0 = true;
                            },
                        );
                    }
                });

                let lead = roster
                    .team
                    .first()
                    .map(String::as_str)
                    .unwrap_or("ren");
                match tab {
                    GuildTab::Home => home_tab(p, assets, fonts, data, &view, profile, lead),
                    GuildTab::Boss => boss_tab(p, assets, fonts, data, &view, game, profile, lead),
                    GuildTab::Shop => shop_tab(p, assets, fonts, data, &view, game, profile),
                    GuildTab::Rank => rank_tab(p, assets, fonts, data, &view),
                }
            });
    });
}

/// Экран выбора или создания пиратского клана.
fn lobby_view(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GuildData,
    profile: &Profile,
) {
    // Баннер клановой бухты — только 3 коротких тега, без длинного текста.
    p.spawn((
        Node {
            width: percent(100),
            height: px(124),
            flex_shrink: 0.0,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode {
            image: assets.load("ui/bg_event_blockade.jpg"),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        BorderColor::all(GOLD.with_alpha(0.75)),
    ))
    .with_children(|hero| {
        hero.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(0),
                padding: UiRect::axes(px(10), px(8)),
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.12, 0.80)),
        ))
        .with_children(|bar| {
            style::tag(
                bar,
                fonts,
                "Босс клана",
                Color::srgba(0.46, 0.14, 0.16, 0.90),
                style::RANK_UR_BORDER,
                Color::WHITE,
            );
            style::tag(
                bar,
                fonts,
                "+10% отряду",
                Color::srgba(0.12, 0.30, 0.22, 0.90),
                GREEN,
                GREEN,
            );
            style::tag(
                bar,
                fonts,
                "Лавка UR",
                Color::srgba(0.42, 0.28, 0.08, 0.90),
                GOLD,
                GOLD,
            );
        });
    });

    // Кнопка основания своего клана
    let can_create = profile.silver >= data.create_silver;
    let create_cost = data.create_silver;
    let mut create_row = p.spawn((
        Node {
            padding: UiRect::axes(px(12), px(9)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.14, 0.12, 0.06, 0.88)),
        BorderColor::all(GOLD),
    ));
    create_row.with_children(|r| {
        r.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|left| {
            left.spawn((
                Node {
                    width: px(36),
                    height: px(36),
                    ..default()
                },
                ImageNode::new(assets.load("ui/emblem_captain.png")),
            ));
            left.spawn(style::heading(fonts, "Свой клан", 15.0, BRIGHT));
            style::tag(
                left,
                fonts,
                "Уровень 1",
                style::GLASS_SUB,
                style::GLASS_BORDER_SOFT,
                PARCHMENT,
            );
        });
        let mut btn = r.spawn((
            Node {
                height: px(36),
                padding: UiRect::horizontal(px(10)),
                column_gap: px(6),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(if can_create { Look::Go } else { Look::Off }),
        ));
        btn.with_children(|b| {
            style::cost_capsule(
                b,
                assets,
                fonts,
                &[("silver", create_cost)],
                12.0,
                if can_create { Color::WHITE } else { style::COST_RED },
            );
        });
        if can_create {
            pressable(&mut btn);
            btn.observe(
                move |_: On<PointerClick>, mut pending: ResMut<crate::confirm::PendingPurchase>| {
                    pending.ask(crate::confirm::PurchasePrompt {
                        title: "Создать клан?".into(),
                        preview: crate::confirm::Preview::Image("ui/emblem_captain.png".into()),
                        qty: None,
                        costs: vec![("silver", create_cost)],
                        confirm_label: "Создать",
                        action: crate::confirm::PurchaseAction::ClanCreate,
                    });
                },
            );
        }
    });

    // Список 4 готовых кланов — лаконично: герб, имя, уровень/бонус, кнопка
    style::scroll_area(p, 8.0).with_children(|list| {
        for preset in &data.presets {
            let pid = preset.id.clone();
            let bonus_pct = (preset.start_level as f32 * data.stat_pct_per_level * 100.0).round() as u32;
            list.spawn((
                Node {
                    padding: UiRect::axes(px(12), px(9)),
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: px(42),
                        height: px(42),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode::new(assets.load(&preset.emblem)),
                ));
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(3),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(style::heading(fonts, &preset.name, 14.5, BRIGHT));
                    col.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|tags| {
                        style::tag(
                            tags,
                            fonts,
                            format!("Уровень {}", preset.start_level),
                            Color::srgba(0.14, 0.22, 0.34, 0.90),
                            style::GLASS_CYAN,
                            style::GLASS_CYAN,
                        );
                        style::tag(
                            tags,
                            fonts,
                            format!("+{bonus_pct}%"),
                            Color::srgba(0.12, 0.30, 0.22, 0.90),
                            GREEN,
                            GREEN,
                        );
                    });
                });
                let mut join = style::action_button(row, fonts, "Вступить", Look::Go, 34.0, 12.5);
                pressable(&mut join);
                join.observe(move |_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached_with(join_preset_clan, pid.clone());
                });
            });
        }
    });
}

/// Вкладка 1: обзор клана, ежедневная отметка, вклад в казну и список соклановцев.
fn home_tab(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GuildData,
    view: &GuildState,
    profile: &Profile,
    lead_hero: &str,
) {
    let (lvl, xp, need) = data.level_progress(view.xp);
    let bonus_pct = (view.stat_bonus(data) * 100.0).round() as u32;
    let frac = xp as f32 / need.max(1) as f32;

    // 1. Шапка клана с гербом, уровнем, бонусом статов и кнопкой выхода
    p.spawn((
        Node {
            width: percent(100),
            padding: UiRect::axes(px(12), px(10)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundGradient(vec![
            LinearGradient::to_right(vec![
                ColorStop::new(Color::srgba(0.20, 0.12, 0.08, 0.94), percent(0)),
                ColorStop::new(Color::srgba(0.06, 0.11, 0.22, 0.94), percent(60)),
            ])
            .into(),
        ]),
        BorderColor::all(GOLD.with_alpha(0.82)),
    ))
    .with_children(|card| {
        card.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|top| {
            top.spawn((
                Node {
                    width: px(50),
                    height: px(50),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(assets.load(&view.emblem)),
            ));
            top.spawn(Node {
                flex_grow: 1.0,
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                r.spawn(style::heading(fonts, format!("Уровень {lvl}"), 16.0, GOLD));
                style::tag(
                    r,
                    fonts,
                    format!("+{bonus_pct}% отряду"),
                    Color::srgba(0.12, 0.30, 0.22, 0.92),
                    GREEN,
                    GREEN,
                );
            });
            let mut leave = style::action_button(top, fonts, "Выйти", Look::Dark, 30.0, 11.0);
            pressable(&mut leave);
            leave.observe(|_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached(leave_clan);
            });
        });
        style::glass_meter(
            card,
            fonts,
            frac,
            if lvl >= data.max_level {
                "МАКС".into()
            } else {
                format!("{xp} / {need}")
            },
            GOLD,
            18.0,
        );
    });

    // 2. Отметка + Вклад (компактно, иконками)
    let checkin_ok = view.checkin_ready();
    p.spawn((
        Node {
            padding: UiRect::axes(px(10), px(8)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(style::GLASS_SUB),
        BorderColor::all(if checkin_ok { GOLD } else { style::GLASS_BORDER_SOFT }),
    ))
    .with_children(|row| {
        row.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|c| {
            c.spawn(style::heading(fonts, "Отметка", 14.0, BRIGHT));
            style::costs(
                c,
                assets,
                fonts,
                &[
                    ("guild_coins", data.checkin_coins),
                    ("supplies", data.checkin_supplies),
                ],
                12.0,
                PARCHMENT,
            );
        });
        let mut btn = style::action_button(
            row,
            fonts,
            if checkin_ok { "Забрать" } else { "ОК" },
            if checkin_ok { Look::Go } else { Look::Off },
            32.0,
            12.5,
        );
        if checkin_ok {
            pressable(&mut btn);
            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached(do_guild_checkin);
            });
        }
    });

    // 3 карточки вклада
    let don_left = view.donations_left(data);
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|h| {
        h.spawn(style::heading(fonts, "Вклад", 13.5, PARCHMENT));
        h.spawn(style::heading(
            fonts,
            format!("{don_left}/{}", data.donations_per_day),
            12.5,
            if don_left > 0 { GOLD } else { style::TEXT_DIM },
        ));
    });
    p.spawn(Node {
        column_gap: px(8),
        ..default()
    })
    .with_children(|row| {
        for d in &data.donations {
            let have = match d.currency.as_str() {
                "silver" => profile.silver,
                "ether" => profile.ether,
                _ => profile.doubloons,
            };
            let can = don_left > 0 && have >= d.cost;
            let did = d.id.clone();
            let currency: &'static str = match d.currency.as_str() {
                "silver" => "silver",
                "ether" => "ether",
                _ => "doubloons",
            };
            let cost = d.cost;
            let reward_coins = d.coins;
            let mut card = row.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    padding: UiRect::axes(px(6), px(7)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(if can {
                    style::GLASS_BORDER
                } else {
                    style::GLASS_BORDER_SOFT
                }),
            ));
            card.with_children(|c| {
                style::costs(c, assets, fonts, &[("guild_coins", d.coins)], 12.0, GOLD);
                c.spawn(text(fonts, format!("+{} опыта", d.xp), false, 10.5, style::TEXT_DIM));
                let mut b = c.spawn((
                    Node {
                        width: percent(100),
                        height: px(30),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(if can { Look::Go } else { Look::Off }),
                ));
                b.with_children(|bc| {
                    style::cost_capsule(
                        bc,
                        assets,
                        fonts,
                        &[(currency, cost)],
                        10.5,
                        if have >= cost { BRIGHT } else { style::COST_RED },
                    );
                });
                if can {
                    pressable(&mut b);
                    b.observe(
                        move |_: On<PointerClick>,
                              mut pending: ResMut<crate::confirm::PendingPurchase>| {
                            pending.ask(crate::confirm::PurchasePrompt {
                                title: "Вклад в клан".into(),
                                preview: crate::confirm::Preview::Icon("guild_coins"),
                                qty: Some(format!("+{reward_coins}")),
                                costs: vec![(currency, cost)],
                                confirm_label: "Внести",
                                action: crate::confirm::PurchaseAction::ClanDonate(did.clone()),
                            });
                        },
                    );
                }
            });
        }
    });

    // 3. Участники (компактно, с иконкой силы вместо слов)
    p.spawn(style::heading(fonts, "Участники", 13.5, PARCHMENT));
    let board = view.member_damage_board(data, profile.best_power, lead_hero);
    style::scroll_area(p, 6.0).with_children(|list| {
        for (i, (name, hero_id, pwr, dmg, is_me)) in board.iter().enumerate() {
            list.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(6)),
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(if *is_me {
                    Color::srgba(0.20, 0.16, 0.06, 0.85)
                } else {
                    style::GLASS_SUB
                }),
                BorderColor::all(if *is_me {
                    GOLD
                } else {
                    style::GLASS_BORDER_SOFT
                }),
            ))
            .with_children(|row| {
                row.spawn(style::heading(
                    fonts,
                    format!("#{}", i + 1),
                    13.0,
                    if i == 0 { GOLD } else { PARCHMENT },
                ));
                row.spawn(style::medallion(assets, hero_id, 34.0, false));
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(1),
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(style::heading(
                        fonts,
                        name,
                        13.0,
                        if *is_me { GOLD } else { Color::WHITE },
                    ));
                    crate::power::badge(c, assets, fonts, *pwr, 11.5, style::TEXT_DIM);
                });
                row.spawn(style::heading(
                    fonts,
                    style::compact((*dmg).min(u32::MAX as u64) as u32),
                    13.5,
                    style::GLASS_CYAN,
                ));
            });
        }
    });
}

/// Вкладка 2: Клановый босс (общий HP, тир, награда за убийство, 2 попытки/день, рейтинг урона).
#[allow(clippy::too_many_arguments)]
fn boss_tab(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GuildData,
    view: &GuildState,
    game: &GameData,
    profile: &Profile,
    lead_hero: &str,
) {
    let def = data.boss_for_tier(view.boss_tier);
    let max_hp = data.boss_max_hp(game, view.boss_tier, view.boss_level).max(1);
    let hp_left = max_hp.saturating_sub(view.boss_damage);
    let hp_frac = hp_left as f32 / max_hp as f32;
    let attempts_left = view.attempts_left(data);

    // 1. Витрина кланового босса
    p.spawn((
        Node {
            width: percent(100),
            padding: UiRect::axes(px(12), px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(9),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode {
            image: assets.load("ui/bg_drift_storm.jpg"),
            image_mode: NodeImageMode::Stretch,
            visual_box: VisualBox::BorderBox,
            color: Color::srgba(0.60, 0.56, 0.72, 0.92),
            ..default()
        },
        BorderColor::all(style::RANK_UR_BORDER),
    ))
    .with_children(|card| {
        card.spawn(Node {
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|top| {
            // Портрет босса с инспекцией по клику
            let bid = def.boss.clone();
            let mut port = top.spawn((
                Node {
                    width: px(74),
                    height: px(74),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(14)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.10, 0.06, 0.14, 0.92)),
                BorderColor::all(GOLD),
            ));
            port.with_child((
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/unit_{bid}.png"))),
                Pickable::IGNORE,
            ));
            pressable(&mut port);
            port.observe(
                move |_: On<PointerClick>,
                      mut commands: Commands,
                      assets: Res<AssetServer>,
                      fonts: Res<Fonts>,
                      screen: Res<crate::battle_screen::BattleScreen>| {
                    if let Some(enemy) = screen.data.enemy(&bid) {
                        crate::enemy_info::open(
                            &mut commands,
                            &assets,
                            &fonts,
                            enemy,
                            Screen::Menu,
                        );
                    }
                },
            );

            top.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            })
            .with_children(|info| {
                info.spawn(style::heading(fonts, &def.title, 15.5, GOLD));
                info.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|tags| {
                    style::tag(
                        tags,
                        fonts,
                        format!("×{}", view.bosses_killed_week),
                        Color::srgba(0.10, 0.14, 0.24, 0.88),
                        style::GLASS_CYAN,
                        style::GLASS_CYAN,
                    );
                    if let Some(w) = def.wind {
                        tags.spawn((
                            Node {
                                width: px(20),
                                height: px(20),
                                ..default()
                            },
                            ImageNode::new(assets.load(format!(
                                "ui/element_{}.png",
                                crate::crew::element_id(w)
                            ))),
                        ));
                    }
                });
                // Награда за добивание босса
                let mut rewards: Vec<(&str, u32)> = vec![
                    ("guild_coins", def.kill_coins),
                    ("doubloons", def.kill_doubloons),
                    ("details", def.kill_details),
                ];
                if def.kill_cores > 0 {
                    rewards.push(("storm_cores", def.kill_cores));
                }
                style::costs(info, assets, fonts, &rewards, 11.0, BRIGHT);
            });
        });

        // Общая полоса HP кланового босса
        style::glass_meter(
            card,
            fonts,
            hp_frac,
            format!(
                "{} / {} ({}%)",
                style::compact(hp_left.min(u32::MAX as u64) as u32),
                style::compact(max_hp.min(u32::MAX as u64) as u32),
                (hp_frac * 100.0).round() as u32
            ),
            Color::srgb(0.86, 0.24, 0.22),
            22.0,
        );

        // Кнопки: Забрать сундук за убийство + В бой (попытки)
        card.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|acts| {
            if !view.pending_kill_chests.is_empty() {
                let mut claim = style::action_button(
                    acts,
                    fonts,
                    format!("Сундук ×{}", view.pending_kill_chests.len()),
                    Look::Captain,
                    42.0,
                    13.0,
                );
                pressable(&mut claim);
                claim.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(claim_clan_boss_chests);
                });
            }
            let can = attempts_left > 0;
            let mut fight = acts.spawn((
                Node {
                    flex_grow: 1.0,
                    height: px(42),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    ..default()
                },
                Skin(if can { Look::Go } else { Look::Off }),
            ));
            fight.with_child(style::heading(
                fonts,
                format!("В бой ({attempts_left}/{})", data.boss_attempts_per_day),
                14.5,
                if can { Color::WHITE } else { style::TEXT_DIM },
            ));
            if can {
                pressable(&mut fight);
                fight.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(start_clan_boss_fight);
                });
            }
        });
    });

    // 2. Таблица урона участников
    p.spawn(style::heading(fonts, "Урон", 13.5, PARCHMENT));
    let board = view.member_damage_board(data, profile.best_power, lead_hero);
    let top_dmg = board.first().map_or(1, |r| r.3).max(1);
    style::scroll_area(p, 6.0).with_children(|list| {
        for (i, (name, hero_id, _, dmg, is_me)) in board.iter().enumerate() {
            let share = (*dmg as f32 / top_dmg as f32).clamp(0.04, 1.0);
            list.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(7)),
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(if *is_me {
                    Color::srgba(0.20, 0.16, 0.06, 0.85)
                } else {
                    style::GLASS_SUB
                }),
                BorderColor::all(if *is_me {
                    GOLD
                } else {
                    style::GLASS_BORDER_SOFT
                }),
            ))
            .with_children(|row| {
                row.spawn(style::heading(
                    fonts,
                    format!("#{}", i + 1),
                    13.0,
                    if i == 0 { GOLD } else { PARCHMENT },
                ));
                row.spawn(style::medallion(assets, hero_id, 32.0, false));
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(3),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|h| {
                        h.spawn(style::heading(
                            fonts,
                            name,
                            12.5,
                            if *is_me { GOLD } else { Color::WHITE },
                        ));
                        h.spawn(style::heading(
                            fonts,
                            style::compact((*dmg).min(u32::MAX as u64) as u32),
                            12.5,
                            style::GLASS_CYAN,
                        ));
                    });
                    // Полоса вклада
                    col.spawn((
                        Node {
                            height: px(6),
                            border_radius: BorderRadius::all(px(3)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.85)),
                    ))
                    .with_child((
                        Node {
                            width: percent(share * 100.0),
                            height: percent(100),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BackgroundColor(if *is_me { GOLD } else { style::GLASS_CYAN }),
                    ));
                });
            });
        }
    });
}

/// Вкладка 3: Лавка клана (3-колоночная гача-витрина с ротацией UR-героя, без лишнего текста).
fn shop_tab(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GuildData,
    view: &GuildState,
    game: &GameData,
    profile: &Profile,
) {
    let ur_hero = data.weekly_ur_hero(week(), game);

    style::scroll_area(p, 10.0).with_children(|list| {
        list.spawn(Node {
            display: Display::Grid,
            width: percent(100),
            grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
            column_gap: px(10),
            row_gap: px(10),
            ..default()
        })
        .with_children(|grid| {
            for offer in &data.shop {
                let bought = view.bought_count(&offer.id);
                let left = offer.limit.saturating_sub(bought);
                let can = left > 0 && profile.guild_coins >= offer.price;
                let is_ur = offer.kind == "ur_copy";
                let tier = if is_ur || matches!(offer.kind.as_str(), "letters" | "doubloons" | "figureheads") {
                    CardTier::Legendary
                } else if offer.kind == "storm_cores" {
                    CardTier::Epic
                } else {
                    CardTier::Rare
                };

                let mut card = grid.spawn((
                    Node {
                        width: percent(100),
                        height: px(198),
                        padding: UiRect::new(px(12), px(12), px(12), px(38)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                        ImageNode {
                            image: assets.load(tier.file()),
                            image_mode: NodeImageMode::Stretch,
                            visual_box: VisualBox::BorderBox,
                            color: if left == 0 {
                                Color::srgba(0.45, 0.45, 0.50, 0.72)
                            } else {
                                Color::WHITE
                            },
                            ..default()
                        },
                    ));
                    card.with_children(|c| {
                        // Верх: ранг UR (для героя) + счётчик остатка строго внутри рамки
                        c.spawn(Node {
                            width: percent(100),
                            justify_content: if is_ur {
                                JustifyContent::SpaceBetween
                            } else {
                                JustifyContent::FlexEnd
                            },
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|top| {
                            if is_ur {
                                style::rank_badge(top, fonts, game_data::HeroRank::Ur, 8.5);
                            }
                            top.spawn((
                                Node {
                                    padding: UiRect::axes(px(5), px(1)),
                                    border_radius: BorderRadius::all(px(5)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.78)),
                                Pickable::IGNORE,
                            ))
                            .with_child(style::heading(
                                fonts,
                                format!("{left}/{}", offer.limit),
                                10.0,
                                if left > 0 { PARCHMENT } else { style::COST_RED },
                            ));
                        });

                        // Центр: портрет UR-героя или крупная иконка ресурса + количество
                        c.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            row_gap: px(3),
                            ..default()
                        })
                        .with_children(|mid| {
                            if is_ur && let Some(h) = ur_hero {
                                mid.spawn((
                                    Node {
                                        width: px(68),
                                        height: px(74),
                                        border: UiRect::all(px(1.5)),
                                        border_radius: BorderRadius::all(px(10)),
                                        overflow: Overflow::clip(),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::FlexStart,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.14, 0.06, 0.09, 0.92)),
                                    BorderColor::all(style::RANK_UR_BORDER),
                                    Pickable::IGNORE,
                                ))
                                .with_child((
                                    Node {
                                        height: px(136),
                                        width: Val::Auto,
                                        margin: UiRect::top(px(2)),
                                        ..default()
                                    },
                                    ImageNode::new(assets.load(format!("ui/full_{}.png", h.id))),
                                    Pickable::IGNORE,
                                ));
                                mid.spawn(style::heading(fonts, &h.name, 13.0, Color::WHITE));
                            } else {
                                mid.spawn(style::icon(assets, &offer.kind, 60.0));
                                mid.spawn(style::heading(
                                    fonts,
                                    format!("×{}", offer.amount),
                                    15.5,
                                    Color::WHITE,
                                ));
                            }
                        });

                        // Нижняя тёмная полоса текстуры (`82.5%..96.5%`): цена без вложенной коробки.
                        style::gacha_footer(c).with_children(|b| {
                            if left == 0 {
                                b.spawn(style::heading(fonts, "Куплено", 11.0, style::TEXT_DIM));
                            } else {
                                style::cost_capsule(
                                    b,
                                    assets,
                                    fonts,
                                    &[("guild_coins", offer.price)],
                                    11.5,
                                    if can { GOLD } else { style::COST_RED },
                                );
                            }
                        });
                    });
                    if can {
                        let oid = offer.id.clone();
                        let price = offer.price;
                        let (title, preview, qty) = if is_ur && let Some(h) = ur_hero {
                            (
                                format!("{} (UR)", h.name),
                                crate::confirm::Preview::Hero(h.id.clone()),
                                None,
                            )
                        } else {
                            let icon_key: &'static str = match offer.kind.as_str() {
                                "letters" => "letters",
                                "doubloons" => "doubloons",
                                "figureheads" => "figureheads",
                                "storm_cores" => "storm_cores",
                                "charts" => "charts",
                                "details" => "details",
                                _ => "guild_coins",
                            };
                            (
                                "Лавка клана".into(),
                                crate::confirm::Preview::Icon(icon_key),
                                Some(format!("×{}", offer.amount)),
                            )
                        };
                        pressable(&mut card);
                        style::hover_lift(&mut card);
                        card.observe(
                            move |_: On<PointerClick>,
                                  mut pending: ResMut<crate::confirm::PendingPurchase>| {
                                pending.ask(crate::confirm::PurchasePrompt {
                                    title: title.clone(),
                                    preview: preview.clone(),
                                    qty: qty.clone(),
                                    costs: vec![("guild_coins", price)],
                                    confirm_label: "Купить",
                                    action: crate::confirm::PurchaseAction::ClanShopOffer(
                                        oid.clone(),
                                    ),
                                });
                            },
                        );
                    }
            }
        });
    });
}

/// Вкладка 4: Недельный рейтинг 10 небесных кланов.
fn rank_tab(
    p: &mut ChildSpawnerCommands,
    _assets: &AssetServer,
    fonts: &Fonts,
    data: &GuildData,
    view: &GuildState,
) {
    let (my_lvl, _, _) = data.level_progress(view.xp);
    let my_total = view.player_week_damage + view.boss_damage + view.bosses_killed_week as u64 * 25_000;
    let mut rows: Vec<(String, u32, u32, u64, bool)> = data
        .rival_clans
        .iter()
        .map(|c| (c.name.clone(), c.level, c.kills, c.base_damage, false))
        .collect();
    rows.push((
        view.name.clone(),
        my_lvl,
        view.bosses_killed_week,
        my_total,
        true,
    ));
    rows.sort_by_key(|r| std::cmp::Reverse(r.3));

    style::scroll_area(p, 6.0).with_children(|list| {
        for (i, (name, lvl, kills, dmg, is_me)) in rows.iter().enumerate() {
            let place_col = match i {
                0 => GOLD,
                1 => Color::srgb(0.84, 0.88, 0.94),
                2 => Color::srgb(0.86, 0.58, 0.34),
                _ => PARCHMENT,
            };
            list.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(8)),
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(if *is_me {
                    Color::srgba(0.22, 0.16, 0.06, 0.88)
                } else {
                    style::GLASS_SUB
                }),
                BorderColor::all(if *is_me {
                    GOLD
                } else {
                    style::GLASS_BORDER_SOFT
                }),
            ))
            .with_children(|row| {
                row.spawn(style::heading(fonts, format!("#{}", i + 1), 15.0, place_col));
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(1),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(style::heading(
                        fonts,
                        name,
                        13.5,
                        if *is_me { GOLD } else { Color::WHITE },
                    ));
                    col.spawn(text(
                        fonts,
                        format!("Уровень {lvl}"),
                        false,
                        11.0,
                        style::TEXT_DIM,
                    ));
                    col.spawn(text(
                        fonts,
                        format!("Побед: {kills}"),
                        false,
                        10.5,
                        style::TEXT_DIM,
                    ));
                });
                row.spawn(style::heading(
                    fonts,
                    style::compact((*dmg).min(u32::MAX as u64) as u32),
                    13.5,
                    style::GLASS_CYAN,
                ));
            });
        }
    });
}

// ── Интерактивные системы ──

fn join_preset_clan(
    In(id): In<String>,
    data: Res<GuildData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    progress: Res<Progress>,
    mut guild: ResMut<GuildState>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
) {
    let Some(preset) = data.preset(&id) else {
        return;
    };
    let rec = crate::boss::recommended(&screen.data, &progress);
    guild.join_preset(preset, &data, rec);
    sfx.write(Sfx("levelup"));
    toast.show(&format!("Вы вступили в клан «{}»!", preset.name));
    rebuild.0 = true;
}

pub(crate) fn create_custom_clan(
    data: Res<GuildData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    progress: Res<Progress>,
    mut profile: ResMut<Profile>,
    mut guild: ResMut<GuildState>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
) {
    if profile.silver < data.create_silver {
        toast.show("Не хватает серебра для основания клана");
        return;
    }
    profile.silver -= data.create_silver;
    let rec = crate::boss::recommended(&screen.data, &progress);
    guild.create_custom(&data, rec);
    sfx.write(Sfx("ssr"));
    toast.show("Вы основали клан «Чёрная Ласточка»!");
    rebuild.0 = true;
}

fn leave_clan(
    mut guild: ResMut<GuildState>,
    mut open: ResMut<GuildOpen>,
    mut rebuild: ResMut<MenuRebuild>,
    mut toast: ResMut<Toast>,
) {
    guild.leave();
    open.0 = Some(GuildTab::Home);
    toast.show("Вы покинули клан");
    rebuild.0 = true;
}

fn do_guild_checkin(
    data: Res<GuildData>,
    mut guild: ResMut<GuildState>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
) {
    if guild.do_checkin(&data, &mut profile) {
        sfx.write(Sfx("coin"));
        toast.show(&format!(
            "Отметка: +{} монет клана, +{} припасов",
            data.checkin_coins, data.checkin_supplies
        ));
        rebuild.0 = true;
    }
}

pub(crate) fn do_guild_donate(
    In(id): In<String>,
    data: Res<GuildData>,
    mut guild: ResMut<GuildState>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
) {
    let Some(def) = data.donations.iter().find(|d| d.id == id) else {
        return;
    };
    if guild.donate(def, &data, &mut profile) {
        sfx.write(Sfx("coin"));
        toast.show(&format!(
            "Вклад принят: +{} монет клана, +{} опыта",
            def.coins, def.xp
        ));
        rebuild.0 = true;
    } else {
        toast.show("Не хватает ресурсов или лимит вкладов на сегодня исчерпан");
    }
}

fn claim_clan_boss_chests(
    data: Res<GuildData>,
    mut guild: ResMut<GuildState>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
) {
    let (coins, doub, det, cores) = guild.claim_kill_chests(&data, &mut profile);
    if coins > 0 || doub > 0 {
        sfx.write(Sfx("ssr"));
        let extra = if cores > 0 {
            format!(", +{cores} ядер")
        } else {
            String::new()
        };
        toast.show(&format!(
            "Сундук босса: +{coins} монет, +{doub} дублонов, +{det} деталей{extra}"
        ));
        rebuild.0 = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn start_clan_boss_fight(
    data: Res<GuildData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    progress: Res<Progress>,
    mut guild: ResMut<GuildState>,
    mut open: ResMut<GuildOpen>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
    mut toast: ResMut<Toast>,
) {
    let rec = crate::boss::recommended(&screen.data, &progress);
    if !guild.spend_boss_attempt(&data, &screen.data, rec) {
        toast.show("Попытки кланового босса на сегодня закончились");
        return;
    }
    let fight = data.boss_fight(guild.boss_tier, guild.boss_level);
    open.0 = None;
    voyage.custom = Some(fight);
    voyage.from = Screen::Menu;
    req.write(VoyageRequest);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn buy_clan_offer(
    In(id): In<String>,
    data: Res<GuildData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut guild: ResMut<GuildState>,
    mut roster: ResMut<Roster>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
    mut deeds: MessageWriter<Deed>,
) {
    let Some(offer) = data.shop.iter().find(|o| o.id == id) else {
        return;
    };
    match guild.buy_offer(offer, &data, &screen.data, &mut roster, &mut profile) {
        Ok(msg) => {
            sfx.write(Sfx(if offer.kind == "ur_copy" { "ssr" } else { "coin" }));
            deeds.write(Deed("shop_buy"));
            toast.show(&msg);
            rebuild.0 = true;
        }
        Err(msg) => toast.show(msg),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::CrewData;
    use crate::menu::MenuData;

    #[test]
    fn join_checkin_donate_and_stat_bonus_work() {
        let data = GuildData::bundled();
        let mut guild = GuildState::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        assert_eq!(guild.stat_bonus(&data), 0.0);

        guild.join_preset(&data.presets[0], &data, 5);
        assert!(guild.in_clan());
        assert!(guild.stat_bonus(&data) >= 0.03);

        assert!(guild.do_checkin(&data, &mut profile));
        assert!(!guild.do_checkin(&data, &mut profile));
        assert_eq!(profile.guild_coins, data.checkin_coins);

        profile.silver = 2000;
        let d = &data.donations[0];
        assert!(guild.donate(d, &data, &mut profile));
        assert_eq!(guild.donations_left(&data), data.donations_per_day - 1);
    }

    #[test]
    fn clan_boss_shared_hp_kills_and_advances_tier() {
        let data = GuildData::bundled();
        let game = GameData::bundled().unwrap();
        let mut guild = GuildState::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        guild.join_preset(&data.presets[0], &data, 1);
        let hp0 = data.boss_max_hp(&game, 0, guild.boss_level);
        guild.record_boss_damage(hp0 as u32 + 100, &data, &game, &mut profile);
        assert_eq!(guild.boss_tier, 1);
        assert_eq!(guild.bosses_killed_week, 1);
        assert_eq!(guild.pending_kill_chests, vec![0]);

        let (coins, doub, det, _) = guild.claim_kill_chests(&data, &mut profile);
        assert!(coins > 0 && doub > 0 && det > 0);
        assert!(guild.pending_kill_chests.is_empty());
    }

    #[test]
    fn clan_shop_grants_rotating_ur_hero_copy() {
        let data = GuildData::bundled();
        let game = GameData::bundled().unwrap();
        let mut guild = GuildState::default();
        let mut roster = Roster::new(&CrewData::bundled());
        let mut profile = Profile::new(&MenuData::bundled().start);
        guild.join_preset(&data.presets[0], &data, 1);
        profile.guild_coins = 1000;

        let ur_offer = data.shop.iter().find(|o| o.kind == "ur_copy").unwrap();
        let ur = data.weekly_ur_hero(week(), &game).unwrap();
        assert!(ur.rank.is_ur());
        assert!(guild.buy_offer(ur_offer, &data, &game, &mut roster, &mut profile).is_ok());
        assert!(roster.owns(&ur.id));
        // Повторно в эту же неделю купить нельзя (limit = 1).
        assert!(guild.buy_offer(ur_offer, &data, &game, &mut roster, &mut profile).is_err());
    }
}
