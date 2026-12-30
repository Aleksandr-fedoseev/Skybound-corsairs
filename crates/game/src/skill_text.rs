//! Описание умений для игрока (решение #128): собирается из эффектов умения в `data/`,
//! поэтому числа всегда совпадают с боем — с учётом уровня умения и звёзд героя.

use battle_core::{
    Ability, Aim, DAMAGE_SCALE, Effect, Passive, PassiveDef, StatusKind, Target, WIND_BONUS,
};

/// Обычная атака, умение или ульта.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Basic,
    Skill,
    Ultimate,
}

impl Kind {
    pub fn from_index(i: usize) -> Self {
        match i {
            0 => Kind::Basic,
            1 => Kind::Skill,
            _ => Kind::Ultimate,
        }
    }
}

/// Когда срабатывает: «Обычная атака · каждый ход».
pub fn when(kind: Kind, ability: &Ability) -> String {
    match kind {
        Kind::Basic => "Обычная атака\nНа каждом ходу, копит энергию ульты".into(),
        Kind::Skill => format!(
            "Умение\nСрабатывает само на каждом {}-м ходу героя",
            ability.cooldown.max(1)
        ),
        Kind::Ultimate => {
            "Ульта\nКогда энергия полна, рамка карточки золотая — нажмите её в бою".into()
        }
    }
}

fn pct(x: f32) -> u32 {
    (x * 100.0).round() as u32
}

/// Доля здоровья от лечения и щитов: в бою они умножаются на темп (`DAMAGE_SCALE`), как и
/// урон, — показываем то, что получит игрок. С десятыми, если они есть.
fn hp_pct(x: f32) -> String {
    pct_fine(x * DAMAGE_SCALE)
}

/// Процент с десятыми, если они есть: «2», «2,5» — для малых чисел, где рост звёзд меньше 1%.
fn pct_fine(x: f32) -> String {
    let tenths = (x * 1000.0).round() as u32;
    if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        format!("{},{}", tenths / 10, tenths % 10)
    }
}

/// Когда срабатывает умение врага: у врагов нет ульты, умение — по перезарядке.
pub fn enemy_when(kind: Kind, ability: &Ability) -> String {
    match kind {
        Kind::Skill => format!("Умение\nНа каждом {}-м ходу", ability.cooldown.max(1)),
        _ => "Обычная атака\nНа каждом ходу".into(),
    }
}

/// Что делает умение врага: те же строки, что у героев, но цели — герои игрока.
pub fn enemy_lines(ability: &Ability) -> Vec<String> {
    let mut out: Vec<String> = effect_lines(ability)
        .iter()
        .zip(&ability.effects)
        .map(|(l, e)| match e.effect {
            // Провокация врага перебивает и цель, выбранную игроком.
            Effect::Status {
                status: StatusKind::Taunt,
                turns,
                ..
            } => format!(
                "Провокация на {}: ваши одиночные удары идут в него, какую цель ни выбери, — кроме умений, что выбирают цель сами",
                moves(turns)
            ),
            _ => as_enemy(l),
        })
        .collect();
    let single = ability
        .effects
        .iter()
        .any(|e| matches!(e.target, Target::SingleEnemy));
    match ability.aim {
        Aim::Line if single => {
            out.push("Цель — по построению: во фронт бьёт чаще, чем в тыл".into())
        }
        Aim::Tank => out.push("Танк — абордажник; нет его — самый крепкий герой".into()),
        Aim::Support => out.push(
            "Поддержка — лекарь, навигатор, шаман ветра или бард; нет её — самый раненый герой"
                .into(),
        ),
        _ => {}
    }
    if ability.charge {
        out.push(
            "Сначала замах — удар на следующем ходу; нанесите за замах много урона, и удар сорвётся"
                .into(),
        );
    }
    out
}

/// Пассивка врага: «по врагам» — это по героям игрока.
pub fn enemy_passive(p: &PassiveDef) -> String {
    as_enemy(&passive(p))
}

/// Взгляд врага: «враги» в описаниях — герои игрока.
fn as_enemy(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let swapped = match word.as_str() {
            "враг" => "герой",
            "врага" => "героя",
            "врагу" => "герою",
            "врагом" => "героем",
            "враги" => "герои",
            "врагов" => "героев",
            "врагам" => "героям",
            "врагах" => "героях",
            // Кинжал — у Тесс; скат или Мать глубин отвечают просто ударом.
            "кинжалом" => "ударом",
            w => w,
        };
        out.push_str(swapped);
        word.clear();
    };
    for c in line.chars() {
        if c.is_alphabetic() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Что делает умение — по строке на эффект.
pub fn lines(ability: &Ability) -> Vec<String> {
    let mut out = effect_lines(ability);
    match ability.aim {
        Aim::Line => {}
        Aim::Weakest | Aim::Strongest => {
            out.push("Цель выбирает сама — нажатие на другого врага её не меняет".into())
        }
        Aim::Tank => out.push("Танк — абордажник; нет его — самый крепкий враг. Цель выбирает сама".into()),
        Aim::Support => out.push(
            "Поддержка — лекарь, навигатор, шаман ветра или бард; нет её — самый раненый враг. Цель выбирает сама"
                .into(),
        ),
    }
    if ability.charge {
        out.push(
            "Сначала замах — удар на следующем ходу; если за замах герой получит много урона, удар сорвётся"
                .into(),
        );
    }
    out
}

/// По строке на эффект умения.
fn effect_lines(ability: &Ability) -> Vec<String> {
    let foes = |t: Target| match (t, ability.aim) {
        (Target::SingleEnemy, Aim::Weakest) => "самому раненому врагу",
        (Target::SingleEnemy, Aim::Strongest) => "врагу с самой сильной атакой",
        (Target::SingleEnemy, Aim::Tank) => "танку врагов",
        (Target::SingleEnemy, Aim::Support) => "поддержке врагов",
        _ => foes(t),
    };
    ability
        .effects
        .iter()
        .map(|te| {
            let t = te.target;
            match te.effect {
                Effect::Damage { multiplier } => {
                    format!("Урон {}: {}% атаки", foes(t), pct(multiplier))
                }
                Effect::Heal { percent } => format!(
                    "Лечит {} на {}% здоровья",
                    ally(t, "самого раненого союзника"),
                    hp_pct(percent)
                ),
                Effect::Shield { percent } => format!(
                    "Щит {} — {}% здоровья, поглощает урон",
                    ally_dat(t),
                    hp_pct(percent)
                ),
                Effect::Advance { fraction } => format!(
                    "Ускоряет {}: следующий ход ближе на {}%",
                    ally(t, "союзника"),
                    pct(fraction)
                ),
                Effect::Delay { fraction } => format!(
                    "Отбрасывает {} назад по шкале ходов на {}%",
                    match t {
                        Target::AllEnemies => "всех врагов",
                        _ => "цель",
                    },
                    pct(fraction)
                ),
                Effect::SeizeWind => format!(
                    "Разворачивает ветер боя на стихию, которой больше в отряде: она бьёт на {}% сильнее",
                    pct(WIND_BONUS)
                ),
                Effect::Blast {
                    multiplier,
                    burning,
                } => format!(
                    "Урон {}: {}% атаки, по горящим — {}%",
                    foes(t),
                    pct(multiplier),
                    pct(multiplier * burning)
                ),
                Effect::Chain { multiplier } => format!(
                    "Урон {}: {}% атаки; добил — молния перескакивает на следующего с той же силой",
                    foes(Target::SingleEnemy),
                    pct(multiplier)
                ),
                Effect::Waltz { multiplier, finale } => format!(
                    "Проходит по всем врагам: каждому удар {}% атаки, последний — самому раненому, {}%",
                    pct(multiplier),
                    pct(multiplier * finale)
                ),
                Effect::Barrage { hits, multiplier } => format!(
                    "{hits} ударов по случайным врагам: по {}% атаки, по ослеплённым — всегда крит",
                    pct(multiplier)
                ),
                Effect::Volley {
                    waves,
                    multiplier,
                    burning,
                } => format!(
                    "Шквал пуль: {waves} {} по всем врагам, каждая — {}% атаки, по горящим — {}%",
                    match (waves % 100, waves % 10) {
                        (11..=14, _) => "волн",
                        (_, 1) => "волна",
                        (_, 2..=4) => "волны",
                        _ => "волн",
                    },
                    pct(multiplier),
                    pct(multiplier * burning)
                ),
                Effect::Status {
                    status,
                    turns,
                    power,
                } => {
                    let whom = match t {
                        Target::AllEnemies => "всех врагов",
                        Target::SingleEnemy | Target::OtherEnemies => "цель",
                        Target::AllAllies => "всех союзников",
                        Target::Myself => "себя",
                        Target::SingleAlly => "самого раненого союзника",
                    };
                    let turns = moves(turns);
                    // Цель одна — «бьёт», «получает»; целей много — «бьют», «получают».
                    let many = matches!(t, Target::AllEnemies | Target::AllAllies);
                    let (hits, takes) = if many {
                        ("бьют", "получают")
                    } else {
                        ("бьёт", "получает")
                    };
                    match status {
                        StatusKind::Burn => format!(
                            "Поджигает {whom} на {turns}: в начале хода горящий теряет {}% атаки",
                            pct(power)
                        ),
                        StatusKind::Blind => format!(
                            "Ослепляет {whom} на {turns}: {hits} на {}% слабее",
                            pct(power)
                        ),
                        StatusKind::Mark => format!(
                            "Метит {whom} на {turns}: следующий удар по ней сильнее на {}%",
                            pct(power)
                        ),
                        StatusKind::Knocked => format!(
                            "Сбивает с ног {whom}: до своего хода {takes} на {}% больше урона",
                            pct(power)
                        ),
                        StatusKind::Regen => format!(
                            "Регенерация {whom} на {turns}: в начале хода +{}% здоровья",
                            hp_pct(power)
                        ),
                        StatusKind::Empower => format!(
                            "Усиливает {whom} на {turns}: урон больше на {}%",
                            pct(power)
                        ),
                        StatusKind::Fortify => format!(
                            "Защищает {whom} на {turns}: от ударов на {}% меньше урона",
                            pct(power)
                        ),
                        StatusKind::Poison => format!(
                            "Яд на {whom} на {turns}: в начале хода −{}% атаки за заряд, заряды копятся до {}",
                            pct(power),
                            battle_core::POISON_STACKS
                        ),
                        StatusKind::Sunder => format!(
                            "Разрывает броню {} на {turns}: защита меньше на {}%",
                            match t {
                                Target::AllEnemies => "всем врагам",
                                _ => "цели",
                            },
                            pct(power)
                        ),
                        StatusKind::Taunt => format!(
                            "Провокация на {turns}: одиночные удары врагов идут в {}, кроме умений, что выбирают цель сами",
                            if t == Target::Myself { "этого бойца" } else { whom }
                        ),
                        StatusKind::Ward => format!(
                            "Эфирный барьер на {whom} на {turns}: дальние удары и заклинания не проходят, пока не сбит щит"
                        ),
                        StatusKind::Grabbed => format!("Держит {whom} {turns}"),
                    }
                }
                Effect::Cleanse => format!("Снимает с {} горение, ослепление и метки", ally_gen(t)),
                Effect::Mend { percent } => format!(
                    "Лечит {} на {}% здоровья, излишек становится щитом",
                    ally(t, "самого раненого союзника"),
                    hp_pct(percent)
                ),
                Effect::Energy { amount } => format!("+{amount} энергии ульты {}", ally_gen(t)),
                Effect::Grab { turns, break_at } => format!(
                    "Хватает цель: она пропускает {}. Отпустит, если нанести ему урон в {}% здоровья или нажать ульту схваченного",
                    moves(turns),
                    hp_pct(break_at)
                ),
                Effect::BreakCharge => "Срывает замах врагов — их удар не состоится".into(),
                Effect::Revive { percent } => format!(
                    "Поднимает павшего союзника с {}% здоровья",
                    pct(percent)
                ),
                Effect::Strip => format!(
                    "Снимает с {} щит и усиления (защиту, регенерацию, провокацию)",
                    match t {
                        Target::AllEnemies => "всех врагов",
                        _ => "цели",
                    }
                ),
                Effect::Drain { multiplier, share } => format!(
                    "Урон {}: {}% атаки, {}% нанесённого лечит бьющего",
                    foes(t),
                    pct(multiplier),
                    pct(share)
                ),
                Effect::Whirl {
                    spins,
                    multiplier,
                    share,
                } => format!(
                    "{spins} {} по всем врагам: каждый — {}% атаки, {}% нанесённого лечит бьющего",
                    match (spins % 100, spins % 10) {
                        (11..=14, _) => "оборотов",
                        (_, 1) => "оборот",
                        (_, 2..=4) => "оборота",
                        _ => "оборотов",
                    },
                    pct(multiplier),
                    pct(share)
                ),
                Effect::Detonate { multiplier } => format!(
                    "Взрывает яд на {}: весь его оставшийся урон сразу, ×{}%",
                    match t {
                        Target::AllEnemies => "всех врагах",
                        _ => "цели",
                    },
                    pct(multiplier)
                ),
            }
        })
        .collect()
}

/// Пассивка — одной строкой (решение #135).
pub fn passive(p: &PassiveDef) -> String {
    match p.passive {
        Passive::Finisher {
            bonus,
            below,
            advance,
        } => format!(
            "Урон по врагам ниже {}% здоровья больше на {}%; добил — следующий ход ближе на {}%",
            pct(below),
            pct(bonus),
            pct(advance)
        ),
        Passive::Gunner { charge } => {
            format!("Каждое действие заряжает залп корабля ещё на {charge} — залп копится быстрее")
        }
        Passive::Shadow { dodge, counter } => format!(
            "{}% шанс уклониться от одиночного удара и ответить кинжалом на {}% атаки",
            pct(dodge),
            pct(counter)
        ),
        Passive::Guardian { heal } => format!(
            "Раз за бой союзник, получивший смертельный удар, остаётся жив и лечится на {}% здоровья",
            hp_pct(heal)
        ),
        Passive::WindReader { advance } => format!(
            "Когда ветер боя меняется, весь отряд продвигается по шкале ходов на {}%",
            pct(advance)
        ),
        Passive::Knockdown { bonus } => format!(
            "Отброшенные враги сбиты с ног: до своего хода получают на {}% больше урона",
            pct(bonus)
        ),
        Passive::Thorns { reflect } => format!(
            "Ударивший получает обратно {}% урона, что нанёс",
            pct(reflect)
        ),
        Passive::Rhythm { energy } => {
            format!("Союзник жмёт ульту — остальные получают +{energy} энергии ульты")
        }
        Passive::Galvanic { bonus } => {
            format!("Союзники под щитом бьют на {}% сильнее", pct(bonus))
        }
        Passive::Hearty { heal } => format!(
            "В начале каждого своего хода восстанавливает {}% здоровья",
            hp_pct(heal)
        ),
        Passive::Breaker { bonus } => {
            format!("Урон по врагам под щитом больше на {}%", pct(bonus))
        }
        Passive::LastStand { below, guard } => format!(
            "Когда здоровья меньше {}%, урон по нему меньше на {}%",
            pct(below),
            pct(guard)
        ),
        Passive::AetherWard { cut } => format!(
            "Дальние удары и заклинания по нему слабее на {}%, а пока на нём щит — не проходят вовсе",
            pct(cut)
        ),
        Passive::Fury { rage } => format!(
            "Чем меньше у него здоровья, тем сильнее бьёт: на половине здоровья +{}% урона, на краю гибели — до +{}%",
            pct(rage / 2.0),
            pct(rage)
        ),
        Passive::Venom { per_stack } => format!(
            "Урон по отравленным больше на {}% за каждый заряд яда",
            pct(per_stack)
        ),
    }
}

/// Кому урон: «всем врагам», «одному врагу», «остальным врагам».
fn foes(t: Target) -> &'static str {
    match t {
        Target::AllEnemies => "всем врагам",
        Target::SingleEnemy => "одному врагу",
        Target::OtherEnemies => "остальным врагам",
        _ => "цели",
    }
}

/// «2 хода», «1 ход», «5 ходов».
fn moves(n: u32) -> String {
    let word = match (n % 10, n % 100) {
        (1, x) if x != 11 => "ход",
        (2..=4, x) if !(12..=14).contains(&x) => "хода",
        _ => "ходов",
    };
    format!("{n} {word}")
}

/// Кого из своих в родительном: «всех союзников», «себя», «союзника».
fn ally_gen(t: Target) -> &'static str {
    match t {
        Target::AllAllies => "всех союзников",
        Target::Myself => "себя",
        Target::AllEnemies => "всех врагов",
        _ => "союзника",
    }
}

/// Кого из своих: «всех союзников», «себя», `single` — для одиночной цели.
fn ally(t: Target, single: &str) -> String {
    match t {
        Target::AllAllies => "всех союзников".into(),
        Target::Myself => "себя".into(),
        _ => single.into(),
    }
}

/// То же в дательном: «щит себе», «щит всем союзникам».
fn ally_dat(t: Target) -> &'static str {
    match t {
        Target::AllAllies => "всем союзникам",
        Target::Myself => "себе",
        _ => "самому раненому союзнику",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_data::GameData;

    #[test]
    fn every_hero_ability_is_described() {
        let data = GameData::bundled().unwrap();
        for h in &data.heroes {
            for a in [&h.basic, &h.skill, &h.ultimate] {
                let l = lines(a);
                let extra = a.charge as usize + !a.aim.is_line() as usize;
                assert_eq!(l.len(), a.effects.len() + extra, "{}", a.name);
                assert!(l.iter().all(|s| !s.is_empty()));
            }
        }
    }

    #[test]
    fn enemy_texts_speak_of_heroes() {
        let data = GameData::bundled().unwrap();
        for e in &data.enemies {
            let mut all: Vec<String> = e.passive.iter().map(enemy_passive).collect();
            for a in std::iter::once(&e.basic).chain(&e.skill) {
                let l = enemy_lines(a);
                assert!(l.len() >= a.effects.len(), "{}", a.name);
                all.extend(l);
            }
            for s in &all {
                assert!(!s.to_lowercase().contains("враг"), "{}: {s}", e.id);
            }
        }
    }
}
