//! Кодекс, Бестиарий, Личные задания героев и Кузня Реликвий (Волна 2).
//!
//! Открывается с левой панели главного меню («Кодекс»).
//! 3 вкладки:
//! - «Герои»: досье, награда за открытие героя (+30 дубл.) и разовый личный бой героя (+копия, +60 дубл., +2 лоции).
//! - «Бестиарий»: встреченные враги и боссы (+15 дубл. за каждую запись).
//! - «Реликвии»: каталог 8 Реликвий Старого мира, ковка за буревые ядра + осколки Бездны, и кто носит.

use std::collections::HashMap;

use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::audio::Sfx;
use crate::battle_screen::{CustomFight, FightKind};
use crate::crew::Roster;
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Progress, RED_DOT, Toast, Voyage, pressable, text};
use crate::relics::{RelicData, Relics};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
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

/// Прогресс Кодекса и личных испытаний героев (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Codex {
    pub claimed_heroes: Vec<String>,
    pub claimed_enemies: Vec<String>,
    pub trials_done: Vec<String>,
}

impl Codex {
    /// Враги, которые встречаются в пройденных этапах кампании.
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CodexTab {
    Heroes,
    Enemies,
    Relics,
}

#[derive(Resource, Default)]
pub struct CodexOpen(pub Option<CodexTab>);

pub fn plugin(app: &mut App) {
    app.insert_resource(CodexData::bundled())
        .init_resource::<Codex>()
        .init_resource::<CodexOpen>();
}

/// Кнопка «Кодекс» слева на главной (под «Рынок»).
pub fn button(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    claimable: usize,
) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(364),
            left: px(10),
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
        c.spawn(style::icon(assets, "codex", 30.0));
        c.spawn(style::heading(fonts, "Кодекс", 13.0, PARCHMENT));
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
        |_: On<PointerClick>, mut open: ResMut<CodexOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(CodexTab::Heroes);
            rebuild.0 = true;
        },
    );
}

/// Панель Кодекса поверх главного меню.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    root: &mut ChildSpawnerCommands,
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
                    hdr.spawn(style::heading(fonts, "Кодекс и Реликвии", 18.5, style::GLASS_GOLD));
                    let mut close = style::action_button(hdr, fonts, "×", Look::Dark, 34.0, 18.0);
                    pressable(&mut close);
                    close.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<CodexOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = None;
                            rebuild.0 = true;
                        },
                    );
                });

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
                                height: px(36),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Skin(if active { Look::TabOn } else { Look::TabOff }),
                        ));
                        b.with_child(style::heading(
                            fonts,
                            label,
                            13.0,
                            if active { Color::WHITE } else { PARCHMENT },
                        ));
                        pressable(&mut b);
                        b.observe(
                            move |_: On<PointerClick>,
                                  mut open: ResMut<CodexOpen>,
                                  mut rebuild: ResMut<MenuRebuild>| {
                                open.0 = Some(t);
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
                                    "Забрать награды за героев (+{} дубл.)",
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

                        p.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(6),
                            ..default()
                        })
                        .with_children(|list| {
                            // Показываем до 7 открытых героев с их личным испытанием.
                            for hero in game.heroes.iter().filter(|h| roster.owns(&h.id)).take(7) {
                                let bio = data.bios.get(&hero.id);
                                let done = codex.trials_done.contains(&hero.id);
                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(px(9), px(6)),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        column_gap: px(8),
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(9)),
                                        ..default()
                                    },
                                    BackgroundColor(style::GLASS_SUB),
                                    BorderColor::all(style::GLASS_BORDER_SOFT),
                                ))
                                .with_children(|row| {
                                    row.spawn(style::medallion(assets, &hero.id, 38.0, false));
                                    row.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(1),
                                        flex_grow: 1.0,
                                        flex_shrink: 1.0,
                                        ..default()
                                    })
                                    .with_children(|c| {
                                        c.spawn(style::heading(fonts, &hero.name, 13.5, Color::WHITE));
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
                                            if done { "Пройдено" } else { "Личный бой" },
                                            if done { Look::Off } else { Look::Go },
                                            32.0,
                                            11.5,
                                        );
                                        if !done {
                                            pressable(&mut btn);
                                            btn.observe(
                                                move |_: On<PointerClick>, mut commands: Commands| {
                                                    commands.run_system_cached_with(
                                                        start_hero_trial,
                                                        hid.clone(),
                                                    );
                                                },
                                            );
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
                        p.spawn(text(
                            fonts,
                            format!(
                                "Открыто врагов: {} / {}",
                                discovered.len(),
                                game.enemies.len()
                            ),
                            false,
                            12.5,
                            PARCHMENT,
                        ));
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
                        p.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(5),
                            ..default()
                        })
                        .with_children(|list| {
                            for id in discovered.iter().take(8) {
                                if let Some(enemy) = game.enemy(id) {
                                    list.spawn((
                                        Node {
                                            padding: UiRect::axes(px(10), px(6)),
                                            justify_content: JustifyContent::SpaceBetween,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(px(1)),
                                            border_radius: BorderRadius::all(px(8)),
                                            ..default()
                                        },
                                        BackgroundColor(style::GLASS_SUB),
                                        BorderColor::all(style::GLASS_BORDER_SOFT),
                                    ))
                                    .with_children(|row| {
                                        row.spawn(style::heading(fonts, &enemy.name, 13.0, Color::WHITE));
                                        row.spawn(text(
                                            fonts,
                                            format!(
                                                "Стихия: {} · атака {}",
                                                crate::crew::element_label(enemy.element),
                                                enemy.base_stats.atk
                                            ),
                                            false,
                                            11.5,
                                            style::TEXT_DIM,
                                        ));
                                    });
                                }
                            }
                        });
                    }
                    CodexTab::Relics => {
                        let can_forge = profile.storm_cores >= relic_data.forge_cores
                            && profile.abyss_shards >= relic_data.forge_shards;
                        p.spawn(text(
                            fonts,
                            format!(
                                "Реликвий открыто: {}/{} · Ковка: {} ядр. + {} оск. Бездны",
                                relics.owned.len(),
                                relic_data.relics.len(),
                                relic_data.forge_cores,
                                relic_data.forge_shards
                            ),
                            false,
                            11.5,
                            style::TEXT_DIM,
                        ));
                        p.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(5),
                            ..default()
                        })
                        .with_children(|list| {
                            for r in &relic_data.relics {
                                let owned = relics.owns(&r.id);
                                let wearer = relics
                                    .wearer(&r.id)
                                    .and_then(|h| game.hero(h))
                                    .map(|h| h.name.as_str());
                                list.spawn((
                                    Node {
                                        padding: UiRect::axes(px(9), px(6)),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        column_gap: px(8),
                                        border: UiRect::all(px(1)),
                                        border_radius: BorderRadius::all(px(9)),
                                        ..default()
                                    },
                                    BackgroundColor(if owned {
                                        Color::srgba(0.18, 0.12, 0.28, 0.85)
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
                                    row.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(1),
                                        flex_grow: 1.0,
                                        flex_shrink: 1.0,
                                        ..default()
                                    })
                                    .with_children(|c| {
                                        c.spawn(style::heading(
                                            fonts,
                                            &r.name,
                                            12.5,
                                            if owned { GOLD } else { PARCHMENT },
                                        ));
                                        c.spawn(text(fonts, &r.desc, false, 10.5, style::TEXT_DIM));
                                    });
                                    if owned {
                                        row.spawn(text(
                                            fonts,
                                            wearer.map_or("В Экипаже".to_string(), |w| format!("На: {w}")),
                                            true,
                                            11.0,
                                            Color::srgb(0.56, 0.94, 0.66),
                                        ));
                                    } else {
                                        let rid = r.id.clone();
                                        let mut btn = style::action_button(
                                            row,
                                            fonts,
                                            "Выковать",
                                            if can_forge { Look::Go } else { Look::Off },
                                            30.0,
                                            11.5,
                                        );
                                        if can_forge {
                                            pressable(&mut btn);
                                            btn.observe(
                                                move |_: On<PointerClick>, mut commands: Commands| {
                                                    commands.run_system_cached_with(
                                                        forge_relic,
                                                        rid.clone(),
                                                    );
                                                },
                                            );
                                        }
                                    }
                                });
                            }
                        });
                    }
                }
            });
    });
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
    mut codex_open: ResMut<CodexOpen>,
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
    codex_open.0 = None;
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
        // Повторное прохождение не даёт награду второй раз.
        codex.finish_hero_trial("ren", &data, &mut roster, &mut profile);
        assert_eq!(roster.copies("ren"), before_copies + 1);
    }
}
