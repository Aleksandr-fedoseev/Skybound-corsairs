//! Кодекс, Бестиарий, Личные бои героев и Кузня Реликвий (вкладка внутри Журнала капитана).
//!
//! Полная прокрутка без обрезки списков: портреты героев и врагов (`ui/unit_<id>.png`),
//! награды иконками и ковка 8 Реликвий Старого мира.

use std::collections::HashMap;

use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::{CustomFight, FightKind};
use crate::captain::CaptainOpen;
use crate::crew::Roster;
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Progress, Toast, Voyage, pressable, text};
use crate::relics::{RelicData, Relics};
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct CodexData {
    pub hero_unlock_doubloons: u32,
    pub enemy_unlock_doubloons: u32,
    pub trial_reward_doubloons: u32,
    pub trial_reward_charts: u32,
    pub bios: HashMap<String, HeroBio>,
}

#[derive(Clone, Deserialize)]
pub struct HeroBio {
    pub bio: String,
    pub trial_title: String,
    pub enemies: Vec<(String, u32)>,
}

impl CodexData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/codex.json"))
            .expect("data/codex.json корректен")
    }
}

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Codex {
    pub claimed_heroes: Vec<String>,
    pub claimed_enemies: Vec<String>,
    pub trials_done: Vec<String>,
}

impl Codex {
    pub fn discovered_enemies(game: &GameData, cleared: usize) -> Vec<String> {
        let mut seen = Vec::new();
        for stage in game.stages.iter().take(cleared.min(game.stages.len())) {
            for e in &stage.enemies {
                if !seen.contains(&e.enemy) {
                    seen.push(e.enemy.clone());
                }
            }
        }
        seen
    }

    pub fn claimable_count(&self, roster: &Roster, game: &GameData, cleared: usize) -> usize {
        let heroes = roster
            .owned()
            .into_iter()
            .filter(|id| !self.claimed_heroes.contains(id))
            .count();
        let enemies = Self::discovered_enemies(game, cleared)
            .into_iter()
            .filter(|id| !self.claimed_enemies.contains(id))
            .count();
        heroes + enemies
    }

    pub fn finish_hero_trial(
        &mut self,
        hero_id: &str,
        data: &CodexData,
        roster: &mut Roster,
        profile: &mut Profile,
    ) -> Summary {
        if self.trials_done.iter().any(|h| h == hero_id) {
            return Summary::new("Личное испытание уже пройдено")
                .chip("награда выдаётся один раз", Tone::Info);
        }
        self.trials_done.push(hero_id.to_string());
        roster.recruit(hero_id);
        profile.doubloons += data.trial_reward_doubloons;
        profile.charts += data.trial_reward_charts;
        Summary::new("Личное испытание пройдено!")
            .chip("+1 копия героя", Tone::Gold)
            .gain("doubloons", data.trial_reward_doubloons as i64)
            .gain("charts", data.trial_reward_charts as i64)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CodexTab {
    #[default]
    Heroes,
    Enemies,
    Relics,
}

#[derive(Resource, Default)]
pub struct CodexSubTab(pub CodexTab);

pub fn plugin(app: &mut App) {
    let initial = match std::env::var("SKYBOUND_MODAL").as_deref() {
        Ok("codex_enemies") => CodexTab::Enemies,
        Ok("codex_relics") => CodexTab::Relics,
        _ => CodexTab::Heroes,
    };
    app.insert_resource(CodexData::bundled())
        .init_resource::<Codex>()
        .insert_resource(CodexSubTab(initial));
}

/// Содержимое вкладки «Кодекс» внутри Журнала капитана (с подвкладками и полной прокруткой).
#[allow(clippy::too_many_arguments)]
pub fn tab_content(
    p: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: CodexTab,
    data: &CodexData,
    codex: &Codex,
    roster: &Roster,
    game: &GameData,
    progress: &Progress,
    relic_data: &RelicData,
    relics: &Relics,
    profile: &Profile,
) {
    let discovered = Codex::discovered_enemies(game, progress.cleared);

    // 3 компактных переключателя разделов Кодекса
    p.spawn(Node {
        column_gap: px(6),
        ..default()
    })
    .with_children(|row| {
        for (t, label) in [
            (CodexTab::Heroes, "Герои и бои"),
            (CodexTab::Enemies, "Бестиарий"),
            (CodexTab::Relics, "Реликвии"),
        ] {
            let active = t == tab;
            let mut b = row.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: px(32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(if active {
                    Color::srgba(0.24, 0.20, 0.08, 0.90)
                } else {
                    style::GLASS_SUB
                }),
                BorderColor::all(if active {
                    GOLD
                } else {
                    style::GLASS_BORDER_SOFT
                }),
            ));
            b.with_child(style::heading(
                fonts,
                label,
                12.0,
                if active { GOLD } else { PARCHMENT },
            ));
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut sub: ResMut<CodexSubTab>,
                      mut rebuild: ResMut<MenuRebuild>| {
                    sub.0 = t;
                    rebuild.0 = true;
                },
            );
        }
    });

    match tab {
        CodexTab::Heroes => {
            let claimable = roster
                .owned()
                .into_iter()
                .filter(|id| !codex.claimed_heroes.contains(id))
                .count();
            if claimable > 0 {
                let mut btn = style::action_button(
                    p,
                    fonts,
                    format!(
                        "Забрать награды Кодекса (+{} дубл.)",
                        claimable as u32 * data.hero_unlock_doubloons
                    ),
                    Look::Go,
                    36.0,
                    13.0,
                );
                pressable(&mut btn);
                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(claim_codex_heroes);
                });
            }

            style::scroll_area(p, 8.0).with_children(|list| {
                for hero in game.heroes.iter().filter(|h| roster.owns(&h.id)) {
                    let bio = data.bios.get(&hero.id);
                    let done = codex.trials_done.contains(&hero.id);
                    list.spawn((
                        Node {
                            padding: UiRect::axes(px(10), px(9)),
                            column_gap: px(10),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                        BackgroundColor(style::GLASS_SUB),
                        BorderColor::all(style::GLASS_BORDER_SOFT),
                    ))
                    .with_children(|row| {
                        row.spawn(style::medallion(assets, &hero.id, 46.0, false));
                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(3),
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            ..default()
                        })
                        .with_children(|c| {
                            c.spawn(Node {
                                column_gap: px(6),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|h| {
                                h.spawn(style::heading(fonts, &hero.name, 14.0, Color::WHITE));
                                h.spawn(text(
                                    fonts,
                                    crate::crew::element_label(hero.element),
                                    false,
                                    11.0,
                                    GOLD,
                                ));
                            });
                            c.spawn(text(
                                fonts,
                                bio.map_or("", |b| b.bio.as_str()),
                                false,
                                11.0,
                                style::TEXT_DIM,
                            ));
                        });
                        if bio.is_some() {
                            let hid = hero.id.clone();
                            let mut btn = style::action_button(
                                row,
                                fonts,
                                if done { "Пройдено" } else { "Бой" },
                                if done { Look::Off } else { Look::Go },
                                34.0,
                                12.5,
                            );
                            if !done {
                                pressable(&mut btn);
                                btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached_with(start_hero_trial, hid.clone());
                                });
                            }
                        }
                    });
                }
            });
        }
        CodexTab::Enemies => {
            let claimable = discovered
                .iter()
                .filter(|id| !codex.claimed_enemies.contains(id))
                .count();
            style::glass_meter(
                p,
                fonts,
                discovered.len() as f32 / game.enemies.len().max(1) as f32,
                format!("Изучено врагов: {} / {}", discovered.len(), game.enemies.len()),
                Color::srgb(0.32, 0.72, 0.88),
                20.0,
            );
            if claimable > 0 {
                let mut btn = style::action_button(
                    p,
                    fonts,
                    format!(
                        "Забрать награды Бестиария (+{} дубл.)",
                        claimable as u32 * data.enemy_unlock_doubloons
                    ),
                    Look::Go,
                    36.0,
                    13.0,
                );
                pressable(&mut btn);
                btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached(claim_codex_enemies);
                });
            }

            // 2-колоночная сетка портретов встреченных врагов
            style::scroll_area(p, 8.0).with_children(|scroll| {
                if discovered.is_empty() {
                    scroll.spawn(text(
                        fonts,
                        "Пройдите первый этап кампании, чтобы открыть записи о врагах",
                        false,
                        12.5,
                        style::TEXT_DIM,
                    ));
                    return;
                }
                scroll
                    .spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: px(8),
                        row_gap: px(8),
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|grid| {
                        for id in &discovered {
                            if let Some(enemy) = game.enemy(id) {
                                grid.spawn((
                                    Node {
                                        width: percent(48.5),
                                        padding: UiRect::axes(px(8), px(8)),
                                        column_gap: px(8),
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(10)),
                                        ..default()
                                    },
                                    BackgroundColor(style::GLASS_SUB),
                                    BorderColor::all(style::GLASS_BORDER_SOFT),
                                ))
                                .with_children(|card| {
                                    card.spawn((
                                        Node {
                                            width: px(42),
                                            height: px(42),
                                            flex_shrink: 0.0,
                                            ..default()
                                        },
                                        ImageNode::new(assets.load(format!("ui/unit_{id}.png"))),
                                        Pickable::IGNORE,
                                    ));
                                    card.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(2),
                                        flex_shrink: 1.0,
                                        ..default()
                                    })
                                    .with_children(|c| {
                                        c.spawn(style::heading(fonts, &enemy.name, 12.0, Color::WHITE));
                                        c.spawn(text(
                                            fonts,
                                            crate::crew::element_label(enemy.element),
                                            false,
                                            11.0,
                                            GOLD,
                                        ));
                                    });
                                });
                            }
                        }
                    });
            });
        }
        CodexTab::Relics => {
            let can_forge = profile.storm_cores >= relic_data.forge_cores
                && profile.abyss_shards >= relic_data.forge_shards;
            p.spawn((
                Node {
                    padding: UiRect::axes(px(10), px(6)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(style::GLASS_SUB),
                BorderColor::all(style::GLASS_BORDER_SOFT),
            ))
            .with_children(|bar| {
                bar.spawn(style::heading(
                    fonts,
                    format!("Открыто: {}/{}", relics.owned.len(), relic_data.relics.len()),
                    12.5,
                    Color::srgb(0.90, 0.72, 1.0),
                ));
                style::cost_capsule(
                    bar,
                    assets,
                    fonts,
                    &[
                        ("storm_cores", relic_data.forge_cores),
                        ("abyss_shards", relic_data.forge_shards),
                    ],
                    11.5,
                    if can_forge { Color::WHITE } else { style::COST_RED },
                );
            });

            style::scroll_area(p, 8.0).with_children(|list| {
                for r in &relic_data.relics {
                    let owned = relics.owns(&r.id);
                    let wearer = relics.wearer(&r.id);
                    list.spawn((
                        Node {
                            padding: UiRect::axes(px(10), px(8)),
                            column_gap: px(10),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(11)),
                            ..default()
                        },
                        BackgroundColor(if owned {
                            Color::srgba(0.18, 0.12, 0.28, 0.88)
                        } else {
                            style::GLASS_SUB
                        }),
                        BorderColor::all(if owned {
                            Color::srgb(0.76, 0.46, 0.94)
                        } else {
                            style::GLASS_BORDER_SOFT
                        }),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Node {
                                width: px(46),
                                height: px(46),
                                flex_shrink: 0.0,
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(10)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.32, 0.16, 0.50, 0.35)),
                            BorderColor::all(Color::srgba(0.76, 0.46, 0.94, 0.60)),
                        ))
                        .with_child(style::icon(assets, "relic", 38.0));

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
                                &r.name,
                                13.5,
                                if owned { GOLD } else { PARCHMENT },
                            ));
                            c.spawn(text(fonts, &r.desc, false, 11.0, style::TEXT_DIM));
                        });

                        if let Some(hid) = wearer {
                            row.spawn(style::medallion(assets, hid, 36.0, false));
                        } else if owned {
                            style::tag(
                                row,
                                fonts,
                                "Свободна",
                                Color::srgba(0.14, 0.34, 0.24, 0.85),
                                Color::srgb(0.36, 0.84, 0.56),
                                Color::WHITE,
                            );
                        } else {
                            let rid = r.id.clone();
                            let mut btn = style::action_button(
                                row,
                                fonts,
                                "Ковать",
                                if can_forge { Look::Go } else { Look::Off },
                                32.0,
                                12.0,
                            );
                            if can_forge {
                                pressable(&mut btn);
                                btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                                    commands.run_system_cached_with(forge_relic, rid.clone());
                                });
                            }
                        }
                    });
                }
            });
        }
    }
}

fn claim_codex_heroes(
    data: Res<CodexData>,
    roster: Res<Roster>,
    mut codex: ResMut<Codex>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let mut n = 0u32;
    for id in roster.owned() {
        if !codex.claimed_heroes.contains(&id) {
            codex.claimed_heroes.push(id);
            n += 1;
        }
    }
    if n > 0 {
        let got = n * data.hero_unlock_doubloons;
        profile.doubloons += got;
        sfx.write(Sfx("coin"));
        toast.show(&format!("Кодекс героев: +{got} дублонов!"));
        rebuild.0 = true;
    }
}

fn claim_codex_enemies(
    data: Res<CodexData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    progress: Res<Progress>,
    mut codex: ResMut<Codex>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    let mut n = 0u32;
    for id in Codex::discovered_enemies(&screen.data, progress.cleared) {
        if !codex.claimed_enemies.contains(&id) {
            codex.claimed_enemies.push(id);
            n += 1;
        }
    }
    if n > 0 {
        let got = n * data.enemy_unlock_doubloons;
        profile.doubloons += got;
        sfx.write(Sfx("coin"));
        toast.show(&format!("Бестиарий: +{got} дублонов!"));
        rebuild.0 = true;
    }
}

fn forge_relic(
    In(id): In<String>,
    data: Res<RelicData>,
    mut relics: ResMut<Relics>,
    mut profile: ResMut<Profile>,
    mut toast: ResMut<Toast>,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
) {
    if relics.owns(&id) {
        return;
    }
    if profile.storm_cores < data.forge_cores || profile.abyss_shards < data.forge_shards {
        toast.show("Не хватает буревых ядер или осколков Бездны");
        return;
    }
    profile.storm_cores -= data.forge_cores;
    profile.abyss_shards -= data.forge_shards;
    relics.unlock(&id);
    let name = data.get(&id).map_or(id.as_str(), |r| r.name.as_str());
    sfx.write(Sfx("ssr"));
    toast.show(&format!("Выкована Реликвия «{name}»! Наденьте её в Экипаже"));
    rebuild.0 = true;
}

fn start_hero_trial(
    In(hero_id): In<String>,
    data: Res<CodexData>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut cap_open: ResMut<CaptainOpen>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
) {
    let Some(bio) = data.bios.get(&hero_id) else {
        return;
    };
    let name = screen
        .data
        .hero(&hero_id)
        .map_or(hero_id.as_str(), |h| h.name.as_str());
    cap_open.0 = None;
    voyage.custom = Some(CustomFight {
        title: format!("{name} · {}", bio.trial_title),
        kind: FightKind::HeroTrial(hero_id),
        enemies: bio.enemies.clone(),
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
        fixed_allies: Vec::new(),
        fixed_seed: None,
        fixed_front: None,
        force_manual: false,
    });
    voyage.from = Screen::Menu;
    req.write(VoyageRequest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::CrewData;
    use crate::menu::MenuData;

    #[test]
    fn hero_trial_grants_copy_and_rewards_once() {
        let data = CodexData::bundled();
        let mut codex = Codex::default();
        let mut roster = Roster::new(&CrewData::bundled());
        let mut profile = Profile::new(&MenuData::bundled().start);
        let before_copies = roster.copies("ren");
        let before_doubloons = profile.doubloons;
        codex.finish_hero_trial("ren", &data, &mut roster, &mut profile);
        assert_eq!(roster.copies("ren"), before_copies + 1);
        assert_eq!(profile.doubloons, before_doubloons + data.trial_reward_doubloons);
        codex.finish_hero_trial("ren", &data, &mut roster, &mut profile);
        assert_eq!(roster.copies("ren"), before_copies + 1);
    }
}
