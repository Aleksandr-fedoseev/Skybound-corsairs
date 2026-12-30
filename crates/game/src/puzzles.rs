//! «Испытания тактика» — 6 пазл-боёв с фиксированным отрядом и ручным таймингом ульт (Волна 3).
//!
//! Не зависят от прокачки и доната: у всех игроков одинаковые герои, уровни и seed.
//! Автобой при входе в пазл принудительно выключен — нужно нажимать ульты в нужный момент.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::menu::{GOLD, Profile, Voyage, pressable};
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
    #[allow(dead_code)]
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

/// Раздел «Испытания тактика» — визуальная 2-колоночная сетка карточек поединков (минимум текста).
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &PuzzleData,
    puzzles: &Puzzles,
) {
    let solved_n = puzzles.solved.len();
    let total_n = data.puzzles.len().max(1);

    // Компактная шапка с парящим островом и прогресс-баром
    col.spawn(Node {
        column_gap: px(10),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|hdr| {
        hdr.spawn((
            Node {
                width: px(76),
                height: px(72),
                flex_shrink: 0.0,
                ..default()
            },
            ImageNode::new(assets.load("ui/island_puzzles.png")),
        ));
        hdr.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            flex_grow: 1.0,
            flex_shrink: 1.0,
            ..default()
        })
        .with_children(|info| {
            style::glass_meter(
                info,
                fonts,
                solved_n as f32 / total_n as f32,
                format!("{solved_n} / {}", data.puzzles.len()),
                Color::srgb(0.42, 0.82, 0.56),
                22.0,
            );
            style::cost_capsule(
                info,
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

    // Сетка 2×3 визуальных карточек-поединков
    for pair in data.puzzles.chunks(2) {
        col.spawn(Node {
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            for p in pair {
                let solved = puzzles.solved.contains(&p.id);
                let tier = if solved {
                    style::CardTier::Legendary
                } else {
                    style::CardTier::Rare
                };
                let mut tile = row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(214),
                        padding: UiRect::new(px(14), px(14), px(16), px(14)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(tier.file()),
                        image_mode: NodeImageMode::Stretch,
                        visual_box: VisualBox::BorderBox,
                        ..default()
                    },
                ));
                tile.with_children(|card| {
                    // Крупный портрет главного врага задачи
                    if let Some((eid, _)) = p.enemies.first() {
                        card.spawn((
                            Node {
                                width: px(82),
                                height: px(82),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(14)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.28, 0.10, 0.14, 0.90)),
                            BorderColor::all(if solved {
                                Color::srgba(0.46, 0.90, 0.58, 0.85)
                            } else {
                                Color::srgba(0.94, 0.42, 0.42, 0.85)
                            }),
                            Pickable::IGNORE,
                        ))
                        .with_child((
                            Node {
                                width: percent(100),
                                height: percent(100),
                                ..default()
                            },
                            ImageNode::new(assets.load(format!("ui/unit_{eid}.png"))),
                            Pickable::IGNORE,
                        ));
                    }

                    card.spawn((
                        Text::new(&p.name),
                        fonts.display(14.0),
                        TextColor(if solved {
                            Color::srgb(0.56, 0.94, 0.66)
                        } else {
                            Color::WHITE
                        }),
                        TextLayout::justify(Justify::Center),
                        TextShadow {
                            offset: Vec2::new(0.0, 1.5),
                            color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                        },
                        Pickable::IGNORE,
                    ));

                    // Портретные карточки отряда игрока
                    card.spawn(Node {
                        column_gap: px(5),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|allies| {
                        for (hid, _) in &p.allies {
                            style::hero_portrait_card(
                                allies,
                                assets,
                                fonts,
                                hid,
                                42.0,
                                52.0,
                                style::CardTier::Rare,
                                style::GLASS_BORDER,
                                None,
                                None,
                                false,
                            );
                        }
                    });

                    let pid = p.id.clone();
                    let mut btn = style::action_button(
                        card,
                        fonts,
                        if solved { "Повтор" } else { "В бой" },
                        if solved { Look::Dark } else { Look::Go },
                        32.0,
                        13.0,
                    );
                    pressable(&mut btn);
                    btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                        commands.run_system_cached_with(start_puzzle, pid.clone());
                    });
                });
                style::hover_lift(&mut tile);
            }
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
