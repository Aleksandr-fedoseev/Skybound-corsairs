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
use crate::menu::{GOLD, PARCHMENT, Profile, Toast, Voyage, pressable};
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

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum FleetTab {
    #[default]
    Hard,
    Raid,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(FleetData::bundled())
        .init_resource::<FleetProgress>()
        .init_resource::<FleetTab>();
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

/// Раздел «Шторм и Флотилия 2×4» — единый стиль с двумя вкладками и лаконичными карточками.
#[allow(clippy::too_many_arguments)]
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &FleetData,
    fleet: &FleetProgress,
    tab: FleetTab,
    roster: &Roster,
    cleared: usize,
) {
    let hard_locked = cleared < data.hard_unlock_cleared;
    let raid_locked = cleared < data.raid_unlock_cleared;

    // Единый переключатель двух режимов вместо смешивания двух разных сеток на одном экране.
    col.spawn(Node {
        column_gap: px(8),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|tabs| {
        for (t, label) in [
            (
                FleetTab::Hard,
                format!("Хард-боссы ({}/{})", fleet.hard_cleared.len(), data.hard_routes.len()),
            ),
            (
                FleetTab::Raid,
                format!("Флотилия ({}/{})", fleet.raids_cleared.len(), data.fleet_raids.len()),
            ),
        ] {
            let active = t == tab;
            let mut b = tabs.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: px(42),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                style::Skin(if active { Look::TabOn } else { Look::TabOff }),
            ));
            b.with_child(style::heading(
                fonts,
                label,
                14.0,
                if active { Color::WHITE } else { PARCHMENT },
            ));
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut cur: ResMut<FleetTab>,
                      mut dirty: ResMut<crate::abyss::ActivitiesDirty>| {
                    *cur = t;
                    dirty.0 = true;
                },
            );
        }
    });

    match tab {
        FleetTab::Hard => {
            if hard_locked {
                lock_banner(col, assets, fonts, data.hard_unlock_cleared);
            }
            for r in &data.hard_routes {
                let done = fleet.hard_cleared.contains(&r.id);
                let border = if done {
                    Color::srgba(0.44, 0.88, 0.56, 0.78)
                } else if hard_locked {
                    style::GLASS_BORDER_SOFT
                } else {
                    style::GLASS_BORDER
                };
                col.spawn((
                    Node {
                        padding: UiRect::axes(px(12), px(10)),
                        column_gap: px(12),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_BG),
                    BorderColor::all(border),
                    BoxShadow::new(
                        Color::srgba(0.0, 0.0, 0.0, 0.38),
                        px(0),
                        px(3),
                        px(0),
                        px(8),
                    ),
                ))
                .with_children(|row| {
                    row.spawn(Node {
                        width: px(60),
                        height: px(60),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|box_| {
                        if let Some((boss, _)) = r.enemies.first() {
                            boss_portrait(box_, assets, boss, 60.0, border, hard_locked || done);
                        }
                        box_.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                right: px(-4),
                                bottom: px(-4),
                                width: px(22),
                                height: px(22),
                                ..default()
                            },
                            ImageNode::new(
                                assets.load(format!("ui/element_{}.png", wind_key(r.wind))),
                            ),
                        ));
                    });

                    row.spawn(Node {
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        ..default()
                    })
                    .with_children(|mid| {
                        mid.spawn(style::heading(
                            fonts,
                            &r.name,
                            15.5,
                            if hard_locked { style::TEXT_DIM } else { Color::WHITE },
                        ));
                        mid.spawn((
                            Node {
                                align_self: AlignSelf::FlexStart,
                                padding: UiRect::axes(px(8), px(3)),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(8)),
                                ..default()
                            },
                            BackgroundColor(style::GLASS_SUB),
                            BorderColor::all(style::GLASS_BORDER_SOFT),
                        ))
                        .with_children(|rew| {
                            style::costs(
                                rew,
                                assets,
                                fonts,
                                &[("doubloons", r.doubloons), ("storm_cores", r.cores)],
                                13.0,
                                GOLD,
                            );
                        });
                    });

                    let rid = r.id.clone();
                    let can = !hard_locked && !done;
                    let mut btn = row.spawn((
                        Node {
                            width: px(88),
                            height: px(42),
                            flex_shrink: 0.0,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        style::Skin(if can { Look::Go } else { Look::Off }),
                    ));
                    btn.with_children(|b| {
                        if hard_locked {
                            b.spawn(style::icon(assets, "lock", 18.0));
                        } else {
                            b.spawn(style::heading(
                                fonts,
                                if done { "ОК" } else { "Бой" },
                                15.0,
                                if can { Color::WHITE } else { style::TEXT_DIM },
                            ));
                        }
                    });
                    if can {
                        pressable(&mut btn);
                        btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(start_hard, rid.clone());
                        });
                    }
                });
            }
        }
        FleetTab::Raid => {
            if raid_locked {
                lock_banner(col, assets, fonts, data.raid_unlock_cleared);
            }
            for r in &data.fleet_raids {
                let done = fleet.raids_cleared.contains(&r.id);
                let locked_team = fleet.raid_locked.get(&r.id);
                let leg = if locked_team.is_some() { 1u8 } else { 0u8 };
                let reserve_count = if let Some(used) = locked_team {
                    roster.owned().into_iter().filter(|id| !used.contains(id)).count()
                } else {
                    roster.team.len()
                };
                let can_go = !raid_locked && !done && reserve_count > 0;
                let border = if done {
                    Color::srgba(0.44, 0.88, 0.56, 0.78)
                } else if leg == 1 {
                    GOLD
                } else if raid_locked {
                    style::GLASS_BORDER_SOFT
                } else {
                    style::GLASS_BORDER
                };

                col.spawn((
                    Node {
                        padding: UiRect::axes(px(12), px(10)),
                        column_gap: px(10),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                    BackgroundColor(style::GLASS_BG),
                    BorderColor::all(border),
                    BoxShadow::new(
                        Color::srgba(0.0, 0.0, 0.0, 0.38),
                        px(0),
                        px(3),
                        px(0),
                        px(8),
                    ),
                ))
                .with_children(|row| {
                    // Два портрета флагманов A и B в едином стиле.
                    row.spawn(Node {
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|ships| {
                        if let Some((a_id, _)) = r.ship_a.first() {
                            boss_portrait(
                                ships,
                                assets,
                                a_id,
                                50.0,
                                if leg == 1 || done {
                                    Color::srgba(0.44, 0.88, 0.56, 0.85)
                                } else {
                                    style::GLASS_CYAN
                                },
                                raid_locked || leg == 1 || done,
                            );
                        }
                        if let Some((b_id, _)) = r.ship_b.first() {
                            boss_portrait(
                                ships,
                                assets,
                                b_id,
                                50.0,
                                if done {
                                    Color::srgba(0.44, 0.88, 0.56, 0.85)
                                } else {
                                    Color::srgba(0.94, 0.46, 0.42, 0.85)
                                },
                                raid_locked || done,
                            );
                        }
                    });

                    row.spawn(Node {
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        ..default()
                    })
                    .with_children(|mid| {
                        mid.spawn(style::heading(
                            fonts,
                            &r.name,
                            14.5,
                            if raid_locked { style::TEXT_DIM } else { Color::WHITE },
                        ));
                        mid.spawn((
                            Node {
                                align_self: AlignSelf::FlexStart,
                                padding: UiRect::axes(px(8), px(3)),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(8)),
                                ..default()
                            },
                            BackgroundColor(style::GLASS_SUB),
                            BorderColor::all(style::GLASS_BORDER_SOFT),
                        ))
                        .with_children(|rew| {
                            style::costs(
                                rew,
                                assets,
                                fonts,
                                &[
                                    ("doubloons", r.doubloons),
                                    ("storm_cores", r.cores),
                                    ("abyss_shards", r.shards),
                                ],
                                12.0,
                                GOLD,
                            );
                        });
                    });

                    let rid = r.id.clone();
                    let mut btn = row.spawn((
                        Node {
                            width: px(92),
                            height: px(42),
                            flex_shrink: 0.0,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        style::Skin(if can_go { Look::Go } else { Look::Off }),
                    ));
                    btn.with_children(|b| {
                        if raid_locked {
                            b.spawn(style::icon(assets, "lock", 18.0));
                        } else {
                            let label = if done {
                                "ОК"
                            } else if leg == 1 {
                                "Бой B"
                            } else {
                                "Бой A"
                            };
                            b.spawn(style::heading(
                                fonts,
                                label,
                                14.5,
                                if can_go { Color::WHITE } else { style::TEXT_DIM },
                            ));
                        }
                    });
                    if can_go {
                        pressable(&mut btn);
                        btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                            commands.run_system_cached_with(start_raid, (rid.clone(), leg));
                        });
                    }
                });
            }
        }
    }
}

fn lock_banner(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    unlock_stage: usize,
) {
    col.spawn((
        Node {
            padding: UiRect::axes(px(12), px(7)),
            column_gap: px(8),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(style::GLASS_SUB),
        BorderColor::all(style::GLASS_BORDER_SOFT),
    ))
    .with_children(|r| {
        r.spawn(style::icon(assets, "lock", 16.0));
        r.spawn(style::heading(
            fonts,
            format!("Откроется на этапе {unlock_stage}"),
            13.0,
            PARCHMENT,
        ));
    });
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
