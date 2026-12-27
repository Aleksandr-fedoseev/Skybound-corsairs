//! Инструменты разработки.
//!
//! `SKYBOUND_SCREENSHOT=shot.png cargo run -p game` — игра сохранит кадр через несколько
//! секунд (`SKYBOUND_SHOT_AT=<с>` — через столько) и закроется. Так можно проверять экран без ручного запуска (в том числе агенту).
//! `SKYBOUND_RECORD=<папка>` — вместо одного кадра пишет кадры 30 раз в секунду
//! `SKYBOUND_RECORD_SECONDS` секунд (по умолчанию 8) с момента SKYBOUND_SHOT_AT; видео —
//! `ffmpeg -framerate 30 -i <папка>/%04d.png …`.
//! `SKYBOUND_PLAY=mei:hit` — в бою раз в 2 с проигрывать клип у героя (hit, attack, skill, ult, shield, death — раз в 4 с, victory) — смотреть
//! анимацию, не дожидаясь, пока по нему ударят. `SKYBOUND_PLAY=iva:cast` — настоящая ульта героя
//! (энергия заполняется сама) с её эффектами; `SKYBOUND_PLAY=tess:skillcast` — в свой ход герой
//! сразу бьёт настоящим умением (перезарядка сбрасывается).

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

const SCREENSHOT_VAR: &str = "SKYBOUND_SCREENSHOT";
const SHOT_AFTER_SECONDS: f32 = 4.0;

#[derive(Resource)]
struct AutoScreenshot {
    path: String,
    at: f32,
    elapsed: f32,
    taken: bool,
}

pub fn plugin(app: &mut App) {
    #[cfg(feature = "dev")]
    app.add_plugins(bevy_brp_extras::BrpExtrasPlugin)
        .add_systems(Update, (gym_keys.before(crate::view::rebuild), gym_text));
    if let Ok(spec) = std::env::var("SKYBOUND_PLAY")
        && let Some((hero, clip)) = spec.split_once(':')
    {
        app.insert_resource(PlayClip {
            hero: hero.to_string(),
            clip: clip.to_string(),
            next: 1.0,
        })
        .add_systems(Update, play_clip.after(crate::battle_screen::play_events));
    }
    if let Ok(dir) = std::env::var("SKYBOUND_RECORD") {
        let _ = std::fs::create_dir_all(&dir);
        let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        app.insert_resource(Recording {
            dir,
            from: env("SKYBOUND_SHOT_AT", 1.0),
            seconds: env("SKYBOUND_RECORD_SECONDS", 8.0),
            elapsed: 0.0,
            frame: 0,
        })
        // Ровный шаг и без ожидания экрана: окно не на виду почти не получает кадров, и ролик рвался.
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / RECORD_FPS)))
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .add_systems(Startup, |mut windows: Query<&mut Window>| {
            for mut window in &mut windows {
                window.present_mode = bevy::window::PresentMode::AutoNoVsync;
            }
        })
        .add_systems(Update, record);
    } else if let Ok(path) = std::env::var(SCREENSHOT_VAR) {
        let at = std::env::var("SKYBOUND_SHOT_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(SHOT_AFTER_SECONDS);
        app.insert_resource(AutoScreenshot {
            path,
            at,
            elapsed: 0.0,
            taken: false,
        })
        .add_systems(Update, auto_screenshot);
    }
}

fn auto_screenshot(
    mut commands: Commands,
    time: Res<Time>,
    mut shot: ResMut<AutoScreenshot>,
    mut exit: MessageWriter<AppExit>,
) {
    shot.elapsed += time.delta_secs();
    if !shot.taken && shot.elapsed >= shot.at {
        shot.taken = true;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.path.clone()));
    }
    if shot.elapsed >= shot.at + 1.0 {
        exit.write(AppExit::Success);
    }
}

#[derive(Resource)]
struct PlayClip {
    hero: String,
    clip: String,
    next: f32,
}

const PLAY_EVERY: f32 = 2.0;

fn play_clip(
    time: Res<Time>,
    mut play: ResMut<PlayClip>,
    mut screen: ResMut<crate::battle_screen::BattleScreen>,
    mut models: Query<(&crate::battlefield::UnitModel, &mut crate::battlefield::ModelAnim)>,
) {
    use crate::battlefield::{Act, Clip};
    // Настоящее умение: в свой ход герой сразу бьёт умением.
    if play.clip == "skillcast" {
        // Умение всегда готово: если ход достался герою внутри автобоя (очередь не пустела),
        // он тоже бьёт умением.
        let own: Vec<_> = screen
            .battle
            .units()
            .iter()
            .filter(|u| u.def.id == play.hero)
            .map(|u| u.id)
            .collect();
        for id in own {
            screen.battle.ready_skill(id);
        }
        if screen.queue.is_empty()
            && let Some(id) = screen.battle.current()
            && screen.battle.unit(id).def.id == play.hero
        {
            screen.battle.ready_skill(id);
            if let Ok(events) = screen.battle.act(battle_core::Action::skill(None)) {
                screen.queue.extend(events);
            }
        }
        return;
    }
    if time.elapsed_secs() < play.next {
        return;
    }
    // Поражение — реже: видно, как она остаётся лежать.
    let every = if play.clip == "death" { 2.0 * PLAY_EVERY } else { PLAY_EVERY };
    play.next = time.elapsed_secs() + every;
    for (model, mut anim) in &mut models {
        if screen.battle.unit(model.id).def.id != play.hero {
            continue;
        }
        match play.clip.as_str() {
            "hit" => {
                // Удар «от врагов»: справа сверху, как на поле.
                anim.play(Clip::Hit { dir: Vec2::new(-0.8, -0.6) }, screen.look.hit_time);
                anim.flash = 1.0;
            }
            "victory" => anim.play(Clip::Victory, PLAY_EVERY),
            "entry" => anim.play(Clip::Act(Act::Entry), 0.0),
            "guard" => anim.play(Clip::Act(Act::Guard), 0.0),
            "dodge" => anim.play(Clip::Act(Act::Dodge), 0.0),
            "gesture" => anim.play(Clip::Act(Act::Gesture), 0.0),
            "attack" | "skill" | "ult" => {
                let (big, skill) = (play.clip == "ult", play.clip == "skill");
                let kind = match play.clip.as_str() {
                    "ult" => battle_core::AbilityKind::Ultimate,
                    "skill" => battle_core::AbilityKind::Skill,
                    _ => battle_core::AbilityKind::Basic,
                };
                // Цель — впереди и выше, как враг на палубе напротив; «на месте» — без рывка.
                let stay = screen.field.spells.get(&play.hero, kind).is_some_and(|s| s.stay);
                let to = if stay {
                    model.home
                } else {
                    model.home + Vec2::new(260.0 * model.facing, 140.0)
                };
                let clip = Clip::Attack { to, big, skill };
                // Как в бою: клип из ролика идёт своё время, рывок рига — столько же.
                let own = screen
                    .field
                    .animated
                    .get(&play.hero)
                    .and_then(|art| art.clips.get(art.clip_name(clip)))
                    .and_then(|c| c.seconds)
                    .unwrap_or(0.0);
                anim.play(clip, screen.look.attack_time.max(own));
            }
            "cast" => {
                screen.battle.fill_energy(model.id);
                screen.try_ultimate(model.id);
            }
            "shield" => {
                // Щит то есть, то сбит: смотреть цепи и серую полоску.
                let shield = &mut screen.shown_shield[model.id.0];
                *shield = if *shield == 0 { 300 } else { 0 };
            }
            "death" => {
                // Смерть повторяется: сначала поднять бойца.
                anim.clip = Clip::Idle;
                anim.play(Clip::Death, screen.look.death_time);
            }
            _ => {}
        }
    }
}

#[derive(Resource)]
struct Recording {
    dir: String,
    from: f32,
    seconds: f32,
    elapsed: f32,
    frame: u32,
}

const RECORD_FPS: f32 = 30.0;

/// Кадры по часам игры: если кадр игры дольше 1/30 с, следующий снимок берётся сразу.
fn record(
    mut commands: Commands,
    time: Res<Time>,
    mut rec: ResMut<Recording>,
    mut exit: MessageWriter<AppExit>,
) {
    rec.elapsed += time.delta_secs();
    let due = ((rec.elapsed - rec.from) * RECORD_FPS).round() as i64;
    if due >= rec.frame as i64 && rec.elapsed <= rec.from + rec.seconds {
        let path = format!("{}/{:04}.png", rec.dir, rec.frame);
        rec.frame += 1;
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if rec.elapsed >= rec.from + rec.seconds + 1.0 {
        exit.write(AppExit::Success);
    }
}

/// Клавиши тестовой сцены боя: этап, уровень героев, перечитать данные с диска.
#[cfg(feature = "dev")]
fn gym_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<crate::battle_screen::BattleScreen>,
) {
    let stage_keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
    ];
    for (i, key) in stage_keys.iter().enumerate() {
        if keys.just_pressed(*key) && i < screen.data.stages.len() {
            screen.stage = i;
            screen.restart();
        }
    }
    // V — следующая раскладка поля (диагональ / боковая полоса).
    if keys.just_pressed(KeyCode::KeyV) {
        let names = screen.field.names();
        let next = names
            .iter()
            .position(|n| *n == screen.layout)
            .map_or(0, |i| (i + 1) % names.len());
        screen.layout = names[next].clone();
        screen.rebuild = true;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        screen.gym_bonus += 1;
        screen.restart();
    }
    if keys.just_pressed(KeyCode::BracketLeft) && screen.gym_bonus > 0 {
        screen.gym_bonus -= 1;
        screen.restart();
    }
    if keys.just_pressed(KeyCode::KeyL) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        fn read_json<T: serde::de::DeserializeOwned>(
            path: std::path::PathBuf,
        ) -> Result<T, String> {
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
        }
        let look = read_json(dir.join("presentation.json"));
        let field = read_json::<crate::battlefield::FieldConfig>(dir.join("battlefield.json"));
        match (
            game_data::GameData::load_dir(&dir),
            look.and_then(|l| field.map(|f| (l, f))),
        ) {
            (Ok(data), Ok((look, field))) => {
                screen.data = data;
                screen.look = look;
                if !field.layouts.contains_key(&screen.layout) {
                    screen.layout = field.default.clone();
                }
                screen.field = field;
                screen.stage = screen.stage.min(screen.data.stages.len() - 1);
                screen.notice = Some("данные перечитаны".into());
                screen.restart();
            }
            (Err(e), _) => screen.notice = Some(format!("ошибка данных: {e}")),
            (_, Err(e)) => screen.notice = Some(format!("ошибка: {e}")),
        }
    }
}

#[cfg(feature = "dev")]
fn gym_text(
    screen: Res<crate::battle_screen::BattleScreen>,
    mut texts: Query<&mut Text, With<crate::view::DevText>>,
) {
    for mut text in &mut texts {
        text.0 = format!(
            "GYM этап {} (1–{}) · ур. +{} ([ ]) · seed {} · V {} · R/N · L{}",
            screen.stage_id(),
            screen.data.stages.len(),
            screen.gym_bonus,
            screen.seed % 100_000,
            screen.field.layouts[&screen.layout].name,
            screen
                .notice
                .as_deref()
                .map(|n| format!(" · {n}"))
                .unwrap_or_default(),
        );
    }
}
