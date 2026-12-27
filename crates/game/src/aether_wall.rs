//! Эфир Дрейка (`shaders/aether.wgsl`): «Эфирная стена» — одна сотовая стена перед всем отрядом,
//! вырастает от вбитого щита; «Вызов» — такая же дуга перед ним одним. Вид — в data/aether_wall.json.

use std::sync::LazyLock;

use battle_core::Event;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::UnitModel;
use crate::healing::{FLAT, Ribbon, smooth};
use crate::lead_rain::{image, mote};
use crate::spells::{SpellFx, SpellRoot, buffed};

const AETHER: Color = Color::srgb(0.55, 0.88, 1.0);
const GOLD: Color = Color::srgb(1.0, 0.84, 0.48);
const STEPS: usize = 40;

#[derive(Deserialize)]
struct Shape {
    /// Высота, отступ вперёд, запас по краям и выгиб к врагу — в ростах бойца; сот на высоту.
    height: f32,
    ahead: f32,
    side: f32,
    bulge: f32,
    cells: f32,
    /// Секунды: раскрывается, стоит, гаснет.
    grow: f32,
    hold: f32,
    fade: f32,
}

#[derive(Deserialize)]
struct Tune {
    squad: Shape,
    single: Shape,
    /// Вспышка в момент удара щитом (с), искр в секунду, тряска экрана (с, px), затемнение.
    flash: f32,
    motes: f32,
    shake: [f32; 2],
    dark: f32,
}

static TUNE: LazyLock<Tune> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../data/aether_wall.json")).expect("data/aether_wall.json корректен"));

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct AetherMaterial {
    /// Время, раскрытие, угасание, вспышка.
    #[uniform(0)]
    a: Vec4,
    /// Место щита вдоль стены, длина в высотах, сот на высоту, зерно.
    #[uniform(0)]
    b: Vec4,
    #[uniform(0)]
    low: Vec4,
    #[uniform(0)]
    high: Vec4,
    #[uniform(0)]
    gold: Vec4,
}

impl Material2d for AetherMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/aether.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<AetherMaterial>::default());
}

#[derive(Component)]
pub struct AetherWall {
    age: f32,
    delay: f32,
    squad: bool,
    /// Основание стены на палубе, её высота и место щита.
    base: Vec<Vec2>,
    height: f32,
    root: Vec2,
    debt: f32,
    struck: bool,
}

pub fn spawn_aether_wall(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    models: Query<&UnitModel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AetherMaterial>>,
) {
    for Shown { event, .. } in shown.read() {
        let Event::AbilityUsed { unit, kind, .. } = event else {
            continue;
        };
        let actor = screen.battle.unit(*unit);
        if screen.field.spells.get(&actor.def.id, *kind).and_then(|s| s.fx) != Some(SpellFx::AetherWall) {
            continue;
        }
        let Some(me) = models.iter().find(|m| m.id == *unit) else {
            continue;
        };
        let squad = buffed(&screen.queue).iter().any(|u| u != unit);
        let shape = if squad { &TUNE.squad } else { &TUNE.single };
        let alive = |side: bool| {
            screen
                .battle
                .units()
                .iter()
                .filter(|u| (u.side == actor.side) == side && screen.shown_hp[u.id.0] > 0)
                .filter_map(|u| models.iter().find(|m| m.id == u.id))
                .map(|m| m.home)
                .collect::<Vec<_>>()
        };
        let middle = |v: &[Vec2]| (!v.is_empty()).then(|| v.iter().sum::<Vec2>() / v.len() as f32);
        let ours = if squad { alive(true) } else { vec![me.home] };
        let (Some(a), Some(b)) = (middle(&ours), middle(&alive(false))) else {
            continue;
        };
        let h = me.body_h;
        let ahead = (b - a).normalize_or(Vec2::new(me.facing, 0.0));
        let base: Vec<Vec2> = if squad {
            // Прямая поперёк боя перед самым передним бойцом, середина выгнута к врагу.
            let across = ahead.perp();
            let front = ours.iter().map(|p| p.dot(ahead)).fold(f32::MIN, f32::max) + h * shape.ahead;
            let along = ours.iter().map(|p| p.dot(across));
            let (lo, hi) = along.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
            let (lo, hi) = (lo - h * shape.side, hi + h * shape.side);
            (0..=STEPS)
                .map(|i| {
                    let q = i as f32 / STEPS as f32;
                    let out = 1.0 - (2.0 * q - 1.0).powi(2);
                    across * (lo + (hi - lo) * q) + ahead * (front + h * shape.bulge * (out - 0.5))
                })
                .collect()
        } else {
            // Дуга на палубе перед ним одним; `side` — полуугол.
            let turn = ahead.to_angle();
            (0..=STEPS)
                .map(|i| {
                    let angle = turn + shape.side * (2.0 * i as f32 / STEPS as f32 - 1.0);
                    me.home + Vec2::new(angle.cos(), angle.sin() * FLAT * 1.6) * h * shape.ahead
                })
                .collect()
        };
        let height = h * shape.height;
        let mut lengths = vec![0.0];
        for w in base.windows(2) {
            lengths.push(lengths[lengths.len() - 1] + w[0].distance(w[1]));
        }
        let length = lengths[STEPS].max(1.0);
        let up = Vec2::Y * height * 0.5;
        let mut ribbon = Ribbon::default();
        for i in 0..STEPS {
            let cut = |i: usize| (base[i] + up, up, lengths[i] / length);
            ribbon.gust(cut(i), cut(i + 1));
        }
        let shield = me.home + ahead * h * 0.4;
        let nearest = (0..=STEPS).min_by(|&i, &j| base[i].distance(shield).total_cmp(&base[j].distance(shield))).unwrap_or(0);
        // Глубина — как у бойцов (battlefield.rs): отряд ближе стены, враги — за ней; своя дуга — перед Дрейком.
        let z = if squad {
            10.0 - ours.iter().map(|p| p.y).fold(f32::MIN, f32::max) / 100.0 - 0.02
        } else {
            10.0 - me.home.y / 100.0 + 0.02
        };
        let mut material = AetherMaterial {
            b: Vec4::new(lengths[nearest] / length, length / height, shape.cells, base[0].x.abs() % 1.0),
            ..default()
        };
        material.low = Vec4::new(0.10, 0.42, 0.95, 1.0);
        material.high = Vec4::new(0.80, 0.97, 1.0, 1.0);
        material.gold = Vec4::new(1.0, 0.80, 0.42, 1.0);
        commands.spawn((
            SpellRoot,
            AetherWall {
                age: 0.0,
                delay: screen.windup(*unit, *kind),
                squad,
                root: base[nearest],
                base,
                height,
                debt: 0.0,
                struck: false,
            },
            Mesh2d(meshes.add(ribbon.mesh())),
            MeshMaterial2d(materials.add(material)),
            Transform::from_xyz(0.0, 0.0, z),
        ));
    }
}

pub fn animate_aether_wall(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut walls: Query<(Entity, &mut AetherWall, &MeshMaterial2d<AetherMaterial>, &Transform)>,
    mut materials: ResMut<Assets<AetherMaterial>>,
    mut screen_fx: ResMut<crate::fx::ScreenFx>,
) {
    let tune = &*TUNE;
    let dt = crate::fx::fx_delta(&time, &screen).as_secs_f32();
    let mut seed = (time.elapsed_secs() * 7481.0) as u32 | 1;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10_000) as f32 / 10_000.0
    };
    for (entity, mut w, handle, place) in &mut walls {
        let shape = if w.squad { &tune.squad } else { &tune.single };
        if w.age == 0.0 && w.squad {
            screen_fx.darken(w.delay + shape.grow + shape.hold, tune.dark);
        }
        w.age += dt;
        let t = w.age - w.delay;
        if t < 0.0 {
            continue;
        }
        let gone = (t - shape.grow - shape.hold) / shape.fade;
        if gone >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let open = 1.0 - (1.0 - (t / shape.grow).min(1.0)).powi(2);
        if let Some(mut m) = materials.get_mut(&handle.0) {
            m.a = Vec4::new(t, open, gone.max(0.0), 1.0 - smooth(t / tune.flash));
        }
        let z = place.translation.z + 0.01;
        if !w.struck {
            w.struck = true;
            if w.squad {
                screen_fx.shake(tune.shake[0], tune.shake[1]);
            }
            for (size, color) in [(1.5, AETHER), (0.7, Color::WHITE)] {
                let glow = image(&assets, "fx/glow.png", Vec2::splat(w.height * size), color.with_alpha(0.8));
                commands.spawn(mote(glow, w.root + Vec2::Y * w.height * 0.25, z, 0.32, Vec2::ZERO, 0.0, 0.5, 0.0, false));
            }
        }
        // Искры эфира поднимаются от основания раскрытой части.
        if gone < 0.3 {
            w.debt += dt * tune.motes * if w.squad { 1.0 } else { 0.5 };
        }
        while w.debt >= 1.0 {
            w.debt -= 1.0;
            let at = w.root.lerp(w.base[(next() * STEPS as f32) as usize], open);
            let color = if next() < 0.7 { AETHER } else { GOLD };
            let size = w.height * (0.04 + 0.06 * next());
            let rise = Vec2::new((next() - 0.5) * 20.0, w.height * (0.5 + 0.7 * next()));
            commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size), color), at, z, 0.5 + 0.4 * next(), rise, 0.0, -0.5, 0.0, false));
        }
    }
}
