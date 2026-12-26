//! Значки статусов над полоской здоровья в бою (решение #135): горение, ослепление, метка,
//! «сбит с ног», регенерация. Ряд рождается вместе с бойцом (`battlefield`), здесь — только
//! какие картинки в нём видны.

use battle_core::{StatusKind, UnitId};
use bevy::prelude::*;

use crate::battle_screen::BattleScreen;

/// Сколько значков помещается над полоской.
const SLOTS: usize = 4;
const ICON: f32 = 22.0;
const GAP: f32 = 2.0;

/// Ряд значков бойца; ставится над полоской здоровья.
#[derive(Component)]
pub struct StatusRow(pub UnitId);

#[derive(Component)]
pub struct StatusSlot {
    id: UnitId,
    i: usize,
}

pub fn icon(kind: StatusKind) -> &'static str {
    match kind {
        StatusKind::Burn => "ui/status_burn.png",
        StatusKind::Blind => "ui/status_blind.png",
        StatusKind::Mark => "ui/status_mark.png",
        StatusKind::Knocked => "ui/status_knocked.png",
        StatusKind::Regen => "ui/status_regen.png",
        StatusKind::Empower => "ui/status_empower.png",
        StatusKind::Fortify => "ui/status_fortify.png",
        StatusKind::Poison => "ui/status_poison.png",
        StatusKind::Sunder => "ui/status_sunder.png",
        StatusKind::Taunt => "ui/status_taunt.png",
        StatusKind::Ward => "ui/status_ward.png",
        StatusKind::Grabbed => "ui/status_grabbed.png",
    }
}

/// Подпись над головой, когда статус лёг на бойца.
pub fn label(kind: StatusKind) -> &'static str {
    match kind {
        StatusKind::Burn => "горит",
        StatusKind::Blind => "ослеплён",
        StatusKind::Mark => "метка",
        StatusKind::Knocked => "сбит с ног",
        StatusKind::Regen => "регенерация",
        StatusKind::Empower => "усиление",
        StatusKind::Fortify => "защита",
        StatusKind::Poison => "яд",
        StatusKind::Sunder => "броня пробита",
        StatusKind::Taunt => "провокация",
        StatusKind::Ward => "эфирный барьер",
        StatusKind::Grabbed => "в хватке",
    }
}

/// Новому ряду — пустые ячейки.
pub fn spawn_slots(mut commands: Commands, rows: Query<(Entity, &StatusRow), Added<StatusRow>>) {
    for (row, StatusRow(id)) in &rows {
        for i in 0..SLOTS {
            let x = (i as f32 - (SLOTS as f32 - 1.0) / 2.0) * (ICON + GAP);
            let slot = commands
                .spawn((
                    Sprite {
                        custom_size: Some(Vec2::splat(ICON)),
                        ..default()
                    },
                    Transform::from_xyz(x, 0.0, 0.0),
                    Visibility::Hidden,
                    StatusSlot { id: *id, i },
                ))
                .id();
            commands.entity(row).add_child(slot);
        }
    }
}

/// Ячейки показывают статусы бойца по порядку, лишние скрыты.
pub fn refresh(
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut slots: Query<(&StatusSlot, &mut Sprite, &mut Visibility, &mut Transform)>,
) {
    for (slot, mut sprite, mut vis, mut tf) in &mut slots {
        let shown = screen.shown_status.get(slot.id.0);
        let n = shown.map_or(0, |s| s.len().min(SLOTS));
        match shown.and_then(|s| s.get(slot.i)).filter(|_| slot.i < n) {
            Some(&kind) => {
                let image = assets.load(icon(kind));
                if sprite.image != image {
                    sprite.image = image;
                }
                // Ряд по центру над полоской, сколько бы значков ни было.
                tf.translation.x = (slot.i as f32 - (n as f32 - 1.0) / 2.0) * (ICON + GAP);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}
