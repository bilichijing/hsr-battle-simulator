use crate::types::Element;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseStats {
    pub hp_base: f64,
    pub atk_base: f64,
    pub def_base: f64,
    pub spd_base: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub energy_max: f64,
    pub aggro: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatBonus {
    pub hp_pct: f64,
    pub hp_flat: f64,
    /// Convertible HP added by another character (excluded from recursive HP conversion like RobinS A2)
    pub hp_convert: f64,

    pub atk_pct: f64,
    pub atk_flat: f64,
    /// Convertible ATK added by stat-transfer buffs (Astra Skill02, RobinS A2) - excluded from recursive ATK conversion
    pub atk_convert: f64,

    pub def_pct: f64,
    pub def_flat: f64,

    pub spd_pct: f64,
    pub spd_flat: f64,

    pub crit_rate: f64,
    pub crit_dmg: f64,

    pub dmg_bonus: f64,
    pub elem_dmg: BTreeMap<Element, f64>,
    pub basic_dmg_bonus: f64,
    pub skill_dmg_bonus: f64,
    pub ultra_dmg_bonus: f64,
    pub fua_dmg_bonus: f64,

    pub break_effect: f64,
    pub effect_hit: f64,
    pub effect_res: f64,
    pub energy_regen: f64,
    pub outgoing_heal: f64,

    pub res_pen: f64,
    pub elem_res_pen: BTreeMap<Element, f64>,

    pub def_ignore_all: f64,
    pub def_ignore_basic: f64,
    pub def_ignore_ultra: f64,
    pub def_ignore_enhanced_basic: f64,
}

impl StatBonus {
    pub fn add_assign(&mut self, other: &StatBonus) {
        self.hp_pct += other.hp_pct;
        self.hp_flat += other.hp_flat;
        self.hp_convert += other.hp_convert;
        self.atk_pct += other.atk_pct;
        self.atk_flat += other.atk_flat;
        self.atk_convert += other.atk_convert;
        self.def_pct += other.def_pct;
        self.def_flat += other.def_flat;
        self.spd_pct += other.spd_pct;
        self.spd_flat += other.spd_flat;
        self.crit_rate += other.crit_rate;
        self.crit_dmg += other.crit_dmg;
        self.dmg_bonus += other.dmg_bonus;
        for (e, v) in &other.elem_dmg {
            *self.elem_dmg.entry(*e).or_insert(0.0) += *v;
        }
        self.basic_dmg_bonus += other.basic_dmg_bonus;
        self.skill_dmg_bonus += other.skill_dmg_bonus;
        self.ultra_dmg_bonus += other.ultra_dmg_bonus;
        self.fua_dmg_bonus += other.fua_dmg_bonus;
        self.break_effect += other.break_effect;
        self.effect_hit += other.effect_hit;
        self.effect_res += other.effect_res;
        self.energy_regen += other.energy_regen;
        self.outgoing_heal += other.outgoing_heal;
        self.res_pen += other.res_pen;
        for (e, v) in &other.elem_res_pen {
            *self.elem_res_pen.entry(*e).or_insert(0.0) += *v;
        }
        self.def_ignore_all += other.def_ignore_all;
        self.def_ignore_basic += other.def_ignore_basic;
        self.def_ignore_ultra += other.def_ignore_ultra;
        self.def_ignore_enhanced_basic += other.def_ignore_enhanced_basic;
    }

    pub fn scaled(&self, factor: f64) -> StatBonus {
        let mut out = self.clone();
        out.hp_pct *= factor;
        out.hp_flat *= factor;
        out.hp_convert *= factor;
        out.atk_pct *= factor;
        out.atk_flat *= factor;
        out.atk_convert *= factor;
        out.def_pct *= factor;
        out.def_flat *= factor;
        out.spd_pct *= factor;
        out.spd_flat *= factor;
        out.crit_rate *= factor;
        out.crit_dmg *= factor;
        out.dmg_bonus *= factor;
        for v in out.elem_dmg.values_mut() {
            *v *= factor;
        }
        out.basic_dmg_bonus *= factor;
        out.skill_dmg_bonus *= factor;
        out.ultra_dmg_bonus *= factor;
        out.fua_dmg_bonus *= factor;
        out.break_effect *= factor;
        out.effect_hit *= factor;
        out.effect_res *= factor;
        out.energy_regen *= factor;
        out.outgoing_heal *= factor;
        out.res_pen *= factor;
        for v in out.elem_res_pen.values_mut() {
            *v *= factor;
        }
        out.def_ignore_all *= factor;
        out.def_ignore_basic *= factor;
        out.def_ignore_ultra *= factor;
        out.def_ignore_enhanced_basic *= factor;
        out
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FinalStats {
    pub hp: f64,
    pub hp_non_convert: f64,
    pub atk: f64,
    pub atk_non_convert: f64,
    pub defense: f64,
    pub spd: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub dmg_bonus: f64,
    pub elem_dmg: BTreeMap<Element, f64>,
    pub basic_dmg_bonus: f64,
    pub skill_dmg_bonus: f64,
    pub ultra_dmg_bonus: f64,
    pub fua_dmg_bonus: f64,
    pub break_effect: f64,
    pub effect_hit: f64,
    pub effect_res: f64,
    pub energy_regen: f64,
    pub outgoing_heal: f64,
    pub res_pen: f64,
    pub elem_res_pen: BTreeMap<Element, f64>,
    pub def_ignore_all: f64,
    pub def_ignore_basic: f64,
    pub def_ignore_ultra: f64,
    pub def_ignore_enhanced_basic: f64,
    pub energy_max: f64,
}

impl FinalStats {
    pub fn compute(base: &BaseStats, bonus: &StatBonus) -> Self {
        let hp_non_convert = base.hp_base * (1.0 + bonus.hp_pct) + bonus.hp_flat;
        let atk_non_convert = base.atk_base * (1.0 + bonus.atk_pct) + bonus.atk_flat;
        Self {
            hp: hp_non_convert + bonus.hp_convert,
            hp_non_convert,
            atk: atk_non_convert + bonus.atk_convert,
            atk_non_convert,
            defense: base.def_base * (1.0 + bonus.def_pct) + bonus.def_flat,
            spd: (base.spd_base * (1.0 + bonus.spd_pct) + bonus.spd_flat).max(1.0),
            crit_rate: base.crit_rate + bonus.crit_rate,
            crit_dmg: base.crit_dmg + bonus.crit_dmg,
            dmg_bonus: bonus.dmg_bonus,
            elem_dmg: bonus.elem_dmg.clone(),
            basic_dmg_bonus: bonus.basic_dmg_bonus,
            skill_dmg_bonus: bonus.skill_dmg_bonus,
            ultra_dmg_bonus: bonus.ultra_dmg_bonus,
            fua_dmg_bonus: bonus.fua_dmg_bonus,
            break_effect: bonus.break_effect,
            effect_hit: bonus.effect_hit,
            effect_res: bonus.effect_res,
            energy_regen: bonus.energy_regen,
            outgoing_heal: bonus.outgoing_heal,
            res_pen: bonus.res_pen,
            elem_res_pen: bonus.elem_res_pen.clone(),
            def_ignore_all: bonus.def_ignore_all,
            def_ignore_basic: bonus.def_ignore_basic,
            def_ignore_ultra: bonus.def_ignore_ultra,
            def_ignore_enhanced_basic: bonus.def_ignore_enhanced_basic,
            energy_max: base.energy_max,
        }
    }

    pub fn elem_dmg_for(&self, e: Element) -> f64 {
        self.elem_dmg.get(&e).copied().unwrap_or(0.0)
    }

    pub fn elem_res_pen_for(&self, e: Element) -> f64 {
        self.elem_res_pen.get(&e).copied().unwrap_or(0.0)
    }
}
