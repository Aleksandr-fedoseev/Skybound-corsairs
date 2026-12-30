//! Момент найма в Таверне: эфирный портал-вспышка → вылет и переворот гача-карт → витрина героя → итог.
//!
//! 1. `Warp` — небесный луч и вихрь призыва, цвет подсказывает высшую редкость (золото при новом герое
//!    или звезде вспыхивает в середине разгона!), затем сверхновая вспышка открывает карты.
//! 2. `Cards` — карты каскадом вылетают на стол рубашкой вверх (рисованные рамки `gacha_card_*.png`),
//!    золотые дрожат перед открытием и раскрываются с упругим отскоком, кольцом света и вспышкой.
//! 3. `Show` — витрина героя во весь рост на двойных вращающихся лучах, с ударной волной и искрами.
//! 4. `Summary` — парадная сетка ×10 с каскадным появлением и живым свечением.
//!
//! Тап по экрану ускоряет текущий шаг, «Пропустить» ведёт сразу к итогу.

use bevy::prelude::*;
use game_data::{GameData, HeroRank};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::BattleScreen;
use crate::battlefield::AnimatedArt;
use crate::menu::{GOLD, PARCHMENT, pressable, text};
use crate::style::{self, CardTier, Look, Skin};
use crate::view::Fonts;

const UR_GLOW: Color = style::RANK_UR;
const COPY_GLOW: Color = Color::srgb(0.76, 0.50, 1.0);
const RARE_GLOW: Color = Color::srgb(0.36, 0.80, 1.0);
const WARP_DURATION: f32 = 1.12;
const WARP_GOLD_SHIFT: f32 = 0.46;
const WARP_BURST_AT: f32 = 0.82;

/// Первая карта открывается после вылета карт на стол, следующие — с шагом.
const FIRST_FLIP: f32 = 0.54;
const FLIP_STEP: f32 = 0.19;
/// Перед SSR карта дрожит столько секунд, после копии — пауза подольше.
const SSR_SUSPENSE: f32 = 0.58;
const RARE_AFTER: f32 = 0.36;
const FLIP_TIME: f32 = 0.32;
/// После последней карты — пауза перед витриной.
const CARDS_TAIL: f32 = 0.72;
const FLASH_TIME: f32 = 0.46;
/// Витрина: герой поднимается и проявляется.
const RISE_TIME: f32 = 0.56;
const RISE_PX: f32 = 58.0;
const FIGURE_H: f32 = 476.0;
/// Лучи: оборотов в секунду.
const RAYS_TURN: f32 = 0.032;

/// Что выпало: герой, редкость, новый ли.
#[derive(Clone)]
pub struct Pulled {
    /// Герой копии; у добычи из сундука пусто.
    pub id: String,
    /// Ранг героя (SSR / UR); у добычи из сундука `None`.
    pub rank: Option<HeroRank>,
    /// Эта копия добрала героя до следующей звезды (или герой новый — тоже золотом).
    pub star: bool,
    /// Герой, которого раньше не было в команде.
    pub new: bool,
    /// Ресурсы из сундука вместо копии.
    pub loot: Option<crate::events::Bundle>,
}

impl Pulled {
    fn copy(&self) -> bool {
        self.loot.is_none()
    }

    fn is_ur(&self) -> bool {
        self.copy() && self.rank == Some(HeroRank::Ur)
    }

    fn card_tier(&self) -> CardTier {
        if self.is_ur() || self.new || self.star {
            CardTier::Legendary
        } else if self.copy() {
            CardTier::Epic
        } else if let Some((kind, _)) = self.loot.and_then(|l| l.main()) {
            match kind {
                "doubloons" | "letters" | "ether" | "journals" | "charts" => CardTier::Rare,
                _ => CardTier::Common,
            }
        } else {
            CardTier::Common
        }
    }

    fn accent(&self) -> Color {
        if self.is_ur() {
            return UR_GLOW;
        }
        match self.card_tier() {
            CardTier::Legendary => GOLD,
            CardTier::Epic => COPY_GLOW,
            CardTier::Rare => RARE_GLOW,
            CardTier::Common => Color::srgb(0.74, 0.80, 0.88),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WarpRarity {
    Rare,
    Epic,
    Legendary,
    Ur,
}

impl WarpRarity {
    fn from_list(list: &[Pulled]) -> Self {
        if list.iter().any(Pulled::is_ur) {
            Self::Ur
        } else if list.iter().any(|p| p.new || p.star) {
            Self::Legendary
        } else if list.iter().any(Pulled::copy) {
            Self::Epic
        } else {
            Self::Rare
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Ur => UR_GLOW,
            Self::Legendary => GOLD,
            Self::Epic => COPY_GLOW,
            Self::Rare => RARE_GLOW,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Warp,
    Cards,
    /// Витрина номер n в списке `shows`.
    Show(usize),
    Summary,
}

#[derive(Resource)]
pub struct HireReveal {
    tier_id: String,
    title: String,
    list: Vec<Pulled>,
    phase: Phase,
    t: f32,
    /// Когда открывается каждая карта.
    flips: Vec<f32>,
    /// Кого показать на витрине (индексы в `list`).
    shows: Vec<usize>,
    built: Option<Phase>,
    /// Звук и вспышка открытия уже были (по картам).
    opened: Vec<bool>,
    /// Служебные флаги фазы `Warp`.
    warp_charge_sfx: bool,
    warp_shift_sfx: bool,
    warp_burst_sfx: bool,
    /// Начальная яркость вспышки при входе в `Cards`.
    entry_flash: Color,
}

impl Default for HireReveal {
    fn default() -> Self {
        Self {
            tier_id: "corsair".into(),
            title: String::new(),
            list: Vec::new(),
            phase: Phase::Warp,
            t: 0.0,
            flips: Vec::new(),
            shows: Vec::new(),
            built: None,
            opened: Vec::new(),
            warp_charge_sfx: false,
            warp_shift_sfx: false,
            warp_burst_sfx: false,
            entry_flash: Color::NONE,
        }
    }
}

impl HireReveal {
    #[allow(dead_code)]
    pub fn start(&mut self, title: impl Into<String>, list: Vec<Pulled>) {
        self.start_with_tier("corsair", title, list);
    }

    pub fn start_with_tier(
        &mut self,
        tier_id: impl Into<String>,
        title: impl Into<String>,
        list: Vec<Pulled>,
    ) {
        let mut flips = Vec::with_capacity(list.len());
        let mut t = FIRST_FLIP;
        for p in &list {
            if p.is_ur() || p.star || p.new {
                t += SSR_SUSPENSE;
            }
            flips.push(t);
            t += if p.copy() { RARE_AFTER } else { FLIP_STEP };
        }
        let shows = list
            .iter()
            .enumerate()
            .filter(|(_, p)| p.copy())
            .map(|(i, _)| i)
            .collect();
        let rarity = WarpRarity::from_list(&list);
        *self = Self {
            tier_id: tier_id.into(),
            title: title.into(),
            opened: vec![false; list.len()],
            list,
            phase: Phase::Warp,
            t: 0.0,
            flips,
            shows,
            built: None,
            warp_charge_sfx: false,
            warp_shift_sfx: false,
            warp_burst_sfx: false,
            entry_flash: rarity.color().with_alpha(0.75),
        };
    }

    pub fn active(&self) -> bool {
        !self.list.is_empty()
    }

    fn rarity(&self) -> WarpRarity {
        WarpRarity::from_list(&self.list)
    }

    fn emblem_path(&self) -> &'static str {
        match self.tier_id.as_str() {
            "sailor" => "ui/emblem_sailor.png",
            "captain" => "ui/emblem_captain.png",
            _ => "ui/emblem_corsair.png",
        }
    }

    fn cards_done_at(&self) -> f32 {
        self.flips.last().copied().unwrap_or(0.0) + FLIP_TIME + CARDS_TAIL
    }

    /// Один сундук с ресурсами: витрины и итога нет, открытая карта ждёт тапа, иначе добычу не разглядеть.
    fn waits_for_tap(&self) -> bool {
        self.list.len() == 1 && self.shows.is_empty()
    }

    /// Следующий шаг: портал → карты → витрины → итог (у одиночного найма итога нет — закрыть).
    fn advance(&mut self) {
        self.t = 0.0;
        self.phase = match self.phase {
            Phase::Warp => Phase::Cards,
            Phase::Cards if !self.shows.is_empty() => Phase::Show(0),
            Phase::Show(n) if n + 1 < self.shows.len() => Phase::Show(n + 1),
            Phase::Summary => {
                self.list.clear();
                Phase::Summary
            }
            _ if self.list.len() == 1 => {
                self.list.clear();
                Phase::Summary
            }
            _ => Phase::Summary,
        };
    }

    fn skip(&mut self) {
        self.t = 0.0;
        if self.list.len() == 1 {
            self.list.clear();
        }
        self.phase = Phase::Summary;
    }
}

#[derive(Component)]
struct RevealRoot;

#[derive(Component)]
struct Flash;

// ── Фаза 0: Warp (небесный портал призыва) ──

#[derive(Component)]
struct WarpBeam;

#[derive(Component)]
struct WarpWhirl;

#[derive(Component)]
struct WarpRays(f32);

#[derive(Component)]
struct WarpRing;

#[derive(Component)]
struct WarpEmblem;

#[derive(Component)]
struct WarpCoreGlow;

#[derive(Component)]
struct WarpBurst;

#[derive(Component)]
struct WarpSpark {
    angle: f32,
    start_r: f32,
    delay: f32,
    speed: f32,
}

// ── Фаза 1: Cards (вылет и переворот карт) ──

/// Карта: номер в списке.
#[derive(Component)]
struct HireCard(usize);

#[derive(Component)]
struct CardBack;

#[derive(Component)]
struct CardFront;

/// Короткая вспышка-взрыв позади карты в момент переворота.
#[derive(Component)]
struct CardFlipBurst {
    elapsed: f32,
    duration: f32,
    max_scale: f32,
}

/// Подсказка под картами.
#[derive(Component)]
struct Hint;

// ── Фаза 2: Show (витрина героя) ──

#[derive(Component)]
struct ShowRays(f32);

#[derive(Component)]
struct ShowBeam;

#[derive(Component)]
struct ShowRing;

#[derive(Component)]
struct ShowBurst;

#[derive(Component)]
struct Figure;

#[derive(Component)]
struct ShowSpark {
    base_x: f32,
    base_y: f32,
    speed: f32,
    sway: f32,
    phase: f32,
    alpha: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<HireReveal>()
        .add_systems(OnEnter(Screen::Tavern), maybe_dev_preview)
        .add_systems(
            Update,
            (
                drive,
                build,
                animate_warp,
                animate_cards,
                animate_card_bursts,
                animate_show,
                animate_show_sparks,
            )
                .chain()
                .run_if(in_state(Screen::Tavern)),
        );
}

/// Инструмент визуальной проверки анимаций: `SKYBOUND_REVEAL=warp_gold|cards_ten|show_new|summary_ten`.
fn maybe_dev_preview(mut reveal: ResMut<HireReveal>, screen: Res<BattleScreen>) {
    let Ok(mode) = std::env::var("SKYBOUND_REVEAL") else {
        return;
    };
    let hero_new = screen
        .data
        .heroes
        .iter()
        .find(|h| h.id == "tess")
        .or_else(|| screen.data.heroes.first())
        .map(|h| (h.id.clone(), Some(h.rank)))
        .unwrap_or_else(|| ("tess".into(), Some(HeroRank::Ur)));
    let hero_copy = screen
        .data
        .heroes
        .iter()
        .find(|h| h.id == "ren")
        .or_else(|| screen.data.heroes.last())
        .map(|h| (h.id.clone(), Some(h.rank)))
        .unwrap_or_else(|| ("ren".into(), Some(HeroRank::Ssr)));
    let hero_star = screen
        .data
        .heroes
        .iter()
        .find(|h| h.id == "borg")
        .or_else(|| screen.data.heroes.first())
        .map(|h| (h.id.clone(), Some(h.rank)))
        .unwrap_or_else(|| ("borg".into(), Some(HeroRank::Ur)));
    let sample = vec![
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                silver: 450,
                ..default()
            }),
        },
        Pulled {
            id: hero_copy.0.clone(),
            rank: hero_copy.1,
            star: false,
            new: false,
            loot: None,
        },
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                journals: 6,
                ..default()
            }),
        },
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                ether: 120,
                ..default()
            }),
        },
        Pulled {
            id: hero_new.0,
            rank: hero_new.1,
            star: true,
            new: true,
            loot: None,
        },
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                planks: 18,
                ..default()
            }),
        },
        Pulled {
            id: hero_star.0,
            rank: hero_star.1,
            star: true,
            new: false,
            loot: None,
        },
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                doubloons: 25,
                ..default()
            }),
        },
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                details: 14,
                ..default()
            }),
        },
        Pulled {
            id: String::new(),
            rank: None,
            star: false,
            new: false,
            loot: Some(crate::events::Bundle {
                charts: 4,
                ..default()
            }),
        },
    ];
    reveal.start_with_tier("captain", "Капитанский призыв", sample);
    match mode.as_str() {
        "warp_gold" => {
            reveal.phase = Phase::Warp;
        }
        "cards_ten" => {
            reveal.phase = Phase::Cards;
            reveal.entry_flash = Color::NONE;
        }
        "show_new" => {
            // Индекс нового героя в `shows` (5-я карта — вторая в `shows`).
            reveal.phase = Phase::Show(1.min(reveal.shows.len().saturating_sub(1)));
        }
        "summary_ten" => {
            reveal.phase = Phase::Summary;
        }
        _ => {}
    }
}

fn drive(time: Res<Time>, mut reveal: ResMut<HireReveal>) {
    if !reveal.active() {
        return;
    }
    reveal.t += time.delta_secs();
    if (reveal.phase == Phase::Warp && reveal.t >= WARP_DURATION)
        || (reveal.phase == Phase::Cards
            && reveal.t >= reveal.cards_done_at()
            && !reveal.waits_for_tap())
    {
        reveal.advance();
    }
}

fn build(
    mut commands: Commands,
    mut reveal: ResMut<HireReveal>,
    roots: Query<Entity, With<RevealRoot>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    screen: Res<BattleScreen>,
) {
    let want = reveal.active().then_some(reveal.phase);
    if reveal.built == want {
        return;
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    reveal.built = want;
    let Some(phase) = want else {
        return;
    };
    let data = &screen.data;
    let initial_flash = if phase == Phase::Cards {
        reveal.entry_flash
    } else {
        Color::NONE
    };
    let mut root = commands.spawn((
        RevealRoot,
        DespawnOnExit(Screen::Tavern),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(16),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgb(0.02, 0.03, 0.07)),
        GlobalZIndex(30),
    ));
    // Сцена — интерьер таверны в глубоком вечернем полумраке.
    root.with_child((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(assets.load("backgrounds/tavern.jpg")).with_color(match phase {
            Phase::Warp => Color::srgba(0.10, 0.14, 0.26, 0.34),
            Phase::Show(_) => Color::srgba(0.10, 0.16, 0.30, 0.42),
            _ => Color::srgba(0.14, 0.20, 0.34, 0.56),
        }),
        Pickable::IGNORE,
    ));

    // Тап по экрану: портал — к картам, карты — открыть все сразу, витрина — дальше.
    if phase != Phase::Summary {
        root.observe(|_: On<PointerClick>, mut reveal: ResMut<HireReveal>| {
            match reveal.phase {
                Phase::Warp => {
                    reveal.entry_flash = reveal.rarity().color().with_alpha(0.65);
                    reveal.advance();
                }
                Phase::Cards => {
                    let done = reveal.cards_done_at();
                    if reveal.t < done - CARDS_TAIL {
                        reveal.t = done - CARDS_TAIL;
                    } else {
                        reveal.advance();
                    }
                }
                Phase::Show(_) => reveal.advance(),
                Phase::Summary => {}
            }
        });
    }

    root.with_children(|root| match phase {
        Phase::Warp => warp_scene(
            root,
            &assets,
            &fonts,
            &reveal.title,
            reveal.emblem_path(),
            reveal.list.len(),
            reveal.rarity(),
        ),
        Phase::Cards => cards(root, &assets, &fonts, &reveal.title, &reveal.list),
        Phase::Show(n) => {
            let pulled = &reveal.list[reveal.shows[n]];
            showcase(
                root,
                &assets,
                &fonts,
                data,
                screen.field.animated.get(&pulled.id),
                pulled,
            );
        }
        Phase::Summary => summary(root, &assets, &fonts, data, &reveal.list),
    });

    if phase != Phase::Summary {
        root.with_children(|root| skip_button(root, &fonts));
    }
    // Вспышка поверх всего (гаснет сама).
    root.with_child((
        Flash,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(initial_flash),
        Pickable::IGNORE,
    ));
}

fn skip_button(root: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let mut skip = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(16),
            right: px(16),
            height: px(42),
            padding: UiRect::horizontal(px(16)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Dark),
    ));
    skip.with_child(text(fonts, "Пропустить", true, 14.5, PARCHMENT));
    pressable(&mut skip);
    skip.observe(
        |mut click: On<PointerClick>, mut reveal: ResMut<HireReveal>| {
            click.propagate(false);
            reveal.skip();
        },
    );
}

/// Фаза 0: небесный луч, сходящиеся эфирные искры, вихрь и вспышка печати призыва.
fn warp_scene(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    title: &str,
    emblem_path: &'static str,
    count: usize,
    rarity: WarpRarity,
) {
    let cx = 270.0_f32;
    let cy = 460.0_f32;
    let base_col = match rarity {
        // UR стартует с золотого и вспыхивает рубиново-алым; Легендарный — с фиолетового в золото!
        WarpRarity::Ur => GOLD,
        WarpRarity::Legendary => COPY_GLOW,
        WarpRarity::Epic => COPY_GLOW,
        WarpRarity::Rare => RARE_GLOW,
    };

    // Небесный столб света сверху до центра.
    root.spawn((
        WarpBeam,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 120.0),
            top: px(-60.0),
            width: px(240.0),
            height: px(640.0),
            ..default()
        },
        ImageNode {
            image: assets.load("fx/beam.png"),
            color: base_col.with_alpha(0.0),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        UiTransform {
            scale: Vec2::new(0.45, 0.1),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Двойные встречно-вращающиеся лучи света.
    for (size, speed) in [(760.0_f32, 0.55_f32), (560.0, -0.92)] {
        root.spawn((
            WarpRays(speed),
            Node {
                position_type: PositionType::Absolute,
                left: px(cx - size / 2.0),
                top: px(cy - size / 2.0),
                width: px(size),
                height: px(size),
                ..default()
            },
            ImageNode::new(assets.load("ui/rays.png")).with_color(base_col.with_alpha(0.0)),
            UiTransform {
                scale: Vec2::splat(0.25),
                ..default()
            },
            Pickable::IGNORE,
        ));
    }

    // Сжимающийся вихрь энергии.
    root.spawn((
        WarpWhirl,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 210.0),
            top: px(cy - 210.0),
            width: px(420.0),
            height: px(420.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/whirl.png")).with_color(base_col.with_alpha(0.0)),
        UiTransform {
            scale: Vec2::splat(2.0),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Огненное/эфирное кольцо раскрытия (вспыхивает при смене фазы).
    root.spawn((
        WarpRing,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 190.0),
            top: px(cy - 190.0),
            width: px(380.0),
            height: px(380.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/fire_ring.png")).with_color(rarity.color().with_alpha(0.0)),
        UiTransform {
            scale: Vec2::splat(0.2),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Сердцевина свечения.
    root.spawn((
        WarpCoreGlow,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 170.0),
            top: px(cy - 170.0),
            width: px(340.0),
            height: px(340.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/glow.png")).with_color(base_col.with_alpha(0.0)),
        UiTransform {
            scale: Vec2::splat(0.4),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // 16 спирально сходящихся искр призыва.
    for i in 0..16 {
        let f = i as f32;
        let angle = f * std::f32::consts::TAU / 16.0;
        let size = 18.0 + (i % 3) as f32 * 8.0;
        root.spawn((
            WarpSpark {
                angle,
                start_r: 230.0 + (i % 4) as f32 * 45.0,
                delay: (i % 5) as f32 * 0.045,
                speed: 0.72 + (i % 3) as f32 * 0.12,
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(cx - size / 2.0),
                top: px(cy - size / 2.0),
                width: px(size),
                height: px(size),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(base_col.with_alpha(0.0)),
            Pickable::IGNORE,
        ));
    }

    // Печать-эмблема выбранного призыва в центре портала.
    root.spawn((
        WarpEmblem,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 72.0),
            top: px(cy - 72.0),
            width: px(144.0),
            height: px(144.0),
            ..default()
        },
        ImageNode::new(assets.load(emblem_path)).with_color(Color::WHITE.with_alpha(0.0)),
        UiTransform {
            scale: Vec2::splat(0.4),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Сверхновая вспышка в финале портала.
    root.spawn((
        WarpBurst,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 210.0),
            top: px(cy - 210.0),
            width: px(420.0),
            height: px(420.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/vfx/ult_burst.png"))
            .with_color(rarity.color().with_alpha(0.0)),
        UiTransform {
            scale: Vec2::splat(0.15),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Заголовок призыва сверху.
    let heading = if title.is_empty() {
        if count > 1 {
            "Призыв экипажа ×10".to_string()
        } else {
            "Призыв экипажа".to_string()
        }
    } else if count > 1 {
        format!("{title} ×10")
    } else {
        title.to_string()
    };
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(84),
            padding: UiRect::axes(px(22), px(8)),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(style::GLASS_BG),
        BorderColor::all(style::GLASS_BORDER),
        style::UiPopIn::staggered(0.0, 0.0, -16.0, 0.94, 0.24),
        Pickable::IGNORE,
    ))
    .with_child(style::heading(fonts, heading, 19.0, style::GLASS_GOLD));

    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(56),
            ..default()
        },
        text(fonts, "Нажмите, чтобы ускорить", false, 13.0, style::TEXT_DIM),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate_warp(
    time: Res<Time>,
    mut reveal: ResMut<HireReveal>,
    mut beam: Query<(&mut UiTransform, &mut ImageNode), (With<WarpBeam>, Without<WarpWhirl>, Without<WarpRays>, Without<WarpRing>, Without<WarpEmblem>, Without<WarpCoreGlow>, Without<WarpBurst>)>,
    mut whirl: Query<(&mut UiTransform, &mut ImageNode), (With<WarpWhirl>, Without<WarpBeam>, Without<WarpRays>, Without<WarpRing>, Without<WarpEmblem>, Without<WarpCoreGlow>, Without<WarpBurst>)>,
    mut rays: Query<(&WarpRays, &mut UiTransform, &mut ImageNode), (Without<WarpBeam>, Without<WarpWhirl>, Without<WarpRing>, Without<WarpEmblem>, Without<WarpCoreGlow>, Without<WarpBurst>)>,
    mut ring: Query<(&mut UiTransform, &mut ImageNode), (With<WarpRing>, Without<WarpBeam>, Without<WarpWhirl>, Without<WarpRays>, Without<WarpEmblem>, Without<WarpCoreGlow>, Without<WarpBurst>)>,
    mut emblem: Query<(&mut UiTransform, &mut ImageNode), (With<WarpEmblem>, Without<WarpBeam>, Without<WarpWhirl>, Without<WarpRays>, Without<WarpRing>, Without<WarpCoreGlow>, Without<WarpBurst>)>,
    mut core: Query<(&mut UiTransform, &mut ImageNode), (With<WarpCoreGlow>, Without<WarpBeam>, Without<WarpWhirl>, Without<WarpRays>, Without<WarpRing>, Without<WarpEmblem>, Without<WarpBurst>)>,
    mut burst: Query<(&mut UiTransform, &mut ImageNode), (With<WarpBurst>, Without<WarpBeam>, Without<WarpWhirl>, Without<WarpRays>, Without<WarpRing>, Without<WarpEmblem>, Without<WarpCoreGlow>)>,
    mut sparks: Query<(&WarpSpark, &mut Node, &mut ImageNode), (Without<WarpBeam>, Without<WarpWhirl>, Without<WarpRays>, Without<WarpRing>, Without<WarpEmblem>, Without<WarpCoreGlow>, Without<WarpBurst>)>,
    mut flash: Query<&mut BackgroundColor, With<Flash>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if reveal.phase != Phase::Warp || !reveal.active() {
        return;
    }
    let t = reveal.t;
    let rarity = reveal.rarity();
    let is_gold = matches!(rarity, WarpRarity::Legendary | WarpRarity::Ur);
    let shifted = is_gold && t >= WARP_GOLD_SHIFT;
    let active_color = if shifted {
        rarity.color()
    } else if rarity == WarpRarity::Ur {
        GOLD
    } else if rarity == WarpRarity::Legendary {
        COPY_GLOW
    } else {
        rarity.color()
    };

    if !reveal.warp_charge_sfx {
        reveal.warp_charge_sfx = true;
        sfx.write(Sfx(match rarity {
            WarpRarity::Rare => "flip",
            WarpRarity::Epic | WarpRarity::Legendary | WarpRarity::Ur => "skill",
        }));
    }
    if shifted && !reveal.warp_shift_sfx {
        reveal.warp_shift_sfx = true;
        sfx.write(Sfx("ultimate"));
    }
    if t >= WARP_BURST_AT && !reveal.warp_burst_sfx {
        reveal.warp_burst_sfx = true;
        sfx.write(Sfx(match rarity {
            WarpRarity::Ur | WarpRarity::Legendary => "ssr",
            WarpRarity::Epic => "levelup",
            WarpRarity::Rare => "coin",
        }));
    }

    // 1. Небесный луч.
    let beam_in = (t / 0.32).clamp(0.0, 1.0);
    let beam_ease = 1.0 - (1.0 - beam_in).powi(3);
    let burst_k = ((t - WARP_BURST_AT) / (WARP_DURATION - WARP_BURST_AT)).clamp(0.0, 1.0);
    for (mut tr, mut img) in &mut beam {
        let pulse = 0.85 + 0.15 * (t * 20.0).sin();
        tr.scale = Vec2::new(
            0.35 + 0.55 * beam_ease + 1.3 * burst_k,
            0.12 + 0.92 * beam_ease,
        );
        img.color = active_color.with_alpha((0.88 * beam_ease * pulse).min(1.0));
    }

    // 2. Сжимающийся вихрь.
    let charge_k = (t / WARP_BURST_AT).clamp(0.0, 1.0);
    for (mut tr, mut img) in &mut whirl {
        tr.rotation = Rot2::radians(t * (3.2 + 5.0 * charge_k));
        let sc = 1.95 - 1.32 * (1.0 - (1.0 - charge_k).powi(2));
        tr.scale = Vec2::splat((sc + burst_k * 1.4).max(0.15));
        let a = ((t / 0.25).clamp(0.0, 1.0) * (1.0 - burst_k * 0.7)) * 0.88;
        img.color = active_color.with_alpha(a);
    }

    // 3. Встречно-вращающиеся лучи.
    for (WarpRays(spd), mut tr, mut img) in &mut rays {
        tr.rotation = Rot2::radians(time.elapsed_secs() * *spd * std::f32::consts::TAU * 0.18);
        let sc = 0.28 + 0.85 * charge_k + 0.65 * burst_k;
        tr.scale = Vec2::splat(sc);
        let a = ((t - 0.12) / 0.35).clamp(0.0, 1.0) * (if shifted { 0.82 } else { 0.56 });
        img.color = active_color.with_alpha(a);
    }

    // 4. Огненное/эфирное ударное кольцо при переходе на золото (или при заряде).
    let ring_start = if is_gold { WARP_GOLD_SHIFT } else { 0.42 };
    let ring_k = ((t - ring_start) / 0.56).clamp(0.0, 1.0);
    for (mut tr, mut img) in &mut ring {
        if ring_k <= 0.0 {
            img.color = active_color.with_alpha(0.0);
        } else {
            let ease = 1.0 - (1.0 - ring_k).powi(3);
            tr.scale = Vec2::splat(0.24 + 1.55 * ease);
            tr.rotation = Rot2::radians(ring_k * 1.1);
            let a = (1.0 - ring_k * 0.68).max(0.0) * if is_gold { 0.96 } else { 0.72 };
            img.color = active_color.with_alpha(a);
        }
    }

    // 5. Центральное свечение.
    for (mut tr, mut img) in &mut core {
        let sc = 0.45 + 0.85 * charge_k + 1.45 * burst_k;
        tr.scale = Vec2::splat(sc);
        let a = (0.35 + 0.65 * charge_k).min(1.0);
        img.color = active_color.with_alpha(a);
    }

    // 6. Центральная печать-эмблема: появляется, набирает дрожь и взрывается.
    let emb_in = ((t - 0.08) / 0.28).clamp(0.0, 1.0);
    let emb_ease = 1.0 - (1.0 - emb_in).powi(3);
    for (mut tr, mut img) in &mut emblem {
        let shake_amp = ((t - 0.36) / 0.46).clamp(0.0, 1.0) * if is_gold { 7.5 } else { 4.2 };
        let sx = (t * 68.0).sin() * shake_amp;
        let sy = (t * 53.0).cos() * shake_amp * 0.65;
        tr.translation = Val2::px(sx, sy);
        let sc = 0.42 + 0.64 * emb_ease + 0.26 * burst_k;
        tr.scale = Vec2::splat(sc);
        img.color = Color::WHITE.with_alpha((emb_ease * (1.0 - burst_k * 0.85)).max(0.0));
    }

    // 7. 16 сходящихся искр.
    let cx = 270.0_f32;
    let cy = 460.0_f32;
    for (sp, mut node, mut img) in &mut sparks {
        let k = ((t - sp.delay) / sp.speed).clamp(0.0, 1.0);
        if k <= 0.0 || k >= 1.0 {
            img.color = active_color.with_alpha(0.0);
            continue;
        }
        let r = sp.start_r * (1.0 - k * k);
        let ang = sp.angle + k * 2.2;
        let half = 11.0;
        node.left = px(cx + ang.cos() * r - half);
        node.top = px(cy + ang.sin() * r - half);
        let a = (k * 3.5).min(1.0) * (1.0 - ((k - 0.78) / 0.22).clamp(0.0, 1.0));
        img.color = active_color.with_alpha(a * 0.95);
    }

    // 8. Сверхновая вспышка в финале.
    for (mut tr, mut img) in &mut burst {
        if burst_k <= 0.0 {
            img.color = active_color.with_alpha(0.0);
        } else {
            let ease = 1.0 - (1.0 - burst_k).powi(2);
            tr.scale = Vec2::splat(0.2 + 2.35 * ease);
            tr.rotation = Rot2::radians(burst_k * 0.9);
            img.color = active_color.with_alpha((burst_k * 2.8).min(1.0));
        }
    }

    // 9. Экранная вспышка (лёгкий импульс при смене цвета на золото + яркая в финале).
    for mut bg in &mut flash {
        let shift_pulse = if is_gold {
            let dk = ((t - WARP_GOLD_SHIFT) / 0.16).clamp(0.0, 1.0);
            if t >= WARP_GOLD_SHIFT {
                (1.0 - dk).powi(2) * 0.22
            } else {
                0.0
            }
        } else {
            0.0
        };
        let end_flash = if burst_k > 0.0 {
            (burst_k * 1.15).min(0.95)
        } else {
            0.0
        };
        let alpha = shift_pulse.max(end_flash);
        bg.0 = if rarity == WarpRarity::Ur {
            Color::srgba(1.0, 0.80, 0.72, alpha)
        } else if is_gold {
            Color::srgba(1.0, 0.95, 0.78, alpha)
        } else if rarity == WarpRarity::Epic {
            Color::srgba(0.92, 0.84, 1.0, alpha)
        } else {
            Color::srgba(0.84, 0.95, 1.0, alpha)
        };
    }
}

/// Фаза 1: рубашки гача-карт с рисованной рамкой, эмблемой и ореолом редкости.
fn cards(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    title: &str,
    list: &[Pulled],
) {
    let single = list.len() == 1;
    let (w, h) = if single {
        (214.0, 314.0)
    } else {
        (96.0, 146.0)
    };
    let heading = if title.is_empty() {
        if single {
            "Призыв экипажа…".to_string()
        } else {
            "Десять призывов…".to_string()
        }
    } else if single {
        title.to_string()
    } else {
        format!("{title} ×10")
    };
    root.spawn((
        Node {
            padding: UiRect::axes(px(20), px(7)),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(style::GLASS_BG),
        BorderColor::all(style::GLASS_BORDER),
        style::UiPopIn::staggered(0.0, 0.0, -14.0, 0.95, 0.24),
    ))
    .with_child(style::heading(fonts, heading, 20.0, style::GLASS_GOLD));

    root.spawn(Node {
        width: px(524),
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        column_gap: px(8),
        row_gap: px(12),
        ..default()
    })
    .with_children(|grid| {
        for (i, p) in list.iter().enumerate() {
            let tier = p.card_tier();
            let accent = p.accent();
            let (glow, emblem_path) = if p.is_ur() {
                (UR_GLOW.with_alpha(0.92), "ui/emblem_captain.png")
            } else {
                match tier {
                    CardTier::Legendary => (GOLD.with_alpha(0.88), "ui/emblem_captain.png"),
                    CardTier::Epic => (COPY_GLOW.with_alpha(0.78), "ui/emblem_corsair.png"),
                    CardTier::Rare => (RARE_GLOW.with_alpha(0.50), "ui/emblem_sailor.png"),
                    CardTier::Common => (Color::srgba(0.0, 0.0, 0.0, 0.45), "ui/emblem_sailor.png"),
                }
            };
            grid.spawn((
                HireCard(i),
                Node {
                    width: px(w),
                    height: px(h),
                    ..default()
                },
                UiTransform {
                    translation: Val2::px(0.0, 32.0),
                    scale: Vec2::splat(0.72),
                    ..default()
                },
                BoxShadow::new(
                    glow,
                    px(0),
                    px(3),
                    px(2),
                    px(if single { 24 } else { 13 }),
                ),
            ))
            .with_children(|card| {
                // Рубашка: затемнённая рисованная гача-рамка + пульсирующий ореол + эмблема.
                card.spawn((
                    CardBack,
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(100),
                        height: percent(100),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(12)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.08, 0.16, 0.98)),
                    BorderColor::all(accent),
                ))
                .with_children(|back| {
                    back.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: percent(100),
                            height: percent(100),
                            ..default()
                        },
                        ImageNode {
                            image: assets.load(tier.file()),
                            color: Color::srgba(0.55, 0.62, 0.78, 0.72),
                            image_mode: NodeImageMode::Stretch,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    let glow_sz = if single { 150.0 } else { 76.0 };
                    back.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(glow_sz),
                            height: px(glow_sz),
                            ..default()
                        },
                        ImageNode::new(assets.load("fx/glow.png"))
                            .with_color(accent.with_alpha(if p.copy() { 0.78 } else { 0.34 })),
                        style::UiGlowPulse::new(i as f32 * 0.7),
                        Pickable::IGNORE,
                    ));
                    let emb = if single { 98.0 } else { 48.0 };
                    back.spawn((
                        Node {
                            width: px(emb),
                            height: px(emb),
                            ..default()
                        },
                        ImageNode::new(assets.load(emblem_path)),
                        Pickable::IGNORE,
                    ));
                });

                // Лицевая сторона (заполняется и проявляется при перевороте).
                card.spawn((
                    CardFront,
                    Node {
                        position_type: PositionType::Absolute,
                        width: percent(100),
                        height: percent(100),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(12)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.09, 0.16, 0.98)),
                    BorderColor::all(accent),
                    Visibility::Hidden,
                ));
            });
        }
    });

    root.spawn((
        Hint,
        text(
            fonts,
            if single {
                "Нажмите, чтобы открыть"
            } else {
                "Нажмите, чтобы открыть все"
            },
            false,
            13.5,
            style::TEXT_DIM,
        ),
    ));
}

fn loot_label(kind: &str) -> &'static str {
    match kind {
        "journals" => "Журналы",
        "silver" => "Серебро",
        "charts" => "Лоции",
        "details" => "Детали",
        "supplies" => "Припасы",
        "ether" => "Эфир",
        "planks" => "Доски",
        "doubloons" => "Дублоны",
        "letters" => "Листы",
        _ => "Добыча",
    }
}

/// Лицевая сторона карты призыва на рисованной гача-подложке `ui/gacha_card_*.png`.
fn card_face(
    card: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    p: &Pulled,
    big: bool,
) {
    let k: f32 = if big { 1.72 } else { 1.0 };
    let tier = p.card_tier();
    let accent = p.accent();

    // Полнотекстурная рисованная гача-карточка редкости.
    card.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        style::gacha_card_bg(assets, tier),
        Pickable::IGNORE,
    ));

    if let Some((kind, n)) = p.loot.and_then(|l| l.main()) {
        card.spawn((
            Node {
                width: percent(100),
                padding: UiRect::vertical(px(3.0 * k)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.12, 0.22, 0.76)),
        ))
        .with_child(style::heading(
            fonts,
            loot_label(kind),
            (10.0 * k).clamp(10.0, 15.0),
            PARCHMENT,
        ));
        card.spawn(Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|mid| {
            mid.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(66.0 * k),
                    height: px(66.0 * k),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.45)),
                Pickable::IGNORE,
            ));
            mid.spawn((
                Node {
                    width: px(50.0 * k),
                    height: px(50.0 * k),
                    ..default()
                },
                ImageNode::new(assets.load(format!("ui/icon_{kind}.png"))),
                Pickable::IGNORE,
            ));
        });
        card.spawn((
            Node {
                margin: UiRect::bottom(px(6.0 * k)),
                padding: UiRect::axes(px(8.0 * k), px(2.0 * k)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(7)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.08, 0.15, 0.86)),
            BorderColor::all(accent.with_alpha(0.65)),
        ))
        .with_child(style::heading(
            fonts,
            format!("+{n}"),
            (13.5 * k).clamp(13.0, 20.0),
            style::GLASS_GOLD,
        ));
        return;
    }

    let Some(hero) = data.hero(&p.id) else {
        return;
    };
    let (ribbon_text, ribbon_bg, ribbon_fg) = if p.new {
        (
            "НОВЫЙ!",
            if hero.rank.is_ur() {
                Color::srgba(0.68, 0.12, 0.18, 0.96)
            } else {
                Color::srgba(0.78, 0.54, 0.08, 0.92)
            },
            Color::WHITE,
        )
    } else if p.star {
        (
            "ЗВЕЗДА!",
            if hero.rank.is_ur() {
                Color::srgba(0.62, 0.14, 0.22, 0.95)
            } else {
                Color::srgba(0.14, 0.52, 0.68, 0.92)
            },
            Color::WHITE,
        )
    } else {
        (
            hero.rank.label(),
            if hero.rank.is_ur() {
                Color::srgba(0.54, 0.10, 0.18, 0.94)
            } else {
                Color::srgba(0.44, 0.22, 0.70, 0.88)
            },
            Color::srgb(0.96, 0.88, 1.0),
        )
    };
    card.spawn((
        Node {
            width: percent(100),
            padding: UiRect::vertical(px(3.0 * k)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(ribbon_bg),
    ))
    .with_child(style::heading(
        fonts,
        ribbon_text,
        (10.0 * k).clamp(10.0, 15.0),
        ribbon_fg,
    ));

    card.spawn(Node {
        flex_grow: 1.0,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|mid| {
        mid.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: px(84.0 * k),
                height: px(84.0 * k),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(accent.with_alpha(0.75)),
            style::UiGlowPulse::new(if p.new || p.is_ur() { 0.0 } else { 1.4 }),
            Pickable::IGNORE,
        ));
        mid.spawn(style::medallion(assets, &hero.id, 60.0 * k, false));
        mid.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(3.0 * k),
                right: px(4.0 * k),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|b| {
            style::rank_badge(b, fonts, hero.rank, (8.5 * k).clamp(8.5, 13.5));
        });
    });

    card.spawn((
        Node {
            margin: UiRect::bottom(px(6.0 * k)),
            padding: UiRect::axes(px(7.0 * k), px(2.0 * k)),
            border_radius: BorderRadius::all(px(7)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.07, 0.14, 0.82)),
    ))
    .with_child(style::heading(
        fonts,
        hero.name.clone(),
        (12.5 * k).clamp(12.0, 19.0),
        Color::WHITE,
    ));
}

/// Фаза 2: витрина героя — двойные лучи, световой столб, ударная волна, искры и герой во весь рост.
fn showcase(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    art: Option<&AnimatedArt>,
    p: &Pulled,
) {
    let Some(hero) = data.hero(&p.id) else {
        return;
    };
    let color = if hero.rank.is_ur() {
        UR_GLOW
    } else if p.new || p.star {
        GOLD
    } else {
        crate::view::element_color(hero.element)
    };
    let cx = 270.0_f32;
    let cy = 372.0_f32;

    // Вертикальный столб эфира за героем.
    root.spawn((
        ShowBeam,
        Node {
            position_type: PositionType::Absolute,
            left: px(cx - 140.0),
            top: px(-40.0),
            width: px(280.0),
            height: px(680.0),
            ..default()
        },
        ImageNode {
            image: assets.load("fx/beam.png"),
            color: color.with_alpha(0.45),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        UiTransform::default(),
        Pickable::IGNORE,
    ));

    // Двойные встречно-вращающиеся лучи.
    let big_rays = if p.new || p.star { 800.0 } else { 660.0 };
    root.spawn((
        ShowRays(1.0),
        Node {
            position_type: PositionType::Absolute,
            width: px(big_rays),
            height: px(big_rays),
            left: px(cx - big_rays / 2.0),
            top: px(cy - big_rays / 2.0),
            ..default()
        },
        ImageNode::new(assets.load("ui/rays.png")).with_color(color.with_alpha(0.62)),
        UiTransform::default(),
        Pickable::IGNORE,
    ));
    let inner_rays = big_rays * 0.72;
    root.spawn((
        ShowRays(-1.45),
        Node {
            position_type: PositionType::Absolute,
            width: px(inner_rays),
            height: px(inner_rays),
            left: px(cx - inner_rays / 2.0),
            top: px(cy - inner_rays / 2.0),
            ..default()
        },
        ImageNode::new(assets.load("ui/rays.png")).with_color(Color::WHITE.with_alpha(0.30)),
        UiTransform::default(),
        Pickable::IGNORE,
    ));

    // Центральный ореол свечения.
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: px(460),
            height: px(460),
            left: px(cx - 230.0),
            top: px(cy - 230.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/glow.png")).with_color(color.with_alpha(0.75)),
        style::UiGlowPulse::new(0.0),
        Pickable::IGNORE,
    ));

    // Ударное огненно-золотое кольцо при появлении героя.
    root.spawn((
        ShowRing,
        Node {
            position_type: PositionType::Absolute,
            width: px(400),
            height: px(400),
            left: px(cx - 200.0),
            top: px(cy - 200.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/fire_ring.png")).with_color(color.with_alpha(0.95)),
        UiTransform {
            scale: Vec2::splat(0.3),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Вспышка сверхновой за фигурой.
    root.spawn((
        ShowBurst,
        Node {
            position_type: PositionType::Absolute,
            width: px(440),
            height: px(440),
            left: px(cx - 220.0),
            top: px(cy - 220.0),
            ..default()
        },
        ImageNode::new(assets.load("fx/vfx/ult_burst.png")).with_color(color.with_alpha(0.95)),
        UiTransform {
            scale: Vec2::splat(0.35),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // 16 поднимающихся звёздных искр.
    for i in 0..16 {
        let f = i as f32;
        let sz = 12.0 + (i % 4) as f32 * 6.0;
        let bx = 28.0 + ((i * 67) % 484) as f32;
        let by = ((i * 113) % 720) as f32;
        root.spawn((
            ShowSpark {
                base_x: bx,
                base_y: by,
                speed: 44.0 + (i % 5) as f32 * 16.0,
                sway: 14.0 + (i % 3) as f32 * 10.0,
                phase: f * 0.85,
                alpha: 0.55 + (i % 3) as f32 * 0.15,
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(bx),
                top: px(100.0 + by),
                width: px(sz),
                height: px(sz),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(color.with_alpha(0.6)),
            Pickable::IGNORE,
        ));
    }

    // Герой: кадр победы из спрайт-листа боя, без листа — фигура из интерфейса.
    let (image, rect, aspect) = match art {
        Some(a) => {
            let clip = a.clips.get("victory").or(a.clips.get("idle"));
            let row = clip.map_or(0, |c| c.row);
            let [w, h] = a.frame;
            (
                clip.map_or(a.sheet.as_str(), |c| a.sheet_of(c)).to_string(),
                Some(Rect::new(0.0, row as f32 * h, w, (row + 1) as f32 * h)),
                w / h,
            )
        }
        None => (format!("ui/full_{}.png", hero.id), None, 0.75),
    };
    let mut figure = ImageNode::new(assets.load(image));
    figure.rect = rect;
    root.spawn((
        Figure,
        Node {
            position_type: PositionType::Absolute,
            height: px(FIGURE_H),
            width: px(FIGURE_H * aspect),
            left: px(cx - FIGURE_H * aspect / 2.0),
            top: px(124),
            ..default()
        },
        figure,
        UiTransform {
            translation: Val2::px(0.0, RISE_PX),
            scale: Vec2::splat(1.24),
            ..default()
        },
        Pickable::IGNORE,
    ));

    // Именная плашка героя с каскадным появлением.
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(590),
            left: px(26),
            right: px(26),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(12),
            ..default()
        },
        style::UiPopIn::staggered(0.16, 0.0, 28.0, 0.92, 0.34),
        Pickable::IGNORE,
    ))
    .with_children(|wrap| {
        wrap.spawn((
            Node {
                width: percent(100),
                padding: UiRect::axes(px(18), px(14)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(7),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.09, 0.17, 0.94)),
            BorderColor::all(if p.new || p.star {
                style::GLASS_GOLD
            } else {
                color
            }),
            BoxShadow::new(color.with_alpha(0.45), px(0), px(4), px(2), px(18)),
        ))
        .with_children(|info| {
            // Тег статуса + ранг героя (UR / SSR) и золотые звёзды рядом.
            info.spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|top_row| {
                style::rank_badge(top_row, fonts, hero.rank, 15.0);
                if p.new || p.star {
                    top_row.spawn((
                        Node {
                            width: px(18),
                            height: px(18),
                            ..default()
                        },
                        ImageNode::new(assets.load("ui/star.png")),
                    ));
                }
                style::tag(
                    top_row,
                    fonts,
                    if p.new {
                        "НОВЫЙ ГЕРОЙ!"
                    } else if p.star {
                        "ЗВЕЗДА ГОТОВА!"
                    } else {
                        "ГЕРОЙ КОМАНДЫ"
                    },
                    if hero.rank.is_ur() {
                        Color::srgba(0.62, 0.11, 0.18, 0.94)
                    } else if p.new {
                        Color::srgba(0.72, 0.48, 0.08, 0.94)
                    } else {
                        Color::srgba(0.16, 0.24, 0.42, 0.92)
                    },
                    if hero.rank.is_ur() {
                        style::RANK_UR_BORDER
                    } else if p.new || p.star {
                        style::GLASS_GOLD
                    } else {
                        color
                    },
                    Color::WHITE,
                );
                if p.new || p.star {
                    top_row.spawn((
                        Node {
                            width: px(18),
                            height: px(18),
                            ..default()
                        },
                        ImageNode::new(assets.load("ui/star.png")),
                    ));
                }
            });

            info.spawn(Node {
                column_gap: px(10),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: px(32),
                        height: px(32),
                        ..default()
                    },
                    ImageNode::new(assets.load(format!(
                        "ui/element_{}.png",
                        crate::crew::element_id(hero.element)
                    ))),
                ));
                row.spawn(style::heading(fonts, hero.name.clone(), 36.0, Color::WHITE));
                row.spawn((
                    Node {
                        width: px(32),
                        height: px(32),
                        ..default()
                    },
                    ImageNode::new(assets.load(format!("ui/class_{}.png", hero.class.id()))),
                ));
            });

            info.spawn(text(
                fonts,
                {
                    let role = crate::crew::role_label(hero.role);
                    let element = crate::crew::element_label(hero.element);
                    if hero.title == role {
                        format!("{role} · {element}")
                    } else {
                        format!("{} · {role} · {element}", hero.title)
                    }
                },
                false,
                14.5,
                PARCHMENT,
            ));
        });
        wrap.spawn(text(
            fonts,
            "Нажмите, чтобы продолжить",
            false,
            13.0,
            style::TEXT_DIM,
        ));
    });
}

/// Фаза 3: парадная сетка итогов ×10 на рисованных гача-картах с каскадным появлением.
fn summary(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &GameData,
    list: &[Pulled],
) {
    let any_ur = list.iter().any(Pulled::is_ur);
    let any_star = list.iter().any(|p| p.star && !p.new);
    let any_new = list.iter().any(|p| p.new);
    let ambient = if any_ur {
        UR_GLOW
    } else if any_new || any_star {
        GOLD
    } else if list.iter().any(Pulled::copy) {
        COPY_GLOW
    } else {
        RARE_GLOW
    };

    // Мягкие плывущие искры за сеткой итогов.
    for i in 0..12 {
        let f = i as f32;
        let sz = 14.0 + (i % 3) as f32 * 6.0;
        let bx = 24.0 + ((i * 83) % 492) as f32;
        let by = ((i * 127) % 720) as f32;
        root.spawn((
            ShowSpark {
                base_x: bx,
                base_y: by,
                speed: 26.0 + (i % 4) as f32 * 10.0,
                sway: 12.0 + (i % 3) as f32 * 8.0,
                phase: f * 0.9,
                alpha: 0.42 + (i % 3) as f32 * 0.14,
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(bx),
                top: px(100.0 + by),
                width: px(sz),
                height: px(sz),
                ..default()
            },
            ImageNode::new(assets.load("fx/glow.png")).with_color(ambient.with_alpha(0.45)),
            Pickable::IGNORE,
        ));
    }

    root.spawn((
        Node {
            padding: UiRect::axes(px(22), px(8)),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(style::GLASS_BG),
        BorderColor::all(style::GLASS_BORDER),
        style::UiPopIn::modal(),
    ))
    .with_child(style::heading(
        fonts,
        if any_new {
            "Новый герой в команде!"
        } else if any_star {
            "Звезда ждёт слияния!"
        } else {
            "Итоги призыва"
        },
        23.0,
        style::GLASS_GOLD,
    ));

    root.spawn(Node {
        width: px(524),
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        column_gap: px(8),
        row_gap: px(10),
        ..default()
    })
    .with_children(|grid| {
        for (i, p) in list.iter().enumerate() {
            let accent = p.accent();
            let glow = if p.is_ur() {
                UR_GLOW.with_alpha(0.85)
            } else if p.new || p.star {
                GOLD.with_alpha(0.75)
            } else if p.copy() {
                COPY_GLOW.with_alpha(0.65)
            } else {
                Color::srgba(0.0, 0.0, 0.0, 0.45)
            };
            let mut cell = grid.spawn((
                Node {
                    width: px(96),
                    height: px(148),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(12)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.09, 0.16, 0.98)),
                BorderColor::all(accent),
                BoxShadow::new(glow, px(0), px(3), px(1), px(12)),
                style::UiPopIn::card(0.03 + i as f32 * 0.032),
            ));
            cell.with_children(|card| card_face(card, assets, fonts, data, p, false));
        }
    });

    let mut done = root.spawn((
        Node {
            width: px(224),
            height: px(56),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::Go),
        style::UiPopIn::staggered(0.28, 0.0, 18.0, 0.94, 0.24),
    ));
    done.with_child(text(fonts, "Забрать", true, 20.0, Color::WHITE));
    pressable(&mut done);
    done.observe(|_: On<PointerClick>, mut reveal: ResMut<HireReveal>| {
        reveal.advance();
    });
}

/// Рубашки вылетают каскадом, дрожат перед открытием и упруго переворачиваются с вспышкой света.
#[allow(clippy::too_many_arguments)]
fn animate_cards(
    time: Res<Time>,
    mut commands: Commands,
    mut reveal: ResMut<HireReveal>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    screen: Res<BattleScreen>,
    mut cards: Query<(Entity, &HireCard, &mut UiTransform, &mut BoxShadow, &Children)>,
    mut backs: Query<&mut Visibility, (With<CardBack>, Without<CardFront>)>,
    mut fronts: Query<&mut Visibility, (With<CardFront>, Without<CardBack>)>,
    mut flash: Query<&mut BackgroundColor, With<Flash>>,
    mut hint: Query<&mut Text, With<Hint>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if reveal.phase != Phase::Cards || !reveal.active() {
        return;
    }
    let t = reveal.t;
    if t >= reveal.cards_done_at() - CARDS_TAIL {
        for mut text in &mut hint {
            text.set_if_neq(Text::new("Нажмите, чтобы продолжить"));
        }
    }
    let single = reveal.list.len() == 1;
    let mut ssr_opened = false;
    for (card_entity, HireCard(i), mut transform, mut shadow, children) in &mut cards {
        let p = reveal.list[*i].clone();
        let at = reveal.flips[*i];
        let k = ((t - at) / FLIP_TIME).clamp(0.0, 1.0);

        // 1. Плавный вылет карт на стол в начале фазы.
        let arrive_delay = *i as f32 * 0.032;
        let arrive = ((t - arrive_delay) / 0.30).clamp(0.0, 1.0);
        let arrive_ease = 1.0 - (1.0 - arrive).powi(3);
        let base_y = 34.0 * (1.0 - arrive_ease);
        let base_scale = 0.72 + 0.28 * arrive_ease;

        // 2. Ожидание: UR и золотые карты дрожат с нарастающей амплитудой перед раскрытием.
        let suspense = p.is_ur() || p.star || p.new;
        let wait = at - t;
        let (shake_x, shake_y) = if suspense && wait > 0.0 && wait < SSR_SUSPENSE {
            let intensity = 1.0 - wait / SSR_SUSPENSE;
            (
                (t * 74.0).sin() * 4.8 * intensity,
                (t * 58.0).cos() * 2.4 * intensity,
            )
        } else {
            (0.0, 0.0)
        };
        transform.translation = Val2::px(shake_x, base_y + shake_y);

        // Пульсация ореола у героев.
        if let Some(style) = shadow.0.first_mut()
            && p.copy()
        {
            let pulse = 0.55 + 0.45 * (t * 5.2 + *i as f32).sin().abs();
            style.color = if p.is_ur() {
                UR_GLOW
            } else if p.star || p.new {
                GOLD
            } else {
                COPY_GLOW
            }
            .with_alpha(0.92 * pulse);
        }

        // 3. Переворот с упругим отскоком по обеим осям после раскрытия.
        let flip_sx = if k <= 0.0 {
            1.0
        } else if k < 0.5 {
            (1.0 - k * 2.0).max(0.02)
        } else {
            let open_k = (k - 0.5) * 2.0;
            let overshoot = (open_k * std::f32::consts::PI).sin() * 0.10;
            (open_k + overshoot).max(0.02)
        };
        let flip_sy = if k > 0.5 && k < 1.0 {
            let open_k = (k - 0.5) * 2.0;
            1.0 + (open_k * std::f32::consts::PI).sin() * 0.09
        } else {
            1.0
        };
        transform.scale = Vec2::new(base_scale * flip_sx, base_scale * flip_sy);

        if k >= 0.5 && !reveal.opened[*i] {
            reveal.opened[*i] = true;
            for child in children {
                if let Ok(mut vis) = backs.get_mut(*child) {
                    *vis = Visibility::Hidden;
                }
                if let Ok(mut vis) = fronts.get_mut(*child) {
                    *vis = Visibility::Inherited;
                    commands.entity(*child).with_children(|face| {
                        card_face(face, &assets, &fonts, &screen.data, &p, single);
                    });
                }
            }
            // Короткий световой взрыв поверх карты в момент открытия.
            let burst_tex = if suspense {
                "fx/vfx/ult_burst.png"
            } else {
                "fx/glow.png"
            };
            let burst_size = if single { 290.0 } else { 154.0 };
            let off_x = if single { -38.0 } else { -29.0 };
            let off_y = if single { 12.0 } else { -4.0 };
            commands.entity(card_entity).with_child((
                CardFlipBurst {
                    elapsed: 0.0,
                    duration: if suspense { 0.44 } else { 0.28 },
                    max_scale: if suspense { 1.75 } else { 1.35 },
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(off_x),
                    top: px(off_y),
                    width: px(burst_size),
                    height: px(burst_size),
                    ..default()
                },
                ImageNode::new(assets.load(burst_tex)).with_color(p.accent().with_alpha(0.95)),
                UiTransform {
                    scale: Vec2::splat(0.35),
                    ..default()
                },
                Pickable::IGNORE,
            ));

            sfx.write(Sfx(if suspense {
                "ssr"
            } else if p.copy() {
                "skill"
            } else {
                "flip"
            }));
            if suspense {
                ssr_opened = true;
            }
        }
    }

    for mut bg in &mut flash {
        bg.0 = if ssr_opened {
            Color::srgba(1.0, 0.95, 0.78, 0.88)
        } else {
            bg.0.with_alpha((bg.0.alpha() - time.delta_secs() / FLASH_TIME).max(0.0))
        };
    }
}

fn animate_card_bursts(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut CardFlipBurst, &mut UiTransform, &mut ImageNode)>,
) {
    let dt = time.delta_secs();
    for (e, mut b, mut tr, mut img) in &mut q {
        b.elapsed += dt;
        let k = (b.elapsed / b.duration).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - k).powi(3);
        tr.scale = Vec2::splat(0.35 + (b.max_scale - 0.35) * ease);
        tr.rotation = Rot2::radians(k * 0.7);
        img.color = img.color.with_alpha((1.0 - k).powi(2) * 0.95);
        if k >= 1.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Фигура героя на витрине (отдельно от лучей/колец).
type FigureQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut UiTransform, &'static mut ImageNode),
    (
        With<Figure>,
        Without<ShowRays>,
        Without<ShowRing>,
        Without<ShowBurst>,
        Without<ShowBeam>,
    ),
>;

/// Витрина: двойные лучи вращаются, ударная волна и сверхновая раскрываются, герой влетает с «дыханием».
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate_show(
    time: Res<Time>,
    reveal: Res<HireReveal>,
    mut rays: Query<(&ShowRays, &mut UiTransform), (Without<Figure>, Without<ShowRing>, Without<ShowBurst>, Without<ShowBeam>)>,
    mut beam: Query<&mut ImageNode, (With<ShowBeam>, Without<Figure>, Without<ShowRing>, Without<ShowBurst>)>,
    mut ring: Query<(&mut UiTransform, &mut ImageNode), (With<ShowRing>, Without<Figure>, Without<ShowRays>, Without<ShowBurst>, Without<ShowBeam>)>,
    mut burst: Query<(&mut UiTransform, &mut ImageNode), (With<ShowBurst>, Without<Figure>, Without<ShowRays>, Without<ShowRing>, Without<ShowBeam>)>,
    mut figure: FigureQuery,
    mut flash: Query<&mut BackgroundColor, With<Flash>>,
    mut played: Local<Option<usize>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Phase::Show(n) = reveal.phase else {
        *played = None;
        return;
    };
    if !reveal.active() {
        return;
    }
    let p = &reveal.list[reveal.shows[n]];
    if *played != Some(n) {
        *played = Some(n);
        sfx.write(Sfx(if p.is_ur() || p.new || p.star {
            "ssr"
        } else {
            "levelup"
        }));
        for mut bg in &mut flash {
            bg.0 = if p.is_ur() {
                Color::srgba(1.0, 0.84, 0.76, 0.96)
            } else if p.new || p.star {
                Color::srgba(1.0, 0.96, 0.82, 0.96)
            } else {
                Color::srgba(0.92, 0.94, 1.0, 0.65)
            };
        }
    }
    let t = reveal.t;
    let now = time.elapsed_secs();

    for (ShowRays(dir), mut transform) in &mut rays {
        transform.rotation = Rot2::radians(now * RAYS_TURN * *dir * std::f32::consts::TAU);
        let breathe = 1.0 + 0.05 * (now * 2.2 + *dir).sin();
        transform.scale = Vec2::splat(breathe);
    }

    for mut img in &mut beam {
        let pulse = 0.36 + 0.16 * (now * 2.8).sin();
        img.color = img.color.with_alpha(pulse);
    }

    let ring_k = (t / 0.72).clamp(0.0, 1.0);
    let ring_ease = 1.0 - (1.0 - ring_k).powi(3);
    for (mut tr, mut img) in &mut ring {
        tr.scale = Vec2::splat(0.32 + 1.85 * ring_ease);
        tr.rotation = Rot2::radians(ring_k * 0.9);
        img.color = img.color.with_alpha((1.0 - ring_k).powi(2) * 0.95);
    }

    let burst_k = (t / 0.52).clamp(0.0, 1.0);
    let burst_ease = 1.0 - (1.0 - burst_k).powi(2);
    for (mut tr, mut img) in &mut burst {
        tr.scale = Vec2::splat(0.35 + 1.95 * burst_ease);
        tr.rotation = Rot2::radians(-burst_k * 0.6);
        img.color = img.color.with_alpha((1.0 - burst_k).powi(2) * 0.92);
    }

    let k = (t / RISE_TIME).min(1.0);
    let ease = 1.0 - (1.0 - k).powi(3);
    for (mut transform, mut image) in &mut figure {
        let bob = if k >= 1.0 {
            (now * 2.0).sin() * 3.2
        } else {
            0.0
        };
        let breath = if k >= 1.0 {
            1.0 + (now * 2.0).cos() * 0.012
        } else {
            1.24 - 0.24 * ease
        };
        transform.translation = Val2::px(0.0, RISE_PX * (1.0 - ease) + bob);
        transform.scale = Vec2::splat(breath);
        image.color = Color::WHITE.with_alpha(ease);
    }

    for mut bg in &mut flash {
        let a = bg.0.alpha();
        if a > 0.0 {
            bg.0 = bg.0.with_alpha((a - time.delta_secs() / FLASH_TIME).max(0.0));
        }
    }
}

fn animate_show_sparks(
    time: Res<Time>,
    mut q: Query<(&ShowSpark, &mut Node, &mut ImageNode)>,
) {
    let t = time.elapsed_secs();
    for (sp, mut node, mut img) in &mut q {
        let cycle = (sp.base_y - t * sp.speed).rem_euclid(740.0);
        let y = 90.0 + cycle;
        let x = sp.base_x + (t * 1.4 + sp.phase).sin() * sp.sway;
        let fade_bottom = ((740.0 - cycle) / 90.0).clamp(0.0, 1.0);
        let fade_top = (cycle / 100.0).clamp(0.0, 1.0);
        let twinkle = 0.60 + 0.40 * (t * 4.2 + sp.phase).sin();
        node.left = px(x);
        node.top = px(y);
        img.color = img.color.with_alpha(sp.alpha * fade_bottom * fade_top * twinkle);
    }
}
