//! «Вытянуть силы» Тараса: пока он рвёт цепь, из врага к нему перетекает сила — витые струи
//! багрового и грозового света, искры по ним, вихрь сжимается вокруг врага, грудь Тараса
//! вспыхивает на каждом рывке. Сроки — по секундам клипа, вид — в data/drain.json.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use battle_core::{Event, UnitId};
use bevy::prelude::*;
use serde::Deserialize;

use crate::battle_screen::{BattleScreen, Shown};
use crate::battlefield::{ModelAnim, Rig, UnitModel, Z_FLOATING};
use crate::healing::{FLAT, Ribbon, blank, or_blank, smooth};
use crate::lead_rain::{image, mote};
use crate::spells::{SpellFx, SpellRoot};
use crate::wind::WindMaterial;

const Z: f32 = Z_FLOATING - 6.5;
const LIFE: Color = Color::srgb(1.0, 0.32, 0.42);
const STORM: Color = Color::srgb(0.6, 0.86, 1.0);

#[derive(Deserialize)]
struct Tune {
    /// Секунды клипа: сила течёт с `from` до `till`, тает за `fade`; рывки цепи.
    from: f32,
    till: f32,
    fade: f32,
    tugs: Vec<f32>,
    /// Струй в жгуте, витков, размах витка и ширина струи (в ростах), скорость течения.
    strands: usize,
    twist: f32,
    swing: f32,
    width: f32,
    speed: f32,
    /// Радиус вихря вокруг врага (в ростах), искр в секунду, затемнение.
    ring: f32,
    motes: f32,
    dark: f32,
}

static TUNE: LazyLock<Tune> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../data/drain.json")).expect("data/drain.json корректен"));

#[derive(Component)]
pub struct Drain {
    unit: UnitId,
    target: UnitId,
    life: Entity,
    storm: Entity,
    debt: f32,
    tug: usize,
    dark: bool,
}

pub fn spawn_drain(
    mut commands: Commands,
    mut shown: MessageReader<Shown>,
    screen: Res<BattleScreen>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut winds: ResMut<Assets<WindMaterial>>,
) {
    for Shown { event, focus } in shown.read() {
        let (Event::AbilityUsed { unit, kind, .. }, Some(target)) = (event, focus) else {
            continue;
        };
        let id = &screen.battle.unit(*unit).def.id;
        if screen.field.spells.get(id, *kind).and_then(|s| s.fx) != Some(SpellFx::FlailDrain) {
            continue;
        }
        let mut layer = |material: WindMaterial, z: f32| {
            commands
                .spawn((SpellRoot, Mesh2d(meshes.add(blank())), MeshMaterial2d(winds.add(material)), Transform::from_xyz(0.0, 0.0, z)))
                .id()
        };
        let life = layer(WindMaterial::life(), Z);
        let storm = layer(WindMaterial::steel(), Z + 0.1);
        commands.spawn((SpellRoot, Drain { unit: *unit, target: *target, life, storm, debt: 0.0, tug: 0, dark: false }));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate_drain(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut drains: Query<(Entity, &mut Drain)>,
    models: Query<(&UnitModel, &ModelAnim, &Children)>,
    rigs: Query<&Transform, With<Rig>>,
    layers: Query<(&Mesh2d, &MeshMaterial2d<WindMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut winds: ResMut<Assets<WindMaterial>>,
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
    let find = |id: UnitId| {
        models.iter().find(|(m, ..)| m.id == id).map(|(m, anim, children)| {
            let rig = children.iter().find_map(|c| rigs.get(c).ok()).map_or(Vec2::ZERO, |r| r.translation.truncate());
            (m.home + rig, m.body_h, m.facing, anim)
        })
    };
    for (entity, mut d) in &mut drains {
        let (Some((me, h, facing, anim)), Some((foe, foe_h, ..))) = (find(d.unit), find(d.target)) else {
            continue;
        };
        let t = if anim.approach.is_some() { anim.elapsed } else { f32::MAX };
        if t > tune.till + tune.fade {
            for e in [d.life, d.storm, entity] {
                commands.entity(e).despawn();
            }
            continue;
        }
        if t < tune.from {
            continue;
        }
        if !d.dark {
            d.dark = true;
            screen_fx.darken(tune.till - tune.from + 0.3, tune.dark);
        }
        let grow = smooth((t - tune.from) / 0.16);
        let fade = 1.0 - smooth((t - tune.till) / tune.fade);
        // На рывке жгут натягивается и вспыхивает.
        let pull = tune.tugs.iter().map(|at| if t < *at { 0.0 } else { (-(t - at) / 0.1).exp() }).fold(0.0, f32::max);
        let source = foe + Vec2::Y * foe_h * 0.52;
        let chest = me + Vec2::new(facing * h * 0.06, h * 0.66);
        let axis = chest - source;
        let across = axis.perp().normalize_or(Vec2::Y);
        let (mut life, mut storm) = (Ribbon::default(), Ribbon::default());
        const STEPS: usize = 34;
        for i in 0..tune.strands {
            let k = i as f32 / tune.strands as f32;
            let point = |j: usize| {
                let q = j as f32 / STEPS as f32;
                let env = (PI * (0.06 + 0.88 * q)).sin().powf(0.7) * (1.0 - 0.45 * pull);
                let turn = TAU * (tune.twist * q + k) - t * 9.0;
                let sag = -h * 0.10 * (PI * q).sin() * (1.0 - pull);
                let at = source + axis * q * grow + across * turn.sin() * h * tune.swing * env + Vec2::Y * sag;
                let body = 0.45 + 0.55 * turn.cos().abs();
                (at, across * h * tune.width * 0.5 * body * (0.7 + 0.5 * env), i as f32 + q * 0.999)
            };
            let part = if i % 3 == 2 { &mut storm } else { &mut life };
            for j in 0..STEPS {
                part.gust(point(j), point(j + 1));
            }
        }
        // Вихрь вокруг врага сжимается: силу стягивает к груди.
        for i in 0..4 {
            let k = i as f32 / 4.0;
            let shrink = 1.0 - ((t * 1.5 + k) % 1.0);
            let point = |j: usize| {
                let q = j as f32 / STEPS as f32;
                let angle = TAU * (k + 0.75 * q) + t * 10.0;
                let wide = foe_h * tune.ring * (0.25 + 0.75 * shrink);
                let at = source + Vec2::new(angle.cos() * wide, angle.sin() * wide * FLAT + foe_h * 0.42 * (shrink - 0.5) * (1.0 - 2.0 * (i % 2) as f32));
                (at, Vec2::Y * foe_h * 0.10 * (0.4 + shrink), (20 + i) as f32 + q * 0.999)
            };
            for j in 0..STEPS {
                life.gust(point(j), point(j + 1));
            }
        }
        for (e, mesh) in [(d.life, or_blank(life)), (d.storm, or_blank(storm))] {
            if let Ok((handle, material)) = layers.get(e) {
                let _ = meshes.insert(&handle.0, mesh);
                if let Some(mut wind) = winds.get_mut(&material.0) {
                    wind.a = Vec4::new(t * tune.speed, grow * fade * (1.0 + 0.6 * pull), wind.a.z, 0.0);
                }
            }
        }
        // Вспышки и искры гаснут вместе с потоком: дальше Тарас отходит, и свет висел бы в пустоте.
        let left = (tune.till + tune.fade - t).max(0.08);
        // Искры силы бегут по жгуту, у врага их срывает со всего тела.
        d.debt += dt * tune.motes * fade * (0.6 + pull);
        while d.debt >= 1.0 {
            d.debt -= 1.0;
            let at = source + Vec2::new((next() - 0.5) * foe_h * 0.55, (next() - 0.5) * foe_h * 0.8);
            let life_time = (0.26 + 0.2 * next()).min(left);
            let v = (chest + Vec2::new(next() - 0.5, next() - 0.5) * h * 0.2 - at) / life_time;
            let color = if next() < 0.65 { LIFE } else { STORM };
            commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(h * (0.06 + 0.10 * next())), color), at, Z + 0.3, life_time, v, 0.0, -0.4, 0.0, false));
        }
        if d.tug < tune.tugs.len() && t >= tune.tugs[d.tug] {
            d.tug += 1;
            screen_fx.shake(0.16, 5.0);
            for (at, size, color) in [(source, foe_h * 1.25, LIFE), (chest, h * 1.05, STORM), (chest, h * 0.5, Color::WHITE)] {
                commands.spawn(mote(image(&assets, "fx/glow.png", Vec2::splat(size), color.with_alpha(0.75)), at, Z + 0.2, left.min(0.3), Vec2::ZERO, 0.0, 0.35, 0.0, false));
            }
        }
    }
}
