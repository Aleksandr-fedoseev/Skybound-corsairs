//! Таверна: три уровня призыва героев сразу на одном экране — Матросский, Корсарский и Капитанский.
//!
//! У каждой карточки свой фон, эмблема, герой (на Корсарском и Капитанском), гарант и кнопки найма.
//! Точные шансы и список неоткрытых героев открываются по кнопке «i» в углу карточки.
//! Пока всё считается на клиенте; в релизе — сервер.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use battle_core::Rng;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::random_seed;
use crate::crew::{CrewData, Roster};
use crate::menu::{
    BRASS, GOLD, MUTED, PARCHMENT, Profile, Toast, bottom_nav, pressable, spawn_toast, text,
};
use crate::ship::{Ship, ShipData};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);
const SECONDS_PER_DAY: u64 = 86_400;
const DEFAULT_TIER: &str = "corsair";

/// Настройки Таверны: `data/tavern.json`.
#[derive(Resource, Deserialize)]
pub struct TavernData {
    pub tiers: Vec<SummonTier>,
}

/// Один уровень призыва в Таверне.
#[derive(Deserialize)]
pub struct SummonTier {
    pub id: String,
    pub name: String,
    pub title: String,
    pub subtitle: String,
    pub art: String,
    pub emblem: String,
    /// Идентификатор героя для витрины слева на карточке (`ui/full_<id>.png`), если есть.
    #[serde(default)]
    pub hero: Option<String>,
    /// Основная валюта: `"silver"` или `"doubloons"`.
    pub currency: String,
    /// Принимает ли вербовочные листы вместо основной валюты.
    #[serde(default)]
    pub uses_letters: bool,
    /// Доступен ли ежедневный бесплатный найм от отсека Таверны.
    #[serde(default)]
    pub free_daily: bool,
    pub single_price: u32,
    pub ten_price: u32,
    /// Шанс, что из призыва выйдет копия героя; иначе — ресурсы из `loot`.
    pub copy_chance: f32,
    /// Доля выпавших героев, которые оказываются ранга UR (0.0 — только SSR).
    #[serde(default)]
    pub ur_chance: f32,
    /// Гарантирует ли найм ×10 хотя бы одну копию героя.
    #[serde(default)]
    pub ten_guarantees_copy: bool,
    /// Доля копий, которые оказываются новым героем (пока есть кого найти).
    #[serde(default)]
    pub new_hero_chance: f32,
    /// Гарант: новый герой выпадает не позже этого найма подряд без нового (0 — без гаранта).
    #[serde(default)]
    pub new_hero_pity: u32,
    pub loot: Vec<Loot>,
}

/// Ресурсы из призыва и их вес среди остальных.
#[derive(Deserialize)]
pub struct Loot {
    pub weight: u32,
    #[serde(flatten)]
    pub bundle: crate::events::Bundle,
}

/// Цена найма: вербовочные листы (если уровень их принимает и их хватает), иначе основная валюта.
struct Price {
    kind: &'static str,
    n: u32,
    affordable: bool,
}

impl TavernData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/tavern.json"))
            .expect("data/tavern.json корректен")
    }

    pub fn tier(&self, id: &str) -> &SummonTier {
        self.tiers
            .iter()
            .find(|t| t.id == id)
            .or_else(|| self.tiers.iter().find(|t| t.id == DEFAULT_TIER))
            .unwrap_or(&self.tiers[0])
    }
}

impl SummonTier {
    /// Ресурсы по броску `roll` в [0, 1).
    pub fn loot_at(&self, roll: f32) -> crate::events::Bundle {
        let total: u32 = self.loot.iter().map(|l| l.weight).sum();
        let mut left = roll * total as f32;
        for l in &self.loot {
            if left < l.weight as f32 {
                return l.bundle;
            }
            left -= l.weight as f32;
        }
        self.loot.last().map(|l| l.bundle).unwrap_or_default()
    }

    pub fn can_find_new_hero(&self) -> bool {
        self.new_hero_pity > 0 || self.new_hero_chance > 0.0
    }

    pub fn can_pull_ur(&self) -> bool {
        self.ur_chance > 0.0
    }

    fn currency_kind(&self) -> &'static str {
        match self.currency.as_str() {
            "silver" => "silver",
            _ => "doubloons",
        }
    }

    fn price(&self, hire: Hire, profile: &Profile) -> Price {
        let (amount, letters) = match hire {
            Hire::Ten => (self.ten_price, 10),
            _ => (self.single_price, 1),
        };
        if self.uses_letters && profile.letters >= letters {
            return Price {
                kind: "letters",
                n: letters,
                affordable: true,
            };
        }
        let kind = self.currency_kind();
        let have = match kind {
            "silver" => profile.silver,
            _ => profile.doubloons,
        };
        Price {
            kind,
            n: amount,
            affordable: have >= amount,
        }
    }

    /// Новый ли герой на этой карте: гарант дошёл или выпала копия и бросок попал в долю новых.
    fn new_hero_due(&self, since_new: u32, copy: bool, roll: f32) -> bool {
        if !self.can_find_new_hero() {
            return false;
        }
        let pity_hit = self.new_hero_pity > 0 && since_new + 1 >= self.new_hero_pity;
        pity_hit || (copy && roll < self.new_hero_chance)
    }
}

/// Какой герой в копии: один из героев команды, все поровну (`pick` в [0, 1)). Годится и для
/// выбора нового героя из тех, кого ещё нет.
#[allow(dead_code)]
pub fn pull(pick: f32, owned: &[String]) -> String {
    let index = ((pick * owned.len() as f32) as usize).min(owned.len() - 1);
    owned[index].clone()
}

/// Герой недели (ротация по номеру недели): удваивает/утраивает свой шанс в Таверне.
pub fn weekly_featured(
    week: u64,
    heroes: &[game_data::HeroDef],
    start_team: &[String],
) -> Option<String> {
    let pool: Vec<&str> = heroes
        .iter()
        .filter(|h| !start_team.iter().any(|s| s == &h.id))
        .map(|h| h.id.as_str())
        .collect();
    if pool.is_empty() {
        return heroes.first().map(|h| h.id.clone());
    }
    Some(pool[(week as usize) % pool.len()].to_string())
}

/// Взвешенный выбор с учётом «Героя недели» (×3) и Вишлиста (×2.5).
pub fn weighted_pull(
    pick: f32,
    pool: &[String],
    featured: Option<&str>,
    wishlist: &[String],
) -> String {
    if pool.is_empty() {
        return String::new();
    }
    let weights: Vec<f32> = pool
        .iter()
        .map(|id| {
            let mut w = 1.0_f32;
            if featured == Some(id.as_str()) {
                w *= 3.0;
            }
            if wishlist.iter().any(|x| x == id) {
                w *= 2.5;
            }
            w
        })
        .collect();
    let total: f32 = weights.iter().sum();
    let mut left = pick.clamp(0.0, 0.99999) * total;
    for (id, w) in pool.iter().zip(weights) {
        if left < w {
            return id.clone();
        }
        left -= w;
    }
    pool.last().cloned().unwrap_or_default()
}

/// Выбор героя из пула с учётом ранга (UR / SSR) и доли `ur_chance` уровня призыва.
/// При `ur_chance <= 0.0` (Матросский) выбираются только SSR.
pub fn pick_hero_by_rank(
    rank_roll: f32,
    pick_roll: f32,
    pool: &[String],
    ur_chance: f32,
    data: &game_data::GameData,
    featured: Option<&str>,
    wishlist: &[String],
) -> String {
    if pool.is_empty() {
        return String::new();
    }
    let ur_pool: Vec<String> = pool
        .iter()
        .filter(|id| data.hero(id).is_some_and(|h| h.rank.is_ur()))
        .cloned()
        .collect();
    let ssr_pool: Vec<String> = pool
        .iter()
        .filter(|id| !data.hero(id).is_some_and(|h| h.rank.is_ur()))
        .cloned()
        .collect();
    let chosen: &[String] = if ur_chance <= 0.0 {
        if ssr_pool.is_empty() {
            pool
        } else {
            &ssr_pool
        }
    } else if !ur_pool.is_empty() && !ssr_pool.is_empty() {
        if rank_roll < ur_chance {
            &ur_pool
        } else {
            &ssr_pool
        }
    } else if !ur_pool.is_empty() {
        &ur_pool
    } else {
        &ssr_pool
    };
    weighted_pull(pick_roll, chosen, featured, wishlist)
}

fn format_pct(chance: f32) -> String {
    let pct = chance * 100.0;
    if pct > 0.0 && pct < 10.0 && (pct.round() - pct).abs() >= 0.05 {
        format!("{:.1}%", pct).replace('.', ",")
    } else {
        format!("{}%", pct.round() as u32)
    }
}

/// Максимум героев в Вишлисте Таверны.
pub const WISHLIST_MAX: usize = 3;

/// Состояние Таверны между заходами (гаранты и бесплатные наймы сохраняются в файл).
#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct TavernState {
    #[serde(skip, default = "fresh_rng")]
    rng: Rng,
    /// День (по UTC) и сколько бесплатных наймов в этот день уже взято.
    #[serde(default)]
    free_used: (u64, u32),
    /// Прежнее поле гаранта (для совместимости со старыми сохранениями → Корсарский уровень).
    #[serde(default)]
    pub since_new: u32,
    /// Наймов подряд без нового героя по каждому уровню призыва.
    #[serde(default)]
    pub pity: HashMap<String, u32>,
    /// Вишлист до 3 желаемых героев (повышенный вес выпадения ×2.5).
    #[serde(default)]
    pub wishlist: Vec<String>,
}

fn fresh_rng() -> Rng {
    Rng::new(random_seed())
}

impl Default for TavernState {
    fn default() -> Self {
        Self {
            rng: Rng::new(random_seed()),
            free_used: (0, 0),
            since_new: 0,
            pity: HashMap::new(),
            wishlist: Vec::new(),
        }
    }
}

fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / SECONDS_PER_DAY)
}

impl TavernState {
    /// Сколько бесплатных наймов осталось сегодня при лимите `per_day`.
    fn free_left(&self, per_day: u32) -> u32 {
        let (day, used) = self.free_used;
        if day == today() {
            per_day.saturating_sub(used)
        } else {
            per_day
        }
    }

    fn use_free(&mut self) {
        let day = today();
        let used = if self.free_used.0 == day {
            self.free_used.1
        } else {
            0
        };
        self.free_used = (day, used + 1);
    }

    fn since_new_for(&self, tier_id: &str) -> u32 {
        if let Some(&n) = self.pity.get(tier_id) {
            return n;
        }
        if tier_id == DEFAULT_TIER {
            self.since_new
        } else {
            0
        }
    }

    fn set_since_new(&mut self, tier_id: &str, value: u32) {
        self.pity.insert(tier_id.to_string(), value);
        if tier_id == DEFAULT_TIER {
            self.since_new = value;
        }
    }
}

/// Палитра рамки, свечения и заголовка каждой карточки призыва.
struct TierTheme {
    border: Color,
    glow: Color,
    title: Color,
    pill_bg: Color,
    pill_border: Color,
    btn_look: Look,
}

fn theme_of(tier: &SummonTier) -> TierTheme {
    match tier.id.as_str() {
        "sailor" => TierTheme {
            border: Color::srgb(0.68, 0.50, 0.34),
            glow: Color::srgba(0.10, 0.08, 0.06, 0.50),
            title: Color::srgb(0.98, 0.94, 0.86),
            pill_bg: Color::srgba(0.10, 0.14, 0.20, 0.78),
            pill_border: Color::srgba(0.68, 0.54, 0.38, 0.65),
            btn_look: Look::Sailor,
        },
        "captain" => TierTheme {
            border: Color::srgb(0.96, 0.82, 0.36),
            glow: Color::srgba(0.42, 0.86, 1.0, 0.45),
            title: Color::srgb(1.0, 0.94, 0.72),
            pill_bg: Color::srgba(0.08, 0.16, 0.30, 0.82),
            pill_border: Color::srgba(0.48, 0.88, 1.0, 0.72),
            btn_look: Look::Captain,
        },
        _ => TierTheme {
            border: Color::srgb(0.86, 0.68, 0.30),
            glow: Color::srgba(0.95, 0.72, 0.24, 0.30),
            title: Color::srgb(1.0, 0.91, 0.64),
            pill_bg: Color::srgba(0.08, 0.12, 0.22, 0.82),
            pill_border: Color::srgba(0.86, 0.68, 0.30, 0.65),
            btn_look: Look::Go,
        },
    }
}

#[derive(Resource, Default)]
pub(crate) struct TavernDirty {
    dirty: bool,
    entrance: bool,
}

#[derive(Component)]
struct TavernRoot;

/// Лёгкое «дыхание» и въезд фигуры героя на карточке Таверны.
#[derive(Component)]
struct TavernHeroBreath {
    elapsed: f32,
    delay: f32,
    phase: f32,
}

/// Тёплые золотые искры-фонарики, плывущие в воздухе Таверны.
#[derive(Component)]
struct TavernMote {
    base_x: f32,
    base_y: f32,
    speed: f32,
    sway: f32,
    phase: f32,
    alpha: f32,
}

#[derive(Component)]
struct OddsOverlay;

#[derive(Component)]
struct WishlistOverlay;

#[derive(Clone, Copy, PartialEq)]
enum Hire {
    Free,
    Single,
    Ten,
}

#[derive(Clone)]
pub(crate) struct HireAction {
    tier_id: String,
    kind: Hire,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(TavernData::bundled())
        .init_resource::<TavernState>()
        .init_resource::<TavernDirty>()
        .add_systems(OnEnter(Screen::Tavern), spawn_tavern)
        .add_systems(
            Update,
            (rebuild_tavern, animate_tavern_scene).run_if(in_state(Screen::Tavern)),
        );
}

/// Вход в Таверну — экран собирает `rebuild_tavern` с плавным каскадом открытия.
fn spawn_tavern(mut dirty: ResMut<TavernDirty>, mut commands: Commands) {
    dirty.dirty = true;
    dirty.entrance = true;
    if std::env::var("SKYBOUND_WISHLIST").is_ok() {
        commands.run_system_cached(show_wishlist);
    }
}

fn animate_tavern_scene(
    time: Res<Time>,
    mut heroes: Query<(&mut TavernHeroBreath, &mut UiTransform)>,
    mut motes: Query<(&TavernMote, &mut Node, &mut ImageNode)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut breath, mut tr) in &mut heroes {
        breath.elapsed += dt;
        let intro = ((breath.elapsed - breath.delay) / 0.42).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - intro).powi(3);
        let slide_x = -24.0 * (1.0 - ease);
        let bob = (t * 1.85 + breath.phase).sin() * 2.6 * ease;
        let scale = 0.94 + 0.06 * ease + (t * 1.85 + breath.phase).cos() * 0.012 * ease;
        tr.translation = Val2::px(slide_x, bob);
        tr.scale = Vec2::splat(scale);
    }
    for (m, mut node, mut img) in &mut motes {
        let cycle = (m.base_y - t * m.speed).rem_euclid(760.0);
        let y = 110.0 + cycle;
        let x = m.base_x + (t * 1.15 + m.phase).sin() * m.sway;
        // Плавное появление снизу и затухание сверху.
        let fade_bottom = ((760.0 - cycle) / 90.0).clamp(0.0, 1.0);
        let fade_top = (cycle / 110.0).clamp(0.0, 1.0);
        let twinkle = 0.65 + 0.35 * (t * 3.1 + m.phase * 2.0).sin();
        node.left = px(x);
        node.top = px(y);
        img.color = img.color.with_alpha(m.alpha * fade_bottom * fade_top * twinkle);
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_tavern(
    mut commands: Commands,
    mut dirty: ResMut<TavernDirty>,
    roots: Query<Entity, With<TavernRoot>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    cfg: Res<TavernData>,
    state: Res<TavernState>,
    ship: Res<Ship>,
    ship_data: Res<ShipData>,
    profile: Res<Profile>,
    team: (Res<Roster>, Res<crate::battle_screen::BattleScreen>),
) {
    if !dirty.dirty {
        return;
    }
    let entrance = dirty.entrance;
    dirty.dirty = false;
    dirty.entrance = false;
    for root in &roots {
        commands.entity(root).despawn();
    }
    let (roster, screen) = team;
    let fresh: Vec<String> = screen
        .data
        .heroes
        .iter()
        .filter(|h| !roster.owns(&h.id))
        .map(|h| h.id.clone())
        .collect();
    let featured = weekly_featured(crate::events::week(), &screen.data.heroes, &screen.crew.start_team);
    let featured_info = featured
        .as_deref()
        .and_then(|id| screen.data.hero(id))
        .map(|h| (h.id.as_str(), h.name.as_str(), h.rank));
    build(
        &mut commands,
        &assets,
        &fonts,
        &cfg,
        (&state, &fresh),
        featured_info,
        ship.free_hires(&ship_data),
        &profile,
        entrance,
    );
}

#[allow(clippy::too_many_arguments)]
fn build(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    cfg: &TavernData,
    (state, fresh): (&TavernState, &[String]),
    featured: Option<(&str, &str, game_data::HeroRank)>,
    free_per_day: u32,
    profile: &Profile,
    entrance: bool,
) {
    let free_left = state.free_left(free_per_day);
    commands
        .spawn((
            TavernRoot,
            DespawnOnExit(Screen::Tavern),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|root| {
            // Тёплые живые огни-искры в воздухе Таверны.
            for i in 0..12 {
                let f = i as f32;
                let size = 14.0 + (i % 4) as f32 * 7.0;
                let color = if i % 3 == 0 {
                    style::GLASS_CYAN
                } else {
                    GOLD
                };
                root.spawn((
                    TavernMote {
                        base_x: 24.0 + ((i * 73) % 492) as f32,
                        base_y: ((i * 119) % 760) as f32,
                        speed: 18.0 + (i % 5) as f32 * 7.0,
                        sway: 10.0 + (i % 3) as f32 * 8.0,
                        phase: f * 0.9,
                        alpha: 0.38 + (i % 3) as f32 * 0.14,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(24.0 + ((i * 73) % 492) as f32),
                        top: px(110.0 + ((i * 119) % 760) as f32),
                        width: px(size),
                        height: px(size),
                        ..default()
                    },
                    ImageNode::new(assets.load("fx/glow.png")).with_color(color.with_alpha(0.4)),
                    Pickable::IGNORE,
                ));
            }

            style::top_bar(
                root,
                assets,
                fonts,
                &[
                    ("letters", profile.letters),
                    ("doubloons", profile.doubloons),
                    ("silver", profile.silver),
                ],
            );
            style::title(root, fonts, "Таверна", 52.0);
            crate::help::corner(root, fonts, "tavern", 58.0, 12.0);

            // Два скульптурных виджета под заголовком: карточка «Герой недели ×3» и кнопка «Вишлист».
            let mut strip_ent = root.spawn(Node {
                position_type: PositionType::Absolute,
                top: px(106),
                left: px(12),
                right: px(12),
                height: px(46),
                column_gap: px(8),
                align_items: AlignItems::Stretch,
                ..default()
            });
            if entrance {
                strip_ent.insert(style::UiPopIn::staggered(0.0, 0.0, -14.0, 0.96, 0.24));
            }
            strip_ent.with_children(|strip| {
                // Левый виджет: акцентная витрина героя недели с портретом и плашкой ×3.
                if let Some((fid, fname, frank)) = featured {
                    let accent = if frank.is_ur() {
                        style::RANK_UR_BORDER
                    } else {
                        GOLD
                    };
                    strip
                        .spawn((
                            Node {
                                flex_grow: 1.55,
                                flex_basis: px(0),
                                padding: UiRect::new(px(6), px(10), px(4), px(4)),
                                column_gap: px(9),
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(13)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundGradient(vec![
                                LinearGradient::to_right(vec![
                                    ColorStop::new(Color::srgba(0.22, 0.16, 0.08, 0.92), percent(0)),
                                    ColorStop::new(Color::srgba(0.08, 0.13, 0.24, 0.92), percent(52)),
                                    ColorStop::new(Color::srgba(0.06, 0.10, 0.20, 0.92), percent(100)),
                                ])
                                .into(),
                            ]),
                            BorderColor::all(accent.with_alpha(0.88)),
                            BoxShadow::new(
                                accent.with_alpha(0.24),
                                px(0),
                                px(3),
                                px(0),
                                px(9),
                            ),
                        ))
                        .with_children(|feat| {
                            // Поясной мини-портрет героя в золотой оправе.
                            feat.spawn((
                                Node {
                                    width: px(36),
                                    height: px(36),
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(9)),
                                    overflow: Overflow::clip(),
                                    flex_shrink: 0.0,
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::FlexStart,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.05, 0.09, 0.18, 0.95)),
                                BorderColor::all(accent),
                                Pickable::IGNORE,
                            ))
                            .with_child((
                                Node {
                                    height: px(74),
                                    width: Val::Auto,
                                    margin: UiRect::top(px(-2)),
                                    ..default()
                                },
                                ImageNode::new(assets.load(format!("ui/full_{fid}.png"))),
                                Pickable::IGNORE,
                            ));

                            // Подпись + имя героя в две аккуратные строки.
                            feat.spawn(Node {
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                row_gap: px(0),
                                ..default()
                            })
                            .with_children(|txt| {
                                txt.spawn(text(
                                    fonts,
                                    "ГЕРОЙ НЕДЕЛИ",
                                    true,
                                    9.5,
                                    style::TEXT_DIM,
                                ));
                                txt.spawn(Node {
                                    column_gap: px(5),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|name_row| {
                                    name_row.spawn(style::heading(fonts, fname, 15.0, BRIGHT));
                                    style::rank_badge(name_row, fonts, frank, 8.5);
                                });
                            });

                            // Яркая золотая фишка «×3».
                            feat.spawn((
                                Node {
                                    height: px(26),
                                    padding: UiRect::horizontal(px(9)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(9)),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.84, 0.56, 0.12, 0.94)),
                                BorderColor::all(Color::srgb(1.0, 0.88, 0.48)),
                                Pickable::IGNORE,
                            ))
                            .with_child(style::heading(fonts, "×3", 14.0, Color::WHITE));
                        });
                }

                // Правый виджет: интерактивная кнопка Вишлиста со звездой и точками слотов.
                let filled = state.wishlist.len();
                let mut wish = strip.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        padding: UiRect::horizontal(px(10)),
                        column_gap: px(7),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(13)),
                        ..default()
                    },
                    BackgroundGradient(vec![
                        LinearGradient::to_bottom(vec![
                            ColorStop::new(Color::srgba(0.11, 0.17, 0.30, 0.94), percent(0)),
                            ColorStop::new(Color::srgba(0.06, 0.10, 0.20, 0.94), percent(100)),
                        ])
                        .into(),
                    ]),
                    BorderColor::all(if filled > 0 {
                        GOLD
                    } else {
                        style::GLASS_BORDER
                    }),
                    BoxShadow::new(
                        Color::srgba(0.0, 0.0, 0.0, 0.36),
                        px(0),
                        px(3),
                        px(0),
                        px(8),
                    ),
                ));
                wish.with_children(|w| {
                    w.spawn((
                        Node {
                            width: px(22),
                            height: px(22),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        ImageNode::new(assets.load("ui/star.png")),
                        Pickable::IGNORE,
                    ));
                    w.spawn(Node {
                        column_gap: px(5),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|slots| {
                        for i in 0..WISHLIST_MAX {
                            if let Some(hero_id) = state.wishlist.get(i) {
                                slots.spawn(style::medallion(assets, hero_id, 28.0, false));
                            } else {
                                slots.spawn((
                                    Node {
                                        width: px(26),
                                        height: px(26),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(px(1.5)),
                                        border_radius: BorderRadius::MAX,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.10, 0.14, 0.24, 0.88)),
                                    BorderColor::all(style::GLASS_BORDER_SOFT),
                                    Pickable::IGNORE,
                                ))
                                .with_child(style::heading(fonts, "+", 14.0, style::TEXT_DIM));
                            }
                        }
                        slots.spawn(style::heading(
                            fonts,
                            format!("{filled}/{WISHLIST_MAX}"),
                            12.5,
                            if filled > 0 { GOLD } else { style::TEXT_DIM },
                        ));
                    });
                });
                pressable(&mut wish);
                style::hover_lift(&mut wish);
                wish.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(show_wishlist);
                });
            });

            // Три горизонтальные карточки уровней призыва с каскадным открытием.
            let tops = [160.0_f32, 396.0, 634.0];
            let heights = [220.0_f32, 224.0, 224.0];
            for (i, tier) in cfg.tiers.iter().enumerate() {
                let top = tops.get(i).copied().unwrap_or(118.0 + i as f32 * 248.0);
                let height = heights.get(i).copied().unwrap_or(230.0);
                tier_card(
                    root,
                    assets,
                    fonts,
                    tier,
                    fresh,
                    state.since_new_for(&tier.id),
                    free_left,
                    profile,
                    top,
                    height,
                    i,
                    entrance,
                );
            }

            bottom_nav(root, assets, fonts, Screen::Tavern);
            spawn_toast(root, fonts);
        });
}

/// Горизонтальная карточка одного уровня призыва (вариант D).
#[allow(clippy::too_many_arguments)]
fn tier_card(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tier: &SummonTier,
    fresh: &[String],
    since_new: u32,
    free_left: u32,
    profile: &Profile,
    top: f32,
    height: f32,
    index: usize,
    entrance: bool,
) {
    let theme = theme_of(tier);
    let delay = 0.04 + index as f32 * 0.085;
    // Внешний контейнер без обрезки сверху, чтобы фигура героя слегка выступала над рамкой.
    let mut outer = root.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(top),
        left: px(12),
        right: px(12),
        height: px(height),
        ..default()
    });
    if entrance {
        outer.insert(style::UiPopIn::staggered(delay, 30.0, 12.0, 0.94, 0.34));
    }
    outer.with_children(|card| {
        // Рамка и фон карточки.
        card.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                right: px(0),
                bottom: px(0),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(16)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.08, 0.11, 0.17)),
            BorderColor::all(theme.border),
            BoxShadow::new(theme.glow, px(0), px(5), px(1), px(12)),
        ))
        .with_children(|bg| {
            bg.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ImageNode::new(assets.load(&tier.art)),
                Pickable::IGNORE,
            ));
            // Мягкое затемнение для читаемости заголовков и кнопок поверх фона.
            bg.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    border_radius: BorderRadius::all(px(13)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.06, 0.11, 0.28)),
                Pickable::IGNORE,
            ));
            // Живой мерцающий ореол за главным акцентом на Корсарском и Капитанском баннерах.
            if tier.hero.is_some() {
                let aura_color = if tier.id == "captain" {
                    style::GLASS_CYAN.with_alpha(0.32)
                } else {
                    GOLD.with_alpha(0.28)
                };
                bg.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(-24),
                        top: px(-24),
                        width: px(260),
                        height: px(260),
                        ..default()
                    },
                    ImageNode::new(assets.load("fx/glow.png")).with_color(aura_color),
                    style::UiGlowPulse::new(index as f32 * 1.4),
                    Pickable::IGNORE,
                ));
            }
        });

        // Герой слева (если задан): плавно въезжает и живо «дышит» в кадре.
        if let Some(hero_id) = &tier.hero {
            let (pop_top, box_left, box_w, img_left, img_w, img_h) = match hero_id.as_str() {
                "zara" => (-10.0, 2.0, 212.0, -4.0, 212.0, 414.0),
                "ren" => (-10.0, 2.0, 212.0, -34.0, 280.0, 376.0),
                _ => (-10.0, 2.0, 212.0, -10.0, 224.0, 390.0),
            };
            card.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(box_left),
                    top: px(pop_top),
                    bottom: px(3),
                    width: px(box_w),
                    overflow: Overflow::clip(),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|clip| {
                clip.spawn((
                    TavernHeroBreath {
                        elapsed: if entrance { 0.0 } else { 1.0 },
                        delay: delay + 0.08,
                        phase: index as f32 * 1.7,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(img_left),
                        top: px(0),
                        width: px(img_w),
                        height: px(img_h),
                        ..default()
                    },
                    ImageNode::new(assets.load(format!("ui/full_{hero_id}.png"))),
                    UiTransform::default(),
                    Pickable::IGNORE,
                ));
            });
        }

        // Содержимое карточки: матросская (эмблема слева, кнопки справа) или геройская (герой слева, всё справа).
        if tier.hero.is_none() {
            sailor_layout(card, assets, fonts, tier, &theme, free_left, profile);
        } else {
            hero_tier_layout(card, assets, fonts, tier, &theme, fresh, since_new, profile);
        }

        // Кнопка «i» в правом верхнем углу карточки — открывает шансы и пул новых героев.
        info_button(card, fonts, &tier.id, theme.border);
    });
}

/// Раскладка Матросской карточки: крупная эмблема и название слева, «Бесплатно» и ×1/×10 справа.
#[allow(clippy::too_many_arguments)]
fn sailor_layout(
    card: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tier: &SummonTier,
    theme: &TierTheme,
    free_left: u32,
    profile: &Profile,
) {
    card.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(0),
        left: px(0),
        right: px(0),
        bottom: px(0),
        padding: UiRect::new(px(16), px(14), px(14), px(14)),
        column_gap: px(12),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        // Левая колонка: эмблема-компас, название и подзаголовок.
        row.spawn(Node {
            width: px(210),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(5),
            ..default()
        })
        .with_children(|left| {
            left.spawn((
                Node {
                    width: px(78),
                    height: px(78),
                    ..default()
                },
                ImageNode::new(assets.load(&tier.emblem)),
                style::UiFloat::new(0.4, 3.0),
                Pickable::IGNORE,
            ));
            left.spawn(style::heading(
                fonts,
                tier.name.to_uppercase(),
                22.0,
                theme.title,
            ));
            left.spawn(text(fonts, tier.subtitle.clone(), false, 13.0, PARCHMENT));
        });

        // Правая колонка: бесплатный найм сверху + пара кнопок ×1 / ×10 за серебро снизу.
        row.spawn(Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            height: percent(100),
            padding: UiRect::top(px(24)),
            row_gap: px(6),
            ..default()
        })
        .with_children(|right| {
            let free = free_left > 0;
            let free_label = if free {
                if free_left > 1 {
                    format!("Бесплатно · {free_left}")
                } else {
                    "Бесплатно".to_string()
                }
            } else {
                "Бесплатно — завтра".to_string()
            };
            right.spawn(Node::default()).with_children(|r| {
                compact_hire_button(
                    r,
                    assets,
                    fonts,
                    HireAction {
                        tier_id: tier.id.clone(),
                        kind: Hire::Free,
                    },
                    &free_label,
                    None,
                    if free { Look::Go } else { Look::Off },
                    46.0,
                );
            });
            right
                .spawn(Node {
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|r| {
                    for (kind, label) in [(Hire::Single, "×1"), (Hire::Ten, "×10")] {
                        compact_hire_button(
                            r,
                            assets,
                            fonts,
                            HireAction {
                                tier_id: tier.id.clone(),
                                kind,
                            },
                            label,
                            Some(tier.price(kind, profile)),
                            theme.btn_look,
                            60.0,
                        );
                    }
                });
        });
    });
}

/// Раскладка Корсарской и Капитанской карточек: герой слева, эмблема + название + гарант + ×1/×10 справа.
#[allow(clippy::too_many_arguments)]
fn hero_tier_layout(
    card: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tier: &SummonTier,
    theme: &TierTheme,
    fresh: &[String],
    since_new: u32,
    profile: &Profile,
) {
    card.spawn(Node {
        position_type: PositionType::Absolute,
        top: px(0),
        left: px(198),
        right: px(0),
        bottom: px(0),
        padding: UiRect::new(px(6), px(14), px(16), px(14)),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|col| {
        // Верх: эмблема + название уровня (оставляем место справа под кнопку «i»).
        col.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            padding: UiRect::right(px(34)),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Node {
                    width: px(46),
                    height: px(46),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(assets.load(&tier.emblem)),
                style::UiFloat::new(if tier.id == "captain" { 2.1 } else { 1.1 }, 2.2),
                Pickable::IGNORE,
            ));
            hdr.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(1),
                ..default()
            })
            .with_children(|t| {
                t.spawn(style::heading(
                    fonts,
                    tier.name.to_uppercase(),
                    22.0,
                    theme.title,
                ));
                let pct = (tier.copy_chance * 100.0).round() as u32;
                let sub = if tier.can_pull_ur() {
                    format!(
                        "Шанс героя: {pct}%\nUR: {}, гарант на ×10",
                        format_pct(tier.copy_chance * tier.ur_chance)
                    )
                } else {
                    format!("Шанс героя: {pct}%\nГарант на ×10")
                };
                t.spawn(text(fonts, sub, false, 12.0, PARCHMENT));
            });
        });

        // Середина: компактная тёмная плашка гаранта (как на референсе D).
        col.spawn((
            Node {
                height: px(32),
                padding: UiRect::horizontal(px(12)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: px(8),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(theme.pill_bg),
            BorderColor::all(theme.pill_border),
        ))
        .with_children(|pill| {
            if !fresh.is_empty() && tier.new_hero_pity > 0 {
                let left = tier.new_hero_pity.saturating_sub(since_new);
                pill.spawn(style::heading(
                    fonts,
                    format!("До гаранта: {left}"),
                    15.0,
                    BRIGHT,
                ));
            } else {
                pill.spawn(style::heading(
                    fonts,
                    "Все герои на борту — усиление",
                    14.0,
                    BRIGHT,
                ));
            }
        });

        // Низ: кнопки ×1 и ×10.
        col.spawn(Node {
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            for (kind, label) in [(Hire::Single, "×1"), (Hire::Ten, "×10")] {
                compact_hire_button(
                    row,
                    assets,
                    fonts,
                    HireAction {
                        tier_id: tier.id.clone(),
                        kind,
                    },
                    label,
                    Some(tier.price(kind, profile)),
                    theme.btn_look,
                    62.0,
                );
            }
        });
    });
}

/// Круглая кнопка «i» в правом верхнем углу карточки.
fn info_button(card: &mut ChildSpawnerCommands, fonts: &Fonts, tier_id: &str, border: Color) {
    let tier_id = tier_id.to_string();
    let mut info = card.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            right: px(10),
            width: px(30),
            height: px(30),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(0.12, 0.09, 0.06, 0.88)),
        BorderColor::all(border),
    ));
    info.with_child(style::heading(fonts, "i", 16.0, BRIGHT));
    pressable(&mut info);
    info.observe(
        move |_: On<PointerClick>,
              mut commands: Commands,
              assets: Res<AssetServer>,
              fonts: Res<Fonts>,
              cfg: Res<TavernData>,
              state: Res<TavernState>,
              roster: Res<Roster>,
              screen: Res<crate::battle_screen::BattleScreen>| {
            let t = cfg.tier(&tier_id);
            let fresh: Vec<String> = screen
                .data
                .heroes
                .iter()
                .filter(|h| !roster.owns(&h.id))
                .map(|h| h.id.clone())
                .collect();
            open_odds(
                &mut commands,
                &assets,
                &fonts,
                t,
                !fresh.is_empty(),
                state.since_new_for(&t.id),
            );
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn compact_hire_button(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    action: HireAction,
    title: &str,
    price: Option<Price>,
    look: Look,
    height: f32,
) {
    let mut button = parent.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(height),
            padding: UiRect::axes(px(6), px(4)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(2),
            ..default()
        },
        Skin(look),
    ));
    button.with_children(|b| {
        let title_color = if look == Look::Off {
            style::TEXT_DIM
        } else {
            Color::WHITE
        };
        b.spawn(style::heading(
            fonts,
            title,
            if price.is_some() { 16.5 } else { 15.0 },
            title_color,
        ));
        if let Some(price) = &price {
            style::cost_capsule(
                b,
                assets,
                fonts,
                &[(price.kind, price.n)],
                12.5,
                if price.affordable {
                    BRIGHT
                } else {
                    style::COST_RED
                },
            );
        }
    });
    if look != Look::Off {
        pressable(&mut button);
        style::hover_lift(&mut button);
    }
    let btn_title = title.to_string();
    button.observe(
        move |_: On<PointerClick>,
              mut commands: Commands,
              cfg: Res<TavernData>,
              mut pending: ResMut<crate::confirm::PendingPurchase>| {
            if let Some(p) = &price
                && p.affordable
                && action.kind != Hire::Free
            {
                let tier = cfg.tier(&action.tier_id);
                pending.ask(crate::confirm::PurchasePrompt {
                    title: format!("{} · {}", tier.title, btn_title),
                    preview: crate::confirm::Preview::Icon(p.kind),
                    qty: Some(btn_title.clone()),
                    costs: vec![(p.kind, p.n)],
                    confirm_label: "Нанять",
                    action: crate::confirm::PurchaseAction::TavernHire(action.clone()),
                });
            } else {
                commands.run_system_cached_with(hire_heroes, action.clone());
            }
        },
    );
}

/// Всплывающее окно с точными шансами выбранного уровня (открывается по «i»).
fn open_odds(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    tier: &SummonTier,
    has_fresh: bool,
    since_new: u32,
) {
    let total: u32 = tier.loot.iter().map(|l| l.weight).sum::<u32>().max(1);
    let rest = (1.0 - tier.copy_chance).max(0.0);

    let mut overlay = commands.spawn((
        OddsOverlay,
        DespawnOnExit(Screen::Tavern),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.58)),
        GlobalZIndex(40),
    ));
    overlay.with_children(|o| {
        o.spawn((
            Node {
                width: px(460),
                padding: UiRect::new(px(20), px(20), px(16), px(16)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            Skin(Look::Tile),
            style::UiPopIn::modal(),
            BoxShadow::new(
                Color::srgba(0.0, 0.0, 0.0, 0.65),
                px(0),
                px(6),
                px(0),
                px(14),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    justify_content: JustifyContent::Center,
                    margin: UiRect::bottom(px(6)),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            height: px(44),
                            padding: UiRect::horizontal(px(24)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Skin(Look::Plank),
                    ))
                    .with_child(style::heading(
                        fonts,
                        format!("Шансы · {}", tier.name),
                        20.0,
                        BRIGHT,
                    ));
                });

            let add_row = |panel: &mut ChildSpawnerCommands,
                           path: String,
                           label: String,
                           chance: f32| {
                panel
                    .spawn(Node {
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|r| {
                        r.spawn((
                            Node {
                                width: px(28),
                                height: px(28),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            ImageNode::new(assets.load(path)),
                        ));
                        r.spawn((
                            Node {
                                flex_grow: 1.0,
                                ..default()
                            },
                            style::heading(fonts, label, 16.0, PARCHMENT),
                        ));
                        r.spawn(style::heading(
                            fonts,
                            format_pct(chance),
                            16.0,
                            BRIGHT,
                        ));
                    });
            };

            if tier.can_pull_ur() {
                // Отдельные строки для UR и SSR героев.
                panel
                    .spawn(Node {
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|r| {
                        style::rank_badge(r, fonts, game_data::HeroRank::Ur, 11.5);
                        r.spawn((
                            Node {
                                flex_grow: 1.0,
                                ..default()
                            },
                            style::heading(fonts, "UR-герой", 16.0, style::RANK_UR_BORDER),
                        ));
                        r.spawn(style::heading(
                            fonts,
                            format_pct(tier.copy_chance * tier.ur_chance),
                            16.0,
                            style::RANK_UR_BORDER,
                        ));
                    });
                panel
                    .spawn(Node {
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|r| {
                        style::rank_badge(r, fonts, game_data::HeroRank::Ssr, 11.0);
                        r.spawn((
                            Node {
                                flex_grow: 1.0,
                                ..default()
                            },
                            style::heading(fonts, "SSR-герой", 16.0, PARCHMENT),
                        ));
                        r.spawn(style::heading(
                            fonts,
                            format_pct(tier.copy_chance * (1.0 - tier.ur_chance)),
                            16.0,
                            BRIGHT,
                        ));
                    });
            } else {
                add_row(
                    panel,
                    "ui/star.png".into(),
                    "SSR-герой (без UR)".into(),
                    tier.copy_chance,
                );
            }

            if tier.can_find_new_hero() && has_fresh && tier.new_hero_pity > 0 {
                let left = tier.new_hero_pity.saturating_sub(since_new);
                panel.spawn(text(
                    fonts,
                    format!(
                        "Гарант нового героя: не позже {} наймов (осталось {left})",
                        tier.new_hero_pity
                    ),
                    false,
                    13.0,
                    GOLD,
                ));
            }
            for l in &tier.loot {
                if let Some((kind, n)) = l.bundle.main() {
                    add_row(
                        panel,
                        format!("ui/icon_{kind}.png"),
                        format!("{} {n}", resource_name(kind)),
                        rest * l.weight as f32 / total as f32,
                    );
                }
            }
            if tier.ten_guarantees_copy {
                panel.spawn((
                    Node {
                        margin: UiRect::top(px(4)),
                        padding: UiRect::top(px(6)),
                        border: UiRect::top(px(1)),
                        ..default()
                    },
                    BorderColor::all(BRASS.with_alpha(0.45)),
                    text(
                        fonts,
                        "При найме ×10 гарантирован минимум 1 герой.",
                        false,
                        13.0,
                        BRIGHT,
                    ),
                ));
            }
            panel.spawn((
                Node {
                    align_self: AlignSelf::Center,
                    margin: UiRect::top(px(6)),
                    ..default()
                },
                text(fonts, "нажмите, чтобы закрыть", false, 12.0, MUTED),
            ));
        });
    });
    overlay.observe(
        |_: On<PointerClick>,
         mut commands: Commands,
         overlays: Query<Entity, With<OddsOverlay>>| {
            for o in &overlays {
                commands.entity(o).despawn();
            }
        },
    );
}

fn resource_name(kind: &str) -> &'static str {
    match kind {
        "journals" => "Судовые журналы",
        "silver" => "Серебро",
        "charts" => "Лоция",
        "details" => "Детали",
        "supplies" => "Припасы",
        "planks" => "Доски",
        "ether" => "Эфир",
        "doubloons" => "Дублоны",
        _ => "Ресурсы",
    }
}

/// Нанять: проверить цену, вытянуть героев/добычу по выбранному уровню, показать карточки.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hire_heroes(
    In(action): In<HireAction>,
    cfg: Res<TavernData>,
    crew: Res<CrewData>,
    mut state: ResMut<TavernState>,
    ship: Res<Ship>,
    ship_data: Res<ShipData>,
    mut profile: ResMut<Profile>,
    mut roster: ResMut<Roster>,
    mut reveal: ResMut<crate::hire_reveal::HireReveal>,
    mut toast: ResMut<Toast>,
    mut dirty: ResMut<TavernDirty>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut deeds: MessageWriter<crate::contracts::Deed>,
) {
    let tier = cfg.tier(&action.tier_id);
    let tier_id = tier.id.clone();
    let count = match action.kind {
        Hire::Free => {
            if !tier.free_daily {
                return;
            }
            if state.free_left(ship.free_hires(&ship_data)) == 0 {
                toast.show("Бесплатные наймы на сегодня кончились — заходите завтра");
                return;
            }
            state.use_free();
            1
        }
        Hire::Single | Hire::Ten => {
            let price = tier.price(action.kind, &profile);
            if !price.affordable {
                match price.kind {
                    "silver" => toast.show(&format!(
                        "Не хватает серебра: нужно {}. Серебро дают бои и конвои",
                        price.n
                    )),
                    _ => toast.show(&format!(
                        "Не хватает дублонов: нужно {}. Дублоны дают первые прохождения этапов",
                        price.n
                    )),
                }
                return;
            }
            match price.kind {
                "letters" => profile.letters -= price.n,
                "silver" => profile.silver -= price.n,
                _ => profile.doubloons -= price.n,
            }
            if action.kind == Hire::Ten { 10 } else { 1 }
        }
    };
    deeds.write(crate::contracts::Deed("hire"));
    let mut owned = roster.owned();
    let mut fresh: Vec<String> = screen
        .data
        .heroes
        .iter()
        .filter(|h| !roster.owns(&h.id))
        .map(|h| h.id.clone())
        .collect();
    let featured = weekly_featured(crate::events::week(), &screen.data.heroes, &crew.start_team);
    let wishlist = state.wishlist.clone();
    let state = &mut *state;
    let mut copies = (0..count)
        .map(|_| state.rng.next_f32() < tier.copy_chance)
        .collect::<Vec<_>>();
    if count == 10 && tier.ten_guarantees_copy && !copies.contains(&true) {
        copies[9] = true;
    }
    let mut since_new = state.since_new_for(&tier_id);
    let list = copies
        .into_iter()
        .map(|copy| {
            let roll = state.rng.next_f32();
            let new = !fresh.is_empty() && tier.new_hero_due(since_new, copy, roll);
            if new {
                let rank_roll = state.rng.next_f32();
                let pick_roll = state.rng.next_f32();
                let id = pick_hero_by_rank(
                    rank_roll,
                    pick_roll,
                    &fresh,
                    tier.ur_chance,
                    &screen.data,
                    featured.as_deref(),
                    &wishlist,
                );
                let rank = screen.data.hero(&id).map(|h| h.rank);
                fresh.retain(|f| *f != id);
                owned.push(id.clone());
                roster.recruit(&id);
                since_new = 0;
                return crate::hire_reveal::Pulled {
                    id,
                    rank,
                    star: true,
                    new: true,
                    loot: None,
                };
            }
            if tier.can_find_new_hero() && !fresh.is_empty() {
                since_new += 1;
            }
            if copy {
                let rank_roll = state.rng.next_f32();
                let pick_roll = state.rng.next_f32();
                let id = pick_hero_by_rank(
                    rank_roll,
                    pick_roll,
                    &owned,
                    tier.ur_chance,
                    &screen.data,
                    featured.as_deref(),
                    &wishlist,
                );
                let rank = screen.data.hero(&id).map(|h| h.rank);
                let before = roster.star_copies_ready(&id, &crew);
                roster.recruit(&id);
                let star = !before && roster.star_copies_ready(&id, &crew);
                crate::hire_reveal::Pulled {
                    id,
                    rank,
                    star,
                    new: false,
                    loot: None,
                }
            } else {
                let loot = tier.loot_at(state.rng.next_f32());
                loot.put(&mut profile);
                crate::hire_reveal::Pulled {
                    id: String::new(),
                    rank: None,
                    star: false,
                    new: false,
                    loot: Some(loot),
                }
            }
        })
        .collect();
    if tier.can_find_new_hero() {
        state.set_since_new(&tier_id, since_new);
    }
    reveal.start_with_tier(&tier.id, tier.title.clone(), list);
    dirty.dirty = true;
}

/// Окно выбора Вишлиста (до 3 героев с шансом ×2.5) — поясные портретные карточки.
fn show_wishlist(
    mut commands: Commands,
    existing: Query<Entity, With<WishlistOverlay>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
    state: Res<TavernState>,
    screen: Res<crate::battle_screen::BattleScreen>,
) {
    for e in &existing {
        commands.entity(e).despawn();
    }
    let mut heroes: Vec<&game_data::HeroDef> = screen.data.heroes.iter().collect();
    heroes.sort_by_key(|h| (!h.rank.is_ur(), h.name.as_str()));

    let mut shade = commands.spawn((
            WishlistOverlay,
            DespawnOnExit(Screen::Tavern),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                padding: UiRect::new(px(12), px(12), px(64), px(88)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.74)),
            GlobalZIndex(20),
        ));
    shade.observe(
        |_: On<PointerClick>,
         mut commands: Commands,
         overlays: Query<Entity, With<WishlistOverlay>>,
         mut dirty: ResMut<TavernDirty>| {
            for o in &overlays {
                commands.entity(o).despawn();
            }
            dirty.dirty = true;
        },
    );
    shade.with_children(|shade| {
            let mut panel = shade.spawn((
                    Node {
                        flex_grow: 1.0,
                        min_height: px(0),
                        padding: UiRect::axes(px(14), px(14)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(10),
                        ..default()
                    },
                    Skin(Look::Tile),
                    style::UiPopIn::modal(),
                ));
            panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
            panel.with_children(|p| {
                    p.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(style::heading(
                            &fonts,
                            format!("Избранные ({}/{WISHLIST_MAX})", state.wishlist.len()),
                            16.5,
                            GOLD,
                        ));
                        let mut close = style::action_button(hdr, &fonts, "Готово", Look::Go, 32.0, 13.0);
                        pressable(&mut close);
                        close.observe(
                            |_: On<PointerClick>,
                             mut commands: Commands,
                             overlays: Query<Entity, With<WishlistOverlay>>,
                             mut dirty: ResMut<TavernDirty>| {
                                for o in &overlays {
                                    commands.entity(o).despawn();
                                }
                                dirty.dirty = true;
                            },
                        );
                    });
                    p.spawn(text(
                        &fonts,
                        "До 3 героев\nШанс ×2.5 в Корсарском и Капитанском",
                        false,
                        11.5,
                        style::TEXT_DIM,
                    ));
                    style::scroll_area(p, 8.0).with_children(|list| {
                        list.spawn(Node {
                            display: Display::Grid,
                            width: percent(100),
                            grid_template_columns: vec![RepeatedGridTrack::flex(4, 1.0)],
                            column_gap: px(8),
                            row_gap: px(8),
                            ..default()
                        })
                        .with_children(|grid| {
                            for h in &heroes {
                                let picked = state.wishlist.iter().any(|x| x == &h.id);
                                let is_ur = h.rank.is_ur();
                                let tier = if picked || is_ur {
                                    style::CardTier::Legendary
                                } else {
                                    style::CardTier::Rare
                                };
                                let accent = if picked {
                                    GOLD
                                } else if is_ur {
                                    style::RANK_UR_BORDER
                                } else {
                                    style::GLASS_BORDER_SOFT
                                };
                                let mut cell = grid.spawn((
                                    Node {
                                        width: percent(100),
                                        height: px(142),
                                            border: UiRect::all(px(if picked { 2.5 } else { 1.5 })),
                                            border_radius: BorderRadius::all(px(11)),
                                            overflow: Overflow::clip(),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.05, 0.08, 0.15, 0.96)),
                                        BorderColor::all(accent),
                                        BoxShadow::new(
                                            if picked {
                                                GOLD.with_alpha(0.55)
                                            } else {
                                                Color::srgba(0.0, 0.0, 0.0, 0.35)
                                            },
                                            px(0),
                                            px(2),
                                            px(if picked { 1 } else { 0 }),
                                            px(if picked { 10 } else { 5 }),
                                        ),
                                    ));
                                    cell.with_children(|c| {
                                        c.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                width: percent(100),
                                                height: percent(100),
                                                ..default()
                                            },
                                            ImageNode {
                                                image: assets.load(tier.file()),
                                                image_mode: NodeImageMode::Stretch,
                                                color: if picked {
                                                    Color::WHITE
                                                } else {
                                                    Color::srgba(0.76, 0.80, 0.90, 0.88)
                                                },
                                                ..default()
                                            },
                                            Pickable::IGNORE,
                                        ));
                                        // Поясной портрет героя строго внутри рамки.
                                        c.spawn((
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
                                                height: px(214),
                                                width: Val::Auto,
                                                ..default()
                                            },
                                            ImageNode::new(assets.load(format!("ui/full_{}.png", h.id))),
                                            Pickable::IGNORE,
                                        ));
                                        // Ранг UR/SSR в левом верхнем углу.
                                        c.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                top: px(6),
                                                left: px(6),
                                                ..default()
                                            },
                                            Pickable::IGNORE,
                                        ))
                                        .with_children(|b| style::rank_badge(b, &fonts, h.rank, 8.0));
                                        // Золотая звезда-отметка в правом верхнем углу у выбранных.
                                        if picked {
                                            c.spawn((
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    top: px(5),
                                                    right: px(5),
                                                    width: px(20),
                                                    height: px(20),
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    border: UiRect::all(px(1)),
                                                    border_radius: BorderRadius::MAX,
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(0.76, 0.50, 0.08, 0.95)),
                                                BorderColor::all(Color::srgb(1.0, 0.92, 0.56)),
                                                Pickable::IGNORE,
                                            ))
                                            .with_child((
                                                Node {
                                                    width: px(13),
                                                    height: px(13),
                                                    ..default()
                                                },
                                                ImageNode::new(assets.load("ui/star.png")),
                                                Pickable::IGNORE,
                                            ));
                                        }
                                        // Нижняя тёмная подложка с именем героя.
                                        c.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                left: px(0),
                                                right: px(0),
                                                bottom: px(0),
                                                padding: UiRect::new(px(4), px(4), px(10), px(5)),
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
                                        .with_child(style::heading(
                                            &fonts,
                                            &h.name,
                                            12.0,
                                            if picked { GOLD } else { Color::WHITE },
                                        ));
                                    });
                                    let id = h.id.clone();
                                    pressable(&mut cell);
                                    cell.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                        commands.run_system_cached_with(toggle_wishlist, id.clone());
                                    });
                            }
                        });
                    });
                });
        });
}

fn toggle_wishlist(
    In(id): In<String>,
    mut state: ResMut<TavernState>,
    mut toast: ResMut<Toast>,
    mut commands: Commands,
) {
    if let Some(pos) = state.wishlist.iter().position(|x| x == &id) {
        state.wishlist.remove(pos);
    } else if state.wishlist.len() >= WISHLIST_MAX {
        toast.show("Максимум 3 избранных — сначала снимите одного");
        return;
    } else {
        state.wishlist.push(id);
    }
    commands.run_system_cached(show_wishlist);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_gives_only_owned_heroes_evenly() {
        let owned: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        let mut counts = std::collections::HashMap::new();
        for i in 0..400 {
            let id = pull(i as f32 / 400.0, &owned);
            assert!(owned.contains(&id));
            *counts.entry(id).or_insert(0) += 1;
        }
        assert!(counts.values().all(|&n| n == 100), "{counts:?}");
        assert_eq!(pull(0.9999, &owned), "d");
    }

    #[test]
    fn new_hero_has_a_pity_on_corsair_and_captain_not_sailor() {
        let cfg = TavernData::bundled();
        let sailor = cfg.tier("sailor");
        assert!(!sailor.new_hero_due(100, true, 0.0));

        for id in ["corsair", "captain"] {
            let tier = cfg.tier(id);
            assert!(!tier.new_hero_due(0, false, 0.0));
            assert!(!tier.new_hero_due(tier.new_hero_pity - 2, true, 0.99));
            assert!(tier.new_hero_due(tier.new_hero_pity - 1, false, 0.99));
            assert!(tier.new_hero_due(0, true, tier.new_hero_chance / 2.0));
        }
    }

    #[test]
    fn chest_loot_follows_weights_across_all_tiers() {
        let cfg = TavernData::bundled();
        assert_eq!(cfg.tiers.len(), 3);
        for tier in &cfg.tiers {
            let total: u32 = tier.loot.iter().map(|l| l.weight).sum();
            assert_eq!(
                tier.loot_at(0.0).main(),
                tier.loot.first().and_then(|l| l.bundle.main())
            );
            assert_eq!(
                tier.loot_at(0.9999).main(),
                tier.loot.last().and_then(|l| l.bundle.main())
            );
            let first = tier.loot[0].bundle.main();
            let hits = (0..1000)
                .filter(|i| tier.loot_at(*i as f32 / 1000.0).main() == first)
                .count();
            let want = 1000 * tier.loot[0].weight / total;
            assert!(
                hits.abs_diff(want as usize) <= 2,
                "tier {} hits {hits} != {want}",
                tier.id
            );
        }
    }

    #[test]
    fn legacy_save_deserializes_and_preserves_corsair_pity() {
        let json = r#"{"free_used":[10,1],"since_new":17,"exchanged":[10,2]}"#;
        let state: TavernState = serde_json::from_str(json).expect("legacy save loads");
        assert_eq!(state.since_new_for("corsair"), 17);
        assert_eq!(state.since_new_for("captain"), 0);
    }

    #[test]
    fn featured_and_wishlist_boost_pull_weights() {
        let pool = vec!["a".into(), "b".into(), "c".into(), "d".into()];
        let wish = vec!["b".into()];
        let featured_hits = (0..1000)
            .filter(|i| weighted_pull(*i as f32 / 1000.0, &pool, Some("a"), &wish) == "a")
            .count();
        let wish_hits = (0..1000)
            .filter(|i| weighted_pull(*i as f32 / 1000.0, &pool, Some("a"), &wish) == "b")
            .count();
        let base_hits = (0..1000)
            .filter(|i| weighted_pull(*i as f32 / 1000.0, &pool, Some("a"), &wish) == "c")
            .count();
        assert!(featured_hits > wish_hits && wish_hits > base_hits * 2);
    }

    #[test]
    fn rank_pool_respects_sailor_corsair_and_captain_ur_rates() {
        let data = game_data::GameData::bundled().unwrap();
        let cfg = TavernData::bundled();
        let all: Vec<String> = data.heroes.iter().map(|h| h.id.clone()).collect();

        // Матросский: строго только SSR (даже когда UR есть в пуле).
        let sailor = cfg.tier("sailor");
        assert_eq!(sailor.ur_chance, 0.0);
        for i in 0..200 {
            let r = i as f32 / 200.0;
            let id = pick_hero_by_rank(r, r, &all, sailor.ur_chance, &data, None, &[]);
            assert!(
                !data.hero(&id).unwrap().rank.is_ur(),
                "Матросский не должен давать UR, выпал {id}"
            );
        }

        // Капитанский даёт UR заметно чаще Корсарского.
        let corsair = cfg.tier("corsair");
        let captain = cfg.tier("captain");
        assert!(corsair.ur_chance > 0.0 && captain.ur_chance > corsair.ur_chance * 2.0);
        let count_ur = |ur_chance: f32| {
            (0..1000)
                .filter(|&i| {
                    let r = i as f32 / 1000.0;
                    let id = pick_hero_by_rank(r, (r * 7.0).fract(), &all, ur_chance, &data, None, &[]);
                    data.hero(&id).unwrap().rank.is_ur()
                })
                .count()
        };
        let corsair_ur = count_ur(corsair.ur_chance);
        let captain_ur = count_ur(captain.ur_chance);
        assert!((corsair_ur as i32 - 100).abs() <= 5, "corsair_ur={corsair_ur}");
        assert!((captain_ur as i32 - 350).abs() <= 5, "captain_ur={captain_ur}");

        // Если в пуле остались только UR — гарант всё равно отдаёт UR.
        let only_ur = vec!["tess".to_string()];
        let id = pick_hero_by_rank(0.99, 0.5, &only_ur, corsair.ur_chance, &data, None, &[]);
        assert_eq!(id, "tess");
    }
}
