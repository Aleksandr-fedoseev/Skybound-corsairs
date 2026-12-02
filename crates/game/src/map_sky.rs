//! Живое небо и анимации на карте островов: облака в нескольких слоях, стайки птиц,
//! порывы ветра, огоньки/пылинки, грозовой вихрь с молниями и «Ласточка» у следующего этапа.

use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use crate::map::Pos;

/// Оформление живого неба для главы карты.
#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MapTheme {
    #[default]
    Sky,
    City,
    Abyss,
}

/// Что и как движется на карте: один компонент на всё небо — одна система без конфликтов.
#[derive(Component)]
pub enum Sky {
    Cloud {
        speed: f32,
        phase: f32,
        width: f32,
        bob_amp: f32,
    },
    Bird {
        offset: Vec2,
        speed: f32,
        phase: f32,
        period: f32,
    },
    Wind {
        speed: f32,
        phase: f32,
        width: f32,
    },
    Mote {
        drift_y: f32,
        alpha: f32,
        phase: f32,
        tint: [f32; 3],
    },
    Vortex {
        speed: f32,
    },
    Lightning {
        wait: f32,
        t: f32,
        seed: u64,
    },
    Ship {
        phase: f32,
    },
    Beacon,
    /// Облако в полосе на стыке глав: стоит на месте, медленно колышется.
    Sway {
        phase: f32,
        amp: f32,
    },
}

/// Простой детерминированный генератор для расстановки облаков и огоньков.
fn rand01(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

fn range(seed: &mut u64, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * rand01(seed)
}

/// Задний слой живого неба (до маркеров этапов): облака, птицы, ветер, пылинки, вихрь.
pub fn spawn_back(
    canvas: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    height: f32,
    theme: MapTheme,
    storm: Option<Pos>,
) {
    let mut seed = match theme {
        MapTheme::Sky => 0x517C_C1B7_2722_0A95u64,
        MapTheme::City => 0x9E37_79B9_7F4A_7C15u64,
        MapTheme::Abyss => 0xD1B5_4A32_D192_ED03u64,
    };

    // 1. Облака на заднем плане — распределены по всей высоте карты.
    let cloud_imgs = match theme {
        MapTheme::Abyss => [
            "fx/cloud_1.png",
            "fx/cloud_2.png",
            "fx/cloud_3.png",
            "fx/cloud_1.png",
        ],
        MapTheme::Sky | MapTheme::City => [
            "map/cloud_1.png",
            "map/cloud_2.png",
            "map/cloud_3.png",
            "map/cloud_4.png",
        ],
    };
    let cloud_count = 9;
    for i in 0..cloud_count {
        let img = cloud_imgs[i % cloud_imgs.len()];
        let w = range(&mut seed, 140.0, 260.0);
        let y = (i as f32 + 0.4) / cloud_count as f32 * (height - 160.0) + 40.0;
        let speed = range(&mut seed, 9.0, 22.0) * if i % 2 == 0 { 1.0 } else { -0.8 };
        let color = match theme {
            MapTheme::Sky if y < 220.0 => Color::srgba(0.42, 0.44, 0.56, 0.36),
            MapTheme::Sky | MapTheme::City => {
                Color::srgba(1.0, 0.97, 0.92, range(&mut seed, 0.28, 0.46))
            }
            MapTheme::Abyss => Color::srgba(0.18, 0.48, 0.54, range(&mut seed, 0.24, 0.38)),
        };
        canvas.spawn((
            Sky::Cloud {
                speed,
                phase: rand01(&mut seed),
                width: w,
                bob_amp: range(&mut seed, 2.0, 5.0),
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(y),
                width: px(w),
                ..default()
            },
            ImageNode {
                color,
                ..ImageNode::new(assets.load(img))
            },
            UiTransform::default(),
            Pickable::IGNORE,
        ));
    }

    // 2. Порывы ветра (лёгкие полупрозрачные полосы) в небесных главах.
    if theme != MapTheme::Abyss {
        for i in 0..5 {
            let y = range(&mut seed, 90.0, height - 150.0);
            let w = range(&mut seed, 120.0, 210.0);
            canvas.spawn((
                Sky::Wind {
                    speed: range(&mut seed, 55.0, 95.0),
                    phase: i as f32 * 0.21 + rand01(&mut seed) * 0.1,
                    width: w,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(y),
                    width: px(w),
                    height: px(w * 0.28),
                    ..default()
                },
                ImageNode {
                    color: Color::srgba(1.0, 0.98, 0.94, 0.14),
                    ..ImageNode::new(assets.load("fx/gust.png"))
                },
                UiTransform::default(),
                Pickable::IGNORE,
            ));
        }
    }

    // 3. Мерцающие пылинки (золотистые в небе, бирюзово-лиловые споры в Подоблачье).
    let mote_count = if theme == MapTheme::Abyss { 24 } else { 14 };
    for i in 0..mote_count {
        let bx = range(&mut seed, 24.0, crate::WIDTH - 24.0);
        let by = range(&mut seed, 70.0, height - 90.0);
        let size = range(&mut seed, 7.0, 16.0);
        let tint = match theme {
            MapTheme::Abyss if i % 2 == 0 => [0.38, 0.95, 0.90],
            MapTheme::Abyss => [0.76, 0.56, 1.0],
            _ => [1.0, 0.92, 0.72],
        };
        let alpha = if theme == MapTheme::Abyss {
            range(&mut seed, 0.35, 0.75)
        } else {
            range(&mut seed, 0.22, 0.45)
        };
        canvas.spawn((
            Sky::Mote {
                drift_y: range(&mut seed, 6.0, 14.0),
                alpha,
                phase: rand01(&mut seed) * TAU,
                tint,
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(bx - size / 2.0),
                top: px(by - size / 2.0),
                width: px(size),
                height: px(size),
                ..default()
            },
            ImageNode {
                color: Color::srgba(tint[0], tint[1], tint[2], alpha),
                ..ImageNode::new(assets.load("fx/glow.png"))
            },
            UiTransform::default(),
            Pickable::IGNORE,
        ));
    }

    // 4. Стайки птиц в 1-й и 2-й главах.
    if theme != MapTheme::Abyss {
        let altitudes = [height * 0.24, height * 0.56, height * 0.78];
        for (f, &y0) in altitudes.iter().enumerate() {
            let dir = if f % 2 == 0 { 1.0 } else { -1.0 };
            let speed = dir * range(&mut seed, 34.0, 48.0);
            let period = range(&mut seed, 14.0, 21.0);
            for i in 0..4 {
                let back = (i as u32).div_ceil(2) as f32;
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let size = 18.0 - back * 2.0;
                canvas.spawn((
                    Sky::Bird {
                        offset: Vec2::new(-dir * back * 24.0, side * back * 12.0),
                        speed,
                        phase: i as f32 * 1.4 + f as f32 * 2.1,
                        period,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(y0),
                        width: px(size),
                        height: px(size * 0.5),
                        ..default()
                    },
                    ImageNode::new(assets.load("fx/bird.png")),
                    UiTransform::default(),
                    Pickable::IGNORE,
                ));
            }
        }
    }

    // 5. Грозовой вихрь и молнии у босса 1-й главы.
    if let Some(st) = storm {
        let whirl_sz = 190.0;
        canvas.spawn((
            Sky::Vortex { speed: 0.45 },
            Node {
                position_type: PositionType::Absolute,
                left: px(st.x - whirl_sz / 2.0),
                top: px(st.y - whirl_sz / 2.0),
                width: px(whirl_sz),
                height: px(whirl_sz),
                ..default()
            },
            ImageNode {
                color: Color::srgba(0.60, 0.65, 0.85, 0.34),
                ..ImageNode::new(assets.load("fx/whirl.png"))
            },
            UiTransform::default(),
            Pickable::IGNORE,
        ));
        let flash_sz = 220.0;
        canvas.spawn((
            Sky::Lightning {
                wait: 1.6,
                t: -1.0,
                seed: 0x1234_5678_9ABC_DEF0,
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(st.x - flash_sz / 2.0),
                top: px(st.y - flash_sz / 2.0),
                width: px(flash_sz),
                height: px(flash_sz),
                ..default()
            },
            ImageNode {
                color: Color::srgba(0.75, 0.88, 1.0, 0.0),
                ..ImageNode::new(assets.load("fx/glow.png"))
            },
            UiTransform::default(),
            Pickable::IGNORE,
        ));
    }
}

/// Передний слой дымки поверх карты (слабая прозрачность, пропускает касания).
pub fn spawn_front(
    canvas: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    height: f32,
    theme: MapTheme,
) {
    let mut seed = 0xA5A5_5A5A_1122_3344u64;
    let img = if theme == MapTheme::Abyss {
        "fx/cloud_2.png"
    } else {
        "map/cloud_4.png"
    };
    for i in 0..3 {
        let w = range(&mut seed, 240.0, 360.0);
        let y = (i as f32 + 0.5) / 3.0 * (height - 200.0) + 60.0;
        let color = match theme {
            MapTheme::Abyss => Color::srgba(0.20, 0.48, 0.56, 0.16),
            _ => Color::srgba(1.0, 0.98, 0.95, 0.18),
        };
        canvas.spawn((
            Sky::Cloud {
                speed: range(&mut seed, 16.0, 28.0),
                phase: rand01(&mut seed),
                width: w,
                bob_amp: 3.0,
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(y),
                width: px(w),
                ..default()
            },
            ImageNode {
                color,
                ..ImageNode::new(assets.load(img))
            },
            UiTransform::default(),
            Pickable::IGNORE,
        ));
    }
}

/// Полоса пышных облаков поперёк карты на стыке глав (центр по высоте — y): прячет границу
/// между главой и дорисованным переходом.
pub fn spawn_seam_clouds(
    canvas: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    y: f32,
    theme: MapTheme,
) {
    let mut seed = 0xC0FF_EE00_u64 ^ (y as u64).wrapping_mul(0x9E37_79B9);
    let color = match theme {
        MapTheme::Abyss => Color::srgb(0.34, 0.50, 0.58),
        MapTheme::Sky | MapTheme::City => Color::WHITE,
    };
    // Сзади — широкие гряды (cloud_4) встык через весь экран, спереди — пышные облака со сдвигом.
    // (картинка, ширина к высоте, ширина, сколько, сдвиг по высоте)
    let rows = [
        ("map/cloud_4.png", 949.0 / 221.0, 470.0, 3, -14.0),
        ("map/cloud_1.png", 344.0 / 216.0, 230.0, SEAM_CLOUDS, 16.0),
    ];
    for (image, aspect, width, count, dy) in rows {
        for i in 0..count {
            let w = width * range(&mut seed, 0.9, 1.1);
            let h = w / aspect;
            let step = (crate::WIDTH + 160.0) / (count - 1) as f32;
            let x = i as f32 * step - 80.0 - w / 2.0 + range(&mut seed, -20.0, 20.0);
            canvas.spawn((
                Sky::Sway {
                    phase: rand01(&mut seed) * TAU,
                    amp: range(&mut seed, 6.0, 12.0),
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(x),
                    top: px(y + dy - h * 0.6 + range(&mut seed, -8.0, 8.0)),
                    width: px(w),
                    height: px(h),
                    ..default()
                },
                ImageNode {
                    color,
                    flip_x: i % 2 == 1,
                    ..ImageNode::new(assets.load(image))
                },
                UiTransform::default(),
                Pickable::IGNORE,
            ));
        }
    }
}

const SEAM_CLOUDS: usize = 4;

/// Мягкий маяк-сияние под следующим открытым этапом (центр в x, y).
pub fn spawn_beacon(
    ch: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    x: f32,
    y: f32,
    size: f32,
) {
    ch.spawn((
        Sky::Beacon,
        Node {
            position_type: PositionType::Absolute,
            left: px(x - size / 2.0),
            top: px(y - size / 2.0),
            width: px(size),
            height: px(size),
            ..default()
        },
        ImageNode {
            color: Color::srgba(1.0, 0.85, 0.35, 0.45),
            ..ImageNode::new(assets.load("fx/glow.png"))
        },
        UiTransform::default(),
        Pickable::IGNORE,
    ));
}

/// «Ласточка» покачивается у следующего этапа (центр в x, y). Рисунок носом влево; `flip` —
/// носом вправо.
pub fn spawn_ship(ch: &mut ChildSpawnerCommands, assets: &AssetServer, x: f32, y: f32, flip: bool) {
    let (w, h) = (SHIP_H * SHIP_ASPECT, SHIP_H);
    ch.spawn((
        Sky::Ship { phase: 0.4 },
        Node {
            position_type: PositionType::Absolute,
            left: px((x - w / 2.0).clamp(4.0, crate::WIDTH - w - 4.0)),
            top: px(y - h / 2.0),
            width: px(w),
            height: px(h),
            ..default()
        },
        ImageNode {
            flip_x: flip,
            ..ImageNode::new(assets.load("map/ship.png"))
        },
        UiTransform::default(),
        Pickable::IGNORE,
    ));
}

/// Высота «Ласточки» на карте и ширина к высоте у map/ship.png.
const SHIP_H: f32 = 118.0;
const SHIP_ASPECT: f32 = 296.0 / 360.0;

pub fn animate(time: Res<Time>, mut sky: Query<(&mut Sky, &mut UiTransform, &mut ImageNode)>) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for (mut kind, mut tf, mut img) in &mut sky {
        match &mut *kind {
            Sky::Cloud {
                speed,
                phase,
                width,
                bob_amp,
            } => {
                let path = crate::WIDTH + *width;
                let x = if *speed >= 0.0 {
                    -*width + (*phase * path + t * *speed).rem_euclid(path)
                } else {
                    crate::WIDTH - (*phase * path + t * (-*speed)).rem_euclid(path)
                };
                let dy = (t * 0.45 + *phase * TAU).sin() * *bob_amp;
                tf.translation = Val2::px(x, dy);
            }
            Sky::Bird {
                offset,
                speed,
                phase,
                period,
            } => {
                let cycle = (t + *phase * 0.15).rem_euclid(*period);
                let x = if *speed >= 0.0 {
                    -40.0 + cycle * *speed
                } else {
                    crate::WIDTH + 40.0 + cycle * *speed
                };
                let drift = (t * 0.8 + *phase).sin() * 9.0;
                let flap = (t * 7.5 + *phase).sin();
                tf.translation = Val2::px(x + offset.x, offset.y + drift);
                tf.scale = Vec2::new(1.0, (0.32 + 0.68 * flap.abs()) * flap.signum());
            }
            Sky::Wind {
                speed,
                phase,
                width,
            } => {
                let path = crate::WIDTH + *width + 260.0;
                let x = -*width - 130.0 + (*phase * path + t * *speed).rem_euclid(path);
                tf.translation = Val2::px(x, 0.0);
            }
            Sky::Mote {
                drift_y,
                alpha,
                phase,
                tint,
            } => {
                let dy = -((t * *drift_y + *phase * 10.0).rem_euclid(56.0));
                let dx = (t * 0.9 + *phase).sin() * 7.0;
                tf.translation = Val2::px(dx, dy);
                let twinkle = 0.35 + 0.65 * (0.5 + 0.5 * (t * 2.1 + *phase).sin());
                img.color = Color::srgba(tint[0], tint[1], tint[2], *alpha * twinkle);
            }
            Sky::Vortex { speed } => {
                tf.rotation = Rot2::radians(-t * *speed * TAU);
                tf.scale = Vec2::splat(0.96 + 0.05 * (t * 1.4).sin());
            }
            Sky::Lightning {
                wait,
                t: flash,
                seed,
            } => {
                if *flash < 0.0 {
                    *wait -= dt;
                    if *wait <= 0.0 {
                        *flash = 0.0;
                        *wait = range(seed, 2.2, 5.2);
                    }
                } else {
                    *flash += dt;
                    let k = match *flash {
                        x if x < 0.06 => 1.0,
                        x if x < 0.13 => 0.2,
                        x if x < 0.22 => 0.85,
                        x if x < 0.55 => 0.85 * (1.0 - (x - 0.22) / 0.33),
                        _ => {
                            *flash = -1.0;
                            0.0
                        }
                    };
                    img.color = Color::srgba(0.75, 0.88, 1.0, 0.65 * k);
                }
            }
            Sky::Ship { phase } => {
                let bob = (t * 1.9 + *phase).sin() * 4.5;
                tf.translation = Val2::px(0.0, bob);
                tf.rotation = Rot2::radians((t * 1.3 + *phase).cos() * 0.05);
            }
            Sky::Sway { phase, amp } => {
                let x = (t * 0.18 + *phase).sin() * *amp;
                let y = (t * 0.35 + *phase * 1.7).sin() * 3.0;
                tf.translation = Val2::px(x, y);
            }
            Sky::Beacon => {
                let wave = 0.5 + 0.5 * (t * 2.4).sin();
                tf.scale = Vec2::splat(0.92 + 0.24 * wave);
                img.color = Color::srgba(1.0, 0.85, 0.35, 0.28 + 0.34 * wave);
            }
        }
    }
}
