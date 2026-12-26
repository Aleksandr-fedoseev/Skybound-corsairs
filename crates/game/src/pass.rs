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
use crate::style::{self, Look};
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

/// Содержимое вкладки «Сезон» внутри Журнала капитана (все 30 уровней с прокруткой и иконками).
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

    style::glass_card(p).with_children(|card| {
        card.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            r.spawn(style::icon(assets, "pass", 44.0));
            r.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                flex_grow: 1.0,
                ..default()
            })
            .with_children(|col| {
                col.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|h| {
                    h.spawn(style::heading(
                        fonts,
                        format!("Уровень {level} / {}", data.levels.len()),
                        15.0,
                        GOLD,
                    ));
                    style::tag(
                        h,
                        fonts,
                        format!("{days_left} дн."),
                        Color::srgba(0.36, 0.16, 0.14, 0.80),
                        Color::srgba(0.84, 0.36, 0.32, 0.65),
                        PARCHMENT,
                    );
                });
                let frac = if level as usize >= data.levels.len() {
                    1.0
                } else {
                    in_level as f32 / data.xp_per_level.max(1) as f32
                };
                style::glass_meter(
                    col,
                    fonts,
                    frac,
                    format!("Опыт сезона: {in_level} / {}", data.xp_per_level),
                    GOLD,
                    20.0,
                );
            });
        });

        if !ready.is_empty() {
            let mut btn = style::action_button(
                card,
                fonts,
                format!("Забрать все награды ({})", ready.len()),
                Look::Go,
                38.0,
                13.5,
            );
            pressable(&mut btn);
            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached(claim_all_pass);
            });
        }
    });

    // 3-колоночная сочная витрина наград (вехи 10/20/30 с уникальным артом реликвии!)
    style::scroll_area(p, 8.0).with_children(|list| {
        for trio in data.levels.chunks(3) {
            list.spawn(Node {
                column_gap: px(8),
                ..default()
            })
            .with_children(|row_box| {
                for row in trio {
                    let claimed = view.claimed.contains(&row.level);
                    let can = !claimed && row.level <= level;
                    let is_relic = row.relic.is_some();
                    let icons = row.reward_icons();

                    let mut tile = row_box.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            padding: UiRect::axes(px(6), px(8)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(5),
                            border: UiRect::all(px(if is_relic || can { 2.0 } else { 1.0 })),
                            border_radius: BorderRadius::all(px(12)),
                            ..default()
                        },
                        BackgroundColor(if is_relic {
                            Color::srgba(0.24, 0.13, 0.36, 0.92)
                        } else if can {
                            Color::srgba(0.26, 0.20, 0.08, 0.90)
                        } else {
                            style::GLASS_SUB
                        }),
                        BorderColor::all(if can {
                            GOLD
                        } else if is_relic {
                            Color::srgb(0.82, 0.52, 1.0)
                        } else {
                            style::GLASS_BORDER_SOFT
                        }),
                    ));
                    tile.with_children(|card| {
                        // Номер уровня сверху
                        card.spawn(Node {
                            width: percent(100),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn(style::heading(
                                fonts,
                                format!("Ур.{}", row.level),
                                11.5,
                                if row.level <= level { GOLD } else { style::TEXT_DIM },
                            ));
                            if claimed {
                                top.spawn(style::heading(
                                    fonts,
                                    "ОК",
                                    11.0,
                                    Color::srgb(0.45, 0.88, 0.56),
                                ));
                            }
                        });

                        // Главная крупная иконка награды (уникальная Реликвия или иконка ресурса)
                        if let Some(rid) = &row.relic {
                            let name = relic_data.get(rid).map_or(rid.as_str(), |x| x.name.as_str());
                            card.spawn((
                                Node {
                                    width: px(58),
                                    height: px(58),
                                    ..default()
                                },
                                ImageNode {
                                    image: assets.load(format!("ui/relic_{rid}.png")),
                                    color: Color::WHITE.with_alpha(if claimed { 0.5 } else { 1.0 }),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                            card.spawn((
                                Text::new(name),
                                fonts.display(10.5),
                                TextColor(GOLD),
                                TextLayout::justify(Justify::Center),
                            ));
                        } else if let Some((kind, amount)) = icons.first() {
                            card.spawn((
                                Node {
                                    width: px(46),
                                    height: px(46),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_child(style::icon(assets, kind, 44.0));
                            card.spawn(style::heading(
                                fonts,
                                format!("×{amount}"),
                                13.5,
                                if claimed { style::TEXT_DIM } else { Color::WHITE },
                            ));
                            if let Some((k2, a2)) = icons.get(1) {
                                style::cost_capsule(
                                    card,
                                    assets,
                                    fonts,
                                    &[(k2, *a2)],
                                    9.5,
                                    if claimed { style::TEXT_DIM } else { PARCHMENT },
                                );
                            }
                        }

                        if can {
                            let lv = row.level;
                            let mut b = style::action_button(card, fonts, "Забрать", Look::Go, 26.0, 11.0);
                            pressable(&mut b);
                            b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                commands.run_system_cached_with(claim_one_pass, lv);
                            });
                        }
                    });
                    if can {
                        let lv = row.level;
                        pressable(&mut tile);
                        tile.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(claim_one_pass, lv);
                        });
                    }
                }
            });
        }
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
