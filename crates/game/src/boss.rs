//! Босс недели (решение #158): постоянный режим в Активностях вместо ивента «Буря». Каждую неделю —
//! свой босс глав со своим ветром; уровень берётся от рекомендуемого уровня следующего этапа и
//! фиксируется на неделю. Здоровья у босса много, бой не дольше `turn_limit` ходов: счёт — урон.
//! Урон копится за неделю (попыток в день — `attempts_per_day`), ступени наград — доли здоровья
//! босса. Числа — `data/boss.json`, подбор — `cargo run -p game-data --example boss`.

use battle_core::Element;
use bevy::prelude::*;
use game_data::GameData;
use serde::{Deserialize, Serialize};

use crate::Screen;
use crate::battle_screen::{CustomFight, FightKind};
use crate::events::{Bundle, week, week_left};
use crate::menu::{PARCHMENT, Profile, Progress, Voyage, pressable, text};
use crate::story::VoyageRequest;
use crate::style::{self, Look, Skin};
use crate::summary::{Summary, Tone};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct BossData {
    pub name: String,
    pub attempts_per_day: u32,
    pub turn_limit: u32,
    pub level_offset: i32,
    pub weeks: Vec<BossWeek>,
    pub milestones: Vec<BossMilestone>,
}

#[derive(Deserialize)]
pub struct BossWeek {
    pub boss: String,
    /// Босс выходит, когда пройдено столько этапов: боссы глав — после своей главы.
    #[serde(default)]
    pub from_cleared: usize,
    /// Во сколько раз больше здоровья: подобрано так, чтобы попытка снимала у всех поровну.
    pub hp: f32,
    #[serde(default)]
    pub adds: Vec<String>,
    #[serde(default)]
    pub wind: Option<Element>,
}

#[derive(Deserialize, Clone, Copy)]
pub struct BossMilestone {
    /// Доля здоровья босса, которую надо снять за неделю.
    pub share: f32,
    pub reward: Bundle,
}

/// Босс этой недели у игрока (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct WeeklyBoss {
    pub week: u64,
    /// Уровень босса на эту неделю — от прогресса в начале недели.
    pub level: u32,
    /// Какой босс (номер в `weeks`) — тоже на всю неделю.
    #[serde(default)]
    pub which: usize,
    /// Урон за неделю.
    pub damage: u64,
    /// Сколько ступеней уже выдано.
    pub reached: usize,
    /// День и сколько попыток в этот день потрачено.
    pub day: u64,
    pub attempts: u32,
}

fn today() -> u64 {
    crate::cabins::today()
}

impl BossData {
    fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/boss.json"))
            .expect("data/boss.json корректен")
    }

    pub fn get(&self, which: usize) -> &BossWeek {
        &self.weeks[which.min(self.weeks.len() - 1)]
    }

    /// Босс недели `week` для игрока с `cleared` этапами: по кругу из открытых.
    fn pick(&self, week: u64, cleared: usize) -> usize {
        let open: Vec<usize> = (0..self.weeks.len())
            .filter(|i| self.weeks[*i].from_cleared <= cleared)
            .collect();
        open[week as usize % open.len()]
    }

    /// Здоровье босса на уровне `level` — от него считаются ступени.
    pub fn boss_hp(&self, data: &GameData, which: usize, level: u32) -> u64 {
        let w = self.get(which);
        data.enemy(&w.boss)
            .map_or(1, |e| (e.to_unit(level).stats.max_hp as f32 * w.hp) as u64)
    }

    pub fn fight(&self, which: usize, level: u32) -> CustomFight {
        let w = self.get(which);
        let mut enemies = vec![(w.boss.clone(), level)];
        enemies.extend(w.adds.iter().map(|a| (a.clone(), level)));
        CustomFight {
            title: self.name.clone(),
            kind: FightKind::Boss,
            enemies,
            silver: 0,
            planks: 0,
            journals: 0,
            energy_rate: 1,
            ally_hp: Vec::new(),
            charged: false,
            boost: Default::default(),
            wind: w.wind,
            enemy_hp: w.hp,
            turn_limit: Some(self.turn_limit),
        }
    }
}

impl WeeklyBoss {
    /// Новая неделя — новый босс: уровень от рекомендуемого уровня следующего этапа.
    fn roll(&mut self, data: &BossData, cleared: usize, recommended: u32) {
        let w = week();
        if self.week != w {
            *self = Self {
                week: w,
                which: data.pick(w, cleared),
                level: (recommended as i32 + data.level_offset).max(1) as u32,
                ..default()
            };
        }
        if self.day != today() {
            self.day = today();
            self.attempts = 0;
        }
    }

    fn attempts_left(&self, data: &BossData) -> u32 {
        if self.day == today() {
            data.attempts_per_day.saturating_sub(self.attempts)
        } else {
            data.attempts_per_day
        }
    }

    /// Записать урон боя; выдать награды за новые ступени.
    pub fn record(
        &mut self,
        damage: u32,
        data: &BossData,
        game: &GameData,
        profile: &mut Profile,
    ) -> Summary {
        let hp = data.boss_hp(game, self.which, self.level).max(1);
        self.damage += damage as u64;
        let mut sum = Summary::new(format!("Урон по боссу: {}", style::compact(damage)));
        while let Some(m) = data.milestones.get(self.reached) {
            if (self.damage as f32) < m.share * hp as f32 {
                break;
            }
            m.reward.put(profile);
            sum = sum.bundle(&m.reward);
            self.reached += 1;
        }
        let share = (self.damage as f32 / hp as f32 * 100.0).min(100.0).round();
        sum.chip(format!("за неделю {share}%"), Tone::Info)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(BossData::bundled())
        .init_resource::<WeeklyBoss>();
}

/// Уровень следующего этапа — от него уровень босса недели.
pub fn recommended(game: &GameData, progress: &Progress) -> u32 {
    let next = progress.next_stage(game.stages.len());
    game.stages[next].recommended_level
}

/// Перед боем: новая неделя или день — обновить и списать попытку. `false` — попыток нет.
pub fn spend_attempt(
    boss: &mut WeeklyBoss,
    data: &BossData,
    game: &GameData,
    progress: &Progress,
) -> bool {
    boss.roll(data, progress.cleared, recommended(game, progress));
    if boss.attempts_left(data) == 0 {
        return false;
    }
    boss.attempts += 1;
    true
}

/// Карточка босса в Активностях: босс, ветер, полоса урона недели со ступенями, награда
/// следующей ступени и «Атаковать» с попытками на сегодня.
pub fn card(
    col: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    (data, boss): (&BossData, &WeeklyBoss),
    game: &GameData,
    progress: &Progress,
) {
    let fresh = boss.week != week();
    let which = current(data, boss, progress);
    let level = if fresh {
        (recommended(game, progress) as i32 + data.level_offset).max(1) as u32
    } else {
        boss.level
    };
    let (damage, reached) = if fresh {
        (0, 0)
    } else {
        (boss.damage, boss.reached)
    };
    let left = if fresh {
        data.attempts_per_day
    } else {
        boss.attempts_left(data)
    };
    let hp = data.boss_hp(game, which, level).max(1);
    let w = data.get(which);
    style::banner(
        col,
        assets,
        fonts,
        "boss",
        format!(
            "{} %",
            (damage as f32 / hp as f32 * 100.0).min(100.0).round()
        ),
        &[(
            format!("новый босс через {}", crate::events::days_left(week_left())),
            Color::srgb(0.45, 0.18, 0.14),
        )],
    );
    col.spawn((
        Node {
            padding: UiRect::axes(px(16), px(14)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(14)),
            ..default()
        },
        Skin(Look::Tile),
    ))
    .with_children(|card| {
        let mut ids = vec![w.boss.clone()];
        ids.extend(w.adds.iter().cloned());
        crate::map::enemies_row(card, assets, fonts, &ids, w.wind, PARCHMENT);
        style::pips(card, fonts, data.milestones.len(), reached, Some(reached));
        match data.milestones.get(reached) {
            Some(m) => {
                let need = (m.share * hp as f32) as u64;
                style::meter(
                    card,
                    fonts,
                    damage as f32 / need.max(1) as f32,
                    format!(
                        "{} / {}",
                        style::compact(damage as u32),
                        style::compact(need as u32)
                    ),
                    Color::srgb(0.45, 0.3, 0.75),
                );
                style::reward_row(card, assets, fonts, "", &m.reward.items());
            }
            None => {
                style::meter(
                    card,
                    fonts,
                    1.0,
                    style::compact(damage as u32),
                    Color::srgb(0.7, 0.5, 0.12),
                );
            }
        }
        let mut go = card.spawn((
            Node {
                height: px(50),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            Skin(if left > 0 { Look::Go } else { Look::Off }),
        ));
        go.with_child(text(
            fonts,
            format!("Атаковать · {left}/{}", data.attempts_per_day),
            true,
            18.0,
            Color::WHITE,
        ));
        if left == 0 {
            return;
        }
        pressable(&mut go);
        go.observe(
            |_: On<PointerClick>,
             data: Res<BossData>,
             mut boss: ResMut<WeeklyBoss>,
             screen: Res<crate::battle_screen::BattleScreen>,
             progress: Res<Progress>,
             mut voyage: ResMut<Voyage>,
             mut requests: MessageWriter<VoyageRequest>| {
                if !spend_attempt(&mut boss, &data, &screen.data, &progress) {
                    return;
                }
                *voyage = Voyage {
                    stage: None,
                    custom: Some(data.fight(boss.which, boss.level)),
                    from: Screen::Activities,
                };
                requests.write(VoyageRequest);
            },
        );
    });
}

/// Номер босса этой недели: у начатой недели — запомненный, у новой — какой выйдет.
pub fn current(data: &BossData, boss: &WeeklyBoss, progress: &Progress) -> usize {
    if boss.week == week() {
        boss.which
    } else {
        data.pick(week(), progress.cleared)
    }
}

/// Строка состояния для сводки Активностей.
pub fn status(data: &BossData, boss: &WeeklyBoss) -> String {
    let left = if boss.week == week() {
        boss.attempts_left(data)
    } else {
        data.attempts_per_day
    };
    format!("попыток сегодня: {left}/{}", data.attempts_per_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_come_from_weekly_damage() {
        let data = BossData::bundled();
        let game = GameData::bundled().unwrap();
        let mut boss = WeeklyBoss::default();
        boss.roll(&data, 10, 10);
        let hp = data.boss_hp(&game, boss.which, boss.level);
        let mut profile = Profile::new(&crate::menu::MenuData::bundled().start);
        let before = profile.doubloons;
        let first = (data.milestones[0].share * hp as f32) as u32;
        boss.record(first / 2, &data, &game, &mut profile);
        assert_eq!(boss.reached, 0);
        boss.record(first / 2 + 2, &data, &game, &mut profile);
        assert_eq!(boss.reached, 1, "урон копится за неделю");
        assert!(profile.doubloons > before);
    }

    #[test]
    fn chapter_bosses_come_after_their_chapters() {
        let data = BossData::bundled();
        let seen = |cleared| {
            let mut v: Vec<usize> = (0..60).map(|w| data.pick(w, cleared)).collect();
            v.sort();
            v.dedup();
            v.len()
        };
        assert_eq!(seen(0), 3);
        assert_eq!(seen(60), data.weeks.len());
    }

    #[test]
    fn attempts_run_out_for_the_day() {
        let data = BossData::bundled();
        let mut boss = WeeklyBoss::default();
        boss.roll(&data, 10, 10);
        for _ in 0..data.attempts_per_day {
            assert!(boss.attempts_left(&data) > 0);
            boss.attempts += 1;
        }
        assert_eq!(boss.attempts_left(&data), 0);
    }
}
