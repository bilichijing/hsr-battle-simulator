use crate::sim::{BattleSim, ID_ASTRA, ID_ELLEN, ID_HUOHUO, ID_ROBINS};
use crate::types::ActionChoice;

impl BattleSim {
    fn has_ult_advance_gear(&self, cid: &str) -> bool {
        let b = self.build(cid);
        b.lightcone_id == "21018"
            || b.lightcone_id == "23067"
            || b.relic_sets.get("110").copied().unwrap_or(0) >= 4
    }

    fn pick_robins_ult_target(&self) -> String {
        let p = &self.config.ai_policy;
        if p.robins_ult_target_astra_if_no_ddd
            && self.build(ID_ASTRA).lightcone_id != "21018"
            && self.build(ID_ASTRA).lightcone_id != "23067"
        {
            return ID_ASTRA.to_string();
        }
        if self.config.robins_ult_target == ID_ROBINS
            || self.build_opt(&self.config.robins_ult_target).is_none()
        {
            ID_ELLEN.to_string()
        } else {
            self.config.robins_ult_target.clone()
        }
    }

    /// Decide whether any Ultimate should be inserted right now in Auto mode.
    /// Returns `Some((char_id, optional_target_ally))` if an Ult should fire immediately.
    pub fn ai_pick_ult(&self) -> Option<(String, Option<String>)> {
        if self.finished {
            return None;
        }
        let p = &self.config.ai_policy;
        let rem_av = self.config.max_av - self.total_av;
        let near_end = rem_av <= p.end_dump_av;

        let can_fire_with_own_turn_rule = |cid: &str| -> bool {
            if !self.can_cast_ult(cid) {
                return false;
            }
            // Eagle 4pc / DDD self-advance is wasted before the actor's unacted normal turn (including while suspended at AV=0)
            let is_unacted_own_turn = (self.active_turn_owner.as_deref() == Some(cid)
                && !self.is_extra_turn
                && !self.turn_action_done)
                || self.suspended_normal_actor.as_deref() == Some(cid);
            if !near_end
                && p.hold_adv_ult_on_own_turn
                && is_unacted_own_turn
                && self.has_ult_advance_gear(cid)
            {
                return false;
            }
            true
        };

        let robins_ready = || -> Option<(String, Option<String>)> {
            if !self.can_cast_ult(ID_ROBINS) {
                return None;
            }
            let target = self.pick_robins_ult_target();
            let target_is_acting_before_skill =
                (self.active_turn_owner.as_deref() == Some(target.as_str())
                    && !self.is_extra_turn
                    && !self.turn_action_done)
                    || self.suspended_normal_actor.as_deref() == Some(target.as_str());
            let target_av = self
                .queue
                .get(&target)
                .map(|e| e.current_av)
                .unwrap_or(100.0);
            if (!target_is_acting_before_skill && target_av >= p.robins_ult_min_target_av) || near_end {
                Some((ID_ROBINS.to_string(), Some(target)))
            } else {
                None
            }
        };

        let ellen_unacted_normal = (self.active_turn_owner.as_deref() == Some(ID_ELLEN)
            && !self.is_extra_turn
            && !self.turn_action_done)
            || self.suspended_normal_actor.as_deref() == Some(ID_ELLEN);

        let ellen_ready = || -> Option<(String, Option<String>)> {
            if !can_fire_with_own_turn_rule(ID_ELLEN) {
                return None;
            }
            // Hold Ellen Q before Ellen's own normal action (`!turn_action_done`): firing pre-action would
            // preempt Ellen's normal turn at current_av == 0 and waste E1/A4/E6 advances (fire right after acting!)
            if !near_end && p.hold_adv_ult_on_own_turn && ellen_unacted_normal {
                return None;
            }
            if !near_end
                && p.hold_adv_ult_on_own_turn
                && self.build(ID_ELLEN).rank >= 6
                && self.active_turn_owner.as_deref() == Some(ID_ELLEN)
                && !self.is_extra_turn
                && self.ellen.a4_pull_count_this_cycle >= 2
            {
                return None;
            }
            if !near_end && p.wait_fever_max_av > 0.0 && !self.robins.in_fever && self.total_av < p.wait_fever_max_av {
                return None;
            }
            let astra_field_up = self.buffs.has_key("astra_ult_field", ID_ASTRA);
            let astra_almost_full = self.energy(ID_ASTRA) >= self.max_energy(ID_ASTRA) - 10.0;
            if !p.ellen_ult_wait_astra_field || astra_field_up || !astra_almost_full || rem_av <= 25.0 {
                Some((ID_ELLEN.to_string(), None))
            } else {
                None
            }
        };

        let huohuo_ready = || -> Option<(String, Option<String>)> {
            if !can_fire_with_own_turn_rule(ID_HUOHUO) {
                return None;
            }
            if !near_end && p.huohuo_avoid_overcap_margin > 0.0 {
                let ellen_full = self.energy(ID_ELLEN) >= self.max_energy(ID_ELLEN) - p.huohuo_avoid_overcap_margin;
                let astra_full = self.energy(ID_ASTRA) >= self.max_energy(ID_ASTRA) - p.huohuo_avoid_overcap_margin;
                if ellen_full && astra_full {
                    return None;
                }
            }
            Some((ID_HUOHUO.to_string(), None))
        };

        let astra_ready = || -> Option<(String, Option<String>)> {
            if !can_fire_with_own_turn_rule(ID_ASTRA) {
                return None;
            }
            if !near_end && p.wait_fever_max_av > 0.0 && !self.robins.in_fever && self.total_av < p.wait_fever_max_av {
                return None;
            }
            let waiting_for_initial_betsy = !self.robins.servant_alive
                && self.total_av < p.astra_wait_betsy_max_av
                && self
                    .queue
                    .get(ID_ROBINS)
                    .map(|e| e.current_av < 15.0)
                    .unwrap_or(false);
            if waiting_for_initial_betsy {
                return None;
            }
            // Hold Astra Q before Ellen's own unacted normal action if E6 Ellen would preempt Ellen at AV=0
            // (or if Astra's DDD/23067 24% advance would waste on Ellen at AV=0 while Ult Field is already up)
            if !near_end
                && p.hold_adv_ult_on_own_turn
                && ellen_unacted_normal
                && (self.build(ID_ELLEN).rank >= 6
                    || ((self.build(ID_ASTRA).lightcone_id == "21018"
                        || self.build(ID_ASTRA).lightcone_id == "23067")
                        && self.buffs.has_key("astra_ult_field", ID_ASTRA)))
            {
                return None;
            }
            if !near_end
                && p.astra_ddd_hold_ellen_av > 0.0
                && (self.build(ID_ASTRA).lightcone_id == "21018"
                    || self.build(ID_ASTRA).lightcone_id == "23067")
            {
                let ellen_av = self.queue.get(ID_ELLEN).map(|e| e.current_av).unwrap_or(100.0);
                if ellen_av < p.astra_ddd_hold_ellen_av && self.active_turn_owner.as_deref() != Some(ID_ELLEN) {
                    return None;
                }
            }
            Some((ID_ASTRA.to_string(), None))
        };

        // Optional: Ellen Ult BEFORE Huohuo Ult if Ellen is full and already inside Astra Field
        if p.ellen_ult_before_huohuo_if_full
            && self.can_cast_ult(ID_ELLEN)
            && self.can_cast_ult(ID_HUOHUO)
            && self.buffs.has_key("astra_ult_field", ID_ASTRA)
        {
            if let Some(u) = ellen_ready() {
                return Some(u);
            }
        }

        // Optional: RobinS Ult BEFORE DPS Ults
        if p.robins_ult_before_dps {
            if let Some(u) = robins_ready() {
                return Some(u);
            }
        }

        // 1. Huohuo Ult
        if let Some(u) = huohuo_ready() {
            return Some(u);
        }
        // 2. Astra Ult
        if let Some(u) = astra_ready() {
            return Some(u);
        }
        // 3. Ellen Ult
        if let Some(u) = ellen_ready() {
            return Some(u);
        }
        // 4. RobinS Ult
        if let Some(u) = robins_ready() {
            return Some(u);
        }

        None
    }

    /// Decide Basic vs Skill for the currently pending Avatar in Auto mode.
    pub fn ai_pick_action(&self, cid: &str) -> ActionChoice {
        if self.sp <= 0 {
            return ActionChoice::Basic;
        }
        let p = &self.config.ai_policy;
        match cid {
            ID_ELLEN => {
                // Always prefer Enhanced Basic 【冰海潜游式】 whenever >= 3 【咬合力】!
                if self.ellen.charge_points >= 3 {
                    ActionChoice::Basic
                } else {
                    ActionChoice::Skill
                }
            }
            ID_ASTRA => {
                // Keep 【虹光为你闪耀】 up; while active, spam Enhanced Basic 【高歌，倾落华彩】 (+1 SP, 50 base energy!)
                if !self.buffs.has_key("astra_skill02_host", ID_ASTRA) {
                    ActionChoice::Skill
                } else {
                    ActionChoice::Basic
                }
            }
            ID_ROBINS => {
                // Summon Betsy immediately, and Skill to build 气氛值 into Fever
                if !self.robins.servant_alive || !self.robins.in_fever {
                    ActionChoice::Skill
                } else if self.sp >= p.robins_skill_sp_min {
                    ActionChoice::Skill
                } else {
                    ActionChoice::Basic
                }
            }
            ID_HUOHUO => {
                // Keep 【禳命】 up (gives E1 +12% Team SPD + double heals + RobinS A4 Rhythm + Relic 125)
                let has_dp = self.buffs.has_key("huohuo_divine_provision", ID_HUOHUO);
                let cur_e = self.energy(ID_HUOHUO);
                let max_e = self.max_energy(ID_HUOHUO);
                let err = self.final_stats(ID_HUOHUO).energy_regen;
                let lc_skill_e = if self.build(ID_HUOHUO).lightcone_id == "21007" {
                    self.build(ID_HUOHUO)
                        .lightcone_params
                        .get(1)
                        .copied()
                        .unwrap_or(4.0)
                } else {
                    0.0
                };
                let skill_caps_ult = p.huohuo_skill_to_cap_ult
                    && cur_e + (20.0 * (1.0 + err)) < max_e - 1e-4
                    && cur_e + ((30.0 + lc_skill_e) * (1.0 + err)) >= max_e - 1e-4;

                if !has_dp || skill_caps_ult {
                    ActionChoice::Skill
                } else if p.huohuo_basic_if_notes_below > 0
                    && self.buffs.stacks_of("astra_music_note_host", ID_ASTRA)
                        < p.huohuo_basic_if_notes_below
                {
                    ActionChoice::Basic
                } else if self.robins.rhythm_stacks <= 2 && self.sp >= 2 {
                    ActionChoice::Skill
                } else if self.sp >= p.huohuo_skill_sp_min
                    && cur_e < max_e - 10.0
                {
                    ActionChoice::Skill
                } else {
                    ActionChoice::Basic
                }
            }
            _ => ActionChoice::Basic,
        }
    }

    /// Drain all ready AI Ultimates in priority order.
    pub fn ai_drain_ults(&mut self) {
        for _ in 0..16 {
            if let Some((cid, target)) = self.ai_pick_ult() {
                if self.execute_ultimate(&cid, target.as_deref()).is_err() {
                    break;
                }
            } else {
                break;
            }
        }
    }

    /// Run auto-simulation from current state until `max_av` is reached.
    /// Uses real-HSR turn-end timing: post-action Ults run BEFORE `OnTurnEnd`,
    /// while held Ults (Eagle/DDD/Ellen A4-capped) fire on the next unit's turn event
    /// (including Summon / Memosprite / Countdown / Enemy turns) after `OnTurnEnd` settles!
    pub fn run_auto(&mut self) {
        let mut guard = 0usize;
        while !self.finished && guard < 1500 {
            guard += 1;
            self.ai_drain_ults();
            let (_uid, kind) = match self.step_to_next_event() {
                Some(ev) => ev,
                None => break,
            };
            match kind {
                crate::av::UnitKind::Avatar => {
                    // Pre-action Ults (still inside uid's turn; may suspend uid if an Extra Turn was queued!)
                    self.ai_drain_ults();
                    if let Some((cur_uid, crate::av::UnitKind::Avatar)) = self.pending_actor.clone() {
                        let choice = self.ai_pick_action(&cur_uid);
                        let _ = self.execute_player_action(choice);
                        // Post-action / Pre-TurnEnd Ults (STILL inside cur_uid's turn before OnTurnEnd!)
                        self.ai_drain_ults();
                    }
                }
                _ => {
                    // Non-Avatar auto unit finished (`active_turn_owner == None`) -> legal Ult window!
                    self.ai_drain_ults();
                }
            }
        }
        self.finish_pending_turn_end();
    }
}
