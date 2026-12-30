//! Ивент «Имперская блокада»: 15 волн подряд, здоровье не восстанавливается, павшие выбывают.
//!
//! После каждой второй волны — выбор одного усиления из трёх на всю оборону (здоровье, атака,
//! лечение, ульты, залп, подлечить, поднять павших, больше добычи). На 5-й, 10-й и 15-й волне —
//! флагман-босс, на некоторых — ветер боя. Уровень врагов растёт с прогрессом главы, как в Руинах.
//! Награда за волну — раз в неделю. Настройки — блок `blockade` в `data/events.json`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{Boost, CustomFight, FightKind};
use crate::events::{Bundle, WeekEvents, days_left, week, week_left};
use crate::menu::{GOLD, PARCHMENT, Profile, Voyage, pressable};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Deserialize)]
pub struct BlockadeData {
    pub name: String,
    pub level_base: f32,
    /// На столько растёт уровень врагов за каждый пройденный этап главы.
    pub level_per_stage: f32,
    /// Усиление — после каждой такой по счёту волны.
    pub boon_every: usize,
    /// Сколько усилений на выбор.
    pub choices: usize,
    pub waves: Vec<Wave>,
    pub boons: Vec<Boon>,
}

#[derive(Deserialize)]
pub struct Wave {
    pub enemies: Vec<String>,
    /// Поправка уровня волны к общему.
    #[serde(default)]
    pub add: i32,
    pub reward: Bundle,
    #[serde(default)]
    pub wind: Option<battle_core::Element>,
    /// Имя флагмана: волна-босс.
    #[serde(default)]
    pub flagship: Option<String>,
}

/// Усиление на всю оборону. Доли — прибавки; `mend`/`revive` срабатывают сразу при выборе.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Boon {
    pub id: String,
    pub name: String,
    pub about: String,
    pub hp: f32,
    pub atk: f32,
    pub spd: f32,
    pub heal: f32,
    pub skill: f32,
    pub broadside: f32,
    /// Множитель накопления ульт (0 — без изменений).
    pub energy: u32,
    /// Сразу подлечить выживших на эту долю.
    pub mend: f32,
    /// Сразу поднять павших с этой долей здоровья.
    pub revive: f32,
    /// Награда за волны больше на эту долю.
    pub plunder: f32,
}

/// Идущая оборона: следующая волна, здоровье героев, взятые усиления и предложенные на выбор.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct BlockadeRun {
    pub wave: usize,
    pub hp: Vec<(String, f32)>,
    #[serde(default)]
    pub boons: Vec<String>,
    /// Усиления на выбор: пока не выбрано, в бой нельзя.
    #[serde(default)]
    pub offer: Vec<String>,
}

impl BlockadeData {
    pub fn boon(&self, id: &str) -> Option<&Boon> {
        self.boons.iter().find(|b| b.id == id)
    }

    /// Уровень врагов волны при `cleared` пройденных этапах главы.
    pub fn level(&self, cleared: usize, wave: usize) -> u32 {
        let base = self.level_base + self.level_per_stage * cleared as f32;
        (base.round() as i32 + self.waves[wave].add).max(1) as u32
    }

    /// Усиления героев от взятого.
    fn boost(&self, taken: &[String]) -> (Boost, u32) {
        let mut b = Boost::default();
        let mut energy = 1;
        for boon in taken.iter().filter_map(|id| self.boon(id)) {
            b.hp += boon.hp;
            b.atk += boon.atk;
            b.spd += boon.spd;
            b.heal += boon.heal;
            b.skill += boon.skill;
            b.broadside += boon.broadside;
            energy = energy.max(boon.energy);
        }
        (b, energy)
    }

    fn plunder(&self, taken: &[String]) -> f32 {
        1.0 + taken
            .iter()
            .filter_map(|id| self.boon(id))
            .map(|b| b.plunder)
            .sum::<f32>()
    }

    /// Враги волны; с главы 6 эскадру сменяет флот Вейла.
    fn enemies(&self, cleared: usize, wave: usize) -> Vec<(String, u32)> {
        let level = self.level(cleared, wave);
        let mut out: Vec<(String, u32)> = self.waves[wave]
            .enemies
            .iter()
            .map(|id| (id.clone(), level))
            .collect();
        if let Some(theme) = crate::weekly::themes().blockade(cleared) {
            theme.apply(&mut out);
        }
        out
    }

    pub fn fight(&self, run: &BlockadeRun, cleared: usize) -> CustomFight {
        let w = &self.waves[run.wave];
        let (boost, energy) = self.boost(&run.boons);
        let title = match &w.flagship {
            Some(name) => format!("{} · волна {} · {name}", self.name, run.wave + 1),
            None => format!(
                "{} · волна {} из {}",
                self.name,
                run.wave + 1,
                self.waves.len()
            ),
        };
        CustomFight {
            title,
            kind: FightKind::Blockade(run.wave),
            enemies: self.enemies(cleared, run.wave),
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: energy,
            ally_hp: run.hp.clone(),
            charged: true,
            boost,
            wind: w.wind,
            enemy_hp: 1.0,
            turn_limit: None,
            extra_mods: Default::default(),
            fixed_allies: Vec::new(),
            fixed_seed: None,
            fixed_front: None,
            force_manual: false,
        }
    }

    /// Три усиления на выбор после волны `wave`: из ещё не взятых, свои на каждой неделе.
    fn offer(&self, week: u64, wave: usize, taken: &[String]) -> Vec<String> {
        let mut pool: Vec<&Boon> = self
            .boons
            .iter()
            .filter(|b| !taken.contains(&b.id))
            .collect();
        let mut rng = battle_core::Rng::new(week * 101 + wave as u64 * 7 + 1);
        let mut out = Vec::new();
        while out.len() < self.choices && !pool.is_empty() {
            let i = (rng.next_u64() % pool.len() as u64) as usize;
            out.push(pool.remove(i).id.clone());
        }
        out
    }
}

impl WeekEvents {
    pub(crate) fn run(&self) -> Option<&BlockadeRun> {
        if self.week == week() {
            self.blockade_run.as_ref()
        } else {
            None
        }
    }

    /// Волна отбита: здоровье — дальше, награда — за новую волну недели, после каждой второй —
    /// выбор усиления.
    pub fn blockade_win(
        &mut self,
        wave: usize,
        hp: Vec<(String, f32)>,
        data: &BlockadeData,
        profile: &mut Profile,
    ) -> Summary {
        self.roll_week();
        let taken = self.run().map(|r| r.boons.clone()).unwrap_or_default();
        let mut sum = Summary::new(format!("Волна {} отбита!", wave + 1)).team(&hp);
        if wave + 1 > self.blockade_best {
            self.blockade_best = wave + 1;
            let reward = data.waves[wave].reward.scaled(data.plunder(&taken));
            reward.put(profile);
            sum = sum.bundle(&reward);
        }
        if wave + 1 >= data.waves.len() {
            self.blockade_run = None;
            return sum.chip("Блокада снята!", Tone::Gold);
        }
        let offer = if (wave + 1).is_multiple_of(data.boon_every) {
            data.offer(self.week, wave, &taken)
        } else {
            Vec::new()
        };
        self.blockade_run = Some(BlockadeRun {
            wave: wave + 1,
            hp,
            boons: taken,
            offer,
        });
        sum
    }

    pub fn blockade_lose(&mut self, wave: usize) -> Summary {
        self.roll_week();
        self.blockade_run = None;
        Summary::new(format!("Блокада прорвана на волне {}", wave + 1)).chip(
            format!("лучший за неделю: {} волн", self.blockade_best),
            Tone::Info,
        )
    }

    /// Взять усиление из предложенных: «сразу»-усиления меняют здоровье отряда.
    pub fn choose_boon(&mut self, id: &str, data: &BlockadeData) {
        let Some(run) = self.blockade_run.as_mut() else {
            return;
        };
        if !run.offer.iter().any(|o| o == id) {
            return;
        }
        if let Some(boon) = data.boon(id) {
            for (_, f) in &mut run.hp {
                if *f > 0.0 {
                    *f = (*f + boon.mend).min(1.0);
                } else if boon.revive > 0.0 {
                    *f = boon.revive;
                }
            }
        }
        run.boons.push(id.to_string());
        run.offer.clear();
    }
}

/// Карточка Блокады в стиле полноэкранного Honkai-ивента поверх арта `bg_event_blockade.jpg`.
pub fn card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &BlockadeData,
    week_events: &WeekEvents,
    cleared: usize,
    team: &[String],
) {
    let best = if week_events.week == week() {
        week_events.blockade_best
    } else {
        0
    };
    let run = week_events.run().cloned();
    let wave = run.as_ref().map_or(0, |r| r.wave);
    let total = data.waves.len();
    let headline = if best >= total && run.is_none() {
        "Блокада снята!".to_string()
    } else {
        format!("Волна {} / {total}", wave + 1)
    };

    // 0. Полноэкранная постер-зона: оставляем верх иллюстрации дредноута открытым и дышащим!
    col.spawn((
        Node {
            height: px(282),
            padding: UiRect::new(px(6), px(6), px(0), px(8)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            row_gap: px(6),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|hero| {
        hero.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexEnd,
            column_gap: px(10),
            ..default()
        })
        .with_children(|bottom| {
            // Левая часть постера: бейдж ивента, крупный заголовок и счётчик времени.
            bottom
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5),
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|left| {
                    left.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|tags| {
                        style::tag(
                            tags,
                            fonts,
                            "ИВЕНТ НЕДЕЛИ",
                            Color::srgba(0.66, 0.16, 0.14, 0.92),
                            Color::srgb(0.98, 0.50, 0.36),
                            Color::WHITE,
                        );
                        style::tag(
                            tags,
                            fonts,
                            days_left(week_left()),
                            Color::srgba(0.06, 0.10, 0.18, 0.88),
                            style::GLASS_BORDER,
                            style::GLASS_GOLD,
                        );
                    });
                    left.spawn(style::heading(
                        fonts,
                        data.name.to_uppercase(),
                        27.0,
                        Color::WHITE,
                    ));
                    left.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|sub| {
                        sub.spawn(style::heading(fonts, headline, 15.5, style::GLASS_GOLD));
                        style::tag(
                            sub,
                            fonts,
                            format!("Рекорд {best}/{total}"),
                            Color::srgba(0.06, 0.10, 0.18, 0.85),
                            style::GLASS_BORDER_SOFT,
                            PARCHMENT,
                        );
                    });
                });

            // Правая часть постера: парящая главная награда — Сундук ивента с ореолом.
            bottom
                .spawn((
                    Node {
                        width: px(78),
                        height: px(86),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(12)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode {
                        image: assets.load(style::CardTier::Legendary.file()),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    },
                    BorderColor::all(style::GLASS_GOLD),
                    BoxShadow::new(GOLD.with_alpha(0.45), px(0), px(2), px(1), px(14)),
                    style::UiFloat::new(0.2, 3.2),
                ))
                .with_children(|prize| {
                    prize.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(74),
                            height: px(74),
                            ..default()
                        },
                        ImageNode::new(assets.load("fx/glow.png"))
                            .with_color(GOLD.with_alpha(0.65)),
                        style::UiGlowPulse::new(0.0),
                        Pickable::IGNORE,
                    ));
                    prize.spawn(style::icon(assets, "chest_event", 54.0));
                    prize.spawn(style::heading(fonts, "15 волн", 10.5, Color::WHITE));
                });
        });
    });

    // 1. Компактный командный док: 15-узловой трек волн, HP отряда и взятые усиления.
    let mut dock = style::glass_card(col);
    dock.insert(style::UiPopIn::staggered(0.04, 0.0, 16.0, 0.96, 0.28));
    dock.with_children(|card| {
        // 15-узловой трек волн (флагманы на 5, 10, 15).
        card.spawn(Node {
            align_items: AlignItems::Center,
            padding: UiRect::vertical(px(2)),
            ..default()
        })
        .with_children(|track| {
            for i in 0..total {
                let is_flagship = data.waves[i].flagship.is_some();
                let passed = i < wave || (run.is_none() && i < best);
                let current = run.is_some() && i == wave;
                let sz = if is_flagship { 20.0 } else { 11.0 };
                let (bg, border) = if current {
                    (style::GLASS_GOLD, Color::WHITE)
                } else if passed {
                    (Color::srgb(0.76, 0.56, 0.18), style::GLASS_GOLD)
                } else if is_flagship {
                    (
                        Color::srgba(0.64, 0.16, 0.16, 0.95),
                        Color::srgb(0.98, 0.48, 0.36),
                    )
                } else {
                    (style::GLASS_SUB, style::GLASS_BORDER_SOFT)
                };
                track
                    .spawn((
                        Node {
                            width: px(sz),
                            height: px(sz),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(if current || is_flagship { 1.5 } else { 1.0 })),
                            border_radius: BorderRadius::MAX,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(bg),
                        BorderColor::all(border),
                    ))
                    .with_children(|dot| {
                        if is_flagship {
                            dot.spawn(style::heading(fonts, (i + 1).to_string(), 10.0, Color::WHITE));
                        }
                    });
                if i + 1 < total {
                    track.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: px(2),
                            ..default()
                        },
                        BackgroundColor(if passed {
                            Color::srgba(0.95, 0.74, 0.28, 0.90)
                        } else {
                            Color::srgba(0.55, 0.62, 0.76, 0.28)
                        }),
                    ));
                }
            }
        });

        card.spawn((
            Node {
                height: px(1),
                ..default()
            },
            BackgroundColor(style::GLASS_BORDER_SOFT),
        ));

        let hp: Vec<(String, f32)> = match &run {
            Some(r) => r.hp.clone(),
            None => team.iter().map(|id| (id.clone(), 1.0)).collect(),
        };
        crate::ruins::team_hp(card, assets, fonts, &hp);

        // Взятые усиления — компактная лента тегов.
        if let Some(r) = run.as_ref().filter(|r| !r.boons.is_empty()) {
            card.spawn(Node {
                column_gap: px(6),
                row_gap: px(5),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|row| {
                for b in r.boons.iter().filter_map(|id| data.boon(id)) {
                    style::tag(
                        row,
                        fonts,
                        b.name.clone(),
                        Color::srgba(0.42, 0.30, 0.08, 0.85),
                        style::GLASS_BORDER,
                        style::GLASS_GOLD,
                    );
                }
            });
        }
    });

    // 2. Выбор усиления — 3 вертикальные карты благословений в ряд (Honkai Simulated Universe), или следующая волна.
    if let Some(r) = run.as_ref().filter(|r| !r.offer.is_empty()) {
        col.spawn((
            Node {
                margin: UiRect::new(px(4), px(0), px(4), px(0)),
                ..default()
            },
            style::heading(fonts, "Выберите усиление", 17.5, style::GLASS_GOLD),
        ));
        col.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|row| {
            for (idx, id) in r.offer.iter().enumerate() {
                if let Some(boon) = data.boon(id) {
                    boon_card(row, assets, fonts, boon, idx);
                }
            }
        });
    } else if let Some(w) = data.waves.get(wave) {
        wave_card(
            col,
            assets,
            fonts,
            data,
            w,
            wave,
            best,
            run.as_ref(),
            cleared,
        );
    }
}

/// Следующая волна: враги, рисованные гача-карточки наград и «В бой».
#[allow(clippy::too_many_arguments)]
fn wave_card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &BlockadeData,
    w: &Wave,
    wave: usize,
    best: usize,
    run: Option<&BlockadeRun>,
    cleared: usize,
) {
    let flagship = w.flagship.is_some();
    let (border, shadow) = if flagship {
        (
            Color::srgb(0.95, 0.42, 0.34),
            Color::srgba(0.88, 0.24, 0.20, 0.42),
        )
    } else {
        (style::GLASS_BORDER, Color::srgba(0.0, 0.0, 0.0, 0.48))
    };
    let mut stage = style::glass_card_styled(col, border, shadow);
    stage.insert(style::UiPopIn::staggered(0.10, 0.0, 18.0, 0.96, 0.30));
    stage.with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            row.spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|left| {
                left.spawn(style::heading(
                    fonts,
                    format!("Волна {}", wave + 1),
                    19.0,
                    GOLD,
                ));
                if let Some(name) = &w.flagship {
                    style::tag(
                        left,
                        fonts,
                        name.clone(),
                        Color::srgba(0.66, 0.16, 0.16, 0.94),
                        Color::srgb(0.98, 0.48, 0.38),
                        Color::WHITE,
                    );
                }
            });
            if wave < best {
                style::tag(
                    row,
                    fonts,
                    "Награда получена",
                    style::GLASS_SUB,
                    style::GLASS_BORDER_SOFT,
                    style::TEXT_DIM,
                );
            }
        });

        let ids: Vec<String> = data
            .enemies(cleared, wave)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        // Слева — враги волны, справа — рисованные гача-карточки наград (плотная композиция без пустот).
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|mid| {
            mid.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            })
            .with_children(|left| {
                crate::map::enemies_row(left, assets, fonts, &ids, w.wind, PARCHMENT);
            });
            if wave >= best {
                let taken = run.map(|r| r.boons.clone()).unwrap_or_default();
                let reward = w.reward.scaled(data.plunder(&taken));
                let items = reward.items();
                if !items.is_empty() {
                    mid.spawn(Node {
                        column_gap: px(6),
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|right| {
                        for (kind, qty) in items {
                            crate::events::reward_mini_card(right, assets, fonts, kind, qty);
                        }
                    });
                }
            }
        });

        let label = if run.is_some() {
            format!("В бой · волна {}", wave + 1)
        } else {
            "Начать оборону".to_string()
        };
        go_button(card, fonts, &label, cleared);
    });
}

fn boon_icon(boon: &Boon) -> &'static str {
    if boon.revive > 0.0 || boon.mend > 0.0 || boon.heal > 0.0 {
        "ui/class_support.png"
    } else if boon.energy > 1 {
        "ui/icon_energy.png"
    } else if boon.plunder > 0.0 {
        "ui/icon_doubloons.png"
    } else if boon.hp > 0.0 {
        "ui/class_tank.png"
    } else if boon.broadside > 0.0 {
        "ui/element_powder.png"
    } else if boon.spd > 0.0 {
        "ui/element_wind.png"
    } else {
        "ui/class_damage.png"
    }
}

/// Вертикальная гача-карта благословения (Honkai Simulated Universe): клик по всей карте.
fn boon_card(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    boon: &Boon,
    idx: usize,
) {
    let tier = if boon.revive > 0.0 || boon.energy > 1 || boon.plunder > 0.0 {
        style::CardTier::Legendary
    } else if boon.atk > 0.0 || boon.broadside > 0.0 {
        style::CardTier::Epic
    } else {
        style::CardTier::Rare
    };
    let id = boon.id.clone();
    let mut card = row.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(214),
            padding: UiRect::new(px(14), px(14), px(15), px(14)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            row_gap: px(8),
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::all(px(13)),
            overflow: Overflow::clip(),
            ..default()
        },
        ImageNode {
            image: assets.load(tier.file()),
            image_mode: NodeImageMode::Stretch,
            visual_box: VisualBox::BorderBox,
            ..default()
        },
        BorderColor::all(tier.glow()),
        BoxShadow::new(tier.glow().with_alpha(0.35), px(0), px(4), px(1), px(12)),
        style::UiPopIn::card(0.04 + idx as f32 * 0.06),
    ));
    card.with_children(|c| {
        c.spawn(Node {
            width: px(58),
            height: px(58),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|em| {
            em.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: px(66),
                    height: px(66),
                    ..default()
                },
                ImageNode::new(assets.load("fx/glow.png"))
                    .with_color(tier.glow().with_alpha(0.65)),
                style::UiGlowPulse::new(idx as f32 * 1.1),
                Pickable::IGNORE,
            ));
            em.spawn((
                Node {
                    width: px(42),
                    height: px(42),
                    ..default()
                },
                ImageNode::new(assets.load(boon_icon(boon))),
                Pickable::IGNORE,
            ));
        });

        c.spawn((
            style::heading(fonts, boon.name.clone(), 14.5, Color::WHITE),
            TextLayout::justify(Justify::Center),
        ));

        c.spawn((
            Text::new(boon.about.clone()),
            fonts.text(false, 11.5),
            TextColor(PARCHMENT),
            TextLayout::justify(Justify::Center),
            Pickable::IGNORE,
        ));

        c.spawn((
            Node {
                width: percent(100),
                height: px(32),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Skin(Look::Go),
            Pickable::IGNORE,
        ))
        .with_child(style::heading(fonts, "Взять", 13.5, Color::WHITE));
    });
    pressable(&mut card);
    style::hover_lift(&mut card);
    card.observe(
        move |_: On<PointerClick>,
              data: Res<crate::events::EventData>,
              mut week_events: ResMut<WeekEvents>,
              mut dirty: ResMut<crate::abyss::ActivitiesDirty>| {
            week_events.choose_boon(&id, &data.blockade);
            dirty.0 = true;
        },
    );
}

/// «Начать оборону» (весь отряд, полное здоровье) или «В бой · волна N».
fn go_button(card: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, cleared: usize) {
    let mut go = style::action_button(card, fonts, label, Look::Go, 48.0, 17.5);
    pressable(&mut go);
    style::hover_lift(&mut go);
    go.observe(
        move |_: On<PointerClick>,
              data: Res<crate::events::EventData>,
              roster: Res<crate::crew::Roster>,
              mut week_events: ResMut<WeekEvents>,
              mut voyage: ResMut<Voyage>,
              mut requests: MessageWriter<VoyageRequest>| {
            week_events.roll_week();
            let run = match week_events.run() {
                Some(r) => r.clone(),
                None => BlockadeRun {
                    wave: 0,
                    hp: roster.team.iter().map(|id| (id.clone(), 1.0)).collect(),
                    ..default()
                },
            };
            week_events.blockade_run = Some(run.clone());
            *voyage = Voyage {
                stage: None,
                custom: Some(data.blockade.fight(&run, cleared)),
                from: Screen::Activities,
            };
            requests.write(VoyageRequest);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::EventData;
    use crate::menu::MenuData;

    #[test]
    fn hp_carries_boons_offered_and_rewards_once() {
        let data = EventData::bundled().blockade;
        let mut w = WeekEvents::default();
        let mut profile = Profile::new(&MenuData::bundled().start);
        let hp = vec![("ren".to_string(), 0.5), ("mei".to_string(), 0.0)];
        w.blockade_win(0, hp.clone(), &data, &mut profile);
        let run = w.blockade_run.clone().unwrap();
        assert_eq!((run.wave, run.hp.clone()), (1, hp.clone()));
        assert!(run.offer.is_empty(), "после 1-й волны выбора нет");
        // После 2-й — три разных усиления на выбор.
        w.blockade_win(1, hp.clone(), &data, &mut profile);
        let offer = w.blockade_run.clone().unwrap().offer;
        assert_eq!(offer.len(), data.choices);
        // «Второе дыхание» поднимает павших, остальное копится в списке.
        let revive = data
            .boons
            .iter()
            .find(|b| b.revive > 0.0)
            .unwrap()
            .id
            .clone();
        w.blockade_run.as_mut().unwrap().offer = vec![revive.clone()];
        w.choose_boon(&revive, &data);
        let run = w.blockade_run.clone().unwrap();
        assert!(run.offer.is_empty());
        assert!(run.hp[1].1 > 0.0);
        assert_eq!(run.boons, vec![revive]);
        // Повтор волны награды не даёт.
        let silver = profile.silver;
        w.blockade_win(0, hp, &data, &mut profile);
        assert_eq!(profile.silver, silver);
        w.blockade_lose(2);
        assert!(w.blockade_run.is_none());
    }
}
