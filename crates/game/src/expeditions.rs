//! Экспедиции на шлюпках: свободные герои уходят на задание на несколько часов.
//!
//! В экспедицию идут герои не из боевого отряда; пока они в пути, в отряд их не взять.
//! Время — настоящее (время возвращения хранится в сохранении), так что экспедиция идёт и
//! без игрока. Шлюпок — базовые плюс отсек «Шлюпки». Задания — `data/expeditions.json`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::abyss::ActivitiesDirty;
use crate::audio::Sfx;
use crate::battle_screen::BattleScreen;
use crate::crew::Roster;
use crate::menu::{PARCHMENT, Spoils, Toast, pressable};
use crate::save::now;
use crate::ship::{Ship, ShipData, clock};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct ExpeditionData {
    pub base_boats: u32,
    pub missions: Vec<Mission>,
}

#[derive(Deserialize)]
pub struct Mission {
    pub id: String,
    pub name: String,
    pub hours: f32,
    pub heroes: usize,
    pub reward: Loot,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Loot {
    pub planks: u32,
    pub silver: u32,
    pub ether: u32,
    pub charts: u32,
    pub figureheads: u32,
    pub details: u32,
    pub chest: Option<crate::chests::ChestDrop>,
}

impl Loot {
    pub fn items(&self) -> Vec<(&'static str, u32)> {
        [
            ("planks", self.planks),
            ("silver", self.silver),
            ("ether", self.ether),
            ("charts", self.charts),
            ("details", self.details),
            ("figureheads", self.figureheads),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .chain(crate::chests::ChestDrop::item(self.chest))
        .collect()
    }
}

impl ExpeditionData {
    fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/expeditions.json"))
            .expect("data/expeditions.json корректен")
    }

    fn mission(&self, id: &str) -> Option<&Mission> {
        self.missions.iter().find(|m| m.id == id)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Running {
    pub mission: String,
    pub heroes: Vec<String>,
    /// Время возвращения, секунды Unix.
    pub ends_at: u64,
}

/// Экспедиции в пути (сохраняются).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Expeditions {
    pub running: Vec<Running>,
}

impl Expeditions {
    pub fn is_away(&self, hero: &str) -> bool {
        self.running
            .iter()
            .any(|r| r.heroes.iter().any(|h| h == hero))
    }

    /// Отправить: свободные герои не из отряда, сильнейшие первыми.
    pub fn send(
        &mut self,
        mission: &Mission,
        roster: &Roster,
        all_heroes: &[String],
        boats: u32,
        now: u64,
    ) -> Result<(), String> {
        if self.running.iter().any(|r| r.mission == mission.id) {
            return Err("Эта экспедиция уже в пути".into());
        }
        if self.running.len() as u32 >= boats {
            return Err(format!(
                "Все шлюпки в пути: {boats} из {boats}. Ещё шлюпки даёт отсек «Шлюпки»"
            ));
        }
        let mut free: Vec<&String> = all_heroes
            .iter()
            .filter(|h| roster.owns(h) && !roster.team.contains(h) && !self.is_away(h))
            .collect();
        free.sort_by_key(|h| std::cmp::Reverse(roster.level(h)));
        if free.len() < mission.heroes {
            return Err(format!(
                "Нужно свободных героев (не в отряде): {}, есть {}",
                mission.heroes,
                free.len()
            ));
        }
        self.running.push(Running {
            mission: mission.id.clone(),
            heroes: free[..mission.heroes]
                .iter()
                .map(|h| (*h).clone())
                .collect(),
            ends_at: now + (mission.hours * 3600.0) as u64,
        });
        Ok(())
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(ExpeditionData::bundled())
        .init_resource::<Expeditions>();
}

/// Раздел экспедиций на экране «Активности» (единый витражный стиль поверх живого неба).
#[allow(clippy::too_many_arguments)]
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ExpeditionData,
    exps: &Expeditions,
    boats: u32,
    roster: &Roster,
    screen: &BattleScreen,
    now: u64,
) {
    let away = exps.running.len() as u32;
    let free = boats.saturating_sub(away);
    let free_heroes = screen
        .data
        .heroes
        .iter()
        .filter(|h| roster.owns(&h.id) && !roster.team.contains(&h.id) && !exps.is_away(&h.id))
        .count();

    // 1. Визуальная шапка с парящим островом Экспедиций + шлюпки и резерв
    col.spawn(Node {
        column_gap: px(10),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|hdr| {
        hdr.spawn((
            Node {
                width: px(112),
                height: px(100),
                flex_shrink: 0.0,
                ..default()
            },
            ImageNode::new(assets.load("ui/island_expeditions.png")),
            style::UiFloat::new(0.4, 4.0),
            Pickable::IGNORE,
        ));
        hdr.spawn(Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|box_| {
            style::glass_card(box_).with_children(|card| {
                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(style::heading(
                        fonts,
                        format!("Шлюпки {free} / {boats}"),
                        16.5,
                        style::GLASS_GOLD,
                    ));
                    let (bg, border, fg) = if free_heroes > 0 {
                        (
                            Color::srgba(0.14, 0.36, 0.22, 0.85),
                            Color::srgba(0.36, 0.82, 0.48, 0.75),
                            Color::srgb(0.78, 1.0, 0.84),
                        )
                    } else {
                        (style::GLASS_SUB, style::GLASS_BORDER_SOFT, style::TEXT_DIM)
                    };
                    style::tag(
                        row,
                        fonts,
                        format!("Резерв: {free_heroes}"),
                        bg,
                        border,
                        fg,
                    );
                });
            });
        });
    });

    // 2. Витражные карточки заданий с рисованной гача-иконкой главной добычи!
    for (idx, m) in data.missions.iter().enumerate() {
        let running = exps.running.iter().find(|r| r.mission == m.id);
        let back = running.is_some_and(|r| now >= r.ends_at);
        let (card_border, card_shadow) = if back {
            (style::GLASS_GOLD, Color::srgba(0.96, 0.76, 0.24, 0.32))
        } else if running.is_some() {
            (style::GLASS_CYAN, Color::srgba(0.24, 0.72, 0.92, 0.28))
        } else {
            (style::GLASS_BORDER, Color::srgba(0.0, 0.0, 0.0, 0.40))
        };

        style::glass_card_styled(col, card_border, card_shadow).with_children(|card| {
            // Заголовок задания + рисованная гача-иконка добычи + тег состояния.
            let tier = match idx {
                0 => style::CardTier::Rare,
                1 => style::CardTier::Epic,
                _ => style::CardTier::Legendary,
            };
            let main_ico = m
                .reward
                .items()
                .last()
                .map_or("chest_expedition", |(k, _)| *k);
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Node {
                        width: px(46),
                        height: px(52),
                        flex_shrink: 0.0,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(tier.file()),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                ))
                .with_child(style::icon(assets, main_ico, 34.0));
                hdr.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        ..default()
                    },
                    style::heading(fonts, m.name.clone(), 15.0, Color::WHITE),
                ));
                if back {
                    style::tag(
                        hdr,
                        fonts,
                        "Готово!",
                        Color::srgba(0.56, 0.38, 0.08, 0.92),
                        style::GLASS_GOLD,
                        Color::WHITE,
                    );
                } else if running.is_none() {
                    hdr.spawn(Node {
                        column_gap: px(5),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|tags| {
                        let hours_word = if (m.hours - m.hours.round()).abs() > 0.01 {
                            "часа"
                        } else {
                            let h = m.hours.round() as u32;
                            match (h % 10, h % 100) {
                                (1, n) if n != 11 => "час",
                                (2..=4, n) if !(12..=14).contains(&n) => "часа",
                                _ => "часов",
                            }
                        };
                        style::tag(
                            tags,
                            fonts,
                            format!("{} {hours_word}", m.hours),
                            style::GLASS_SUB,
                            style::GLASS_BORDER_SOFT,
                            PARCHMENT,
                        );
                        let heroes_word = match (m.heroes % 10, m.heroes % 100) {
                            (1, n) if n != 11 => "герой",
                            (2..=4, n) if !(12..=14).contains(&n) => "героя",
                            _ => "героев",
                        };
                        style::tag(
                            tags,
                            fonts,
                            format!("{} {heroes_word}", m.heroes),
                            style::GLASS_SUB,
                            style::GLASS_BORDER_SOFT,
                            PARCHMENT,
                        );
                    });
                }
            });

            // Если в пути: медальоны героев + живая полоса прогресса (или отряд с добычей).
            if let Some(r) = running {
                card.spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    for h in &r.heroes {
                        style::hero_portrait_card(
                            row,
                            assets,
                            fonts,
                            h,
                            48.0,
                            58.0,
                            style::CardTier::Rare,
                            style::GLASS_CYAN,
                            None,
                            None,
                            false,
                        );
                    }
                    if !back {
                        let total = (m.hours * 3600.0).max(1.0);
                        let left_secs = r.ends_at.saturating_sub(now) as f32;
                        let frac = ((total - left_secs) / total).clamp(0.05, 1.0);
                        row.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|bar| {
                            style::glass_meter(
                                bar,
                                fonts,
                                frac,
                                clock(left_secs),
                                Color::srgb(0.18, 0.64, 0.80),
                                22.0,
                            );
                        });
                    }
                });
            }

            // Низ: иконки добычи слева + кнопка действия справа.
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        padding: UiRect::axes(px(10), px(5)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(9)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(style::GLASS_BORDER_SOFT),
                ))
                .with_children(|box_| {
                    style::costs(
                        box_,
                        assets,
                        fonts,
                        &m.reward.items(),
                        14.0,
                        Color::WHITE,
                    );
                });

                let (label, active) = match running {
                    Some(_) if back => ("Забрать", true),
                    Some(_) => ("В пути", false),
                    None => ("Отправить", true),
                };
                let mut button = row.spawn((
                    Node {
                        width: px(114),
                        height: px(42),
                        flex_shrink: 0.0,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(if active { Look::Go } else { Look::Off }),
                ));
                button.with_child(style::heading(
                    fonts,
                    label,
                    15.0,
                    if active { Color::WHITE } else { style::TEXT_DIM },
                ));
                if active {
                    let id = m.id.clone();
                    pressable(&mut button);
                    button.observe(move |_: On<PointerClick>, mut commands: Commands| {
                        commands.run_system_cached_with(act, id.clone());
                    });
                }
            });
        });
    }
}

/// Отправить экспедицию или забрать вернувшуюся.
#[allow(clippy::too_many_arguments)]
fn act(
    In(id): In<String>,
    data: Res<ExpeditionData>,
    screen: Res<BattleScreen>,
    ship: (Res<Ship>, Res<ShipData>),
    roster: Res<Roster>,
    mut exps: ResMut<Expeditions>,
    mut spoils: Spoils,
    mut toast: ResMut<Toast>,
    mut dirty: ResMut<ActivitiesDirty>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<crate::contracts::Deed>,
) {
    let Some(mission) = data.mission(&id) else {
        return;
    };
    let t = now();
    if let Some(i) = exps.running.iter().position(|r| r.mission == id) {
        if t < exps.running[i].ends_at {
            return;
        }
        exps.running.remove(i);
        let loot = mission.reward;
        let cap = ship.0.capacity(&ship.1);
        spoils.give(loot.silver, loot.planks, 0);
        let p = &mut spoils.profile;
        p.ether = (p.ether + loot.ether).min(cap.ether);
        p.charts += loot.charts;
        p.figureheads += loot.figureheads;
        p.details += loot.details;
        crate::chests::ChestDrop::put(loot.chest, p);
        sfx.write(Sfx("coin"));
    } else {
        let boats = data.base_boats + ship.0.extra_boats(&ship.1);
        let all: Vec<String> = screen.data.heroes.iter().map(|h| h.id.clone()).collect();
        match exps.send(mission, &roster, &all, boats, t) {
            Ok(()) => {
                toast.show(&format!("Шлюпка ушла: {}", mission.name));
                sfx.write(Sfx("flip"));
                deeds.write(crate::contracts::Deed("expedition"));
            }
            Err(reason) => toast.show(&reason),
        }
    }
    dirty.0 = true;
}

/// Сколько шлюпок есть сейчас.
pub fn boats(data: &ExpeditionData, ship: &Ship, ship_data: &ShipData) -> u32 {
    data.base_boats + ship.extra_boats(ship_data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::CrewData;

    fn all() -> Vec<String> {
        ["ren", "sora", "kaya", "lira", "mei", "borg"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn sends_only_free_heroes() {
        let data = ExpeditionData::bundled();
        let mut roster = Roster::new(&CrewData::bundled());
        let mut exps = Expeditions::default();
        let two = data.missions.iter().find(|m| m.heroes == 2).unwrap();
        // Стартовая четвёрка вся в отряде — свободных нет.
        assert!(exps.send(two, &roster, &all(), 3, 0).is_err());
        roster.recruit("sora");
        roster.recruit("lira");
        assert!(exps.send(two, &roster, &all(), 3, 0).is_ok());
        assert!(exps.is_away("sora") && exps.is_away("lira"));
    }

    #[test]
    fn boats_limit_running() {
        let data = ExpeditionData::bundled();
        let mut roster = Roster::new(&CrewData::bundled());
        roster.recruit("sora");
        roster.recruit("lira");
        let mut exps = Expeditions::default();
        let one = data.missions.iter().find(|m| m.heroes == 1).unwrap();
        assert!(exps.send(one, &roster, &all(), 1, 0).is_ok());
        let other = data
            .missions
            .iter()
            .find(|m| m.id != one.id && m.heroes == 1);
        if let Some(other) = other {
            assert!(exps.send(other, &roster, &all(), 1, 0).is_err());
        }
    }
}
