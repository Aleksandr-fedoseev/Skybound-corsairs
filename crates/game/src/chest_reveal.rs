//! Открытие сундука: сундук дрожит → вспышка, крышка откинута → предметы вылетают из него по
//! одному и ложатся карточками → ресурсы и кнопки. Свечение за сундуком — цвета лучшей редкости
//! внутри, эпический предмет при появлении даёт вспышку. Тап по экрану — сразу к итогу.

use bevy::prelude::*;

use crate::Screen;
use crate::audio::Sfx;
use crate::chests::Chest;
use crate::gear::{GearData, Item};
use crate::menu::{GOLD, MenuRebuild, Profile, pressable, text};
use crate::storage::{SLOT_ICONS, main_stat, rarity_color};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

/// Сундук дрожит столько секунд, потом открывается.
const SHAKE: f32 = 1.1;
/// Первый предмет вылетает через столько после открытия.
const FIRST_OUT: f32 = 0.35;
/// Полёт предмета из сундука на место.
const FLY: f32 = 0.38;
const FLASH_TIME: f32 = 0.45;
/// Сундук: центр и размер.
const CHEST_X: f32 = 270.0;
const CHEST_Y: f32 = 300.0;
const CHEST_SIZE: f32 = 230.0;
/// Карточки: размер (до трёх предметов — крупнее), зазор, верх первого ряда, сколько в ряд и всего.
const CARD: Vec2 = Vec2::new(92.0, 124.0);
const CARD_BIG: Vec2 = Vec2::new(128.0, 170.0);
const CARD_GAP: f32 = 10.0;
const CARDS_TOP: f32 = 450.0;
const PER_ROW: usize = 5;
const SHOWN: usize = 15;
const RAYS_TURN: f32 = 0.04;

#[derive(Resource, Default)]
pub struct ChestReveal {
    kind: Option<Chest>,
    count: u32,
    items: Vec<Item>,
    bonus: Vec<(&'static str, u32)>,
    t: f32,
    /// Номер показа: новый показ — новая сцена.
    show: u32,
    built: u32,
    /// Сколько карточек уже приземлилось (звук и вспышка — по одному разу).
    landed: usize,
    burst: bool,
}

impl ChestReveal {
    pub fn start(
        &mut self,
        kind: Chest,
        count: u32,
        items: Vec<Item>,
        mut bonus: Vec<(&'static str, u32)>,
    ) {
        let mut items = items;
        // Лучшее — под конец: эпическое вылетает последним.
        items.sort_by_key(|i| i.rarity);
        bonus.retain(|(_, n)| *n > 0);
        *self = Self {
            kind: Some(kind),
            count,
            items,
            bonus,
            show: self.show + 1,
            built: self.built,
            ..default()
        };
    }

    pub fn active(&self) -> bool {
        self.kind.is_some()
    }

    /// Сколько карточек на экране: больше `SHOWN` — последняя карточка «+N».
    fn cards(&self) -> usize {
        self.items.len().min(SHOWN)
    }

    fn step(&self) -> f32 {
        (1.6 / self.cards().max(1) as f32).clamp(0.08, 0.3)
    }

    fn card_at(&self, i: usize) -> f32 {
        SHAKE + FIRST_OUT + i as f32 * self.step()
    }

    fn done_at(&self) -> f32 {
        match self.cards() {
            0 => SHAKE + FIRST_OUT,
            n => self.card_at(n - 1) + FLY + 0.15,
        }
    }

    /// Лучшая редкость внутри — цвет свечения.
    fn best(&self) -> Option<usize> {
        self.items.iter().map(|i| i.rarity).max()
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
struct Rays;

#[derive(Component)]
struct Glow;

#[derive(Component)]
struct Flash;

/// Карточка предмета: номер и где лежит (левый верхний угол).
#[derive(Component)]
struct Card(usize, Vec2);

/// Ресурсы и кнопки — появляются после всех карточек.
#[derive(Component)]
struct Tail;

pub fn plugin(app: &mut App) {
    app.init_resource::<ChestReveal>().add_systems(
        Update,
        (drive, build, animate)
            .chain()
            .run_if(in_state(Screen::Menu)),
    );
}

fn drive(time: Res<Time>, mut reveal: ResMut<ChestReveal>) {
    if reveal.active() {
        reveal.t += time.delta_secs();
    }
}

fn chest_image(kind: Chest, open: bool) -> String {
    if open {
        format!("ui/icon_{}_open.png", kind.icon())
    } else {
        format!("ui/icon_{}.png", kind.icon())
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
    let glow = reveal.best().map_or(GOLD, rarity_color);
    let mut root = commands.spawn((
        RevealRoot,
        DespawnOnExit(Screen::Menu),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb(0.03, 0.05, 0.11)),
        GlobalZIndex(40),
    ));
    // Небесно-сумеречная сцена открытия (единый стиль Sky-Aether).
    root.with_child((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(assets.load("backgrounds/crew.jpg"))
            .with_color(Color::srgba(0.14, 0.22, 0.38, 0.52)),
        Pickable::IGNORE,
    ));
    // Тап по экрану — сразу к итогу.
    root.observe(|_: On<PointerClick>, mut reveal: ResMut<ChestReveal>| {
        let done = reveal.done_at();
        if reveal.t < done {
            reveal.t = done;
        }
    });
    root.with_children(|root| {
        let name = &chests.def(kind).name;
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(76),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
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
                    Color::srgba(0.0, 0.0, 0.0, 0.45),
                    px(0),
                    px(3),
                    px(0),
                    px(12),
                ),
            ))
            .with_child(style::heading(
                &fonts,
                if reveal.count > 1 {
                    format!("{name} ×{}", reveal.count)
                } else {
                    name.clone()
                },
                26.0,
                style::GLASS_GOLD,
            ));
        });
        let rays = 640.0;
        root.spawn((
            Rays,
            Node {
                position_type: PositionType::Absolute,
                width: px(rays),
                height: px(rays),
                left: px(CHEST_X - rays / 2.0),
                top: px(CHEST_Y - rays / 2.0),
                ..default()
            },
            ImageNode::new(assets.load("ui/rays.png")).with_color(glow.with_alpha(0.0)),
            UiTransform::default(),
            Pickable::IGNORE,
        ));
        let g = 380.0;
        root.spawn((
            Glow,
            Node {
                position_type: PositionType::Absolute,
                width: px(g),
                height: px(g),
                left: px(CHEST_X - g / 2.0),
                top: px(CHEST_Y - g / 2.0),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(glow.with_alpha(0.0)),
            Pickable::IGNORE,
        ));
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
            UiTransform::default(),
            Pickable::IGNORE,
        ));
        let n = reveal.cards();
        let size = card_size(n);
        let k = size.x / CARD.x;
        let more = reveal.items.len() - n;
        for i in 0..n {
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
            // Последнее место при переполнении — «+N».
            if more > 0 && i + 1 == n {
                card.with_children(|c| more_card(c, &fonts, more + 1));
            } else {
                let item = &reveal.items[i];
                card.with_children(|c| item_card(c, &assets, &fonts, &gear_data, item, k));
            }
        }
        let rows = n.div_ceil(PER_ROW).max(1);
        let tail_top = CARDS_TOP + rows as f32 * (size.y + CARD_GAP) + 6.0;
        root.spawn((
            Tail,
            Node {
                position_type: PositionType::Absolute,
                top: px(tail_top),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(14),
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
                    style::costs(tray, &assets, &fonts, &reveal.bonus, 18.0, Color::WHITE);
                });
            }
            tail.spawn(Node {
                column_gap: px(12),
                ..default()
            })
            .with_children(|row| {
                let left = profile.chests.get(&kind).copied().unwrap_or(0);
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
            width: px(180),
            height: px(54),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(look),
    ));
    b.with_child(text(fonts, label, true, 19.0, Color::WHITE));
    pressable(&mut b);
    b
}

/// Витражная карточка выпавшего предмета: цветная лента редкости, свечение за иконкой, стат в капсуле.
fn item_card(
    c: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    gear_data: &GearData,
    item: &Item,
    k: f32,
) {
    let color = rarity_color(item.rarity);
    let glow = if item.rarity >= 2 {
        color.with_alpha(0.75)
    } else if item.rarity == 1 {
        color.with_alpha(0.42)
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
        BackgroundColor(Color::srgba(0.06, 0.10, 0.18, 0.96)),
        BorderColor::all(color),
        BoxShadow::new(glow, px(0), px(2), px(2), px(12)),
    ))
    .with_children(|c| {
        // Верхняя лента редкости.
        c.spawn((
            Node {
                width: percent(100),
                padding: UiRect::vertical(px(3.0 * k)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(color.with_alpha(0.32)),
        ))
        .with_child(style::heading(
            fonts,
            gear_data.rarities[item.rarity].name.clone(),
            (10.5 * k).clamp(10.0, 15.0),
            color.lighter(0.25),
        ));

        // Иконка слота с мягким ореолом редкости.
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
                    width: px(54.0 * k),
                    height: px(54.0 * k),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(color.with_alpha(0.22)),
            ));
            mid.spawn(style::icon(
                assets,
                SLOT_ICONS[item.slot.min(SLOT_ICONS.len() - 1)],
                56.0 * k,
            ));
        });

        // Нижняя капсула основной характеристики.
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
            BackgroundColor(style::GLASS_SUB),
            BorderColor::all(style::GLASS_BORDER_SOFT),
        ))
        .with_children(|l| {
            l.spawn((
                Node {
                    width: px(15.0 * k),
                    height: px(15.0 * k),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/stat_{stat}.png"))),
            ));
            l.spawn(style::heading(
                fonts,
                n.to_string(),
                (14.0 * k).clamp(13.0, 19.0),
                Color::WHITE,
            ));
        });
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

/// Сундук или лучи: поворот и картинка.
type Spinning<'w, 's, A, B> =
    Query<'w, 's, (&'static mut UiTransform, &'static mut ImageNode), (With<A>, Without<B>)>;

type GlowQuery<'w, 's> =
    Query<'w, 's, &'static mut ImageNode, (With<Glow>, Without<ChestImage>, Without<Rays>)>;

type CardQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Card,
        &'static mut UiTransform,
        &'static mut Visibility,
    ),
    (Without<ChestImage>, Without<Rays>, Without<Tail>),
>;

/// Дрожь, вспышка открытия, лучи, полёт карточек, итог.
#[allow(clippy::too_many_arguments)]
fn animate(
    time: Res<Time>,
    mut reveal: ResMut<ChestReveal>,
    assets: Res<AssetServer>,
    mut chest: Spinning<ChestImage, Rays>,
    mut rays: Spinning<Rays, ChestImage>,
    mut glow: GlowQuery,
    mut flash: Query<&mut BackgroundColor, With<Flash>>,
    mut cards: CardQuery,
    mut tail: Query<&mut Visibility, (With<Tail>, Without<Card>)>,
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
    let mut flash_to: Option<f32> = None;

    // Сундук: подпрыгивает при появлении, дрожит всё сильнее, при открытии — толчок.
    let opened = t >= SHAKE;
    if opened && !reveal.burst {
        reveal.burst = true;
        for (_, mut image) in &mut chest {
            image.image = assets.load(chest_image(kind, true));
        }
        flash_to = Some(if reveal.best() >= Some(2) { 1.0 } else { 0.75 });
        sfx.write(Sfx("levelup"));
    }
    for (mut transform, _) in &mut chest {
        if opened {
            let k = ((t - SHAKE) / 0.3).min(1.0);
            transform.scale = Vec2::splat(1.0 + 0.22 * (1.0 - k) * (1.0 - k));
            transform.rotation = Rot2::IDENTITY;
            transform.translation = Val2::ZERO;
        } else {
            let pop = (t / 0.25).min(1.0);
            let shake = (t / SHAKE).powi(2);
            transform.scale = Vec2::splat(0.6 + 0.4 * (1.0 - (1.0 - pop).powi(3)));
            transform.rotation = Rot2::radians((t * 38.0).sin() * (0.02 + 0.12 * shake));
            transform.translation = Val2::px(0.0, -((t * 19.0).sin().abs() * 10.0 * shake));
        }
    }
    let glow_color = reveal.best().map_or(GOLD, rarity_color);
    for mut image in &mut glow {
        let a = if opened {
            0.85
        } else {
            (t / SHAKE) * (0.4 + 0.3 * (t * 9.0).sin().abs())
        };
        image.color = glow_color.with_alpha(a);
    }
    for (mut transform, mut image) in &mut rays {
        transform.rotation = Rot2::radians(time.elapsed_secs() * RAYS_TURN * std::f32::consts::TAU);
        let a = if opened {
            0.6 * ((t - SHAKE) / 0.3).min(1.0)
        } else {
            0.12 * t / SHAKE
        };
        image.color = glow_color.with_alpha(a);
    }

    // Карточки вылетают из сундука и ложатся на место.
    let n = reveal.cards();
    let mut landed = reveal.landed;
    let mut best_landed: Option<usize> = None;
    for (Card(i, pos), mut transform, mut vis) in &mut cards {
        let k = (t - reveal.card_at(*i)) / FLY;
        if k <= 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let k = k.min(1.0);
        let ease = 1.0 - (1.0 - k).powi(3);
        let size = card_size(n);
        let from = Vec2::new(CHEST_X - size.x / 2.0, CHEST_Y - size.y / 2.0) - *pos;
        // Дуга вверх в полёте.
        let arc = -90.0 * (k * std::f32::consts::PI).sin();
        transform.translation = Val2::px(from.x * (1.0 - ease), from.y * (1.0 - ease) + arc);
        let overshoot = 1.0 + 0.15 * (k * std::f32::consts::PI).sin() * (k > 0.5) as u8 as f32;
        transform.scale = Vec2::splat((0.25 + 0.75 * ease) * overshoot);
        if k >= 1.0 && *i >= reveal.landed {
            landed = landed.max(*i + 1);
            let rarity = reveal.items.get(*i).map_or(0, |item| item.rarity);
            best_landed = best_landed.max(Some(rarity));
        }
    }
    reveal.landed = landed.min(n);
    // Звук — один за кадр (при пропуске приземляются все сразу), по лучшей редкости.
    match best_landed {
        Some(2..) => {
            flash_to = Some(0.7);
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
    if t >= reveal.done_at() {
        for mut vis in &mut tail {
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
                if !reveal.bonus.is_empty() {
                    sfx.write(Sfx("coin"));
                }
            }
        }
    }
    for mut bg in &mut flash {
        bg.0 = match flash_to {
            Some(a) => Color::srgba(1.0, 0.96, 0.85, a),
            None => bg.0.with_alpha((bg.0.alpha() - dt / FLASH_TIME).max(0.0)),
        };
    }
}
