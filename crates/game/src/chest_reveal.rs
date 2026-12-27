//! Открытие сундука: эффектное падение с отскоком → заряд и дрожь со сходящимися искрами →
//! взрыв крышки (огненное кольцо, сверхновая, фонтан искр и двойные лучи) → вылет рисованных
//! гача-карточек по дуге с приземлением и вспышкой → бонусные ресурсы и кнопки.
//!
//! Работает на любом экране (Склад в Меню и Звёздные сундуки на Карте).
//! Тап по экрану ускоряет открытие сразу к итогу.

use bevy::prelude::*;

use crate::audio::Sfx;
use crate::chests::Chest;
use crate::gear::{GearData, Item};
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, pressable, text};
use crate::storage::{SLOT_ICONS, main_stat, rarity_color};
use crate::style::{self, CardTier, Look, Skin};
use crate::view::Fonts;

/// Фаза падения сундука (тяжёлое приземление с отскоком).
const DROP_TIME: f32 = 0.34;
/// Сундук заряжается и дрожит до этого момента, затем крышка взрывается.
const SHAKE: f32 = 1.12;
/// Первый предмет вылетает через столько после открытия крышки.
const FIRST_OUT: f32 = 0.28;
/// Полёт предмета из сундука на место.
const FLY: f32 = 0.42;
const FLASH_TIME: f32 = 0.26;
/// Сундук: центр и размер.
const CHEST_X: f32 = 270.0;
const CHEST_Y: f32 = 278.0;
const CHEST_SIZE: f32 = 236.0;
/// Карточки: размер (до трёх предметов — крупнее), зазор, верх первого ряда, сколько в ряд и всего.
const CARD: Vec2 = Vec2::new(92.0, 126.0);
const CARD_BIG: Vec2 = Vec2::new(128.0, 174.0);
const CARD_GAP: f32 = 10.0;
const CARDS_TOP: f32 = 432.0;
const PER_ROW: usize = 5;
const SHOWN: usize = 15;
const RAYS_TURN: f32 = 0.038;

/// Что лежит в одной вылетающей карточке сундука: предмет снаряжения, ресурс или «+N на Складе».
#[derive(Clone)]
enum RevealCardKind {
    Gear(Item),
    Resource(&'static str, u32),
    More(usize),
}

impl RevealCardKind {
    fn rarity(&self) -> usize {
        match self {
            Self::Gear(item) => item.rarity,
            Self::Resource(kind, _) => match *kind {
                "doubloons" | "letters" | "figureheads" => 3,
                "ether" | "journals" | "charts" | "chest_voyage" => 2,
                "details" | "supplies" => 1,
                _ => 0,
            },
            Self::More(_) => 1,
        }
    }

    fn card_tier(&self) -> CardTier {
        match self.rarity() {
            0 => CardTier::Common,
            1 => CardTier::Rare,
            2 => CardTier::Epic,
            _ => CardTier::Legendary,
        }
    }
}

#[derive(Resource, Default)]
pub struct ChestReveal {
    kind: Option<Chest>,
    custom_title: Option<String>,
    count: u32,
    /// Карточки, которые вылетают из сундука (снаряжение или ресурсы звёздного сундука).
    cards_data: Vec<RevealCardKind>,
    bonus: Vec<(&'static str, u32)>,
    allow_again: bool,
    t: f32,
    /// Номер показа: новый показ — новая сцена.
    show: u32,
    built: u32,
    /// Служебные флаги звуков и приземления карточек.
    landed: usize,
    drop_sfx: bool,
    charge_sfx: bool,
    burst: bool,
    tail_shown: bool,
    tail_t: f32,
}

impl ChestReveal {
    pub fn start(
        &mut self,
        kind: Chest,
        count: u32,
        mut items: Vec<Item>,
        mut bonus: Vec<(&'static str, u32)>,
    ) {
        // Сначала самые крутые (Легендарные → Эпические → Редкие → Обычные), с комплектом первыми,
        // чтобы в «+N на Складе» попадали только самые слабые предметы.
        items.sort_by(|a, b| {
            b.rarity
                .cmp(&a.rarity)
                .then_with(|| b.set.is_some().cmp(&a.set.is_some()))
                .then_with(|| b.level.cmp(&a.level))
        });
        bonus.retain(|(_, n)| *n > 0);
        let n = items.len().min(SHOWN);
        let more = items.len().saturating_sub(n);
        let mut cards_data = Vec::with_capacity(n);
        for (i, item) in items.iter().take(n).enumerate() {
            if more > 0 && i + 1 == n {
                cards_data.push(RevealCardKind::More(more + 1));
            } else {
                cards_data.push(RevealCardKind::Gear(item.clone()));
            }
        }
        *self = Self {
            kind: Some(kind),
            custom_title: None,
            count,
            cards_data,
            bonus,
            allow_again: true,
            show: self.show + 1,
            built: self.built,
            ..default()
        };
    }

    /// Открытие сундука с ресурсами (например, Звёздный сундук главы на Карте).
    pub fn start_rewards(
        &mut self,
        kind: Chest,
        title: impl Into<String>,
        rewards: Vec<(&'static str, u32)>,
    ) {
        let mut cards_data: Vec<RevealCardKind> = rewards
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| RevealCardKind::Resource(k, n))
            .collect();
        cards_data.sort_by_key(|c| std::cmp::Reverse(c.rarity()));
        *self = Self {
            kind: Some(kind),
            custom_title: Some(title.into()),
            count: 1,
            cards_data,
            bonus: Vec::new(),
            allow_again: false,
            show: self.show + 1,
            built: self.built,
            ..default()
        };
    }

    pub fn active(&self) -> bool {
        self.kind.is_some()
    }

    fn cards(&self) -> usize {
        self.cards_data.len()
    }

    fn step(&self) -> f32 {
        (1.45 / self.cards().max(1) as f32).clamp(0.08, 0.26)
    }

    fn card_at(&self, i: usize) -> f32 {
        SHAKE + FIRST_OUT + i as f32 * self.step()
    }

    fn done_at(&self) -> f32 {
        match self.cards() {
            0 => SHAKE + FIRST_OUT,
            n => self.card_at(n - 1) + FLY + 0.14,
        }
    }

    /// Лучшая редкость внутри — цвет свечения и кольца взрыва.
    fn best(&self) -> usize {
        self.cards_data
            .iter()
            .map(RevealCardKind::rarity)
            .max()
            .unwrap_or(1)
    }

    fn accent_color(&self) -> Color {
        match self.best() {
            0 => Color::srgb(0.68, 0.78, 0.88),
            1 => Color::srgb(0.34, 0.76, 1.0),
            2 => Color::srgb(0.78, 0.46, 1.0),
            _ => GOLD,
        }
    }
}

fn card_size(n: usize) -> Vec2 {
    if n <= 3 { CARD_BIG } else { CARD }
}

/// Где лежит карточка `i` из `n`: ряды по пять, по центру.
fn card_pos(i: usize, n: usize) -> Vec2 {
    let size = card_size(n);
    let row = i / PER_ROW;
    let in_row = (n - row * PER_ROW).min(PER_ROW);
    let width = in_row as f32 * size.x + (in_row - 1) as f32 * CARD_GAP;
    let col = i % PER_ROW;
    Vec2::new(
        270.0 - width / 2.0 + col as f32 * (size.x + CARD_GAP),
        CARDS_TOP + row as f32 * (size.y + CARD_GAP),
    )
}

#[derive(Component)]
struct RevealRoot;

#[derive(Component)]
struct ChestImage;

#[derive(Component)]
struct ChestBeam;

#[derive(Component)]
struct ChestRays(f32);

#[derive(Component)]
struct ChestGlow;

#[derive(Component)]
struct DropRing;

#[derive(Component)]
struct OpenRing;

#[derive(Component)]
struct OpenBurst;

#[derive(Component)]
struct Flash;

/// Сходящиеся искры во время заряда сундука.
#[derive(Component)]
struct ChargeSpark {
    angle: f32,
    start_r: f32,
    delay: f32,
    speed: f32,
}

/// Фонтан искр и звёздочек, вылетающих из открытого сундука.
#[derive(Component)]
struct FountainSpark {
    vx: f32,
    vy: f32,
    spin: f32,
    delay: f32,
    life: f32,
    size: f32,
}

/// Мягкие фоновые искры сцены.
#[derive(Component)]
struct ChestMote {
    base_x: f32,
    base_y: f32,
    speed: f32,
    sway: f32,
    phase: f32,
    alpha: f32,
}

/// Карточка предмета: номер и целевое положение (левый верхний угол).
#[derive(Component)]
struct Card(usize, Vec2);

/// Вспышка при приземлении карточки.
#[derive(Component)]
struct CardLandBurst {
    elapsed: f32,
    duration: f32,
    max_scale: f32,
}

/// Ресурсы и кнопки — плавно выезжают после всех карточек.
#[derive(Component)]
struct Tail;

/// Подсказка внизу экрана, исчезает при показе итога.
#[derive(Component)]
struct ChestHint;

pub fn plugin(app: &mut App) {
    app.init_resource::<ChestReveal>()
        .add_systems(OnEnter(crate::Screen::Menu), maybe_dev_preview)
        .add_systems(
            Update,
            (
                drive,
                build,
                animate,
                animate_particles,
                animate_land_bursts,
            )
                .chain(),
        );
}

/// Инструмент визуальной проверки анимации сундуков: `SKYBOUND_CHEST=charge|burst|cards|done`.
fn maybe_dev_preview(mut reveal: ResMut<ChestReveal>) {
    let Ok(mode) = std::env::var("SKYBOUND_CHEST") else {
        return;
    };
    let sample = vec![
        Item {
            id: 1,
            slot: 2,
            rarity: 0,
            level: 0,
            extras: Vec::new(),
            set: None,
        },
        Item {
            id: 2,
            slot: 1,
            rarity: 1,
            level: 0,
            extras: Vec::new(),
            set: Some("storm".into()),
        },
        Item {
            id: 3,
            slot: 3,
            rarity: 1,
            level: 0,
            extras: Vec::new(),
            set: None,
        },
        Item {
            id: 4,
            slot: 0,
            rarity: 2,
            level: 0,
            extras: Vec::new(),
            set: Some("corsair".into()),
        },
        Item {
            id: 5,
            slot: 0,
            rarity: 3,
            level: 0,
            extras: Vec::new(),
            set: Some("aether".into()),
        },
    ];
    reveal.start(
        Chest::Event,
        1,
        sample,
        vec![("silver", 650), ("details", 24), ("doubloons", 30)],
    );
    match mode.as_str() {
        "charge" => reveal.t = 0.0,
        "burst" => reveal.t = 1.05,
        "cards" => reveal.t = 1.65,
        "done" => reveal.t = 3.2,
        _ => {}
    }
}

fn drive(time: Res<Time>, mut reveal: ResMut<ChestReveal>) {
    if reveal.active() {
        reveal.t += time.delta_secs();
        if reveal.tail_shown {
            reveal.tail_t += time.delta_secs();
        }
    }
}

fn chest_image(kind: Chest, open: bool) -> String {
    if open {
        format!("ui/icon_{}_open.png", kind.icon())
    } else {
        format!("ui/icon_{}.png", kind.icon())
    }
}

fn resource_label(kind: &str) -> &'static str {
    match kind {
        "silver" => "Серебро",
        "doubloons" => "Дублоны",
        "letters" => "Листы",
        "journals" => "Журналы",
        "charts" => "Лоции",
        "details" => "Детали",
        "supplies" => "Припасы",
        "ether" => "Эфир",
        "planks" => "Доски",
        "figureheads" => "Фигуры",
        _ => "Награда",
    }
}

#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    mut reveal: ResMut<ChestReveal>,
    roots: Query<Entity, With<RevealRoot>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    gear_data: Res<GearData>,
    chests: Res<crate::chests::ChestData>,
    profile: Res<Profile>,
) {
    let want = if reveal.active() { reveal.show } else { 0 };
    if reveal.built == want && (want != 0 || roots.is_empty()) {
        return;
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    reveal.built = want;
    let Some(kind) = reveal.kind else {
        return;
    };
    let accent = reveal.accent_color();
    let title = match &reveal.custom_title {
        Some(custom) => custom.clone(),
        None => {
            let name = &chests.def(kind).name;
            if reveal.count > 1 {
                format!("{name} ×{}", reveal.count)
            } else {
                name.clone()
            }
        }
    };

    let mut root = commands.spawn((
        RevealRoot,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgb(0.02, 0.04, 0.09)),
        GlobalZIndex(45),
    ));

    // Глубокий небесный фон с затемнением для максимального контраста эффектов.
    root.with_child((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(assets.load("backgrounds/crew.jpg"))
            .with_color(Color::srgba(0.11, 0.17, 0.31, 0.42)),
        Pickable::IGNORE,
    ));

    // Тап по экрану — мгновенно перейти к итогу.
    root.observe(|_: On<PointerClick>, mut reveal: ResMut<ChestReveal>| {
        let done = reveal.done_at();
        if reveal.t < done {
            reveal.t = done;
        }
    });

    root.with_children(|root| {
        // 14 фоновых плывущих искр.
        for i in 0..14 {
            let f = i as f32;
            let sz = 12.0 + (i % 4) as f32 * 5.0;
            let bx = 22.0 + ((i * 71) % 496) as f32;
            let by = ((i * 117) % 780) as f32;
            let col = if i % 3 == 0 { GOLD } else { accent };
            root.spawn((
                ChestMote {
                    base_x: bx,
                    base_y: by,
                    speed: 22.0 + (i % 5) as f32 * 9.0,
                    sway: 12.0 + (i % 3) as f32 * 8.0,
                    phase: f * 0.9,
                    alpha: 0.36 + (i % 3) as f32 * 0.14,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(bx),
                    top: px(80.0 + by),
                    width: px(sz),
                    height: px(sz),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png")).with_color(col.with_alpha(0.35)),
                Pickable::IGNORE,
            ));
        }

        // Заголовок сундука сверху.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(64),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            style::UiPopIn::staggered(0.0, 0.0, -16.0, 0.94, 0.24),
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    padding: UiRect::axes(px(22), px(8)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(style::GLASS_BG),
                BorderColor::all(style::GLASS_BORDER),
                BoxShadow::new(
                    accent.with_alpha(0.35),
                    px(0),
                    px(3),
                    px(1),
                    px(14),
                ),
            ))
            .with_child(style::heading(&fonts, title, 23.0, style::GLASS_GOLD));
        });

        // Вертикальный небесный столб света позади сундука.
        root.spawn((
            ChestBeam,
            Node {
                position_type: PositionType::Absolute,
                left: px(CHEST_X - 135.0),
                top: px(-50.0),
                width: px(270.0),
                height: px(560.0),
                ..default()
            },
            ImageNode {
                image: assets.load("fx/beam.png"),
                color: accent.with_alpha(0.0),
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            UiTransform {
                scale: Vec2::new(0.45, 0.6),
                ..default()
            },
            Pickable::IGNORE,
        ));

        // Двойные встречно-вращающиеся лучи света.
        for (size, dir) in [(720.0_f32, 1.0_f32), (500.0, -1.45)] {
            root.spawn((
                ChestRays(dir),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(size),
                    height: px(size),
                    left: px(CHEST_X - size / 2.0),
                    top: px(CHEST_Y - size / 2.0),
                    ..default()
                },
                ImageNode::new(assets.load("ui/rays.png")).with_color(accent.with_alpha(0.0)),
                UiTransform::default(),
                Pickable::IGNORE,
            ));
        }

        // Кольцо удара при падении сундука на палубу.
        root.spawn((
            DropRing,
            Node {
                position_type: PositionType::Absolute,
                width: px(260),
                height: px(120),
                left: px(CHEST_X - 130.0),
                top: px(CHEST_Y + 34.0),
                ..default()
            },
            ImageNode {
                image: assets.load("fx/fire_ring.png"),
                color: GOLD.with_alpha(0.0),
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            UiTransform {
                scale: Vec2::splat(0.3),
                ..default()
            },
            Pickable::IGNORE,
        ));

        // Центральный ореол свечения.
        let g = 420.0;
        root.spawn((
            ChestGlow,
            Node {
                position_type: PositionType::Absolute,
                width: px(g),
                height: px(g),
                left: px(CHEST_X - g / 2.0),
                top: px(CHEST_Y - g / 2.0),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.0)),
            UiTransform::default(),
            Pickable::IGNORE,
        ));

        // Ударное огненно-золотое кольцо в момент откидывания крышки.
        root.spawn((
            OpenRing,
            Node {
                position_type: PositionType::Absolute,
                width: px(380),
                height: px(380),
                left: px(CHEST_X - 190.0),
                top: px(CHEST_Y - 190.0),
                ..default()
            },
            ImageNode::new(assets.load("fx/fire_ring.png")).with_color(accent.with_alpha(0.0)),
            UiTransform {
                scale: Vec2::splat(0.2),
                ..default()
            },
            Pickable::IGNORE,
        ));

        // Сверхновая вспышка за/над сундуком при открытии.
        root.spawn((
            OpenBurst,
            Node {
                position_type: PositionType::Absolute,
                width: px(420),
                height: px(420),
                left: px(CHEST_X - 210.0),
                top: px(CHEST_Y - 210.0),
                ..default()
            },
            ImageNode::new(assets.load("fx/vfx/ult_burst.png"))
                .with_color(accent.with_alpha(0.0)),
            UiTransform {
                scale: Vec2::splat(0.2),
                ..default()
            },
            Pickable::IGNORE,
        ));

        // 14 сходящихся искр во время заряда (до открытия крышки).
        for i in 0..14 {
            let f = i as f32;
            let angle = f * std::f32::consts::TAU / 14.0;
            let sz = 16.0 + (i % 3) as f32 * 6.0;
            root.spawn((
                ChargeSpark {
                    angle,
                    start_r: 180.0 + (i % 4) as f32 * 38.0,
                    delay: DROP_TIME + (i % 5) as f32 * 0.045,
                    speed: 0.56 + (i % 3) as f32 * 0.10,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(CHEST_X - sz / 2.0),
                    top: px(CHEST_Y - sz / 2.0),
                    width: px(sz),
                    height: px(sz),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.0)),
                Pickable::IGNORE,
            ));
        }

        // Сам сундук (падает сверху, дрожит, затем открывается с пружинным толчком).
        root.spawn((
            ChestImage,
            Node {
                position_type: PositionType::Absolute,
                width: px(CHEST_SIZE),
                height: px(CHEST_SIZE),
                left: px(CHEST_X - CHEST_SIZE / 2.0),
                top: px(CHEST_Y - CHEST_SIZE / 2.0),
                ..default()
            },
            ImageNode::new(assets.load(chest_image(kind, false))),
            UiTransform {
                translation: Val2::px(0.0, -150.0),
                scale: Vec2::new(0.84, 1.12),
                ..default()
            },
            Pickable::IGNORE,
        ));

        // 18 фонтанных искр и звёздочек, бьющих из открытой крышки.
        for i in 0..18 {
            let f = i as f32;
            let spread = (f / 17.0) * 2.0 - 1.0; // -1..1
            let jitter = ((i * 37) % 11) as f32 / 11.0;
            let is_star = i % 3 == 0;
            let sz = if is_star {
                18.0 + (i % 2) as f32 * 6.0
            } else {
                16.0 + (i % 3) as f32 * 8.0
            };
            let tex = if is_star {
                "ui/star.png"
            } else {
                "fx/glow.png"
            };
            let col = if is_star { Color::WHITE } else { accent };
            root.spawn((
                FountainSpark {
                    vx: spread * (165.0 + jitter * 120.0),
                    vy: -(280.0 + jitter * 220.0),
                    spin: if i % 2 == 0 { 4.2 } else { -4.2 },
                    delay: (i % 4) as f32 * 0.03,
                    life: 0.72 + jitter * 0.42,
                    size: sz,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(CHEST_X - sz / 2.0),
                    top: px(CHEST_Y - sz / 2.0),
                    width: px(sz),
                    height: px(sz),
                    ..default()
                },
                ImageNode::new(assets.load(tex)).with_color(col.with_alpha(0.0)),
                UiTransform::default(),
                Pickable::IGNORE,
            ));
        }

        // Вылетающие карточки снаряжения / наград.
        let n = reveal.cards();
        let size = card_size(n);
        let k = size.x / CARD.x;
        for (i, item_kind) in reveal.cards_data.iter().enumerate() {
            let pos = card_pos(i, n);
            let mut card = root.spawn((
                Card(i, pos),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(pos.x),
                    top: px(pos.y),
                    width: px(size.x),
                    height: px(size.y),
                    ..default()
                },
                UiTransform::from_scale(Vec2::ZERO),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
            card.with_children(|c| match item_kind {
                RevealCardKind::Gear(item) => {
                    item_card(c, &assets, &fonts, &gear_data, item, k);
                }
                RevealCardKind::Resource(res_kind, qty) => {
                    resource_card(c, &assets, &fonts, res_kind, *qty, item_kind.card_tier(), k);
                }
                RevealCardKind::More(more) => more_card(c, &fonts, *more),
            });
        }

        // Бонусные ресурсы и кнопки снизу (плавно выезжают по завершении).
        let rows = n.div_ceil(PER_ROW).max(1);
        let tail_top = (CARDS_TOP + rows as f32 * (size.y + CARD_GAP) + 12.0).min(808.0);
        root.spawn((
            Tail,
            Node {
                position_type: PositionType::Absolute,
                top: px(tail_top),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(12),
                ..default()
            },
            UiTransform {
                translation: Val2::px(0.0, 24.0),
                scale: Vec2::splat(0.94),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|tail| {
            if !reveal.bonus.is_empty() {
                tail.spawn((
                    Node {
                        padding: UiRect::axes(px(16), px(7)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(11)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_BG),
                    BorderColor::all(style::GLASS_BORDER),
                ))
                .with_children(|tray| {
                    style::costs(tray, &assets, &fonts, &reveal.bonus, 17.0, Color::WHITE);
                });
            }
            tail.spawn(Node {
                column_gap: px(12),
                ..default()
            })
            .with_children(|row| {
                let left = if reveal.allow_again {
                    profile.chests.get(&kind).copied().unwrap_or(0)
                } else {
                    0
                };
                if left > 0 {
                    let mut again = button(row, &fonts, format!("Ещё · {left}"), Look::Dark);
                    again.observe(move |mut click: On<PointerClick>, mut commands: Commands| {
                        click.propagate(false);
                        commands.run_system_cached_with(crate::storage::open_chests, (kind, 1));
                    });
                }
                let mut take = button(row, &fonts, "Забрать".into(), Look::Go);
                take.observe(
                    |mut click: On<PointerClick>,
                     mut reveal: ResMut<ChestReveal>,
                     mut rebuild: ResMut<MenuRebuild>| {
                        click.propagate(false);
                        reveal.kind = None;
                        rebuild.0 = true;
                    },
                );
            });
        });

        // Подсказка в самом низу, пока идёт анимация.
        root.spawn((
            ChestHint,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(28),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child(text(
            &fonts,
            "Нажмите, чтобы ускорить",
            false,
            12.5,
            style::TEXT_DIM,
        ));

        // Экранная вспышка поверх всего (гаснет сама).
        root.spawn((
            Flash,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
        ));
    });
}

fn button<'a>(
    row: &'a mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: String,
    look: Look,
) -> EntityCommands<'a> {
    let mut b = row.spawn((
        Node {
            width: px(182),
            height: px(54),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(look),
    ));
    b.with_child(text(fonts, label, true, 19.0, Color::WHITE));
    pressable(&mut b);
    style::hover_lift(&mut b);
    b
}

/// Рисованная гача-карточка выпавшего снаряжения на подложке `ui/gacha_card_*.png`.
fn item_card(
    c: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    gear_data: &GearData,
    item: &Item,
    k: f32,
) {
    let tier = match item.rarity {
        0 => CardTier::Common,
        1 => CardTier::Rare,
        2 => CardTier::Epic,
        _ => CardTier::Legendary,
    };
    let color = rarity_color(item.rarity);
    let glow = if item.rarity >= 3 {
        GOLD.with_alpha(0.85)
    } else if item.rarity == 2 {
        color.with_alpha(0.78)
    } else if item.rarity == 1 {
        color.with_alpha(0.45)
    } else {
        Color::srgba(0.0, 0.0, 0.0, 0.45)
    };
    c.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(if item.rarity >= 2 { 2.0 } else { 1.5 })),
            border_radius: BorderRadius::all(px(12)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.09, 0.16, 0.98)),
        BorderColor::all(if item.rarity >= 3 {
            style::GLASS_GOLD
        } else {
            color
        }),
        BoxShadow::new(glow, px(0), px(3), px(2), px(14)),
    ))
    .with_children(|c| {
        // Полнотекстурная рисованная гача-подложка.
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            style::gacha_card_bg(assets, tier),
            Pickable::IGNORE,
        ));

        // Верхняя лента редкости.
        c.spawn((
            Node {
                width: percent(100),
                padding: UiRect::vertical(px(3.0 * k)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(if item.rarity >= 3 {
                Color::srgba(0.76, 0.50, 0.08, 0.92)
            } else {
                color.with_alpha(0.58)
            }),
        ))
        .with_child(style::heading(
            fonts,
            gear_data.rarities[item.rarity].name.clone(),
            (10.0 * k).clamp(10.0, 14.5),
            Color::WHITE,
        ));

        // Иконка слота с пульсирующим ореолом редкости.
        c.spawn(Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|mid| {
            let mut halo = mid.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(74.0 * k),
                    height: px(74.0 * k),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png")).with_color(
                    if item.rarity >= 3 { GOLD } else { color }.with_alpha(
                        if item.rarity >= 2 { 0.78 } else { 0.40 },
                    ),
                ),
                Pickable::IGNORE,
            ));
            if item.rarity >= 2 {
                halo.insert(style::UiGlowPulse::new(item.id as f32 * 0.9));
            }
            mid.spawn(style::icon(
                assets,
                SLOT_ICONS[item.slot.min(SLOT_ICONS.len() - 1)],
                56.0 * k,
            ));
        });

        // Нижняя капсула основной характеристики (по центру, без тесноты).
        let (stat, n) = main_stat(gear_data, item);
        c.spawn((
            Node {
                margin: UiRect::bottom(px(6.0 * k)),
                padding: UiRect::axes(px(8.0 * k), px(2.0 * k)),
                column_gap: px(3),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.08, 0.15, 0.88)),
            BorderColor::all(color.with_alpha(0.65)),
        ))
        .with_children(|l| {
            l.spawn((
                Node {
                    width: px(14.0 * k),
                    height: px(14.0 * k),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/stat_{stat}.png"))),
            ));
            l.spawn(style::heading(
                fonts,
                n.to_string(),
                (13.5 * k).clamp(12.5, 19.0),
                Color::WHITE,
            ));
        });

        // Компактная метка комплекта в правом верхнем углу под лентой редкости.
        if let Some(set_id) = item.set.as_deref()
            && let Some(set) = gear_data.set_def(set_id)
        {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(22.0 * k),
                    right: px(5.0 * k),
                    padding: UiRect::axes(px(4.0 * k), px(1.0 * k)),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(set.bevy_color().with_alpha(0.92)),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(
                fonts,
                set.name.chars().take(3).collect::<String>(),
                (9.0 * k).clamp(9.0, 12.0),
                Color::srgb(0.05, 0.08, 0.14),
            ));
        }
    });
}

/// Рисованная гача-карточка ресурса из звёздного сундука.
fn resource_card(
    c: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    kind: &str,
    qty: u32,
    tier: CardTier,
    k: f32,
) {
    let accent = tier.glow();
    c.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2.0)),
            border_radius: BorderRadius::all(px(12)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.09, 0.16, 0.98)),
        BorderColor::all(accent),
        BoxShadow::new(accent.with_alpha(0.62), px(0), px(3), px(2), px(14)),
    ))
    .with_children(|c| {
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            style::gacha_card_bg(assets, tier),
            Pickable::IGNORE,
        ));
        c.spawn((
            Node {
                width: percent(100),
                padding: UiRect::vertical(px(3.0 * k)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.11, 0.21, 0.78)),
        ))
        .with_child(style::heading(
            fonts,
            resource_label(kind),
            (10.5 * k).clamp(10.0, 14.5),
            PARCHMENT,
        ));
        c.spawn(Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|mid| {
            mid.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(74.0 * k),
                    height: px(74.0 * k),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.60)),
                style::UiGlowPulse::new(0.5),
                Pickable::IGNORE,
            ));
            mid.spawn(style::icon(assets, kind, 54.0 * k));
        });
        c.spawn((
            Node {
                margin: UiRect::bottom(px(6.0 * k)),
                padding: UiRect::axes(px(9.0 * k), px(2.0 * k)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.08, 0.15, 0.88)),
            BorderColor::all(accent.with_alpha(0.7)),
        ))
        .with_child(style::heading(
            fonts,
            format!("+{qty}"),
            (14.0 * k).clamp(13.0, 20.0),
            style::GLASS_GOLD,
        ));
    });
}

fn more_card(c: &mut ChildSpawnerCommands, fonts: &Fonts, more: usize) {
    c.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(style::GLASS_BG),
        BorderColor::all(style::GLASS_BORDER),
    ))
    .with_children(|c| {
        c.spawn(style::heading(fonts, format!("+{more}"), 26.0, style::GLASS_GOLD));
        c.spawn(text(fonts, "на Складе", false, 11.5, style::TEXT_DIM));
    });
}

/// Падение, заряд, взрыв крышки, двойные лучи, фонтан карточек и итог.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate(
    time: Res<Time>,
    mut commands: Commands,
    mut reveal: ResMut<ChestReveal>,
    assets: Res<AssetServer>,
    mut chest: Query<(&mut UiTransform, &mut ImageNode), (With<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<ChestGlow>, Without<DropRing>, Without<OpenRing>, Without<OpenBurst>, Without<Card>, Without<Tail>)>,
    mut beam: Query<(&mut UiTransform, &mut ImageNode), (With<ChestBeam>, Without<ChestImage>, Without<ChestRays>, Without<ChestGlow>, Without<DropRing>, Without<OpenRing>, Without<OpenBurst>, Without<Card>, Without<Tail>)>,
    mut rays: Query<(&ChestRays, &mut UiTransform, &mut ImageNode), (Without<ChestImage>, Without<ChestBeam>, Without<ChestGlow>, Without<DropRing>, Without<OpenRing>, Without<OpenBurst>, Without<Card>, Without<Tail>)>,
    mut glow: Query<(&mut UiTransform, &mut ImageNode), (With<ChestGlow>, Without<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<DropRing>, Without<OpenRing>, Without<OpenBurst>, Without<Card>, Without<Tail>)>,
    mut drop_ring: Query<(&mut UiTransform, &mut ImageNode), (With<DropRing>, Without<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<ChestGlow>, Without<OpenRing>, Without<OpenBurst>, Without<Card>, Without<Tail>)>,
    mut open_ring: Query<(&mut UiTransform, &mut ImageNode), (With<OpenRing>, Without<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<ChestGlow>, Without<DropRing>, Without<OpenBurst>, Without<Card>, Without<Tail>)>,
    mut open_burst: Query<(&mut UiTransform, &mut ImageNode), (With<OpenBurst>, Without<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<ChestGlow>, Without<DropRing>, Without<OpenRing>, Without<Card>, Without<Tail>)>,
    mut flash: Query<&mut BackgroundColor, With<Flash>>,
    mut cards: Query<(Entity, &Card, &mut UiTransform, &mut Visibility), (Without<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<ChestGlow>, Without<DropRing>, Without<OpenRing>, Without<OpenBurst>, Without<Tail>)>,
    mut tail: Query<(&mut Visibility, &mut UiTransform), (With<Tail>, Without<Card>, Without<ChestHint>, Without<ChestImage>, Without<ChestRays>, Without<ChestBeam>, Without<ChestGlow>, Without<DropRing>, Without<OpenRing>, Without<OpenBurst>)>,
    mut hint: Query<&mut Visibility, (With<ChestHint>, Without<Tail>, Without<Card>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(kind) = reveal.kind else {
        return;
    };
    if reveal.built != reveal.show {
        return;
    }
    let t = reveal.t;
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let accent = reveal.accent_color();
    let best = reveal.best();
    let mut flash_to: Option<f32> = None;

    // 1. Звук удара при посадке сундука и звук заряда.
    if t >= DROP_TIME * 0.62 && !reveal.drop_sfx {
        reveal.drop_sfx = true;
        sfx.write(Sfx("hammer"));
    }
    if t >= DROP_TIME + 0.08 && !reveal.charge_sfx && t < SHAKE {
        reveal.charge_sfx = true;
        sfx.write(Sfx("skill"));
    }

    // 2. Взрыв крышки.
    let opened = t >= SHAKE;
    if opened && !reveal.burst {
        reveal.burst = true;
        for (_, mut image) in &mut chest {
            image.image = assets.load(chest_image(kind, true));
        }
        flash_to = Some(if best >= 2 { 0.36 } else { 0.24 });
        sfx.write(Sfx(if best >= 2 { "ssr" } else { "levelup" }));
    }

    // 3. Анимация самого сундука: падение + squash-and-stretch → дрожь + сжатие → взрывной отскок + дыхание.
    for (mut transform, _) in &mut chest {
        if t < DROP_TIME {
            let k = (t / DROP_TIME).clamp(0.0, 1.0);
            if k < 0.64 {
                // Свободное падение.
                let fall = k / 0.64;
                let y = -150.0 * (1.0 - fall * fall);
                transform.translation = Val2::px(0.0, y);
                transform.scale = Vec2::new(0.86 + 0.10 * fall, 1.14 - 0.10 * fall);
            } else {
                // Сжатие и упругий отскок от палубы.
                let b = (k - 0.64) / 0.36;
                let squash = (b * std::f32::consts::PI).sin();
                transform.translation = Val2::px(0.0, squash * 8.0);
                transform.scale = Vec2::new(1.0 + 0.16 * squash, 1.0 - 0.14 * squash);
            }
            transform.rotation = Rot2::IDENTITY;
        } else if !opened {
            let charge = ((t - DROP_TIME) / (SHAKE - DROP_TIME)).clamp(0.0, 1.0);
            let sq = charge * charge;
            // За 0.18с до открытия сундук слегка приседает перед рывком крышки!
            let crouch = ((charge - 0.78) / 0.22).clamp(0.0, 1.0);
            transform.scale = Vec2::new(1.0 + 0.11 * crouch, 1.0 - 0.10 * crouch);
            transform.rotation = Rot2::radians((t * 46.0).sin() * (0.02 + 0.14 * sq));
            transform.translation = Val2::px(
                (t * 62.0).sin() * 4.5 * sq,
                -((t * 22.0).sin().abs() * 11.0 * sq) + crouch * 8.0,
            );
        } else {
            let k = ((t - SHAKE) / 0.36).clamp(0.0, 1.0);
            let pop = (1.0 - k).powi(2);
            let bob = (now * 2.2).sin() * 3.0 * k;
            transform.scale = Vec2::new(
                1.0 + 0.24 * pop - 0.06 * (k * std::f32::consts::PI).sin(),
                1.0 + 0.28 * pop + 0.04 * (k * std::f32::consts::PI).sin(),
            );
            transform.rotation = Rot2::IDENTITY;
            transform.translation = Val2::px(0.0, -14.0 * pop + bob);
        }
    }

    // 4. Кольцо пыли/света при посадке сундука.
    let drop_ring_k = ((t - DROP_TIME * 0.60) / 0.38).clamp(0.0, 1.0);
    for (mut tr, mut img) in &mut drop_ring {
        if drop_ring_k <= 0.0 || drop_ring_k >= 1.0 {
            img.color = GOLD.with_alpha(0.0);
        } else {
            let ease = 1.0 - (1.0 - drop_ring_k).powi(2);
            tr.scale = Vec2::splat(0.35 + 1.05 * ease);
            img.color = GOLD.with_alpha((1.0 - drop_ring_k).powi(2) * 0.55);
        }
    }

    // 5. Небесный столб света.
    for (mut tr, mut img) in &mut beam {
        if !opened {
            let charge = ((t - DROP_TIME) / (SHAKE - DROP_TIME)).clamp(0.0, 1.0);
            tr.scale = Vec2::new(0.32 + 0.48 * charge, 0.65 + 0.35 * charge);
            img.color = accent.with_alpha(charge * 0.42);
        } else {
            let k = ((t - SHAKE) / 0.45).clamp(0.0, 1.0);
            let flare = 1.0 + 0.55 * (1.0 - k).powi(2);
            let pulse = 0.42 + 0.14 * (now * 3.0).sin();
            tr.scale = Vec2::new(0.95 * flare, 1.05);
            img.color = accent.with_alpha((pulse + 0.42 * (1.0 - k)).min(0.92));
        }
    }

    // 6. Центральный ореол.
    for (mut tr, mut img) in &mut glow {
        if opened {
            let pulse = 0.82 + 0.14 * (now * 3.0).sin();
            tr.scale = Vec2::splat(1.0 + 0.08 * (now * 2.4).sin());
            img.color = accent.with_alpha(pulse);
        } else {
            let charge = ((t - DROP_TIME) / (SHAKE - DROP_TIME)).clamp(0.0, 1.0);
            let beat = 0.45 + 0.35 * (t * 14.0).sin().abs();
            tr.scale = Vec2::splat(0.55 + 0.55 * charge);
            img.color = accent.with_alpha(charge * beat);
        }
    }

    // 7. Двойные встречно-вращающиеся лучи.
    for (ChestRays(dir), mut transform, mut image) in &mut rays {
        transform.rotation = Rot2::radians(now * RAYS_TURN * *dir * std::f32::consts::TAU);
        if opened {
            let k = ((t - SHAKE) / 0.28).clamp(0.0, 1.0);
            let breathe = 1.0 + 0.05 * (now * 2.2 + *dir).sin();
            transform.scale = Vec2::splat((0.65 + 0.38 * k) * breathe);
            let max_a = if *dir > 0.0 { 0.66 } else { 0.34 };
            image.color = accent.with_alpha(max_a * k);
        } else {
            let charge = ((t - DROP_TIME) / (SHAKE - DROP_TIME)).clamp(0.0, 1.0);
            transform.scale = Vec2::splat(0.35 + 0.32 * charge);
            image.color = accent.with_alpha(0.18 * charge);
        }
    }

    // 8. Огненное ударное кольцо и сверхновая при открытии крышки.
    let open_k = ((t - SHAKE) / 0.66).clamp(0.0, 1.0);
    for (mut tr, mut img) in &mut open_ring {
        if !opened || open_k >= 1.0 {
            img.color = accent.with_alpha(0.0);
        } else {
            let ease = 1.0 - (1.0 - open_k).powi(3);
            tr.scale = Vec2::splat(0.28 + 1.85 * ease);
            tr.rotation = Rot2::radians(open_k * 1.1);
            img.color = accent.with_alpha((1.0 - open_k).powi(2) * 0.96);
        }
    }
    let burst_k = ((t - SHAKE) / 0.46).clamp(0.0, 1.0);
    for (mut tr, mut img) in &mut open_burst {
        if !opened || burst_k >= 1.0 {
            img.color = accent.with_alpha(0.0);
        } else {
            let ease = 1.0 - (1.0 - burst_k).powi(2);
            tr.scale = Vec2::splat(0.25 + 1.65 * ease);
            tr.rotation = Rot2::radians(-burst_k * 0.7);
            img.color = accent.with_alpha((1.0 - burst_k).powi(2) * 0.96);
        }
    }

    // 9. Карточки вылетают из сундука по высокой параболической дуге с наклоном и вспышкой при посадке.
    let n = reveal.cards();
    let size = card_size(n);
    let mut landed = reveal.landed;
    let mut best_landed: Option<usize> = None;
    for (card_entity, Card(i, pos), mut transform, mut vis) in &mut cards {
        let k = (t - reveal.card_at(*i)) / FLY;
        if k <= 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let k = k.min(1.0);
        let ease = 1.0 - (1.0 - k).powi(3);
        let from = Vec2::new(CHEST_X - size.x / 2.0, CHEST_Y - size.y / 2.0) - *pos;
        let arc = -115.0 * (k * std::f32::consts::PI).sin();
        transform.translation = Val2::px(from.x * (1.0 - ease), from.y * (1.0 - ease) + arc);
        // Лёгкий динамический крен карточки в полёте, выравнивается к посадке.
        let tilt = (-from.x / 260.0).clamp(-1.0, 1.0) * 0.24 * (k * std::f32::consts::PI).sin();
        transform.rotation = Rot2::radians(tilt);
        let overshoot = if k > 0.55 {
            1.0 + 0.14 * (((k - 0.55) / 0.45) * std::f32::consts::PI).sin()
        } else {
            1.0
        };
        transform.scale = Vec2::splat((0.22 + 0.78 * ease) * overshoot);

        if k >= 1.0 && *i >= reveal.landed {
            landed = landed.max(*i + 1);
            let rarity = reveal.cards_data.get(*i).map_or(0, RevealCardKind::rarity);
            best_landed = best_landed.max(Some(rarity));

            // Локальная вспышка при приземлении карточки!
            let b_tex = if rarity >= 2 {
                "fx/vfx/ult_burst.png"
            } else {
                "fx/glow.png"
            };
            let b_col = if rarity >= 3 {
                GOLD
            } else {
                rarity_color(rarity)
            };
            let b_sz = size.x * 1.55;
            commands.entity(card_entity).with_child((
                CardLandBurst {
                    elapsed: 0.0,
                    duration: if rarity >= 2 { 0.42 } else { 0.26 },
                    max_scale: if rarity >= 2 { 1.65 } else { 1.25 },
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px((size.x - b_sz) * 0.5),
                    top: px((size.y - b_sz) * 0.5),
                    width: px(b_sz),
                    height: px(b_sz),
                    ..default()
                },
                ImageNode::new(assets.load(b_tex)).with_color(b_col.with_alpha(0.95)),
                UiTransform {
                    scale: Vec2::splat(0.35),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
    }
    reveal.landed = landed.min(n);

    match best_landed {
        Some(2..) => {
            flash_to = Some(0.28);
            sfx.write(Sfx("ssr"));
        }
        Some(1) => {
            sfx.write(Sfx("skill"));
        }
        Some(_) => {
            sfx.write(Sfx("flip"));
        }
        None => {}
    }

    // 10. Плавный выезд бонусов и кнопок после приземления всех карточек.
    if t >= reveal.done_at() {
        if !reveal.tail_shown {
            reveal.tail_shown = true;
            reveal.tail_t = 0.0;
            if !reveal.bonus.is_empty() {
                sfx.write(Sfx("coin"));
            }
        }
        let tk = (reveal.tail_t / 0.26).clamp(0.0, 1.0);
        let te = 1.0 - (1.0 - tk).powi(3);
        for (mut vis, mut tr) in &mut tail {
            *vis = Visibility::Inherited;
            tr.translation = Val2::px(0.0, 24.0 * (1.0 - te));
            tr.scale = Vec2::splat(0.94 + 0.06 * te);
        }
        for mut vis in &mut hint {
            *vis = Visibility::Hidden;
        }
    }

    // 11. Экранная вспышка.
    for mut bg in &mut flash {
        bg.0 = match flash_to {
            Some(a) => Color::srgba(1.0, 0.96, 0.84, a),
            None => bg.0.with_alpha((bg.0.alpha() - dt / FLASH_TIME).max(0.0)),
        };
    }
}

#[allow(clippy::type_complexity)]
fn animate_particles(
    time: Res<Time>,
    reveal: Res<ChestReveal>,
    mut charge: Query<(&ChargeSpark, &mut Node, &mut ImageNode), (Without<FountainSpark>, Without<ChestMote>)>,
    mut fountain: Query<(&FountainSpark, &mut Node, &mut UiTransform, &mut ImageNode), (Without<ChargeSpark>, Without<ChestMote>)>,
    mut motes: Query<(&ChestMote, &mut Node, &mut ImageNode), (Without<ChargeSpark>, Without<FountainSpark>)>,
) {
    if !reveal.active() {
        return;
    }
    let t = reveal.t;
    let now = time.elapsed_secs();
    let accent = reveal.accent_color();

    // Сходящиеся искры во время заряда сундука.
    for (sp, mut node, mut img) in &mut charge {
        if t >= SHAKE {
            img.color = accent.with_alpha(0.0);
            continue;
        }
        let k = ((t - sp.delay) / sp.speed).clamp(0.0, 1.0);
        if k <= 0.0 || k >= 1.0 {
            img.color = accent.with_alpha(0.0);
            continue;
        }
        let r = sp.start_r * (1.0 - k * k);
        let ang = sp.angle + k * 2.1;
        node.left = px(CHEST_X + ang.cos() * r - 10.0);
        node.top = px(CHEST_Y + ang.sin() * r - 10.0);
        let a = (k * 3.5).min(1.0) * (1.0 - ((k - 0.78) / 0.22).clamp(0.0, 1.0));
        img.color = accent.with_alpha(a * 0.92);
    }

    // Фонтан искр и звёздочек из открытой крышки.
    let gravity = 760.0_f32;
    for (fs, mut node, mut tr, mut img) in &mut fountain {
        let local = t - SHAKE - fs.delay;
        if local <= 0.0 || local >= fs.life {
            img.color = img.color.with_alpha(0.0);
            continue;
        }
        let k = local / fs.life;
        let x = CHEST_X + fs.vx * local - fs.size * 0.5;
        let y = CHEST_Y - 18.0 + fs.vy * local + 0.5 * gravity * local * local - fs.size * 0.5;
        node.left = px(x);
        node.top = px(y);
        tr.rotation = Rot2::radians(fs.spin * local);
        tr.scale = Vec2::splat(1.15 - 0.55 * k);
        let a = (1.0 - k * k).clamp(0.0, 1.0);
        img.color = img.color.with_alpha(a);
    }

    // Мягкие фоновые искры.
    for (m, mut node, mut img) in &mut motes {
        let cycle = (m.base_y - now * m.speed).rem_euclid(780.0);
        let y = 70.0 + cycle;
        let x = m.base_x + (now * 1.25 + m.phase).sin() * m.sway;
        let fade_bottom = ((780.0 - cycle) / 90.0).clamp(0.0, 1.0);
        let fade_top = (cycle / 100.0).clamp(0.0, 1.0);
        let twinkle = 0.62 + 0.38 * (now * 3.6 + m.phase).sin();
        node.left = px(x);
        node.top = px(y);
        img.color = img.color.with_alpha(m.alpha * fade_bottom * fade_top * twinkle);
    }
}

fn animate_land_bursts(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut CardLandBurst, &mut UiTransform, &mut ImageNode)>,
) {
    let dt = time.delta_secs();
    for (e, mut b, mut tr, mut img) in &mut q {
        b.elapsed += dt;
        let k = (b.elapsed / b.duration).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - k).powi(3);
        tr.scale = Vec2::splat(0.35 + (b.max_scale - 0.35) * ease);
        tr.rotation = Rot2::radians(k * 0.8);
        img.color = img.color.with_alpha((1.0 - k).powi(2) * 0.92);
        if k >= 1.0 {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: u32, rarity: usize, set: Option<&str>) -> Item {
        Item {
            id,
            slot: 0,
            rarity,
            level: 0,
            extras: Vec::new(),
            set: set.map(str::to_string),
        }
    }

    #[test]
    fn best_items_shown_first_and_worst_collapsed_into_more() {
        let mut items = Vec::new();
        for i in 0..16 {
            items.push(mk(i, 0, None));
        }
        items.push(mk(100, 1, None));
        items.push(mk(101, 2, None));
        items.push(mk(102, 2, Some("storm")));
        items.push(mk(103, 3, Some("aether")));

        let mut reveal = ChestReveal::default();
        reveal.start(Chest::Event, 5, items, Vec::new());

        assert_eq!(reveal.cards_data.len(), SHOWN);
        // Сначала Легендарный, затем Эпический с комплектом, Эпический, Редкий, потом Обычные.
        assert_eq!(reveal.cards_data[0].rarity(), 3);
        assert_eq!(reveal.cards_data[1].rarity(), 2);
        assert!(matches!(&reveal.cards_data[1], RevealCardKind::Gear(it) if it.set.is_some()));
        assert_eq!(reveal.cards_data[2].rarity(), 2);
        assert_eq!(reveal.cards_data[3].rarity(), 1);
        assert_eq!(reveal.cards_data[4].rarity(), 0);
        // В последней ячейке свёрнуты оставшиеся 6 обычных предметов (+6 на Складе).
        assert!(matches!(reveal.cards_data[SHOWN - 1], RevealCardKind::More(6)));
    }
}
