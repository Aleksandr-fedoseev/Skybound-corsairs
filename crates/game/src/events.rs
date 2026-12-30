//! Ивенты по календарю: неделя за неделей по циклу из `data/events.json`.
//!
//! Пока готова «Буря»: буревая тварь с огромным запасом здоровья, счёт — урон за бой,
//! засчитывается лучший бой недели, за пороги урона — награды. По выходным —
//! «Попутный ветер»: добыча с конвоев больше.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::menu::{GOLD, PARCHMENT, Profile, Voyage, pressable, text};
use crate::save::now;
use crate::ship::clock;
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::Summary;
use crate::view::Fonts;

const SECONDS_PER_DAY: u64 = 86_400;
/// 1 января 1970 года — четверг; сдвиг, чтобы неделя начиналась в понедельник.
const THURSDAY_SHIFT: u64 = 3;

#[derive(Resource, Deserialize)]
pub struct EventData {
    pub cycle: Vec<String>,
    pub fair: FairData,
    pub regatta: RegattaData,
    pub blockade: crate::blockade::BlockadeData,
    pub tailwind: Tailwind,
    /// Тестовая клавиша E: показать другой ивент цикла.
    #[serde(skip)]
    pub forced: Option<usize>,
}

#[derive(Deserialize)]
pub struct FairData {
    pub name: String,
    pub offers: Vec<Offer>,
}

#[derive(Deserialize)]
pub struct Offer {
    pub id: String,
    #[allow(dead_code)]
    pub text: String,
    pub give: Bundle,
    pub get: Bundle,
    /// Сколько раз за неделю.
    pub limit: u32,
}

/// Набор ресурсов для обмена и наград.
#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Bundle {
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
    pub journals: u32,
    pub details: u32,
    pub doubloons: u32,
    pub charts: u32,
    pub storm_cores: u32,
    pub supplies: u32,
    pub figureheads: u32,
    /// Вербовочные листы — найм в Таверне.
    pub letters: u32,
    /// Копия героя на выбор.
    pub copies: u32,
    /// Сундук на Склад.
    pub chest: Option<crate::chests::ChestDrop>,
}

impl Bundle {
    /// Первый ненулевой ресурс: имя иконки (`ui/icon_<имя>.png`) и сколько.
    pub fn main(&self) -> Option<(&'static str, u32)> {
        self.items().into_iter().next()
    }

    /// Все ненулевые ресурсы иконками: для строки наград.
    pub fn items(&self) -> Vec<(&'static str, u32)> {
        [
            (self.silver, "silver"),
            (self.planks, "planks"),
            (self.ether, "ether"),
            (self.journals, "journals"),
            (self.details, "details"),
            (self.doubloons, "doubloons"),
            (self.charts, "charts"),
            (self.storm_cores, "storm_cores"),
            (self.supplies, "supplies"),
            (self.figureheads, "figureheads"),
            (self.letters, "letters"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, kind)| (kind, n))
        .chain(crate::chests::ChestDrop::item(self.chest))
        .collect()
    }

    /// Награда, умноженная на дробное `k` (с округлением): «×1.5 до конца обороны».
    pub fn scaled(&self, k: f32) -> Self {
        let m = |n: u32| (n as f32 * k).round() as u32;
        Self {
            silver: m(self.silver),
            planks: m(self.planks),
            ether: m(self.ether),
            journals: m(self.journals),
            details: m(self.details),
            doubloons: m(self.doubloons),
            charts: m(self.charts),
            storm_cores: m(self.storm_cores),
            supplies: m(self.supplies),
            figureheads: m(self.figureheads),
            letters: m(self.letters),
            copies: self.copies,
            chest: self.chest,
        }
    }

    /// Та же награда, умноженная на `k` (двойная добыча).
    pub fn times(&self, k: u32) -> Self {
        Self {
            silver: self.silver * k,
            planks: self.planks * k,
            ether: self.ether * k,
            journals: self.journals * k,
            details: self.details * k,
            doubloons: self.doubloons * k,
            charts: self.charts * k,
            storm_cores: self.storm_cores * k,
            supplies: self.supplies * k,
            figureheads: self.figureheads * k,
            letters: self.letters * k,
            copies: self.copies * k,
            chest: self
                .chest
                .map(|c| crate::chests::ChestDrop { n: c.n * k, ..c }),
        }
    }

    fn affordable(&self, p: &Profile) -> bool {
        p.silver >= self.silver
            && p.planks >= self.planks
            && p.ether >= self.ether
            && p.journals >= self.journals
            && p.details >= self.details
            && p.doubloons >= self.doubloons
            && p.charts >= self.charts
            && p.storm_cores >= self.storm_cores
            && p.supplies >= self.supplies
            && p.figureheads >= self.figureheads
            && p.letters >= self.letters
    }

    fn take(&self, p: &mut Profile) {
        p.silver -= self.silver;
        p.planks -= self.planks;
        p.ether -= self.ether;
        p.journals -= self.journals;
        p.details -= self.details;
        p.doubloons -= self.doubloons;
        p.charts -= self.charts;
        p.storm_cores -= self.storm_cores;
        p.supplies -= self.supplies;
        p.figureheads -= self.figureheads;
        p.letters -= self.letters;
    }

    pub(crate) fn put(&self, p: &mut Profile) {
        p.silver += self.silver;
        p.planks += self.planks;
        p.ether += self.ether;
        p.journals += self.journals;
        p.details += self.details;
        p.doubloons += self.doubloons;
        p.charts += self.charts;
        p.storm_cores += self.storm_cores;
        p.supplies += self.supplies;
        p.figureheads += self.figureheads;
        p.letters += self.letters;
        crate::chests::ChestDrop::put(self.chest, p);
    }
}

#[derive(Deserialize)]
pub struct RegattaData {
    pub name: String,
    pub energy_rate: u32,
    /// Уровень врага — (рекомендуемый уровень следующего этапа главы + `level_plus`) × доля врага.
    pub level_plus: f32,
    pub legs: Vec<Leg>,
}

impl RegattaData {
    /// Враги этапа трассы: растут с прогрессом, после глав 3–6 каждую регату — другие.
    fn enemies(
        &self,
        leg: usize,
        cleared: usize,
        recommended: u32,
        race: u64,
    ) -> Vec<(String, u32)> {
        let level = recommended as f32 + self.level_plus;
        let mut out: Vec<(String, u32)> = self.legs[leg]
            .enemies
            .iter()
            .map(|(id, k)| (id.clone(), ((level * k).round() as u32).max(1)))
            .collect();
        if let Some(theme) = crate::weekly::themes().ruins(race, cleared) {
            theme.apply(&mut out);
        }
        out
    }
}

#[derive(Deserialize)]
pub struct Leg {
    /// Враг и доля уровня.
    pub enemies: Vec<(String, f32)>,
    pub reward: Bundle,
}

#[derive(Deserialize)]
pub struct Tailwind {
    /// Дни недели (0 — понедельник), когда дует попутный ветер.
    pub days: Vec<u64>,
    pub convoy_multiplier: u32,
}

impl EventData {
    pub(crate) fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/events.json"))
            .expect("data/events.json корректен")
    }

    /// Ивент текущей недели.
    pub fn current(&self) -> &str {
        let i = self.forced.unwrap_or(week() as usize);
        &self.cycle[i % self.cycle.len()]
    }

    /// Название ивента этой недели.
    pub fn current_name(&self) -> &str {
        match self.current() {
            "fair" => &self.fair.name,
            "regatta" => &self.regatta.name,
            "blockade" => &self.blockade.name,
            _ => "",
        }
    }

    /// Враги этапа регаты этой недели. Тема меняется от регаты к регате, а не по неделям:
    /// регата приходит раз в цикл ивентов и иначе попадала бы на одну и ту же.
    fn regatta_enemies(&self, leg: usize, cleared: usize, recommended: u32) -> Vec<(String, u32)> {
        let race = week() / self.cycle.len() as u64;
        self.regatta.enemies(leg, cleared, recommended, race)
    }

    fn regatta_fight(&self, leg: usize, enemies: Vec<(String, u32)>) -> CustomFight {
        CustomFight {
            title: format!(
                "{} · этап {} из {}",
                self.regatta.name,
                leg + 1,
                self.regatta.legs.len()
            ),
            kind: FightKind::Regatta(leg),
            enemies,
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: self.regatta.energy_rate,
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

    /// Во сколько раз больше добыча с конвоя сегодня.
    pub fn convoy_multiplier(&self) -> u32 {
        if self.tailwind.days.contains(&weekday()) {
            self.tailwind.convoy_multiplier
        } else {
            1
        }
    }
}

fn days() -> u64 {
    now() / SECONDS_PER_DAY
}

pub fn week() -> u64 {
    (days() + THURSDAY_SHIFT) / 7
}

fn weekday() -> u64 {
    (days() + THURSDAY_SHIFT) % 7
}

/// Сколько секунд до конца недели (до понедельника 00:00 UTC).
pub fn week_left() -> u64 {
    let next = (week() + 1) * 7 - THURSDAY_SHIFT;
    (next * SECONDS_PER_DAY).saturating_sub(now())
}

/// «3д 5ч» для долгих сроков, «1:23:45» — для коротких.
pub fn days_left(seconds: u64) -> String {
    let (d, h) = (seconds / SECONDS_PER_DAY, seconds % SECONDS_PER_DAY / 3600);
    if d > 0 {
        format!("{d}д {h}ч")
    } else {
        clock(seconds as f32)
    }
}

/// Ярмарка и регата за неделю (сохраняются).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct WeekEvents {
    pub week: u64,
    /// Ярмарка: сколько раз куплено каждое предложение.
    pub bought: std::collections::HashMap<String, u32>,
    /// Регата: следующий этап трассы.
    pub leg: usize,
    /// Блокада: сколько волн за неделю уже приносили награду.
    #[serde(default)]
    pub blockade_best: usize,
    /// Блокада: идущая оборона — волна и здоровье героев.
    #[serde(default)]
    pub blockade_run: Option<crate::blockade::BlockadeRun>,
}

impl WeekEvents {
    pub(crate) fn roll_week(&mut self) {
        let w = week();
        if self.week != w {
            *self = Self {
                week: w,
                ..default()
            };
        }
    }

    fn bought(&self, id: &str) -> u32 {
        if self.week == week() {
            self.bought.get(id).copied().unwrap_or(0)
        } else {
            0
        }
    }

    fn next_leg(&self) -> usize {
        if self.week == week() { self.leg } else { 0 }
    }

    /// Регата: победа на текущем этапе — дальше по трассе и награда.
    pub fn finish_leg(&mut self, leg: usize, data: &RegattaData, profile: &mut Profile) -> Summary {
        self.roll_week();
        if leg != self.leg {
            return Summary::new("Этот этап уже пройден");
        }
        self.leg += 1;
        let reward = data.legs[leg].reward;
        reward.put(profile);
        if self.leg >= data.legs.len() {
            Summary::new("Финиш регаты!").bundle(&reward)
        } else {
            Summary::new(format!("Этап {} пройден", leg + 1)).bundle(&reward)
        }
    }
}

pub fn plugin(app: &mut App) {
    let mut data = EventData::bundled();
    if let Ok(kind) = std::env::var("SKYBOUND_EVENT")
        && let Some(pos) = data.cycle.iter().position(|s| s == &kind)
    {
        data.forced = Some(pos);
    }
    app.insert_resource(data)
        .init_resource::<WeekEvents>();
    #[cfg(feature = "dev")]
    app.add_systems(Update, dev_event_key);
}

/// E — следующий ивент цикла (для проверки всех ивентов в любую неделю).
#[cfg(feature = "dev")]
fn dev_event_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut data: ResMut<EventData>,
    mut dirty: ResMut<crate::abyss::ActivitiesDirty>,
) {
    if keys.just_pressed(KeyCode::KeyE) {
        let next = data.forced.unwrap_or(week() as usize) + 1;
        data.forced = Some(next);
        dirty.0 = true;
    }
}

/// Карточка ивента недели: «Буря», «Ярмарка» или «Регата».
#[allow(clippy::too_many_arguments)]
pub fn event_card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &EventData,
    week_events: &WeekEvents,
    profile: &Profile,
    owned: &[(String, String)],
    progress: (usize, &[String]),
    recommended: u32,
) {
    match data.current() {
        "fair" => fair_card(col, assets, fonts, data, week_events, profile, owned),
        "regatta" => regatta_card(
            col,
            assets,
            fonts,
            data,
            week_events,
            (progress.0, recommended),
        ),
        "blockade" => crate::blockade::card(
            col,
            assets,
            fonts,
            &data.blockade,
            week_events,
            progress.0,
            progress.1,
        ),
        _ => {}
    }
}
/// Широкая кнопка ивента.
fn event_go<'a>(
    card: &'a mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
) -> EntityCommands<'a> {
    let mut go = style::action_button(card, fonts, label, Look::Go, 48.0, 17.5);
    pressable(&mut go);
    style::hover_lift(&mut go);
    go
}

/// Редкость ресурса для подбора рисованной гача-карточки в ивентах.
pub(crate) fn reward_tier(kind: &str) -> style::CardTier {
    match kind {
        "chest_event" | "chest_arena" | "chest_abyss" | "chest_ruins" | "chest_voyage"
        | "doubloons" | "letters" | "figureheads" | "storm_cores" => style::CardTier::Legendary,
        "ether" | "journals" | "charts" => style::CardTier::Epic,
        "details" | "supplies" => style::CardTier::Rare,
        _ => style::CardTier::Common,
    }
}

/// Компактная рисованная гача-карточка награды (`68×80`) для Блокады и Регаты.
pub(crate) fn reward_mini_card(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    kind: &str,
    qty: u32,
) {
    let tier = reward_tier(kind);
    row.spawn((
        Node {
            width: px(70),
            height: px(84),
            padding: UiRect::axes(px(7), px(9)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(10)),
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode {
            image: assets.load(tier.file()),
            image_mode: NodeImageMode::Stretch,
            visual_box: VisualBox::BorderBox,
            ..default()
        },
        BorderColor::all(tier.glow().with_alpha(0.78)),
    ))
    .with_children(|c| {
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
                    width: px(50),
                    height: px(50),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png"))
                    .with_color(tier.glow().with_alpha(0.50)),
                Pickable::IGNORE,
            ));
            mid.spawn(style::icon(assets, kind, 38.0));
        });
        c.spawn((
            Node {
                padding: UiRect::axes(px(6), px(1)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.06, 0.12, 0.86)),
        ))
        .with_child(style::heading(
            fonts,
            format!("+{qty}"),
            12.0,
            style::GLASS_GOLD,
        ));
    });
}

fn ids(enemies: &[(String, u32)]) -> Vec<String> {
    enemies.iter().map(|(id, _)| id.clone()).collect()
}

fn fair_card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &EventData,
    week_events: &WeekEvents,
    profile: &Profile,
    owned: &[(String, String)],
) {
    let fair = &data.fair;

    // 0. Компактная постер-шапка Ночного Базара (без перегруза прокрутки).
    col.spawn((
        Node {
            height: px(164),
            padding: UiRect::new(px(6), px(6), px(0), px(6)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            row_gap: px(5),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|hero| {
        hero.spawn(Node {
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|tags| {
            style::tag(
                tags,
                fonts,
                "ИВЕНТ НЕДЕЛИ",
                Color::srgba(0.72, 0.46, 0.08, 0.94),
                style::GLASS_GOLD,
                Color::WHITE,
            );
            style::tag(
                tags,
                fonts,
                days_left(week_left()),
                Color::srgba(0.06, 0.10, 0.18, 0.88),
                style::GLASS_BORDER,
                style::GLASS_GOLD,
            );
        });
        hero.spawn(style::heading(
            fonts,
            fair.name.to_uppercase(),
            25.0,
            Color::WHITE,
        ));
    });

    // 1. Витрина обменов ресурсов — чистая 3-колоночная сетка без визуального шума.
    let resource_offers: Vec<&Offer> = fair.offers.iter().filter(|o| o.get.copies == 0).collect();
    if !resource_offers.is_empty() {
        col.spawn(Node {
            display: Display::Grid,
            width: percent(100),
            grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
            column_gap: px(9),
            row_gap: px(9),
            ..default()
        })
        .with_children(|grid| {
            for (idx, offer) in resource_offers.iter().enumerate() {
                let left = offer.limit.saturating_sub(week_events.bought(&offer.id));
                let affordable = offer.give.affordable(profile);
                let can = left > 0 && affordable;
                let (prize_kind, prize_qty) = offer.get.main().unwrap_or(("silver", 1));
                let tier = if left == 0 {
                    style::CardTier::Common
                } else {
                    reward_tier(prize_kind)
                };
                let give_items = offer.give.items();
                let (grad_top, grad_bot, border_col) = match tier {
                    style::CardTier::Legendary => (
                        Color::srgba(0.32, 0.22, 0.08, 0.94),
                        Color::srgba(0.14, 0.09, 0.04, 0.96),
                        style::GLASS_GOLD,
                    ),
                    style::CardTier::Epic => (
                        Color::srgba(0.24, 0.12, 0.34, 0.94),
                        Color::srgba(0.10, 0.06, 0.18, 0.96),
                        Color::srgba(0.76, 0.48, 0.96, 0.92),
                    ),
                    style::CardTier::Rare => (
                        Color::srgba(0.10, 0.22, 0.34, 0.94),
                        Color::srgba(0.05, 0.10, 0.18, 0.96),
                        Color::srgba(0.42, 0.78, 0.96, 0.88),
                    ),
                    style::CardTier::Common => (
                        Color::srgba(0.14, 0.17, 0.24, 0.92),
                        Color::srgba(0.07, 0.09, 0.14, 0.95),
                        Color::srgba(0.62, 0.68, 0.78, 0.75),
                    ),
                };
                let mut stall = grid.spawn((
                    Node {
                        width: percent(100),
                        height: px(180),
                        padding: UiRect::all(px(10)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                            BackgroundGradient(vec![
                                LinearGradient::to_bottom(vec![
                                    ColorStop::new(grad_top, percent(0)),
                                    ColorStop::new(grad_bot, percent(100)),
                                ])
                                .into(),
                            ]),
                            BorderColor::all(if left > 0 {
                                border_col
                            } else {
                                style::GLASS_BORDER_SOFT
                            }),
                            BoxShadow::new(
                                Color::srgba(0.0, 0.0, 0.0, 0.42),
                                px(0),
                                px(3),
                                px(0),
                                px(8),
                            ),
                            style::UiPopIn::card(0.03 + idx as f32 * 0.04),
                        ));
                        stall.with_children(|c| {
                            // Верх: аккуратный счётчик остатка в правом углу.
                            c.spawn(Node {
                                width: percent(100),
                                justify_content: JustifyContent::FlexEnd,
                                ..default()
                            })
                            .with_child((
                                Node {
                                    padding: UiRect::axes(px(5), px(1)),
                                    border_radius: BorderRadius::all(px(5)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.03, 0.06, 0.12, 0.80)),
                                Pickable::IGNORE,
                            ))
                            .with_child(style::heading(
                                fonts,
                                format!("{left}/{}", offer.limit),
                                10.0,
                                if left > 0 { PARCHMENT } else { style::TEXT_DIM },
                            ));

                            // Центр: иконка ресурса и крупное количество `+20`.
                            c.spawn(Node {
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                row_gap: px(3),
                                ..default()
                            })
                            .with_children(|mid| {
                                mid.spawn(style::icon(assets, prize_kind, 58.0));
                                mid.spawn(style::heading(
                                    fonts,
                                    format!("+{prize_qty}"),
                                    16.0,
                                    if left > 0 { Color::WHITE } else { style::TEXT_DIM },
                                ));
                            });

                            // Низ: аккуратная симметричная плашка цены (одинаковые отступы со всех сторон).
                            c.spawn((
                                Node {
                                    width: percent(100),
                                    height: px(28),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(1)),
                                    border_radius: BorderRadius::all(px(8)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.82)),
                                BorderColor::all(if can {
                                    border_col.with_alpha(0.55)
                                } else {
                                    style::GLASS_BORDER_SOFT
                                }),
                                Pickable::IGNORE,
                            ))
                            .with_children(|b| {
                                if left == 0 {
                                    b.spawn(style::heading(fonts, "Куплено", 11.0, style::TEXT_DIM));
                                } else {
                                    style::costs(
                                        b,
                                        assets,
                                        fonts,
                                        &give_items,
                                        12.0,
                                        if affordable {
                                            GOLD
                                        } else {
                                            style::COST_RED
                                        },
                                    );
                                }
                            });
                        });
                        if can {
                            let offer_id = offer.id.clone();
                            let costs = give_items.clone();
                            pressable(&mut stall);
                            style::hover_lift(&mut stall);
                            stall.observe(
                                move |_: On<PointerClick>,
                                      mut pending: ResMut<crate::confirm::PendingPurchase>| {
                                    pending.ask(crate::confirm::PurchasePrompt {
                                        title: "Обмен на Ярмарке".into(),
                                        preview: crate::confirm::Preview::Icon(prize_kind),
                                        qty: Some(format!("+{prize_qty}")),
                                        costs: costs.clone(),
                                        confirm_label: "Купить",
                                        action: crate::confirm::PurchaseAction::FairOffer {
                                            offer_id: offer_id.clone(),
                                            hero: None,
                                        },
                                    });
                                },
                            );
                        }
            }
        });
    }

    // 2. Главный лот Ярмарки — компактная горизонтальная лента «Герой на выбор»!
    for offer in fair.offers.iter().filter(|o| o.get.copies > 0) {
        let left = offer.limit.saturating_sub(week_events.bought(&offer.id));
        let affordable = offer.give.affordable(profile);
        let can = left > 0 && affordable;
        let mut panel = style::glass_card_styled(
            col,
            if can {
                style::GLASS_GOLD
            } else {
                style::GLASS_BORDER_SOFT
            },
            if can {
                GOLD.with_alpha(0.24)
            } else {
                Color::srgba(0.0, 0.0, 0.0, 0.36)
            },
        );
        panel.insert(style::UiPopIn::staggered(0.14, 0.0, 14.0, 0.96, 0.28));
        panel.with_children(|c| {
            c.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                row.spawn(style::heading(
                    fonts,
                    "Герой на выбор",
                    16.0,
                    style::GLASS_GOLD,
                ));
                row.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|right| {
                    style::cost_capsule(
                        right,
                        assets,
                        fonts,
                        &offer.give.items(),
                        12.0,
                        if affordable {
                            Color::WHITE
                        } else {
                            style::COST_RED
                        },
                    );
                    style::tag(
                        right,
                        fonts,
                        format!("{left}/{}", offer.limit),
                        style::GLASS_SUB,
                        style::GLASS_BORDER_SOFT,
                        if left > 0 { PARCHMENT } else { style::TEXT_DIM },
                    );
                });
            });

            // Горизонтальная лента портретов вместо огромной стены на весь экран.
            let mut strip = c.spawn((
                Node {
                    width: percent(100),
                    height: px(124),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    overflow: Overflow::scroll_x(),
                    ..default()
                },
                ScrollPosition::default(),
            ));
            strip.observe(
                |ev: On<PointerDrag>, mut q: Query<&mut ScrollPosition>| {
                    if let Ok(mut pos) = q.get_mut(ev.event_target()) {
                        pos.0.x = (pos.0.x - ev.delta.x).max(0.0);
                    }
                },
            );
            strip.with_children(|grid| {
                for (id, name) in owned {
                    let mut pick = style::hero_portrait_card(
                        grid,
                        assets,
                        fonts,
                        id,
                        88.0,
                        114.0,
                        if can {
                            style::CardTier::Legendary
                        } else {
                            style::CardTier::Common
                        },
                        style::GLASS_GOLD,
                        Some(name.as_str()),
                        None,
                        !can,
                    );
                    if can {
                        let offer_id = offer.id.clone();
                        let hero_id = id.clone();
                        let hero_name = name.clone();
                        let costs = offer.give.items();
                        pressable(&mut pick);
                        style::hover_lift(&mut pick);
                        pick.observe(
                            move |_: On<PointerClick>,
                                  mut pending: ResMut<crate::confirm::PendingPurchase>| {
                                pending.ask(crate::confirm::PurchasePrompt {
                                    title: hero_name.clone(),
                                    preview: crate::confirm::Preview::Hero(hero_id.clone()),
                                    qty: None,
                                    costs: costs.clone(),
                                    confirm_label: "Купить",
                                    action: crate::confirm::PurchaseAction::FairOffer {
                                        offer_id: offer_id.clone(),
                                        hero: Some(hero_id.clone()),
                                    },
                                });
                            },
                        );
                    }
                }
            });
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn trade_act(
    In((offer_id, hero)): In<(String, Option<String>)>,
    data: Res<EventData>,
    mut week_events: ResMut<WeekEvents>,
    mut profile: ResMut<Profile>,
    mut roster: ResMut<crate::crew::Roster>,
    mut dirty: ResMut<crate::abyss::ActivitiesDirty>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
) {
    week_events.roll_week();
    let Some(offer) = data.fair.offers.iter().find(|o| o.id == offer_id) else {
        return;
    };
    if week_events.bought(&offer.id) >= offer.limit || !offer.give.affordable(&profile) {
        return;
    }
    offer.give.take(&mut profile);
    offer.get.put(&mut profile);
    if let Some(hero) = &hero {
        roster.recruit(hero);
    }
    *week_events.bought.entry(offer.id.clone()).or_insert(0) += 1;
    sfx.write(crate::audio::Sfx("coin"));
    dirty.0 = true;
}

fn regatta_card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &EventData,
    week_events: &WeekEvents,
    (cleared, recommended): (usize, u32),
) {
    let regatta = &data.regatta;
    let leg = week_events.next_leg();
    let total = regatta.legs.len();

    // 0. Полноэкранная постер-зона Небесной регаты: два парусника в золотом кольце ветров!
    col.spawn((
        Node {
            height: px(284),
            padding: UiRect::new(px(6), px(6), px(0), px(8)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            row_gap: px(6),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|hero| {
        hero.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexEnd,
            column_gap: px(10),
            ..default()
        })
        .with_children(|bottom| {
            bottom
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5),
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|left| {
                    left.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|tags| {
                        style::tag(
                            tags,
                            fonts,
                            format!("УЛЬТЫ ×{}", regatta.energy_rate),
                            Color::srgba(0.08, 0.34, 0.50, 0.94),
                            style::GLASS_CYAN,
                            Color::WHITE,
                        );
                        style::tag(
                            tags,
                            fonts,
                            days_left(week_left()),
                            Color::srgba(0.06, 0.10, 0.18, 0.88),
                            style::GLASS_BORDER,
                            style::GLASS_GOLD,
                        );
                    });
                    left.spawn(style::heading(
                        fonts,
                        regatta.name.to_uppercase(),
                        27.0,
                        Color::WHITE,
                    ));
                    left.spawn(style::heading(
                        fonts,
                        if leg < total {
                            format!("Этап {} из {total}", leg + 1)
                        } else {
                            "Финиш взят!".to_string()
                        },
                        15.0,
                        style::GLASS_GOLD,
                    ));
                });

            // Главный трофей финиша — Сундук ивента!
            bottom
                .spawn((
                    Node {
                        width: px(78),
                        height: px(86),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(12)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(style::CardTier::Legendary.file()),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    BorderColor::all(style::GLASS_GOLD),
                    BoxShadow::new(GOLD.with_alpha(0.45), px(0), px(2), px(1), px(14)),
                    style::UiFloat::new(0.4, 3.2),
                ))
                .with_children(|prize| {
                    prize.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(74),
                            height: px(74),
                            ..default()
                        },
                        ImageNode::new(assets.load("fx/glow.png"))
                            .with_color(GOLD.with_alpha(0.65)),
                        style::UiGlowPulse::new(0.2),
                        Pickable::IGNORE,
                    ));
                    prize.spawn(style::icon(assets, "chest_event", 54.0));
                    prize.spawn(style::heading(fonts, "Финиш", 10.5, Color::WHITE));
                });
        });
    });

    // 1. Визуальная трасса 5 этапов — каждая веха показывает свой приз на гача-плитке!
    let mut track_panel = style::glass_card(col);
    track_panel.insert(style::UiPopIn::staggered(0.05, 0.0, 16.0, 0.96, 0.28));
    track_panel.with_children(|card| {
        card.spawn(Node {
            column_gap: px(6),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|row| {
            for (i, stage) in regatta.legs.iter().enumerate() {
                let done = i < leg;
                let current = i == leg;
                let (icon_k, _) = stage
                    .reward
                    .items()
                    .into_iter()
                    .last()
                    .unwrap_or(("doubloons", 1));
                let tier = if i + 1 == total || current {
                    style::CardTier::Legendary
                } else if done {
                    style::CardTier::Rare
                } else {
                    style::CardTier::Common
                };
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(84),
                        padding: UiRect::axes(px(7), px(9)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(if current { 2.0 } else { 1.0 })),
                        border_radius: BorderRadius::all(px(10)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(tier.file()),
                        image_mode: NodeImageMode::Stretch,
                        visual_box: VisualBox::BorderBox,
                        color: if done {
                            Color::srgba(0.60, 0.68, 0.78, 0.72)
                        } else {
                            Color::WHITE
                        },
                        ..default()
                    },
                    BorderColor::all(if current {
                        style::GLASS_CYAN
                    } else if i + 1 == total {
                        style::GLASS_GOLD
                    } else {
                        style::GLASS_BORDER_SOFT
                    }),
                ))
                .with_children(|cell| {
                    cell.spawn(style::heading(
                        fonts,
                        if done {
                            "ОК".to_string()
                        } else {
                            format!("{}", i + 1)
                        },
                        11.5,
                        if current {
                            style::GLASS_CYAN
                        } else if done {
                            style::GLASS_GOLD
                        } else {
                            PARCHMENT
                        },
                    ));
                    cell.spawn(style::icon(assets, icon_k, 38.0));
                });
            }
        });
    });

    // 2. Карточка текущего этапа гонки с рисованными наградами.
    match regatta.legs.get(leg) {
        None => {
            style::glass_card_styled(
                col,
                style::GLASS_GOLD,
                Color::srgba(0.96, 0.76, 0.24, 0.30),
            )
            .with_children(|card| {
                card.spawn(style::heading(
                    fonts,
                    "Трасса пройдена!",
                    19.0,
                    style::GLASS_GOLD,
                ));
                card.spawn(text(
                    fonts,
                    "Ждите следующую небесную регату",
                    false,
                    13.5,
                    PARCHMENT,
                ));
            });
        }
        Some(l) => {
            let enemies = data.regatta_enemies(leg, cleared, recommended);
            let mut clash = style::glass_card(col);
            clash.insert(style::UiPopIn::staggered(0.11, 0.0, 18.0, 0.96, 0.30));
            clash.with_children(|card| {
                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(style::heading(
                        fonts,
                        format!("Гонка {} · Соперники", leg + 1),
                        17.0,
                        Color::WHITE,
                    ));
                });

                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|mid| {
                    mid.spawn(Node {
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(4),
                        ..default()
                    })
                    .with_children(|left| {
                        crate::map::enemies_row(left, assets, fonts, &ids(&enemies), None, PARCHMENT);
                    });
                    let items = l.reward.items();
                    if !items.is_empty() {
                        mid.spawn(Node {
                            column_gap: px(6),
                            align_items: AlignItems::Center,
                            flex_shrink: 0.0,
                            ..default()
                        })
                        .with_children(|right| {
                            for (kind, qty) in items {
                                reward_mini_card(right, assets, fonts, kind, qty);
                            }
                        });
                    }
                });

                event_go(card, fonts, "На старт").observe(
                    move |_: On<PointerClick>,
                          data: Res<EventData>,
                          mut voyage: ResMut<Voyage>,
                          mut requests: MessageWriter<VoyageRequest>| {
                        *voyage = Voyage {
                            stage: None,
                            custom: Some(data.regatta_fight(leg, enemies.clone())),
                            from: Screen::Activities,
                        };
                        requests.write(VoyageRequest);
                    },
                );
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regatta_grows_with_progress_and_changes_rivals() {
        let data = EventData::bundled();
        let game = game_data::GameData::bundled().unwrap();
        let levels = |rec| data.regatta.enemies(0, 0, rec, 0)[0].1;
        assert!(levels(40) > levels(10));
        let rivals: std::collections::HashSet<String> = (0..10)
            .map(|race| data.regatta.enemies(4, 60, 59, race)[1].0.clone())
            .collect();
        assert!(rivals.len() > 3, "боссы финала меняются: {rivals:?}");
        for leg in 0..data.regatta.legs.len() {
            for (id, _) in data.regatta.enemies(leg, 60, 59, 1) {
                assert!(game.enemy(&id).is_some(), "нет врага {id}");
            }
        }
    }
}
