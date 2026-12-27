//! Материал живого пламени (`shaders/fire.wgsl`): плавное, без кадров, у каждого слоя своё зерно.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct FireMaterial {
    /// Время, зерно, высота 0…1, вспышка от урона.
    #[uniform(0)]
    pub a: Vec4,
    /// Непрозрачность, ширина языков.
    #[uniform(0)]
    pub b: Vec4,
}

impl Material2d for FireMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/fire.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<FireMaterial>::default());
}
