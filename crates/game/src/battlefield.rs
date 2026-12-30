//! Поле боя в мире: палубы, модели бойцов на слотах и их анимации.
//!
//! Модель — анимированный спрайт-лист (`data/animated.json`: 3D-модель Meshy, отрендеренная в 2D,
//! `tools/meshy/`) или, если листа нет, силуэт-заглушка из простых фигур. И то и другое висит на
//! «риге»: рывки, отбросы и падение двигают риг, а кадры листа показывают движение тела. Раскладка слотов — в `data/battlefield.json`
//! (сейчас «диагональ» и «боковая полоса», в тестовой сцене переключаются клавишей V).

use std::collections::HashMap;
use std::f32::consts::PI;

use battle_core::{ENERGY_MAX, Side, UnitId};
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::sprite::{Anchor, Text2dShadow};
use serde::Deserialize;

use crate::battle_screen::BattleScreen;
use crate::battle_screen::FightKind;
use crate::view::{Fonts, element_color};

const ALLY_DECK: Color = Color::srgb(0.47, 0.32, 0.19);
const ENEMY_DECK: Color = Color::srgb(0.36, 0.22, 0.20);
const RAIL: Color = Color::srgb(0.30, 0.19, 0.11);
/// Непрозрачные: полупрозрачные меши рисуются после непрозрачных и легли бы поверх палуб.
const SHADOW: Color = Color::srgba(0.05, 0.03, 0.02, 0.22);
const SHADOW_CORE: Color = Color::srgba(0.05, 0.03, 0.02, 0.3);
const SKIN: Color = Color::srgb(0.98, 0.85, 0.72);
const LEGS: Color = Color::srgb(0.20, 0.22, 0.30);
const WEAPON: Color = Color::srgb(0.75, 0.78, 0.82);
const ENEMY_TINT: Color = Color::srgb(0.55, 0.20, 0.22);
const HP_ALLY: Color = Color::srgb(0.38, 0.88, 0.45);
/// Щит на полоске здоровья — серая сталь.
const SHIELD: Color = Color::srgb(0.72, 0.75, 0.80);
const HP_ENEMY: Color = Color::srgb(0.95, 0.30, 0.28);
const ENERGY: Color = Color::srgb(0.35, 0.65, 1.0);
const GOLD: Color = Color::srgb(1.0, 0.85, 0.35);
const BAR_WIDTH: f32 = 66.0;
/// Слои по глубине: фон, затемнение, модели (чем ниже на экране, тем ближе), цифры.
const Z_BACKGROUND: f32 = 0.0;
const Z_DECK: f32 = 1.0;
pub const Z_DIM: f32 = 2.0;
const Z_MODELS: f32 = 10.0;
pub const Z_FLOATING: f32 = 50.0;

#[derive(Clone, Debug, Deserialize)]
pub struct Deck {
    pub center: [f32; 2],
    pub size: [f32; 2],
    pub angle: f32,
    pub ally: bool,
    /// Непрозрачность плашки: 0 — не рисовать (герои стоят на палубе с фона).
    #[serde(default = "opaque")]
    pub alpha: f32,
}

fn opaque() -> f32 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
pub struct Layout {
    /// Название для строки тестовой сцены.
    #[cfg_attr(not(feature = "dev"), allow(dead_code))]
    pub name: String,
    pub model_height: f32,
    pub ally_slots: Vec<[f32; 2]>,
    /// Места отряда в других построениях: ключ — сколько героев во фронте ("1", "3").
    #[serde(default)]
    pub ally_shapes: HashMap<String, Vec<[f32; 2]>>,
    pub enemy_slots: Vec<[f32; 2]>,
    pub decks: Vec<Deck>,
    /// Перспектива общего пола: дальше от камеры (выше) — мельче.
    #[serde(default)]
    pub depth: Option<Depth>,
}

/// Масштаб бойца по высоте на экране: на `far_y` — `far`, на `near_y` — `near`, между — плавно.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Depth {
    pub far_y: f32,
    pub far: f32,
    pub near_y: f32,
    pub near: f32,
}

impl Depth {
    pub fn at(&self, y: f32) -> f32 {
        let t = ((y - self.near_y) / (self.far_y - self.near_y)).clamp(0.0, 1.0);
        self.near + (self.far - self.near) * t
    }
}

/// Раскладки поля боя из `data/battlefield.json`.
#[derive(Clone, Debug, Deserialize)]
pub struct FieldConfig {
    /// Фон боя во весь экран (путь в assets/).
    pub background: String,
    /// Свой фон у этапа (id этапа → путь в assets/): палуба врага или грозовое небо. С ним
    /// плашки палуб не рисуются — бойцы стоят на нарисованном.
    #[serde(default)]
    pub stage_backgrounds: HashMap<String, StageBackground>,
    /// Фон для боёв вне карты (конвой, Бездна, Арена…): вид боя → id этапа, чей фон взять.
    #[serde(default)]
    pub fight_backgrounds: HashMap<String, String>,
    pub default: String,
    /// Во сколько раз крупнее модель (боссы).
    pub unit_scale: HashMap<String, f32>,
    pub layouts: HashMap<String, Layout>,
    /// Спрайт-листы бойцов из `data/animated.json`; у кого нет — заглушка.
    #[serde(skip)]
    pub animated: HashMap<String, AnimatedArt>,
    /// Мягкие области рисунков из `data/softbody.json` (боец → поза → области).
    #[serde(skip)]
    pub soft: crate::softbody::SoftData,
    /// Эффекты умений из `data/spells.json`.
    #[serde(skip, default = "crate::spells::Spells::bundled")]
    pub spells: crate::spells::Spells,
    /// Дальнобойные бойцы и чем они стреляют; остальные бьют вблизи (рывок к цели).
    #[serde(default)]
    pub ranged: HashMap<String, Shot>,
    /// Летающие: парят над местом, кренятся и машут крыльями.
    #[serde(default)]
    pub hover: Vec<String>,
}

/// Снаряд дальнобойного бойца.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shot {
    /// Пуля: короткая яркая черта и вспышка у ствола.
    Bullet,
    /// Склянка: летит дугой, крутится.
    Flask,
    /// Порыв ветра.
    Wind,
    /// Разряд молнии.
    Spark,
}

/// Фон этапа и, если на нём своя поверхность для врагов, их места и масштаб.
#[derive(Clone, Debug, Deserialize)]
pub struct StageBackground {
    /// Тот же фон, что у этого этапа (вся сцена целиком); остальные поля тогда не нужны.
    #[serde(default)]
    pub same_as: Option<String>,
    #[serde(default)]
    pub image: String,
    /// Места врагов на нарисованной палубе (как `enemy_slots` раскладки); нет — из раскладки.
    #[serde(default)]
    pub enemy_slots: Option<Vec<[f32; 2]>>,
    /// Враги дальше от камеры — мельче.
    #[serde(default)]
    pub enemy_scale: Option<f32>,
    /// Раскладка под этот фон (например, «абордаж» — все на одной палубе); нет — общая.
    #[serde(default)]
    pub layout: Option<String>,
    /// Живой фон: слои с качкой, облака, лучи, ветер, птицы (`scenery.rs`).
    #[serde(default, flatten)]
    pub scenery: crate::scenery::Scenery,
}

/// Спрайт-лист бойца: строка — клип, столбец — кадр; боец смотрит вправо.
#[derive(Clone, Debug, Deserialize)]
pub struct AnimatedArt {
    /// Путь внутри `assets/`.
    pub sheet: String,
    /// Размер кадра в пикселях листа — для пропорций.
    pub frame: [f32; 2],
    pub columns: u32,
    pub rows: u32,
    /// Высота кадра в долях высоты модели.
    pub height: f32,
    /// Где в кадре ноги и макушка (доли высоты кадра снизу).
    pub foot: f32,
    pub top: f32,
    /// Центр тела (доля ширины кадра) и макушка (доля высоты снизу) в стойке: туда — полоски.
    #[serde(default)]
    pub body: Option<[f32; 2]>,
    /// Клипы, нарисованные лицом влево: их отражаем, чтобы боец смотрел на противника.
    #[serde(default)]
    pub faces_left: Vec<String>,
    pub clips: HashMap<String, SheetClip>,
    /// Оттенок поверх листа (новые враги на рисунке прежних, пока нет своего арта).
    #[serde(default)]
    pub tint: Option<[f32; 3]>,
}

/// Толчок рига назад в начале нарисованного поражения (с).
const DEATH_PUSH_TIME: f32 = 0.25;

#[derive(Clone, Debug, Deserialize)]
pub struct SheetClip {
    pub row: u32,
    pub frames: u32,
    /// Только у зацикленных (ожидание, победа); остальные растягиваются на время клипа рига.
    #[serde(default)]
    pub fps: Option<f32>,
    /// Играть туда и обратно: отрезок длинного клипа зацикливается без шва.
    #[serde(default)]
    pub pingpong: bool,
    /// Порядок показа кадров (повтор — задержка кадра); пусто — подряд.
    #[serde(default)]
    pub seq: Vec<u32>,
    /// Своя длительность (с): кадры идут столько, сколько нужно рисунку, а не короткий рывок
    /// рига (попадание из видео — отшатнулся и выпрямился); в стойку — после последнего кадра.
    #[serde(default)]
    pub seconds: Option<f32>,
    /// Свой лист клипа (много кадров — плавно): путь в `assets/` и его сетка; нет — общий лист.
    #[serde(default)]
    pub sheet: Option<String>,
    #[serde(default)]
    pub columns: Option<u32>,
    #[serde(default)]
    pub rows: Option<u32>,
}

impl AnimatedArt {
    /// Клип листа для клипа рига: ульта и умение — `skill`, если он есть.
    /// -1 — клип нарисован лицом влево и отражается; 1 — как есть.
    fn mirror(&self, clip: Clip) -> f32 {
        if self.faces_left.iter().any(|c| c == self.clip_name(clip)) { -1.0 } else { 1.0 }
    }

    fn clip(&self, clip: Clip) -> Option<&SheetClip> {
        self.clips.get(self.clip_name(clip))
    }

    /// Нарисовано ли у бойца это движение.
    pub fn has(&self, act: Act) -> bool {
        self.clips.contains_key(act.name())
    }

    /// Имя клипа листа (позы) для клипа рига; нет такого — `idle`.
    pub fn clip_name(&self, clip: Clip) -> &str {
        let name = match clip {
            Clip::Idle => "idle",
            // Ульта — своя поза, иначе поза умения; умение — своя поза, иначе атака.
            Clip::Attack { big: true, .. } if self.clips.contains_key("ult") => "ult",
            Clip::Attack { big: true, .. } | Clip::Attack { skill: true, .. }
                if self.clips.contains_key("skill") =>
            {
                "skill"
            }
            Clip::Attack { .. } => "attack",
            Clip::Hit { .. } => "hit",
            Clip::Death => "death",
            Clip::Victory => "victory",
            Clip::Act(act) => act.name(),
            Clip::Wounded => "wounded",
        };
        if self.clips.contains_key(name) {
            name
        } else {
            "idle"
        }
    }

    /// Лист, в котором лежит клип: свой или общий.
    pub fn sheet_of<'a>(&'a self, clip: &'a SheetClip) -> &'a str {
        clip.sheet.as_deref().unwrap_or(&self.sheet)
    }

    /// Все листы бойца: общий и свои у клипов (грузим сразу, чтобы смена клипа не мигала).
    fn sheets(&self) -> Vec<String> {
        let mut all = vec![self.sheet.clone()];
        for clip in self.clips.values() {
            if let Some(sheet) = &clip.sheet
                && !all.contains(sheet)
            {
                all.push(sheet.clone());
            }
        }
        all
    }

    /// Сдвиг UV на кадр `frame` клипа (длинный клип продолжается на следующих строках листа).
    fn uv(&self, clip: &SheetClip, frame: u32) -> Affine2 {
        let columns = clip.columns.unwrap_or(self.columns).max(1);
        let rows = clip.rows.unwrap_or(self.rows).max(1);
        let size = Vec2::new(1.0 / columns as f32, 1.0 / rows as f32);
        let cell = Vec2::new(
            (frame % columns) as f32,
            (clip.row + frame / columns) as f32,
        );
        Affine2::from_scale_angle_translation(size, 0.0, size * cell)
    }
}

impl FieldConfig {
    pub fn bundled() -> Self {
        let mut config: Self = serde_json::from_str(include_str!("../../../data/battlefield.json"))
            .expect("data/battlefield.json корректен");
        config.animated = serde_json::from_str(include_str!("../../../data/animated.json"))
            .expect("data/animated.json корректен");
        config.soft = crate::softbody::bundled();
        config.spells = crate::spells::Spells::bundled();
        config
    }

    /// Имена раскладок в постоянном порядке, чтобы V переключала их по кругу.
    #[cfg_attr(not(feature = "dev"), allow(dead_code))]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.layouts.keys().cloned().collect();
        names.sort();
        names
    }
}

#[derive(Component)]
pub struct FieldRoot;

#[derive(Component)]
pub struct SkyDim;


/// Корень модели бойца: стоит на слоте, по нему считаются позиции для рывков и цифр.
#[derive(Component)]
pub struct UnitModel {
    pub id: UnitId,
    /// Где боец стоит сейчас: свой слот или место у того, кого держит.
    pub home: Vec2,
    /// Слот бойца на поле.
    pub slot: Vec2,
    pub height: f32,
    /// Рост нарисованной фигуры до макушки (px): по нему — эффекты и цифры над бойцом.
    pub body_h: f32,
    /// 1 — смотрит вправо, -1 — влево.
    pub facing: f32,
    /// Летает: парит над местом.
    pub hover: bool,
    /// Чем стреляет дальнобойный боец; `None` — ближний бой.
    pub shot: Option<Shot>,
    /// Насколько риг ушёл от дома в своей постановке (мельница Яроша): цифры и вспышки на
    /// бойце показываются там, где он сейчас.
    pub away: Vec2,
}

/// То, что двигают анимации: силуэт сейчас, спрайт или скелет потом.
#[derive(Component)]
pub struct Rig;

/// Материалы частей модели: для вспышки при ударе и угасания при смерти.
#[derive(Component)]
pub struct ModelParts {
    /// Материал, исходный цвет и есть ли текстура (её не осветлить смешиванием с белым).
    parts: Vec<(Handle<ColorMaterial>, Color, bool)>,
}

/// Модель со спрайт-листом: материал, у которого меняется кадр.
#[derive(Component)]
pub struct Flipbook {
    material: Handle<ColorMaterial>,
    pub art: AnimatedArt,
    /// Загруженные листы (общий и клипов) по пути.
    sheets: HashMap<String, Handle<Image>>,
}

impl Flipbook {
    /// Поставить кадр клипа листа `name` на доле `k` (0..1) — для своих постановок (вальс Рэна).
    /// Возвращает отражение клипа (-1 — нарисован лицом влево), сдвиг UV кадра и лист.
    pub fn show(
        &self,
        materials: &mut Assets<ColorMaterial>,
        name: &str,
        k: f32,
    ) -> Option<(f32, Affine2, Handle<Image>)> {
        let sheet = self.art.clips.get(name)?;
        let n = if sheet.seq.is_empty() {
            sheet.frames.max(1)
        } else {
            sheet.seq.len() as u32
        };
        let step = ((k.clamp(0.0, 1.0) * n as f32) as u32).min(n - 1);
        let frame = sheet.seq.get(step as usize).copied().unwrap_or(step);
        let uv = self.art.uv(sheet, frame);
        let texture = self.sheets.get(self.art.sheet_of(sheet))?.clone();
        if let Some(mut material) = materials.get_mut(&self.material) {
            material.uv_transform = uv;
            if material.texture.as_ref() != Some(&texture) {
                material.texture = Some(texture.clone());
            }
        }
        let mirror = if self.art.faces_left.iter().any(|c| c == name) { -1.0 } else { 1.0 };
        Some((mirror, uv, texture))
    }
}

#[derive(Component)]
pub struct Ring(pub UnitId);

#[derive(Component)]
pub struct Overhead(pub UnitId);

#[derive(Component)]
pub struct HpBar(pub UnitId);

/// Цепи на бойце, пока держится щит: два кольца вокруг тела (задняя половина — за ним).
#[derive(Component)]
pub struct ShieldChain {
    id: UnitId,
    /// 0 — нет, 1 — обмотан; щит сбит — кольца разлетаются (растут) и пропадают.
    shown: f32,
    broken: bool,
}

/// Кольца цепи: высота центра (доля роста от ног) и наклон (рад); ширина (доли роста), скорость
/// появления.
const CHAIN_RINGS: [(f32, f32); 2] = [(0.52, 0.45), (0.64, -0.45)];
const CHAIN_WIDTH: f32 = 0.5;
const CHAIN_SPEED: f32 = 5.0;

fn shield_chains(commands: &mut Commands, assets: &AssetServer, id: UnitId, art: &AnimatedArt, size: Vec2) -> Entity {
    let [cx, _] = art.body.unwrap_or([0.5, art.top]);
    let stature = (art.top - art.foot) * size.y;
    let width = stature * CHAIN_WIDTH;
    // Картинки — половины одного кольца 1488×874: задняя сверху, передняя снизу.
    let half = Vec2::new(width, width * 437.0 / 1488.0);
    let mut parts = Vec::new();
    for (up, tilt) in CHAIN_RINGS {
        // Кольцо наклонено — цепь идёт наискось, как перевязь; два кольца — крест-накрест.
        let halves: Vec<Entity> = [("fx/vfx/chain_back.png", half.y * 0.5, -0.01), ("fx/vfx/chain_front.png", -half.y * 0.5, 0.01)]
            .into_iter()
            .map(|(image, dy, z)| {
                commands
                    .spawn((
                        Sprite {
                            image: assets.load(image),
                            custom_size: Some(half),
                            ..default()
                        },
                        Transform::from_xyz(0.0, dy, z),
                    ))
                    .id()
            })
            .collect();
        parts.push(
            commands
                .spawn((
                    Transform::from_xyz(0.0, stature * up, 0.0).with_rotation(Quat::from_rotation_z(tilt)),
                    Visibility::default(),
                ))
                .add_children(&halves)
                .id(),
        );
    }
    commands
        .spawn((
            ShieldChain { id, shown: 0.0, broken: false },
            Transform::from_xyz((cx - 0.5) * size.x, 0.0, 0.0),
            Visibility::Hidden,
        ))
        .add_children(&parts)
        .id()
}

/// Стальной купол вокруг бойца, пока держится щит.
#[derive(Component)]
pub struct ShieldDome {
    id: UnitId,
    /// 0 — нет, 1 — стоит; щит сбит — купол раздаётся и тает.
    shown: f32,
}

/// Высота купола в ростах бойца и его непрозрачность.
const DOME_HEIGHT: f32 = 1.24;
const DOME_ALPHA: f32 = 0.7;

fn shield_dome(commands: &mut Commands, assets: &AssetServer, id: UnitId, art: &AnimatedArt, size: Vec2) -> Entity {
    let [cx, _] = art.body.unwrap_or([0.5, art.top]);
    let stature = (art.top - art.foot) * size.y;
    commands
        .spawn((
            ShieldDome { id, shown: 0.0 },
            Sprite {
                image: assets.load("fx/vfx/shell.png"),
                custom_size: Some(Vec2::new(0.86, 1.0) * stature * DOME_HEIGHT),
                ..default()
            },
            Transform::from_xyz((cx - 0.5) * size.x, stature * 0.5, 0.02),
            Visibility::Hidden,
        ))
        .id()
}

/// Купол вспыхивает вместе со щитом, чуть дышит, со сбитым щитом лопается.
pub fn animate_shield_domes(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut domes: Query<(&mut ShieldDome, &mut Transform, &mut Sprite, &mut Visibility)>,
) {
    for (mut dome, mut tf, mut sprite, mut vis) in &mut domes {
        let on = screen.shown_shield.get(dome.id.0).is_some_and(|s| *s > 0)
            && screen.shown_hp.get(dome.id.0).is_some_and(|h| *h > 0);
        let step = time.delta_secs() * CHAIN_SPEED;
        dome.shown = (dome.shown + if on { step } else { -step }).clamp(0.0, 1.0);
        let k = dome.shown;
        let breath = 0.12 * (time.elapsed_secs() * 2.4).sin();
        let scale = if on { 0.8 + 0.2 * k + 0.08 * (PI * k).sin() } else { 1.0 + 0.35 * (1.0 - k) };
        tf.scale = Vec3::new(scale, scale, 1.0);
        sprite.color = Color::srgba(1.0, 1.0, 1.0, k * (DOME_ALPHA + breath));
        *vis = if k > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Цепи щита: появляются, когда боец получил щит, разлетаются, когда щит сбит.
pub fn animate_shield_chains(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    models: Query<(&UnitModel, &ModelAnim)>,
    mut chains: Query<(&mut ShieldChain, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    for (mut chain, mut tf, mut vis) in &mut chains {
        let on = screen.shown_shield.get(chain.id.0).is_some_and(|s| *s > 0)
            && screen.shown_hp.get(chain.id.0).is_some_and(|h| *h > 0);
        if on {
            chain.broken = false;
            // У кого купол, цепь в клипе ульты уже нарисована на теле — своя ждёт конца клипа.
            let id = &screen.battle.unit(chain.id).def.id;
            let drawn = screen.field.spells.get(id, battle_core::AbilityKind::Ultimate).is_some_and(|s| s.dome);
            if drawn
                && models
                    .iter()
                    .any(|(m, a)| m.id == chain.id && matches!(a.clip, Clip::Attack { big: true, .. }))
            {
                chain.shown = 1.0;
                *vis = Visibility::Hidden;
                continue;
            }
            chain.shown = (chain.shown + dt * CHAIN_SPEED).min(1.0);
            // Цепь стягивается: из широкой петли — по телу, с лёгким пружинящим довесом.
            let k = chain.shown;
            let s = 1.0 + 0.4 * (1.0 - k) * (1.0 - k) - 0.06 * (PI * k).sin();
            tf.scale = Vec3::new(s, s.sqrt(), 1.0);
            *vis = Visibility::Inherited;
        } else if chain.shown > 0.0 {
            chain.broken = true;
            chain.shown = (chain.shown - dt * CHAIN_SPEED * 0.8).max(0.0);
            // Сбит: кольца рвутся наружу.
            let s = 1.0 + 0.6 * (1.0 - chain.shown);
            tf.scale = Vec3::new(s, s, 1.0);
            *vis = if chain.shown > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
}

/// Серый щит на полоске здоровья: продолжает заливку здоровья вправо (`left` — левый край полоски).
#[derive(Component)]
pub struct ShieldBar {
    id: UnitId,
    left: f32,
}

/// Светлый «след урона» за полоской здоровья: догоняет её с задержкой.
#[derive(Component)]
pub struct HpTrail {
    id: UnitId,
    shown: f32,
    hold: f32,
}

#[derive(Component)]
pub struct EnergyBar(pub UnitId);

/// Число в полоске: здоровье или энергия.
#[derive(Component)]
pub enum BarText {
    Hp(UnitId),
    Energy(UnitId),
}

/// Текущий клип анимации модели. Ожидание (дыхание) идёт всегда, клипы — поверх.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clip {
    Idle,
    /// Рывок к точке и назад; `big` — ульта с приседом, `skill` — умение (своя поза листа).
    Attack {
        to: Vec2,
        big: bool,
        skill: bool,
    },
    /// Отброс от удара в сторону `dir`.
    Hit {
        dir: Vec2,
    },
    Death,
    Victory,
    /// Движение целиком из листа, риг стоит: выход, блок, уклонение, жест в стойке.
    Act(Act),
    /// Стойка раненого — только поза листа, сам клип остаётся `Idle`.
    Wounded,
}

/// Нарисованные движения сверх обычных; есть не у всех бойцов (`AnimatedArt::has`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Entry,
    Guard,
    Dodge,
    Gesture,
}

impl Act {
    pub fn name(self) -> &'static str {
        match self {
            Act::Entry => "entry",
            Act::Guard => "guard",
            Act::Dodge => "dodge",
            Act::Gesture => "gesture",
        }
    }
}

/// Выход: сколько бойцы ждут друг друга (с), когда касаются палубы и с какой высоты падают (в ростах)
/// сверх нарисованного прыжка.
const ENTRY_STAGGER: f32 = 0.18;
const ENTRY_LAND: f32 = 0.42;
const ENTRY_DROP: f32 = 2.2;
/// Раненый — меньше этой доли здоровья.
const WOUNDED_BELOW: f32 = 0.3;
/// Раз во сколько секунд боец в стойке позволяет себе жест.
const GESTURE_EVERY: f32 = 14.0;

#[derive(Component)]
pub struct ModelAnim {
    pub clip: Clip,
    pub timer: Timer,
    /// Секунды с начала клипа (для клипов листа со своей длительностью).
    pub elapsed: f32,
    pub flash: f32,
    /// Хватка 0..1: держащий дотянулся до цели, схваченный поднят.
    pub grip: f32,
    /// Где стоит тот, кого боец держит или только что отпустил.
    pub grip_to: Option<Vec2>,
    /// Разбег и отскок этой атаки (клип сам бежит и прыгает, риг только ведёт его).
    pub approach: Option<crate::spells::Approach>,
    /// Замер в момент удара: сколько ещё секунд клип стоит.
    pub freeze: f32,
}

impl ModelAnim {
    pub fn play(&mut self, clip: Clip, seconds: f32) {
        if self.clip == Clip::Death {
            return;
        }
        self.clip = clip;
        self.timer = Timer::from_seconds(seconds.max(0.01), TimerMode::Once);
        self.elapsed = 0.0;
        self.approach = None;
    }
}

/// Фон этого боя: свой у этапа; конвой и блокада — на фоне первого этапа.
fn stage_background(screen: &BattleScreen) -> Option<&StageBackground> {
    let all = &screen.field.stage_backgrounds;
    let resolve = |id: &str| {
        let bg = all.get(id)?;
        bg.same_as.as_ref().map_or(Some(bg), |other| all.get(other))
    };
    let kind = match screen.custom.as_ref().map(|f| &f.kind) {
        None => return resolve(screen.stage_id()),
        Some(FightKind::Convoy) => "convoy",
        Some(FightKind::Abyss(_)) => "abyss",
        Some(FightKind::Boss | FightKind::ClanBoss) => "storm",
        Some(FightKind::Regatta(_)) => "regatta",
        Some(FightKind::Blockade(_)) => "blockade",
        Some(FightKind::Ruins(..)) => "ruins",
        Some(FightKind::Arena(_)) => "arena",
        Some(FightKind::Trial(..)) => "abyss",
        Some(FightKind::HeroTrial(_)) => "arena",
        Some(FightKind::Drift(..)) => "ruins",
        Some(FightKind::Puzzle(_)) => "arena",
        Some(FightKind::HardRoute(_)) => "storm",
        Some(FightKind::FleetRaid(..)) => "blockade",
        Some(FightKind::Treasure) => "convoy",
    };
    resolve(screen.field.fight_backgrounds.get(kind)?)
}

/// Раскладка боя: своя у фона этапа (абордаж), иначе выбранная.
pub fn current_layout(screen: &BattleScreen) -> &Layout {
    stage_background(screen)
        .and_then(|b| b.layout.as_ref())
        .and_then(|name| screen.field.layouts.get(name))
        .unwrap_or(&screen.field.layouts[&screen.layout])
}

/// Собрать поле боя: фон, палубы, модели на слотах.
pub fn spawn_field(
    commands: &mut Commands,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    screen: &BattleScreen,
    fonts: &Fonts,
) {
    let layout = current_layout(screen);
    let root = commands
        .spawn((FieldRoot, Transform::default(), Visibility::default()))
        .id();

    let child = |commands: &mut Commands,
                 bundle: (Mesh2d, MeshMaterial2d<ColorMaterial>, Transform)| {
        let id = commands.spawn(bundle).id();
        commands.entity(root).add_child(id);
    };

    // Фон: палуба «Ласточки» над морем облаков или свой фон этапа, во весь экран.
    // Абордаж конвоя и блокада — у имперского корабля (фон 1-1); Бездна и ивенты — своя палуба.
    let stage_background = stage_background(screen);
    let background = commands
        .spawn((
            Sprite {
                image: assets.load(
                    stage_background
                        .map_or(&screen.field.background, |b| &b.image)
                        .clone(),
                ),
                custom_size: Some(Vec2::new(crate::WIDTH, crate::HEIGHT)),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, Z_BACKGROUND),
        ))
        .id();
    commands.entity(root).add_child(background);
    if let Some(bg) = stage_background {
        crate::scenery::spawn(commands, assets, root, &bg.scenery);
    }
    // Палубы кораблей с бортом.
    for deck in &layout.decks {
        let angle = deck.angle.to_radians();
        let [w, h] = deck.size;
        if deck.alpha <= 0.0 || stage_background.is_some() {
            continue;
        }
        let color = if deck.ally { ALLY_DECK } else { ENEMY_DECK }.with_alpha(deck.alpha);
        let at = Vec3::new(deck.center[0], deck.center[1], Z_DECK);
        child(
            commands,
            (
                Mesh2d(meshes.add(Rectangle::new(w, h))),
                MeshMaterial2d(materials.add(color)),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_z(angle)),
            ),
        );
        let rail = Quat::from_rotation_z(angle) * Vec3::new(0.0, h / 2.0, 0.01);
        child(
            commands,
            (
                Mesh2d(meshes.add(Rectangle::new(w, 8.0))),
                MeshMaterial2d(materials.add(RAIL.with_alpha(deck.alpha))),
                Transform::from_translation(at + rail).with_rotation(Quat::from_rotation_z(angle)),
            ),
        );
    }
    // Затемнение неба на ульте: над палубами, под моделями.
    let dim = commands
        .spawn((
            SkyDim,
            Sprite {
                color: Color::NONE,
                custom_size: Some(Vec2::new(2000.0, 2000.0)),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, Z_DIM),
        ))
        .id();
    commands.entity(root).add_child(dim);

    let (mut ally_i, mut enemy_i) = (0, 0);
    for unit in screen.battle.units() {
        let enemy_slots = stage_background
            .and_then(|b| b.enemy_slots.as_ref())
            .unwrap_or(&layout.enemy_slots);
        let (slots, i) = match unit.side {
            Side::Ally => (layout.ally_shapes.get(&screen.battle.front().to_string()).unwrap_or(&layout.ally_slots), &mut ally_i),
            Side::Enemy => (enemy_slots, &mut enemy_i),
        };
        let Some(&[x, y]) = slots.get(*i) else {
            continue;
        };
        *i += 1;
        let scale = screen
            .field
            .unit_scale
            .get(&unit.def.id)
            .copied()
            .unwrap_or(1.0)
            * match unit.side {
                Side::Enemy => stage_background.and_then(|b| b.enemy_scale).unwrap_or(1.0),
                Side::Ally => 1.0,
            }
            * layout.depth.map_or(1.0, |d| d.at(y));
        let model = spawn_model(
            commands,
            assets,
            meshes,
            materials,
            fonts,
            screen,
            unit.id,
            Vec2::new(x, y),
            layout.model_height * scale,
        );
        commands.entity(root).add_child(model);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_model(
    commands: &mut Commands,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    fonts: &Fonts,
    screen: &BattleScreen,
    id: UnitId,
    home: Vec2,
    h: f32,
) -> Entity {
    let unit = screen.battle.unit(id);
    let ally = unit.side == Side::Ally;
    let facing = if ally { 1.0 } else { -1.0 };
    let element = element_color(unit.def.element);
    // Враги в тёмной «форме», чтобы стороны различались и на заглушках.
    let body_color = if ally {
        element
    } else {
        element.mix(&ENEMY_TINT, 0.45)
    };

    let mut parts = Vec::new();
    let mut mat = |materials: &mut Assets<ColorMaterial>, color: Color| {
        let handle = materials.add(color);
        parts.push((handle.clone(), color, false));
        MeshMaterial2d(handle)
    };

    let shape = |commands: &mut Commands,
                 mesh: Mesh2d,
                 material: MeshMaterial2d<ColorMaterial>,
                 at: Vec3| {
        commands
            .spawn((mesh, material, Transform::from_translation(at)))
            .id()
    };

    // Тень: мягкий широкий край и плотная середина — боец стоит на полу, а не наклеен.
    let shadow = shape(
        commands,
        Mesh2d(meshes.add(Ellipse::new(h * 0.36, h * 0.1))),
        MeshMaterial2d(materials.add(SHADOW)),
        Vec3::new(0.0, 0.0, 0.0),
    );
    let core = shape(
        commands,
        Mesh2d(meshes.add(Ellipse::new(h * 0.22, h * 0.055))),
        MeshMaterial2d(materials.add(SHADOW_CORE)),
        Vec3::new(0.0, 0.0, 0.005),
    );
    commands.entity(shadow).add_child(core);
    let ring_mat = materials.add(Color::NONE);
    let ring = commands
        .spawn((
            Ring(id),
            Mesh2d(meshes.add(Ellipse::new(h * 0.4, h * 0.11))),
            MeshMaterial2d(ring_mat),
            Transform::from_xyz(0.0, 0.0, 0.01),
        ))
        .id();

    // Риг: ноги, корпус, голова, оружие (показывает, куда смотрит боец) и буква имени.
    let legs = shape(
        commands,
        Mesh2d(meshes.add(Rectangle::new(h * 0.22, h * 0.32))),
        mat(materials, LEGS),
        Vec3::new(0.0, h * 0.16, 0.0),
    );
    let weapon = commands
        .spawn((
            Mesh2d(meshes.add(Rectangle::new(h * 0.45, h * 0.06))),
            mat(materials, WEAPON),
            Transform::from_xyz(h * 0.28, h * 0.5, 0.01).with_rotation(Quat::from_rotation_z(0.35)),
        ))
        .id();
    let body = shape(
        commands,
        Mesh2d(meshes.add(Capsule2d::new(h * 0.17, h * 0.26))),
        mat(materials, body_color),
        Vec3::new(0.0, h * 0.5, 0.02),
    );
    let head = shape(
        commands,
        Mesh2d(meshes.add(Circle::new(h * 0.13))),
        mat(materials, SKIN),
        Vec3::new(h * 0.03, h * 0.8, 0.03),
    );
    let initial: String = unit.def.name.chars().take(1).collect();
    let letter = commands
        .spawn((
            Text2d::new(initial),
            fonts.text(true, h * 0.2),
            TextColor(Color::srgba(0.05, 0.07, 0.12, 0.85)),
            // Риг отражается для врагов; букву отражаем обратно, чтобы читалась.
            Transform::from_xyz(0.0, h * 0.5, 0.04).with_scale(Vec3::new(facing, 1.0, 1.0)),
        ))
        .id();
    let art = screen.field.animated.get(&unit.def.id).cloned();
    let mut flipbook = None;
    let mut soft = None;
    let rig_children = if let Some(art) = &art {
        // Спрайт-лист вместо заглушки: ноги кадра — на слоте.
        for part in [legs, weapon, body, head, letter] {
            commands.entity(part).despawn();
        }
        parts.clear();
        let size = Vec2::new(art.frame[0] / art.frame[1], 1.0) * art.height * h;
        let sheets: HashMap<String, Handle<Image>> = art
            .sheets()
            .into_iter()
            .map(|path| (path.clone(), assets.load(path)))
            .collect();
        let first = art.clip(Clip::Idle);
        let material = materials.add(ColorMaterial {
            texture: first.map(|c| sheets[art.sheet_of(c)].clone()),
            uv_transform: first.map_or(Affine2::IDENTITY, |c| art.uv(c, 0)),
            ..default()
        });
        let base = art.tint.map_or(Color::WHITE, |t| Color::srgb(t[0], t[1], t[2]));
        parts.push((material.clone(), base, true));
        flipbook = Some(Flipbook {
            material: material.clone(),
            art: art.clone(),
            sheets,
        });
        // С мягкими областями — сетка (вершины пружинят), иначе — прямоугольник.
        let mesh = match screen.field.soft.get(&unit.def.id) {
            Some(poses) => {
                let (grid, base, uvs) = crate::softbody::grid_mesh(size);
                let handle = meshes.add(grid);
                soft = Some(crate::softbody::SoftBody::new(
                    handle.clone(),
                    base,
                    uvs,
                    size,
                    poses.clone(),
                ));
                handle
            }
            None => meshes.add(Rectangle::from_size(size)),
        };
        let sprite = commands
            .spawn((
                Mesh2d(mesh),
                MeshMaterial2d(material),
                Transform::from_xyz(0.0, size.y * (0.5 - art.foot), 0.0),
            ))
            .id();
        let chains = shield_chains(commands, assets, id, art, size);
        let ult = screen.field.spells.get(&unit.def.id, battle_core::AbilityKind::Ultimate);
        if ult.is_some_and(|s| s.dome) {
            vec![sprite, chains, shield_dome(commands, assets, id, art, size)]
        } else {
            vec![sprite, chains]
        }
    } else {
        vec![legs, weapon, body, head, letter]
    };
    let rig = commands
        .spawn((
            Rig,
            Transform::from_xyz(0.0, 0.0, 0.02),
            Visibility::default(),
        ))
        .add_children(&rig_children)
        .id();

    // Над головой: здоровье с числом, у героев — энергия. Не качается вместе с ригом.
    let mirror = facing * art.as_ref().map_or(1.0, |a| a.mirror(Clip::Idle));
    let (head_x, head_y) = match &art {
        Some(art) => {
            let [cx, top] = art.body.unwrap_or([0.5, art.top]);
            let size = Vec2::new(art.frame[0] / art.frame[1], 1.0) * art.height * h;
            ((cx - 0.5) * size.x * mirror, (top - art.foot) * size.y)
        }
        None => (0.0, h),
    };
    let frame = assets.load("battle/bars/frame.png");
    let fill = assets.load("battle/bars/fill.png");
    let sliced = |border: f32| {
        SpriteImageMode::Sliced(TextureSlicer { border: BorderRect::all(border), ..default() })
    };
    // Полоска: рамка, след урона (только у здоровья), заливка, число.
    let bar = |commands: &mut Commands, y: f32, height: f32, color: Color, fill_marker: Entity, text: BarText, trail: Option<UnitId>| {
        let mut ids = vec![commands
            .spawn((
                Sprite {
                    image: frame.clone(),
                    custom_size: Some(Vec2::new(BAR_WIDTH + 6.0, height + 6.0)),
                    image_mode: sliced(7.0),
                    ..default()
                },
                Transform::from_xyz(head_x, y, 0.0),
            ))
            .id()];
        let fill_sprite = |color: Color| Sprite {
            image: fill.clone(),
            color,
            custom_size: Some(Vec2::new(BAR_WIDTH, height)),
            image_mode: sliced(5.0),
            ..default()
        };
        if let Some(id) = trail {
            ids.push(
                commands
                    .spawn((
                        fill_sprite(Color::srgb(1.0, 0.93, 0.72)),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(head_x - BAR_WIDTH / 2.0, y, 0.01),
                        HpTrail { id, shown: 1.0, hold: 0.0 },
                    ))
                    .id(),
            );
        }
        commands.entity(fill_marker).insert((
            fill_sprite(color),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(head_x - BAR_WIDTH / 2.0, y, 0.02),
        ));
        ids.push(fill_marker);
        if let Some(id) = trail {
            let left = head_x - BAR_WIDTH / 2.0;
            ids.push(
                commands
                    .spawn((
                        fill_sprite(SHIELD),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(left, y, 0.025),
                        Visibility::Hidden,
                        ShieldBar { id, left },
                    ))
                    .id(),
            );
        }
        ids.push(
            commands
                .spawn((
                    Text2d::new(""),
                    fonts.text(true, (height + 1.0).min(11.0)),
                    TextColor(Color::WHITE),
                    Text2dShadow { offset: Vec2::new(1.0, -1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) },
                    TextLayout::justify(Justify::Center),
                    Transform::from_xyz(head_x, y + 0.5, 0.03),
                    text,
                ))
                .id(),
        );
        ids
    };
    let top = head_y + 16.0;
    let hp_fill = commands.spawn(HpBar(id)).id();
    let mut overhead_children =
        bar(commands, top, 10.0, if ally { HP_ALLY } else { HP_ENEMY }, hp_fill, BarText::Hp(id), Some(id));
    if unit.def.ultimate.is_some() {
        let energy_fill = commands.spawn(EnergyBar(id)).id();
        overhead_children.extend(bar(commands, top - 14.0, 6.0, ENERGY, energy_fill, BarText::Energy(id), None));
    }
    // Значки статусов — над полоской здоровья (`status_icons`).
    overhead_children.push(
        commands
            .spawn((crate::status_icons::StatusRow(id), Transform::from_xyz(head_x, top + 18.0, 0.04), Visibility::default()))
            .id(),
    );
    let overhead = commands
        .spawn((
            Overhead(id),
            Transform::from_xyz(0.0, 0.0, 5.0),
            Visibility::default(),
        ))
        .add_children(&overhead_children)
        .id();

    let enters = screen.field.animated.get(&unit.def.id).is_some_and(|art| art.has(Act::Entry));
    let mut model = commands.spawn((
        UnitModel {
            id,
            home,
            slot: home,
            height: h,
            body_h: head_y,
            facing,
            shot: screen.field.ranged.get(&unit.def.id).copied(),
            hover: screen.field.hover.contains(&unit.def.id),
            away: Vec2::ZERO,
        },
        ModelAnim {
            clip: if enters { Clip::Act(Act::Entry) } else { Clip::Idle },
            timer: Timer::from_seconds(0.01, TimerMode::Once),
            // Бойцы прыгают на палубу по очереди.
            elapsed: if enters { -ENTRY_STAGGER * (1.0 + id.0 as f32) } else { 0.0 },
            flash: 0.0,
            grip: 0.0,
            grip_to: None,
            approach: None,
            freeze: 0.0,
        },
        ModelParts { parts },
        // Ниже на экране — ближе к зрителю, значит выше по слою.
        Transform::from_xyz(home.x, home.y, Z_MODELS - home.y / 100.0),
        Visibility::default(),
    ));
    model.add_children(&[shadow, ring, rig, overhead]);
    if let Some(flipbook) = flipbook {
        model.insert(flipbook);
    }
    if let Some(soft) = soft {
        model.insert(soft);
    }
    model.id()
}


fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Выше этого (px от середины экрана) — очередь ходов: макушка с полоской туда не заходят.
const BARS_CEILING: f32 = 284.0;
/// Место под значки статусов над полоской.
const STATUS_ROOM: f32 = 20.0;
/// Секунды, за которые держащий дотягивается до цели.
const GRIP_TIME: f32 = 0.35;
/// Держащий встаёт на столько своего роста от схваченного: завиток щупальца ложится на него.
const GRIP_REACH: f32 = 0.85;
/// И на столько выше: завиток у пояса, а не у ног.
const GRIP_RISE: f32 = 0.18;
/// Схваченный поднят на столько своего роста.
const GRIP_LIFT: f32 = 0.07;

/// Доля клипа смерти, пока боец с рисованным поражением ещё в позе удара.
const DEATH_RECOIL: f32 = 0.3;

type AnimatedModels<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut UnitModel,
        &'static mut ModelAnim,
        &'static ModelParts,
        &'static Children,
        Option<&'static Flipbook>,
        &'static mut Transform,
    ),
    (Without<Rig>, Without<Overhead>),
>;

/// Анимации моделей: дыхание всегда, поверх — рывок, отброс, смерть, победа.
pub fn animate_models(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut models: AnimatedModels,
    mut rigs: Query<&mut Transform, With<Rig>>,
    mut overheads: Query<&mut Transform, (With<Overhead>, Without<Rig>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let look = &screen.look;
    let dt = if screen.paused {
        std::time::Duration::ZERO
    } else {
        time.delta().mul_f32(screen.speed as f32)
    };
    let now = time.elapsed_secs();
    let homes: Vec<(UnitId, Vec2)> = models.iter().map(|(m, ..)| (m.id, m.slot)).collect();
    for (mut model, mut anim, parts, children, flipbook, mut root) in &mut models {
        let held = screen.shown_grips.iter().any(|(v, _)| *v == model.id);
        let victim = screen
            .shown_grips
            .iter()
            .find(|(_, by)| *by == model.id)
            .and_then(|(v, _)| homes.iter().find(|(id, _)| id == v));
        let pull = dt.as_secs_f32() / GRIP_TIME;
        anim.grip = if held || victim.is_some() {
            (anim.grip + pull).min(1.0)
        } else {
            (anim.grip - pull).max(0.0)
        };
        if let Some((_, to)) = victim {
            anim.grip_to = Some(*to);
        } else if anim.grip == 0.0 {
            anim.grip_to = None;
        }
        // Держащий перебирается к схваченному весь: с полоской здоровья и кольцом, удары летят туда.
        let spot = anim.grip_to.map_or(model.slot, |to| {
            let by = to + Vec2::new(-model.facing * GRIP_REACH, GRIP_RISE) * model.height;
            model.slot.lerp(by, ease_out(anim.grip))
        });
        if model.home != spot {
            model.home = spot;
            // Поверх схваченного, пока держит.
            let depth = anim.grip_to.map_or(model.slot.y, |to| to.y.min(model.slot.y) - 30.0);
            root.translation = spot.extend(Z_MODELS - depth / 100.0);
        }
        // Удар дошёл: оба замирают на миг, потом движение продолжается.
        let step = if anim.freeze > 0.0 {
            anim.freeze -= dt.as_secs_f32();
            std::time::Duration::ZERO
        } else {
            dt
        };
        anim.timer.tick(step);
        anim.elapsed += step.as_secs_f32();
        let t = anim.timer.fraction();
        let h = model.height;
        let phase = model.slot.x * 0.01;
        let breath = (2.0 * PI * now / look.idle_period + phase).sin();
        let mut offset = Vec2::ZERO;
        let mut scale = Vec2::new(1.0, 1.0 + look.idle_amp * breath);
        let mut angle = 0.0;
        let mut fade = 1.0;
        let mut glow = 0.0;
        // Поражение нарисовано роликом (много кадров): без позы удара и оседания рига.
        let death_film = flipbook
            .and_then(|b| b.art.clips.get("death"))
            .is_some_and(|c| c.frames > 1);

        let hp = screen.shown_hp.get(model.id.0).copied().unwrap_or(0) as f32;
        let max_hp = screen.battle.unit(model.id).def.stats.max_hp.max(1) as f32;
        let wounded = hp > 0.0
            && hp < max_hp * WOUNDED_BELOW
            && flipbook.is_some_and(|b| b.art.clips.contains_key("wounded"));
        // Жест в стойке: у каждого своё время, раненому не до того.
        if anim.clip == Clip::Idle
            && !wounded
            && anim.grip == 0.0
            && flipbook.is_some_and(|b| b.art.has(Act::Gesture))
        {
            let beat = |at: f32| ((at + phase.abs() * 23.0) / GESTURE_EVERY).floor();
            if beat(now) > beat(now - dt.as_secs_f32()) {
                anim.play(Clip::Act(Act::Gesture), 0.0);
            }
        }

        match anim.clip {
            Clip::Idle => {}
            // Нарисованный подход: разбег, бой у цели, отскок домой — по секундам клипа.
            Clip::Attack { to, .. } if anim.approach.is_some() => {
                let a = anim.approach.unwrap_or_default();
                let span = |[from, till]: [f32; 2]| ((anim.elapsed - from) / (till - from).max(0.01)).clamp(0.0, 1.0);
                let spot = to - Vec2::X * model.facing * a.reach * model.body_h - model.home;
                let run = span(a.dash);
                let home = span(a.back);
                // Разгон с места и торможение у цели; отскок быстрый вначале.
                let there = run * run * (3.0 - 2.0 * run);
                offset = spot * there * (1.0 - ease_out(home));
            }
            Clip::Attack { to, big, .. } => {
                let reach = if big {
                    look.ult_reach
                } else {
                    look.attack_reach
                };
                // Дальнобойный не бежит к цели: стреляет с места, отдача назад.
                let full = if model.shot.is_some() {
                    (model.home - to).normalize_or_zero() * h * 0.06
                } else {
                    (to - model.home) * reach
                };
                // Ульта: присед до 35% клипа, затем рывок; обычная атака — сразу рывок.
                let (crouch_end, dash_end, hold_end) = if big {
                    (0.35, 0.55, 0.7)
                } else {
                    (0.0, 0.35, 0.5)
                };
                if t < crouch_end {
                    let k = t / crouch_end;
                    scale = Vec2::new(1.0 + 0.12 * k, 1.0 - 0.2 * k);
                    glow = k;
                } else if t < dash_end {
                    let k = ease_out((t - crouch_end) / (dash_end - crouch_end));
                    offset = full * k;
                    scale = Vec2::new(1.1, 0.95);
                    glow = if big { 1.0 } else { 0.0 };
                } else if t < hold_end {
                    offset = full;
                    glow = if big {
                        1.0 - (t - dash_end) / (hold_end - dash_end)
                    } else {
                        0.0
                    };
                } else {
                    let k = (t - hold_end) / (1.0 - hold_end);
                    offset = full * (1.0 - k * k);
                }
            }
            Clip::Hit { dir } => {
                // Нарисованное попадание само отшатывается — риг толкает слабее.
                let drawn = flipbook
                    .and_then(|b| b.art.clips.get("hit"))
                    .is_some_and(|c| c.frames > 1);
                let push = if drawn { look.drawn_hit_knockback } else { 1.0 };
                offset = dir * look.hit_knockback * push * (PI * t).sin();
                angle = -0.15 * model.facing * (PI * t).sin();
            }
            Clip::Death => {
                if death_film {
                    // Поражение нарисовано позами (отшатнулся → оседает → упал): риг даёт толчок
                    // назад от удара в начале и чуть бледнеет к концу.
                    let recoil = (anim.elapsed / DEATH_PUSH_TIME).min(1.0);
                    offset = Vec2::new(-model.facing * h * 0.05 * (PI * recoil).sin(), 0.0);
                    fade = 1.0 - 0.35 * ease_out(t);
                } else if flipbook.is_some_and(|b| b.art.clips.contains_key("death")) {
                    // Поражение нарисовано: сперва отшатнулась от удара (поза удара), затем
                    // оседает на палубу и остаётся видна, чуть бледнее живых.
                    let recoil = (t / DEATH_RECOIL).min(1.0);
                    offset = Vec2::new(-model.facing * h * 0.08 * (PI * recoil).sin(), 0.0);
                    let sink = ((t - DEATH_RECOIL) / (1.0 - DEATH_RECOIL)).max(0.0);
                    fade = 1.0 - 0.35 * ease_out(sink);
                } else {
                    // Позы поражения нет: отшатнулся от удара, затем растворяется в дыму —
                    // оседает и чуть сжимается, летающий падает вниз.
                    let recoil = (t / DEATH_RECOIL).min(1.0);
                    let k = ease_out(((t - DEATH_RECOIL) / (1.0 - DEATH_RECOIL)).max(0.0));
                    let drop = if model.hover { 0.6 } else { 0.08 };
                    offset = Vec2::new(-model.facing * h * 0.1 * (PI * recoil).sin(), -h * drop * k * k);
                    angle = if model.hover { -model.facing * 0.5 * k } else { 0.0 };
                    fade = 1.0 - k;
                    scale = Vec2::splat(1.0 - 0.15 * k);
                }
                if flipbook.is_some_and(|b| b.art.clips.contains_key("death")) {
                    scale = Vec2::ONE;
                }
            }
            // Победа: своя нарисованная поза и дыхание, без общих прыжков.
            Clip::Victory => {}
            Clip::Act(Act::Entry) => {
                // До своей очереди бойца не видно, потом падает с рея и приземляется кадром клипа.
                let k = (anim.elapsed / ENTRY_LAND).clamp(0.0, 1.0);
                offset.y = h * ENTRY_DROP * (1.0 - k * k);
                fade = if anim.elapsed < 0.0 { 0.0 } else { (anim.elapsed / 0.08).min(1.0) };
            }
            Clip::Act(_) | Clip::Wounded => {}
        }
        // Кадр спрайт-листа: зацикленные клипы — по часам, остальные — на время клипа рига
        // (смерть замирает на последнем кадре).
        // Начало смерти — поза удара, потом поза поражения.
        let pose = if (anim.clip == Clip::Death && t < DEATH_RECOIL && !death_film)
            || (held && anim.clip == Clip::Idle)
        {
            Clip::Hit { dir: Vec2::ZERO }
        } else if let Some((_, to)) = victim
            && anim.clip != Clip::Death
        {
            // Держит — остаётся в позе удара, дотянувшись до схваченного.
            Clip::Attack { to: *to, big: false, skill: false }
        } else if anim.clip == Clip::Idle && wounded {
            Clip::Wounded
        } else {
            anim.clip
        };
        let mirror = flipbook.map_or(1.0, |book| book.art.mirror(pose));
        if let Some(book) = flipbook
            && let Some(sheet) = book.art.clip(pose)
        {
            // Порядок показа: свой (seq) или кадры подряд.
            let n = if sheet.seq.is_empty() {
                sheet.frames.max(1)
            } else {
                sheet.seq.len() as u32
            };
            let step = match sheet.fps {
                Some(fps) if sheet.pingpong && n > 1 => {
                    let k = (now * fps + phase * 7.0) as u32 % (2 * n - 2);
                    if k < n { k } else { 2 * n - 2 - k }
                }
                Some(fps) => (now * fps + phase * 7.0) as u32 % n,
                None => {
                    let k = sheet.seconds.map_or(t, |s| anim.elapsed.max(0.0) / s.max(0.01));
                    ((k * n as f32) as u32).min(n - 1)
                }
            };
            let frame = sheet.seq.get(step as usize).copied().unwrap_or(step);
            if let Some(mut material) = materials.get_mut(&book.material) {
                material.uv_transform = book.art.uv(sheet, frame);
                let texture = book.sheets.get(book.art.sheet_of(sheet));
                if texture.is_some() && material.texture.as_ref() != texture {
                    material.texture = texture.cloned();
                }
            }
            // Покадровый клип уже «дышит» и шатается: риг не сжимаем в покое и почти не наклоняем.
            // Ключевая поза (один рисунок) живёт за счёт рига — её не трогаем.
            if n > 1 {
                // Стойку и действие из ролика не сжимаем: присед и замах уже в кадрах.
                if matches!(anim.clip, Clip::Idle | Clip::Attack { .. } | Clip::Act(_)) {
                    scale = Vec2::ONE;
                }
                angle *= 0.3;
            }
        }
        let own = flipbook
            .and_then(|b| b.art.clip(anim.clip))
            .and_then(|c| c.seconds)
            .unwrap_or(0.0);
        if anim.timer.is_finished()
            && anim.elapsed >= own
            && matches!(anim.clip, Clip::Attack { .. } | Clip::Hit { .. } | Clip::Act(_))
        {
            anim.clip = Clip::Idle;
        }
        anim.flash = (anim.flash - dt.as_secs_f32() / look.flash_time.max(0.01)).max(0.0);

        // Хватка: держащий стоит над схваченным и не бегает, тот висит и бьётся.
        if anim.clip != Clip::Death && anim.grip > 0.0 {
            let k = ease_out(anim.grip);
            if anim.grip_to.is_some() {
                let squeeze = if matches!(anim.clip, Clip::Attack { .. }) { (PI * t).sin() } else { 0.0 };
                offset = Vec2::ZERO;
                angle = 0.02 * (now * 5.0).sin();
                scale = Vec2::new(1.0 + 0.06 * squeeze, 1.0 - 0.06 * squeeze);
            } else {
                offset += Vec2::new(h * 0.02 * (now * 19.0).sin(), h * GRIP_LIFT) * k;
                angle += 0.09 * (now * 7.0).sin() * k;
            }
        }

        // Поверх любого действия.
        if model.hover && anim.clip != Clip::Death {
            // Парение: медленно вверх-вниз с креном, частые взмахи крыльев.
            offset.y += h * 0.09 * (2.0 * PI * now / 1.9 + phase * 5.0).sin();
            angle += 0.07 * (2.0 * PI * now / 2.6 + phase * 3.0).sin();
            scale.y *= 1.0 + 0.08 * (2.0 * PI * now / 0.55 + phase * 9.0).sin();
        }
        for child in children.iter() {
            // Полоска держащего отходит вбок, чтобы не закрыть здоровье схваченного.
            if let Ok(mut bars) = overheads.get_mut(child) {
                let aside = if anim.grip_to.is_some() { anim.grip } else { 0.0 };
                bars.translation.x = -model.facing * BAR_WIDTH * 0.5 * aside;
                // Крупный босс: полоска (и значки над ней) не уходят под очередь ходов.
                let icons = screen.shown_status.get(model.id.0).is_some_and(|s| !s.is_empty());
                let room = BARS_CEILING - if icons { STATUS_ROOM } else { 0.0 };
                bars.translation.y = (room - root.translation.y - model.body_h).min(0.0);
                // На разбеге полоски идут вместе с бойцом.
                if anim.approach.is_some() && matches!(anim.clip, Clip::Attack { .. }) {
                    bars.translation.x += offset.x;
                    bars.translation.y += offset.y;
                }
            }
            if let Ok(mut rig) = rigs.get_mut(child) {
                rig.translation = Vec3::new(offset.x, offset.y, rig.translation.z);
                rig.rotation = Quat::from_rotation_z(angle);
                // Риг смотрит в сторону противника.
                rig.scale = Vec3::new(scale.x * model.facing * mirror, scale.y, 1.0);
            }
        }
        for (handle, base, textured) in &parts.parts {
            if let Some(mut material) = materials.get_mut(handle) {
                let lit = if *textured {
                    // Цвет умножается на текстуру: вспышку даёт множитель больше единицы. Заряд ульты —
                    // тоже высветление: золото поверх рисунка даёт грязно-бурый цвет.
                    let k = 1.0 + 2.5 * anim.flash + 0.45 * glow;
                    let c = base.to_linear();
                    Color::linear_rgb(c.red * k, c.green * k, c.blue * k)
                } else {
                    base.mix(&GOLD, 0.6 * glow)
                        .mix(&Color::WHITE, 0.7 * anim.flash)
                };
                material.color = lit.with_alpha(base.alpha() * fade);
            }
        }
    }
}

type BarQuery<'w, 's> = Query<
    'w,
    's,
    (Option<&'static HpBar>, Option<&'static mut HpTrail>, Option<&'static EnergyBar>, &'static mut Sprite),
    (Or<(With<HpBar>, With<HpTrail>, With<EnergyBar>)>, Without<ShieldBar>),
>;

type ShieldQuery<'w, 's> =
    Query<'w, 's, (&'static ShieldBar, &'static mut Sprite, &'static mut Transform, &'static mut Visibility)>;

/// Полоски над головой, кольцо под тем, чей ход, и золотое кольцо готовой ульты.
pub fn refresh_overhead(
    time: Res<Time>,
    screen: Res<BattleScreen>,
    mut bars: BarQuery,
    mut texts: Query<(&BarText, &mut Text2d)>,
    mut overheads: Query<(&Overhead, &mut Visibility), Without<ShieldBar>>,
    rings: Query<(&Ring, &MeshMaterial2d<ColorMaterial>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let battle = &screen.battle;
    let dt = time.delta_secs();
    let hp_frac = |id: UnitId| screen.shown_hp[id.0] as f32 / battle.unit(id).def.stats.max_hp.max(1) as f32;
    for (hp, trail, energy, mut sprite) in &mut bars {
        let (frac, height) = if let Some(HpBar(id)) = hp {
            (hp_frac(*id), 10.0)
        } else if let Some(mut trail) = trail {
            // След держится полсекунды, потом догоняет; лечение — сразу.
            let target = hp_frac(trail.id);
            if target >= trail.shown {
                trail.shown = target;
                trail.hold = 0.5;
            } else if trail.hold > 0.0 {
                trail.hold -= dt;
            } else {
                trail.shown = (trail.shown - 0.8 * dt).max(target);
            }
            (trail.shown, 10.0)
        } else if let Some(EnergyBar(id)) = energy {
            let unit = battle.unit(*id);
            sprite.color = if unit.ultimate_ready() { GOLD } else { ENERGY };
            (unit.energy as f32 / ENERGY_MAX as f32, 6.0)
        } else {
            continue;
        };
        sprite.custom_size = Some(Vec2::new(BAR_WIDTH * frac.clamp(0.0, 1.0), height));
    }
    for (text, mut label) in &mut texts {
        let value = match text {
            BarText::Hp(id) => screen.shown_hp[id.0].to_string(),
            BarText::Energy(id) => battle.unit(*id).energy.to_string(),
        };
        if label.0 != value {
            label.0 = value;
        }
    }
    for (Overhead(id), mut vis) in &mut overheads {
        *vis = if screen.shown_hp[id.0] > 0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 6.0).sin();
    for (Ring(id), material) in &rings {
        let alive = screen.shown_hp[id.0] > 0 && screen.shown_outcome.is_none();
        let fast = 0.5 + 0.5 * (time.elapsed_secs() * 12.0).sin();
        let color = if !alive {
            Color::NONE
        } else if screen.shown_charging == Some(*id) {
            Color::srgba(1.0, 0.25, 0.15, 0.45 + 0.5 * fast)
        } else if screen.shown_grips.iter().any(|(_, by)| by == id) {
            // держащего надо бить, как и замахивающегося
            Color::srgba(1.0, 0.25, 0.15, 0.35 + 0.35 * pulse)
        } else if screen.shown_current == Some(*id) {
            // мягкая тёплая метка: белый овал на палубе бросался в глаза
            Color::srgba(1.0, 0.85, 0.45, 0.3)
        } else if battle.unit(*id).ultimate_ready() {
            GOLD.with_alpha(0.35 + 0.4 * pulse)
        } else {
            Color::NONE
        };
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.color = color;
        }
    }
}

/// Щит — серым сразу за здоровьем; не помещается — сдвигается влево, поверх здоровья.
pub fn refresh_shield_bars(screen: Res<BattleScreen>, mut shields: ShieldQuery) {
    let battle = &screen.battle;
    let hp_frac = |id: UnitId| screen.shown_hp[id.0] as f32 / battle.unit(id).def.stats.max_hp.max(1) as f32;
    for (bar, mut sprite, mut tf, mut vis) in &mut shields {
        let max = battle.unit(bar.id).def.stats.max_hp.max(1) as f32;
        let shield = (screen.shown_shield.get(bar.id.0).copied().unwrap_or(0) as f32 / max).min(1.0);
        *vis = if shield > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        let start = hp_frac(bar.id).min(1.0 - shield);
        tf.translation.x = bar.left + BAR_WIDTH * start;
        sprite.custom_size = Some(Vec2::new(BAR_WIDTH * shield, 10.0));
    }
}
