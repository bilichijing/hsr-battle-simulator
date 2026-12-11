use crate::buff::{Buff, BuffTickKind};
use crate::sim::{BattleSim, ID_ELLEN, ID_HUOHUO, ID_ROBINS, ID_ROBINS_SERVANT};
use crate::stats::StatBonus;
use crate::types::{ActionLog, Element, QpqMode, SkillType};

impl BattleSim {
    fn relic_effect_params(&self, set_id: &str, pieces: &str) -> Vec<f64> {
        self.gd()
            .relic_sets
            .get(set_id)
            .and_then(|rs| rs.effects.get(pieces))
            .cloned()
            .unwrap_or_default()
    }

    /// Battle-start gear effects (LC 23066 Hunt, Relic 134 4pc static Basic DMG).
    pub fn gear_on_battle_start(&mut self) {
        let cids = self.char_ids();
        for cid in &cids {
            let b = self.build(cid).clone();

            // LC 23066 (雨天请勿排班): Battle start grants 【冰饮】 (3 turns, +12% Normal/Ultra DEF ignore)
            if b.lightcone_id == "23066" {
                let p3 = b.lightcone_params.get(2).copied().unwrap_or(0.12);
                let mut sb = StatBonus::default();
                sb.def_ignore_basic = p3;
                sb.def_ignore_ultra = p3;
                self.buffs.upsert(Buff {
                    key: "lc_23066_hunt".to_string(),
                    name: "冰饮(23066)".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::TargetTurnEnd,
                    remaining_turns: 3,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }

            // LC 24000 (记一位星神的陨落): +12%..24% DMG is triggered on weakness break (gear_on_weakness_break),
            // NOT active from battle start.

            // LC 23063 (你将起身歌唱): Battle start grants 【新声】 (2 turns on wearer turn start -> All allies +20%..40% SPD)
            if b.lightcone_id == "23063" {
                let dur = b.lightcone_params.get(3).copied().unwrap_or(2.0) as u32;
                self.buffs.upsert(Buff {
                    key: "lc_23063_new_voice".to_string(),
                    name: "新声(23063·主体)".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::SourceTurnStart,
                    remaining_turns: dur,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: StatBonus::default(),
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }

            // LC 20019 (调和): Battle start -> All allies +20 flat SPD for 1 turn
            if b.lightcone_id == "20019" {
                let spd_add = b.lightcone_params.first().copied().unwrap_or(20.0);
                let dur = b.lightcone_params.get(1).copied().unwrap_or(1.0) as u32;
                for tid in &cids {
                    let mut sb = StatBonus::default();
                    sb.spd_flat = spd_add;
                    self.buffs.upsert(Buff {
                        key: "lc_20019_spd".to_string(),
                        name: "调和·开局加速".to_string(),
                        source_id: cid.clone(),
                        target_id: tid.clone(),
                        tick_kind: BuffTickKind::TargetTurnEnd,
                        remaining_turns: dur,
                        stacks: 1,
                        max_stacks: 1,
                        bonus_per_stack: sb,
                        is_positive: true,
                        skip_next_end_tick: false,
                    });
                }
            }

            // LC 20008 (嘉果): Battle start -> All allies restore 12*(1+ERR) energy (at S5)
            if b.lightcone_id == "20008" {
                let e_add = b.lightcone_params.first().copied().unwrap_or(12.0);
                for tid in &cids {
                    self.add_energy(tid, e_add, false);
                }
            }

            // Relic 101 (云无留迹的过客 4pc): Battle start +1 SP
            if b.relic_sets.get("101").copied().unwrap_or(0) >= 4 {
                self.gain_sp(1);
            }

            // Relic 108 (繁星璀璨的天才 4pc): +10% DEF Ignore (+10% extra if target has Quantum weakness)
            if b.relic_sets.get("108").copied().unwrap_or(0) >= 4 {
                let p4 = self.relic_effect_params("108", "4");
                let mut ig = p4.first().copied().unwrap_or(0.10);
                let has_quantum_weak = self.config.all_weakness
                    || self.enemies.iter().any(|e| e.is_weak_to(Element::Quantum));
                if has_quantum_weak {
                    ig += p4.get(1).copied().unwrap_or(0.10);
                }
                let mut sb = StatBonus::default();
                sb.def_ignore_all = ig;
                self.buffs.upsert(Buff {
                    key: "relic_108_4pc".to_string(),
                    name: "量子套4pc·无视防御".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }

            // Relic 130 (应天涉远的卜者 4pc): Pre-battle SPD >= 120/160 -> +10%/18% CR
            if b.relic_sets.get("130").copied().unwrap_or(0) >= 4 {
                let p4 = self.relic_effect_params("130", "4");
                let spd = b.out_of_combat_panel.spd;
                let cr = if spd >= p4.get(1).copied().unwrap_or(160.0) {
                    p4.get(3).copied().unwrap_or(0.18)
                } else if spd >= p4.first().copied().unwrap_or(120.0) {
                    p4.get(2).copied().unwrap_or(0.10)
                } else {
                    0.0
                };
                if cr > 0.0 {
                    let mut sb = StatBonus::default();
                    sb.crit_rate = cr;
                    self.buffs.upsert(Buff {
                        key: "relic_130_4pc".to_string(),
                        name: "卜者4pc·暴击率".to_string(),
                        source_id: cid.clone(),
                        target_id: cid.clone(),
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

            // Relic 328 (寰宇生研院 2pc): MaxEnergy >= 200 -> +(max_e - 200) * 0.2% DMG (max 32%)
            if b.relic_sets.get("328").copied().unwrap_or(0) >= 2 {
                let p2 = self.relic_effect_params("328", "2");
                let thresh = p2.first().copied().unwrap_or(200.0);
                let per = p2.get(1).copied().unwrap_or(0.002);
                let cap = p2.get(2).copied().unwrap_or(0.32);
                if b.max_energy >= thresh {
                    let dmg = ((b.max_energy - thresh) * per).min(cap);
                    if dmg > 0.0 {
                        let mut sb = StatBonus::default();
                        sb.dmg_bonus = dmg;
                        self.buffs.upsert(Buff {
                            key: "relic_328_dmg".to_string(),
                            name: "寰宇生研院·增伤".to_string(),
                            source_id: cid.clone(),
                            target_id: cid.clone(),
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
            }

            // Relic 134 (贪噬禁果的异端) 4pc permanent part: Basic Attack DMG +36%
            if b.relic_sets.get("134").copied().unwrap_or(0) >= 4 {
                let p4 = self.relic_effect_params("134", "4");
                let basic_dmg = p4.first().copied().unwrap_or(0.36);
                let mut sb = StatBonus::default();
                sb.basic_dmg_bonus = basic_dmg;
                self.buffs.upsert(Buff {
                    key: "relic_134_basic_dmg".to_string(),
                    name: "异端4pc·普攻增伤".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }

            // Relic 102 (快枪手 4pc): +6% SPD, +10% Basic DMG
            if b.relic_sets.get("102").copied().unwrap_or(0) >= 4 {
                let p4 = self.relic_effect_params("102", "4");
                let mut sb = StatBonus::default();
                sb.spd_pct = p4.first().copied().unwrap_or(0.06);
                sb.basic_dmg_bonus = p4.get(1).copied().unwrap_or(0.10);
                self.buffs.upsert(Buff {
                    key: "relic_102_4pc".to_string(),
                    name: "快枪手4pc".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            }

            // Relic 122 (识海迷坠的学者 4pc): Skill/Ult DMG +20%
            if b.relic_sets.get("122").copied().unwrap_or(0) >= 4 {
                let p4 = self.relic_effect_params("122", "4");
                let mut sb = StatBonus::default();
                let v = p4.first().copied().unwrap_or(0.20);
                sb.skill_dmg_bonus = v;
                sb.ultra_dmg_bonus = v;
                self.buffs.upsert(Buff {
                    key: "relic_122_4pc".to_string(),
                    name: "学者4pc".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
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
    }

    /// Battle-start action advances from gear: Relic 308 (生命的翁瓦克) >= 120 SPD -> 40% advance,
    /// LC 23063 (你将起身歌唱) -> 30%..40% advance.
    pub fn gear_on_battle_start_advances(&mut self) {
        let cids = self.char_ids();
        for cid in cids {
            let has_308 = self.build(&cid).relic_sets.get("308").copied().unwrap_or(0) >= 2;
            if has_308 {
                let p2 = self.relic_effect_params("308", "2");
                let spd_req = p2.get(1).copied().unwrap_or(120.0);
                let adv = p2.get(2).copied().unwrap_or(0.40);
                if self.final_stats(&cid).spd >= spd_req {
                    self.queue.apply_advance(&cid, adv, false);
                }
            }
            if self.build(&cid).lightcone_id == "23063" {
                let adv = self.build(&cid).lightcone_params.get(1).copied().unwrap_or(0.30);
                self.queue.apply_advance(&cid, adv, false);
            }
        }
    }

    /// Dynamic conditional gear auras recomputed on every refresh (generalized across all 4 party members).
    pub fn gear_refresh_dynamic(&mut self, all_ally_targets: &[String]) {
        let cids = self.char_ids();

        // 1. LC 23066 【好心情】 (Tide): active whenever BOTH Wave and Hunt exist on wearer
        for cid in &cids {
            if self.build(cid).lightcone_id == "23066" {
                let has_wave = self.buffs.has_key("lc_23066_wave", cid);
                let has_hunt = self.buffs.has_key("lc_23066_hunt", cid);
                if has_wave && has_hunt {
                    let p4 = self.build(cid).lightcone_params.get(3).copied().unwrap_or(0.12);
                    let mut sb = StatBonus::default();
                    sb.def_ignore_basic = p4;
                    sb.def_ignore_ultra = p4;
                    self.buffs.upsert(Buff {
                        key: "lc_23066_tide".to_string(),
                        name: "好心情(23066)".to_string(),
                        source_id: cid.clone(),
                        target_id: cid.clone(),
                        tick_kind: BuffTickKind::Permanent,
                        remaining_turns: 0,
                        stacks: 1,
                        max_stacks: 1,
                        bonus_per_stack: sb,
                        is_positive: true,
                        skip_next_end_tick: false,
                    });
                } else {
                    self.buffs.remove_key("lc_23066_tide", cid);
                }
            }
        }

        // 2. LC 23067 【你我的旋律】 (Echo): aura +40% CDMG to all allies while host buff is active
        let mut echo_active: Option<(String, f64)> = None;
        for cid in &cids {
            if self.build(cid).lightcone_id == "23067" && self.buffs.has_key("lc_23067_echo", cid) {
                let cd = self.build(cid).lightcone_params.get(2).copied().unwrap_or(0.40);
                echo_active = Some((cid.clone(), cd));
                break;
            }
        }
        if let Some((src, cd)) = echo_active {
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.crit_dmg = cd;
                self.buffs.upsert(Buff {
                    key: "lc_23067_echo_team".to_string(),
                    name: "你我的旋律(23067)".to_string(),
                    source_id: src.clone(),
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
            self.buffs.remove_all_by_key("lc_23067_echo_team");
        }

        // 2b. LC 23063 【新声】 (New Voice): aura +20%..40% SPD to all allies (incl. Servant) while host buff is active
        let mut nv_active: Option<(String, f64)> = None;
        for cid in &cids {
            if self.build(cid).lightcone_id == "23063" && self.buffs.has_key("lc_23063_new_voice", cid) {
                let spd = self.build(cid).lightcone_params.get(2).copied().unwrap_or(0.20);
                nv_active = Some((cid.clone(), spd));
                break;
            }
        }
        if let Some((src, spd)) = nv_active {
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.spd_pct = spd;
                self.buffs.upsert(Buff {
                    key: "lc_23063_new_voice_team".to_string(),
                    name: "新声(23063·全队加速)".to_string(),
                    source_id: src.clone(),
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
            self.buffs.remove_all_by_key("lc_23063_new_voice_team");
        }

        // 3. Relic 318 (奇想蕉乐园): +32% extra CDMG when wearer's summon/memosprite exists
        let p318 = self.relic_effect_params("318", "2");
        let cd318 = p318.get(1).copied().unwrap_or(0.32);
        for cid in &cids {
            let has_318 = self.build(cid).relic_sets.get("318").copied().unwrap_or(0) >= 2;
            let has_summon = (cid == ID_ELLEN && self.ellen.sharkboo_active)
                || (cid == ID_ROBINS && self.robins.servant_alive);
            if has_318 && has_summon {
                let mut sb = StatBonus::default();
                sb.crit_dmg = cd318;
                self.buffs.upsert(Buff {
                    key: "relic_318_summon_cd".to_string(),
                    name: "蕉乐园·召唤暴伤".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            } else {
                self.buffs.remove_key("relic_318_summon_cd", cid);
            }
        }

        // 4. Relic 310 (折断的龙骨): >= 30% Effect RES -> Team +10% CDMG (stackable across distinct wearers!)
        let p310 = self.relic_effect_params("310", "2");
        let req310 = p310.get(1).copied().unwrap_or(0.30);
        let cd310 = p310.get(2).copied().unwrap_or(0.10);
        for cid in &cids {
            let key = format!("relic_310_team_cd_{}", cid);
            let has_310 = self.build(cid).relic_sets.get("310").copied().unwrap_or(0) >= 2;
            if has_310 && self.build(cid).out_of_combat_panel.effect_res >= req310 {
                for tid in all_ally_targets {
                    let mut sb = StatBonus::default();
                    sb.crit_dmg = cd310;
                    self.buffs.upsert(Buff {
                        key: key.clone(),
                        name: "龙骨·全队暴伤".to_string(),
                        source_id: cid.clone(),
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
                self.buffs.remove_all_by_key(&key);
            }
        }

        // 4b. Relic 302 (不老者的仙舟): >= 120 SPD -> Team +8% ATK (stackable across wearers!)
        let p302 = self.relic_effect_params("302", "2");
        let req302 = p302.get(1).copied().unwrap_or(120.0);
        let atk302 = p302.get(2).copied().unwrap_or(0.08);
        for cid in &cids {
            let key = format!("relic_302_team_atk_{}", cid);
            let has_302 = self.build(cid).relic_sets.get("302").copied().unwrap_or(0) >= 2;
            if has_302 && self.build(cid).out_of_combat_panel.spd >= req302 {
                for tid in all_ally_targets {
                    let mut sb = StatBonus::default();
                    sb.atk_pct = atk302;
                    self.buffs.upsert(Buff {
                        key: key.clone(),
                        name: "仙舟·全队攻击".to_string(),
                        source_id: cid.clone(),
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
                self.buffs.remove_all_by_key(&key);
            }
        }

        // 4c. Relic 317 (沉陆海域露莎卡): non-slot-0 wearer grants slot-0 (Ellen) +12% ATK (stackable!)
        let p317 = self.relic_effect_params("317", "2");
        let atk317 = p317.get(1).copied().unwrap_or(0.12);
        let slot0 = cids.first().cloned().unwrap_or_else(|| ID_ELLEN.to_string());
        for cid in &cids {
            let key = format!("relic_317_slot0_atk_{}", cid);
            let has_317 = self.build(cid).relic_sets.get("317").copied().unwrap_or(0) >= 2;
            if has_317 && cid != &slot0 {
                let mut sb = StatBonus::default();
                sb.atk_pct = atk317;
                self.buffs.upsert(Buff {
                    key: key.clone(),
                    name: "露莎卡·一号位攻击".to_string(),
                    source_id: cid.clone(),
                    target_id: slot0.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            } else {
                self.buffs.remove_all_by_key(&key);
            }
        }

        // 4d. Relic 309 (繁星竞技场): >= 70% CR -> Basic/Skill DMG +20%
        let p309 = self.relic_effect_params("309", "2");
        let req309 = p309.get(1).copied().unwrap_or(0.70);
        let dmg309 = p309.get(2).copied().unwrap_or(0.20);
        for cid in &cids {
            let has_309 = self.build(cid).relic_sets.get("309").copied().unwrap_or(0) >= 2;
            if has_309 && self.build(cid).out_of_combat_panel.crit_rate >= req309 {
                let mut sb = StatBonus::default();
                sb.basic_dmg_bonus = dmg309;
                sb.skill_dmg_bonus = dmg309;
                self.buffs.upsert(Buff {
                    key: "relic_309_dmg".to_string(),
                    name: "繁星竞技场·普攻/战技增伤".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            } else {
                self.buffs.remove_key("relic_309_dmg", cid);
            }
        }

        // 4e. Relic 319 (谧宁拾骨地): >= 5000 HP -> wearer & memosprite +28% CDMG
        let p319 = self.relic_effect_params("319", "2");
        let req319 = p319.get(1).copied().unwrap_or(5000.0);
        let cd319 = p319.get(2).copied().unwrap_or(0.28);
        for cid in &cids {
            let has_319 = self.build(cid).relic_sets.get("319").copied().unwrap_or(0) >= 2;
            if has_319 && self.build(cid).out_of_combat_panel.hp >= req319 {
                let mut targets = vec![cid.clone()];
                if cid == ID_ROBINS && self.robins.servant_alive {
                    targets.push(ID_ROBINS_SERVANT.to_string());
                }
                for tid in targets {
                    let mut sb = StatBonus::default();
                    sb.crit_dmg = cd319;
                    self.buffs.upsert(Buff {
                        key: "relic_319_cd".to_string(),
                        name: "拾骨地·暴伤".to_string(),
                        source_id: cid.clone(),
                        target_id: tid,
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
        }

        // 5. Relic 323 (永恒之地翁法罗斯) on RobinS: while Servant on field -> Team +8% SPD (non-stackable)
        if self.build(ID_ROBINS).relic_sets.get("323").copied().unwrap_or(0) >= 2 {
            if self.robins.servant_alive {
                let p2 = self.relic_effect_params("323", "2");
                let spd = p2.get(1).copied().unwrap_or(0.08);
                for tid in all_ally_targets {
                    let mut sb = StatBonus::default();
                    sb.spd_pct = spd;
                    self.buffs.upsert(Buff {
                        key: "relic_323_team_spd".to_string(),
                        name: "翁法罗斯·全队加速".to_string(),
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
            } else {
                self.buffs.remove_all_by_key("relic_323_team_spd");
            }
        } else {
            self.buffs.remove_all_by_key("relic_323_team_spd");
        }

        // 6. Relic 125 (烈阳惊雷的女武神 4pc): while 【甘霖】 active -> +15% Team CDMG (non-stackable)
        let rain_holder = cids
            .iter()
            .find(|cid| {
                self.build(cid).relic_sets.get("125").copied().unwrap_or(0) >= 4
                    && self.buffs.has_key("relic_125_rain", cid)
            })
            .cloned();
        if let Some(holder) = rain_holder {
            let p4 = self.relic_effect_params("125", "4");
            let cd = p4.get(1).copied().unwrap_or(0.15);
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.crit_dmg = cd;
                self.buffs.upsert(Buff {
                    key: "relic_125_team_cd".to_string(),
                    name: "女武神4pc·甘霖暴伤".to_string(),
                    source_id: holder.clone(),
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
            self.buffs.remove_all_by_key("relic_125_team_cd");
        }

        // 7. Relic 127 (再创天地的救世主 4pc): aura active while host flag exists on RobinS
        if self.build(ID_ROBINS).relic_sets.get("127").copied().unwrap_or(0) >= 4
            && self.buffs.has_key("relic_127_active", ID_ROBINS)
        {
            let p4 = self.relic_effect_params("127", "4");
            let hp_up = p4.first().copied().unwrap_or(0.24);
            let dmg_up = p4.get(1).copied().unwrap_or(0.15);
            for tid in [ID_ROBINS, ID_ROBINS_SERVANT] {
                if tid == ID_ROBINS || self.robins.servant_alive {
                    let mut sb = StatBonus::default();
                    sb.hp_pct = hp_up;
                    self.buffs.upsert(Buff {
                        key: "relic_127_hp".to_string(),
                        name: "救世主4pc·生命上限".to_string(),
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
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.dmg_bonus = dmg_up;
                self.buffs.upsert(Buff {
                    key: "relic_127_team_dmg".to_string(),
                    name: "救世主4pc·全队增伤".to_string(),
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
        } else {
            self.buffs.remove_all_by_key("relic_127_hp");
            self.buffs.remove_all_by_key("relic_127_team_dmg");
        }

        // 8. LC 20005 (齐颂): Permanent Team +12% ATK (non-stackable)
        if let Some(src) = cids.iter().find(|c| self.build(c).lightcone_id == "20005").cloned() {
            let atk = self.build(&src).lightcone_params.first().copied().unwrap_or(0.12);
            for tid in all_ally_targets {
                let mut sb = StatBonus::default();
                sb.atk_pct = atk;
                self.buffs.upsert(Buff {
                    key: "lc_20005_team_atk".to_string(),
                    name: "齐颂·全队攻击".to_string(),
                    source_id: src.clone(),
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
            self.buffs.remove_all_by_key("lc_20005_team_atk");
        }

        // 9. LC 21055 (直到明天的明天): While ally HP% >= 50% -> that ally gains +12%..20% DMG
        if let Some(src) = cids.iter().find(|c| self.build(c).lightcone_id == "21055").cloned() {
            let thresh = self.build(&src).lightcone_params.get(1).copied().unwrap_or(0.50);
            let dmg = self.build(&src).lightcone_params.get(2).copied().unwrap_or(0.20);
            for tid in all_ally_targets {
                if self.ally_hp_ratio(tid) >= thresh - 1e-9 {
                    let mut sb = StatBonus::default();
                    sb.dmg_bonus = dmg;
                    self.buffs.upsert(Buff {
                        key: "lc_21055_team_dmg".to_string(),
                        name: "直到明天的明天·全队增伤".to_string(),
                        source_id: src.clone(),
                        target_id: tid.clone(),
                        tick_kind: BuffTickKind::Permanent,
                        remaining_turns: 0,
                        stacks: 1,
                        max_stacks: 1,
                        bonus_per_stack: sb,
                        is_positive: true,
                        skip_next_end_tick: false,
                    });
                } else {
                    self.buffs.remove_key("lc_21055_team_dmg", tid);
                }
            }
        } else {
            self.buffs.remove_all_by_key("lc_21055_team_dmg");
        }

        // 10. Memory Lightcones on RobinS: 21057 (花儿不会忘记), 21052 (多流汗少流泪), 20022 (溯忆)
        let rb_lc = self.build(ID_ROBINS).lightcone_id.clone();
        if rb_lc == "21057" && self.robins.servant_alive {
            let cd = self.build(ID_ROBINS).lightcone_params.get(1).copied().unwrap_or(0.48);
            let mut sb = StatBonus::default();
            sb.crit_dmg = cd;
            self.buffs.upsert(Buff {
                key: "lc_21057_servant_cd".to_string(),
                name: "花儿不会忘记·忆灵暴伤".to_string(),
                source_id: ID_ROBINS.to_string(),
                target_id: ID_ROBINS_SERVANT.to_string(),
                tick_kind: BuffTickKind::Permanent,
                remaining_turns: 0,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: false,
            });
        } else {
            self.buffs.remove_all_by_key("lc_21057_servant_cd");
        }

        if rb_lc == "21052" && self.robins.servant_alive {
            let dmg = self.build(ID_ROBINS).lightcone_params.get(1).copied().unwrap_or(0.36);
            for tid in [ID_ROBINS, ID_ROBINS_SERVANT] {
                let mut sb = StatBonus::default();
                sb.dmg_bonus = dmg;
                self.buffs.upsert(Buff {
                    key: "lc_21052_dmg".to_string(),
                    name: "多流汗少流泪·增伤".to_string(),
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
            self.buffs.remove_all_by_key("lc_21052_dmg");
        }

        if rb_lc == "20022" && self.robins.servant_alive && self.lc_20022_stacks > 0 {
            let per = self.build(ID_ROBINS).lightcone_params.first().copied().unwrap_or(0.12);
            let dmg = per * (self.lc_20022_stacks as f64);
            for tid in [ID_ROBINS, ID_ROBINS_SERVANT] {
                let mut sb = StatBonus::default();
                sb.dmg_bonus = dmg;
                self.buffs.upsert(Buff {
                    key: "lc_20022_dmg".to_string(),
                    name: format!("溯忆({}层)", self.lc_20022_stacks),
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
            self.buffs.remove_all_by_key("lc_20022_dmg");
        }

        // 11. Relic 301 (太空封印站): >= 120 SPD -> extra +12% ATK
        let p301 = self.relic_effect_params("301", "2");
        let req301 = p301.get(1).copied().unwrap_or(120.0);
        let atk301 = p301.get(2).copied().unwrap_or(0.12);
        for cid in &cids {
            if self.build(cid).relic_sets.get("301").copied().unwrap_or(0) >= 2
                && self.final_stats(cid).spd >= req301
            {
                let mut sb = StatBonus::default();
                sb.atk_pct = atk301;
                self.buffs.upsert(Buff {
                    key: "relic_301_atk".to_string(),
                    name: "太空封印站·额外攻击".to_string(),
                    source_id: cid.clone(),
                    target_id: cid.clone(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            } else {
                self.buffs.remove_key("relic_301_atk", cid);
            }
        }

        // 12. Relic 311 (苍穹战线格拉默): >= 135/160 SPD -> +12%/18% DMG
        let p311 = self.relic_effect_params("311", "2");
        let req311_1 = p311.get(1).copied().unwrap_or(135.0);
        let req311_2 = p311.get(2).copied().unwrap_or(160.0);
        let dmg311_1 = p311.get(3).copied().unwrap_or(0.12);
        let dmg311_2 = p311.get(4).copied().unwrap_or(0.18);
        for cid in &cids {
            if self.build(cid).relic_sets.get("311").copied().unwrap_or(0) >= 2 {
                let spd = self.final_stats(cid).spd;
                let dmg = if spd >= req311_2 {
                    dmg311_2
                } else if spd >= req311_1 {
                    dmg311_1
                } else {
                    0.0
                };
                if dmg > 0.0 {
                    let mut sb = StatBonus::default();
                    sb.dmg_bonus = dmg;
                    self.buffs.upsert(Buff {
                        key: "relic_311_dmg".to_string(),
                        name: "格拉默·增伤".to_string(),
                        source_id: cid.clone(),
                        target_id: cid.clone(),
                        tick_kind: BuffTickKind::Permanent,
                        remaining_turns: 0,
                        stacks: 1,
                        max_stacks: 1,
                        bonus_per_stack: sb,
                        is_positive: true,
                        skip_next_end_tick: false,
                    });
                    continue;
                }
            }
            self.buffs.remove_key("relic_311_dmg", cid);
        }

        // 13. Relic 312 (梦想之地匹诺康尼): Other allies sharing wearer's element gain +10% DMG
        let p312 = self.relic_effect_params("312", "2");
        let dmg312 = p312.get(1).copied().unwrap_or(0.10);
        for cid in &cids {
            let key = format!("relic_312_elem_dmg_{}", cid);
            if self.build(cid).relic_sets.get("312").copied().unwrap_or(0) >= 2 {
                let my_elem = self.build(cid).element;
                for tid in all_ally_targets {
                    if tid == cid {
                        continue;
                    }
                    let t_elem = if tid == ID_ROBINS_SERVANT {
                        self.build(ID_ROBINS).element
                    } else {
                        self.build(tid).element
                    };
                    if t_elem == my_elem {
                        let mut sb = StatBonus::default();
                        sb.dmg_bonus = dmg312;
                        self.buffs.upsert(Buff {
                            key: key.clone(),
                            name: "匹诺康尼·同属性增伤".to_string(),
                            source_id: cid.clone(),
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
            } else {
                self.buffs.remove_all_by_key(&key);
            }
        }
    }

    /// Pre-attack gear trigger (`OnAttack`, fires BEFORE hit damage lands).
    pub fn gear_on_attack_start(
        &mut self,
        attacker_id: &str,
        skill_type: SkillType,
        log: &mut ActionLog,
    ) {
        if skill_type == SkillType::FollowUp {
            // Sharkboo is a Summon; Ellen's own LC OnAttack does not trigger on summon attacks
            return;
        }
        let Some(b) = self.build_opt(attacker_id).cloned() else {
            return;
        };
        // LC 24000 (记一位星神的陨落): OnAttack -> +8%..16% ATK, up to 4 stacks, permanent for battle
        if b.lightcone_id == "24000" {
            let atk_per = b.lightcone_params.first().copied().unwrap_or(0.16);
            let max_st = b.lightcone_params.get(1).copied().unwrap_or(4.0).round() as u32;
            let prev = self.buffs.stacks_of("lc_24000_atk", attacker_id);
            if prev < max_st {
                let next = prev + 1;
                let mut sb = StatBonus::default();
                sb.atk_pct = atk_per;
                self.buffs.upsert(Buff {
                    key: "lc_24000_atk".to_string(),
                    name: "扑火·加攻(24000)".to_string(),
                    source_id: attacker_id.to_string(),
                    target_id: attacker_id.to_string(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 99,
                    stacks: next,
                    max_stacks: max_st,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
                log.notes.push(format!(
                    "记一位星神的陨落：攻击+{:.0}%({}/{}层)",
                    atk_per * next as f64 * 100.0,
                    next,
                    max_st
                ));
            }
        }
    }

    /// Triggered AFTER an ally breaks an enemy's weakness (`OnWeaknessBreak`, e.g., `Ability24000` `05 d4 01`).
    /// Includes BattleEvent summons (e.g. 鲨牙布) whose break is attributed to the summoner (`attributed_char_id`).
    pub fn gear_on_weakness_break(&mut self, breaker_id: &str, log: &mut ActionLog) {
        let Some(b) = self.build_opt(breaker_id).cloned() else {
            return;
        };
        if b.lightcone_id == "24000" {
            let dmg_up = b.lightcone_params.get(2).copied().unwrap_or(0.24);
            let dur = b.lightcone_params.get(3).copied().unwrap_or(2.0).round() as u32;
            let skip_end = self.pending_turn_end_owner.as_deref() == Some(breaker_id);
            let mut sb = StatBonus::default();
            sb.dmg_bonus = dmg_up;
            self.buffs.upsert(Buff {
                key: "lc_24000_break_dmg".to_string(),
                name: "扑火·击破增伤(24000)".to_string(),
                source_id: breaker_id.to_string(),
                target_id: breaker_id.to_string(),
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: dur.max(1),
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: skip_end,
            });
            log.notes.push(format!(
                "记一位星神的陨落：击破弱点增伤+{:.0}%（{}回合）",
                dmg_up * 100.0,
                dur.max(1)
            ));
        }
    }

    /// Triggered BEFORE skill damage lands (`OnBeforeUseSkill`, verified from 4.7.53 binary!).
    pub fn gear_on_before_skill(&mut self, cid: &str, skill_type: SkillType) {
        // Matches RobinS E2 `07 be 01` (`OnBeforeUseSkill` -> `MAvatar_RobinS_00_Rank02_SkillUsingFlag`)
        self.robins.currently_using_skill = Some(cid.to_string());
        let b = self.build(cid).clone();

        // LC 23066 (雨天请勿排班): Normal -> 【零食】(+20% ATK, 2T); Ultra -> 【冰饮】(+12% Normal/Ult DEF ignore, 3T)
        if b.lightcone_id == "23066" {
            if skill_type.is_basic_attack() {
                let atk_pct = b.lightcone_params.get(1).copied().unwrap_or(0.20);
                let mut sb = StatBonus::default();
                sb.atk_pct = atk_pct;
                self.buffs.upsert(Buff {
                    key: "lc_23066_wave".to_string(),
                    name: "零食(23066)".to_string(),
                    source_id: cid.to_string(),
                    target_id: cid.to_string(),
                    tick_kind: BuffTickKind::TargetTurnEnd,
                    remaining_turns: 2,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            } else if skill_type == SkillType::Ultra {
                let def_ig = b.lightcone_params.get(2).copied().unwrap_or(0.12);
                let mut sb = StatBonus::default();
                sb.def_ignore_basic = def_ig;
                sb.def_ignore_ultra = def_ig;
                let skip_end = self.active_turn_owner.as_deref() == Some(cid);
                self.buffs.upsert(Buff {
                    key: "lc_23066_hunt".to_string(),
                    name: "冰饮(23066)".to_string(),
                    source_id: cid.to_string(),
                    target_id: cid.to_string(),
                    tick_kind: BuffTickKind::TargetTurnEnd,
                    remaining_turns: 3,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: skip_end,
                });
            }
        }

        // Relic 134 (贪噬禁果的异端 4pc): OnBeforeUseSkill(Normal) -> +20% ATK for 2 turns
        if b.relic_sets.get("134").copied().unwrap_or(0) >= 4 && skill_type.is_basic_attack() {
            let p4 = self.relic_effect_params("134", "4");
            let atk_pct = p4.get(1).copied().unwrap_or(0.20);
            let dur = p4.get(2).copied().unwrap_or(2.0) as u32;
            let mut sb = StatBonus::default();
            sb.atk_pct = atk_pct;
            self.buffs.upsert(Buff {
                key: "relic_134_atk".to_string(),
                name: "异端4pc·攻击提高".to_string(),
                source_id: cid.to_string(),
                target_id: cid.to_string(),
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: dur,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: false,
            });
        }

        self.refresh_dynamic_buffs();
    }

    /// Triggered AFTER skill finishes (`OnAfterUseSkill`, verified from 4.7.53 binary!).
    pub fn gear_on_after_skill(&mut self, cid: &str, skill_type: SkillType, log: &mut ActionLog) {
        let b = self.build(cid).clone();

        // LC 23067 (闪亮如她): After Ult -> AllLightTeam +24% Advance, +40% Team CDMG (4 turns on Astra turn start)
        if b.lightcone_id == "23067" && skill_type == SkillType::Ultra {
            let adv = b.lightcone_params.get(1).copied().unwrap_or(0.24);
            let dur = b.lightcone_params.get(3).copied().unwrap_or(4.0) as u32;
            let mut targets = self.char_ids();
            if self.robins.servant_alive && self.robins.in_fever {
                targets.push(ID_ROBINS_SERVANT.to_string());
            }
            let mut team_adv = false;
            for tid in &targets {
                if self.apply_action_advance(cid, tid, adv) && tid != cid {
                    team_adv = true;
                }
            }
            self.buffs.upsert(Buff {
                key: "lc_23067_echo".to_string(),
                name: "你我的旋律(23067·主体)".to_string(),
                source_id: cid.to_string(),
                target_id: cid.to_string(),
                tick_kind: BuffTickKind::SourceTurnStart,
                remaining_turns: dur,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: StatBonus::default(),
                is_positive: true,
                skip_next_end_tick: false,
            });
            if team_adv {
                log.notes.push(format!(
                    "闪亮如她：全队拉条{:.0}%，全队暴伤+{:.0}%",
                    adv * 100.0,
                    b.lightcone_params.get(2).copied().unwrap_or(0.40) * 100.0
                ));
            } else {
                log.notes.push(format!(
                    "闪亮如她：受【特邀嘉宾】限制仅自身拉条{:.0}%，全队暴伤+{:.0}%",
                    adv * 100.0,
                    b.lightcone_params.get(2).copied().unwrap_or(0.40) * 100.0
                ));
            }
        }

        // LC 23063 (你将起身歌唱): After Ult -> Recover 1 SP
        if b.lightcone_id == "23063" && skill_type == SkillType::Ultra {
            self.gain_sp(1);
            log.notes.push("你将起身歌唱：施放终结技后恢复1点战技点".to_string());
        }

        // LC 21018 (舞！舞！舞！): After Ult -> AllLightTeam Action Advance (16%..24%)
        if b.lightcone_id == "21018" && skill_type == SkillType::Ultra {
            let adv = b.lightcone_params.first().copied().unwrap_or(0.24);
            let mut targets = self.char_ids();
            if self.robins.servant_alive && self.robins.in_fever {
                targets.push(ID_ROBINS_SERVANT.to_string());
            }
            let mut team_adv = false;
            for tid in &targets {
                if self.apply_action_advance(cid, tid, adv) && tid != cid {
                    team_adv = true;
                }
            }
            if team_adv {
                log.notes.push(format!("舞！舞！舞！：我方全体行动提前{:.0}%", adv * 100.0));
            } else {
                log.notes.push(format!(
                    "舞！舞！舞！：受【特邀嘉宾】限制，仅自身行动提前{:.0}%（队友/晴空乐手未拉条）",
                    adv * 100.0
                ));
            }
        }

        // LC 21007 (同一种心情): On Skill cast -> All party members restore 2..4*(1+ERR) energy
        if b.lightcone_id == "21007" && skill_type == SkillType::Skill {
            let e_base = b.lightcone_params.get(1).copied().unwrap_or(4.0);
            let mut gained_parts = Vec::new();
            for tid in self.char_ids() {
                let g = self.add_energy(&tid, e_base, false);
                gained_parts.push(format!("{}+{:.2}", self.build(&tid).name, g));
            }
            log.notes.push(format!(
                "同一种心情：全队回能（{}）",
                gained_parts.join(" / ")
            ));
        }

        // LC 20015 (蕃息): After Basic Attack -> self +20% next action advance (turn-ending self-advance)
        if b.lightcone_id == "20015" && skill_type.is_basic_attack() {
            let adv = b.lightcone_params.first().copied().unwrap_or(0.20);
            self.apply_turn_end_self_advance(cid, adv);
            log.notes.push(format!("蕃息：普攻后行动提前{:.0}%", adv * 100.0));
        }

        // LC 21036 (美梦小镇大冒险): After Basic/Skill/Ult -> Team +20% DMG for that latest skill type
        if b.lightcone_id == "21036"
            && (skill_type.is_basic_attack() || skill_type == SkillType::Skill || skill_type == SkillType::Ultra)
        {
            let dmg = b.lightcone_params.first().copied().unwrap_or(0.20);
            let mut targets = self.char_ids();
            if self.robins.servant_alive {
                targets.push(ID_ROBINS_SERVANT.to_string());
            }
            for tid in targets {
                let mut sb = StatBonus::default();
                let label;
                if skill_type.is_basic_attack() {
                    sb.basic_dmg_bonus = dmg;
                    label = "童心·普攻增伤";
                } else if skill_type == SkillType::Skill {
                    sb.skill_dmg_bonus = dmg;
                    label = "童心·战技增伤";
                } else {
                    sb.ultra_dmg_bonus = dmg;
                    label = "童心·终结技增伤";
                }
                self.buffs.upsert(Buff {
                    key: "lc_21036_dreamville".to_string(),
                    name: label.to_string(),
                    source_id: cid.to_string(),
                    target_id: tid,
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

        // LC 22002 (为了明日的旅途): After Ult -> wearer +30% DMG for 1 turn
        if b.lightcone_id == "22002" && skill_type == SkillType::Ultra {
            let dmg = b.lightcone_params.get(1).copied().unwrap_or(0.30);
            let dur = b.lightcone_params.get(2).copied().unwrap_or(1.0) as u32;
            let mut sb = StatBonus::default();
            sb.dmg_bonus = dmg;
            let skip_end = self.active_turn_owner.as_deref() == Some(cid);
            self.buffs.upsert(Buff {
                key: "lc_22002_dmg".to_string(),
                name: "为了明日的旅途·增伤".to_string(),
                source_id: cid.to_string(),
                target_id: cid.to_string(),
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: dur,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: skip_end,
            });
        }

        // LC 22005 (永远的迷境饭): After Skill -> wearer +16% ATK (max 3 stacks)
        if b.lightcone_id == "22005" && skill_type == SkillType::Skill {
            let atk = b.lightcone_params.get(1).copied().unwrap_or(0.16);
            let max_s = b.lightcone_params.get(2).copied().unwrap_or(3.0) as u32;
            let mut sb = StatBonus::default();
            sb.atk_pct = atk;
            self.buffs.add_stacks(
                Buff {
                    key: "lc_22005_atk".to_string(),
                    name: "永远的迷境饭·攻击".to_string(),
                    source_id: cid.to_string(),
                    target_id: cid.to_string(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 0,
                    max_stacks: max_s,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: false,
                },
                1,
            );
        }

        // Relic 104 (密林卧雪的猎人 4pc): After Ult -> wearer +25% CDMG for 2 turns
        if b.relic_sets.get("104").copied().unwrap_or(0) >= 4 && skill_type == SkillType::Ultra {
            let p4 = self.relic_effect_params("104", "4");
            let cd = p4.first().copied().unwrap_or(0.25);
            let dur = p4.get(1).copied().unwrap_or(2.0) as u32;
            let mut sb = StatBonus::default();
            sb.crit_dmg = cd;
            let skip_end = self.active_turn_owner.as_deref() == Some(cid);
            self.buffs.upsert(Buff {
                key: "relic_104_cd".to_string(),
                name: "冰套4pc·暴伤".to_string(),
                source_id: cid.to_string(),
                target_id: cid.to_string(),
                tick_kind: BuffTickKind::TargetTurnEnd,
                remaining_turns: dur,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: sb,
                is_positive: true,
                skip_next_end_tick: skip_end,
            });
        }

        // LC 24005 (记忆永不落幕): After Skill -> AllLightTeam +16% DMG for 3 turns
        if b.lightcone_id == "24005" && skill_type == SkillType::Skill {
            let dmg = b.lightcone_params.get(1).copied().unwrap_or(0.16);
            let dur = b.lightcone_params.get(2).copied().unwrap_or(3.0) as u32;
            let mut targets = self.char_ids();
            if self.robins.servant_alive {
                targets.push(ID_ROBINS_SERVANT.to_string());
            }
            for tid in targets {
                let mut sb = StatBonus::default();
                sb.dmg_bonus = dmg;
                let skip_end = self.active_turn_owner.as_deref() == Some(tid.as_str());
                self.buffs.upsert(Buff {
                    key: "lc_24005_dmg".to_string(),
                    name: "记忆永不落幕·增伤".to_string(),
                    source_id: cid.to_string(),
                    target_id: tid,
                    tick_kind: BuffTickKind::TargetTurnEnd,
                    remaining_turns: dur,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: skip_end,
                });
            }
        }

        // Relic 110 (晨昏交界的翔鹰 4pc): After Ult -> self action advance 25%
        if b.relic_sets.get("110").copied().unwrap_or(0) >= 4 && skill_type == SkillType::Ultra {
            let p4 = self.relic_effect_params("110", "4");
            let adv = p4.first().copied().unwrap_or(0.25);
            self.apply_action_advance(cid, cid, adv);
            log.notes.push(format!("翔鹰4pc：自身行动提前{:.0}%", adv * 100.0));
        }

        // Relic 114 (骇域漫游的信使 4pc): After Ult on ally -> team +12% SPD for 1 turn
        if b.relic_sets.get("114").copied().unwrap_or(0) >= 4
            && skill_type == SkillType::Ultra
            && (cid == ID_HUOHUO || cid == ID_ROBINS)
        {
            let p4 = self.relic_effect_params("114", "4");
            let spd = p4.first().copied().unwrap_or(0.12);
            let dur = p4.get(1).copied().unwrap_or(1.0) as u32;
            let mut targets = self.char_ids();
            if self.robins.servant_alive {
                targets.push(ID_ROBINS_SERVANT.to_string());
            }
            for tid in targets {
                let mut sb = StatBonus::default();
                sb.spd_pct = spd;
                let skip_end = self.active_turn_owner.as_deref() == Some(tid.as_str());
                self.buffs.upsert(Buff {
                    key: "relic_114_spd".to_string(),
                    name: "信使4pc·全队加速".to_string(),
                    source_id: cid.to_string(),
                    target_id: tid,
                    tick_kind: BuffTickKind::TargetTurnEnd,
                    remaining_turns: dur,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: skip_end,
                });
            }
        }

        // Relic 127 (再创天地的救世主 4pc): After Basic/Skill, if Memosprite on field -> activate until next Basic/Skill
        if b.relic_sets.get("127").copied().unwrap_or(0) >= 4
            && (skill_type.is_basic_attack() || skill_type == SkillType::Skill)
        {
            if cid == ID_ROBINS && self.robins.servant_alive {
                self.buffs.upsert(Buff {
                    key: "relic_127_active".to_string(),
                    name: "救世主4pc(生效中)".to_string(),
                    source_id: cid.to_string(),
                    target_id: cid.to_string(),
                    tick_kind: BuffTickKind::Permanent,
                    remaining_turns: 0,
                    stacks: 1,
                    max_stacks: 1,
                    bonus_per_stack: StatBonus::default(),
                    is_positive: true,
                    skip_next_end_tick: false,
                });
            } else {
                self.buffs.remove_key("relic_127_active", cid);
            }
        }

        // Matches RobinS E2 `05 c2 01` (`OnAfterUseSkill` removes `MAvatar_RobinS_00_Rank02_SkillUsingFlag`)
        if self.robins.currently_using_skill.as_deref() == Some(cid) {
            self.robins.currently_using_skill = None;
        }
        self.refresh_dynamic_buffs();
        // Official HSR InsertAbility timing (`Servant_RobinSServant_00_Skill02_2_InsertAbility_Phase01`
        // -> `Avatar_RobinS_00_Fever_Phase01`): executes AFTER `OnAfterUseSkill` (e.g., DDD 21018 / 23067 /
        // Eagle 110 / Relic 127) finishes! Thus a DDD Ult that pushes hyper_value >= 12 does NOT advance
        // the newly-unhidden 晴空乐手 (real-game verified: 40.36 + 26.99 = 67.35 AV, NOT 60.87 AV!).
        self.robins_check_hyper_thresholds(log);
    }

    /// Post-attack LC triggers: LC 20012 (轮契), LC 21004 (记忆中的模样), LC 21048 (梦的蒙太奇).
    pub fn gear_on_after_attack(&mut self, cid: &str, _skill_type: SkillType, log: &mut ActionLog) {
        let b = match self.build_opt(cid) {
            Some(x) => x.clone(),
            None => return,
        };
        if b.lightcone_id == "20012" || b.lightcone_id == "21004" {
            let used = self.lc_attack_energy_used_this_turn.get(cid).copied().unwrap_or(0);
            if used < 1 {
                self.lc_attack_energy_used_this_turn.insert(cid.to_string(), used + 1);
                let e_base = if b.lightcone_id == "20012" {
                    b.lightcone_params.first().copied().unwrap_or(8.0)
                } else {
                    b.lightcone_params.get(1).copied().unwrap_or(8.0)
                };
                let g = self.add_energy(cid, e_base, false);
                log.notes.push(format!("{}：攻击回能+{:.2}", b.lightcone_name, g));
            }
        } else if b.lightcone_id == "21048" {
            let max_per_turn = b.lightcone_params.get(2).copied().unwrap_or(2.0) as u32;
            let used = self.lc_attack_energy_used_this_turn.get(cid).copied().unwrap_or(0);
            if used < max_per_turn && self.enemies.iter().any(|e| e.is_broken) {
                self.lc_attack_energy_used_this_turn.insert(cid.to_string(), used + 1);
                let e_base = b.lightcone_params.get(1).copied().unwrap_or(5.0);
                let g = self.add_energy(cid, e_base, false);
                log.notes.push(format!("梦的蒙太奇：击破回能+{:.2}", g));
            }
        }
    }

    /// Triggered when `cid` summons their Memosprite for the first time (LC 20021 焚影).
    pub fn gear_on_summon_memosprite(&mut self, cid: &str, log: &mut ActionLog) {
        let b = self.build(cid).clone();
        if b.lightcone_id == "20021" && !self.lc_20021_used {
            self.lc_20021_used = true;
            let sp_add = b.lightcone_params.first().copied().unwrap_or(1.0) as i32;
            let e_add = b.lightcone_params.get(1).copied().unwrap_or(20.0);
            self.gain_sp(sp_add);
            let g = self.add_energy(cid, e_add, false);
            log.notes.push(format!("焚影：首次召唤+{sp_add}战技点，+{g:.2}能量"));
        }
    }

    /// Triggered at Servant turn start (LC 20022 溯忆).
    pub fn gear_on_servant_turn_start(&mut self) {
        let b = self.build(ID_ROBINS);
        if b.lightcone_id == "20022" {
            let max_s = b.lightcone_params.get(1).copied().unwrap_or(4.0) as u32;
            self.lc_20022_stacks = (self.lc_20022_stacks + 1).min(max_s);
        }
    }

    /// Triggered when `cid` casts a single-target Skill/Ult on `target_id` (Relic 121 司铎 4pc).
    pub fn gear_on_single_target_ally_skill(&mut self, cid: &str, target_id: &str, log: &mut ActionLog) {
        let b = self.build(cid).clone();
        if b.relic_sets.get("121").copied().unwrap_or(0) >= 4 {
            let p4 = self.relic_effect_params("121", "4");
            let cd = p4.first().copied().unwrap_or(0.18);
            let dur = p4.get(1).copied().unwrap_or(2.0) as u32;
            let max_s = p4.get(2).copied().unwrap_or(2.0) as u32;
            let mut sb = StatBonus::default();
            sb.crit_dmg = cd;
            let skip_end = self.active_turn_owner.as_deref() == Some(target_id);
            self.buffs.add_stacks(
                Buff {
                    key: format!("relic_121_cd_{}", cid),
                    name: "司铎4pc·单体暴伤".to_string(),
                    source_id: cid.to_string(),
                    target_id: target_id.to_string(),
                    tick_kind: BuffTickKind::TargetTurnEnd,
                    remaining_turns: dur,
                    stacks: 0,
                    max_stacks: max_s,
                    bonus_per_stack: sb,
                    is_positive: true,
                    skip_next_end_tick: skip_end,
                },
                1,
            );
            let stacks = self.buffs.stacks_of(&format!("relic_121_cd_{}", cid), target_id);
            log.notes.push(format!(
                "司铎4pc：{} 暴伤+{:.0}%({}层)",
                self.build(target_id).name,
                cd * (stacks as f64) * 100.0,
                stacks
            ));
        }
    }

    /// Relic 125 (烈阳惊雷的女武神 4pc): When Huohuo heals another ally, gain 【甘霖】 (1/turn, 2 turns).
    pub fn gear_on_huohuo_heal_ally(&mut self, log: &mut ActionLog) {
        if self.build(ID_HUOHUO).relic_sets.get("125").copied().unwrap_or(0) < 4 {
            return;
        }
        if self.huohuo.relic_125_used_this_turn {
            return;
        }
        self.huohuo.relic_125_used_this_turn = true;
        let p4 = self.relic_effect_params("125", "4");
        let spd = p4.first().copied().unwrap_or(0.06);
        let dur = p4.get(2).copied().unwrap_or(2.0) as u32;
        let mut sb = StatBonus::default();
        sb.spd_pct = spd;
        self.buffs.upsert(Buff {
            key: "relic_125_rain".to_string(),
            name: "甘霖(女武神4pc)".to_string(),
            source_id: ID_HUOHUO.to_string(),
            target_id: ID_HUOHUO.to_string(),
            tick_kind: BuffTickKind::TargetTurnEnd,
            remaining_turns: dur,
            stacks: 1,
            max_stacks: 1,
            bonus_per_stack: sb,
            is_positive: true,
            skip_next_end_tick: false,
        });
        log.notes.push("女武神4pc触发【甘霖】(+6%速/+15%全队暴伤)".to_string());
    }

    /// LC 21021 (等价交换): At wearer's turn start, restore 16*(1+ERR) energy (at S5) to 1 teammate with energy% < 50%.
    pub fn gear_on_huohuo_turn_start(&mut self) {
        let b = self.build(ID_HUOHUO).clone();
        if b.lightcone_id != "21021" {
            return;
        }
        let threshold = b.lightcone_params.first().copied().unwrap_or(0.50);
        let amount = b.lightcone_params.get(1).copied().unwrap_or(16.0);

        let eligible: Vec<String> = self
            .char_ids()
            .into_iter()
            .filter(|cid| {
                cid != ID_HUOHUO && (self.energy(cid) / self.max_energy(cid)) < threshold - 1e-9
            })
            .collect();

        if eligible.is_empty() {
            return;
        }

        let picked = match &self.config.qpq_mode {
            QpqMode::PriorityList(prio) => prio
                .iter()
                .find(|p| eligible.contains(p))
                .cloned()
                .unwrap_or_else(|| eligible[0].clone()),
            QpqMode::LowestEnergyRatio => eligible
                .iter()
                .min_by(|a, b| {
                    let ra = self.energy(a) / self.max_energy(a);
                    let rb = self.energy(b) / self.max_energy(b);
                    ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal)
                })
                .cloned()
                .unwrap(),
            QpqMode::SeededRandom => {
                let idx = self.rng.gen_range(eligible.len());
                eligible[idx].clone()
            }
        };

        // Verified from binary Ability21021 (`b3 0e 22`): scales with target's ERR!
        let gained = self.add_energy(&picked, amount, false);
        let tname = self.build(&picked).name.clone();
        let mut log = self.make_log(ID_HUOHUO, "藿藿", "lightcone", "等价交换", 0.0);
        log.notes.push(format!("等价交换为 {} 恢复 {:.2} 能量", tname, gained));
        self.finalize_log(log);
    }
}
