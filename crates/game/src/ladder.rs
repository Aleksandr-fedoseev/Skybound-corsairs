//! Таблицы капитанов: Арена (очки недели) и сила отряда (лучшая за всё время).
//!
//! Сервера пока нет, поэтому соседи по таблице — капитаны из `data/ladder.json`: на Арене их очки
//! растут по ходу недели, по силе — разброс от новичков до бывалых. Игрок стоит на своём месте.
//! С сервером строки заменят настоящие игроки. Открывается кубком на главной.

use bevy::prelude::*;
use serde::Deserialize;

use crate::menu::{MUTED, MenuRebuild, PARCHMENT, pressable};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Deserialize)]
pub struct LadderData {
    pub names: Vec<String>,
    /// Сила капитанов таблицы, от первого места вниз.
    pub power: Vec<u32>,
    /// Очки первого места Арены к концу недели; дальше каждое место — в `arena_step` раз меньше.
    pub arena_top: u32,
    pub arena_step: f32,
    pub arena_size: usize,
    /// Сколько верхних строк видно.
    pub shown: usize,
}

/// Открыта ли таблица и какая вкладка.
#[derive(Resource, Default)]
pub struct LadderOpen(pub Option<Tab>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Arena,
    Power,
}

/// Строка таблицы: имя, число, это игрок.
pub struct Row {
    pub name: String,
    pub value: u32,
    pub me: bool,
}

impl LadderData {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../../data/ladder.json"))
            .expect("data/ladder.json корректен")
    }

    /// Таблица Арены: доля прошедшей недели `progress` (0..1) — очки капитанов растут к концу.
    pub fn arena(&self, week: u64, progress: f32, rating: u32) -> Vec<Row> {
        let mut rng = battle_core::Rng::new(week * 7_919 + 3);
        let rows = (0..self.arena_size).map(|i| {
            let full = self.arena_top as f32 * self.arena_step.powi(i as i32);
            let jitter = rng.range_f32(0.85, 1.1);
            Row {
                name: self.names[(i + week as usize) % self.names.len()].clone(),
                value: (full * progress.clamp(0.05, 1.0) * jitter).round() as u32,
                me: false,
            }
        });
        ranked(rows.collect(), rating)
    }

    /// Таблица силы: лучшая сила отряда игрока против постоянных капитанов.
    pub fn power(&self, best: u32) -> Vec<Row> {
        let rows = self
            .power
            .iter()
            .enumerate()
            .map(|(i, p)| Row {
                name: self.names[(i * 7 + 3) % self.names.len()].clone(),
                value: *p,
                me: false,
            })
            .collect();
        ranked(rows, best)
    }
}

/// Поставить игрока на его место и отсортировать.
fn ranked(mut rows: Vec<Row>, mine: u32) -> Vec<Row> {
    rows.push(Row {
        name: "Вы".into(),
        value: mine,
        me: true,
    });
    // При равенстве игрок выше: он только что дотянулся.
    rows.sort_by(|a, b| b.value.cmp(&a.value).then(b.me.cmp(&a.me)));
    rows
}

pub fn plugin(app: &mut App) {
    let initial = if std::env::var_os("SKYBOUND_SCREENSHOT").is_some()
        && std::env::var_os("SKYBOUND_LADDER").is_some()
    {
        Some(Tab::Arena)
    } else {
        None
    };
    app.insert_resource(LadderData::bundled())
        .insert_resource(LadderOpen(initial))
        .add_systems(Update, crate::power::track_best);
}

/// Кнопка с кубком под кнопкой ивента на главной.
pub fn button(root: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts) {
    let mut b = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(76),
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
        c.spawn(style::icon(assets, "ladder", 30.0));
        c.spawn(style::heading(fonts, "Рейтинг", 13.0, PARCHMENT));
    });
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<LadderOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(Tab::Arena);
            rebuild.0 = true;
        },
    );
}

/// Панель таблицы поверх главной: затемнённый фон, витражное окно, подиум 1–3 и место игрока.
pub fn panel(
    root: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: Tab,
    rows: &[Row],
    shown: usize,
) {
    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            padding: UiRect::new(px(14), px(14), px(66), px(88)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.56)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>,
         mut open: ResMut<LadderOpen>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = None;
            rebuild.0 = true;
        },
    );
    shade.with_children(|shade| {
        let mut panel = shade.spawn((
            Node {
                padding: UiRect::axes(px(14), px(14)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            Skin(Look::Tile),
            style::UiPopIn::modal(),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
                // Шапка: заголовок, справка и кнопка закрытия.
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    margin: UiRect::bottom(px(2)),
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn(style::heading(
                            fonts,
                            "Таблица капитанов",
                            19.5,
                            style::GLASS_GOLD,
                        ));
                        crate::help::button(left, fonts, "ladder");
                    });

                    let mut close = hdr.spawn((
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
                         mut open: ResMut<LadderOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = None;
                            rebuild.0 = true;
                        },
                    );
                });

                // Вкладки «Арена» и «Мощь» — ровная пара во всю ширину.
                p.spawn(Node {
                    column_gap: px(8),
                    margin: UiRect::bottom(px(4)),
                    ..default()
                })
                .with_children(|row| {
                    tab_button(row, assets, fonts, Tab::Arena, tab);
                    tab_button(row, assets, fonts, Tab::Power, tab);
                });

                let me = rows.iter().position(|r| r.me).unwrap_or(0);
                for (i, r) in rows.iter().enumerate().take(shown) {
                    line(p, assets, fonts, tab, i + 1, r);
                }
                if me >= shown {
                    p.spawn(Node {
                        justify_content: JustifyContent::Center,
                        padding: UiRect::vertical(px(1)),
                        ..default()
                    })
                    .with_child(style::heading(fonts, "· · ·", 15.0, MUTED));
                    line(p, assets, fonts, tab, me + 1, &rows[me]);
                }
            });
    });
}

fn tab_button(
    row: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: Tab,
    on: Tab,
) {
    let active = tab == on;
    let mut b = row.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(40),
            padding: UiRect::horizontal(px(12)),
            column_gap: px(7),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin(if active { Look::TabOn } else { Look::TabOff }),
    ));
    let (icon, label) = match tab {
        Tab::Arena => ("ladder", "Арена"),
        Tab::Power => ("power", "Мощь"),
    };
    b.with_children(|c| {
        c.spawn(style::icon(assets, icon, 22.0));
        c.spawn(style::heading(
            fonts,
            label,
            15.5,
            if active { Color::WHITE } else { PARCHMENT },
        ));
    });
    pressable(&mut b);
    b.observe(
        move |_: On<PointerClick>,
              mut open: ResMut<LadderOpen>,
              mut rebuild: ResMut<MenuRebuild>| {
            open.0 = Some(tab);
            rebuild.0 = true;
        },
    );
}

/// Строка рейтинга: 1–3 места — подиум (золото/серебро/бронза), «Вы» — золотая рамка.
pub fn line(
    parent: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    fonts: &Fonts,
    tab: Tab,
    place: usize,
    r: &Row,
) {
    let (medal_bg, medal_border, row_bg, row_border, rank_fg) = if r.me {
        (
            Color::srgba(0.68, 0.48, 0.14, 0.95),
            style::GLASS_GOLD,
            Color::srgba(0.42, 0.29, 0.08, 0.72),
            style::GLASS_GOLD,
            Color::WHITE,
        )
    } else {
        match place {
            1 => (
                Color::srgb(0.84, 0.64, 0.18),
                Color::srgb(1.0, 0.90, 0.56),
                Color::srgba(0.26, 0.20, 0.07, 0.68),
                Color::srgba(0.92, 0.74, 0.28, 0.62),
                Color::WHITE,
            ),
            2 => (
                Color::srgb(0.60, 0.66, 0.74),
                Color::srgb(0.88, 0.92, 0.98),
                Color::srgba(0.14, 0.18, 0.26, 0.74),
                Color::srgba(0.72, 0.78, 0.88, 0.46),
                Color::WHITE,
            ),
            3 => (
                Color::srgb(0.68, 0.42, 0.22),
                Color::srgb(0.90, 0.64, 0.40),
                Color::srgba(0.22, 0.14, 0.10, 0.68),
                Color::srgba(0.80, 0.52, 0.28, 0.48),
                Color::WHITE,
            ),
            _ => (
                Color::srgba(0.10, 0.14, 0.24, 0.95),
                style::GLASS_BORDER_SOFT,
                style::GLASS_SUB,
                style::GLASS_BORDER_SOFT,
                style::TEXT_DIM,
            ),
        }
    };
    parent
        .spawn((
            Node {
                height: px(40),
                padding: UiRect::horizontal(px(10)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                border: UiRect::all(px(if r.me { 1.5 } else { 1.0 })),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(row_bg),
            BorderColor::all(row_border),
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    min_width: px(30),
                    height: px(28),
                    padding: UiRect::horizontal(px(6)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::MAX,
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(medal_bg),
                BorderColor::all(medal_border),
            ))
            .with_child(style::heading(fonts, place.to_string(), 14.0, rank_fg));
            row.spawn((
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
                style::heading(
                    fonts,
                    r.name.clone(),
                    16.0,
                    if r.me || place <= 3 {
                        Color::WHITE
                    } else {
                        PARCHMENT
                    },
                ),
            ));
            let icon = match tab {
                Tab::Arena => "ladder",
                Tab::Power => "power",
            };
            row.spawn(style::icon(assets, icon, 20.0));
            row.spawn(style::heading(
                fonts,
                crate::power::format(r.value),
                16.0,
                if r.me || place == 1 {
                    style::GLASS_GOLD
                } else {
                    Color::srgb(0.98, 0.88, 0.62)
                },
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_stands_in_place() {
        let data = LadderData::bundled();
        let rows = data.power(data.power[3] + 1);
        assert!(rows[3].me, "сила чуть выше 4-го места — 4-е место");
        let rows = data.power(0);
        assert!(rows.last().unwrap().me);
        // Очки Арены к концу недели больше, чем в начале.
        let early: u32 = data.arena(9, 0.1, 0).iter().map(|r| r.value).sum();
        let late: u32 = data.arena(9, 1.0, 0).iter().map(|r| r.value).sum();
        assert!(late > early);
    }
}
