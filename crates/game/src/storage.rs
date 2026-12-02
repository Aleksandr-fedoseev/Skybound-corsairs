//! Склад — инвентарь (решение #126): сундуки, снаряжение, предметы и ресурсы.
//!
//! Открывается кнопкой слева на главной (под Верфью); красная цифра — неоткрытые сундуки.
//! Вкладки: «Сундуки» — только те, что есть, открытие показывает `chest_reveal.rs`;
//! «Снаряжение» — склад предметов (кто носит, усиление), разбор лишнего;
//! «Предметы» — вербовочные листы, журналы, лоции, носовые фигуры;
//! «Ресурсы» — то, чего нет в верхней полосе главной (там серебро, припасы, дублоны).

use battle_core::Rng;
use bevy::prelude::*;
use game_data::GameData;

use crate::audio::Sfx;
use crate::chest_reveal::ChestReveal;
use crate::chests::{Chest, ChestData};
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
    Items,
    Resources,
}

/// Выбранный сундук на вкладке «Сундуки».
#[derive(Resource, Default)]
pub struct StoragePick(pub Option<Chest>);

/// Порядок сундуков на Складе: от частых к редким.
pub(crate) const ORDER: [Chest; 7] = [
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

/// Сколько предметов видно на вкладке «Снаряжение» (5 в ряд).
const GEAR_SHOWN: usize = 30;

pub fn plugin(app: &mut App) {
    app.init_resource::<StorageOpen>()
        .init_resource::<StoragePick>();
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

/// Цвет редкости: обычная, редкая, эпическая, легендарная.
pub fn rarity_color(rarity: usize) -> Color {
    match rarity {
        0 => Color::srgb(0.42, 0.5, 0.4),
        1 => Color::srgb(0.25, 0.48, 0.85),
        2 => Color::srgb(0.62, 0.3, 0.85),
        _ => Color::srgb(0.95, 0.58, 0.12),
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
    pub pick: Option<Chest>,
    /// Вместимость Трюма: доски и эфир.
    pub cap: (u32, u32),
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
            tab_button(row, fonts, Tab::Items, v.tab, "Предметы", 0);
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
            Tab::Items => items_tab(p, assets, fonts, v.profile),
            Tab::Resources => resources_tab(p, assets, fonts, v.profile, v.cap),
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
            padding: UiRect::horizontal(px(9)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if tab == on { Look::TabOn } else { Look::TabOff }),
    ));
    b.with_children(|c| {
        c.spawn(style::heading(fonts, label, 14.0, PARCHMENT));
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
        |_: On<PointerClick>, mut open: ResMut<StorageOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = None;
            rebuild.0 = true;
        },
    );
}

/// Сундуки: сеткой только те, что есть; под сеткой — выбранный: что внутри и кнопки открытия.
fn chests_tab(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, v: &StorageView) {
    let owned: Vec<(Chest, u32)> = ORDER
        .into_iter()
        .filter_map(|k| v.profile.chests.get(&k).map(|n| (k, *n)))
        .filter(|(_, n)| *n > 0)
        .collect();
    if owned.is_empty() {
        p.spawn(text(
            fonts,
            "Сундуков нет — их дают новые этапы глав, активности, Арена и ивенты",
            false,
            13.0,
            MUTED,
        ));
        return;
    }
    let pick = v
        .pick
        .filter(|k| owned.iter().any(|(o, _)| o == k))
        .unwrap_or(owned[0].0);
    p.spawn(Node {
        column_gap: px(10),
        row_gap: px(10),
        flex_wrap: FlexWrap::Wrap,
        ..default()
    })
    .with_children(|grid| {
        for (kind, n) in &owned {
            chest_cell(grid, assets, fonts, *kind, *n, *kind == pick);
        }
    });
    let have = owned
        .iter()
        .find(|(k, _)| *k == pick)
        .map_or(0, |(_, n)| *n);
    chest_details(p, assets, fonts, v.chests, pick, have);
}

/// Клетка сундука: иконка и сколько их; выбранная — в золотой рамке.
fn chest_cell(
    grid: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    kind: Chest,
    n: u32,
    picked: bool,
) {
    let mut cell = grid.spawn((
        Node {
            width: px(108),
            height: px(108),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(
            0.0,
            0.0,
            0.0,
            if picked { 0.35 } else { 0.22 },
        )),
        BorderColor::all(if picked {
            Color::srgb(1.0, 0.82, 0.4)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.1)
        }),
    ));
    cell.with_children(|c| {
        c.spawn(style::icon(assets, kind.icon(), 88.0));
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(2),
                right: px(7),
                ..default()
            },
            style::heading(fonts, format!("×{n}"), 18.0, Color::WHITE),
        ));
    });
    pressable(&mut cell);
    cell.observe(
        move |_: On<PointerClick>,
              mut pick: ResMut<StoragePick>,
              mut rebuild: ResMut<MenuRebuild>| {
            pick.0 = Some(kind);
            rebuild.0 = true;
        },
    );
}

/// Выбранный сундук: имя, откуда, что внутри (снаряжение, шансы редкого, ресурсы) и кнопки.
fn chest_details(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ChestData,
    kind: Chest,
    have: u32,
) {
    let def = data.def(kind);
    let total: u32 = def.rarity.iter().sum::<u32>().max(1);
    p.spawn((
        Node {
            margin: UiRect::top(px(4)),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)),
    ))
    .with_children(|card| {
        card.spawn(style::heading(fonts, def.name.clone(), 19.0, PARCHMENT));
        card.spawn(text(fonts, def.from.clone(), false, 12.0, MUTED));
        // Внутри: предметы снаряжения, шанс эпического, ресурсы.
        card.spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|line| {
            line.spawn(style::icon(assets, "gear_weapon", 24.0));
            line.spawn(style::heading(
                fonts,
                format!("×{}", def.gear),
                15.0,
                PARCHMENT,
            ));
            // Шансы эпического и легендарного — точками цвета редкости.
            for (rarity, weight) in def.rarity.iter().enumerate().skip(2) {
                if *weight == 0 {
                    continue;
                }
                line.spawn((
                    Node {
                        margin: UiRect::left(px(8)),
                        width: px(12),
                        height: px(12),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(rarity_color(rarity)),
                ));
                line.spawn(style::heading(
                    fonts,
                    format!("{}%", weight * 100 / total),
                    15.0,
                    PARCHMENT,
                ));
            }
            line.spawn(Node {
                width: px(10),
                ..default()
            });
            style::costs(line, assets, fonts, &def.bonus.items(), 13.0, PARCHMENT);
        });
        card.spawn(Node {
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            open_button(row, fonts, "Открыть".into(), kind, 1, Look::Go);
            if have > 1 {
                open_button(
                    row,
                    fonts,
                    format!("Открыть все · {have}"),
                    kind,
                    have,
                    Look::Dark,
                );
            }
        });
    });
}

fn open_button(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: String,
    kind: Chest,
    count: u32,
    look: Look,
) {
    let mut b = row.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(50),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(look),
    ));
    b.with_child(style::heading(fonts, label, 17.0, Color::WHITE));
    pressable(&mut b);
    b.observe(move |_: On<PointerClick>, mut commands: Commands| {
        commands.run_system_cached_with(open_chests, (kind, count));
    });
}

/// Открыть сундуки и показать открытие (`chest_reveal.rs`).
pub fn open_chests(
    In((kind, count)): In<(Chest, u32)>,
    data: Res<ChestData>,
    gear_data: Res<GearData>,
    mut gear: ResMut<Gear>,
    mut profile: ResMut<Profile>,
    mut reveal: ResMut<ChestReveal>,
    mut rebuild: ResMut<MenuRebuild>,
) {
    let mut rng = Rng::new(now() ^ ((gear.next_id as u64) << 20) ^ kind as u64);
    let Some(opened) = crate::chests::open(
        kind,
        count,
        &data,
        &gear_data,
        &mut gear,
        &mut profile,
        &mut rng,
    ) else {
        return;
    };
    let items = opened
        .items
        .iter()
        .filter_map(|id| gear.item(*id).cloned())
        .collect();
    reveal.start(kind, opened.n, items, opened.bonus);
    rebuild.0 = true;
}

/// Основная характеристика предмета: имя иконки `ui/stat_<имя>.png` и значение.
pub fn main_stat(gear_data: &GearData, item: &Item) -> (&'static str, u32) {
    let s = gear_data.stats(item);
    match gear_data.slots[item.slot].main.as_str() {
        "atk" => ("atk", s.atk),
        "hp" => ("hp", s.max_hp),
        "def" => ("def", s.def),
        _ => ("spd", s.spd),
    }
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
        let main = main_stat(v.gear_data, item);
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

/// Предметы: только те, что есть, строкой — иконка, имя, на что идут, сколько.
fn items_tab(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, profile: &Profile) {
    let all = [
        (
            "letters",
            "Вербовочные листы",
            "Найм в Таверне вместо дублонов: лист — герой",
            profile.letters,
        ),
        (
            "journals",
            "Судовые журналы",
            "Опыт героям — уровень в Экипаже",
            profile.journals,
        ),
        ("charts", "Лоции", "Улучшение умений героев", profile.charts),
        (
            "figureheads",
            "Носовые фигуры",
            "Заменяют копии других героев при слиянии звёзд",
            profile.figureheads,
        ),
    ];
    let owned: Vec<_> = all.into_iter().filter(|r| r.3 > 0).collect();
    if owned.is_empty() {
        p.spawn(text(
            fonts,
            "Пусто — листы, журналы и лоции дают сундуки, этапы и активности",
            false,
            13.0,
            MUTED,
        ));
    }
    for (icon, name, what, n) in owned {
        thing_row(p, assets, fonts, icon, name, what, style::compact(n), false);
    }
}

/// Ресурсы, которых нет в верхней полосе главной; у досок и эфира — сколько вмещает Трюм.
fn resources_tab(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    profile: &Profile,
    (planks_cap, ether_cap): (u32, u32),
) {
    let of = |n: u32, cap: u32| {
        (
            format!("{} / {}", style::compact(n), style::compact(cap)),
            n >= cap,
        )
    };
    let all = [
        (
            "planks",
            "Доски",
            "Отсеки корабля",
            of(profile.planks, planks_cap),
        ),
        (
            "ether",
            "Эфир",
            "Отсеки корабля и Мастерская",
            of(profile.ether, ether_cap),
        ),
        (
            "details",
            "Детали",
            "Создание и усиление снаряжения",
            (style::compact(profile.details), false),
        ),
        (
            "storm_cores",
            "Буревые ядра",
            "Легендарное снаряжение в Мастерской",
            (style::compact(profile.storm_cores), false),
        ),
    ];
    // Трюм полон — число оранжевым, как было в верхней полосе.
    for (icon, name, what, (n, full)) in all {
        thing_row(p, assets, fonts, icon, name, what, n, full);
    }
}

#[allow(clippy::too_many_arguments)]
fn thing_row(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    icon: &str,
    name: &str,
    what: &str,
    n: String,
    full: bool,
) {
    p.spawn((
        Node {
            height: px(66),
            padding: UiRect::horizontal(px(10)),
            column_gap: px(12),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)),
    ))
    .with_children(|row| {
        row.spawn(style::icon(assets, icon, 50.0));
        row.spawn(Node {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            ..default()
        })
        .with_children(|c| {
            c.spawn(style::heading(fonts, name, 16.0, PARCHMENT));
            c.spawn(text(fonts, what, false, 12.0, MUTED));
        });
        let color = if full {
            Color::srgb(1.0, 0.55, 0.35)
        } else {
            Color::srgb(1.0, 0.85, 0.5)
        };
        row.spawn(style::heading(fonts, n, 21.0, color));
    });
}
