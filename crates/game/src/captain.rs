//! Ранг Капитана (уровень аккаунта с постоянными перками) и Книга достижений (Волна 1).
//!
//! Опыт капитана начисляется автоматически за дела (`Deed`) и забранные достижения.
//! Перки работают реально: расширяют потолок припасов, увеличивают серебро/журналы, снижают
//! цену усиления снаряжения, усиливают отряд и залп корабля.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::abyss::Abyss;
use crate::audio::Sfx;
use crate::contracts::Deed;
use crate::crew::Roster;
use crate::gear::{Gear, LEGENDARY};
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Progress, RED_DOT, Toast, pressable, text};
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
    pub cat: String,
    pub name: String,
    pub desc: String,
    pub metric: String,
    pub need: u32,
    pub xp: u32,
    pub doubloons: u32,
    #[serde(default)]
    pub letters: u32,
}

/// Суммарные активные бонусы всех открытых перков капитана.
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

    /// Сколько опыта нужно для перехода с `rank` на `rank + 1`.
    pub fn xp_for_next(&self, rank: u32) -> u32 {
        self.base_xp + self.xp_per_rank * rank.saturating_sub(1)
    }

    /// Текущий ранг (1..=max_rank), прогресс внутри ранга и цель следующего.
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

/// Накопленная статистика капитана за всё время игры (сохраняется).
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

/// Прогресс капитана и достижений (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Captain {
    pub xp: u32,
    pub claimed_ranks: Vec<u32>,
    pub claimed_achievements: Vec<String>,
    pub stats: LifetimeStats,
}

/// Снимок текущих значений метрик (с учётом ретроактивного прогресса сохранения).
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

    /// Незабранные награды за ранги (ранги 2..=current).
    pub fn claimable_ranks(&self, data: &CaptainData) -> Vec<u32> {
        let cur = self.rank(data);
        (2..=cur)
            .filter(|r| !self.claimed_ranks.contains(r))
            .collect()
    }

    /// Незабранные выполненные достижения.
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
}

#[derive(Resource, Default)]
pub struct CaptainOpen(pub Option<CaptainTab>);

pub fn plugin(app: &mut App) {
    app.insert_resource(CaptainData::bundled())
        .init_resource::<Captain>()
        .init_resource::<CaptainOpen>()
        .add_systems(Update, track_deeds);
}

fn track_deeds(mut deeds: MessageReader<Deed>, mut captain: ResMut<Captain>) {
    for Deed(kind) in deeds.read() {
        captain.record_deed(kind);
    }
}

/// Кнопка «Капитан» справа на главной (под «?»).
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
            top: px(220),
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
        c.spawn(style::icon(assets, "captain", 30.0));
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

/// Панель Капитана и Достижений поверх главного меню.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: CaptainTab,
    data: &CaptainData,
    captain: &Captain,
    metrics: &MetricsSnapshot,
) {
    let (rank, xp, need) = data.rank_progress(captain.xp);
    let rank_ready = captain.claimable_ranks(data);
    let ach_ready = captain.claimable_achievements(data, metrics);

    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(12), px(12), px(66), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.58)),
        GlobalZIndex(12),
    ))
    .with_children(|shade| {
        shade
            .spawn((
                Node {
                    padding: UiRect::axes(px(14), px(14)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    max_height: percent(100),
                    ..default()
                },
                Skin(Look::Tile),
            ))
            .with_children(|p| {
                // Шапка
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(style::heading(
                        fonts,
                        format!("Ранг {rank} · {}", data.title(rank)),
                        17.5,
                        style::GLASS_GOLD,
                    ));
                    let mut close = style::action_button(hdr, fonts, "×", Look::Dark, 34.0, 18.0);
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

                // Вкладки
                p.spawn(Node {
                    column_gap: px(6),
                    ..default()
                })
                .with_children(|row| {
                    for (t, label, badge) in [
                        (CaptainTab::Rank, "Ранг и перки", rank_ready.len()),
                        (CaptainTab::Achievements, "Достижения", ach_ready.len()),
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
                                13.5,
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
                                    11.0,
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
                        let frac = xp as f32 / need.max(1) as f32;
                        let meter_label = if rank >= data.max_rank {
                            "Максимальный ранг!".to_string()
                        } else {
                            format!("Опыт капитана: {xp} / {need}")
                        };
                        style::glass_meter(
                            p,
                            fonts,
                            frac,
                            meter_label,
                            Color::srgb(0.24, 0.66, 0.88),
                            24.0,
                        );

                        if !rank_ready.is_empty() {
                            let mut btn = style::action_button(
                                p,
                                fonts,
                                format!("Забрать награды за ранги ({})", rank_ready.len()),
                                Look::Go,
                                40.0,
                                14.0,
                            );
                            pressable(&mut btn);
                            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached(claim_all_ranks);
                            });
                        }

                        p.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(5),
                            ..default()
                        })
                        .with_children(|list| {
                            for perk in &data.perks {
                                let open = rank >= perk.rank;
                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(px(10), px(6)),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(9)),
                                        ..default()
                                    },
                                    BackgroundColor(if open {
                                        Color::srgba(0.10, 0.24, 0.22, 0.82)
                                    } else {
                                        style::GLASS_SUB
                                    }),
                                    BorderColor::all(if open {
                                        Color::srgba(0.32, 0.82, 0.56, 0.75)
                                    } else {
                                        style::GLASS_BORDER_SOFT
                                    }),
                                ))
                                .with_children(|row| {
                                    row.spawn(style::heading(
                                        fonts,
                                        format!("Р.{} · {}", perk.rank, perk.title),
                                        12.5,
                                        if open { GOLD } else { style::TEXT_DIM },
                                    ));
                                    row.spawn(text(
                                        fonts,
                                        &perk.desc,
                                        false,
                                        11.5,
                                        if open {
                                            Color::srgb(0.62, 0.96, 0.72)
                                        } else {
                                            style::TEXT_DIM
                                        },
                                    ));
                                });
                            }
                        });
                    }
                    CaptainTab::Achievements => {
                        if !ach_ready.is_empty() {
                            let mut btn = style::action_button(
                                p,
                                fonts,
                                format!("Забрать все готовые ({})", ach_ready.len()),
                                Look::Go,
                                38.0,
                                13.5,
                            );
                            pressable(&mut btn);
                            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached(claim_all_achievements);
                            });
                        }

                        // Сортируем: готовые к выдаче → в процессе → уже забранные.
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

                        p.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            ..default()
                        })
                        .with_children(|list| {
                            for a in sorted.into_iter().take(8) {
                                let claimed = captain.claimed_achievements.contains(&a.id);
                                let have = metrics.value(&a.metric).min(a.need);
                                let ready = !claimed && have >= a.need;
                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(px(10), px(7)),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        column_gap: px(8),
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(10)),
                                        ..default()
                                    },
                                    BackgroundColor(style::GLASS_SUB),
                                    BorderColor::all(if ready {
                                        GOLD
                                    } else {
                                        style::GLASS_BORDER_SOFT
                                    }),
                                ))
                                .with_children(|row| {
                                    row.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(2),
                                        flex_shrink: 1.0,
                                        ..default()
                                    })
                                    .with_children(|col| {
                                        col.spawn(style::heading(
                                            fonts,
                                            format!("[{}] {}", a.cat, a.name),
                                            13.0,
                                            if claimed { style::TEXT_DIM } else { Color::WHITE },
                                        ));
                                        col.spawn(text(
                                            fonts,
                                            format!("{} ({have}/{})", a.desc, a.need),
                                            false,
                                            11.5,
                                            style::TEXT_DIM,
                                        ));
                                    });

                                    if ready {
                                        let id = a.id.clone();
                                        let mut btn = style::action_button(
                                            row,
                                            fonts,
                                            "Забрать",
                                            Look::Go,
                                            34.0,
                                            12.5,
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
                                        row.spawn(style::heading(
                                            fonts,
                                            "Готово",
                                            12.0,
                                            Color::srgb(0.45, 0.85, 0.56),
                                        ));
                                    } else {
                                        style::cost_capsule(
                                            row,
                                            assets,
                                            fonts,
                                            &[("doubloons", a.doubloons)],
                                            11.5,
                                            GOLD,
                                        );
                                    }
                                });
                            }
                        });
                    }
                }
            });
    });
}

fn claim_all_ranks(
    data: Res<CaptainData>,
    mut captain: ResMut<Captain>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let ranks = captain.claimable_ranks(&data);
    let mut doubloons = 0;
    let mut supplies = 0;
    let mut letters = 0;
    for r in &ranks {
        if captain.claim_rank(*r, &data, &mut profile) {
            let (d, s, l) = data.rank_reward_for(*r);
            doubloons += d;
            supplies += s;
            letters += l;
        }
    }
    if !ranks.is_empty() {
        sfx.write(Sfx("ssr"));
        toast.show(&format!(
            "Награда за ранги: +{doubloons} дубл., +{supplies} прип.{}",
            if letters > 0 {
                format!(", +{letters} лист.")
            } else {
                String::new()
            }
        ));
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
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let m = MetricsSnapshot::collect(&captain, &progress, &roster, &ship, &abyss, &gear);
    if captain.claim_achievement(&id, &data, &m, &mut profile) {
        sfx.write(Sfx("coin"));
        toast.show("Достижение забрано! Опыт капитана увеличен");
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
    mut toast: ResMut<Toast>,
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
        toast.show(&format!("Забрано достижений: {n}!"));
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
