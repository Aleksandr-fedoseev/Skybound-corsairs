//! Босс недели (решение #158): постоянный режим в Активностях вместо ивента «Буря». Каждую неделю —
//! свой босс глав со своим ветром; уровень берётся от рекомендуемого уровня следующего этапа и
//! фиксируется на неделю. Здоровья у босса много, бой не дольше `turn_limit` ходов: счёт — урон.
//! Урон копится за неделю (попыток в день — `attempts_per_day`), ступени наград — доли здоровья
//! босса. Числа — `data/boss.json`, подбор — `cargo run -p game-data --example boss`.

use battle_core::Element;
use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::events::{Bundle, week, week_left};
use crate::menu::{PARCHMENT, Profile, Progress, Voyage, pressable, text};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct BossData {
    pub name: String,
    pub attempts_per_day: u32,
    pub turn_limit: u32,
    pub level_offset: i32,
    pub weeks: Vec<BossWeek>,
    pub milestones: Vec<BossMilestone>,
}

#[derive(Deserialize)]
pub struct BossWeek {
    pub boss: String,
    /// Босс выходит, когда пройдено столько этапов: боссы глав — после своей главы.
    #[serde(default)]
    pub from_cleared: usize,
    /// Во сколько раз больше здоровья: подобрано так, чтобы попытка снимала у всех поровну.
    pub hp: f32,
    #[serde(default)]
    pub adds: Vec<String>,
    #[serde(default)]
    pub wind: Option<Element>,
}

#[derive(Deserialize, Clone, Copy)]
pub struct BossMilestone {
    /// Доля здоровья босса, которую надо снять за неделю.
    pub share: f32,
    pub reward: Bundle,
}

/// Босс этой недели у игрока (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct WeeklyBoss {
    pub week: u64,
    /// Уровень босса на эту неделю — от прогресса в начале недели.
    pub level: u32,
    /// Какой босс (номер в `weeks`) — тоже на всю неделю.
    #[serde(default)]
    pub which: usize,
    /// Урон за неделю.
    pub damage: u64,
    /// Сколько ступеней уже выдано.
    pub reached: usize,
    /// День и сколько попыток в этот день потрачено.
    pub day: u64,
    pub attempts: u32,
}

fn today() -> u64 {
    crate::save::today()
}

impl BossData {
    fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/boss.json"))
            .expect("data/boss.json корректен")
    }

    pub fn get(&self, which: usize) -> &BossWeek {
        &self.weeks[which.min(self.weeks.len() - 1)]
    }

    /// Босс недели `week` для игрока с `cleared` этапами: по кругу из открытых.
    fn pick(&self, week: u64, cleared: usize) -> usize {
        let open: Vec<usize> = (0..self.weeks.len())
            .filter(|i| self.weeks[*i].from_cleared <= cleared)
            .collect();
        open[week as usize % open.len()]
    }

    /// Здоровье босса на уровне `level` — от него считаются ступени.
    pub fn boss_hp(&self, data: &GameData, which: usize, level: u32) -> u64 {
        let w = self.get(which);
        data.enemy(&w.boss)
            .map_or(1, |e| (e.to_unit(level).stats.max_hp as f32 * w.hp) as u64)
    }

    pub fn fight(&self, which: usize, level: u32) -> CustomFight {
        let w = self.get(which);
        let mut enemies = vec![(w.boss.clone(), level)];
        enemies.extend(w.adds.iter().map(|a| (a.clone(), level)));
        CustomFight {
            title: self.name.clone(),
            kind: FightKind::Boss,
            enemies,
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: Vec::new(),
            charged: false,
            boost: Default::default(),
            wind: w.wind,
            enemy_hp: w.hp,
            turn_limit: Some(self.turn_limit),
            extra_mods: Default::default(),
            fixed_allies: Vec::new(),
            fixed_seed: None,
            fixed_front: None,
            force_manual: false,
        }
    }
}

impl WeeklyBoss {
    /// Новая неделя — новый босс: уровень от рекомендуемого уровня следующего этапа.
    fn roll(&mut self, data: &BossData, cleared: usize, recommended: u32) {
        let w = week();
        if self.week != w {
            *self = Self {
                week: w,
                which: data.pick(w, cleared),
                level: (recommended as i32 + data.level_offset).max(1) as u32,
                ..default()
            };
        }
        if self.day != today() {
            self.day = today();
            self.attempts = 0;
        }
    }

    fn attempts_left(&self, data: &BossData) -> u32 {
        if self.day == today() {
            data.attempts_per_day.saturating_sub(self.attempts)
        } else {
            data.attempts_per_day
        }
    }

    /// Записать урон боя; выдать награды за новые ступени.
    pub fn record(
        &mut self,
        damage: u32,
        data: &BossData,
        game: &GameData,
        profile: &mut Profile,
    ) -> Summary {
        let hp = data.boss_hp(game, self.which, self.level).max(1);
        self.damage += damage as u64;
        let mut sum = Summary::new(format!("Урон по боссу: {}", style::compact(damage)));
        while let Some(m) = data.milestones.get(self.reached) {
            if (self.damage as f32) < m.share * hp as f32 {
                break;
            }
            m.reward.put(profile);
            sum = sum.bundle(&m.reward);
            self.reached += 1;
        }
        let share = (self.damage as f32 / hp as f32 * 100.0).min(100.0).round();
        sum.chip(format!("за неделю {share}%"), Tone::Info)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(BossData::bundled())
        .init_resource::<WeeklyBoss>();
}

/// Уровень следующего этапа — от него уровень босса недели.
pub fn recommended(game: &GameData, progress: &Progress) -> u32 {
    let next = progress.next_stage(game.stages.len());
    game.stages[next].recommended_level
}

/// Перед боем: новая неделя или день — обновить и списать попытку. `false` — попыток нет.
pub fn spend_attempt(
    boss: &mut WeeklyBoss,
    data: &BossData,
    game: &GameData,
    progress: &Progress,
) -> bool {
    boss.roll(data, progress.cleared, recommended(game, progress));
    if boss.attempts_left(data) == 0 {
        return false;
    }
    boss.attempts += 1;
    true
}

/// Карточка босса в Активностях: витрина босса, 5-ступенчатая шкала со всеми наградами
/// и кнопка атаки с визуальными точками попыток.
pub fn card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    (data, boss): (&BossData, &WeeklyBoss),
    game: &GameData,
    progress: &Progress,
) {
    let fresh = boss.week != week();
    let which = current(data, boss, progress);
    let level = if fresh {
        (recommended(game, progress) as i32 + data.level_offset).max(1) as u32
    } else {
        boss.level
    };
    let (damage, reached) = if fresh {
        (0, 0)
    } else {
        (boss.damage, boss.reached)
    };
    let left = if fresh {
        data.attempts_per_day
    } else {
        boss.attempts_left(data)
    };
    let hp = data.boss_hp(game, which, level).max(1);
    let pct = (damage as f32 / hp as f32 * 100.0).min(100.0).round() as u32;
    let w = data.get(which);
    let boss_name = game
        .enemy(&w.boss)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| w.boss.clone());

    // 1. Витрина босса недели: парящий остров грозы прямо в штормовом небе + кликабельный портрет!
    col.spawn(Node {
        height: px(244),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|stage| {
        // Парящий остров-арена босса недели прямо над штормовым фоном (без чёрной коробки!).
        stage.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(236),
                height: px(236),
                top: px(-12),
                ..default()
            },
            ImageNode::new(assets.load("ui/island_boss.png")),
            style::UiFloat::new(0.0, 5.5),
            Pickable::IGNORE,
        ));

        // Медальон текущего босса (в правом верхнем углу, кликабельный для инспекции).
        let boss_id = w.boss.clone();
        let mut portrait = stage.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(6),
                right: px(8),
                width: px(66),
                height: px(66),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(style::GLASS_GOLD),
            ImageNode::new(assets.load(format!("ui/unit_{boss_id}.png"))),
        ));
        portrait.with_children(|p| {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(2),
                    bottom: px(2),
                    width: px(20),
                    height: px(20),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.14, 0.10, 0.07)),
                BorderColor::all(style::GLASS_BORDER),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(
                fonts,
                "i",
                12.0,
                Color::srgb(1.0, 0.93, 0.78),
            ));
        });
        pressable(&mut portrait);
        style::hover_lift(&mut portrait);
        portrait.observe(
            move |_: On<PointerClick>,
                  mut commands: Commands,
                  assets: Res<AssetServer>,
                  fonts: Res<Fonts>,
                  screen: Res<crate::battle_screen::BattleScreen>| {
                if let Some(enemy) = screen.data.enemy(&boss_id) {
                    crate::enemy_info::open(
                        &mut commands,
                        &assets,
                        &fonts,
                        enemy,
                        Screen::Activities,
                    );
                }
            },
        );

        // Нижняя тёмная плашка с именем босса, стихией, таймером и процентом урона.
        stage
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    bottom: px(0),
                    padding: UiRect::axes(px(12), px(8)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.07, 0.14, 0.86)),
                BorderColor::all(Color::srgba(0.56, 0.72, 0.96, 0.65)),
            ))
            .with_children(|bar| {
                bar.spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|left_col| {
                    if let Some(elem) = w.wind {
                        let elem_key = match elem {
                            Element::Powder => "powder",
                            Element::Wind => "wind",
                            Element::Lightning => "lightning",
                            Element::Mist => "mist",
                            Element::Steel => "steel",
                        };
                        left_col.spawn((
                            Node {
                                width: px(34),
                                height: px(34),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            ImageNode::new(assets.load(format!("ui/element_{elem_key}.png"))),
                            Pickable::IGNORE,
                        ));
                    }
                    left_col
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            row_gap: px(3),
                            flex_shrink: 1.0,
                            ..default()
                        })
                        .with_children(|meta| {
                            meta.spawn(style::heading(fonts, boss_name, 16.5, Color::WHITE));
                            style::tag(
                                meta,
                                fonts,
                                crate::events::days_left(week_left()),
                                Color::srgba(0.45, 0.15, 0.15, 0.80),
                                Color::srgba(0.86, 0.36, 0.32, 0.72),
                                Color::srgb(1.0, 0.86, 0.82),
                            );
                        });
                });

                bar.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_children(|dmg| {
                    dmg.spawn(style::heading(
                        fonts,
                        format!("{pct}%"),
                        24.0,
                        style::GLASS_GOLD,
                    ));
                    dmg.spawn(text(
                        fonts,
                        format!(
                            "{} / {}",
                            style::compact(damage as u32),
                            style::compact(hp as u32)
                        ),
                        true,
                        11.5,
                        style::TEXT_DIM,
                    ));
                });
            });
    });

    if !w.adds.is_empty() {
        crate::map::enemies_row(col, assets, fonts, &w.adds, None, PARCHMENT);
    }

    // 2. Шкала 5 ступеней урона со всеми наградами сразу.
    style::glass_card(col).with_children(|card| {
        // Общая шкала урона по боссу за неделю.
        style::glass_meter(
            card,
            fonts,
            damage as f32 / hp as f32,
            format!(
                "{} / {}",
                style::compact(damage as u32),
                style::compact(hp as u32)
            ),
            Color::srgb(0.54, 0.34, 0.86),
            24.0,
        );

        // 5 рисованных гача-карточек вех урона!
        card.spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|row| {
            for (i, m) in data.milestones.iter().enumerate() {
                let done = i < reached;
                let next = i == reached;
                let tier = if next || i >= 4 {
                    style::CardTier::Legendary
                } else if i >= 2 {
                    style::CardTier::Epic
                } else {
                    style::CardTier::Rare
                };
                let mut cell_cmd = row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(118),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(tier.file()),
                        image_mode: NodeImageMode::Stretch,
                        visual_box: VisualBox::BorderBox,
                        color: if done {
                            Color::srgba(0.55, 0.58, 0.62, 0.72)
                        } else {
                            Color::WHITE
                        },
                        ..default()
                    },
                    BoxShadow::new(
                        if next {
                            style::GLASS_GOLD.with_alpha(0.68)
                        } else {
                            Color::srgba(0.0, 0.0, 0.0, 0.32)
                        },
                        px(0),
                        px(2),
                        px(if next { 1 } else { 0 }),
                        px(if next { 10 } else { 6 }),
                    ),
                ));
                if next {
                    cell_cmd.insert(style::UiGlowPulse::new(0.2));
                }
                cell_cmd.with_children(|cell| {
                    // Верхняя стеклянная зона (0%..82%): аккуратная плашка % и главная награда по центру.
                    cell.spawn(Node {
                        width: percent(100),
                        height: percent(82),
                        padding: UiRect::new(px(6), px(6), px(10), px(2)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|body| {
                        let share_pct = (m.share * 100.0).round() as u32;
                        body.spawn((
                            Node {
                                padding: UiRect::axes(px(6), px(1)),
                                border_radius: BorderRadius::all(px(6)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.04, 0.06, 0.12, 0.80)),
                            Pickable::IGNORE,
                        ))
                        .with_child(style::heading(
                            fonts,
                            format!("{share_pct}%"),
                            11.0,
                            if next {
                                style::GLASS_GOLD
                            } else if done {
                                Color::srgb(0.58, 0.94, 0.66)
                            } else {
                                PARCHMENT
                            },
                        ));

                        if let Some((icon_kind, count)) = m.reward.main() {
                            body.spawn(Node {
                                flex_grow: 1.0,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: px(2),
                                ..default()
                            })
                            .with_children(|ic| {
                                ic.spawn(style::icon(assets, icon_kind, 26.0));
                                if count > 1 {
                                    ic.spawn(style::heading(
                                        fonts,
                                        count.to_string(),
                                        12.0,
                                        if done { style::TEXT_DIM } else { Color::WHITE },
                                    ));
                                }
                            });
                        }
                    });

                    // Нижняя тёмная полоса карточки (строго по линии текстуры).
                    style::gacha_footer(cell).with_children(|foot| {
                        if done {
                            foot.spawn(style::heading(
                                fonts,
                                "ОК",
                                10.5,
                                Color::srgb(0.58, 0.96, 0.68),
                            ));
                        } else {
                            let extra_count = m.reward.items().len().saturating_sub(1);
                            if extra_count > 0 {
                                foot.spawn(style::heading(
                                    fonts,
                                    format!("+{extra_count} ещё"),
                                    9.5,
                                    PARCHMENT,
                                ));
                            }
                        }
                    });
                });
            }
        });

        // Подробный состав следующей ступени (или статус «Все награды собраны»).
        if let Some(m) = data.milestones.get(reached) {
            let need = (m.share * hp as f32) as u64;
            card.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(6)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(Color::srgba(0.84, 0.68, 0.32, 0.45)),
            ))
            .with_children(|bar| {
                bar.spawn(style::heading(
                    fonts,
                    format!("Цель {}", style::compact(need as u32)),
                    12.5,
                    style::GLASS_GOLD,
                ));
                style::costs(
                    bar,
                    assets,
                    fonts,
                    &m.reward.items(),
                    14.0,
                    Color::WHITE,
                );
            });
        }
    });

    // 3. Кнопка атаки с визуальными точками попыток (●●● 3/3).
    let mut go = col.spawn((
        Node {
            height: px(52),
            padding: UiRect::horizontal(px(18)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if left > 0 { Look::Go } else { Look::Off }),
    ));
    go.with_children(|row| {
        row.spawn(style::heading(
            fonts,
            "Атаковать",
            18.5,
            if left > 0 {
                Color::WHITE
            } else {
                style::TEXT_DIM
            },
        ));
        row.spawn((
            Node {
                padding: UiRect::axes(px(10), px(4)),
                column_gap: px(5),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.12, 0.52)),
            Pickable::IGNORE,
        ))
        .with_children(|pips| {
            for i in 0..data.attempts_per_day {
                let on = i < left;
                pips.spawn((
                    Node {
                        width: px(10),
                        height: px(10),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(if on {
                        style::GLASS_GOLD
                    } else {
                        Color::srgba(0.32, 0.35, 0.42, 0.65)
                    }),
                    BorderColor::all(if on {
                        Color::srgb(1.0, 0.96, 0.80)
                    } else {
                        Color::srgba(0.50, 0.54, 0.62, 0.60)
                    }),
                    Pickable::IGNORE,
                ));
            }
            pips.spawn((
                Node {
                    margin: UiRect::left(px(4)),
                    ..default()
                },
                style::heading(
                    fonts,
                    format!("{left}/{}", data.attempts_per_day),
                    13.5,
                    if left > 0 {
                        Color::srgb(1.0, 0.93, 0.78)
                    } else {
                        style::TEXT_DIM
                    },
                ),
            ));
        });
    });
    if left == 0 {
        return;
    }
    pressable(&mut go);
    go.observe(
        |_: On<PointerClick>,
         data: Res<BossData>,
         mut boss: ResMut<WeeklyBoss>,
         screen: Res<crate::battle_screen::BattleScreen>,
         progress: Res<Progress>,
         mut voyage: ResMut<Voyage>,
         mut requests: MessageWriter<VoyageRequest>| {
            if !spend_attempt(&mut boss, &data, &screen.data, &progress) {
                return;
            }
            *voyage = Voyage {
                stage: None,
                custom: Some(data.fight(boss.which, boss.level)),
                from: Screen::Activities,
            };
            requests.write(VoyageRequest);
        },
    );
}

/// Номер босса этой недели: у начатой недели — запомненный, у новой — какой выйдет.
pub fn current(data: &BossData, boss: &WeeklyBoss, progress: &Progress) -> usize {
    if boss.week == week() {
        boss.which
    } else {
        data.pick(week(), progress.cleared)
    }
}

/// Попыток на сегодня: `(осталось, всего)`.
pub fn attempts(data: &BossData, boss: &WeeklyBoss) -> (u32, u32) {
    let left = if boss.week == week() {
        boss.attempts_left(data)
    } else {
        data.attempts_per_day
    };
    (left, data.attempts_per_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_come_from_weekly_damage() {
        let data = BossData::bundled();
        let game = GameData::bundled().unwrap();
        let mut boss = WeeklyBoss::default();
        boss.roll(&data, 10, 10);
        let hp = data.boss_hp(&game, boss.which, boss.level);
        let mut profile = Profile::new(&crate::menu::MenuData::bundled().start);
        let before = profile.doubloons;
        let first = (data.milestones[0].share * hp as f32) as u32;
        boss.record(first / 2, &data, &game, &mut profile);
        assert_eq!(boss.reached, 0);
        boss.record(first / 2 + 2, &data, &game, &mut profile);
        assert_eq!(boss.reached, 1, "урон копится за неделю");
        assert!(profile.doubloons > before);
    }

    #[test]
    fn chapter_bosses_come_after_their_chapters() {
        let data = BossData::bundled();
        let seen = |cleared| {
            let mut v: Vec<usize> = (0..60).map(|w| data.pick(w, cleared)).collect();
            v.sort();
            v.dedup();
            v.len()
        };
        assert_eq!(seen(0), 3);
        assert_eq!(seen(60), data.weeks.len());
    }

    #[test]
    fn attempts_run_out_for_the_day() {
        let data = BossData::bundled();
        let mut boss = WeeklyBoss::default();
        boss.roll(&data, 10, 10);
        for _ in 0..data.attempts_per_day {
            assert!(boss.attempts_left(&data) > 0);
            boss.attempts += 1;
        }
        assert_eq!(boss.attempts_left(&data), 0);
    }
}
