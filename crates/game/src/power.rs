//! Мощь отряда, героя и корабля в игре — формула в `battle_core::power`.
//!
//! Герой считается ровно таким, каким выходит в бой (уровень, звёзды, умения, снаряжение,
//! бонус корабля своим стихиям), корабль — по залпу Пушечной палубы. Рекомендуемая мощь боя — мощь
//! стартового отряда без звёзд и снаряжения на рекомендуемом уровне плюс начальный залп:
//! так она совпадает с порогом, по которому подобраны уровни этапов (`--example curve`).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::battle_screen::{BattleScreen, member_unit};
use crate::crew::{CrewData, Member, Roster};
use crate::gear::{Gear, GearData};
use crate::ship::{Ship, ShipData};

/// Залп корабля в начале игры — для рекомендуемой мощи.
const BASE_BROADSIDE: u32 = 120;

/// Зелёная плашка — мощи хватает, красная — рано.
pub const ENOUGH: Color = Color::srgb(0.22, 0.5, 0.26);
pub const SHORT: Color = Color::srgb(0.62, 0.2, 0.16);
/// Жёлтая — мощи хватает впритык: рекомендуемая мощь — это 80% побед, неровный отряд слабее.
pub const CLOSE: Color = Color::srgb(0.72, 0.52, 0.1);
/// С таким запасом сверх рекомендуемой мощи плашка зелёная.
const MARGIN: f32 = 1.07;

/// Цвет сравнения: хватает с запасом, впритык или мало.
pub fn verdict(need: u32, have: u32) -> Color {
    if have as f32 >= need as f32 * MARGIN {
        ENOUGH
    } else if have >= need {
        CLOSE
    } else {
        SHORT
    }
}

#[derive(SystemParam)]
pub struct Power<'w> {
    roster: Res<'w, Roster>,
    crew: Res<'w, CrewData>,
    screen: Res<'w, BattleScreen>,
    gear: (Res<'w, Gear>, Res<'w, GearData>),
    ship: (Res<'w, Ship>, Res<'w, ShipData>),
    captain: (Res<'w, crate::captain::Captain>, Res<'w, crate::captain::CaptainData>),
    relics: (Res<'w, crate::relics::Relics>, Res<'w, crate::relics::RelicData>),
}

impl Power<'_> {
    fn member(&self, id: &str) -> Member {
        let stars = self.roster.stars(id);
        let mut sets = self.gear.0.set_summary(id, &self.gear.1);
        let (relic_pct, relic_mods) = self.relics.0.bonus(id, &self.relics.1);
        sets.pct.add(&self.ship.0.tuning.sail_pct());
        sets.pct.add(&relic_pct);
        sets.mods.add(&self.ship.0.tuning.figurehead_mods());
        sets.mods.add(&relic_mods);
        if let Some(hero) = self.screen.data.hero(id) {
            sets.mods.add(&crate::relics::awakening_mods(hero.role, stars));
        }
        let cap = self.captain.0.perks(&self.captain.1).team_stat_pct;
        sets.pct.hp += cap;
        sets.pct.atk += cap;
        sets.pct.def += cap;
        sets.pct.spd += cap;
        Member {
            id: id.to_string(),
            level: self.roster.level(id),
            stars,
            skills: self.roster.skills(id),
            gear: self.gear.0.bonus(id, &self.gear.1),
            set_pct: sets.pct,
            mods: sets.mods,
            ship_boost: self
                .screen
                .data
                .hero(id)
                .map_or_else(Default::default, |hero| {
                    self.ship
                        .0
                        .current(&self.ship.1)
                        .bonus
                        .boost_for(hero.element)
                }),
        }
    }

    /// Мощь героя — таким, каким он выйдет в бой.
    pub fn hero(&self, id: &str) -> u32 {
        battle_core::unit_power(&member_unit(
            &self.screen.data,
            &self.crew,
            &self.member(id),
            0,
        ))
    }

    pub fn ship(&self) -> u32 {
        let bonus = &self.ship.0.current(&self.ship.1).bonus;
        let cap_b = 1.0 + self.captain.0.perks(&self.captain.1).broadside_pct;
        battle_core::ship_power(
            (self.ship.0.broadside(&self.ship.1) as f32 * bonus.broadside * cap_b).round() as u32,
        )
    }

    /// Мощь отряда в бой вместе с кораблём.
    pub fn team(&self) -> u32 {
        self.roster.team.iter().map(|id| self.hero(id)).sum::<u32>() + self.ship()
    }

    /// Рекомендуемая мощь боя с рекомендуемым уровнем `level`.
    pub fn recommended(&self, level: u32) -> u32 {
        recommended(&self.screen.data, &self.crew, level)
    }
}

/// Лучшая сила отряда за всё время — для таблицы капитанов (раз в пару секунд).
pub fn track_best(
    time: Res<Time>,
    mut acc: Local<f32>,
    power: Power,
    mut profile: ResMut<crate::menu::Profile>,
) {
    *acc += time.delta_secs();
    if *acc < 2.0 {
        return;
    }
    *acc = 0.0;
    let now = power.team();
    if now > profile.best_power {
        profile.best_power = now;
    }
}

/// Мощь стартового отряда (1 звезда, умения 1-го уровня) на уровне `level` плюс начальный залп.
pub fn recommended(data: &game_data::GameData, crew: &CrewData, level: u32) -> u32 {
    let heroes: u32 = crew
        .start_team
        .iter()
        .filter_map(|id| data.hero(id))
        .map(|h| battle_core::unit_power(&crew.hero_unit(h, level, 1, [1, 1, 1])))
        .sum();
    heroes + battle_core::ship_power(BASE_BROADSIDE)
}

/// «12 345» — мощь с пробелом между тысячами.
pub fn format(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Значок мощи: скрещённые сабли и число.
pub fn badge(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &crate::view::Fonts,
    value: u32,
    size: f32,
    color: Color,
) {
    parent
        .spawn((
            Node {
                column_gap: px(3),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn(crate::style::icon(assets, "power", size + 4.0));
            row.spawn(crate::style::heading(fonts, format(value), size, color));
        });
}

/// Рекомендуемая сила боя: иконка и число на цветной плашке. Цвет — хватает ли отряду:
/// зелёный — с запасом, жёлтый — впритык, красный — мало. Своё число игрок видит в Экипаже.
pub fn need_chip(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &crate::view::Fonts,
    need: u32,
    have: u32,
) {
    let color = verdict(need, have);
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(3)),
                column_gap: px(4),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(color),
        ))
        .with_children(|row| {
            row.spawn(crate::style::icon(assets, "power", 22.0));
            row.spawn(crate::style::heading(
                fonts,
                format(need),
                15.0,
                Color::WHITE,
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_split() {
        assert_eq!(format(7), "7");
        assert_eq!(format(1234), "1 234");
        assert_eq!(format(1234567), "1 234 567");
    }

    #[test]
    fn close_power_is_yellow() {
        assert_eq!(verdict(1000, 1100), ENOUGH);
        assert_eq!(verdict(1000, 1030), CLOSE);
        assert_eq!(verdict(1000, 990), SHORT);
    }

    #[test]
    fn recommended_grows_with_level() {
        let data = game_data::GameData::bundled().unwrap();
        let crew = CrewData::bundled();
        assert!(recommended(&data, &crew, 10) > recommended(&data, &crew, 5));
    }
}
