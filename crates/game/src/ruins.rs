//! Руины старого мира — недельное подземелье на 10 этажей.
//!
//! Здоровье отряда переходит из боя в бой, павшие выбывают до конца забега. На каждом этаже —
//! выбор из двух залов с разными условиями; на 5-м и 10-м — страж. Награда за этаж выдаётся раз
//! в неделю (сброс в понедельник), заново спуститься можно сколько угодно. Уровень стражей растёт
//! с прогрессом главы. Настройки — `data/ruins.json`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{BattleScreen, CustomFight, FightKind};
use crate::events::{Bundle, days_left, week, week_left};
use crate::menu::{PARCHMENT, Voyage, pressable};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct RuinsData {
    pub name: String,
    /// Руины открываются, когда пройдено столько этапов.
    pub unlock_cleared: usize,
    pub base_level: u32,
    /// Насколько уровень стражей растёт за каждый пройденный этап главы.
    pub level_per_stage: f32,
    pub floors: Vec<FloorDef>,
    pub rooms: Vec<Room>,
    pub boss_room: Room,
    pub reward: RewardRule,
}

#[derive(Deserialize)]
pub struct FloorDef {
    pub enemies: Vec<String>,
    /// Поправка уровня этажа к общему.
    #[serde(default)]
    pub add: i32,
    /// Имя стража: этаж без выбора залов.
    #[serde(default)]
    pub boss: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub about: String,
    /// Лечение выживших перед боем (доля от максимума).
    pub heal: f32,
    pub level_add: u32,
    /// Множитель добычи; 0 — как 1.
    pub reward_times: u32,
    /// Залп заряжен с первого хода.
    pub charged: bool,
}

#[derive(Deserialize)]
pub struct RewardRule {
    pub silver: u32,
    pub silver_per_floor: u32,
    pub details: u32,
    pub details_per_floor: u32,
    pub charts_every: u32,
    pub charts: u32,
    pub boss_figureheads: u32,
    pub last_doubloons: u32,
    /// Сундуков Руин за зал стража.
    #[serde(default)]
    pub boss_chests: u32,
}

impl RuinsData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/ruins.json"))
            .expect("data/ruins.json корректен")
    }

    pub fn depth(&self) -> u32 {
        self.floors.len() as u32
    }

    fn floor(&self, floor: u32) -> &FloorDef {
        &self.floors[(floor - 1) as usize]
    }

    /// Уровень стражей этажа при `cleared` пройденных этапах главы.
    pub fn level(&self, cleared: usize, floor: u32) -> u32 {
        let base = self.base_level as f32 + self.level_per_stage * cleared as f32;
        (base.round() as i32 + self.floor(floor).add).max(1) as u32
    }

    /// Залы на выбор: на этаже стража — один зал стража, иначе два разных, свои на каждой неделе.
    pub fn rooms(&self, week: u64, floor: u32) -> Vec<&Room> {
        if self.floor(floor).boss.is_some() {
            return vec![&self.boss_room];
        }
        let n = self.rooms.len() as u64;
        let first = (week * 7 + floor as u64 * 3) % n;
        let second = (first + 1 + (week + floor as u64) % (n - 1)) % n;
        vec![&self.rooms[first as usize], &self.rooms[second as usize]]
    }

    /// Награда этажа без множителя зала.
    pub fn reward(&self, floor: u32) -> Bundle {
        let r = &self.reward;
        let def = self.floor(floor);
        Bundle {
            silver: r.silver + r.silver_per_floor * floor,
            details: r.details + r.details_per_floor * floor,
            charts: if floor.is_multiple_of(r.charts_every) {
                r.charts
            } else {
                0
            },
            figureheads: if def.boss.is_some() {
                r.boss_figureheads
            } else {
                0
            },
            doubloons: if floor == self.depth() {
                r.last_doubloons
            } else {
                0
            },
            chest: if def.boss.is_some() {
                crate::chests::ChestDrop::new(crate::chests::Chest::Ruins, r.boss_chests)
            } else {
                None
            },
            ..default()
        }
    }

    pub fn room_reward(&self, floor: u32, room: &Room) -> Bundle {
        self.reward(floor).times(room.reward_times.max(1))
    }

    pub fn enemies(
        &self,
        cleared: usize,
        week: u64,
        floor: u32,
        room: &Room,
    ) -> Vec<(String, u32)> {
        let level = self.level(cleared, floor) + room.level_add;
        let mut out: Vec<(String, u32)> = self
            .floor(floor)
            .enemies
            .iter()
            .map(|id| (id.clone(), level))
            .collect();
        if let Some(theme) = crate::weekly::themes().ruins(week, cleared) {
            theme.apply(&mut out);
        }
        out
    }

    /// Бой в зале: здоровье после лечения зала, павшие так и остаются павшими.
    pub fn fight(
        &self,
        cleared: usize,
        week: u64,
        floor: u32,
        choice: usize,
        hp: &[(String, f32)],
    ) -> CustomFight {
        let room = self.rooms(week, floor)[choice];
        let healed = hp
            .iter()
            .map(|(id, f)| {
                let f = if *f > 0.0 {
                    (f + room.heal).min(1.0)
                } else {
                    0.0
                };
                (id.clone(), f)
            })
            .collect();
        let title = match &self.floor(floor).boss {
            Some(boss) => format!("Руины · этаж {floor} · {boss}"),
            None => format!("Руины · этаж {floor} · {}", room.name),
        };
        CustomFight {
            title,
            kind: FightKind::Ruins(floor, choice),
            enemies: self.enemies(cleared, week, floor, room),
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: healed,
            charged: room.charged,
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

/// Недельный прогресс Руин (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Ruins {
    pub week: u64,
    /// Глубина, за которую на этой неделе уже выдана награда.
    pub best: u32,
    pub run: Option<RuinsRun>,
}

/// Идущий спуск: следующий этаж и здоровье героев (доля от максимума, 0 — пал).
#[derive(Clone, Serialize, Deserialize)]
pub struct RuinsRun {
    pub floor: u32,
    pub hp: Vec<(String, f32)>,
}

impl Ruins {
    pub fn roll_week(&mut self) {
        let w = week();
        if self.week != w {
            *self = Self {
                week: w,
                ..default()
            };
        }
    }

    /// Этаж взят: здоровье — дальше вниз, награда — если этаж новый за неделю.
    pub fn win(
        &mut self,
        floor: u32,
        choice: usize,
        hp: Vec<(String, f32)>,
        data: &RuinsData,
        profile: &mut crate::menu::Profile,
    ) -> Summary {
        self.roll_week();
        let room = data.rooms(self.week, floor)[choice];
        let mut sum = Summary::new(format!("Этаж {floor} взят!")).team(&hp);
        if floor > self.best {
            self.best = floor;
            let reward = data.room_reward(floor, room);
            reward.put(profile);
            sum = sum.bundle(&reward);
        }
        if floor >= data.depth() {
            self.run = None;
            sum = sum.chip("Руины пройдены до самого сердца!", Tone::Gold);
        } else if hp.iter().all(|(_, f)| *f <= 0.0) {
            self.run = None;
        } else {
            self.run = Some(RuinsRun {
                floor: floor + 1,
                hp,
            });
        }
        sum
    }

    pub fn lose(&mut self, floor: u32) -> Summary {
        self.roll_week();
        self.run = None;
        Summary::new(format!("Отряд пал на этаже {floor}"))
            .chip(format!("глубина недели: {}", self.best), Tone::Info)
            .chip("спуститься снова можно сразу", Tone::Info)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(RuinsData::bundled())
        .init_resource::<Ruins>();
}

/// Карточки отряда с полноростовыми портретами, рамками и живыми полосами HP (Honkai-стиль).
pub fn team_hp(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    hp: &[(String, f32)],
) {
    parent
        .spawn(Node {
            width: percent(100),
            column_gap: px(8),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|row| {
            for (id, raw_hp) in hp {
                let f = raw_hp.clamp(0.0, 1.0);
                let alive = f > 0.0;
                let (card_tier, border_col, glow_col, bar_col, text_col) = if !alive {
                    (
                        style::CardTier::Common,
                        Color::srgba(0.64, 0.24, 0.26, 0.78),
                        Color::NONE,
                        Color::srgb(0.68, 0.24, 0.26),
                        style::COST_RED,
                    )
                } else if f > 0.55 {
                    (
                        style::CardTier::Rare,
                        style::GLASS_BORDER,
                        Color::srgba(0.28, 0.84, 0.72, 0.42),
                        Color::srgb(0.26, 0.86, 0.52),
                        Color::WHITE,
                    )
                } else if f > 0.25 {
                    (
                        style::CardTier::Legendary,
                        Color::srgb(0.95, 0.68, 0.24),
                        Color::srgba(0.96, 0.68, 0.22, 0.48),
                        Color::srgb(0.96, 0.68, 0.20),
                        style::GLASS_GOLD,
                    )
                } else {
                    (
                        style::CardTier::Epic,
                        Color::srgb(0.95, 0.36, 0.34),
                        Color::srgba(0.95, 0.30, 0.28, 0.52),
                        Color::srgb(0.94, 0.30, 0.28),
                        style::COST_RED,
                    )
                };

                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        max_width: px(114),
                        height: px(116),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(11)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.96)),
                    BorderColor::all(border_col),
                    BoxShadow::new(
                        if alive {
                            border_col.with_alpha(0.28)
                        } else {
                            Color::srgba(0.0, 0.0, 0.0, 0.45)
                        },
                        px(0),
                        px(3),
                        px(1),
                        px(8),
                    ),
                ))
                .with_children(|card| {
                    // 1. Рисованная гача-подложка карточки.
                    card.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: percent(100),
                            height: percent(100),
                            ..default()
                        },
                        ImageNode {
                            image: assets.load(card_tier.file()),
                            color: if alive {
                                Color::srgba(0.88, 0.92, 1.0, 0.92)
                            } else {
                                Color::srgba(0.32, 0.32, 0.38, 0.85)
                            },
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));

                    // 2. Мягкое свечение позади героя.
                    if alive {
                        card.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(-6),
                                right: px(-6),
                                top: px(-6),
                                height: px(112),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_child((
                            Node {
                                width: px(112),
                                height: px(112),
                                ..default()
                            },
                            ImageNode::new(assets.load("fx/glow.png")).with_color(glow_col),
                            Pickable::IGNORE,
                        ));
                    }

                    // 3. Поясной аниме-портрет героя из `ui/full_<id>.png` без искажения пропорций.
                    card.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            right: px(0),
                            top: px(3),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::FlexStart,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_child((
                        Node {
                            height: px(214),
                            width: Val::Auto,
                            ..default()
                        },
                        ImageNode::new(assets.load(format!("ui/full_{id}.png"))).with_color(
                            if alive {
                                Color::WHITE
                            } else {
                                Color::srgba(0.34, 0.34, 0.40, 0.82)
                            },
                        ),
                        Pickable::IGNORE,
                    ));

                    // 4. Тёмная нижняя плашка статуса + глянцевая полоса HP.
                    card.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            right: px(0),
                            bottom: px(0),
                            padding: UiRect::new(px(6), px(6), px(4), px(5)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(3),
                            border: UiRect::top(px(1)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.03, 0.05, 0.11, 0.88)),
                        BorderColor::all(border_col.with_alpha(0.45)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|hud| {
                        // Строка HP: иконка сердца + процент (или «ПАЛ»).
                        hud.spawn(Node {
                            column_gap: px(3),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|lbl| {
                            if alive {
                                lbl.spawn((
                                    Node {
                                        width: px(12),
                                        height: px(12),
                                        ..default()
                                    },
                                    ImageNode::new(assets.load("ui/stat_hp.png")),
                                ));
                            }
                            let label = if alive {
                                format!("{}%", (f * 100.0).round() as u32)
                            } else {
                                "ПАЛ".to_string()
                            };
                            lbl.spawn(style::heading(fonts, label, 11.5, text_col));
                        });

                        // Глянцевая полоса здоровья с верхней бликовой полоской.
                        hud.spawn((
                            Node {
                                width: percent(100),
                                height: px(7),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(4)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.02, 0.03, 0.07, 0.95)),
                            BorderColor::all(Color::srgba(0.70, 0.78, 0.92, 0.25)),
                        ))
                        .with_child((
                            Node {
                                width: percent(f * 100.0),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(3)),
                                flex_direction: FlexDirection::Column,
                                ..default()
                            },
                            BackgroundColor(bar_col),
                        ))
                        .with_children(|track| {
                            if alive {
                                track.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: px(0),
                                        top: px(0),
                                        width: percent(f * 100.0),
                                        height: px(2),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.35)),
                                ));
                            }
                        });
                    });
                });
            }
        });
}

/// Раздел Руин в Активностях (единый витражный стиль поверх живого неба).
#[allow(clippy::too_many_arguments)]
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    (data, rule): (&RuinsData, (String, Color)),
    ruins: &Ruins,
    screen: &BattleScreen,
    cleared: usize,
    team: &[String],
) {
    let w = week();
    let best = if ruins.week == w { ruins.best } else { 0 };
    let run = ruins.run.as_ref().filter(|_| ruins.week == w);
    let current_floor = run.map_or(1, |r| r.floor);
    let depth = data.depth();

    // 1. Компактная шапка спуска: этаж, правило недели, таймер, 10-узловая дорожка и HP отряда.
    style::glass_card(col).with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(6),
            ..default()
        })
        .with_children(|row| {
            row.spawn(style::heading(
                fonts,
                if run.is_some() {
                    format!("Этаж {current_floor} / {depth}")
                } else {
                    format!("Глубина {best} / {depth}")
                },
                17.5,
                style::GLASS_GOLD,
            ));
            row.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|tags| {
                style::tag(
                    tags,
                    fonts,
                    rule.0,
                    Color::srgba(0.14, 0.24, 0.42, 0.85),
                    rule.1,
                    Color::WHITE,
                );
                style::tag(
                    tags,
                    fonts,
                    days_left(week_left()),
                    Color::srgba(0.45, 0.15, 0.15, 0.78),
                    Color::srgba(0.86, 0.36, 0.32, 0.72),
                    Color::srgb(1.0, 0.86, 0.82),
                );
            });
        });

        // 10-узловая шкала этажей (5 и 10 — стражи).
        card.spawn(Node {
            align_items: AlignItems::Center,
            padding: UiRect::vertical(px(2)),
            ..default()
        })
        .with_children(|track| {
            for f in 1..=depth {
                let is_boss = data.floor(f).boss.is_some();
                let passed = f < current_floor || (run.is_none() && f <= best);
                let now_here = run.is_some() && f == current_floor;
                let sz = if is_boss { 22.0 } else { 14.0 };
                let (bg, border) = if now_here {
                    (Color::srgb(0.98, 0.82, 0.38), Color::WHITE)
                } else if passed {
                    (
                        Color::srgb(0.76, 0.56, 0.18),
                        Color::srgb(0.98, 0.82, 0.40),
                    )
                } else if is_boss {
                    (
                        Color::srgba(0.55, 0.16, 0.16, 0.90),
                        Color::srgb(0.90, 0.38, 0.32),
                    )
                } else {
                    (style::GLASS_SUB, style::GLASS_BORDER_SOFT)
                };
                track
                    .spawn((
                        Node {
                            width: px(sz),
                            height: px(sz),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(if now_here || is_boss { 2.0 } else { 1.5 })),
                            border_radius: BorderRadius::MAX,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(bg),
                        BorderColor::all(border),
                    ))
                    .with_children(|node| {
                        if is_boss {
                            node.spawn(style::heading(fonts, f.to_string(), 10.5, Color::WHITE));
                        }
                    });
                if f < depth {
                    track.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: px(2),
                            ..default()
                        },
                        BackgroundColor(if passed {
                            Color::srgba(0.90, 0.72, 0.28, 0.85)
                        } else {
                            Color::srgba(0.55, 0.62, 0.76, 0.28)
                        }),
                    ));
                }
            }
        });

        // Встроенная полоса HP отряда во время спуска.
        if let Some(r) = run {
            card.spawn((
                Node {
                    height: px(1),
                    margin: UiRect::vertical(px(2)),
                    ..default()
                },
                BackgroundColor(style::GLASS_BORDER_SOFT),
            ));
            team_hp(card, assets, fonts, &r.hp);
        }
    });

    if cleared < data.unlock_cleared {
        col.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            margin: UiRect::top(px(16)),
            ..default()
        })
        .with_child((
            Node {
                width: px(224),
                height: px(230),
                ..default()
            },
            ImageNode::new(assets.load("ui/island_ruins.png")),
            style::UiFloat::new(0.7, 5.5),
            Pickable::IGNORE,
        ));
        style::locked_card(
            col,
            assets,
            fonts,
            "Руины закрыты",
            "Босс главы 1",
        );
        return;
    }

    match run {
        None => {
            let full: Vec<(String, f32)> = team.iter().map(|id| (id.clone(), 1.0)).collect();
            floor_rooms(col, assets, fonts, data, screen, cleared, w, 1, best, &full);
        }
        Some(r) => {
            floor_rooms(
                col, assets, fonts, data, screen, cleared, w, r.floor, best, &r.hp,
            );
        }
    }
}

/// Карточки залов этажа в витражном стиле (без пергамента).
#[allow(clippy::too_many_arguments)]
fn floor_rooms(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &RuinsData,
    screen: &BattleScreen,
    cleared: usize,
    week: u64,
    floor: u32,
    best: u32,
    hp: &[(String, f32)],
) {
    let boss = data.floor(floor).boss.clone();
    for (choice, room) in data.rooms(week, floor).into_iter().enumerate() {
        let (hdr_bg, tag_lines, tag_bg, tag_border, card_border) = if boss.is_some() {
            (
                Color::srgba(0.42, 0.12, 0.14, 0.72),
                vec!["СТРАЖ".to_string()],
                Color::srgba(0.62, 0.16, 0.16, 0.90),
                Color::srgb(0.95, 0.44, 0.36),
                Color::srgb(0.88, 0.38, 0.32),
            )
        } else if room.heal > 0.0 {
            (
                Color::srgba(0.10, 0.34, 0.22, 0.72),
                vec![format!("+{}% здоровья", (room.heal * 100.0).round() as u32)],
                Color::srgba(0.14, 0.46, 0.26, 0.90),
                Color::srgb(0.36, 0.86, 0.50),
                style::GLASS_BORDER,
            )
        } else if room.reward_times > 1 {
            (
                Color::srgba(0.38, 0.26, 0.08, 0.72),
                if room.level_add > 0 {
                    vec![
                        format!("+{} к уровню врагов", room.level_add),
                        format!("×{} добыча", room.reward_times),
                    ]
                } else {
                    vec![format!("×{} добыча", room.reward_times)]
                },
                Color::srgba(0.54, 0.36, 0.10, 0.90),
                style::GLASS_GOLD,
                style::GLASS_GOLD,
            )
        } else if room.charged {
            (
                Color::srgba(0.10, 0.26, 0.38, 0.72),
                vec!["Залп 100%".to_string()],
                Color::srgba(0.14, 0.38, 0.52, 0.90),
                style::GLASS_CYAN,
                style::GLASS_BORDER,
            )
        } else {
            (
                Color::srgba(0.12, 0.18, 0.30, 0.72),
                vec![format!("Этаж {floor}")],
                style::GLASS_SUB,
                style::GLASS_BORDER_SOFT,
                style::GLASS_BORDER,
            )
        };

        col.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(12)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(style::GLASS_BG),
            BorderColor::all(card_border),
            BoxShadow::new(
                Color::srgba(0.0, 0.0, 0.0, 0.42),
                px(0),
                px(3),
                px(0),
                px(10),
            ),
        ))
        .with_children(|card| {
            // Цветная шапка зала.
            card.spawn((
                Node {
                    padding: UiRect::axes(px(14), px(8)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                BackgroundColor(hdr_bg),
            ))
            .with_children(|hdr| {
                let title = match &boss {
                    Some(b) => b.clone(),
                    None => room.name.clone(),
                };
                hdr.spawn(style::heading(fonts, title, 16.5, Color::WHITE));
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    row_gap: px(3),
                    ..default()
                })
                .with_children(|tags| {
                    for line in tag_lines {
                        style::tag(tags, fonts, line, tag_bg, tag_border, Color::WHITE);
                    }
                });
            });

            // Тело карточки: враги, награда + «Войти» (минимум текста, эффект виден в теге шапки).
            card.spawn(Node {
                padding: UiRect::axes(px(14), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            })
            .with_children(|body| {
                let enemies = data.enemies(cleared, week, floor, room);
                let ids: Vec<String> = enemies.iter().map(|(id, _)| id.clone()).collect();
                crate::map::enemies_row(body, assets, fonts, &ids, None, PARCHMENT);

                let reward = data.room_reward(floor, room);
                body.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|row| {
                    if floor > best {
                        row.spawn((
                            Node {
                                padding: UiRect::axes(px(10), px(5)),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(9)),
                                ..default()
                            },
                            BackgroundColor(style::GLASS_SUB),
                            BorderColor::all(style::GLASS_BORDER_SOFT),
                        ))
                        .with_children(|box_| {
                            style::costs(
                                box_,
                                assets,
                                fonts,
                                &reward.items(),
                                14.0,
                                Color::WHITE,
                            );
                        });
                    } else {
                        style::tag(
                            row,
                            fonts,
                            "Собрано",
                            style::GLASS_SUB,
                            style::GLASS_BORDER_SOFT,
                            style::TEXT_DIM,
                        );
                    }
                    enter_button(row, fonts, floor, choice, hp.to_vec());
                });
            });
        });
    }
    let _ = screen;
}

fn enter_button(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    floor: u32,
    choice: usize,
    hp: Vec<(String, f32)>,
) {
    let mut b = row.spawn((
        Node {
            width: px(114),
            height: px(42),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Go),
    ));
    b.with_child(style::heading(fonts, "Войти", 16.0, Color::WHITE));
    pressable(&mut b);
    b.observe(
        move |_: On<PointerClick>,
              data: Res<RuinsData>,
              mut ruins: ResMut<Ruins>,
              progress: Res<crate::menu::Progress>,
              weekly: Res<crate::weekly::WeeklyRules>,
              mut voyage: ResMut<Voyage>,
              mut requests: MessageWriter<VoyageRequest>| {
            // Первый зал — это и начало спуска.
            ruins.roll_week();
            if ruins.run.is_none() {
                ruins.run = Some(RuinsRun {
                    floor,
                    hp: hp.clone(),
                });
            }
            let mut fight = data.fight(progress.cleared, ruins.week, floor, choice, &hp);
            weekly.apply(crate::weekly::Mode::Ruins, &mut fight);
            *voyage = Voyage {
                stage: None,
                custom: Some(fight),
                from: Screen::Activities,
            };
            requests.write(VoyageRequest);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{MenuData, Profile};

    #[test]
    fn rooms_differ_and_bosses_stand_alone() {
        let data = RuinsData::bundled();
        for week in 0..20 {
            for floor in 1..=data.depth() {
                let rooms = data.rooms(week, floor);
                if data.floor(floor).boss.is_some() {
                    assert_eq!(rooms.len(), 1);
                } else {
                    assert_eq!(rooms.len(), 2);
                    assert_ne!(rooms[0].id, rooms[1].id, "неделя {week}, этаж {floor}");
                }
            }
        }
    }

    #[test]
    fn floor_reward_paid_once_a_week_and_hp_carries() {
        let data = RuinsData::bundled();
        let mut ruins = Ruins::default();
        let mut p = Profile::new(&MenuData::bundled().start);
        ruins.roll_week();
        let before = p.details;
        ruins.win(
            1,
            0,
            vec![("ren".into(), 0.4), ("mei".into(), 0.0)],
            &data,
            &mut p,
        );
        assert!(p.details > before);
        let run = ruins.run.clone().expect("спуск идёт дальше");
        assert_eq!(run.floor, 2);
        assert_eq!(run.hp[0].1, 0.4);
        // Тот же этаж второй раз за неделю — без награды.
        let again = p.details;
        ruins.win(1, 0, run.hp.clone(), &data, &mut p);
        assert_eq!(p.details, again);
        // Павший не встаёт от родника, живой лечится.
        let spring = data.rooms.iter().position(|r| r.heal > 0.0).unwrap();
        let week = (0..50)
            .find(|w| data.rooms(*w, 2).iter().any(|r| r.heal > 0.0))
            .unwrap();
        let choice = data
            .rooms(week, 2)
            .iter()
            .position(|r| r.id == data.rooms[spring].id)
            .unwrap();
        let fight = data.fight(10, week, 2, choice, &run.hp);
        assert!(fight.ally_hp[0].1 > 0.4);
        assert_eq!(fight.ally_hp[1].1, 0.0);
    }

    #[test]
    fn deeper_and_later_is_harder() {
        let data = RuinsData::bundled();
        assert!(data.level(20, 1) > data.level(10, 1));
        assert!(data.reward(10).doubloons > 0);
        assert!(data.reward(5).figureheads > 0);
    }
}
