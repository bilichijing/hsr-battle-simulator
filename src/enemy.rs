use crate::types::Element;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyUnit {
    pub unit_id: String,
    pub name: String,
    pub slot: usize,
    pub level: u32,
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

    // Break DoT/debuff tracking (only triggers if enemy_speed > 0)
    pub frozen_by: Option<String>,
    pub entanglement_by: Option<(String, u32)>,
    pub wind_shear_by: Option<(String, u32, u32)>, // (char_id, stacks, turns)
    pub total_damage_taken: f64,
}

impl EnemyUnit {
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
            level,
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
            frozen_by: None,
            entanglement_by: None,
            wind_shear_by: None,
            total_damage_taken: 0.0,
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
