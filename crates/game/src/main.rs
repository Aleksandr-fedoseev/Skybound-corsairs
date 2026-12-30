//! Skybound Corsairs: главное меню на палубе «Ласточки» и бой «Живая палуба».
//!
//! Бой идёт сам (логика в battle-core), экран проигрывает его события анимациями моделей.
//! Игрок вмешивается ультами: кнопки героев внизу. Модели пока — силуэты-заглушки.

mod abyss;
mod aether_wall;
mod arena;
mod audio;
mod battle_screen;
mod battle_stats;
mod battlefield;
mod blade_fury;
mod blade_ring;
mod bolt;
mod blockade;
mod boss;
mod calendar;
mod callout;
mod captain;
mod chest_reveal;
mod chests;
mod codex;
mod confirm;
mod contracts;
mod convoys;
mod crew;
mod deck_life;
mod dev;
mod drain;
mod drift;
mod enemy_info;
mod events;
mod expeditions;
mod fleet;
mod fx;
mod gear;
mod guild;
mod help;
mod hire_reveal;
mod ladder;
mod fire;
mod grapeshot;
mod healing;
mod lead_rain;
mod map;
mod map_sky;
mod menu;
mod pass;
mod power;
mod puzzles;
mod relics;
mod ruins;
mod save;
mod scenery;
mod settings;
mod shadow_step;
mod ship;
mod shop;
mod skill_text;
mod softbody;
mod spells;
mod stars;
mod status_icons;
mod storage;
mod story;
mod style;
mod summary;
mod supplies;
mod tavern;
mod trials;
mod tutorial;
mod view;
mod waltz;
mod wind;
mod weekly;
mod window_icon;

use bevy::prelude::*;
use game_data::GameData;

use battle_screen::{BattleScreen, Presentation, Shown};
use bevy::window::WindowResizeConstraints;

const WIDTH: f32 = 540.0;
/// `SKYBOUND_SCREEN=battle` — сразу в бой (для кадров боя и тестовой сцены).
const SCREEN_VAR: &str = "SKYBOUND_SCREEN";

/// Экран игры: меню корабля или бой.
#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Screen {
    #[default]
    Menu,
    Map,
    Crew,
    Tavern,
    Activities,
    Battle,
}
const HEIGHT: f32 = 960.0;

fn main() {
    // Окно в пропорциях телефона и неизменяемого размера: иначе тайловый оконный менеджер
    // (например, niri) растягивает его, и раскладка уже не та, что на телефоне.
    let window = Window {
        title: "Skybound Corsairs".into(),
        // По этому имени Linux находит ярлык с иконкой (tools/desktop_entry.sh).
        name: Some("skybound-corsairs".into()),
        resolution: (WIDTH as u32, HEIGHT as u32).into(),
        resizable: false,
        resize_constraints: WindowResizeConstraints {
            min_width: WIDTH,
            min_height: HEIGHT,
            max_width: WIDTH,
            max_height: HEIGHT,
        },
        ..default()
    };
    let data = GameData::bundled().expect("данные из data/ корректны");
    let crew = crew::CrewData::bundled();
    let mut roster = crew::Roster::new(&crew);
    if std::env::var_os("SKYBOUND_SCREENSHOT").is_some() {
        if let Some(front) = std::env::var("SKYBOUND_FRONT")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|f| (1..=3).contains(f))
        {
            roster.front = front;
        }
        if let Ok(extra) = std::env::var("SKYBOUND_RESERVE") {
            for id in extra.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                roster.recruit(id);
            }
        }
        if std::env::var("SKYBOUND_MERGE").as_deref() == Ok("1") {
            // Демо-состояние для кадра Алтаря возвышения: 3★ Борг + копии и кандидаты на слив.
            for id in ["borg", "borg", "yarosh", "yarosh", "yarosh", "ren", "ren", "kaya", "mei"] {
                roster.recruit(id);
            }
            if let Ok(plan) = roster.merge_plan(&data, &crew, "borg", 0) {
                roster.merge("borg", &plan);
            }
            roster.recruit("borg");
            if let Ok(plan) = roster.merge_plan(&data, &crew, "borg", 0) {
                roster.merge("borg", &plan);
            }
            for id in ["borg", "yarosh", "yarosh", "ren", "ren", "kaya", "mei"] {
                roster.recruit(id);
            }
        }
    }
    let team = roster.team_members();
    let rules = crew.clone();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }))
    .add_plugins((dev::plugin, window_icon::plugin, fire::plugin, wind::plugin, bolt::plugin, aether_wall::plugin, callout::plugin))
    .insert_state(match std::env::var(SCREEN_VAR).as_deref() {
        Ok("battle") => Screen::Battle,
        Ok("crew") | Ok("formation") => Screen::Crew,
        Ok("tavern") => Screen::Tavern,
        Ok("activities") => Screen::Activities,
        Ok("map") => Screen::Map,
        _ => Screen::Menu,
    })
    .init_resource::<view::Fonts>()
    .add_plugins((
        menu::plugin,
        map::plugin,
        crew::plugin,
        tavern::plugin,
        ship::plugin,
        audio::plugin,
        save::plugin,
        story::plugin,
        convoys::plugin,
        contracts::plugin,
        abyss::plugin,
        expeditions::plugin,
        gear::plugin,
        events::plugin,
    ))
    .add_plugins((
        supplies::plugin,
        ruins::plugin,
        arena::plugin,
        settings::plugin,
        ladder::plugin,
        chests::plugin,
        storage::plugin,
        chest_reveal::plugin,
        help::plugin,
    ))
    .add_plugins(hire_reveal::plugin)
    .add_plugins(stars::plugin)
    .add_plugins(boss::plugin)
    .add_plugins(tutorial::plugin)
    .add_plugins(weekly::plugin)
    .add_plugins(calendar::plugin)
    .add_plugins(shop::plugin)
    .add_plugins(captain::plugin)
    .add_plugins((relics::plugin, pass::plugin, trials::plugin, codex::plugin))
    .add_plugins((drift::plugin, puzzles::plugin, fleet::plugin, deck_life::plugin))
    .add_plugins(guild::plugin)
    .add_plugins(confirm::plugin)
    .add_plugins(style::plugin)
    .add_message::<Shown>()
    .init_resource::<summary::ResultSummary>()
    .insert_resource(crew)
    .insert_resource(roster)
    .insert_resource(BattleScreen::new(
        data,
        Presentation::bundled(),
        battlefield::FieldConfig::bundled(),
        team,
        rules,
    ))
    .init_resource::<fx::ScreenFx>()
    .add_systems(Startup, view::setup)
    .add_systems(
        OnEnter(Screen::Battle),
        (battle_screen::enter, view::drop_curtain, callout::preload.after(battle_screen::enter)),
    )
    .add_systems(OnExit(Screen::Battle), battle_screen::leave)
    .add_systems(
        Update,
        (
            battle_screen::keyboard,
            view::rebuild,
            view::lift_curtain,
            battle_screen::play_events,
            fx::spawn_effects,
            spells::spawn_spells,
            (lead_rain::spawn_lead_rain, grapeshot::spawn_grapeshot, healing::spawn_healing, blade_ring::spawn_blade_ring, drain::spawn_drain, aether_wall::spawn_aether_wall),
            shadow_step::spawn_shadow_step,
            (
                view::refresh_status,
                view::refresh_ult_buttons,
                view::refresh_skill_badges,
                (view::refresh_controls, view::refresh_turns),
                view::refresh_result,
                view::draw_summary,
                view::refresh_title,
                battlefield::refresh_overhead,
                (battlefield::animate_shield_chains, battlefield::animate_shield_domes),
                battlefield::refresh_shield_bars,
                status_icons::spawn_slots,
                status_icons::refresh,
            ),
            (
                battlefield::animate_models,
                waltz::animate_waltz.after(battlefield::animate_models),
                blade_fury::animate_fury.after(battlefield::animate_models),
                blade_fury::animate_slam.after(battlefield::animate_models),
                scenery::animate_scenery,
                scenery::spawn_birds,
                softbody::animate_soft_bodies,
                (fx::animate_floating, fx::animate_float_icons),
                fx::animate_projectiles,
                fx::animate_hooks,
                fx::animate_bursts,
                spells::animate_spells,
                spells::animate_blades,
                spells::animate_whirls,
                spells::animate_wind_walls,
                spells::animate_flyers,
                (lead_rain::animate_lead_rain, grapeshot::animate_grapeshot, grapeshot::animate_burning, healing::animate_healing, blade_ring::animate_blade_ring, drain::animate_drain, aether_wall::animate_aether_wall, bolt::animate_bolts),
                shadow_step::animate_shadow_step.after(battlefield::animate_models),
                (callout::show_callouts, callout::animate_callouts).chain(),
                fx::animate_screen,
            ),
        )
            .chain()
            .run_if(in_state(Screen::Battle)),
    );
    // Сохранение заменяет стартовые ресурсы — до первого кадра, пока экран не собран.
    if let Some(save) = save::load() {
        save::apply(&mut app, save);
    }
    app.run();
}
