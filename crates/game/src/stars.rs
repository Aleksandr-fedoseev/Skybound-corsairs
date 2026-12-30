//! Звёзды этапов (решения #155, #156): у каждого этапа три цели (`goals` в `data/stages.json`) —
//! победа и две особые: без павших, до хода N, стихия, без класса, мало героев, построение, герой
//! в отряде. Цели на состав видно до боя — они подталкивают менять отряд и качать разных героев.
//! Звёзды копятся, лучший результат остаётся; звёзды главы открывают её сундуки (`data/stars.json`).

use battle_core::{Battle, Side};
use bevy::prelude::*;
use game_data::{GameData, Goal, HeroDef};
use serde::Deserialize;

use crate::Screen;
use crate::events::Bundle as Reward;
use crate::menu::{GOLD, PARCHMENT, Profile, Progress, pressable, text};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

const GOOD: Color = Color::srgb(0.45, 0.85, 0.45);
const BAD: Color = Color::srgb(0.95, 0.4, 0.35);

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

/// Отряд для проверки целей: герои и сколько их во фронте.
pub struct Squad<'a> {
    pub heroes: Vec<&'a HeroDef>,
    pub front: usize,
}

impl<'a> Squad<'a> {
    pub fn new(data: &'a GameData, ids: &[String], front: usize) -> Self {
        Self {
            heroes: ids.iter().filter_map(|id| data.hero(id)).collect(),
            front,
        }
    }
}

/// Цель на состав: выполнена ли этим отрядом. `None` — цель проверяет сам бой.
pub fn fits(goal: &Goal, squad: &Squad) -> Option<bool> {
    let h = &squad.heroes;
    match goal {
        Goal::Element { element, n } => {
            Some(h.iter().filter(|x| x.element == *element).count() as u32 >= *n)
        }
        Goal::Without { class } => Some(h.iter().all(|x| x.class != *class)),
        Goal::MaxHeroes { n } => Some(h.len() as u32 <= *n),
        Goal::Formation { front } => Some(squad.front.min(h.len()) == *front),
        Goal::Hero { id } => Some(h.iter().any(|x| x.id == *id)),
        Goal::Win | Goal::NoLosses | Goal::Turns { .. } => None,
    }
}

/// Какие цели выполнены этой победой: бит на цель, по порядку.
pub fn earned(goals: &[Goal], battle: &Battle, squad: &Squad) -> u8 {
    goals
        .iter()
        .enumerate()
        .filter(|(_, g)| match g {
            Goal::Win => true,
            Goal::NoLosses => battle
                .units()
                .iter()
                .filter(|u| u.side == Side::Ally)
                .all(|u| u.is_alive()),
            Goal::Turns { n } => battle.turn() <= *n,
            other => fits(other, squad).unwrap_or(false),
        })
        .fold(0, |mask, (i, _)| mask | 1 << i)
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

/// Цель словами — для окна целей.
pub fn describe(goal: &Goal, data: &GameData) -> String {
    match goal {
        Goal::Win => "Победа".into(),
        Goal::NoLosses => "Никто из героев не пал".into(),
        Goal::Turns { n } => format!("Победа до хода {n} — число в кристалле боя"),
        Goal::Element { element, n } => format!(
            "Героев стихии «{}» в отряде — не меньше {n}",
            crate::crew::element_label(*element)
        ),
        Goal::Without { class } => format!("Без героев класса «{}»", class.label()),
        Goal::MaxHeroes { n } => format!("В отряде не больше {n} героев"),
        Goal::Formation { front } => {
            let name = crate::crew::SHAPES
                .iter()
                .find(|(f, _, _)| f == front)
                .map_or("", |(_, name, _)| name);
            format!("Построение «{name}»")
        }
        Goal::Hero { id } => format!(
            "{} в отряде",
            data.hero(id).map_or(id.as_str(), |h| h.name.as_str())
        ),
    }
}

fn image(assets: &AssetServer, path: String, size: f32) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(assets.load(path)),
        Pickable::IGNORE,
    )
}

fn star(assets: &AssetServer, lit: bool, size: f32) -> impl Bundle {
    image(
        assets,
        if lit {
            "ui/star.png"
        } else {
            "ui/star_empty.png"
        }
        .into(),
        size,
    )
}

/// Значок цели в едином витражном стиле (navy-glass плитка с цветом статуса и чистым символом).
#[allow(clippy::too_many_arguments)]
fn goal_icon(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    goal: &Goal,
    size: f32,
    numbered: bool,
    fit: Option<bool>,
    lit: bool,
) {
    let (bg, border) = match fit {
        Some(true) => (
            Color::srgba(0.08, 0.28, 0.16, 0.90),
            Color::srgb(0.32, 0.84, 0.48),
        ),
        Some(false) => (
            Color::srgba(0.34, 0.10, 0.12, 0.90),
            Color::srgb(0.92, 0.36, 0.34),
        ),
        None if lit => (
            Color::srgba(0.28, 0.20, 0.06, 0.90),
            style::GLASS_GOLD,
        ),
        None => (style::GLASS_SUB, style::GLASS_BORDER),
    };

    let (path, label): (Option<String>, Option<String>) = match goal {
        Goal::Win => (Some("ui/goal_win.png".into()), None),
        Goal::NoLosses => (Some("ui/goal_alive.png".into()), None),
        Goal::Turns { n } => (Some("ui/goal_turns.png".into()), Some(n.to_string())),
        Goal::Element { element, n } => (
            Some(format!("ui/element_{}.png", crate::crew::element_id(*element))),
            Some(n.to_string()),
        ),
        Goal::Without { class } => (Some(format!("ui/class_{}.png", class.id())), None),
        Goal::MaxHeroes { n } => (Some("ui/goal_squad.png".into()), Some(n.to_string())),
        Goal::Formation { .. } => (None, None),
        Goal::Hero { id } => (Some(format!("ui/hero_{id}.png")), None),
    };

    parent
        .spawn((
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(if fit.is_some() || lit { 2.0 } else { 1.5 })),
                border_radius: BorderRadius::all(px((size * 0.22).clamp(8.0, 12.0))),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            if let Goal::Formation { front } = goal {
                crate::crew::shape_dots(c, *front);
            } else if let Some(path) = path {
                let inner = match goal {
                    Goal::Hero { .. } => size * 0.80,
                    _ => size * 0.72,
                };
                c.spawn(image(assets, path, inner));
                if let Goal::Without { .. } = goal {
                    c.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(size * 0.76),
                            height: px(size * 0.76),
                            ..default()
                        },
                        ImageNode::new(assets.load("ui/goal_no.png")),
                        Pickable::IGNORE,
                    ));
                }
            }
            // Число — компактной капсулой в верхнем левом углу, чтобы не сталкиваться со звездой внизу справа.
            if let Some(label) = label.filter(|_| numbered) {
                c.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-5),
                        top: px(-5),
                        min_width: px(20),
                        height: px(18),
                        padding: UiRect::horizontal(px(4)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.10, 0.18, 0.96)),
                    BorderColor::all(border),
                    Pickable::IGNORE,
                ))
                .with_child(style::heading(
                    fonts,
                    label,
                    (size * 0.26).clamp(11.0, 13.0),
                    Color::WHITE,
                ));
            }
        });
}

/// Цели этапа в ряд: витражная плитка цели и звезда в нижнем правом углу.
pub fn goal_row(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    goals: &[Goal],
    (have, fresh): (u8, u8),
    fit: Option<&Squad>,
    size: f32,
) {
    parent
        .spawn(Node {
            column_gap: px((size * 0.26).max(10.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|row| {
            for (i, goal) in goals.iter().enumerate() {
                let lit = have & (1 << i) != 0;
                let state = fit.and_then(|s| fits(goal, s));
                row.spawn((Node::default(), Pickable::IGNORE))
                    .with_children(|cell| {
                        goal_icon(cell, assets, fonts, goal, size, true, state, lit);
                        let star_sz = size * if fresh & (1 << i) != 0 { 0.48 } else { 0.38 };
                        cell.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                right: px(-6),
                                bottom: px(-5),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_child(star(assets, lit, star_sz));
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
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for i in 0..3 {
                row.spawn(star(assets, have & (1 << i) != 0, 16.0));
            }
        });
}

#[derive(Component)]
struct GoalsOverlay;

/// Окно целей этапа: каждая цель — значок, словами, подходит ли нынешний отряд, взята ли звезда.
/// Внизу — «Отряд»: сразу в расстановку, поменять состав и построение.
#[allow(clippy::too_many_arguments)]
pub fn open_goals(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    goals: &[Goal],
    have: u8,
    squad: &Squad,
    screen: Screen,
) {
    let mut overlay = commands.spawn((
        GoalsOverlay,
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
        |_: On<PointerClick>, mut commands: Commands, all: Query<Entity, With<GoalsOverlay>>| {
            for o in &all {
                commands.entity(o).despawn();
            }
        },
    );
    overlay.with_children(|o| {
        let mut panel = o.spawn((
            Node {
                width: px(470),
                padding: UiRect::all(px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            Skin(Look::Tile),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
            p.spawn(style::heading(fonts, "Цели этапа", 20.0, style::GLASS_GOLD));
            for (i, goal) in goals.iter().enumerate() {
                let lit = have & (1 << i) != 0;
                let state = fits(goal, squad);
                p.spawn((
                    Node {
                        padding: UiRect::axes(px(10), px(8)),
                        column_gap: px(12),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(match state {
                        Some(true) => Color::srgba(0.32, 0.84, 0.48, 0.55),
                        Some(false) => Color::srgba(0.92, 0.36, 0.34, 0.55),
                        None if lit => style::GLASS_BORDER,
                        None => style::GLASS_BORDER_SOFT,
                    }),
                ))
                .with_children(|row| {
                    // Число уже в тексте рядом — на значке его нет.
                    goal_icon(row, assets, fonts, goal, 48.0, false, state, lit);
                    let color = match state {
                        Some(true) => GOOD,
                        Some(false) => BAD,
                        None => PARCHMENT,
                    };
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            ..default()
                        },
                        text(fonts, describe(goal, data), false, 15.5, color),
                    ));
                    row.spawn(star(assets, lit, 26.0));
                });
            }
            let mut team = p.spawn((
                Node {
                    height: px(50),
                    margin: UiRect::top(px(4)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Go),
            ));
            team.with_child(style::heading(fonts, "Расстановка", 20.0, Color::WHITE));
            pressable(&mut team);
            team.observe(
                |_: On<PointerClick>,
                 mut selected: ResMut<crate::crew::Selected>,
                 mut formation: ResMut<crate::crew::Formation>,
                 mut next: ResMut<NextState<Screen>>| {
                    selected.0 = None;
                    formation.open_now();
                    next.set(Screen::Crew);
                },
            );
        });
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
            style::UiPopIn::modal(),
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
            // Открыть можно, только когда звёзд хватает; иначе окно лишь показывает, что внутри.
            if opened || !ready {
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
                Skin(Look::Go),
            ));
            go.with_child(style::heading(fonts, "Открыть", 20.0, Color::WHITE));
            pressable(&mut go);
            style::hover_lift(&mut go);
            go.observe(
                move |_: On<PointerClick>,
                      mut commands: Commands,
                      mut progress: ResMut<Progress>,
                      mut profile: ResMut<Profile>,
                      mut dirty: ResMut<crate::map::MapDirty>,
                      mut reveal: ResMut<crate::chest_reveal::ChestReveal>,
                      all: Query<Entity, With<ChestOverlay>>| {
                    if progress.star_chests.contains(&key) {
                        return;
                    }
                    progress.star_chests.push(key.clone());
                    chest.reward.put(&mut profile);
                    reveal.start_rewards(
                        crate::chests::Chest::Voyage,
                        format!("Сундук главы ({} звёзд)", chest.stars),
                        chest.reward.items(),
                    );
                    dirty.0 = true;
                    for o in &all {
                        commands.entity(o).despawn();
                    }
                },
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use battle_core::{Outcome, Ship};

    #[test]
    fn strong_team_takes_all_three_stars() {
        let data = GameData::bundled().unwrap();
        let stage = &data.stages[0];
        let ids: Vec<String> = ["borg", "ren", "kaya", "mei"].map(String::from).to_vec();
        let team = ids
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
        let squad = Squad::new(&data, &ids, 2);
        assert_eq!(count(earned(&stage.goals, &b, &squad)), 3);
    }

    #[test]
    fn team_goals_check_the_squad() {
        let data = GameData::bundled().unwrap();
        let ids: Vec<String> = ["borg", "ren", "kaya"].map(String::from).to_vec();
        let squad = Squad::new(&data, &ids, 3);
        let yes = |g: Goal| fits(&g, &squad);
        assert_eq!(yes(Goal::MaxHeroes { n: 3 }), Some(true));
        assert_eq!(
            yes(Goal::Without {
                class: game_data::HeroClass::Support
            }),
            Some(true)
        );
        assert_eq!(
            yes(Goal::Without {
                class: game_data::HeroClass::Tank
            }),
            Some(false)
        );
        assert_eq!(yes(Goal::Formation { front: 3 }), Some(true));
        assert_eq!(yes(Goal::Hero { id: "mei".into() }), Some(false));
        assert_eq!(yes(Goal::NoLosses), None);
    }

    /// Каждая цель этапа выполнима теми героями, что есть к этому этапу: стартовые и пришедшие за
    /// прошлые главы.
    #[test]
    fn stage_goals_are_reachable_in_time() {
        let data = GameData::bundled().unwrap();
        let crew = crate::crew::CrewData::bundled();
        for stage in &data.stages {
            let chapter: u32 = stage.id.split('-').next().unwrap().parse().unwrap();
            let have: Vec<&HeroDef> = data
                .heroes
                .iter()
                .filter(|h| {
                    crew.start_team.contains(&h.id)
                        || crew.arrivals.get(&h.id).is_some_and(|c| *c < chapter)
                })
                .collect();
            assert_eq!(stage.goals.len(), 3, "{}", stage.id);
            for goal in &stage.goals {
                let ok = match goal {
                    Goal::Element { element, n } => {
                        have.iter().filter(|h| h.element == *element).count() as u32 >= *n
                    }
                    Goal::Hero { id } => have.iter().any(|h| h.id == *id),
                    _ => true,
                };
                assert!(ok, "{}: {goal:?}", stage.id);
            }
        }
    }
}
