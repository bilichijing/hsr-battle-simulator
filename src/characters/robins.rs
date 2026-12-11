use crate::av::{ActionEntry, UnitKind};
use crate::buff::{Buff, BuffTickKind};
use crate::sim::{BattleSim, ID_ROBINS, ID_ROBINS_COUNTDOWN, ID_ROBINS_SERVANT};
use crate::stats::StatBonus;
use crate::types::{ActionChoice, ActionLog, DamageType, Element, SkillType};

impl BattleSim {
    pub fn robins_max_hyper(&self) -> f64 {
        let b = self.build(ID_ROBINS);
        let base_max = self.gd().characters[ID_ROBINS]
            .skill_params("151204", b.skill_levels.talent)
            .get(4)
            .copied()
            .unwrap_or(50.0);
        let e2_add = if b.rank >= 2 {
            self.gd().characters[ID_ROBINS]
                .rank_params(2)
                .first()
                .copied()
                .unwrap_or(20.0)
        } else {
            0.0
        };
        base_max + e2_add
    }

    pub fn robins_on_battle_start(&mut self) {
        // A6 【重构谐乐】 (+50% CR) and E2 (+18% Team RES PEN) handled in robins_refresh_dynamic
    }

    pub fn robins_on_technique(&mut self) {
        let p = self.gd().characters[ID_ROBINS].skill_params("151207", 1);
        let hyper_add = p.first().copied().unwrap_or(6.0);
        let dmg_up = p.get(1).copied().unwrap_or(0.30);
        let adv = p.get(2).copied().unwrap_or(0.20);

        let mut log = self.make_log(ID_ROBINS, "知更鸟•晴歌", "technique", "我们自成旋律(秘技)", 0.0);
        self.queue.apply_advance(ID_ROBINS, adv, false);
        self.robins_add_hyper(ID_ROBINS, hyper_add, false, &mut log);

        for cid in self.char_ids() {
            let mut sb = StatBonus::default();
            sb.dmg_bonus = dmg_up;
            self.buffs.upsert(Buff {
                key: "robins_maze_dmg".to_string(),
                name: "晴歌秘技·全队增伤".to_string(),
                source_id: ID_ROBINS.to_string(),
                target_id: cid,
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: 2,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: false,
            });
        }
        log.notes.push(format!(
            "晴歌行动提前{:.0}%，气氛值+{:.0}(当前{:.0})，全队增伤+{:.0}%",
            adv * 100.0,
            hyper_add,
            self.robins.hyper_value,
            dmg_up * 100.0
        ));
        self.finalize_log(log);
    }

    pub fn robins_refresh_dynamic(&mut self, all_ally_targets: &[String]) {
        let rank = self.build(ID_ROBINS).rank;
        let sl = self.build(ID_ROBINS).skill_levels.clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ROBINS];

        // 1. A6 【重构谐乐】: RobinS + Servant +50% Crit Rate
        let a6_cr = ch.trace_params("point08").first().copied().unwrap_or(0.50);
        for tid in [ID_ROBINS, ID_ROBINS_SERVANT] {
            if tid == ID_ROBINS || self.robins.servant_alive {
                let mut sb = StatBonus::default();
                sb.crit_rate = a6_cr;
                self.buffs.upsert(Buff {
                    key: "robins_a6_cr".to_string(),
                    name: "重构谐乐(+50%暴击)".to_string(),
                    source_id: ID_ROBINS.to_string(),
                    target_id: tid.to_string(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }
        }

        // 2. E2: Permanent Team All-Type RES PEN +18%
        if rank >= 2 {
            let pen = ch.rank_params(2).get(2).copied().unwrap_or(0.18);
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.res_pen = pen;
                self.buffs.upsert(Buff {
                    key: "robins_e2_res_pen".to_string(),
                    name: "晴歌E2·全属性抗穿".to_string(),
                    source_id: ID_ROBINS.to_string(),
                    target_id: tid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }
        }

        // 3. Servant Enemy Vulnerability (1/2/3 members -> 8%/12%/16%)
        let m_p = ch.memo_params("1151203", sl.memo_talent);
        let vuln = match self.robins.member_count {
            1 => m_p.get(2).copied().unwrap_or(0.08),
            2 => m_p.get(3).copied().unwrap_or(0.12),
            n if n >= 3 => m_p.get(4).copied().unwrap_or(0.16),
            _ => 0.0,
        };
        for e in &mut self.enemies {
            e.robins_servant_vuln = vuln;
        }

        // 4. 【Fever】 State: Team DEF Ignore (15% + hyper * 0.5%) + RobinS/Servant DMG (60% + hyper * 2%) + E4 Servant SPD
        if self.robins.in_fever {
            let p_tal = ch.skill_params("151204", sl.talent);
            let def_base = p_tal.get(7).copied().unwrap_or(0.15);
            let def_per = p_tal.get(8).copied().unwrap_or(0.005);
            let def_ig = def_base + self.robins.hyper_value * def_per;
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.def_ignore_all = def_ig;
                self.buffs.upsert(Buff {
                    key: "robins_fever_def_ignore".to_string(),
                    name: format!("Fever结界·无视防御{:.1}%", def_ig * 100.0),
                    source_id: ID_ROBINS.to_string(),
                    target_id: tid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }

            let dmg_base = m_p.first().copied().unwrap_or(0.60);
            let dmg_per = m_p.get(1).copied().unwrap_or(0.02);
            let self_dmg = dmg_base + self.robins.hyper_value * dmg_per;
            for tid in [ID_ROBINS, ID_ROBINS_SERVANT] {
                let mut sb = StatBonus::default();
                sb.dmg_bonus = self_dmg;
                if tid == ID_ROBINS_SERVANT && rank >= 4 {
                    let p_e4 = ch.rank_params(4);
                    sb.spd_pct = p_e4.get(1).copied().unwrap_or(0.20)
                        + self.robins.hyper_value * p_e4.get(2).copied().unwrap_or(0.005);
                }
                self.buffs.upsert(Buff {
                    key: "robins_fever_self_dmg".to_string(),
                    name: format!("Fever·晴歌/乐手增伤{:.0}%", self_dmg * 100.0),
                    source_id: ID_ROBINS.to_string(),
                    target_id: tid.to_string(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }
        } else {
            self.buffs.remove_all_by_key("robins_fever_def_ignore");
            self.buffs.remove_all_by_key("robins_fever_self_dmg");
        }
    }

    /// Core 气氛值 gain helper (matches binary `TplHyperCharge_AddValue` / `NoTurnLimit`):
    /// - Triggers A4 【即兴蓝调】 (+3 fixed energy once per turn when rhythm_stacks > 0)
    /// - Triggers E2 (+2 extra 气氛值 on an ally's first skill per turn!)
    /// - Triggers A2 【偏离和弦】 (2-turn ATK or CDMG buff on `provider_id`!)
    pub fn robins_add_hyper(&mut self, provider_id: &str, amount: f64, check_e2: bool, log: &mut ActionLog) {
        if amount <= 0.0 {
            return;
        }
        let b = self.build(ID_ROBINS).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ROBINS];
        let max_h = self.robins_max_hyper();

        // A4 【即兴蓝调】: once per turn, consume 1 stack of Rhythm for +3 FIXED energy!
        if !self.robins.a4_used_this_turn && self.robins.rhythm_stacks > 0 {
            self.robins.a4_used_this_turn = true;
            self.robins.rhythm_stacks -= 1;
            let e_fixed = ch.trace_params("point07").get(1).copied().unwrap_or(3.0);
            self.add_energy(ID_ROBINS, e_fixed, true);
        }

        // E2: if provider is currently using a skill and hasn't triggered E2 this turn -> +2 extra 气氛值!
        let mut extra_e2 = 0.0;
        if check_e2
            && b.rank >= 2
            && self.robins.currently_using_skill.as_deref() == Some(provider_id)
            && !self.robins.e2_used_this_turn_by.contains(provider_id)
        {
            self.robins.e2_used_this_turn_by.insert(provider_id.to_string());
            extra_e2 = ch.rank_params(2).get(1).copied().unwrap_or(2.0);
        }

        self.robins.hyper_value = (self.robins.hyper_value + amount + extra_e2).min(max_h);

        // A2 【偏离和弦】 on `provider_id` (only for Avatars & Servant)
        if self.build_opt(provider_id).is_some() || provider_id == ID_ROBINS_SERVANT {
            let p_a2 = ch.trace_params("point06");
            let hp_base_ratio = p_a2.first().copied().unwrap_or(0.16);
            let hp_hyper_ratio = p_a2.get(1).copied().unwrap_or(0.004);
            let cd_base = p_a2.get(2).copied().unwrap_or(0.40);
            let cd_hyper = p_a2.get(3).copied().unwrap_or(0.015);
            let dur = p_a2.get(4).copied().unwrap_or(2.0) as u32;

            // Match binary MAvatar_RobinS_00_SkillTree_Point01: remove previous chord before comparing OwnerAtk vs CasterAtk
            self.buffs.remove_key("robins_a2_chord", provider_id);
            let r_st = self.final_stats(ID_ROBINS);
            let p_st = if provider_id == ID_ROBINS_SERVANT {
                self.servant_stats()
            } else {
                self.final_stats(provider_id)
            };

            let mut sb = StatBonus::default();
            let bname;
            if p_st.atk > r_st.atk {
                let atk_add = r_st.hp_non_convert * (hp_base_ratio + self.robins.hyper_value * hp_hyper_ratio);
                sb.atk_convert = atk_add;
                bname = format!("偏离和弦(+{:.0}攻)", atk_add);
            } else {
                let cd_add = cd_base + self.robins.hyper_value * cd_hyper;
                sb.crit_dmg = cd_add;
                bname = format!("偏离和弦(+{:.1}%暴伤)", cd_add * 100.0);
            }

            let skip_end = self.active_turn_owner.as_deref() == Some(provider_id);
            let chord_note = format!("{}[气氛{:.0}]", bname, self.robins.hyper_value);
            self.buffs.upsert(Buff {
                key: "robins_a2_chord".to_string(),
                name: bname,
                source_id: ID_ROBINS.to_string(),
                target_id: provider_id.to_string(),
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: dur,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: skip_end,
            });
            log.notes.push(chord_note);
        }

        if extra_e2 > 0.0 {
            log.notes.push(format!(
                "晴歌气氛值+{:.0}(含E2+{:.0}) -> {:.1}/{:.0}",
                amount + extra_e2,
                extra_e2,
                self.robins.hyper_value,
                max_h
            ));
        }
    }

    pub fn robins_on_received_heal(&mut self) {
        let max_s = self.gd().characters[ID_ROBINS]
            .trace_params("point07")
            .get(2)
            .copied()
            .unwrap_or(12.0) as u32;
        self.robins.rhythm_stacks = max_s;
    }

    /// Pre-attack (`05 2c` `OnAttack`) hook: adds 气氛值 and snapshots 【偏离和弦】 on `attacker_id` BEFORE hit damage lands.
    pub fn robins_on_ally_attack(&mut self, attacker_id: &str, can_trigger_e2: bool, log: &mut ActionLog) {
        // Base +1 气氛值 on every ally attack
        let mut gain = 1.0;
        // 【特邀嘉宾】: holder & their summons/servants grant +2 extra 气氛值 on attack!
        let guest_check_id = if attacker_id == ID_ROBINS_SERVANT {
            ID_ROBINS
        } else {
            attacker_id
        };
        if self.buffs.has_key("robins_special_guest", guest_check_id) {
            let lv = self.build(ID_ROBINS).skill_levels.ultra;
            let extra = self.gd().characters[ID_ROBINS]
                .skill_params("151203", lv)
                .get(1)
                .copied()
                .unwrap_or(2.0);
            gain += extra;
        }
        self.robins_add_hyper(attacker_id, gain, can_trigger_e2, log);
    }

    pub fn robins_on_ally_heal(&mut self, healer_id: &str, log: &mut ActionLog) {
        if self.robins.heal_charge_used_this_turn_by.contains(healer_id) {
            return;
        }
        self.robins.heal_charge_used_this_turn_by.insert(healer_id.to_string());
        self.robins_add_hyper(healer_id, 1.0, true, log);
    }

    /// Check 气氛值 thresholds when Betsy is on field: >= 6 summons 啾米, >= 12 summons 派丁 + enters 【Fever】!
    pub fn robins_check_hyper_thresholds(&mut self, log: &mut ActionLog) {
        if !self.robins.servant_alive {
            return;
        }
        let lv = self.build(ID_ROBINS).skill_levels.talent;
        let p = self.gd().characters[ID_ROBINS].skill_params("151204", lv);
        let th1 = p.get(5).copied().unwrap_or(6.0);
        let th2 = p.get(6).copied().unwrap_or(12.0);

        if self.robins.member_count < 2 && self.robins.hyper_value >= th1 {
            self.robins.member_count = 2;
            log.notes.push("召唤「晴空乐手」啾米(2员登台，敌易伤12%)".to_string());
        }
        if self.robins.member_count < 3 && self.robins.hyper_value >= th2 {
            self.robins.member_count = 3;
            log.notes.push("召唤「晴空乐手」派丁(全员登台，进入【Fever】！)".to_string());
            self.robins_enter_fever(log);
        }
    }

    fn robins_enter_fever(&mut self, log: &mut ActionLog) {
        if self.robins.in_fever {
            return;
        }
        self.robins.in_fever = true;
        let b = self.build(ID_ROBINS).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ROBINS];

        if b.rank >= 4 {
            let e4_h = ch.rank_params(4).first().copied().unwrap_or(12.0);
            self.robins.hyper_value = (self.robins.hyper_value + e4_h).min(self.robins_max_hyper());
        }
        if b.rank >= 6 && !self.robins.entered_fever_once {
            self.robins.entered_fever_once = true;
            let e6_e = ch.rank_params(6).get(1).copied().unwrap_or(140.0);
            self.add_energy(ID_ROBINS, e6_e, true);
        }

        // Pause RobinS on action bar until Fever ends
        self.queue.set_paused(ID_ROBINS, true);

        // Refresh buffs so Servant gets accurate speed (323 +8% + Huohuo E1 +12% + E4)
        self.refresh_dynamic_buffs();

        let s_spd = self.servant_stats().spd;
        self.queue.add(ActionEntry::new(
            ID_ROBINS_SERVANT.to_string(),
            "晴空乐手".to_string(),
            UnitKind::Memosprite,
            s_spd,
        ));

        let cd_spd = ch
            .memo_params("1151203", b.skill_levels.memo_talent)
            .get(8)
            .copied()
            .unwrap_or(140.0);
        self.queue.add(ActionEntry::new(
            ID_ROBINS_COUNTDOWN.to_string(),
            "Fever倒计时".to_string(),
            UnitKind::Countdown,
            cd_spd,
        ));

        log.notes.push(format!(
            "【Fever】开启：晴空乐手({:.1}速)与倒计时({:.0}速)入轴，气氛值{:.1}",
            s_spd, cd_spd, self.robins.hyper_value
        ));
    }

    pub fn robins_act(&mut self, choice: ActionChoice) {
        match choice {
            ActionChoice::Skill => {
                let mut log = self.make_log(ID_ROBINS, "知更鸟•晴歌", "skill", "盛夏是灵魂的乐手", 0.0);
                self.spend_sp(1);
                self.gear_on_before_skill(ID_ROBINS, SkillType::Skill);

                let b = self.build(ID_ROBINS).clone();
                let ch = self.gd().characters[ID_ROBINS].clone();
                let p = ch.skill_params("151202", b.skill_levels.skill);

                if !self.robins.servant_alive {
                    self.robins.servant_alive = true;
                    self.robins.member_count = 1;
                    self.init_servant_health();
                    // BattleCry: +20*(1+ERR) energy when summoned!
                    let bc_e = ch
                        .memo_params("1151205", b.skill_levels.memo_talent)
                        .first()
                        .copied()
                        .unwrap_or(20.0);
                    let g_bc = self.add_energy(ID_ROBINS, bc_e, false);
                    log.notes.push(format!("召唤「晴空乐手」贝茜，贴近海的心跳+{:.2}能量", g_bc));
                    self.gear_on_summon_memosprite(ID_ROBINS, &mut log);
                } else {
                    let heal_pct = p.first().copied().unwrap_or(1.0);
                    let h_add = p.get(1).copied().unwrap_or(6.0);
                    let sv_heal = self.ally_max_hp(ID_ROBINS_SERVANT) * heal_pct;
                    self.apply_ally_heal(ID_ROBINS_SERVANT, sv_heal, &mut log);
                    self.on_heal_event(ID_ROBINS, ID_ROBINS_SERVANT, &mut log);
                    self.robins_add_hyper(ID_ROBINS, h_add, true, &mut log);
                    log.notes.push(format!("治疗「晴空乐手」({:.0})并获得+{:.0}气氛值", sv_heal, h_add));
                }

                let g_sk = self.add_energy(ID_ROBINS, 30.0, false);
                log.notes.push(format!("战技+{:.2}能量", g_sk));

                // Relic 127 & LC 24005 trigger AFTER Skill (`gear_on_after_skill` also runs Fever InsertAbility check at the end!)
                self.gear_on_after_skill(ID_ROBINS, SkillType::Skill, &mut log);
                self.finalize_log(log);
            }
            ActionChoice::Basic => {
                let mut log = self.make_log(ID_ROBINS, "知更鸟•晴歌", "basic", "音浪，为海风定调", 0.0);
                self.gear_on_before_skill(ID_ROBINS, SkillType::Normal);
                self.begin_attack_tracking();
                self.on_ally_attack_start(&mut log, ID_ROBINS, SkillType::Normal, true);

                let lv = self.build(ID_ROBINS).skill_levels.basic;
                let mult = self.gd().characters[ID_ROBINS]
                    .skill_params("151201", lv)
                    .first()
                    .copied()
                    .unwrap_or(0.5);
                let primary = self.primary_enemy_index(true);
                let st = self.final_stats(ID_ROBINS);

                self.apply_hit(
                    &mut log,
                    ID_ROBINS,
                    "知更鸟•晴歌",
                    ID_ROBINS,
                    primary,
                    "音浪，为海风定调",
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
                self.add_energy(ID_ROBINS, 20.0, false);
                self.on_ally_attack_finished(&mut log, ID_ROBINS, SkillType::Normal, false, false, true);
                self.gear_on_after_skill(ID_ROBINS, SkillType::Normal, &mut log);
                self.finalize_log(log);
            }
        }
    }

    pub fn robins_cast_ult(&mut self, target_override: Option<&str>) {
        let target_id = target_override
            .unwrap_or(&self.config.robins_ult_target)
            .to_string();
        let target_id = if target_id == ID_ROBINS || self.build_opt(&target_id).is_none() {
            crate::sim::ID_ELLEN.to_string()
        } else {
            target_id
        };
        let tname = self.build(&target_id).name.clone();

        let mut log = self.make_log(
            ID_ROBINS,
            "知更鸟•晴歌",
            "ultra",
            &format!("跃入这片蔚蓝狂想 -> {}", tname),
            0.0,
        );
        self.gear_on_before_skill(ID_ROBINS, SkillType::Ultra);

        let lv = self.build(ID_ROBINS).skill_levels.ultra;
        let p = self.gd().characters[ID_ROBINS].skill_params("151203", lv);
        let adv = p.first().copied().unwrap_or(1.0);
        let sp_pct = p.get(2).copied().unwrap_or(0.20);

        // 100% Action Advance via official `ReduceActionDelay` (buffers if target is in own normal turn!) + Fixed 20% MaxSP Energy!
        self.apply_reduce_action_delay(ID_ROBINS, &target_id, adv);
        let fixed_e = self.build(&target_id).max_energy * sp_pct;
        let gained_t = self.add_energy(&target_id, fixed_e, true);

        // Grant 【特邀嘉宾】 (2 turns, TargetTurnStart)
        self.buffs.upsert(Buff {
            key: "robins_special_guest".to_string(),
            name: "特邀嘉宾".to_string(),
            source_id: ID_ROBINS.to_string(),
            target_id: target_id.clone(),
            tick_kind: BuffTickKind::TargetTurnStart,
            remaining_turns: 2,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: StatBonus::default(),
            is_positive: true,
            skip_next_end_tick: false,
        });

        self.add_energy(ID_ROBINS, 5.0, false);
        log.notes.push(format!(
            "拉条{} {:.0}%，固定回能{:.1}，赋予【特邀嘉宾】2回合",
            tname,
            adv * 100.0,
            gained_t
        ));

        self.gear_on_single_target_ally_skill(ID_ROBINS, &target_id, &mut log);
        self.gear_on_after_skill(ID_ROBINS, SkillType::Ultra, &mut log);
        self.finalize_log(log);
    }

    /// Servant 「晴空乐手」 turn: auto-casts 【叽叽啾啾四重奏】 (150% Servant MaxHP Wind AoE) + E1 True Damage!
    pub fn robins_servant_act(&mut self, dt: f64) {
        let mut log = self.make_log(
            ID_ROBINS_SERVANT,
            "晴空乐手",
            "memo_skill",
            "叽叽啾啾四重奏",
            dt,
        );
        self.robins.currently_using_skill = Some(ID_ROBINS_SERVANT.to_string());
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ROBINS_SERVANT, SkillType::MemospriteSkill, true);

        let b = self.build(ID_ROBINS).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ROBINS];
        let mut mult = ch
            .memo_params("1151201", b.skill_levels.memo_skill)
            .get(1)
            .copied()
            .unwrap_or(1.50);
        if b.rank >= 6 {
            let e6_m = ch.rank_params(6).first().copied().unwrap_or(1.0);
            mult *= 1.0 + e6_m;
        }

        let st = self.servant_stats();
        // STEP 1: Wind AoE damage (recorded into e1_recorded_damage BEFORE Step 2 per binary!)
        for tidx in 0..self.enemies.len() {
            self.apply_hit(
                &mut log,
                ID_ROBINS_SERVANT,
                "晴空乐手",
                ID_ROBINS,
                tidx,
                "叽叽啾啾四重奏",
                SkillType::MemospriteSkill,
                DamageType::Normal,
                Element::Wind,
                &st,
                "晴空乐手生命上限",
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
                "忆灵技全体风伤".to_string(),
            );
        }

        // STEP 2: E1 【夏日离群飞鸟】 True Damage = recorded * (11% + hyper * 0.1%), then halve recorded!
        if b.rank >= 1 && self.robins.e1_recorded_damage > 0.0 {
            let p_e1 = ch.rank_params(1);
            let base_r = p_e1.first().copied().unwrap_or(0.11);
            let hyper_r = p_e1.get(1).copied().unwrap_or(0.001);
            let clear_r = p_e1.get(3).copied().unwrap_or(0.50);
            let ratio = base_r + self.robins.hyper_value * hyper_r;
            let rec_val = self.robins.e1_recorded_damage;
            let true_dmg = rec_val * ratio;
            let main_t = self.primary_enemy_index(false);

            self.apply_hit(
                &mut log,
                ID_ROBINS_SERVANT,
                "晴空乐手(E1真伤)",
                ID_ROBINS,
                main_t,
                "晴歌E1·夏日离群飞鸟",
                SkillType::Additional,
                DamageType::True,
                Element::Wind,
                &st,
                "记录总伤",
                rec_val,
                ratio,
                Some(true_dmg),
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                format!("记录值{:.0}×{:.1}%(气氛{:.1})", rec_val, ratio * 100.0, self.robins.hyper_value),
            );
            self.robins.e1_recorded_damage *= 1.0 - clear_r;
        }

        // Servant skill restores 20*(1+ERR) energy to RobinS
        let e_gain = self.add_energy(ID_ROBINS, 20.0, false);
        log.notes.push(format!("晴歌恢复{:.2}能量", e_gain));

        // Servant attack triggers Astra 切分音 (+1) and RobinS 气氛值 (pre-attack), NOT Ellen 邦布帮帮
        self.on_ally_attack_finished(&mut log, ID_ROBINS_SERVANT, SkillType::MemospriteSkill, false, true, false);
        self.robins_check_hyper_thresholds(&mut log);
        if self.robins.currently_using_skill.as_deref() == Some(ID_ROBINS_SERVANT) {
            self.robins.currently_using_skill = None;
        }
        self.finalize_log(log);
    }

    /// 【Fever】 Countdown (140 SPD): deducts max(12, 50% current hyper_value).
    /// Exits Fever when hyper_value reaches 0 -> Servant vanishes -> RobinS advances 50%!
    pub fn robins_countdown_act(&mut self, dt: f64) {
        let mut log = self.make_log(ID_ROBINS_COUNTDOWN, "Fever倒计时", "countdown", "气氛值衰减", dt);
        let b = self.build(ID_ROBINS).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ROBINS];

        if b.rank >= 6 {
            let e6_e = ch.rank_params(6).get(1).copied().unwrap_or(140.0);
            self.add_energy(ID_ROBINS, e6_e, true);
        }

        let m_p = ch.memo_params("1151203", b.skill_levels.memo_talent);
        let min_cost = m_p.get(5).copied().unwrap_or(12.0);
        let ratio_cost = m_p.get(9).copied().unwrap_or(0.50);

        let before = self.robins.hyper_value;
        let cost = (before * ratio_cost).max(min_cost);
        self.robins.hyper_value = (before - cost).max(0.0);
        log.notes.push(format!(
            "气氛值 -{:.1} ({:.1} -> {:.1})",
            cost, before, self.robins.hyper_value
        ));

        if self.robins.hyper_value <= 1e-6 {
            self.robins.hyper_value = 0.0;
            self.robins.in_fever = false;
            self.robins.servant_alive = false;
            self.robins.member_count = 0;
            self.robins.e1_recorded_damage = 0.0;
            self.lc_20022_stacks = 0;
            self.clear_servant_health();

            self.queue.remove(ID_ROBINS_SERVANT);
            self.queue.remove(ID_ROBINS_COUNTDOWN);
            self.queue.set_paused(ID_ROBINS, false);
            self.refresh_dynamic_buffs();

            // DeathRattle 【乘上夏夜晚风】: RobinS advances 50%!
            let adv = ch
                .memo_params("1151206", b.skill_levels.memo_talent)
                .first()
                .copied()
                .unwrap_or(0.50);
            self.apply_action_advance(ID_ROBINS_SERVANT, ID_ROBINS, adv);
            log.notes.push(format!(
                "气氛值归零，退出【Fever】，「晴空乐手」消失，晴歌行动提前{:.0}%",
                adv * 100.0
            ));
        } else {
            self.refresh_dynamic_buffs();
        }
        self.finalize_log(log);
    }
}
