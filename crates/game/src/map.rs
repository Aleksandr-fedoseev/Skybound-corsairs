//! Карта: все главы — одно полотно, листается снизу вверх (глава 1 внизу). Небо живое: облака,
//! птицы, ветер, вихрь — `map_sky`.
//!
//! Пройденные этапы можно перепроходить, следующий подсвечен, остальные закрыты. Закрытые главы
//! видны сквозь туман. Тап по этапу открывает карточку с врагами и кнопкой «В бой»; после боя
//! игрок возвращается на карту к следующему этапу.

use bevy::prelude::*;
use serde::Deserialize;

use crate::Screen;
use crate::battle_screen::BattleScreen;
use crate::convoys::{ConvoyData, Convoys};
use crate::map_sky::{self, MapTheme};
use crate::menu::{
    GOLD, MUTED, MenuData, PARCHMENT, Progress, Toast, Voyage, bottom_nav, pressable, spawn_toast,
    text,
};
use crate::ship::clock;
use crate::story::VoyageRequest;
use crate::style::{Look, Skin};
use crate::view::Fonts;

/// Медальоны этапов (высота, ширина — по картинке с крыльями).
const NODE: f32 = 62.0;
const BOSS_NODE: f32 = 84.0;
/// Следующий этап пульсирует: период (с) и размах (доля размера).
const PULSE_PERIOD: f32 = 1.4;
const PULSE: f32 = 0.08;
/// Нижняя навигация закрывает низ экрана — полотно кончается над ней.
const NAV_H: f32 = 86.0;
const VIEWPORT_H: f32 = crate::HEIGHT - NAV_H;
/// Куда на экране ставить этап при фокусе: над карточкой.
const FOCUS_Y: f32 = 400.0;
/// Палец сдвинулся дальше — это прокрутка, а не тап.
const DRAG_THRESHOLD: f32 = 12.0;
/// Инерция после броска пальцем: затухание (1/с) и плавный подлёт к цели (1/с).
const FRICTION: f32 = 4.0;
const GLIDE: f32 = 7.0;
/// Колесо мыши: пикселей на строку.
const WHEEL_LINE: f32 = 60.0;

/// Карта: `data/map.json`. Главы снизу вверх, между соседними — шов-переход. Координаты точек —
/// в полотне главы `540 × height` (0 — верх главы).
#[derive(Resource, Deserialize)]
pub struct MapData {
    pub chapters: Vec<ChapterMap>,
    /// Гряда с проходом между главой i и i+1 (снизу вверх).
    #[serde(default)]
    pub passes: Vec<Pass>,
}

#[derive(Deserialize)]
pub struct ChapterMap {
    pub title: String,
    pub background: String,
    pub height: f32,
    #[serde(default)]
    pub theme: MapTheme,
    #[serde(default)]
    pub storm: Option<Pos>,
    /// Где на этой карте Торговый путь; без поля — как в `convoys.json`.
    #[serde(default)]
    pub convoy: Option<Pos>,
    pub stages: Vec<StageSpot>,
}

/// Гряда с проходом между главами (tools/sprites/map_passes.py): рисунок во всю ширину высотой
/// `height`, строки `core` — сплошная середина. Между главами промежуток в высоту середины без
/// запаса, стык глав спрятан в ней, вершины гряды заходят на верхнюю главу, обрывы — на нижнюю.
#[derive(Deserialize)]
pub struct Pass {
    pub image: String,
    pub height: f32,
    pub core: [f32; 2],
}

/// Запас от краёв сплошной середины гряды до стыка глав.
const PASS_INSET: f32 = 6.0;

impl Pass {
    fn gap(&self) -> f32 {
        (self.core[1] - self.core[0] - 2.0 * PASS_INSET).max(0.0)
    }
}

#[derive(Deserialize, Clone, Copy)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

#[derive(Deserialize)]
pub struct StageSpot {
    pub id: String,
    pub x: f32,
    pub y: f32,
}

impl MapData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/map.json"))
            .expect("data/map.json корректен")
    }

    /// Глава, в которой этап `id`.
    fn chapter_of(&self, id: &str) -> usize {
        self.chapters
            .iter()
            .position(|c| c.stages.iter().any(|s| s.id == id))
            .unwrap_or(0)
    }

    /// Глава открыта, когда открыт её первый этап.
    fn open(&self, chapter: usize, stages: &[game_data::StageDef], cleared: usize) -> bool {
        let Some(first) = self.chapters.get(chapter).and_then(|c| c.stages.first()) else {
            return false;
        };
        stages
            .iter()
            .position(|s| s.id == first.id)
            .is_some_and(|i| i <= cleared)
    }

    fn gap(&self, below: usize) -> f32 {
        self.passes.get(below).map_or(0.0, Pass::gap)
    }

    /// Верх каждой главы на общем полотне и высота полотна. Последняя глава — наверху.
    fn layout(&self) -> (Vec<f32>, f32) {
        let n = self.chapters.len();
        let mut tops = vec![0.0; n];
        let mut y = 0.0;
        for c in (0..n).rev() {
            tops[c] = y;
            y += self.chapters[c].height + if c > 0 { self.gap(c - 1) } else { 0.0 };
        }
        (tops, y)
    }

    /// Этап на общем полотне: (глава, y).
    fn stage_y(&self, id: &str) -> Option<(usize, f32)> {
        let (tops, _) = self.layout();
        self.chapters.iter().enumerate().find_map(|(c, ch)| {
            ch.stages
                .iter()
                .find(|s| s.id == id)
                .map(|s| (c, tops[c] + s.y))
        })
    }
}

/// Карту надо собрать заново (рейд или сундук звёзд поменяли ресурсы).
#[derive(Resource, Default)]
pub(crate) struct MapDirty(pub bool);

#[derive(Component)]
struct MapRoot;

/// Полотно со всеми главами: едет вверх-вниз.
#[derive(Component)]
struct MapCanvas;

/// Заголовок вверху: глава, которая сейчас посередине экрана.
#[derive(Component)]
struct ChapterTitle;

/// Место полосы звёзд главы: её собирают заново, когда посередине экрана другая глава.
#[derive(Component)]
struct ChestSlot;

/// Кнопка «к следующему этапу»: видна, когда он ушёл с экрана.
#[derive(Component)]
struct ToNext;

#[derive(Resource, Default)]
struct MapScroll {
    /// Сдвиг: 0 — виден верх полотна.
    y: f32,
    max_y: f32,
    /// Плавный подлёт (тап по кнопке, выбор этапа).
    target: Option<f32>,
    /// Скорость броска (px/с).
    velocity: f32,
    dragging: bool,
    /// Сколько палец прошёл с нажатия — отличает тап от прокрутки.
    moved: f32,
    /// Следующий этап на полотне — для кнопки «к этапу».
    next_y: f32,
    /// Верх каждой главы — заголовок по середине экрана.
    tops: Vec<f32>,
}

impl MapScroll {
    fn focus(&self, y: f32) -> f32 {
        (y - FOCUS_Y).clamp(0.0, self.max_y)
    }

    fn tap(&self) -> bool {
        self.moved < DRAG_THRESHOLD
    }
}

/// Этап, открытый в карточке (индекс в `stages.json`).
#[derive(Resource, Default)]
struct Selected(Option<usize>);

/// В карточке — конвой (а не этап).
#[derive(Resource, Default)]
struct ConvoyPick(bool);

/// Подпись конвоя на карте: сколько судов.
#[derive(Component)]
struct ConvoyLabel;

#[derive(Component)]
struct Pulse;

#[derive(Component)]
struct Card;

/// Кнопка «Рейд ×N» под «В бой»: видна только на пройденном этапе.
#[derive(Component)]
struct RaidButton;

/// Добыча последнего рейда — показывается в карточке этого этапа иконками.
#[derive(Resource, Default)]
struct LastRaid(Option<Raid>);

/// Рейд: этап, потраченные припасы и добыча иконками.
type Raid = (usize, u32, Vec<(&'static str, u32)>);

/// Карточка этапа: постоянная высота.
const CARD_H: f32 = 204.0;
const CARD_BOTTOM: f32 = 92.0;

/// Содержимое карточки: пересобирается, когда меняется выбор или его состояние.
#[derive(Component)]
struct CardBody;

/// Таймер следующего судна в карточке конвоя.
#[derive(Component)]
struct CardTimer;

pub fn plugin(app: &mut App) {
    let selected = if std::env::var_os("SKYBOUND_SCREENSHOT").is_some()
        && let Ok(n) = std::env::var("SKYBOUND_STAGE")
            .and_then(|v| v.parse::<usize>().map_err(|_| std::env::VarError::NotPresent))
    {
        Some(n)
    } else {
        None
    };
    app.insert_resource(MapData::bundled())
        .insert_resource(Selected(selected))
        .init_resource::<ConvoyPick>()
        .init_resource::<MapDirty>()
        .init_resource::<MapScroll>()
        .init_resource::<LastRaid>()
        .add_systems(OnEnter(Screen::Map), enter_map)
        .add_systems(
            Update,
            (
                rebuild_map,
                wheel_scroll,
                drive_scroll,
                refresh_title,
                hide_banner_under_title,
                refresh_chests,
                refresh_card,
                refresh_raid,
                refresh_card_timer,
                refresh_convoy_label,
                pulse,
                map_sky::animate,
            )
                .chain()
                .run_if(in_state(Screen::Map)),
        );
}

/// На карту — к следующему этапу, с открытой карточкой.
fn enter_map(
    map: Res<MapData>,
    progress: Res<Progress>,
    screen: Res<BattleScreen>,
    mut selected: ResMut<Selected>,
    mut pick: ResMut<ConvoyPick>,
    mut dirty: ResMut<MapDirty>,
    mut scroll: ResMut<MapScroll>,
) {
    let stages = &screen.data.stages;
    let next = progress.next_stage(stages.len());
    selected.0 = Some(next);
    pick.0 = false;
    dirty.0 = true;
    let (tops, total) = map.layout();
    let next_y = map.stage_y(&stages[next].id).map_or(total, |(_, y)| y);
    *scroll = MapScroll {
        max_y: (total - VIEWPORT_H).max(0.0),
        next_y,
        tops,
        ..default()
    };
    scroll.y = scroll.focus(next_y);
    // dev: `SKYBOUND_MAP_Y=<px>` — открыть карту на этом сдвиге (кадры других глав).
    if let Some(y) = std::env::var("SKYBOUND_MAP_Y")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        scroll.y = y.clamp(0.0, scroll.max_y);
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_map(
    mut commands: Commands,
    mut dirty: ResMut<MapDirty>,
    roots: Query<Entity, With<MapRoot>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    map: Res<MapData>,
    progress: Res<Progress>,
    screen: Res<BattleScreen>,
    convoy: Res<ConvoyData>,
    profile: Res<crate::menu::Profile>,
) {
    if !dirty.0 {
        return;
    }
    dirty.0 = false;
    for root in &roots {
        commands.entity(root).despawn();
    }
    spawn_map(
        &mut commands,
        &assets,
        &fonts,
        &map,
        &progress,
        &screen,
        &convoy,
        &profile,
    );
}

#[allow(clippy::too_many_arguments)]
fn spawn_map(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    map: &MapData,
    progress: &Progress,
    screen: &BattleScreen,
    convoy: &ConvoyData,
    profile: &crate::menu::Profile,
) {
    let stages = &screen.data.stages;
    let next = progress.next_stage(stages.len());
    let (tops, total) = map.layout();
    let current = map.chapter_of(&stages[next].id);

    commands
        .spawn((
            MapRoot,
            DespawnOnExit(Screen::Map),
            Node {
                width: percent(100),
                height: percent(100),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.42, 0.58, 0.80)),
        ))
        .with_children(|root| {
            let mut canvas = root.spawn((
                MapCanvas,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: px(crate::WIDTH),
                    height: px(total),
                    ..default()
                },
                UiTransform::default(),
            ));
            scroll_observers(&mut canvas);
            canvas.with_children(|canvas| {
                // Сначала фоны глав, поверх — гряды на стыках, поверх всего — небо и точки глав.
                for (c, page) in map.chapters.iter().enumerate() {
                    canvas.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            top: px(tops[c]),
                            width: px(crate::WIDTH),
                            height: px(page.height),
                            ..default()
                        },
                        ImageNode {
                            image_mode: NodeImageMode::Stretch,
                            ..ImageNode::new(assets.load(page.background.clone()))
                        },
                    ));
                }
                for (below, pass) in map.passes.iter().enumerate() {
                    let Some(upper) = map.chapters.get(below + 1) else {
                        break;
                    };
                    let upper_bottom = tops[below + 1] + upper.height;
                    canvas.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            top: px(upper_bottom - pass.core[0] - PASS_INSET),
                            width: px(crate::WIDTH),
                            height: px(pass.height),
                            ..default()
                        },
                        ImageNode::new(assets.load(pass.image.clone())),
                        Pickable::IGNORE,
                    ));
                    // Закрытая глава за грядой — проход затянут облаками (и замок на ленте).
                    // Стену у первой закрытой главы ставит fog — поверх края дымки.
                    if !map.open(below, stages, progress.cleared) {
                        let mid = upper_bottom + map.gap(below) / 2.0;
                        map_sky::spawn_cloud_wall(canvas, assets, mid, upper.theme);
                    }
                }
                for (c, page) in map.chapters.iter().enumerate() {
                    canvas
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(0),
                                top: px(tops[c]),
                                width: px(crate::WIDTH),
                                height: px(page.height),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|ch| {
                            map_sky::spawn_back(ch, assets, page.height, page.theme, page.storm);
                            chapter_content(
                                ch, assets, fonts, page, tops[c], stages, progress, next,
                            );
                            if c == current {
                                let mut spot = convoy.spot.clone();
                                if let Some(pos) = page.convoy {
                                    (spot.x, spot.y) = (pos.x, pos.y);
                                }
                                convoy_spot(ch, assets, fonts, &spot);
                            }
                            map_sky::spawn_front(ch, assets, page.height, page.theme);
                            // «Ласточка» ждёт у следующего этапа (над дымкой — всегда чёткая) —
                            // со стороны, где больше места, носом к нему.
                            if let Some(spot) = page.stages.iter().find(|s| s.id == stages[next].id)
                            {
                                let side = if spot.x > crate::WIDTH / 2.0 {
                                    -1.0
                                } else {
                                    1.0
                                };
                                let (x, y) = (spot.x + side * 100.0, spot.y - 40.0);
                                map_sky::spawn_ship(ch, assets, x, y, side < 0.0);
                            }
                        });
                }
                fog(canvas, assets, fonts, map, &tops, stages, progress.cleared);
            });
            crate::style::top_bar(
                root,
                assets,
                fonts,
                &[
                    ("doubloons", profile.doubloons),
                    ("silver", profile.silver),
                    ("planks", profile.planks),
                    ("supplies", profile.supplies),
                ],
            );
            chapter_title(root, assets, fonts);
            crate::help::corner(root, fonts, "map", 62.0, 13.0);
            to_next_button(root, assets);
            // Звёзды и сундуки главы посередине экрана — внизу, под карточкой этапа.
            root.spawn((
                ChestSlot,
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            card(root, fonts);
            bottom_nav(root, assets, fonts, Screen::Map);
            spawn_toast(root, fonts);
        });
}

/// Прокрутка пальцем: тянуть полотно, отпустить — летит по инерции.
fn scroll_observers(canvas: &mut EntityCommands) {
    canvas
        .observe(|_: On<PointerPress>, mut scroll: ResMut<MapScroll>| {
            scroll.moved = 0.0;
            scroll.velocity = 0.0;
            scroll.target = None;
        })
        .observe(
            |ev: On<PointerDrag>, time: Res<Time>, mut scroll: ResMut<MapScroll>| {
                scroll.dragging = true;
                scroll.moved += ev.delta.length();
                scroll.y = (scroll.y - ev.delta.y).clamp(0.0, scroll.max_y);
                let dt = time.delta_secs().max(1.0 / 240.0);
                // Сглаженная скорость пальца — бросок не дёргается от одного кадра.
                scroll.velocity = scroll.velocity * 0.6 + (-ev.delta.y / dt) * 0.4;
            },
        )
        .observe(|_: On<PointerDragEnd>, mut scroll: ResMut<MapScroll>| {
            scroll.dragging = false;
        });
}

fn wheel_scroll(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut scroll: ResMut<MapScroll>,
) {
    for ev in wheel.read() {
        let step = match ev.unit {
            bevy::input::mouse::MouseScrollUnit::Line => ev.y * WHEEL_LINE,
            bevy::input::mouse::MouseScrollUnit::Pixel => ev.y,
        };
        let from = scroll.target.unwrap_or(scroll.y);
        scroll.target = Some((from - step).clamp(0.0, scroll.max_y));
        scroll.velocity = 0.0;
    }
}

type ToNextButton = (&'static mut Visibility, &'static mut UiTransform);

/// Инерция, плавный подлёт к цели, сдвиг полотна и кнопка «к этапу».
fn drive_scroll(
    time: Res<Time>,
    mut scroll: ResMut<MapScroll>,
    mut canvases: Query<&mut UiTransform, With<MapCanvas>>,
    mut buttons: Query<ToNextButton, (With<ToNext>, Without<MapCanvas>)>,
) {
    let dt = time.delta_secs();
    if scroll.dragging {
        // Палец замер — скорость гаснет, и отпущенная карта не улетит.
        scroll.velocity *= (-12.0 * dt).exp();
    } else {
        if let Some(target) = scroll.target {
            let k = 1.0 - (-GLIDE * dt).exp();
            scroll.y += (target - scroll.y) * k;
            if (target - scroll.y).abs() < 0.5 {
                scroll.y = target;
                scroll.target = None;
            }
        } else if scroll.velocity.abs() > 5.0 {
            scroll.y += scroll.velocity * dt;
            scroll.velocity *= (-FRICTION * dt).exp();
            if scroll.y <= 0.0 || scroll.y >= scroll.max_y {
                scroll.velocity = 0.0;
            }
        }
        scroll.y = scroll.y.clamp(0.0, scroll.max_y);
    }
    for mut tf in &mut canvases {
        let at = Val2::px(0.0, -scroll.y.round());
        if tf.translation != at {
            tf.translation = at;
        }
    }
    let on_screen = scroll.next_y - scroll.y;
    let away = !(80.0..VIEWPORT_H - CARD_H - 20.0).contains(&on_screen);
    // Шеврон смотрит к этапу: вверх или вниз.
    let turn = Rot2::radians(if on_screen > 0.0 {
        std::f32::consts::PI
    } else {
        0.0
    });
    for (mut vis, mut tf) in &mut buttons {
        vis.set_if_neq(if away {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if tf.rotation != turn {
            tf.rotation = turn;
        }
    }
}

impl MapScroll {
    /// Глава посередине экрана: последняя, чей верх выше середины.
    fn center_chapter(&self) -> usize {
        let mid = self.y + VIEWPORT_H / 2.0;
        self.tops
            .iter()
            .enumerate()
            .filter(|(_, top)| **top <= mid)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(c, _)| c)
    }
}

/// Заголовок: глава посередине экрана и сколько в ней пройдено.
fn refresh_title(
    scroll: Res<MapScroll>,
    map: Res<MapData>,
    progress: Res<Progress>,
    screen: Res<BattleScreen>,
    mut titles: Query<&mut Text, With<ChapterTitle>>,
) {
    let chapter = scroll.center_chapter();
    let Some(page) = map.chapters.get(chapter) else {
        return;
    };
    let stages = &screen.data.stages;
    let label = if map.open(chapter, stages, progress.cleared) {
        let done = page
            .stages
            .iter()
            .filter_map(|spot| stages.iter().position(|s| s.id == spot.id))
            .filter(|&i| i < progress.cleared)
            .count();
        format!("{} · {done}/{}", page.title, page.stages.len())
    } else {
        page.title.clone()
    };
    for mut text in &mut titles {
        if text.0 != label {
            text.0 = label.clone();
        }
    }
}

/// Полоса звёзд и сундуков — главы посередине экрана; у закрытой главы её нет.
#[allow(clippy::too_many_arguments)]
fn refresh_chests(
    mut commands: Commands,
    scroll: Res<MapScroll>,
    map: Res<MapData>,
    progress: Res<Progress>,
    screen: Res<BattleScreen>,
    star_data: Res<crate::stars::StarData>,
    look: (Res<AssetServer>, Res<Fonts>),
    slots: Query<(Entity, Option<&Children>), With<ChestSlot>>,
    mut shown: Local<Option<usize>>,
) {
    let Some((slot, children)) = slots.iter().next() else {
        return;
    };
    let chapter = scroll.center_chapter();
    // Пустой слот — карту только что собрали заново: заполнить, даже если глава та же.
    let empty = children.is_none_or(|c| c.is_empty());
    if *shown == Some(chapter) && !empty {
        return;
    }
    *shown = Some(chapter);
    commands.entity(slot).despawn_children();
    let stages = &screen.data.stages;
    if !map.open(chapter, stages, progress.cleared) {
        return;
    }
    let ids: Vec<&str> = map.chapters[chapter]
        .stages
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    let (assets, fonts) = look;
    commands.entity(slot).with_children(|root| {
        crate::stars::chest_bar(
            root,
            &assets,
            &fonts,
            &star_data,
            chapter,
            (
                crate::stars::chapter_stars(&progress, &ids),
                ids.len() as u32 * 3,
            ),
            &progress,
        );
    });
}

/// Выше этой линии (до центра ленты) — место заголовка.
const TITLE_CLEAR: f32 = 165.0;

fn chapter_title(root: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(52),
            left: px(0),
            right: px(0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        row.spawn((
            Node {
                width: px(380),
                height: px(80),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::top(px(6)),
                ..default()
            },
            ImageNode::new(assets.load("map/banner.png")),
            Pickable::IGNORE,
        ))
        .with_child((
            ChapterTitle,
            crate::style::heading(fonts, "", 21.0, Color::srgb(0.95, 0.98, 1.0)),
        ));
    });
}

/// Кнопка-кристалл «к следующему этапу» справа над карточкой.
fn to_next_button(root: &mut ChildSpawnerCommands, assets: &AssetServer) {
    let mut button = root.spawn((
        ToNext,
        Node {
            position_type: PositionType::Absolute,
            right: px(12),
            bottom: px(CARD_BOTTOM + CARD_H + 14.0),
            width: px(84),
            height: px(56),
            ..default()
        },
        ImageNode::new(assets.load("map/to_next.png")),
        UiTransform::default(),
        Visibility::Hidden,
    ));
    pressable(&mut button);
    button.observe(
        |_: On<PointerClick>,
         mut scroll: ResMut<MapScroll>,
         mut selected: ResMut<Selected>,
         mut pick: ResMut<ConvoyPick>,
         progress: Res<Progress>,
         screen: Res<BattleScreen>| {
            let target = scroll.focus(scroll.next_y);
            scroll.target = Some(target);
            scroll.velocity = 0.0;
            selected.0 = Some(progress.next_stage(screen.data.stages.len()));
            pick.0 = false;
        },
    );
}

/// Точки главы: этапы, закрытые острова, маяк и «Ласточка» у следующего этапа.
#[allow(clippy::too_many_arguments)]
fn chapter_content(
    ch: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    page: &ChapterMap,
    top: f32,
    stages: &[game_data::StageDef],
    progress: &Progress,
    next: usize,
) {
    for spot in &page.stages {
        let Some(index) = stages.iter().position(|s| s.id == spot.id) else {
            continue;
        };
        if index == next {
            map_sky::spawn_beacon(ch, assets, spot.x, spot.y, BOSS_NODE + 40.0);
        }
        stage_node(
            ch,
            (assets, fonts),
            spot,
            top + spot.y,
            index,
            &stages[index].name,
            (progress.cleared, next),
            progress.stars.get(&spot.id).copied(),
        );
    }
}

/// Лента «после босса» закрытой главы.
#[derive(Component)]
struct LockBanner;

/// Лента закрытой главы, доехавшая до заголовка карты, прячется: иначе надпись ложится на надпись.
fn hide_banner_under_title(
    mut banners: Query<(&UiGlobalTransform, &ComputedNode, &mut Visibility), With<LockBanner>>,
) {
    for (at, node, mut vis) in &mut banners {
        let y = at.translation.y * node.inverse_scale_factor();
        vis.set_if_neq(if y < TITLE_CLEAR {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// Закрытые главы — под дымкой (она редеет в переходе к открытой), у каждой лента
/// «откроется после босса».
fn fog(
    canvas: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    map: &MapData,
    tops: &[f32],
    stages: &[game_data::StageDef],
    cleared: usize,
) {
    let Some(first) = (0..map.chapters.len()).find(|&c| !map.open(c, stages, cleared)) else {
        return;
    };
    // Дымка кончается посередине прохода под первой закрытой главой, ровно под стеной облаков:
    // край дымки спрятан в облаках, скалы гряды и небо открытой главы под ними — чистые.
    let wall = tops[first] + map.chapters[first].height + map.gap(first - 1) / 2.0;
    canvas.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: px(wall),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.10, 0.18, 0.55)),
        Pickable::IGNORE,
    ));
    map_sky::spawn_cloud_wall(canvas, assets, wall, map.chapters[first].theme);
    // Имя главы — в заголовке вверху; на карте у края главы — только замок и условие.
    for (c, page) in map.chapters.iter().enumerate().skip(first) {
        canvas
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px(tops[c] + page.height - 190.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|col| {
                col.spawn((
                    Node {
                        width: px(72),
                        height: px(51),
                        ..default()
                    },
                    ImageNode::new(assets.load("map/node_locked.png")),
                    Pickable::IGNORE,
                ));
                col.spawn((
                    LockBanner,
                    Node {
                        width: px(420),
                        height: px(88),
                        margin: UiRect::top(px(2)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::top(px(4)),
                        ..default()
                    },
                    ImageNode::new(assets.load("map/banner.png")),
                    Pickable::IGNORE,
                ))
                .with_child(crate::style::heading(
                    fonts,
                    format!("после босса главы {c}"),
                    17.0,
                    Color::srgb(0.80, 0.93, 1.0),
                ));
            });
    }
}

/// Подпись под медальоном: тёмное стекло с серебряной кромкой.
fn plate(parent: &mut ChildSpawnerCommands, fonts: &Fonts, title: &str, sub: &str, color: Color) {
    parent
        .spawn((
            Node {
                margin: UiRect::top(px(1)),
                padding: UiRect::axes(px(12), px(3)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.10, 0.20, 0.82)),
            BorderColor::all(Color::srgb(0.80, 0.86, 0.92)),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn(crate::style::heading(fonts, title, 14.0, color));
            if !sub.is_empty() {
                p.spawn(text(fonts, sub, false, 11.0, Color::srgb(0.62, 0.88, 1.0)));
            }
        });
}

/// Колонка «медальон + подпись» с центром медальона в (x, y).
fn spot_column(x: f32, y: f32, size: f32) -> impl Bundle {
    // Колонка шире точки, чтобы подпись не переносилась по словам.
    const COLUMN: f32 = 180.0;
    Node {
        position_type: PositionType::Absolute,
        left: px(x - COLUMN / 2.0),
        top: px(y - size / 2.0),
        width: px(COLUMN),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Медальон: картинка с крыльями, внутри — подпись.
fn medallion<'a>(
    col: &'a mut ChildSpawnerCommands,
    assets: &AssetServer,
    image: &str,
    size: f32,
) -> EntityCommands<'a> {
    // Ширина к высоте у картинок map_ui.py: кнопка с крыльями и кольцо босса.
    let aspect = if image.contains("boss") {
        512.0 / 403.0
    } else {
        254.0 / 179.0
    };
    col.spawn((
        Node {
            height: px(size),
            width: px(size * aspect),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        ImageNode::new(assets.load(image.to_string())),
        UiTransform::default(),
    ))
}

#[allow(clippy::too_many_arguments)]
fn stage_node(
    ch: &mut ChildSpawnerCommands,
    (assets, fonts): (&AssetServer, &Fonts),
    spot: &StageSpot,
    global_y: f32,
    index: usize,
    name: &str,
    (cleared, next): (usize, usize),
    stars: Option<u8>,
) {
    let boss = spot.id.ends_with("boss");
    let size = if boss { BOSS_NODE } else { NODE };
    let open = index <= cleared;
    let image = if boss {
        if open {
            "map/node_boss.png"
        } else {
            "map/node_boss_locked.png"
        }
    } else if index < cleared {
        "map/node_done.png"
    } else if open {
        "map/node_next.png"
    } else {
        "map/node_locked.png"
    };
    // Номер этапа без главы: «1-3» → «3». Глава видна в заголовке.
    let label = if boss {
        String::new()
    } else {
        spot.id.rsplit('-').next().unwrap_or(&spot.id).to_string()
    };

    ch.spawn((spot_column(spot.x, spot.y, size), Pickable::IGNORE))
        .with_children(|col| {
            let mut node = medallion(col, assets, image, size);
            if !label.is_empty() {
                node.with_child(crate::style::heading(
                    fonts,
                    label,
                    22.0,
                    if open { Color::WHITE } else { MUTED },
                ));
            }
            if index == next && open {
                node.insert(Pulse);
            }
            // Пройденный этап — три звёздочки на нижнем краю медальона.
            if index < cleared {
                node.with_children(|n| crate::stars::node_stars(n, assets, stars.unwrap_or(0)));
            }
            pressable(&mut node);
            node.observe(
                move |_: On<PointerClick>,
                      mut scroll: ResMut<MapScroll>,
                      mut selected: ResMut<Selected>,
                      mut pick: ResMut<ConvoyPick>,
                      mut toast: ResMut<Toast>,
                      screen: Res<BattleScreen>| {
                    if !scroll.tap() {
                        return;
                    }
                    if open {
                        selected.0 = Some(index);
                        pick.0 = false;
                        // Этап под карточкой — подтянуть его выше.
                        let on_screen = global_y - scroll.y;
                        if on_screen > VIEWPORT_H - CARD_H - 40.0 || on_screen < 120.0 {
                            scroll.target = Some(scroll.focus(global_y));
                        }
                    } else {
                        let before = &screen.data.stages[cleared.min(index)].name;
                        toast.show(&format!("Сначала пройдите «{before}»"));
                    }
                },
            );
            // Подпись — только у следующего этапа: имена остальных есть в карточке.
            if index == next && open {
                plate(col, fonts, name, "новый", PARCHMENT);
            }
        });
}

fn card(root: &mut ChildSpawnerCommands, fonts: &Fonts) {
    root.spawn((
        Card,
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            bottom: px(CARD_BOTTOM),
            width: px(520),
            height: px(CARD_H),
            padding: UiRect::axes(px(18), px(10)),
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Tile),
        Visibility::Hidden,
    ))
    .with_children(|card| {
        // Закрыть карточку — аккуратно в правом верхнем углу внутри рамки.
        let mut close = card.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                right: px(8),
                width: px(32),
                height: px(32),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(Look::Dark),
        ));
        close.with_child(crate::style::heading(fonts, "×", 19.0, PARCHMENT));
        pressable(&mut close);
        close.observe(
            |_: On<PointerClick>, mut selected: ResMut<Selected>, mut pick: ResMut<ConvoyPick>| {
                selected.0 = None;
                pick.0 = false;
            },
        );
        card.spawn((
            CardBody,
            Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(7),
                ..default()
            },
        ));
        // Справа: «В бой» и под ним «Рейд ×N» — мгновенные победы на пройденном этапе.
        card.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|col| {
            let mut go = col.spawn((
                Node {
                    width: px(130),
                    height: px(58),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Go),
            ));
            go.with_child(crate::style::heading(fonts, "В бой", 24.0, Color::WHITE));
            pressable(&mut go);
            go.observe(
                |_: On<PointerClick>,
                 selected: Res<Selected>,
                 pick: Res<ConvoyPick>,
                 convoy: (Res<ConvoyData>, Res<Convoys>, Res<Progress>),
                 mut toast: ResMut<Toast>,
                 mut voyage: ResMut<Voyage>,
                 mut requests: MessageWriter<VoyageRequest>| {
                    let (data, convoys, progress) = convoy;
                    if pick.0 {
                        if convoys.ready == 0 {
                            toast.show(&format!(
                                "Конвоев нет — следующий через {}",
                                clock(convoys.next_in(&data))
                            ));
                            return;
                        }
                        *voyage = Voyage {
                            stage: None,
                            custom: Some(data.fight(&progress)),
                            from: Screen::Map,
                        };
                        requests.write(VoyageRequest);
                    } else if let Some(stage) = selected.0 {
                        *voyage = Voyage {
                            stage: Some(stage),
                            custom: None,
                            from: Screen::Map,
                        };
                        requests.write(VoyageRequest);
                    }
                },
            );
            let mut raid = col.spawn((
                RaidButton,
                Node {
                    width: px(130),
                    height: px(46),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(Look::Dark),
                Visibility::Hidden,
            ));
            raid.with_child(crate::style::heading(fonts, "Рейд", 18.0, Color::WHITE));
            pressable(&mut raid);
            raid.observe(
                |_: On<PointerClick>, selected: Res<Selected>, mut commands: Commands| {
                    if let Some(stage) = selected.0 {
                        commands.run_system_cached_with(raid_stage, stage);
                    }
                },
            );
        });
    });
}

/// Что показывает карточка: если изменилось — собрать её заново.
#[derive(PartialEq, Clone)]
enum CardKey {
    Hidden,
    Stage {
        stage: usize,
        wins: u32,
        supplies: u32,
        team: u32,
    },
    Convoy {
        ready: u32,
        team: u32,
    },
}

#[allow(clippy::too_many_arguments)]
fn refresh_card(
    mut commands: Commands,
    selected: Res<Selected>,
    pick: Res<ConvoyPick>,
    convoy: (Res<ConvoyData>, Res<Convoys>),
    look: (Res<AssetServer>, Res<Fonts>, Res<crate::events::EventData>),
    screen: Res<BattleScreen>,
    progress: Res<Progress>,
    menu: Res<MenuData>,
    power: crate::power::Power,
    last_raid: Res<LastRaid>,
    supply: (
        Res<crate::supplies::SupplyData>,
        Res<crate::menu::Profile>,
        Res<crate::crew::Roster>,
    ),
    mut cards: Query<&mut Visibility, With<Card>>,
    bodies: Query<(Entity, Option<&Children>), With<CardBody>>,
    mut shown: Local<Option<CardKey>>,
) {
    let (assets, fonts, events) = look;
    let (data, convoys) = convoy;
    let (supply, profile, roster) = supply;
    // Мощь отряда против рекомендуемой: ниже — бой, скорее всего, не выиграть.
    let team_level = power.team();
    let key = if pick.0 {
        CardKey::Convoy {
            ready: convoys.ready,
            team: team_level,
        }
    } else if let Some(stage) = selected.0 {
        CardKey::Stage {
            stage,
            wins: progress.wins_today(stage, crate::save::today()),
            supplies: profile.supplies,
            team: team_level,
        }
    } else {
        CardKey::Hidden
    };
    let Some((body, children)) = bodies.iter().next() else {
        return;
    };
    // Пустое тело — карту только что собрали заново: заполнить, даже если выбор тот же.
    let empty = children.is_none_or(|c| c.is_empty());
    if shown.as_ref() == Some(&key) && (!empty || key == CardKey::Hidden) {
        return;
    }
    for mut vis in &mut cards {
        vis.set_if_neq(if key == CardKey::Hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    *shown = Some(key.clone());
    commands.entity(body).despawn_children();
    let ids_of = |list: &[(String, u32)]| list.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
    commands.entity(body).with_children(|b| match key {
        CardKey::Hidden => {}
        CardKey::Convoy { ready, team } => {
            let tier = data.tier(&progress);
            b.spawn(crate::style::heading(
                &fonts,
                format!("Конвой · {}", tier.name),
                22.0,
                TITLE,
            ));
            enemies_row(b, &assets, &fonts, &ids_of(&tier.enemies), None, PARCHMENT);
            chips(b, |row| {
                crate::power::need_chip(
                    row,
                    &assets,
                    &fonts,
                    power.recommended(tier.recommended_level),
                    team,
                );
                chip(
                    row,
                    &fonts,
                    &format!("суда {ready}/{}", data.max_ready),
                    if ready > 0 { READY_BG } else { WEAK_BG },
                    None,
                );
                row.spawn((CardTimer, text(&fonts, "", false, 13.0, PARCHMENT)));
            });
            let k = events.convoy_multiplier();
            rewards(
                b,
                &assets,
                &fonts,
                &[("planks", tier.planks * k), ("silver", tier.silver * k)],
                if k > 1 {
                    "попутный ветер ×2"
                } else {
                    ""
                },
            );
        }
        CardKey::Stage {
            stage, wins, team, ..
        } => {
            let def = &screen.data.stages[stage];
            let title = if def.id.ends_with("boss") {
                format!("Босс · {}", def.name)
            } else {
                format!("{} · {}", def.id, def.name)
            };
            b.spawn(crate::style::heading(&fonts, title, 22.0, TITLE));
            let ids: Vec<String> = def.enemies.iter().map(|e| e.enemy.clone()).collect();
            enemies_row(b, &assets, &fonts, &ids, def.wind, PARCHMENT);
            // Цели звёзд и мощь — одной строкой. Сияние цели на состав: зелёное — нынешний
            // отряд подходит, красное — нет. Тап по целям — окно целей с расстановкой.
            let have = progress.stars.get(&def.id).copied().unwrap_or(0);
            let squad = crate::stars::Squad::new(&screen.data, &roster.team, roster.front);
            chips(b, |row| {
                let mut goals = row.spawn(Node::default());
                goals.with_children(|g| {
                    crate::stars::goal_row(
                        g,
                        &assets,
                        &fonts,
                        &def.goals,
                        (have, 0),
                        Some(&squad),
                        46.0,
                    );
                });
                pressable(&mut goals);
                goals.observe(
                    move |_: On<PointerClick>,
                          mut commands: Commands,
                          screen: Res<BattleScreen>,
                          roster: Res<crate::crew::Roster>,
                          progress: Res<Progress>,
                          look: (Res<AssetServer>, Res<Fonts>)| {
                        let def = &screen.data.stages[stage];
                        let squad =
                            crate::stars::Squad::new(&screen.data, &roster.team, roster.front);
                        crate::stars::open_goals(
                            &mut commands,
                            &look.0,
                            &look.1,
                            &screen.data,
                            &def.goals,
                            progress.stars.get(&def.id).copied().unwrap_or(0),
                            &squad,
                            Screen::Map,
                        );
                    },
                );
                crate::power::need_chip(
                    row,
                    &assets,
                    &fonts,
                    power.recommended(def.recommended_level),
                    team,
                );
            });
            // Только что был рейд — его добыча иконками.
            if let Some((_, spent, items)) = last_raid.0.as_ref().filter(|(s, ..)| *s == stage) {
                b.spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text(&fonts, "рейд:", false, 13.0, MUTED));
                    crate::style::costs(row, &assets, &fonts, items, 15.0, GOLD);
                    row.spawn(crate::style::icon(&assets, "supplies", 19.0));
                    row.spawn(crate::style::heading(
                        &fonts,
                        format!("−{spent}"),
                        16.0,
                        Color::srgb(1.0, 0.55, 0.45),
                    ));
                });
            }
            let reward = &menu.victory_reward;
            // Лимит побед на сегодня исчерпан — награды нет, кнопка рейда серая: без подписей.
            match supply.percent(wins) {
                None => {}
                Some(p) => {
                    let mut items = vec![
                        ("silver", reward.silver * p / 100),
                        ("planks", reward.planks * p / 100),
                        ("journals", reward.journals * p / 100),
                    ];
                    if stage >= progress.cleared {
                        items.push(("doubloons", menu.first_clear_doubloons));
                    }
                    // Награда уже посчитана с учётом повторов, а сколько побед осталось на
                    // сегодня, видно на кнопке рейда, — без подписей.
                    rewards(b, &assets, &fonts, &items, "");
                }
            }
        }
    });
}

/// Таймер следующего судна — тикает каждую секунду.
fn refresh_card_timer(
    convoy: (Res<ConvoyData>, Res<Convoys>),
    mut timers: Query<&mut Text, With<CardTimer>>,
) {
    let (data, convoys) = convoy;
    let value = if convoys.ready >= data.max_ready {
        "очередь полна".to_string()
    } else {
        format!("следующее через {}", clock(convoys.next_in(&data)))
    };
    for mut text in &mut timers {
        if text.0 != value {
            text.0 = value.clone();
        }
    }
}

const TITLE: Color = Color::srgb(1.0, 0.93, 0.78);
const READY_BG: Color = Color::srgb(0.18, 0.42, 0.22);
const WEAK_BG: Color = Color::srgb(0.55, 0.16, 0.12);

/// Враги крупными боевыми портретными карточками с числом (тап открывает карточку врага), рядом — ветер боя.
pub(crate) fn enemies_row(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    ids: &[String],
    wind: Option<battle_core::Element>,
    color: Color,
) {
    let mut groups: Vec<(&str, usize)> = Vec::new();
    for id in ids {
        match groups.iter_mut().find(|(g, _)| *g == id.as_str()) {
            Some((_, n)) => *n += 1,
            None => groups.push((id.as_str(), 1)),
        }
    }
    let _ = color;
    parent
        .spawn(Node {
            column_gap: px(7),
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(6),
            ..default()
        })
        .with_children(|row| {
            for (id, n) in groups {
                // Крупная карточка врага 64×74 с багровой рамкой, ореолом и бейджем «×N».
                let mut group = row.spawn((
                    Node {
                        width: px(64),
                        height: px(74),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(11)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.05, 0.08, 0.94)),
                    BorderColor::all(Color::srgba(0.92, 0.36, 0.32, 0.82)),
                    BoxShadow::new(
                        Color::srgba(0.86, 0.22, 0.20, 0.32),
                        px(0),
                        px(2),
                        px(1),
                        px(8),
                    ),
                ));
                group.with_children(|g| {
                    g.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(62),
                            height: px(62),
                            ..default()
                        },
                        ImageNode::new(assets.load("fx/glow.png"))
                            .with_color(Color::srgba(0.96, 0.34, 0.26, 0.42)),
                        Pickable::IGNORE,
                    ));
                    g.spawn((
                        Node {
                            width: px(56),
                            height: px(56),
                            margin: UiRect::bottom(px(8)),
                            ..default()
                        },
                        ImageNode::new(assets.load(format!("ui/unit_{id}.png"))),
                        Pickable::IGNORE,
                    ));
                    g.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            right: px(0),
                            bottom: px(0),
                            padding: UiRect::vertical(px(1)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::top(px(1)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.03, 0.06, 0.90)),
                        BorderColor::all(Color::srgba(0.92, 0.38, 0.32, 0.50)),
                        Pickable::IGNORE,
                    ))
                    .with_child(crate::style::heading(
                        fonts,
                        format!("×{n}"),
                        12.5,
                        Color::WHITE,
                    ));
                });
                pressable(&mut group);
                crate::style::hover_lift(&mut group);
                let id = id.to_string();
                group.observe(
                    move |mut ev: On<PointerClick>,
                          mut commands: Commands,
                          screen: Res<BattleScreen>,
                          assets: Res<AssetServer>,
                          fonts: Res<Fonts>,
                          state: Res<State<Screen>>| {
                        ev.propagate(false);
                        if let Some(enemy) = screen.data.enemy(&id) {
                            crate::enemy_info::open(
                                &mut commands,
                                &assets,
                                &fonts,
                                enemy,
                                *state.get(),
                            );
                        }
                    },
                );
            }
            // Ветер боя: витражная плашка стихии и прибавки.
            if let Some(w) = wind {
                let ecol = crate::view::element_color(w);
                row.spawn((
                    Node {
                        padding: UiRect::new(px(4), px(9), px(3), px(3)),
                        column_gap: px(5),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(ecol.with_alpha(0.20)),
                    BorderColor::all(ecol.with_alpha(0.75)),
                ))
                .with_children(|chip| {
                    chip.spawn((
                        Node {
                            width: px(28),
                            height: px(28),
                            ..default()
                        },
                        ImageNode::new(
                            assets.load(format!("ui/element_{}.png", crate::crew::element_id(w))),
                        ),
                    ));
                    chip.spawn(crate::style::heading(
                        fonts,
                        format!("+{}%", (battle_core::WIND_BONUS * 100.0).round()),
                        16.0,
                        color,
                    ));
                });
            }
        });
}

fn chips(parent: &mut ChildSpawnerCommands, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(4),
            ..default()
        })
        .with_children(fill);
}

/// Плашка: цветной фон, при желании — иконка ресурса слева.
fn chip(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
    bg: Color,
    icon: Option<(&str, &AssetServer)>,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(9), px(4)),
                column_gap: px(4),
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(bg),
        ))
        .with_children(|c| {
            if let Some((kind, assets)) = icon {
                c.spawn(crate::style::icon(assets, kind, 20.0));
            }
            c.spawn(crate::style::heading(
                fonts,
                label.to_string(),
                15.0,
                Color::WHITE,
            ));
        });
}

/// Награда иконками: «серебро 120 · доски 40 · журналы 100».
fn rewards(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    items: &[(&str, u32)],
    note: &str,
) {
    parent
        .spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            crate::style::costs(row, assets, fonts, items, 15.0, PARCHMENT);
            if !note.is_empty() {
                row.spawn(text(fonts, note.to_string(), false, 13.0, MUTED));
            }
        });
}

/// Точка конвоя на карте: шлюпка в медальоне и подпись с числом судов.
fn convoy_spot(
    ch: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    spot: &crate::convoys::Spot,
) {
    ch.spawn((spot_column(spot.x, spot.y, NODE), Pickable::IGNORE))
        .with_children(|col| {
            let mut node = medallion(col, assets, "map/node_open.png", NODE);
            node.with_child((
                Node {
                    width: px(40),
                    height: px(32),
                    ..default()
                },
                ImageNode::new(assets.load("menu/module_boats.png")),
                Pickable::IGNORE,
            ));
            pressable(&mut node);
            node.observe(
                |_: On<PointerClick>,
                 scroll: Res<MapScroll>,
                 mut selected: ResMut<Selected>,
                 mut pick: ResMut<ConvoyPick>| {
                    if scroll.tap() {
                        selected.0 = None;
                        pick.0 = true;
                    }
                },
            );
            col.spawn((
                Node {
                    margin: UiRect::top(px(1)),
                    padding: UiRect::axes(px(12), px(3)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.10, 0.20, 0.82)),
                BorderColor::all(Color::srgb(0.80, 0.86, 0.92)),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                p.spawn(crate::style::heading(
                    fonts,
                    spot.name.clone(),
                    14.0,
                    PARCHMENT,
                ));
                p.spawn((ConvoyLabel, text(fonts, "", false, 11.0, GOLD)));
            });
        });
}

fn refresh_convoy_label(convoys: Res<Convoys>, mut labels: Query<&mut Text, With<ConvoyLabel>>) {
    for mut text in &mut labels {
        let value = format!("судов: {}", convoys.ready);
        if text.0 != value {
            text.0 = value;
        }
    }
}

fn pulse(time: Res<Time>, mut nodes: Query<&mut UiTransform, With<Pulse>>) {
    let t = time.elapsed_secs() / PULSE_PERIOD * std::f32::consts::TAU;
    for mut transform in &mut nodes {
        // Пока палец на кнопке, она сжата — пульс её не разжимает.
        if transform.scale.x > 0.95 {
            transform.scale = Vec2::splat(1.0 + PULSE * (0.5 + 0.5 * t.sin()));
        }
    }
}

/// Сколько рейдов можно сделать на этапе прямо сейчас: дневной лимит и припасы.
fn raids_left(
    stage: usize,
    progress: &Progress,
    supplies: u32,
    supply: &crate::supplies::SupplyData,
) -> u32 {
    let today = crate::save::today();
    let wins = progress.wins_today(stage, today);
    let by_limit = supply.daily_limit().saturating_sub(wins);
    let by_supplies = supplies / supply.cost.max(1);
    by_limit.min(by_supplies)
}

/// «Рейд ×N»: столько побед на пройденном этапе разом, без боя — те же припасы и добыча.
#[allow(clippy::too_many_arguments)]
fn raid_stage(
    In(stage): In<usize>,
    data: Res<MenuData>,
    mut progress: ResMut<Progress>,
    mut spoils: crate::menu::Spoils,
    supply: Res<crate::supplies::SupplyData>,
    mut deeds: MessageWriter<crate::contracts::Deed>,
    mut toast: ResMut<Toast>,
    mut last: ResMut<LastRaid>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
    mut dirty: ResMut<MapDirty>,
) {
    if stage >= progress.cleared {
        return;
    }
    let n = raids_left(stage, &progress, spoils.profile.supplies, &supply);
    if n == 0 {
        let wins = progress.wins_today(stage, crate::save::today());
        if let Err(why) = supply.check(&spoils.profile, wins, false) {
            toast.show(&why);
        }
        return;
    }
    let (mut silver, mut planks, mut journals, mut spent) = (0, 0, 0, 0);
    for _ in 0..n {
        let win = crate::menu::stage_win(stage, false, &data, &mut progress, &mut spoils, &supply);
        silver += win.reward.silver;
        planks += win.reward.planks;
        journals += win.reward.journals;
        spent += win.cost;
        deeds.write(crate::contracts::Deed("win"));
    }
    last.0 = Some((
        stage,
        spent,
        vec![
            ("silver", silver),
            ("planks", planks),
            ("journals", journals),
        ],
    ));
    sfx.write(crate::audio::Sfx("coin"));
    // Карта целиком — чтобы полоса ресурсов вверху показала добычу.
    dirty.0 = true;
}

/// Кнопка рейда видна на пройденном этапе; подпись — сколько рейдов доступно.
fn refresh_raid(
    selected: Res<Selected>,
    pick: Res<ConvoyPick>,
    progress: Res<Progress>,
    profile: Res<crate::menu::Profile>,
    supply: Res<crate::supplies::SupplyData>,
    mut buttons: Query<(&mut Visibility, &mut Skin, &Children), With<RaidButton>>,
    mut texts: Query<&mut Text>,
) {
    let stage = selected.0.filter(|s| !pick.0 && *s < progress.cleared);
    for (mut vis, mut skin, children) in &mut buttons {
        let Some(stage) = stage else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        let n = raids_left(stage, &progress, profile.supplies, &supply);
        let look = if n > 0 { Look::Go } else { Look::Off };
        if skin.0 != look {
            skin.0 = look;
        }
        let label = if n > 1 {
            format!("Рейд ×{n}")
        } else {
            "Рейд".to_string()
        };
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child)
                && text.0 != label
            {
                text.0 = label.clone();
            }
        }
    }
}
