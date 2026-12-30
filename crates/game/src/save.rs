//! Сохранение прогресса в файл и доход корабля, пока игрока не было.
//!
//! Файл: `$XDG_DATA_HOME/skybound-corsairs/save.json` (или `~/.local/share/...`), путь можно
//! задать `SKYBOUND_SAVE`. В режиме скриншота сохранения нет — кадры всегда с чистого старта.
//! Это временная локальная копия: в релизе прогресс и экономику хранит сервер.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::abyss::Abyss;
use crate::arena::Arena;
use crate::boss::WeeklyBoss;
use crate::contracts::Contracts;
use crate::convoys::{ConvoyData, Convoys};
use crate::crew::Roster;
use crate::events::WeekEvents;
use crate::expeditions::Expeditions;
use crate::gear::Gear;
use crate::menu::{Profile, Progress};
use crate::ruins::Ruins;
use crate::ship::{Ship, ShipData};
use crate::tavern::TavernState;

const VERSION: u32 = 1;
const AUTOSAVE_SECONDS: f32 = 5.0;
/// Дольше этого корабль сам не копит — чтобы неделя отсутствия не ломала экономику.
const OFFLINE_CAP_SECONDS: u64 = 12 * 3600;

#[derive(Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    pub saved_at: u64,
    pub profile: Profile,
    pub progress: Progress,
    pub roster: Roster,
    pub ship: Ship,
    pub tavern: TavernState,
    #[serde(default)]
    pub convoys: Convoys,
    #[serde(default)]
    pub contracts: Contracts,
    #[serde(default)]
    pub abyss: Abyss,
    #[serde(default)]
    pub expeditions: Expeditions,
    #[serde(default)]
    pub gear: Gear,
    #[serde(default)]
    pub boss: WeeklyBoss,
    #[serde(default)]
    pub week_events: WeekEvents,
    #[serde(default)]
    pub ruins: Ruins,
    #[serde(default)]
    pub arena: Arena,
    #[serde(default)]
    pub calendar: crate::calendar::Calendar,
    #[serde(default)]
    pub settings: crate::settings::Settings,
    #[serde(default)]
    pub shop: crate::shop::ShopState,
    #[serde(default)]
    pub captain: crate::captain::Captain,
    #[serde(default)]
    pub relics: crate::relics::Relics,
    #[serde(default)]
    pub pass: crate::pass::CorsairPass,
    #[serde(default)]
    pub trials: crate::trials::Trials,
    #[serde(default)]
    pub codex: crate::codex::Codex,
    #[serde(default)]
    pub drift: crate::drift::StormDrift,
    #[serde(default)]
    pub puzzles: crate::puzzles::Puzzles,
    #[serde(default)]
    pub fleet: crate::fleet::FleetProgress,
    #[serde(default)]
    pub deck_life: crate::deck_life::DeckLife,
    #[serde(default)]
    pub guild: crate::guild::GuildState,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Номер сегодняшнего дня по UTC (для дневных сбросов).
pub fn today() -> u64 {
    now() / 86_400
}

fn path() -> Option<PathBuf> {
    if std::env::var_os("SKYBOUND_SCREENSHOT").is_some() {
        return None;
    }
    if let Some(p) = std::env::var_os("SKYBOUND_SAVE") {
        return Some(PathBuf::from(p));
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("skybound-corsairs/save.json"))
}

/// Прочитать сохранение; битый или старый файл — как будто его нет.
pub fn load() -> Option<SaveData> {
    let text = std::fs::read_to_string(path()?).ok()?;
    match serde_json::from_str::<SaveData>(&text) {
        Ok(save) if save.version == VERSION => Some(save),
        Ok(_) => None,
        Err(e) => {
            warn!("сохранение не прочитано: {e}");
            None
        }
    }
}

fn write(save: &SaveData) {
    let Some(path) = path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(text) = serde_json::to_string_pretty(save) else {
        return;
    };
    // Сначала во временный файл: оборванная запись не испортит сохранение.
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// Что корабль накопил за `seconds` без игрока. Возвращает строку отчёта.
pub fn offline(save: &mut SaveData, data: &ShipData, convoy: &ConvoyData, seconds: u64) -> String {
    let seconds = seconds.min(OFFLINE_CAP_SECONDS) as f32;
    let minutes = seconds / 60.0;
    let mut parts = Vec::new();

    let mut built = None;
    if let Some(build) = &mut save.ship.build {
        build.left -= seconds;
        if build.left <= 0.0 {
            built = save.ship.finish_build();
        }
    }
    if let Some((id, level)) = built {
        let name = data.compartment(&id).map_or("", |c| c.name.as_str());
        parts.push(format!("достроено: {name}, уровень {level}"));
    }

    let cap = save.ship.capacity(data).ether as f32;
    let before = save.profile.ether_pending;
    save.profile.ether_pending =
        (before + save.ship.ether_per_minute(data) as f32 * minutes).min(cap);
    let ether = (save.profile.ether_pending - before).floor() as u32;
    if ether > 0 {
        parts.push(format!("+{ether} эфира у Ветроловов"));
    }

    let journals = (save.ship.journals_per_hour(data) as f32 * minutes / 60.0).floor() as u32;
    if journals > 0 {
        save.profile.journals += journals;
        parts.push(format!("+{journals} журналов"));
    }

    let galley = save.ship.supplies_per_hour(data);
    let (before, pending) = (save.profile.supplies, save.profile.supplies_pending);
    crate::supplies::SupplyData::bundled().pass(&mut save.profile, galley, seconds);
    let rested = save.profile.supplies - before;
    if rested > 0 {
        parts.push(format!("+{rested} припасов"));
    }
    let cooked = (save.profile.supplies_pending - pending).floor() as u32;
    if cooked > 0 {
        parts.push(format!("Камбуз сварил {cooked} припасов"));
    }

    let arrived = save.convoys.pass(convoy, seconds);
    if arrived > 0 {
        parts.push(format!("конвоев на карте: +{arrived}"));
    }

    if parts.is_empty() {
        String::new()
    } else {
        format!("Пока вас не было: {}", parts.join(", "))
    }
}

/// Поставить загруженное сохранение в игру (после плагинов — заменяет стартовые ресурсы).
pub fn apply(app: &mut App, mut save: SaveData) {
    let data = ShipData::bundled();
    // Старые сохранения: Корпус — в купленные корабли.
    save.ship.migrate(&data);
    if let Ok(game) = game_data::GameData::bundled() {
        save.roster.forget_removed(&game);
    }
    let away = now().saturating_sub(save.saved_at);
    let _report = offline(&mut save, &data, &ConvoyData::bundled(), away);
    app.insert_resource(save.profile)
        .insert_resource(save.progress)
        .insert_resource(save.roster)
        .insert_resource(save.ship)
        .insert_resource(save.tavern)
        .insert_resource(save.convoys)
        .insert_resource(save.contracts)
        .insert_resource(save.abyss)
        .insert_resource(save.expeditions)
        .insert_resource(save.gear)
        .insert_resource(save.boss)
        .insert_resource(save.week_events)
        .insert_resource(save.ruins)
        .insert_resource(save.arena)
        .insert_resource(save.calendar)
        .insert_resource(save.settings)
        .insert_resource(save.shop)
        .insert_resource(save.captain)
        .insert_resource(save.relics)
        .insert_resource(save.pass)
        .insert_resource(save.trials)
        .insert_resource(save.codex)
        .insert_resource(save.drift)
        .insert_resource(save.puzzles)
        .insert_resource(save.fleet)
        .insert_resource(save.deck_life)
        .insert_resource(save.guild);
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, autosave)
        .add_systems(Last, save_on_exit);
}

#[derive(bevy::ecs::system::SystemParam)]
struct State<'w> {
    profile: Res<'w, Profile>,
    progress: Res<'w, Progress>,
    roster: Res<'w, Roster>,
    ship: Res<'w, Ship>,
    tavern: Res<'w, TavernState>,
    convoys: Res<'w, Convoys>,
    contracts: Res<'w, Contracts>,
    abyss: Res<'w, Abyss>,
    expeditions: Res<'w, Expeditions>,
    gear: Res<'w, Gear>,
    boss: Res<'w, WeeklyBoss>,
    week_events: Res<'w, WeekEvents>,
    ruins: Res<'w, Ruins>,
    arena: Res<'w, Arena>,
    calendar: Res<'w, crate::calendar::Calendar>,
    settings: Res<'w, crate::settings::Settings>,
    shop: Res<'w, crate::shop::ShopState>,
    captain: Res<'w, crate::captain::Captain>,
    relics: Res<'w, crate::relics::Relics>,
    pass: Res<'w, crate::pass::CorsairPass>,
    trials: Res<'w, crate::trials::Trials>,
    codex: Res<'w, crate::codex::Codex>,
    drift: Res<'w, crate::drift::StormDrift>,
    puzzles: Res<'w, crate::puzzles::Puzzles>,
    fleet: Res<'w, crate::fleet::FleetProgress>,
    deck_life: Res<'w, crate::deck_life::DeckLife>,
    guild: Res<'w, crate::guild::GuildState>,
}

impl State<'_> {
    fn snapshot(&self) -> SaveData {
        SaveData {
            version: VERSION,
            saved_at: now(),
            profile: self.profile.clone(),
            progress: self.progress.clone(),
            roster: self.roster.clone(),
            ship: self.ship.clone(),
            tavern: self.tavern.clone(),
            convoys: self.convoys.clone(),
            contracts: self.contracts.clone(),
            abyss: self.abyss.clone(),
            expeditions: self.expeditions.clone(),
            gear: self.gear.clone(),
            boss: self.boss.clone(),
            week_events: self.week_events.clone(),
            ruins: self.ruins.clone(),
            arena: self.arena.clone(),
            calendar: self.calendar.clone(),
            settings: self.settings.clone(),
            shop: self.shop.clone(),
            captain: self.captain.clone(),
            relics: self.relics.clone(),
            pass: self.pass.clone(),
            trials: self.trials.clone(),
            codex: self.codex.clone(),
            drift: self.drift.clone(),
            puzzles: self.puzzles.clone(),
            fleet: self.fleet.clone(),
            deck_life: self.deck_life.clone(),
            guild: self.guild.clone(),
        }
    }
}

fn autosave(time: Res<Time>, mut timer: Local<f32>, state: State) {
    *timer += time.delta_secs();
    if *timer >= AUTOSAVE_SECONDS {
        *timer = 0.0;
        write(&state.snapshot());
    }
}

fn save_on_exit(mut exits: MessageReader<AppExit>, state: State) {
    if exits.read().next().is_some() {
        write(&state.snapshot());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::CrewData;
    use crate::menu::MenuData;
    use crate::ship::Build;

    fn fresh() -> SaveData {
        let menu = MenuData::bundled();
        let ship = ShipData::bundled();
        SaveData {
            version: VERSION,
            saved_at: 1000,
            profile: Profile::new(&menu.start),
            progress: Progress {
                cleared: 2,
                ..default()
            },
            roster: Roster::new(&CrewData::bundled()),
            ship: Ship::new(&ship),
            tavern: TavernState::default(),
            convoys: Convoys::default(),
            contracts: Contracts::default(),
            abyss: Abyss::default(),
            expeditions: Expeditions::default(),
            gear: Gear::default(),
            boss: WeeklyBoss::default(),
            week_events: WeekEvents::default(),
            ruins: Ruins::default(),
            arena: Arena::default(),
            calendar: Default::default(),
            settings: Default::default(),
            shop: Default::default(),
            captain: Default::default(),
            relics: Default::default(),
            pass: Default::default(),
            trials: Default::default(),
            codex: Default::default(),
            drift: Default::default(),
            puzzles: Default::default(),
            fleet: Default::default(),
            deck_life: Default::default(),
            guild: Default::default(),
        }
    }

    #[test]
    fn round_trip_keeps_progress() {
        let mut save = fresh();
        save.profile.silver = 777;
        save.roster.recruit("sora");
        let text = serde_json::to_string(&save).unwrap();
        let back: SaveData = serde_json::from_str(&text).unwrap();
        assert_eq!(back.profile.silver, 777);
        assert_eq!(back.progress.cleared, 2);
        assert!(back.roster.owns("sora"));
    }

    #[test]
    fn offline_finishes_build_and_fills_ether() {
        let data = ShipData::bundled();
        let mut save = fresh();
        save.profile.ether_pending = 0.0;
        save.ship.build = Some(Build {
            id: "hold".into(),
            to: 2,
            left: 60.0,
        });
        let report = offline(&mut save, &data, &ConvoyData::bundled(), 600);
        assert!(save.ship.build.is_none());
        assert_eq!(save.ship.level("hold"), 2);
        assert!(save.profile.ether_pending > 0.0);
        assert!(report.contains("Трюм"));
    }

    #[test]
    fn offline_is_capped() {
        let data = ShipData::bundled();
        let mut a = fresh();
        let mut b = fresh();
        offline(&mut a, &data, &ConvoyData::bundled(), OFFLINE_CAP_SECONDS);
        offline(
            &mut b,
            &data,
            &ConvoyData::bundled(),
            OFFLINE_CAP_SECONDS * 10,
        );
        assert_eq!(a.profile.ether_pending, b.profile.ether_pending);
    }
}
