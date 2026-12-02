//! Карточка врага перед боем: тап по медальону врага на карточке боя — окно с его пассивкой и
//! умениями. Тексты собираются из `data/enemies.json` теми же правилами, что и у героев.

use battle_core::{Ability, Role};
use bevy::prelude::*;
use game_data::EnemyDef;

use crate::Screen;
use crate::menu::{BRASS, GOLD, MUTED, PARCHMENT, text};
use crate::skill_text::{self, Kind};
use crate::style::{self, Look, Skin};
use crate::view::Fonts;

const BRIGHT: Color = Color::srgb(1.0, 0.93, 0.78);

#[derive(Component)]
struct EnemyOverlay;

/// Окно врага поверх всего экрана. Тап в любом месте — закрыть.
pub fn open(
    commands: &mut Commands,
    assets: &AssetServer,
    fonts: &Fonts,
    enemy: &EnemyDef,
    screen: Screen,
) {
    let mut overlay = commands.spawn((
        EnemyOverlay,
        DespawnOnExit(screen),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        GlobalZIndex(40),
    ));
    overlay.with_children(|o| {
        o.spawn((
            Node {
                width: px(480),
                padding: UiRect::new(px(20), px(20), px(16), px(16)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            Skin(Look::Tile),
            BoxShadow::new(
                Color::srgba(0.0, 0.0, 0.0, 0.6),
                px(0),
                px(6),
                px(0),
                px(14),
            ),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            header(p, assets, fonts, enemy);
            if let Some(def) = &enemy.passive {
                section(p, fonts, &def.name, "Пассивка · действует всегда");
                line(p, fonts, &skill_text::enemy_passive(def));
            }
            ability(p, fonts, Kind::Basic, &enemy.basic);
            if let Some(skill) = &enemy.skill {
                ability(p, fonts, Kind::Skill, skill);
            }
            p.spawn((
                Node {
                    align_self: AlignSelf::Center,
                    margin: UiRect::top(px(6)),
                    ..default()
                },
                text(fonts, "нажмите, чтобы закрыть", false, 12.0, MUTED),
            ));
        });
    });
    overlay.observe(
        |_: On<PointerClick>,
         mut commands: Commands,
         overlays: Query<Entity, With<EnemyOverlay>>| {
            for o in &overlays {
                commands.entity(o).despawn();
            }
        },
    );
}

/// Медальон, имя, стихия и роль — та, по которой его находят умения героев.
fn header(p: &mut ChildSpawnerCommands, assets: &AssetServer, fonts: &Fonts, enemy: &EnemyDef) {
    p.spawn(Node {
        column_gap: px(14),
        align_items: AlignItems::Center,
        margin: UiRect::bottom(px(2)),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Node {
                width: px(76),
                height: px(76),
                flex_shrink: 0.0,
                ..default()
            },
            ImageNode::new(assets.load(format!("ui/unit_{}.png", enemy.id))),
        ));
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            flex_shrink: 1.0,
            ..default()
        })
        .with_children(|c| {
            c.spawn(style::heading(fonts, enemy.name.clone(), 23.0, BRIGHT));
            c.spawn(Node {
                column_gap: px(6),
                ..default()
            })
            .with_children(|tags| {
                let element = enemy.element;
                tag(
                    tags,
                    fonts,
                    crate::crew::element_label(element),
                    crate::view::element_color(element).with_alpha(0.85),
                );
                let role = match enemy.role {
                    Some(Role::Boarder) => Some("танк"),
                    Some(r) if r.supports() => Some("поддержка"),
                    _ => None,
                };
                if let Some(role) = role {
                    tag(tags, fonts, role, BRASS);
                }
            });
        });
    });
}

/// Плашка на светлом фоне: стихия или роль.
fn tag(parent: &mut ChildSpawnerCommands, fonts: &Fonts, label: &str, color: Color) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(3)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(color),
        ))
        .with_child(style::heading(
            fonts,
            label.to_string(),
            13.0,
            Color::srgb(0.08, 0.06, 0.05),
        ));
}

fn ability(p: &mut ChildSpawnerCommands, fonts: &Fonts, kind: Kind, a: &Ability) {
    section(p, fonts, &a.name, &skill_text::enemy_when(kind, a));
    for l in skill_text::enemy_lines(a) {
        line(p, fonts, &l);
    }
}

/// Заголовок блока: название и когда срабатывает.
fn section(p: &mut ChildSpawnerCommands, fonts: &Fonts, name: &str, when: &str) {
    p.spawn(Node {
        flex_direction: FlexDirection::Column,
        margin: UiRect::top(px(6)),
        ..default()
    })
    .with_children(|c| {
        c.spawn(style::heading(fonts, name.to_string(), 18.0, GOLD));
        c.spawn(text(fonts, when.to_string(), false, 12.0, MUTED));
    });
}

/// Строка с латунной точкой.
fn line(p: &mut ChildSpawnerCommands, fonts: &Fonts, s: &str) {
    p.spawn(Node {
        column_gap: px(10),
        align_items: AlignItems::FlexStart,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Node {
                width: px(8),
                height: px(8),
                flex_shrink: 0.0,
                margin: UiRect::top(px(6)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(BRASS),
        ));
        row.spawn((
            Node {
                flex_shrink: 1.0,
                ..default()
            },
            text(fonts, s.to_string(), false, 15.0, PARCHMENT),
        ));
    });
}
