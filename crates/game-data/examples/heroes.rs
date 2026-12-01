//! Вклад героев: насколько отряды с героем сильнее отрядов без него (решение #77 — герои
//! примерно равны). Все четвёрки из героев, все этапы на рекомендуемом уровне, автобой.
//!
//! Запуск: `cargo run -p game-data --example heroes --release -- [боёв на этап] [папка data] [сдвиг уровня]`
//! Сдвиг уровня (например, −3) делает бои труднее: у порога 100% разница между героями не видна.

use std::path::{Path, PathBuf};

use battle_core::{Battle, Outcome, Ship};
use game_data::GameData;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let runs: u64 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(40);
    let dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"));
    let shift: i32 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(0);
    let data = GameData::load_dir(&dir)?;
    let ids: Vec<&str> = data.heroes.iter().map(|h| h.id.as_str()).collect();
    let n = ids.len();

    // Все четвёрки: процент побед по всем этапам.
    let mut teams: Vec<(Vec<usize>, f64)> = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    let team = vec![a, b, c, d];
                    let mut wins = 0u64;
                    let mut total = 0u64;
                    for stage in &data.stages {
                        let enemies = data.stage_enemies(&stage.id)?;
                        let units: Vec<_> = team
                            .iter()
                            .map(|&i| {
                                let level = (stage.recommended_level as i32 + shift).max(1);
                                data.heroes[i].to_unit(level as u32)
                            })
                            .collect();
                        for seed in 0..runs {
                            let mut battle = Battle::new(
                                units.clone(),
                                enemies.clone(),
                                Ship {
                                    broadside_power: 120,
                                },
                                seed,
                            );
                            battle.set_wind(stage.wind);
                            wins += (battle.run_auto(2000) == Some(Outcome::Victory)) as u64;
                            total += 1;
                        }
                    }
                    teams.push((team, wins as f64 / total as f64));
                }
            }
        }
    }
    let all = teams.iter().map(|t| t.1).sum::<f64>() / teams.len() as f64;
    println!(
        "Отрядов: {}, боёв на этап: {runs}; в среднем побед {:.1}%\n",
        teams.len(),
        all * 100.0
    );
    println!(
        "{:<8} {:>10} {:>10} {:>8}",
        "Герой", "с ним", "без него", "вклад"
    );
    let mut rows: Vec<(&str, f64, f64)> = (0..n)
        .map(|h| {
            let avg = |with: bool| {
                let v: Vec<f64> = teams
                    .iter()
                    .filter(|t| t.0.contains(&h) == with)
                    .map(|t| t.1)
                    .collect();
                v.iter().sum::<f64>() / v.len().max(1) as f64
            };
            (ids[h], avg(true), avg(false))
        })
        .collect();
    rows.sort_by(|a, b| (b.1 - b.2).total_cmp(&(a.1 - a.2)));
    for (id, with, without) in rows {
        println!(
            "{id:<8} {:>9.1}% {:>9.1}% {:>+7.1}",
            with * 100.0,
            without * 100.0,
            (with - without) * 100.0
        );
    }
    let start = ["borg", "ren", "kaya", "mei"];
    if let Some((_, wr)) = teams
        .iter()
        .find(|t| t.0.iter().all(|&i| start.contains(&ids[i])))
    {
        println!(
            "\nСтартовый отряд ({}): {:.1}%",
            start.join(", "),
            wr * 100.0
        );
    }
    let mut best = teams.clone();
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("\nЛучшие и худшие отряды:");
    for (team, wr) in best.iter().take(3).chain(best.iter().rev().take(3)) {
        let names: Vec<&str> = team.iter().map(|&i| ids[i]).collect();
        println!("  {:<28} {:.1}%", names.join(", "), wr * 100.0);
    }
    Ok(())
}
