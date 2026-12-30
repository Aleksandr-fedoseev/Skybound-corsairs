//! Интерфейс поверх поля боя, в духе Zero City: сверху — здоровье отрядов вокруг значка хода
//! и очередь ходов портретами; снизу — круглые портреты ульт с заливкой энергии, очки умений,
//! залп корабля и кнопки АВТО и скорости сбоку. Само поле с моделями — в `battlefield.rs`.

use battle_core::{BROADSIDE_MAX, ENERGY_MAX, Element, Outcome, Side, UnitId};
use bevy::prelude::*;

use crate::style::{Look, Skin};

use crate::Screen;
use crate::battle_screen::BattleScreen;
use crate::battlefield;

const SKY: Color = Color::srgb(0.53, 0.75, 0.92);
const HP_ALLY: Color = Color::srgb(0.38, 0.85, 0.45);
const HP_ENEMY: Color = Color::srgb(0.92, 0.32, 0.30);
const ENERGY: Color = Color::srgb(0.35, 0.65, 1.0);
const ACCENT: Color = Color::srgb(1.0, 0.85, 0.35);
const SKILL: Color = Color::srgb(0.55, 0.85, 1.0);
/// «Небесный эфир»: детали из tools/sprites/aether_ui.py. Окна под заливку — доли картинки
/// (x0, x1, y0, y1), сторона — высота/ширина картинки.
const AETHER: &str = "ui/battle/aether";
const HP_WINDOW: [f32; 4] = [0.085, 0.915, 0.28, 0.72];
const GAUGE_WINDOW: [f32; 4] = [0.085, 0.915, 0.29, 0.71];
const HP_BAR_H: f32 = 45.0;
const ORB_W: f32 = 78.0;
const GAUGE_W: f32 = 366.0;
const GAUGE_ASPECT: f32 = 0.175;
const BUTTON_W: f32 = 58.0;
/// Карточка героя: ширина и высота/ширина рамы, просвет под портрет (x0, x1, y0, y1) и трубка энергии в раме.
const CARD_W: f32 = 108.0;
const CARD_ASPECT: f32 = 857.0 / 612.0;
const CARD_WINDOW: [f32; 4] = [0.06, 0.94, 0.06, 0.955];
const CARD_ENERGY: [f32; 4] = [0.281, 0.719, 0.926, 0.966];
const CRYSTAL: f32 = 30.0;
const CRYSTAL_ASPECT: f32 = 251.0 / 222.0;
const BAR_BACK: Color = Color::srgba(0.04, 0.10, 0.20, 0.75);
const AETHER_FILL: Color = Color::srgb(0.45, 0.88, 1.0);
const READY_GOLD: Color = Color::srgb(1.0, 0.80, 0.36);
const DIMMED: Color = Color::srgba(0.45, 0.45, 0.5, 0.6);
const GLASS_PANEL: Color = Color::srgba(0.05, 0.12, 0.26, 0.82);
const SILVER: Color = Color::srgb(0.90, 0.88, 0.80);
/// Герб в окне итога: ширина, высота/ширина картинки, сколько заходит на панель.
const EMBLEM_W: f32 = 230.0;
const EMBLEM_ASPECT: f32 = 469.0 / 512.0;
const EMBLEM_OVERLAP: f32 = 0.22;
const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);
const TURN_CHIPS: usize = 8;
/// Очередь ходов: рельс, кольцо ходящего и следующих, шаг между ними; просвет кольца — доля его поперечника.
const RAIL_W: f32 = 506.0;
const RAIL_H: f32 = 52.0;
const CHIP_NOW: f32 = 112.0;
const PANEL_H: f32 = 74.0;
const CHIP: f32 = 58.0;
const CHIP_STEP: f32 = 55.0;
const RING_NOW: f32 = 0.57;
const RING_HOLE: f32 = 0.67;
/// Значок умения в углу карточки.
const SKILL_BADGE: f32 = 46.0;
/// Готовая ульта: портрет пульсирует.
const READY_PULSE: f32 = 0.06;

pub fn element_color(element: Element) -> Color {
    match element {
        Element::Wind => Color::srgb(0.45, 0.85, 0.62),
        Element::Lightning => Color::srgb(0.70, 0.55, 1.0),
        Element::Powder => Color::srgb(1.0, 0.60, 0.28),
        Element::Steel => Color::srgb(0.62, 0.68, 0.75),
        Element::Mist => Color::srgb(0.80, 0.88, 0.98),
    }
}

/// Насыщенный цвет стихии для врезок и свечения — как у её кристалла.
pub fn element_glow(element: Element) -> Color {
    match element {
        Element::Wind => Color::srgb(0.20, 0.95, 0.52),
        Element::Lightning => Color::srgb(0.66, 0.40, 1.0),
        Element::Powder => Color::srgb(1.0, 0.42, 0.14),
        Element::Steel => Color::srgb(1.0, 0.76, 0.30),
        Element::Mist => Color::srgb(0.22, 0.66, 1.0),
    }
}

/// Отступ панели итога боя от верха экрана (под полосами здоровья и очередью ходов).
const RESULT_TOP: f32 = 96.0;

#[derive(Resource)]
pub struct Fonts {
    pub regular: Handle<Font>,
    pub bold: Handle<Font>,
    /// Rubik ExtraBold: заголовки, кнопки, крупные цифры.
    pub display: Handle<Font>,
    /// Rubik SemiBold: имена, подписи и числа на пергаменте.
    pub serif: Handle<Font>,
    /// Alegreya SC Black Italic: капитель для имён умений.
    pub fancy: Handle<Font>,
}

impl Fonts {
    /// Имена умений и громкие слова боя.
    pub fn fancy(&self, size: f32) -> TextFont {
        TextFont {
            font: self.fancy.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }

    pub fn display(&self, size: f32) -> TextFont {
        TextFont {
            font: self.display.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }

    pub fn serif(&self, size: f32) -> TextFont {
        TextFont {
            font: self.serif.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }

    pub fn text(&self, bold: bool, size: f32) -> TextFont {
        TextFont {
            font: if bold { &self.bold } else { &self.regular }.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }
}

fn shadow() -> TextShadow {
    TextShadow {
        offset: Vec2::new(1.0, 1.0),
        color: Color::srgba(0.0, 0.0, 0.0, 0.7),
    }
}

#[derive(Component)]
pub struct ScreenRoot;

/// Кристалл текущего ветра у названия этапа.
#[derive(Component)]
pub struct WindCrystal;

#[derive(Component, Clone, Copy)]
pub struct SquadFill(pub Side);

#[derive(Component, Clone, Copy)]
pub struct SquadText(pub Side);

#[derive(Component)]
pub struct TurnBadge;

#[derive(Component, Clone, Copy)]
pub struct TurnChip(pub usize);

/// Лицо и кольцо внутри места в очереди.
#[derive(Component)]
pub struct TurnFace;

#[derive(Component)]
pub struct TurnRing;

/// Портрет героя внизу: тап — ульта, даже вне его хода.
#[derive(Component, Clone, Copy)]
pub struct UltButton(pub UnitId);

/// Заливка энергии внутри портрета (снизу вверх).
#[derive(Component, Clone, Copy)]
pub struct UltFill(pub UnitId);

/// Рамка карточки героя (золотая — ульта готова).
#[derive(Component, Clone, Copy)]
pub struct UltFrame(pub UnitId);

#[derive(Component, Clone, Copy)]
pub struct UltPortrait(pub UnitId);

#[derive(Component, Clone, Copy)]
pub struct UltGlow(pub UnitId);

/// Значок на портрете: через сколько ходов спецатака.
#[derive(Component, Clone, Copy)]
pub struct SkillBadge(pub UnitId);

#[derive(Component)]
pub struct BroadsideFill;

#[derive(Component)]
pub struct BroadsideLabel;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Auto,
    Speed,
    Pause,
}

#[derive(Component)]
pub struct ResultOverlay;

#[derive(Component)]
pub struct ResultText;

/// Герб игры над панелью итога.
#[derive(Component)]
pub struct ResultEmblem;

/// Строка под итогом боя: добыча и что открылось (заполняет `menu.rs`).
#[derive(Component)]
pub struct ResultNote;

/// Контейнер итога боя: добыча, плашки, отряд.
#[derive(Component)]
pub struct ResultGains;

/// Заголовок боя: этап и ветер (ветер меняется посреди боя).
#[derive(Component)]
pub struct BattleTitle;

pub fn refresh_title(
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut titles: Query<&mut Text, With<BattleTitle>>,
    mut crystals: Query<&mut ImageNode, With<WindCrystal>>,
) {
    for mut image in &mut crystals {
        match screen.shown_wind.filter(|_| screen.custom.is_none()) {
            Some(wind) => {
                let picture = assets.load(crystal(wind));
                if image.image != picture {
                    image.image = picture;
                }
                image.color = Color::WHITE;
            }
            None => image.color = Color::NONE,
        }
    }
    let title = screen.title();
    for mut text in &mut titles {
        if text.0 != title {
            text.0 = title.clone();
        }
    }
}

/// Строка тестовой сцены (только с фичей dev).
#[cfg(feature = "dev")]
#[derive(Component)]
pub struct DevText;

impl FromWorld for Fonts {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            regular: assets.load("fonts/Rubik-Medium.ttf"),
            bold: assets.load("fonts/Rubik-SemiBold.ttf"),
            display: assets.load("fonts/Rubik-ExtraBold.ttf"),
            serif: assets.load("fonts/Rubik-SemiBold.ttf"),
            fancy: assets.load("fonts/AlegreyaSC-BlackItalic.ttf"),
        }
    }
}

pub fn setup(mut commands: Commands) {
    commands.insert_resource(ClearColor(SKY));
    commands.spawn(Camera2d);
}

/// Собрать экран заново: новый бой с другим составом или другая раскладка поля.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn rebuild(
    mut commands: Commands,
    mut screen: ResMut<BattleScreen>,
    fonts: Res<Fonts>,
    assets: Res<AssetServer>,
    voyage: Res<crate::menu::Voyage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    roots: Query<Entity, Or<(With<ScreenRoot>, With<battlefield::FieldRoot>)>>,
) {
    if !screen.rebuild {
        return;
    }
    screen.rebuild = false;
    for root in &roots {
        commands.entity(root).despawn();
    }
    battlefield::spawn_field(
        &mut commands,
        &assets,
        &mut meshes,
        &mut materials,
        &screen,
        &fonts,
    );
    spawn_hud(&mut commands, &assets, &screen, &fonts, voyage.from);
}

fn spawn_hud(
    commands: &mut Commands,
    assets: &AssetServer,
    screen: &BattleScreen,
    fonts: &Fonts,
    back: Screen,
) {
    let replayable = !screen.custom.as_ref().is_some_and(|f| {
        matches!(
            f.kind,
            crate::battle_screen::FightKind::Blockade(_)
                | crate::battle_screen::FightKind::Ruins(..)
                | crate::battle_screen::FightKind::Arena(_)
                | crate::battle_screen::FightKind::Boss
                | crate::battle_screen::FightKind::ClanBoss
                | crate::battle_screen::FightKind::Drift(..)
                | crate::battle_screen::FightKind::FleetRaid(..)
                | crate::battle_screen::FightKind::Treasure
        )
    });
    let heroes: Vec<UnitId> = screen
        .battle
        .units()
        .iter()
        .filter(|u| u.side == Side::Ally && u.def.ultimate.is_some())
        .map(|u| u.id)
        .collect();

    commands
        .spawn((
            ScreenRoot,
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::all(px(8)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(5),
                ..default()
            })
            .with_children(|top| {
                spawn_squads(top, assets, fonts);
                top.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|line| {
                    // Кристалл — стихия ветра в этом бою.
                    line.spawn((
                        WindCrystal,
                        Node { height: px(30), ..default() },
                        ImageNode { color: Color::NONE, ..default() },
                    ));
                    line.spawn((BattleTitle, Text::new(screen.title()), fonts.fancy(21.0), TextColor(BRIGHT), shadow()));
                });
                spawn_turn_order(top, assets);
            });
            spawn_bottom(root, assets, &heroes, screen, fonts);
        });

    // Итог боя поверх всего экрана.
    commands
        .spawn((
            ScreenRoot,
            ResultOverlay,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                // Панель — наверху, где стояли враги: отряд в позах победы виден под ней.
                justify_content: JustifyContent::FlexStart,
                padding: UiRect::top(px(RESULT_TOP)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
            Visibility::Hidden,
            GlobalZIndex(10),
        ))
        .with_children(|overlay| {
            // Герб игры заходит на стеклянную панель сверху.
            let emblem_h = EMBLEM_W * EMBLEM_ASPECT;
            overlay.spawn((
                ResultEmblem,
                Node {
                    width: px(EMBLEM_W),
                    height: px(emblem_h),
                    margin: UiRect::bottom(px(-emblem_h * EMBLEM_OVERLAP)),
                    ..default()
                },
                ImageNode::new(assets.load("ui/emblem.png")),
                ZIndex(1),
            ));
            overlay
                .spawn((
                    Node {
                        width: px(470),
                        padding: UiRect {
                            left: px(22),
                            right: px(22),
                            top: px(emblem_h * EMBLEM_OVERLAP + 4.0),
                            bottom: px(24),
                        },
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(10),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(20)),
                        ..default()
                    },
                    BackgroundColor(GLASS_PANEL),
                    BorderColor::all(SILVER),
                ))
                .with_children(|o| {
                    // Итоги по героям: кто сколько нанёс, вылечил и принял.
                    crate::battle_stats::button(o, assets);
                    o.spawn((
                        ResultText,
                        Text::new(""),
                        fonts.display(50.0),
                        TextColor(ACCENT),
                        shadow(),
                    ));
                    o.spawn((
                        ResultNote,
                        Text::new(""),
                        fonts.text(true, 18.0),
                        TextColor(BRIGHT),
                        TextLayout::justify(Justify::Center),
                    ));
                    // Добыча иконками, плашки и отряд — рисует draw_summary.
                    o.spawn((
                        ResultGains,
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(10),
                            ..default()
                        },
                    ));
                    o.spawn(Node {
                        margin: UiRect::top(px(12)),
                        column_gap: px(14),
                        ..default()
                    })
                    .with_children(|row| {
                        let button = |look: Look| {
                            (
                                Node {
                                    width: px(190),
                                    height: px(58),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                Skin(look),
                            )
                        };
                        // Блокада, Руины, Арена и босс недели: итог засчитан, переиграть нельзя (у босса — попытки).
                        if replayable {
                            row.spawn(button(Look::Dark))
                                .with_child(crate::style::heading(fonts, "Ещё раз", 21.0, BRIGHT))
                                .observe(
                                    |_: On<PointerClick>,
                                     mut screen: ResMut<BattleScreen>,
                                     gate: (
                                        Res<crate::supplies::SupplyData>,
                                        Res<crate::menu::Profile>,
                                        Res<crate::menu::Progress>,
                                    ),
                                     mut notes: Query<&mut Text, With<ResultNote>>| {
                                        if screen.shown_outcome.is_none() {
                                            return;
                                        }
                                        // Этап главы: повтор — за припасы и в пределах дневного лимита.
                                        if screen.custom.is_none() {
                                            let (supply, profile, progress) = gate;
                                            let today = crate::save::today();
                                            let wins = progress.wins_today(screen.stage, today);
                                            if let Err(why) = supply.check(&profile, wins, screen.stage == progress.cleared) {
                                                for mut text in &mut notes {
                                                    text.0 = why.clone();
                                                }
                                                return;
                                            }
                                        }
                                        screen.restart_with_new_seed();
                                    },
                                );
                        }
                        row.spawn(button(Look::Go))
                            .with_child(crate::style::heading(
                                fonts,
                                match back {
                                    Screen::Map => "К карте",
                                    Screen::Activities => "Назад",
                                    _ => "На корабль",
                                },
                                21.0,
                                Color::WHITE,
                            ))
                            .observe(
                                move |_: On<PointerClick>, mut next: ResMut<NextState<Screen>>| {
                                    next.set(back);
                                },
                            );
                    });
                });
        });
}

/// Узел на месте прозрачного окна рамки (`window` — доли картинки: x0, x1, y0, y1).
fn window_node(window: [f32; 4]) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: percent(window[0] * 100.0),
        width: percent((window[1] - window[0]) * 100.0),
        top: percent(window[2] * 100.0),
        height: percent((window[3] - window[2]) * 100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Полоса в рамке «эфира»: заливка — в окне рамки, рамка поверх, `top` — что ещё положить сверху
/// (надпись внутри окна).
fn framed_bar(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    image: &str,
    node: Node,
    window: [f32; 4],
    fill: impl Bundle,
    top: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent.spawn((node, Pickable::IGNORE)).with_children(|b| {
        b.spawn((
            // Заливка растёт слева направо.
            Node {
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(4)),
                justify_content: JustifyContent::FlexStart,
                align_items: AlignItems::Stretch,
                ..window_node(window)
            },
            BackgroundColor(BAR_BACK),
            Pickable::IGNORE,
        ))
        .with_children(|w| {
            w.spawn(fill);
            // Стекло поверх заливки: свет сверху, тень снизу.
            w.spawn((
                Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
                BackgroundGradient::from(LinearGradient::to_bottom(vec![
                    ColorStop::percent(Color::srgba(1.0, 1.0, 1.0, 0.50), 0.0),
                    ColorStop::percent(Color::srgba(1.0, 1.0, 1.0, 0.06), 45.0),
                    ColorStop::percent(Color::srgba(0.0, 0.02, 0.10, 0.10), 50.0),
                    ColorStop::percent(Color::srgba(0.0, 0.02, 0.10, 0.50), 100.0),
                ])),
                Pickable::IGNORE,
            ));
        });
        b.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/battle/{image}"))),
            Pickable::IGNORE,
        ));
        top(b);
    });
}

pub(crate) fn crystal(element: Element) -> String {
    let name = match element {
        Element::Wind => "wind",
        Element::Lightning => "lightning",
        Element::Powder => "powder",
        Element::Steel => "steel",
        Element::Mist => "mist",
    };
    format!("{AETHER}/crystal_{name}.png")
}

/// Здоровье отрядов в крылатых рамках по бокам от сферы с номером хода.
fn spawn_squads(top: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts) {
    top.spawn(Node {
        width: percent(100),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        let bar = |row: &mut ChildSpawnerCommands, side: Side, color: Color| {
            framed_bar(
                row,
                assets,
                "hp_bar.png",
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: px(HP_BAR_H),
                    ..default()
                },
                HP_WINDOW,
                (
                    SquadFill(side),
                    Node {
                        position_type: PositionType::Absolute,
                        // Враги убывают к центру, экипаж — тоже к центру: полосы «смотрят» друг на друга.
                        left: if side == Side::Ally { px(0) } else { auto() },
                        right: if side == Side::Enemy { px(0) } else { auto() },
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(color),
                ),
                |b| {
                    b.spawn((window_node(HP_WINDOW), Pickable::IGNORE)).with_child((
                        SquadText(side),
                        Text::new(""),
                        fonts.display(15.0),
                        TextColor(Color::WHITE),
                        shadow(),
                    ));
                },
            );
        };
        bar(row, Side::Ally, HP_ALLY);
        row.spawn((
            Node {
                width: px(ORB_W),
                height: px(ORB_W),
                margin: UiRect::horizontal(px(-ORB_W * 0.10)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            ImageNode::new(assets.load("ui/battle/button.png")),
            ZIndex(1),
        ))
        .with_child((
            TurnBadge,
            Text::new(""),
            fonts.display(27.0),
            TextColor(BRIGHT),
            shadow(),
        ));
        bar(row, Side::Enemy, HP_ENEMY);
    });
}

/// Очередь ходов: золотой рельс, слева крупно — кто ходит сейчас, дальше следующие; свои — в золоте, враги — в красном.
fn spawn_turn_order(top: &mut ChildSpawnerCommands, assets: &AssetServer) {
    top.spawn(Node { width: px(RAIL_W), height: px(PANEL_H), margin: UiRect::top(px(-2)), ..default() }).with_children(|panel| {
        panel.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(CHIP_NOW * 0.42),
                right: px(0),
                top: px((PANEL_H - RAIL_H) / 2.0),
                height: px(RAIL_H),
                ..default()
            },
            ImageNode::new(assets.load("ui/battle/rail.png")),
        ));
        for i in 0..TURN_CHIPS {
            let size = if i == 0 { CHIP_NOW } else { CHIP };
            let x = if i == 0 { -10.0 } else { CHIP_NOW - 20.0 + (i as f32 - 1.0) * CHIP_STEP };
            let hole = size * if i == 0 { RING_NOW } else { RING_HOLE };
            panel
                .spawn((
                    TurnChip(i),
                    Node { position_type: PositionType::Absolute, left: px(x), top: px((PANEL_H - size) / 2.0), width: px(size), height: px(size), ..default() },
                    UiTransform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|chip| {
                    let mid = (size - hole) / 2.0;
                    chip.spawn((
                        TurnFace,
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(mid),
                            top: px(mid),
                            width: px(hole),
                            height: px(hole),
                            border_radius: BorderRadius::all(px(hole / 2.0)),
                            ..default()
                        },
                        ImageNode::default(),
                    ));
                    chip.spawn((
                        TurnRing,
                        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
                        ImageNode::default(),
                    ));
                });
        }
    });
}

fn spawn_bottom(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    heroes: &[UnitId],
    screen: &BattleScreen,
    fonts: &Fonts,
) {
    root.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(2),
        ..default()
    })
    .with_children(|bottom| {
        // Залп корабля: шкала с кристаллами, надпись внутри.
        bottom
            .spawn(Node {
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|row| {
                framed_bar(
                    row,
                    assets,
                    "gauge.png",
                    Node {
                        width: px(GAUGE_W),
                        height: px(GAUGE_W * GAUGE_ASPECT),
                        ..default()
                    },
                    GAUGE_WINDOW,
                    (
                        BroadsideFill,
                        Node {
                            width: percent(0),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(AETHER_FILL),
                    ),
                    |b| {
                        b.spawn((window_node(GAUGE_WINDOW), Pickable::IGNORE)).with_child((
                            BroadsideLabel,
                            Text::new(""),
                            fonts.fancy(22.0),
                            TextColor(BRIGHT),
                            shadow(),
                        ));
                    },
                );
            });

        // Карточки героев и стеклянные кнопки сбоку.
        bottom
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexEnd,
                padding: UiRect::horizontal(px(6)),
                column_gap: px(4),
                ..default()
            })
            .with_children(|row| {
                for &id in heroes {
                    spawn_ult_button(row, assets, id, screen, fonts);
                }
                row.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|col| {
                    for kind in [ButtonKind::Pause, ButtonKind::Speed, ButtonKind::Auto] {
                        col.spawn((
                            kind,
                            Node {
                                width: px(BUTTON_W),
                                height: px(BUTTON_W),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            ImageNode::new(assets.load("ui/battle/button.png")),
                        ))
                        .with_child((
                            Text::new(""),
                            fonts.display(if kind == ButtonKind::Auto { 13.0 } else { 18.0 }),
                            TextColor(Color::WHITE),
                            shadow(),
                            Pickable::IGNORE,
                        ))
                        .observe(
                            move |_: On<PointerClick>, mut screen: ResMut<BattleScreen>| {
                                press(&mut screen, kind);
                            },
                        );
                    }
                });
            });

        #[cfg(feature = "dev")]
        bottom.spawn((
            DevText,
            Text::new(""),
            fonts.text(false, 11.0),
            TextColor(Color::srgb(0.10, 0.18, 0.32)),
        ));
    });
}

/// Карточка героя: портрет в золотой раме, энергия — в трубке рамы, в углу — значок умения.
fn spawn_ult_button(row: &mut ChildSpawnerCommands, assets: &AssetServer, id: UnitId, screen: &BattleScreen, fonts: &Fonts) {
    let unit = screen.battle.unit(id);
    let hero = &unit.def.id;
    let full = || Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    row.spawn((
        UltButton(id),
        Node { width: px(CARD_W), height: px(CARD_W * CARD_ASPECT), margin: UiRect::vertical(px(8)), ..default() },
        UiTransform::default(),
    ))
    .with_children(|f| {
        // Сияние за рамой, когда ульта готова.
        f.spawn((
            UltGlow(id),
            Node {
                position_type: PositionType::Absolute,
                left: px(-CARD_W * 0.22),
                right: px(-CARD_W * 0.22),
                top: px(-CARD_W * 0.24),
                bottom: px(-CARD_W * 0.24),
                ..default()
            },
            ImageNode { color: Color::NONE, ..ImageNode::new(assets.load("fx/glow.png")) },
            Pickable::IGNORE,
        ));
        f.spawn((
            UltPortrait(id),
            window_node(CARD_WINDOW),
            ImageNode::new(assets.load(format!("ui/battle/portraits/{hero}.jpg"))),
            Pickable::IGNORE,
        ));
        f.spawn((
            Node { overflow: Overflow::clip(), justify_content: JustifyContent::FlexStart, align_items: AlignItems::Stretch, ..window_node(CARD_ENERGY) },
            BackgroundColor(BAR_BACK),
            Pickable::IGNORE,
        ))
        .with_child((
            UltFill(id),
            Node { width: percent(0), height: percent(100), ..default() },
            BackgroundColor(ENERGY),
            Pickable::IGNORE,
        ));
        f.spawn((UltFrame(id), full(), ImageNode::new(assets.load("ui/battle/card.png")), Pickable::IGNORE));
        // Кристалл стихии — в гнезде рамы сверху.
        f.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px((CARD_W - CRYSTAL) / 2.0),
                top: px(-CRYSTAL * 0.5),
                width: px(CRYSTAL),
                height: px(CRYSTAL * CRYSTAL_ASPECT),
                ..default()
            },
            ImageNode::new(assets.load(crystal(unit.def.element))),
            Pickable::IGNORE,
        ));
        // Умение: картинка в кольце; пока перезаряжается — тёмная, поверх число ходов.
        f.spawn((
            SkillBadge(id),
            Node {
                position_type: PositionType::Absolute,
                right: px(-3),
                bottom: px(CARD_W * CARD_ASPECT * 0.12),
                width: px(SKILL_BADGE),
                height: px(SKILL_BADGE),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(SKILL_BADGE / 2.0)),
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/battle/skills/{hero}_1.jpg"))),
            gold_rim(true),
            Outline::new(px(1.5), px(0), Color::srgb(0.07, 0.05, 0.08)),
            BoxShadow::new(Color::NONE, px(0), px(0), px(2), px(9)),
            Pickable::IGNORE,
        ))
        .with_child((Text::new(""), fonts.display(22.0), TextColor(Color::WHITE), shadow()));
    })
    .observe(move |_: On<PointerClick>, mut screen: ResMut<BattleScreen>| {
        screen.try_ultimate(id);
    });
}

pub fn press(screen: &mut BattleScreen, kind: ButtonKind) {
    match kind {
        ButtonKind::Auto => screen.auto = !screen.auto,
        ButtonKind::Speed => screen.speed = screen.speed % 3 + 1,
        ButtonKind::Pause => screen.paused = !screen.paused,
    }
}

fn button_label(screen: &BattleScreen, kind: ButtonKind) -> (String, bool) {
    match kind {
        ButtonKind::Auto => ("АВТО".into(), screen.auto),
        ButtonKind::Speed => (format!("x{}", screen.speed), screen.speed > 1),
        ButtonKind::Pause => (if screen.paused { ">" } else { "II" }.into(), screen.paused),
    }
}

/// Здоровье отрядов, номер хода, очки умений и залп.
#[allow(clippy::type_complexity)] // обычные для Bevy фильтры запросов
pub fn refresh_status(
    screen: Res<BattleScreen>,
    mut squad_fill: Query<(&SquadFill, &mut Node), Without<BroadsideFill>>,
    mut broadside: Query<(&mut Node, &mut BackgroundColor), With<BroadsideFill>>,
    mut texts: ParamSet<(
        Query<(&SquadText, &mut Text)>,
        Query<&mut Text, With<TurnBadge>>,
        Query<&mut Text, With<BroadsideLabel>>,
    )>,
) {
    let battle = &screen.battle;
    let total = |side: Side| {
        battle
            .units()
            .iter()
            .filter(|u| u.side == side)
            .fold((0u32, 0u32), |(hp, max), u| {
                (hp + screen.shown_hp[u.id.0], max + u.def.stats.max_hp)
            })
    };
    for (SquadFill(side), mut node) in &mut squad_fill {
        let (hp, max) = total(*side);
        node.width = percent(100.0 * hp as f32 / max.max(1) as f32);
    }
    for (SquadText(side), mut text) in &mut texts.p0() {
        let (hp, max) = total(*side);
        text.0 = format!("{hp}/{max}");
    }
    for mut text in &mut texts.p1() {
        text.0 = battle.turn().to_string();
    }
    for mut text in &mut texts.p2() {
        text.0 = "Залп".into();
    }
    for (mut node, mut color) in &mut broadside {
        node.width = percent(100.0 * battle.broadside() as f32 / BROADSIDE_MAX as f32);
        color.0 = if battle.broadside() >= BROADSIDE_MAX {
            READY_GOLD
        } else {
            AETHER_FILL
        };
    }
}

/// Карточки героев: заливка энергии, золотая пульсирующая рамка готовой ульты, блёклый — выбыл.
#[allow(clippy::type_complexity)]
pub fn refresh_ult_buttons(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut buttons: Query<(&UltButton, &mut UiTransform)>,
    mut frames: Query<(&UltFrame, &mut ImageNode), Without<UltPortrait>>,
    mut portraits: Query<(&UltPortrait, &mut ImageNode), Without<UltFrame>>,
    mut fills: Query<(&UltFill, &mut Node, &mut BackgroundColor)>,
    mut glows: Query<(&UltGlow, &mut ImageNode), (Without<UltPortrait>, Without<UltFrame>)>,
) {
    let battle = &screen.battle;
    let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 7.0).sin();
    let ready = |id: UnitId| {
        screen.shown_hp[id.0] > 0
            && battle.unit(id).ultimate_ready()
            && screen.shown_outcome.is_none()
    };
    for (UltButton(id), mut transform) in &mut buttons {
        transform.scale = Vec2::splat(if ready(*id) {
            1.0 + READY_PULSE * pulse
        } else {
            1.0
        });
    }
    for (UltFrame(id), mut image) in &mut frames {
        image.color = if screen.shown_hp[id.0] == 0 {
            DIMMED
        } else if ready(*id) {
            // Серебро рамки, умноженное на золото, — золотая рамка; дышит вместе с карточкой.
            READY_GOLD.mix(&Color::WHITE, 0.35 * pulse)
        } else {
            Color::WHITE
        };
    }
    for (UltPortrait(id), mut image) in &mut portraits {
        image.color = if screen.shown_hp[id.0] > 0 {
            Color::WHITE
        } else {
            DIMMED
        };
    }
    for (UltFill(id), mut node, mut bg) in &mut fills {
        let unit = battle.unit(*id);
        node.width = percent(100.0 * unit.energy as f32 / ENERGY_MAX as f32);
        bg.0 = if unit.ultimate_ready() { READY_GOLD } else { ENERGY };
    }
    for (UltGlow(id), mut image) in &mut glows {
        image.color = if ready(*id) { READY_GOLD.with_alpha(0.55 + 0.4 * pulse) } else { Color::NONE };
    }
}

/// Кнопки сбоку: включённая — золотое стекло.
pub fn refresh_controls(
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut buttons: Query<(&ButtonKind, &Children, &mut ImageNode)>,
    mut texts: Query<&mut Text>,
) {
    for (kind, children, mut image) in &mut buttons {
        let (label, on) = button_label(&screen, *kind);
        let handle = assets.load(if on {
            "ui/battle/button_on.png"
        } else {
            "ui/battle/button.png"
        });
        if image.image != handle {
            image.image = handle;
        }
        if let Some(mut text) = children.first().and_then(|&c| texts.get_mut(c).ok()) {
            text.0 = label;
        }
    }
}

/// Очередь ходов: лица и кольца по сторонам; сменился ход — ряд съезжает на место влево.
pub fn refresh_turns(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut shown: Local<Vec<UnitId>>,
    mut slide: Local<f32>,
    mut chips: Query<(&TurnChip, &Children, &mut UiTransform, &mut Visibility)>,
    mut images: Query<(&mut ImageNode, Has<TurnFace>)>,
) {
    let battle = &screen.battle;
    let order = if screen.shown_outcome.is_some() { Vec::new() } else { battle.turn_order_preview(TURN_CHIPS) };
    if order.first() != shown.first() && !shown.is_empty() {
        *slide = 1.0;
    }
    if *shown != order {
        shown.clone_from(&order);
    }
    *slide = (*slide - time.delta_secs() * screen.speed as f32 / 0.24).max(0.0);
    let ease = *slide * *slide;
    for (TurnChip(i), children, mut tf, mut vis) in &mut chips {
        let Some(unit) = order.get(*i).map(|&id| battle.unit(id)) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Inherited;
        // Ходящий вырастает из первого места ряда, остальные подвигаются на шаг.
        tf.translation = Val2::px(ease * if *i == 0 { CHIP_NOW * 0.5 } else { CHIP_STEP }, 0.0);
        tf.scale = Vec2::splat(if *i == 0 { 1.0 - 0.42 * ease } else { 1.0 });
        let ring = match (*i, unit.side) {
            (0, Side::Ally) => "ring_now",
            (0, Side::Enemy) => "ring_now_foe",
            (_, Side::Ally) => "ring_ally",
            (_, Side::Enemy) => "ring_foe",
        };
        for &child in children {
            let Ok((mut image, face)) = images.get_mut(child) else {
                continue;
            };
            let picture = assets.load(if face { format!("ui/battle/faces/{}.jpg", unit.def.id) } else { format!("ui/battle/{ring}.png") });
            if image.image != picture {
                image.image = picture;
            }
        }
    }
}

/// Итог боя поверх экрана: при поражении герб серый; после победы сперва видно победные позы.
#[allow(clippy::type_complexity)]
pub fn refresh_result(
    time: Res<Time>,
    mut since: Local<f32>,
    screen: Res<BattleScreen>,
    mut overlay: Query<&mut Visibility, With<ResultOverlay>>,
    mut result: Query<(&mut Text, &mut TextColor), With<ResultText>>,
    mut emblem: Query<&mut ImageNode, With<ResultEmblem>>,
) {
    let finished = screen.shown_outcome;
    *since = if finished.is_some() { *since + time.delta_secs() * screen.speed as f32 } else { 0.0 };
    let cheering = finished == Some(Outcome::Victory) && *since < screen.look.victory_pause;
    for mut vis in &mut overlay {
        *vis = if finished.is_some() && !cheering {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (mut text, mut color) in &mut result {
        match finished {
            Some(Outcome::Victory) => {
                text.0 = "ПОБЕДА!".into();
                color.0 = ACCENT;
            }
            // Босс недели и клановый босс: счёт — урон, бой просто кончается.
            Some(Outcome::Defeat)
                if screen.custom.as_ref().is_some_and(|f| {
                    matches!(
                        f.kind,
                        crate::battle_screen::FightKind::Boss
                            | crate::battle_screen::FightKind::ClanBoss
                    )
                }) =>
            {
                text.0 = "БОЙ ОКОНЧЕН".into();
                color.0 = ACCENT;
            }
            Some(Outcome::Defeat) => {
                text.0 = "ПОРАЖЕНИЕ".into();
                color.0 = Color::srgb(1.0, 0.45, 0.40);
            }
            None => {}
        }
    }
    for mut image in &mut emblem {
        image.color = if finished == Some(Outcome::Defeat) {
            Color::srgb(0.45, 0.47, 0.55)
        } else {
            Color::WHITE
        };
    }
}

/// Золотой ободок: свет сверху, бронза снизу; погасший — тусклый.
fn gold_rim(bright: bool) -> BorderGradient {
    let k = if bright { 1.0 } else { 0.5 };
    let stop = |r: f32, g: f32, b: f32, at: f32| ColorStop::percent(Color::srgb(r * k, g * k, b * k), at);
    BorderGradient::from(LinearGradient::to_bottom(vec![stop(1.0, 0.93, 0.70, 0.0), stop(0.86, 0.62, 0.28, 45.0), stop(0.48, 0.30, 0.14, 75.0), stop(0.82, 0.60, 0.30, 100.0)]))
}

/// Значки умений на карточках: готово — яркий и светится, нет — тёмный с числом ходов.
pub fn refresh_skill_badges(
    screen: Res<BattleScreen>,
    mut badges: Query<(&SkillBadge, &Children, &mut ImageNode, &mut BorderGradient, &mut BoxShadow, &mut Visibility)>,
    mut texts: Query<&mut Text>,
) {
    for (SkillBadge(id), children, mut image, mut border, mut glow, mut vis) in &mut badges {
        let unit = screen.battle.unit(*id);
        let alive = screen.shown_hp[id.0] > 0;
        *vis = if alive && unit.def.skill.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        let ready = unit.skill_ready();
        image.color = if ready { Color::WHITE } else { Color::srgb(0.34, 0.38, 0.50) };
        *border = gold_rim(ready);
        *glow = BoxShadow::new(if ready { SKILL.with_alpha(0.9) } else { Color::NONE }, px(0), px(0), px(2), px(9));
        if let Some(mut text) = children.first().and_then(|&c| texts.get_mut(c).ok()) {
            text.0 = if ready || unit.skill_cooldown == 0 { String::new() } else { unit.skill_cooldown.to_string() };
        }
    }
}

/// Итог боя: фраза, добыча иконками («+150» под серебром), цветные плашки и отряд со здоровьем.
pub fn draw_summary(
    mut commands: Commands,
    mut result: ResMut<crate::summary::ResultSummary>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    fresh: Query<(), Added<ResultGains>>,
    boxes: Query<Entity, With<ResultGains>>,
    mut notes: Query<&mut Text, With<ResultNote>>,
) {
    if !result.dirty && fresh.is_empty() {
        return;
    }
    result.dirty = false;
    let Some(sum) = result.summary.clone() else {
        return;
    };
    for mut text in &mut notes {
        text.0 = sum.line.clone();
    }
    for entity in &boxes {
        commands.entity(entity).despawn_children();
        commands.entity(entity).with_children(|col| {
            // Звёзды этапа: три цели, взятые сейчас впервые — крупнее.
            if let Some((have, fresh, goals)) = &sum.stars {
                crate::stars::goal_row(col, &assets, &fonts, goals, (*have, *fresh), None, 56.0);
            }
            if !sum.gains.is_empty() {
                col.spawn(Node {
                    column_gap: px(10),
                    row_gap: px(8),
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|row| {
                    for (kind, n) in &sum.gains {
                        let tier = if *n < 0 {
                            crate::style::CardTier::Common
                        } else if kind.starts_with("chest_")
                            || matches!(
                                *kind,
                                "doubloons" | "letters" | "figureheads" | "relic"
                            )
                        {
                            crate::style::CardTier::Legendary
                        } else if matches!(
                            *kind,
                            "storm_cores"
                                | "abyss_shards"
                                | "arena_medals"
                                | "corsair_tokens"
                                | "guild_coins"
                        ) {
                            crate::style::CardTier::Epic
                        } else if matches!(*kind, "charts" | "supplies" | "journals") {
                            crate::style::CardTier::Rare
                        } else {
                            crate::style::CardTier::Common
                        };
                        row.spawn((
                            Node {
                                width: px(92),
                                height: px(114),
                                flex_direction: FlexDirection::Column,
                                ..default()
                            },
                            ImageNode {
                                image: assets.load(tier.file()),
                                image_mode: NodeImageMode::Stretch,
                                visual_box: VisualBox::BorderBox,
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
                            .with_child(crate::style::icon(&assets, kind, 50.0));
                            let (label, color) = if *n > 0 {
                                (format!("+{}", crate::style::compact(*n as u32)), BRIGHT)
                            } else {
                                (
                                    format!("−{}", n.unsigned_abs()),
                                    Color::srgb(1.0, 0.55, 0.45),
                                )
                            };
                            crate::style::gacha_footer(c).with_child((
                                Text::new(label),
                                fonts.display(14.5),
                                TextColor(color),
                                TextShadow {
                                    offset: Vec2::new(0.0, 1.5),
                                    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                                },
                                Pickable::IGNORE,
                            ));
                        });
                    }
                });
            }
            if !sum.chips.is_empty() {
                col.spawn(Node {
                    column_gap: px(8),
                    row_gap: px(6),
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|row| {
                    for (label, tone) in &sum.chips {
                        row.spawn((
                            Node {
                                padding: UiRect::axes(px(12), px(5)),
                                border_radius: BorderRadius::all(px(14)),
                                ..default()
                            },
                            BackgroundColor(tone.color()),
                        ))
                        .with_child(crate::style::heading(
                            &fonts,
                            label.clone(),
                            15.0,
                            Color::WHITE,
                        ));
                    }
                });
            }
            if !sum.team.is_empty() {
                crate::ruins::team_hp(col, &assets, &fonts, &sum.team);
            }
        });
    }
}

/// Шторка на входе в бой: пока грузятся картинки, фон и бойцы появлялись бы по кускам.
#[derive(Component)]
pub struct Curtain {
    /// Сколько секунд опущена.
    shown: f32,
    /// Сколько секунд уже поднимается.
    lifting: Option<f32>,
}

const CURTAIN_COLOR: Color = Color::srgb(0.03, 0.04, 0.07);
/// Дольше не ждём: лучше показать недогруженное, чем чёрный экран.
const CURTAIN_MAX: f32 = 5.0;
const CURTAIN_FADE: f32 = 0.3;

pub fn drop_curtain(mut commands: Commands, mut screen: ResMut<BattleScreen>) {
    screen.loading = true;
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(CURTAIN_COLOR),
        GlobalZIndex(50),
        Curtain {
            shown: 0.0,
            lifting: None,
        },
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn lift_curtain(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<AssetServer>,
    mut screen: ResMut<BattleScreen>,
    mut curtains: Query<(Entity, &mut Curtain, &mut BackgroundColor)>,
    roots: Query<(), With<ScreenRoot>>,
    sprites: Query<&Sprite>,
    nodes: Query<&ImageNode>,
    meshes: Query<&MeshMaterial2d<ColorMaterial>>,
    materials: Res<Assets<ColorMaterial>>,
) {
    let dt = time.delta_secs();
    for (entity, mut curtain, mut color) in &mut curtains {
        curtain.shown += dt;
        if let Some(t) = curtain.lifting.as_mut() {
            *t += dt;
            let k = (*t / CURTAIN_FADE).min(1.0);
            color.0 = CURTAIN_COLOR.with_alpha(1.0 - k);
            if k >= 1.0 {
                commands.entity(entity).despawn();
            }
            continue;
        }
        let pending = |id: AssetId<Image>| {
            matches!(
                assets.get_load_state(id),
                Some(bevy::asset::LoadState::NotLoaded | bevy::asset::LoadState::Loading)
            )
        };
        let loading = roots.is_empty()
            || sprites.iter().any(|s| pending(s.image.id()))
            || nodes.iter().any(|n| pending(n.image.id()))
            || meshes.iter().any(|m| {
                materials
                    .get(&m.0)
                    .and_then(|m| m.texture.as_ref())
                    .is_some_and(|t| pending(t.id()))
            });
        if !loading || curtain.shown > CURTAIN_MAX {
            curtain.lifting = Some(0.0);
            screen.loading = false;
        }
    }
}
