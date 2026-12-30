//! Настройки игрока: музыка и звуки. Кнопка — в полосе ресурсов главной, сохраняются вместе с игрой.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::menu::{BRASS, MenuRebuild, PARCHMENT, pressable};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

#[derive(Resource, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub music: bool,
    pub sfx: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music: true,
            sfx: true,
        }
    }
}

/// Открыта ли панель настроек на главной.
#[derive(Resource, Default)]
pub struct SettingsOpen(pub bool);

#[derive(Clone, Copy)]
enum Toggle {
    Music,
    Sfx,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Settings>()
        .init_resource::<SettingsOpen>();
}

/// Кнопка-штурвал настроек для полосы ресурсов: круглый медальон в тон остальным кнопкам.
pub fn button(bar: &mut ChildSpawnerCommands, assets: &AssetServer) {
    let mut b = bar.spawn((
        Node {
            width: px(38),
            height: px(38),
            margin: UiRect::left(px(8)),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2.5)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgb(0.18, 0.12, 0.07)),
        BorderColor::all(BRASS),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.45), px(0), px(2), px(0), px(4)),
    ));
    b.with_child(style::icon(assets, "settings", 26.0));
    pressable(&mut b);
    b.observe(
        |_: On<PointerClick>, mut open: ResMut<SettingsOpen>, mut rebuild: ResMut<MenuRebuild>| {
            open.0 = !open.0;
            rebuild.0 = true;
        },
    );
}

/// Панель настроек поверх главной (витражное окно с затемнением).
pub fn panel(root: &mut ChildSpawnerCommands, fonts: &Fonts, settings: &Settings) {
    let mut shade = root.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.56)),
        GlobalZIndex(12),
    ));
    shade.observe(
        |_: On<PointerClick>,
         mut open: ResMut<SettingsOpen>,
         mut rebuild: ResMut<MenuRebuild>| {
            open.0 = false;
            rebuild.0 = true;
        },
    );
    shade.with_children(|shade| {
        let mut panel = shade.spawn((
            Node {
                width: px(420),
                padding: UiRect::axes(px(20), px(18)),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                ..default()
            },
            Skin(Look::Tile),
        ));
        panel.observe(|mut ev: On<PointerClick>| ev.propagate(false));
        panel.with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    margin: UiRect::bottom(px(4)),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(style::heading(fonts, "Настройки", 22.0, style::GLASS_GOLD));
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
                         mut open: ResMut<SettingsOpen>,
                         mut rebuild: ResMut<MenuRebuild>| {
                            open.0 = false;
                            rebuild.0 = true;
                        },
                    );
                });
                switch(p, fonts, "Музыка", settings.music, Toggle::Music);
                switch(p, fonts, "Звуки", settings.sfx, Toggle::Sfx);
            });
    });
}

/// Строка «Музыка [Вкл]»: тап — переключить.
fn switch(parent: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, on: bool, which: Toggle) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(14), px(10)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(style::GLASS_SUB),
            BorderColor::all(style::GLASS_BORDER_SOFT),
        ))
        .with_children(|row| {
            row.spawn(style::heading(fonts, label, 18.0, Color::WHITE));
            let mut b = row.spawn((
                Node {
                    width: px(106),
                    height: px(40),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Skin(if on { Look::Go } else { Look::Off }),
            ));
            b.with_child(style::heading(
                fonts,
                if on { "Вкл" } else { "Выкл" },
                16.0,
                if on { Color::WHITE } else { style::TEXT_DIM },
            ));
            pressable(&mut b);
            b.observe(
                move |_: On<PointerClick>,
                      mut settings: ResMut<Settings>,
                      mut rebuild: ResMut<MenuRebuild>| {
                    match which {
                        Toggle::Music => settings.music = !settings.music,
                        Toggle::Sfx => settings.sfx = !settings.sfx,
                    }
                    rebuild.0 = true;
                },
            );
        });
}
