//! Обучение в первом бою: автобой выключен, и когда ульта героя готова, над карточками пульсирует
//! «Ульта готова — нажмите на героя!». Без неё игрок мог не узнать, что ульты жмёт он сам.

use bevy::prelude::*;

use crate::Screen;
use crate::battle_screen::BattleScreen;
use crate::view::Fonts;

#[derive(Component)]
struct UltHint;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, ult_hint.run_if(in_state(Screen::Battle)));
}

fn ult_hint(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    fonts: Res<Fonts>,
    mut hints: Query<(Entity, &mut UiTransform), With<UltHint>>,
) {
    let ready = screen
        .battle
        .units()
        .iter()
        .any(|u| u.side == battle_core::Side::Ally && u.ultimate_ready());
    let want = screen.tutorial && !screen.auto && screen.shown_outcome.is_none() && ready;
    if !want {
        for (e, _) in &hints {
            commands.entity(e).despawn();
        }
        return;
    }
    if hints.is_empty() {
        commands
            .spawn((
                UltHint,
                DespawnOnExit(Screen::Battle),
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(280),
                    left: px(60),
                    right: px(60),
                    padding: UiRect::axes(px(14), px(10)),
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(14)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.1, 0.06, 0.03, 0.9)),
                BorderColor::all(crate::menu::GOLD),
                GlobalZIndex(8),
                UiTransform::default(),
                Pickable::IGNORE,
            ))
            .with_child(crate::style::heading(
                &fonts,
                "Ульта готова — нажмите на героя!",
                19.0,
                crate::menu::GOLD,
            ));
        return;
    }
    let pulse = 1.0 + 0.05 * (time.elapsed_secs() * 5.0).sin();
    for (_, mut t) in &mut hints {
        t.scale = Vec2::splat(pulse);
    }
}
