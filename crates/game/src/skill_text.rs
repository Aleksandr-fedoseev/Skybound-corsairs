//! Описание умений для игрока (решение #128): собирается из эффектов умения в `data/`,
//! поэтому числа всегда совпадают с боем — с учётом уровня умения и звёзд героя.

use battle_core::{Ability, Effect, Target, WIND_BONUS};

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
        Kind::Basic => "Обычная атака · на каждом ходу, копит энергию ульты".into(),
        Kind::Skill => format!(
            "Умение · само на каждом {}-м ходу героя",
            ability.cooldown.max(1)
        ),
        Kind::Ultimate => {
            "Ульта · когда энергия полна, рамка карточки золотая — нажмите её в бою".into()
        }
    }
}

fn pct(x: f32) -> u32 {
    (x * 100.0).round() as u32
}

/// Что делает умение — по строке на эффект.
pub fn lines(ability: &Ability) -> Vec<String> {
    let mut out: Vec<String> = ability
        .effects
        .iter()
        .map(|te| {
            let t = te.target;
            match te.effect {
                Effect::Damage { multiplier } => format!(
                    "Урон {}: {}% атаки",
                    match t {
                        Target::AllEnemies => "всем врагам",
                        Target::SingleEnemy => "одному врагу",
                        _ => "цели",
                    },
                    pct(multiplier)
                ),
                Effect::Heal { percent } => format!(
                    "Лечит {} на {}% здоровья",
                    ally(t, "самого раненого союзника"),
                    pct(percent)
                ),
                Effect::Shield { percent } => format!(
                    "Щит {} — {}% здоровья, поглощает урон",
                    ally_dat(t),
                    pct(percent)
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
            }
        })
        .collect();
    if ability.charge {
        out.push(
            "Сначала замах — удар на следующем ходу; если за замах герой получит много урона, удар сорвётся"
                .into(),
        );
    }
    out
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
                assert_eq!(l.len(), a.effects.len() + a.charge as usize, "{}", a.name);
                assert!(l.iter().all(|s| !s.is_empty()));
            }
        }
    }
}
