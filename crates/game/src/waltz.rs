//! Грозовой вальс Рэна (ульта): боец заряжается в позе ульты и исчезает, возникает у каждой
//! цели к её удару (по очереди кадры удара и кругового взмаха), уходя — оставляет голубой
//! послеобраз, в конце возникает дома. Молнии, разрезы и вспышки — расписание в `spells.rs`,
//! темп — `waltz_*` в `data/spells.json`. Так же бьёт «Тысяча теней» Тэсс (`shade_*`): вместо
//! молний — клубы тени и лиловые послеобразы.

use bevy::math::Affine2;
use bevy::prelude::*;

use crate::battle_screen::BattleScreen;
use crate::battlefield::{Clip, Flipbook, Rig, UnitModel};
use crate::spells::{SpellRoot, Tuning};

/// Послеобраз: голубой и полупрозрачный.
const GHOST: Color = Color::srgba(0.55, 0.78, 1.0, 0.65);
/// Тень Тэсс: тёмно-лиловая.
const SHADE: Color = Color::srgba(0.42, 0.22, 0.72, 0.8);

/// Где боец в вальсе сейчас.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    /// Дома, заряжается перед исчезновением.
    Gather,
    /// У цели с этим номером.
    At(usize),
    /// Между целями — невидим.
    Gone,
    /// Снова дома, в позе ульты.
    Home,
}

/// Вальс на корне модели бойца: пока висит, риг двигает он, а не обычный клип.
#[derive(Component)]
pub struct Waltz {
    age: f32,
    /// У каждой цели: смещение рига от дома и время удара (с от начала ульты).
    stops: Vec<(Vec2, f32)>,
    vanish: f32,
    appear: f32,
    stay: f32,
    /// Когда возникает дома и когда вальс кончился.
    back: f32,
    end: f32,
    ghost: f32,
    cuts: Vec<[f32; 2]>,
    finale: f32,
    /// Тэсс: дым и лиловые тени.
    shade: bool,
    /// Где был в прошлом кадре и как выглядел (смещение, отражение, кадр, лист):
    /// уходя, оставляет там послеобраз.
    was: Spot,
    look: Option<(Vec2, f32, Affine2, Handle<Image>)>,
}

impl Waltz {
    /// Тени Тэсс: другие окна ударов, приходит и уходит в дыму.
    pub fn shadows(stops: Vec<(Vec2, f32)>, back: f32, tune: &Tuning) -> Self {
        Self {
            vanish: tune.shade_vanish,
            appear: tune.shade_appear,
            stay: tune.shade_stay,
            end: back + tune.shade_land,
            cuts: tune.shade_cuts.clone(),
            finale: tune.shade_finale,
            shade: true,
            ..Self::new(stops, back, tune)
        }
    }

    pub fn new(stops: Vec<(Vec2, f32)>, back: f32, tune: &Tuning) -> Self {
        Self {
            age: 0.0,
            stops,
            vanish: tune.waltz_vanish,
            appear: tune.waltz_appear,
            stay: tune.waltz_stay,
            back,
            end: back + tune.waltz_land,
            ghost: tune.waltz_ghost,
            cuts: tune.waltz_cuts.clone(),
            finale: tune.waltz_finale,
            shade: false,
            was: Spot::Gather,
            look: None,
        }
    }

    fn spot(&self) -> Spot {
        let t = self.age;
        if t < self.vanish {
            return Spot::Gather;
        }
        if t >= self.back {
            return Spot::Home;
        }
        // Следующая цель перебивает задержку у прошлой.
        for (i, &(_, hit)) in self.stops.iter().enumerate().rev() {
            if t >= hit - self.appear && t < hit + self.stay {
                return Spot::At(i);
            }
        }
        Spot::Gone
    }
}

/// Тающий послеобраз бойца там, откуда он исчез.
#[derive(Component)]
pub struct Ghost {
    timer: Timer,
    material: Handle<ColorMaterial>,
    color: Color,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate_waltz(
    mut commands: Commands,
    time: Res<Time>,
    screen: Res<BattleScreen>,
    assets: Res<AssetServer>,
    mut models: Query<(Entity, &UnitModel, &Transform, &mut Waltz, &Flipbook, &Children), Without<Rig>>,
    mut rigs: Query<(&mut Transform, &mut Visibility), With<Rig>>,
    mut ghosts: Query<(Entity, &mut Ghost)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let dt = crate::fx::fx_delta(&time, &screen);
    for (entity, model, place, mut waltz, book, children) in &mut models {
        waltz.age += dt.as_secs_f32();
        let Some(rig) = children.iter().find(|c| rigs.contains(*c)) else {
            continue;
        };
        let Ok((mut transform, mut visibility)) = rigs.get_mut(rig) else {
            continue;
        };
        let spot = waltz.spot();
        // Ушёл с места, где его видели, — там остаётся тающий послеобраз.
        if spot != waltz.was
            && let Some((offset, mirror, uv, texture)) = waltz.look.take()
        {
            let art = &book.art;
            let color = if waltz.shade { SHADE } else { GHOST };
            let size = Vec2::new(art.frame[0] / art.frame[1], 1.0) * art.height * model.height;
            let at = model.home + offset + Vec2::new(0.0, size.y * (0.5 - art.foot));
            let material = materials.add(ColorMaterial {
                color,
                texture: Some(texture),
                uv_transform: uv,
                ..default()
            });
            commands.spawn((
                SpellRoot,
                Ghost {
                    timer: Timer::from_seconds(waltz.ghost.max(0.01), TimerMode::Once),
                    material: material.clone(),
                    color,
                },
                Mesh2d(meshes.add(Rectangle::from_size(size))),
                MeshMaterial2d(material),
                Transform::from_xyz(at.x, at.y, place.translation.z + 0.01)
                    .with_scale(Vec3::new(model.facing * mirror, 1.0, 1.0)),
            ));
        }
        if spot != waltz.was && waltz.shade {
            // Клуб тени там, откуда ушла, и там, где возникла.
            let place_of = |s: Spot| match s {
                Spot::At(i) => Some(waltz.stops[i].0),
                Spot::Gather | Spot::Home => Some(Vec2::ZERO),
                Spot::Gone => None,
            };
            for offset in [waltz.was, spot].into_iter().filter_map(place_of) {
                let at = model.home + offset + Vec2::Y * model.body_h * 0.45;
                let mut seed = (waltz.age * 9973.0) as u32 | 1;
                // Дым — за её спиной: удар должен быть виден.
                crate::shadow_step::puff(&mut commands, &assets, at, place.translation.z - 0.02, model.body_h * 0.72, &mut seed);
            }
        }
        waltz.was = spot;
        if waltz.age >= waltz.end {
            // Вальс кончился: риг снова у обычных клипов.
            *visibility = Visibility::Inherited;
            commands.entity(entity).remove::<Waltz>();
            continue;
        }
        let art = &book.art;
        let ult = art.clip_name(Clip::Attack { to: Vec2::ZERO, big: true, skill: false }).to_string();
        // Секунда клипа ульты → доля клипа.
        let long = art.clips.get(&ult).and_then(|c| c.seconds).unwrap_or(1.0).max(0.01);
        let at = |second: f32| (second / long).clamp(0.0, 0.999);
        let (offset, name, k, crouch) = match spot {
            Spot::Gather => {
                let k = waltz.age / waltz.vanish.max(0.01);
                (Vec2::ZERO, ult, at(waltz.age), k)
            }
            Spot::Home => (Vec2::ZERO, ult, at(waltz.finale + waltz.age - waltz.back), 0.0),
            Spot::At(i) => {
                let (offset, hit) = waltz.stops[i];
                // У каждого врага — свой удар.
                let start = hit - waltz.appear;
                let k = ((waltz.age - start) / (waltz.appear + waltz.stay).max(0.01)).clamp(0.0, 1.0);
                let [from, to] = waltz.cuts[i % waltz.cuts.len()];
                (offset, ult, at(from + (to - from) * k), 0.0)
            }
            Spot::Gone => {
                *visibility = Visibility::Hidden;
                continue;
            }
        };
        *visibility = Visibility::Inherited;
        let Some((mirror, uv, texture)) = book.show(&mut materials, &name, k) else {
            continue;
        };
        // Тень за спиной врага смотрит на него.
        let mirror = if waltz.shade && matches!(spot, Spot::At(i) if i % 2 == 1) { -mirror } else { mirror };
        transform.translation.x = offset.x;
        transform.translation.y = offset.y;
        transform.rotation = Quat::IDENTITY;
        // Перед исчезновением — присед, как перед прыжком.
        transform.scale = Vec3::new(
            model.facing * mirror * (1.0 + 0.08 * crouch),
            1.0 - 0.1 * crouch,
            1.0,
        );
        waltz.look = Some((offset, mirror, uv, texture));
    }
    for (entity, mut ghost) in &mut ghosts {
        ghost.timer.tick(dt);
        let t = ghost.timer.fraction();
        if let Some(mut material) = materials.get_mut(&ghost.material) {
            material.color = ghost.color.with_alpha(ghost.color.alpha() * (1.0 - t) * (1.0 - t));
        }
        if ghost.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}
