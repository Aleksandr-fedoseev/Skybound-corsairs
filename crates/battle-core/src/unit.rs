//! Описание бойцов: стихии, роли, характеристики и умения.

use serde::{Deserialize, Serialize};

/// Стихия героя или врага. Атака по слабости даёт бонус к урону.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Wind,
    Lightning,
    Powder,
    Steel,
    Mist,
}

impl Element {
    pub const ALL: [Element; 5] = [
        Element::Wind,
        Element::Mist,
        Element::Lightning,
        Element::Steel,
        Element::Powder,
    ];

    /// Круг стихий: каждая сильна против следующей.
    /// Ветер → Туман → Молния → Сталь → Порох → Ветер.
    pub fn beats(self) -> Element {
        match self {
            Element::Wind => Element::Mist,
            Element::Mist => Element::Lightning,
            Element::Lightning => Element::Steel,
            Element::Steel => Element::Powder,
            Element::Powder => Element::Wind,
        }
    }

    pub fn is_strong_against(self, other: Element) -> bool {
        self.beats() == other
    }
}

/// Роль героя в экипаже. В бою влияет только на решения автобоя.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Канонир: урон по площади.
    Gunner,
    /// Дуэлянт: урон по одной цели.
    Duelist,
    /// Абордажник: танк.
    Boarder,
    /// Навигатор: ускоряет своих, замедляет врагов.
    Navigator,
    /// Корабельный врач: лечение.
    Medic,
    /// Шаман ветра: контроль.
    WindShaman,
    /// Саботажник: яды и ослабление.
    Saboteur,
    /// Бард: энергия ульт отряду.
    Bard,
    /// Берсерк: урон по площади, сильнее раненым.
    Berserker,
}

impl Role {
    /// Поддержка — цель охотников (`Aim::Support`).
    pub fn supports(self) -> bool {
        matches!(
            self,
            Role::Medic | Role::Navigator | Role::WindShaman | Role::Bard
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stats {
    pub max_hp: u32,
    pub atk: u32,
    pub def: u32,
    pub spd: u32,
}

/// На кого действует эффект. «Враги» и «союзники» считаются относительно того, кто действует.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    SingleEnemy,
    AllEnemies,
    /// Все враги, кроме основной цели (брызги удара).
    OtherEnemies,
    SingleAlly,
    AllAllies,
    Myself,
}

/// Статус на бойце: держится `turns` его ходов (решение #135).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    /// Горение: в начале своего хода теряет здоровье; сила — доля атаки поджёгшего.
    Burn,
    /// Ослепление: бьёт слабее на долю силы.
    Blind,
    /// Метка: следующий удар по цели сильнее на долю силы, после удара метка снимается.
    Mark,
    /// Сбит с ног: до своего хода получает больше урона на долю силы.
    Knocked,
    /// Регенерация: в начале своего хода лечится на долю здоровья.
    Regen,
    /// Усиление: бьёт сильнее на долю силы.
    Empower,
    /// Защита: получает от ударов меньше урона на долю силы.
    Fortify,
    /// Яд: в начале своего хода теряет здоровье за каждый заряд (до `POISON_STACKS`); сила —
    /// урон одного заряда (доля атаки отравившего).
    Poison,
    /// Разрыв брони: защита меньше на долю силы.
    Sunder,
    /// Провокация: удары врагов «по построению» идут в этого бойца (решение #142).
    Taunt,
    /// Эфирный барьер: дальние удары и заклинания по бойцу не проходят; сбили щит — барьер
    /// гаснет (решение #203).
    Ward,
    /// Схвачен: пропускает свои ходы, держит `source`. Сила — сколько урона ещё надо нанести
    /// держащему, чтобы он отпустил.
    Grabbed,
}

impl StatusKind {
    /// Вредит тому, на ком висит: такие снимает очищение.
    pub fn harmful(self) -> bool {
        !matches!(
            self,
            StatusKind::Regen
                | StatusKind::Empower
                | StatusKind::Fortify
                | StatusKind::Taunt
                | StatusKind::Ward
        )
    }
}

/// Статус на бойце во время боя.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub kind: StatusKind,
    /// Сколько ещё своих ходов держится.
    pub turns: u32,
    /// Сила: у горения — урон за ход до защиты, у остальных — доля.
    pub power: f32,
    pub source: UnitId,
    /// Заряды яда (у остальных статусов — 1).
    #[serde(default = "one")]
    pub stacks: u32,
    /// Наложен в собственный ход бойца: этот ход не считается, статус держится полные `turns`.
    #[serde(default)]
    pub fresh: bool,
}

fn one() -> u32 {
    1
}

/// Пассивка героя: действует всегда, без хода и энергии (решение #135).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Passive {
    /// Урон по целям ниже `below` здоровья больше на `bonus`; добил — сразу продвинулся на `advance` хода.
    Finisher {
        bonus: f32,
        below: f32,
        advance: f32,
    },
    /// Каждое действие заряжает залп корабля ещё на `charge`.
    Gunner { charge: u32 },
    /// Шанс `dodge` уклониться от одиночного удара и ответить ударом силой `counter`.
    Shadow { dodge: f32, counter: f32 },
    /// Раз за бой союзник, получивший смертельный удар, остаётся жив и лечится на `heal` здоровья.
    Guardian { heal: f32 },
    /// Ветер боя сменился — все свои продвигаются на `advance` хода.
    WindReader { advance: f32 },
    /// Отброшенные этим бойцом враги до своего хода получают на `bonus` больше урона.
    Knockdown { bonus: f32 },
    /// Возвращает ударившему долю `reflect` полученного урона.
    Thorns { reflect: f32 },
    /// Союзник жмёт ульту — остальные свои получают `energy` энергии.
    Rhythm { energy: u32 },
    /// Свои под щитом бьют сильнее на `bonus`.
    Galvanic { bonus: f32 },
    /// Урон по отравленным больше на `per_stack` за каждый заряд яда.
    Venom { per_stack: f32 },
    /// В начале своего хода лечится на долю `heal` здоровья.
    Hearty { heal: f32 },
    /// По цели под щитом урон больше на `bonus`.
    Breaker { bonus: f32 },
    /// Здоровья меньше доли `below` — урон по бойцу меньше на `guard`.
    LastStand { below: f32, guard: f32 },
    /// Дальние удары и заклинания по бойцу слабее на `cut`, а пока на нём щит — не проходят
    /// вовсе (решение #203).
    AetherWard { cut: f32 },
    /// «Ярость»: урон больше на `rage` × доля потерянного здоровья (полздоровья — +`rage`/2).
    Fury { rage: f32 },
}

impl Passive {
    /// Пассивка сильнее в `k` раз (звёзды героя, решение #136).
    pub fn scale(&mut self, k: f32) {
        match self {
            Passive::Finisher { bonus, advance, .. } => {
                *bonus *= k;
                *advance *= k;
            }
            Passive::Gunner { charge } => *charge = (*charge as f32 * k).round() as u32,
            Passive::Shadow { dodge, counter } => {
                *dodge *= k;
                *counter *= k;
            }
            Passive::Guardian { heal } => *heal *= k,
            Passive::WindReader { advance } => *advance *= k,
            Passive::Knockdown { bonus } => *bonus *= k,
            Passive::Thorns { reflect } => *reflect *= k,
            Passive::Rhythm { energy } => *energy = (*energy as f32 * k).round() as u32,
            Passive::Galvanic { bonus } => *bonus *= k,
            Passive::Venom { per_stack } => *per_stack *= k,
            Passive::Hearty { heal } => *heal *= k,
            Passive::Breaker { bonus } => *bonus *= k,
            Passive::LastStand { guard, .. } => *guard = (*guard * k).min(0.6),
            Passive::AetherWard { cut } => *cut = (*cut * k).min(0.7),
            Passive::Fury { rage } => *rage *= k,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PassiveDef {
    pub name: String,
    #[serde(flatten)]
    pub passive: Passive,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    /// Урон: множитель от атаки действующего бойца.
    Damage { multiplier: f32 },
    /// Урон с множителем `multiplier`, по горящим целям — ещё ×`burning`.
    Blast { multiplier: f32, burning: f32 },
    /// Удар по цели; добил — перескакивает на следующего врага с той же силой.
    Chain { multiplier: f32 },
    /// `hits` ударов по случайным врагам; по ослеплённым — всегда крит.
    Barrage { hits: u32, multiplier: f32 },
    /// Вальс: удар по каждому живому врагу по очереди (`multiplier`), самый раненый — последним,
    /// сильнее в `finale` раз. Каждый удар отдельный: пассивки на удар срабатывают на каждом.
    Waltz { multiplier: f32, finale: f32 },
    /// `waves` волн по всем живым врагам, каждая — `multiplier`; по горящим — ещё ×`burning`.
    Volley {
        waves: u32,
        multiplier: f32,
        burning: f32,
    },
    /// Повесить статус на `turns` ходов цели. У горения `power` — доля атаки, у остальных — доля.
    Status {
        status: StatusKind,
        turns: u32,
        power: f32,
    },
    /// Снять с цели вредные статусы.
    Cleanse,
    /// Лечение, излишек сверх полного здоровья становится щитом.
    Mend { percent: f32 },
    /// Энергия ульты.
    Energy { amount: u32 },
    /// Сорвать замах цели (как будто её сбили уроном).
    BreakCharge,
    /// Лечение: доля от максимального здоровья цели (0.3 = 30%).
    Heal { percent: f32 },
    /// Щит: поглощает урон, пока его не собьют; размер — доля от максимального здоровья цели.
    /// Новый щит не складывается со старым — остаётся больший.
    Shield { percent: f32 },
    /// Сдвинуть цель вперёд по шкале ходов: доля от её полного хода (0.25 = 25%).
    Advance { fraction: f32 },
    /// Отодвинуть цель назад по шкале ходов.
    Delay { fraction: f32 },
    /// Развернуть ветер боя на стихию, которой больше всего в своём отряде.
    SeizeWind,
    /// Поднять павшего союзника с долей `percent` здоровья (первого павшего по месту в отряде).
    Revive { percent: f32 },
    /// Взорвать яд на цели: весь урон, что он нанёс бы до конца, ×`multiplier` сразу.
    Detonate { multiplier: f32 },
    /// Снять защиту: сбить щит и снять усиления (регенерацию, усиление, защиту, провокацию).
    Strip,
    /// Удар, часть нанесённого урона (`share`) лечит бьющего.
    Drain { multiplier: f32, share: f32 },
    /// Вихрь: `spins` оборотов, каждый бьёт всех живых врагов (`multiplier`); после оборота
    /// бьющий лечится на `share` нанесённого за этот оборот.
    Whirl {
        spins: u32,
        multiplier: f32,
        share: f32,
    },
    /// Схватить цель: она пропускает `turns` своих ходов, а бьющий до тех пор бьёт только её.
    /// Отпускает, получив урон в долю `break_at` своего здоровья, погибнув или когда схваченный
    /// жмёт ульту. Последнего свободного бойца не схватить.
    Grab { turns: u32, break_at: f32 },
}

impl Effect {
    /// Сила урона: растёт с уровнем умения, звёздами и усилениями.
    pub fn damage_mut(&mut self) -> Option<&mut f32> {
        match self {
            Effect::Damage { multiplier }
            | Effect::Blast { multiplier, .. }
            | Effect::Chain { multiplier }
            | Effect::Barrage { multiplier, .. }
            | Effect::Waltz { multiplier, .. }
            | Effect::Volley { multiplier, .. }
            | Effect::Detonate { multiplier }
            | Effect::Drain { multiplier, .. }
            | Effect::Whirl { multiplier, .. } => Some(multiplier),
            Effect::Status {
                status: StatusKind::Burn | StatusKind::Poison,
                power,
                ..
            } => Some(power),
            _ => None,
        }
    }

    /// Сила лечения.
    pub fn heal_mut(&mut self) -> Option<&mut f32> {
        match self {
            Effect::Heal { percent } | Effect::Mend { percent } | Effect::Revive { percent } => {
                Some(percent)
            }
            _ => None,
        }
    }

    pub fn deals_damage(&self) -> bool {
        matches!(
            self,
            Effect::Damage { .. }
                | Effect::Blast { .. }
                | Effect::Chain { .. }
                | Effect::Barrage { .. }
                | Effect::Waltz { .. }
                | Effect::Volley { .. }
                | Effect::Detonate { .. }
                | Effect::Drain { .. }
                | Effect::Whirl { .. }
        )
    }
}

/// Чем бьёт умение: вблизи, издалека или магией (решение #203). Дальнее и магию гасит
/// эфирный барьер.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    #[default]
    Melee,
    Ranged,
    Magic,
}

impl Reach {
    pub fn is_melee(&self) -> bool {
        *self == Reach::Melee
    }
}

/// В кого бьёт умение с целью «один враг» (решение #140). Не `Line` — цель выбирается сама,
/// даже если игрок нажал на другого врага.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aim {
    /// По построению: враги чаще бьют фронт отряда (`FRONT_WEIGHT`); герои — как выбрал игрок
    /// или по умолчанию (замах, слабость, меньше здоровья).
    #[default]
    Line,
    /// Самый раненый (наименьшая доля здоровья).
    Weakest,
    /// С самой сильной атакой.
    Strongest,
    /// Танк (абордажник); нет — самый крепкий по здоровью.
    Tank,
    /// Поддержка (врач, навигатор, шаман ветра); нет — самый раненый.
    Support,
}

impl Aim {
    pub fn is_line(&self) -> bool {
        *self == Aim::Line
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TargetedEffect {
    pub target: Target,
    #[serde(flatten)]
    pub effect: Effect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ability {
    pub name: String,
    pub effects: Vec<TargetedEffect>,
    /// Только для умения: раз во сколько своих ходов оно срабатывает (3 — на каждом третьем).
    /// Для обычной атаки и ульты не используется.
    #[serde(default)]
    pub cooldown: u32,
    /// Умение с замахом: сначала ход на замах (его видно), удар — следующим ходом.
    /// Если за замах боец получил достаточно урона (`CHARGE_BREAK`), удар сорван.
    #[serde(default)]
    pub charge: bool,
    /// Свой порог срыва замаха (доля здоровья); без него — `CHARGE_BREAK`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub break_at: Option<f32>,
    /// В кого бьют эффекты «один враг».
    #[serde(default, skip_serializing_if = "Aim::is_line")]
    pub aim: Aim,
    /// Вблизи, издалека или магией.
    #[serde(default, skip_serializing_if = "Reach::is_melee")]
    pub reach: Reach,
}

impl Ability {
    pub fn grabs(&self) -> bool {
        self.effects
            .iter()
            .any(|e| matches!(e.effect, Effect::Grab { .. }))
    }

    pub fn heals(&self) -> bool {
        self.effects
            .iter()
            .any(|e| matches!(e.effect, Effect::Heal { .. } | Effect::Mend { .. }))
    }
}

/// Боевые модификаторы от сетов снаряжения, реликвий и пробуждения.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnitMods {
    /// Доп. шанс крита (0.12 = +12%).
    pub crit_bonus: f32,
    /// Доп. множитель крита (0.25 = +25% к базовому CRIT_MULTIPLIER).
    pub crit_dmg_bonus: f32,
    /// Доля игнорируемой брони цели (0.20 = −20% DEF врага).
    pub armor_pen: f32,
    /// Вампиризм: доля прямого урона, возвращаемая как лечение.
    pub lifesteal: f32,
    /// Стартовый щит в начале боя (доля max_hp).
    pub start_shield: f32,
    /// Стартовая энергия ульты в начале боя.
    pub start_energy: u32,
    /// Снижение входящего прямого урона (0.12 = −12%).
    pub dmg_cut: f32,
    /// Бонус к исходящему лечению и щитам (0.15 = +15%).
    pub heal_shield_bonus: f32,
    /// Доп. энергия при добивании врага (реликвии).
    pub kill_energy: u32,
    /// Смена ветра в свою стихию при ульте (реликвия «Компас Ветров»).
    pub ult_seize_wind: bool,
    /// Раз за бой спасти себя от смертельного удара с щитом (доля max_hp).
    pub cheat_death_shield: f32,
    /// Доля отражения входящего урона обратно атакующему (реликвии/пробуждение).
    pub reflect_bonus: f32,
}

impl UnitMods {
    pub fn add(&mut self, other: &UnitMods) {
        self.crit_bonus += other.crit_bonus;
        self.crit_dmg_bonus += other.crit_dmg_bonus;
        self.armor_pen += other.armor_pen;
        self.lifesteal += other.lifesteal;
        self.start_shield += other.start_shield;
        self.start_energy = self.start_energy.saturating_add(other.start_energy);
        self.dmg_cut = (self.dmg_cut + other.dmg_cut).min(0.6);
        self.heal_shield_bonus += other.heal_shield_bonus;
        self.kill_energy = self.kill_energy.saturating_add(other.kill_energy);
        self.ult_seize_wind |= other.ult_seize_wind;
        self.cheat_death_shield = self.cheat_death_shield.max(other.cheat_death_shield);
        self.reflect_bonus += other.reflect_bonus;
    }

    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }
}

/// Готовый к бою боец: характеристики уже посчитаны с учётом уровня и снаряжения.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitDef {
    pub id: String,
    pub name: String,
    pub element: Element,
    #[serde(default)]
    pub role: Option<Role>,
    pub stats: Stats,
    pub basic: Ability,
    #[serde(default)]
    pub skill: Option<Ability>,
    #[serde(default)]
    pub ultimate: Option<Ability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passive: Option<PassiveDef>,
    #[serde(default, skip_serializing_if = "UnitMods::is_zero")]
    pub mods: UnitMods,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UnitId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Ally,
    Enemy,
}

impl Side {
    pub fn opposite(self) -> Side {
        match self {
            Side::Ally => Side::Enemy,
            Side::Enemy => Side::Ally,
        }
    }
}

/// Боец во время боя.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub side: Side,
    pub def: UnitDef,
    pub hp: u32,
    /// Энергия для ульты, от 0 до [`crate::ENERGY_MAX`].
    pub energy: u32,
    /// Сколько «расстояния» осталось до хода. Ходит боец с наименьшим значением.
    pub action_value: f32,
    pub turns_taken: u32,
    /// Сколько своих ходов осталось до умения; 0 — умение готово.
    pub skill_cooldown: u32,
    /// Идёт замах умения: сколько урона боец получил с его начала.
    pub charging: Option<u32>,
    /// Щит: столько урона поглотит до здоровья.
    #[serde(default)]
    pub shield: u32,
    #[serde(default)]
    pub statuses: Vec<Status>,
    /// Пассивка «раз за бой» уже сработала.
    #[serde(default)]
    pub passive_spent: bool,
    /// Спасение от смерти от реликвии уже сработало.
    #[serde(default)]
    pub cheat_death_spent: bool,
}

impl Unit {
    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }

    pub fn hp_ratio(&self) -> f32 {
        self.hp as f32 / self.def.stats.max_hp.max(1) as f32
    }

    /// Полная длина хода: чем выше скорость, тем короче.
    pub fn base_action_value(&self) -> f32 {
        crate::ACTION_GAUGE / self.def.stats.spd.max(1) as f32
    }

    pub fn skill_ready(&self) -> bool {
        self.is_alive() && self.def.skill.is_some() && self.skill_cooldown == 0
    }

    /// Перезарядка умения в начале боя и после его применения.
    pub fn skill_cooldown_start(&self) -> u32 {
        self.def
            .skill
            .as_ref()
            .map_or(0, |s| s.cooldown.saturating_sub(1))
    }

    pub fn status(&self, kind: StatusKind) -> Option<&Status> {
        self.statuses.iter().find(|s| s.kind == kind)
    }

    /// Кто держит бойца, если он схвачен.
    pub fn held_by(&self) -> Option<UnitId> {
        self.status(StatusKind::Grabbed).map(|s| s.source)
    }

    pub fn passive(&self) -> Option<Passive> {
        self.def.passive.as_ref().map(|p| p.passive)
    }

    pub fn ultimate_ready(&self) -> bool {
        self.is_alive() && self.def.ultimate.is_some() && self.energy >= crate::ENERGY_MAX
    }
}
