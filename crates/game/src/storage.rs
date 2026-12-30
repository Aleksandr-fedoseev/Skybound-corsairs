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

/// Панель Склада поверх главной (витражное окно с затемнением).
pub fn panel(root: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, v: StorageView) {
    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(12), px(12), px(66), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.56)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>,
         mut open: ResMut<StorageOpen>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = None;
            rebuild.0 = true;
        },
    );
    shade.with_children(|shade| {
        let mut panel = shade.spawn((
            Node {
                padding: UiRect::axes(px(14), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                ..default()
            },
            Skin(Look::Tile),
            style::UiPopIn::modal(),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(style::heading(fonts, "Склад", 20.0, style::GLASS_GOLD));
                    close_button(hdr, fonts);
                });
                p.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    let chests: u32 = v.profile.chests.values().sum();
                    tab_button(row, fonts, Tab::Chests, v.tab, "Сундуки", chests);
                    tab_button(row, fonts, Tab::Gear, v.tab, "Снаряжение", 0);
                    tab_button(row, fonts, Tab::Items, v.tab, "Предметы", 0);
                    tab_button(row, fonts, Tab::Resources, v.tab, "Ресурсы", 0);
                });
                match v.tab {
                    Tab::Chests => chests_tab(p, assets, fonts, &v),
                    Tab::Gear => gear_tab(p, assets, fonts, &v),
                    Tab::Items => items_tab(p, assets, fonts, v.profile),
                    Tab::Resources => resources_tab(p, assets, fonts, v.profile, v.cap),
                }
            });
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
    let active = tab == on;
    let mut b = row.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(38),
            padding: UiRect::horizontal(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if active { Look::TabOn } else { Look::TabOff }),
    ));
    b.with_children(|c| {
        c.spawn(style::heading(
            fonts,
            label,
            12.5,
            if active { Color::WHITE } else { PARCHMENT },
        ));
        if badge > 0 {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-5),
                    right: px(-4),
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
            width: px(36),
            height: px(34),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
    ));
    close.with_child(style::heading(fonts, "×", 20.0, PARCHMENT));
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

/// Клетка сундука на рисованной гача-карточке; выбранная — в золотом свечении.
fn chest_cell(
    grid: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    kind: Chest,
    n: u32,
    picked: bool,
) {
    let tier = if picked {
        style::CardTier::Legendary
    } else {
        match kind {
            Chest::Event | Chest::Abyss | Chest::Ruins => style::CardTier::Epic,
            _ => style::CardTier::Rare,
        }
    };
    let mut cell = grid.spawn((
        Node {
            width: px(108),
            height: px(124),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        ImageNode {
            image: assets.load(tier.file()),
            image_mode: NodeImageMode::Stretch,
            visual_box: VisualBox::BorderBox,
            ..default()
        },
        BoxShadow::new(
            if picked {
                style::GLASS_GOLD.with_alpha(0.70)
            } else {
                Color::srgba(0.0, 0.0, 0.0, 0.32)
            },
            px(0),
            px(2),
            px(if picked { 1 } else { 0 }),
            px(if picked { 12 } else { 6 }),
        ),
    ));
    cell.with_children(|c| {
        if picked {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(96),
                    height: px(96),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png"))
                    .with_color(style::GLASS_GOLD.with_alpha(0.55)),
                style::UiGlowPulse::new(0.4),
                Pickable::IGNORE,
            ));
        }
        let mut icon = c.spawn(style::icon(assets, kind.icon(), 82.0));
        if picked {
            icon.insert(style::UiFloat::new(0.0, 2.8));
        }
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(10),
                right: px(10),
                padding: UiRect::axes(px(6), px(1)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.08, 0.14, 0.90)),
            BorderColor::all(if picked {
                style::GLASS_GOLD
            } else {
                style::GLASS_BORDER_SOFT
            }),
            Pickable::IGNORE,
        ))
        .with_child(style::heading(fonts, format!("×{n}"), 13.5, Color::WHITE));
    });
    pressable(&mut cell);
    style::hover_lift(&mut cell);
    cell.observe(
        move |_: On<PointerClick>,
              mut pick: ResMut<StoragePick>,
              mut rebuild: ResMut<MenuRebuild>| {
            pick.0 = Some(kind);
            rebuild.0 = true;
        },
    );
}

/// Выбранный сундук: имя, источник, цветные шансы редкостей, бонусы и кнопки открытия.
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
    let rarity_names = ["Обычное", "Редкое", "Эпическое", "Легендарное"];
    p.spawn((
        Node {
            margin: UiRect::top(px(4)),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(9),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(style::GLASS_SUB),
        BorderColor::all(style::GLASS_BORDER),
    ))
    .with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn(style::heading(
                fonts,
                def.name.clone(),
                18.0,
                style::GLASS_GOLD,
            ));
            hdr.spawn((
                Node {
                    padding: UiRect::axes(px(8), px(3)),
                    column_gap: px(4),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.10, 0.18, 0.85)),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|g| {
                g.spawn(style::icon(assets, "gear_weapon", 20.0));
                g.spawn(style::heading(
                    fonts,
                    format!("×{}", def.gear),
                    13.5,
                    Color::WHITE,
                ));
            });
        });
        card.spawn(text(fonts, def.from.clone(), false, 12.0, style::TEXT_DIM));

        // Шансы редкостей наглядными цветными тегами.
        card.spawn(Node {
            column_gap: px(6),
            row_gap: px(5),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|odds| {
            for (rarity, weight) in def.rarity.iter().enumerate() {
                if *weight == 0 {
                    continue;
                }
                let rc = rarity_color(rarity);
                let pct = (*weight * 100 / total).max(1);
                let label = rarity_names.get(rarity).copied().unwrap_or("");
                style::tag(
                    odds,
                    fonts,
                    format!("{label} {pct}%"),
                    rc.with_alpha(0.20),
                    rc.with_alpha(0.75),
                    Color::WHITE,
                );
            }
        });

        // Гарантированные бонусные ресурсы.
        let bonus_items = def.bonus.items();
        if !bonus_items.is_empty() {
            card.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(5)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    align_self: AlignSelf::FlexStart,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.82)),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|row| {
                style::costs(row, assets, fonts, &bonus_items, 13.5, PARCHMENT);
            });
        }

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
                    "Открыть все".into(),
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
    style::hover_lift(&mut b);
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

/// Карточка предмета на рисованной гача-подложке редкости с иконкой слота, усилением и владельцем.
fn item_card(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    v: &StorageView,
    item: &Item,
) {
    let wearer = v.gear.wearer(item.id).map(str::to_string);
    let line = describe(v, item, wearer.as_deref());
    let tier = match item.rarity {
        0 => style::CardTier::Common,
        1 => style::CardTier::Rare,
        2 => style::CardTier::Epic,
        _ => style::CardTier::Legendary,
    };
    let mut card = row.spawn((
        Node {
            width: px(88),
            height: px(104),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode {
            image: assets.load(tier.file()),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
    ));
    card.with_children(|c| {
        c.spawn(style::icon(
            assets,
            SLOT_ICONS[item.slot.min(SLOT_ICONS.len() - 1)],
            56.0,
        ));
        // Основная характеристика в компактной нижней плашке.
        let main = main_stat(v.gear_data, item);
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(9),
                left: px(10),
                padding: UiRect::axes(px(4), px(1)),
                column_gap: px(2),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.85)),
            Pickable::IGNORE,
        ))
        .with_children(|l| {
            l.spawn((
                Node {
                    width: px(14),
                    height: px(14),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/stat_{}.png", main.0))),
            ));
            l.spawn(style::heading(fonts, main.1.to_string(), 11.5, Color::WHITE));
        });
        if item.level > 0 {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(5),
                    left: px(4),
                    padding: UiRect::axes(px(4), px(0)),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.85)),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(
                fonts,
                format!("+{}", item.level),
                11.0,
                style::GLASS_GOLD,
            ));
        }
        if let Some(set_id) = item.set.as_deref()
            && let Some(set) = v.gear_data.set_def(set_id)
        {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(22),
                    left: px(4),
                    padding: UiRect::axes(px(4), px(0)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(set.bevy_color().with_alpha(0.88)),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(
                fonts,
                set.name.chars().take(3).collect::<String>(),
                9.5,
                Color::srgb(0.05, 0.08, 0.14),
            ));
        }
        if let Some(hero) = &wearer {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(3),
                    right: px(3),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_child(style::medallion(assets, hero, 26.0, false));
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

/// Снаряжение: кнопка «Слить всё» (открывает предпросмотр слияния), разбор лишнего и сетка.
fn gear_tab(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, v: &StorageView) {
    let worn = v
        .gear
        .items
        .iter()
        .filter(|i| v.gear.wearer(i.id).is_some())
        .count();
    let preview = v.gear.preview_merge_all(v.gear_data);
    let merge_count = preview.total_created;

    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        column_gap: px(8),
        ..default()
    })
    .with_children(|row| {
        row.spawn(style::heading(
            fonts,
            format!("Предметов {} · надето {worn}", v.gear.items.len()),
            14.5,
            PARCHMENT,
        ));
        style::costs(
            row,
            assets,
            fonts,
            &[("details", v.profile.details)],
            13.5,
            PARCHMENT,
        );
    });

    // Кнопки «Слить всё» (открывает окно предпросмотра) и «Разобрать лишнее».
    p.spawn(Node {
        column_gap: px(8),
        ..default()
    })
    .with_children(|row| {
        let can_merge = merge_count > 0;
        let label = if can_merge {
            format!("Слить всё · {merge_count}")
        } else {
            "Слить всё".to_string()
        };
        let mut merge_btn = row.spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                height: px(40),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(if can_merge { Look::Go } else { Look::Off }),
        ));
        merge_btn.with_child(style::heading(
            fonts,
            label,
            14.0,
            if can_merge {
                Color::WHITE
            } else {
                style::TEXT_DIM
            },
        ));
        if can_merge {
            pressable(&mut merge_btn);
            merge_btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached(open_merge_modal);
            });
        }

        let mut dis = row.spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                height: px(40),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(Look::Dark),
        ));
        dis.with_child(style::heading(fonts, "Разобрать лишнее", 13.5, Color::WHITE));
        pressable(&mut dis);
        dis.observe(|_: On<PointerClick>, mut commands: Commands| {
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
                "и ещё {} — слейте тройки или разберите лишнее",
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

#[derive(Component)]
struct MergeOverlay;

/// Окно предпросмотра слияния: наглядно показывает, какие предметы сольются и что получится.
fn open_merge_modal(
    mut commands: Commands,
    existing: Query<Entity, With<MergeOverlay>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    data: Res<GearData>,
    gear: Res<Gear>,
) {
    for e in &existing {
        commands.entity(e).despawn();
    }
    let preview = gear.preview_merge_all(&data);
    if preview.steps.is_empty() {
        return;
    }

    let mut overlay = commands.spawn((
        MergeOverlay,
        DespawnOnExit(crate::Screen::Menu),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.62)),
        GlobalZIndex(25),
    ));
    overlay.observe(
        |_: On<PointerClick>, mut commands: Commands, all: Query<Entity, With<MergeOverlay>>| {
            for e in &all {
                commands.entity(e).despawn();
            }
        },
    );
    overlay.with_children(|shade| {
        let mut panel = shade.spawn((
            Node {
                width: px(460),
                padding: UiRect::axes(px(18), px(16)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                ..default()
            },
            Skin(Look::Tile),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
            // Шапка.
            p.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(style::heading(
                    &fonts,
                    "Слияние снаряжения",
                    19.5,
                    style::GLASS_GOLD,
                ));
                let mut close = hdr.spawn((
                    Node {
                        width: px(34),
                        height: px(32),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Dark),
                ));
                close.with_child(style::heading(&fonts, "×", 19.0, PARCHMENT));
                pressable(&mut close);
                close.observe(
                    |_: On<PointerClick>,
                     mut commands: Commands,
                     all: Query<Entity, With<MergeOverlay>>| {
                        for e in &all {
                            commands.entity(e).despawn();
                        }
                    },
                );
            });

            p.spawn(text(
                &fonts,
                "3 свободных предмета одного слота и редкости » 1 следующей редкости",
                false,
                12.5,
                style::TEXT_DIM,
            ));

            // Список слияний: что уйдёт и что получится.
            p.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(7),
                ..default()
            })
            .with_children(|list| {
                for step in &preview.steps {
                    let from_c = rarity_color(step.from_rarity);
                    let to_c = rarity_color(step.from_rarity + 1);
                    let icon_name = SLOT_ICONS[step.slot.min(SLOT_ICONS.len() - 1)];
                    list.spawn((
                        Node {
                            padding: UiRect::axes(px(10), px(7)),
                            column_gap: px(10),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                        BackgroundColor(style::GLASS_SUB),
                        BorderColor::all(to_c.with_alpha(0.55)),
                    ))
                    .with_children(|row| {
                        // Исходные предметы.
                        merge_tile(row, &assets, &fonts, icon_name, from_c, step.consumed);
                        row.spawn(style::heading(&fonts, "»", 18.0, style::GLASS_GOLD));
                        // Итоговые предметы.
                        merge_tile(row, &assets, &fonts, icon_name, to_c, step.created);
                        row.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(1),
                            ..default()
                        })
                        .with_children(|info| {
                            info.spawn(style::heading(
                                &fonts,
                                data.slots[step.slot].name.clone(),
                                14.5,
                                Color::WHITE,
                            ));
                            info.spawn(text(
                                &fonts,
                                format!(
                                    "{} » {}",
                                    data.rarities[step.from_rarity].name,
                                    data.rarities[step.from_rarity + 1].name
                                ),
                                false,
                                12.0,
                                to_c.lighter(0.2),
                            ));
                        });
                    });
                }
            });

            // Возврат вложенного усиления, если есть.
            let refund: Vec<(&str, u32)> = [
                ("details", preview.refund_details),
                ("silver", preview.refund_silver),
            ]
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .collect();
            if !refund.is_empty() {
                p.spawn((
                    Node {
                        padding: UiRect::axes(px(10), px(6)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(9)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|row| {
                    row.spawn(text(&fonts, "Возврат за усиление", false, 12.5, style::TEXT_DIM));
                    style::costs(row, &assets, &fonts, &refund, 13.5, style::GLASS_GOLD);
                });
            }

            // Кнопки подтверждения.
            p.spawn(Node {
                margin: UiRect::top(px(4)),
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                let mut cancel = row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(44),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Dark),
                ));
                cancel.with_child(style::heading(&fonts, "Отмена", 15.5, PARCHMENT));
                pressable(&mut cancel);
                cancel.observe(
                    |_: On<PointerClick>,
                     mut commands: Commands,
                     all: Query<Entity, With<MergeOverlay>>| {
                        for e in &all {
                            commands.entity(e).despawn();
                        }
                    },
                );

                let mut confirm = row.spawn((
                    Node {
                        flex_grow: 1.3,
                        flex_basis: px(0),
                        height: px(44),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Go),
                ));
                confirm.with_child(style::heading(&fonts, "Слить всё", 16.5, Color::WHITE));
                pressable(&mut confirm);
                confirm.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(merge_all_gear);
                });
            });
        });
    });
}

fn merge_tile(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    icon_name: &str,
    color: Color,
    count: usize,
) {
    row.spawn((
        Node {
            width: px(46),
            height: px(46),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(9)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(color.with_alpha(0.22)),
        BorderColor::all(color),
    ))
    .with_children(|box_| {
        box_.spawn(style::icon(assets, icon_name, 34.0));
        box_.spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(-3),
                right: px(-4),
                padding: UiRect::axes(px(4), px(0)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.08, 0.14, 0.95)),
            BorderColor::all(color),
        ))
        .with_child(style::heading(fonts, format!("×{count}"), 11.0, Color::WHITE));
    });
}

#[allow(clippy::too_many_arguments)]
fn merge_all_gear(
    mut commands: Commands,
    existing: Query<Entity, With<MergeOverlay>>,
    data: Res<GearData>,
    mut gear: ResMut<Gear>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<crate::contracts::Deed>,
) {
    for e in &existing {
        commands.entity(e).despawn();
    }
    let mut rng = Rng::new(now() ^ ((gear.next_id as u64) << 12));
    let batch = gear.merge_all(&data, &mut rng);
    if batch.created.is_empty() {
        toast.show("Нет троек свободных предметов для слияния");
        return;
    }
    profile.details += batch.refund_details;
    profile.silver += batch.refund_silver;
    for _ in 0..batch.created.len() {
        deeds.write(crate::contracts::Deed("merge_gear"));
    }
    let best = batch.created.iter().map(|i| i.rarity).max().unwrap_or(0);
    let mut msg = format!(
        "Слито предметов: {}, лучшее: {}",
        batch.created.len(),
        data.rarities[best].name
    );
    if batch.refund_details > 0 {
        msg.push_str(&format!(", возврат +{} деталей", batch.refund_details));
    }
    toast.show(&msg);
    sfx.write(Sfx(if best >= 2 { "ssr" } else { "done" }));
    rebuild.0 = true;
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
        "Разобрано предметов: {count}, +{details} деталей"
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
            padding: UiRect::horizontal(px(12)),
            column_gap: px(12),
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(style::GLASS_SUB),
        BorderColor::all(style::GLASS_BORDER_SOFT),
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
