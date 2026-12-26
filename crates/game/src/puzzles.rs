//! «Испытания тактика» — 6 пазл-боёв с фиксированным отрядом и ручным таймингом ульт (Волна 3).
//!
//! Не зависят от прокачки и доната: у всех игроков одинаковые герои, уровни и seed.
//! Автобой при входе в пазл принудительно выключен — нужно нажимать ульты в нужный момент.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::menu::{GOLD, PARCHMENT, Profile, Voyage, pressable, text};
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct PuzzleData {
    pub reward_doubloons: u32,
    pub reward_charts: u32,
    pub reward_letters: u32,
    pub puzzles: Vec<PuzzleDef>,
}

#[derive(Clone, Deserialize)]
pub struct PuzzleDef {
    pub id: String,
    pub name: String,
    pub hint: String,
    pub seed: u64,
    pub front: usize,
    pub allies: Vec<(String, u32)>,
    pub enemies: Vec<(String, u32)>,
}

impl PuzzleData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/puzzles.json"))
            .expect("data/puzzles.json корректен")
    }

    pub fn get(&self, id: &str) -> Option<&PuzzleDef> {
        self.puzzles.iter().find(|p| p.id == id)
    }

    pub fn fight(&self, def: &PuzzleDef) -> CustomFight {
        CustomFight {
            title: format!("Тактика · {}", def.name),
            kind: FightKind::Puzzle(def.id.clone()),
            enemies: def.enemies.clone(),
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
            fixed_allies: def.allies.clone(),
            fixed_seed: Some(def.seed),
            fixed_front: Some(def.front),
            force_manual: true,
        }
    }
}

/// Пройденные пазлы (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzles {
    pub solved: Vec<String>,
}

impl Puzzles {
    pub fn solve(&mut self, id: &str, data: &PuzzleData, profile: &mut Profile) -> Summary {
        if self.solved.iter().any(|s| s == id) {
            return Summary::new("Испытание уже решено!")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        self.solved.push(id.to_string());
        profile.doubloons += data.reward_doubloons;
        profile.charts += data.reward_charts;
        profile.letters += data.reward_letters;
        Summary::new("Тактическая задача решена!")
            .gain("doubloons", data.reward_doubloons as i64)
            .gain("charts", data.reward_charts as i64)
            .gain("letters", data.reward_letters as i64)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(PuzzleData::bundled())
        .init_resource::<Puzzles>();
}

/// Раздел «Испытания тактика» на экране Активностей.
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &PuzzleData,
    puzzles: &Puzzles,
) {
    let solved_n = puzzles.solved.len();
    let total_n = data.puzzles.len().max(1);

    style::glass_card_styled(
        col,
        Color::srgba(0.84, 0.68, 0.32, 0.65),
        Color::srgba(0.0, 0.0, 0.0, 0.44),
    )
    .with_children(|card| {
        card.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Node {
                    width: px(44),
                    height: px(44),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(10)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.24, 0.18, 0.08, 0.88)),
                BorderColor::all(GOLD),
            ))
            .with_child(style::icon(assets, "puzzle", 34.0));

            hdr.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                flex_grow: 1.0,
                flex_shrink: 1.0,
                ..default()
            })
            .with_children(|c| {
                c.spawn(style::heading(fonts, "Испытания тактика", 16.5, GOLD));
                c.spawn(text(
                    fonts,
                    "Фиксированный отряд и ручные ульты — решает только ваш тайминг!",
                    false,
                    11.5,
                    style::TEXT_DIM,
                ));
            });
        });

        style::glass_meter(
            card,
            fonts,
            solved_n as f32 / total_n as f32,
            format!("Решено задач: {solved_n} / {}", data.puzzles.len()),
            Color::srgb(0.42, 0.82, 0.56),
            21.0,
        );

        card.spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|rew| {
            rew.spawn(text(fonts, "За каждую задачу:", false, 11.5, style::TEXT_DIM));
            style::cost_capsule(
                rew,
                assets,
                fonts,
                &[
                    ("doubloons", data.reward_doubloons),
                    ("charts", data.reward_charts),
                    ("letters", data.reward_letters),
                ],
                11.0,
                GOLD,
            );
        });
    });

    for p in &data.puzzles {
        let solved = puzzles.solved.contains(&p.id);
        let border = if solved {
            Color::srgba(0.44, 0.88, 0.56, 0.65)
        } else {
            style::GLASS_BORDER
        };

        style::glass_card_styled(col, border, Color::srgba(0.0, 0.0, 0.0, 0.42)).with_children(|card| {
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: px(40),
                        height: px(40),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(9)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(if solved {
                        Color::srgba(0.14, 0.30, 0.20, 0.85)
                    } else {
                        Color::srgba(0.20, 0.16, 0.08, 0.85)
                    }),
                    BorderColor::all(border),
                ))
                .with_child(style::icon(assets, "puzzle", 30.0));

                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(style::heading(
                        fonts,
                        &p.name,
                        14.5,
                        if solved {
                            Color::srgb(0.56, 0.94, 0.66)
                        } else {
                            Color::WHITE
                        },
                    ));
                    c.spawn(text(fonts, &p.hint, false, 11.5, PARCHMENT));
                });

                let pid = p.id.clone();
                let mut btn = style::action_button(
                    row,
                    fonts,
                    if solved { "Повтор" } else { "Решить" },
                    if solved { Look::Dark } else { Look::Go },
                    36.0,
                    12.5,
                );
                pressable(&mut btn);
                btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached_with(start_puzzle, pid.clone());
                });
            });

            // Нижняя строка: портреты отряда VS главный враг + статус награды
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|bot| {
                bot.spawn(Node {
                    column_gap: px(4),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|versus| {
                    for (hid, _) in &p.allies {
                        versus.spawn(style::medallion(assets, hid, 28.0, false));
                    }
                    versus.spawn(text(fonts, "VS", true, 10.5, Color::srgb(0.96, 0.56, 0.42)));
                    if let Some((eid, _)) = p.enemies.first() {
                        versus
                            .spawn((
                                Node {
                                    width: px(28),
                                    height: px(28),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::MAX,
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.32, 0.10, 0.14, 0.85)),
                                BorderColor::all(Color::srgba(0.94, 0.42, 0.42, 0.85)),
                            ))
                            .with_child((
                                Node {
                                    width: percent(100),
                                    height: percent(100),
                                    ..default()
                                },
                                ImageNode::new(assets.load(format!("ui/unit_{eid}.png"))),
                            ));
                    }
                });

                if solved {
                    style::pill(
                        bot,
                        fonts,
                        "Решено",
                        Color::srgba(0.16, 0.36, 0.22, 0.90),
                    );
                } else {
                    style::cost_capsule(
                        bot,
                        assets,
                        fonts,
                        &[
                            ("doubloons", data.reward_doubloons),
                            ("charts", data.reward_charts),
                            ("letters", data.reward_letters),
                        ],
                        10.0,
                        PARCHMENT,
                    );
                }
            });
        });
    }
}

fn start_puzzle(
    In(id): In<String>,
    data: Res<PuzzleData>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
) {
    let Some(def) = data.get(&id) else {
        return;
    };
    voyage.custom = Some(data.fight(def));
    voyage.from = Screen::Activities;
    req.write(VoyageRequest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn puzzle_grants_rewards_once_and_all_units_exist() {
        let data = PuzzleData::bundled();
        let game = game_data::GameData::bundled().unwrap();
        for p in &data.puzzles {
            for (h, _) in &p.allies {
                assert!(game.hero(h).is_some(), "неизвестный герой {h} в пазле {}", p.id);
            }
            for (e, _) in &p.enemies {
                assert!(game.enemy(e).is_some(), "неизвестный враг {e} в пазле {}", p.id);
            }
        }
        let mut state = Puzzles::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let before = profile.doubloons;
        state.solve("p_charge", &data, &mut profile);
        assert_eq!(profile.doubloons, before + data.reward_doubloons);
        state.solve("p_charge", &data, &mut profile);
        assert_eq!(profile.doubloons, before + data.reward_doubloons);
    }
}
