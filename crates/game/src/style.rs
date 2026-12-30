//! Общий вид экранов: рисованные детали интерфейса из `assets/ui/` (дерево с латунью,
//! пергамент, латунные кнопки, вкладки, иконки ресурсов, медальоны героев).
//!
//! Детали тянутся на любой размер нарезкой на 9 частей: углы не искажаются. Картинки
//! готовит `tools/make_ui.py`; промпты для рисованных версий — `.studioigor/UI_KIT.md`.

use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};

use crate::view::Fonts;

/// Полупрозрачный тёмно-синий витраж карточек на живом небе (как в Экипаже и Расстановке).
pub const GLASS_BG: Color = Color::srgba(0.06, 0.10, 0.18, 0.88);
/// Углублённая тёмная подложка внутри карточек и кнопок (капсулы цен, ячейки наград).
pub const GLASS_SUB: Color = Color::srgba(0.03, 0.06, 0.12, 0.72);
/// Тонкая золотая рамка витражных карточек.
pub const GLASS_BORDER: Color = Color::srgba(0.84, 0.68, 0.32, 0.88);
/// Ненавязчивая внутренняя рамка ячеек и разделителей.
pub const GLASS_BORDER_SOFT: Color = Color::srgba(0.62, 0.68, 0.82, 0.26);
/// Эфирный бирюзовый акцент (вехи, идущие процессы, Бездны).
pub const GLASS_CYAN: Color = Color::srgb(0.32, 0.82, 0.96);
/// Светло-золотой акцент готовых наград и заголовков.
pub const GLASS_GOLD: Color = Color::srgb(0.98, 0.82, 0.40);
/// Акцент ранга UR (рубиново-золотой).
pub const RANK_UR: Color = Color::srgb(1.0, 0.38, 0.32);
/// Рамка карточек героев ранга UR.
pub const RANK_UR_BORDER: Color = Color::srgb(1.0, 0.62, 0.34);
/// Контрастный кораллово-красный для нехватки цены на тёмной капсуле.
pub const COST_RED: Color = Color::srgb(1.0, 0.48, 0.44);
/// Спокойный приглушённый текст для неактивных кнопок и подзаголовков.
pub const TEXT_DIM: Color = Color::srgb(0.68, 0.73, 0.80);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Полупрозрачный витраж с тонкой золотой рамкой — панели и всплывающие окна.
    Tile,
    /// Золотая сатиновая кнопка главного действия.
    Go,
    /// Тёмно-синяя сатиновая кнопка второстепенного действия.
    Dark,
    /// Спокойная неактивная графитовая кнопка.
    Off,
    /// Холодная морская сталь — Матросский призыв в Таверне.
    Sailor,
    /// Небесное золото с эфирными уголками — Капитанский призыв в Таверне.
    Captain,
    TabOn,
    TabOff,
    /// Доска-заголовок.
    Plank,
}

impl Look {
    fn file(self) -> &'static str {
        match self {
            Look::Tile => "",
            Look::Go => "ui/button.png",
            Look::Dark => "ui/button_dark.png",
            Look::Off => "ui/button_off.png",
            Look::Sailor => "ui/button_sailor.png",
            Look::Captain => "ui/button_captain.png",
            Look::TabOn => "ui/tab_on.png",
            Look::TabOff => "ui/tab_off.png",
            Look::Plank => "ui/plank.png",
        }
    }

    /// Ширина неизменяемой рамки картинки в пикселях.
    /// Неизменяемая рамка картинки (по горизонтали, по вертикали) в пикселях.
    fn border(self) -> BorderRect {
        let (x, y) = match self {
            Look::Tile => (0.0, 0.0),
            // Болты на концах доски не растягиваются.
            Look::Plank => (58.0, 16.0),
            Look::Go
            | Look::Dark
            | Look::Off
            | Look::Sailor
            | Look::Captain
            | Look::TabOn
            | Look::TabOff => (14.0, 14.0),
        };
        BorderRect {
            min_inset: Vec2::new(x, y),
            max_inset: Vec2::new(x, y),
        }
    }
}

/// Подложка узла: картинку подставит `apply_skins` (не нужно протаскивать AssetServer).
#[derive(Component, Clone, Copy)]
pub struct Skin(pub Look);

/// Прокручиваемая область внутри модальных окон (колесо мыши и перетаскивание).
#[derive(Component)]
pub struct ModalScroll;

/// Плавный выезд и масштаб при открытии окна или секции (Honkai-подобный UI-отклик).
#[derive(Component)]
pub struct UiPopIn {
    elapsed: f32,
    delay: f32,
    duration: f32,
    slide_x: f32,
    slide_y: f32,
    from_scale: f32,
    overshoot: f32,
}

impl UiPopIn {
    pub fn modal() -> (Self, UiTransform) {
        Self::staggered(0.0, 0.0, 16.0, 0.96, 0.20)
    }

    pub fn staggered(
        delay: f32,
        slide_x: f32,
        slide_y: f32,
        from_scale: f32,
        duration: f32,
    ) -> (Self, UiTransform) {
        (
            Self {
                elapsed: 0.0,
                delay,
                duration: duration.max(0.05),
                slide_x,
                slide_y,
                from_scale,
                overshoot: 0.0,
            },
            UiTransform {
                translation: Val2::px(slide_x, slide_y),
                scale: Vec2::splat(from_scale),
                ..default()
            },
        )
    }

    pub fn card(delay: f32) -> (Self, UiTransform) {
        (
            Self {
                elapsed: 0.0,
                delay,
                duration: 0.32,
                slide_x: 0.0,
                slide_y: 22.0,
                from_scale: 0.84,
                overshoot: 0.045,
            },
            UiTransform {
                translation: Val2::px(0.0, 22.0),
                scale: Vec2::splat(0.84),
                ..default()
            },
        )
    }
}

/// Невесомое парение главного артефакта/реликвии в сцене предпросмотра.
#[derive(Component)]
pub struct UiFloat {
    phase: f32,
    amp: f32,
    speed: f32,
}

impl UiFloat {
    pub fn new(phase: f32, amp: f32) -> (Self, UiTransform) {
        (
            Self {
                phase,
                amp,
                speed: 2.0,
            },
            UiTransform::default(),
        )
    }
}

/// Мягкое дыхание золотого/фиолетового свечения на легендарных слотах и Реликвиях.
#[derive(Component)]
pub struct UiGlowPulse {
    phase: f32,
    min_alpha: f32,
    max_alpha: f32,
}

impl UiGlowPulse {
    pub fn new(phase: f32) -> Self {
        Self {
            phase,
            min_alpha: 0.55,
            max_alpha: 1.0,
        }
    }
}

/// Редкость рисованной гача-карточки (подложки `ui/gacha_card_*.png`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardTier {
    Common,
    Rare,
    Epic,
    Legendary,
}

impl CardTier {
    pub fn file(self) -> &'static str {
        match self {
            CardTier::Common => "ui/gacha_card_common.png",
            CardTier::Rare => "ui/gacha_card_rare.png",
            CardTier::Epic => "ui/gacha_card_epic.png",
            CardTier::Legendary => "ui/gacha_card_legendary.png",
        }
    }

    #[allow(dead_code)]
    pub fn glow(self) -> Color {
        match self {
            CardTier::Common => Color::srgba(0.68, 0.76, 0.88, 0.55),
            CardTier::Rare => Color::srgba(0.36, 0.78, 0.98, 0.78),
            CardTier::Epic => Color::srgba(0.80, 0.48, 0.98, 0.88),
            CardTier::Legendary => Color::srgba(0.98, 0.78, 0.28, 0.96),
        }
    }
}

/// Полнотекстурная рисованная подложка гача-карточки с градиентом и свечением редкости.
#[allow(dead_code)]
pub fn gacha_card_bg(assets: &AssetServer, tier: CardTier) -> ImageNode {
    ImageNode {
        image: assets.load(tier.file()),
        image_mode: NodeImageMode::Stretch,
        visual_box: VisualBox::BorderBox,
        ..default()
    }
}

/// Нижняя тёмная полоса рисованной гача-карточки (`82.5%..96.5%`), строго по линии текстуры.
pub fn gacha_footer<'a>(card: &'a mut ChildSpawnerCommands) -> EntityCommands<'a> {
    card.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(8),
            right: px(8),
            top: percent(82.5),
            bottom: percent(3.5),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::IGNORE,
    ))
}

/// Мягкий подъём и увеличение карточки при наведении курсора.
pub fn hover_lift(entity: &mut EntityCommands) {
    entity
        .insert(UiTransform::default())
        .observe(
            |ev: On<PointerOver>, mut q: Query<&mut UiTransform>| {
                if let Ok(mut t) = q.get_mut(ev.event_target()) {
                    t.scale = Vec2::splat(1.035);
                    t.translation = Val2::px(0.0, -3.0);
                }
            },
        )
        .observe(
            |ev: On<PointerOut>, mut q: Query<&mut UiTransform>| {
                if let Ok(mut t) = q.get_mut(ev.event_target()) {
                    t.scale = Vec2::ONE;
                    t.translation = Val2::ZERO;
                }
            },
        );
}

pub fn plugin(app: &mut App) {
    // После Update: узлы, собранные за кадр, получают картинку до отрисовки.
    app.add_systems(
        Update,
        (modal_wheel_scroll, animate_pop_in, animate_float, animate_glow_pulse),
    )
    .add_systems(PostUpdate, apply_skins);
}

fn animate_pop_in(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut UiPopIn, &mut UiTransform)>,
) {
    let dt = time.delta_secs();
    for (e, mut anim, mut tr) in &mut q {
        anim.elapsed += dt;
        if anim.elapsed < anim.delay {
            tr.scale = Vec2::splat(anim.from_scale);
            tr.translation = Val2::px(anim.slide_x, anim.slide_y);
            continue;
        }
        let t = ((anim.elapsed - anim.delay) / anim.duration).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let bounce = if anim.overshoot > 0.0 {
            (t * std::f32::consts::PI).sin() * anim.overshoot * (1.0 - t * 0.35)
        } else {
            0.0
        };
        let scale = anim.from_scale + (1.0 - anim.from_scale) * ease + bounce;
        tr.scale = Vec2::splat(scale);
        tr.translation = Val2::px(anim.slide_x * (1.0 - ease), anim.slide_y * (1.0 - ease));
        if t >= 1.0 {
            tr.scale = Vec2::ONE;
            tr.translation = Val2::ZERO;
            commands.entity(e).remove::<UiPopIn>();
        }
    }
}

fn animate_float(time: Res<Time>, mut q: Query<(&UiFloat, &mut UiTransform)>) {
    let t = time.elapsed_secs();
    for (fl, mut tr) in &mut q {
        let dy = (t * fl.speed + fl.phase).sin() * fl.amp;
        tr.translation = Val2::px(0.0, dy);
    }
}

fn animate_glow_pulse(time: Res<Time>, mut q: Query<(&UiGlowPulse, &mut ImageNode)>) {
    let t = time.elapsed_secs();
    for (p, mut img) in &mut q {
        let k = 0.5 + 0.5 * (t * 2.6 + p.phase).sin();
        let a = p.min_alpha + (p.max_alpha - p.min_alpha) * k;
        img.color = img.color.with_alpha(a);
    }
}

fn modal_wheel_scroll(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut lists: Query<&mut ScrollPosition, With<ModalScroll>>,
) {
    for ev in wheel.read() {
        let step = match ev.unit {
            bevy::input::mouse::MouseScrollUnit::Line => ev.y * 42.0,
            bevy::input::mouse::MouseScrollUnit::Pixel => ev.y,
        };
        for mut pos in &mut lists {
            pos.0.y = (pos.0.y - step).max(0.0);
        }
    }
}

/// Прокручиваемый контейнер для списков внутри модальных панелей.
pub fn scroll_area<'a>(parent: &'a mut ChildSpawnerCommands, row_gap: f32) -> EntityCommands<'a> {
    let mut node = parent.spawn((
        ModalScroll,
        Node {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            min_height: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(row_gap),
            overflow: Overflow::scroll_y(),
            padding: UiRect::right(px(2)),
            ..default()
        },
        ScrollPosition::default(),
    ));
    node.observe(
        |ev: On<PointerDrag>, mut lists: Query<&mut ScrollPosition, With<ModalScroll>>| {
            for mut pos in &mut lists {
                pos.0.y = (pos.0.y - ev.delta.y).max(0.0);
            }
        },
    );
    node
}

fn apply_skins(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut nodes: Query<(Entity, &Skin, &mut Node), Changed<Skin>>,
) {
    for (entity, look, mut node) in &mut nodes {
        if look.0 == Look::Tile {
            // Единый витражный тёмно-синий стиль панелей и окон с тонкой золотой рамкой.
            node.border = UiRect::all(px(1.5));
            node.border_radius = BorderRadius::all(px(14));
            commands.entity(entity).insert((
                BackgroundColor(Color::srgba(0.06, 0.10, 0.18, 0.94)),
                BorderColor::all(GLASS_BORDER),
                BoxShadow::new(
                    Color::srgba(0.0, 0.0, 0.0, 0.50),
                    px(0),
                    px(4),
                    px(0),
                    px(14),
                ),
            ));
        } else {
            commands.entity(entity).insert(skin(&assets, look.0));
        }
    }
}

/// Картинка-подложка узла, нарезанная на 9 частей.
pub fn skin(assets: &AssetServer, look: Look) -> ImageNode {
    ImageNode {
        image: assets.load(look.file()),
        image_mode: NodeImageMode::Sliced(TextureSlicer {
            border: look.border(),
            center_scale_mode: SliceScaleMode::Stretch,
            sides_scale_mode: SliceScaleMode::Stretch,
            max_corner_scale: 1.0,
        }),
        // Подложка — на весь узел, а не только внутри отступов.
        visual_box: VisualBox::BorderBox,
        ..default()
    }
}

/// Иконка ресурса: silver, planks, ether, journals, doubloons, charts, details.
pub fn icon(assets: &AssetServer, kind: &str, size: f32) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(assets.load(format!("ui/icon_{kind}.png"))),
        Pickable::IGNORE,
    )
}

/// Медальон героя: портрет в кольце редкости. `dim` — героя ещё нет.
pub fn medallion(assets: &AssetServer, hero: &str, size: f32, dim: bool) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode {
            image: assets.load(format!("ui/hero_{hero}.png")),
            color: if dim {
                Color::srgba(0.45, 0.45, 0.5, 0.75)
            } else {
                Color::WHITE
            },
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// Строка «иконка число · иконка число».
pub fn costs(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    items: &[(&str, u32)],
    size: f32,
    color: Color,
) {
    parent
        .spawn((
            Node {
                column_gap: px(4),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for (i, (kind, n)) in items.iter().enumerate() {
                row.spawn(icon(assets, kind, size + 4.0));
                row.spawn((
                    Node {
                        margin: UiRect::right(px(if i + 1 < items.len() { 8 } else { 0 })),
                        ..default()
                    },
                    Text::new(n.to_string()),
                    fonts.serif(size + 3.0),
                    TextColor(color),
                    Pickable::IGNORE,
                ));
            }
        });
}

/// Полоса ресурсов вверху экрана: тёмные плашки с иконкой слева.
/// Число для плашки ресурса: до 10 000 — как есть, дальше — «12,5к», «125к», «1,2м».
pub fn compact(n: u32) -> String {
    let short = |v: f64, unit: &str| {
        if v < 100.0 {
            format!("{:.1}{unit}", (v * 10.0).floor() / 10.0).replace('.', ",")
        } else {
            format!("{}{unit}", v.floor())
        }
    };
    match n {
        0..10_000 => n.to_string(),
        10_000..1_000_000 => short(n as f64 / 1000.0, "к"),
        _ => short(n as f64 / 1_000_000.0, "м"),
    }
}

pub fn top_bar(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    resources: &[(&str, u32)],
) {
    bar(root).with_children(|bar| {
        for (kind, n) in resources {
            resource_slot(bar, assets, fonts, kind, compact(*n), 18.0, ());
        }
    });
}

/// Пустая полоса ресурсов: тёмное дерево с латунной кромкой снизу.
pub fn bar<'a>(root: &'a mut ChildSpawnerCommands) -> EntityCommands<'a> {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            left: px(0),
            right: px(0),
            height: px(54),
            padding: UiRect::axes(px(12), px(7)),
            column_gap: px(12),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::bottom(px(2)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.09, 0.06, 0.04, 0.92)),
        BorderColor::all(Color::srgb(0.62, 0.46, 0.20)),
    ))
}

/// Плашка ресурса: крупная иконка слева, число засечкой. `extra` — на текст числа
/// (например, метка, по которой число обновляется).
pub fn resource_slot<'a>(
    bar: &'a mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    kind: &str,
    value: String,
    size: f32,
    extra: impl Bundle,
) -> EntityCommands<'a> {
    let mut slot = bar.spawn(Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        height: px(40),
        align_items: AlignItems::Center,
        ..default()
    });
    slot.with_children(|slot| {
        slot.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                right: px(0),
                top: px(4),
                bottom: px(4),
                padding: UiRect::left(px(22)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ImageNode {
                image: assets.load("ui/pill.png"),
                image_mode: NodeImageMode::Sliced(TextureSlicer {
                    border: BorderRect::all(20.0),
                    ..default()
                }),
                ..default()
            },
        ))
        .with_child((
            heading(fonts, value, size, Color::srgb(1.0, 0.93, 0.78)),
            extra,
        ));
        slot.spawn(icon(assets, kind, 38.0));
    });
    slot
}

/// Заголовок экрана: доска по центру. Поля у доски узкие — рядом с «Назад» остаётся зазор.
pub fn title(root: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, top: f32) {
    root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(top),
        left: px(0),
        right: px(0),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Node {
                height: px(48),
                padding: UiRect::horizontal(px(26)),
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(Look::Plank),
        ))
        .with_child(heading(fonts, label, 24.0, Color::srgb(1.0, 0.93, 0.78)));
    });
}

/// Заголовок, надпись на кнопке, крупная цифра: засечка с тенью.
pub fn heading(fonts: &Fonts, value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        fonts.display(size),
        TextColor(color),
        TextShadow {
            offset: Vec2::new(0.0, 2.0),
            color: Color::srgba(0.0, 0.0, 0.0, 0.75),
        },
        Pickable::IGNORE,
    )
}

/// Небольшая плашка с текстом: время, статус, условие.
pub fn pill(parent: &mut ChildSpawnerCommands, fonts: &Fonts, label: impl Into<String>, bg: Color) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(4)),
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(bg),
        ))
        .with_child(heading(fonts, label, 13.0, Color::WHITE));
}

/// Полупрозрачная витражная карточка поверх живого неба (единый стиль Активностей).
pub fn glass_card<'a>(parent: &'a mut ChildSpawnerCommands) -> EntityCommands<'a> {
    glass_card_styled(parent, GLASS_BORDER, Color::srgba(0.0, 0.0, 0.0, 0.42))
}

/// Витражная карточка с заданной рамкой и тенью/свечением (золотая награда, эфирный процесс, босс).
pub fn glass_card_styled<'a>(
    parent: &'a mut ChildSpawnerCommands,
    border: Color,
    shadow: Color,
) -> EntityCommands<'a> {
    parent.spawn((
        Node {
            padding: UiRect::axes(px(14), px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(9),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(GLASS_BG),
        BorderColor::all(border),
        BoxShadow::new(shadow, px(0), px(3), px(0), px(10)),
    ))
}

/// Тёмная капсула стоимости (внутри кнопок Таверны, Арены и обменов).
pub fn cost_capsule(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    items: &[(&str, u32)],
    size: f32,
    color: Color,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(2)),
                column_gap: px(4),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.11, 0.52)),
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for (i, (kind, n)) in items.iter().enumerate() {
                row.spawn(icon(assets, kind, size + 5.0));
                row.spawn((
                    Node {
                        margin: UiRect::right(px(if i + 1 < items.len() { 6 } else { 0 })),
                        ..default()
                    },
                    Text::new(n.to_string()),
                    fonts.display(size + 1.5),
                    TextColor(color),
                    TextShadow {
                        offset: Vec2::new(0.0, 1.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.7),
                    },
                    Pickable::IGNORE,
                ));
            }
        });
}

/// Медальон героя с компактным кружком уровня в правом нижнем углу (резервный хелпер).
#[allow(dead_code)]
pub fn medallion_level(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    hero: &str,
    size: f32,
    level: u32,
) {
    parent
        .spawn((
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|box_| {
            box_.spawn(medallion(assets, hero, size, false));
            box_.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(-3),
                    bottom: px(-3),
                    min_width: px(22),
                    height: px(20),
                    padding: UiRect::horizontal(px(4)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.07, 0.10, 0.17, 0.96)),
                BorderColor::all(GLASS_BORDER),
                Pickable::IGNORE,
            ))
            .with_child(heading(fonts, level.to_string(), 11.5, Color::srgb(1.0, 0.93, 0.78)));
        });
}

/// Шкала прогресса в витражном стиле: тёмный navy-желоб, золотой кант, яркая полоса и чёткая цифра.
pub fn glass_meter(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    frac: f32,
    label: impl Into<String>,
    fill: Color,
    height: f32,
) {
    parent
        .spawn((
            Node {
                height: px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(height * 0.5)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(GLASS_SUB),
            BorderColor::all(Color::srgba(0.84, 0.68, 0.32, 0.55)),
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    bottom: px(0),
                    width: percent(frac.clamp(0.0, 1.0) * 100.0),
                    border_radius: BorderRadius::all(px(height * 0.5)),
                    ..default()
                },
                BackgroundColor(fill),
            ));
            let label = label.into();
            if !label.is_empty() {
                bar.spawn(heading(fonts, label, (height - 9.0).clamp(11.5, 14.5), Color::WHITE));
            }
        });
}

/// Единая карточка закрытой активности (Арена, Руины до прохождения главы 1).
pub fn locked_card(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    headline: &str,
    requirement: &str,
) {
    glass_card_styled(
        parent,
        Color::srgba(0.62, 0.68, 0.80, 0.45),
        Color::srgba(0.0, 0.0, 0.0, 0.40),
    )
    .with_children(|card| {
        card.spawn(Node {
            column_gap: px(12),
            align_items: AlignItems::Center,
            padding: UiRect::vertical(px(4)),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    width: px(42),
                    height: px(42),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(10)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(GLASS_SUB),
                BorderColor::all(GLASS_BORDER_SOFT),
            ))
            .with_child((
                Node {
                    width: px(22),
                    height: px(22),
                    ..default()
                },
                ImageNode::new(assets.load("ui/icon_lock.png")),
                Pickable::IGNORE,
            ));
            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                flex_shrink: 1.0,
                ..default()
            })
            .with_children(|col| {
                col.spawn(heading(fonts, headline, 16.0, Color::srgb(1.0, 0.93, 0.78)));
                col.spawn((
                    Text::new(requirement),
                    fonts.text(false, 13.0),
                    TextColor(TEXT_DIM),
                    Pickable::IGNORE,
                ));
            });
        });
    });
}

/// Тонкий компактный тег (таймер, сложность, модификатор) в витражном стиле.
pub fn tag(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<String>,
    bg: Color,
    border: Color,
    fg: Color,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(9), px(3)),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            Pickable::IGNORE,
        ))
        .with_child(heading(fonts, label, 12.5, fg));
}

/// Значок ранга героя (UR — рубиново-золотой, SSR — благородное золото).
pub fn rank_badge(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    rank: game_data::HeroRank,
    font_size: f32,
) {
    let (bg, border, fg, shadow) = match rank {
        game_data::HeroRank::Ur => (
            Color::srgba(0.60, 0.09, 0.17, 0.96),
            Color::srgb(1.0, 0.82, 0.42),
            Color::srgb(1.0, 0.96, 0.78),
            Color::srgba(1.0, 0.32, 0.24, 0.68),
        ),
        game_data::HeroRank::Ssr => (
            Color::srgba(0.22, 0.15, 0.05, 0.94),
            Color::srgb(0.90, 0.72, 0.28),
            GLASS_GOLD,
            Color::srgba(0.0, 0.0, 0.0, 0.45),
        ),
    };
    let pad_x = (font_size * 0.52).clamp(4.5, 9.0);
    let pad_y = (font_size * 0.14).clamp(1.0, 3.0);
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(pad_x), px(pad_y)),
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(if rank.is_ur() { 1.5 } else { 1.0 })),
                border_radius: BorderRadius::all(px((font_size * 0.45).clamp(5.0, 9.0))),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            BoxShadow::new(shadow, px(0), px(1), px(0), px(if rank.is_ur() { 6 } else { 3 })),
            Pickable::IGNORE,
        ))
        .with_child(heading(fonts, rank.label(), font_size, fg));
}

/// Вертикальная портретная гача-карточка героя (поясной аниме-арт `ui/full_<id>.png`,
/// рисованная подложка, ореол, опциональная стихия и нижняя подпись).
#[allow(clippy::too_many_arguments)]
pub fn hero_portrait_card<'a>(
    parent: &'a mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    id: &str,
    width: f32,
    height: f32,
    tier: CardTier,
    accent: Color,
    bottom_label: Option<&str>,
    element: Option<&str>,
    dim: bool,
) -> EntityCommands<'a> {
    let mut card = parent.spawn((
        Node {
            width: px(width),
            height: px(height),
            flex_shrink: 0.0,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px((width * 0.12).clamp(7.0, 12.0))),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.96)),
        BorderColor::all(if dim {
            GLASS_BORDER_SOFT
        } else {
            accent.with_alpha(0.82)
        }),
    ));
    card.with_children(|c| {
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode {
                image: assets.load(tier.file()),
                color: if dim {
                    Color::srgba(0.45, 0.48, 0.54, 0.75)
                } else {
                    Color::srgba(0.90, 0.94, 1.0, 0.94)
                },
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            Pickable::IGNORE,
        ));
        if !dim {
            let glow_sz = height * 0.95;
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-4),
                    right: px(-4),
                    top: px(-4),
                    height: px(glow_sz),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_child((
                Node {
                    width: px(glow_sz),
                    height: px(glow_sz),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.38)),
                Pickable::IGNORE,
            ));
        }
        // Поясной портрет героя в родных пропорциях.
        c.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(2),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            Node {
                height: px(height * 1.90),
                width: Val::Auto,
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/full_{id}.png"))).with_color(if dim {
                Color::srgba(0.42, 0.44, 0.50, 0.82)
            } else {
                Color::WHITE
            }),
            Pickable::IGNORE,
        ));
        if let Some(el) = element {
            let esz = (width * 0.24).clamp(13.0, 20.0);
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(3),
                    left: px(3),
                    width: px(esz),
                    height: px(esz),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/element_{el}.png"))),
                Pickable::IGNORE,
            ));
        }
        if let Some(label) = bottom_label {
            let fsz = (width * 0.145).clamp(9.5, 12.5);
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    bottom: px(0),
                    padding: UiRect::vertical(px(2)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::top(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.05, 0.11, 0.88)),
                BorderColor::all(if dim {
                    GLASS_BORDER_SOFT
                } else {
                    accent.with_alpha(0.45)
                }),
                Pickable::IGNORE,
            ))
            .with_child(heading(
                fonts,
                label,
                fsz,
                if dim { TEXT_DIM } else { GLASS_GOLD },
            ));
        }
    });
    card
}

/// Чистая сатиновая кнопка действия (без лишних внутренних бордеров поверх 9-slice).
pub fn action_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: impl Into<String>,
    look: Look,
    height: f32,
    font_size: f32,
) -> EntityCommands<'a> {
    let fg = if look == Look::Off {
        TEXT_DIM
    } else {
        Color::WHITE
    };
    let mut b = parent.spawn((
        Node {
            height: px(height),
            padding: UiRect::horizontal(px(16)),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(look),
    ));
    b.with_child(heading(fonts, label, font_size, fg));
    b
}
