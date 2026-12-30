//! Доска контрактов: ежедневные поручения с наградой и бонус за все сразу.
//!
//! Каждый день (по UTC) — свой набор: одно постоянное поручение и случайные из `data/contracts.json`,
//! только те, что игрок может выполнить сегодня (`Chances`). Прогресс идёт от дел в игре —
//! сообщения `Deed`: победа, абордаж, уровень героя, стройка, Арена, экспедиция и другие.

use std::collections::HashMap;

use battle_core::{Element, Rng};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::menu::{MenuRebuild, PARCHMENT, Spoils, pressable};
use crate::save::now;
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Resource, Deserialize)]
pub struct ContractData {
    /// Поручение, которое есть каждый день.
    pub always: String,
    pub per_day: usize,
    pub pool: Vec<Contract>,
    pub all_done: Reward,
}

#[derive(Deserialize)]
pub struct Contract {
    pub id: String,
    pub icon: String,
    pub text: String,
    /// Какое дело засчитывается (`Deed`).
    pub deed: String,
    pub need: u32,
    pub reward: Reward,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Reward {
    pub doubloons: u32,
    pub silver: u32,
    pub planks: u32,
    pub journals: u32,
    pub charts: u32,
    pub supplies: u32,
    pub details: u32,
    pub chest: Option<crate::chests::ChestDrop>,
}

impl Reward {
    fn items(&self) -> Vec<(&'static str, u32)> {
        [
            ("doubloons", self.doubloons),
            ("silver", self.silver),
            ("planks", self.planks),
            ("journals", self.journals),
            ("charts", self.charts),
            ("supplies", self.supplies),
            ("details", self.details),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .chain(crate::chests::ChestDrop::item(self.chest))
        .collect()
    }
}

impl ContractData {
    fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/contracts.json"))
            .expect("data/contracts.json корректен")
    }

    /// Поручения дня: постоянное, уже забранные (`keep`) и случайные из тех, что `can` выполнить.
    /// Дела не повторяются, стихийное поручение — одно.
    fn pick(&self, day: u64, keep: &[String], can: impl Fn(&str) -> bool) -> Vec<String> {
        let mut out: Vec<String> = self
            .pool
            .iter()
            .filter(|c| c.id == self.always || keep.contains(&c.id))
            .map(|c| c.id.clone())
            .collect();
        let mut rest: Vec<&Contract> = self
            .pool
            .iter()
            .filter(|c| !out.contains(&c.id) && can(&c.deed))
            .collect();
        let mut rng = Rng::new(day.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        while out.len() < self.per_day && !rest.is_empty() {
            let i = (rng.next_f32() * rest.len() as f32) as usize % rest.len();
            let c = rest.swap_remove(i);
            if c.deed.starts_with(ELEMENT_WIN) {
                rest.retain(|r| !r.deed.starts_with(ELEMENT_WIN));
            }
            out.push(c.id.clone());
        }
        // На доске — в порядке данных: постоянное первым.
        out.sort_by_key(|id| self.pool.iter().position(|c| &c.id == id));
        out
    }
}

/// Начало имени дела «победа с двумя героями стихии».
const ELEMENT_WIN: &str = "win_";
/// Столько героев стихии нужно в отряде для стихийного поручения.
const ELEMENT_HEROES: usize = 2;

fn element_win(element: Element) -> &'static str {
    match element {
        Element::Wind => "win_wind",
        Element::Powder => "win_powder",
        Element::Steel => "win_steel",
        Element::Mist => "win_mist",
        Element::Lightning => "win_lightning",
    }
}

/// Дела за победу отрядом: по одному на стихию, которой в отряде хотя бы двое.
pub fn squad_deeds(elements: &[Element]) -> Vec<Deed> {
    let mut out = Vec::new();
    for e in elements {
        let deed = element_win(*e);
        let n = elements.iter().filter(|x| *x == e).count();
        if n >= ELEMENT_HEROES && !out.iter().any(|Deed(d)| *d == deed) {
            out.push(Deed(deed));
        }
    }
    out
}

/// По чему видно, выполнимо ли поручение сегодня.
#[derive(bevy::ecs::system::SystemParam)]
struct Chances<'w> {
    screen: Res<'w, crate::battle_screen::BattleScreen>,
    crew: Res<'w, crate::crew::CrewData>,
    roster: Res<'w, crate::crew::Roster>,
    ship: Res<'w, crate::ship::Ship>,
    ship_data: Res<'w, crate::ship::ShipData>,
    progress: Res<'w, crate::menu::Progress>,
    gear: Res<'w, crate::gear::Gear>,
    gear_data: Res<'w, crate::gear::GearData>,
    arena: Res<'w, crate::arena::ArenaData>,
    ruins: Res<'w, crate::ruins::RuinsData>,
}

/// Уровень дороже стольких журналов в день не просим: у прокачанных героев это несколько дней.
const CHEAP_LEVEL: u32 = 1000;
/// С какого этапа просим бой с боссом недели: раньше игрок не знает про Активности.
const BOSS_FROM: usize = 5;

impl Chances<'_> {
    fn can(&self, deed: &str) -> bool {
        let owned = self.roster.owned();
        match deed {
            "levelup" => owned.iter().any(|id| {
                let level = self.roster.level(id);
                level + 3 <= self.crew.level_cap(self.roster.stars(id))
                    && self.crew.level_cost(level).journals <= CHEAP_LEVEL
            }),
            // Стройка, что идёт сейчас, слот освободит: смотрим на корабль без неё.
            "build" => {
                let mut ship = self.ship.clone();
                ship.finish_build();
                self.ship_data
                    .compartments
                    .iter()
                    .any(|c| ship.next_step(&self.ship_data, &c.id).is_ok())
            }
            "expedition" => owned.len() > self.roster.team.len(),
            "boss" => self.progress.cleared >= BOSS_FROM,
            "arena" => self.progress.cleared >= self.arena.unlock_cleared,
            "ruins" => self.progress.cleared >= self.ruins.unlock_cleared,
            "enhance" => self
                .gear
                .items
                .iter()
                .any(|i| i.level + 2 <= self.gear_data.enhance.max),
            _ if deed.starts_with(ELEMENT_WIN) => {
                let n = owned
                    .iter()
                    .filter_map(|id| self.screen.data.hero(id))
                    .filter(|h| element_win(h.element) == deed)
                    .count();
                n >= ELEMENT_HEROES
            }
            _ => true,
        }
    }
}

/// Дело, которое может засчитаться в контракт.
#[derive(Message, Clone, Copy)]
pub struct Deed(pub &'static str);

/// Прогресс контрактов за день (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Contracts {
    pub day: u64,
    pub counts: HashMap<String, u32>,
    pub claimed: Vec<String>,
    /// Поручения этого дня (id).
    #[serde(default)]
    pub picked: Vec<String>,
    pub bonus_claimed: bool,
}

impl Contracts {
    fn today() -> u64 {
        now() / SECONDS_PER_DAY
    }

    /// Новый день — всё сначала.
    fn roll_day(&mut self) {
        let today = Self::today();
        if self.day != today {
            *self = Self {
                day: today,
                ..default()
            };
        }
    }

    fn done(&self, c: &Contract) -> bool {
        self.counts.get(&c.deed).copied().unwrap_or(0) >= c.need
    }

    /// Поручения дня с доски.
    fn today_list<'a>(&self, data: &'a ContractData) -> Vec<&'a Contract> {
        data.pool
            .iter()
            .filter(|c| self.picked.contains(&c.id))
            .collect()
    }

    /// Все поручения дня выполнены и забраны.
    fn all_claimed(&self) -> bool {
        !self.picked.is_empty() && self.picked.iter().all(|id| self.claimed.contains(id))
    }

    /// Есть ли что забрать — для красной точки на кнопке.
    pub fn claimable(&self, data: &ContractData) -> bool {
        let today = self.day == Self::today();
        let any = self
            .today_list(data)
            .iter()
            .any(|c| today && self.done(c) && !self.claimed.contains(&c.id));
        let all = today && !self.bonus_claimed && self.all_claimed();
        any || all
    }
}

/// Доска открыта поверх корабля.
#[derive(Resource, Default)]
pub struct BoardOpen(pub bool);

pub fn plugin(app: &mut App) {
    app.insert_resource(ContractData::bundled())
        .init_resource::<Contracts>()
        .init_resource::<BoardOpen>()
        .add_message::<Deed>()
        .add_systems(Update, (new_day, count_deeds).chain());
}

/// Новый день (или сохранение без набора) — новая доска.
fn new_day(
    data: Res<ContractData>,
    chances: Chances,
    mut contracts: ResMut<Contracts>,
    mut rebuild: ResMut<MenuRebuild>,
) {
    if contracts.day == Contracts::today() && !contracts.picked.is_empty() {
        return;
    }
    contracts.roll_day();
    let keep = contracts.claimed.clone();
    contracts.picked = data.pick(contracts.day, &keep, |deed| chances.can(deed));
    rebuild.0 = true;
}

fn count_deeds(
    mut deeds: MessageReader<Deed>,
    mut contracts: ResMut<Contracts>,
    mut rebuild: ResMut<MenuRebuild>,
) {
    let mut any = false;
    for Deed(kind) in deeds.read() {
        any = true;
        *contracts.counts.entry(kind.to_string()).or_insert(0) += 1;
    }
    // Красная точка на «Контрактах» должна загореться сразу.
    if any {
        rebuild.0 = true;
    }
}

/// Доска поверх корабля: поручения, прогресс и «Забрать».
pub fn board(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &ContractData,
    contracts: &Contracts,
) {
    let today = contracts.day == Contracts::today();
    let count = |deed: &str| {
        if today {
            contracts.counts.get(deed).copied().unwrap_or(0)
        } else {
            0
        }
    };
    let claimed = |id: &str| today && contracts.claimed.iter().any(|c| c == id);

    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(12), px(12), px(66), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.56)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>,
         mut open: ResMut<BoardOpen>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = false;
            rebuild.0 = true;
        },
    );
    shade.with_children(|shade| {
        let mut panel = shade.spawn((
            Node {
                padding: UiRect::axes(px(14), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            },
            Skin(Look::Tile),
            style::UiPopIn::modal(),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    margin: UiRect::bottom(px(2)),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|t| {
                        t.spawn(style::heading(
                            fonts,
                            "Контракты дня",
                            20.0,
                            style::GLASS_GOLD,
                        ));
                        crate::help::button(t, fonts, "contracts");
                    });
                    let mut close = row.spawn((
                        Node {
                            width: px(36),
                            height: px(34),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Skin(Look::Dark),
                    ));
                    close.with_child(style::heading(fonts, "×", 20.0, PARCHMENT));
                    pressable(&mut close);
                    close.observe(
                        |_: On<PointerClick>,
                         mut open: ResMut<BoardOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = false;
                            rebuild.0 = true;
                        },
                    );
                });

                for c in contracts.today_list(data) {
                    let have = count(&c.deed).min(c.need);
                    let state = if claimed(&c.id) {
                        Row::Claimed
                    } else if have >= c.need {
                        Row::Ready
                    } else {
                        Row::Progress
                    };
                    row(
                        p,
                        assets,
                        fonts,
                        &c.icon,
                        &c.text,
                        Some((have, c.need)),
                        &c.reward.items(),
                        state,
                        Claim::One(c.id.clone()),
                    );
                }
                let all = today && contracts.all_claimed();
                let bonus_state = if today && contracts.bonus_claimed {
                    Row::Claimed
                } else if all {
                    Row::Ready
                } else {
                    Row::Progress
                };
                let done = contracts.picked.iter().filter(|id| claimed(id)).count() as u32;
                row(
                    p,
                    assets,
                    fonts,
                    "ui/icon_chest_contracts.png",
                    "Все поручения дня",
                    Some((done, contracts.picked.len() as u32)),
                    &data.all_done.items(),
                    bonus_state,
                    Claim::Bonus,
                );
            });
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Progress,
    Ready,
    Claimed,
}

#[derive(Clone)]
enum Claim {
    One(String),
    Bonus,
}

#[allow(clippy::too_many_arguments)]
fn row(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    icon: &str,
    title: &str,
    progress: Option<(u32, u32)>,
    reward: &[(&str, u32)],
    state: Row,
    claim: Claim,
) {
    let is_bonus = matches!(claim, Claim::Bonus);
    let (bg, border) = if state == Row::Ready {
        (Color::srgba(0.32, 0.23, 0.06, 0.72), style::GLASS_GOLD)
    } else if is_bonus {
        (Color::srgba(0.14, 0.12, 0.08, 0.80), style::GLASS_BORDER)
    } else {
        (style::GLASS_SUB, style::GLASS_BORDER_SOFT)
    };
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(8)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                border: UiRect::all(px(if state == Row::Ready { 1.5 } else { 1.0 })),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|r| {
            r.spawn((
                Node {
                    width: px(42),
                    height: px(42),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(assets.load(icon.to_string())),
                Pickable::IGNORE,
            ));
            r.spawn(Node {
                flex_grow: 1.0,
                flex_shrink: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            })
            .with_children(|col| {
                col.spawn(style::heading(
                    fonts,
                    title,
                    14.5,
                    if state == Row::Claimed {
                        style::TEXT_DIM
                    } else if is_bonus {
                        style::GLASS_GOLD
                    } else {
                        Color::WHITE
                    },
                ));
                col.spawn(Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|line| {
                    if let Some((have, need)) = progress {
                        line.spawn(Node {
                            width: px(84),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|m| {
                            style::glass_meter(
                                m,
                                fonts,
                                have as f32 / need.max(1) as f32,
                                format!("{have}/{need}"),
                                if have >= need {
                                    Color::srgb(0.24, 0.68, 0.36)
                                } else {
                                    Color::srgb(0.74, 0.54, 0.18)
                                },
                                20.0,
                            );
                        });
                    }
                    style::costs(
                        line,
                        assets,
                        fonts,
                        reward,
                        13.5,
                        if state == Row::Claimed {
                            style::TEXT_DIM
                        } else {
                            PARCHMENT
                        },
                    );
                });
            });
            let label = match state {
                Row::Progress => "В работе",
                Row::Ready => "Забрать",
                Row::Claimed => "Готово",
            };
            let mut button = r.spawn((
                Node {
                    width: px(98),
                    height: px(38),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if state == Row::Ready {
                    Look::Go
                } else {
                    Look::Off
                }),
            ));
            button.with_child(style::heading(
                fonts,
                label,
                13.5,
                if state == Row::Ready {
                    Color::WHITE
                } else {
                    style::TEXT_DIM
                },
            ));
            if state == Row::Ready {
                pressable(&mut button);
                button.observe(move |_: On<PointerClick>, mut commands: Commands| {
                    commands.run_system_cached_with(claim_reward, claim.clone());
                });
            }
        });
}

fn claim_reward(
    In(claim): In<Claim>,
    data: Res<ContractData>,
    mut contracts: ResMut<Contracts>,
    mut spoils: Spoils,
    mut rebuild: ResMut<MenuRebuild>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<Deed>,
) {
    if contracts.day != Contracts::today() {
        return;
    }
    let reward = match &claim {
        Claim::One(id) => {
            let Some(c) = data.pool.iter().find(|c| &c.id == id) else {
                return;
            };
            if !contracts.done(c) || contracts.claimed.contains(id) {
                return;
            }
            contracts.claimed.push(id.clone());
            c.reward
        }
        Claim::Bonus => {
            if contracts.bonus_claimed || !contracts.all_claimed() {
                return;
            }
            contracts.bonus_claimed = true;
            data.all_done
        }
    };
    spoils.give(reward.silver, reward.planks, reward.journals);
    spoils.profile.doubloons += reward.doubloons;
    spoils.profile.charts += reward.charts;
    spoils.profile.supplies += reward.supplies;
    spoils.profile.details += reward.details;
    deeds.write(Deed("contract"));
    crate::chests::ChestDrop::put(reward.chest, &mut spoils.profile);
    sfx.write(Sfx("coin"));
    rebuild.0 = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claimable_after_deeds() {
        let data = ContractData::bundled();
        let mut c = Contracts::default();
        c.roll_day();
        assert!(!c.claimable(&data));
        c.picked = data.pick(c.day, &[], |_| true);
        let first = &data.pool[0];
        c.counts.insert(first.deed.clone(), first.need);
        assert!(c.claimable(&data));
        c.claimed.push(first.id.clone());
        assert!(!c.claimable(&data));
    }

    #[test]
    fn board_changes_daily_and_stays_doable() {
        let data = ContractData::bundled();
        let boards: Vec<_> = (0..30).map(|d| data.pick(d, &[], |_| true)).collect();
        for b in &boards {
            assert_eq!(b.len(), data.per_day);
            assert_eq!(b[0], data.always);
            let elements = data
                .pool
                .iter()
                .filter(|c| b.contains(&c.id) && c.deed.starts_with(ELEMENT_WIN));
            assert!(elements.count() <= 1);
        }
        assert!(boards.windows(2).filter(|w| w[0] == w[1]).count() <= 1);
        // Строить нечего — стройки на доске нет, а поручений всё равно пять.
        let simple = ["win", "convoy", "ether", "hire", "expedition"];
        for d in 0..30 {
            let b = data.pick(d, &[], |deed| simple.contains(&deed));
            assert_eq!(b.len(), 5);
            assert!(!b.contains(&"build1".to_string()));
        }
        // Уже забранное сегодня с доски не пропадает.
        assert!(
            data.pick(3, &["build1".into()], |_| false)
                .contains(&"build1".to_string())
        );
    }

    #[test]
    fn squad_of_two_counts_for_its_element() {
        use Element::*;
        let deeds = squad_deeds(&[Wind, Steel, Wind, Steel]);
        assert_eq!(deeds.len(), 2);
        assert!(squad_deeds(&[Wind, Steel, Mist, Powder]).is_empty());
    }

    #[test]
    fn new_day_resets() {
        let mut c = Contracts {
            day: 1,
            ..default()
        };
        c.counts.insert("win".into(), 5);
        c.roll_day();
        assert!(c.counts.is_empty());
    }
}
