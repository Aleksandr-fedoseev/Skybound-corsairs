//! Вклад героев: насколько отряды с героем сильнее отрядов без него (решение #77 — герои
//! примерно равны). Все четвёрки из героев, все этапы на рекомендуемом уровне, автобой.
//! Место в отряде важно (фронт и тыл), поэтому каждая четвёрка — в лучшем из 24 порядков,
//! как её расставит внимательный игрок.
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

    // Все четвёрки: процент побед по всем этапам в лучшем порядке.
    let mut sets: Vec<Vec<usize>> = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    sets.push(vec![a, b, c, d]);
                }
            }
        }
    }
    let play = |order: &[usize]| -> f64 {
        let mut wins = 0u64;
        let mut total = 0u64;
        for stage in &data.stages {
            let enemies = data.stage_enemies(&stage.id).expect("враги этапа");
            let level = (stage.recommended_level as i32 + shift).max(1) as u32;
            let units: Vec<_> = order
                .iter()
                .map(|&i| data.heroes[i].to_unit(level))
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
        wins as f64 / total as f64
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let teams: Vec<(Vec<usize>, f64)> = std::thread::scope(|s| {
        let handles: Vec<_> = sets
            .chunks(sets.len().div_ceil(threads))
            .map(|chunk| {
                let play = &play;
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|team| {
                            permutations(team)
                                .into_iter()
                                .map(|o| {
                                    let wr = play(&o);
                                    (o, wr)
                                })
                                .max_by(|a, b| a.1.total_cmp(&b.1))
                                .expect("порядки есть")
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("поток"))
            .collect()
    });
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
    if let Some((order, wr)) = teams
        .iter()
        .find(|t| t.0.iter().all(|&i| start.contains(&ids[i])))
    {
        let names: Vec<&str> = order.iter().map(|&i| ids[i]).collect();
        println!(
            "\nСтартовый отряд, лучший порядок ({}): {:.1}%",
            names.join(", "),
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

fn permutations(team: &[usize]) -> Vec<Vec<usize>> {
    if team.len() <= 1 {
        return vec![team.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..team.len() {
        let mut rest = team.to_vec();
        let first = rest.remove(i);
        for mut p in permutations(&rest) {
            p.insert(0, first);
            out.push(p);
        }
    }
    out
}
