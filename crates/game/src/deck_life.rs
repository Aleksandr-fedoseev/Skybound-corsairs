//! Жизнь на палубе: Карты сокровищ, Наёмник дня и События на борту.
//!
//! Оформлена в едином витражном стиле Sky-Aether с рисованными иконками, шкалой обрывков карты
//! и прокруткой (`style::scroll_area`).

use battle_core::Rng;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::{CustomFight, FightKind};
use crate::contracts::Deed;
use crate::crew::Roster;
use crate::gear::{Gear, GearData};
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, RED_DOT, Voyage, pressable, text};
use crate::save::{now, today};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

pub const MAP_FRAGMENTS_NEED: u32 = 4;
const DECK_EVENT_COOLDOWN_SECS: u64 = 2 * 3600;

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckLife {
    pub map_fragments: u32,
    pub treasures_found: u32,
    pub merc_day: u64,
    pub active_merc: Option<String>,
    pub last_deck_event: u64,
    #[serde(skip)]
    pub last_event_text: Option<String>,
}

impl DeckLife {
    pub fn deck_event_ready(&self, now_sec: u64) -> bool {
        now_sec.saturating_sub(self.last_deck_event) >= DECK_EVENT_COOLDOWN_SECS
    }

    pub fn merc_available(&self, day: u64) -> bool {
        self.merc_day != day && self.active_merc.is_none()
    }

    pub fn hire_daily_merc(&mut self, hero_id: String, day: u64) -> bool {
        if !self.merc_available(day) {
            return false;
        }
        self.merc_day = day;
        self.active_merc = Some(hero_id);
        true
    }

    pub fn trigger_deck_event(&mut self, now_sec: u64, profile: &mut Profile) -> String {
        self.last_deck_event = now_sec;
        let mut rng = Rng::new(now_sec ^ 0xBEEF);
        match (rng.next_u64() % 4) as u32 {
            0 => {
                self.map_fragments += 1;
                profile.doubloons += 25;
                format!(
                    "Выловлена бутылка с картой! +25 дублонов и +1 обрывок карты ({}/{MAP_FRAGMENTS_NEED})",
                    self.map_fragments
                )
            }
            1 => {
                profile.details += 25;
                profile.silver += 350;
                "Контрабандист у борта оставил ящик: +25 деталей и +350 серебра!".to_string()
            }
            2 => {
                profile.ether += 40;
                profile.supplies += 20;
                "Починена утечка эфира в отсеке: +40 эфира и +20 припасов!".to_string()
            }
            _ => {
                profile.journals += 220;
                profile.planks += 90;
                "Попутный торговый ветер: +220 журналов и +90 досок!".to_string()
            }
        }
    }

    pub fn finish_treasure(
        &mut self,
        profile: &mut Profile,
        gear: &mut Gear,
        gear_data: &GearData,
    ) -> Summary {
        self.treasures_found += 1;
        let mut rng = Rng::new(now() ^ (self.treasures_found as u64 * 7919));
        let doubloons = 100;
        let details = 45;
        let silver = 800;
        profile.doubloons += doubloons;
        profile.details += details;
        profile.silver += silver;
        let slot = (rng.next_u64() as usize) % gear_data.slots.len();
        let rarity = if rng.chance(0.25) { 3 } else { 2 };
        let item = gear_data.make(slot, rarity, &mut rng);
        let desc = gear_data.describe(&item);
        gear.add(item);
        Summary::new("Клад небес найден!")
            .gain("doubloons", doubloons as i64)
            .gain("details", details as i64)
            .gain("silver", silver as i64)
            .chip(format!("Трофей: {desc}"), Tone::Gold)
    }
}

#[derive(Resource, Default)]
pub struct DeckPanelOpen(pub bool);

pub fn plugin(app: &mut App) {
    let initial = matches!(std::env::var("SKYBOUND_MODAL").as_deref(), Ok("deck"));
    app.init_resource::<DeckLife>()
        .insert_resource(DeckPanelOpen(initial))
        .add_systems(Update, collect_fragments);
}

fn collect_fragments(mut deeds: MessageReader<Deed>, mut deck: ResMut<DeckLife>) {
    for Deed(kind) in deeds.read() {
        if matches!(*kind, "convoy" | "expedition") {
            deck.map_fragments += 1;
        }
    }
}

/// Кнопка «Клады» справа на главной (симметрично «Складу», на `top: 220`).
pub fn button(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    deck: &DeckLife,
) {
    let event_ready = deck.deck_event_ready(now());
    let map_ready = deck.map_fragments >= MAP_FRAGMENTS_NEED;
    let badge = usize::from(event_ready)
        + usize::from(map_ready)
        + usize::from(deck.merc_available(today()));

    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(220),
            right: px(10),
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
        c.spawn(style::icon(assets, "treasure", 32.0));
        c.spawn(style::heading(fonts, "Клады", 13.0, PARCHMENT));
        if badge > 0 {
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
                badge.to_string(),
                12.0,
                Color::WHITE,
            ));
        }
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<DeckPanelOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = true;
            rebuild.0 = true;
        },
    );
}

/// Полноэкранный экран «Клады и палуба» в стиле Honkai: пиратская гавань сверху + гача-карточки карты и Наёмников дня.
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    deck: &DeckLife,
    roster: &Roster,
    game: &game_data::GameData,
) {
    let now_s = now();
    let event_ready = deck.deck_event_ready(now_s);
    let map_ready = deck.map_fragments >= MAP_FRAGMENTS_NEED;
    let merc_ready = deck.merc_available(today());

    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(Color::srgb(0.05, 0.06, 0.11)),
        GlobalZIndex(12),
        style::UiPopIn::modal(),
    ))
    .with_children(|screen| {
        // 1. ВЕРХНЯЯ СПЛЕШ-СЦЕНА (Пиратская гавань и Остров Черепа, 540×278)
        screen
            .spawn((
                Node {
                    width: percent(100),
                    height: px(278),
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    ..default()
                },
                ImageNode {
                    image: assets.load("ui/banner_deck.jpg"),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
            ))
            .with_children(|hero| {
                // Верхний бар поверх сцены: Назад + счётчик кладов
                hero.spawn(Node {
                    position_type: PositionType::Absolute,
                    top: px(12),
                    left: px(12),
                    right: px(12),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    let mut back = style::action_button(top, fonts, "« Назад", Look::Dark, 38.0, 14.0);
                    pressable(&mut back);
                    back.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<DeckPanelOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = false;
                            rebuild.0 = true;
                        },
                    );

                    top.spawn((
                        Node {
                            height: px(36),
                            padding: UiRect::horizontal(px(12)),
                            column_gap: px(6),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(18)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.07, 0.13, 0.86)),
                        BorderColor::all(style::GLASS_BORDER),
                    ))
                    .with_children(|pill| {
                        pill.spawn(style::icon(assets, "treasure", 22.0));
                        pill.spawn(style::heading(
                            fonts,
                            format!("Кладов: {}", deck.treasures_found),
                            13.5,
                            GOLD,
                        ));
                    });
                });

                // Нижняя виньетка сцены: Событие у борта одной чистой строкой!
                hero.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        bottom: px(0),
                        padding: UiRect::axes(px(14), px(10)),
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.05, 0.10, 0.80)),
                ))
                .with_children(|bar| {
                    bar.spawn(style::icon(assets, "drift", 42.0));
                    bar.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(style::heading(fonts, "У борта", 15.0, GOLD));
                        if !event_ready && let Some(last) = &deck.last_event_text {
                            c.spawn(text(fonts, last, true, 11.5, Color::srgb(0.56, 0.94, 0.66)));
                        } else {
                            c.spawn(text(
                                fonts,
                                if event_ready { "Находка!" } else { "Через 2 часа" },
                                false,
                                12.0,
                                PARCHMENT,
                            ));
                        }
                    });
                    let mut btn = style::action_button(
                        bar,
                        fonts,
                        if event_ready { "Осмотреть" } else { "Тихо" },
                        if event_ready { Look::Go } else { Look::Off },
                        38.0,
                        13.5,
                    );
                    if event_ready {
                        pressable(&mut btn);
                        btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached(do_deck_event);
                        });
                    }
                });
            });

        // 2. НИЖНЯЯ ЗОНА: КАРТА СОКРОВИЩ (4 ГАЧА-ФРАГМЕНТА) + 4 КАРТОЧКИ НАЁМНИКОВ ДНЯ
        screen
            .spawn(Node {
                flex_grow: 1.0,
                min_height: px(0),
                padding: UiRect::axes(px(14), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(16),
                ..default()
            })
            .with_children(|body| {
                // Карта сокровищ: 4 рисованных гача-фрагмента
                body.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|sec| {
                    sec.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|h| {
                        h.spawn(style::heading(fonts, "Карта сокровищ", 16.5, GOLD));
                        h.spawn(style::heading(
                            fonts,
                            format!("{}/{MAP_FRAGMENTS_NEED}", deck.map_fragments),
                            14.5,
                            PARCHMENT,
                        ));
                    });

                    sec.spawn(Node {
                        column_gap: px(10),
                        ..default()
                    })
                    .with_children(|row| {
                        for i in 0..MAP_FRAGMENTS_NEED {
                            let have = i < deck.map_fragments;
                            let tier = if have {
                                style::CardTier::Legendary
                            } else {
                                style::CardTier::Common
                            };
                            row.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: px(0),
                                    height: px(120),
                                    flex_direction: FlexDirection::Column,
                                    ..default()
                                },
                                ImageNode {
                                    image: assets.load(tier.file()),
                                    image_mode: NodeImageMode::Stretch,
                                    visual_box: VisualBox::BorderBox,
                                    color: if have {
                                        Color::WHITE
                                    } else {
                                        Color::srgba(0.60, 0.62, 0.70, 0.75)
                                    },
                                    ..default()
                                },
                            ))
                            .with_children(|c| {
                                c.spawn(Node {
                                    width: percent(100),
                                    height: percent(82),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_child((
                                    Node {
                                        width: px(54),
                                        height: px(54),
                                        ..default()
                                    },
                                    ImageNode {
                                        image: assets.load("ui/icon_treasure.png"),
                                        color: Color::WHITE.with_alpha(if have { 1.0 } else { 0.25 }),
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                ));
                                style::gacha_footer(c).with_child(style::heading(
                                    fonts,
                                    format!("{}", i + 1),
                                    13.0,
                                    if have { GOLD } else { style::TEXT_DIM },
                                ));
                            });
                        }
                    });

                    let mut btn = style::action_button(
                        sec,
                        fonts,
                        if map_ready { "Искать клад!" } else { "Соберите 4 обрывка" },
                        if map_ready { Look::Go } else { Look::Off },
                        44.0,
                        15.0,
                    );
                    if map_ready {
                        pressable(&mut btn);
                        btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached(start_treasure_hunt);
                        });
                    }
                });

                // Наёмник дня: 4 рисованные золотые карточки героев!
                body.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|sec| {
                    sec.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|h| {
                        h.spawn(style::heading(
                            fonts,
                            "Наёмник дня",
                            16.5,
                            Color::srgb(0.54, 0.88, 0.96),
                        ));
                        h.spawn(Node {
                            column_gap: px(5),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|tags| {
                            style::tag(
                                tags,
                                fonts,
                                "+2 уровня",
                                Color::srgba(0.10, 0.28, 0.38, 0.75),
                                Color::srgba(0.36, 0.78, 0.94, 0.60),
                                PARCHMENT,
                            );
                            style::tag(
                                tags,
                                fonts,
                                "1 бой",
                                Color::srgba(0.10, 0.28, 0.38, 0.75),
                                Color::srgba(0.36, 0.78, 0.94, 0.60),
                                PARCHMENT,
                            );
                        });
                    });

                    if let Some(active) = &deck.active_merc {
                        let name = game.hero(active).map_or(active.as_str(), |h| h.name.as_str());
                        sec.spawn((
                            Node {
                                padding: UiRect::axes(px(14), px(12)),
                                column_gap: px(12),
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(12)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.10, 0.26, 0.20, 0.88)),
                            BorderColor::all(Color::srgb(0.42, 0.90, 0.58)),
                        ))
                        .with_children(|r| {
                            r.spawn(style::medallion(assets, active, 64.0, false));
                            r.spawn(style::heading(
                                fonts,
                                format!("{name} на борту"),
                                16.0,
                                Color::srgb(0.56, 0.94, 0.66),
                            ));
                        });
                    } else if !merc_ready {
                        sec.spawn(text(fonts, "Обновится завтра", false, 13.0, style::TEXT_DIM));
                    } else {
                        let choices: Vec<&game_data::HeroDef> = {
                            let unowned: Vec<_> = game
                                .heroes
                                .iter()
                                .filter(|h| !roster.owns(&h.id))
                                .take(4)
                                .collect();
                            if unowned.is_empty() {
                                game.heroes.iter().take(4).collect()
                            } else {
                                unowned
                            }
                        };
                        sec.spawn(Node {
                            column_gap: px(10),
                            ..default()
                        })
                        .with_children(|row| {
                            for h in choices {
                                let hid = h.id.clone();
                                let is_ur = h.rank.is_ur();
                                let mut c = row.spawn((
                                    Node {
                                        flex_grow: 1.0,
                                        flex_basis: px(0),
                                        height: px(158),
                                        border: UiRect::all(px(1.5)),
                                        border_radius: BorderRadius::all(px(12)),
                                        overflow: Overflow::clip(),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.96)),
                                    BorderColor::all(if is_ur {
                                        style::RANK_UR_BORDER
                                    } else {
                                        GOLD
                                    }),
                                ));
                                c.with_children(|col| {
                                    col.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            width: percent(100),
                                            height: percent(100),
                                            ..default()
                                        },
                                        ImageNode {
                                            image: assets.load(style::CardTier::Legendary.file()),
                                            image_mode: NodeImageMode::Stretch,
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ));
                                    col.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: px(0),
                                            right: px(0),
                                            top: px(6),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::FlexStart,
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ))
                                    .with_child((
                                        Node {
                                            height: px(228),
                                            width: Val::Auto,
                                            ..default()
                                        },
                                        ImageNode::new(assets.load(format!("ui/full_{}.png", h.id))),
                                        Pickable::IGNORE,
                                    ));
                                    col.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            top: px(7),
                                            left: px(7),
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ))
                                    .with_children(|b| style::rank_badge(b, fonts, h.rank, 8.5));
                                    col.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: px(0),
                                            right: px(0),
                                            bottom: px(0),
                                            padding: UiRect::new(px(4), px(4), px(12), px(6)),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        BackgroundGradient(vec![
                                            LinearGradient::to_bottom(vec![
                                                ColorStop::new(Color::srgba(0.03, 0.05, 0.10, 0.0), percent(0)),
                                                ColorStop::new(Color::srgba(0.03, 0.05, 0.10, 0.88), percent(48)),
                                                ColorStop::new(Color::srgba(0.03, 0.05, 0.10, 0.96), percent(100)),
                                            ])
                                            .into(),
                                        ]),
                                        Pickable::IGNORE,
                                    ))
                                    .with_child(style::heading(fonts, &h.name, 13.0, Color::WHITE));
                                });
                                pressable(&mut c);
                                style::hover_lift(&mut c);
                                c.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached_with(pick_daily_merc, hid.clone());
                                });
                            }
                        });
                    }
                });
            });
    });
}

fn do_deck_event(
    mut deck: ResMut<DeckLife>,
    mut profile: ResMut<Profile>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let now_s = now();
    if !deck.deck_event_ready(now_s) {
        return;
    }
    let msg = deck.trigger_deck_event(now_s, &mut profile);
    deck.last_event_text = Some(msg);
    sfx.write(Sfx("coin"));
    rebuild.0 = true;
}

fn pick_daily_merc(
    In(hero_id): In<String>,
    mut deck: ResMut<DeckLife>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    if deck.hire_daily_merc(hero_id, today()) {
        sfx.write(Sfx("ssr"));
        rebuild.0 = true;
    }
}

fn start_treasure_hunt(
    mut deck: ResMut<DeckLife>,
    roster: Res<Roster>,
    mut open: ResMut<DeckPanelOpen>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
) {
    if deck.map_fragments < MAP_FRAGMENTS_NEED {
        return;
    }
    deck.map_fragments -= MAP_FRAGMENTS_NEED;
    open.0 = false;
    let lvl = crate::arena::team_level(&roster).max(4) + 2;
    voyage.custom = Some(CustomFight {
        title: "Охота за Кладом небес".to_string(),
        kind: FightKind::Treasure,
        enemies: vec![
            ("scavenger".into(), lvl),
            ("rust_automaton".into(), lvl + 1),
            ("clan_gunner".into(), lvl),
        ],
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
    use crate::menu::MenuData;

    #[test]
    fn deck_event_and_daily_merc_respect_cooldowns() {
        let mut deck = DeckLife::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        assert!(deck.deck_event_ready(10_000));
        let msg = deck.trigger_deck_event(10_000, &mut profile);
        assert!(!msg.is_empty());
        assert!(!deck.deck_event_ready(10_100));
        assert!(deck.deck_event_ready(10_000 + DECK_EVENT_COOLDOWN_SECS));

        assert!(deck.hire_daily_merc("yarosh".into(), 50));
        assert!(!deck.hire_daily_merc("zara".into(), 50));
        deck.active_merc = None;
        assert!(deck.hire_daily_merc("zara".into(), 51));
    }
}
