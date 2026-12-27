//! Материал струй ветра (`shaders/wind.wgsl`): пряди бегут по ленте, края тают.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct WindMaterial {
    /// Время, непрозрачность, резкость прядей (0 — ветер, 1 — сталь).
    #[uniform(0)]
    pub a: Vec4,
    /// Цвет в тени и на свету.
    #[uniform(0)]
    pub low: Vec4,
    #[uniform(0)]
    pub high: Vec4,
}

impl WindMaterial {
    /// Целебный ветер Мэй.
    pub fn healing() -> Self {
        Self { a: Vec4::ZERO, low: Vec4::new(0.08, 0.62, 0.30, 1.0), high: Vec4::new(0.72, 1.0, 0.78, 1.0) }
    }

    /// Сила, которую Тарас тянет из врага: багровая, на свету раскалённая.
    pub fn life() -> Self {
        Self { a: Vec4::new(0.0, 0.0, 0.55, 0.0), low: Vec4::new(0.62, 0.02, 0.12, 1.0), high: Vec4::new(1.0, 0.62, 0.55, 1.0) }
    }

    /// След клинков Рэна: холодная сталь с грозовым отливом.
    pub fn steel() -> Self {
        Self { a: Vec4::new(0.0, 0.0, 1.0, 0.0), low: Vec4::new(0.16, 0.38, 0.95, 1.0), high: Vec4::new(0.92, 0.98, 1.0, 1.0) }
    }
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
