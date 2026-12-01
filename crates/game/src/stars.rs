//! Звёзды этапов (решение #155): у каждого этапа три цели — победа, без павших и победа до хода
//! `star_turns` (число в кристалле боя). Звёзды копятся, лучший результат остаётся. Звёзды главы
//! открывают её сундуки (`data/stars.json`). Всё значками: цель, звезда и число.

use battle_core::{Battle, Side};
use bevy::prelude::*;
use game_data::StageDef;
use serde::Deserialize;

use crate::events::Bundle as Reward;
use crate::menu::{GOLD, MUTED, PARCHMENT, Profile, Progress, pressable};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

/// Цели: победа, без павших, до хода N.
pub const WIN: u8 = 1;
pub const ALIVE: u8 = 2;
pub const FAST: u8 = 4;
const GOALS: [(u8, &str); 3] = [
    (WIN, "ui/goal_win.png"),
    (ALIVE, "ui/goal_alive.png"),
    (FAST, "ui/goal_turns.png"),
];

#[derive(Resource, Deserialize)]
pub struct StarData {
    pub chests: Vec<StarChest>,
}

#[derive(Deserialize, Clone, Copy)]
pub struct StarChest {
    pub stars: u32,
    pub reward: Reward,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(
        serde_json::from_str::<StarData>(include_str!("../../../data/stars.json"))
            .expect("data/stars.json корректен"),
    );
}

/// Что выполнено в этом бою (после победы).
pub fn earned(battle: &Battle, stage: &StageDef) -> u8 {
    let mut got = WIN;
    if battle
        .units()
        .iter()
        .filter(|u| u.side == Side::Ally)
        .all(|u| u.is_alive())
    {
        got |= ALIVE;
    }
    if stage.star_turns.is_some_and(|n| battle.turn() <= n) {
        got |= FAST;
    }
    got
}

pub fn count(mask: u8) -> u32 {
    mask.count_ones()
}

/// Звёзд главы: сумма по её этапам.
pub fn chapter_stars(progress: &Progress, ids: &[&str]) -> u32 {
    ids.iter()
        .map(|id| count(progress.stars.get(*id).copied().unwrap_or(0)))
        .sum()
}

fn star(assets: &AssetServer, lit: bool, size: f32) -> impl Bundle {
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

/// Три цели этапа: значок, звезда и (у третьей) «≤ N». `fresh` — звёзды, взятые только что:
/// они крупнее.
pub fn goal_row(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    have: u8,
    fresh: u8,
    turns: Option<u32>,
) {
    parent
        .spawn(Node {
            column_gap: px(14),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|row| {
            for (goal, icon) in GOALS {
                if goal == FAST && turns.is_none() {
                    continue;
                }
                let lit = have & goal != 0;
                row.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(3),
                    ..default()
                })
                .with_children(|cell| {
                    cell.spawn((
                        Node {
                            width: px(30),
                            height: px(30),
                            ..default()
                        },
                        ImageNode {
                            image: assets.load(icon),
                            color: Color::WHITE.with_alpha(if lit { 1.0 } else { 0.6 }),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    if goal == FAST
                        && let Some(n) = turns
                    {
                        cell.spawn(style::heading(
                            fonts,
                            format!("≤{n}"),
                            14.0,
                            if lit { GOLD } else { PARCHMENT },
                        ));
                    }
                    cell.spawn(star(
                        assets,
                        lit,
                        if fresh & goal != 0 { 28.0 } else { 22.0 },
                    ));
                });
            }
        });
}

/// Три звёздочки под точкой этапа на карте.
pub fn node_stars(parent: &mut ChildSpawnerCommands, assets: &AssetServer, have: u8) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(-9),
                column_gap: px(0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for (goal, _) in GOALS {
                row.spawn(star(assets, have & goal != 0, 16.0));
            }
        });
}

/// Полоса звёзд главы внизу карты: «12/30» и сундуки на ступенях. Сундук, до которого
/// дотянулись, горит; тап по любому — что в нём, у готового — открыть.
pub fn chest_bar(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &StarData,
    chapter: usize,
    (have, max): (u32, u32),
    progress: &Progress,
) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(14),
            right: px(14),
            bottom: px(92),
            height: px(58),
            padding: UiRect::axes(px(14), px(6)),
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Tile),
    ))
    .with_children(|bar| {
        bar.spawn(star(assets, true, 30.0));
        bar.spawn(style::heading(
            fonts,
            format!("{have}/{max}"),
            19.0,
            PARCHMENT,
        ));
        // Полоса со ступенями-сундуками по её длине.
        // Отступ справа — сундук последней ступени стоит на конце полосы и не вылезает за край.
        bar.spawn(Node {
            flex_grow: 1.0,
            height: px(44),
            margin: UiRect::right(px(18)),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|track| {
            track
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        top: px(18),
                        height: px(8),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                ))
                .with_child((
                    Node {
                        width: percent(100.0 * have.min(max) as f32 / max.max(1) as f32),
                        height: percent(100),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(GOLD),
                ));
            for (tier, chest) in data.chests.iter().enumerate() {
                let key = format!("{}:{tier}", chapter + 1);
                let opened = progress.star_chests.contains(&key);
                let ready = !opened && have >= chest.stars;
                let at = 100.0 * chest.stars.min(max) as f32 / max.max(1) as f32;
                let mut c = track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(at),
                        top: px(-2),
                        width: px(44),
                        height: px(44),
                        margin: UiRect::left(px(-22)),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(if opened {
                            "ui/icon_chest_voyage_open.png"
                        } else {
                            "ui/icon_chest_voyage.png"
                        }),
                        color: if ready || opened {
                            Color::WHITE
                        } else {
                            Color::srgba(0.6, 0.6, 0.65, 0.9)
                        },
                        ..default()
                    },
                ));
                if ready {
                    c.insert(Outline::new(px(2), px(2), GOLD));
                }
                pressable(&mut c);
                let chest = *chest;
                c.observe(
                    move |_: On<PointerClick>,
                          mut commands: Commands,
                          assets: Res<AssetServer>,
                          fonts: Res<Fonts>,
                          state: Res<State<crate::Screen>>| {
                        open_chest(
                            &mut commands,
                            &assets,
                            &fonts,
                            chest,
                            (key.clone(), ready, opened),
                            *state.get(),
                        );
                    },
                );
            }
        });
    });
}

#[derive(Component)]
struct ChestOverlay;

/// Окно сундука звёзд: сколько звёзд нужно, что внутри и — у готового — «Открыть».
fn open_chest(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    chest: StarChest,
    (key, ready, opened): (String, bool, bool),
    screen: crate::Screen,
) {
    let mut overlay = commands.spawn((
        ChestOverlay,
        DespawnOnExit(screen),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        GlobalZIndex(40),
    ));
    overlay.observe(
        |_: On<PointerClick>, mut commands: Commands, all: Query<Entity, With<ChestOverlay>>| {
            for o in &all {
                commands.entity(o).despawn();
            }
        },
    );
    overlay.with_children(|o| {
        let mut panel = o.spawn((
            Node {
                width: px(380),
                padding: UiRect::all(px(18)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(12),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            Skin(Look::Tile),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
            p.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: px(64),
                        height: px(64),
                        ..default()
                    },
                    ImageNode::new(assets.load(if opened {
                        "ui/icon_chest_voyage_open.png"
                    } else {
                        "ui/icon_chest_voyage.png"
                    })),
                ));
                row.spawn(star(assets, true, 30.0));
                row.spawn(style::heading(
                    fonts,
                    chest.stars.to_string(),
                    26.0,
                    PARCHMENT,
                ));
            });
            p.spawn(Node {
                column_gap: px(12),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|row| {
                style::costs(row, assets, fonts, &chest.reward.items(), 22.0, GOLD);
            });
            if opened {
                return;
            }
            let mut go = p.spawn((
                Node {
                    width: px(200),
                    height: px(54),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if ready { Look::Go } else { Look::Off }),
            ));
            go.with_child(style::heading(
                fonts,
                if ready {
                    "Открыть"
                } else {
                    "Мало звёзд"
                },
                20.0,
                if ready { Color::WHITE } else { MUTED },
            ));
            if ready {
                pressable(&mut go);
                go.observe(
                    move |_: On<PointerClick>,
                          mut commands: Commands,
                          mut progress: ResMut<Progress>,
                          mut profile: ResMut<Profile>,
                          mut dirty: ResMut<crate::map::MapDirty>,
                          mut sfx: MessageWriter<crate::audio::Sfx>,
                          all: Query<Entity, With<ChestOverlay>>| {
                        if progress.star_chests.contains(&key) {
                            return;
                        }
                        progress.star_chests.push(key.clone());
                        chest.reward.put(&mut profile);
                        sfx.write(crate::audio::Sfx("done"));
                        dirty.0 = true;
                        for o in &all {
                            commands.entity(o).despawn();
                        }
                    },
                );
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use battle_core::{Outcome, Ship};
    use game_data::GameData;

    #[test]
    fn strong_team_takes_all_three_stars() {
        let data = GameData::bundled().unwrap();
        let stage = &data.stages[0];
        let team = ["borg", "ren", "kaya", "mei"]
            .iter()
            .map(|id| data.hero(id).unwrap().to_unit(30))
            .collect();
        let foes = data.stage_enemies(&stage.id).unwrap();
        let mut b = Battle::new(
            team,
            foes,
            Ship {
                broadside_power: 120,
            },
            1,
        );
        while b.outcome().is_none() {
            b.auto_step();
        }
        assert_eq!(b.outcome(), Some(Outcome::Victory));
        assert_eq!(earned(&b, stage), WIN | ALIVE | FAST);
        assert_eq!(count(WIN | FAST), 2);
    }
}
