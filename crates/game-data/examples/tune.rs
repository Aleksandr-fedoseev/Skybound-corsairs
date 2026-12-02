//! Подбор уровней врагов новых этапов: стартовый отряд на рекомендуемом уровне этапа должен
//! брать бой в 80% автобоёв. Ищется общий сдвиг уровней врагов этапа.
//!
//! Запуск: `cargo run -p game-data --example tune --release -- <боёв> <префиксы этапов через запятую>`
//! Например: `-- 60 4-,5-`. Последней строкой — `RESULT {"4-1": [уровни врагов], …}`.

use std::path::Path;

use battle_core::{Battle, Outcome, Ship, UnitDef};
use game_data::GameData;

const TEAM: [&str; 4] = ["borg", "ren", "kaya", "mei"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runs: u64 = std::env::args()
        .nth(1)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(60);
    let prefixes: Vec<String> = std::env::args()
        .nth(2)
        .unwrap_or_default()
        .split(',')
        .map(String::from)
        .collect();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let data = GameData::load_dir(&dir)?;
    let mut result = serde_json::Map::new();
    for stage in data
        .stages
        .iter()
        .filter(|s| prefixes.iter().any(|p| s.id.starts_with(p.as_str())))
    {
        let team: Vec<UnitDef> = TEAM
            .iter()
            .map(|h| data.hero(h).unwrap().to_unit(stage.recommended_level))
            .collect();
        let rate = |shift: i32| -> f64 {
            let foes: Vec<UnitDef> = stage
                .enemies
                .iter()
                .map(|e| {
                    let level = (e.level as i32 + shift).max(1) as u32;
                    data.enemy(&e.enemy).unwrap().to_unit(level)
                })
                .collect();
            let wins = (0..runs)
                .filter(|&seed| {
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
                    b.outcome() == Some(Outcome::Victory)
                })
                .count();
            wins as f64 / runs as f64
        };
        let (mut lo, mut hi) = (-40i32, 60i32);
        while lo < hi {
            let mid = (lo + hi + 1).div_euclid(2);
            if rate(mid) >= 0.8 {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let levels: Vec<u32> = stage
            .enemies
            .iter()
            .map(|e| (e.level as i32 + lo).max(1) as u32)
            .collect();
        println!(
            "{:<8} рек. {:>2} · сдвиг {lo:+} · уровни врагов {:?} · побед {:.0}%",
            stage.id,
            stage.recommended_level,
            levels,
            rate(lo) * 100.0
        );
        result.insert(stage.id.clone(), serde_json::json!(levels));
    }
    println!("RESULT {}", serde_json::Value::Object(result));
    Ok(())
}
