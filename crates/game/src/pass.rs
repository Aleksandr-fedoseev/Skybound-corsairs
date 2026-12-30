//! «Журнал корсара» — Сезонный пропуск на 30 уровней (вкладка внутри Журнала капитана).
//!
//! Все 30 уровней отображаются в прокручиваемой ленте с иконками наград (`style::cost_capsule`)
//! и выделенными реликвийными вехами (ур. 10, 20, 30).

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::contracts::Deed;
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, pressable};
use crate::relics::{RelicData, Relics};
use crate::save::today;
use crate::style::{self, CardTier, Look, UiGlowPulse};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct PassData {
    pub season_days: u64,
    pub xp_per_level: u32,
    pub levels: Vec<PassLevel>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct PassLevel {
    pub level: u32,
    pub silver: u32,
    pub planks: u32,
    pub journals: u32,
    pub doubloons: u32,
    pub details: u32,
    pub charts: u32,
    pub supplies: u32,
    pub letters: u32,
    pub figureheads: u32,
    pub storm_cores: u32,
    pub arena_medals: u32,
    pub abyss_shards: u32,
    pub relic: Option<String>,
}

impl PassLevel {
    pub fn reward_icons(&self) -> Vec<(&'static str, u32)> {
        [
            ("doubloons", self.doubloons),
            ("letters", self.letters),
            ("figureheads", self.figureheads),
            ("storm_cores", self.storm_cores),
            ("charts", self.charts),
            ("arena_medals", self.arena_medals),
            ("abyss_shards", self.abyss_shards),
            ("supplies", self.supplies),
            ("details", self.details),
            ("journals", self.journals),
            ("silver", self.silver),
            ("planks", self.planks),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect()
    }
}

impl PassData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/pass.json"))
            .expect("data/pass.json корректен")
    }

    pub fn current_season(&self, day: u64) -> u64 {
        day / self.season_days.max(1)
    }

    pub fn days_left(&self, day: u64) -> u64 {
        let span = self.season_days.max(1);
        span - (day % span)
    }
}

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CorsairPass {
    pub season: u64,
    pub xp: u32,
    pub claimed: Vec<u32>,
}

impl CorsairPass {
    pub fn roll(&mut self, data: &PassData, day: u64) {
        let s = data.current_season(day);
        if self.season != s {
            self.season = s;
            self.xp = 0;
            self.claimed.clear();
        }
    }

    pub fn level(&self, data: &PassData) -> u32 {
        let max = data.levels.len() as u32;
        (self.xp / data.xp_per_level.max(1)).min(max)
    }

    pub fn claimable(&self, data: &PassData) -> Vec<u32> {
        let lvl = self.level(data);
        (1..=lvl).filter(|l| !self.claimed.contains(l)).collect()
    }

    pub fn claim(
        &mut self,
        level: u32,
        data: &PassData,
        profile: &mut Profile,
        relics: &mut Relics,
    ) -> bool {
        if level == 0 || level > self.level(data) || self.claimed.contains(&level) {
            return false;
        }
        let Some(row) = data.levels.iter().find(|r| r.level == level) else {
            return false;
        };
        profile.silver += row.silver;
        profile.planks += row.planks;
        profile.journals += row.journals;
        profile.doubloons += row.doubloons;
        profile.details += row.details;
        profile.charts += row.charts;
        profile.supplies += row.supplies;
        profile.letters += row.letters;
        profile.figureheads += row.figureheads;
        profile.storm_cores += row.storm_cores;
        profile.arena_medals += row.arena_medals;
        profile.abyss_shards += row.abyss_shards;
        if let Some(id) = &row.relic
            && !relics.unlock(id)
        {
            profile.doubloons += 150;
        }
        self.claimed.push(level);
        true
    }

    pub fn add_deed(&mut self, data: &PassData, day: u64, deed: &str) {
        self.roll(data, day);
        let gain = match deed {
            "contract" => 40,
            "boss" | "arena" => 25,
            "win" | "expedition" | "ruins" => 20,
            "hire" | "merge_gear" | "craft" | "shop_buy" => 15,
            _ => 10,
        };
        self.xp += gain;
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(PassData::bundled())
        .init_resource::<CorsairPass>()
        .add_systems(Update, track_pass_deeds);
}

fn track_pass_deeds(
    mut deeds: MessageReader<Deed>,
    data: Res<PassData>,
    mut pass: ResMut<CorsairPass>,
) {
    let day = today();
    for Deed(kind) in deeds.read() {
        pass.add_deed(&data, day, kind);
    }
}

fn level_tier(row: &PassLevel) -> CardTier {
    if row.relic.is_some() {
        CardTier::Legendary
    } else if row.letters > 0 || row.storm_cores > 0 || row.doubloons >= 60 || row.level.is_multiple_of(5) {
        CardTier::Epic
    } else if row.charts > 0 || row.supplies > 0 || row.journals > 0 || row.abyss_shards > 0 {
        CardTier::Rare
    } else {
        CardTier::Common
    }
}

/// Содержимое вкладки «Сезон» в стиле Honkai: сплеш-баннер сезона + 3-колоночная витрина рисованных карточек.
pub fn tab_content(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &PassData,
    pass: &CorsairPass,
    relic_data: &RelicData,
) {
    let mut view = pass.clone();
    let day = today();
    view.roll(data, day);
    let level = view.level(data);
    let ready = view.claimable(data);
    let in_level = view.xp % data.xp_per_level.max(1);
    let days_left = data.days_left(day);
    let frac = if level as usize >= data.levels.len() {
        1.0
    } else {
        in_level as f32 / data.xp_per_level.max(1) as f32
    };

    // 1. ВЕРХНИЙ СПЛЕШ-БАННЕР СЕЗОНА (живописный золотой галеон в облаках!)
    p.spawn((
        Node {
            width: percent(100),
            height: px(178),
            flex_shrink: 0.0,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(12)),
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode {
            image: assets.load("ui/banner_season.jpg"),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        BorderColor::all(GOLD.with_alpha(0.75)),
    ))
    .with_children(|hero| {
        // Таймер сезона в правом верхнем углу
        hero.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                right: px(8),
                padding: UiRect::axes(px(9), px(3)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.08, 0.15, 0.82)),
            BorderColor::all(GOLD.with_alpha(0.65)),
        ))
        .with_child(style::heading(
            fonts,
            {
                let word = match (days_left % 10, days_left % 100) {
                    (1, n) if n != 11 => "день",
                    (2..=4, n) if !(12..=14).contains(&n) => "дня",
                    _ => "дней",
                };
                format!("{days_left} {word}")
            },
            12.0,
            GOLD,
        ));

        // Нижняя тёмная виньетка-полоса: крупный УРОВЕНЬ + шкала опыта + кнопка Забрать всё
        hero.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(0),
                padding: UiRect::axes(px(12), px(9)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.12, 0.80)),
        ))
        .with_children(|bar| {
            // Крупный золотой бейдж уровня
            bar.spawn((
                Node {
                    min_width: px(54),
                    height: px(42),
                    padding: UiRect::horizontal(px(10)),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.28, 0.20, 0.06, 0.94)),
                BorderColor::all(GOLD),
            ))
            .with_child(style::heading(fonts, format!("Уровень {level}"), 14.0, GOLD));

            bar.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                flex_grow: 1.0,
                flex_shrink: 1.0,
                ..default()
            })
            .with_children(|mid| {
                style::glass_meter(
                    mid,
                    fonts,
                    frac,
                    format!("{in_level} / {}", data.xp_per_level),
                    GOLD,
                    20.0,
                );
            });

            if !ready.is_empty() {
                let mut btn = style::action_button(
                    bar,
                    fonts,
                    format!("Забрать ({})", ready.len()),
                    Look::Go,
                    36.0,
                    12.5,
                );
                pressable(&mut btn);
                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(claim_all_pass);
                });
            }
        });
    });

    // 2. 3-КОЛОНОЧНАЯ ГАЧА-ВИТРИНА РИСОВАННЫХ КАРТОЧЕК РЕДКОСТИ (0 ЛИШНИХ СЛОВ!)
    style::scroll_area(p, 9.0).with_children(|list| {
        list.spawn(Node {
            display: Display::Grid,
            width: percent(100),
            grid_template_columns: vec![RepeatedGridTrack::flex(3, 1.0)],
            column_gap: px(9),
            row_gap: px(9),
            ..default()
        })
        .with_children(|grid| {
            for row in &data.levels {
                let claimed = view.claimed.contains(&row.level);
                let can = !claimed && row.level <= level;
                let tier = level_tier(row);
                let icons = row.reward_icons();

                let mut tile = grid.spawn((
                    Node {
                        width: percent(100),
                        height: px(172),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                        ImageNode {
                            image: assets.load(tier.file()),
                            image_mode: NodeImageMode::Stretch,
                            visual_box: VisualBox::BorderBox,
                            color: if claimed {
                                Color::srgba(0.55, 0.55, 0.62, 0.72)
                            } else {
                                Color::WHITE
                            },
                            ..default()
                        },
                    ));
                    if row.relic.is_some() && !claimed {
                        tile.insert(UiGlowPulse::new(row.level as f32 * 0.4));
                    }
                    tile.with_children(|card| {
                        // Верхняя стеклянная зона карточки (0%..82%).
                        card.spawn(Node {
                            width: percent(100),
                            height: percent(82),
                            padding: UiRect::new(px(12), px(12), px(12), px(4)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|body| {
                            body.spawn(Node {
                                width: percent(100),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|top| {
                                top.spawn((
                                    Node {
                                        padding: UiRect::axes(px(5), px(1)),
                                        border_radius: BorderRadius::all(px(5)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.03, 0.05, 0.10, 0.78)),
                                    Pickable::IGNORE,
                                ))
                                .with_child(style::heading(
                                    fonts,
                                    format!("{}", row.level),
                                    10.5,
                                    if row.level <= level { GOLD } else { PARCHMENT },
                                ));
                                if claimed {
                                    top.spawn(style::heading(
                                        fonts,
                                        "ОК",
                                        10.0,
                                        Color::srgb(0.45, 0.90, 0.58),
                                    ));
                                }
                            });

                            body.spawn(Node {
                                flex_grow: 1.0,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|mid| {
                                if let Some(rid) = &row.relic {
                                    mid.spawn((
                                        Node {
                                            width: px(66),
                                            height: px(66),
                                            ..default()
                                        },
                                        ImageNode {
                                            image: assets.load(format!("ui/relic_{rid}.png")),
                                            color: Color::WHITE.with_alpha(if claimed { 0.5 } else { 1.0 }),
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ));
                                } else if let Some((kind, _)) = icons.first() {
                                    mid.spawn(style::icon(assets, kind, 58.0));
                                }
                            });
                        });

                        // Нижняя тёмная полоса карточки (82.5%..96.5%): число `×60`, имя реликвии или «Забрать».
                        if can && row.relic.is_none() {
                            let lv = row.level;
                            let mut footer = style::gacha_footer(card);
                            footer.with_children(|f| {
                                let mut b = style::action_button(f, fonts, "Забрать", Look::Go, 22.0, 10.0);
                                pressable(&mut b);
                                b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached_with(claim_one_pass, lv);
                                });
                            });
                        } else if let Some(rid) = &row.relic {
                            let name = relic_data.get(rid).map_or(rid.as_str(), |x| x.name.as_str());
                            style::gacha_footer(card).with_child((
                                Text::new(name),
                                fonts.display(9.5),
                                TextColor(GOLD),
                                TextLayout::justify(Justify::Center),
                                Pickable::IGNORE,
                            ));
                        } else if let Some((_, amount)) = icons.first() {
                            style::gacha_footer(card).with_child((
                                Text::new(format!("×{amount}")),
                                fonts.display(14.5),
                                TextColor(if claimed { style::TEXT_DIM } else { Color::WHITE }),
                                TextShadow {
                                    offset: Vec2::new(0.0, 1.5),
                                    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                                },
                                Pickable::IGNORE,
                            ));
                        }
                    });
                    if can {
                        let lv = row.level;
                        pressable(&mut tile);
                        style::hover_lift(&mut tile);
                        tile.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(claim_one_pass, lv);
                        });
                    }
            }
        });
    });
}

fn claim_one_pass(
    In(level): In<u32>,
    data: Res<PassData>,
    mut pass: ResMut<CorsairPass>,
    mut profile: ResMut<Profile>,
    mut relics: ResMut<Relics>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    pass.roll(&data, today());
    if pass.claim(level, &data, &mut profile, &mut relics) {
        sfx.write(Sfx("coin"));
        rebuild.0 = true;
    }
}

fn claim_all_pass(
    data: Res<PassData>,
    mut pass: ResMut<CorsairPass>,
    mut profile: ResMut<Profile>,
    mut relics: ResMut<Relics>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    pass.roll(&data, today());
    let levels = pass.claimable(&data);
    let mut n = 0;
    for lv in levels {
        if pass.claim(lv, &data, &mut profile, &mut relics) {
            n += 1;
        }
    }
    if n > 0 {
        sfx.write(Sfx("ssr"));
        rebuild.0 = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn pass_levels_up_and_grants_relic_at_10() {
        let data = PassData::bundled();
        let mut pass = CorsairPass::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let mut relics = Relics::default();
        pass.roll(&data, 100);
        pass.xp = 1050;
        assert_eq!(pass.level(&data), 10);
        assert!(pass.claim(10, &data, &mut profile, &mut relics));
        assert!(relics.owns("wind_compass"));
        assert!(!pass.claim(10, &data, &mut profile, &mut relics));
    }
}
