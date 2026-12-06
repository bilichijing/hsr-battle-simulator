use crate::buff::{Buff, BuffTickKind};
use crate::sim::{BattleSim, ID_ASTRA, ID_ELLEN};
use crate::stats::StatBonus;
use crate::types::{ActionChoice, ActionLog, DamageType, Element, SkillType};

impl BattleSim {
    pub fn astra_on_battle_start(&mut self) {
        // E6: start battle with 10 stacks of 切分音
        if self.build(ID_ASTRA).rank >= 6 {
            self.astra_add_music_notes(10);
        }
    }

    pub fn astra_on_technique(&mut self) {
        // 【游梦序曲】: battle start auto-triggers Skill (0 SP cost, DOES restore 30*(1+ERR) energy per binary + video!)
        let mut log = self.make_log(ID_ASTRA, "耀嘉音", "technique", "游梦序曲(自动战技)", 0.0);
        self.astra_apply_skill02_buff(&mut log, true);
        self.finalize_log(log);
    }

    fn astra_apply_skill02_buff(&mut self, log: &mut ActionLog, is_maze: bool) {
        let lv = self.build(ID_ASTRA).skill_levels.skill;
        let dur = self.gd().characters[ID_ASTRA]
            .skill_params("151502", lv)
            .get(1)
            .copied()
            .unwrap_or(3.0) as u32;

        self.buffs.upsert(Buff {
            key: "astra_skill02_host".to_string(),
            name: "虹光为你闪耀(主体)".to_string(),
            source_id: ID_ASTRA.to_string(),
            target_id: ID_ASTRA.to_string(),
            tick_kind: BuffTickKind::SourceTurnStart,
            remaining_turns: dur,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: StatBonus::default(),
            is_positive: true,
            skip_next_end_tick: false,
        });

        let gained = self.add_energy(ID_ASTRA, 30.0, false);
        self.refresh_dynamic_buffs();
        let atk_add = self
            .buffs
            .get("astra_skill02_atk", ID_ELLEN)
            .map(|b| b.bonus_per_stack.atk_convert)
            .unwrap_or(0.0);
        log.notes.push(format!(
            "{}：全队攻击力+{:.1}(持续{}回合)，回能{:.2}",
            if is_maze { "秘技自动战技" } else { "战技" },
            atk_add,
            dur,
            gained
        ));
    }

    pub fn astra_add_music_notes(&mut self, add: u32) -> u32 {
        let lv = self.build(ID_ASTRA).skill_levels.talent;
        let p = self.gd().characters[ID_ASTRA].skill_params("151504", lv);
        let dur = p.get(1).copied().unwrap_or(3.0) as u32;
        let max_s = p.get(2).copied().unwrap_or(10.0) as u32;
        self.buffs.add_stacks(
            Buff {
                key: "astra_music_note_host".to_string(),
                name: "切分音".to_string(),
                source_id: ID_ASTRA.to_string(),
                target_id: ID_ASTRA.to_string(),
                tick_kind: BuffTickKind::SourceTurnStart,
                remaining_turns: dur,
                stacks: 0,
                max_stacks: max_s,
                bonus_per_stack: StatBonus::default(),
                is_positive: true,
                skip_next_end_tick: false,
            },
            add,
        );
        self.buffs.stacks_of("astra_music_note_host", ID_ASTRA)
    }

    pub fn astra_on_ally_attack(&mut self, is_basic: bool) -> u32 {
        // Talent: +1 切分音 on ally attack; A6 【不夜巡演】: +1 extra when Basic Attack (total +2!)
        let add = if is_basic { 2 } else { 1 };
        self.astra_add_music_notes(add)
    }

    pub fn astra_refresh_dynamic_pre_atk(&mut self, all_ally_targets: &[String]) {
        let rank = self.build(ID_ASTRA).rank;
        let sl = self.build(ID_ASTRA).skill_levels.clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ASTRA];

        // 1. Ult Field Enemy Vulnerability (+32%) + E6 RES PEN (+20%)
        let field_active = self.buffs.has_key("astra_ult_field", ID_ASTRA);
        let vuln = if field_active {
            ch.skill_params("151503", sl.ultra)
                .get(2)
                .copied()
                .unwrap_or(0.32)
        } else {
            0.0
        };
        for e in &mut self.enemies {
            e.astra_ult_vuln = vuln;
        }
        if field_active && rank >= 6 {
            let pen = ch.rank_params(6).first().copied().unwrap_or(0.20);
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.res_pen = pen;
                self.buffs.upsert(Buff {
                    key: "astra_e6_res_pen".to_string(),
                    name: "耀嘉音E6·全属性抗穿".to_string(),
                    source_id: ID_ASTRA.to_string(),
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
        } else {
            self.buffs.remove_all_by_key("astra_e6_res_pen");
        }

        // 2. MusicNote 【切分音】 aura + A6 【不夜巡演】 (+40% All DMG while >= 1 切分音)
        //    4.7.55 binary (`G_MAstra_00_MusicNote_NormalAttack_DamageUp` + `G_MAstra_00_MusicNote_Rank02_CriticalDamage`):
        //    - 【切分音】 DMG bonus ALWAYS applies to Basic Attack only (`basic_dmg_bonus`), even at E2+!
        //    - E2 adds +4% CRIT DMG per 【切分音】 stack (capped at +40%) to all allies & memosprites!
        let stacks = self.buffs.stacks_of("astra_music_note_host", ID_ASTRA);
        if stacks > 0 {
            let per_stack = ch
                .skill_params("151504", sl.talent)
                .first()
                .copied()
                .unwrap_or(0.05);
            let a6_dmg = ch
                .trace_params("point08")
                .first()
                .copied()
                .unwrap_or(0.40);
            let e2_cd_bonus = if rank >= 2 {
                let r2 = ch.rank_params(2);
                let cd_per = r2.get(1).copied().unwrap_or(0.04);
                let cd_max = r2.get(2).copied().unwrap_or(0.40);
                (cd_per * (stacks as f64)).min(cd_max)
            } else {
                0.0
            };
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.basic_dmg_bonus = per_stack * (stacks as f64);
                sb.dmg_bonus = a6_dmg;
                sb.crit_dmg = e2_cd_bonus;
                self.buffs.upsert(Buff {
                    key: "astra_music_note_aura".to_string(),
                    name: if e2_cd_bonus > 0.0 {
                        format!(
                            "切分音({}层)+不夜巡演+E2({:.0}%暴伤)",
                            stacks,
                            e2_cd_bonus * 100.0
                        )
                    } else {
                        format!("切分音({}层)+不夜巡演", stacks)
                    },
                    source_id: ID_ASTRA.to_string(),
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
        } else {
            self.buffs.remove_all_by_key("astra_music_note_aura");
        }
    }

    pub fn astra_refresh_dynamic_atk_and_a2(&mut self, all_ally_targets: &[String]) {
        let rank = self.build(ID_ASTRA).rank;
        let sl_skill = self.build(ID_ASTRA).skill_levels.skill;
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ASTRA];

        // Compute Astra's NON-CONVERTIBLE ATK (excludes atk_convert per binary `_CurrentAttack - _CurrentAttackConvert`)
        let astra_non_conv_atk = self.final_stats(ID_ASTRA).atk_non_convert;

        // 1. A2 【幻想音阶】: +50% CR, stepped floor((non_conv_atk - 2000) / 200) * 20% CDMG (max 200%)
        let p_a2 = ch.trace_params("point06");
        let cr = p_a2.first().copied().unwrap_or(0.50);
        let threshold = p_a2.get(1).copied().unwrap_or(2000.0);
        let step_size = p_a2.get(2).copied().unwrap_or(200.0).max(1.0);
        let cd_per_step = p_a2.get(3).copied().unwrap_or(0.20);
        let cd_max = p_a2.get(4).copied().unwrap_or(2.00);
        let steps = ((astra_non_conv_atk - threshold).max(0.0) / step_size).floor();
        let cd_add = (steps * cd_per_step).min(cd_max);
        let mut a2_sb = StatBonus::default();
        a2_sb.crit_rate = cr;
        a2_sb.crit_dmg = cd_add;
        self.buffs.upsert(Buff {
            key: "astra_a2_fantasy".to_string(),
            name: format!("幻想音阶(+50%暴/+{}%暴伤)", (cd_add * 100.0).round() as i32),
            source_id: ID_ASTRA.to_string(),
            target_id: ID_ASTRA.to_string(),
            tick_kind: BuffTickKind::Permanent,
            remaining_turns: 0,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: a2_sb,
            is_positive: true,
            skip_next_end_tick: false,
        });

        // 2. Skill02 【虹光为你闪耀】: dynamic ATK transfer (atk_convert)
        if self.buffs.has_key("astra_skill02_host", ID_ASTRA) {
            let p_sk = ch.skill_params("151502", sl_skill);
            let mut ratio = p_sk.first().copied().unwrap_or(0.24);
            if rank >= 2 {
                ratio += ch.rank_params(2).first().copied().unwrap_or(0.12);
            }
            let flat = p_sk.get(2).copied().unwrap_or(300.0);
            let atk_add = (astra_non_conv_atk * ratio).max(0.0) + flat;
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.atk_convert = atk_add;
                self.buffs.upsert(Buff {
                    key: "astra_skill02_atk".to_string(),
                    name: format!("虹光为你闪耀(+{:.0}攻)", atk_add),
                    source_id: ID_ASTRA.to_string(),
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
        } else {
            self.buffs.remove_all_by_key("astra_skill02_atk");
        }
    }

    pub fn astra_act(&mut self, choice: ActionChoice) {
        match choice {
            ActionChoice::Basic => {
                if self.buffs.has_key("astra_skill02_host", ID_ASTRA) {
                    self.astra_cast_enhanced_basic(false);
                } else {
                    self.astra_cast_basic();
                }
            }
            ActionChoice::Skill => {
                let mut log = self.make_log(ID_ASTRA, "耀嘉音", "skill", "虹光为你闪耀", 0.0);
                self.spend_sp(1);
                self.gear_on_before_skill(ID_ASTRA, SkillType::Skill);
                self.astra_apply_skill02_buff(&mut log, false);
                self.gear_on_after_skill(ID_ASTRA, SkillType::Skill, &mut log);
                self.finalize_log(log);
            }
        }
    }

    fn astra_cast_basic(&mut self) {
        let mut log = self.make_log(ID_ASTRA, "耀嘉音", "basic", "旋足，跃动轻音", 0.0);
        self.gear_on_before_skill(ID_ASTRA, SkillType::Normal);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ASTRA, SkillType::Normal, true);

        let lv = self.build(ID_ASTRA).skill_levels.basic;
        let mult = self.gd().characters[ID_ASTRA]
            .skill_params("151501", lv)
            .first()
            .copied()
            .unwrap_or(1.0);
        let primary = self.primary_enemy_index(true);
        let st = self.final_stats(ID_ASTRA);

        self.apply_hit(
            &mut log,
            ID_ASTRA,
            "耀嘉音",
            ID_ASTRA,
            primary,
            "旋足，跃动轻音",
            SkillType::Normal,
            DamageType::Normal,
            Element::Quantum,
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
            "普攻".to_string(),
        );

        self.gain_sp(1);
        self.add_energy(ID_ASTRA, 20.0, false);
        self.on_ally_attack_finished(&mut log, ID_ASTRA, SkillType::Normal, false, false, true);
        self.gear_on_after_skill(ID_ASTRA, SkillType::Normal, &mut log);
        self.finalize_log(log);
    }

    /// 【高歌，倾落华彩】 (`is_zero_link=false`: Skill11 +1 SP; `is_zero_link=true`: Skill12 0 SP).
    /// Both trigger A4/E1 【鎏金乐章】 (+20 energy at E1, +10 at E0, scaled by ERR) + 30 base energy = 50 base energy!
    pub fn astra_cast_enhanced_basic(&mut self, is_zero_link: bool) {
        let label = if is_zero_link {
            "高歌，倾落华彩(零号连线)"
        } else {
            "高歌，倾落华彩"
        };
        let mut log = self.make_log(
            ID_ASTRA,
            "耀嘉音",
            if is_zero_link { "chain" } else { "enhanced_basic" },
            label,
            0.0,
        );

        self.gear_on_before_skill(ID_ASTRA, SkillType::EnhancedNormal);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ASTRA, SkillType::EnhancedNormal, true);

        let b = self.build(ID_ASTRA).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ASTRA];

        // A4/E1 【鎏金乐章】 energy BEFORE hits (verified from binary Skill11 & Skill03_Combo!)
        let a4_e = if b.rank >= 1 {
            ch.rank_params(1).get(1).copied().unwrap_or(20.0)
        } else {
            ch.trace_params("point07").first().copied().unwrap_or(10.0)
        };
        let mut mult = ch
            .skill_params("151508", b.skill_levels.basic)
            .first()
            .copied()
            .unwrap_or(1.6);
        if b.rank >= 4 {
            let e4_boost = ch.rank_params(4).get(1).copied().unwrap_or(0.60);
            mult *= 1.0 + e4_boost;
        }

        let st = self.final_stats(ID_ASTRA);
        for tidx in 0..self.enemies.len() {
            self.apply_hit(
                &mut log,
                ID_ASTRA,
                "耀嘉音",
                ID_ASTRA,
                tidx,
                label,
                SkillType::EnhancedNormal,
                DamageType::Normal,
                Element::Quantum,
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
                true,
                "强化普攻全体量子伤".to_string(),
            );
        }

        if !is_zero_link {
            self.gain_sp(1);
        }
        let g1 = self.add_energy(ID_ASTRA, a4_e, false);
        let g2 = self.add_energy(ID_ASTRA, 30.0, false);
        log.notes.push(format!("鎏金乐章+{:.2}，技能+{:.2}能量", g1, g2));

        self.on_ally_attack_finished(&mut log, ID_ASTRA, SkillType::EnhancedNormal, false, false, true);
        self.gear_on_after_skill(ID_ASTRA, SkillType::EnhancedNormal, &mut log);
        self.finalize_log(log);
    }

    /// 【共舞，跃动轻音】 (Skill13, 151512): triggered by Ellen Ult's 【零号连线】.
    /// 180% primary + 90% adjacent Quantum Normal Attack, 0 SP recovery, 10*(1+ERR) energy!
    pub fn astra_cast_zero_link_dance(&mut self) {
        let mut log = self.make_log(ID_ASTRA, "耀嘉音", "chain", "共舞，跃动轻音(零号连线)", 0.0);
        self.gear_on_before_skill(ID_ASTRA, SkillType::Normal);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ASTRA, SkillType::Normal, true);

        let lv = self.build(ID_ASTRA).skill_levels.basic;
        let p = self.gd().characters[ID_ASTRA].skill_params("151512", lv);
        let main_mult = p.first().copied().unwrap_or(1.8);
        let adj_mult = p.get(1).copied().unwrap_or(0.9);
        let primary = self.primary_enemy_index(true);
        let st = self.final_stats(ID_ASTRA);

        self.apply_hit(
            &mut log,
            ID_ASTRA,
            "耀嘉音",
            ID_ASTRA,
            primary,
            "共舞，跃动轻音(主目标)",
            SkillType::Normal,
            DamageType::Normal,
            Element::Quantum,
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
            "零号连线共舞主目标".to_string(),
        );
        for adj in [primary.wrapping_sub(1), primary + 1] {
            if adj < self.enemies.len() && adj != primary {
                self.apply_hit(
                    &mut log,
                    ID_ASTRA,
                    "耀嘉音",
                    ID_ASTRA,
                    adj,
                    "共舞，跃动轻音(相邻)",
                    SkillType::Normal,
                    DamageType::Normal,
                    Element::Quantum,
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
                    "零号连线共舞扩散".to_string(),
                );
            }
        }

        self.add_energy(ID_ASTRA, 10.0, false);
        self.on_ally_attack_finished(&mut log, ID_ASTRA, SkillType::Normal, false, false, true);
        self.gear_on_after_skill(ID_ASTRA, SkillType::Normal, &mut log);
        self.finalize_log(log);
    }

    pub fn astra_cast_ult(&mut self) {
        let mut log = self.make_log(ID_ASTRA, "耀嘉音", "ultra", "星夜的安可曲", 0.0);
        self.gear_on_before_skill(ID_ASTRA, SkillType::Ultra);
        self.begin_attack_tracking();
        self.on_ally_attack_start(&mut log, ID_ASTRA, SkillType::Ultra, true);

        let b = self.build(ID_ASTRA).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ASTRA];
        let p = ch.skill_params("151503", b.skill_levels.ultra);
        let mut mult = p.first().copied().unwrap_or(3.2);
        let dur = p.get(1).copied().unwrap_or(4.0) as u32;
        if b.rank >= 4 {
            let e4_ult = ch.rank_params(4).first().copied().unwrap_or(1.0);
            mult *= 1.0 + e4_ult;
        }

        // Deploy Ult Field (4 turns on Astra's turn start)
        // Verified from 4.7.55 binary `Avatar_Astra_00_Skill03_Phase02`:
        // Field (`G_MAstra_00_Skill03_SelfBuff`) is added FIRST, THEN Ult AoE damage lands
        // (so Astra's Ult itself benefits from +32% Vulnerability and E6 +20% RES PEN!).
        self.buffs.upsert(Buff {
            key: "astra_ult_field".to_string(),
            name: "星夜的安可曲(结界)".to_string(),
            source_id: ID_ASTRA.to_string(),
            target_id: ID_ASTRA.to_string(),
            tick_kind: BuffTickKind::SourceTurnStart,
            remaining_turns: dur,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: StatBonus::default(),
            is_positive: true,
            skip_next_end_tick: false,
        });
        self.refresh_dynamic_buffs();

        let st = self.final_stats(ID_ASTRA);
        for tidx in 0..self.enemies.len() {
            self.apply_hit(
                &mut log,
                ID_ASTRA,
                "耀嘉音",
                ID_ASTRA,
                tidx,
                "星夜的安可曲",
                SkillType::Ultra,
                DamageType::Normal,
                Element::Quantum,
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
                true,
                "终结技全体量子伤".to_string(),
            );
        }

        self.add_energy(ID_ASTRA, 5.0, false);

        // E6: every 4 Ults, fixed +240 energy
        if b.rank >= 6 {
            self.astra.ult_count += 1;
            let every = ch.rank_params(6).get(2).copied().unwrap_or(4.0) as u32;
            if self.astra.ult_count == 1 || (self.astra.ult_count - 1) % every.max(1) == 0 {
                let rec = ch.rank_params(6).get(1).copied().unwrap_or(240.0);
                self.add_energy(ID_ASTRA, rec, true);
            }
        }

        self.on_ally_attack_finished(&mut log, ID_ASTRA, SkillType::Ultra, false, false, true);
        // LC 23067 triggers here (+24% team advance + 4-turn +40% team CDMG)
        self.gear_on_after_skill(ID_ASTRA, SkillType::Ultra, &mut log);
        self.finalize_log(log);

        // 【零号连线】 (Astra Ult -> Astra auto 高歌 -> Ellen 利齿修剪法 -> Ellen 冰海潜游式!)
        if self.build_opt(ID_ELLEN).is_some() {
            self.astra_cast_enhanced_basic(true);
            self.ellen_trigger_from_astra_ult();
        } else {
            let bonus_e = ch
                .skill_params("151505", b.skill_levels.talent)
                .first()
                .copied()
                .unwrap_or(40.0);
            self.add_energy(ID_ASTRA, bonus_e, false);
        }
    }

    /// Triggered inside Astra's Ult Field after ANY ally casts a Basic Attack:
    /// Verified from binary `G_MAstra_00_Skill03_SelfBuff`:
    ///   1) FIRST: E1 24% True Damage of the Basic Attack's total damage to highest-HP hit target!
    ///   2) SECOND: 40% Astra ATK Quantum Additional Damage to each hit target!
    pub fn astra_on_after_ally_basic_attack(&mut self, log: &mut ActionLog) {
        if !self.buffs.has_key("astra_ult_field", ID_ASTRA) {
            return;
        }
        let targets = self.astra.current_attack_hit_targets.clone();
        if targets.is_empty() {
            return;
        }

        let b = self.build(ID_ASTRA).clone();
        let gd = self.gd_arc();
        let ch = &gd.characters[ID_ASTRA];
        let st = self.final_stats(ID_ASTRA);

        // 1. E1 True Damage FIRST (does NOT include the 40% Additional Damage!)
        if b.rank >= 1 && self.astra.current_attack_is_basic && self.astra.current_attack_basic_dmg_sum > 0.0 {
            let ratio = ch.rank_params(1).first().copied().unwrap_or(0.24);
            let true_val = self.astra.current_attack_basic_dmg_sum * ratio;
            let main_t = targets[0];
            self.apply_hit(
                log,
                ID_ASTRA,
                "耀嘉音(E1真伤)",
                ID_ASTRA,
                main_t,
                "耀嘉音E1·真实伤害",
                SkillType::Additional,
                DamageType::True,
                Element::Quantum,
                &st,
                "本次普攻总伤",
                self.astra.current_attack_basic_dmg_sum,
                ratio,
                Some(true_val),
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                format!("耀嘉音E1真实伤害({:.0}%)", ratio * 100.0),
            );
        }

        // 2. 40% ATK Quantum Additional Damage to each hit enemy
        let pursued_mult = ch
            .skill_params("151503", b.skill_levels.ultra)
            .get(3)
            .copied()
            .unwrap_or(0.40);
        for tidx in targets {
            self.apply_hit(
                log,
                ID_ASTRA,
                "耀嘉音(结界附加)",
                ID_ASTRA,
                tidx,
                "星夜的安可曲(附加伤害)",
                SkillType::Additional,
                DamageType::Normal,
                Element::Quantum,
                &st,
                "耀嘉音攻击力",
                st.atk,
                pursued_mult,
                None,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                "耀嘉音结界附加伤害".to_string(),
            );
        }
    }
}
