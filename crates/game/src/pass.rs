//! «Журнал корсара» — Сезонный пропуск на 30 уровней (Волна 2).
//!
//! Сезон длится 28 дней (циклически по UTC). Очки опыта капают за любые дела (`Deed`),
//! уровни выдают ресурсы, вербовочные листы и готовые Реликвии Старого мира (ур. 10, 20, 30).

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::contracts::Deed;
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, RED_DOT, Toast, pressable, text};
use crate::relics::{RelicData, Relics};
use crate::save::today;
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct PassData {
    pub season_days: u64,
    pub xp_per_level: u32,
    pub levels: Vec<PassLevel>,
}

#[derive(Clone, Deserialize)]
#[serde(default)]
#[derive(Default)]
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
    pub fn describe(&self, relics: &RelicData) -> String {
        let mut parts = Vec::new();
        if let Some(id) = &self.relic {
            let name = relics.get(id).map_or(id.as_str(), |r| r.name.as_str());
            parts.push(format!("Реликвия «{name}»"));
        }
        for (n, label) in [
            (self.doubloons, "дубл."),
            (self.letters, "лист."),
            (self.figureheads, "фиг."),
            (self.storm_cores, "ядр."),
            (self.charts, "лоц."),
            (self.arena_medals, "мед."),
            (self.abyss_shards, "оск."),
            (self.supplies, "прип."),
            (self.details, "дет."),
            (self.journals, "журн."),
            (self.silver, "сер."),
            (self.planks, "дос."),
        ] {
            if n > 0 {
                parts.push(format!("+{n} {label}"));
            }
        }
        parts.join(" · ")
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

/// Прогресс сезонного пропуска (сохраняется).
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
        if let Some(id) = &row.relic {
            if !relics.unlock(id) {
                // Если реликвия уже открыта в прошлом сезоне — компенсация дублонами.
                profile.doubloons += 150;
            }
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

#[derive(Resource, Default)]
pub struct PassOpen(pub bool);

pub fn plugin(app: &mut App) {
    app.insert_resource(PassData::bundled())
        .init_resource::<CorsairPass>()
        .init_resource::<PassOpen>()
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

/// Кнопка «Пропуск» справа на главной (под «Ранг»).
pub fn button(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    level: u32,
    claimable: usize,
) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(292),
            right: px(10),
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
        c.spawn(style::icon(assets, "pass", 30.0));
        c.spawn(style::heading(fonts, format!("Сезон {level}"), 12.0, PARCHMENT));
        if claimable > 0 {
            c.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-6),
                    right: px(-6),
                    min_width: px(20),
                    height: px(20),
                    padding: UiRect::horizontal(px(4)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(RED_DOT),
                Pickable::IGNORE,
            ))
            .with_child(style::heading(
                fonts,
                claimable.to_string(),
                12.0,
                Color::WHITE,
            ));
        }
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<PassOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = true;
            rebuild.0 = true;
        },
    );
}

/// Панель «Журнала корсара» поверх главного меню.
pub fn panel(
    root: &mut ChildSpawnerCommands,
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

    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(12), px(12), px(66), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.58)),
        GlobalZIndex(12),
    ))
    .with_children(|shade| {
        shade
            .spawn((
                Node {
                    padding: UiRect::axes(px(14), px(14)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                },
                Skin(Look::Tile),
            ))
            .with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(style::heading(
                        fonts,
                        format!("Журнал корсара · Ур. {level}/{}", data.levels.len()),
                        17.0,
                        style::GLASS_GOLD,
                    ));
                    let mut close = style::action_button(hdr, fonts, "×", Look::Dark, 34.0, 18.0);
                    pressable(&mut close);
                    close.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<PassOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = false;
                            rebuild.0 = true;
                        },
                    );
                });

                p.spawn(text(
                    fonts,
                    format!("До конца сезона: {days_left} дн. · очки начисляются за все бои и дела"),
                    false,
                    12.0,
                    style::TEXT_DIM,
                ));

                let frac = if level as usize >= data.levels.len() {
                    1.0
                } else {
                    in_level as f32 / data.xp_per_level.max(1) as f32
                };
                style::glass_meter(
                    p,
                    fonts,
                    frac,
                    format!("Прогресс: {in_level} / {}", data.xp_per_level),
                    GOLD,
                    22.0,
                );

                if !ready.is_empty() {
                    let mut btn = style::action_button(
                        p,
                        fonts,
                        format!("Забрать все награды ({})", ready.len()),
                        Look::Go,
                        38.0,
                        14.0,
                    );
                    pressable(&mut btn);
                    btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                        commands.run_system_cached(claim_all_pass);
                    });
                }

                // Показываем окно из 8 ближайших уровней (от первого незабранного).
                let start_idx = data
                    .levels
                    .iter()
                    .position(|r| !view.claimed.contains(&r.level))
                    .unwrap_or(data.levels.len().saturating_sub(8));
                let slice = &data.levels[start_idx..(start_idx + 8).min(data.levels.len())];

                p.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|list| {
                    for row in slice {
                        let claimed = view.claimed.contains(&row.level);
                        let can = !claimed && row.level <= level;
                        let is_relic = row.relic.is_some();
                        list.spawn((
                            Node {
                                padding: UiRect::axes(px(10), px(7)),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                column_gap: px(8),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(9)),
                                ..default()
                            },
                            BackgroundColor(if is_relic {
                                Color::srgba(0.22, 0.14, 0.30, 0.85)
                            } else {
                                style::GLASS_SUB
                            }),
                            BorderColor::all(if can {
                                GOLD
                            } else if is_relic {
                                Color::srgb(0.76, 0.46, 0.94)
                            } else {
                                style::GLASS_BORDER_SOFT
                            }),
                        ))
                        .with_children(|r| {
                            r.spawn(style::heading(
                                fonts,
                                format!("Ур. {}", row.level),
                                13.0,
                                if is_relic { Color::srgb(0.92, 0.76, 1.0) } else { GOLD },
                            ));
                            r.spawn((
                                Node {
                                    flex_grow: 1.0,
                                    ..default()
                                },
                                text(
                                    fonts,
                                    row.describe(relic_data),
                                    is_relic,
                                    12.0,
                                    if claimed { style::TEXT_DIM } else { PARCHMENT },
                                ),
                            ));
                            if can {
                                let lv = row.level;
                                let mut b = style::action_button(r, fonts, "Забрать", Look::Go, 30.0, 12.0);
                                pressable(&mut b);
                                b.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached_with(claim_one_pass, lv);
                                });
                            } else if claimed {
                                r.spawn(style::heading(
                                    fonts,
                                    "Взято",
                                    11.5,
                                    Color::srgb(0.45, 0.85, 0.56),
                                ));
                            }
                        });
                    }
                });
            });
    });
}

fn claim_one_pass(
    In(level): In<u32>,
    data: Res<PassData>,
    mut pass: ResMut<CorsairPass>,
    mut profile: ResMut<Profile>,
    mut relics: ResMut<Relics>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    pass.roll(&data, today());
    if pass.claim(level, &data, &mut profile, &mut relics) {
        sfx.write(Sfx("coin"));
        toast.show(&format!("Награда ур. {level} получена!"));
        rebuild.0 = true;
    }
}

fn claim_all_pass(
    data: Res<PassData>,
    mut pass: ResMut<CorsairPass>,
    mut profile: ResMut<Profile>,
    mut relics: ResMut<Relics>,
    mut toast: ResMut<Toast>,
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
        toast.show(&format!("Забрано наград пропуска: {n}!"));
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
