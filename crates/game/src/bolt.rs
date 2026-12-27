//! Живая молния (`shaders/bolt.wgsl`): полоса между двумя точками, нить и свечение рисует шейдер.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use crate::battle_screen::BattleScreen;
use crate::healing::Ribbon;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct BoltMaterial {
    /// Прожито 0…1, зерно, длина в полуширинах.
    #[uniform(0)]
    pub a: Vec4,
    #[uniform(0)]
    pub glow: LinearRgba,
    #[uniform(0)]
    pub core: LinearRgba,
}

impl Material2d for BoltMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/bolt.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component)]
pub struct LiveBolt {
    pub timer: Timer,
}

/// Полоса под молнию: `half` — полуширина (нить гуляет внутри, свечение тает к краям).
pub fn strip(from: Vec2, to: Vec2, half: f32) -> Mesh {
    let side = (to - from).perp().normalize_or(Vec2::Y) * half;
    let mut ribbon = Ribbon::default();
    ribbon.gust((from, side, 0.0), (to, side, 1.0));
    ribbon.mesh()
}

pub fn animate_bolts(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut bolts: Query<(Entity, &mut LiveBolt, &MeshMaterial2d<BoltMaterial>)>,
    mut materials: ResMut<Assets<BoltMaterial>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen);
    for (entity, mut bolt, handle) in &mut bolts {
        bolt.timer.tick(dt);
        if let Some(mut material) = materials.get_mut(&handle.0) {
            material.a.x = bolt.timer.fraction();
        }
        if bolt.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<BoltMaterial>::default());
}
