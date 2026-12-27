//! Итоги боя по героям: кнопка со столбиками на окне победы/поражения открывает таблицу — урон,
//! лечение (с поглощённым щитами) и принятый урон каждого героя. Без слов: значки столбцов,
//! полосы долей и числа; лучший в столбце — золотом. Видно, кто тянет отряд, а кто — нет.

use battle_core::{Side, UnitStats};
use bevy::prelude::*;

use crate::battle_screen::BattleScreen;
use crate::menu::{BRASS, GOLD, PARCHMENT, pressable};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Component)]
struct StatsOverlay;

/// Столбец: значок, цвет полосы и что берём из итогов.
type Column = (&'static str, Color, fn(&UnitStats) -> u32);

const COLUMNS: [Column; 3] = [
    (
        "ui/stats_damage.png",
        Color::srgb(0.88, 0.33, 0.24),
        |s| s.dealt,
    ),
    ("ui/battle/status/regen.png", Color::srgb(0.35, 0.78, 0.43), |s| {
        s.healed
    }),
    ("ui/battle/status/fortify.png", Color::srgb(0.35, 0.59, 0.9), |s| {
        s.taken
    }),
];

/// Круглая латунная кнопка со столбиками — в угол окна итога боя.
pub fn button(parent: &mut ChildSpawnerCommands, assets: &AssetServer) {
    let mut b = parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            right: px(10),
            width: px(56),
            height: px(56),
            ..default()
        },
        ImageNode::new(assets.load("ui/icon_stats.png")),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.5), px(0), px(2), px(0), px(4)),
    ));
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>,
         mut commands: Commands,
         screen: Res<BattleScreen>,
         assets: Res<AssetServer>,
         fonts: Res<Fonts>| {
            open(&mut commands, &screen, &assets, &fonts);
        },
    );
}

/// Число покороче: 12 345 → «12,3к».
fn short(n: u32) -> String {
    if n >= 10_000 {
        let tenths = (n as f32 / 100.0).round() as u32;
        if tenths.is_multiple_of(10) {
            format!("{}к", tenths / 10)
        } else {
            format!("{},{}к", tenths / 10, tenths % 10)
        }
    } else {
        n.to_string()
    }
}

fn open(commands: &mut Commands, screen: &BattleScreen, assets: &AssetServer, fonts: &Fonts) {
    let battle = &screen.battle;
    let heroes: Vec<(&str, bool, UnitStats)> = battle
        .units()
        .iter()
        .filter(|u| u.side == Side::Ally)
        .map(|u| (u.def.id.as_str(), u.is_alive(), screen.stats.get(u.id)))
        .collect();
    let best: Vec<u32> = COLUMNS
        .iter()
        .map(|(_, _, f)| heroes.iter().map(|(_, _, s)| f(s)).max().unwrap_or(0))
        .collect();
    let mut overlay = commands.spawn((
        StatsOverlay,
        DespawnOnExit(crate::Screen::Battle),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        GlobalZIndex(40),
    ));
    overlay.with_children(|o| {
        o.spawn((
            Node {
                width: px(500),
                padding: UiRect::axes(px(16), px(16)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            Skin(Look::Tile),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            // Шапка: значки столбцов над колонками.
            p.spawn(Node {
                column_gap: px(10),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    width: px(64),
                    ..default()
                });
                for (icon, _, _) in COLUMNS {
                    row.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_child((
                        Node {
                            width: px(40),
                            height: px(40),
                            ..default()
                        },
                        ImageNode::new(assets.load(icon)),
                    ));
                }
            });
            for (id, alive, stats) in &heroes {
                p.spawn((
                    Node {
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(px(0), px(6)),
                        border: UiRect::top(px(1)),
                        ..default()
                    },
                    BorderColor::all(BRASS.with_alpha(0.3)),
                ))
                .with_children(|row| {
                    // Павший — притушен.
                    row.spawn(style::medallion(assets, id, 64.0, !alive));
                    for (i, (_, color, f)) in COLUMNS.iter().enumerate() {
                        let value = f(stats);
                        let top = value > 0 && value == best[i];
                        let share = if best[i] > 0 {
                            value as f32 / best[i] as f32
                        } else {
                            0.0
                        };
                        row.spawn(Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(4),
                            ..default()
                        })
                        .with_children(|cell| {
                            cell.spawn(style::heading(
                                fonts,
                                short(value),
                                if top { 21.0 } else { 18.0 },
                                if top { GOLD } else { PARCHMENT },
                            ));
                            // Полоса — доля от лучшего в столбце.
                            cell.spawn((
                                Node {
                                    width: percent(100),
                                    height: px(10),
                                    border_radius: BorderRadius::all(px(5)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1)),
                            ))
                            .with_child((
                                Node {
                                    width: percent(share * 100.0),
                                    height: percent(100),
                                    border_radius: BorderRadius::all(px(5)),
                                    ..default()
                                },
                                BackgroundColor(*color),
                            ));
                        });
                    }
                });
            }
            // Залп корабля — тоже урон отряда.
            if screen.stats.broadside > 0 {
                p.spawn((
                    Node {
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        padding: UiRect::top(px(6)),
                        border: UiRect::top(px(1)),
                        ..default()
                    },
                    BorderColor::all(BRASS.with_alpha(0.3)),
                ))
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: px(64),
                            height: px(48),
                            ..default()
                        },
                        ImageNode::new(assets.load("ui/nav_ship.png")),
                    ));
                    row.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_child(style::heading(
                        fonts,
                        short(screen.stats.broadside),
                        18.0,
                        PARCHMENT,
                    ));
                    row.spawn(Node {
                        flex_grow: 2.0,
                        flex_basis: px(0),
                        ..default()
                    });
                });
            }
        });
    });
    overlay.observe(
        |_: On<PointerClick>,
         mut commands: Commands,
         overlays: Query<Entity, With<StatsOverlay>>| {
            for o in &overlays {
                commands.entity(o).despawn();
            }
        },
    );
}
