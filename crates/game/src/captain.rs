//! Единый «Журнал капитана»: Ранг и перки, 24 Достижения, Сезонный пропуск и Кодекс.
//!
//! Объединяет 4 системы в одном аккуратном 4-вкладочном витражном окне с прокруткой,
//! чтобы не захламлять главный экран лишними кнопками.

use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::abyss::Abyss;
use crate::audio::Sfx;
use crate::codex::{Codex, CodexData, CodexTab};
use crate::contracts::Deed;
use crate::crew::Roster;
use crate::gear::{Gear, LEGENDARY};
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Progress, RED_DOT, pressable};
use crate::pass::{CorsairPass, PassData};
use crate::relics::{RelicData, Relics};
use crate::ship::Ship;
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct CaptainData {
    pub max_rank: u32,
    pub base_xp: u32,
    pub xp_per_rank: u32,
    pub perks: Vec<CaptainPerk>,
    pub rank_reward: RankRewardCfg,
    pub achievements: Vec<AchievementDef>,
}

#[derive(Clone, Deserialize)]
pub struct CaptainPerk {
    pub rank: u32,
    pub title: String,
    #[allow(dead_code)]
    pub desc: String,
    #[serde(default)]
    pub supply_cap: u32,
    #[serde(default)]
    pub silver_pct: f32,
    #[serde(default)]
    pub journals_pct: f32,
    #[serde(default)]
    pub enhance_discount: f32,
    #[serde(default)]
    pub team_stat_pct: f32,
    #[serde(default)]
    pub broadside_pct: f32,
}

#[derive(Clone, Deserialize)]
pub struct RankRewardCfg {
    pub doubloons_base: u32,
    pub doubloons_step: u32,
    pub supplies: u32,
    pub letter_every: u32,
}

#[derive(Clone, Deserialize)]
pub struct AchievementDef {
    pub id: String,
    #[allow(dead_code)]
    pub cat: String,
    pub name: String,
    #[allow(dead_code)]
    pub desc: String,
    pub metric: String,
    pub need: u32,
    pub xp: u32,
    pub doubloons: u32,
    #[serde(default)]
    pub letters: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ActivePerks {
    pub supply_cap: u32,
    pub silver_pct: f32,
    pub journals_pct: f32,
    pub enhance_discount: f32,
    pub team_stat_pct: f32,
    pub broadside_pct: f32,
}

impl CaptainData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/captain.json"))
            .expect("data/captain.json корректен")
    }

    pub fn xp_for_next(&self, rank: u32) -> u32 {
        self.base_xp + self.xp_per_rank * rank.saturating_sub(1)
    }

    pub fn rank_progress(&self, mut xp: u32) -> (u32, u32, u32) {
        let mut rank = 1;
        while rank < self.max_rank {
            let need = self.xp_for_next(rank);
            if xp < need {
                return (rank, xp, need);
            }
            xp -= need;
            rank += 1;
        }
        (self.max_rank, 1, 1)
    }

    pub fn title(&self, rank: u32) -> &str {
        self.perks
            .iter()
            .rev()
            .find(|p| rank >= p.rank)
            .map_or("Свободный корсар", |p| p.title.as_str())
    }

    pub fn active_perks(&self, rank: u32) -> ActivePerks {
        let mut out = ActivePerks::default();
        for p in &self.perks {
            if rank >= p.rank {
                out.supply_cap += p.supply_cap;
                out.silver_pct += p.silver_pct;
                out.journals_pct += p.journals_pct;
                out.enhance_discount += p.enhance_discount;
                out.team_stat_pct += p.team_stat_pct;
                out.broadside_pct += p.broadside_pct;
            }
        }
        out
    }

    pub fn rank_reward_for(&self, rank: u32) -> (u32, u32, u32) {
        let doubloons = self.rank_reward.doubloons_base + self.rank_reward.doubloons_step * rank;
        let supplies = self.rank_reward.supplies;
        let letters = if self.rank_reward.letter_every > 0
            && rank.is_multiple_of(self.rank_reward.letter_every)
        {
            1
        } else {
            0
        };
        (doubloons, supplies, letters)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LifetimeStats {
    pub battles_won: u32,
    pub arena_wins: u32,
    pub boss_fights: u32,
    pub contracts_done: u32,
    pub shop_buys: u32,
    pub gear_crafted: u32,
    pub gear_merged: u32,
    pub tavern_pulls: u32,
    pub expeditions_done: u32,
}

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Captain {
    pub xp: u32,
    pub claimed_ranks: Vec<u32>,
    pub claimed_achievements: Vec<String>,
    pub stats: LifetimeStats,
}

#[derive(Clone, Copy, Default)]
pub struct MetricsSnapshot {
    pub stages_cleared: u32,
    pub total_stars: u32,
    pub abyss_best: u32,
    pub battles_won: u32,
    pub heroes_owned: u32,
    pub max_hero_stars: u32,
    pub ships_owned: u32,
    pub legendary_gear: u32,
    pub max_gear_level: u32,
    pub arena_wins: u32,
    pub boss_fights: u32,
    pub contracts_done: u32,
    pub shop_buys: u32,
    pub gear_merged: u32,
}

impl MetricsSnapshot {
    pub fn collect(
        captain: &Captain,
        progress: &Progress,
        roster: &Roster,
        ship: &Ship,
        abyss: &Abyss,
        gear: &Gear,
    ) -> Self {
        let total_stars: u32 = progress.stars.values().map(|b| b.count_ones()).sum();
        let owned = roster.owned();
        let max_hero_stars = owned.iter().map(|id| roster.stars(id)).max().unwrap_or(1);
        let legendary_gear = gear.items.iter().filter(|i| i.rarity >= LEGENDARY).count() as u32;
        let max_gear_level = gear.items.iter().map(|i| i.level).max().unwrap_or(0);
        Self {
            stages_cleared: progress.cleared as u32,
            total_stars,
            abyss_best: abyss.best,
            battles_won: captain.stats.battles_won.max(progress.cleared as u32),
            heroes_owned: owned.len() as u32,
            max_hero_stars,
            ships_owned: ship.owned.len() as u32,
            legendary_gear,
            max_gear_level,
            arena_wins: captain.stats.arena_wins,
            boss_fights: captain.stats.boss_fights,
            contracts_done: captain.stats.contracts_done,
            shop_buys: captain.stats.shop_buys,
            gear_merged: captain.stats.gear_merged,
        }
    }

    pub fn value(&self, metric: &str) -> u32 {
        match metric {
            "stages_cleared" => self.stages_cleared,
            "total_stars" => self.total_stars,
            "abyss_best" => self.abyss_best,
            "battles_won" => self.battles_won,
            "heroes_owned" => self.heroes_owned,
            "max_hero_stars" => self.max_hero_stars,
            "ships_owned" => self.ships_owned,
            "legendary_gear" => self.legendary_gear,
            "max_gear_level" => self.max_gear_level,
            "arena_wins" => self.arena_wins,
            "boss_fights" => self.boss_fights,
            "contracts_done" => self.contracts_done,
            "shop_buys" => self.shop_buys,
            "gear_merged" => self.gear_merged,
            _ => 0,
        }
    }
}

impl Captain {
    pub fn rank(&self, data: &CaptainData) -> u32 {
        data.rank_progress(self.xp).0
    }

    pub fn perks(&self, data: &CaptainData) -> ActivePerks {
        data.active_perks(self.rank(data))
    }

    pub fn claimable_ranks(&self, data: &CaptainData) -> Vec<u32> {
        let cur = self.rank(data);
        (2..=cur)
            .filter(|r| !self.claimed_ranks.contains(r))
            .collect()
    }

    pub fn claimable_achievements<'a>(
        &self,
        data: &'a CaptainData,
        m: &MetricsSnapshot,
    ) -> Vec<&'a AchievementDef> {
        data.achievements
            .iter()
            .filter(|a| !self.claimed_achievements.contains(&a.id) && m.value(&a.metric) >= a.need)
            .collect()
    }

    pub fn claimable_total(&self, data: &CaptainData, m: &MetricsSnapshot) -> usize {
        self.claimable_ranks(data).len() + self.claimable_achievements(data, m).len()
    }

    pub fn claim_rank(&mut self, rank: u32, data: &CaptainData, profile: &mut Profile) -> bool {
        if rank < 2 || rank > self.rank(data) || self.claimed_ranks.contains(&rank) {
            return false;
        }
        let (doubloons, supplies, letters) = data.rank_reward_for(rank);
        profile.doubloons += doubloons;
        profile.supplies += supplies;
        profile.letters += letters;
        self.claimed_ranks.push(rank);
        true
    }

    pub fn claim_achievement(
        &mut self,
        id: &str,
        data: &CaptainData,
        m: &MetricsSnapshot,
        profile: &mut Profile,
    ) -> bool {
        let Some(def) = data.achievements.iter().find(|a| a.id == id) else {
            return false;
        };
        if self.claimed_achievements.contains(&def.id) || m.value(&def.metric) < def.need {
            return false;
        }
        self.claimed_achievements.push(def.id.clone());
        self.xp += def.xp;
        profile.doubloons += def.doubloons;
        profile.letters += def.letters;
        true
    }

    pub fn record_deed(&mut self, deed: &str) {
        match deed {
            "win" => {
                self.stats.battles_won += 1;
                self.xp += 15;
            }
            "arena" => {
                self.stats.arena_wins += 1;
                self.xp += 20;
            }
            "boss" => {
                self.stats.boss_fights += 1;
                self.xp += 25;
            }
            "contract" => {
                self.stats.contracts_done += 1;
                self.xp += 30;
            }
            "shop_buy" => {
                self.stats.shop_buys += 1;
                self.xp += 10;
            }
            "craft" => {
                self.stats.gear_crafted += 1;
                self.xp += 12;
            }
            "merge_gear" => {
                self.stats.gear_merged += 1;
                self.xp += 25;
            }
            "hire" => {
                self.stats.tavern_pulls += 1;
                self.xp += 15;
            }
            "expedition" => {
                self.stats.expeditions_done += 1;
                self.xp += 18;
            }
            "levelup" | "enhance" | "build" | "convoy" | "ruins" => {
                self.xp += 10;
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CaptainTab {
    Rank,
    Achievements,
    Pass,
    Codex,
}

#[derive(Resource, Default)]
pub struct CaptainOpen(pub Option<CaptainTab>);

pub fn plugin(app: &mut App) {
    let initial = match std::env::var("SKYBOUND_MODAL").as_deref() {
        Ok("captain") => Some(CaptainTab::Rank),
        Ok("achievements") => Some(CaptainTab::Achievements),
        Ok("pass") => Some(CaptainTab::Pass),
        Ok("codex") | Ok("codex_enemies") | Ok("codex_relics") => Some(CaptainTab::Codex),
        _ => None,
    };
    app.insert_resource(CaptainData::bundled())
        .init_resource::<Captain>()
        .insert_resource(CaptainOpen(initial))
        .add_systems(Update, track_deeds);
}

fn track_deeds(mut deeds: MessageReader<Deed>, mut captain: ResMut<Captain>) {
    for Deed(kind) in deeds.read() {
        captain.record_deed(kind);
    }
}

/// Единая кнопка «Капитан» справа на главной (под Контрактами, вместо 3 отдельных кнопок).
pub fn button(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    rank: u32,
    claimable: usize,
) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(148),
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
        c.spawn(style::icon(assets, "captain", 32.0));
        c.spawn(style::heading(fonts, format!("Ранг {rank}"), 12.5, GOLD));
        if claimable > 0 {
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
            .with_child(style::heading(
                fonts,
                claimable.to_string(),
                12.0,
                Color::WHITE,
            ));
        }
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<CaptainOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(CaptainTab::Rank);
            rebuild.0 = true;
        },
    );
}

/// Единая витражная панель «Журнал капитана» с 4 вкладками и плавной прокруткой.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: CaptainTab,
    data: &CaptainData,
    captain: &Captain,
    metrics: &MetricsSnapshot,
    pass_data: &PassData,
    pass: &CorsairPass,
    codex_data: &CodexData,
    codex: &Codex,
    codex_sub: (CodexTab, usize),
    relic_data: &RelicData,
    relics: &Relics,
    roster: &Roster,
    game: &GameData,
    progress: &Progress,
    profile: &Profile,
) {
    let (rank, xp, need) = data.rank_progress(captain.xp);
    let rank_ready = captain.claimable_ranks(data);
    let ach_ready = captain.claimable_achievements(data, metrics);
    let mut pass_view = pass.clone();
    pass_view.roll(pass_data, crate::save::today());
    let pass_ready = pass_view.claimable(pass_data).len();
    let codex_ready = codex.claimable_count(roster, game, progress.cleared);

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
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.62)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>,
         mut open: ResMut<CaptainOpen>,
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
                // Шапка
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
                        let icon_id = match tab {
                            CaptainTab::Rank => "captain",
                            CaptainTab::Achievements => "ladder",
                            CaptainTab::Pass => "pass",
                            CaptainTab::Codex => "codex",
                        };
                        t.spawn(style::icon(assets, icon_id, 28.0));
                        t.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(1),
                            ..default()
                        })
                        .with_children(|hdr_txt| {
                            hdr_txt.spawn(style::heading(
                                fonts,
                                "Журнал капитана",
                                18.0,
                                style::GLASS_GOLD,
                            ));
                            hdr_txt.spawn(style::heading(
                                fonts,
                                format!("Ранг {rank}"),
                                12.0,
                                PARCHMENT,
                            ));
                        });
                    });
                    let mut close = style::action_button(hdr, fonts, "×", Look::Dark, 34.0, 19.0);
                    pressable(&mut close);
                    close.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<CaptainOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = None;
                            rebuild.0 = true;
                        },
                    );
                });

                // 4 основные вкладки
                p.spawn(Node {
                    column_gap: px(5),
                    ..default()
                })
                .with_children(|row| {
                    for (t, label, badge) in [
                        (CaptainTab::Rank, "Ранг", rank_ready.len()),
                        (CaptainTab::Achievements, "Успехи", ach_ready.len()),
                        (CaptainTab::Pass, "Сезон", pass_ready),
                        (CaptainTab::Codex, "Кодекс", codex_ready),
                    ] {
                        let active = t == tab;
                        let mut b = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                height: px(38),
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
                                  mut open: ResMut<CaptainOpen>,
                                  mut rebuild: ResMut<MenuRebuild>| {
                                open.0 = Some(t);
                                rebuild.0 = true;
                            },
                        );
                    }
                });

                match tab {
                    CaptainTab::Rank => {
                        // 1. ВЕРХНИЙ СПЛЕШ-БАННЕР КАПИТАНСКОГО МОСТИКА (540×176)
                        let frac = xp as f32 / need.max(1) as f32;
                        let label = if rank >= data.max_rank {
                            "MAX".to_string()
                        } else {
                            format!("{xp} / {need}")
                        };
                        p.spawn((
                            Node {
                                width: percent(100),
                                height: px(176),
                                flex_shrink: 0.0,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(12)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            ImageNode {
                                image: assets.load("ui/banner_captain.jpg"),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            BorderColor::all(GOLD.with_alpha(0.75)),
                        ))
                        .with_children(|hero| {
                            // Звание в левом верхнем углу
                            hero.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    top: px(8),
                                    left: px(10),
                                    padding: UiRect::axes(px(9), px(3)),
                                    border_radius: BorderRadius::all(px(8)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.05, 0.06, 0.12, 0.80)),
                                Pickable::IGNORE,
                            ))
                            .with_child(style::heading(fonts, data.title(rank), 13.0, GOLD));

                            // Нижняя виньетка: крупный ранг + шкала опыта + кнопка Забрать
                            hero.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: px(0),
                                    right: px(0),
                                    bottom: px(0),
                                    padding: UiRect::axes(px(12), px(9)),
                                    column_gap: px(10),
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.04, 0.06, 0.12, 0.82)),
                            ))
                            .with_children(|bar| {
                                bar.spawn((
                                    Node {
                                        width: px(54),
                                        height: px(40),
                                        flex_shrink: 0.0,
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(px(1.5)),
                                        border_radius: BorderRadius::all(px(10)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.28, 0.20, 0.06, 0.94)),
                                    BorderColor::all(GOLD),
                                ))
                                .with_child(style::heading(fonts, format!("Р.{rank}"), 16.0, GOLD));

                                bar.spawn(Node {
                                    flex_grow: 1.0,
                                    flex_shrink: 1.0,
                                    flex_direction: FlexDirection::Column,
                                    ..default()
                                })
                                .with_children(|m| {
                                    style::glass_meter(
                                        m,
                                        fonts,
                                        frac,
                                        label,
                                        Color::srgb(0.24, 0.66, 0.90),
                                        20.0,
                                    );
                                });

                                if !rank_ready.is_empty() {
                                    let mut btn = style::action_button(
                                        bar,
                                        fonts,
                                        format!("Забрать ({})", rank_ready.len()),
                                        Look::Go,
                                        36.0,
                                        12.5,
                                    );
                                    pressable(&mut btn);
                                    btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                        commands.run_system_cached(claim_all_ranks);
                                    });
                                }
                            });
                        });

                        // 2. 3-КОЛОНОЧНАЯ ГАЧА-СЕТКА ПЕРКОВ РАНГА (ИКОНКА + КРУПНАЯ ЦИФРА, 0 ВОДЫ!)
                        style::scroll_area(p, 9.0).with_children(|list| {
                            list.spawn(Node {
                                display: Display::Grid,
                                width: percent(100),
                                grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
                                column_gap: px(9),
                                row_gap: px(9),
                                ..default()
                            })
                            .with_children(|grid| {
                                for perk in &data.perks {
                                    let open = rank >= perk.rank;
                                    let (ico, stat_short, tier) = if perk.team_stat_pct > 0.0 {
                                        (
                                            "captain",
                                            format!("+{}% отряду", (perk.team_stat_pct * 100.0).round() as u32),
                                            style::CardTier::Legendary,
                                        )
                                    } else if perk.broadside_pct > 0.0 {
                                        (
                                            "tuning_cannon_fire",
                                            format!("+{}% залп", (perk.broadside_pct * 100.0).round() as u32),
                                            if perk.rank >= 20 {
                                                style::CardTier::Legendary
                                            } else {
                                                style::CardTier::Epic
                                            },
                                        )
                                    } else if perk.enhance_discount > 0.0 {
                                        (
                                            "gear_weapon",
                                            format!("−{}% цена", (perk.enhance_discount * 100.0).round() as u32),
                                            style::CardTier::Epic,
                                        )
                                    } else if perk.journals_pct > 0.0 {
                                        (
                                            "journals",
                                            format!("+{}%", (perk.journals_pct * 100.0).round() as u32),
                                            style::CardTier::Rare,
                                        )
                                    } else if perk.silver_pct > 0.0 {
                                        (
                                            "silver",
                                            format!("+{}%", (perk.silver_pct * 100.0).round() as u32),
                                            style::CardTier::Rare,
                                        )
                                    } else {
                                        (
                                            "supplies",
                                            format!("+{}", perk.supply_cap),
                                            style::CardTier::Rare,
                                        )
                                    };

                                    grid.spawn((
                                        Node {
                                            width: percent(100),
                                            height: px(154),
                                            flex_direction: FlexDirection::Column,
                                            ..default()
                                        },
                                            ImageNode {
                                                image: assets.load(tier.file()),
                                                image_mode: NodeImageMode::Stretch,
                                                visual_box: VisualBox::BorderBox,
                                                color: if open {
                                                    Color::WHITE
                                                } else {
                                                    Color::srgba(0.70, 0.72, 0.80, 0.82)
                                                },
                                                ..default()
                                            },
                                        ))
                                        .with_children(|card| {
                                            // Верхняя стеклянная зона карточки (0%..82%): ранг + иконка по центру.
                                            card.spawn(Node {
                                                width: percent(100),
                                                height: percent(82),
                                                padding: UiRect::new(px(12), px(12), px(12), px(4)),
                                                flex_direction: FlexDirection::Column,
                                                align_items: AlignItems::Center,
                                                ..default()
                                            })
                                            .with_children(|body| {
                                                body.spawn(Node {
                                                    width: percent(100),
                                                    justify_content: JustifyContent::SpaceBetween,
                                                    align_items: AlignItems::Center,
                                                    ..default()
                                                })
                                                .with_children(|top| {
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
                                                        format!("Ранг {}", perk.rank),
                                                        10.5,
                                                        if open {
                                                            Color::srgb(0.46, 0.94, 0.62)
                                                        } else {
                                                            GOLD
                                                        },
                                                    ));
                                                    if open {
                                                        top.spawn(style::heading(
                                                            fonts,
                                                            "ОК",
                                                            10.0,
                                                            Color::srgb(0.46, 0.94, 0.62),
                                                        ));
                                                    }
                                                });
                                                body.spawn(Node {
                                                    flex_grow: 1.0,
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    ..default()
                                                })
                                                .with_child(style::icon(assets, ico, 56.0));
                                            });

                                            // Нижняя тёмная полоса карточки (строго по линии текстуры).
                                            style::gacha_footer(card).with_child((
                                                Text::new(stat_short),
                                                fonts.display(12.5),
                                                TextColor(if open {
                                                    Color::srgb(0.56, 0.96, 0.70)
                                                } else {
                                                    Color::WHITE
                                                }),
                                                TextShadow {
                                                    offset: Vec2::new(0.0, 1.5),
                                                    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                                                },
                                                Pickable::IGNORE,
                                            ));
                                        });
                                }
                            });
                        });
                    }
                    CaptainTab::Achievements => {
                        let done_count = captain.claimed_achievements.len();
                        let total_count = data.achievements.len().max(1);
                        p.spawn(Node {
                            column_gap: px(8),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn(Node {
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                ..default()
                            })
                            .with_children(|m| {
                                style::glass_meter(
                                    m,
                                    fonts,
                                    done_count as f32 / total_count as f32,
                                    format!("{done_count} / {}", data.achievements.len()),
                                    GOLD,
                                    24.0,
                                );
                            });
                            if !ach_ready.is_empty() {
                                let mut btn = style::action_button(
                                    top,
                                    fonts,
                                    format!("Забрать ({})", ach_ready.len()),
                                    Look::Go,
                                    34.0,
                                    12.5,
                                );
                                pressable(&mut btn);
                                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached(claim_all_achievements);
                                });
                            }
                        });

                        let mut sorted: Vec<&AchievementDef> = data.achievements.iter().collect();
                        sorted.sort_by_key(|a| {
                            let claimed = captain.claimed_achievements.contains(&a.id);
                            let ready = !claimed && metrics.value(&a.metric) >= a.need;
                            if ready {
                                0
                            } else if !claimed {
                                1
                            } else {
                                2
                            }
                        });

                        // Компактные визуальные карточки достижений с иконкой категории (без лишних описаний!)
                        style::scroll_area(p, 8.0).with_children(|list| {
                            for a in sorted {
                                let claimed = captain.claimed_achievements.contains(&a.id);
                                let have = metrics.value(&a.metric).min(a.need);
                                let ready = !claimed && have >= a.need;
                                let mut reward_items: Vec<(&str, u32)> = vec![("doubloons", a.doubloons)];
                                if a.letters > 0 {
                                    reward_items.push(("letters", a.letters));
                                }
                                let (cat_ico, cat_tier) = match a.metric.as_str() {
                                    "stages_cleared" => ("drift", style::CardTier::Rare),
                                    "total_stars" => ("pass", style::CardTier::Legendary),
                                    "abyss_best" => ("abyss_shards", style::CardTier::Epic),
                                    "battles_won" => ("trials", style::CardTier::Rare),
                                    "heroes_owned" => ("captain", style::CardTier::Epic),
                                    "max_hero_stars" => ("figureheads", style::CardTier::Legendary),
                                    "ships_owned" => ("tuning_sail_gold", style::CardTier::Legendary),
                                    "legendary_gear" => ("gear_weapon", style::CardTier::Legendary),
                                    "max_gear_level" => ("tuning_cannon_fire", style::CardTier::Epic),
                                    "arena_wins" => ("arena_medals", style::CardTier::Epic),
                                    "boss_fights" => ("storm_cores", style::CardTier::Legendary),
                                    "contracts_done" => ("codex", style::CardTier::Rare),
                                    "shop_buys" => ("market", style::CardTier::Common),
                                    _ => ("details", style::CardTier::Rare),
                                };

                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(px(10), px(8)),
                                        column_gap: px(10),
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(px(if ready { 1.5 } else { 1.0 })),
                                        border_radius: BorderRadius::all(px(12)),
                                        ..default()
                                    },
                                    BackgroundColor(if ready {
                                        Color::srgba(0.24, 0.18, 0.06, 0.88)
                                    } else {
                                        style::GLASS_SUB
                                    }),
                                    BorderColor::all(if ready {
                                        GOLD
                                    } else {
                                        style::GLASS_BORDER_SOFT
                                    }),
                                ))
                                .with_children(|row| {
                                    // Иконка категории в рисованной мини-рамке редкости
                                    row.spawn((
                                        Node {
                                            width: px(46),
                                            height: px(52),
                                            flex_shrink: 0.0,
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        ImageNode {
                                            image: assets.load(cat_tier.file()),
                                            image_mode: NodeImageMode::Stretch,
                                            color: if claimed {
                                                Color::srgba(0.55, 0.55, 0.62, 0.72)
                                            } else {
                                                Color::WHITE
                                            },
                                            ..default()
                                        },
                                    ))
                                    .with_child(style::icon(assets, cat_ico, 32.0));

                                    // Центр: только название + чистая шкала прогресса
                                    row.spawn(Node {
                                        flex_grow: 1.0,
                                        flex_shrink: 1.0,
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(5),
                                        ..default()
                                    })
                                    .with_children(|mid| {
                                        mid.spawn(style::heading(
                                            fonts,
                                            &a.name,
                                            13.5,
                                            if claimed { style::TEXT_DIM } else { Color::WHITE },
                                        ));
                                        style::glass_meter(
                                            mid,
                                            fonts,
                                            have as f32 / a.need.max(1) as f32,
                                            format!("{have} / {}", a.need),
                                            if ready || claimed {
                                                Color::srgb(0.28, 0.78, 0.46)
                                            } else {
                                                Color::srgb(0.26, 0.56, 0.84)
                                            },
                                            17.0,
                                        );
                                    });

                                    // Справа: награда + кнопка Забрать / ОК
                                    row.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::FlexEnd,
                                        row_gap: px(4),
                                        flex_shrink: 0.0,
                                        ..default()
                                    })
                                    .with_children(|bot| {
                                        style::cost_capsule(bot, assets, fonts, &reward_items, 11.0, GOLD);
                                        if ready {
                                            let id = a.id.clone();
                                            let mut btn = style::action_button(
                                                bot,
                                                fonts,
                                                "Забрать",
                                                Look::Go,
                                                32.0,
                                                12.0,
                                            );
                                            pressable(&mut btn);
                                            btn.observe(
                                                move |_: On<PointerClick>, mut commands: Commands| {
                                                    commands.run_system_cached_with(
                                                        claim_one_achievement,
                                                        id.clone(),
                                                    );
                                                },
                                            );
                                        } else if claimed {
                                            bot.spawn(style::heading(
                                                fonts,
                                                "ОК",
                                                15.0,
                                                Color::srgb(0.45, 0.88, 0.56),
                                            ));
                                        }
                                    });
                                });
                            }
                        });
                    }
                    CaptainTab::Pass => {
                        crate::pass::tab_content(p, assets, fonts, pass_data, pass, relic_data);
                    }
                    CaptainTab::Codex => {
                        crate::codex::tab_content(
                            p,
                            assets,
                            fonts,
                            codex_sub.0,
                            codex_sub.1,
                            codex_data,
                            codex,
                            roster,
                            game,
                            progress,
                            relic_data,
                            relics,
                            profile,
                        );
                    }
                }
            });
    });
}

fn claim_all_ranks(
    data: Res<CaptainData>,
    mut captain: ResMut<Captain>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let ranks = captain.claimable_ranks(&data);
    let mut any = false;
    for r in &ranks {
        if captain.claim_rank(*r, &data, &mut profile) {
            any = true;
        }
    }
    if any {
        sfx.write(Sfx("ssr"));
        rebuild.0 = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn claim_one_achievement(
    In(id): In<String>,
    data: Res<CaptainData>,
    mut captain: ResMut<Captain>,
    progress: Res<Progress>,
    roster: Res<Roster>,
    ship: Res<Ship>,
    abyss: Res<Abyss>,
    gear: Res<Gear>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let m = MetricsSnapshot::collect(&captain, &progress, &roster, &ship, &abyss, &gear);
    if captain.claim_achievement(&id, &data, &m, &mut profile) {
        sfx.write(Sfx("coin"));
        rebuild.0 = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn claim_all_achievements(
    data: Res<CaptainData>,
    mut captain: ResMut<Captain>,
    progress: Res<Progress>,
    roster: Res<Roster>,
    ship: Res<Ship>,
    abyss: Res<Abyss>,
    gear: Res<Gear>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let m = MetricsSnapshot::collect(&captain, &progress, &roster, &ship, &abyss, &gear);
    let ids: Vec<String> = captain
        .claimable_achievements(&data, &m)
        .into_iter()
        .map(|a| a.id.clone())
        .collect();
    let mut n = 0;
    for id in ids {
        if captain.claim_achievement(&id, &data, &m, &mut profile) {
            n += 1;
        }
    }
    if n > 0 {
        sfx.write(Sfx("ssr"));
        rebuild.0 = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn captain_rank_levels_up_and_unlocks_perks() {
        let data = CaptainData::bundled();
        let mut cap = Captain::default();
        assert_eq!(cap.rank(&data), 1);
        assert_eq!(cap.perks(&data).supply_cap, 0);

        for _ in 0..40 {
            cap.record_deed("win");
        }
        assert!(cap.rank(&data) >= 4);
        let perks = cap.perks(&data);
        assert!(perks.supply_cap >= 10);
        assert!(perks.silver_pct >= 0.10);

        let mut profile = Profile::new(&MenuData::bundled().start);
        let before = profile.doubloons;
        assert!(cap.claim_rank(2, &data, &mut profile));
        assert!(!cap.claim_rank(2, &data, &mut profile));
        assert!(profile.doubloons > before);
    }

    #[test]
    fn achievements_grant_xp_and_rewards_once() {
        let data = CaptainData::bundled();
        let mut cap = Captain::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let m = MetricsSnapshot {
            stages_cleared: 12,
            ..Default::default()
        };
        assert!(cap.claim_achievement("stages_10", &data, &m, &mut profile));
        assert!(!cap.claim_achievement("stages_10", &data, &m, &mut profile));
        assert!(cap.xp >= 100);
    }
}
