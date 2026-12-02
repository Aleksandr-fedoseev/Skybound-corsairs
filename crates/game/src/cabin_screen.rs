//! Экран кают (решения #152, #154): каюты картинками поверх любого экрана. В каюте — два
//! медальона боевых товарищей, звенья сработанности с полоской до следующего, отклик на ульту
//! (энергия и удар вместе; горит, когда оба в отряде), «поговорить» и «выселить». Пустое место — тап, и внизу герои без каюты; закрытые
//! каюты — замок и уровень отсека, который их откроет.

use bevy::prelude::*;

use crate::Screen;
use crate::battle_screen::BattleScreen;
use crate::cabins::{CabinData, Cabins, today};
use crate::crew::Roster;
use crate::menu::{BRASS, GOLD, MUTED, PARCHMENT, pressable, text};
use crate::ship::{Ship, ShipData};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);
const SLOT: f32 = 70.0;

/// Экран кают открыт; `pick` — каюта, куда селим, и первый уже выбранный сосед.
#[derive(Resource, Default)]
pub struct CabinScreen {
    pub open: bool,
    pick: Option<(usize, Option<String>)>,
}

impl CabinScreen {
    pub fn show(&mut self) {
        *self = Self {
            open: true,
            pick: None,
        };
    }
}

#[derive(Component)]
struct CabinOverlay;

pub fn plugin(app: &mut App) {
    app.init_resource::<CabinScreen>()
        .add_systems(Update, (close_on_screen_change, rebuild).chain());
}

/// Ушли с экрана — окно кают закрыто (его узлы уходят вместе с экраном).
fn close_on_screen_change(state: Res<State<Screen>>, mut view: ResMut<CabinScreen>) {
    if state.is_changed() && !state.is_added() && view.open {
        *view = CabinScreen::default();
    }
}

/// Что показано: если изменилось — собрать окно заново.
#[derive(PartialEq, Clone)]
struct Key {
    open: bool,
    pick: Option<(usize, Option<String>)>,
    pairs: Vec<(String, String, u32, u64)>,
    team: Vec<String>,
    owned: Vec<String>,
    total: u32,
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    view: Res<CabinScreen>,
    cabins: Res<Cabins>,
    data: Res<CabinData>,
    roster: Res<Roster>,
    ship: (Res<Ship>, Res<ShipData>),
    look: (Res<AssetServer>, Res<Fonts>, Res<BattleScreen>),
    state: Res<State<Screen>>,
    overlays: Query<Entity, With<CabinOverlay>>,
    mut shown: Local<Option<Key>>,
) {
    let (ship, ship_data) = ship;
    let (assets, fonts, screen) = look;
    let key = Key {
        open: view.open,
        pick: view.pick.clone(),
        pairs: cabins
            .pairs
            .iter()
            .map(|p| (p.a.clone(), p.b.clone(), p.points, p.talked_on))
            .collect(),
        team: roster.team.clone(),
        owned: roster.owned(),
        total: ship.cabins(&ship_data),
    };
    let empty = overlays.is_empty();
    if shown.as_ref() == Some(&key) && (empty != view.open) {
        return;
    }
    *shown = Some(key.clone());
    for o in &overlays {
        commands.entity(o).despawn();
    }
    if !view.open {
        return;
    }
    let max = Ship::cabins_max(&ship_data).max(key.total);
    let mut overlay = commands.spawn((
        CabinOverlay,
        DespawnOnExit(*state.get()),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        GlobalZIndex(30),
    ));
    // Тап мимо окна — закрыть.
    overlay.observe(|_: On<PointerClick>, mut view: ResMut<CabinScreen>| {
        *view = CabinScreen::default();
    });
    overlay.with_children(|o| {
        let mut panel = o.spawn((
            Node {
                width: px(510),
                padding: UiRect::axes(px(14), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            Skin(Look::Tile),
        ));
        // Клик по самому окну не закрывает его.
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
            header(p, &assets, &fonts, &data);
            for i in 0..max as usize {
                if i as u32 >= key.total {
                    locked_cabin(p, &assets, &fonts, i as u32, &ship_data);
                } else {
                    cabin(p, &assets, &fonts, &cabins, &data, &roster, &view, i);
                }
            }
            if view.pick.is_some() {
                picker(p, &assets, &fonts, &cabins, &roster, &screen, &view);
            }
        });
    });
}

/// Заголовок: «Каюты», как растёт близость (значками) и крестик.
fn header(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, data: &CabinData) {
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn(style::heading(fonts, "Каюты", 26.0, BRIGHT));
        // Сработанность растёт: победа вместе +1, разговор +3.
        row.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(5),
            ..default()
        })
        .with_children(|legend| {
            legend.spawn(image(assets, "ui/bond.png", 22.0));
            legend.spawn(image(assets, "ui/icon_chest_voyage.png", 26.0));
            legend.spawn(style::heading(
                fonts,
                format!("+{}", data.points_per_win),
                15.0,
                PARCHMENT,
            ));
            legend.spawn(image(assets, "ui/icon_talk.png", 26.0));
            legend.spawn(style::heading(
                fonts,
                format!("+{}", data.points_per_talk),
                15.0,
                PARCHMENT,
            ));
        });
        let mut close = row.spawn((
            Node {
                width: px(40),
                height: px(36),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(Look::Dark),
        ));
        close.with_child(style::heading(fonts, "×", 22.0, PARCHMENT));
        pressable(&mut close);
        close.observe(|_: On<PointerClick>, mut view: ResMut<CabinScreen>| {
            *view = CabinScreen::default();
        });
    });
}

fn image(assets: &AssetServer, path: &'static str, size: f32) -> impl Bundle {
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

/// Каюта-карточка: два места, звенья сработанности, отклик на ульту, разговор и выселение.
#[allow(clippy::too_many_arguments)]
fn cabin(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    cabins: &Cabins,
    data: &CabinData,
    roster: &Roster,
    view: &CabinScreen,
    i: usize,
) {
    let pair = cabins.pairs.get(i);
    let picking = view.pick.as_ref().filter(|(at, _)| *at == i);
    p.spawn((
        Node {
            align_items: AlignItems::Center,
            column_gap: px(10),
            padding: UiRect::axes(px(10), px(8)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
        BorderColor::all(if picking.is_some() {
            GOLD
        } else {
            BRASS.with_alpha(0.35)
        }),
    ))
    .with_children(|row| {
        match pair {
            Some(pair) => {
                let together = roster.team.contains(&pair.a) && roster.team.contains(&pair.b);
                slot(row, assets, fonts, Some(&pair.a), false, None);
                row.spawn(image(assets, "ui/bond.png", 26.0));
                slot(row, assets, fonts, Some(&pair.b), false, None);
                closeness(row, assets, fonts, data, pair.points, together);
                // Поговорить — раз в день; сегодня уже говорили — притушено.
                let fresh = pair.talked_on != today();
                let a = pair.a.clone();
                let mut talk = row.spawn((
                    Node {
                        width: px(52),
                        height: px(52),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(if fresh { Look::Go } else { Look::Off }),
                ));
                talk.with_child((
                    Node {
                        width: px(38),
                        height: px(38),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load("ui/icon_talk.png"),
                        color: Color::WHITE.with_alpha(if fresh { 1.0 } else { 0.4 }),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                pressable(&mut talk);
                talk.observe(
                    move |_: On<PointerClick>,
                          data: Res<CabinData>,
                          mut cabins: ResMut<Cabins>,
                          mut deeds: MessageWriter<crate::contracts::Deed>,
                          mut sfx: MessageWriter<crate::audio::Sfx>| {
                        if cabins.talk(&a, &data, today()) {
                            deeds.write(crate::contracts::Deed("talk"));
                            sfx.write(crate::audio::Sfx("coin"));
                        }
                    },
                );
                let a = pair.a.clone();
                let mut evict = row.spawn((
                    Node {
                        width: px(36),
                        height: px(36),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Dark),
                ));
                evict.with_child(style::heading(fonts, "×", 20.0, PARCHMENT));
                pressable(&mut evict);
                evict.observe(move |_: On<PointerClick>, mut cabins: ResMut<Cabins>| {
                    cabins.evict(&a);
                });
            }
            None => {
                // Пустая: два места; первое выбранное — уже с медальоном.
                let first = picking.and_then(|(_, f)| f.as_deref());
                slot(row, assets, fonts, first, picking.is_some(), Some(i));
                row.spawn((
                    Node {
                        width: px(26),
                        height: px(26),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load("ui/bond_empty.png"),
                        color: Color::WHITE.with_alpha(0.5),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                slot(row, assets, fonts, None, picking.is_some(), Some(i));
            }
        }
    });
}

/// Место в каюте: медальон или пустое кольцо с «+». Пустое — тап, выбрать соседа.
fn slot(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    hero: Option<&str>,
    lit: bool,
    pick_at: Option<usize>,
) {
    let mut s = row.spawn((
        Node {
            width: px(SLOT),
            height: px(SLOT),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
        BorderColor::all(if lit {
            GOLD
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.25)
        }),
    ));
    match hero {
        Some(id) => {
            s.with_child(style::medallion(assets, id, SLOT - 6.0, false));
        }
        None => {
            s.with_child(style::heading(
                fonts,
                "+",
                30.0,
                Color::srgba(1.0, 1.0, 1.0, 0.6),
            ));
        }
    }
    if let Some(i) = pick_at {
        pressable(&mut s);
        s.observe(move |_: On<PointerClick>, mut view: ResMut<CabinScreen>| {
            // Второй тап по выбранной каюте — отмена.
            view.pick = match &view.pick {
                Some((at, _)) if *at == i => None,
                _ => Some((i, None)),
            };
        });
    }
}

/// Звенья сработанности, полоска до следующего и отклик на ульту (яркий — оба в отряде).
fn closeness(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &CabinData,
    points: u32,
    together: bool,
) {
    let level = data.level(points);
    let progress = if level >= data.max_level {
        1.0
    } else {
        (points % data.points_per_level) as f32 / data.points_per_level as f32
    };
    row.spawn(Node {
        flex_grow: 1.0,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(4),
        ..default()
    })
    .with_children(|c| {
        c.spawn(Node {
            column_gap: px(1),
            ..default()
        })
        .with_children(|links| {
            for k in 0..data.max_level {
                links.spawn(image(
                    assets,
                    if k < level {
                        "ui/bond.png"
                    } else {
                        "ui/bond_empty.png"
                    },
                    18.0,
                ));
            }
        });
        c.spawn((
            Node {
                width: px(96),
                height: px(6),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
        ))
        .with_child((
            Node {
                width: percent(progress * 100.0),
                height: percent(100),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.9, 0.3, 0.35)),
        ));
        // Бонус к атаке: оба в отряде — горит, иначе притушен.
        c.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(4),
            ..default()
        })
        .with_children(|b| {
            // Отклик товарища на ульту: энергия ульты и удар вместе (доля атаки). Оба в
            // отряде — горит, иначе притушено.
            let (energy, power) = data.assist(points);
            let alpha = if together { 1.0 } else { 0.4 };
            let color = if together { GOLD } else { MUTED };
            for (icon, line) in [
                ("ui/icon_energy.png", format!("+{energy}")),
                (
                    "ui/status_empower.png",
                    format!("{}%", (power * 100.0).round()),
                ),
            ] {
                b.spawn((
                    Node {
                        width: px(22),
                        height: px(22),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(icon),
                        color: Color::WHITE.with_alpha(alpha),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                b.spawn(style::heading(fonts, line, 15.0, color));
            }
        });
    });
}

/// Закрытая каюта: замок и уровень отсека «Каюты», который её откроет.
fn locked_cabin(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    i: u32,
    ship_data: &ShipData,
) {
    p.spawn((
        Node {
            height: px(SLOT + 16.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: px(10),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.2)),
    ))
    .with_children(|row| {
        row.spawn(image(assets, "ui/icon_lock.png", 36.0));
        if let Some(level) = Ship::cabin_opens_at(ship_data, i) {
            row.spawn(text(fonts, format!("ур. {level}"), true, 16.0, MUTED));
        }
    });
}

/// Выбор соседа: герои без каюты медальонами. Первый тап — первое место, второй — заселить.
fn picker(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    cabins: &Cabins,
    roster: &Roster,
    screen: &BattleScreen,
    view: &CabinScreen,
) {
    let first = view.pick.as_ref().and_then(|(_, f)| f.clone());
    let free: Vec<&str> = screen
        .data
        .heroes
        .iter()
        .map(|h| h.id.as_str())
        .filter(|id| roster.owns(id) && cabins.pair_of(id).is_none())
        .filter(|id| first.as_deref() != Some(*id))
        .collect();
    p.spawn((
        Node {
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            column_gap: px(10),
            row_gap: px(8),
            padding: UiRect::all(px(8)),
            border: UiRect::top(px(1)),
            ..default()
        },
        BorderColor::all(GOLD.with_alpha(0.5)),
    ))
    .with_children(|grid| {
        if free.is_empty() {
            grid.spawn(text(fonts, "все герои уже в каютах", false, 14.0, MUTED));
        }
        for id in free {
            let hero = id.to_string();
            let mut cell = grid.spawn(Node {
                width: px(62),
                height: px(62),
                ..default()
            });
            cell.with_child(style::medallion(assets, id, 62.0, false));
            pressable(&mut cell);
            cell.observe(
                move |_: On<PointerClick>,
                      ship: (Res<Ship>, Res<ShipData>),
                      mut cabins: ResMut<Cabins>,
                      mut view: ResMut<CabinScreen>,
                      mut sfx: MessageWriter<crate::audio::Sfx>| {
                    let Some((at, first)) = view.pick.clone() else {
                        return;
                    };
                    match first {
                        None => view.pick = Some((at, Some(hero.clone()))),
                        Some(first) => {
                            let total = ship.0.cabins(&ship.1);
                            if cabins.settle(&first, &hero, total).is_ok() {
                                sfx.write(crate::audio::Sfx("done"));
                            }
                            view.pick = None;
                        }
                    }
                },
            );
        }
    });
}

/// Кнопка «Каюты» — в панели отсека на корабле и в карточке героя.
pub fn open_button(parent: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts) {
    let mut b = parent.spawn((
        Node {
            height: px(52),
            padding: UiRect::horizontal(px(16)),
            column_gap: px(8),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Go),
    ));
    b.with_children(|c| {
        c.spawn(image(assets, "ui/bond.png", 28.0));
        c.spawn(style::heading(fonts, "Каюты", 20.0, Color::WHITE));
    });
    pressable(&mut b);
    b.observe(|_: On<PointerClick>, mut view: ResMut<CabinScreen>| view.show());
}
