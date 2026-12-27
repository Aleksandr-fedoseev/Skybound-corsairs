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
    app.insert_resource(EventData::bundled())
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
    go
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
    // 0. Парящий остров Ярмарки
    col.spawn(Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        margin: UiRect::bottom(px(-6)),
        ..default()
    })
    .with_child((
        Node {
            width: px(148),
            height: px(150),
            ..default()
        },
        ImageNode::new(assets.load("ui/island_event.png")),
        style::UiFloat::new(0.1, 4.5),
        Pickable::IGNORE,
    ));

    // Компактная шапка Ярмарки.
    style::glass_card(col).with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            row.spawn(style::heading(
                fonts,
                "Обмены недели",
                17.5,
                style::GLASS_GOLD,
            ));
            style::tag(
                row,
                fonts,
                days_left(week_left()),
                Color::srgba(0.45, 0.15, 0.15, 0.78),
                Color::srgba(0.86, 0.36, 0.32, 0.72),
                Color::srgb(1.0, 0.86, 0.82),
            );
        });
    });

    for offer in &fair.offers {
        let left = offer.limit.saturating_sub(week_events.bought(&offer.id));
        let affordable = offer.give.affordable(profile);
        let can = left > 0 && affordable;
        style::glass_card_styled(
            col,
            if can {
                style::GLASS_BORDER
            } else {
                style::GLASS_BORDER_SOFT
            },
            Color::srgba(0.0, 0.0, 0.0, 0.36),
        )
        .with_children(|c| {
            c.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                row.spawn(style::heading(fonts, offer.text.clone(), 15.0, Color::WHITE));
                style::tag(
                    row,
                    fonts,
                    format!("{left}/{}", offer.limit),
                    style::GLASS_SUB,
                    if left > 0 {
                        style::GLASS_BORDER_SOFT
                    } else {
                        Color::srgba(0.45, 0.45, 0.50, 0.30)
                    },
                    if left > 0 { PARCHMENT } else { style::TEXT_DIM },
                );
            });

            c.spawn(Node {
                column_gap: px(8),
                row_gap: px(6),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        padding: UiRect::axes(px(10), px(5)),
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(9)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|deal| {
                    style::costs(
                        deal,
                        assets,
                        fonts,
                        &offer.give.items(),
                        14.0,
                        if affordable {
                            PARCHMENT
                        } else {
                            style::COST_RED
                        },
                    );
                    deal.spawn(style::heading(fonts, "»", 18.0, GOLD));
                    if offer.get.copies > 0 {
                        deal.spawn(style::heading(fonts, "копия героя", 14.0, GOLD));
                    } else {
                        style::costs(deal, assets, fonts, &offer.get.items(), 14.0, style::GLASS_GOLD);
                    }
                });

                if offer.get.copies == 0 {
                    trade_button(row, fonts, "Обменять", can, (offer.id.clone(), None));
                }
            });

            // Выбор героя для копии — аккуратная сетка медальонов вместо кучи текстовых кнопок.
            if offer.get.copies > 0 {
                c.spawn(Node {
                    column_gap: px(8),
                    row_gap: px(8),
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|grid| {
                    for (id, name) in owned {
                        let trade = (offer.id.clone(), Some(id.clone()));
                        let mut pick = grid.spawn((
                            Node {
                                width: px(84),
                                height: px(106),
                                padding: UiRect::new(px(4), px(4), px(10), px(7)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            ImageNode {
                                image: assets.load(if can {
                                    style::CardTier::Legendary.file()
                                } else {
                                    style::CardTier::Common.file()
                                }),
                                image_mode: NodeImageMode::Stretch,
                                color: if can {
                                    Color::WHITE
                                } else {
                                    Color::srgba(0.6, 0.6, 0.65, 0.72)
                                },
                                ..default()
                            },
                        ));
                        pick.with_children(|item| {
                            item.spawn(style::medallion(assets, id, 52.0, !can));
                            item.spawn(text(
                                fonts,
                                name.clone(),
                                true,
                                11.5,
                                if can { Color::WHITE } else { style::TEXT_DIM },
                            ));
                        });
                        if can {
                            pressable(&mut pick);
                            style::hover_lift(&mut pick);
                            pick.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached_with(trade_act, trade.clone());
                            });
                        }
                    }
                });
            }
        });
    }
}

fn trade_button(
    row: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    label: &str,
    active: bool,
    trade: (String, Option<String>),
) {
    let mut button = style::action_button(
        row,
        fonts,
        label,
        if active { Look::Go } else { Look::Off },
        38.0,
        14.0,
    );
    if active {
        pressable(&mut button);
        button.observe(move |_: On<PointerClick>, mut commands: Commands| {
            commands.run_system_cached_with(trade_act, trade.clone());
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn trade_act(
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

    // 0. Парящий остров Регаты
    col.spawn(Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        margin: UiRect::bottom(px(-6)),
        ..default()
    })
    .with_child((
        Node {
            width: px(154),
            height: px(156),
            ..default()
        },
        ImageNode::new(assets.load("ui/island_event.png")),
        style::UiFloat::new(0.3, 5.0),
        Pickable::IGNORE,
    ));

    // 1. Компактная шапка Регаты с 5-узловым маршрутом и правилом «Ульты ×2».
    style::glass_card(col).with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            row.spawn(style::heading(
                fonts,
                if leg < total {
                    format!("Этап {} / {total}", leg + 1)
                } else {
                    "Финиш!".to_string()
                },
                18.0,
                style::GLASS_GOLD,
            ));
            row.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|tags| {
                style::tag(
                    tags,
                    fonts,
                    format!("Ульты ×{}", regatta.energy_rate),
                    Color::srgba(0.10, 0.28, 0.42, 0.88),
                    style::GLASS_CYAN,
                    Color::WHITE,
                );
                style::tag(
                    tags,
                    fonts,
                    days_left(week_left()),
                    Color::srgba(0.45, 0.15, 0.15, 0.78),
                    Color::srgba(0.86, 0.36, 0.32, 0.72),
                    Color::srgb(1.0, 0.86, 0.82),
                );
            });
        });

        // Связанный маршрут этапов 1 → 5.
        card.spawn(Node {
            align_items: AlignItems::Center,
            padding: UiRect::vertical(px(2)),
            ..default()
        })
        .with_children(|track| {
            for i in 0..total {
                let done = i < leg;
                let current = i == leg;
                let (bg, border, fg) = if done {
                    (
                        Color::srgb(0.76, 0.56, 0.18),
                        style::GLASS_GOLD,
                        Color::WHITE,
                    )
                } else if current {
                    (
                        Color::srgba(0.12, 0.34, 0.46, 0.95),
                        style::GLASS_CYAN,
                        Color::WHITE,
                    )
                } else {
                    (style::GLASS_SUB, style::GLASS_BORDER_SOFT, style::TEXT_DIM)
                };
                track
                    .spawn((
                        Node {
                            width: px(30),
                            height: px(30),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(if current { 2.0 } else { 1.5 })),
                            border_radius: BorderRadius::MAX,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(bg),
                        BorderColor::all(border),
                    ))
                    .with_child(style::heading(fonts, (i + 1).to_string(), 14.0, fg));
                if i + 1 < total {
                    track.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: px(2),
                            ..default()
                        },
                        BackgroundColor(if done {
                            style::GLASS_GOLD
                        } else {
                            style::GLASS_BORDER_SOFT
                        }),
                    ));
                }
            }
        });
    });

    // 2. Карточка текущего этапа гонки.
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
                    18.0,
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
            style::glass_card(col).with_children(|card| {
                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(style::heading(
                        fonts,
                        format!("Гонка {}", leg + 1),
                        16.5,
                        Color::WHITE,
                    ));
                    row.spawn((
                        Node {
                            padding: UiRect::axes(px(10), px(4)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(style::GLASS_SUB),
                        BorderColor::all(style::GLASS_BORDER_SOFT),
                    ))
                    .with_children(|box_| {
                        style::costs(box_, assets, fonts, &l.reward.items(), 14.0, Color::WHITE);
                    });
                });

                crate::map::enemies_row(card, assets, fonts, &ids(&enemies), None, PARCHMENT);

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
