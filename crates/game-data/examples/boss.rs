//! Босс недели: какую долю здоровья босса стартовый отряд снимает за одну попытку.
//!
//! Запуск: `cargo run -p game-data --example boss --release -- [число боёв]`
//! Для каждого босса из `data/boss.json` и нескольких мест в главах: отряд на рекомендуемом уровне
//! этапа, босс — на нём же + `level_offset`, здоровье ×`hp_multiplier`, бой не дольше `turn_limit`
//! ходов. Доля — нанесённый боссу урон к его здоровью (лечение босса не вычитается — как в игре).

use std::path::Path;

use battle_core::{Battle, BattleStats, Ship, Side, UnitDef};
use game_data::GameData;
use serde_json::Value;

const TEAM: [&str; 4] = ["borg", "ren", "kaya", "mei"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runs: u64 = std::env::args()
        .nth(1)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(40);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let data = GameData::load_dir(&dir)?;
    let boss: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("boss.json"))?)?;
    let k = boss["hp_multiplier"].as_f64().unwrap_or(1.0) as f32;
    let limit = boss["turn_limit"].as_u64().unwrap_or(40) as u32;
    let offset = boss["level_offset"].as_i64().unwrap_or(0) as i32;
    println!("босс                  этап    доля за попытку (медиана)");
    for week in boss["weeks"].as_array().into_iter().flatten() {
        let id = week["boss"].as_str().unwrap_or("");
        for stage_id in ["1-5", "2-1", "2-5", "3-1", "3-5", "3-boss"] {
            let stage = data.stages.iter().find(|s| s.id == stage_id).unwrap();
            let level = (stage.recommended_level as i32 + offset).max(1) as u32;
            let team: Vec<UnitDef> = TEAM
                .iter()
                .map(|h| data.hero(h).unwrap().to_unit(stage.recommended_level))
                .collect();
            let mut b_unit = data.enemy(id).unwrap().to_unit(level);
            b_unit.stats.max_hp = (b_unit.stats.max_hp as f32 * k) as u32;
            let mut foes = vec![b_unit];
            for add in week["adds"].as_array().into_iter().flatten() {
                foes.push(data.enemy(add.as_str().unwrap()).unwrap().to_unit(level));
            }
            let mut shares: Vec<f32> = (0..runs)
                .map(|seed| {
                    let mut b = Battle::new(
                        team.clone(),
                        foes.clone(),
                        Ship {
                            broadside_power: 120,
                        },
                        seed,
                    );
                    b.set_turn_limit(Some(limit));
                    let mut stats = BattleStats::new(&b);
                    while b.outcome().is_none() {
                        for e in b.auto_step() {
                            stats.record(&e);
                        }
                    }
                    let boss = b.units().iter().find(|u| u.side == Side::Enemy).unwrap();
                    stats.get(boss.id).taken as f32 / boss.def.stats.max_hp as f32
                })
                .collect();
            shares.sort_by(f32::total_cmp);
            println!(
                "{id:<20} {stage_id:<7} {:>5.1}%",
                shares[shares.len() / 2] * 100.0
            );
        }
    }
    Ok(())
}
