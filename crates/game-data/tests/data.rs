use battle_core::{Battle, Outcome, Ship};
use game_data::GameData;

const STARTER_TEAM: [&str; 4] = ["borg", "ren", "kaya", "mei"];

fn win_rate(data: &GameData, stage: &str, level: u32, runs: u64) -> f64 {
    let team: Vec<_> = STARTER_TEAM
        .iter()
        .map(|id| data.hero(id).expect("герой есть в данных").to_unit(level))
        .collect();
    let enemies = data.stage_enemies(stage).unwrap();
    let wins = (0..runs)
        .filter(|seed| {
            let mut battle = Battle::new(
                team.clone(),
                enemies.clone(),
                Ship {
                    broadside_power: 120,
                },
                *seed,
            );
            battle.run_auto(500) == Some(Outcome::Victory)
        })
        .count();
    wins as f64 / runs as f64
}

#[test]
fn bundled_data_is_valid() {
    let data = GameData::bundled().expect("данные из data/ корректны");
    assert_eq!(data.heroes.len(), 13);
    for stage in &data.stages {
        assert!(!data.stage_enemies(&stage.id).unwrap().is_empty());
    }
}

#[test]
fn hero_stats_grow_with_level() {
    let data = GameData::bundled().unwrap();
    let ren = data.hero("ren").unwrap();
    let l1 = ren.to_unit(1).stats;
    let l10 = ren.to_unit(10).stats;
    assert_eq!(l10.max_hp, l1.max_hp + ren.growth.max_hp * 9);
    assert!(l10.atk > l1.atk);
}

#[test]
fn unknown_enemy_in_stage_is_rejected() {
    let stages = r#"[{ "id": "x", "name": "x", "enemies": [{ "enemy": "nobody", "level": 1 }] }]"#;
    let err = GameData::from_json("[]", "[]", stages).unwrap_err();
    assert!(err.to_string().contains("nobody"));
}

/// Первый этап должен проходиться стартовой командой почти всегда.
#[test]
fn first_stage_is_beatable_by_starter_team() {
    let data = GameData::bundled().unwrap();
    let rate = win_rate(&data, "1-1", 1, 200);
    assert!(rate >= 0.95, "процент побед на 1-1: {rate}");
}

/// Умение и ульта героя не повторяют друг друга (кроме урона), и ни одно умение или ульта не
/// совпадает по набору эффектов с чужими — у каждого героя свой почерк.
#[test]
fn hero_abilities_do_not_repeat() {
    use battle_core::Effect;
    let data = GameData::bundled().unwrap();
    let kind = |e: &battle_core::TargetedEffect| -> String {
        match e.effect {
            Effect::Status { status, .. } => format!("status:{status:?}"),
            other => format!("{other:?}")
                .split([' ', '{'])
                .next()
                .unwrap()
                .to_string(),
        }
    };
    let mut seen = std::collections::HashMap::new();
    for h in &data.heroes {
        let special = |a: &battle_core::Ability| -> std::collections::BTreeSet<String> {
            a.effects
                .iter()
                .map(kind)
                .filter(|k| k != "Damage")
                .collect()
        };
        let (skill, ult) = (special(&h.skill), special(&h.ultimate));
        let shared: Vec<_> = skill.intersection(&ult).collect();
        assert!(
            shared.is_empty(),
            "{}: умение и ульта повторяют {shared:?}",
            h.id
        );
        for (slot, a) in [("skill", &h.skill), ("ultimate", &h.ultimate)] {
            let mut sig: Vec<String> = a
                .effects
                .iter()
                .map(|e| format!("{}@{:?}", kind(e), e.target))
                .collect();
            sig.sort();
            if let Some(other) = seen.insert(sig.clone(), format!("{}.{slot}", h.id)) {
                panic!("{}.{slot} повторяет {other}: {sig:?}", h.id);
            }
        }
    }
}

/// «Грозовой вальс» Рэна: по одному удару каждому живому врагу, самый раненый — последним.
#[test]
fn ren_waltz_hits_every_enemy_once_weakest_last() {
    use battle_core::{Event, Side};
    let data = GameData::bundled().unwrap();
    let team = vec![data.hero("ren").unwrap().to_unit(10)];
    let enemies = data.stage_enemies("1-3").unwrap();
    let mut battle = Battle::new(team, enemies, Ship { broadside_power: 120 }, 7);
    let foes: Vec<_> = battle.alive(Side::Enemy).map(|u| u.id).collect();
    assert!(foes.len() >= 3);
    // Раненый — не первый по порядку, чтобы порядок что-то проверял.
    let weakest = foes[1];
    let hp = battle.unit(weakest).def.stats.max_hp;
    battle.set_hp(weakest, hp * 3 / 10);
    let ren = battle.alive(Side::Ally).next().unwrap().id;
    battle.fill_energy(ren);
    let events = battle.use_ultimate(ren, None).unwrap();
    let hits: Vec<_> = events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { source: Some(s), target, .. } if s == ren => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), foes.len(), "{hits:?}");
    assert!(foes.iter().all(|f| hits.contains(f)));
    assert_eq!(hits.last(), Some(&weakest));
}
