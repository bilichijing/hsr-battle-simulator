use crate::av::{ActionEntry, UnitKind};
use crate::buff::{Buff, BuffTickKind};
use crate::sim::{BattleSim, ID_ASTRA, ID_ELLEN, ID_SHARKBOO};
use crate::stats::StatBonus;
use crate::types::{ActionChoice, ActionLog, DamageType, Element, SkillType};

impl BattleSim {
    pub fn ellen_on_battle_start(&mut self) {
        let talent_lv = self.build(ID_ELLEN).skill_levels.talent;
        let shark_spd = self.gd().characters[ID_ELLEN]
            .skill_params("151404", talent_lv)
            .first()
            .copied()
            .unwrap_or(200.0);

        // Summon 【鲨牙布】 (BattleEvent, fixed 200 SPD)
        self.ellen.sharkboo_active = true;
        self.queue.add(ActionEntry::new(
            ID_SHARKBOO.to_string(),
            "鲨牙布".to_string(),
            UnitKind::Summon,
            shark_spd,
        ));

        // A4 【潜水状态】: Battle start grants 3 【咬合力】
        let a4_init = self.gd().characters[ID_ELLEN]
            .trace_params("point07")
            .first()
            .copied()
            .unwrap_or(3.0) as u32;
        self.ellen.charge_points = (self.ellen.charge_points + a4_init).min(6);
    }

    pub fn ellen_on_technique(&mut self) {
        let p = self.gd().characters[ID_ELLEN].skill_params("151407", 1);
        let charge = p.get(1).copied().unwrap_or(3.0) as u32;
        let energy = p.get(2).copied().unwrap_or(10.0);
        let mult = p.get(3).copied().unwrap_or(0.50);

        self.refresh_dynamic_buffs();
        let mut log = self.make_log(ID_ELLEN, "艾莲", "technique", "狩猎巡游(秘技)", 0.0);
        self.ellen.charge_points = (self.ellen.charge_points + charge).min(6);
        let gained = self.add_energy(ID_ELLEN, energy, false);
        log.notes.push(format!(
            "进战秘技：+{}咬合力(当前{}/6)，+{:.2}能量",
            charge, self.ellen.charge_points, gained
        ));

        // Pre-attack `OnAttack` (`05 2c`): triggers RobinS 气氛值 (+1 -> 7, no E2 since Maze is not a battle skill)
        // and snapshots 【偏离和弦】 on Ellen BEFORE Technique damage lands!
        self.on_ally_attack_start(&mut log, ID_ELLEN, SkillType::Technique, false);

        let st = self.final_stats(ID_ELLEN);
        for tidx in 0..self.enemies.len() {
            self.apply_hit(
                &mut log,
                ID_ELLEN,
                "艾莲",
                ID_ELLEN,
                tidx,
                "狩猎巡游",
                SkillType::Technique,
                DamageType::Normal,
                Element::Ice,
                &st,
                "攻击力",
                st.atk,
                mult,
                None,
                20.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                "秘技进战全体冰伤".to_string(),
            );
        }
        // Maze entry attack adds 1 stack of Astra 【切分音】 without applying A6 +40% DMG to the Maze hit itself
        let mn = self.astra_on_ally_attack(false);
        log.notes.push(format!("切分音({}层·秘技后)", mn));
        self.ensure_ellen_hunt_mark();
        self.refresh_dynamic_buffs();
        self.finalize_log(log);
    }

    pub fn ellen_refresh_dynamic(&mut self, ally_ids: &[String]) {
        // A2 【漫游模式】: count distinct non-Ellen allies currently providing >= 1 positive buff to Ellen (max 2)
        let cnt = self
            .buffs
            .count_distinct_ally_buff_sources(ID_ELLEN, ally_ids)
            .min(2);
        if cnt > 0 {
            let p_a2 = self.gd().characters[ID_ELLEN].trace_params("point06");
            let cd_per = p_a2.first().copied().unwrap_or(0.64);
            let dmg_bonus = if cnt >= 2 {
                p_a2.get(1).copied().unwrap_or(0.48)
            } else {
                0.0
            };
            let mut sb = StatBonus::default();
            sb.crit_dmg = cd_per * (cnt as f64);
            sb.dmg_bonus = dmg_bonus;
            self.buffs.upsert(Buff {
                key: "ellen_a2_roaming".to_string(),
                name: format!("漫游模式({}人)", cnt),
                source_id: ID_ELLEN.to_string(),
                target_id: ID_ELLEN.to_string(),
                tick_kind: BuffTickKind::Permanent,
                remaining_turns: 0,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: false,
            });
        } else {
            self.buffs.remove_key("ellen_a2_roaming", ID_ELLEN);
        }
    }

    pub fn ellen_on_turn_start(&mut self) {
        if self.build(ID_ELLEN).rank >= 1 {
            let add = self.gd().characters[ID_ELLEN]
                .rank_params(1)
                .get(1)
                .copied()
                .unwrap_or(4.0) as u32;
            let before = self.ellen.charge_points;
            let mut log = self.make_log(ID_ELLEN, "艾莲", "passive", "E1·回合开始回复咬合力", 0.0);
            self.ellen_gain_charge(add, &mut log, "E1·回合开始");
            if self.ellen.charge_points != before {
                log.notes.insert(0, format!("咬合力 {} -> {}/6", before, self.ellen.charge_points));
            }
            if !log.notes.is_empty() {
                self.finalize_log(log);
            }
        }
    }

    /// Gain 【咬合力】 with A4 【潜水状态】 (`MAvatar_Ellen_00_PointB2`) overflow action advance
    /// (max 2 triggers per Ellen turn cycle; resets ONLY on Ellen's `OnTurnEnd` `05 28`,
    /// and advances via global `ReduceActionDelay`: only buffers during normal turn main Basic/Skill;
    /// at `OnTurnStart` or pre-action Ult, hits `current_av == 0` directly and is wasted).
    pub fn ellen_gain_charge(&mut self, amount: u32, log: &mut ActionLog, reason: &str) {
        if amount == 0 {
            return;
        }
        let before = self.ellen.charge_points;
        let total = before + amount;
        let overflow = total.saturating_sub(6);
        self.ellen.charge_points = total.min(6);

        let p_a4 = self.gd().characters[ID_ELLEN].trace_params("point07");
        let pull_each = p_a4.get(1).copied().unwrap_or(0.10);
        let max_pulls = p_a4.get(2).copied().unwrap_or(2.0) as u32;

        if overflow > 0 && self.ellen.a4_pull_count_this_cycle < max_pulls {
            let pulls = overflow.min(max_pulls.saturating_sub(self.ellen.a4_pull_count_this_cycle));
            if pulls > 0 {
                self.ellen.a4_pull_count_this_cycle += pulls;
                let adv = pull_each * (pulls as f64);
                let pre_action_wasted = self.active_turn_owner.as_deref() == Some(ID_ELLEN)
                    && !self.is_extra_turn
                    && !self.turn_action_done
                    && !self.in_normal_turn_action;
                self.apply_reduce_action_delay(ID_ELLEN, ID_ELLEN, adv);
                if pre_action_wasted {
                    log.notes.push(format!(
                        "艾莲潜水状态({})：咬合力溢出{}点，触发拉条{:.0}%({}/{})但行动前AV为0无效",
                        reason,
                        pulls,
                        adv * 100.0,
                        self.ellen.a4_pull_count_this_cycle,
                        max_pulls
                    ));
                } else {
                    log.notes.push(format!(
                        "艾莲潜水状态({})：咬合力溢出{}点，行动提前{:.0}%({}/{})",
                        reason,
                        pulls,
                        adv * 100.0,
                        self.ellen.a4_pull_count_this_cycle,
                        max_pulls
                    ));
                }
            }
        }
    }

    pub fn ellen_act(&mut self, choice: ActionChoice) {
        match choice {
            ActionChoice::Basic => {
                if self.ellen.charge_points >= 3 {
                    self.ellen_cast_enhanced_basic(false, "冰海潜游式");
                } else {
                    self.ellen_cast_basic(false);
                }
            }
            ActionChoice::Skill => {
                self.ellen_cast_skill();
            }
        }
    }

    fn ellen_cast_basic(&mut self, is_zero_link: bool) {
        let skill_name = if is_zero_link {
            "利齿修剪法(零号连线)"
        } else {
            "利齿修剪法"
        };
        let mut log = self.make_log(ID_ELLEN, "艾莲", if is_zero_link { "chain" } else { "basic" }, skill_name, 0.0);

        self.gear_on_before_skill(ID_ELLEN, SkillType::Normal);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ELLEN, SkillType::Normal, true);

        let lv = self.build(ID_ELLEN).skill_levels.basic;
        let mult = self.gd().characters[ID_ELLEN]
            .skill_params("151401", lv)
            .first()
            .copied()
            .unwrap_or(1.0);
        let primary = self.primary_enemy_index(true);
        let st = self.final_stats(ID_ELLEN);

        self.apply_hit(
            &mut log,
            ID_ELLEN,
            "艾莲",
            ID_ELLEN,
            primary,
            skill_name,
            SkillType::Normal,
            DamageType::Normal,
            Element::Ice,
            &st,
            "攻击力",
            st.atk,
            mult,
            None,
            10.0,
            0.0,
            0.0,
            0.0,
            0.0,
            false,
            true,
            if is_zero_link { "零号连线普攻".to_string() } else { "普攻".to_string() },
        );

        if !is_zero_link {
            self.gain_sp(1);
        }
        self.add_energy(ID_ELLEN, 20.0, false);

        if is_zero_link {
            // 4.7.54 binary (`SkillP02_Phase02` + `PassiveSkill01` `Skill13`):
            // "本次【利齿修剪法】使艾莲额外获得1点【咬合力】" (+1 extra directly, plus +1 from Talent Skill13)
            self.ellen_gain_charge(1, &mut log, "零号连线普攻·额外");
            self.on_ally_attack_finished(&mut log, ID_ELLEN, SkillType::Normal, false, false, true);
        } else {
            self.on_ally_attack_finished(&mut log, ID_ELLEN, SkillType::Normal, false, false, true);
        }

        self.gear_on_after_skill(ID_ELLEN, SkillType::Normal, &mut log);
        self.finalize_log(log);
    }

    fn ellen_cast_skill(&mut self) {
        let mut log = self.make_log(ID_ELLEN, "艾莲", "skill", "暴风雪特调", 0.0);
        self.spend_sp(1);
        self.gear_on_before_skill(ID_ELLEN, SkillType::Skill);
        self.begin_attack_tracking();

        let lv = self.build(ID_ELLEN).skill_levels.skill;
        let p = self.gd().characters[ID_ELLEN].skill_params("151402", lv);
        let main_mult = p.first().copied().unwrap_or(4.0);
        let adj_mult = p.get(1).copied().unwrap_or(2.4);
        let charge_add = p.get(2).copied().unwrap_or(1.0) as u32;

        self.ellen_gain_charge(charge_add, &mut log, "暴风雪特调");
        let primary = self.primary_enemy_index(true);
        self.set_ellen_hunt_mark(primary);
        self.on_ally_attack_start(&mut log, ID_ELLEN, SkillType::Skill, true);

        let st = self.final_stats(ID_ELLEN);
        self.apply_hit(
            &mut log,
            ID_ELLEN,
            "艾莲",
            ID_ELLEN,
            primary,
            "暴风雪特调(主目标)",
            SkillType::Skill,
            DamageType::Normal,
            Element::Ice,
            &st,
            "攻击力",
            st.atk,
            main_mult,
            None,
            20.0,
            0.0,
            0.0,
            0.0,
            0.0,
            false,
            true,
            "战技主目标".to_string(),
        );
        for adj in [primary.wrapping_sub(1), primary + 1] {
            if adj < self.enemies.len() && adj != primary {
                self.apply_hit(
                    &mut log,
                    ID_ELLEN,
                    "艾莲",
                    ID_ELLEN,
                    adj,
                    "暴风雪特调(相邻)",
                    SkillType::Skill,
                    DamageType::Normal,
                    Element::Ice,
                    &st,
                    "攻击力",
                    st.atk,
                    adj_mult,
                    None,
                    10.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    false,
                    true,
                    "战技扩散".to_string(),
                );
            }
        }

        self.add_energy(ID_ELLEN, 30.0, false);
        self.on_ally_attack_finished(&mut log, ID_ELLEN, SkillType::Skill, false, false, true);
        self.gear_on_after_skill(ID_ELLEN, SkillType::Skill, &mut log);
        self.finalize_log(log);
    }

    /// 【冰海潜游式】 — shared by normal enhanced basic (`is_zero_link=false`, consumes charge)
    /// and both zero-link triggers (`is_zero_link=true`, does NOT consume charge, fixed 3 bounces!).
    /// Verified from 4.7.54 binary: Skill11, Skill03_Combo, Skill14 ALL use 400%/240% + 200% bounces,
    /// E1 +20% Ice RES PEN, E4 24% DEF ignore, E6 +20% Ice RES PEN (no extra E6 bounces).
    pub fn ellen_cast_enhanced_basic(&mut self, is_zero_link: bool, label: &str) {
        let mut log = self.make_log(
            ID_ELLEN,
            "艾莲",
            if is_zero_link { "chain" } else { "enhanced_basic" },
            label,
            0.0,
        );

        self.gear_on_before_skill(ID_ELLEN, SkillType::EnhancedNormal);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ELLEN, SkillType::EnhancedNormal, true);

        let b = self.build(ID_ELLEN).clone();
        let p_eb = self.gd().characters[ID_ELLEN].skill_params("151408", b.skill_levels.basic);
        let main_mult = p_eb.first().copied().unwrap_or(4.0);
        let adj_mult = p_eb.get(1).copied().unwrap_or(2.4);
        let bounce_mult = p_eb.get(2).copied().unwrap_or(2.0);

        let consumed = if is_zero_link {
            0
        } else {
            let c = self.ellen.charge_points;
            self.ellen.charge_points = 0;
            c
        };

        let bounces = if is_zero_link {
            self.gd().characters[ID_ELLEN]
                .skill_params("151405", b.skill_levels.talent)
                .get(1)
                .copied()
                .unwrap_or(3.0) as u32
        } else {
            consumed.saturating_sub(3)
        };

        let primary = self.primary_enemy_index(true);
        if !is_zero_link || !self.enemies.iter().any(|e| e.has_ellen_hunt_mark) {
            self.set_ellen_hunt_mark(primary);
        }

        // Contextual eidolon bonuses on Ellen_EnhancedNormal_Damage (4.7.54 binary verified):
        // - E1 (`MAvatar_Ellen_00_Rank01`): +20% Ice RES PEN (param[2])
        // - E4 (`MAvatar_Ellen_00_Rank04`): +24% DEF Ignore (param[0])
        // - E6 (`MAvatar_Ellen_00_Rank06`): +20% Ice RES PEN (param[3])
        let extra_def_ignore = if b.rank >= 4 {
            self.gd().characters[ID_ELLEN]
                .rank_params(4)
                .first()
                .copied()
                .unwrap_or(0.24)
        } else {
            0.0
        };
        let mut extra_res_pen = 0.0;
        if b.rank >= 1 {
            extra_res_pen += self.gd().characters[ID_ELLEN]
                .rank_params(1)
                .get(2)
                .copied()
                .unwrap_or(0.20);
        }
        if b.rank >= 6 {
            extra_res_pen += self.gd().characters[ID_ELLEN]
                .rank_params(6)
                .get(3)
                .copied()
                .unwrap_or(0.20);
        }
        let extra_cdmg = if self.ellen.has_e2_cdmg_buff {
            self.ellen.has_e2_cdmg_buff = false;
            self.gd().characters[ID_ELLEN]
                .rank_params(2)
                .get(1)
                .copied()
                .unwrap_or(0.40)
        } else {
            0.0
        };

        let st = self.final_stats(ID_ELLEN);

        // Primary hit (400% ATK, 20 toughness)
        self.apply_hit(
            &mut log,
            ID_ELLEN,
            "艾莲",
            ID_ELLEN,
            primary,
            &format!("{}(主目标)", label),
            SkillType::EnhancedNormal,
            DamageType::Normal,
            Element::Ice,
            &st,
            "攻击力",
            st.atk,
            main_mult,
            None,
            20.0,
            0.0,
            extra_cdmg,
            extra_def_ignore,
            extra_res_pen,
            true,
            true,
            if is_zero_link {
                "零号连线不消耗咬合力".to_string()
            } else {
                format!("消耗{}点咬合力", consumed)
            },
        );

        // Adjacent hits (240% ATK, 10 toughness)
        let mut bounce_pool = vec![primary];
        for adj in [primary.wrapping_sub(1), primary + 1] {
            if adj < self.enemies.len() && adj != primary {
                bounce_pool.push(adj);
                self.apply_hit(
                    &mut log,
                    ID_ELLEN,
                    "艾莲",
                    ID_ELLEN,
                    adj,
                    &format!("{}(相邻)", label),
                    SkillType::EnhancedNormal,
                    DamageType::Normal,
                    Element::Ice,
                    &st,
                    "攻击力",
                    st.atk,
                    adj_mult,
                    None,
                    10.0,
                    0.0,
                    extra_cdmg,
                    extra_def_ignore,
                    extra_res_pen,
                    true,
                    true,
                    "扩散目标".to_string(),
                );
            }
        }

        // Bounce hits (200% ATK each, prioritized among primary + adjacent; 0 extra toughness per binary check)
        for bi in 0..bounces {
            let bt = bounce_pool[self.rng.gen_range(bounce_pool.len())];
            self.apply_hit(
                &mut log,
                ID_ELLEN,
                "艾莲",
                ID_ELLEN,
                bt,
                &format!("{}(弹射#{})", label, bi + 1),
                SkillType::EnhancedNormal,
                DamageType::Normal,
                Element::Ice,
                &st,
                "攻击力",
                st.atk,
                bounce_mult,
                None,
                0.0,
                0.0,
                extra_cdmg,
                extra_def_ignore,
                extra_res_pen,
                true,
                true,
                format!("第{}/{}段弹射", bi + 1, bounces),
            );
        }

        // Recovers 20*(1+ERR) energy (confirmed in Skill11, Skill03_Combo, Skill14!)
        self.add_energy(ID_ELLEN, 20.0, false);

        // E1: if consumed == 6 -> Ellen advances 25% after attack!
        if !is_zero_link && consumed >= 6 && b.rank >= 1 {
            let adv = self.gd().characters[ID_ELLEN]
                .rank_params(1)
                .first()
                .copied()
                .unwrap_or(0.25);
            self.apply_turn_end_self_advance(ID_ELLEN, adv);
            log.notes.push(format!("艾莲E1：消耗6点咬合力，行动提前{:.0}%", adv * 100.0));
        }

        // 【冰海潜游式】 does NOT trigger 【邦布帮帮】 (+1 咬合力)
        self.on_ally_attack_finished(&mut log, ID_ELLEN, SkillType::EnhancedNormal, true, false, false);
        self.gear_on_after_skill(ID_ELLEN, SkillType::EnhancedNormal, &mut log);
        self.finalize_log(log);

        // E2: After casting 冰海潜游式, Sharkboo immediately launches a Follow-Up Attack!
        if b.rank >= 2 {
            self.ellen_sharkboo_act(0.0);
        }
    }

    pub fn ellen_cast_ult(&mut self) {
        let mut log = self.make_log(ID_ELLEN, "艾莲", "ultra", "欢迎来到冰河纪", 0.0);
        self.gear_on_before_skill(ID_ELLEN, SkillType::Ultra);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ELLEN, SkillType::Ultra, true);

        let b = self.build(ID_ELLEN).clone();
        let p = self.gd().characters[ID_ELLEN].skill_params("151403", b.skill_levels.ultra);
        let aoe_mult = p.first().copied().unwrap_or(4.0);
        let mark_extra = p.get(1).copied().unwrap_or(2.4);

        let st = self.final_stats(ID_ELLEN);
        for tidx in 0..self.enemies.len() {
            let has_mark = self.enemies[tidx].has_ellen_hunt_mark;
            self.apply_hit(
                &mut log,
                ID_ELLEN,
                "艾莲",
                ID_ELLEN,
                tidx,
                "欢迎来到冰河纪(全体)",
                SkillType::Ultra,
                DamageType::Normal,
                Element::Ice,
                &st,
                "攻击力",
                st.atk,
                aoe_mult,
                None,
                20.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                true,
                "终结技全体段".to_string(),
            );
            if has_mark {
                self.apply_hit(
                    &mut log,
                    ID_ELLEN,
                    "艾莲",
                    ID_ELLEN,
                    tidx,
                    "欢迎来到冰河纪(咬痕追加)",
                    SkillType::Ultra,
                    DamageType::Normal,
                    Element::Ice,
                    &st,
                    "攻击力",
                    st.atk,
                    mark_extra,
                    None,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    false,
                    true,
                    "对【咬痕】目标额外段".to_string(),
                );
            }
        }

        self.add_energy(ID_ELLEN, 5.0, false);
        if b.rank >= 6 {
            let p6 = self.gd().characters[ID_ELLEN].rank_params(6);
            let add = p6.first().copied().unwrap_or(1.0) as u32;
            let max_s = p6.get(1).copied().unwrap_or(2.0) as u32;
            self.ellen.e6_hunt_stacks = (self.ellen.e6_hunt_stacks + add).min(max_s);
        }
        self.on_ally_attack_finished(&mut log, ID_ELLEN, SkillType::Ultra, false, false, true);
        self.gear_on_after_skill(ID_ELLEN, SkillType::Ultra, &mut log);
        self.finalize_log(log);

        // 【零号连线】 (Ellen Ult -> Ellen auto 冰海潜游式 -> Astra 共舞，跃动轻音 -> Astra Extra Turn!)
        if self.build_opt(ID_ASTRA).is_some() {
            self.ellen_cast_enhanced_basic(true, "冰海潜游式(零号连线·艾莲大)");
            self.astra_cast_zero_link_dance();
            self.pending_extra_turns.push(ID_ASTRA.to_string());
            self.ellen_try_e6_extra_turn();
        }
    }

    /// Consume 1 stack of E6 【狂宴时刻】 (on Ellen turn end or Zero-Link end) for +6 【咬合力】 & an extra turn.
    pub fn ellen_try_e6_extra_turn(&mut self) {
        if self.ellen.e6_hunt_stacks > 0 {
            self.ellen.e6_hunt_stacks -= 1;
            let charge = self.gd().characters[ID_ELLEN]
                .rank_params(6)
                .get(2)
                .copied()
                .unwrap_or(6.0) as u32;
            let mut log = self.make_log(ID_ELLEN, "艾莲", "passive", "E6·狂宴时刻额外回合", 0.0);
            self.ellen_gain_charge(charge, &mut log, "E6狂宴时刻");
            self.finalize_log(log);
            self.pending_extra_turns.push(ID_ELLEN.to_string());
        }
    }

    /// Called by Astra Ult's 【零号连线】: Ellen auto 利齿修剪法 (+1 extra & +1 talent 咬合力) -> Ellen auto 冰海潜游式!
    pub fn ellen_trigger_from_astra_ult(&mut self) {
        self.ellen_cast_basic(true);
        self.ellen_cast_enhanced_basic(true, "冰海潜游式(零号连线·耀大)");
        self.ellen_try_e6_extra_turn();
    }

    /// 【鲨牙布】 Follow-Up Attack (fixed 200 SPD BattleEvent, or immediate trigger from Ellen E2).
    pub fn ellen_sharkboo_act(&mut self, dt: f64) {
        let mut log = self.make_log(ID_SHARKBOO, "鲨牙布", "follow_up", "邦布帮帮", dt);
        self.begin_attack_tracking();
        // Sharkboo (`BattleEvent`) triggers `OnAttack` on Ellen (+1 气氛值; +2 if 特邀嘉宾), no E2 SkillUsingFlag
        self.on_ally_attack_start(&mut log, ID_ELLEN, SkillType::FollowUp, false);

        let b = self.build(ID_ELLEN).clone();
        let mult = self.gd().characters[ID_ELLEN]
            .skill_params("151404", b.skill_levels.talent)
            .get(1)
            .copied()
            .unwrap_or(6.0);
        let primary = self.primary_enemy_index(true);
        let st = self.final_stats(ID_ELLEN);

        self.apply_hit(
            &mut log,
            ID_SHARKBOO,
            "鲨牙布",
            ID_ELLEN,
            primary,
            "鲨牙布追击",
            SkillType::FollowUp,
            DamageType::Normal,
            Element::Ice,
            &st,
            "艾莲攻击力",
            st.atk,
            mult,
            None,
            10.0,
            0.0,
            0.0,
            0.0,
            0.0,
            false,
            true,
            "鲨牙布追加攻击".to_string(),
        );

        // Verified from binary SharkAttack_Phase02: sp_base = 5 recovered for Ellen!
        let e_gain = self.add_energy(ID_ELLEN, 5.0, false);
        log.notes.push(format!("艾莲恢复{:.2}能量", e_gain));

        // A6 【用餐礼仪】: Sharkboo attack gives Ellen +1 咬合力
        self.ellen_gain_charge(1, &mut log, "鲨牙布·用餐礼仪");

        // 4.7.54 E2 bonus: +1 extra 咬合力 (param[0]), +40% CDMG on next 冰海潜游式 (param[1]).
        // (+5 energy recovery on Sharkboo attack was removed in 4.7.54!)
        if b.rank >= 2 {
            let p_e2 = self.gd().characters[ID_ELLEN].rank_params(2);
            self.ellen_gain_charge(p_e2.first().copied().unwrap_or(1.0) as u32, &mut log, "艾莲E2·鲨牙布");
            self.ellen.has_e2_cdmg_buff = true;
        }

        // Summon attack triggers Astra 切分音 (+1) and RobinS 气氛值 (+1; +2 extra if Ellen is 特邀嘉宾), NOT Ellen 邦布帮帮
        self.on_ally_attack_finished(&mut log, ID_ELLEN, SkillType::FollowUp, false, true, false);
        self.robins_check_hyper_thresholds(&mut log);
        self.finalize_log(log);
    }
}
