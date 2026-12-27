//! Судовой календарь: награда за день, в который капитан зашёл в игру (решение #170).
//!
//! Семь дней подряд по кругу; пропущенный день ничего не сбрасывает — следующая награда ждёт.
//! Первая неделя щедрее: на седьмой день листов хватает на найм ×10. Окно само появляется на
//! главной раз в день (после первой победы) и закрывается кнопкой «Забрать».
//! Награды — `data/calendar.json`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::save::today;
use crate::events::Bundle;
use crate::menu::{GOLD, MenuRebuild, PARCHMENT, Profile, Progress, pressable};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

const DAYS: usize = 7;

#[derive(Resource, Deserialize)]
pub struct CalendarData {
    pub first_week: [Bundle; DAYS],
    pub weekly: [Bundle; DAYS],
}

impl CalendarData {
    fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/calendar.json"))
            .expect("data/calendar.json корректен")
    }

    /// Неделя наград, в которую попадает `taken`-я по счёту награда.
    fn week(&self, taken: u32) -> &[Bundle; DAYS] {
        if (taken as usize) < DAYS {
            &self.first_week
        } else {
            &self.weekly
        }
    }
}

/// Сколько наград забрано и когда последняя (сохраняется).
#[derive(Resource, Clone, Default, Serialize, Deserialize)]
pub struct Calendar {
    pub day: u64,
    pub taken: u32,
}

impl Calendar {
    /// Есть награда на сегодня. Новичку — только после первой победы: сначала игра.
    pub fn due(&self, progress: &Progress) -> bool {
        progress.cleared > 0 && self.day < today()
    }

    fn claim(&mut self, data: &CalendarData, day: u64) -> Option<Bundle> {
        if self.day >= day {
            return None;
        }
        let reward = data.week(self.taken)[self.taken as usize % DAYS];
        self.day = day;
        self.taken += 1;
        Some(reward)
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(CalendarData::bundled())
        .init_resource::<Calendar>();
}

/// Окно поверх главной: семь дней и «Забрать».
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    data: &CalendarData,
    calendar: &Calendar,
) {
    let week = data.week(calendar.taken);
    let now = calendar.taken as usize % DAYS;
    // Тень на всю главную: пока награда не забрана, кнопки под окном не нажать.
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        GlobalZIndex(14),
    ))
    .with_children(|shade| {
        shade
            .spawn((
                Node {
                    width: px(500),
                    padding: UiRect::axes(px(22), px(22)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(16),
                    ..default()
                },
                Skin(Look::Tile),
                style::UiPopIn::modal(),
            ))
            .with_children(|p| {
                p.spawn(style::heading(
                    fonts,
                    "Судовой календарь",
                    23.0,
                    style::GLASS_GOLD,
                ));
                p.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    column_gap: px(8),
                    row_gap: px(8),
                    ..default()
                })
                .with_children(|grid| {
                    for (i, reward) in week.iter().enumerate() {
                        day_cell(grid, assets, fonts, i, reward, now);
                    }
                });
                let mut go = p.spawn((
                    Node {
                        width: px(220),
                        height: px(52),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Skin(Look::Go),
                ));
                go.with_child(style::heading(fonts, "Забрать", 20.0, Color::WHITE));
                pressable(&mut go);
                go.observe(
                    |_: On<PointerClick>,
                     data: Res<CalendarData>,
                     mut calendar: ResMut<Calendar>,
                     mut profile: ResMut<Profile>,
                     mut rebuild: ResMut<MenuRebuild>,
                     mut sfx: MessageWriter<Sfx>| {
                        if let Some(reward) = calendar.claim(&data, today()) {
                            reward.put(&mut profile);
                            sfx.write(Sfx("ssr"));
                        }
                        rebuild.0 = true;
                    },
                );
            });
    });
}

/// День: номер, награда значком и числом. Забранный — зелёный «ОК», сегодняшний — в золоте, 7-й шире.
fn day_cell(
    grid: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    i: usize,
    reward: &Bundle,
    now: usize,
) {
    let (taken, today, last) = (i < now, i == now, i + 1 == DAYS);
    let tier = if today || last {
        style::CardTier::Legendary
    } else if i >= 4 {
        style::CardTier::Epic
    } else {
        style::CardTier::Rare
    };
    let mut card = grid.spawn((
        Node {
            width: px(if last { 220 } else { 106 }),
            height: px(128),
            padding: UiRect::new(px(6), px(6), px(8), px(8)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(px(if today { 2.0 } else { 0.0 })),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        ImageNode {
            image: assets.load(tier.file()),
            image_mode: NodeImageMode::Stretch,
            color: if taken {
                Color::srgba(0.55, 0.58, 0.62, 0.72)
            } else {
                Color::WHITE
            },
            ..default()
        },
        BorderColor::all(if today { GOLD } else { Color::NONE }),
    ));
    if today {
        card.insert(style::UiGlowPulse::new(0.0));
    }
    card.with_children(|c| {
        if taken {
            c.spawn((
                Node {
                    padding: UiRect::axes(px(7), px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.14, 0.44, 0.24, 0.90)),
            ))
            .with_child(style::heading(
                fonts,
                "ОК",
                11.0,
                Color::srgb(0.84, 1.0, 0.88),
            ));
        } else {
            c.spawn(style::heading(
                fonts,
                if today {
                    "Сегодня".to_string()
                } else {
                    format!("День {}", i + 1)
                },
                12.5,
                if today { GOLD } else { PARCHMENT },
            ));
        }
        c.spawn(Node {
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            for (kind, n) in reward.items() {
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|item| {
                    let size = if last { 54.0 } else { 46.0 };
                    item.spawn((
                        Node {
                            width: px(size),
                            height: px(size),
                            ..default()
                        },
                        ImageNode {
                            image: assets.load(format!("ui/icon_{kind}.png")),
                            color: Color::WHITE.with_alpha(if taken { 0.35 } else { 1.0 }),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    item.spawn(style::heading(
                        fonts,
                        format!("×{n}"),
                        14.0,
                        if taken { style::TEXT_DIM } else { Color::WHITE },
                    ));
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_reward_a_day_and_missed_days_do_not_reset() {
        let data = CalendarData::bundled();
        let mut c = Calendar::default();
        assert!(c.claim(&data, 100).is_some());
        assert!(c.claim(&data, 100).is_none(), "второй раз за день — нет");
        assert!(c.claim(&data, 99).is_none(), "часы назад — нет");
        assert!(c.claim(&data, 105).is_some());
        assert_eq!(c.taken, 2);
        for day in 106..111 {
            c.claim(&data, day);
        }
        // Восьмая награда — первая обычной недели.
        let eighth = c.claim(&data, 111).unwrap();
        assert_eq!(eighth.silver, data.weekly[0].silver);
    }
}
