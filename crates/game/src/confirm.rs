//! Единое минималистичное окно подтверждения покупок для всех лавок, ярмарки, верфи и найма.
//!
//! Вызывается из любого экрана через ресурс [`PendingPurchase`]: показывает иконку/портрет товара,
//! количество, цену и две понятные кнопки — «Отмена» и «Купить».

use bevy::prelude::*;

use crate::menu::{GOLD, PARCHMENT, pressable};
use crate::style::{self, CardTier, Look, Skin};
use crate::view::Fonts;

/// Что показать в превью окна подтверждения.
#[derive(Clone)]
pub enum Preview {
    /// Иконка ресурса (`ui/icon_<kind>.png`).
    Icon(&'static str),
    /// Поясной портрет героя (`ui/full_<id>.png`).
    Hero(String),
    /// Прямой путь к ассету (например, корпус корабля или герб).
    Image(String),
}

/// Действие, которое выполнится после нажатия «Купить».
#[derive(Clone)]
pub enum PurchaseAction {
    ShopOffer {
        tab: crate::shop::ShopTab,
        id: String,
    },
    ShopRefresh,
    FairOffer {
        offer_id: String,
        hero: Option<String>,
    },
    ClanShopOffer(String),
    ClanCreate,
    ClanDonate(String),
    ShipBuy(String),
    ShipTune {
        slot: u8,
        idx: usize,
    },
    ShipTuneUpgrade {
        slot: u8,
        idx: usize,
    },
    ShipSpeedup,
    ArenaRefresh,
    TavernHire(crate::tavern::HireAction),
}

/// Описание ожидающей подтверждения покупки.
#[derive(Clone)]
pub struct PurchasePrompt {
    pub title: String,
    pub preview: Preview,
    pub qty: Option<String>,
    pub costs: Vec<(&'static str, u32)>,
    pub confirm_label: &'static str,
    pub action: PurchaseAction,
}

/// Текущее открытое подтверждение (если `Some`).
#[derive(Resource, Default)]
pub struct PendingPurchase(pub Option<PurchasePrompt>);

impl PendingPurchase {
    pub fn ask(&mut self, prompt: PurchasePrompt) {
        self.0 = Some(prompt);
    }
}

#[derive(Component)]
struct ConfirmOverlay;

pub fn plugin(app: &mut App) {
    app.init_resource::<PendingPurchase>()
        .add_systems(Update, sync_overlay);
}

fn sync_overlay(
    mut commands: Commands,
    pending: Res<PendingPurchase>,
    existing: Query<Entity, With<ConfirmOverlay>>,
    assets: Res<AssetServer>,
    fonts: Res<Fonts>,
) {
    if !pending.is_changed() {
        return;
    }
    for e in &existing {
        commands.entity(e).despawn();
    }
    let Some(prompt) = pending.0.clone() else {
        return;
    };

    let mut backdrop = commands.spawn((
        ConfirmOverlay,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.02, 0.06, 0.72)),
        GlobalZIndex(70),
    ));

    // Тап по затемнённому фону отменяет покупку.
    backdrop.observe(
        |ev: On<PointerClick>,
         backdrop_q: Query<Entity, With<ConfirmOverlay>>,
         mut pending: ResMut<PendingPurchase>| {
            if backdrop_q.get(ev.event_target()).is_ok() {
                pending.0 = None;
            }
        },
    );

    backdrop.with_children(|bg| {
        bg.spawn((
            Node {
                width: px(320),
                padding: UiRect::axes(px(18), px(18)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(14),
                ..default()
            },
            Skin(Look::Tile),
            style::UiPopIn::modal(),
        ))
        .with_children(|card| {
            // 1. Заголовок товара.
            card.spawn(style::heading(&fonts, &prompt.title, 18.0, GOLD));

            // 2. Визуальное превью товара/героя/корабля.
            match &prompt.preview {
                Preview::Hero(hero_id) => {
                    card.spawn((
                        Node {
                            width: px(92),
                            height: px(108),
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::all(px(12)),
                            overflow: Overflow::clip(),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::FlexStart,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.06, 0.10, 0.18, 0.96)),
                        BorderColor::all(GOLD),
                    ))
                    .with_children(|frame| {
                        frame.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: percent(100),
                                height: percent(100),
                                ..default()
                            },
                            ImageNode {
                                image: assets.load(CardTier::Legendary.file()),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                        frame.spawn((
                            Node {
                                height: px(188),
                                width: Val::Auto,
                                margin: UiRect::top(px(4)),
                                ..default()
                            },
                            ImageNode::new(assets.load(format!("ui/full_{hero_id}.png"))),
                            Pickable::IGNORE,
                        ));
                    });
                }
                Preview::Icon(kind) => {
                    card.spawn((
                        Node {
                            width: px(88),
                            height: px(88),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(14)),
                            ..default()
                        },
                        BackgroundColor(style::GLASS_SUB),
                        BorderColor::all(style::GLASS_BORDER),
                    ))
                    .with_children(|box_| {
                        box_.spawn(style::icon(&assets, kind, 64.0));
                        if let Some(qty) = &prompt.qty {
                            box_.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: px(4),
                                    bottom: px(4),
                                    padding: UiRect::axes(px(6), px(1)),
                                    border_radius: BorderRadius::all(px(6)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.02, 0.04, 0.10, 0.88)),
                            ))
                            .with_child(style::heading(&fonts, qty, 13.0, Color::WHITE));
                        }
                    });
                }
                Preview::Image(path) => {
                    card.spawn((
                        Node {
                            width: px(148),
                            height: px(92),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(px(8)),
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(12)),
                            ..default()
                        },
                        BackgroundColor(style::GLASS_SUB),
                        BorderColor::all(style::GLASS_BORDER),
                    ))
                    .with_child((
                        Node {
                            max_width: percent(100),
                            max_height: percent(100),
                            ..default()
                        },
                        ImageNode::new(assets.load(path.clone())),
                        Pickable::IGNORE,
                    ));
                }
            }

            // 3. Капсула стоимости.
            if !prompt.costs.is_empty() {
                card.spawn((
                    Node {
                        padding: UiRect::axes(px(14), px(7)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|row| {
                    style::costs(row, &assets, &fonts, &prompt.costs, 16.0, PARCHMENT);
                });
            }

            // 4. Кнопки Отмена / Купить.
            card.spawn(Node {
                width: percent(100),
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                let mut cancel = row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(44),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Dark),
                ));
                cancel.with_child(style::heading(&fonts, "Отмена", 15.0, PARCHMENT));
                pressable(&mut cancel);
                cancel.observe(|_: On<PointerClick>, mut pending: ResMut<PendingPurchase>| {
                    pending.0 = None;
                });

                let action = prompt.action.clone();
                let mut ok = row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        height: px(44),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Go),
                ));
                ok.with_child(style::heading(
                    &fonts,
                    prompt.confirm_label,
                    15.5,
                    Color::WHITE,
                ));
                pressable(&mut ok);
                ok.observe(
                    move |_: On<PointerClick>,
                          mut commands: Commands,
                          mut pending: ResMut<PendingPurchase>| {
                        pending.0 = None;
                        match action.clone() {
                            PurchaseAction::ShopOffer { tab, id } => {
                                commands.run_system_cached_with(crate::shop::do_buy, (tab, id));
                            }
                            PurchaseAction::ShopRefresh => {
                                commands.run_system_cached(crate::shop::refresh_market);
                            }
                            PurchaseAction::FairOffer { offer_id, hero } => {
                                commands
                                    .run_system_cached_with(crate::events::trade_act, (offer_id, hero));
                            }
                            PurchaseAction::ClanShopOffer(id) => {
                                commands.run_system_cached_with(crate::guild::buy_clan_offer, id);
                            }
                            PurchaseAction::ClanCreate => {
                                commands.run_system_cached(crate::guild::create_custom_clan);
                            }
                            PurchaseAction::ClanDonate(id) => {
                                commands.run_system_cached_with(crate::guild::do_guild_donate, id);
                            }
                            PurchaseAction::ShipBuy(id) => {
                                commands.run_system_cached_with(
                                    crate::ship::act,
                                    crate::ship::Action::Buy(id),
                                );
                            }
                            PurchaseAction::ShipTune { slot, idx } => {
                                commands.run_system_cached_with(
                                    crate::ship::act,
                                    crate::ship::Action::Tune(slot, idx),
                                );
                            }
                            PurchaseAction::ShipTuneUpgrade { slot, idx } => {
                                commands.run_system_cached_with(
                                    crate::ship::act,
                                    crate::ship::Action::TuneUpgrade(slot, idx),
                                );
                            }
                            PurchaseAction::ShipSpeedup => {
                                commands.run_system_cached_with(
                                    crate::ship::act,
                                    crate::ship::Action::Speedup,
                                );
                            }
                            PurchaseAction::ArenaRefresh => {
                                commands.run_system_cached(crate::arena::execute_refresh);
                            }
                            PurchaseAction::TavernHire(hire) => {
                                commands.run_system_cached_with(crate::tavern::hire_heroes, hire);
                            }
                        }
                    },
                );
            });
        });
    });
}
