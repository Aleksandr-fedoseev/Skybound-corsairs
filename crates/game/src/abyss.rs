//! Бездна облаков и экран «Активности».
//!
//! Бездна — бесконечная башня вниз: каждый этаж сложнее, каждый 10-й — босс. Награда за
//! этаж выдаётся один раз, при первом прохождении. Этажи собираются из правил
//! `data/abyss.json`, а не перечисляются вручную.

use bevy::prelude::*;
use game_data::abyss::AbyssFloors;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{BattleScreen, CustomFight, FightKind};
use crate::expeditions::{ExpeditionData, Expeditions};
use crate::menu::{BRASS, GOLD, PARCHMENT, Voyage, bottom_nav, pressable, spawn_toast, text};
use crate::save::now;
use crate::ship::{Ship, ShipData};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::view::Fonts;
use crate::weekly::Mode;

const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);

/// Вкладка главного экрана Активностей: 6 островов Архипелага или 4 режима Испытаний.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct HubTab(pub bool); // false = Архипелаг, true = Испытания

/// Раздел Активностей, открытый из карточки; `None` — список карточек.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActivitiesPage(pub Option<Page>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Event,
    Boss,
    Abyss,
    Ruins,
    Arena,
    Expeditions,
    Trials,
    Drift,
    Puzzles,
    Fleet,
}

#[derive(Resource, Deserialize)]
pub struct AbyssData {
    #[serde(flatten)]
    pub floors: AbyssFloors,
    pub silver: u32,
    pub silver_per_floor: u32,
    pub journals: u32,
    pub journals_per_floor: u32,
    /// Каждый такой этаж даёт лоции.
    pub charts_every: u32,
    pub charts: u32,
    pub boss_doubloons: u32,
    pub boss_figureheads: u32,
    pub details_per_floor: u32,
}

/// Что даёт этаж при первом прохождении.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FloorReward {
    pub silver: u32,
    pub journals: u32,
    pub charts: u32,
    pub doubloons: u32,
    pub figureheads: u32,
    pub details: u32,
}

impl AbyssData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/abyss.json"))
            .expect("data/abyss.json корректен")
    }

    pub fn is_boss(&self, floor: u32) -> bool {
        self.floors.is_boss(floor)
    }

    pub fn enemies(&self, floor: u32) -> Vec<(String, u32)> {
        self.floors.enemies(floor, crate::weekly::themes())
    }

    pub fn reward(&self, floor: u32) -> FloorReward {
        let boss = self.is_boss(floor);
        FloorReward {
            silver: self.silver + self.silver_per_floor * floor,
            journals: self.journals + self.journals_per_floor * floor,
            charts: if floor.is_multiple_of(self.charts_every) {
                self.charts
            } else {
                0
            },
            doubloons: if boss { self.boss_doubloons } else { 0 },
            figureheads: if boss { self.boss_figureheads } else { 0 },
            details: self.details_per_floor,
        }
    }

    pub fn fight(&self, floor: u32) -> CustomFight {
        let r = self.reward(floor);
        CustomFight {
            title: if self.is_boss(floor) {
                format!("Бездна · этаж {floor} · босс")
            } else {
                format!("Бездна · этаж {floor}")
            },
            kind: FightKind::Abyss(floor),
            enemies: self.enemies(floor),
            silver: r.silver,
            planks: 0,
            journals: r.journals,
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
        }
    }
}

/// Глубина, до которой игрок дошёл (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Abyss {
    pub best: u32,
}

/// Экран «Активности» надо собрать заново (экспедиция ушла, вернулась, тикнул таймер).
#[derive(Resource, Default)]
pub struct ActivitiesDirty(pub bool);

#[derive(Component)]
struct ActivitiesRoot;

#[derive(Component)]
struct ActivitiesScroll;

/// Парящий остров архипелага: плавно покачивается в небе.
#[derive(Component)]
struct FloatingIsland {
    base_top: f32,
    phase: f32,
}

/// Живые светящиеся частицы поверх полноэкранных постеров ивентов и Арены.
#[derive(Component)]
struct ActivityMote {
    base_x: f32,
    base_y: f32,
    speed: f32,
    sway: f32,
    phase: f32,
    alpha: f32,
}

/// Где прокручен список — чтобы пересборка экрана раз в секунду не сбрасывала его.
#[derive(Resource, Default)]
struct ScrollY(f32);

pub fn plugin(app: &mut App) {
    let initial_page = match std::env::var("SKYBOUND_ACTIVITY").as_deref() {
        Ok("event") => Some(Page::Event),
        Ok("boss") => Some(Page::Boss),
        Ok("abyss") => Some(Page::Abyss),
        Ok("ruins") => Some(Page::Ruins),
        Ok("arena") => Some(Page::Arena),
        Ok("expeditions") => Some(Page::Expeditions),
        Ok("trials") => Some(Page::Trials),
        Ok("drift") => Some(Page::Drift),
        Ok("puzzles") => Some(Page::Puzzles),
        Ok("fleet") => Some(Page::Fleet),
        _ => None,
    };
    let initial_hub = matches!(std::env::var("SKYBOUND_ACTIVITY").as_deref(), Ok("challenges"));
    app.insert_resource(AbyssData::bundled())
        .init_resource::<Abyss>()
        .init_resource::<ActivitiesDirty>()
        .init_resource::<ScrollY>()
        .insert_resource(HubTab(initial_hub))
        .insert_resource(ActivitiesPage(initial_page))
        .add_systems(OnEnter(Screen::Activities), spawn_activities)
        .add_systems(
            Update,
            (
                wheel_scroll,
                remember_scroll,
                tick_timers,
                animate_islands,
                rebuild_activities,
            )
                .chain()
                .run_if(in_state(Screen::Activities)),
        );
}

/// Всё, из чего собирается экран.
#[derive(bevy::ecs::system::SystemParam)]
struct View<'w> {
    assets: Res<'w, AssetServer>,
    fonts: Res<'w, Fonts>,
    data: Res<'w, AbyssData>,
    abyss: Res<'w, Abyss>,
    screen: Res<'w, BattleScreen>,
    exp_data: Res<'w, ExpeditionData>,
    exps: Res<'w, Expeditions>,
    ship: Res<'w, Ship>,
    ship_data: Res<'w, ShipData>,
    event_data: Res<'w, crate::events::EventData>,
    boss: (
        Res<'w, crate::boss::BossData>,
        Res<'w, crate::boss::WeeklyBoss>,
    ),
    weekly: Res<'w, crate::weekly::WeeklyRules>,
    scroll: Res<'w, ScrollY>,
    week_events: Res<'w, crate::events::WeekEvents>,
    profile: Res<'w, crate::menu::Profile>,
    roster: Res<'w, crate::crew::Roster>,
    page: Res<'w, ActivitiesPage>,
    hub_tab: Res<'w, HubTab>,
    ruins: (
        Res<'w, crate::ruins::RuinsData>,
        Res<'w, crate::ruins::Ruins>,
    ),
    arena: (
        Res<'w, crate::arena::ArenaData>,
        Res<'w, crate::arena::Arena>,
    ),
    progress: Res<'w, crate::menu::Progress>,
    power: crate::power::Power<'w>,
    trials: (
        Res<'w, crate::trials::TrialsData>,
        Res<'w, crate::trials::Trials>,
    ),
    wave3: (
        Res<'w, crate::drift::DriftData>,
        Res<'w, crate::drift::StormDrift>,
        Res<'w, crate::puzzles::PuzzleData>,
        Res<'w, crate::puzzles::Puzzles>,
        Res<'w, crate::fleet::FleetData>,
        Res<'w, crate::fleet::FleetProgress>,
        Res<'w, crate::fleet::FleetTab>,
    ),
}

fn spawn_activities(mut commands: Commands, view: View) {
    build(&mut commands, &view);
}

fn wheel_scroll(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut lists: Query<&mut ScrollPosition, With<ActivitiesScroll>>,
) {
    for ev in wheel.read() {
        let step = match ev.unit {
            bevy::input::mouse::MouseScrollUnit::Line => ev.y * 40.0,
            bevy::input::mouse::MouseScrollUnit::Pixel => ev.y,
        };
        for mut pos in &mut lists {
            pos.0.y = (pos.0.y - step).max(0.0);
        }
    }
}

fn remember_scroll(lists: Query<&ScrollPosition, With<ActivitiesScroll>>, mut y: ResMut<ScrollY>) {
    for pos in &lists {
        y.0 = pos.0.y;
    }
}

/// Пока экспедиции в пути, раз в секунду обновляем время до возвращения.
fn tick_timers(
    time: Res<Time>,
    exps: Res<Expeditions>,
    page: Res<ActivitiesPage>,
    mut acc: Local<f32>,
    mut dirty: ResMut<ActivitiesDirty>,
) {
    *acc += time.delta_secs();
    if *acc >= 1.0 {
        *acc = 0.0;
        if !exps.running.is_empty() && page.0 == Some(Page::Expeditions) {
            dirty.0 = true;
        }
    }
}

/// Плавное парение островов архипелага и живые искры поверх постеров ивентов.
fn animate_islands(
    time: Res<Time>,
    mut islands: Query<(&FloatingIsland, &mut Node), Without<ActivityMote>>,
    mut motes: Query<(&ActivityMote, &mut Node, &mut ImageNode), Without<FloatingIsland>>,
) {
    let t = time.elapsed_secs();
    for (island, mut node) in &mut islands {
        let dy = (t * 1.35 + island.phase).sin() * 3.5;
        node.top = px(island.base_top + dy);
    }
    for (m, mut node, mut img) in &mut motes {
        let cycle = (m.base_y - t * m.speed).rem_euclid(540.0);
        let y = 70.0 + cycle;
        let x = m.base_x + (t * 1.2 + m.phase).sin() * m.sway;
        let fade_bottom = ((540.0 - cycle) / 80.0).clamp(0.0, 1.0);
        let fade_top = (cycle / 90.0).clamp(0.0, 1.0);
        let twinkle = 0.60 + 0.40 * (t * 3.4 + m.phase).sin();
        node.left = px(x);
        node.top = px(y);
        img.color = img.color.with_alpha(m.alpha * fade_bottom * fade_top * twinkle);
    }
}

fn rebuild_activities(
    mut commands: Commands,
    mut dirty: ResMut<ActivitiesDirty>,
    roots: Query<Entity, With<ActivitiesRoot>>,
    view: View,
) {
    if !dirty.0 {
        return;
    }
    dirty.0 = false;
    for root in &roots {
        commands.entity(root).despawn();
    }
    build(&mut commands, &view);
}

fn build(commands: &mut Commands, view: &View) {
    let (assets, fonts, data, abyss, screen) = (
        &*view.assets,
        &*view.fonts,
        &*view.data,
        &*view.abyss,
        &*view.screen,
    );
    let floor = abyss.best + 1;
    let boats = crate::expeditions::boats(&view.exp_data, &view.ship, &view.ship_data);
    commands
        .spawn((
            ActivitiesRoot,
            DespawnOnExit(Screen::Activities),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|root| {
            // Уникальный полноэкранный арт-постер для ивентов недели, Арены, Дрейфа и Босса!
            let full_bg: Option<(&'static str, Color)> = match view.page.0 {
                Some(Page::Event) => match view.event_data.current() {
                    "blockade" => Some(("ui/bg_event_blockade.jpg", Color::srgb(1.0, 0.56, 0.28))),
                    "regatta" => Some(("ui/bg_event_regatta.jpg", style::GLASS_CYAN)),
                    "fair" => Some(("ui/bg_event_fair.jpg", GOLD)),
                    _ => None,
                },
                Some(Page::Arena) => Some(("ui/bg_arena.jpg", GOLD)),
                Some(Page::Drift | Page::Boss) => Some(("ui/bg_drift_storm.jpg", style::GLASS_CYAN)),
                _ => None,
            };
            if let Some((bg_path, mote_color)) = full_bg {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(bg_path),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                // Живые атмосферные искры поверх иллюстрации ивента/Арены.
                for i in 0..12 {
                    let f = i as f32;
                    let sz = 12.0 + (i % 4) as f32 * 5.0;
                    let bx = 24.0 + ((i * 73) % 492) as f32;
                    let by = ((i * 97) % 540) as f32;
                    let col = if i % 3 == 0 { GOLD } else { mote_color };
                    root.spawn((
                        ActivityMote {
                            base_x: bx,
                            base_y: by,
                            speed: 20.0 + (i % 4) as f32 * 8.0,
                            sway: 10.0 + (i % 3) as f32 * 7.0,
                            phase: f * 0.85,
                            alpha: 0.42 + (i % 3) as f32 * 0.14,
                        },
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(bx),
                            top: px(70.0 + by),
                            width: px(sz),
                            height: px(sz),
                            ..default()
                        },
                        ImageNode::new(assets.load("fx/glow.png")).with_color(col.with_alpha(0.4)),
                        Pickable::IGNORE,
                    ));
                }
            }
            style::top_bar(
                root,
                assets,
                fonts,
                &[
                    ("doubloons", view.profile.doubloons),
                    ("silver", view.profile.silver),
                    ("charts", view.profile.charts),
                ],
            );
            if let Some(page) = view.page.0 {
                let is_poster_page = matches!(page, Page::Event | Page::Arena);
                if !is_poster_page {
                    let title = match page {
                        Page::Event => view.event_data.current_name().to_string(),
                        Page::Boss => view.boss.0.name.clone(),
                        Page::Abyss => "Бездна облаков".to_string(),
                        Page::Ruins => view.ruins.0.name.clone(),
                        Page::Arena => view.arena.0.name.clone(),
                        Page::Expeditions => "Экспедиции".to_string(),
                        Page::Trials => "Стихийные башни".to_string(),
                        Page::Drift => "Штормовой дрейф".to_string(),
                        Page::Puzzles => "Испытания тактика".to_string(),
                        Page::Fleet => "Шторм и Флотилия".to_string(),
                    };
                    style::title(root, fonts, &title, 56.0);
                }
                let id = match page {
                    Page::Event => view.event_data.current(),
                    Page::Boss => "boss",
                    Page::Abyss => "abyss",
                    Page::Ruins => "ruins",
                    Page::Arena => "arena",
                    Page::Expeditions => "expeditions",
                    Page::Trials | Page::Drift | Page::Puzzles | Page::Fleet => "abyss",
                };
                crate::help::corner(root, fonts, id, 60.0, 12.0);
                back_button(root, fonts);
                section_page(root, view, page, floor, boats);
            } else {
                // В шапке экрана — чистый переключатель «Архипелаг | Испытания» без перекрытия островов.
                hub_switcher(root, fonts, view.hub_tab.0);
                if view.hub_tab.0 {
                    challenges_hub(root, view);
                } else {
                    hub(root, view, floor, boats);
                }
            }
            bottom_nav(root, assets, fonts, Screen::Activities);
            spawn_toast(root, fonts);
        });
    let _ = (data, screen);
}

/// Небесный архипелаг (вариант B): 6 парящих островов-ориентиров прямо на живом небе.
fn hub(root: &mut ChildSpawnerCommands, view: &View, floor: u32, boats: u32) {
    let (assets, fonts) = (&*view.assets, &*view.fonts);
    let now = now();
    let back = view
        .exps
        .running
        .iter()
        .filter(|r| now >= r.ends_at)
        .count();

    // Пунктирные воздушные маршруты между островами архипелага.
    let routes = [
        ([248.0_f32, 238.0], [310.0, 232.0], [340.0, 272.0], 8usize),
        ([320.0, 344.0], [260.0, 368.0], [216.0, 412.0], 9),
        ([214.0, 470.0], [274.0, 492.0], [320.0, 512.0], 9),
        ([316.0, 578.0], [258.0, 610.0], [220.0, 648.0], 9),
        ([222.0, 706.0], [274.0, 724.0], [308.0, 746.0], 8),
    ];
    for (p0, ctrl, p1, steps) in routes {
        flight_route(root, p0, ctrl, p1, steps);
    }

    let (boss_left, boss_total) = crate::boss::attempts(&view.boss.0, &view.boss.1);
    let ruins_badge = ruins_badge(view);
    let arena_badge = arena_badge(view);
    let exp_badge = if back > 0 {
        Badge {
            text: format!("! Забрать · {back}"),
            bg: Color::srgb(0.84, 0.56, 0.12),
            fg: Color::srgb(0.14, 0.08, 0.03),
            locked: false,
            highlight: true,
        }
    } else {
        let free = boats.saturating_sub(view.exps.running.len() as u32);
        Badge {
            text: format!("{free}/{boats}"),
            bg: Color::srgb(0.56, 0.36, 0.14),
            fg: BRIGHT,
            locked: false,
            highlight: false,
        }
    };

    let islands = [
        IslandCard {
            art: "ui/island_event.png",
            title: "ИВЕНТ НЕДЕЛИ",
            subtitle: Some(view.event_data.current_name().to_string()),
            badge: Badge {
                text: short_days_left(crate::events::week_left()),
                bg: Color::srgb(0.76, 0.49, 0.12),
                fg: Color::WHITE,
                locked: false,
                highlight: true,
            },
            page: Page::Event,
            center_x: 166.0,
            top: 112.0,
            img_w: 190.0,
            img_h: 192.0,
            phase: 0.0,
        },
        IslandCard {
            art: "ui/island_boss.png",
            title: "БОСС НЕДЕЛИ",
            subtitle: None,
            badge: Badge {
                text: format!("{boss_left}/{boss_total}"),
                bg: if boss_left > 0 {
                    Color::srgb(0.74, 0.18, 0.18)
                } else {
                    Color::srgb(0.28, 0.24, 0.22)
                },
                fg: Color::WHITE,
                locked: false,
                highlight: boss_left > 0,
            },
            page: Page::Boss,
            center_x: 392.0,
            top: 188.0,
            img_w: 180.0,
            img_h: 202.0,
            phase: 1.1,
        },
        IslandCard {
            art: "ui/island_abyss.png",
            title: "БЕЗДНА",
            subtitle: None,
            badge: Badge {
                text: format!("Этаж {floor}"),
                bg: Color::srgb(0.12, 0.52, 0.62),
                fg: Color::WHITE,
                locked: false,
                highlight: false,
            },
            page: Page::Abyss,
            center_x: 140.0,
            top: 342.0,
            img_w: 178.0,
            img_h: 200.0,
            phase: 2.2,
        },
        IslandCard {
            art: "ui/island_ruins.png",
            title: "РУИНЫ",
            subtitle: None,
            badge: ruins_badge,
            page: Page::Ruins,
            center_x: 388.0,
            top: 426.0,
            img_w: 186.0,
            img_h: 192.0,
            phase: 3.3,
        },
        IslandCard {
            art: "ui/island_arena.png",
            title: "АРЕНА",
            subtitle: None,
            badge: arena_badge,
            page: Page::Arena,
            center_x: 146.0,
            top: 580.0,
            img_w: 196.0,
            img_h: 178.0,
            phase: 4.4,
        },
        IslandCard {
            art: "ui/island_expeditions.png",
            title: "ЭКСПЕДИЦИИ",
            subtitle: None,
            badge: exp_badge,
            page: Page::Expeditions,
            center_x: 378.0,
            top: 668.0,
            img_w: 202.0,
            img_h: 178.0,
            phase: 5.5,
        },
    ];

    for card in islands {
        spawn_island(root, assets, fonts, card);
    }
}

/// Двухвкладочный переключатель в шапке Активностей: «Архипелаг» и «Испытания».
fn hub_switcher(root: &mut ChildSpawnerCommands, fonts: &Fonts, on_challenges: bool) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(58),
            left: px(76),
            right: px(76),
            height: px(44),
            padding: UiRect::all(px(3)),
            column_gap: px(4),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(style::GLASS_BG),
        BorderColor::all(style::GLASS_BORDER),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.45), px(0), px(3), px(0), px(10)),
    ))
    .with_children(|bar| {
        for (is_ch, label) in [(false, "Архипелаг"), (true, "Испытания")] {
            let active = is_ch == on_challenges;
            let mut b = bar.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if active { Look::TabOn } else { Look::TabOff }),
            ));
            b.with_child(style::heading(
                fonts,
                label,
                15.0,
                if active { Color::WHITE } else { PARCHMENT },
            ));
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut tab: ResMut<HubTab>,
                      mut dirty: ResMut<ActivitiesDirty>| {
                    if tab.0 != is_ch {
                        tab.0 = is_ch;
                        dirty.0 = true;
                    }
                },
            );
        }
    });
}

/// Вкладка «Испытания»: 4 больших парящих острова на живом небе (как родной «Архипелаг»).
fn challenges_hub(root: &mut ChildSpawnerCommands, view: &View) {
    let (assets, fonts) = (&*view.assets, &*view.fonts);
    let cleared = view.progress.cleared;

    // Воздушные пунктирные маршруты между 4 островами Испытаний.
    let routes = [
        ([232.0_f32, 260.0], [298.0, 264.0], [336.0, 326.0], 8usize),
        ([316.0, 418.0], [250.0, 456.0], [212.0, 504.0], 9),
        ([216.0, 594.0], [282.0, 622.0], [330.0, 668.0], 8),
    ];
    for (p0, ctrl, p1, steps) in routes {
        flight_route(root, p0, ctrl, p1, steps);
    }

    let trials_done: u32 = view.trials.1.best.values().sum();
    let trials_max = view.trials.0.max_floor * view.trials.0.towers.len() as u32;
    let trials_locked = cleared < view.trials.0.unlock_cleared;
    let trials_badge = if trials_locked {
        Badge {
            text: format!("Этап {}", view.trials.0.unlock_cleared),
            bg: Color::srgb(0.24, 0.24, 0.28),
            fg: PARCHMENT,
            locked: true,
            highlight: false,
        }
    } else {
        Badge {
            text: format!("{trials_done}/{trials_max}"),
            bg: Color::srgb(0.16, 0.56, 0.44),
            fg: Color::WHITE,
            locked: false,
            highlight: false,
        }
    };

    let drift_badge = match &view.wave3.1.run {
        Some(r) => Badge {
            text: format!("Шаг {}/{}", r.step, view.wave3.0.total_steps),
            bg: Color::srgb(0.14, 0.52, 0.72),
            fg: Color::WHITE,
            locked: false,
            highlight: true,
        },
        None => Badge {
            text: "Старт!".to_string(),
            bg: Color::srgb(0.84, 0.56, 0.12),
            fg: Color::srgb(0.14, 0.08, 0.03),
            locked: false,
            highlight: true,
        },
    };

    let puzzles_done = view.wave3.3.solved.len();
    let puzzles_total = view.wave3.2.puzzles.len();
    let puzzles_badge = Badge {
        text: format!("{puzzles_done}/{puzzles_total}"),
        bg: Color::srgb(0.76, 0.48, 0.12),
        fg: Color::WHITE,
        locked: false,
        highlight: puzzles_done < puzzles_total,
    };

    let fleet_done = view.wave3.5.hard_cleared.len() + view.wave3.5.raids_cleared.len();
    let fleet_total = view.wave3.4.hard_routes.len() + view.wave3.4.fleet_raids.len();
    let fleet_locked = cleared < view.wave3.4.hard_unlock_cleared;
    let fleet_badge = if fleet_locked {
        Badge {
            text: format!("Этап {}", view.wave3.4.hard_unlock_cleared),
            bg: Color::srgb(0.24, 0.24, 0.28),
            fg: PARCHMENT,
            locked: true,
            highlight: false,
        }
    } else {
        Badge {
            text: format!("{fleet_done}/{fleet_total}"),
            bg: Color::srgb(0.68, 0.24, 0.28),
            fg: Color::WHITE,
            locked: false,
            highlight: false,
        }
    };

    let islands = [
        IslandCard {
            art: "ui/island_trials.png",
            title: "БАШНИ СТИХИЙ",
            subtitle: None,
            badge: trials_badge,
            page: Page::Trials,
            center_x: 158.0,
            top: 122.0,
            img_w: 196.0,
            img_h: 238.0,
            phase: 0.2,
        },
        IslandCard {
            art: "ui/island_drift.png",
            title: "ШТОРМОВОЙ ДРЕЙФ",
            subtitle: None,
            badge: drift_badge,
            page: Page::Drift,
            center_x: 382.0,
            top: 238.0,
            img_w: 214.0,
            img_h: 228.0,
            phase: 1.5,
        },
        IslandCard {
            art: "ui/island_puzzles.png",
            title: "ПАЛУБА ТАКТИКА",
            subtitle: None,
            badge: puzzles_badge,
            page: Page::Puzzles,
            center_x: 156.0,
            top: 452.0,
            img_w: 220.0,
            img_h: 208.0,
            phase: 2.8,
        },
        IslandCard {
            art: "ui/island_fleet.png",
            title: "ФЛОТИЛИЯ 2×4",
            subtitle: None,
            badge: fleet_badge,
            page: Page::Fleet,
            center_x: 380.0,
            top: 576.0,
            img_w: 218.0,
            img_h: 222.0,
            phase: 4.1,
        },
    ];

    for card in islands {
        spawn_island(root, assets, fonts, card);
    }
}

struct Badge {
    text: String,
    bg: Color,
    fg: Color,
    locked: bool,
    highlight: bool,
}

struct IslandCard {
    art: &'static str,
    title: &'static str,
    subtitle: Option<String>,
    badge: Badge,
    page: Page,
    center_x: f32,
    top: f32,
    img_w: f32,
    img_h: f32,
    phase: f32,
}

/// Пунктирная дуга воздушного маршрута между двумя островами.
fn flight_route(
    root: &mut ChildSpawnerCommands,
    p0: [f32; 2],
    ctrl: [f32; 2],
    p1: [f32; 2],
    steps: usize,
) {
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * p0[0] + 2.0 * u * t * ctrl[0] + t * t * p1[0];
        let y = u * u * p0[1] + 2.0 * u * t * ctrl[1] + t * t * p1[1];
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(x - 2.5),
                top: px(y - 2.5),
                width: px(5.0),
                height: px(5.0),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 0.94, 0.78, 0.72)),
            BoxShadow::new(
                Color::srgba(0.18, 0.12, 0.06, 0.45),
                px(0),
                px(1),
                px(0),
                px(2),
            ),
            Pickable::IGNORE,
        ));
    }
}

/// Один кликабельный парящий остров с табличкой названия и цветным значком состояния.
fn spawn_island(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    card: IslandCard,
) {
    let box_w = card.img_w.max(230.0);
    let left = (card.center_x - box_w * 0.5).clamp(4.0, 536.0 - box_w);
    let locked = card.badge.locked;
    let highlight = card.badge.highlight;
    let go = card.page;

    let mut island = root.spawn((
        FloatingIsland {
            base_top: card.top,
            phase: card.phase,
        },
        Node {
            position_type: PositionType::Absolute,
            left: px(left),
            top: px(card.top),
            width: px(box_w),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
    ));
    island.with_children(|col| {
        let mut sprite = ImageNode::new(assets.load(card.art));
        if locked {
            sprite.color = Color::srgba(0.68, 0.72, 0.80, 0.88);
        }
        col.spawn((
            Node {
                width: px(card.img_w),
                height: px(card.img_h),
                ..default()
            },
            sprite,
            Pickable::IGNORE,
        ));
        // Табличка названия и состояния под основанием острова.
        col.spawn((
            Node {
                margin: UiRect::top(px(-14)),
                padding: UiRect::new(px(10), px(5), px(4), px(4)),
                column_gap: px(7),
                align_items: AlignItems::Center,
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.16, 0.11, 0.07, 0.94)),
            BorderColor::all(if highlight { GOLD } else { BRASS }),
            BoxShadow::new(
                if highlight {
                    Color::srgba(1.0, 0.76, 0.22, 0.40)
                } else {
                    Color::srgba(0.0, 0.0, 0.0, 0.55)
                },
                px(0),
                px(3),
                px(0),
                px(8),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|plate| {
            plate.spawn(style::heading(
                fonts,
                card.title,
                13.5,
                if locked { PARCHMENT } else { BRIGHT },
            ));
            plate
                .spawn((
                    Node {
                        padding: UiRect::axes(px(7), px(2)),
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(card.badge.bg),
                    Pickable::IGNORE,
                ))
                .with_children(|b| {
                    if locked {
                        b.spawn((
                            Node {
                                width: px(12),
                                height: px(12),
                                ..default()
                            },
                            ImageNode::new(assets.load("ui/icon_lock.png")),
                            Pickable::IGNORE,
                        ));
                    }
                    b.spawn(style::heading(fonts, card.badge.text, 12.5, card.badge.fg));
                });
        });

        if let Some(sub) = card.subtitle {
            col.spawn((
                Node {
                    margin: UiRect::top(px(3)),
                    padding: UiRect::axes(px(8), px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.10, 0.08, 0.06, 0.72)),
                Pickable::IGNORE,
            ))
            .with_child(text(fonts, sub, false, 11.0, PARCHMENT));
        }
    });
    pressable(&mut island);
    island.observe(
        move |_: On<PointerClick>,
              mut page: ResMut<ActivitiesPage>,
              mut dirty: ResMut<ActivitiesDirty>| {
            page.0 = Some(go);
            dirty.0 = true;
        },
    );
}

fn short_days_left(secs: u64) -> String {
    let days = secs / 86_400;
    if days > 0 {
        let word = match (days % 10, days % 100) {
            (1, n) if n != 11 => "день",
            (2..=4, n) if !(12..=14).contains(&n) => "дня",
            _ => "дней",
        };
        format!("{days} {word}")
    } else {
        let hours = (secs / 3600).max(1);
        let word = match (hours % 10, hours % 100) {
            (1, n) if n != 11 => "час",
            (2..=4, n) if !(12..=14).contains(&n) => "часа",
            _ => "часов",
        };
        format!("{hours} {word}")
    }
}

fn ruins_badge(view: &View) -> Badge {
    let (data, ruins) = (&*view.ruins.0, &*view.ruins.1);
    if view.progress.cleared < data.unlock_cleared {
        return Badge {
            text: "Глава 2".into(),
            bg: Color::srgb(0.24, 0.22, 0.22),
            fg: PARCHMENT,
            locked: true,
            highlight: false,
        };
    }
    let this_week = ruins.week == crate::events::week();
    let text = match ruins.run.as_ref().filter(|_| this_week) {
        Some(r) => format!("Этаж {}", r.floor),
        None => format!("{}/{}", if this_week { ruins.best } else { 0 }, data.depth()),
    };
    Badge {
        text,
        bg: Color::srgb(0.18, 0.56, 0.28),
        fg: Color::WHITE,
        locked: false,
        highlight: false,
    }
}

fn arena_badge(view: &View) -> Badge {
    let (data, arena) = (&*view.arena.0, &*view.arena.1);
    if view.progress.cleared < data.unlock_cleared {
        return Badge {
            text: "Глава 2".into(),
            bg: Color::srgb(0.24, 0.22, 0.22),
            fg: PARCHMENT,
            locked: true,
            highlight: false,
        };
    }
    let mut a = arena.clone();
    a.roll(data, crate::save::today());
    if a.pending > 0 {
        return Badge {
            text: format!("! {}", a.pending),
            bg: Color::srgb(0.84, 0.56, 0.12),
            fg: Color::srgb(0.14, 0.08, 0.03),
            locked: false,
            highlight: true,
        };
    }
    Badge {
        text: format!("{}", a.rating),
        bg: Color::srgb(0.46, 0.24, 0.68),
        fg: Color::WHITE,
        locked: false,
        highlight: false,
    }
}

fn back_button(root: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let mut button = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(58),
            left: px(10),
            height: px(40),
            padding: UiRect::horizontal(px(14)),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
        GlobalZIndex(2),
    ));
    button.with_child(style::heading(fonts, "« Назад", 15.0, BRIGHT));
    pressable(&mut button);
    button.observe(
        |_: On<PointerClick>,
         mut page: ResMut<ActivitiesPage>,
         mut dirty: ResMut<ActivitiesDirty>,
         mut scroll: ResMut<ScrollY>| {
            page.0 = None;
            scroll.0 = 0.0;
            dirty.0 = true;
        },
    );
}

/// Открытый раздел: прокручиваемый список с одной секцией.
fn section_page(root: &mut ChildSpawnerCommands, view: &View, page: Page, floor: u32, boats: u32) {
    let (fonts, data, screen) = (&*view.fonts, &*view.data, &*view.screen);
    // Список прокручивается колесом и пальцем: на Арене шапка поднята на уровень «Назад» / «?»,
    // чтобы все соперники и кнопка смены помещались без скролла.
    let top_y = match page {
        Page::Arena => 58.0,
        Page::Event => 98.0,
        _ => 108.0,
    };
    let mut list = root.spawn((
        ActivitiesScroll,
        Node {
            position_type: PositionType::Absolute,
            top: px(top_y),
            left: px(10),
            right: px(10),
            bottom: px(88),
            padding: UiRect::vertical(px(4)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        ScrollPosition(Vec2::new(0.0, view.scroll.0)),
    ));
    list.observe(
        |ev: On<PointerDrag>, mut lists: Query<&mut ScrollPosition, With<ActivitiesScroll>>| {
            for mut pos in &mut lists {
                pos.0.y = (pos.0.y - ev.delta.y).max(0.0);
            }
        },
    );
    list.with_children(|col| match page {
        Page::Event => {
            let owned: Vec<(String, String)> = screen
                .data
                .heroes
                .iter()
                .filter(|h| view.roster.owns(&h.id))
                .map(|h| (h.id.clone(), h.name.clone()))
                .collect();
            crate::events::event_card(
                col,
                &view.assets,
                fonts,
                &view.event_data,
                &view.week_events,
                &view.profile,
                &owned,
                (view.progress.cleared, &view.roster.team),
                crate::boss::recommended(&screen.data, &view.progress),
            );
        }
        Page::Boss => crate::boss::card(
            col,
            &view.assets,
            fonts,
            (&view.boss.0, &view.boss.1),
            &screen.data,
            &view.progress,
        ),
        Page::Abyss => abyss_card(
            col,
            &view.assets,
            fonts,
            (data, &view.weekly),
            floor,
            &view.power,
        ),
        Page::Ruins => crate::ruins::section(
            col,
            &view.assets,
            fonts,
            (&view.ruins.0, view.weekly.chip(Mode::Ruins)),
            &view.ruins.1,
            screen,
            view.progress.cleared,
            &view.roster.team,
        ),
        Page::Arena => {
            let heroes: Vec<String> = screen.data.heroes.iter().map(|h| h.id.clone()).collect();
            crate::arena::section(
                col,
                &view.assets,
                fonts,
                &view.arena.0,
                &view.arena.1,
                &heroes,
                crate::arena::team_level(&view.roster),
                view.progress.cleared,
                view.profile.silver,
                (&screen.data, view.power.team()),
            );
        }
        Page::Expeditions => crate::expeditions::section(
            col,
            &view.assets,
            fonts,
            &view.exp_data,
            &view.exps,
            boats,
            &view.roster,
            screen,
            now(),
        ),
        Page::Trials => crate::trials::section(
            col,
            &view.assets,
            fonts,
            &view.trials.0,
            &view.trials.1,
            &view.roster,
            &screen.data,
            view.progress.cleared,
        ),
        Page::Drift => crate::drift::section(
            col,
            &view.assets,
            fonts,
            &view.wave3.0,
            &view.wave3.1,
            &screen.data,
        ),
        Page::Puzzles => crate::puzzles::section(
            col,
            &view.assets,
            fonts,
            &view.wave3.2,
            &view.wave3.3,
        ),
        Page::Fleet => crate::fleet::section(
            col,
            &view.assets,
            fonts,
            &view.wave3.4,
            &view.wave3.5,
            *view.wave3.6,
            &view.roster,
            view.progress.cleared,
        ),
    });
}

fn abyss_card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    (data, weekly): (&AbyssData, &crate::weekly::WeeklyRules),
    floor: u32,
    power: &crate::power::Power,
) {
    let ids: Vec<String> = data.enemies(floor).into_iter().map(|(id, _)| id).collect();
    let is_boss = data.is_boss(floor);
    let rule = weekly.chip(Mode::Abyss);

    // 0. Парящая башня Бездны поверх облаков
    col.spawn(Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        margin: UiRect::bottom(px(-4)),
        ..default()
    })
    .with_child((
        Node {
            width: px(124),
            height: px(138),
            ..default()
        },
        ImageNode::new(assets.load("ui/island_abyss.png")),
        style::UiFloat::new(0.5, 4.5),
        Pickable::IGNORE,
    ));

    // 1. Карточка текущего этажа в витражном стиле с бирюзовым/босс-акцентом.
    let (card_border, card_shadow) = if is_boss {
        (
            Color::srgb(0.90, 0.36, 0.30),
            Color::srgba(0.85, 0.24, 0.20, 0.35),
        )
    } else {
        (style::GLASS_CYAN, Color::srgba(0.22, 0.72, 0.90, 0.26))
    };
    style::glass_card_styled(col, card_border, card_shadow).with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|left| {
                left.spawn(style::heading(
                    fonts,
                    format!("Этаж {floor}"),
                    23.0,
                    style::GLASS_GOLD,
                ));
                if is_boss {
                    style::tag(
                        left,
                        fonts,
                        "БОСС",
                        Color::srgba(0.62, 0.16, 0.16, 0.90),
                        Color::srgb(0.95, 0.44, 0.36),
                        Color::WHITE,
                    );
                }
            });
            style::tag(
                hdr,
                fonts,
                rule.0,
                Color::srgba(0.10, 0.24, 0.36, 0.85),
                rule.1,
                Color::WHITE,
            );
        });

        crate::map::enemies_row(card, assets, fonts, &ids, None, PARCHMENT);

        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(5)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|box_| {
                style::costs(
                    box_,
                    assets,
                    fonts,
                    &floor_items(data, floor),
                    14.0,
                    Color::WHITE,
                );
            });
            crate::power::need_chip(
                row,
                assets,
                fonts,
                power.recommended(data.floors.squad_level(floor)),
                power.team(),
            );
        });

        let mut go = style::action_button(card, fonts, "Подняться", Look::Go, 48.0, 18.5);
        pressable(&mut go);
        go.observe(
            move |_: On<PointerClick>,
                  data: Res<AbyssData>,
                  weekly: Res<crate::weekly::WeeklyRules>,
                  mut voyage: ResMut<Voyage>,
                  mut requests: MessageWriter<VoyageRequest>| {
                let mut fight = data.fight(floor);
                weekly.apply(Mode::Abyss, &mut fight);
                *voyage = Voyage {
                    stage: None,
                    custom: Some(fight),
                    from: Screen::Activities,
                };
                requests.write(VoyageRequest);
            },
        );
    });

    // 2. Вертикальная лестница этажей впереди поверх живого неба.
    col.spawn((
        Node {
            margin: UiRect::new(px(4), px(0), px(4), px(0)),
            ..default()
        },
        style::heading(fonts, "Впереди", 16.0, BRIGHT),
    ));

    col.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(6),
        ..default()
    })
    .with_children(|ladder| {
        let end = floor + 7;
        for f in floor + 1..=end {
            let boss = data.is_boss(f);
            let charts = !boss && f.is_multiple_of(data.charts_every);
            let is_last = f == end;

            ladder
                .spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    // Левая колонка: вертикальная эфирная линия и узел этажа.
                    row.spawn(Node {
                        width: px(22),
                        height: px(42),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|rail| {
                        // Верхняя и нижняя половины соединительной линии.
                        rail.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: px(-4),
                                bottom: px(if is_last { 21 } else { -4 }),
                                width: px(2),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.32, 0.82, 0.96, 0.52)),
                        ));
                        let (dot_sz, dot_bg, dot_border) = if boss {
                            (
                                18.0,
                                Color::srgb(0.76, 0.22, 0.20),
                                style::GLASS_GOLD,
                            )
                        } else if charts {
                            (
                                14.0,
                                style::GLASS_CYAN,
                                Color::WHITE,
                            )
                        } else {
                            (
                                10.0,
                                Color::srgb(0.18, 0.44, 0.58),
                                style::GLASS_CYAN,
                            )
                        };
                        rail.spawn((
                            Node {
                                width: px(dot_sz),
                                height: px(dot_sz),
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(dot_bg),
                            BorderColor::all(dot_border),
                        ));
                    });

                    // Правая строка этажа: витражная карточка с подсветкой вех и боссов.
                    let (row_bg, row_border) = if boss {
                        (
                            Color::srgba(0.38, 0.11, 0.14, 0.88),
                            style::GLASS_GOLD,
                        )
                    } else if charts {
                        (
                            Color::srgba(0.08, 0.24, 0.34, 0.88),
                            style::GLASS_CYAN,
                        )
                    } else {
                        (
                            Color::srgba(0.06, 0.10, 0.18, 0.84),
                            style::GLASS_BORDER_SOFT,
                        )
                    };
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: px(42),
                            padding: UiRect::horizontal(px(12)),
                            column_gap: px(8),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(if boss || charts { 1.5 } else { 1.0 })),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                        BackgroundColor(row_bg),
                        BorderColor::all(row_border),
                    ))
                    .with_children(|card| {
                        card.spawn(style::heading(
                            fonts,
                            format!("Этаж {f}"),
                            15.5,
                            if boss {
                                style::GLASS_GOLD
                            } else if charts {
                                Color::srgb(0.76, 0.96, 1.0)
                            } else {
                                BRIGHT
                            },
                        ));
                        if boss {
                            style::tag(
                                card,
                                fonts,
                                "БОСС",
                                Color::srgba(0.68, 0.16, 0.16, 0.92),
                                Color::srgb(0.98, 0.56, 0.42),
                                Color::WHITE,
                            );
                        }
                        card.spawn(Node {
                            flex_grow: 1.0,
                            ..default()
                        });
                        style::costs(
                            card,
                            assets,
                            fonts,
                            &floor_items(data, f),
                            13.0,
                            if boss { style::GLASS_GOLD } else { PARCHMENT },
                        );
                    });
                });
        }
    });
}

/// Награда этажа иконками.
fn floor_items(data: &AbyssData, floor: u32) -> Vec<(&'static str, u32)> {
    let r = data.reward(floor);
    [
        ("silver", r.silver),
        ("journals", r.journals),
        ("details", r.details),
        ("charts", r.charts),
        ("doubloons", r.doubloons),
        ("figureheads", r.figureheads),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeper_is_harder() {
        let data = AbyssData::bundled();
        let lvl = |f: u32| data.enemies(f).iter().map(|(_, l)| *l).max().unwrap();
        assert!(lvl(20) > lvl(2));
        assert!(data.enemies(25).len() >= data.enemies(1).len());
        // Глубже таблицы уровней Бездна тоже растёт.
        let known = data.floors.levels.len() as u32;
        assert!(lvl(known + 1) > lvl(known + 1 - data.floors.levels_cycle));
        assert!(lvl(known + 200) > lvl(known));
    }

    #[test]
    fn boss_every_tenth_floor() {
        let data = AbyssData::bundled();
        assert!(
            data.enemies(10)
                .iter()
                .any(|(id, _)| *id == data.floors.boss)
        );
        assert!(
            !data
                .enemies(9)
                .iter()
                .any(|(id, _)| *id == data.floors.boss)
        );
        assert!(data.reward(10).doubloons > 0);
        assert_eq!(data.reward(9).doubloons, 0);
    }
}
