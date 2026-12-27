//! Материал струй ветра (`shaders/wind.wgsl`): пряди бегут по ленте, края тают.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct WindMaterial {
    /// Время, непрозрачность.
    #[uniform(0)]
    pub a: Vec4,
}

impl Material2d for WindMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/wind.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<WindMaterial>::default());
}
