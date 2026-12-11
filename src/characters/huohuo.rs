use crate::buff::{Buff, BuffTickKind};
use crate::sim::{BattleSim, ID_ASTRA, ID_ELLEN, ID_HUOHUO, ID_ROBINS, ID_ROBINS_SERVANT};
use crate::stats::StatBonus;
use crate::types::{ActionChoice, DamageType, Element, EnemyPreset, SkillType};

impl BattleSim {
    pub fn huohuo_on_battle_start(&mut self) {
        // Enhanced Huohuo A2 【不敢自专】: +30*(1+ERR) energy + 2-turn 【禳命】 (verified from binary: A2 does NOT get E1 +1 turn!)
        let p_a2 = self.gd().characters[ID_HUOHUO].trace_params("point06");
        let e_add = p_a2.first().copied().unwrap_or(30.0);
        let dur = p_a2.get(1).copied().unwrap_or(2.0) as u32;

        self.add_energy(ID_HUOHUO, e_add, false);
        self.buffs.upsert(Buff {
            key: "huohuo_divine_provision".to_string(),
            name: "禳命".to_string(),
            source_id: ID_HUOHUO.to_string(),
            target_id: ID_HUOHUO.to_string(),
            tick_kind: BuffTickKind::SourceTurnStart,
            remaining_turns: dur,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: StatBonus::default(),
            is_positive: true,
            skip_next_end_tick: false,
        });
    }

    pub fn huohuo_on_technique(&mut self) {
        let mut log = self.make_log(ID_HUOHUO, "藿藿", "technique", "凶煞•劾压鬼物(秘技)", 0.0);
        if self.config.enemy_preset == EnemyPreset::BlackTideArcher4032050 {
            let dur = self.gd().characters[ID_HUOHUO]
                .skill_params("1121707", 1)
                .get(2)
                .copied()
                .unwrap_or(2.0) as u32;
            for e in &mut self.enemies {
                e.atk_down_turns = dur;
            }
            log.notes.push(format!("黑潮朽弓攻击力-25%（持续{}敌方回合）", dur));
        } else {
            log.notes.push("木桩攻击力-25%（无交互木桩不影响输出）".to_string());
        }
        self.finalize_log(log);
    }

    /// Exact enhanced Huohuo heal amount including outgoing healing + E1 +20% (via final_stats) + E4 low-HP scaling.
    pub fn huohuo_calc_heal_amount(&self, target_id: &str, hp_pct: f64, flat: f64) -> f64 {
        let hh_st = self.final_stats(ID_HUOHUO);
        let hh_rank = self.build(ID_HUOHUO).rank;
        let e4_bonus = if hh_rank >= 4 {
            let e4_max = self.gd().characters[ID_HUOHUO]
                .rank_params(4)
                .first()
                .copied()
                .unwrap_or(0.80);
            let missing_ratio = (1.0 - self.ally_hp_ratio(target_id)).clamp(0.0, 1.0);
            e4_max * missing_ratio
        } else {
            0.0
        };
        (hh_st.hp * hp_pct + flat) * (1.0 + hh_st.outgoing_heal + e4_bonus)
    }

    fn huohuo_refresh_divine_provision(&mut self) -> u32 {
        let b = self.build(ID_HUOHUO);
        let ch = &self.gd().characters[ID_HUOHUO];
        let base_dur = ch
            .skill_params("1121704", b.skill_levels.talent)
            .first()
            .copied()
            .unwrap_or(3.0) as u32;
        let e1_ext = if b.rank >= 1 {
            ch.rank_params(1).first().copied().unwrap_or(1.0) as u32
        } else {
            0
        };
        let total_dur = base_dur + e1_ext;
        self.buffs.upsert(Buff {
            key: "huohuo_divine_provision".to_string(),
            name: "禳命".to_string(),
            source_id: ID_HUOHUO.to_string(),
            target_id: ID_HUOHUO.to_string(),
            tick_kind: BuffTickKind::SourceTurnStart,
            remaining_turns: total_dur,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: StatBonus::default(),
            is_positive: true,
            skip_next_end_tick: false,
        });
        total_dur
    }

    /// Enhanced Huohuo Talent 【禳命】 trigger (on ally turn start or ally Ult):
    /// Heals `acting_cid`, dynamically picks the lowest HP% ally (ties follow slot order Ellen->Astra->RobinS->Huohuo->Servant),
    /// and additionally heals any other ally whose HP% <= 50%!
    /// Each heal gives Huohuo +1*(1+ERR) energy (A6), restores HP / clears 【侵蚀】 (granting 【焕新】 if cleared),
    /// triggers Relic 125, RobinS A4 (when RobinS/Servant healed), and RobinS +1 气氛值!
    pub fn huohuo_trigger_divine_provision(&mut self, acting_cid: &str, trigger_reason: &str) {
        if !self.buffs.has_key("huohuo_divine_provision", ID_HUOHUO) {
            return;
        }
        let mut log = self.make_log(
            ID_HUOHUO,
            "藿藿",
            "talent",
            &format!("禳命触发({})", trigger_reason),
            0.0,
        );
        let hh_b = self.build(ID_HUOHUO).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_HUOHUO];
        let a6_e = ch.trace_params("point08").first().copied().unwrap_or(1.0);
        let p_dp = ch.skill_params("1121704", hh_b.skill_levels.talent);
        let dp_pct = p_dp.get(2).copied().unwrap_or(0.045);
        let dp_flat = p_dp.get(4).copied().unwrap_or(120.0);
        let low_thresh = p_dp.get(5).copied().unwrap_or(0.50);

        // Snapshot all alive ally candidates (slot order guarantees Dummy 100% tie -> ID_ELLEN!)
        let mut candidates: Vec<&str> = vec![ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO];
        if self.robins.servant_alive {
            candidates.push(ID_ROBINS_SERVANT);
        }
        let mut lowest_id: &str = ID_ELLEN;
        let mut lowest_ratio = f64::INFINITY;
        for &cand in &candidates {
            let r = self.ally_hp_ratio(cand);
            if r < lowest_ratio - 1e-9 {
                lowest_ratio = r;
                lowest_id = cand;
            }
        }
        let extra_low: Vec<String> = candidates
            .iter()
            .copied()
            .filter(|&c| c != acting_cid && c != lowest_id && self.ally_hp_ratio(c) <= low_thresh + 1e-9)
            .map(|s| s.to_string())
            .collect();

        // 1. Heal acting unit
        let h1 = self.huohuo_calc_heal_amount(acting_cid, dp_pct, dp_flat);
        self.apply_ally_heal(acting_cid, h1, &mut log);
        let mut e_gained = self.add_energy(ID_HUOHUO, a6_e, false);
        self.on_heal_event(ID_HUOHUO, acting_cid, &mut log);
        if hh_b.rank >= 6 {
            self.huohuo_apply_e6_dmg(acting_cid);
        }

        // 2. Heal lowest HP% ally
        let h2 = self.huohuo_calc_heal_amount(lowest_id, dp_pct, dp_flat);
        self.apply_ally_heal(lowest_id, h2, &mut log);
        e_gained += self.add_energy(ID_HUOHUO, a6_e, false);
        self.on_heal_event(ID_HUOHUO, lowest_id, &mut log);
        if hh_b.rank >= 6 {
            self.huohuo_apply_e6_dmg(lowest_id);
        }

        // 3. Heal any additional allies currently <= 50% HP
        for extra_id in &extra_low {
            let hx = self.huohuo_calc_heal_amount(extra_id, dp_pct, dp_flat);
            self.apply_ally_heal(extra_id, hx, &mut log);
            e_gained += self.add_energy(ID_HUOHUO, a6_e, false);
            self.on_heal_event(ID_HUOHUO, extra_id, &mut log);
            if hh_b.rank >= 6 {
                self.huohuo_apply_e6_dmg(extra_id);
            }
        }

        let acting_name = self.ally_display_name(acting_cid);
        let lowest_name = self.ally_display_name(lowest_id);
        if extra_low.is_empty() {
            log.notes.push(format!(
                "治疗 {}({:.0}) 与 {}({:.0})，藿藿A6恢复{:.2}能量",
                acting_name, h1, lowest_name, h2, e_gained
            ));
        } else {
            let ex_names: Vec<String> = extra_low.iter().map(|id| self.ally_display_name(id)).collect();
            log.notes.push(format!(
                "治疗 {}、{} 及半血以下[{}]，藿藿A6恢复{:.2}能量",
                acting_name,
                lowest_name,
                ex_names.join("/"),
                e_gained
            ));
        }
        self.finalize_log(log);
    }

    fn huohuo_apply_e6_dmg(&mut self, target_id: &str) {
        let p = self.gd().characters[ID_HUOHUO].rank_params(6);
        let dmg = p.first().copied().unwrap_or(0.50);
        let dur = p.get(1).copied().unwrap_or(2.0) as u32;
        let mut sb = StatBonus::default();
        sb.dmg_bonus = dmg;
        let skip_end = self.active_turn_owner.as_deref() == Some(target_id);
        self.buffs.upsert(Buff {
            key: "huohuo_e6_dmg".to_string(),
            name: "藿藿E6·治疗增伤".to_string(),
            source_id: ID_HUOHUO.to_string(),
            target_id: target_id.to_string(),
            tick_kind: BuffTickKind::TargetTurnEnd,
            remaining_turns: dur,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: sb,
            is_positive: true,
            skip_next_end_tick: skip_end,
        });
    }

    pub fn huohuo_act(&mut self, choice: ActionChoice) {
        match choice {
            ActionChoice::Basic => {
                let mut log = self.make_log(ID_HUOHUO, "藿藿", "basic", "令旗•征风召雨", 0.0);
                self.gear_on_before_skill(ID_HUOHUO, SkillType::Normal);
                self.begin_attack_tracking();
                self.on_ally_attack_start(&mut log, ID_HUOHUO, SkillType::Normal, true);

                let lv = self.build(ID_HUOHUO).skill_levels.basic;
                let mult = self.gd().characters[ID_HUOHUO]
                    .skill_params("1121701", lv)
                    .first()
                    .copied()
                    .unwrap_or(0.50);
                let primary = self.primary_enemy_index(true);
                let st = self.final_stats(ID_HUOHUO);

                self.apply_hit(
                    &mut log,
                    ID_HUOHUO,
                    "藿藿",
                    ID_HUOHUO,
                    primary,
                    "令旗•征风召雨",
                    SkillType::Normal,
                    DamageType::Normal,
                    Element::Wind,
                    &st,
                    "生命上限",
                    st.hp,
                    mult,
                    None,
                    10.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    false,
                    true,
                    "普攻生命倍率风伤".to_string(),
                );

                self.gain_sp(1);
                self.add_energy(ID_HUOHUO, 20.0, false);
                self.on_ally_attack_finished(&mut log, ID_HUOHUO, SkillType::Normal, false, false, true);
                self.gear_on_after_skill(ID_HUOHUO, SkillType::Normal, &mut log);
                self.finalize_log(log);
            }
            ActionChoice::Skill => {
                let mut log = self.make_log(ID_HUOHUO, "藿藿", "skill", "灵符•保命护身", 0.0);
                self.spend_sp(1);
                self.gear_on_before_skill(ID_HUOHUO, SkillType::Skill);

                // Target slot 2 (RobinS primary, Astra & Huohuo adjacent) -> guarantees RobinS A4 12 stacks + Relic 125!
                let sk_lv = self.build(ID_HUOHUO).skill_levels.skill;
                let p_sk = self.gd().characters[ID_HUOHUO].skill_params("1121702", sk_lv).to_vec();
                let main_pct = p_sk.first().copied().unwrap_or(0.24);
                let main_flat = p_sk.get(1).copied().unwrap_or(640.0);
                let adj_pct = p_sk.get(2).copied().unwrap_or(0.192);
                let adj_flat = p_sk.get(3).copied().unwrap_or(512.0);
                let hh_rank = self.build(ID_HUOHUO).rank;
                for (tid, is_main) in [(ID_ASTRA, false), (ID_ROBINS, true), (ID_HUOHUO, false)] {
                    let amt = if is_main {
                        self.huohuo_calc_heal_amount(tid, main_pct, main_flat)
                    } else {
                        self.huohuo_calc_heal_amount(tid, adj_pct, adj_flat)
                    };
                    self.apply_ally_heal(tid, amt, &mut log);
                    self.on_heal_event(ID_HUOHUO, tid, &mut log);
                    if hh_rank >= 6 {
                        self.huohuo_apply_e6_dmg(tid);
                    }
                }

                let dur = self.huohuo_refresh_divine_provision();
                let g = self.add_energy(ID_HUOHUO, 30.0, false);
                log.notes.push(format!("刷新【禳命】至{}回合，恢复{:.2}能量", dur, g));

                self.gear_on_after_skill(ID_HUOHUO, SkillType::Skill, &mut log);
                self.finalize_log(log);
            }
        }
    }

    pub fn huohuo_cast_ult(&mut self) {
        let mut log = self.make_log(ID_HUOHUO, "藿藿", "ultra", "尾巴•遣神役鬼", 0.0);
        self.gear_on_before_skill(ID_HUOHUO, SkillType::Ultra);

        let b = self.build(ID_HUOHUO).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_HUOHUO];
        let p = ch.skill_params("1121703", b.skill_levels.ultra);
        let sp_pct = p.first().copied().unwrap_or(0.20);
        let atk_base = p.get(1).copied().unwrap_or(0.40);
        let dur = p.get(2).copied().unwrap_or(2.0) as u32;

        // Enhanced Huohuo A4 【贞凶之命】: if ally max_energy >= 160 -> extra +24% ATK!
        let p_a4 = ch.trace_params("point07");
        let sp_thresh = p_a4.get(1).copied().unwrap_or(160.0);
        let atk_extra = p_a4.get(2).copied().unwrap_or(0.24);

        for cid in self.char_ids() {
            if cid == ID_HUOHUO {
                continue;
            }
            let max_e = self.build(&cid).max_energy;
            let fixed_e = max_e * sp_pct;
            let g = self.add_energy(&cid, fixed_e, true);
            let total_atk_pct = if max_e >= sp_thresh {
                atk_base + atk_extra
            } else {
                atk_base
            };
            let mut sb = StatBonus::default();
            sb.atk_pct = total_atk_pct;
            let skip_end = self.active_turn_owner.as_deref() == Some(cid.as_str());
            self.buffs.upsert(Buff {
                key: "huohuo_ult_atk".to_string(),
                name: format!("藿藿大招(+{:.0}%攻)", total_atk_pct * 100.0),
                source_id: ID_HUOHUO.to_string(),
                target_id: cid.clone(),
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: dur,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: skip_end,
            });
            log.notes.push(format!(
                "{} 固定回能{:.1}，攻击力+{:.0}%",
                self.build(&cid).name,
                g,
                total_atk_pct * 100.0
            ));
        }

        // Enhanced Huohuo Talent: Ult ALSO grants/refreshes 【禳命】!
        let dp_dur = self.huohuo_refresh_divine_provision();
        self.add_energy(ID_HUOHUO, 5.0, false);
        log.notes.push(format!("刷新【禳命】至{}回合", dp_dur));

        self.gear_on_after_skill(ID_HUOHUO, SkillType::Ultra, &mut log);
        self.finalize_log(log);
    }
}
