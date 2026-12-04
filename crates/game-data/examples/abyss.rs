//! Уровни врагов Бездны: порог стартового отряда (80% побед автобоем) растёт ровно, `PER_FLOOR`
//! уровня за этаж, босс — на `BOSS_PLUS` уровней выше соседних этажей.
//!
//! Запуск: `cargo run -p game-data --example abyss --release -- [боёв] [этажей]`
//! Печатает этажи и строку `"levels": […]` для `data/abyss.json`.

use std::path::Path;

use battle_core::{Battle, Outcome, Ship, UnitDef};
use game_data::GameData;
use game_data::abyss::AbyssFloors;
use game_data::themes::Themes;

const TEAM: [&str; 4] = ["borg", "ren", "kaya", "mei"];
const PER_FLOOR: f32 = 0.6;
const BOSS_PLUS: u32 = 3;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arg = |i: usize, default: u32| -> Result<u32, std::num::ParseIntError> {
        std::env::args().nth(i).map_or(Ok(default), |s| s.parse())
    };
    let (runs, count) = (arg(1, 300)? as u64, arg(2, 80)?);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let data = GameData::load_dir(&dir)?;
    let floors: AbyssFloors =
        serde_json::from_str(&std::fs::read_to_string(dir.join("abyss.json"))?)?;
    let themes = Themes::parse(&std::fs::read_to_string(dir.join("themes.json"))?)?;

    let mut levels = Vec::new();
    for floor in 1..=count {
        let boss = if floors.is_boss(floor) { BOSS_PLUS } else { 0 };
        let squad = 1 + ((floor - 1) as f32 * PER_FLOOR) as u32 + boss;
        let team: Vec<UnitDef> = TEAM
            .iter()
            .map(|id| data.hero(id).expect("герой").to_unit(squad))
            .collect();
        // Доля побед и медиана хода победы.
        let fight = |level: u32| -> (f64, u32) {
            let foes: Vec<UnitDef> = floors
                .enemies_at(floor, level, &themes)
                .iter()
                .map(|(id, l)| data.enemy(id).expect("враг").to_unit(*l))
                .collect();
            let mut turns: Vec<u32> = (0..runs)
                .filter_map(|seed| {
                    let ship = Ship {
                        broadside_power: 120,
                    };
                    let mut b = Battle::new(team.clone(), foes.clone(), ship, seed);
                    let mut n = 0;
                    while b.outcome().is_none() && n < 3000 {
                        b.auto_step();
                        n += 1;
                    }
                    (b.outcome() == Some(Outcome::Victory)).then(|| b.turn())
                })
                .collect();
            turns.sort_unstable();
            let median = turns.get(turns.len() / 2).copied().unwrap_or(0);
            (turns.len() as f64 / runs as f64, median)
        };
        let (mut lo, mut hi) = (1u32, 300u32);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if fight(mid).0 >= 0.8 {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let (rate, median) = fight(lo);
        println!(
            "этаж {floor:>3} · отряд {squad:>2} · враги {lo:>3} · побед {:.0}% · ходов {median}",
            rate * 100.0
        );
        levels.push(lo);
    }
    println!("\"levels\": {levels:?}");
    Ok(())
}
