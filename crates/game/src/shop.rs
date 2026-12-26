//! Рынок и магазины валют: Чёрный рынок, Магазин Арены, Магазин Бездны, Обмен копий.
//!
//! Витрина в виде двухколоночной сетки карточек с иконками товаров, лимитами и капсулами цен,
//! внутри прокручиваемого витражного окна Sky-Aether.

use std::collections::HashMap;

use battle_core::Rng;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::contracts::Deed;
use crate::crew::{CrewData, Roster};
use crate::gear::{Gear, GearData};
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Toast, pressable, text};
use crate::save::{now, today};
use crate::storage::rarity_color;
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct ShopData {
    pub market_daily_count: usize,
    pub market_refresh_silver: u32,
    pub duplicate_tokens_per_copy: u32,
    pub market_pool: Vec<ShopOffer>,
    pub arena_shop: Vec<ShopOffer>,
    pub abyss_shop: Vec<ShopOffer>,
    pub token_shop: Vec<ShopOffer>,
}

#[derive(Clone, Deserialize)]
pub struct ShopOffer {
    pub id: String,
    pub name: String,
    pub currency: String,
    pub price: u32,
    pub limit: u32,
    pub reward: OfferReward,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct OfferReward {
    pub silver: u32,
    pub planks: u32,
    pub ether: u32,
    pub doubloons: u32,
    pub journals: u32,
    pub charts: u32,
    pub figureheads: u32,
    pub details: u32,
    pub storm_cores: u32,
    pub supplies: u32,
    pub letters: u32,
    pub gear_rarity: Option<usize>,
}

impl OfferReward {
    /// Основная иконка и цвет рамки для карточки витрины.
    pub fn visual(&self) -> (&'static str, Color) {
        if let Some(r) = self.gear_rarity {
            return ("gear_weapon", rarity_color(r));
        }
        if self.letters > 0 {
            return ("letters", Color::srgb(0.95, 0.72, 0.28));
        }
        if self.figureheads > 0 {
            return ("figureheads", Color::srgb(0.76, 0.44, 0.92));
        }
        if self.storm_cores > 0 {
            return ("storm_cores", Color::srgb(0.32, 0.78, 0.96));
        }
        if self.doubloons > 0 {
            return ("doubloons", GOLD);
        }
        if self.charts > 0 {
            return ("charts", Color::srgb(0.38, 0.80, 0.60));
        }
        if self.details > 0 {
            return ("details", Color::srgb(0.72, 0.76, 0.84));
        }
        if self.supplies > 0 {
            return ("supplies", Color::srgb(0.90, 0.56, 0.28));
        }
        if self.journals > 0 {
            return ("journals", Color::srgb(0.45, 0.72, 0.94));
        }
        if self.planks > 0 {
            return ("planks", Color::srgb(0.76, 0.56, 0.34));
        }
        ("silver", Color::srgb(0.76, 0.82, 0.90))
    }
}

impl ShopData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/shop.json"))
            .expect("data/shop.json корректен")
    }

    pub fn market_offers(&self, day: u64, refresh: u32) -> Vec<&ShopOffer> {
        let mut pool: Vec<&ShopOffer> = self.market_pool.iter().collect();
        let mut rng = Rng::new(
            day.wrapping_mul(1_000_033) ^ (refresh as u64).wrapping_mul(97_331) ^ 0xA5A5,
        );
        let mut out = Vec::new();
        let count = self.market_daily_count.min(pool.len());
        for _ in 0..count {
            let idx = (rng.next_u64() as usize) % pool.len();
            out.push(pool.swap_remove(idx));
        }
        out
    }

    pub fn offers_for(&self, tab: ShopTab, day: u64, refresh: u32) -> Vec<&ShopOffer> {
        match tab {
            ShopTab::Market => self.market_offers(day, refresh),
            ShopTab::Arena => self.arena_shop.iter().collect(),
            ShopTab::Abyss => self.abyss_shop.iter().collect(),
            ShopTab::Tokens => self.token_shop.iter().collect(),
        }
    }

    pub fn find_offer(&self, tab: ShopTab, id: &str, day: u64, refresh: u32) -> Option<&ShopOffer> {
        self.offers_for(tab, day, refresh)
            .into_iter()
            .find(|o| o.id == id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShopTab {
    Market,
    Arena,
    Abyss,
    Tokens,
}

#[derive(Resource, Default)]
pub struct ShopOpen(pub Option<ShopTab>);

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct ShopState {
    pub day: u64,
    pub market_refresh: u32,
    pub week: u64,
    #[serde(default)]
    pub market_bought: HashMap<String, u32>,
    #[serde(default)]
    pub weekly_bought: HashMap<String, u32>,
}

impl ShopState {
    pub fn roll(&mut self, day: u64, week: u64) {
        if self.day != day {
            self.day = day;
            self.market_refresh = 0;
            self.market_bought.clear();
        }
        if self.week != week {
            self.week = week;
            self.weekly_bought.clear();
        }
    }

    pub fn bought(&self, tab: ShopTab, id: &str) -> u32 {
        match tab {
            ShopTab::Market => self.market_bought.get(id).copied().unwrap_or(0),
            _ => self.weekly_bought.get(id).copied().unwrap_or(0),
        }
    }

    fn record_buy(&mut self, tab: ShopTab, id: &str) {
        let map = match tab {
            ShopTab::Market => &mut self.market_bought,
            _ => &mut self.weekly_bought,
        };
        *map.entry(id.to_string()).or_default() += 1;
    }
}

pub fn currency_have(profile: &Profile, currency: &str) -> u32 {
    match currency {
        "silver" => profile.silver,
        "doubloons" => profile.doubloons,
        "arena_medals" => profile.arena_medals,
        "abyss_shards" => profile.abyss_shards,
        "corsair_tokens" => profile.corsair_tokens,
        _ => 0,
    }
}

fn spend_currency(profile: &mut Profile, currency: &str, amount: u32) -> bool {
    let slot = match currency {
        "silver" => &mut profile.silver,
        "doubloons" => &mut profile.doubloons,
        "arena_medals" => &mut profile.arena_medals,
        "abyss_shards" => &mut profile.abyss_shards,
        "corsair_tokens" => &mut profile.corsair_tokens,
        _ => return false,
    };
    if *slot < amount {
        return false;
    }
    *slot -= amount;
    true
}

#[allow(clippy::too_many_arguments)]
pub fn buy_offer(
    state: &mut ShopState,
    data: &ShopData,
    tab: ShopTab,
    id: &str,
    profile: &mut Profile,
    gear: &mut Gear,
    gear_data: &GearData,
    day: u64,
    week: u64,
    rng: &mut Rng,
) -> Result<String, &'static str> {
    state.roll(day, week);
    let offer = data
        .find_offer(tab, id, state.day, state.market_refresh)
        .ok_or("Товар больше не доступен")?;
    if state.bought(tab, id) >= offer.limit {
        return Err("Лимит покупок исчерпан");
    }
    if !spend_currency(profile, &offer.currency, offer.price) {
        return Err("Недостаточно валюты");
    }
    let r = &offer.reward;
    profile.silver += r.silver;
    profile.planks += r.planks;
    profile.ether += r.ether;
    profile.doubloons += r.doubloons;
    profile.journals += r.journals;
    profile.charts += r.charts;
    profile.figureheads += r.figureheads;
    profile.details += r.details;
    profile.storm_cores += r.storm_cores;
    profile.supplies += r.supplies;
    profile.letters += r.letters;
    let mut note = format!("Куплено: {}", offer.name);
    if let Some(rarity) = r.gear_rarity {
        let slot = (rng.next_u64() as usize) % gear_data.slots.len();
        let item = gear_data.make(slot, rarity.min(gear_data.rarities.len() - 1), rng);
        note = format!(
            "Получено: {} ({})",
            gear_data.slots[slot].name,
            gear_data.describe(&item)
        );
        gear.add(item);
    }
    state.record_buy(tab, id);
    Ok(note)
}

pub fn spare_max_copies(roster: &Roster, crew: &CrewData) -> u32 {
    let max = crew.max_stars();
    roster
        .owned()
        .into_iter()
        .filter(|id| roster.stars(id) >= max)
        .map(|id| roster.copies(&id))
        .sum()
}

pub fn convert_spare_copies(
    roster: &mut Roster,
    crew: &CrewData,
    data: &ShopData,
    profile: &mut Profile,
) -> (u32, u32) {
    let max = crew.max_stars();
    let mut copies = 0;
    for id in roster.owned() {
        if roster.stars(&id) >= max {
            let n = roster.copies(&id);
            if n > 0 {
                roster.take_copies(&id, n);
                copies += n;
            }
        }
    }
    let tokens = copies * data.duplicate_tokens_per_copy;
    profile.corsair_tokens += tokens;
    (copies, tokens)
}

pub fn plugin(app: &mut App) {
    let initial = match std::env::var("SKYBOUND_MODAL").as_deref() {
        Ok("shop") => Some(ShopTab::Market),
        Ok("shop_arena") => Some(ShopTab::Arena),
        Ok("shop_abyss") => Some(ShopTab::Abyss),
        Ok("shop_tokens") => Some(ShopTab::Tokens),
        _ => None,
    };
    app.insert_resource(ShopData::bundled())
        .init_resource::<ShopState>()
        .insert_resource(ShopOpen(initial));
}

/// Кнопка «Рынок» слева на главной (4-я кнопка, под Складом).
pub fn button(root: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(292),
            left: px(10),
            width: px(84),
            height: px(62),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(Look::TabOff),
    ));
    b.with_children(|c| {
        c.spawn(style::icon(assets, "market", 32.0));
        c.spawn(style::heading(fonts, "Рынок", 13.0, PARCHMENT));
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<ShopOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(ShopTab::Market);
            rebuild.0 = true;
        },
    );
}

/// Витражная панель Рынка с 2-колоночной витриной карточек и прокруткой.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: ShopTab,
    data: &ShopData,
    state: &ShopState,
    profile: &Profile,
    roster: &Roster,
    crew: &CrewData,
) {
    let mut view = state.clone();
    view.roll(today(), crate::events::week());
    let offers = data.offers_for(tab, view.day, view.market_refresh);

    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(12), px(12), px(64), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.62)),
        GlobalZIndex(12),
    ))
    .with_children(|shade| {
        shade
            .spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: px(0),
                    padding: UiRect::axes(px(14), px(14)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                },
                Skin(Look::Tile),
            ))
            .with_children(|p| {
                // Шапка
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|t| {
                        t.spawn(style::icon(assets, "market", 28.0));
                        t.spawn(style::heading(fonts, "Рынок корсаров", 19.5, style::GLASS_GOLD));
                    });
                    let mut close = style::action_button(hdr, fonts, "×", Look::Dark, 34.0, 19.0);
                    pressable(&mut close);
                    close.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<ShopOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = None;
                            rebuild.0 = true;
                        },
                    );
                });

                // Вкладки 4 магазинов
                p.spawn(Node {
                    column_gap: px(5),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    for (t, label) in [
                        (ShopTab::Market, "Чёрный"),
                        (ShopTab::Arena, "Арена"),
                        (ShopTab::Abyss, "Бездна"),
                        (ShopTab::Tokens, "Жетоны"),
                    ] {
                        let active = t == tab;
                        let mut b = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                height: px(38),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Skin(if active { Look::TabOn } else { Look::TabOff }),
                        ));
                        b.with_child(style::heading(
                            fonts,
                            label,
                            13.5,
                            if active { Color::WHITE } else { PARCHMENT },
                        ));
                        pressable(&mut b);
                        b.observe(
                            move |_: On<PointerClick>,
                                  mut open: ResMut<ShopOpen>,
                                  mut rebuild: ResMut<MenuRebuild>| {
                                open.0 = Some(t);
                                rebuild.0 = true;
                            },
                        );
                    }
                });

                // Панель баланса текущей валюты + спецдействие
                p.spawn((
                    Node {
                        padding: UiRect::axes(px(12), px(8)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|bar| match tab {
                    ShopTab::Market => {
                        bar.spawn(text(
                            fonts,
                            "Скидки дня · сброс в 00:00 UTC",
                            false,
                            12.0,
                            style::TEXT_DIM,
                        ));
                        let can = profile.silver >= data.market_refresh_silver;
                        let mut btn = bar.spawn((
                            Node {
                                height: px(34),
                                padding: UiRect::horizontal(px(10)),
                                column_gap: px(6),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Skin(if can { Look::Dark } else { Look::Off }),
                        ));
                        btn.with_children(|c| {
                            c.spawn(style::heading(fonts, "Обновить", 12.0, PARCHMENT));
                            style::cost_capsule(
                                c,
                                assets,
                                fonts,
                                &[("silver", data.market_refresh_silver)],
                                11.5,
                                if can { Color::WHITE } else { style::COST_RED },
                            );
                        });
                        if can {
                            pressable(&mut btn);
                            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached(refresh_market);
                            });
                        }
                    }
                    ShopTab::Arena => {
                        bar.spawn(Node {
                            column_gap: px(7),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(style::icon(assets, "arena_medals", 26.0));
                            r.spawn(style::heading(
                                fonts,
                                format!("Медали Арены: {}", profile.arena_medals),
                                14.5,
                                GOLD,
                            ));
                        });
                        style::tag(
                            bar,
                            fonts,
                            "За бои Арены",
                            Color::srgba(0.35, 0.14, 0.14, 0.65),
                            Color::srgba(0.84, 0.36, 0.32, 0.55),
                            PARCHMENT,
                        );
                    }
                    ShopTab::Abyss => {
                        bar.spawn(Node {
                            column_gap: px(7),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(style::icon(assets, "abyss_shards", 26.0));
                            r.spawn(style::heading(
                                fonts,
                                format!("Осколки Бездны: {}", profile.abyss_shards),
                                14.5,
                                Color::srgb(0.42, 0.88, 0.98),
                            ));
                        });
                        style::tag(
                            bar,
                            fonts,
                            "За этажи Бездны",
                            Color::srgba(0.10, 0.28, 0.38, 0.65),
                            Color::srgba(0.36, 0.78, 0.94, 0.55),
                            PARCHMENT,
                        );
                    }
                    ShopTab::Tokens => {
                        bar.spawn(Node {
                            column_gap: px(7),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(style::icon(assets, "corsair_tokens", 26.0));
                            r.spawn(style::heading(
                                fonts,
                                format!("Жетоны: {}", profile.corsair_tokens),
                                14.5,
                                Color::srgb(0.88, 0.66, 1.0),
                            ));
                        });
                        let spare = spare_max_copies(roster, crew);
                        let mut btn = style::action_button(
                            bar,
                            fonts,
                            if spare > 0 {
                                format!("Обменять {spare} коп.")
                            } else {
                                "Нет копий 6 зв.".to_string()
                            },
                            if spare > 0 { Look::Go } else { Look::Off },
                            32.0,
                            12.0,
                        );
                        if spare > 0 {
                            pressable(&mut btn);
                            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached(exchange_copies);
                            });
                        }
                    }
                });

                // Прокручиваемая 2-колоночная витрина карточек
                style::scroll_area(p, 10.0).with_children(|scroll| {
                    scroll
                        .spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: px(10),
                            row_gap: px(10),
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        })
                        .with_children(|grid| {
                            for offer in offers {
                                let bought = view.bought(tab, &offer.id);
                                let left = offer.limit.saturating_sub(bought);
                                let have = currency_have(profile, &offer.currency);
                                let can = left > 0 && have >= offer.price;
                                let (icon_id, accent) = offer.reward.visual();

                                grid.spawn((
                                    Node {
                                        width: percent(48.5),
                                        padding: UiRect::axes(px(10), px(10)),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: px(8),
                                        border: UiRect::all(px(1.5)),
                                        border_radius: BorderRadius::all(px(12)),
                                        ..default()
                                    },
                                    BackgroundColor(style::GLASS_SUB),
                                    BorderColor::all(if left > 0 {
                                        accent.with_alpha(0.62)
                                    } else {
                                        style::GLASS_BORDER_SOFT
                                    }),
                                ))
                                .with_children(|card| {
                                    // Бейдж остатка в правом верхнем углу
                                    card.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            top: px(6),
                                            right: px(6),
                                            padding: UiRect::axes(px(6), px(1)),
                                            border_radius: BorderRadius::all(px(6)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.78)),
                                        Pickable::IGNORE,
                                    ))
                                    .with_child(style::heading(
                                        fonts,
                                        format!("{left}/{}", offer.limit),
                                        11.0,
                                        if left > 0 { PARCHMENT } else { style::COST_RED },
                                    ));

                                    // Иконка товара в подсвеченной рамке
                                    card.spawn((
                                        Node {
                                            width: px(58),
                                            height: px(58),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(px(1.5)),
                                            border_radius: BorderRadius::all(px(12)),
                                            ..default()
                                        },
                                        BackgroundColor(accent.with_alpha(0.18)),
                                        BorderColor::all(accent.with_alpha(0.70)),
                                    ))
                                    .with_child(style::icon(assets, icon_id, 46.0));

                                    // Название товара (по центру)
                                    card.spawn((
                                        Text::new(&offer.name),
                                        fonts.text(true, 12.5),
                                        TextColor(if left > 0 { Color::WHITE } else { style::TEXT_DIM }),
                                        TextLayout::justify(Justify::Center),
                                        Pickable::IGNORE,
                                    ));

                                    // Кнопка покупки с капсулой цены
                                    let mut btn = card.spawn((
                                        Node {
                                            width: percent(100),
                                            height: px(36),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        Skin(if can { Look::Go } else { Look::Off }),
                                    ));
                                    btn.with_children(|c| {
                                        if left == 0 {
                                            c.spawn(style::heading(
                                                fonts,
                                                "Распродано",
                                                12.0,
                                                style::TEXT_DIM,
                                            ));
                                        } else {
                                            let price_color = if have >= offer.price {
                                                Color::WHITE
                                            } else {
                                                style::COST_RED
                                            };
                                            style::cost_capsule(
                                                c,
                                                assets,
                                                fonts,
                                                &[(offer.currency.as_str(), offer.price)],
                                                12.5,
                                                price_color,
                                            );
                                        }
                                    });
                                    if can {
                                        let id = offer.id.clone();
                                        pressable(&mut btn);
                                        btn.observe(
                                            move |_: On<PointerClick>, mut commands: Commands| {
                                                commands
                                                    .run_system_cached_with(do_buy, (tab, id.clone()));
                                            },
                                        );
                                    }
                                });
                            }
                        });
                });
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn do_buy(
    In((tab, id)): In<(ShopTab, String)>,
    data: Res<ShopData>,
    mut state: ResMut<ShopState>,
    mut profile: ResMut<Profile>,
    mut gear: ResMut<Gear>,
    gear_data: Res<GearData>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
) {
    let mut rng = Rng::new(now() ^ ((gear.next_id as u64) << 17) ^ (state.market_refresh as u64));
    match buy_offer(
        &mut state,
        &data,
        tab,
        &id,
        &mut profile,
        &mut gear,
        &gear_data,
        today(),
        crate::events::week(),
        &mut rng,
    ) {
        Ok(msg) => {
            toast.show(&msg);
            sfx.write(Sfx("coin"));
            deeds.write(Deed("shop_buy"));
            rebuild.0 = true;
        }
        Err(msg) => toast.show(msg),
    }
}

fn refresh_market(
    data: Res<ShopData>,
    mut state: ResMut<ShopState>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    state.roll(today(), crate::events::week());
    if profile.silver < data.market_refresh_silver {
        toast.show("Не хватает серебра для обновления");
        return;
    }
    profile.silver -= data.market_refresh_silver;
    state.market_refresh += 1;
    state.market_bought.clear();
    sfx.write(Sfx("click"));
    toast.show("Ассортимент Чёрного рынка обновлён!");
    rebuild.0 = true;
}

fn exchange_copies(
    mut roster: ResMut<Roster>,
    crew: Res<CrewData>,
    data: Res<ShopData>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (copies, tokens) = convert_spare_copies(&mut roster, &crew, &data, &mut profile);
    if copies == 0 {
        toast.show("Нет лишних копий у героев 6 зв.");
        return;
    }
    sfx.write(Sfx("coin"));
    toast.show(&format!(
        "Обменено копий: {copies} → +{tokens} жетонов корсара"
    ));
    rebuild.0 = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn black_market_rotates_and_enforces_limits() {
        let data = ShopData::bundled();
        let mut state = ShopState::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        profile.silver = 50_000;
        profile.doubloons = 5_000;
        let mut gear = Gear::default();
        let gear_data = GearData::bundled();
        let mut rng = Rng::new(42);

        let offers = data.market_offers(100, 0);
        assert_eq!(offers.len(), data.market_daily_count);
        let first = offers[0];
        for _ in 0..first.limit {
            assert!(buy_offer(
                &mut state,
                &data,
                ShopTab::Market,
                &first.id,
                &mut profile,
                &mut gear,
                &gear_data,
                100,
                14,
                &mut rng
            )
            .is_ok());
        }
        assert!(buy_offer(
            &mut state,
            &data,
            ShopTab::Market,
            &first.id,
            &mut profile,
            &mut gear,
            &gear_data,
            100,
            14,
            &mut rng
        )
        .is_err());
    }

    #[test]
    fn arena_and_abyss_shops_grant_set_gear() {
        let data = ShopData::bundled();
        let mut state = ShopState::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        profile.arena_medals = 500;
        profile.abyss_shards = 500;
        let mut gear = Gear::default();
        let gear_data = GearData::bundled();
        let mut rng = Rng::new(7);

        let msg = buy_offer(
            &mut state,
            &data,
            ShopTab::Arena,
            "a_legend",
            &mut profile,
            &mut gear,
            &gear_data,
            10,
            2,
            &mut rng,
        )
        .unwrap();
        assert!(msg.contains("Получено"));
        assert_eq!(gear.items.len(), 1);
        assert_eq!(gear.items[0].rarity, crate::gear::LEGENDARY);
        assert!(gear.items[0].set.is_some());
    }
}
