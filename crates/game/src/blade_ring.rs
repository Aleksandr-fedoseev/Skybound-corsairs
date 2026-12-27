//! Стальной вихрь кругового удара: следы клинков кольцами вокруг бойца, пока он вращается у цели.
//! Кольца идут за ригом; половина — перед бойцом, половина — за ним. Сроки — разбег и отскок
//! умения в data/spells.json, вид — в data/blade_ring.json.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use battle_core::{Event, UnitId};
use bevy::prelude::*;
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{ModelAnim, Rig, UnitModel, Z_FLOATING};
use crate::healing::{FLAT, Ribbon, blank, or_blank, smooth};
use crate::spells::{SpellFx, SpellRoot};
use crate::wind::WindMaterial;

#[derive(Deserialize)]
struct Tune {
    /// Следов, оборотов в секунду, длина следа (рад).
    streams: usize,
    spin: f32,
    arc: f32,
    /// Радиус, ширина следа, высота нижнего и верхнего колец — в ростах бойца.
    radius: f32,
    width: f32,
    low: f32,
    high: f32,
    /// Сколько секунд вращается и гаснет; непрозрачность.
    time: f32,
    fade: f32,
    alpha: f32,
}

static TUNE: LazyLock<Tune> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/blade_ring.json")).expect("data/blade_ring.json корректен")
});

#[derive(Component)]
pub struct BladeRing {
    unit: UnitId,
    /// Секунда клипа, с которой начинается вращение.
    start: f32,
    near: Entity,
    far: Entity,
}

pub fn spawn_blade_ring(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut winds: ResMut<Assets<WindMaterial>>,
) {
    for Shown { event, .. } in shown.read() {
        let Event::AbilityUsed { unit, kind, .. } = event else {
            continue;
        };
        let id = &screen.battle.unit(*unit).def.id;
        let Some(spell) = screen.field.spells.get(id, *kind) else {
            continue;
        };
        let (Some(SpellFx::WhirlSlash), Some(approach)) = (spell.fx, spell.approach) else {
            continue;
        };
        let steel = winds.add(WindMaterial::steel());
        let mut layer = || {
            commands
                .spawn((SpellRoot, Mesh2d(meshes.add(blank())), MeshMaterial2d(steel.clone()), Transform::default()))
                .id()
        };
        let (near, far) = (layer(), layer());
        commands.spawn((SpellRoot, BladeRing { unit: *unit, start: approach.dash[1], near, far }));
    }
}

pub fn animate_blade_ring(
    mut commands: Commands,
    rings: Query<(Entity, &BladeRing)>,
    models: Query<(&UnitModel, &ModelAnim, &Children, &GlobalTransform)>,
    rigs: Query<&Transform, (With<Rig>, Without<BladeRing>)>,
    mut layers: Query<(&Mesh2d, &MeshMaterial2d<WindMaterial>, &mut Transform), Without<Rig>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut winds: ResMut<Assets<WindMaterial>>,
) {
    let tune = &*TUNE;
    for (entity, ring) in &rings {
        let model = models.iter().find(|(m, ..)| m.id == ring.unit);
        // Время — по клипу бойца: на замирании кольца стоят вместе с ним.
        let t = model.as_ref().map_or(f32::MAX, |(_, anim, ..)| if anim.approach.is_some() { anim.elapsed - ring.start } else { f32::MAX });
        if t > tune.time + tune.fade {
            for e in [ring.near, ring.far, entity] {
                commands.entity(e).despawn();
            }
            continue;
        }
        let Some((m, _, children, root)) = model.filter(|_| t >= 0.0) else {
            continue;
        };
        let rig = children.iter().find_map(|c| rigs.get(c).ok()).map_or(Vec2::ZERO, |r| r.translation.truncate());
        let feet = m.home + rig;
        let h = m.body_h;
        let grow = smooth(t / 0.12);
        let fade = 1.0 - smooth((t - tune.time) / tune.fade);
        let (mut near, mut far) = (Ribbon::default(), Ribbon::default());
        const STEPS: usize = 28;
        for i in 0..tune.streams {
            let k = i as f32 / (tune.streams.max(2) - 1) as f32;
            // Два клинка: следы напротив друг друга, каждый со своим наклоном.
            let lead = -m.facing * TAU * (t * tune.spin * (0.92 + 0.16 * k) + 0.5 * (i % 2) as f32 + 0.13 * k);
            let point = |j: usize| {
                let q = j as f32 / STEPS as f32;
                let angle = lead + m.facing * tune.arc * (1.0 - q);
                let wide = h * tune.radius * (0.72 + 0.34 * k) * (0.5 + 0.5 * grow) * (1.0 + 0.25 * (1.0 - fade));
                let high = h * (tune.low + (tune.high - tune.low) * k) + h * 0.07 * (angle + 2.4 * k).cos();
                let at = feet + Vec2::new(angle.cos() * wide, angle.sin() * wide * FLAT + high);
                let body = (PI * (0.15 + 0.85 * q).powf(1.8)).sin().max(0.12);
                (at, Vec2::Y * h * tune.width * 0.5 * body, i as f32 + q * 0.999, angle.sin() > 0.0)
            };
            for j in 0..STEPS {
                let (p, q) = (point(j), point(j + 1));
                let part = if p.3 { &mut far } else { &mut near };
                part.gust((p.0, p.1, p.2), (q.0, q.1, q.2));
            }
        }
        // Ближние кольца — поверх всех бойцов, дальние — сразу за вращающимся.
        let depth = root.translation().z;
        for (e, mesh, z) in [(ring.near, or_blank(near), Z_FLOATING - 7.0), (ring.far, or_blank(far), depth - 0.01)] {
            if let Ok((handle, material, mut place)) = layers.get_mut(e) {
                let _ = meshes.insert(&handle.0, mesh);
                place.translation.z = z;
                if let Some(mut wind) = winds.get_mut(&material.0) {
                    wind.a = Vec4::new(t, tune.alpha * grow * fade, 1.0, 0.0);
                }
            }
        }
    }
}
