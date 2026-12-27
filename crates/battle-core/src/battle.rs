//! Состояние боя и правила ходов.
//!
//! Очерёдность по скорости: у каждого бойца есть `action_value` — «расстояние» до хода.
//! Ходит боец с наименьшим значением, после хода его значение сбрасывается до
//! `ACTION_GAUGE / скорость`. Быстрые бойцы ходят чаще.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ai;
use crate::rng::Rng;
use crate::unit::{
    Ability, Aim, Effect, Element, Passive, Reach, Side, Status, StatusKind, Target, Unit, UnitDef, UnitId,
};
use crate::{
    BROADSIDE_MAX, BROADSIDE_PER_ACTION, CHARGE_BREAK, CHARGE_STUN, CHARGE_TIME, CRIT_CHANCE,
    CRIT_MULTIPLIER, DAMAGE_SCALE, ENERGY_BASIC, ENERGY_MAX, ENERGY_ON_HIT, ENERGY_SKILL,
    FRONT_SLOTS, FRONT_WEIGHT, POISON_STACKS, SPEAR_POWER, WALL_GUARD, WEAKNESS_MULTIPLIER,
    WEDGE_ENERGY, WIND_BONUS, WIND_SHIFT_TURNS,
};

/// Множитель урона «Ярости»: 1 + `rage` × доля потерянного здоровья.
/// Пример: `rage` 0.8, здоровья 25% — удар ×1.6.
pub fn fury_bonus(rage: f32, hp_ratio: f32) -> f32 {
    1.0 + rage * (1.0 - hp_ratio).clamp(0.0, 1.0)
}

/// Уникальный тип залпа корабля в бою (Волна 1.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BroadsideKind {
    /// Классический залп (для тестов/умолчания).
    #[default]
    Standard,
    /// «Ласточка»: картечь по врагам + ускорение союзников на 15%.
    GrapeshotHaste,
    /// «Буревестник»: молниевый залп + отброс врагов на 20% и разрыв брони на 2 хода.
    StormShock,
    /// «Левиафан»: таранный залп ×1.15 + щит 15% макс. HP всем союзникам.
    IronRamShield,
    /// «Золотой сокол»: эфирный луч + смена ветра на стихию отряда и +15 энергии союзникам.
    AetherBeamWind,
}

/// Тюнинг орудий корабля (влияет на залп).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CannonMod {
    #[default]
    Standard,
    /// Зажигательные: поджигают врагов на 2 хода при залпе.
    Incendiary,
    /// Гарпунные: +15% к урону залпа.
    Harpoon,
    /// Эфирные: +10 энергии каждому союзнику при залпе.
    Aether,
}

/// Корабль игрока в бою. Сила залпа зависит от уровня пушечной палубы.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ship {
    pub broadside_power: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Victory,
    Defeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    /// Обычная атака: даёт очко умений.
    Basic,
    /// Умение: тратит очко умений (только у союзников).
    Skill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub kind: ActionKind,
    /// Выбранная цель. `None` — цель выберет автобой.
    pub target: Option<UnitId>,
}

impl Action {
    pub fn basic(target: Option<UnitId>) -> Self {
        Self {
            kind: ActionKind::Basic,
            target,
        }
    }

    pub fn skill(target: Option<UnitId>) -> Self {
        Self {
            kind: ActionKind::Skill,
            target,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityKind {
    Basic,
    Skill,
    Ultimate,
}

/// Что произошло в бою. Движок проигрывает эти события как анимации.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    TurnStarted {
        unit: UnitId,
    },
    AbilityUsed {
        unit: UnitId,
        kind: AbilityKind,
        name: String,
    },
    /// `source == None` — урон от залпа корабля. `amount` — весь урон, из него `absorbed`
    /// принял на себя щит (здоровье теряет `amount − absorbed`).
    Damage {
        source: Option<UnitId>,
        target: UnitId,
        amount: u32,
        weakness: bool,
        crit: bool,
        absorbed: u32,
    },
    /// Цель получила щит; `amount` — его размер теперь.
    Shielded {
        source: UnitId,
        target: UnitId,
        amount: u32,
    },
    /// Щит сбит до нуля.
    ShieldBroken {
        unit: UnitId,
    },
    Healed {
        source: UnitId,
        target: UnitId,
        amount: u32,
    },
    Advanced {
        unit: UnitId,
        fraction: f32,
    },
    Delayed {
        unit: UnitId,
        fraction: f32,
    },
    Defeated {
        unit: UnitId,
    },
    BroadsideFired,
    /// Боец начал замах умения: следующим ходом ударит, если замах не сорвать.
    Charging {
        unit: UnitId,
        name: String,
    },
    /// Замах сорван уроном — умение ушло на перезарядку.
    ChargeBroken {
        unit: UnitId,
    },
    /// Ветер боя сменился: сам (`by == None`) или его развернул боец.
    WindChanged {
        wind: Element,
        by: Option<UnitId>,
    },
    /// На бойца повесили статус или обновили его срок.
    StatusApplied {
        unit: UnitId,
        status: StatusKind,
        turns: u32,
    },
    /// Статус кончился или снят.
    StatusEnded {
        unit: UnitId,
        status: StatusKind,
    },
    /// Горение в начале хода: здоровье теряется мимо щита; `source` — кто поджёг.
    Burned {
        unit: UnitId,
        amount: u32,
        source: UnitId,
    },
    /// Яд в начале хода: здоровье теряется мимо щита; `source` — кто отравил.
    Poisoned {
        unit: UnitId,
        amount: u32,
        source: UnitId,
    },
    /// Павший боец снова в строю (умение бойца `by`), здоровья — `hp`.
    Revived {
        unit: UnitId,
        by: UnitId,
        hp: u32,
    },
    /// Боец уклонился от удара (пассивка «Тень»).
    Dodged {
        unit: UnitId,
    },
    /// Дальний удар или заклинание погасли об эфирный барьер бойца.
    Warded {
        unit: UnitId,
    },
    /// Боец `by` схватил бойца `unit`: тот пропускает ходы, пока его не отпустят.
    Grabbed {
        unit: UnitId,
        by: UnitId,
    },
    /// Схваченный пропустил ход.
    Struggled {
        unit: UnitId,
    },
    /// Бойца больше не держат: держащего сбили, он погиб, хватку сняли или срок вышел.
    Freed {
        unit: UnitId,
        by: UnitId,
    },
    /// Смертельный удар не убил: союзника спасла пассивка бойца `by`.
    Saved {
        unit: UnitId,
        by: UnitId,
    },
    BattleEnded {
        outcome: Outcome,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleError {
    BattleOver,
    SkillOnCooldown,
    NoSkill,
    NoUltimate,
    UltimateNotReady,
    NotAnAlly,
    UnitDefeated,
}

impl fmt::Display for BattleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            BattleError::BattleOver => "бой уже закончен",
            BattleError::SkillOnCooldown => "умение ещё перезаряжается",
            BattleError::NoSkill => "у бойца нет умения",
            BattleError::NoUltimate => "у бойца нет ульты",
            BattleError::UltimateNotReady => "ульта ещё не заряжена",
            BattleError::NotAnAlly => "это не союзник",
            BattleError::UnitDefeated => "боец повержен",
        };
        f.write_str(text)
    }
}

impl std::error::Error for BattleError {}

#[derive(Clone, Debug)]
pub struct Battle {
    units: Vec<Unit>,
    ship: Ship,
    ship_kind: BroadsideKind,
    cannon_mod: CannonMod,
    broadside: u32,
    rng: Rng,
    current: Option<UnitId>,
    outcome: Option<Outcome>,
    turn: u32,
    /// Во сколько раз быстрее копится энергия ульт (особые правила ивентов).
    energy_rate: u32,
    damage_scale: f32,
    /// Ветер боя: стихия, чьи бойцы бьют сильнее.
    wind: Option<Element>,
    /// Ход, с которого дует текущий ветер.
    wind_since: u32,
    /// Сколько первых мест отряда — фронт (построение: 1, 2 или 3).
    front: usize,
    /// Во сколько раз чаще враг бьёт бойца фронта; `None` — линий нет, бьёт самого слабого.
    front_weight: Option<f32>,
    /// Бросок врага этого хода для удара «по построению» (0..1).
    aim_roll: f32,
    /// Предел ходов: после него бой кончается (босс недели).
    turn_limit: Option<u32>,
    /// Чем бьёт умение, которое сейчас действует (ответные удары и залп — вблизи).
    reach: Reach,
}

impl Battle {
    /// Особое правило боя: ульты копятся в `rate` раз быстрее.
    pub fn set_energy_rate(&mut self, rate: u32) {
        self.energy_rate = rate.max(1);
    }

    /// Другой темп боя, чем `DAMAGE_SCALE`, — для инструментов подбора баланса (`--example retune`).
    pub fn set_damage_scale(&mut self, k: f32) {
        self.damage_scale = k;
    }

    /// Ветер боя: бойцы этой стихии (с обеих сторон) наносят на `WIND_BONUS` больше урона.
    pub fn set_wind(&mut self, wind: Option<Element>) {
        self.wind = wind;
        self.wind_since = self.turn;
    }

    pub fn wind(&self) -> Option<Element> {
        self.wind
    }

    /// Особое правило боя: бойец начинает с части здоровья (оборона в несколько волн).
    pub fn set_hp(&mut self, id: UnitId, hp: u32) {
        let unit = &mut self.units[id.0];
        unit.hp = hp.clamp(1, unit.def.stats.max_hp);
    }

    /// Ульта бойца заряжена сразу (обучение в первом бою).
    pub fn fill_energy(&mut self, id: UnitId) {
        let unit = &mut self.units[id.0];
        if unit.def.ultimate.is_some() {
            unit.energy = ENERGY_MAX;
        }
    }

    /// Умение бойца готово сразу (проверка эффекта умения в бою).
    pub fn ready_skill(&mut self, id: UnitId) {
        self.units[id.0].skill_cooldown = 0;
    }

    /// Особое правило боя: залп корабля заряжен с первого хода.
    pub fn charge_broadside(&mut self) {
        self.broadside = BROADSIDE_MAX;
    }

    /// Сколько накоплено на шкале залпа.
    pub fn broadside_charge(&self) -> u32 {
        self.broadside
    }

    /// Создаёт бой. Первый ход уже определён: см. [`Battle::current`].
    pub fn new(allies: Vec<UnitDef>, enemies: Vec<UnitDef>, ship: Ship, seed: u64) -> Self {
        let mut units = Vec::with_capacity(allies.len() + enemies.len());
        for (side, defs) in [(Side::Ally, allies), (Side::Enemy, enemies)] {
            for def in defs {
                let start_shield =
                    (def.stats.max_hp as f32 * def.mods.start_shield).round() as u32;
                let start_energy = def.mods.start_energy.min(ENERGY_MAX);
                let mut unit = Unit {
                    id: UnitId(units.len()),
                    side,
                    hp: def.stats.max_hp,
                    energy: start_energy,
                    action_value: 0.0,
                    turns_taken: 0,
                    skill_cooldown: 0,
                    charging: None,
                    shield: start_shield,
                    statuses: Vec::new(),
                    passive_spent: false,
                    cheat_death_spent: false,
                    def,
                };
                unit.action_value = unit.base_action_value();
                unit.skill_cooldown = unit.skill_cooldown_start();
                units.push(unit);
            }
        }

        let mut battle = Battle {
            units,
            ship,
            ship_kind: BroadsideKind::Standard,
            cannon_mod: CannonMod::Standard,
            broadside: 0,
            rng: Rng::new(seed),
            current: None,
            outcome: None,
            turn: 0,
            energy_rate: 1,
            damage_scale: DAMAGE_SCALE,
            wind: None,
            wind_since: 0,
            front: FRONT_SLOTS,
            front_weight: Some(FRONT_WEIGHT),
            aim_roll: 0.0,
            turn_limit: None,
            reach: Reach::Melee,
        };
        let mut events = Vec::new();
        battle.check_outcome(&mut events);
        if battle.outcome.is_none() {
            battle.advance_to_next_turn(&mut events);
        }
        battle
    }

    // ---- Чтение состояния ----

    /// Задать уникальный тип залпа корабля и тюнинг орудий.
    pub fn set_ship_special(&mut self, kind: BroadsideKind, cannon: CannonMod) {
        self.ship_kind = kind;
        self.cannon_mod = cannon;
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn unit(&self, id: UnitId) -> &Unit {
        &self.units[id.0]
    }

    /// Место бойца в своём отряде (0 — первое в «Расстановке»).
    pub fn slot(&self, id: UnitId) -> usize {
        let side = self.units[id.0].side;
        self.units[..id.0].iter().filter(|u| u.side == side).count()
    }

    /// Герой стоит во фронте отряда — враги бьют его чаще (`FRONT_WEIGHT`).
    pub fn in_front(&self, id: UnitId) -> bool {
        self.units[id.0].side == Side::Ally && self.slot(id) < self.front
    }

    /// Построение отряда: сколько первых мест — фронт (1–3).
    pub fn set_front(&mut self, front: usize) {
        self.front = front.clamp(1, 3);
    }

    pub fn front(&self) -> usize {
        self.front
    }

    /// Вес фронта и бросок врага этого хода; `None` — линий в этом бою нет.
    pub fn line_roll(&self) -> Option<(f32, f32)> {
        self.front_weight.map(|w| (w, self.aim_roll))
    }

    /// Другой вес фронта, чем `FRONT_WEIGHT` (`None` — без линий), — для инструментов подбора
    /// баланса.
    /// Бой длится не дольше `limit` ходов (число в кристалле).
    pub fn set_turn_limit(&mut self, limit: Option<u32>) {
        self.turn_limit = limit;
    }

    pub fn set_front_weight(&mut self, weight: Option<f32>) {
        self.front_weight = weight;
    }

    pub fn alive(&self, side: Side) -> impl Iterator<Item = &Unit> {
        self.units
            .iter()
            .filter(move |u| u.side == side && u.is_alive())
    }

    /// Чей сейчас ход. `None`, если бой закончен.
    pub fn current(&self) -> Option<UnitId> {
        self.current
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Заряд залпа корабля, от 0 до [`BROADSIDE_MAX`].
    pub fn broadside(&self) -> u32 {
        self.broadside
    }

    pub fn ship(&self) -> Ship {
        self.ship
    }

    /// Номер текущего хода, начиная с 1.
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// Порядок следующих `n` ходов для шкалы сверху экрана (без учёта будущих эффектов).
    pub fn turn_order_preview(&self, n: usize) -> Vec<UnitId> {
        let mut gauges: Vec<(UnitId, f32, f32)> = self
            .units
            .iter()
            .filter(|u| u.is_alive())
            .map(|u| (u.id, u.action_value, u.base_action_value()))
            .collect();
        let mut order = Vec::with_capacity(n);
        if gauges.is_empty() || self.outcome.is_some() {
            return order;
        }
        if let Some(current) = self.current {
            order.push(current);
            if let Some(g) = gauges.iter_mut().find(|g| g.0 == current) {
                g.1 = g.2;
            }
        }
        while order.len() < n {
            let (idx, min) = gauges
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1).then(a.1.0.cmp(&b.1.0)))
                .map(|(i, g)| (i, g.1))
                .expect("список не пуст");
            for g in gauges.iter_mut() {
                g.1 = (g.1 - min).max(0.0);
            }
            order.push(gauges[idx].0);
            gauges[idx].1 = gauges[idx].2;
        }
        order
    }

    // ---- Действия ----

    /// Ход текущего бойца.
    pub fn act(&mut self, action: Action) -> Result<Vec<Event>, BattleError> {
        if self.outcome.is_some() {
            return Err(BattleError::BattleOver);
        }
        let actor = self.current.ok_or(BattleError::BattleOver)?;
        let side = self.units[actor.0].side;

        let (ability, kind) = match action.kind {
            ActionKind::Basic => (self.units[actor.0].def.basic.clone(), AbilityKind::Basic),
            ActionKind::Skill => {
                let skill = self.units[actor.0]
                    .def
                    .skill
                    .clone()
                    .ok_or(BattleError::NoSkill)?;
                if !self.units[actor.0].skill_ready() {
                    return Err(BattleError::SkillOnCooldown);
                }
                (skill, AbilityKind::Skill)
            }
        };

        let mut events = Vec::new();
        // Умение с замахом: первый ход — только замах, удар — следующим ходом.
        if kind == AbilityKind::Skill && ability.charge && self.units[actor.0].charging.is_none() {
            let unit = &mut self.units[actor.0];
            unit.charging = Some(0);
            unit.action_value = unit.base_action_value() * CHARGE_TIME;
            unit.turns_taken += 1;
            events.push(Event::Charging {
                unit: actor,
                name: ability.name.clone(),
            });
            self.end_turn(actor, &mut events);
            self.advance_to_next_turn(&mut events);
            return Ok(events);
        }
        self.units[actor.0].charging = None;
        {
            // Умение уходит на перезарядку, обычная атака приближает его.
            let unit = &mut self.units[actor.0];
            unit.skill_cooldown = match kind {
                AbilityKind::Skill => unit.skill_cooldown_start(),
                _ => unit.skill_cooldown.saturating_sub(1),
            };
        }
        // Энергию копят все, у кого есть ульта: и герои соперника на Арене.
        let energy = if kind == AbilityKind::Skill {
            ENERGY_SKILL
        } else {
            ENERGY_BASIC
        };
        self.gain_energy(actor, energy);

        // Сбрасываем шкалу до эффектов, чтобы «ускорить себя» работало.
        {
            let unit = &mut self.units[actor.0];
            unit.action_value = unit.base_action_value();
            unit.turns_taken += 1;
        }

        events.push(Event::AbilityUsed {
            unit: actor,
            kind,
            name: ability.name.clone(),
        });
        self.apply_ability(actor, &ability, action.target, &mut events);
        self.end_turn(actor, &mut events);

        if side == Side::Ally {
            let extra = match self.units[actor.0].passive() {
                Some(Passive::Gunner { charge }) => charge,
                _ => 0,
            };
            self.broadside = (self.broadside + BROADSIDE_PER_ACTION + extra).min(BROADSIDE_MAX);
            if self.broadside >= BROADSIDE_MAX {
                self.fire_broadside(&mut events);
            }
        }

        self.check_outcome(&mut events);
        if self.outcome.is_none() {
            self.advance_to_next_turn(&mut events);
        }
        Ok(events)
    }

    /// Ульта союзника. Можно нажать в любой момент, ход не тратится.
    pub fn use_ultimate(
        &mut self,
        unit: UnitId,
        target: Option<UnitId>,
    ) -> Result<Vec<Event>, BattleError> {
        if self.outcome.is_some() {
            return Err(BattleError::BattleOver);
        }
        let u = self.units.get(unit.0).ok_or(BattleError::NotAnAlly)?;
        if u.side != Side::Ally {
            return Err(BattleError::NotAnAlly);
        }
        if !u.is_alive() {
            return Err(BattleError::UnitDefeated);
        }
        if u.def.ultimate.is_none() {
            return Err(BattleError::NoUltimate);
        }
        if u.energy < ENERGY_MAX {
            return Err(BattleError::UltimateNotReady);
        }
        Ok(self.fire_ultimate(unit, target))
    }

    /// Ульта без проверок стороны: игрок жмёт её союзникам, ИИ — врагам-героям (Арена).
    fn fire_ultimate(&mut self, unit: UnitId, target: Option<UnitId>) -> Vec<Event> {
        let ultimate = self.units[unit.0]
            .def
            .ultimate
            .clone()
            .expect("ульта проверена вызывающим");
        self.units[unit.0].energy = 0;
        let mut events = vec![Event::AbilityUsed {
            unit,
            kind: AbilityKind::Ultimate,
            name: ultimate.name.clone(),
        }];
        // Ульта вырывает схваченного из хватки.
        self.remove_status(unit, StatusKind::Grabbed, &mut events);
        self.apply_ability(unit, &ultimate, target, &mut events);
        // Реликвия «Компас Ветров»: ульта переводит ветер в стихию носителя.
        if self.units[unit.0].def.mods.ult_seize_wind {
            let elem = self.units[unit.0].def.element;
            if self.wind != Some(elem) {
                self.wind = Some(elem);
                self.wind_since = self.turn;
                events.push(Event::WindChanged {
                    wind: elem,
                    by: Some(unit),
                });
            }
        }
        // «Ритм»: ульта союзника даёт остальным своим энергию.
        let side = self.units[unit.0].side;
        let rhythm: u32 = self
            .alive(side)
            .filter_map(|u| match u.passive() {
                Some(Passive::Rhythm { energy }) => Some(energy),
                _ => None,
            })
            .sum();
        if rhythm > 0 {
            for id in self.alive_ids(side) {
                if id != unit {
                    self.gain_energy(id, rhythm);
                }
            }
        }
        self.check_outcome(&mut events);

        // Если ульта добила того, чей был ход, ход переходит дальше.
        if self.outcome.is_none() {
            let current_dead = self.current.is_none_or(|c| !self.units[c.0].is_alive());
            if current_dead {
                self.advance_to_next_turn(&mut events);
            }
        }
        events
    }

    /// Один шаг автобоя: готовые ульты, затем ход текущего бойца.
    pub fn auto_step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        if self.outcome.is_some() {
            return events;
        }

        let ready: Vec<UnitId> = self
            .alive(Side::Ally)
            .filter(|u| u.ultimate_ready())
            .map(|u| u.id)
            .collect();
        for id in ready {
            if self.outcome.is_some() {
                return events;
            }
            if ai::should_use_ultimate(self, id)
                && let Ok(ev) = self.use_ultimate(id, None)
            {
                events.extend(ev);
            }
        }

        events.extend(self.auto_turn());
        events
    }

    /// Ход текущего бойца по решению ИИ, без ульт: их нажимает игрок.
    pub fn auto_turn(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(actor) = self.current else {
            return events;
        };
        // Враги с ультой (герои соперника на Арене) жмут её сами, как только накопят.
        let foe = &self.units[actor.0];
        if foe.side == Side::Enemy && foe.ultimate_ready() && ai::should_use_ultimate(self, actor) {
            events.extend(self.fire_ultimate(actor, None));
            if self.outcome.is_some() || self.current != Some(actor) {
                return events;
            }
        }
        let action = ai::choose_action(self, actor);
        match self.act(action) {
            Ok(ev) => events.extend(ev),
            Err(_) => {
                if let Ok(ev) = self.act(Action::basic(None)) {
                    events.extend(ev);
                }
            }
        }
        events
    }

    /// Прогнать бой на автобое до конца или до `max_turns` ходов.
    pub fn run_auto(&mut self, max_turns: u32) -> Option<Outcome> {
        for _ in 0..max_turns {
            if self.outcome.is_some() {
                break;
            }
            self.auto_step();
        }
        self.outcome
    }

    // ---- Внутренние правила ----

    /// Следующий ход: у кого меньше всего до хода. Горение в начале хода может добить бойца —
    /// тогда ход сразу переходит дальше.
    fn advance_to_next_turn(&mut self, events: &mut Vec<Event>) {
        loop {
            let next = self
                .units
                .iter()
                .filter(|u| u.is_alive())
                .min_by(|a, b| {
                    a.action_value
                        .total_cmp(&b.action_value)
                        .then(a.id.cmp(&b.id))
                })
                .map(|u| (u.id, u.action_value));
            let Some((next, value)) = next else {
                self.current = None;
                return;
            };
            for unit in self.units.iter_mut().filter(|u| u.is_alive()) {
                unit.action_value = (unit.action_value - value).max(0.0);
            }
            self.turn += 1;
            // Предел ходов (бой с боссом недели): время вышло — бой окончен.
            if self.turn_limit.is_some_and(|limit| self.turn > limit) {
                self.outcome = Some(Outcome::Defeat);
                self.current = None;
                events.push(Event::BattleEnded {
                    outcome: Outcome::Defeat,
                });
                return;
            }
            self.current = Some(next);
            if let Some(wind) = self.wind
                && self.turn - self.wind_since >= WIND_SHIFT_TURNS
            {
                let others: Vec<Element> =
                    Element::ALL.into_iter().filter(|e| *e != wind).collect();
                let pick =
                    (self.rng.range_f32(0.0, others.len() as f32) as usize).min(others.len() - 1);
                self.wind = Some(others[pick]);
                self.wind_since = self.turn;
                events.push(Event::WindChanged {
                    wind: others[pick],
                    by: None,
                });
                self.wind_changed(events);
            }
            if self.front_weight.is_some() && self.units[next.0].side == Side::Enemy {
                self.aim_roll = self.rng.next_f32();
            }
            events.push(Event::TurnStarted { unit: next });
            self.start_turn(next, events);
            if self.units[next.0].is_alive() {
                if self.units[next.0].held_by().is_none() {
                    return;
                }
                self.struggle(next, events);
                continue;
            }
            self.check_outcome(events);
            if self.outcome.is_some() {
                return;
            }
        }
    }

    /// Начало хода бойца: «сбит с ног» проходит, регенерация лечит, горение жжёт.
    fn start_turn(&mut self, id: UnitId, events: &mut Vec<Event>) {
        self.remove_status(id, StatusKind::Knocked, events);
        if let Some(regen) = self.units[id.0].status(StatusKind::Regen).copied() {
            self.heal(regen.source, id, regen.power, false, events);
        }
        if let Some(Passive::Hearty { heal }) = self.units[id.0].passive() {
            self.heal(id, id, heal, false, events);
        }
        if let Some(burn) = self.units[id.0].status(StatusKind::Burn).copied() {
            let amount = self.dot_amount(id, burn.power);
            let (lost, saved) = self.lose_hp(id, amount);
            events.push(Event::Burned {
                unit: id,
                amount: lost,
                source: burn.source,
            });
            self.after_loss(id, saved, events);
        }
        if let Some(poison) = self.units[id.0].status(StatusKind::Poison).copied()
            && self.units[id.0].is_alive()
        {
            let amount = self.dot_amount(id, poison.power * poison.stacks as f32);
            let (lost, saved) = self.lose_hp(id, amount);
            events.push(Event::Poisoned {
                unit: id,
                amount: lost,
                source: poison.source,
            });
            self.after_loss(id, saved, events);
        }
    }

    /// Схваченный пропускает ход, но копит энергию: ульта вырвет его из хватки.
    fn struggle(&mut self, id: UnitId, events: &mut Vec<Event>) {
        self.gain_energy(id, ENERGY_BASIC);
        let unit = &mut self.units[id.0];
        unit.action_value = unit.base_action_value();
        unit.turns_taken += 1;
        events.push(Event::Struggled { unit: id });
        self.end_turn(id, events);
    }

    /// Кого держит боец.
    pub fn holds(&self, holder: UnitId) -> Option<UnitId> {
        self.units
            .iter()
            .find(|u| u.is_alive() && u.held_by() == Some(holder))
            .map(|u| u.id)
    }

    /// Схватить можно, если цель свободна и у её стороны останется кому ходить.
    fn can_grab(&self, holder: UnitId, target: UnitId) -> bool {
        let side = self.units[target.0].side;
        self.units[target.0].held_by().is_none()
            && self.holds(holder).is_none()
            && self.alive(side).filter(|u| u.held_by().is_none()).count() > 1
    }

    /// Держащий получил урон: набралось достаточно — отпускает.
    fn loosen(&mut self, holder: UnitId, amount: u32, events: &mut Vec<Event>) {
        let Some(victim) = self.holds(holder) else {
            return;
        };
        let grip = self.units[victim.0]
            .statuses
            .iter_mut()
            .find(|s| s.kind == StatusKind::Grabbed)
            .expect("схваченный найден по статусу");
        grip.power -= amount as f32;
        if grip.power <= 0.0 {
            self.remove_status(victim, StatusKind::Grabbed, events);
        }
    }

    /// Урон горения и яда по защите цели (сила — урон до защиты).
    fn dot_amount(&self, id: UnitId, power: f32) -> u32 {
        (power * self.damage_scale * 100.0 / (100.0 + self.defense(id)))
            .round()
            .max(1.0) as u32
    }

    /// Защита бойца с разрывом брони.
    fn defense(&self, id: UnitId) -> f32 {
        let unit = &self.units[id.0];
        let sunder = unit.status(StatusKind::Sunder).map_or(0.0, |s| s.power);
        unit.def.stats.def as f32 * (1.0 - sunder).max(0.0)
    }

    /// Конец своего хода: статусы стали на ход короче, кончившиеся снимаются.
    fn end_turn(&mut self, id: UnitId, events: &mut Vec<Event>) {
        let holder = self.units[id.0].held_by();
        let unit = &mut self.units[id.0];
        let mut ended = Vec::new();
        unit.statuses.retain_mut(|s| {
            if s.fresh {
                s.fresh = false;
                return true;
            }
            s.turns = s.turns.saturating_sub(1);
            if s.turns == 0 {
                ended.push(s.kind);
            }
            s.turns > 0
        });
        for status in ended {
            events.push(Event::StatusEnded { unit: id, status });
            if status == StatusKind::Grabbed
                && let Some(by) = holder
            {
                events.push(Event::Freed { unit: id, by });
            }
        }
    }

    fn add_status(&mut self, id: UnitId, mut status: Status, events: &mut Vec<Event>) {
        // Свой ход ещё идёт — он не в счёт (иначе «на 1 ход» на себя кончалось бы сразу).
        status.fresh = self.current == Some(id);
        let unit = &mut self.units[id.0];
        if !unit.is_alive() || status.turns == 0 {
            return;
        }
        match unit.statuses.iter_mut().find(|s| s.kind == status.kind) {
            Some(old) => {
                old.turns = old.turns.max(status.turns);
                old.power = old.power.max(status.power);
                old.source = status.source;
                old.fresh |= status.fresh;
                if status.kind == StatusKind::Poison {
                    old.stacks = (old.stacks + status.stacks).min(POISON_STACKS);
                }
            }
            None => unit.statuses.push(status),
        }
        let turns = unit.status(status.kind).map_or(0, |s| s.turns);
        events.push(Event::StatusApplied {
            unit: id,
            status: status.kind,
            turns,
        });
    }

    fn remove_status(&mut self, id: UnitId, kind: StatusKind, events: &mut Vec<Event>) {
        let holder = self.units[id.0].held_by();
        let unit = &mut self.units[id.0];
        let before = unit.statuses.len();
        unit.statuses.retain(|s| s.kind != kind);
        if unit.statuses.len() != before {
            events.push(Event::StatusEnded {
                unit: id,
                status: kind,
            });
            if kind == StatusKind::Grabbed
                && let Some(by) = holder
            {
                events.push(Event::Freed { unit: id, by });
            }
        }
    }

    /// Ветер сменился: у кого пассивка «Чтение ветра», тот продвигает своих.
    fn wind_changed(&mut self, events: &mut Vec<Event>) {
        let readers: Vec<(Side, f32)> = self
            .units
            .iter()
            .filter(|u| u.is_alive())
            .filter_map(|u| match u.passive() {
                Some(Passive::WindReader { advance }) => Some((u.side, advance)),
                _ => None,
            })
            .collect();
        for (side, fraction) in readers {
            for id in self.alive_ids(side) {
                self.advance(id, fraction, events);
            }
        }
    }

    fn advance(&mut self, id: UnitId, fraction: f32, events: &mut Vec<Event>) {
        let unit = &mut self.units[id.0];
        unit.action_value = (unit.action_value - unit.base_action_value() * fraction).max(0.0);
        events.push(Event::Advanced { unit: id, fraction });
    }

    /// Здоровье теряется; смертельный удар может остановить союзник с пассивкой «Не сегодня».
    /// Возвращает, сколько здоровья потеряно, и кто спас (с долей лечения).
    fn lose_hp(&mut self, id: UnitId, amount: u32) -> (u32, Option<(UnitId, f32)>) {
        let (side, hp) = (self.units[id.0].side, self.units[id.0].hp);
        if amount >= hp && hp > 0 {
            let guard = self.alive(side).find_map(|u| match u.passive() {
                Some(Passive::Guardian { heal }) if !u.passive_spent => Some((u.id, heal)),
                _ => None,
            });
            if let Some((by, heal)) = guard {
                self.units[by.0].passive_spent = true;
                self.units[id.0].hp = 1;
                return (hp - 1, Some((by, heal)));
            }
            let shield_frac = self.units[id.0].def.mods.cheat_death_shield;
            if shield_frac > 0.0 && !self.units[id.0].cheat_death_spent {
                self.units[id.0].cheat_death_spent = true;
                self.units[id.0].hp = 1;
                let max = self.units[id.0].def.stats.max_hp;
                let sh = (max as f32 * shield_frac).round() as u32;
                self.units[id.0].shield = self.units[id.0].shield.max(sh);
                return (hp - 1, Some((id, 0.0)));
            }
        }
        self.units[id.0].hp = hp.saturating_sub(amount);
        (amount.min(hp), None)
    }

    /// После потери здоровья: спасение с лечением или поражение.
    fn after_loss(&mut self, id: UnitId, saved: Option<(UnitId, f32)>, events: &mut Vec<Event>) {
        if let Some((by, heal)) = saved {
            events.push(Event::Saved { unit: id, by });
            if heal > 0.0 {
                self.heal(by, id, heal, false, events);
            } else if self.units[id.0].shield > 0 {
                events.push(Event::Shielded {
                    source: by,
                    target: id,
                    amount: self.units[id.0].shield,
                });
            }
        } else if !self.units[id.0].is_alive() {
            events.push(Event::Defeated { unit: id });
            // Погиб державший — схваченный свободен.
            if let Some(victim) = self.holds(id) {
                self.remove_status(victim, StatusKind::Grabbed, events);
            }
        }
    }

    /// Лечение на долю здоровья; `overflow_shield` — излишек становится щитом.
    fn heal(
        &mut self,
        source: UnitId,
        target: UnitId,
        percent: f32,
        overflow_shield: bool,
        events: &mut Vec<Event>,
    ) {
        let heal_bonus = 1.0 + self.units[source.0].def.mods.heal_shield_bonus;
        let unit = &mut self.units[target.0];
        if !unit.is_alive() {
            return;
        }
        let max = unit.def.stats.max_hp;
        let full = (max as f32 * percent * heal_bonus * self.damage_scale).round() as u32;
        let amount = full.min(max - unit.hp);
        unit.hp += amount;
        let overflow = full - amount;
        let shield = overflow_shield && overflow > unit.shield;
        if shield {
            unit.shield = overflow;
        }
        let shield_now = unit.shield;
        events.push(Event::Healed {
            source,
            target,
            amount,
        });
        if shield {
            events.push(Event::Shielded {
                source,
                target,
                amount: shield_now,
            });
        }
    }

    /// Сорвать замах: умение на перезарядку, боец отброшен по шкале.
    /// Павший снова в строю: здоровье — доля `percent`, ход — заново, статусов и щита нет.
    fn revive(&mut self, by: UnitId, id: UnitId, percent: f32, events: &mut Vec<Event>) {
        let unit = &mut self.units[id.0];
        unit.hp = ((unit.def.stats.max_hp as f32 * percent).round() as u32).max(1);
        unit.shield = 0;
        unit.energy = 0;
        unit.charging = None;
        unit.statuses.clear();
        unit.action_value = unit.base_action_value();
        events.push(Event::Revived {
            unit: id,
            by,
            hp: unit.hp,
        });
    }

    /// Урон готовым числом (шипы, взрыв яда): сначала щит, потом здоровье; без крита и разброса.
    fn pure_damage(
        &mut self,
        source: UnitId,
        target: UnitId,
        amount: u32,
        events: &mut Vec<Event>,
    ) {
        if !self.units[target.0].is_alive() || amount == 0 {
            return;
        }
        let unit = &mut self.units[target.0];
        let absorbed = amount.min(unit.shield);
        let had_shield = unit.shield > 0;
        unit.shield -= absorbed;
        let shield_broken = had_shield && unit.shield == 0;
        let (lost, saved) = self.lose_hp(target, amount - absorbed);
        events.push(Event::Damage {
            source: Some(source),
            target,
            amount: if saved.is_some() {
                lost + absorbed
            } else {
                amount
            },
            weakness: false,
            crit: false,
            absorbed,
        });
        if shield_broken {
            events.push(Event::ShieldBroken { unit: target });
            self.remove_status(target, StatusKind::Ward, events);
        }
        self.after_loss(target, saved, events);
    }

    fn break_charge(&mut self, id: UnitId, events: &mut Vec<Event>) {
        let unit = &mut self.units[id.0];
        if unit.charging.take().is_none() || !unit.is_alive() {
            return;
        }
        unit.skill_cooldown = unit.skill_cooldown_start().max(1);
        unit.action_value += unit.base_action_value() * CHARGE_STUN;
        events.push(Event::ChargeBroken { unit: id });
    }

    fn check_outcome(&mut self, events: &mut Vec<Event>) {
        if self.outcome.is_some() {
            return;
        }
        let outcome = if self.alive(Side::Enemy).next().is_none() {
            Some(Outcome::Victory)
        } else if self.alive(Side::Ally).next().is_none() {
            Some(Outcome::Defeat)
        } else {
            None
        };
        if let Some(outcome) = outcome {
            self.outcome = Some(outcome);
            self.current = None;
            events.push(Event::BattleEnded { outcome });
        }
    }

    fn gain_energy(&mut self, id: UnitId, amount: u32) {
        let mut amount = amount * self.energy_rate;
        // «Клин»: ульты отряда копятся быстрее.
        if self.units[id.0].side == Side::Ally && self.front == 2 {
            amount = (amount as f32 * (1.0 + WEDGE_ENERGY)).round() as u32;
        }
        let unit = &mut self.units[id.0];
        if unit.def.ultimate.is_some() {
            unit.energy = (unit.energy + amount).min(ENERGY_MAX);
        }
    }

    fn alive_ids(&self, side: Side) -> Vec<UnitId> {
        self.alive(side).map(|u| u.id).collect()
    }

    /// Шквал волнами: каждая волна бьёт всех живых врагов по очереди, горящих — сильнее.
    fn volley(
        &mut self,
        actor: UnitId,
        waves: u32,
        multiplier: f32,
        burning: f32,
        events: &mut Vec<Event>,
    ) {
        let foes_side = self.units[actor.0].side.opposite();
        for _ in 0..waves {
            for foe in self.alive_ids(foes_side) {
                if !self.units[actor.0].is_alive() {
                    return;
                }
                if !self.units[foe.0].is_alive() {
                    continue;
                }
                let k = if self.units[foe.0].status(StatusKind::Burn).is_some() {
                    burning
                } else {
                    1.0
                };
                self.attack(actor, foe, multiplier * k, false, false, events);
            }
        }
    }

    /// Вихрь: обороты по всем живым врагам; после каждого — лечение долей нанесённого.
    fn whirl(
        &mut self,
        actor: UnitId,
        spins: u32,
        multiplier: f32,
        share: f32,
        events: &mut Vec<Event>,
    ) {
        let foes_side = self.units[actor.0].side.opposite();
        for _ in 0..spins {
            let mut dealt = 0;
            for foe in self.alive_ids(foes_side) {
                if !self.units[actor.0].is_alive() {
                    return;
                }
                if self.units[foe.0].is_alive() {
                    dealt += self.attack(actor, foe, multiplier, false, false, events);
                }
            }
            let unit = &mut self.units[actor.0];
            if !unit.is_alive() {
                return;
            }
            let amount =
                ((dealt as f32 * share).round() as u32).min(unit.def.stats.max_hp - unit.hp);
            if amount > 0 {
                unit.hp += amount;
                events.push(Event::Healed {
                    source: actor,
                    target: actor,
                    amount,
                });
            }
        }
    }

    /// Цель для эффектов «один враг» / «один союзник».
    fn resolve_single(&self, actor: UnitId, side: Side, chosen: Option<UnitId>) -> Option<UnitId> {
        // Провокация врага перебивает выбор игрока: удар по одному врагу идёт в провоцирующего.
        if side != self.units[actor.0].side
            && let Some(taunt) = self
                .alive(side)
                .find(|u| u.status(StatusKind::Taunt).is_some())
        {
            return Some(taunt.id);
        }
        if let Some(id) = chosen
            && let Some(u) = self.units.get(id.0)
            && u.side == side
            && u.is_alive()
        {
            return Some(id);
        }
        if side == self.units[actor.0].side {
            ai::most_wounded(self, side)
        } else {
            ai::pick_enemy_target(self, actor)
        }
    }

    fn apply_ability(
        &mut self,
        actor: UnitId,
        ability: &Ability,
        chosen: Option<UnitId>,
        events: &mut Vec<Event>,
    ) {
        let side = self.units[actor.0].side;
        let aim = ability.aim;
        let single_enemy = if aim.is_line() {
            self.resolve_single(actor, side.opposite(), chosen)
        } else {
            ai::aim_target(self, actor, aim)
        };
        // Держащий бьёт того, кого держит; хватает — только свободного.
        let single_enemy = if let Some(victim) = self.holds(actor) {
            Some(victim)
        } else if ability.grabs() {
            ai::aim_free(self, actor, aim).or(single_enemy)
        } else {
            single_enemy
        };
        let single_ally = self.resolve_single(actor, side, chosen);
        self.reach = ability.reach;
        self.apply_effects(actor, ability, single_enemy, single_ally, events);
        self.reach = Reach::Melee;
    }

    fn apply_effects(
        &mut self,
        actor: UnitId,
        ability: &Ability,
        single_enemy: Option<UnitId>,
        single_ally: Option<UnitId>,
        events: &mut Vec<Event>,
    ) {
        let side = self.units[actor.0].side;
        for te in &ability.effects {
            if !self.units[actor.0].is_alive() {
                return;
            }
            // Удары с собственным выбором целей.
            match te.effect {
                Effect::Chain { multiplier } => {
                    let mut target = single_enemy;
                    let mut left = self.alive_ids(side.opposite()).len();
                    while let Some(t) = target.filter(|_| left > 0) {
                        self.attack(actor, t, multiplier, true, false, events);
                        left -= 1;
                        if self.units[t.0].is_alive() || !self.units[actor.0].is_alive() {
                            break;
                        }
                        target = ai::aim_target(self, actor, ability.aim);
                    }
                    continue;
                }
                Effect::Revive { percent } => {
                    // Первый павший по месту в отряде; павших нет — эффект пропадает.
                    let fallen = self
                        .units
                        .iter()
                        .find(|u| u.side == side && !u.is_alive())
                        .map(|u| u.id);
                    if let Some(id) = fallen {
                        self.revive(actor, id, percent, events);
                    }
                    continue;
                }
                Effect::Waltz { multiplier, finale } => {
                    // Самый раненый — на десерт: сначала все остальные по порядку.
                    let last = ai::aim_target(self, actor, Aim::Weakest);
                    for t in self.alive_ids(side.opposite()) {
                        if Some(t) == last {
                            continue;
                        }
                        if !self.units[actor.0].is_alive() {
                            break;
                        }
                        self.attack(actor, t, multiplier, false, false, events);
                    }
                    if let Some(t) = last
                        && self.units[t.0].is_alive()
                        && self.units[actor.0].is_alive()
                    {
                        self.attack(actor, t, multiplier * finale, true, false, events);
                    }
                    continue;
                }
                Effect::Barrage { hits, multiplier } => {
                    for _ in 0..hits {
                        let foes = self.alive_ids(side.opposite());
                        if foes.is_empty() || !self.units[actor.0].is_alive() {
                            break;
                        }
                        let i = (self.rng.range_f32(0.0, foes.len() as f32) as usize)
                            .min(foes.len() - 1);
                        let blind = self.units[foes[i].0].status(StatusKind::Blind).is_some();
                        self.attack(actor, foes[i], multiplier, true, blind, events);
                    }
                    continue;
                }
                Effect::Volley {
                    waves,
                    multiplier,
                    burning,
                } => {
                    self.volley(actor, waves, multiplier, burning, events);
                    continue;
                }
                Effect::Whirl {
                    spins,
                    multiplier,
                    share,
                } => {
                    self.whirl(actor, spins, multiplier, share, events);
                    continue;
                }
                _ => {}
            }
            let targets: Vec<UnitId> = match te.target {
                Target::SingleEnemy => single_enemy.into_iter().collect(),
                Target::AllEnemies => self.alive_ids(side.opposite()),
                Target::OtherEnemies => self
                    .alive_ids(side.opposite())
                    .into_iter()
                    .filter(|id| Some(*id) != single_enemy)
                    .collect(),
                Target::SingleAlly => single_ally.into_iter().collect(),
                Target::AllAllies => self.alive_ids(side),
                Target::Myself => vec![actor],
            };
            let single = te.target == Target::SingleEnemy;
            for target in targets {
                if !self.units[target.0].is_alive() {
                    continue;
                }
                match te.effect {
                    Effect::Damage { multiplier } => {
                        self.attack(actor, target, multiplier, single, false, events);
                    }
                    Effect::Blast {
                        multiplier,
                        burning,
                    } => {
                        let k = if self.units[target.0].status(StatusKind::Burn).is_some() {
                            burning
                        } else {
                            1.0
                        };
                        self.attack(actor, target, multiplier * k, single, false, events);
                    }
                    Effect::Chain { .. }
                    | Effect::Barrage { .. }
                    | Effect::Waltz { .. }
                    | Effect::Volley { .. }
                    | Effect::Whirl { .. } => {}
                    Effect::Heal { percent } => self.heal(actor, target, percent, false, events),
                    Effect::Mend { percent } => self.heal(actor, target, percent, true, events),
                    Effect::Shield { percent } => {
                        let shield_bonus = 1.0 + self.units[actor.0].def.mods.heal_shield_bonus;
                        let unit = &mut self.units[target.0];
                        let amount = (unit.def.stats.max_hp as f32
                            * percent
                            * shield_bonus
                            * self.damage_scale)
                            .round() as u32;
                        unit.shield = unit.shield.max(amount);
                        events.push(Event::Shielded {
                            source: actor,
                            target,
                            amount: unit.shield,
                        });
                    }
                    Effect::Advance { fraction } => self.advance(target, fraction, events),
                    Effect::Delay { fraction } => {
                        let unit = &mut self.units[target.0];
                        unit.action_value += unit.base_action_value() * fraction;
                        events.push(Event::Delayed {
                            unit: target,
                            fraction,
                        });
                        if let Some(Passive::Knockdown { bonus }) = self.units[actor.0].passive()
                            && self.units[target.0].side != side
                        {
                            let knocked = Status {
                                kind: StatusKind::Knocked,
                                turns: 1,
                                power: bonus,
                                source: actor,
                                stacks: 1,
                                fresh: false,
                            };
                            self.add_status(target, knocked, events);
                        }
                    }
                    Effect::Status {
                        status,
                        turns,
                        power,
                    } => {
                        // Горение и яд жгут от атаки наложившего на момент наложения.
                        let power = if matches!(status, StatusKind::Burn | StatusKind::Poison) {
                            self.units[actor.0].def.stats.atk as f32 * power
                        } else {
                            power
                        };
                        let status = Status {
                            kind: status,
                            turns,
                            power,
                            source: actor,
                            stacks: 1,
                            fresh: false,
                        };
                        self.add_status(target, status, events);
                    }
                    Effect::Cleanse => {
                        let harmful: Vec<StatusKind> = self.units[target.0]
                            .statuses
                            .iter()
                            .map(|s| s.kind)
                            .filter(|k| k.harmful())
                            .collect();
                        for kind in harmful {
                            self.remove_status(target, kind, events);
                        }
                    }
                    Effect::Energy { amount } => self.gain_energy(target, amount),
                    Effect::BreakCharge => self.break_charge(target, events),
                    Effect::Detonate { multiplier } => {
                        // Весь яд разом: заряды × ходы, что ему осталось, × сила взрыва.
                        if let Some(poison) =
                            self.units[target.0].status(StatusKind::Poison).copied()
                        {
                            let power = poison.power
                                * poison.stacks as f32
                                * poison.turns as f32
                                * multiplier;
                            let amount = self.dot_amount(target, power);
                            self.remove_status(target, StatusKind::Poison, events);
                            self.pure_damage(actor, target, amount, events);
                        }
                    }
                    Effect::Revive { .. } => {}
                    Effect::Grab { turns, break_at } => {
                        if turns > 0 && self.can_grab(actor, target) {
                            let hp = self.units[actor.0].def.stats.max_hp as f32;
                            let grip = Status {
                                kind: StatusKind::Grabbed,
                                turns,
                                power: hp * break_at * self.damage_scale,
                                source: actor,
                                stacks: 1,
                                fresh: false,
                            };
                            self.add_status(target, grip, events);
                            // Замах схваченного сбит: до удара он не дойдёт.
                            self.break_charge(target, events);
                            events.push(Event::Grabbed {
                                unit: target,
                                by: actor,
                            });
                        }
                    }
                    Effect::Strip => {
                        let unit = &mut self.units[target.0];
                        if unit.shield > 0 {
                            unit.shield = 0;
                            events.push(Event::ShieldBroken { unit: target });
                        }
                        let good: Vec<StatusKind> = self.units[target.0]
                            .statuses
                            .iter()
                            .map(|s| s.kind)
                            .filter(|k| !k.harmful())
                            .collect();
                        for kind in good {
                            self.remove_status(target, kind, events);
                        }
                    }
                    Effect::Drain { multiplier, share } => {
                        let dealt = self.attack(actor, target, multiplier, single, false, events);
                        let unit = &mut self.units[actor.0];
                        if unit.is_alive() && dealt > 0 {
                            let max = unit.def.stats.max_hp;
                            let amount = ((dealt as f32 * share).round() as u32).min(max - unit.hp);
                            unit.hp += amount;
                            events.push(Event::Healed {
                                source: actor,
                                target: actor,
                                amount,
                            });
                        }
                    }
                    Effect::SeizeWind => {
                        // Стихия, которой больше всего среди живых своих; при равенстве — своя.
                        let own = self.units[actor.0].def.element;
                        let count =
                            |e: Element| self.alive(side).filter(|u| u.def.element == e).count();
                        let wind = Element::ALL
                            .into_iter()
                            .max_by_key(|&e| (count(e), e == own))
                            .unwrap_or(own);
                        self.wind = Some(wind);
                        self.wind_since = self.turn;
                        events.push(Event::WindChanged {
                            wind,
                            by: Some(actor),
                        });
                        self.wind_changed(events);
                    }
                }
            }
        }
    }

    /// Удар бойца по цели: ветер, слабость, пассивки и статусы обоих.
    /// `single` — одиночный удар (от него можно уклониться), `force_crit` — точно крит.
    fn attack(
        &mut self,
        actor: UnitId,
        target: UnitId,
        multiplier: f32,
        single: bool,
        force_crit: bool,
        events: &mut Vec<Event>,
    ) -> u32 {
        let (a, t) = (&self.units[actor.0], &self.units[target.0]);
        if single
            && a.side != t.side
            && let Some(Passive::Shadow { dodge, counter }) = t.passive()
            && self.rng.chance(dodge)
        {
            events.push(Event::Dodged { unit: target });
            // Ответный удар: от него не уклониться, и он не порождает новых.
            let reach = std::mem::replace(&mut self.reach, Reach::Melee);
            self.attack(target, actor, counter, false, false, events);
            self.reach = reach;
            return 0;
        }
        // Эфирный барьер: дальнее и магия не проходят (статус или пассивка под щитом).
        let shielded_ward = t.shield > 0 && matches!(t.passive(), Some(Passive::AetherWard { .. }));
        if !self.reach.is_melee()
            && a.side != t.side
            && (t.status(StatusKind::Ward).is_some() || shielded_ward)
        {
            events.push(Event::Warded { unit: target });
            return 0;
        }
        let (a, t) = (&self.units[actor.0], &self.units[target.0]);
        let mut k = multiplier;
        if self.wind == Some(a.def.element) {
            k *= 1.0 + WIND_BONUS;
        }
        if let Some(Passive::Finisher { bonus, below, .. }) = a.passive()
            && t.hp_ratio() < below
        {
            k *= 1.0 + bonus;
        }
        // «Ярость»: чем меньше здоровья, тем сильнее удар.
        if let Some(Passive::Fury { rage }) = a.passive() {
            k *= fury_bonus(rage, a.hp_ratio());
        }
        if let Some(blind) = a.status(StatusKind::Blind) {
            k *= (1.0 - blind.power).max(0.0);
        }
        if let Some(empower) = a.status(StatusKind::Empower) {
            k *= 1.0 + empower.power;
        }
        if let Some(fortify) = t.status(StatusKind::Fortify) {
            k *= (1.0 - fortify.power).max(0.0);
        }
        // Свои под щитом бьют сильнее, если в отряде есть «Гальваника».
        if a.shield > 0
            && let Some(bonus) = self.alive(a.side).find_map(|u| match u.passive() {
                Some(Passive::Galvanic { bonus }) => Some(bonus),
                _ => None,
            })
        {
            k *= 1.0 + bonus;
        }
        if let Some(Passive::Venom { per_stack }) = a.passive()
            && let Some(poison) = t.status(StatusKind::Poison)
        {
            k *= 1.0 + per_stack * poison.stacks as f32;
        }
        // Бонусы построения отряда (решение #141).
        if a.side == Side::Ally && self.front == 1 && !self.in_front(actor) {
            k *= 1.0 + SPEAR_POWER;
        }
        if t.side == Side::Ally && self.front == 3 && self.in_front(target) {
            k *= 1.0 - WALL_GUARD;
        }
        if let Some(knocked) = t.status(StatusKind::Knocked) {
            k *= 1.0 + knocked.power;
        }
        // «Охотница за щитами»: по цели под щитом — сильнее.
        if t.shield > 0
            && let Some(Passive::Breaker { bonus }) = a.passive()
        {
            k *= 1.0 + bonus;
        }
        // «Эфирный барьер» (пассивка): дальнее и магия по бойцу слабее.
        if !self.reach.is_melee()
            && let Some(Passive::AetherWard { cut }) = t.passive()
        {
            k *= 1.0 - cut;
        }
        // «Последний рубеж»: раненый держится крепче.
        if let Some(Passive::LastStand { below, guard }) = t.passive()
            && t.hp_ratio() < below
        {
            k *= 1.0 - guard;
        }
        // Снижение входящего урона от сетов/реликвий.
        if t.def.mods.dmg_cut > 0.0 {
            k *= (1.0 - t.def.mods.dmg_cut).max(0.2);
        }
        let mark = t.status(StatusKind::Mark).map(|m| m.power);
        let raw = a.def.stats.atk as f32 * k * (1.0 + mark.unwrap_or(0.0));
        let weakness = a.def.element.is_strong_against(t.def.element);
        if mark.is_some() {
            self.remove_status(target, StatusKind::Mark, events);
        }
        let dealt = self.hit(Some(actor), target, raw, weakness, force_crit, events);
        // Вампиризм от сетов и реликвий.
        let lifesteal = self.units[actor.0].def.mods.lifesteal;
        if lifesteal > 0.0 && dealt > 0 && self.units[actor.0].is_alive() {
            let unit = &mut self.units[actor.0];
            let max = unit.def.stats.max_hp;
            let heal = ((dealt as f32 * lifesteal).round() as u32).min(max - unit.hp);
            if heal > 0 {
                unit.hp += heal;
                events.push(Event::Healed {
                    source: actor,
                    target: actor,
                    amount: heal,
                });
            }
        }
        // Шипы и отражение от реликвий: ударивший получает долю урона обратно.
        let thorns = match self.units[target.0].passive() {
            Some(Passive::Thorns { reflect }) => reflect,
            _ => 0.0,
        } + self.units[target.0].def.mods.reflect_bonus;
        if thorns > 0.0
            && self.units[actor.0].is_alive()
            && self.units[actor.0].side != self.units[target.0].side
        {
            let back = (dealt as f32 * thorns).round() as u32;
            self.pure_damage(target, actor, back, events);
        }
        // Добил — продвижение по шкале («Добивающий») и энергия от реликвий.
        if !self.units[target.0].is_alive() && self.units[actor.0].is_alive() {
            if let Some(Passive::Finisher { advance, .. }) = self.units[actor.0].passive()
                && advance > 0.0
            {
                self.advance(actor, advance, events);
            }
            let kill_e = self.units[actor.0].def.mods.kill_energy;
            if kill_e > 0 {
                self.gain_energy(actor, kill_e);
            }
        }
        dealt
    }

    fn fire_broadside(&mut self, events: &mut Vec<Event>) {
        self.broadside = 0;
        events.push(Event::BroadsideFired);
        let mut raw = self.ship.broadside_power as f32;
        if self.ship_kind == BroadsideKind::IronRamShield {
            raw *= 1.15;
        }
        if self.cannon_mod == CannonMod::Harpoon {
            raw *= 1.15;
        }
        let foes = self.alive_ids(Side::Enemy);
        for target in foes.iter().copied() {
            self.hit(None, target, raw, false, false, events);
        }
        // Особый эффект уникального корабля.
        match self.ship_kind {
            BroadsideKind::Standard => {}
            BroadsideKind::GrapeshotHaste => {
                for ally in self.alive_ids(Side::Ally) {
                    self.advance(ally, 0.15, events);
                }
            }
            BroadsideKind::StormShock => {
                let src = self.alive_ids(Side::Ally).first().copied().unwrap_or(UnitId(0));
                for foe in self.alive_ids(Side::Enemy) {
                    let u = &mut self.units[foe.0];
                    u.action_value += u.base_action_value() * 0.20;
                    events.push(Event::Delayed {
                        unit: foe,
                        fraction: 0.20,
                    });
                    self.add_status(
                        foe,
                        Status {
                            kind: StatusKind::Sunder,
                            turns: 2,
                            power: 0.20,
                            source: src,
                            stacks: 1,
                            fresh: false,
                        },
                        events,
                    );
                }
            }
            BroadsideKind::IronRamShield => {
                let src = self.alive_ids(Side::Ally).first().copied().unwrap_or(UnitId(0));
                for ally in self.alive_ids(Side::Ally) {
                    let u = &mut self.units[ally.0];
                    let sh = (u.def.stats.max_hp as f32 * 0.15 * self.damage_scale).round() as u32;
                    u.shield = u.shield.max(sh);
                    events.push(Event::Shielded {
                        source: src,
                        target: ally,
                        amount: u.shield,
                    });
                }
            }
            BroadsideKind::AetherBeamWind => {
                // Развернуть ветер в преобладающую стихию отряда + 15 энергии всем.
                let mut counts = [0u32; 5];
                for u in self.alive(Side::Ally) {
                    if let Some(i) = Element::ALL.iter().position(|e| *e == u.def.element) {
                        counts[i] += 1;
                    }
                }
                if let Some((best_i, _)) = counts.iter().enumerate().max_by_key(|&(_, c)| c) {
                    let best = Element::ALL[best_i];
                    if self.wind != Some(best) {
                        self.wind = Some(best);
                        self.wind_since = self.turn;
                        events.push(Event::WindChanged {
                            wind: best,
                            by: None,
                        });
                    }
                }
                for ally in self.alive_ids(Side::Ally) {
                    self.gain_energy(ally, 15);
                }
            }
        }
        // Особый эффект тюнинга орудий.
        match self.cannon_mod {
            CannonMod::Incendiary => {
                let src = self.alive_ids(Side::Ally).first().copied().unwrap_or(UnitId(0));
                let burn_pow = raw * 0.25;
                for foe in self.alive_ids(Side::Enemy) {
                    self.add_status(
                        foe,
                        Status {
                            kind: StatusKind::Burn,
                            turns: 2,
                            power: burn_pow,
                            source: src,
                            stacks: 1,
                            fresh: false,
                        },
                        events,
                    );
                }
            }
            CannonMod::Aether => {
                for ally in self.alive_ids(Side::Ally) {
                    self.gain_energy(ally, 10);
                }
            }
            CannonMod::Standard | CannonMod::Harpoon => {}
        }
    }

    fn hit(
        &mut self,
        source: Option<UnitId>,
        target: UnitId,
        raw: f32,
        weakness: bool,
        force_crit: bool,
        events: &mut Vec<Event>,
    ) -> u32 {
        let (crit_bonus, crit_dmg_bonus, armor_pen) = source
            .map(|s| {
                let m = &self.units[s.0].def.mods;
                (m.crit_bonus, m.crit_dmg_bonus, m.armor_pen)
            })
            .unwrap_or((0.0, 0.0, 0.0));
        let crit = self.rng.chance((CRIT_CHANCE + crit_bonus).clamp(0.0, 1.0)) || force_crit;
        let variance = self.rng.range_f32(0.95, 1.05);
        let def = self.defense(target) * (1.0 - armor_pen.clamp(0.0, 0.8));
        let mut amount = raw * self.damage_scale * 100.0 / (100.0 + def) * variance;
        if weakness {
            amount *= WEAKNESS_MULTIPLIER;
        }
        if crit {
            amount *= CRIT_MULTIPLIER + crit_dmg_bonus;
        }
        let amount = amount.round().max(1.0) as u32;

        // Сначала урон принимает щит, остаток — здоровье.
        let unit = &mut self.units[target.0];
        let absorbed = amount.min(unit.shield);
        let had_shield = unit.shield > 0;
        unit.shield -= absorbed;
        let shield_broken = had_shield && unit.shield == 0;
        let (lost, saved) = self.lose_hp(target, amount - absorbed);
        let unit = &mut self.units[target.0];
        let (side, alive) = (unit.side, unit.is_alive());
        // Урон по замахивающемуся копится; набралось — замах сорван.
        let mut broken = false;
        if let Some(taken) = unit.charging.as_mut() {
            *taken += amount;
            let break_at = unit
                .def
                .skill
                .as_ref()
                .and_then(|s| s.break_at)
                .unwrap_or(CHARGE_BREAK)
                * self.damage_scale;
            broken = alive && *taken as f32 >= unit.def.stats.max_hp as f32 * break_at;
        }
        events.push(Event::Damage {
            source,
            target,
            // Спасённый «Не сегодня» теряет всё, кроме единицы здоровья, — так и показываем.
            amount: if saved.is_some() {
                lost + absorbed
            } else {
                amount
            },
            weakness,
            crit,
            absorbed,
        });
        if shield_broken {
            events.push(Event::ShieldBroken { unit: target });
            self.remove_status(target, StatusKind::Ward, events);
        }
        if broken {
            self.break_charge(target, events);
        }
        if alive {
            self.loosen(target, amount, events);
        }
        self.after_loss(target, saved, events);
        if alive && side == Side::Ally {
            self.gain_energy(target, ENERGY_ON_HIT);
        }
        amount
    }
}
