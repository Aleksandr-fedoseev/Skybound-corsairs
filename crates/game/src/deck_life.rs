//! Жизнь на палубе: Карты сокровищ, Ежедневный наёмник и Микро-события на борту (Волна 3).
//!
//! - Карты сокровищ: за конвои, экспедиции и бои капают обрывки карты; 4 обрывка → бой за «Клад небес».
//! - Аренда наёмника (1 раз в день): даёт временно взять неоткрытого героя (или усиленного союзника)
//!   на ближайший бой кампании/Бездны, чтобы пробить стену и попробовать редкого героя.
//! - Событие на палубе (раз в 2 часа): интерактивная кнопка-бутылка рядом с кораблём на главной.

use battle_core::Rng;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::{CustomFight, FightKind};
use crate::contracts::Deed;
use crate::crew::Roster;
use crate::gear::{Gear, GearData};
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, RED_DOT, Toast, Voyage, pressable, text};
use crate::save::{now, today};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

pub const MAP_FRAGMENTS_NEED: u32 = 4;
const DECK_EVENT_COOLDOWN_SECS: u64 = 2 * 3600;

/// Состояние карт сокровищ, наёмника дня и событий на палубе (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeckLife {
    /// Обрывки карт сокровищ (4 → бой за Клад небес).
    pub map_fragments: u32,
    pub treasures_found: u32,
    /// UTC-день последнего использования Аренды наёмника.
    pub merc_day: u64,
    /// Активный наёмник на ближайший бой (`id` героя, снимается после боя).
    pub active_merc: Option<String>,
    /// Время (unix sec) последнего собранного события на палубе.
    pub last_deck_event: u64,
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
    app.init_resource::<DeckLife>()
        .init_resource::<DeckPanelOpen>()
        .add_systems(Update, collect_fragments);
}

fn collect_fragments(mut deeds: MessageReader<Deed>, mut deck: ResMut<DeckLife>) {
    for Deed(kind) in deeds.read() {
        if matches!(*kind, "convoy" | "expedition") {
            deck.map_fragments += 1;
        }
    }
}

/// Кнопка «Клады / Борт» справа на главной (под «Сезон»).
pub fn button(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    deck: &DeckLife,
) {
    let event_ready = deck.deck_event_ready(now());
    let map_ready = deck.map_fragments >= MAP_FRAGMENTS_NEED;
    let badge = usize::from(event_ready) + usize::from(map_ready) + usize::from(deck.merc_available(today()));

    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(364),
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
        c.spawn(style::icon(assets, "treasure", 30.0));
        c.spawn(style::heading(fonts, "Клады", 12.5, GOLD));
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

/// Панель «Клады, Наёмник дня и События на борту».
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
            padding: UiRect::new(px(12), px(12), px(66), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.58)),
        GlobalZIndex(12),
    ))
    .with_children(|shade| {
        shade
            .spawn((
                Node {
                    padding: UiRect::axes(px(14), px(14)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                },
                Skin(Look::Tile),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(style::heading(fonts, "Клады и жизнь на палубе", 17.5, style::GLASS_GOLD));
                    let mut close = style::action_button(hdr, fonts, "×", Look::Dark, 34.0, 18.0);
                    pressable(&mut close);
                    close.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<DeckPanelOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = false;
                            rebuild.0 = true;
                        },
                    );
                });

                // 1. Микро-событие на палубе
                style::glass_card(p).with_children(|card| {
                    card.spawn(style::heading(fonts, "Событие на борту", 14.5, GOLD));
                    card.spawn(text(
                        fonts,
                        if event_ready {
                            "У борта замечена бутылка с посланием и лодка контрабандиста!"
                        } else {
                            "На палубе спокойно · новое событие через пару часов"
                        },
                        false,
                        12.0,
                        PARCHMENT,
                    ));
                    let mut btn = style::action_button(
                        card,
                        fonts,
                        if event_ready { "Осмотреть борт!" } else { "Пока тихо" },
                        if event_ready { Look::Go } else { Look::Off },
                        36.0,
                        13.0,
                    );
                    if event_ready {
                        pressable(&mut btn);
                        btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached(do_deck_event);
                        });
                    }
                });

                // 2. Карта сокровищ
                style::glass_card(p).with_children(|card| {
                    card.spawn(style::heading(
                        fonts,
                        format!(
                            "Карта сокровищ ({}/{MAP_FRAGMENTS_NEED}) · найдено кладов: {}",
                            deck.map_fragments, deck.treasures_found
                        ),
                        14.0,
                        GOLD,
                    ));
                    card.spawn(text(
                        fonts,
                        "Обрывки падают за конвои, экспедиции и события на палубе. 4 обрывка открывают бой за Клад!",
                        false,
                        11.5,
                        style::TEXT_DIM,
                    ));
                    let mut btn = style::action_button(
                        card,
                        fonts,
                        if map_ready { "Отправиться за Кладом!" } else { "Нужно 4 обрывка" },
                        if map_ready { Look::Go } else { Look::Off },
                        36.0,
                        13.0,
                    );
                    if map_ready {
                        pressable(&mut btn);
                        btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached(start_treasure_hunt);
                        });
                    }
                });

                // 3. Ежедневный Наёмник
                style::glass_card(p).with_children(|card| {
                    card.spawn(style::heading(fonts, "Наёмник дня (1 бой/день)", 14.0, Color::srgb(0.54, 0.88, 0.96)));
                    if let Some(active) = &deck.active_merc {
                        let name = game.hero(active).map_or(active.as_str(), |h| h.name.as_str());
                        card.spawn(text(
                            fonts,
                            format!("На борту ждёт {name} — выйдет на помощь в следующем бою кампании/Бездны!"),
                            true,
                            12.0,
                            Color::srgb(0.56, 0.94, 0.66),
                        ));
                    } else if !merc_ready {
                        card.spawn(text(
                            fonts,
                            "Наёмник дня уже помогал сегодня — новый будет в 00:00 UTC",
                            false,
                            12.0,
                            style::TEXT_DIM,
                        ));
                    } else {
                        card.spawn(text(
                            fonts,
                            "Выберите героя в помощь на 1 сложный бой (усилит ваш отряд на +2 уровня!):",
                            false,
                            11.5,
                            style::TEXT_DIM,
                        ));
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
                        card.spawn(Node {
                            column_gap: px(6),
                            justify_content: JustifyContent::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            for h in choices {
                                let hid = h.id.clone();
                                let mut c = row.spawn((
                                    Node {
                                        padding: UiRect::axes(px(6), px(5)),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: px(3),
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(9)),
                                        ..default()
                                    },
                                    BackgroundColor(style::GLASS_SUB),
                                    BorderColor::all(style::GLASS_BORDER),
                                ));
                                c.with_children(|col| {
                                    col.spawn(style::medallion(assets, &h.id, 42.0, false));
                                    col.spawn(style::heading(fonts, &h.name, 11.5, PARCHMENT));
                                });
                                pressable(&mut c);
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
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let now_s = now();
    if !deck.deck_event_ready(now_s) {
        return;
    }
    let msg = deck.trigger_deck_event(now_s, &mut profile);
    sfx.write(Sfx("coin"));
    toast.show_long(&msg);
    rebuild.0 = true;
}

fn pick_daily_merc(
    In(hero_id): In<String>,
    mut deck: ResMut<DeckLife>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    if deck.hire_daily_merc(hero_id.clone(), today()) {
        let name = screen
            .data
            .hero(&hero_id)
            .map_or(hero_id.as_str(), |h| h.name.as_str());
        sfx.write(Sfx("ssr"));
        toast.show(&format!("Наёмник {name} готов помочь в следующем бою!"));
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
