//! «Испытания тактика» — 6 пазл-боёв с фиксированным отрядом и ручным таймингом ульт (Волна 3).
//!
//! Не зависят от прокачки и доната: у всех игроков одинаковые герои, уровни и seed.
//! Автобой при входе в пазл принудительно выключен — нужно нажимать ульты в нужный момент.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::menu::{GOLD, PARCHMENT, Profile, Voyage, pressable, text};
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct PuzzleData {
    pub reward_doubloons: u32,
    pub reward_charts: u32,
    pub reward_letters: u32,
    pub puzzles: Vec<PuzzleDef>,
}

#[derive(Clone, Deserialize)]
pub struct PuzzleDef {
    pub id: String,
    pub name: String,
    pub hint: String,
    pub seed: u64,
    pub front: usize,
    pub allies: Vec<(String, u32)>,
    pub enemies: Vec<(String, u32)>,
}

impl PuzzleData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/puzzles.json"))
            .expect("data/puzzles.json корректен")
    }

    pub fn get(&self, id: &str) -> Option<&PuzzleDef> {
        self.puzzles.iter().find(|p| p.id == id)
    }

    pub fn fight(&self, def: &PuzzleDef) -> CustomFight {
        CustomFight {
            title: format!("Тактика · {}", def.name),
            kind: FightKind::Puzzle(def.id.clone()),
            enemies: def.enemies.clone(),
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: Vec::new(),
            charged: false,
            boost: Default::default(),
            wind: None,
            enemy_hp: 1.0,
            turn_limit: None,
            extra_mods: Default::default(),
            fixed_allies: def.allies.clone(),
            fixed_seed: Some(def.seed),
            fixed_front: Some(def.front),
            force_manual: true,
        }
    }
}

/// Пройденные пазлы (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzles {
    pub solved: Vec<String>,
}

impl Puzzles {
    pub fn solve(&mut self, id: &str, data: &PuzzleData, profile: &mut Profile) -> Summary {
        if self.solved.iter().any(|s| s == id) {
            return Summary::new("Испытание уже решено!")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        self.solved.push(id.to_string());
        profile.doubloons += data.reward_doubloons;
        profile.charts += data.reward_charts;
        profile.letters += data.reward_letters;
        Summary::new("Тактическая задача решена!")
            .gain("doubloons", data.reward_doubloons as i64)
            .gain("charts", data.reward_charts as i64)
            .gain("letters", data.reward_letters as i64)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(PuzzleData::bundled())
        .init_resource::<Puzzles>();
}

/// Раздел «Испытания тактика» на экране Активностей.
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &PuzzleData,
    puzzles: &Puzzles,
) {
    style::glass_card(col).with_children(|card| {
        card.spawn(style::heading(
            fonts,
            format!("Испытания тактика ({}/{})", puzzles.solved.len(), data.puzzles.len()),
            16.5,
            GOLD,
        ));
        card.spawn(text(
            fonts,
            "Фиксированный отряд и ручные ульты: решает только тактика! За задачу: дублоны, лоции и лист.",
            false,
            12.0,
            style::TEXT_DIM,
        ));
    });

    for p in &data.puzzles {
        let solved = puzzles.solved.contains(&p.id);
        style::glass_card(col).with_children(|card| {
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                row.spawn(style::icon(assets, "puzzle", 32.0));
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(style::heading(
                        fonts,
                        &p.name,
                        14.5,
                        if solved { Color::srgb(0.56, 0.94, 0.66) } else { Color::WHITE },
                    ));
                    c.spawn(text(fonts, &p.hint, false, 11.5, PARCHMENT));
                });
                let pid = p.id.clone();
                let mut btn = style::action_button(
                    row,
                    fonts,
                    if solved { "Повтор" } else { "Решить" },
                    if solved { Look::Dark } else { Look::Go },
                    36.0,
                    12.5,
                );
                pressable(&mut btn);
                btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached_with(start_puzzle, pid.clone());
                });
            });
        });
    }
}

fn start_puzzle(
    In(id): In<String>,
    data: Res<PuzzleData>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
) {
    let Some(def) = data.get(&id) else {
        return;
    };
    voyage.custom = Some(data.fight(def));
    voyage.from = Screen::Activities;
    req.write(VoyageRequest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn puzzle_grants_rewards_once_and_all_units_exist() {
        let data = PuzzleData::bundled();
        let game = game_data::GameData::bundled().unwrap();
        for p in &data.puzzles {
            for (h, _) in &p.allies {
                assert!(game.hero(h).is_some(), "неизвестный герой {h} в пазле {}", p.id);
            }
            for (e, _) in &p.enemies {
                assert!(game.enemy(e).is_some(), "неизвестный враг {e} в пазле {}", p.id);
            }
        }
        let mut state = Puzzles::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let before = profile.doubloons;
        state.solve("p_charge", &data, &mut profile);
        assert_eq!(profile.doubloons, before + data.reward_doubloons);
        state.solve("p_charge", &data, &mut profile);
        assert_eq!(profile.doubloons, before + data.reward_doubloons);
    }
}
