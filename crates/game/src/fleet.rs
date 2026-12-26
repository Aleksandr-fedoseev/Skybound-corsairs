//! Хард-мод «Штормовые маршруты» и Мульти-отрядные бои 2×4 «Абордаж флотилии» (Волна 3).
//!
//! - «Штормовые маршруты»: 6 усиленных штормовых боссов глав (награда: легендарный сет + ядра + дублоны).
//! - «Абордаж флотилии»: 4 рейда из 2 кораблей подряд. Герои, победившие Корабль A, блокируются —
//!   на Корабль B нужно выставить второй отряд из резерва!

use std::collections::HashMap;

use battle_core::{Element, Rng};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::crew::Roster;
use crate::gear::{Gear, GearData, LEGENDARY};
use crate::menu::{GOLD, PARCHMENT, Profile, Toast, Voyage, pressable, text};
use crate::save::now;
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct FleetData {
    pub hard_unlock_cleared: usize,
    pub raid_unlock_cleared: usize,
    pub hard_routes: Vec<HardRouteDef>,
    pub fleet_raids: Vec<FleetRaidDef>,
}

#[derive(Clone, Deserialize)]
pub struct HardRouteDef {
    pub id: String,
    pub name: String,
    pub wind: Element,
    pub enemy_hp: f32,
    pub enemies: Vec<(String, u32)>,
    pub doubloons: u32,
    pub cores: u32,
}

#[derive(Clone, Deserialize)]
pub struct FleetRaidDef {
    pub id: String,
    pub name: String,
    pub ship_a: Vec<(String, u32)>,
    pub ship_b: Vec<(String, u32)>,
    pub doubloons: u32,
    pub cores: u32,
    pub shards: u32,
}

impl FleetData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/fleet.json"))
            .expect("data/fleet.json корректен")
    }

    pub fn hard(&self, id: &str) -> Option<&HardRouteDef> {
        self.hard_routes.iter().find(|r| r.id == id)
    }

    pub fn raid(&self, id: &str) -> Option<&FleetRaidDef> {
        self.fleet_raids.iter().find(|r| r.id == id)
    }
}

/// Прогресс Хард-мода и Рейдов флотилии (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FleetProgress {
    pub hard_cleared: Vec<String>,
    /// Рейд → список героев, заблокированных победой на Корабле A.
    pub raid_locked: HashMap<String, Vec<String>>,
    pub raids_cleared: Vec<String>,
}

impl FleetProgress {
    pub fn finish_hard(
        &mut self,
        id: &str,
        data: &FleetData,
        profile: &mut Profile,
        gear: &mut Gear,
        gear_data: &GearData,
    ) -> Summary {
        if self.hard_cleared.iter().any(|x| x == id) {
            return Summary::new("Штормовой маршрут уже пройден")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        let Some(def) = data.hard(id) else {
            return Summary::new("Победа!");
        };
        self.hard_cleared.push(id.to_string());
        profile.doubloons += def.doubloons;
        profile.storm_cores += def.cores;
        let mut rng = Rng::new(now() ^ (self.hard_cleared.len() as u64 * 1237));
        let slot = (rng.next_u64() as usize) % gear_data.slots.len();
        let item = gear_data.make(slot, LEGENDARY, &mut rng);
        let desc = gear_data.describe(&item);
        gear.add(item);
        Summary::new(format!("Штормовой маршрут «{}» взят!", def.name))
            .gain("doubloons", def.doubloons as i64)
            .gain("storm_cores", def.cores as i64)
            .chip(format!("Легендарное: {desc}"), Tone::Gold)
    }

    pub fn finish_raid_leg(
        &mut self,
        id: &str,
        leg: u8,
        used_team: Vec<String>,
        data: &FleetData,
        profile: &mut Profile,
    ) -> Summary {
        let Some(def) = data.raid(id) else {
            return Summary::new("Победа!");
        };
        if leg == 0 {
            self.raid_locked.insert(id.to_string(), used_team);
            return Summary::new(format!("Корабль A («{}») захвачен!", def.name))
                .chip("Первый отряд занят — штурмуйте Корабль B резервом!", Tone::Gold);
        }
        self.raid_locked.remove(id);
        if self.raids_cleared.iter().any(|x| x == id) {
            return Summary::new("Рейд флотилии уже закрыт")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        self.raids_cleared.push(id.to_string());
        profile.doubloons += def.doubloons;
        profile.storm_cores += def.cores;
        profile.abyss_shards += def.shards;
        Summary::new(format!("Флотилия «{}» разгромлена!", def.name))
            .gain("doubloons", def.doubloons as i64)
            .gain("storm_cores", def.cores as i64)
            .gain("abyss_shards", def.shards as i64)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(FleetData::bundled())
        .init_resource::<FleetProgress>();
}

fn wind_key(elem: Element) -> &'static str {
    match elem {
        Element::Wind => "wind",
        Element::Mist => "mist",
        Element::Lightning => "lightning",
        Element::Steel => "steel",
        Element::Powder => "powder",
    }
}

fn boss_portrait(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    enemy_id: &str,
    size: f32,
    border: Color,
    dim: bool,
) {
    parent
        .spawn((
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.10, 0.14, 0.88)),
            BorderColor::all(border),
        ))
        .with_child((
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode {
                image: assets.load(format!("ui/unit_{enemy_id}.png")),
                color: if dim {
                    Color::srgba(0.55, 0.55, 0.62, 0.72)
                } else {
                    Color::WHITE
                },
                ..default()
            },
        ));
}

/// Раздел «Шторм и Флотилия 2×4» на экране Активностей.
#[allow(clippy::too_many_arguments)]
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &FleetData,
    fleet: &FleetProgress,
    roster: &Roster,
    cleared: usize,
) {
    // 1. Хард-мод «Штормовые маршруты»
    if cleared < data.hard_unlock_cleared {
        style::locked_card(
            col,
            assets,
            fonts,
            "Штормовые маршруты · Хард (6 боссов)",
            &format!(
                "Откроется после {} этапов кампании (сейчас {cleared})",
                data.hard_unlock_cleared
            ),
        );
        style::glass_card(col).with_children(|card| {
            card.spawn(text(
                fonts,
                "Усиленные боссы всех 6 глав под штормовым ветром. За первую победу — легендарный сетовый предмет!",
                false,
                11.5,
                style::TEXT_DIM,
            ));
            card.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                for r in &data.hard_routes {
                    if let Some((boss, _)) = r.enemies.first() {
                        boss_portrait(row, assets, boss, 40.0, Color::srgba(0.92, 0.44, 0.42, 0.55), true);
                    }
                }
            });
            card.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|rew| {
                rew.spawn(text(fonts, "Награды:", false, 11.5, style::TEXT_DIM));
                style::cost_capsule(
                    rew,
                    assets,
                    fonts,
                    &[("doubloons", 120), ("storm_cores", 2)],
                    11.0,
                    GOLD,
                );
                rew.spawn((
                    Node {
                        padding: UiRect::axes(px(7), px(3)),
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.28, 0.18, 0.06, 0.85)),
                    BorderColor::all(GOLD.with_alpha(0.7)),
                ))
                .with_children(|g| {
                    g.spawn(style::icon(assets, "gear_weapon", 15.0));
                    g.spawn(text(fonts, "Легендарный сет", true, 10.5, GOLD));
                });
            });
        });
    } else {
        style::glass_card_styled(
            col,
            Color::srgba(0.94, 0.48, 0.36, 0.65),
            Color::srgba(0.0, 0.0, 0.0, 0.44),
        )
        .with_children(|card| {
            card.spawn(style::heading(
                fonts,
                format!(
                    "Штормовые маршруты · Хард ({}/{})",
                    fleet.hard_cleared.len(),
                    data.hard_routes.len()
                ),
                16.0,
                GOLD,
            ));
            style::glass_meter(
                card,
                fonts,
                fleet.hard_cleared.len() as f32 / data.hard_routes.len().max(1) as f32,
                format!("Пройдено: {} / {}", fleet.hard_cleared.len(), data.hard_routes.len()),
                Color::srgb(0.92, 0.46, 0.34),
                20.0,
            );
            card.spawn(text(
                fonts,
                "За первую победу над боссом: легендарное сетовое снаряжение, буревые ядра и дублоны.",
                false,
                11.5,
                style::TEXT_DIM,
            ));

            for r in &data.hard_routes {
                let done = fleet.hard_cleared.contains(&r.id);
                card.spawn((
                    Node {
                        padding: UiRect::axes(px(8), px(7)),
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(if done {
                        Color::srgba(0.44, 0.88, 0.56, 0.55)
                    } else {
                        style::GLASS_BORDER_SOFT
                    }),
                ))
                .with_children(|row| {
                    if let Some((boss, _)) = r.enemies.first() {
                        boss_portrait(
                            row,
                            assets,
                            boss,
                            40.0,
                            if done {
                                Color::srgba(0.44, 0.88, 0.56, 0.75)
                            } else {
                                Color::srgba(0.94, 0.46, 0.36, 0.8)
                            },
                            done,
                        );
                    }
                    row.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3),
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        ..default()
                    })
                    .with_children(|info| {
                        info.spawn(Node {
                            column_gap: px(5),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|t| {
                            t.spawn((
                                Node {
                                    width: px(16),
                                    height: px(16),
                                    ..default()
                                },
                                ImageNode::new(
                                    assets.load(format!("ui/element_{}.png", wind_key(r.wind))),
                                ),
                            ));
                            t.spawn(style::heading(
                                fonts,
                                &r.name,
                                13.0,
                                if done {
                                    Color::srgb(0.56, 0.94, 0.66)
                                } else {
                                    Color::WHITE
                                },
                            ));
                        });
                        style::cost_capsule(
                            info,
                            assets,
                            fonts,
                            &[("doubloons", r.doubloons), ("storm_cores", r.cores)],
                            10.0,
                            PARCHMENT,
                        );
                    });

                    let rid = r.id.clone();
                    let mut btn = style::action_button(
                        row,
                        fonts,
                        if done { "Пройден" } else { "В бой" },
                        if done { Look::Off } else { Look::Go },
                        34.0,
                        12.0,
                    );
                    if !done {
                        pressable(&mut btn);
                        btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(start_hard, rid.clone());
                        });
                    }
                });
            }
        });
    }

    // 2. Мульти-отрядные рейды 2×4 «Абордаж флотилии»
    if cleared < data.raid_unlock_cleared {
        style::locked_card(
            col,
            assets,
            fonts,
            "Абордаж флотилии 2×4 (4 рейда)",
            &format!(
                "Откроется после {} этапов кампании (сейчас {cleared})",
                data.raid_unlock_cleared
            ),
        );
        style::glass_card(col).with_children(|card| {
            card.spawn(text(
                fonts,
                "Два корабля подряд разными отрядами: герои Корабля A блокируются, Корабль B штурмует резерв!",
                false,
                11.5,
                style::TEXT_DIM,
            ));
            card.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|rew| {
                rew.spawn(text(fonts, "Награды:", false, 11.5, style::TEXT_DIM));
                style::cost_capsule(
                    rew,
                    assets,
                    fonts,
                    &[("doubloons", 180), ("storm_cores", 3), ("abyss_shards", 80)],
                    11.0,
                    Color::srgb(0.54, 0.88, 0.96),
                );
            });
        });
    } else {
        style::glass_card_styled(
            col,
            Color::srgba(0.42, 0.80, 0.96, 0.65),
            Color::srgba(0.0, 0.0, 0.0, 0.44),
        )
        .with_children(|card| {
            card.spawn(style::heading(
                fonts,
                format!(
                    "Абордаж флотилии 2×4 ({}/{})",
                    fleet.raids_cleared.len(),
                    data.fleet_raids.len()
                ),
                16.0,
                Color::srgb(0.54, 0.88, 0.96),
            ));
            style::glass_meter(
                card,
                fonts,
                fleet.raids_cleared.len() as f32 / data.fleet_raids.len().max(1) as f32,
                format!(
                    "Захвачено флотилий: {} / {}",
                    fleet.raids_cleared.len(),
                    data.fleet_raids.len()
                ),
                Color::srgb(0.36, 0.76, 0.94),
                20.0,
            );
            card.spawn(text(
                fonts,
                "Два корабля подряд разными отрядами: Корабль A блокирует первый отряд, Корабль B берёт резерв.",
                false,
                11.5,
                style::TEXT_DIM,
            ));

            for r in &data.fleet_raids {
                let done = fleet.raids_cleared.contains(&r.id);
                let locked = fleet.raid_locked.get(&r.id);
                let leg = if locked.is_some() { 1u8 } else { 0u8 };
                let reserve_count = if let Some(used) = locked {
                    roster
                        .owned()
                        .into_iter()
                        .filter(|id| !used.contains(id))
                        .count()
                } else {
                    roster.team.len()
                };

                card.spawn((
                    Node {
                        padding: UiRect::axes(px(8), px(7)),
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_SUB),
                    BorderColor::all(if done {
                        Color::srgba(0.44, 0.88, 0.56, 0.55)
                    } else if leg == 1 {
                        GOLD.with_alpha(0.75)
                    } else {
                        style::GLASS_BORDER_SOFT
                    }),
                ))
                .with_children(|row| {
                    let boss = if leg == 1 {
                        r.ship_b.first()
                    } else {
                        r.ship_a.first()
                    };
                    if let Some((b_id, _)) = boss {
                        boss_portrait(
                            row,
                            assets,
                            b_id,
                            40.0,
                            Color::srgba(0.46, 0.84, 0.98, 0.75),
                            done,
                        );
                    }
                    row.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3),
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(Node {
                            column_gap: px(5),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|hdr| {
                            hdr.spawn(style::heading(fonts, &r.name, 13.0, Color::WHITE));
                            let stage_tag = if done {
                                "A+B ОК"
                            } else if leg == 1 {
                                "A ОК · B"
                            } else {
                                "A · B"
                            };
                            style::pill(
                                hdr,
                                fonts,
                                stage_tag,
                                if done {
                                    Color::srgba(0.16, 0.36, 0.22, 0.9)
                                } else if leg == 1 {
                                    Color::srgba(0.42, 0.30, 0.08, 0.9)
                                } else {
                                    Color::srgba(0.14, 0.24, 0.38, 0.9)
                                },
                            );
                        });
                        if leg == 1 && !done {
                            c.spawn(text(
                                fonts,
                                format!("Корабль B · свободно в резерве: {reserve_count}"),
                                false,
                                11.0,
                                GOLD,
                            ));
                        } else {
                            style::cost_capsule(
                                c,
                                assets,
                                fonts,
                                &[
                                    ("doubloons", r.doubloons),
                                    ("storm_cores", r.cores),
                                    ("abyss_shards", r.shards),
                                ],
                                10.0,
                                PARCHMENT,
                            );
                        }
                    });
                    let rid = r.id.clone();
                    let label = if done {
                        "Готово"
                    } else if leg == 1 {
                        "Корабль B"
                    } else {
                        "Корабль A"
                    };
                    let mut btn = style::action_button(
                        row,
                        fonts,
                        label,
                        if !done && reserve_count > 0 {
                            Look::Go
                        } else {
                            Look::Off
                        },
                        34.0,
                        12.0,
                    );
                    if !done && reserve_count > 0 {
                        pressable(&mut btn);
                        btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(start_raid, (rid.clone(), leg));
                        });
                    }
                });
            }
        });
    }
}

fn start_hard(
    In(id): In<String>,
    data: Res<FleetData>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
) {
    let Some(def) = data.hard(&id) else {
        return;
    };
    voyage.custom = Some(CustomFight {
        title: format!("Шторм · {}", def.name),
        kind: FightKind::HardRoute(id),
        enemies: def.enemies.clone(),
        silver: 0,
        planks: 0,
        journals: 0,
        energy_rate: 1,
        ally_hp: Vec::new(),
        charged: false,
        boost: Default::default(),
        wind: Some(def.wind),
        enemy_hp: def.enemy_hp,
        turn_limit: None,
        extra_mods: Default::default(),
        fixed_allies: Vec::new(),
        fixed_seed: None,
            fixed_front: None,
        force_manual: false,
    });
    voyage.from = Screen::Activities;
    req.write(VoyageRequest);
}

fn start_raid(
    In((id, leg)): In<(String, u8)>,
    data: Res<FleetData>,
    fleet: Res<FleetProgress>,
    roster: Res<Roster>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
    mut toast: ResMut<Toast>,
) {
    let Some(def) = data.raid(&id) else {
        return;
    };
    let (enemies, ally_hp) = if leg == 0 {
        (def.ship_a.clone(), Vec::new())
    } else {
        let locked = fleet.raid_locked.get(&id).cloned().unwrap_or_default();
        let mut reserve: Vec<String> = roster
            .owned()
            .into_iter()
            .filter(|h| !locked.contains(h))
            .collect();
        reserve.sort_by(|a, b| roster.level(b).cmp(&roster.level(a)));
        reserve.truncate(4);
        if reserve.is_empty() {
            toast.show("Не хватает свободных героев в резерве для второго отряда!");
            return;
        }
        (
            def.ship_b.clone(),
            reserve.into_iter().map(|h| (h, 1.0)).collect(),
        )
    };
    voyage.custom = Some(CustomFight {
        title: format!(
            "Флотилия · {} · Корабль {}",
            def.name,
            if leg == 0 { "A" } else { "B" }
        ),
        kind: FightKind::FleetRaid(id, leg),
        enemies,
        silver: 0,
        planks: 0,
        journals: 0,
        energy_rate: 1,
        ally_hp,
        charged: false,
        boost: Default::default(),
        wind: None,
        enemy_hp: 1.15,
        turn_limit: None,
        extra_mods: Default::default(),
        fixed_allies: Vec::new(),
        fixed_seed: None,
            fixed_front: None,
        force_manual: false,
    });
    voyage.from = Screen::Activities;
    req.write(VoyageRequest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn fleet_raid_locks_first_squad_and_rewards_after_ship_b() {
        let data = FleetData::bundled();
        let mut fleet = FleetProgress::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        fleet.finish_raid_leg("r1", 0, vec!["ren".into(), "kaya".into()], &data, &mut profile);
        assert!(fleet.raid_locked.contains_key("r1"));
        assert!(!fleet.raids_cleared.contains(&"r1".to_string()));
        let before = profile.doubloons;
        fleet.finish_raid_leg("r1", 1, vec!["borg".into(), "tess".into()], &data, &mut profile);
        assert!(!fleet.raid_locked.contains_key("r1"));
        assert!(fleet.raids_cleared.contains(&"r1".to_string()));
        assert!(profile.doubloons > before);
    }
}
