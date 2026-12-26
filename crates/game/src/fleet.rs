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
    style::glass_card(col).with_children(|card| {
        card.spawn(style::heading(
            fonts,
            format!("Штормовые маршруты · Хард ({}/{})", fleet.hard_cleared.len(), data.hard_routes.len()),
            16.0,
            GOLD,
        ));
        if cleared < data.hard_unlock_cleared {
            card.spawn(text(
                fonts,
                format!("Откроется после {} этапов кампании (сейчас {cleared})", data.hard_unlock_cleared),
                false,
                12.0,
                style::TEXT_DIM,
            ));
        } else {
            card.spawn(text(
                fonts,
                "Усиленные боссы глав · за первую победу: легендарное сетовое снаряжение и буревые ядра!",
                false,
                11.5,
                style::TEXT_DIM,
            ));
            for r in &data.hard_routes {
                let done = fleet.hard_cleared.contains(&r.id);
                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text(
                        fonts,
                        format!(
                            "{} (ветер: {})",
                            r.name,
                            crate::crew::element_label(r.wind)
                        ),
                        true,
                        12.5,
                        if done { Color::srgb(0.56, 0.94, 0.66) } else { PARCHMENT },
                    ));
                    let rid = r.id.clone();
                    let mut btn = style::action_button(
                        row,
                        fonts,
                        if done { "Пройден" } else { "В бой" },
                        if done { Look::Off } else { Look::Go },
                        32.0,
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
        }
    });

    // 2. Мульти-отрядные рейды 2×4 «Абордаж флотилии»
    style::glass_card(col).with_children(|card| {
        card.spawn(style::heading(
            fonts,
            format!("Абордаж флотилии 2×4 ({}/{})", fleet.raids_cleared.len(), data.fleet_raids.len()),
            16.0,
            Color::srgb(0.54, 0.88, 0.96),
        ));
        if cleared < data.raid_unlock_cleared {
            card.spawn(text(
                fonts,
                format!("Откроется после {} этапов кампании (сейчас {cleared})", data.raid_unlock_cleared),
                false,
                12.0,
                style::TEXT_DIM,
            ));
        } else {
            card.spawn(text(
                fonts,
                "Два корабля подряд разными отрядами: герои Корабля A блокируются, Корабль B берёт резерв!",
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
                card.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(style::icon(assets, "trials", 26.0));
                    row.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(style::heading(fonts, &r.name, 13.0, Color::WHITE));
                        let sub = if done {
                            "Флотилия захвачена".to_string()
                        } else if leg == 1 {
                            format!("Корабль B · доступно резерва: {reserve_count}")
                        } else {
                            format!("Корабль A · награда: {} дубл., {} ядр.", r.doubloons, r.cores)
                        };
                        c.spawn(text(fonts, sub, false, 11.0, style::TEXT_DIM));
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
                        if !done && reserve_count > 0 { Look::Go } else { Look::Off },
                        32.0,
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
        }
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
