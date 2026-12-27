//! Крупные слова боя вместо голых надписей: врезка ульты с портретом героя (`shaders/cutin.wgsl`),
//! врезка события (ветер, залп, хватка) со значком и плашка умения: гнездо со значком и имя.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::text::LineHeight;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};

use crate::battle_screen::BattleScreen;
use crate::view::{Fonts, ScreenRoot};

const GOLD: Color = Color::srgb(1.0, 0.87, 0.56);
const PALE: Color = Color::srgb(0.86, 0.93, 1.0);
/// Врезка: высота с портретом и без, верх (доля экрана).
const ULT_H: f32 = 214.0;
const NOTICE_H: f32 = 88.0;
/// Ульта — на пустой палубе под отрядом: само действие остаётся на виду.
const BAND_TOP: f32 = 51.2;
/// Событие — выше, над палубой врага: героев не закрывает.
const NOTICE_TOP: f32 = 18.5;
const SCREEN_W: f32 = 540.0;
/// Плашка умения: ширина, высота/ширина картинки, гнездо значка (центр и поперечник в долях ширины).
const PLATE_W: f32 = 300.0;
const PLATE_ASPECT: f32 = 0.262;
const SOCKET: (f32, f32, f32) = (0.131, 0.5, 0.192);
const PLATE_TOP: f32 = 624.0;

/// Что показать; прежнее того же места сразу уходит.
pub struct Callout {
    /// Портрет во врезке ульты.
    pub art: Option<String>,
    pub icon: Option<String>,
    /// Кристалл стихии на острие полосы.
    pub crystal: Option<String>,
    pub title: String,
    pub sub: String,
    pub color: Color,
    pub seconds: f32,
}

#[derive(Resource, Default)]
pub struct Callouts {
    band: Option<Callout>,
    plate: Option<Callout>,
}

impl Callouts {
    pub fn band(&mut self, c: Callout) {
        self.band = Some(c);
    }

    pub fn plate(&mut self, c: Callout) {
        self.plate = Some(c);
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct CutMaterial {
    /// Время, раскрытие, непрозрачность, есть ли портрет.
    #[uniform(0)]
    a: Vec4,
    /// Ширина/высота полосы, высота/ширина портрета, зерно.
    #[uniform(0)]
    b: Vec4,
    #[uniform(0)]
    low: LinearRgba,
    #[uniform(0)]
    high: LinearRgba,
    #[texture(1)]
    #[sampler(2)]
    art: Option<Handle<Image>>,
}

impl UiMaterial for CutMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/cutin.wgsl".into()
    }
}

#[derive(Component)]
pub struct Band {
    age: f32,
    seconds: f32,
}

#[derive(Component)]
pub struct Plate {
    age: f32,
    seconds: f32,
}

/// Текст и значки гаснут вместе со своей врезкой.
#[derive(Component)]
pub struct Fades;

pub fn plugin(app: &mut App) {
    app.add_plugins(UiMaterialPlugin::<CutMaterial>::default()).init_resource::<Callouts>();
}

/// Картинки, которые в бою появляются внезапно: держим загруженными, иначе первый показ — пустым квадратом.
#[derive(Resource)]
pub struct HudArt(#[allow(dead_code)] Vec<Handle<Image>>);

pub fn preload(mut commands: Commands, assets: Res<AssetServer>, screen: Res<BattleScreen>) {
    let mut art: Vec<Handle<Image>> = ["haste", "slow", "skip", "freed", "burn", "blind", "mark", "knocked", "regen", "empower", "fortify", "poison", "sunder", "taunt", "ward", "grabbed"]
        .iter()
        .map(|n| assets.load(format!("ui/battle/status/{n}.png")))
        .collect();
    art.push(assets.load("ui/battle/plate.png"));
    for unit in screen.battle.units() {
        let id = &unit.def.id;
        if screen.data.hero(id).is_some() {
            art.push(assets.load(format!("ui/battle/portraits/{id}.jpg")));
            art.push(assets.load(format!("ui/battle/skills/{id}_1.jpg")));
        }
    }
    commands.insert_resource(HudArt(art));
}

fn title(fonts: &Fonts, text: &str, size: f32, color: Color) -> impl Bundle {
    (
        Fades,
        Text::new(text),
        fonts.fancy(size),
        TextColor(color),
        TextShadow { offset: Vec2::new(0.0, 2.5), color: Color::srgba(0.05, 0.02, 0.0, 0.9) },
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    )
}

/// Кегль, при котором строка помещается в `room` (px): капитель Alegreya — около 0.60 кегля на букву.
fn fit(text: &str, room: f32, max: f32) -> f32 {
    (room / (text.chars().count().max(1) as f32 * 0.60)).min(max)
}

pub fn show_callouts(
    mut commands: Commands,
    mut calls: ResMut<Callouts>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    bands: Query<Entity, With<Band>>,
    plates: Query<Entity, With<Plate>>,
    mut materials: ResMut<Assets<CutMaterial>>,
) {
    if let Some(c) = calls.band.take() {
        for e in &bands {
            commands.entity(e).despawn();
        }
        let hero = c.art.is_some();
        let height = if hero { ULT_H } else { NOTICE_H };
        let high = c.color.to_linear();
        let low = LinearRgba::rgb(high.red * 0.30, high.green * 0.26, high.blue * 0.42);
        let material = materials.add(CutMaterial {
            a: Vec4::new(0.0, 0.0, 0.0, if hero { 1.0 } else { 0.0 }),
            b: Vec4::new(SCREEN_W / height, 4.0 / 3.0, c.title.len() as f32 * 0.137, 0.0),
            low,
            high,
            art: c.art.map(|p| assets.load(p)),
        });
        let left = if hero { ULT_H * 0.95 } else { 0.0 };
        let room = SCREEN_W - left - if hero { 74.0 } else if c.icon.is_some() { 170.0 } else { 90.0 };
        commands
            .spawn((
                ScreenRoot,
                Band { age: 0.0, seconds: c.seconds },
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: px(height),
                    top: percent(if hero { BAND_TOP } else { NOTICE_TOP }),
                    // Полоса ульты — в нижней части врезки, портрет выше неё.
                    padding: UiRect { left: px(left), top: px(if hero { height * 0.21 } else { 0.0 }), ..default() },
                    align_items: AlignItems::Center,
                    justify_content: if hero { JustifyContent::FlexStart } else { JustifyContent::Center },
                    column_gap: px(12),
                    ..default()
                },
                MaterialNode(material),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
                if let Some(crystal) = c.crystal {
                    b.spawn((
                        Fades,
                        Node { position_type: PositionType::Absolute, right: px(6), top: px(height * 0.33), height: px(height * 0.42), ..default() },
                        ImageNode::new(assets.load(crystal)),
                        Pickable::IGNORE,
                    ));
                }
                if let Some(icon) = c.icon {
                    b.spawn((
                        Fades,
                        Node { height: px(height * 0.66), ..default() },
                        ImageNode::new(assets.load(icon)),
                        Pickable::IGNORE,
                    ));
                }
                b.spawn((
                    Node { flex_direction: FlexDirection::Column, ..default() },
                    // Строки лежат вдоль косой полосы.
                    UiTransform { rotation: Rot2::degrees(if hero { -4.0 } else { -1.1 }), ..default() },
                    Pickable::IGNORE,
                ))
                .with_children(|t| {
                    if !c.sub.is_empty() {
                        t.spawn(title(&fonts, &c.sub, if hero { 19.0 } else { 16.0 }, PALE));
                    }
                    // Длинное имя ульты — в две строки: крупнее и по форме полосы.
                    let lines: Vec<&str> = if hero { c.title.split_whitespace().collect() } else { vec![&c.title] };
                    let size = lines.iter().map(|l| fit(l, room, 39.0)).fold(if hero { 39.0 } else { 36.0 }, f32::min);
                    for line in lines {
                        t.spawn((title(&fonts, line, size, GOLD), LineHeight::RelativeToFont(0.92)));
                    }
                });
            });
    }
    if let Some(c) = calls.plate.take() {
        for e in &plates {
            commands.entity(e).despawn();
        }
        let height = PLATE_W * PLATE_ASPECT;
        let hole = PLATE_W * SOCKET.2;
        commands
            .spawn((
                ScreenRoot,
                Plate { age: 0.0, seconds: c.seconds },
                Node {
                    position_type: PositionType::Absolute,
                    width: px(PLATE_W),
                    height: px(height),
                    left: px(6),
                    top: px(PLATE_TOP),
                    ..default()
                },
                UiTransform::default(),
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                if let Some(icon) = c.icon {
                    p.spawn((
                        Fades,
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(PLATE_W * SOCKET.0 - hole / 2.0),
                            top: px(height * SOCKET.1 - hole / 2.0),
                            width: px(hole),
                            height: px(hole),
                            border_radius: BorderRadius::all(px(hole / 2.0)),
                            ..default()
                        },
                        ImageNode::new(assets.load(icon)),
                        Pickable::IGNORE,
                    ));
                }
                p.spawn((
                    Fades,
                    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
                    ImageNode::new(assets.load("ui/battle/plate.png")),
                    Pickable::IGNORE,
                ));
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(PLATE_W * 0.25),
                        right: px(PLATE_W * 0.10),
                        height: percent(100),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_child(title(&fonts, &c.title, fit(&c.title, PLATE_W * 0.63, 25.0), c.color));
            });
    }
}

/// Появление, выдержка, уход: доли раскрытия и непрозрачности.
fn phase(age: f32, seconds: f32, open: f32) -> (f32, f32) {
    let k = (age / open).min(1.0);
    (1.0 - (1.0 - k).powi(3), ((seconds - age) / 0.22).clamp(0.0, 1.0))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate_callouts(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut bands: Query<(Entity, &mut Band, &MaterialNode<CutMaterial>)>,
    mut plates: Query<(Entity, &mut Plate, &mut UiTransform)>,
    children: Query<&Children>,
    mut texts: Query<(&mut TextColor, &mut TextShadow), With<Fades>>,
    mut images: Query<&mut ImageNode, With<Fades>>,
    mut materials: ResMut<Assets<CutMaterial>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let over = screen.shown_outcome.is_some(); // не спорит с панелью итога
    let mut fade = |root: Entity, alpha: f32| {
        for e in children.iter_descendants(root) {
            if let Ok((mut color, mut shadow)) = texts.get_mut(e) {
                color.0.set_alpha(alpha);
                shadow.color.set_alpha(0.9 * alpha);
            }
            if let Ok(mut image) = images.get_mut(e) {
                image.color.set_alpha(alpha);
            }
        }
    };
    for (entity, mut band, handle) in &mut bands {
        band.age += dt;
        if over || band.age >= band.seconds {
            commands.entity(entity).despawn();
            continue;
        }
        let (open, alpha) = phase(band.age, band.seconds, 0.22);
        if let Some(mut m) = materials.get_mut(&handle.0) {
            (m.a.x, m.a.y, m.a.z) = (band.age, open, alpha);
        }
        fade(entity, alpha * ((band.age - 0.08) / 0.12).clamp(0.0, 1.0));
    }
    for (entity, mut plate, mut tf) in &mut plates {
        plate.age += dt;
        if over || plate.age >= plate.seconds {
            commands.entity(entity).despawn();
            continue;
        }
        let (open, alpha) = phase(plate.age, plate.seconds, 0.20);
        tf.translation = Val2::px(-(PLATE_W + 10.0) * (1.0 - open), 0.0);
        fade(entity, alpha);
    }
}
