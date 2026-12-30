//! Кодекс, Бестиарий, Личные бои героев и Кузня Реликвий (вкладка внутри Журнала капитана).
//!
//! Полная прокрутка без обрезки списков: портреты героев и врагов (`ui/unit_<id>.png`),
//! награды иконками и ковка 8 Реликвий Старого мира.

use std::collections::HashMap;

use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::{CustomFight, FightKind};
use crate::captain::CaptainOpen;
use crate::crew::Roster;
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Progress, Toast, Voyage, pressable, text};
use crate::relics::{RelicData, Relics};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct CodexData {
    pub hero_unlock_doubloons: u32,
    pub enemy_unlock_doubloons: u32,
    pub trial_reward_doubloons: u32,
    pub trial_reward_charts: u32,
    pub bios: HashMap<String, HeroBio>,
}

#[derive(Clone, Deserialize)]
pub struct HeroBio {
    #[allow(dead_code)]
    pub bio: String,
    pub trial_title: String,
    pub enemies: Vec<(String, u32)>,
}

impl CodexData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/codex.json"))
            .expect("data/codex.json корректен")
    }
}

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Codex {
    pub claimed_heroes: Vec<String>,
    pub claimed_enemies: Vec<String>,
    pub trials_done: Vec<String>,
}

impl Codex {
    pub fn discovered_enemies(game: &GameData, cleared: usize) -> Vec<String> {
        let mut seen = Vec::new();
        for stage in game.stages.iter().take(cleared.min(game.stages.len())) {
            for e in &stage.enemies {
                if !seen.contains(&e.enemy) {
                    seen.push(e.enemy.clone());
                }
            }
        }
        seen
    }

    pub fn claimable_count(&self, roster: &Roster, game: &GameData, cleared: usize) -> usize {
        let heroes = roster
            .owned()
            .into_iter()
            .filter(|id| !self.claimed_heroes.contains(id))
            .count();
        let enemies = Self::discovered_enemies(game, cleared)
            .into_iter()
            .filter(|id| !self.claimed_enemies.contains(id))
            .count();
        heroes + enemies
    }

    pub fn finish_hero_trial(
        &mut self,
        hero_id: &str,
        data: &CodexData,
        roster: &mut Roster,
        profile: &mut Profile,
    ) -> Summary {
        if self.trials_done.iter().any(|h| h == hero_id) {
            return Summary::new("Личное испытание уже пройдено")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        self.trials_done.push(hero_id.to_string());
        roster.recruit(hero_id);
        profile.doubloons += data.trial_reward_doubloons;
        profile.charts += data.trial_reward_charts;
        Summary::new("Личное испытание пройдено!")
            .chip("+1 герой для звёзд", Tone::Gold)
            .gain("doubloons", data.trial_reward_doubloons as i64)
            .gain("charts", data.trial_reward_charts as i64)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CodexTab {
    #[default]
    Heroes,
    Enemies,
    Relics,
}

#[derive(Resource, Default)]
pub struct CodexSubTab(pub CodexTab, pub usize);

pub fn plugin(app: &mut App) {
    let initial = match std::env::var("SKYBOUND_MODAL").as_deref() {
        Ok("codex_enemies") => CodexTab::Enemies,
        Ok("codex_relics") => CodexTab::Relics,
        _ => CodexTab::Heroes,
    };
    app.insert_resource(CodexData::bundled())
        .init_resource::<Codex>()
        .insert_resource(CodexSubTab(initial, 0));
}

/// Содержимое вкладки «Кодекс» внутри Журнала капитана (с подвкладками и полной прокруткой).
#[allow(clippy::too_many_arguments)]
pub fn tab_content(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: CodexTab,
    selected_relic: usize,
    data: &CodexData,
    codex: &Codex,
    roster: &Roster,
    game: &GameData,
    progress: &Progress,
    relic_data: &RelicData,
    relics: &Relics,
    profile: &Profile,
) {
    let discovered = Codex::discovered_enemies(game, progress.cleared);

    // 3 компактных переключателя разделов Кодекса
    p.spawn(Node {
        column_gap: px(6),
        ..default()
    })
    .with_children(|row| {
        for (t, label) in [
            (CodexTab::Heroes, "Герои и бои"),
            (CodexTab::Enemies, "Бестиарий"),
            (CodexTab::Relics, "Реликвии"),
        ] {
            let active = t == tab;
            let mut b = row.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: px(32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(if active {
                    Color::srgba(0.24, 0.20, 0.08, 0.90)
                } else {
                    style::GLASS_SUB
                }),
                BorderColor::all(if active {
                    GOLD
                } else {
                    style::GLASS_BORDER_SOFT
                }),
            ));
            b.with_child(style::heading(
                fonts,
                label,
                12.0,
                if active { GOLD } else { PARCHMENT },
            ));
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut sub: ResMut<CodexSubTab>,
                      mut rebuild: ResMut<MenuRebuild>| {
                    sub.0 = t;
                    rebuild.0 = true;
                },
            );
        }
    });

fn elem_key(e: battle_core::Element) -> &'static str {
    match e {
        battle_core::Element::Wind => "wind",
        battle_core::Element::Mist => "mist",
        battle_core::Element::Lightning => "lightning",
        battle_core::Element::Steel => "steel",
        battle_core::Element::Powder => "powder",
    }
}

    match tab {
        CodexTab::Heroes => {
            let claimable = roster
                .owned()
                .into_iter()
                .filter(|id| !codex.claimed_heroes.contains(id))
                .count();
            if claimable > 0 {
                let mut btn = style::action_button(
                    p,
                    fonts,
                    format!(
                        "Забрать (+{} дублонов)",
                        claimable as u32 * data.hero_unlock_doubloons
                    ),
                    Look::Go,
                    36.0,
                    13.0,
                );
                pressable(&mut btn);
                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(claim_codex_heroes);
                });
            }

            // 3-колоночная галерея портретов героев без лишних текстов!
            let owned_heroes: Vec<&game_data::HeroDef> = game
                .heroes
                .iter()
                .filter(|h| roster.owns(&h.id))
                .collect();
            style::scroll_area(p, 8.0).with_children(|list| {
                list.spawn(Node {
                    display: Display::Grid,
                    width: percent(100),
                    grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
                    column_gap: px(8),
                    row_gap: px(8),
                    ..default()
                })
                .with_children(|grid| {
                    for hero in &owned_heroes {
                        let has_trial = data.bios.contains_key(&hero.id);
                        let done = codex.trials_done.contains(&hero.id);
                        let is_ur = hero.rank.is_ur();
                        let tier = if is_ur || done {
                            style::CardTier::Legendary
                        } else {
                            style::CardTier::Rare
                        };
                        let accent = if is_ur {
                            style::RANK_UR_BORDER
                        } else if done {
                            GOLD
                        } else {
                            style::GLASS_CYAN
                        };
                        // Поясная аниме-карточка как на ивентах (strictly clipped внутри рамки).
                        let mut tile = grid.spawn((
                            Node {
                                width: percent(100),
                                height: px(188),
                                border: UiRect::all(px(if is_ur { 2.0 } else { 1.5 })),
                                border_radius: BorderRadius::all(px(12)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                                BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.96)),
                                BorderColor::all(accent.with_alpha(0.88)),
                            ));
                            tile.with_children(|card| {
                                // Подложка редкости + мягкое сияние за портретом.
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        width: percent(100),
                                        height: percent(100),
                                        ..default()
                                    },
                                    ImageNode {
                                        image: assets.load(tier.file()),
                                        color: Color::srgba(0.90, 0.94, 1.0, 0.92),
                                        image_mode: NodeImageMode::Stretch,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: px(-8),
                                        right: px(-8),
                                        top: px(-8),
                                        height: px(150),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_child((
                                    Node {
                                        width: px(140),
                                        height: px(140),
                                        ..default()
                                    },
                                    ImageNode::new(assets.load("fx/glow.png"))
                                        .with_color(accent.with_alpha(0.36)),
                                    Pickable::IGNORE,
                                ));

                                // Поясной портрет героя в родных пропорциях (как в hero_portrait_card).
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: px(0),
                                        right: px(0),
                                        top: px(8),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::FlexStart,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_child((
                                    Node {
                                        height: px(252),
                                        width: Val::Auto,
                                        ..default()
                                    },
                                    ImageNode::new(assets.load(format!("ui/full_{}.png", hero.id))),
                                    Pickable::IGNORE,
                                ));

                                // Ранг UR/SSR в левом верхнем углу строго внутри рамки.
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        top: px(8),
                                        left: px(8),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ))
                                .with_children(|b| style::rank_badge(b, fonts, hero.rank, 9.0));

                                // Стихия в правом верхнем углу строго внутри рамки.
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        top: px(8),
                                        right: px(8),
                                        width: px(22),
                                        height: px(22),
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::MAX,
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.05, 0.08, 0.14, 0.88)),
                                    BorderColor::all(accent.with_alpha(0.75)),
                                    Pickable::IGNORE,
                                ))
                                .with_child((
                                    Node {
                                        width: px(15),
                                        height: px(15),
                                        ..default()
                                    },
                                    ImageNode::new(assets.load(format!(
                                        "ui/element_{}.png",
                                        elem_key(hero.element)
                                    ))),
                                    Pickable::IGNORE,
                                ));

                                // Нижняя тёмная виньетка: имя и кнопка испытания.
                                card.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: px(0),
                                        right: px(0),
                                        bottom: px(0),
                                        padding: UiRect::new(px(8), px(8), px(12), px(8)),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: px(4),
                                        ..default()
                                    },
                                    BackgroundGradient(vec![
                                        LinearGradient::to_bottom(vec![
                                            ColorStop::new(Color::srgba(0.04, 0.06, 0.11, 0.0), percent(0)),
                                            ColorStop::new(Color::srgba(0.04, 0.06, 0.11, 0.84), percent(36)),
                                            ColorStop::new(Color::srgba(0.04, 0.06, 0.11, 0.96), percent(100)),
                                        ])
                                        .into(),
                                    ]),
                                ))
                                .with_children(|foot| {
                                    foot.spawn(style::heading(fonts, &hero.name, 13.0, Color::WHITE));
                                    if has_trial {
                                        let hid = hero.id.clone();
                                        let mut btn = style::action_button(
                                            foot,
                                            fonts,
                                            if done { "ОК" } else { "Бой" },
                                            if done { Look::Off } else { Look::Go },
                                            26.0,
                                            11.0,
                                        );
                                        if !done {
                                            pressable(&mut btn);
                                            btn.observe(
                                                move |_: On<PointerClick>, mut commands: Commands| {
                                                    commands.run_system_cached_with(
                                                        start_hero_trial,
                                                        hid.clone(),
                                                    );
                                                },
                                            );
                                        }
                                    }
                                });
                            });
                    }
                });
            });
        }
        CodexTab::Enemies => {
            let claimable = discovered
                .iter()
                .filter(|id| !codex.claimed_enemies.contains(id))
                .count();
            style::glass_meter(
                p,
                fonts,
                discovered.len() as f32 / game.enemies.len().max(1) as f32,
                format!("{} / {}", discovered.len(), game.enemies.len()),
                Color::srgb(0.32, 0.72, 0.88),
                20.0,
            );
            if claimable > 0 {
                let mut btn = style::action_button(
                    p,
                    fonts,
                    format!(
                        "Забрать (+{} дублонов)",
                        claimable as u32 * data.enemy_unlock_doubloons
                    ),
                    Look::Go,
                    36.0,
                    13.0,
                );
                pressable(&mut btn);
                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(claim_codex_enemies);
                });
            }

            // 3-колоночная галерея всех встреченных врагов
            style::scroll_area(p, 8.0).with_children(|scroll| {
                if discovered.is_empty() {
                    scroll.spawn(text(
                        fonts,
                        "Откроется после 1-го боя",
                        false,
                        12.5,
                        style::TEXT_DIM,
                    ));
                    return;
                }
                scroll
                    .spawn(Node {
                        display: Display::Grid,
                        width: percent(100),
                        grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
                        column_gap: px(8),
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|grid| {
                        for id in &discovered {
                            if let Some(enemy) = game.enemy(id) {
                                grid.spawn((
                                    Node {
                                        width: percent(100),
                                        height: px(152),
                                        padding: UiRect::new(px(14), px(14), px(15), px(13)),
                                        flex_direction: FlexDirection::Column,
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        row_gap: px(4),
                                        ..default()
                                    },
                                        ImageNode {
                                            image: assets.load(style::CardTier::Epic.file()),
                                            image_mode: NodeImageMode::Stretch,
                                            visual_box: VisualBox::BorderBox,
                                            ..default()
                                        },
                                    ))
                                    .with_children(|card| {
                                        card.spawn((
                                            Node {
                                                width: px(72),
                                                height: px(72),
                                                border: UiRect::all(px(1.5)),
                                                border_radius: BorderRadius::all(px(12)),
                                                overflow: Overflow::clip(),
                                                flex_shrink: 0.0,
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.14, 0.10, 0.20, 0.90)),
                                            BorderColor::all(Color::srgba(0.86, 0.72, 0.42, 0.65)),
                                        ))
                                        .with_child((
                                            Node {
                                                width: percent(100),
                                                height: percent(100),
                                                ..default()
                                            },
                                            ImageNode::new(assets.load(format!("ui/unit_{id}.png"))),
                                            Pickable::IGNORE,
                                        ));
                                        card.spawn((
                                            Node {
                                                width: percent(100),
                                                min_height: px(28),
                                                padding: UiRect::axes(px(4), px(2)),
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                border_radius: BorderRadius::all(px(6)),
                                                overflow: Overflow::clip(),
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.04, 0.05, 0.11, 0.78)),
                                            Pickable::IGNORE,
                                        ))
                                        .with_child((
                                            Text::new(&enemy.name),
                                            fonts.display(10.0),
                                            TextColor(Color::WHITE),
                                            TextLayout::justify(Justify::Center),
                                            Pickable::IGNORE,
                                        ));
                                    });
                            }
                        }
                    });
            });
        }
        CodexTab::Relics => {
            let can_forge = profile.storm_cores >= relic_data.forge_cores
                && profile.abyss_shards >= relic_data.forge_shards;
            let idx = selected_relic.min(relic_data.relics.len().saturating_sub(1));

            // 1. ВЕРХНЯЯ СЦЕНА-АЛТАРЬ ПРЕДПРОСМОТРА (Honkai Relic Showcase!)
            if let Some(sel) = relic_data.relics.get(idx) {
                let owned = relics.owns(&sel.id);
                let wearer = relics.wearer(&sel.id);

                p.spawn((
                    Node {
                        width: percent(100),
                        height: px(236),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(14)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load("ui/banner_relics.jpg"),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    BorderColor::all(if owned {
                        GOLD
                    } else {
                        Color::srgba(0.76, 0.46, 0.96, 0.80)
                    }),
                ))
                .with_children(|altar| {
                    // Счётчик коллекции в правом верхнем углу
                    altar
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: px(8),
                                right: px(10),
                                padding: UiRect::axes(px(8), px(2)),
                                border_radius: BorderRadius::all(px(8)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.05, 0.06, 0.12, 0.78)),
                            Pickable::IGNORE,
                        ))
                        .with_child(style::heading(
                            fonts,
                            format!("{}/{}", relics.owned.len(), relic_data.relics.len()),
                            12.0,
                            GOLD,
                        ));

                    // Парящий прямо в луче пьедестала ГИГАНТСКИЙ арт выбранной Реликвии!
                    altar.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(96),
                            top: px(32),
                            width: px(112),
                            height: px(112),
                            ..default()
                        },
                        ImageNode::new(assets.load(format!("ui/relic_{}.png", sel.id))),
                        style::UiFloat::new(0.0, 5.0),
                        Pickable::IGNORE,
                    ));

                    // Правая колонка предпросмотра на тёмном звёздном фоне: имя, 1 эффект, действие
                    altar
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(224),
                                right: px(14),
                                top: px(36),
                                bottom: px(12),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                row_gap: px(6),
                                ..default()
                            },
                        ))
                        .with_children(|info| {
                            info.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: px(6),
                                ..default()
                            })
                            .with_children(|txt| {
                                txt.spawn((
                                    Text::new(&sel.name),
                                    fonts.display(17.0),
                                    TextColor(GOLD),
                                    TextShadow {
                                        offset: Vec2::new(0.0, 2.0),
                                        color: Color::srgba(0.0, 0.0, 0.0, 0.90),
                                    },
                                ));
                                txt.spawn(text(fonts, &sel.desc, false, 11.5, PARCHMENT));
                            });

                            if let Some(hid) = wearer {
                                info.spawn(Node {
                                    column_gap: px(8),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|w| {
                                    w.spawn(style::medallion(assets, hid, 38.0, false));
                                    w.spawn(style::heading(
                                        fonts,
                                        "Надета",
                                        13.0,
                                        Color::srgb(0.46, 0.94, 0.62),
                                    ));
                                });
                            } else if owned {
                                style::tag(
                                    info,
                                    fonts,
                                    "В коллекции",
                                    Color::srgba(0.14, 0.36, 0.24, 0.90),
                                    Color::srgb(0.36, 0.88, 0.56),
                                    Color::WHITE,
                                );
                            } else {
                                let rid = sel.id.clone();
                                let mut btn = info.spawn((
                                    Node {
                                        height: px(40),
                                        padding: UiRect::horizontal(px(10)),
                                        column_gap: px(6),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    Skin(if can_forge { Look::Go } else { Look::Off }),
                                ));
                                btn.with_children(|c| {
                                    c.spawn(style::heading(fonts, "Ковать", 13.0, Color::WHITE));
                                    style::cost_capsule(
                                        c,
                                        assets,
                                        fonts,
                                        &[
                                            ("storm_cores", relic_data.forge_cores),
                                            ("abyss_shards", relic_data.forge_shards),
                                        ],
                                        11.0,
                                        if can_forge { Color::WHITE } else { style::COST_RED },
                                    );
                                });
                                if can_forge {
                                    pressable(&mut btn);
                                    btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                        commands.run_system_cached_with(forge_relic, rid.clone());
                                    });
                                }
                            }
                        });
                });
            }

            // 2. ЧИСТАЯ 4×2 СЕТКА ДРАГОЦЕННЫХ ПЛИТОК РЕЛИКВИЙ — НОЛЬ ТЕКСТА НА ПЛИТКАХ!
            style::scroll_area(p, 8.0).with_children(|list| {
                for (row_i, chunk) in relic_data.relics.chunks(4).enumerate() {
                    list.spawn(Node {
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        for (col_i, r) in chunk.iter().enumerate() {
                            let r_idx = row_i * 4 + col_i;
                            let is_sel = r_idx == idx;
                            let owned = relics.owns(&r.id);
                            let wearer = relics.wearer(&r.id);
                            let tier = if owned || is_sel {
                                style::CardTier::Legendary
                            } else {
                                style::CardTier::Epic
                            };

                            let mut card = row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: px(0),
                                    height: px(124),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(if is_sel { 2.5 } else { 0.0 })),
                                    border_radius: BorderRadius::all(px(12)),
                                    ..default()
                                },
                                ImageNode {
                                    image: assets.load(tier.file()),
                                    image_mode: NodeImageMode::Stretch,
                                    color: if owned || is_sel {
                                        Color::WHITE
                                    } else {
                                        Color::srgba(0.72, 0.70, 0.80, 0.85)
                                    },
                                    ..default()
                                },
                                BorderColor::all(if is_sel { GOLD } else { Color::NONE }),
                            ));
                            card.with_children(|c| {
                                c.spawn((
                                    Node {
                                        width: px(74),
                                        height: px(74),
                                        ..default()
                                    },
                                    ImageNode {
                                        image: assets.load(format!("ui/relic_{}.png", r.id)),
                                        color: Color::WHITE.with_alpha(if owned || is_sel { 1.0 } else { 0.80 }),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                                if let Some(hid) = wearer {
                                    c.spawn(Node {
                                        position_type: PositionType::Absolute,
                                        right: px(5),
                                        bottom: px(5),
                                        ..default()
                                    })
                                    .with_child(style::medallion(assets, hid, 28.0, false));
                                }
                            });
                            pressable(&mut card);
                            style::hover_lift(&mut card);
                            card.observe(
                                move |_: On<PointerClick>,
                                      mut sub: ResMut<CodexSubTab>,
                                      mut rebuild: ResMut<MenuRebuild>| {
                                    sub.1 = r_idx;
                                    rebuild.0 = true;
                                },
                            );
                        }
                    });
                }
            });
        }
    }
}

fn claim_codex_heroes(
    data: Res<CodexData>,
    roster: Res<Roster>,
    mut codex: ResMut<Codex>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let mut n = 0u32;
    for id in roster.owned() {
        if !codex.claimed_heroes.contains(&id) {
            codex.claimed_heroes.push(id);
            n += 1;
        }
    }
    if n > 0 {
        let got = n * data.hero_unlock_doubloons;
        profile.doubloons += got;
        sfx.write(Sfx("coin"));
        rebuild.0 = true;
    }
}

fn claim_codex_enemies(
    data: Res<CodexData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    progress: Res<Progress>,
    mut codex: ResMut<Codex>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let mut n = 0u32;
    for id in Codex::discovered_enemies(&screen.data, progress.cleared) {
        if !codex.claimed_enemies.contains(&id) {
            codex.claimed_enemies.push(id);
            n += 1;
        }
    }
    if n > 0 {
        let got = n * data.enemy_unlock_doubloons;
        profile.doubloons += got;
        sfx.write(Sfx("coin"));
        rebuild.0 = true;
    }
}

fn forge_relic(
    In(id): In<String>,
    data: Res<RelicData>,
    mut relics: ResMut<Relics>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    if relics.owns(&id) {
        return;
    }
    if profile.storm_cores < data.forge_cores || profile.abyss_shards < data.forge_shards {
        toast.show("Не хватает буревых ядер или осколков Бездны");
        return;
    }
    profile.storm_cores -= data.forge_cores;
    profile.abyss_shards -= data.forge_shards;
    relics.unlock(&id);
    sfx.write(Sfx("ssr"));
    rebuild.0 = true;
}

fn start_hero_trial(
    In(hero_id): In<String>,
    data: Res<CodexData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut cap_open: ResMut<CaptainOpen>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
) {
    let Some(bio) = data.bios.get(&hero_id) else {
        return;
    };
    let name = screen
        .data
        .hero(&hero_id)
        .map_or(hero_id.as_str(), |h| h.name.as_str());
    cap_open.0 = None;
    voyage.custom = Some(CustomFight {
        title: format!("{name} · {}", bio.trial_title),
        kind: FightKind::HeroTrial(hero_id),
        enemies: bio.enemies.clone(),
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
        fixed_allies: Vec::new(),
        fixed_seed: None,
        fixed_front: None,
        force_manual: false,
    });
    voyage.from = Screen::Menu;
    req.write(VoyageRequest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::CrewData;
    use crate::menu::MenuData;

    #[test]
    fn hero_trial_grants_copy_and_rewards_once() {
        let data = CodexData::bundled();
        let mut codex = Codex::default();
        let mut roster = Roster::new(&CrewData::bundled());
        let mut profile = Profile::new(&MenuData::bundled().start);
        let before_copies = roster.copies("ren");
        let before_doubloons = profile.doubloons;
        codex.finish_hero_trial("ren", &data, &mut roster, &mut profile);
        assert_eq!(roster.copies("ren"), before_copies + 1);
        assert_eq!(profile.doubloons, before_doubloons + data.trial_reward_doubloons);
        codex.finish_hero_trial("ren", &data, &mut roster, &mut profile);
        assert_eq!(roster.copies("ren"), before_copies + 1);
    }
}
