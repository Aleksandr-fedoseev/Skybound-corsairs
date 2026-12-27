//! Арена капитанов — бои с отрядами других капитанов под управлением ИИ.
//!
//! Сервера пока нет, поэтому соперников собираем сами: имя капитана, корабль и четыре героя
//! из тех же, что у игрока, на уровне отряда игрока (лёгкий −3, равный, сильный +3). Список
//! свой на каждой неделе и после каждого боя. Победа — очки рейтинга и (первые 10 за день) серебро
//! с журналами; лига в конце недели — дублоны, половина очков переходит на новую неделю.
//! Когда появится сервер, соперниками станут защиты настоящих игроков. Настройки — `data/arena.json`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::events::{Bundle, days_left, week, week_left};
use crate::menu::{GOLD, Profile, Toast, Voyage, pressable, text};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct ArenaData {
    pub name: String,
    pub unlock_cleared: usize,
    pub captains: Vec<String>,
    pub ships: Vec<String>,
    /// Соперники по силе: поправка к уровню отряда игрока и очки за победу.
    pub rivals: Vec<RivalTier>,
    pub team_size: usize,
    pub loss_points: u32,
    pub daily_rewarded_wins: u32,
    pub win_reward: Bundle,
    pub refresh_silver: u32,
    /// Какая доля очков переходит на новую неделю.
    pub carry_over: f32,
    pub leagues: Vec<League>,
}

#[derive(Deserialize)]
pub struct RivalTier {
    pub name: String,
    pub level: i32,
    pub points: u32,
}

#[derive(Deserialize)]
pub struct League {
    pub name: String,
    pub from: u32,
    pub doubloons: u32,
    /// Сундуков Арены в конце недели.
    #[serde(default)]
    pub chests: u32,
}

/// Соперник в списке.
pub struct Rival {
    pub captain: String,
    pub ship: String,
    pub team: Vec<(String, u32)>,
}

impl ArenaData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/arena.json"))
            .expect("data/arena.json корректен")
    }

    pub fn league(&self, rating: u32) -> usize {
        self.leagues
            .iter()
            .rposition(|l| rating >= l.from)
            .unwrap_or(0)
    }

    /// Соперники недели `week` после `refresh` смен списка; `level` — средний уровень отряда игрока.
    /// Один на каждую ступень силы, по порядку: лёгкий, равный, сильный.
    pub fn rivals(&self, week: u64, refresh: u32, heroes: &[String], level: u32) -> Vec<Rival> {
        let mut rng = battle_core::Rng::new(week * 1_000_003 + refresh as u64 * 7919 + 17);
        let mut pick = |n: usize| (rng.next_u64() % n as u64) as usize;
        // Капитаны и корабли в одном списке не повторяются.
        let mut captains = self.captains.clone();
        let mut ships = self.ships.clone();
        self.rivals
            .iter()
            .map(|tier| {
                let mut pool = heroes.to_vec();
                let mut team = Vec::new();
                while team.len() < self.team_size && !pool.is_empty() {
                    let id = pool.remove(pick(pool.len()));
                    team.push((id, (level as i32 + tier.level).max(1) as u32));
                }
                Rival {
                    captain: captains.remove(pick(captains.len())),
                    ship: ships.remove(pick(ships.len())),
                    team,
                }
            })
            .collect()
    }

    pub fn fight(&self, tier: usize, rival: &Rival) -> CustomFight {
        CustomFight {
            title: format!("Арена · {} · {}", rival.captain, self.rivals[tier].name),
            kind: FightKind::Arena(tier),
            enemies: rival.team.clone(),
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: Vec::new(),
            charged: false,
            boost: Default::default(),
            wind: None,
            enemy_hp: 1.0,
            turn_limit: None,
            extra_mods: Default::default(),
            fixed_allies: Vec::new(),
            fixed_seed: None,
            fixed_front: None,
            force_manual: false,
        }
    }
}

/// Рейтинг Арены (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Arena {
    pub week: u64,
    pub rating: u32,
    /// Сколько раз за неделю менялся список соперников (номер списка).
    pub refresh: u32,
    pub day: u64,
    pub wins_today: u32,
    /// Дублоны за лигу прошлой недели — ждут, когда их заберут.
    pub pending: u32,
    pub pending_league: String,
    /// Сундуки Арены за лигу прошлой недели.
    #[serde(default)]
    pub pending_chests: u32,
}

impl Arena {
    /// Новая неделя: награда за лигу, часть очков переходит. Новый день: счётчик побед с наградой.
    pub fn roll(&mut self, data: &ArenaData, today: u64) {
        let w = week();
        if self.week != w {
            if self.week != 0 && self.rating > 0 {
                let league = &data.leagues[data.league(self.rating)];
                self.pending += league.doubloons;
                self.pending_chests += league.chests;
                self.pending_league = league.name.clone();
            }
            self.rating = (self.rating as f32 * data.carry_over).round() as u32;
            self.week = w;
            self.refresh = 0;
        }
        if self.day != today {
            self.day = today;
            self.wins_today = 0;
        }
    }

    /// Итог боя: очки, награда за победу (если дневной лимит не выбран), новый список соперников.
    pub fn finish(
        &mut self,
        win: bool,
        tier: usize,
        data: &ArenaData,
        today: u64,
        profile: &mut Profile,
    ) -> Summary {
        self.roll(data, today);
        self.refresh += 1;
        let before = data.league(self.rating);
        let mut sum = if win {
            let points = data.rivals[tier].points;
            self.rating += points;
            let medals = 15 + (tier as u32) * 5;
            profile.arena_medals += medals;
            let mut sum = Summary::new("Победа на Арене!")
                .chip(format!("+{points} очков"), Tone::Good)
                .gain("arena_medals", medals as i64);
            if self.wins_today < data.daily_rewarded_wins {
                self.wins_today += 1;
                data.win_reward.put(profile);
                sum = sum.bundle(&data.win_reward);
            }
            sum
        } else {
            self.rating = self.rating.saturating_sub(data.loss_points);
            Summary::new("Поражение на Арене")
                .chip(format!("−{} очков", data.loss_points), Tone::Bad)
        };
        let after = data.league(self.rating);
        sum = sum.chip(format!("рейтинг {}", self.rating), Tone::Info);
        if after > before {
            sum = sum.chip(
                format!("Новая лига: {}!", data.leagues[after].name),
                Tone::Gold,
            );
        } else {
            sum = sum.chip(format!("лига {}", data.leagues[after].name), Tone::Info);
        }
        if win && self.wins_today >= data.daily_rewarded_wins {
            sum = sum.chip(
                format!("побед с наградой: {0}/{0}", data.daily_rewarded_wins),
                Tone::Info,
            );
        }
        sum
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(ArenaData::bundled())
        .init_resource::<Arena>();
}

/// Средний уровень отряда — по нему подбираются соперники.
pub fn team_level(roster: &crate::crew::Roster) -> u32 {
    let members = roster.team_members();
    if members.is_empty() {
        return 1;
    }
    (members.iter().map(|m| m.level).sum::<u32>() as f32 / members.len() as f32).round() as u32
}

/// Раздел Арены в Активностях (единый витражный стиль поверх живого неба).
#[allow(clippy::too_many_arguments)]
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ArenaData,
    arena: &Arena,
    heroes: &[String],
    level: u32,
    cleared: usize,
    silver: u32,
    power: (&game_data::GameData, u32),
) {
    let (game, mine) = power;
    let bright = Color::srgb(1.0, 0.93, 0.78);
    // Показываем так, будто неделя и день уже перевёрнуты: сохраняемое меняют только кнопки.
    let mut view = arena.clone();
    view.roll(data, crate::save::today());
    let league = data.league(view.rating);

    // 0. Открытая постер-зона Небесного Колизея: заголовок, лига, таймер и главный сундук Арены.
    col.spawn((
        Node {
            height: px(266),
            padding: UiRect::new(px(6), px(6), px(0), px(6)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            row_gap: px(5),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|hero| {
        hero.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexEnd,
            column_gap: px(10),
            ..default()
        })
        .with_children(|bottom| {
            bottom
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|left| {
                    left.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|tags| {
                        style::tag(
                            tags,
                            fonts,
                            data.leagues[league].name.clone(),
                            Color::srgba(0.56, 0.36, 0.10, 0.94),
                            style::GLASS_GOLD,
                            Color::WHITE,
                        );
                        style::tag(
                            tags,
                            fonts,
                            days_left(week_left()),
                            Color::srgba(0.06, 0.10, 0.18, 0.88),
                            style::GLASS_BORDER,
                            style::GLASS_GOLD,
                        );
                    });
                    left.spawn(style::heading(
                        fonts,
                        data.name.to_uppercase(),
                        28.0,
                        Color::WHITE,
                    ));
                });

            if data.leagues[league].chests > 0 {
                bottom
                    .spawn((
                        Node {
                            width: px(74),
                            height: px(82),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(12)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        ImageNode {
                            image: assets.load(style::CardTier::Legendary.file()),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        BorderColor::all(style::GLASS_GOLD),
                        BoxShadow::new(GOLD.with_alpha(0.45), px(0), px(2), px(1), px(14)),
                        style::UiFloat::new(0.2, 3.0),
                    ))
                    .with_children(|prize| {
                        prize.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(70),
                                height: px(70),
                                ..default()
                            },
                            ImageNode::new(assets.load("fx/glow.png"))
                                .with_color(GOLD.with_alpha(0.65)),
                            style::UiGlowPulse::new(0.0),
                            Pickable::IGNORE,
                        ));
                        prize.spawn(style::icon(assets, "chest_arena", 50.0));
                        prize.spawn(style::heading(
                            fonts,
                            format!("×{}", data.leagues[league].chests),
                            11.0,
                            Color::WHITE,
                        ));
                    });
            }
        });
    });

    // 1. Компактная шапка лиги: широкая шкала рейтинга + 2 ячейки наград (без дубля бейджа и таймера).
    let mut header = style::glass_card(col);
    header.insert(style::UiPopIn::staggered(0.04, 0.0, 16.0, 0.96, 0.28));
    header.with_children(|card| {
        card.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            let (frac, bar_label) = match data.leagues.get(league + 1) {
                Some(next) => {
                    let from = data.leagues[league].from;
                    (
                        (view.rating - from) as f32 / (next.from - from).max(1) as f32,
                        format!("Рейтинг  {} / {}", view.rating, next.from),
                    )
                }
                None => (1.0, format!("Рейтинг  {}", view.rating)),
            };
            row.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|bar| {
                style::glass_meter(
                    bar,
                    fonts,
                    frac,
                    bar_label,
                    Color::srgb(0.78, 0.54, 0.18),
                    24.0,
                );
            });
        });

        // Две ровные тёмные ячейки: награда лиги | дневные победы.
        card.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|row| {
            let league_prize: Vec<(&str, u32)> = [
                ("doubloons", data.leagues[league].doubloons),
                ("chest_arena", data.leagues[league].chests),
            ]
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .collect();

            // Ячейка недельной награды лиги.
            row.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    padding: UiRect::axes(px(10), px(6)),
                    column_gap: px(8),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|cell| {
                cell.spawn(style::heading(fonts, "Лига", 12.5, GOLD));
                style::costs(cell, assets, fonts, &league_prize, 14.0, bright);
            });

            // Ячейка дневных побед с наградой.
            row.spawn((
                Node {
                    flex_grow: 1.25,
                    flex_basis: px(0),
                    padding: UiRect::axes(px(10), px(6)),
                    column_gap: px(6),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|cell| {
                cell.spawn(style::icon(assets, "power", 16.0));
                cell.spawn(style::heading(
                    fonts,
                    format!("{}/{}", view.wins_today, data.daily_rewarded_wins),
                    13.0,
                    if view.wins_today < data.daily_rewarded_wins {
                        bright
                    } else {
                        style::TEXT_DIM
                    },
                ));
                style::costs(cell, assets, fonts, &data.win_reward.items(), 13.5, Color::WHITE);
            });
        });
    });

    // 2. Выделенная золотая полоса выдачи награды за прошлую неделю.
    if view.pending > 0 {
        let pending_items: Vec<(&str, u32)> = [
            ("doubloons", view.pending),
            ("chest_arena", view.pending_chests),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect();
        style::glass_card_styled(
            col,
            style::GLASS_GOLD,
            Color::srgba(0.96, 0.76, 0.24, 0.30),
        )
        .with_children(|card| {
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|left| {
                    left.spawn(style::heading(
                        fonts,
                        format!("Лига {}", view.pending_league),
                        15.0,
                        style::GLASS_GOLD,
                    ));
                    style::costs(left, assets, fonts, &pending_items, 15.0, Color::WHITE);
                });
                claim_button(row, fonts);
            });
        });
    }

    if cleared < data.unlock_cleared && std::env::var_os("SKYBOUND_ARENA_PREVIEW").is_none() {
        style::locked_card(
            col,
            assets,
            fonts,
            "Арена закрыта",
            "Босс главы 1",
        );
        return;
    }

    // 3. Три витражные карточки соперников с портретными гача-карточками героев (Honkai-стиль).
    let rivals = data.rivals(view.week, view.refresh, heroes, level);
    let tiers_palette = [
        (
            Color::srgb(0.26, 0.78, 0.46),
            Color::srgba(0.14, 0.40, 0.22, 0.85),
            Color::srgba(0.32, 0.82, 0.50, 0.80),
            Color::srgb(0.80, 1.0, 0.86),
            style::CardTier::Rare,
        ),
        (
            Color::srgb(0.92, 0.70, 0.22),
            Color::srgba(0.46, 0.33, 0.10, 0.85),
            Color::srgba(0.96, 0.76, 0.30, 0.80),
            Color::srgb(1.0, 0.94, 0.76),
            style::CardTier::Epic,
        ),
        (
            Color::srgb(0.90, 0.30, 0.28),
            Color::srgba(0.50, 0.14, 0.14, 0.88),
            Color::srgba(0.95, 0.38, 0.34, 0.84),
            Color::srgb(1.0, 0.84, 0.82),
            style::CardTier::Legendary,
        ),
    ];

    for (tier, rival) in rivals.iter().enumerate() {
        let t = &data.rivals[tier];
        let (stripe, pill_bg, pill_border, pill_fg, card_tier) = tiers_palette[tier.min(2)];
        col.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(13)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(style::GLASS_BG),
            BorderColor::all(if tier == 2 {
                pill_border
            } else {
                style::GLASS_BORDER
            }),
            BoxShadow::new(
                stripe.with_alpha(0.24),
                px(0),
                px(4),
                px(1),
                px(12),
            ),
            style::UiPopIn::staggered(0.08 + tier as f32 * 0.06, 0.0, 16.0, 0.96, 0.28),
        ))
        .with_children(|shell| {
            // Цветная вертикальная полоса сложности слева.
            shell.spawn((
                Node {
                    width: px(5),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(stripe),
                Pickable::IGNORE,
            ));

            shell
                .spawn(Node {
                    flex_grow: 1.0,
                    padding: UiRect::new(px(11), px(11), px(10), px(11)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(9),
                    ..default()
                })
                .with_children(|card| {
                    // Верх: капитан + корабль + мощь слева, компактная плашка «Лёгкий · +12» справа.
                    card.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::FlexStart,
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(3),
                            flex_shrink: 1.0,
                            ..default()
                        })
                        .with_children(|c| {
                            c.spawn(style::heading(
                                fonts,
                                rival.captain.clone(),
                                16.5,
                                Color::WHITE,
                            ));
                            c.spawn(Node {
                                column_gap: px(8),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|line| {
                                line.spawn(text(
                                    fonts,
                                    rival.ship.clone(),
                                    false,
                                    12.0,
                                    style::TEXT_DIM,
                                ));
                                let theirs: u32 = rival
                                    .team
                                    .iter()
                                    .filter_map(|(id, lvl)| {
                                        game.hero(id)
                                            .map(|h| battle_core::unit_power(&h.to_unit(*lvl)))
                                    })
                                    .sum();
                                let stronger = theirs > mine;
                                line.spawn((
                                    Node {
                                        padding: UiRect::axes(px(7), px(1)),
                                        border_radius: BorderRadius::all(px(6)),
                                        ..default()
                                    },
                                    BackgroundColor(if stronger {
                                        Color::srgba(0.55, 0.16, 0.14, 0.58)
                                    } else {
                                        Color::srgba(0.14, 0.44, 0.24, 0.58)
                                    }),
                                ))
                                .with_children(|p| {
                                    crate::power::badge(
                                        p,
                                        assets,
                                        fonts,
                                        theirs,
                                        12.5,
                                        if stronger {
                                            style::COST_RED
                                        } else {
                                            Color::srgb(0.62, 0.96, 0.70)
                                        },
                                    );
                                });
                            });
                        });
                        style::tag(
                            row,
                            fonts,
                            format!("{} · +{}", t.name, t.points),
                            pill_bg,
                            pill_border,
                            pill_fg,
                        );
                    });

                    // Низ: 4 вертикальные портретные карточки героев соперника + кнопка «В бой».
                    card.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        for (id, lvl) in &rival.team {
                            let elem = game
                                .hero(id)
                                .map(|h| crate::crew::element_id(h.element));
                            rival_hero_card(
                                row,
                                assets,
                                fonts,
                                id,
                                elem,
                                *lvl,
                                card_tier,
                                stripe,
                            );
                        }
                        row.spawn(Node {
                            width: px(4),
                            flex_shrink: 0.0,
                            ..default()
                        });
                        fight_button(row, fonts, tier);
                    });
                });
        });
    }

    // 4. Кнопка смены соперников с иконкой монеты в тёмной капсуле.
    refresh_button(col, assets, fonts, data.refresh_silver, silver >= data.refresh_silver);
}

/// Портретная гача-карточка героя соперника на Арене (поясной аниме-арт, стихия и уровень).
#[allow(clippy::too_many_arguments)]
fn rival_hero_card(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    id: &str,
    element: Option<&str>,
    level: u32,
    tier: style::CardTier,
    accent: Color,
) {
    row.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            max_width: px(92),
            height: px(96),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(10)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.96)),
        BorderColor::all(accent.with_alpha(0.75)),
    ))
    .with_children(|card| {
        // Рисованная гача-подложка.
        card.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode {
                image: assets.load(tier.file()),
                color: Color::srgba(0.88, 0.92, 1.0, 0.92),
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            Pickable::IGNORE,
        ));

        // Мягкое свечение позади героя.
        card.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(-4),
                right: px(-4),
                top: px(-4),
                height: px(92),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                width: px(90),
                height: px(90),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.36)),
            Pickable::IGNORE,
        ));

        // Поясной портрет героя из `ui/full_<id>.png` в родных пропорциях.
        card.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(2),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                height: px(182),
                width: Val::Auto,
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/full_{id}.png"))),
            Pickable::IGNORE,
        ));

        // Значок стихии в верхнем левом углу.
        if let Some(el) = element {
            card.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(3),
                    left: px(3),
                    width: px(18),
                    height: px(18),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/element_{el}.png"))),
                Pickable::IGNORE,
            ));
        }

        // Тёмная нижняя плашка с уровнем.
        card.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(0),
                padding: UiRect::vertical(px(2)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::top(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.11, 0.88)),
            BorderColor::all(accent.with_alpha(0.45)),
            Pickable::IGNORE,
        ))
        .with_child(style::heading(
            fonts,
            format!("Ур. {level}"),
            11.0,
            style::GLASS_GOLD,
        ));
    });
}

fn fight_button(row: &mut ChildSpawnerCommands, fonts: &Fonts, tier: usize) {
    let mut b = row.spawn((
        Node {
            width: px(92),
            height: px(50),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Go),
    ));
    b.with_child(style::heading(fonts, "В бой", 16.0, Color::WHITE));
    pressable(&mut b);
    style::hover_lift(&mut b);
    b.observe(
        move |_: On<PointerClick>,
              data: Res<ArenaData>,
              mut arena: ResMut<Arena>,
              roster: Res<crate::crew::Roster>,
              screen: Res<crate::battle_screen::BattleScreen>,
              mut voyage: ResMut<Voyage>,
              mut requests: MessageWriter<VoyageRequest>| {
            arena.roll(&data, crate::save::today());
            let heroes: Vec<String> = screen.data.heroes.iter().map(|h| h.id.clone()).collect();
            let rivals = data.rivals(arena.week, arena.refresh, &heroes, team_level(&roster));
            *voyage = Voyage {
                stage: None,
                custom: Some(data.fight(tier, &rivals[tier])),
                from: Screen::Activities,
            };
            requests.write(VoyageRequest);
        },
    );
}

fn refresh_button(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    price: u32,
    affordable: bool,
) {
    let mut b = col.spawn((
        Node {
            height: px(46),
            padding: UiRect::horizontal(px(16)),
            column_gap: px(10),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
    ));
    b.with_children(|row| {
        row.spawn(style::heading(
            fonts,
            "Сменить соперников",
            15.5,
            Color::WHITE,
        ));
        style::cost_capsule(
            row,
            assets,
            fonts,
            &[("silver", price)],
            13.0,
            if affordable {
                Color::srgb(1.0, 0.93, 0.78)
            } else {
                style::COST_RED
            },
        );
    });
    pressable(&mut b);
    b.observe(
        move |_: On<PointerClick>,
              data: Res<ArenaData>,
              mut arena: ResMut<Arena>,
              mut profile: ResMut<Profile>,
              mut toast: ResMut<Toast>,
              mut dirty: ResMut<crate::abyss::ActivitiesDirty>| {
            if profile.silver < price {
                toast.show(&format!("Нужно {price} серебра"));
                return;
            }
            profile.silver -= price;
            arena.roll(&data, crate::save::today());
            arena.refresh += 1;
            dirty.0 = true;
        },
    );
}

fn claim_button(row: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let mut b = style::action_button(row, fonts, "Забрать", Look::Go, 40.0, 15.0);
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>,
         data: Res<ArenaData>,
         mut arena: ResMut<Arena>,
         mut profile: ResMut<Profile>,
         mut dirty: ResMut<crate::abyss::ActivitiesDirty>| {
            arena.roll(&data, crate::save::today());
            profile.doubloons += arena.pending;
            let chests = arena.pending_chests;
            crate::chests::ChestDrop::put(
                crate::chests::ChestDrop::new(crate::chests::Chest::Arena, chests),
                &mut profile,
            );
            arena.pending = 0;
            arena.pending_chests = 0;
            dirty.0 = true;
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    fn heroes() -> Vec<String> {
        ["borg", "ren", "kaya", "mei", "lira", "sora", "tess"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn rivals_are_stable_and_scale_with_tier() {
        let data = ArenaData::bundled();
        let a = data.rivals(5, 2, &heroes(), 20);
        let b = data.rivals(5, 2, &heroes(), 20);
        assert_eq!(a.len(), data.rivals.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.team, y.team);
            assert_eq!(x.team.len(), data.team_size);
        }
        assert!(a[0].team[0].1 < a[2].team[0].1);
        assert_ne!(a[0].captain, a[1].captain);
        assert_ne!(a[1].captain, a[2].captain);
        // После боя — другой список.
        let c = data.rivals(5, 3, &heroes(), 20);
        assert!(
            a.iter()
                .zip(&c)
                .any(|(x, y)| x.team != y.team || x.captain != y.captain)
        );
    }

    #[test]
    fn rating_daily_cap_and_weekly_league() {
        let data = ArenaData::bundled();
        let mut arena = Arena::default();
        let mut p = Profile::new(&MenuData::bundled().start);
        for _ in 0..data.daily_rewarded_wins + 3 {
            arena.finish(true, 2, &data, 100, &mut p);
        }
        assert_eq!(arena.wins_today, data.daily_rewarded_wins);
        let rating = arena.rating;
        assert_eq!(
            rating,
            data.rivals[2].points * (data.daily_rewarded_wins + 3)
        );
        arena.finish(false, 0, &data, 100, &mut p);
        assert_eq!(arena.rating, rating - data.loss_points);
        // Новый день — награды снова идут.
        arena.roll(&data, 101);
        assert_eq!(arena.wins_today, 0);
        // Новая неделя — дублоны за лигу ждут, очки урезаны.
        let before = arena.rating;
        arena.week -= 1;
        arena.roll(&data, 101);
        assert_eq!(arena.pending, data.leagues[data.league(before)].doubloons);
        assert!(arena.rating < before);
    }
}
