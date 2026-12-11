use crate::stats::FinalStats;
use crate::types::{CritMode, DamageBreakdown, DamageType, Element, SimpleRng, SkillType};

/// Lv80 character Break base multiplier
pub const BREAK_BASE_COEFF_LV80: f64 = 3767.5533;
pub const UNBROKEN_REDUCTION: f64 = 0.10;

pub struct DamageInput<'a> {
    pub damage_type: DamageType,
    pub skill_type: SkillType,
    pub element: Element,
    pub attacker_level: u32,
    pub defender_level: u32,
    pub attacker_stats: &'a FinalStats,
    pub base_stat_label: &'a str,
    pub base_stat_value: f64,
    pub skill_multiplier: f64,
    /// For True Damage or fixed base value
    pub override_base_value: Option<f64>,
    /// Extra contextual DMG bonus
    pub extra_dmg_bonus: f64,
    /// Extra contextual Crit DMG
    pub extra_crit_dmg: f64,
    /// Extra contextual DEF ignore (e.g. Ellen E1 36% on EnhancedNormal)
    pub extra_def_ignore: f64,
    /// Enemy DEF reduction
    pub enemy_def_reduce: f64,
    /// Enemy total Vulnerability (generic + attack-type specific like 咬痕 +20% for Normal)
    pub enemy_vuln: f64,
    /// Enemy base resistance for this element (0.0 if weak, 0.20 if non-weak)
    pub enemy_res: f64,
    /// Extra contextual RES PEN
    pub extra_res_pen: f64,
    pub is_broken: bool,
    pub is_ellen_enhanced_normal: bool,
    pub enemy_max_toughness: f64,
    pub crit_mode: CritMode,
    pub note: String,
}

pub fn calc_defense_zone(attacker_lv: u32, defender_lv: u32, def_ignore: f64, def_reduce: f64) -> f64 {
    let atk_lv = attacker_lv.min(100) as f64;
    let def_lv = defender_lv as f64;
    // Official HSR rule: total DEF ignore + DEF reduction is capped at 100% (1.0)
    let total_red = (def_ignore + def_reduce).clamp(0.0, 1.0);
    let num = atk_lv + 20.0;
    let denom = num + (def_lv + 20.0) * (1.0 - total_red);
    num / denom
}

pub fn calc_res_zone(base_res: f64, res_pen: f64) -> f64 {
    let final_res = (base_res - res_pen).clamp(-1.0, 0.90);
    1.0 - final_res
}

pub fn compute_damage(inp: &DamageInput<'_>, rng: &mut SimpleRng) -> DamageBreakdown {
    let st = inp.attacker_stats;

    if inp.damage_type == DamageType::True {
        let val = inp.override_base_value.unwrap_or(inp.base_stat_value * inp.skill_multiplier).max(0.0);
        return DamageBreakdown {
            damage_type: DamageType::True,
            element: inp.element,
            base_stat_label: inp.base_stat_label.to_string(),
            base_stat_value: inp.base_stat_value,
            skill_multiplier: inp.skill_multiplier,
            base_value: val,
            dmg_bonus_total: 0.0,
            dmg_zone: 1.0,
            vuln_total: 0.0,
            vuln_zone: 1.0,
            def_ignore: 0.0,
            def_reduce: 0.0,
            def_zone: 1.0,
            res_base: 0.0,
            res_pen: 0.0,
            res_zone: 1.0,
            reduction_zone: 1.0,
            crit_rate: 0.0,
            crit_dmg: 0.0,
            crit_zone: 1.0,
            break_effect_zone: 1.0,
            final_damage: val,
            note: inp.note.clone(),
        };
    }

    let res_pen_total = st.res_pen + st.elem_res_pen_for(inp.element) + inp.extra_res_pen;
    let res_zone = calc_res_zone(inp.enemy_res, res_pen_total);

    if inp.damage_type == DamageType::Break {
        // Official HSR Break Damage formula (display toughness scale: Basic=10, Skill/Ult=20)
        // Base = 3767.5533 * (MaxToughness / 40 + 0.5) * ElementMult
        let max_tough_mult = inp.enemy_max_toughness / 40.0 + 0.5;
        let elem_mult = inp.element.break_multiplier();
        let base_value = BREAK_BASE_COEFF_LV80 * max_tough_mult * elem_mult;
        let be_zone = 1.0 + st.break_effect;
        let def_ignore = st.def_ignore_all + inp.extra_def_ignore;
        let def_zone = calc_defense_zone(inp.attacker_level, inp.defender_level, def_ignore, inp.enemy_def_reduce);
        let vuln_zone = 1.0 + inp.enemy_vuln;
        // Break damage itself is dealt with the enemy broken (1.0 reduction zone)
        let reduction_zone = 1.0;
        let final_damage = base_value * be_zone * vuln_zone * def_zone * res_zone * reduction_zone;
        return DamageBreakdown {
            damage_type: DamageType::Break,
            element: inp.element,
            base_stat_label: format!("击破基础(韧性{:.0})", inp.enemy_max_toughness),
            base_stat_value: BREAK_BASE_COEFF_LV80 * max_tough_mult,
            skill_multiplier: elem_mult,
            base_value,
            dmg_bonus_total: 0.0,
            dmg_zone: 1.0,
            vuln_total: inp.enemy_vuln,
            vuln_zone,
            def_ignore,
            def_reduce: inp.enemy_def_reduce,
            def_zone,
            res_base: inp.enemy_res,
            res_pen: res_pen_total,
            res_zone,
            reduction_zone,
            crit_rate: 0.0,
            crit_dmg: 0.0,
            crit_zone: 1.0,
            break_effect_zone: be_zone,
            final_damage,
            note: inp.note.clone(),
        };
    }

    if inp.damage_type == DamageType::Dot {
        // Official HSR Break-sourced secondary damage (Freeze, Entanglement, Wind Shear, Bleed, Burn, Shock):
        // Uses Break Effect `(1 + BE)`, generic Vulnerability, DEF zone (`def_ignore_all`), RES zone,
        // and Broken/Unbroken reduction zone (`1.0` if broken, `0.9` if unbroken); NO DMG% zone and NO Crit!
        let base_value = inp
            .override_base_value
            .unwrap_or(inp.base_stat_value * inp.skill_multiplier);
        let be_zone = 1.0 + st.break_effect;
        let vuln_zone = 1.0 + inp.enemy_vuln;
        let def_ignore = st.def_ignore_all + inp.extra_def_ignore;
        let def_zone = calc_defense_zone(inp.attacker_level, inp.defender_level, def_ignore, inp.enemy_def_reduce);
        let reduction_zone = if inp.is_broken { 1.0 } else { 1.0 - UNBROKEN_REDUCTION };
        let final_damage = base_value * be_zone * vuln_zone * reduction_zone * res_zone * def_zone;
        return DamageBreakdown {
            damage_type: DamageType::Dot,
            element: inp.element,
            base_stat_label: inp.base_stat_label.to_string(),
            base_stat_value: inp.base_stat_value,
            skill_multiplier: inp.skill_multiplier,
            base_value,
            dmg_bonus_total: 0.0,
            dmg_zone: 1.0,
            vuln_total: inp.enemy_vuln,
            vuln_zone,
            def_ignore,
            def_reduce: inp.enemy_def_reduce,
            def_zone,
            res_base: inp.enemy_res,
            res_pen: res_pen_total,
            res_zone,
            reduction_zone,
            crit_rate: 0.0,
            crit_dmg: 0.0,
            crit_zone: 1.0,
            break_effect_zone: be_zone,
            final_damage,
            note: inp.note.clone(),
        };
    }

    // Normal damage
    let base_value = inp
        .override_base_value
        .unwrap_or(inp.base_stat_value * inp.skill_multiplier);

    let skill_specific_dmg = match inp.skill_type {
        SkillType::Normal | SkillType::EnhancedNormal => st.basic_dmg_bonus,
        SkillType::Skill => st.skill_dmg_bonus,
        SkillType::Ultra => st.ultra_dmg_bonus,
        SkillType::FollowUp => st.fua_dmg_bonus,
        _ => 0.0,
    };
    let dmg_bonus_total = st.dmg_bonus + st.elem_dmg_for(inp.element) + skill_specific_dmg + inp.extra_dmg_bonus;
    let dmg_zone = 1.0 + dmg_bonus_total;
    let vuln_zone = 1.0 + inp.enemy_vuln;

    let mut def_ignore = st.def_ignore_all + inp.extra_def_ignore;
    if inp.skill_type.is_basic_attack() {
        def_ignore += st.def_ignore_basic;
    }
    if inp.skill_type == SkillType::Ultra {
        def_ignore += st.def_ignore_ultra;
    }
    if inp.is_ellen_enhanced_normal {
        def_ignore += st.def_ignore_enhanced_basic;
    }
    let def_zone = calc_defense_zone(inp.attacker_level, inp.defender_level, def_ignore, inp.enemy_def_reduce);

    let reduction_zone = if inp.is_broken { 1.0 } else { 1.0 - UNBROKEN_REDUCTION };

    let cr = st.crit_rate.clamp(0.0, 1.0);
    let cd = st.crit_dmg + inp.extra_crit_dmg;
    let crit_zone = if inp.damage_type == DamageType::Dot {
        1.0
    } else {
        match inp.crit_mode {
            CritMode::Expected => 1.0 + cr * cd,
            CritMode::AlwaysCrit => 1.0 + cd,
            CritMode::SeededRandom => {
                if rng.next_f64() < cr {
                    1.0 + cd
                } else {
                    1.0
                }
            }
        }
    };

    let final_damage = base_value * dmg_zone * vuln_zone * reduction_zone * res_zone * def_zone * crit_zone;

    DamageBreakdown {
        damage_type: inp.damage_type,
        element: inp.element,
        base_stat_label: inp.base_stat_label.to_string(),
        base_stat_value: inp.base_stat_value,
        skill_multiplier: inp.skill_multiplier,
        base_value,
        dmg_bonus_total,
        dmg_zone,
        vuln_total: inp.enemy_vuln,
        vuln_zone,
        def_ignore,
        def_reduce: inp.enemy_def_reduce,
        def_zone,
        res_base: inp.enemy_res,
        res_pen: res_pen_total,
        res_zone,
        reduction_zone,
        crit_rate: cr,
        crit_dmg: cd,
        crit_zone,
        break_effect_zone: 1.0,
        final_damage,
        note: inp.note.clone(),
    }
}
