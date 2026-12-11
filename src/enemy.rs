use crate::types::{Element, EnemyPreset, SimConfig};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakDotEntry {
    pub caster_id: String,
    pub stacks: u32,
    pub remaining_turns: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyUnit {
    pub unit_id: String,
    pub name: String,
    pub slot: usize,
    #[serde(default = "EnemyPreset::legacy_dummy")]
    pub preset: EnemyPreset,
    #[serde(default)]
    pub is_elite: bool,
    pub level: u32,
    #[serde(default)]
    pub base_atk: f64,
    pub max_toughness: f64,
    pub current_toughness: f64,
    pub is_broken: bool,
    pub speed: f64,
    pub resistances: BTreeMap<Element, f64>,
    pub weaknesses: Vec<Element>,

    // Debuffs / vulnerability markers
    pub has_ellen_hunt_mark: bool,
    pub ellen_hunt_mark_vuln: f64,
    pub astra_ult_vuln: f64,
    pub robins_servant_vuln: f64,
    pub def_reduce: f64,
    /// Huohuo Technique (-25% enemy ATK, 2 enemy turns)
    #[serde(default)]
    pub atk_down_turns: u32,
    /// Imaginary Break Imprisonment (-10% SPD until end of enemy's next turn)
    #[serde(default)]
    pub imprisoned_spd_down: bool,

    // 7-Element Break status tracking (independent per caster where applicable)
    pub frozen_by: Option<String>,
    pub entanglement_by: Option<(String, u32)>,
    #[serde(default)]
    pub wind_shear_entries: Vec<BreakDotEntry>,
    #[serde(default)]
    pub bleed_entries: Vec<BreakDotEntry>,
    #[serde(default)]
    pub burn_entries: Vec<BreakDotEntry>,
    #[serde(default)]
    pub shock_entries: Vec<BreakDotEntry>,
    pub total_damage_taken: f64,
}

impl EnemyUnit {
    /// Exact client binary ATK curve for `4032050 黑潮朽弓` (`AttackBase = 18.0`, Lv95 `AttackRatio = 39.8898`).
    pub fn blacktide_base_atk(level: u32) -> f64 {
        let ratio = (39.8898 + 0.61369 * (level as f64 - 95.0)).max(1.0);
        18.0 * ratio
    }

    pub fn from_config(slot: usize, cfg: &SimConfig) -> Self {
        match cfg.enemy_preset {
            EnemyPreset::BlackTideArcher4032050 => Self::new_blacktide_archer_4032050(
                slot,
                cfg.enemy_level,
                cfg.enemy_toughness,
                cfg.enemy_speed,
                cfg.all_weakness,
                cfg.non_weak_resistance,
            ),
            EnemyPreset::Dummy => Self::new_dummy(
                slot,
                cfg.enemy_level,
                cfg.enemy_toughness,
                cfg.enemy_speed,
                cfg.all_weakness,
                cfg.non_weak_resistance,
            ),
        }
    }

    pub fn new_blacktide_archer_4032050(
        slot: usize,
        level: u32,
        max_toughness: f64,
        speed: f64,
        all_weakness: bool,
        non_weak_res: f64,
    ) -> Self {
        let all_elems = vec![
            Element::Physical,
            Element::Fire,
            Element::Ice,
            Element::Thunder,
            Element::Wind,
            Element::Quantum,
            Element::Imaginary,
        ];
        let weaknesses = if all_weakness {
            all_elems.clone()
        } else {
            // MonsterConfig 403205001: Physical / Ice / Quantum
            vec![Element::Physical, Element::Ice, Element::Quantum]
        };
        let mut resistances = BTreeMap::new();
        for e in all_elems {
            let r = if weaknesses.contains(&e) { 0.0 } else { non_weak_res };
            resistances.insert(e, r);
        }
        Self {
            unit_id: format!("enemy_{}", slot + 1),
            name: format!(
                "黑潮朽弓{}",
                if slot == 0 {
                    String::new()
                } else {
                    format!("#{}", slot + 1)
                }
            ),
            slot,
            preset: EnemyPreset::BlackTideArcher4032050,
            is_elite: false, // Minion (普通怪) per MonsterTemplateConfig 4032050
            level,
            base_atk: Self::blacktide_base_atk(level),
            max_toughness,
            current_toughness: max_toughness,
            is_broken: max_toughness <= 0.0,
            speed,
            resistances,
            weaknesses,
            has_ellen_hunt_mark: false,
            ellen_hunt_mark_vuln: 0.0,
            astra_ult_vuln: 0.0,
            robins_servant_vuln: 0.0,
            def_reduce: 0.0,
            atk_down_turns: 0,
            imprisoned_spd_down: false,
            frozen_by: None,
            entanglement_by: None,
            wind_shear_entries: Vec::new(),
            bleed_entries: Vec::new(),
            burn_entries: Vec::new(),
            shock_entries: Vec::new(),
            total_damage_taken: 0.0,
        }
    }

    pub fn new_dummy(
        slot: usize,
        level: u32,
        max_toughness: f64,
        speed: f64,
        all_weakness: bool,
        non_weak_res: f64,
    ) -> Self {
        let all_elems = vec![
            Element::Physical,
            Element::Fire,
            Element::Ice,
            Element::Thunder,
            Element::Wind,
            Element::Quantum,
            Element::Imaginary,
        ];
        let weaknesses = if all_weakness {
            all_elems.clone()
        } else {
            vec![Element::Ice, Element::Quantum, Element::Wind]
        };
        let mut resistances = BTreeMap::new();
        for e in all_elems {
            let r = if weaknesses.contains(&e) { 0.0 } else { non_weak_res };
            resistances.insert(e, r);
        }
        Self {
            unit_id: format!("dummy_{}", slot + 1),
            name: format!("无交互木桩{}", if slot == 0 { "".to_string() } else { format!("#{}", slot + 1) }),
            slot,
            preset: EnemyPreset::Dummy,
            is_elite: true,
            level,
            base_atk: 0.0,
            max_toughness,
            current_toughness: max_toughness,
            is_broken: max_toughness <= 0.0,
            speed,
            resistances,
            weaknesses,
            has_ellen_hunt_mark: false,
            ellen_hunt_mark_vuln: 0.0,
            astra_ult_vuln: 0.0,
            robins_servant_vuln: 0.0,
            def_reduce: 0.0,
            atk_down_turns: 0,
            imprisoned_spd_down: false,
            frozen_by: None,
            entanglement_by: None,
            wind_shear_entries: Vec::new(),
            bleed_entries: Vec::new(),
            burn_entries: Vec::new(),
            shock_entries: Vec::new(),
            total_damage_taken: 0.0,
        }
    }

    pub fn weakness_bitmask(&self) -> u32 {
        let mut m = 0u32;
        for &e in &self.weaknesses {
            let bit = match e {
                Element::Physical => 0,
                Element::Fire => 1,
                Element::Ice => 2,
                Element::Thunder => 3,
                Element::Wind => 4,
                Element::Quantum => 5,
                Element::Imaginary => 6,
            };
            m |= 1u32 << bit;
        }
        m
    }

    pub fn upsert_break_dot(
        entries: &mut Vec<BreakDotEntry>,
        caster_id: &str,
        add_stacks: u32,
        max_stacks: u32,
        turns: u32,
    ) {
        if let Some(existing) = entries.iter_mut().find(|e| e.caster_id == caster_id) {
            existing.stacks = (existing.stacks + add_stacks).min(max_stacks);
            existing.remaining_turns = turns;
        } else {
            entries.push(BreakDotEntry {
                caster_id: caster_id.to_string(),
                stacks: add_stacks.min(max_stacks),
                remaining_turns: turns,
            });
        }
    }

    pub fn resistance_for(&self, e: Element) -> f64 {
        self.resistances.get(&e).copied().unwrap_or(0.20)
    }

    pub fn is_weak_to(&self, e: Element) -> bool {
        self.weaknesses.contains(&e)
    }

    pub fn total_vuln(&self, is_basic_attack: bool) -> f64 {
        let mut v = self.astra_ult_vuln + self.robins_servant_vuln;
        if is_basic_attack && self.has_ellen_hunt_mark {
            v += self.ellen_hunt_mark_vuln;
        }
        v
    }

    /// Reduce toughness (display units: Basic=10, Skill/Ult=20). Returns true if this hit broke the enemy!
    pub fn reduce_toughness(&mut self, amount: f64, element: Element) -> bool {
        if self.max_toughness <= 0.0 || self.is_broken || amount <= 0.0 {
            return false;
        }
        if !self.is_weak_to(element) {
            return false;
        }
        self.current_toughness = (self.current_toughness - amount).max(0.0);
        if self.current_toughness <= 1e-9 {
            self.current_toughness = 0.0;
            self.is_broken = true;
            return true;
        }
        false
    }

    pub fn recover_toughness(&mut self) {
        if self.max_toughness > 0.0 {
            self.current_toughness = self.max_toughness;
            self.is_broken = false;
        }
    }
}
