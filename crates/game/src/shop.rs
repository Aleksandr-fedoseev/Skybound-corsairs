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
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Toast, pressable};
use crate::save::{now, today};
use crate::style::{self, CardTier, Look, Skin, UiPopIn};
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
    /// Иконка, крупная подпись количества (`×5`) и тир рисованной гача-карточки.
    pub fn card_spec(&self) -> (&'static str, String, CardTier) {
        if let Some(r) = self.gear_rarity {
            let (tag, tier) = match r {
                3 => ("Легендарное", CardTier::Legendary),
                2 => ("Эпическое", CardTier::Epic),
                1 => ("Редкое", CardTier::Rare),
                _ => ("Обычное", CardTier::Common),
            };
            return ("gear_weapon", tag.to_string(), tier);
        }
        if self.letters > 0 {
            return ("letters", format!("×{}", self.letters), CardTier::Legendary);
        }
        if self.doubloons > 0 {
            return ("doubloons", format!("×{}", self.doubloons), CardTier::Legendary);
        }
        if self.figureheads > 0 {
            return ("figureheads", format!("×{}", self.figureheads), CardTier::Epic);
        }
        if self.storm_cores > 0 {
            return ("storm_cores", format!("×{}", self.storm_cores), CardTier::Epic);
        }
        if self.charts > 0 {
            return ("charts", format!("×{}", self.charts), CardTier::Rare);
        }
        if self.supplies > 0 {
            return ("supplies", format!("×{}", self.supplies), CardTier::Rare);
        }
        if self.journals > 0 {
            return ("journals", format!("×{}", self.journals), CardTier::Rare);
        }
        if self.details > 0 {
            return ("details", format!("×{}", self.details), CardTier::Common);
        }
        if self.planks > 0 {
            return ("planks", format!("×{}", self.planks), CardTier::Common);
        }
        ("silver", format!("×{}", self.silver), CardTier::Common)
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

/// Полноэкранный Рынок в стиле Honkai: живая сцена лавки контрабандиста + 3-колоночная витрина рисованных карточек.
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
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(Color::srgb(0.05, 0.06, 0.11)),
        GlobalZIndex(12),
        UiPopIn::modal(),
    ))
    .with_children(|screen| {
        // 1. ВЕРХНЯЯ ЖИВАЯ СЦЕНА «ЛАВКА КОНТРАБАНДИСТА» (540×304, 16:9)
        screen
            .spawn((
                Node {
                    width: percent(100),
                    height: px(304),
                    flex_shrink: 0.0,
                    overflow: Overflow::clip(),
                    ..default()
                },
                ImageNode::new(assets.load("ui/bg_shop_hero.jpg")),
            ))
            .with_children(|hero| {
                // Мягкое затемнение по нижнему краю для плавного перехода в витрину
                hero.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        bottom: px(0),
                        height: px(84),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.72)),
                    Pickable::IGNORE,
                ));

                // Верхняя панель поверх сцены: Назад + Баланс валюты + Спецкнопка
                hero.spawn(Node {
                    position_type: PositionType::Absolute,
                    top: px(12),
                    left: px(12),
                    right: px(12),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    let mut back = style::action_button(top, fonts, "« Назад", Look::Dark, 38.0, 14.0);
                    pressable(&mut back);
                    back.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<ShopOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = None;
                            rebuild.0 = true;
                        },
                    );

                    top.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|right| {
                        // Капсула актуальных валют
                        let currencies: Vec<(&str, u32)> = match tab {
                            ShopTab::Market => vec![("silver", profile.silver), ("doubloons", profile.doubloons)],
                            ShopTab::Arena => vec![("arena_medals", profile.arena_medals)],
                            ShopTab::Abyss => vec![("abyss_shards", profile.abyss_shards)],
                            ShopTab::Tokens => vec![("corsair_tokens", profile.corsair_tokens)],
                        };
                        right
                            .spawn((
                                Node {
                                    height: px(36),
                                    padding: UiRect::horizontal(px(10)),
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(1.5)),
                                    border_radius: BorderRadius::all(px(18)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.05, 0.07, 0.13, 0.86)),
                                BorderColor::all(style::GLASS_BORDER),
                            ))
                            .with_children(|pill| {
                                style::cost_capsule(pill, assets, fonts, &currencies, 13.0, GOLD);
                            });

                        // Кнопка обновления (Чёрный) или обмена копий (Жетоны)
                        if tab == ShopTab::Market {
                            let can = profile.silver >= data.market_refresh_silver;
                            let mut btn = right.spawn((
                                Node {
                                    height: px(36),
                                    padding: UiRect::horizontal(px(9)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                Skin(if can { Look::Go } else { Look::Off }),
                            ));
                            btn.with_children(|c| {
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
                                let refresh_price = data.market_refresh_silver;
                                pressable(&mut btn);
                                btn.observe(
                                    move |_: On<PointerClick>,
                                          mut pending: ResMut<crate::confirm::PendingPurchase>| {
                                        pending.ask(crate::confirm::PurchasePrompt {
                                            title: "Обновить витрину?".into(),
                                            preview: crate::confirm::Preview::Icon("market"),
                                            qty: None,
                                            costs: vec![("silver", refresh_price)],
                                            confirm_label: "Обновить",
                                            action: crate::confirm::PurchaseAction::ShopRefresh,
                                        });
                                    },
                                );
                            }
                        } else if tab == ShopTab::Tokens {
                            let spare = spare_max_copies(roster, crew);
                            let mut btn = style::action_button(
                                right,
                                fonts,
                                if spare > 0 { format!("+{spare}") } else { "6 звёзд".to_string() },
                                if spare > 0 { Look::Go } else { Look::Off },
                                36.0,
                                12.5,
                            );
                            if spare > 0 {
                                pressable(&mut btn);
                                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached(exchange_copies);
                                });
                            }
                        }
                    });
                });

                // Вкладки 4 лавок по нижнему краю сцены
                hero.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: px(12),
                    right: px(12),
                    bottom: px(10),
                    column_gap: px(6),
                    ..default()
                })
                .with_children(|row| {
                    for (t, ico, label) in [
                        (ShopTab::Market, "market", "Рынок"),
                        (ShopTab::Arena, "arena_medals", "Арена"),
                        (ShopTab::Abyss, "abyss_shards", "Бездна"),
                        (ShopTab::Tokens, "corsair_tokens", "Корсар"),
                    ] {
                        let active = t == tab;
                        let mut b = row.spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                height: px(40),
                                column_gap: px(5),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Skin(if active { Look::TabOn } else { Look::TabOff }),
                        ));
                        b.with_children(|c| {
                            c.spawn(style::icon(assets, ico, 20.0));
                            c.spawn(style::heading(
                                fonts,
                                label,
                                13.0,
                                if active { Color::WHITE } else { PARCHMENT },
                            ));
                        });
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
            });

        // 2. НИЖНЯЯ ЗОНА: ЧИСТАЯ 3-КОЛОНОЧНАЯ ГАЧА-ВИТРИНА РИСОВАННЫХ КАРТОЧЕК (НОЛЬ ТЕКСТОВЫХ СТЕН!)
        screen
            .spawn(Node {
                flex_grow: 1.0,
                min_height: px(0),
                padding: UiRect::new(px(12), px(12), px(12), px(14)),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|body| {
                style::scroll_area(body, 10.0).with_children(|list| {
                    list.spawn(Node {
                        display: Display::Grid,
                        width: percent(100),
                        grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
                        column_gap: px(10),
                        row_gap: px(10),
                        ..default()
                    })
                    .with_children(|grid| {
                        for offer in &offers {
                            let bought = view.bought(tab, &offer.id);
                            let left = offer.limit.saturating_sub(bought);
                            let have = currency_have(profile, &offer.currency);
                            let can = left > 0 && have >= offer.price;
                            let (icon_id, qty_label, tier) = offer.reward.card_spec();
                            let qty_font = if qty_label.chars().count() > 6 {
                                13.5
                            } else {
                                17.0
                            };

                            let mut card = grid.spawn((
                                Node {
                                    width: percent(100),
                                    height: px(202),
                                    padding: UiRect::new(px(12), px(12), px(12), px(40)),
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                    ImageNode {
                                        image: assets.load(tier.file()),
                                        image_mode: NodeImageMode::Stretch,
                                        visual_box: VisualBox::BorderBox,
                                        color: if left == 0 {
                                            Color::srgba(0.45, 0.45, 0.50, 0.72)
                                        } else {
                                            Color::WHITE
                                        },
                                        ..default()
                                    },
                                ));

                                card.with_children(|c| {
                                    // Верхняя строка: только компактный счётчик остатка
                                    c.spawn(Node {
                                        width: percent(100),
                                        justify_content: JustifyContent::FlexEnd,
                                        ..default()
                                    })
                                    .with_child((
                                        Node {
                                            padding: UiRect::axes(px(6), px(1)),
                                            border_radius: BorderRadius::all(px(6)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.72)),
                                        Pickable::IGNORE,
                                    ))
                                    .with_children(|pill| {
                                        pill.spawn(style::heading(
                                            fonts,
                                            format!("{left}/{}", offer.limit),
                                            10.5,
                                            if left > 0 { PARCHMENT } else { style::COST_RED },
                                        ));
                                    });

                                    // Центр: ОГРОМНАЯ сочная иконка + крупное количество `×5`
                                    c.spawn(Node {
                                        flex_grow: 1.0,
                                        flex_direction: FlexDirection::Column,
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        row_gap: px(2),
                                        ..default()
                                    })
                                    .with_children(|mid| {
                                        mid.spawn((
                                            Node {
                                                width: px(74),
                                                height: px(74),
                                                ..default()
                                            },
                                            ImageNode {
                                                image: assets.load(format!("ui/icon_{icon_id}.png")),
                                                color: if left == 0 {
                                                    Color::srgba(0.5, 0.5, 0.55, 0.65)
                                                } else {
                                                    Color::WHITE
                                                },
                                                ..default()
                                            },
                                            Pickable::IGNORE,
                                        ));
                                        mid.spawn((
                                            Text::new(qty_label.clone()),
                                            fonts.display(qty_font),
                                            TextColor(if left > 0 { Color::WHITE } else { style::TEXT_DIM }),
                                            TextShadow {
                                                offset: Vec2::new(0.0, 2.0),
                                                color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                                            },
                                            Pickable::IGNORE,
                                        ));
                                    });

                                    // Нижняя тёмная полоса карточки строго по текстуре (`82.5%..96.5%`).
                                    style::gacha_footer(c).with_children(|bot| {
                                        if left == 0 {
                                            bot.spawn(style::heading(fonts, "ПРОДАНО", 11.5, style::TEXT_DIM));
                                        } else {
                                            let price_col = if have >= offer.price {
                                                GOLD
                                            } else {
                                                style::COST_RED
                                            };
                                            style::cost_capsule(
                                                bot,
                                                assets,
                                                fonts,
                                                &[(offer.currency.as_str(), offer.price)],
                                                12.0,
                                                price_col,
                                            );
                                        }
                                    });
                                });

                                if can {
                                    let id = offer.id.clone();
                                    let title = offer.name.clone();
                                    let qty_confirm = qty_label.clone();
                                    let currency: &'static str = match offer.currency.as_str() {
                                        "silver" => "silver",
                                        "doubloons" => "doubloons",
                                        "arena_medals" => "arena_medals",
                                        "abyss_shards" => "abyss_shards",
                                        "corsair_tokens" => "corsair_tokens",
                                        _ => "silver",
                                    };
                                    let price = offer.price;
                                    pressable(&mut card);
                                    style::hover_lift(&mut card);
                                    card.observe(
                                        move |_: On<PointerClick>,
                                              mut pending: ResMut<crate::confirm::PendingPurchase>| {
                                            pending.ask(crate::confirm::PurchasePrompt {
                                                title: title.clone(),
                                                preview: crate::confirm::Preview::Icon(icon_id),
                                                qty: Some(qty_confirm.clone()),
                                                costs: vec![(currency, price)],
                                                confirm_label: "Купить",
                                                action: crate::confirm::PurchaseAction::ShopOffer {
                                                    tab,
                                                    id: id.clone(),
                                                },
                                            });
                                        },
                                    );
                                }
                        }
                    });
                });
            });
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn do_buy(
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
        Ok(_) => {
            sfx.write(Sfx("coin"));
            deeds.write(Deed("shop_buy"));
            rebuild.0 = true;
        }
        Err(msg) => toast.show(msg),
    }
}

pub(crate) fn refresh_market(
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
    let (copies, _tokens) = convert_spare_copies(&mut roster, &crew, &data, &mut profile);
    if copies == 0 {
        toast.show("Нет лишних копий у героев 6 звёзд");
        return;
    }
    sfx.write(Sfx("coin"));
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
