//! Звёзды этапов: сколько длится победа и как часто без павших.
//!
//! Запуск: `cargo run -p game-data --example stars --release -- [число боёв] [прибавка уровня] [префикс этапов]`
//! Стартовый отряд на рекомендуемом уровне этапа (+ прибавка), автобой. Для каждого этапа:
//! доля побед, медиана и 75-й процентиль хода победы (число в кристалле боя) и доля побед без
//! павших. Цель «до хода N» (`goals` в `data/stages.json`) — по медиане: на рекомендуемом уровне третья звезда
//! выходит в половине побед, сильнее отряд — чаще.

use std::path::Path;

use battle_core::{Battle, Outcome, Ship, Side, UnitDef};
use game_data::GameData;

const TEAM: [&str; 4] = ["borg", "ren", "kaya", "mei"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runs: u64 = std::env::args()
        .nth(1)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(120);
    let plus: u32 = std::env::args()
        .nth(2)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(0);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let data = GameData::load_dir(&dir)?;
    println!("этап          побед  медиана  75%  без павших  до хода");
    let only = std::env::args().nth(3).unwrap_or_default();
    for stage in data
        .stages
        .iter()
        .filter(|s| s.id.starts_with(only.as_str()))
    {
        let level = stage.recommended_level + plus;
        let team: Vec<UnitDef> = TEAM
            .iter()
            .map(|id| data.hero(id).expect("герой").to_unit(level))
            .collect();
        let foes = data.stage_enemies(&stage.id).expect("этап");
        let mut turns = Vec::new();
        let mut clean = 0;
        for seed in 0..runs {
            let mut b = Battle::new(
                team.clone(),
                foes.clone(),
                Ship {
                    broadside_power: 120,
                },
                seed,
            );
            b.set_wind(stage.wind);
            let mut n = 0;
            while b.outcome().is_none() && n < 3000 {
                b.auto_step();
                n += 1;
            }
            if b.outcome() == Some(Outcome::Victory) {
                turns.push(b.turn());
                if b.alive(Side::Ally).count() == TEAM.len() {
                    clean += 1;
                }
            }
        }
        turns.sort_unstable();
        let at = |q: f32| {
            turns
                .get(((turns.len() as f32 - 1.0) * q) as usize)
                .copied()
        };
        println!(
            "{:<12} {:>5.0}%  {:>7}  {:>3}  {:>9.0}%  {:?}",
            stage.id,
            turns.len() as f32 / runs as f32 * 100.0,
            at(0.5).unwrap_or(0),
            at(0.75).unwrap_or(0),
            clean as f32 / runs as f32 * 100.0,
            stage.goals.iter().find_map(|g| match g {
                game_data::Goal::Turns { n } => Some(*n),
                _ => None,
            }),
        );
    }
    Ok(())
}
