//! Стихийные испытания — 5 башен по стихиям (Волна 2).
//!
//! В каждую башню пускает только героев указанной стихии (или всех имеющихся этой стихии),
//! заставляя качать весь ростер, а не только один отряд из 4 героев.
//! Награды: дублоны, лоции, осколки Бездны, а на 5/10/15/20 этажах — носовые фигуры и реликвии.

use std::collections::HashMap;

use battle_core::Element;
use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::crew::Roster;
use crate::menu::{GOLD, Profile, Toast, Voyage, pressable, text};
use crate::relics::Relics;
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct TrialsData {
    pub unlock_cleared: usize,
    pub max_floor: u32,
    pub base_level: u32,
    pub level_step: u32,
    pub towers: Vec<TowerDef>,
}

#[derive(Clone, Deserialize)]
pub struct TowerDef {
    pub element: Element,
    pub name: String,
    pub enemies: Vec<String>,
}

impl TrialsData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/trials.json"))
            .expect("data/trials.json корректен")
    }

    pub fn tower(&self, elem: Element) -> Option<&TowerDef> {
        self.towers.iter().find(|t| t.element == elem)
    }

    pub fn floor_enemies(&self, tower: &TowerDef, floor: u32) -> Vec<(String, u32)> {
        let lvl = self.base_level + (floor.saturating_sub(1)) * self.level_step;
        let count = if floor.is_multiple_of(5) { 4 } else { 3 };
        (0..count)
            .map(|i| {
                let id = &tower.enemies[(floor as usize + i) % tower.enemies.len()];
                (id.clone(), lvl + if i == 0 && floor.is_multiple_of(5) { 2 } else { 0 })
            })
            .collect()
    }

    pub fn fight(&self, tower: &TowerDef, floor: u32) -> CustomFight {
        CustomFight {
            title: format!("{} · этаж {floor}", tower.name),
            kind: FightKind::Trial(tower.element, floor),
            enemies: self.floor_enemies(tower, floor),
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: Vec::new(),
            charged: false,
            boost: Default::default(),
            wind: Some(tower.element),
            enemy_hp: 1.0,
            turn_limit: None,
            extra_mods: Default::default(),
            fixed_allies: Vec::new(),
            fixed_seed: None,
            fixed_front: None,
            force_manual: false,
        }
    }
}

/// Прогресс по каждой из 5 стихийных башен (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Trials {
    /// Стихия → пройденный этаж (0..=max_floor).
    pub best: HashMap<Element, u32>,
}

impl Trials {
    pub fn best_for(&self, elem: Element) -> u32 {
        self.best.get(&elem).copied().unwrap_or(0)
    }

    pub fn complete(
        &mut self,
        elem: Element,
        floor: u32,
        profile: &mut Profile,
        relics: &mut Relics,
    ) -> Summary {
        let cur = self.best_for(elem);
        if floor != cur + 1 {
            return Summary::new("Этаж башни уже пройден")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        self.best.insert(elem, floor);
        let doubloons = 30 + floor * 5;
        let shards = 15 + floor * 2;
        let charts = if floor.is_multiple_of(2) { 1 } else { 0 };
        let figs = if floor.is_multiple_of(5) { 1 } else { 0 };
        profile.doubloons += doubloons;
        profile.abyss_shards += shards;
        profile.charts += charts;
        profile.figureheads += figs;

        let mut sum = Summary::new(format!("Этаж {floor} башни пройден!"))
            .gain("doubloons", doubloons as i64)
            .gain("abyss_shards", shards as i64)
            .gain("charts", charts as i64)
            .gain("figureheads", figs as i64);

        if floor == 10 {
            let relic_id = match elem {
                Element::Wind => "storm_chronometer",
                Element::Mist => "aether_aegis",
                Element::Lightning => "black_mark",
                Element::Steel => "crimson_fang",
                Element::Powder => "healer_bell",
            };
            if relics.unlock(relic_id) {
                sum = sum.chip("Новая Реликвия открыта!", Tone::Gold);
            }
        }
        sum
    }
}

/// Герои игрока, подходящие для указанной стихийной башни (до 4 сильнейших по уровню).
pub fn eligible_heroes(roster: &Roster, data: &GameData, elem: Element) -> Vec<String> {
    let mut ids: Vec<String> = roster
        .owned()
        .into_iter()
        .filter(|id| data.hero(id).is_some_and(|h| h.element == elem))
        .collect();
    ids.sort_by(|a, b| roster.level(b).cmp(&roster.level(a)));
    ids.truncate(4);
    ids
}

pub fn plugin(app: &mut App) {
    app.insert_resource(TrialsData::bundled())
        .init_resource::<Trials>();
}

fn element_key(elem: Element) -> &'static str {
    match elem {
        Element::Wind => "wind",
        Element::Mist => "mist",
        Element::Lightning => "lightning",
        Element::Steel => "steel",
        Element::Powder => "powder",
    }
}

fn element_color(elem: Element) -> Color {
    match elem {
        Element::Wind => Color::srgb(0.42, 0.88, 0.72),
        Element::Mist => Color::srgb(0.56, 0.78, 0.96),
        Element::Lightning => Color::srgb(0.76, 0.56, 0.98),
        Element::Steel => Color::srgb(0.84, 0.80, 0.68),
        Element::Powder => Color::srgb(0.96, 0.56, 0.32),
    }
}

fn tower_relic_id(elem: Element) -> &'static str {
    match elem {
        Element::Wind => "storm_chronometer",
        Element::Mist => "aether_aegis",
        Element::Lightning => "black_mark",
        Element::Steel => "crimson_fang",
        Element::Powder => "healer_bell",
    }
}

/// Раздел «Стихийные испытания» внутри экрана «Активности» — максимум визуала, минимум текста.
#[allow(clippy::too_many_arguments)]
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &TrialsData,
    trials: &Trials,
    roster: &Roster,
    game: &GameData,
    cleared: usize,
) {
    let locked = cleared < data.unlock_cleared;
    let total_max = (data.towers.len() as u32) * data.max_floor;
    let total_best: u32 = data.towers.iter().map(|t| trials.best_for(t.element)).sum();

    // Визуальный верхний баннер с островом Башни стихий
    col.spawn(Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: px(12),
        margin: UiRect::bottom(px(2)),
        ..default()
    })
    .with_children(|hero| {
        hero.spawn((
            Node {
                width: px(96),
                height: px(118),
                flex_shrink: 0.0,
                ..default()
            },
            ImageNode::new(assets.load("ui/island_trials.png")),
            style::UiFloat::new(0.2, 4.0),
            Pickable::IGNORE,
        ));
        hero.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            flex_grow: 1.0,
            flex_shrink: 1.0,
            ..default()
        })
        .with_children(|info| {
            if locked {
                style::locked_card(
                    info,
                    assets,
                    fonts,
                    &format!("Этап {}", data.unlock_cleared),
                    &format!("{cleared} / {}", data.unlock_cleared),
                );
            } else {
                style::glass_meter(
                    info,
                    fonts,
                    total_best as f32 / total_max.max(1) as f32,
                    format!("{total_best} / {total_max}"),
                    Color::srgb(0.30, 0.76, 0.88),
                    24.0,
                );
                info.spawn(Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|r| {
                    style::cost_capsule(
                        r,
                        assets,
                        fonts,
                        &[("doubloons", 35), ("abyss_shards", 17)],
                        11.5,
                        GOLD,
                    );
                });
            }
        });
    });

    // 5 ярких стихийных карточек с уникальными реликвиями 10-го этажа и медальонами отряда
    for tower in &data.towers {
        let best = trials.best_for(tower.element);
        let next = (best + 1).min(data.max_floor);
        let done = best >= data.max_floor;
        let squad = eligible_heroes(roster, game, tower.element);
        let can_go = !locked && !done && !squad.is_empty();
        let accent = element_color(tower.element);
        let relic_art = format!("ui/relic_{}.png", tower_relic_id(tower.element));

        style::glass_card_styled(
            col,
            accent.with_alpha(if can_go { 0.80 } else { 0.42 }),
            Color::srgba(0.0, 0.0, 0.0, 0.42),
        )
        .with_children(|card| {
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                // Крупная эмблема стихии
                row.spawn((
                    Node {
                        width: px(50),
                        height: px(50),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(12)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(accent.with_alpha(0.18)),
                    BorderColor::all(accent.with_alpha(0.85)),
                ))
                .with_child((
                    Node {
                        width: px(38),
                        height: px(38),
                        ..default()
                    },
                    ImageNode::new(
                        assets.load(format!("ui/element_{}.png", element_key(tower.element))),
                    ),
                ));

                // Название + шкала этажей + медальоны отряда
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|mid| {
                    mid.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|top| {
                        top.spawn(style::heading(fonts, &tower.name, 14.5, Color::WHITE));
                        top.spawn(text(
                            fonts,
                            format!("{best}/{}", data.max_floor),
                            true,
                            12.0,
                            accent,
                        ));
                    });

                    mid.spawn(Node {
                        column_gap: px(5),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|line| {
                        for id in &squad {
                            let lvl_txt = format!("Ур.{}", roster.level(id));
                            style::hero_portrait_card(
                                line,
                                assets,
                                fonts,
                                id,
                                46.0,
                                56.0,
                                style::CardTier::Rare,
                                accent,
                                Some(&lvl_txt),
                                None,
                                false,
                            );
                        }
                        // Уникальная реликвия 10-го этажа этой башни
                        line.spawn((
                            Node {
                                width: px(32),
                                height: px(32),
                                margin: UiRect::left(px(4)),
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(8)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.24, 0.14, 0.34, 0.85)),
                            BorderColor::all(GOLD.with_alpha(if best >= 10 { 0.45 } else { 0.85 })),
                        ))
                        .with_child((
                            Node {
                                width: px(24),
                                height: px(24),
                                ..default()
                            },
                            ImageNode {
                                image: assets.load(relic_art),
                                color: Color::WHITE.with_alpha(if best >= 10 { 0.45 } else { 1.0 }),
                                ..default()
                            },
                        ));
                    });
                });

                // Кнопка входа или замочек
                let label = if locked {
                    format!("Этаж {}", data.unlock_cleared)
                } else if done {
                    "ОК".to_string()
                } else if squad.is_empty() {
                    "0/4".to_string()
                } else {
                    format!("Этаж {next}")
                };
                let mut btn = style::action_button(
                    row,
                    fonts,
                    label,
                    if can_go { Look::Go } else { Look::Off },
                    40.0,
                    13.5,
                );
                if can_go {
                    let elem = tower.element;
                    pressable(&mut btn);
                    btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                        commands.run_system_cached_with(start_trial, (elem, next));
                    });
                }
            });
        });
    }
}

fn start_trial(
    In((elem, floor)): In<(Element, u32)>,
    data: Res<TrialsData>,
    roster: Res<Roster>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
    mut toast: ResMut<Toast>,
) {
    let Some(tower) = data.tower(elem) else {
        return;
    };
    let squad = eligible_heroes(&roster, &screen.data, elem);
    if squad.is_empty() {
        toast.show("Нет героев этой стихии — наймите их в Таверне!");
        return;
    }
    let mut fight = data.fight(tower, floor);
    // Передаём отфильтрованный стихийный отряд через ally_hp (1.0 = полное здоровье).
    fight.ally_hp = squad.into_iter().map(|id| (id, 1.0)).collect();
    voyage.custom = Some(fight);
    voyage.from = Screen::Activities;
    req.write(VoyageRequest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuData;

    #[test]
    fn trial_tower_grants_relic_at_floor_10() {
        let mut trials = Trials::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let mut relics = Relics::default();
        for f in 1..=10 {
            trials.complete(Element::Wind, f, &mut profile, &mut relics);
        }
        assert_eq!(trials.best_for(Element::Wind), 10);
        assert!(relics.owns("storm_chronometer"));
    }
}
