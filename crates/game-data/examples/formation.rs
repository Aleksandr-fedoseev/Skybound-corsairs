//! Влияет ли место в отряде на бой: все четвёрки героев во всех 24 порядках, все этапы, автобой.
//! Для каждого героя на каждом месте — процент побед, выживание, урон по нему и кто гибнет первым.
//! Шум для сравнения: тот же отряд в одном порядке, но 24 разных набора seed.
//!
//! Запуск: `cargo run -p game-data --example formation --release -- [боёв на этап] [сдвиг уровня] [отряд|all] [фронт]`
//! Отряд (например, `borg,ren,kaya,mei`; `all` — все) — только он, с процентом побед каждого из
//! 24 порядков. Фронт — построение: сколько первых мест во фронте (по умолчанию 2).

use std::path::Path;

use battle_core::{Battle, Event, Outcome, Ship, Side};
use game_data::GameData;

/// Итог одного порядка отряда: по месту 0..4.
#[derive(Clone, Default)]
struct Tally {
    battles: u64,
    wins: u64,
    alive: [u64; 4],
    first_down: [u64; 4],
    taken: [u64; 4],
}

impl Tally {
    fn win(&self) -> f64 {
        self.wins as f64 / self.battles as f64
    }
}

/// Отряд: состав, средний % побед, разброс порядков, разброс шума, лучший и худший порядок.
type Spread = (
    Vec<usize>,
    f64,
    f64,
    f64,
    (Vec<usize>, f64),
    (Vec<usize>, f64),
);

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

fn play(
    data: &GameData,
    order: &[usize],
    front: usize,
    runs: u64,
    shift: i32,
    seed_base: u64,
) -> Tally {
    let mut t = Tally::default();
    for stage in &data.stages {
        let enemies = data.stage_enemies(&stage.id).unwrap();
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
                seed_base + seed,
            );
            battle.set_wind(stage.wind);
            battle.set_front(front);
            let mut first = None;
            for _ in 0..2000 {
                if battle.outcome().is_some() {
                    break;
                }
                for e in battle.auto_step() {
                    match e {
                        Event::Defeated { unit } if unit.0 < 4 && first.is_none() => {
                            first = Some(unit.0)
                        }
                        Event::Damage {
                            target,
                            amount,
                            absorbed,
                            ..
                        } if target.0 < 4 => t.taken[target.0] += (amount - absorbed) as u64,
                        _ => {}
                    }
                }
            }
            t.battles += 1;
            t.wins += (battle.outcome() == Some(Outcome::Victory)) as u64;
            for u in battle.units().iter().filter(|u| u.side == Side::Ally) {
                t.alive[u.id.0] += u.is_alive() as u64;
            }
            if let Some(s) = first {
                t.first_down[s] += 1;
            }
        }
    }
    t
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let runs: u64 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(10);
    let shift: i32 = args.next().map(|s| s.parse()).transpose()?.unwrap_or(-2);
    let only: Option<String> = args.next().filter(|t| t != "all");
    let front: usize = args.next().map(|s| s.parse()).transpose()?.unwrap_or(2);
    let data = GameData::load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"))?;
    let ids: Vec<&str> = data.heroes.iter().map(|h| h.id.as_str()).collect();
    let n = ids.len();

    // Задания: (отряд, порядок, seed). Порядки — 24 перестановки; шум — 24 seed-набора на порядке «как есть».
    let mut teams = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    teams.push(vec![a, b, c, d]);
                }
            }
        }
    }
    if let Some(only) = &only {
        let want: Vec<&str> = only.split(',').collect();
        teams.retain(|t| t.iter().all(|&i| want.contains(&ids[i])));
    }
    let mut jobs: Vec<(usize, Vec<usize>, u64, bool)> = Vec::new();
    for (ti, team) in teams.iter().enumerate() {
        for p in permutations(team) {
            jobs.push((ti, p, 0, false));
        }
        for k in 0..24u64 {
            jobs.push((ti, team.clone(), 1_000_000 * (k + 1), true));
        }
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let results: Vec<Tally> = std::thread::scope(|s| {
        let chunks: Vec<_> = jobs
            .chunks(jobs.len().div_ceil(threads))
            .map(|chunk| {
                let data = &data;
                s.spawn(move || {
                    chunk
                        .iter()
                        .map(|(_, order, seed, _)| play(data, order, front, runs, shift, *seed))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        chunks.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });

    println!(
        "Отрядов: {}, порядков: {}, боёв на этап: {runs}, сдвиг уровня: {shift}, во фронте: {front}\n",
        teams.len(),
        teams.len() * 24
    );

    // Герой × место.
    let mut by = vec![
        [
            Tally::default(),
            Tally::default(),
            Tally::default(),
            Tally::default()
        ];
        n
    ];
    let mut slot_total = [
        Tally::default(),
        Tally::default(),
        Tally::default(),
        Tally::default(),
    ];
    for ((_, order, _, null), t) in jobs.iter().zip(&results) {
        if *null {
            continue;
        }
        for (slot, &h) in order.iter().enumerate() {
            for acc in [&mut by[h][slot], &mut slot_total[slot]] {
                acc.battles += t.battles;
                acc.wins += t.wins;
                acc.alive[0] += t.alive[slot];
                acc.first_down[0] += t.first_down[slot];
                acc.taken[0] += t.taken[slot];
            }
        }
    }
    let row = |name: &str, cells: &[Tally; 4], f: &dyn Fn(&Tally) -> f64| {
        let v: Vec<f64> = cells.iter().map(f).collect();
        let spread =
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
        println!(
            "  {name:<6} {:>7.1} {:>7.1} {:>7.1} {:>7.1}   разброс {:.1}",
            v[0], v[1], v[2], v[3], spread
        );
    };
    let pct = |x: u64, t: &Tally| x as f64 / t.battles as f64 * 100.0;
    println!("Победы, % (место 1..4):");
    for h in 0..n {
        row(ids[h], &by[h], &|t| t.win() * 100.0);
    }
    println!("\nГерой жив в конце боя, %:");
    for h in 0..n {
        row(ids[h], &by[h], &|t| pct(t.alive[0], t));
    }
    println!("\nГерой погиб первым из отряда, % боёв:");
    for h in 0..n {
        row(ids[h], &by[h], &|t| pct(t.first_down[0], t));
    }
    println!("\nПолучено урона за бой (здоровья):");
    for h in 0..n {
        row(ids[h], &by[h], &|t| t.taken[0] as f64 / t.battles as f64);
    }
    println!("\nВсе герои вместе по месту:");
    row("побед%", &slot_total, &|t| t.win() * 100.0);
    row("жив%", &slot_total, &|t| pct(t.alive[0], t));
    row("1-й↓%", &slot_total, &|t| pct(t.first_down[0], t));
    row("урон", &slot_total, &|t| {
        t.taken[0] as f64 / t.battles as f64
    });

    // Разброс внутри отряда: лучший порядок минус худший, против шума seed.
    println!(
        "\nОтряд: лучший и худший порядок (п.п.) против шума — тот же порядок с другими seed:"
    );
    let mut spreads: Vec<Spread> = Vec::new();
    for (ti, team) in teams.iter().enumerate() {
        let pick = |null: bool| -> Vec<(Vec<usize>, f64)> {
            jobs.iter()
                .zip(&results)
                .filter(|((t, _, _, nl), _)| *t == ti && *nl == null)
                .map(|((_, o, _, _), r)| (o.clone(), r.win() * 100.0))
                .collect()
        };
        let orders = pick(false);
        let noise = pick(true);
        let range = |v: &[(Vec<usize>, f64)]| {
            let w: Vec<f64> = v.iter().map(|x| x.1).collect();
            w.iter().cloned().fold(f64::MIN, f64::max) - w.iter().cloned().fold(f64::MAX, f64::min)
        };
        let best = orders.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let worst = orders.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let mean = orders.iter().map(|x| x.1).sum::<f64>() / 24.0;
        spreads.push((
            team.clone(),
            mean,
            range(&orders),
            range(&noise),
            best.clone(),
            worst.clone(),
        ));
    }
    spreads.sort_by(|a, b| b.2.total_cmp(&a.2));
    let names = |o: &[usize]| o.iter().map(|&i| ids[i]).collect::<Vec<_>>().join(",");
    for (team, mean, r, noise, best, worst) in &spreads {
        println!(
            "  {:<24} среднее {:>5.1}%  порядки {:>4.1}  шум {:>4.1}   лучший {} {:.1}  худший {} {:.1}",
            names(team),
            mean,
            r,
            noise,
            names(&best.0),
            best.1,
            names(&worst.0),
            worst.1
        );
    }
    if only.is_some() {
        println!("\nВсе порядки:");
        let mut all: Vec<_> = jobs
            .iter()
            .zip(&results)
            .filter(|(j, _)| !j.3)
            .map(|(j, r)| (names(&j.1), r.win() * 100.0))
            .collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (o, w) in all {
            println!("  {o:<24} {w:.1}%");
        }
    }
    let avg = |f: fn(&Spread) -> f64| spreads.iter().map(f).sum::<f64>() / spreads.len() as f64;
    println!(
        "\nВ среднем по отрядам: разброс порядков {:.1} п.п., разброс шума {:.1} п.п.",
        avg(|s| s.2),
        avg(|s| s.3)
    );
    Ok(())
}
