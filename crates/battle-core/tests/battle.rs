use battle_core::*;

fn ability(name: &str, effects: Vec<(Target, Effect)>) -> Ability {
    Ability {
        name: name.into(),
        effects: effects
            .into_iter()
            .map(|(target, effect)| TargetedEffect { target, effect })
            .collect(),
        cooldown: 0,
        charge: false,
        break_at: None,
        aim: Aim::Line,
        reach: Reach::Melee,
    }
}

fn hit(multiplier: f32) -> Ability {
    ability(
        "Удар",
        vec![(Target::SingleEnemy, Effect::Damage { multiplier })],
    )
}

fn unit(id: &str, element: Element, hp: u32, atk: u32, spd: u32) -> UnitDef {
    UnitDef {
        id: id.into(),
        name: id.into(),
        element,
        role: None,
        stats: Stats {
            max_hp: hp,
            atk,
            def: 50,
            spd,
        },
        basic: hit(1.0),
        skill: None,
        ultimate: None,
        passive: None,
        mods: Default::default(),
    }
}

/// Мешок с песком: очень медленный и живучий враг, чтобы союзник ходил много раз подряд.
fn sandbag() -> UnitDef {
    unit("sandbag", Element::Steel, 1_000_000, 1, 1)
}

const SHIP: Ship = Ship {
    broadside_power: 100,
};

fn count_turns(events: &[Event], id: UnitId) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::TurnStarted { unit } if *unit == id))
        .count()
}

#[test]
fn faster_unit_acts_twice_as_often() {
    let fast = unit("fast", Element::Wind, 100_000, 1, 200);
    let slow = unit("slow", Element::Wind, 100_000, 1, 100);
    let battle = Battle::new(vec![fast], vec![slow], SHIP, 1);

    let order = battle.turn_order_preview(12);
    let fast_turns = order.iter().filter(|id| **id == UnitId(0)).count();
    assert_eq!(fast_turns, 8, "порядок ходов: {order:?}");

    // Реальный бой совпадает с предпросмотром.
    let mut battle = battle;
    let mut events = vec![Event::TurnStarted {
        unit: battle.current().unwrap(),
    }];
    for _ in 0..11 {
        events.extend(battle.act(Action::basic(None)).unwrap());
    }
    assert_eq!(count_turns(&events, UnitId(0)), 8);
    assert_eq!(count_turns(&events, UnitId(1)), 4);
}

#[test]
fn weakness_increases_damage_by_half() {
    // Ветер сильнее Тумана, против Стали бонуса нет.
    let mut weak_total = 0u64;
    let mut neutral_total = 0u64;
    for seed in 0..500 {
        for (target_element, total) in [
            (Element::Mist, &mut weak_total),
            (Element::Steel, &mut neutral_total),
        ] {
            let attacker = unit("a", Element::Wind, 1000, 100, 200);
            let target = unit("t", target_element, 100_000, 1, 1);
            let mut battle = Battle::new(vec![attacker], vec![target], SHIP, seed);
            let events = battle.act(Action::basic(None)).unwrap();
            let (amount, weakness) = events
                .iter()
                .find_map(|e| match e {
                    Event::Damage {
                        amount,
                        weakness,
                        source: Some(_),
                        ..
                    } => Some((*amount, *weakness)),
                    _ => None,
                })
                .unwrap();
            assert_eq!(weakness, target_element == Element::Mist);
            *total += amount as u64;
        }
    }
    let ratio = weak_total as f64 / neutral_total as f64;
    assert!((1.45..1.55).contains(&ratio), "отношение урона {ratio}");
}

#[test]
fn wind_strengthens_only_its_element() {
    // Попутный ветер стихии атакующего — урон на WIND_BONUS больше; чужой ветер не влияет.
    let total = |wind: Option<Element>| {
        (0..300u64)
            .map(|seed| {
                let attacker = unit("a", Element::Powder, 1000, 100, 200);
                let target = unit("t", Element::Steel, 100_000, 1, 1);
                let mut battle = Battle::new(vec![attacker], vec![target], SHIP, seed);
                battle.set_wind(wind);
                let events = battle.act(Action::basic(None)).unwrap();
                events
                    .iter()
                    .find_map(|e| match e {
                        Event::Damage {
                            amount,
                            source: Some(_),
                            ..
                        } => Some(*amount as u64),
                        _ => None,
                    })
                    .unwrap()
            })
            .sum::<u64>()
    };
    let calm = total(None);
    let ratio = total(Some(Element::Powder)) as f64 / calm as f64;
    let want = 1.0 + WIND_BONUS as f64;
    assert!(
        (want - 0.02..want + 0.02).contains(&ratio),
        "отношение урона {ratio}"
    );
    assert_eq!(total(Some(Element::Wind)), calm);
}

#[test]
fn wind_shifts_after_a_while() {
    let a = unit("a", Element::Wind, 100_000, 1, 100);
    let b = unit("b", Element::Wind, 100_000, 1, 100);
    let mut battle = Battle::new(vec![a], vec![b], SHIP, 3);
    battle.set_wind(Some(Element::Steel));
    let mut events = Vec::new();
    while battle.turn() < WIND_SHIFT_TURNS + 1 {
        events.extend(battle.auto_step());
    }
    let changes: Vec<Element> = events
        .iter()
        .filter_map(|e| match e {
            Event::WindChanged { wind, by: None } => Some(*wind),
            _ => None,
        })
        .collect();
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert_ne!(changes[0], Element::Steel);
    assert_eq!(battle.wind(), Some(changes[0]));
}

#[test]
fn seize_wind_picks_the_squad_majority() {
    let mut lira = unit("lira", Element::Mist, 1000, 1, 300);
    lira.basic = ability("Манёвр", vec![(Target::Myself, Effect::SeizeWind)]);
    let powder = unit("p", Element::Powder, 1000, 1, 1);
    let mut battle = Battle::new(vec![lira, powder.clone(), powder], vec![sandbag()], SHIP, 1);
    let events = battle.act(Action::basic(None)).unwrap();
    assert!(events.iter().any(|e| matches!(
        e,
        Event::WindChanged {
            wind: Element::Powder,
            by: Some(_)
        }
    )));
    assert_eq!(battle.wind(), Some(Element::Powder));
}

/// Враг с ударом-замахом по всем: умение готово сразу, первый ход — замах.
fn charger(hp: u32) -> UnitDef {
    let mut boss = unit("boss", Element::Steel, hp, 50, 100);
    boss.skill = Some(Ability {
        charge: true,
        ..ability(
            "Таран",
            vec![(Target::AllEnemies, Effect::Damage { multiplier: 3.0 })],
        )
    });
    boss
}

#[test]
fn charged_skill_hits_on_the_next_turn() {
    let hero = unit("hero", Element::Wind, 100_000, 1, 10);
    let mut battle = Battle::new(vec![hero], vec![charger(100_000)], SHIP, 1);
    let mut events = Vec::new();
    while !events.iter().any(|e| {
        matches!(
            e,
            Event::Damage {
                target: UnitId(0),
                ..
            }
        )
    }) {
        events.extend(battle.auto_step());
    }
    let charged = events
        .iter()
        .position(|e| matches!(e, Event::Charging { .. }));
    let hit = events.iter().position(|e| {
        matches!(
            e,
            Event::Damage {
                target: UnitId(0),
                ..
            }
        )
    });
    assert!(charged.is_some() && charged < hit, "{events:?}");
}

#[test]
fn enough_damage_breaks_the_charge() {
    // Герой бьёт сильно и часто: за замах снимает больше порога — замах сорван раньше удара.
    let hero = unit("hero", Element::Wind, 100_000, 5_000, 400);
    let mut battle = Battle::new(vec![hero], vec![charger(100_000)], SHIP, 1);
    let mut events = Vec::new();
    for _ in 0..12 {
        events.extend(battle.auto_step());
    }
    let broken = events
        .iter()
        .position(|e| matches!(e, Event::ChargeBroken { .. }))
        .expect("замах сорван");
    let skill = events.iter().position(|e| {
        matches!(
            e,
            Event::AbilityUsed {
                unit: UnitId(1),
                kind: AbilityKind::Skill,
                ..
            }
        )
    });
    assert!(skill.is_none_or(|s| s > broken), "{events:?}");
}

#[test]
fn skill_fires_on_every_nth_turn() {
    let mut hero = unit("hero", Element::Wind, 1000, 10, 1000);
    hero.skill = Some(Ability {
        cooldown: 3,
        ..hit(2.0)
    });
    let mut battle = Battle::new(vec![hero], vec![sandbag()], SHIP, 1);
    let id = UnitId(0);

    // Перезарядка 3: две обычные атаки, на третьем ходу — умение.
    assert_eq!(
        battle.act(Action::skill(None)),
        Err(BattleError::SkillOnCooldown)
    );
    battle.act(Action::basic(None)).unwrap();
    assert!(!battle.unit(id).skill_ready());
    battle.act(Action::basic(None)).unwrap();
    assert!(battle.unit(id).skill_ready());
    battle.act(Action::skill(None)).unwrap();
    assert_eq!(
        battle.unit(id).skill_cooldown,
        2,
        "после умения перезарядка заново"
    );

    // Автобой сам применяет умение каждый третий ход.
    let kinds: Vec<AbilityKind> = (0..9)
        .flat_map(|_| battle.auto_turn())
        .filter_map(|e| match e {
            Event::AbilityUsed { unit, kind, .. } if unit == id => Some(kind),
            _ => None,
        })
        .collect();
    let skills = kinds.iter().filter(|k| **k == AbilityKind::Skill).count();
    assert_eq!(skills, 3, "за 9 ходов — 3 умения: {kinds:?}");
}

#[test]
fn ultimate_needs_full_energy_and_keeps_the_turn() {
    let mut hero = unit("hero", Element::Wind, 1000, 10, 1000);
    hero.ultimate = Some(hit(5.0));
    let mut battle = Battle::new(vec![hero], vec![sandbag()], SHIP, 1);
    let id = UnitId(0);

    assert_eq!(
        battle.use_ultimate(id, None),
        Err(BattleError::UltimateNotReady)
    );
    for _ in 0..(ENERGY_MAX / ENERGY_BASIC) {
        battle.act(Action::basic(None)).unwrap();
    }
    assert!(battle.unit(id).ultimate_ready());

    let current = battle.current();
    let turn = battle.turn();
    battle.use_ultimate(id, None).unwrap();
    assert_eq!(battle.unit(id).energy, 0);
    assert_eq!(battle.current(), current, "ульта не тратит ход");
    assert_eq!(battle.turn(), turn);
}

#[test]
fn enemies_cannot_use_ultimates() {
    let mut boss = sandbag();
    boss.ultimate = Some(hit(1.0));
    let mut battle = Battle::new(
        vec![unit("hero", Element::Wind, 1000, 10, 100)],
        vec![boss],
        SHIP,
        1,
    );
    assert_eq!(
        battle.use_ultimate(UnitId(1), None),
        Err(BattleError::NotAnAlly)
    );
}

#[test]
fn broadside_fires_after_enough_ally_actions() {
    let hero = unit("hero", Element::Wind, 1000, 1, 1000);
    let mut battle = Battle::new(vec![hero], vec![sandbag()], SHIP, 1);
    let actions_needed = BROADSIDE_MAX.div_ceil(BROADSIDE_PER_ACTION);

    for i in 1..=actions_needed {
        let events = battle.act(Action::basic(None)).unwrap();
        let fired = events.iter().any(|e| matches!(e, Event::BroadsideFired));
        assert_eq!(fired, i == actions_needed, "действие {i}");
        if fired {
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::Damage { source: None, .. }))
            );
        }
    }
    assert_eq!(battle.broadside(), 0);
}

#[test]
fn delay_pushes_enemy_back_and_advance_pulls_ally_forward() {
    let mut navigator = unit("nav", Element::Wind, 1000, 1, 1000);
    navigator.basic = ability(
        "Манёвр",
        vec![
            (Target::SingleEnemy, Effect::Delay { fraction: 0.5 }),
            (Target::Myself, Effect::Advance { fraction: 0.5 }),
        ],
    );
    let enemy = unit("enemy", Element::Steel, 1000, 1, 100);
    let mut battle = Battle::new(vec![navigator], vec![enemy], SHIP, 1);

    let enemy_before = battle.unit(UnitId(1)).action_value;
    battle.act(Action::basic(None)).unwrap();
    // После хода штурмана всё сдвигается к следующему ходу, поэтому сравниваем разницу между бойцами.
    let nav = battle.unit(UnitId(0));
    let en = battle.unit(UnitId(1));
    assert!(en.action_value - nav.action_value > enemy_before - nav.base_action_value());
}

#[test]
fn healing_is_capped_at_max_hp() {
    let mut medic = unit("medic", Element::Mist, 1000, 10, 1000);
    medic.skill = Some(ability(
        "Перевязка",
        vec![(Target::SingleAlly, Effect::Heal { percent: 0.5 })],
    ));
    let mut battle = Battle::new(vec![medic], vec![sandbag()], SHIP, 1);

    let events = battle.act(Action::skill(Some(UnitId(0)))).unwrap();
    assert!(events.contains(&Event::Healed {
        source: UnitId(0),
        target: UnitId(0),
        amount: 0
    }));
    assert_eq!(battle.unit(UnitId(0)).hp, 1000);
}

#[test]
fn defeated_units_never_take_turns() {
    let hero = unit("hero", Element::Wind, 10_000, 1000, 100);
    let weak = unit("weak", Element::Mist, 1, 1, 50);
    let other = unit("other", Element::Steel, 100_000, 1, 50);
    let mut battle = Battle::new(vec![hero], vec![weak, other], SHIP, 1);

    let mut events = Vec::new();
    for _ in 0..20 {
        events.extend(
            battle
                .act(Action::basic(Some(UnitId(1))))
                .unwrap_or_default(),
        );
    }
    let defeated_at = events
        .iter()
        .position(|e| *e == Event::Defeated { unit: UnitId(1) })
        .expect("слабый враг повержен");
    assert_eq!(count_turns(&events[defeated_at..], UnitId(1)), 0);
}

#[test]
fn victory_ends_the_battle() {
    let hero = unit("hero", Element::Wind, 10_000, 10_000, 100);
    let mut battle = Battle::new(
        vec![hero],
        vec![unit("e", Element::Mist, 10, 1, 50)],
        SHIP,
        1,
    );
    let events = battle.act(Action::basic(None)).unwrap();
    assert!(events.contains(&Event::BattleEnded {
        outcome: Outcome::Victory
    }));
    assert_eq!(battle.outcome(), Some(Outcome::Victory));
    assert_eq!(battle.current(), None);
    assert_eq!(
        battle.act(Action::basic(None)),
        Err(BattleError::BattleOver)
    );
}

#[test]
fn auto_battle_is_deterministic_for_the_same_seed() {
    let team = || {
        vec![
            unit("a", Element::Wind, 1000, 90, 110),
            unit("b", Element::Steel, 1200, 80, 100),
        ]
    };
    let foes = || {
        vec![
            unit("x", Element::Mist, 900, 70, 105),
            unit("y", Element::Powder, 900, 70, 95),
        ]
    };

    let run = |seed| {
        let mut battle = Battle::new(team(), foes(), SHIP, seed);
        let mut log = Vec::new();
        for _ in 0..1000 {
            if battle.outcome().is_some() {
                break;
            }
            log.extend(battle.auto_step());
        }
        (battle.outcome(), log)
    };

    let (outcome_a, log_a) = run(99);
    let (outcome_b, log_b) = run(99);
    assert!(outcome_a.is_some(), "бой должен закончиться");
    assert_eq!(outcome_a, outcome_b);
    assert_eq!(log_a, log_b);
}

#[test]
fn energy_rate_speeds_up_ultimates() {
    let mut hero = unit("hero", Element::Wind, 100_000, 10, 200);
    hero.ultimate = Some(hit(3.0));
    let energy_after = |rate: u32| {
        let mut battle = Battle::new(vec![hero.clone()], vec![sandbag()], SHIP, 7);
        battle.set_energy_rate(rate);
        battle.act(Action::basic(None)).unwrap();
        battle.unit(UnitId(0)).energy
    };
    assert_eq!(energy_after(2), energy_after(1) * 2);
}

#[test]
fn hp_and_broadside_can_be_preset() {
    let hero = unit("hero", Element::Wind, 1000, 10, 100);
    let mut battle = Battle::new(vec![hero], vec![sandbag()], SHIP, 3);
    battle.set_hp(UnitId(0), 250);
    assert_eq!(battle.unit(UnitId(0)).hp, 250);
    battle.set_hp(UnitId(0), 0);
    assert_eq!(
        battle.unit(UnitId(0)).hp,
        1,
        "живой боец не может начать с нулём"
    );
    battle.charge_broadside();
    assert_eq!(battle.broadside_charge(), BROADSIDE_MAX);
}

#[test]
fn enemy_heroes_fire_their_ultimates() {
    // Соперник на Арене — такой же герой: ульту жмёт ИИ, как только накопит энергию.
    let mut foe = unit("foe", Element::Wind, 1_000_000, 10, 200);
    foe.ultimate = Some(hit(3.0));
    let ally = unit("ally", Element::Wind, 1_000_000, 1, 100);
    let mut battle = Battle::new(vec![ally], vec![foe], SHIP, 7);
    let mut fired = false;
    for _ in 0..60 {
        let events = battle.auto_step();
        fired |= events.iter().any(|e| {
            matches!(e, Event::AbilityUsed { unit, kind: AbilityKind::Ultimate, .. } if *unit == UnitId(1))
        });
    }
    assert!(fired, "враг с ультой ни разу её не применил");
}

#[test]
fn power_grows_with_stats_and_area_skills() {
    let weak = unit("a", Element::Wind, 1000, 100, 100);
    let mut strong = weak.clone();
    strong.stats.max_hp = 2000;
    assert!(unit_power(&strong) > unit_power(&weak));
    // Умение по всем ценится выше удара по одному.
    let mut single = weak.clone();
    single.skill = Some(Ability {
        cooldown: 2,
        ..hit(2.0)
    });
    let mut area = weak.clone();
    area.skill = Some(Ability {
        cooldown: 2,
        ..ability(
            "Залп",
            vec![(Target::AllEnemies, Effect::Damage { multiplier: 2.0 })],
        )
    });
    assert!(unit_power(&area) > unit_power(&single));
    assert!(ship_power(380) > ship_power(120));
    assert_eq!(
        team_power(&[weak.clone(), weak.clone()]),
        unit_power(&weak) * 2
    );
}

#[test]
fn shield_takes_damage_before_hp_and_breaks() {
    let mut guard = unit("guard", Element::Steel, 1000, 1, 1000);
    guard.skill = Some(ability(
        "Стальная воля",
        vec![(Target::Myself, Effect::Shield { percent: 0.1 })],
    ));
    // Враг бьёт сильно: первый же удар больше щита в 100.
    let brute = unit("brute", Element::Wind, 100_000, 300, 1);
    let mut battle = Battle::new(vec![guard], vec![brute], SHIP, 7);
    battle.set_damage_scale(1.0);

    let events = battle.act(Action::skill(None)).unwrap();
    assert!(events.contains(&Event::Shielded {
        source: UnitId(0),
        target: UnitId(0),
        amount: 100
    }));
    assert_eq!(battle.unit(UnitId(0)).shield, 100);

    let mut events = Vec::new();
    while !events.iter().any(|e| {
        matches!(
            e,
            Event::Damage {
                target: UnitId(0),
                ..
            }
        )
    }) {
        events.extend(battle.auto_step());
    }
    let (amount, absorbed) = events
        .iter()
        .find_map(|e| match e {
            Event::Damage {
                target: UnitId(0),
                amount,
                absorbed,
                ..
            } => Some((*amount, *absorbed)),
            _ => None,
        })
        .unwrap();
    assert!(amount > 100, "удар должен пробить щит: {amount}");
    assert_eq!(absorbed, 100);
    assert_eq!(battle.unit(UnitId(0)).shield, 0);
    assert_eq!(battle.unit(UnitId(0)).hp, 1000 - (amount - absorbed));
    assert!(events.contains(&Event::ShieldBroken { unit: UnitId(0) }));
}

fn with_passive(mut u: UnitDef, passive: Passive) -> UnitDef {
    u.passive = Some(PassiveDef {
        name: "Пассивка".into(),
        passive,
    });
    u
}

#[test]
fn guardian_saves_an_ally_once() {
    // Враг бьёт насмерть; «Не сегодня» спасает один раз, второй удар убивает.
    let medic = with_passive(
        unit("medic", Element::Wind, 1_000_000, 1, 1),
        Passive::Guardian { heal: 0.0 },
    );
    let ally = unit("ally", Element::Wind, 100, 1, 1);
    let brute = unit("brute", Element::Wind, 1_000_000, 10_000, 1000);
    let mut b = Battle::new(vec![medic, ally], vec![brute], SHIP, 1);
    let ally_id = UnitId(1);
    let mut saved = 0;
    for _ in 0..20 {
        if !b.unit(ally_id).is_alive() {
            break;
        }
        let target = Some(ally_id);
        for e in b.act(Action::basic(target)).unwrap() {
            if matches!(e, Event::Saved { unit, .. } if unit == ally_id) {
                saved += 1;
            }
        }
    }
    assert_eq!(saved, 1);
    assert!(!b.unit(ally_id).is_alive());
}

#[test]
fn burn_ticks_on_own_turn_and_ends() {
    let mut pyro = unit("pyro", Element::Powder, 1_000_000, 100, 1000);
    pyro.basic = ability(
        "Поджог",
        vec![(
            Target::SingleEnemy,
            Effect::Status {
                status: StatusKind::Burn,
                turns: 2,
                power: 1.0,
            },
        )],
    );
    let dummy = unit("dummy", Element::Steel, 1_000_000, 1, 100);
    let mut b = Battle::new(vec![pyro], vec![dummy], SHIP, 1);
    let mut events = b.act(Action::basic(None)).unwrap();
    // Поджигатель — до хода мишени, потом молчит.
    let mut guard = 0;
    while b.current() != Some(UnitId(1)) && guard < 100 {
        events.extend(b.act(Action::basic(None)).unwrap());
        guard += 1;
    }
    let burns_before = events
        .iter()
        .filter(|e| matches!(e, Event::Burned { .. }))
        .count();
    assert_eq!(burns_before, 1, "горение жжёт в начале хода цели");
    assert!(b.unit(UnitId(1)).status(StatusKind::Burn).is_some());
}

#[test]
fn mark_is_spent_by_the_next_hit() {
    let mut marker = unit("marker", Element::Mist, 1_000_000, 100, 1000);
    marker.basic = ability(
        "Метка",
        vec![
            (Target::SingleEnemy, Effect::Damage { multiplier: 1.0 }),
            (
                Target::SingleEnemy,
                Effect::Status {
                    status: StatusKind::Mark,
                    turns: 2,
                    power: 0.5,
                },
            ),
        ],
    );
    let mut b = Battle::new(vec![marker], vec![sandbag()], SHIP, 1);
    b.act(Action::basic(None)).unwrap();
    assert!(b.unit(UnitId(1)).status(StatusKind::Mark).is_some());
    let events = b.act(Action::basic(None)).unwrap();
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::StatusEnded {
                status: StatusKind::Mark,
                ..
            }
        )),
        "удар снимает метку"
    );
}

/// Доля ударов врага «по построению», пришедшихся во фронт отряда из `front` мест.
fn front_share(front: usize) -> f32 {
    let (mut hits, mut all) = (0u32, 0u32);
    for seed in 0..20 {
        let allies = (0..4)
            .map(|i| unit(&format!("a{i}"), Element::Steel, 100_000, 1, 1))
            .collect();
        let foe = unit("foe", Element::Steel, 1_000_000, 10, 200);
        let mut battle = Battle::new(allies, vec![foe], SHIP, seed);
        battle.set_front(front);
        for _ in 0..100 {
            for e in battle.auto_step() {
                if let Event::Damage {
                    source: Some(s),
                    target,
                    ..
                } = e
                    && s == UnitId(4)
                {
                    all += 1;
                    hits += (target.0 < front) as u32;
                }
            }
        }
    }
    hits as f32 / all as f32
}

/// Боец фронта попадает под удар в `FRONT_WEIGHT` раз чаще бойца тыла — при любом построении.
#[test]
fn enemies_hit_the_front_more_often() {
    for front in 1..=3 {
        let back = (4 - front) as f32;
        let expected = front as f32 * FRONT_WEIGHT / (front as f32 * FRONT_WEIGHT + back);
        let share = front_share(front);
        assert!((share - expected).abs() < 0.05, "фронт {front}: {share}");
    }
}

/// Умения с целью бьют своего: сильнейшего, танка, поддержку — где бы те ни стояли.
#[test]
fn aimed_abilities_find_their_target() {
    let first_hit = |aim: Aim| {
        let mut tank = unit("tank", Element::Steel, 5000, 10, 1);
        tank.role = Some(Role::Boarder);
        let mut medic = unit("medic", Element::Steel, 1000, 10, 1);
        medic.role = Some(Role::Medic);
        let mut carry = unit("carry", Element::Steel, 1000, 90, 1);
        carry.role = Some(Role::Duelist);
        let mut foe = unit("foe", Element::Steel, 100_000, 10, 200);
        foe.basic.aim = aim;
        let mut battle = Battle::new(vec![tank, medic, carry], vec![foe], SHIP, 7);
        battle.auto_step().into_iter().find_map(|e| match e {
            Event::Damage { target, .. } => Some(target),
            _ => None,
        })
    };
    assert_eq!(first_hit(Aim::Tank), Some(UnitId(0)));
    assert_eq!(first_hit(Aim::Support), Some(UnitId(1)));
    assert_eq!(first_hit(Aim::Strongest), Some(UnitId(2)));
}

/// Бонусы построений: «Стена» бережёт фронт, «Остриё» усиливает удар тыла (по сравнению с «Клином»).
#[test]
fn formation_bonuses_change_damage() {
    // Первый удар в бою при построении `front`: кто ударил и сколько.
    let first_hit = |front: usize, ally_first: bool| {
        let tank = unit("tank", Element::Steel, 100_000, 10, 1);
        let back = unit(
            "back",
            Element::Steel,
            100_000,
            1000,
            if ally_first { 300 } else { 1 },
        );
        let foe = unit(
            "foe",
            Element::Steel,
            100_000,
            1000,
            if ally_first { 1 } else { 200 },
        );
        let mut battle = Battle::new(vec![tank, back], vec![foe], SHIP, 3);
        battle.set_front(front);
        battle.set_front_weight(None);
        battle.auto_step().into_iter().find_map(|e| match e {
            Event::Damage { amount, .. } => Some(amount as f32),
            _ => None,
        })
    };
    let ratio = |a: Option<f32>, b: Option<f32>| a.unwrap() / b.unwrap();
    // Враг бьёт бойца фронта (без линий — самого слабого, это «tank»).
    let wall = ratio(first_hit(3, false), first_hit(2, false));
    assert!((wall - (1.0 - WALL_GUARD)).abs() < 0.01, "стена {wall}");
    // Боец на 2-м месте в «Острие» — в тылу.
    let spear = ratio(first_hit(1, true), first_hit(2, true));
    assert!((spear - (1.0 + SPEAR_POWER)).abs() < 0.01, "остриё {spear}");
}

#[test]
fn battle_stats_add_up_without_overkill() {
    // Щитоносец вешает щит всем своим, поджигатель жжёт: щит, горение и залп — в счёт.
    let mut shielder = unit("shielder", Element::Steel, 3000, 60, 100);
    shielder.basic = ability(
        "Щит",
        vec![
            (Target::SingleEnemy, Effect::Damage { multiplier: 0.5 }),
            (Target::AllAllies, Effect::Shield { percent: 0.1 }),
        ],
    );
    let mut burner = unit("burner", Element::Powder, 2500, 90, 110);
    burner.basic = ability(
        "Огонь",
        vec![
            (Target::SingleEnemy, Effect::Damage { multiplier: 1.0 }),
            (
                Target::SingleEnemy,
                Effect::Status {
                    status: StatusKind::Burn,
                    turns: 2,
                    power: 0.3 * 90.0,
                },
            ),
        ],
    );
    let foes = vec![
        unit("a", Element::Wind, 1500, 80, 95),
        unit("b", Element::Wind, 1200, 90, 105),
    ];
    let foe_hp: u32 = foes.iter().map(|f| f.stats.max_hp).sum();
    let mut battle = Battle::new(vec![shielder, burner], foes, SHIP, 7);
    let mut stats = BattleStats::new(&battle);
    let mut n = 0;
    while battle.outcome().is_none() && n < 2000 {
        for e in battle.auto_step() {
            stats.record(&e);
        }
        n += 1;
    }
    assert_eq!(battle.outcome(), Some(Outcome::Victory));
    let ids = |side: Side| -> Vec<UnitId> {
        battle
            .units()
            .iter()
            .filter(|u| u.side == side)
            .map(|u| u.id)
            .collect()
    };
    let sum = |ids: &[UnitId], f: fn(UnitStats) -> u32| -> u32 {
        ids.iter().map(|&id| f(stats.get(id))).sum()
    };
    let (allies, enemies) = (ids(Side::Ally), ids(Side::Enemy));
    // Врагов никто не лечит и не прикрывает: приняли ровно своё здоровье, без перебора.
    assert_eq!(sum(&enemies, |s| s.taken), foe_hp);
    assert_eq!(sum(&allies, |s| s.dealt) + stats.broadside, foe_hp);
    assert_eq!(sum(&enemies, |s| s.dealt), sum(&allies, |s| s.taken));
    assert!(stats.get(allies[0]).healed > 0, "щиты что-то поглотили");
    assert!(stats.get(allies[1]).dealt > 0);
}

#[test]
fn turn_limit_ends_the_battle() {
    let mut battle = Battle::new(
        vec![unit("hero", Element::Wind, 100_000, 1, 100)],
        vec![sandbag()],
        SHIP,
        1,
    );
    battle.set_turn_limit(Some(10));
    let mut n = 0;
    while battle.outcome().is_none() && n < 1000 {
        battle.auto_step();
        n += 1;
    }
    assert_eq!(battle.outcome(), Some(Outcome::Defeat));
    assert!(battle.turn() <= 11, "ход {}", battle.turn());
}

#[test]
fn drain_heals_and_strip_removes_shields() {
    let mut vamp = unit("vamp", Element::Steel, 1000, 100, 1000);
    vamp.basic = ability(
        "Кистень",
        vec![
            (Target::SingleEnemy, Effect::Strip),
            (
                Target::SingleEnemy,
                Effect::Drain {
                    multiplier: 1.0,
                    share: 0.5,
                },
            ),
        ],
    );
    // Быстрый враг ходит первым: вешает себе щит и провокацию.
    let mut guard = unit("guard", Element::Wind, 1_000_000, 1, 3000);
    guard.basic = ability(
        "Строй",
        vec![
            (Target::Myself, Effect::Shield { percent: 0.001 }),
            (
                Target::Myself,
                Effect::Status {
                    status: StatusKind::Taunt,
                    turns: 2,
                    power: 1.0,
                },
            ),
        ],
    );
    let mut battle = Battle::new(vec![vamp], vec![guard], SHIP, 1);
    battle.set_hp(UnitId(0), 500);
    while battle.current() != Some(UnitId(0)) {
        battle.auto_step();
    }
    assert!(battle.unit(UnitId(1)).shield > 0, "щит висит до удара");
    assert!(battle.unit(UnitId(1)).status(StatusKind::Taunt).is_some());
    let events = battle.act(Action::basic(None)).unwrap();
    assert!(battle.unit(UnitId(0)).hp > 500, "вампиризм лечит");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Healed { source, target, .. } if *source == UnitId(0) && *target == UnitId(0)))
    );
    // Щит и провокация на враге снимаются.
    let enemy = battle.unit(UnitId(1));
    assert_eq!(enemy.shield, 0);
    assert!(enemy.status(StatusKind::Taunt).is_none());
}

/// Боец со щитом и эфирным барьером на 5 ходов (как «Вызов» Дрейка) против одного врага.
fn warded_vs(reach: Reach, atk: u32) -> Battle {
    let mut knight = unit("knight", Element::Mist, 1000, 1, 1000);
    knight.skill = Some(ability(
        "Вызов",
        vec![
            (Target::Myself, Effect::Shield { percent: 0.1 }),
            (
                Target::Myself,
                Effect::Status {
                    status: StatusKind::Ward,
                    turns: 5,
                    power: 1.0,
                },
            ),
        ],
    ));
    let mut foe = unit("foe", Element::Wind, 1_000_000, atk, 1);
    foe.basic.reach = reach;
    let mut b = Battle::new(vec![knight], vec![foe], SHIP, 3);
    b.set_damage_scale(1.0);
    b.act(Action::skill(None)).unwrap();
    b
}

/// Ход врага: шагаем, пока он не ударит.
fn foe_strikes(b: &mut Battle) -> Vec<Event> {
    let mut events = Vec::new();
    while !events
        .iter()
        .any(|e| matches!(e, Event::Damage { target: UnitId(0), .. } | Event::Warded { .. }))
    {
        events.extend(b.auto_step());
    }
    events
}

#[test]
fn ward_stops_ranged_and_magic_but_not_melee() {
    for reach in [Reach::Ranged, Reach::Magic] {
        let mut b = warded_vs(reach, 50);
        let events = foe_strikes(&mut b);
        assert!(events.contains(&Event::Warded { unit: UnitId(0) }), "{reach:?}");
        assert_eq!(b.unit(UnitId(0)).hp, 1000);
        assert_eq!(b.unit(UnitId(0)).shield, 100, "щит цел: удар не дошёл");
    }
    let mut b = warded_vs(Reach::Melee, 50);
    let events = foe_strikes(&mut b);
    assert!(!events.iter().any(|e| matches!(e, Event::Warded { .. })));
    assert!(b.unit(UnitId(0)).shield < 100, "ближний удар бьёт в щит");
}

#[test]
fn broken_shield_ends_the_ward() {
    // Ближний удар сильнее щита: щит сбит — барьер гаснет, следующий выстрел проходит.
    let mut b = warded_vs(Reach::Melee, 400);
    let events = foe_strikes(&mut b);
    assert!(events.contains(&Event::ShieldBroken { unit: UnitId(0) }));
    assert!(b.unit(UnitId(0)).status(StatusKind::Ward).is_none());
}

#[test]
fn aether_ward_passive_softens_ranged_hits() {
    let damage = |reach: Reach, passive: bool| {
        let mut knight = unit("knight", Element::Mist, 1_000_000, 1, 1);
        if passive {
            knight = with_passive(knight, Passive::AetherWard { cut: 0.4 });
        }
        let mut foe = unit("foe", Element::Wind, 1_000_000, 200, 1000);
        foe.basic.reach = reach;
        let mut b = Battle::new(vec![knight], vec![foe], SHIP, 11);
        b.set_damage_scale(1.0);
        foe_strikes(&mut b)
            .iter()
            .find_map(|e| match e {
                Event::Damage { target: UnitId(0), amount, .. } => Some(*amount as f32),
                _ => None,
            })
            .unwrap()
    };
    let (plain, cut) = (damage(Reach::Ranged, false), damage(Reach::Ranged, true));
    assert!((cut / plain - 0.6).abs() < 0.02, "дальний удар слабее на 40%: {plain} → {cut}");
    let (plain, same) = (damage(Reach::Melee, false), damage(Reach::Melee, true));
    assert!((same / plain - 1.0).abs() < 0.02, "ближний — как был: {plain} → {same}");
}

#[test]
fn aether_ward_passive_blocks_ranged_while_shielded() {
    let mut knight = with_passive(
        unit("knight", Element::Mist, 1000, 1, 1000),
        Passive::AetherWard { cut: 0.4 },
    );
    knight.skill = Some(ability(
        "Вызов",
        vec![(Target::Myself, Effect::Shield { percent: 0.1 })],
    ));
    let mut foe = unit("foe", Element::Wind, 1_000_000, 50, 1);
    foe.basic.reach = Reach::Ranged;
    let mut b = Battle::new(vec![knight], vec![foe], SHIP, 5);
    b.set_damage_scale(1.0);
    b.act(Action::skill(None)).unwrap();
    let events = foe_strikes(&mut b);
    assert!(events.contains(&Event::Warded { unit: UnitId(0) }));
    assert_eq!(b.unit(UnitId(0)).shield, 100);
}

#[test]
fn fury_grows_with_lost_health() {
    // Формула: 1 + ярость × доля потерянного здоровья.
    assert!((fury_bonus(0.8, 1.0) - 1.0).abs() < 1e-6);
    assert!((fury_bonus(0.8, 0.5) - 1.4).abs() < 1e-6);
    assert!((fury_bonus(0.8, 0.25) - 1.6).abs() < 1e-6);
    // Удар в бою: тот же seed, у раненого на четверть здоровья — ×1.6.
    let strike = |hp: u32| {
        let berserker = with_passive(
            unit("berserker", Element::Steel, 1000, 200, 1000),
            Passive::Fury { rage: 0.8 },
        );
        let mut b = Battle::new(vec![berserker], vec![sandbag()], SHIP, 7);
        b.set_damage_scale(1.0);
        b.set_hp(UnitId(0), hp);
        b.act(Action::basic(None))
            .unwrap()
            .iter()
            .find_map(|e| match e {
                Event::Damage { target: UnitId(1), amount, .. } => Some(*amount as f32),
                _ => None,
            })
            .unwrap()
    };
    let (full, low) = (strike(1000), strike(250));
    assert!((low / full - 1.6).abs() < 0.02, "{full} → {low}");
}

#[test]
fn volley_hits_every_foe_each_wave_and_burning_harder() {
    let (mut burnt, mut plain) = (0u64, 0u64);
    for seed in 0..200 {
        let mut gunner = unit("gunner", Element::Powder, 1_000_000, 100, 1000);
        gunner.basic = ability(
            "Поджог",
            vec![(
                Target::SingleEnemy,
                Effect::Status {
                    status: StatusKind::Burn,
                    turns: 3,
                    power: 0.0,
                },
            )],
        );
        gunner.ultimate = Some(ability(
            "Ливень",
            vec![(
                Target::AllEnemies,
                Effect::Volley {
                    waves: 4,
                    multiplier: 0.25,
                    burning: 2.0,
                },
            )],
        ));
        let foes = vec![sandbag(), sandbag(), sandbag()];
        let mut b = Battle::new(vec![gunner], foes, SHIP, seed);
        b.act(Action::basic(Some(UnitId(1)))).unwrap();
        assert!(b.unit(UnitId(1)).status(StatusKind::Burn).is_some());
        b.fill_energy(UnitId(0));
        let events = b.use_ultimate(UnitId(0), None).unwrap();
        let hits: Vec<(UnitId, u32)> = events
            .iter()
            .filter_map(|e| match e {
                Event::Damage { target, amount, .. } => Some((*target, *amount)),
                _ => None,
            })
            .collect();
        // Волна за волной: каждая проходит по всем врагам по порядку.
        let order: Vec<usize> = hits.iter().map(|(t, _)| t.0).collect();
        assert_eq!(order, [1, 2, 3].repeat(4));
        for (t, amount) in hits {
            match t.0 {
                1 => burnt += amount as u64,
                2 => plain += amount as u64,
                _ => {}
            }
        }
    }
    let ratio = burnt as f64 / plain as f64;
    assert!((1.9..2.1).contains(&ratio), "по горящему ×{ratio}");
}

/// Вихрь (ульта Яроша): каждый оборот проходит по всем врагам, после оборота бьющий лечится
/// долей нанесённого за этот оборот.
#[test]
fn whirl_hits_every_foe_each_spin_and_heals_share_per_spin() {
    let mut berserk = unit("berserk", Element::Steel, 100_000, 100, 1000);
    berserk.ultimate = Some(ability(
        "Мельница",
        vec![(
            Target::AllEnemies,
            Effect::Whirl {
                spins: 4,
                multiplier: 0.4,
                share: 0.5,
            },
        )],
    ));
    let foes = vec![sandbag(), sandbag(), sandbag()];
    let mut b = Battle::new(vec![berserk], foes, SHIP, 3);
    b.set_hp(UnitId(0), 1000);
    b.fill_energy(UnitId(0));
    let events = b.use_ultimate(UnitId(0), None).unwrap();
    let mut order = Vec::new();
    let mut spin_dealt = 0u32;
    let mut heals = Vec::new();
    for e in &events {
        match *e {
            Event::Damage { target, amount, .. } => {
                order.push(target.0);
                spin_dealt += amount;
            }
            Event::Healed {
                target: UnitId(0),
                amount,
                ..
            } => {
                heals.push((amount, spin_dealt));
                spin_dealt = 0;
            }
            _ => {}
        }
    }
    assert_eq!(order, [1, 2, 3].repeat(4));
    assert_eq!(heals.len(), 4, "по лечению на оборот");
    for (healed, dealt) in &heals {
        assert!(*dealt > 0);
        assert_eq!(*healed, (*dealt as f32 * 0.5).round() as u32);
    }
    let total: u32 = heals.iter().map(|h| h.0).sum();
    assert_eq!(b.unit(UnitId(0)).hp, 1000 + total);
}

/// Отряд из двух героев против щупальца, которое хватает первым же ходом.
fn grab_battle(grip_hp: u32, break_at: f32, ally_atk: u32) -> Battle {
    let mut tentacle = unit("tentacle", Element::Mist, grip_hp, 1, 300);
    tentacle.skill = Some(Ability {
        cooldown: 1,
        aim: Aim::Support,
        ..ability(
            "Хватка",
            vec![(Target::SingleEnemy, Effect::Grab { turns: 2, break_at })],
        )
    });
    let mut medic = unit("medic", Element::Wind, 1_000_000, 1, 100);
    medic.role = Some(Role::Medic);
    medic.ultimate = Some(hit(1.0));
    let fighter = unit("fighter", Element::Wind, 1_000_000, ally_atk, 100);
    Battle::new(vec![medic, fighter], vec![tentacle], SHIP, 7)
}

const MEDIC: UnitId = UnitId(0);
const FIGHTER: UnitId = UnitId(1);
const TENTACLE: UnitId = UnitId(2);

#[test]
fn grabbed_unit_skips_two_turns_then_is_freed() {
    let mut battle = grab_battle(1_000_000, 1.0, 1);
    let mut events = Vec::new();
    for _ in 0..12 {
        // Последнего свободного не схватить, сколько бы умение ни срабатывало.
        assert!(battle.unit(FIGHTER).held_by().is_none());
        events.extend(battle.auto_turn());
        if events.iter().any(|e| matches!(e, Event::Freed { .. })) {
            break;
        }
    }
    let grabbed = Event::Grabbed {
        unit: MEDIC,
        by: TENTACLE,
    };
    assert!(events.contains(&grabbed), "события: {events:?}");
    let skipped = events
        .iter()
        .filter(|e| **e == Event::Struggled { unit: MEDIC })
        .count();
    assert_eq!(skipped, 2);
    let acted = events
        .iter()
        .any(|e| matches!(e, Event::AbilityUsed { unit, .. } if *unit == MEDIC));
    assert!(!acted, "схваченный не ходит");
}

#[test]
fn grip_breaks_by_damage_or_death_of_the_holder() {
    for (hp, break_at) in [(1_000_000, 0.0001), (50, 10.0)] {
        let mut battle = grab_battle(hp, break_at, 500);
        battle.auto_turn();
        assert_eq!(battle.holds(TENTACLE), Some(MEDIC));
        let mut events = Vec::new();
        while battle.outcome().is_none() && battle.holds(TENTACLE).is_some() {
            events.extend(battle.auto_turn());
        }
        let freed = Event::Freed {
            unit: MEDIC,
            by: TENTACLE,
        };
        assert!(events.contains(&freed), "события: {events:?}");
    }
}

#[test]
fn ultimate_breaks_out_of_the_grip() {
    let mut battle = grab_battle(1_000_000, 1.0, 1);
    battle.auto_turn();
    assert_eq!(battle.unit(MEDIC).held_by(), Some(TENTACLE));
    battle.fill_energy(MEDIC);
    let events = battle.use_ultimate(MEDIC, None).unwrap();
    assert!(events.iter().any(|e| matches!(e, Event::Freed { .. })));
    assert!(battle.unit(MEDIC).held_by().is_none());
}

#[test]
fn gear_set_and_relic_mods_apply_in_battle() {
    let mut hero = unit("hero", Element::Wind, 1000, 200, 120);
    hero.mods = battle_core::UnitMods {
        start_shield: 0.25,
        start_energy: 30,
        lifesteal: 0.20,
        armor_pen: 0.5,
        dmg_cut: 0.2,
        ..Default::default()
    };
    let enemy = unit("foe", Element::Steel, 1000, 100, 80);
    let mut battle = Battle::new(vec![hero], vec![enemy], SHIP, 42);
    // Стартовый щит и энергия сразу в начале боя.
    assert_eq!(battle.unit(UnitId(0)).shield, 250);
    assert_eq!(battle.unit(UnitId(0)).energy, 30);
    // Снизим HP героя, чтобы проверить вампиризм при атаке.
    battle.set_hp(UnitId(0), 500);
    let events = battle.auto_turn();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Healed { target: UnitId(0), amount, .. } if *amount > 0)),
        "вампиризм должен лечить атакующего: {events:?}"
    );
    assert!(battle.unit(UnitId(0)).hp > 500);
}

#[test]
fn cheat_death_relic_saves_once_with_shield() {
    let mut hero = unit("hero", Element::Mist, 100, 10, 50);
    hero.mods.cheat_death_shield = 0.5;
    let boss = unit("boss", Element::Wind, 1000, 9999, 200);
    let mut battle = Battle::new(vec![hero], vec![boss], SHIP, 7);
    let events = battle.auto_turn();
    assert!(events.iter().any(|e| matches!(e, Event::Saved { unit: UnitId(0), .. })));
    assert_eq!(battle.unit(UnitId(0)).hp, 1);
    assert_eq!(battle.unit(UnitId(0)).shield, 50);
}

#[test]
fn unique_ship_broadsides_and_cannon_mods_trigger() {
    let ally = unit("a", Element::Wind, 1000, 50, 120);
    let foe = sandbag();
    let mut battle = Battle::new(vec![ally], vec![foe], SHIP, 13);
    battle.set_ship_special(
        battle_core::BroadsideKind::IronRamShield,
        battle_core::CannonMod::Incendiary,
    );
    battle.charge_broadside();
    let events = battle.auto_turn();
    assert!(events.iter().any(|e| matches!(e, Event::BroadsideFired)));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Shielded { target: UnitId(0), .. })),
        "Левиафан даёт щит отряду при залпе"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::StatusApplied {
                unit: UnitId(1),
                status: StatusKind::Burn,
                ..
            }
        )),
        "Зажигательные орудия поджигают врагов"
    );
}
