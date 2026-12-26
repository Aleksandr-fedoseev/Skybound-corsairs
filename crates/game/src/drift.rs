//! Roguelike «Штормовой дрейф» (Волна 3).
//!
//! 6 шагов без траты припасов: на каждом шаге развилка из 2–3 узлов (Бой, Элита, Костёр-ремонт,
//! Алтарь бури, Наёмник в пути — даёт попробовать неоткрытого героя, Босс дрейфа).
//! После побед игрок выбирает 1 из 3 даров, которые складываются до конца забега.

use battle_core::{Rng, UnitMods};
use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::abyss::ActivitiesDirty;
use crate::audio::Sfx;
use crate::battle_screen::{Boost, CustomFight, FightKind};
use crate::crew::Roster;
use crate::gear::{Gear, GearData};
use crate::menu::{GOLD, PARCHMENT, Profile, Toast, Voyage, pressable, text};
use crate::save::now;
use crate::story::VoyageRequest;
use crate::style::{self, Look};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct DriftData {
    pub total_steps: usize,
    pub relics: Vec<DriftRelic>,
}

#[derive(Clone, Deserialize)]
pub struct DriftRelic {
    pub id: String,
    pub name: String,
    pub desc: String,
    #[serde(default)]
    pub boost_hp: f32,
    #[serde(default)]
    pub boost_atk: f32,
    #[serde(default)]
    pub boost_spd: f32,
    #[serde(default)]
    pub mods: UnitMods,
}

impl DriftData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/drift.json"))
            .expect("data/drift.json корректен")
    }

    pub fn relic(&self, id: &str) -> Option<&DriftRelic> {
        self.relics.iter().find(|r| r.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Battle,
    Elite,
    Campfire,
    Altar,
    Mercenary,
    Boss,
}

impl NodeKind {
    pub fn label(self) -> &'static str {
        match self {
            NodeKind::Battle => "Абордаж",
            NodeKind::Elite => "Элитный бой",
            NodeKind::Campfire => "Ремонт у костра",
            NodeKind::Altar => "Алтарь бури",
            NodeKind::Mercenary => "Наёмник в пути",
            NodeKind::Boss => "Босс дрейфа",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            NodeKind::Battle => "Обычный бой · выбор 1 из 3 даров",
            NodeKind::Elite => "Сильный бой · +дар и больше осколков",
            NodeKind::Campfire => "Восстановить +45% HP всему отряду",
            NodeKind::Altar => "Отдать 15% HP отряда за мгновенный дар",
            NodeKind::Mercenary => "Взять гостевого героя (тест-драйв на забег!)",
            NodeKind::Boss => "Финал дрейфа · сундук и сетовое снаряжение",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DriftRun {
    pub seed: u64,
    pub step: usize,
    pub level: u32,
    pub ally_hp: Vec<(String, f32)>,
    /// Гостевой наёмник (id героя, даже если не открыт в Ростере) на время забега.
    pub guest: Option<String>,
    /// Собранные id даров-реликвий забега.
    pub boons: Vec<String>,
    /// Предложенные 3 дара на выбор после боя (если не пусто — ждём выбора игрока).
    pub pending_choices: Vec<String>,
    pub elites_beaten: u32,
}

/// Состояние Штормового дрейфа (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StormDrift {
    pub run: Option<DriftRun>,
    pub runs_cleared: u32,
}

impl StormDrift {
    pub fn start(&mut self, roster: &Roster, seed: u64) {
        let level = crate::arena::team_level(roster).max(5);
        let ally_hp = roster
            .team
            .iter()
            .map(|id| (id.clone(), 1.0))
            .collect();
        self.run = Some(DriftRun {
            seed,
            step: 1,
            level,
            ally_hp,
            guest: None,
            boons: Vec::new(),
            pending_choices: Vec::new(),
            elites_beaten: 0,
        });
    }

    pub fn step_options(run: &DriftRun, data: &DriftData) -> Vec<NodeKind> {
        if run.step >= data.total_steps {
            return vec![NodeKind::Boss];
        }
        if run.step == 1 {
            return vec![NodeKind::Battle, NodeKind::Mercenary];
        }
        let mut rng = Rng::new(run.seed ^ ((run.step as u64).wrapping_mul(7919)));
        let pool = [
            NodeKind::Battle,
            NodeKind::Elite,
            NodeKind::Campfire,
            NodeKind::Altar,
            NodeKind::Mercenary,
        ];
        let a = pool[(rng.next_u64() as usize) % 2]; // всегда минимум 1 боевой узел
        let b = pool[2 + ((rng.next_u64() as usize) % 3)];
        let c = pool[(rng.next_u64() as usize) % pool.len()];
        let mut out = vec![a, b];
        if !out.contains(&c) {
            out.push(c);
        }
        out
    }

    pub fn combined_bonuses(run: &DriftRun, data: &DriftData) -> (Boost, UnitMods) {
        let mut boost = Boost::default();
        let mut mods = UnitMods::default();
        for id in &run.boons {
            if let Some(r) = data.relic(id) {
                boost.hp += r.boost_hp;
                boost.atk += r.boost_atk;
                boost.spd += r.boost_spd;
                mods.add(&r.mods);
            }
        }
        (boost, mods)
    }

    pub fn roll_choices(run: &DriftRun, data: &DriftData) -> Vec<String> {
        let mut pool: Vec<&str> = data
            .relics
            .iter()
            .filter(|r| !run.boons.contains(&r.id))
            .map(|r| r.id.as_str())
            .collect();
        if pool.is_empty() {
            pool = data.relics.iter().map(|r| r.id.as_str()).collect();
        }
        let mut rng = Rng::new(run.seed ^ ((run.step as u64) << 11) ^ (run.boons.len() as u64));
        let mut out = Vec::new();
        for _ in 0..3.min(pool.len()) {
            let i = (rng.next_u64() as usize) % pool.len();
            out.push(pool.swap_remove(i).to_string());
        }
        out
    }

    pub fn pick_boon(&mut self, id: &str) -> bool {
        let Some(run) = &mut self.run else {
            return false;
        };
        if !run.pending_choices.iter().any(|c| c == id) {
            return false;
        }
        run.boons.push(id.to_string());
        run.pending_choices.clear();
        run.step += 1;
        true
    }

    pub fn on_battle_result(
        &mut self,
        win: bool,
        elite: bool,
        boss: bool,
        survivors: Vec<(String, f32)>,
        data: &DriftData,
        profile: &mut Profile,
        gear: &mut Gear,
        gear_data: &GearData,
    ) -> Summary {
        let Some(run) = &mut self.run else {
            return Summary::new("Штормовой дрейф завершён");
        };
        if !win {
            let step = run.step;
            self.run = None;
            let consolation = (step as u32) * 10;
            profile.abyss_shards += consolation;
            return Summary::new(format!("Дрейф прерван на шаге {step}"))
                .gain("abyss_shards", consolation as i64)
                .chip("Попробуйте другой набор даров!", Tone::Info);
        }
        // Обновляем переносимое HP.
        for (id, hp) in survivors {
            if let Some(slot) = run.ally_hp.iter_mut().find(|(h, _)| h == &id) {
                slot.1 = hp;
            }
        }
        if elite {
            run.elites_beaten += 1;
        }
        if boss {
            let elites = run.elites_beaten;
            let seed = run.seed;
            self.run = None;
            self.runs_cleared += 1;
            let doubloons = 90 + elites * 20;
            let shards = 45 + elites * 15;
            let details = 45;
            profile.doubloons += doubloons;
            profile.abyss_shards += shards;
            profile.details += details;
            let mut rng = Rng::new(seed ^ (self.runs_cleared as u64 * 997));
            let slot = (rng.next_u64() as usize) % gear_data.slots.len();
            let rarity = if elites >= 2 { 3 } else { 2 };
            let item = gear_data.make(slot, rarity, &mut rng);
            let item_desc = gear_data.describe(&item);
            gear.add(item);
            return Summary::new("Штормовой дрейф пройден!")
                .gain("doubloons", doubloons as i64)
                .gain("abyss_shards", shards as i64)
                .gain("details", details as i64)
                .chip(format!("Добыча: {item_desc}"), Tone::Gold);
        }
        run.pending_choices = Self::roll_choices(run, data);
        let shards = if elite { 20 } else { 10 };
        profile.abyss_shards += shards;
        Summary::new(format!("Шаг {} пройден!", run.step))
            .gain("abyss_shards", shards as i64)
            .chip("Выберите 1 из 3 даров в «Штормовом дрейфе»", Tone::Gold)
    }

    pub fn make_fight(run: &DriftRun, kind: NodeKind, data: &DriftData) -> CustomFight {
        let mut rng = Rng::new(run.seed ^ ((run.step as u64) * 31337));
        let pool = [
            "storm_ray",
            "cloud_jelly",
            "imperial_marine",
            "imperial_gunner",
            "clan_raider",
            "clan_gunner",
            "mist_hound",
            "thunder_eel",
            "aeromancer",
            "war_automaton",
        ];
        let boss_pool = ["storm_leviathan", "archive_guardian", "severin", "storm_hydra"];
        let lvl = run.level + (run.step as u32) * 2
            + match kind {
                NodeKind::Elite => 3,
                NodeKind::Boss => 5,
                _ => 0,
            };
        let enemies = if kind == NodeKind::Boss {
            let b = boss_pool[(rng.next_u64() as usize) % boss_pool.len()];
            let e1 = pool[(rng.next_u64() as usize) % pool.len()];
            let e2 = pool[(rng.next_u64() as usize) % pool.len()];
            vec![(b.to_string(), lvl), (e1.to_string(), lvl.saturating_sub(2)), (e2.to_string(), lvl.saturating_sub(2))]
        } else {
            let n = if kind == NodeKind::Elite { 4 } else { 3 };
            (0..n)
                .map(|_| (pool[(rng.next_u64() as usize) % pool.len()].to_string(), lvl))
                .collect()
        };
        let (boost, mods) = Self::combined_bonuses(run, data);
        let mut ally_hp = run.ally_hp.clone();
        // Если нанят гостевой наёмник — заменяет последний слот (или добавляется) на уровне забега!
        let mut forced_team: Vec<(String, u32)> = Vec::new();
        if let Some(guest) = &run.guest {
            if !ally_hp.iter().any(|(id, _)| id == guest) {
                if ally_hp.len() >= 4 {
                    ally_hp.pop();
                }
                ally_hp.push((guest.clone(), 1.0));
            }
            forced_team.push((guest.clone(), run.level));
        }
        CustomFight {
            title: format!("Штормовой дрейф · шаг {}/{} · {}", run.step, data.total_steps, kind.label()),
            kind: FightKind::Drift(kind == NodeKind::Elite, kind == NodeKind::Boss),
            enemies,
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp,
            charged: false,
            boost,
            wind: None,
            enemy_hp: if kind == NodeKind::Boss { 1.25 } else { 1.0 },
            turn_limit: None,
            extra_mods: mods,
            fixed_allies: forced_team,
            fixed_seed: None,
            fixed_front: None,
            force_manual: false,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(DriftData::bundled())
        .init_resource::<StormDrift>();
}

fn node_visual(kind: NodeKind) -> (&'static str, Color) {
    match kind {
        NodeKind::Battle => ("drift", Color::srgb(0.46, 0.78, 0.96)),
        NodeKind::Elite => ("trials", Color::srgb(0.95, 0.56, 0.30)),
        NodeKind::Campfire => ("treasure", Color::srgb(0.42, 0.88, 0.58)),
        NodeKind::Altar => ("relic", Color::srgb(0.78, 0.52, 0.98)),
        NodeKind::Mercenary => ("captain", GOLD),
        NodeKind::Boss => ("chest_abyss", Color::srgb(0.96, 0.36, 0.42)),
    }
}

/// Раздел «Штормовой дрейф» на экране Активностей.
pub fn section(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &DriftData,
    drift: &StormDrift,
    game: &GameData,
) {
    // Шапка режима
    style::glass_card_styled(
        col,
        Color::srgba(0.42, 0.82, 0.96, 0.65),
        Color::srgba(0.0, 0.0, 0.0, 0.44),
    )
    .with_children(|card| {
        card.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Node {
                    width: px(46),
                    height: px(46),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(10)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.10, 0.22, 0.34, 0.88)),
                BorderColor::all(Color::srgba(0.46, 0.84, 0.98, 0.85)),
            ))
            .with_child(style::icon(assets, "drift", 36.0));

            hdr.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                flex_grow: 1.0,
                flex_shrink: 1.0,
                ..default()
            })
            .with_children(|c| {
                c.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    top.spawn(style::heading(fonts, "Штормовой дрейф", 16.5, GOLD));
                    style::pill(
                        top,
                        fonts,
                        format!("Пройдено: {}", drift.runs_cleared),
                        Color::srgba(0.16, 0.32, 0.48, 0.9),
                    );
                });
                c.spawn(text(
                    fonts,
                    "Бесплатный рогалик-забег на 6 шагов: дары бури, развилки и тест-драйв наёмников!",
                    false,
                    11.5,
                    style::TEXT_DIM,
                ));
            });
        });
    });

    let Some(run) = &drift.run else {
        // Визуальный маршрут 6 шагов + особенности + награды финала + кнопка старта
        style::glass_card(col).with_children(|card| {
            card.spawn(style::heading(fonts, "Маршрут забега · 6 узлов", 14.5, Color::WHITE));

            // 6 кружков маршрута
            card.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(4),
                ..default()
            })
            .with_children(|track| {
                let labels = ["1", "2", "3", "4", "5", "Босс"];
                for (i, lbl) in labels.iter().enumerate() {
                    let is_boss = i == 5;
                    track
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                height: px(32),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(10)),
                                ..default()
                            },
                            BackgroundColor(if is_boss {
                                Color::srgba(0.40, 0.14, 0.18, 0.85)
                            } else {
                                style::GLASS_SUB
                            }),
                            BorderColor::all(if is_boss {
                                Color::srgba(0.96, 0.42, 0.42, 0.85)
                            } else {
                                style::GLASS_BORDER_SOFT
                            }),
                        ))
                        .with_child(style::heading(
                            fonts,
                            *lbl,
                            12.0,
                            if is_boss { GOLD } else { PARCHMENT },
                        ));
                }
            });

            // 3 компактные карточки механик
            card.spawn(Node {
                column_gap: px(6),
                ..default()
            })
            .with_children(|feats| {
                for (ico, title, sub, col_accent) in [
                    ("drift", "Без припасов", "HP переносится", Color::srgb(0.46, 0.82, 0.96)),
                    ("relic", "Дары бури", "1 из 3 за бой", Color::srgb(0.78, 0.56, 0.98)),
                    ("captain", "Наёмники", "Проба героев", GOLD),
                ] {
                    feats
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                padding: UiRect::axes(px(6), px(7)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: px(3),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::all(px(9)),
                                ..default()
                            },
                            BackgroundColor(style::GLASS_SUB),
                            BorderColor::all(col_accent.with_alpha(0.45)),
                        ))
                        .with_children(|f| {
                            f.spawn(style::icon(assets, ico, 24.0));
                            f.spawn(text(fonts, title, true, 11.0, col_accent));
                            f.spawn(text(fonts, sub, false, 10.0, style::TEXT_DIM));
                        });
                }
            });
        });

        // Награды финала и кнопка старта
        style::glass_card_styled(
            col,
            GOLD.with_alpha(0.65),
            Color::srgba(0.0, 0.0, 0.0, 0.44),
        )
        .with_children(|card| {
            card.spawn(style::heading(fonts, "Награда за победу над Боссом", 14.5, GOLD));
            card.spawn(Node {
                column_gap: px(6),
                row_gap: px(6),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|rew| {
                style::cost_capsule(
                    rew,
                    assets,
                    fonts,
                    &[("doubloons", 90), ("abyss_shards", 45), ("details", 45)],
                    11.5,
                    PARCHMENT,
                );
                rew.spawn((
                    Node {
                        padding: UiRect::axes(px(8), px(3)),
                        column_gap: px(4),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.28, 0.18, 0.06, 0.85)),
                    BorderColor::all(GOLD.with_alpha(0.75)),
                ))
                .with_children(|g| {
                    g.spawn(style::icon(assets, "gear_weapon", 16.0));
                    g.spawn(text(fonts, "Лег. сет (2+ элиты)", true, 10.5, GOLD));
                });
            });

            let mut btn = style::action_button(
                card,
                fonts,
                "Начать Штормовой дрейф",
                Look::Go,
                46.0,
                15.0,
            );
            pressable(&mut btn);
            btn.observe(|_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached(begin_drift);
            });
        });
        return;
    };

    // Статус текущего забега
    style::glass_card(col).with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn(style::heading(
                fonts,
                format!("Шаг {} из {} · даров: {}", run.step, data.total_steps, run.boons.len()),
                14.5,
                Color::WHITE,
            ));
            let mut quit = style::action_button(row, fonts, "Сброс", Look::Dark, 28.0, 11.5);
            pressable(&mut quit);
            quit.observe(|_: On<PointerClick>, mut commands: Commands| {
                commands.run_system_cached(abort_drift);
            });
        });

        style::glass_meter(
            card,
            fonts,
            (run.step.saturating_sub(1)) as f32 / data.total_steps.max(1) as f32,
            format!("Прогресс дрейфа: {}/{}", run.step, data.total_steps),
            Color::srgb(0.32, 0.76, 0.94),
            20.0,
        );

        // Состояние HP отряда с портретами
        card.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            ..default()
        })
        .with_children(|team_row| {
            for (hid, hp) in &run.ally_hp {
                team_row
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(2),
                        ..default()
                    })
                    .with_children(|slot| {
                        slot.spawn(style::medallion(assets, hid, 36.0, *hp <= 0.0));
                        let pct = (*hp * 100.0).round() as u32;
                        let col_hp = if *hp > 0.55 {
                            Color::srgb(0.46, 0.92, 0.58)
                        } else if *hp > 0.0 {
                            Color::srgb(0.96, 0.78, 0.34)
                        } else {
                            Color::srgb(0.92, 0.36, 0.38)
                        };
                        slot.spawn(text(fonts, format!("{pct}%"), true, 10.0, col_hp));
                    });
            }
            if let Some(guest) = &run.guest {
                let name = game.hero(guest).map_or(guest.as_str(), |h| h.name.as_str());
                team_row
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(7), px(4)),
                            column_gap: px(5),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.14, 0.30, 0.20, 0.8)),
                        BorderColor::all(Color::srgba(0.46, 0.92, 0.62, 0.7)),
                    ))
                    .with_children(|g| {
                        g.spawn(style::medallion(assets, guest, 26.0, false));
                        g.spawn(text(
                            fonts,
                            format!("Гость: {name}"),
                            true,
                            11.0,
                            Color::srgb(0.56, 0.94, 0.66),
                        ));
                    });
            }
        });

        if !run.boons.is_empty() {
            let names: Vec<&str> = run
                .boons
                .iter()
                .filter_map(|id| data.relic(id).map(|r| r.name.as_str()))
                .collect();
            card.spawn(Node {
                column_gap: px(5),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|b| {
                b.spawn(style::icon(assets, "relic", 18.0));
                b.spawn(text(fonts, names.join(" · "), false, 11.5, GOLD));
            });
        }
    });

    // Выбор дара после победы
    if !run.pending_choices.is_empty() {
        style::glass_card_styled(
            col,
            GOLD.with_alpha(0.8),
            Color::srgba(0.0, 0.0, 0.0, 0.45),
        )
        .with_children(|card| {
            card.spawn(style::heading(fonts, "Выберите 1 из 3 даров бури:", 15.5, GOLD));
            for id in &run.pending_choices {
                if let Some(relic) = data.relic(id) {
                    let rid = relic.id.clone();
                    let mut btn = card.spawn((
                        Node {
                            padding: UiRect::axes(px(10), px(9)),
                            column_gap: px(10),
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.5)),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.16, 0.12, 0.28, 0.90)),
                        BorderColor::all(GOLD),
                    ));
                    btn.with_children(|c| {
                        c.spawn(style::icon(assets, "relic", 30.0));
                        c.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(2),
                            flex_shrink: 1.0,
                            ..default()
                        })
                        .with_children(|txt| {
                            txt.spawn(style::heading(fonts, &relic.name, 14.0, GOLD));
                            txt.spawn(text(fonts, &relic.desc, false, 11.5, PARCHMENT));
                        });
                    });
                    pressable(&mut btn);
                    btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                        commands.run_system_cached_with(choose_boon, rid.clone());
                    });
                }
            }
        });
        return;
    }

    // Развилка узлов текущего шага
    let options = StormDrift::step_options(run, data);
    for kind in options {
        let (ico, accent) = node_visual(kind);
        style::glass_card_styled(
            col,
            accent.with_alpha(0.75),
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
                row.spawn((
                    Node {
                        width: px(42),
                        height: px(42),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(10)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(accent.with_alpha(0.18)),
                    BorderColor::all(accent.with_alpha(0.75)),
                ))
                .with_child(style::icon(assets, ico, 32.0));

                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|c| {
                    c.spawn(style::heading(fonts, kind.label(), 14.5, Color::WHITE));
                    c.spawn(text(fonts, kind.desc(), false, 11.5, style::TEXT_DIM));
                });
                let mut btn = style::action_button(row, fonts, "Выбрать", Look::Go, 36.0, 12.5);
                pressable(&mut btn);
                btn.observe(move |_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached_with(enter_node, kind);
                });
            });
        });
    }
}

fn begin_drift(
    roster: Res<Roster>,
    mut drift: ResMut<StormDrift>,
    mut dirty: ResMut<ActivitiesDirty>,
    mut sfx: MessageWriter<Sfx>,
) {
    drift.start(&roster, now() ^ 0x5EED);
    sfx.write(Sfx("click"));
    dirty.0 = true;
}

fn abort_drift(mut drift: ResMut<StormDrift>, mut dirty: ResMut<ActivitiesDirty>) {
    drift.run = None;
    dirty.0 = true;
}

fn choose_boon(
    In(id): In<String>,
    mut drift: ResMut<StormDrift>,
    mut dirty: ResMut<ActivitiesDirty>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: ResMut<Toast>,
) {
    if drift.pick_boon(&id) {
        sfx.write(Sfx("done"));
        toast.show("Дар выбран! Переходим к следующему шагу");
        dirty.0 = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn enter_node(
    In(kind): In<NodeKind>,
    data: Res<DriftData>,
    mut drift: ResMut<StormDrift>,
    roster: Res<Roster>,
    screen: Res<crate::battle_screen::BattleScreen>,
    mut voyage: ResMut<Voyage>,
    mut req: MessageWriter<VoyageRequest>,
    mut dirty: ResMut<ActivitiesDirty>,
    mut toast: ResMut<Toast>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(run) = &mut drift.run else {
        return;
    };
    match kind {
        NodeKind::Campfire => {
            for (_, hp) in &mut run.ally_hp {
                if *hp <= 0.0 {
                    *hp = 0.50;
                } else {
                    *hp = (*hp + 0.45).min(1.0);
                }
            }
            run.step += 1;
            sfx.write(Sfx("done"));
            toast.show("Отряд отдохнул у костра: +45% HP (павшие подняты)");
            dirty.0 = true;
        }
        NodeKind::Altar => {
            for (_, hp) in &mut run.ally_hp {
                if *hp > 0.2 {
                    *hp = (*hp - 0.15).max(0.15);
                }
            }
            let choices = StormDrift::roll_choices(run, &data);
            if let Some(first) = choices.first() {
                run.boons.push(first.clone());
                let name = data.relic(first).map_or(first.as_str(), |r| r.name.as_str());
                toast.show(&format!("Алтарь бури даровал: «{name}» (−15% HP)"));
            }
            run.step += 1;
            sfx.write(Sfx("ssr"));
            dirty.0 = true;
        }
        NodeKind::Mercenary => {
            let unowned: Vec<String> = screen
                .data
                .heroes
                .iter()
                .filter(|h| !roster.owns(&h.id))
                .map(|h| h.id.clone())
                .collect();
            let pool = if !unowned.is_empty() {
                unowned
            } else {
                screen.data.heroes.iter().map(|h| h.id.clone()).collect()
            };
            let mut rng = Rng::new(run.seed ^ (run.step as u64 * 911));
            let picked = pool[(rng.next_u64() as usize) % pool.len()].clone();
            let name = screen
                .data
                .hero(&picked)
                .map_or_else(|| picked.clone(), |h| h.name.clone());
            run.guest = Some(picked);
            run.step += 1;
            sfx.write(Sfx("ssr"));
            toast.show(&format!("К дрейфу присоединился наёмник: {name}!"));
            dirty.0 = true;
        }
        NodeKind::Battle | NodeKind::Elite | NodeKind::Boss => {
            let fight = StormDrift::make_fight(run, kind, &data);
            voyage.custom = Some(fight);
            voyage.from = Screen::Activities;
            req.write(VoyageRequest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::CrewData;
    use crate::menu::MenuData;

    #[test]
    fn drift_run_stacks_boons_and_rewards_boss_clear() {
        let data = DriftData::bundled();
        let mut drift = StormDrift::default();
        let roster = Roster::new(&CrewData::bundled());
        let mut profile = Profile::new(&MenuData::bundled().start);
        let mut gear = Gear::default();
        let gear_data = GearData::bundled();

        drift.start(&roster, 777);
        assert!(drift.run.is_some());
        drift.on_battle_result(
            true,
            true,
            false,
            vec![("ren".into(), 0.8)],
            &data,
            &mut profile,
            &mut gear,
            &gear_data,
        );
        let choice = drift.run.as_ref().unwrap().pending_choices[0].clone();
        assert!(drift.pick_boon(&choice));
        assert_eq!(drift.run.as_ref().unwrap().boons.len(), 1);

        drift.on_battle_result(
            true,
            false,
            true,
            vec![("ren".into(), 0.7)],
            &data,
            &mut profile,
            &mut gear,
            &gear_data,
        );
        assert!(drift.run.is_none());
        assert_eq!(drift.runs_cleared, 1);
        assert_eq!(gear.items.len(), 1);
    }
}
