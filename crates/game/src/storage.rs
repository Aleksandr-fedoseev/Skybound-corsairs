//! Склад: сундуки, всё снаряжение и все ресурсы в одном месте (решение #126).
//!
//! Открывается кнопкой слева на главной (под Верфью); красная точка — есть неоткрытые сундуки.
//! Вкладки: «Сундуки» — открыть по одному или все сразу, что выпало — карточками сверху;
//! «Снаряжение» — склад предметов (кто носит, усиление), разбор лишнего;
//! «Ресурсы» — всё, что не помещается в верхнюю полосу.

use battle_core::Rng;
use bevy::prelude::*;
use game_data::GameData;

use crate::audio::Sfx;
use crate::chests::{Chest, ChestData, Opened};
use crate::gear::{Gear, GearData, Item};
use crate::menu::{MUTED, MenuRebuild, PARCHMENT, Profile, RED_DOT, Toast, pressable, text};
use crate::save::now;
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

/// Открыт ли Склад и какая вкладка.
#[derive(Resource, Default)]
pub struct StorageOpen(pub Option<Tab>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Chests,
    Gear,
    Resources,
}

/// Порядок сундуков на Складе: от частых к редким.
const ORDER: [Chest; 7] = [
    Chest::Voyage,
    Chest::Contracts,
    Chest::Expedition,
    Chest::Abyss,
    Chest::Ruins,
    Chest::Arena,
    Chest::Event,
];

/// Иконки слотов снаряжения по порядку из `data/gear.json`.
pub const SLOT_ICONS: [&str; 4] = ["gear_weapon", "gear_coat", "gear_boots", "gear_charm"];

/// Сколько выпавших предметов показать над сундуками (два ряда).
const OPENED_SHOWN: usize = 10;

/// Сколько предметов видно на вкладке «Снаряжение» (5 в ряд).
const GEAR_SHOWN: usize = 30;

pub fn plugin(app: &mut App) {
    app.init_resource::<StorageOpen>();
    #[cfg(feature = "dev")]
    app.add_systems(Update, dev_chests_key.run_if(in_state(crate::Screen::Menu)));
}

/// C — по 3 сундука каждого вида (для проверки Склада).
#[cfg(feature = "dev")]
fn dev_chests_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
) {
    if keys.just_pressed(KeyCode::KeyC) {
        for kind in ORDER {
            crate::chests::ChestDrop::put(crate::chests::ChestDrop::new(kind, 3), &mut profile);
        }
        rebuild.0 = true;
    }
}

/// Цвет редкости: обычная, редкая, эпическая.
pub fn rarity_color(rarity: usize) -> Color {
    match rarity {
        0 => Color::srgb(0.42, 0.5, 0.4),
        1 => Color::srgb(0.25, 0.48, 0.85),
        _ => Color::srgb(0.62, 0.3, 0.85),
    }
}

/// Кнопка слева на главной, под Верфью.
pub fn button(root: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, chests: u32) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(220),
            left: px(10),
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
        c.spawn(style::icon(assets, "hold", 30.0));
        c.spawn(style::heading(fonts, "Склад", 13.0, PARCHMENT));
        if chests > 0 {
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
                chests.to_string(),
                12.0,
                Color::WHITE,
            ));
        }
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<StorageOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(Tab::Chests);
            rebuild.0 = true;
        },
    );
}

/// Всё, что нужно панели Склада.
pub struct StorageView<'a> {
    pub tab: Tab,
    pub chests: &'a ChestData,
    pub opened: &'a Opened,
    pub gear_data: &'a GearData,
    pub gear: &'a Gear,
    pub profile: &'a Profile,
    pub data: &'a GameData,
}

/// Панель Склада поверх главной.
pub fn panel(root: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, v: StorageView) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(66),
            left: px(12),
            right: px(12),
            padding: UiRect::axes(px(14), px(14)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        Skin(Look::Tile),
        GlobalZIndex(12),
    ))
    .with_children(|p| {
        p.spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            margin: UiRect::bottom(px(4)),
            ..default()
        })
        .with_children(|row| {
            let chests: u32 = v.profile.chests.values().sum();
            tab_button(row, fonts, Tab::Chests, v.tab, "Сундуки", chests);
            tab_button(row, fonts, Tab::Gear, v.tab, "Снаряжение", 0);
            tab_button(row, fonts, Tab::Resources, v.tab, "Ресурсы", 0);
            row.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            close_button(row, fonts);
        });
        match v.tab {
            Tab::Chests => chests_tab(p, assets, fonts, &v),
            Tab::Gear => gear_tab(p, assets, fonts, &v),
            Tab::Resources => resources_tab(p, assets, fonts, v.profile),
        }
    });
}

fn tab_button(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    tab: Tab,
    on: Tab,
    label: &str,
    badge: u32,
) {
    let mut b = row.spawn((
        Node {
            height: px(40),
            padding: UiRect::horizontal(px(12)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if tab == on { Look::TabOn } else { Look::TabOff }),
    ));
    b.with_children(|c| {
        c.spawn(style::heading(fonts, label, 15.0, PARCHMENT));
        if badge > 0 {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-6),
                    right: px(-6),
                    width: px(12),
                    height: px(12),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(RED_DOT),
                Pickable::IGNORE,
            ));
        }
    });
    pressable(&mut b);
    b.observe(
        move |_: On<PointerClick>,
              mut open: ResMut<StorageOpen>,
              mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(tab);
            rebuild.0 = true;
        },
    );
}

fn close_button(row: &mut ChildSpawnerCommands, fonts: &Fonts) {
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
    close.observe(
        |_: On<PointerClick>,
         mut open: ResMut<StorageOpen>,
         mut opened: ResMut<Opened>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = None;
            *opened = Opened::default();
            rebuild.0 = true;
        },
    );
}

/// Сундуки: что выпало (если только что открывали), потом все виды — какие есть и откуда берутся.
fn chests_tab(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, v: &StorageView) {
    if !v.opened.items.is_empty() || !v.opened.bonus.is_empty() {
        p.spawn((
            Node {
                padding: UiRect::axes(px(10), px(8)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.95, 0.76, 0.31, 0.16)),
        ))
        .with_children(|card| {
            card.spawn(style::heading(fonts, "Из сундука", 15.0, PARCHMENT));
            card.spawn(Node {
                column_gap: px(6),
                row_gap: px(6),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|row| {
                for id in v.opened.items.iter().take(OPENED_SHOWN) {
                    if let Some(item) = v.gear.item(*id) {
                        item_card(row, assets, fonts, v, item);
                    }
                }
            });
            if v.opened.items.len() > OPENED_SHOWN {
                card.spawn(text(
                    fonts,
                    format!(
                        "и ещё {} — во вкладке «Снаряжение»",
                        v.opened.items.len() - OPENED_SHOWN
                    ),
                    false,
                    12.0,
                    MUTED,
                ));
            }
            if !v.opened.bonus.is_empty() {
                style::costs(card, assets, fonts, &v.opened.bonus, 14.0, Color::WHITE);
            }
        });
    }
    for kind in ORDER {
        let have = v.profile.chests.get(&kind).copied().unwrap_or(0);
        chest_row(p, assets, fonts, v.chests, kind, have);
    }
}

fn chest_row(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ChestData,
    kind: Chest,
    have: u32,
) {
    let def = data.def(kind);
    let epic: u32 = def.rarity.iter().skip(2).sum();
    let total: u32 = def.rarity.iter().sum::<u32>().max(1);
    p.spawn((
        Node {
            height: px(64),
            padding: UiRect::horizontal(px(8)),
            column_gap: px(10),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(if have > 0 {
            Color::srgba(1.0, 1.0, 1.0, 0.08)
        } else {
            Color::srgba(0.0, 0.0, 0.0, 0.2)
        }),
    ))
    .with_children(|row| {
        row.spawn((
            Node {
                width: px(56),
                height: px(56),
                flex_shrink: 0.0,
                ..default()
            },
            ImageNode {
                image: assets.load(format!("ui/icon_{}.png", kind.icon())),
                color: if have > 0 {
                    Color::WHITE
                } else {
                    Color::srgba(0.5, 0.5, 0.55, 0.6)
                },
                ..default()
            },
            Pickable::IGNORE,
        ));
        row.spawn(Node {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            flex_direction: FlexDirection::Column,
            row_gap: px(1),
            ..default()
        })
        .with_children(|c| {
            c.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|line| {
                line.spawn(style::heading(
                    fonts,
                    def.name.clone(),
                    15.0,
                    if have > 0 { PARCHMENT } else { MUTED },
                ));
                if have > 0 {
                    line.spawn(style::heading(
                        fonts,
                        format!("×{have}"),
                        16.0,
                        Color::srgb(1.0, 0.85, 0.5),
                    ));
                }
            });
            c.spawn(text(fonts, def.from.clone(), false, 11.0, MUTED));
            // Что внутри: предметы снаряжения и шанс эпического.
            c.spawn(Node {
                column_gap: px(4),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|line| {
                line.spawn(style::icon(assets, "gear_weapon", 16.0));
                line.spawn(text(fonts, format!("×{}", def.gear), true, 11.0, PARCHMENT));
                line.spawn((
                    Node {
                        margin: UiRect::left(px(6)),
                        width: px(10),
                        height: px(10),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rarity_color(2)),
                ));
                line.spawn(text(
                    fonts,
                    format!("{}%", epic * 100 / total),
                    true,
                    11.0,
                    PARCHMENT,
                ));
            });
        });
        if have > 1 {
            open_button(row, fonts, "Все", kind, have, Look::Dark);
        }
        if have > 0 {
            open_button(row, fonts, "Открыть", kind, 1, Look::Go);
        }
    });
}

fn open_button(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
    kind: Chest,
    count: u32,
    look: Look,
) {
    let mut b = row.spawn((
        Node {
            height: px(40),
            padding: UiRect::horizontal(px(12)),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(look),
    ));
    b.with_child(style::heading(fonts, label, 14.0, Color::WHITE));
    pressable(&mut b);
    b.observe(move |_: On<PointerClick>, mut commands: Commands| {
        commands.run_system_cached_with(open_chests, (kind, count));
    });
}

#[allow(clippy::too_many_arguments)]
fn open_chests(
    In((kind, count)): In<(Chest, u32)>,
    data: Res<ChestData>,
    gear_data: Res<GearData>,
    mut gear: ResMut<Gear>,
    mut profile: ResMut<Profile>,
    mut opened: ResMut<Opened>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let mut rng = Rng::new(now() ^ ((gear.next_id as u64) << 20) ^ kind as u64);
    let n = crate::chests::open(
        kind,
        count,
        &data,
        &gear_data,
        &mut gear,
        &mut profile,
        &mut rng,
        &mut opened,
    );
    if n == 0 {
        return;
    }
    let epic = opened
        .items
        .iter()
        .filter_map(|id| gear.item(*id))
        .any(|i| i.rarity >= 2);
    sfx.write(Sfx(if epic { "ssr" } else { "coin" }));
    rebuild.0 = true;
}

/// Карточка предмета: иконка слота на цвете редкости, усиление, кто носит.
fn item_card(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    v: &StorageView,
    item: &Item,
) {
    let wearer = v.gear.wearer(item.id).map(str::to_string);
    let line = describe(v, item, wearer.as_deref());
    let mut card = row.spawn((
        Node {
            width: px(86),
            height: px(86),
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(12)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(rarity_color(item.rarity).with_alpha(0.45)),
        BorderColor::all(rarity_color(item.rarity)),
    ));
    card.with_children(|c| {
        c.spawn(style::icon(
            assets,
            SLOT_ICONS[item.slot.min(SLOT_ICONS.len() - 1)],
            58.0,
        ));
        // Основная характеристика внизу.
        let s = v.gear_data.stats(item);
        let main = match v.gear_data.slots[item.slot].main.as_str() {
            "atk" => ("atk", s.atk),
            "hp" => ("hp", s.max_hp),
            "def" => ("def", s.def),
            _ => ("spd", s.spd),
        };
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(1),
                left: px(3),
                column_gap: px(2),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|l| {
            l.spawn((
                Node {
                    width: px(16),
                    height: px(16),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/stat_{}.png", main.0))),
            ));
            l.spawn(text(fonts, main.1.to_string(), true, 12.0, Color::WHITE));
        });
        if item.level > 0 {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(1),
                    left: px(4),
                    ..default()
                },
                text(fonts, format!("+{}", item.level), true, 13.0, Color::WHITE),
            ));
        }
        if let Some(hero) = &wearer {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-4),
                    right: px(-4),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_child(style::medallion(assets, hero, 30.0, false));
        }
    });
    pressable(&mut card);
    card.observe(move |_: On<PointerClick>, mut toast: ResMut<Toast>| {
        toast.show(&line);
    });
}

/// «Оружие · Редкая · атака +18 · …» и кто носит — для подсказки по тапу.
fn describe(v: &StorageView, item: &Item, wearer: Option<&str>) -> String {
    let mut line = format!(
        "{} · {}",
        v.gear_data.slots[item.slot].name,
        v.gear_data.describe(item)
    );
    match wearer.and_then(|id| v.data.hero(id)) {
        Some(hero) => line.push_str(&format!(" · носит {}", hero.name)),
        None => line.push_str(" · свободен"),
    }
    line
}

/// Снаряжение: всё со склада карточками (сначала редкое), разбор лишнего.
fn gear_tab(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, v: &StorageView) {
    let worn = v
        .gear
        .items
        .iter()
        .filter(|i| v.gear.wearer(i.id).is_some())
        .count();
    p.spawn(Node {
        column_gap: px(10),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn(style::heading(
            fonts,
            format!("Предметов {} · надето {worn}", v.gear.items.len()),
            15.0,
            PARCHMENT,
        ));
        row.spawn(Node {
            flex_grow: 1.0,
            ..default()
        });
        style::costs(
            row,
            assets,
            fonts,
            &[("details", v.profile.details)],
            13.0,
            PARCHMENT,
        );
        let mut b = row.spawn((
            Node {
                height: px(36),
                padding: UiRect::horizontal(px(10)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(Look::Dark),
        ));
        b.with_child(style::heading(
            fonts,
            "Разобрать лишнее",
            13.0,
            Color::WHITE,
        ));
        pressable(&mut b);
        b.observe(|_: On<PointerClick>, mut commands: Commands| {
            commands.run_system_cached(dismantle);
        });
    });
    if v.gear.items.is_empty() {
        p.spawn(text(
            fonts,
            "Склад пуст. Снаряжение выпадает из сундуков и создаётся в Мастерской на корабле",
            false,
            13.0,
            MUTED,
        ));
        return;
    }
    let mut items: Vec<&Item> = v.gear.items.iter().collect();
    items.sort_by_key(|i| {
        (
            std::cmp::Reverse(i.rarity),
            std::cmp::Reverse(i.level),
            i.slot,
        )
    });
    p.spawn(Node {
        column_gap: px(8),
        row_gap: px(8),
        flex_wrap: FlexWrap::Wrap,
        ..default()
    })
    .with_children(|grid| {
        for item in items.iter().take(GEAR_SHOWN) {
            item_card(grid, assets, fonts, v, item);
        }
    });
    if items.len() > GEAR_SHOWN {
        p.spawn(text(
            fonts,
            format!(
                "и ещё {} — разберите лишнее, чтобы освободить место",
                items.len() - GEAR_SHOWN
            ),
            false,
            12.0,
            MUTED,
        ));
    }
    p.spawn(text(
        fonts,
        "Надеть — в Экипаже, вкладка «Снаряжение» у героя",
        false,
        12.0,
        MUTED,
    ));
}

fn dismantle(
    data: Res<GearData>,
    mut gear: ResMut<Gear>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (details, count) = gear.dismantle_spare(&data);
    if count == 0 {
        toast.show("Разбирать нечего: всё снаряжение надето");
        return;
    }
    profile.details += details;
    toast.show(&format!(
        "Разобрано предметов: {count} · +{details} деталей"
    ));
    sfx.write(Sfx("hammer"));
    rebuild.0 = true;
}

/// Ресурсы: плитки с иконкой, числом и названием.
fn resources_tab(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    profile: &Profile,
) {
    let all = [
        ("silver", "Серебро", profile.silver),
        ("planks", "Доски", profile.planks),
        ("ether", "Эфир", profile.ether),
        ("doubloons", "Дублоны", profile.doubloons),
        ("journals", "Журналы", profile.journals),
        ("charts", "Лоции", profile.charts),
        ("details", "Детали", profile.details),
        ("figureheads", "Носовые фигуры", profile.figureheads),
        ("storm_cores", "Буревые ядра", profile.storm_cores),
        ("supplies", "Припасы", profile.supplies),
    ];
    p.spawn(Node {
        column_gap: px(8),
        row_gap: px(8),
        flex_wrap: FlexWrap::Wrap,
        ..default()
    })
    .with_children(|grid| {
        for (icon, name, n) in all {
            grid.spawn((
                Node {
                    width: px(152),
                    height: px(64),
                    padding: UiRect::horizontal(px(8)),
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)),
            ))
            .with_children(|tile| {
                tile.spawn(style::icon(assets, icon, 42.0));
                tile.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(style::heading(
                        fonts,
                        style::compact(n),
                        18.0,
                        Color::srgb(1.0, 0.85, 0.5),
                    ));
                    c.spawn(text(fonts, name, false, 11.0, MUTED));
                });
            });
        }
    });
}
