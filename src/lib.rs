pub mod ai;
pub mod av;
pub mod buff;
pub mod characters;
pub mod damage;
pub mod data;
pub mod enemy;
pub mod gear;
pub mod gold;
pub mod gpu;
pub mod nn;
pub mod optimizer;
pub mod rotation;
pub mod server;
pub mod sim;
pub mod stats;
pub mod types;

#[cfg(test)]
mod tests {
    use crate::damage::{calc_defense_zone, calc_res_zone};
    use crate::data::{load_freesr, load_game_data};
    use crate::sim::{BattleSim, ID_ASTRA, ID_ELLEN, ID_HUOHUO, ID_ROBINS};
    use crate::types::{ActionChoice, SimConfig};
    use std::path::Path;

    fn load_default_sim(cfg: SimConfig) -> BattleSim {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let fsr = load_freesr(&root.join("freesr-data").join("8-cost-freesr-data.json")).unwrap();
        BattleSim::new(gd, &fsr, cfg).unwrap()
    }

    #[test]
    fn test_freesr_panel_calculation_and_dynamic_reimport() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let fsr = load_freesr(&root.join("freesr-data").join("8-cost-freesr-data.json")).unwrap();
        let sim = BattleSim::new(gd.clone(), &fsr, SimConfig::default()).unwrap();

        // Verify valid panel calculation & 6-piece relic parsing from current freesr-data.json
        let ellen_hp = sim.build(ID_ELLEN).out_of_combat_panel.hp;
        let ellen_atk = sim.build(ID_ELLEN).out_of_combat_panel.atk;
        assert!(ellen_hp > 2000.0 && ellen_atk > 1500.0);
        assert_eq!(sim.build(ID_ELLEN).relic_pieces.len(), 6);
        // Verify Huohuo LC 21007 (同一种心情 S5) unconditional +20% Outgoing Healing panel bonus when equipped
        if sim.build(ID_HUOHUO).lightcone_id == "21007" {
            assert!(
                sim.build(ID_HUOHUO).out_of_combat_panel.outgoing_heal >= 0.20 - 1e-6,
                "LC 21007 should grant unconditional Outgoing Healing on panel"
            );
        }

        // Now simulate importing a modified freesr-data.json:
        // Change Ellen's boots (slot 4) to HP% (main=1) at Lv12 and set rank=0!
        let mut fsr2 = fsr.clone();
        if let Some(av) = fsr2.avatars.get_mut(ID_ELLEN) {
            if let Some(d) = av.data.as_mut() {
                d.rank = Some(0);
            }
        }
        let mut orig_boots_main = 0u32;
        for r in &mut fsr2.relics {
            if r.equip_avatar == Some(1514) && r.relic_id % 10 == 4 {
                orig_boots_main = r.main_affix_id;
                r.main_affix_id = 1; // HP%
                r.level = Some(12);  // Lv12 -> 6.912% + 2.4192% * 12 = 35.9424% HP%
            }
        }
        let sim2 = BattleSim::new(gd, &fsr2, SimConfig::default()).unwrap();
        assert_eq!(sim2.build(ID_ELLEN).rank, 0);
        if orig_boots_main != 1 {
            let expected_hp_gain = sim.build(ID_ELLEN).base_stats.hp_base * (0.06912 + 0.024192 * 12.0);
            assert!(
                ((sim2.build(ID_ELLEN).out_of_combat_panel.hp - ellen_hp) - expected_hp_gain).abs() < 0.05,
                "Dynamic freesr import should accurately recompute Lv12 HP% main affix"
            );
        }
        if orig_boots_main == 2 {
            assert!(sim2.build(ID_ELLEN).out_of_combat_panel.atk < ellen_atk - 500.0);
        }
    }

    #[test]
    fn test_ellen_technique_order_and_real_game_12884() {
        let sim = load_default_sim(SimConfig::default());

        // Battle-start technique order must be: RobinS -> Huohuo -> Ellen -> Astra (OnWaveStart auto-Skill)
        let tech_actors: Vec<&str> = sim
            .logs
            .iter()
            .filter(|l| l.action_kind == "technique")
            .map(|l| l.actor_id.as_str())
            .collect();
        assert_eq!(tech_actors, vec![ID_ROBINS, ID_HUOHUO, ID_ELLEN, ID_ASTRA]);

        // Verify Ellen's Technique hit used RobinS A2 【偏离和弦】 at hyper=7 (+1468 ATK) and NOT Astra's 游梦序曲 (+1099 ATK)
        let ellen_tech = sim
            .logs
            .iter()
            .find(|l| l.actor_id == ID_ELLEN && l.action_kind == "technique")
            .expect("Ellen technique log must exist");
        let hit = ellen_tech.hits.first().expect("Ellen technique must deal a hit");
        let r_hp = sim.build(ID_ROBINS).out_of_combat_panel.hp;
        let expected_chord_atk = r_hp * (0.16 + 7.0 * 0.004);
        let expected_ellen_atk = sim.build(ID_ELLEN).out_of_combat_panel.atk + expected_chord_atk;
        assert!(
            (hit.breakdown.base_stat_value - expected_ellen_atk).abs() < 0.05,
            "Ellen technique ATK {} should equal OOC ATK + chord ATK {} (no Astra Skill02!)",
            hit.breakdown.base_stat_value,
            expected_ellen_atk
        );
        // On current freesr-data.json (Ellen E2 ATK 3004.63, RobinS HP 7809.44), exact damage matches real game 12884!
        if (sim.build(ID_ELLEN).out_of_combat_panel.atk - 3004.6314).abs() < 0.1
            && (r_hp - 7809.4414).abs() < 0.1
        {
            assert!(
                (expected_chord_atk - 1468.17).abs() < 0.1,
                "expected_chord_atk={}",
                expected_chord_atk
            );
            assert_eq!(
                hit.damage.floor() as i64,
                12884,
                "Ellen technique damage {} should match real-game 12884!",
                hit.damage
            );
        }
    }

    #[test]
    fn test_robins_a2_chord_is_snapshotted_not_dynamic() {
        let mut sim = load_default_sim(SimConfig::default());

        // Right after battle start, Ellen holds 【偏离和弦】 snapshotted at hyper=7
        assert!((sim.robins.hyper_value - 7.0).abs() < 1e-6);
        let chord_at_7 = sim
            .buffs
            .get("robins_a2_chord", ID_ELLEN)
            .expect("Ellen must have robins_a2_chord after Technique")
            .bonus_per_stack
            .atk_convert;
        let r_hp = sim.build(ID_ROBINS).out_of_combat_panel.hp;
        assert!((chord_at_7 - r_hp * (0.16 + 7.0 * 0.004)).abs() < 1e-4);

        // Another ally raises hyper_value significantly (7 -> 27) and dynamic buffs refresh:
        // Ellen's 【偏离和弦】 MUST stay frozen at hyper=7!
        let mut dummy_log = sim.make_log(ID_ASTRA, "耀嘉音", "test", "气氛值变化测试", 0.0);
        sim.robins_add_hyper(ID_ASTRA, 20.0, false, &mut dummy_log);
        sim.refresh_dynamic_buffs();
        assert!((sim.robins.hyper_value - 27.0).abs() < 1e-6);
        let chord_after_other = sim
            .buffs
            .get("robins_a2_chord", ID_ELLEN)
            .unwrap()
            .bonus_per_stack
            .atk_convert;
        assert!(
            (chord_after_other - chord_at_7).abs() < 1e-9,
            "Ellen's 【偏离和弦】 must NOT dynamically update when another ally raises hyper_value ({} vs {})",
            chord_after_other,
            chord_at_7
        );

        // Only when Ellen herself attacks again does her 【偏离和弦】 re-snapshot at the new hyper_value (27 + 1 = 28)!
        sim.on_ally_attack_start(&mut dummy_log, ID_ELLEN, crate::types::SkillType::Normal, false);
        assert!((sim.robins.hyper_value - 28.0).abs() < 1e-6);
        let chord_at_28 = sim
            .buffs
            .get("robins_a2_chord", ID_ELLEN)
            .unwrap()
            .bonus_per_stack
            .atk_convert;
        assert!(
            (chord_at_28 - r_hp * (0.16 + 28.0 * 0.004)).abs() < 1e-4,
            "Ellen's 【偏离和弦】 should update to hyper=28 upon Ellen's next attack: got {}",
            chord_at_28
        );
    }

    #[test]
    fn test_astra_music_note_stacks_before_hit_damage() {
        let mut cfg = SimConfig::default();
        // Use baseline Huohuo Basic at #11 so we match the exact #13 8-stack real-game verification scenario
        cfg.ai_policy.huohuo_skill_to_cap_ult = false;
        let mut sim = load_default_sim(cfg);
        sim.run_auto();

        // Action #3 Ellen Technique still deals 12884 (0 stacks during hit, 1 stack after hit)
        let ellen_tech = sim
            .logs
            .iter()
            .find(|l| l.actor_id == ID_ELLEN && l.action_kind == "technique")
            .expect("Ellen technique must exist");
        assert!(ellen_tech.notes.iter().any(|n| n.contains("切分音(1层")));

        // First Ellen Enhanced Basic (#13 冰海潜游式):
        //   #3 Technique (+1) + #8 Astra EnhancedBasic (+2) + #9 Sharkboo (+1) + #11 Huohuo Basic (+2)
        //   + #13 Ellen EnhancedBasic (+2 BEFORE hit damage!) = 8 stacks (+40% Basic DMG)
        let first_eb = sim
            .logs
            .iter()
            .find(|l| l.actor_id == ID_ELLEN && l.action_kind == "enhanced_basic")
            .expect("Ellen first enhanced basic must exist");
        assert!(
            first_eb.notes.iter().any(|n| n.contains("切分音(8层)")),
            "First Ellen 冰海潜游式 should stack 切分音 to 8 BEFORE hit damage, notes={:?}",
            first_eb.notes
        );
        // Verify exact dmg_bonus_total includes 8 stacks (40%) + A6 (40%) + 134 4pc (36%) + RobinS buffs + Ellen buffs = 278.28%
        let main_hit = first_eb.hits.first().expect("main hit");
        if (sim.build(ID_ELLEN).out_of_combat_panel.atk - 3004.6314).abs() < 0.1 {
            assert!(
                (main_hit.breakdown.dmg_bonus_total - 2.7828).abs() < 1e-4,
                "Expected dmg_bonus_total 2.7828 (8 stacks = +40% Basic DMG), got {}",
                main_hit.breakdown.dmg_bonus_total
            );
        }
    }

    #[test]
    fn test_lc_21018_ddd_and_lc_21007_shared_feeling() {
        let mut sim = load_default_sim(SimConfig::default());

        // Test LC 21018 (舞！舞！舞！) on Astra when equipped
        if sim.build(ID_ASTRA).lightcone_id == "21018" {
            let ellen_av_before = sim.queue.get(ID_ELLEN).unwrap().current_av;
            let ellen_spd = sim.final_stats(ID_ELLEN).spd;
            let adv = sim.build(ID_ASTRA).lightcone_params[0];
            sim.energies.insert(ID_ASTRA.to_string(), sim.max_energy(ID_ASTRA));
            sim.execute_ultimate(ID_ASTRA, None).unwrap();
            let ellen_av_after = sim.queue.get(ID_ELLEN).unwrap().current_av;
            let expected_delta = (crate::av::AV_PER_ACTION / ellen_spd) * adv;
            assert!(
                (ellen_av_before - ellen_av_after) >= expected_delta - 1.0,
                "LC 21018 DDD should advance Ellen by {:.0}% (before={}, after={})",
                adv * 100.0,
                ellen_av_before,
                ellen_av_after
            );
        }

        // Test LC 21007 (同一种心情) on Huohuo when equipped
        let mut sim2 = load_default_sim(SimConfig::default());
        if sim2.build(ID_HUOHUO).lightcone_id == "21007" {
            sim2.energies.insert(ID_ELLEN.to_string(), 0.0);
            let ellen_err = sim2.final_stats(ID_ELLEN).energy_regen;
            let e_base = sim2.build(ID_HUOHUO).lightcone_params[1];
            let mut log = sim2.make_log(ID_HUOHUO, "藿藿", "skill", "测试同一种心情", 0.0);
            sim2.gear_on_after_skill(ID_HUOHUO, crate::types::SkillType::Skill, &mut log);
            assert!(
                (sim2.energy(ID_ELLEN) - e_base * (1.0 + ellen_err)).abs() < 1e-4,
                "LC 21007 should restore {}*(1+ERR) energy to Ellen, got {}",
                e_base,
                sim2.energy(ID_ELLEN)
            );
        }
    }

    #[test]
    fn test_defense_ignore_clamped_at_100_percent() {
        // Ellen E1 36% + LC 23066 24% + RobinS Fever 50% = 110% -> must clamp to 100%!
        let def_100 = calc_defense_zone(80, 95, 1.0, 0.0);
        let def_110 = calc_defense_zone(80, 95, 1.10, 0.0);
        assert!((def_100 - 1.0).abs() < 1e-9);
        assert!((def_110 - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_res_pen_clamping() {
        // Base 0% - 18% RobinS E2 = -18% -> res zone 1.18
        assert!((calc_res_zone(0.0, 0.18) - 1.18).abs() < 1e-9);
        // Extreme res pen clamps at -100% -> 2.0
        assert!((calc_res_zone(0.0, 1.50) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn test_300av_auto_simulation_completes_and_triggers_core_mechanics() {
        let mut sim = load_default_sim(SimConfig::default());
        sim.run_auto();
        let rep = sim.build_report();
        assert!(rep.finished);
        assert!((rep.total_av - 300.0).abs() < 1e-6);
        assert!(rep.total_damage > 1_000_000.0, "total_damage={}", rep.total_damage);
        // Ellen should be top DPS
        let ellen_dmg = rep.characters.iter().find(|c| c.char_id == ID_ELLEN).unwrap().total_damage;
        let astra_dmg = rep.characters.iter().find(|c| c.char_id == ID_ASTRA).unwrap().total_damage;
        let robins_dmg = rep.characters.iter().find(|c| c.char_id == ID_ROBINS).unwrap().total_damage;
        assert!(ellen_dmg > astra_dmg);
        assert!(robins_dmg > 0.0, "RobinS & Servant should deal damage");
        // Dummy with 300 toughness should break within 300 AV
        assert!(rep.enemies[0].is_broken, "300 toughness dummy should be broken within 300 AV");
        // Verify zero-link chain triggered
        assert!(rep.logs.iter().any(|l| l.skill_name.contains("零号连线")));
        // Verify Fever & Servant skill triggered
        assert!(rep.logs.iter().any(|l| l.skill_name.contains("叽叽啾啾四重奏")));
    }

    #[test]
    fn test_interactive_step_and_undo() {
        let mut sim = load_default_sim(SimConfig::default());
        let first = sim.advance_to_next_player_turn();
        assert!(first.is_some());
        let av0 = sim.total_av;
        let log_cnt0 = sim.logs.len();
        sim.push_history();
        sim.execute_player_action(ActionChoice::Basic).unwrap();
        assert!(sim.logs.len() > log_cnt0);
        assert!(sim.undo());
        assert!((sim.total_av - av0).abs() < 1e-9);
        assert_eq!(sim.logs.len(), log_cnt0);
    }

    #[test]
    fn test_servant_speed_in_fever() {
        // Verify official HSR Memosprite base-stat inheritance on BOTH baseline and No-QPQ E6 configs!
        // Real-game verified (optimized-e6-noqpq-freesr-data.json):
        //   RobinS in-combat SPD = 205.832 (UI 205), 晴空乐手 in-combat SPD = 370.498 (UI 370, 26.99 AV)!
        let gd = load_game_data(Path::new("data/game_data.json")).unwrap();
        for (fname, expected_rb_int, expected_sv_int) in [
            ("freesr-data/8-cost-freesr-data.json", 187u32, 337u32),
            ("freesr-data/12-cost-optimized-e6-noqpq-freesr-data.json", 205u32, 370u32),
        ] {
            let fsr = load_freesr(Path::new(fname)).unwrap();
            let mut sim = BattleSim::new(gd.clone(), &fsr, SimConfig::default()).unwrap();
            let rb = sim.build(ID_ROBINS);
            let r_base_spd = rb.base_stats.spd_base;
            let r_ooc_spd = rb.out_of_combat_panel.spd;
            let has_323 = rb.relic_sets.get("323").copied().unwrap_or(0) >= 2;
            let hh_e1 = sim.build(ID_HUOHUO).rank >= 1;
            let pct = (if has_323 { 0.08 } else { 0.0 }) + (if hh_e1 { 0.12 } else { 0.0 });
            let expected_rb_spd = r_ooc_spd + r_base_spd * pct;
            let expected_sv_spd = r_ooc_spd * 1.80 + (r_base_spd * 1.80) * pct;

            assert_eq!(expected_rb_spd.floor() as u32, expected_rb_int);
            assert_eq!(expected_sv_spd.floor() as u32, expected_sv_int);

            sim.run_auto();
            let fever_log = sim
                .logs
                .iter()
                .find(|l| l.notes.iter().any(|n| n.contains("【Fever】开启")))
                .expect("Team should enter Fever");
            let note = fever_log
                .notes
                .iter()
                .find(|n| n.contains("【Fever】开启"))
                .unwrap();
            let expected_str = format!("{:.1}速", expected_sv_spd);
            assert!(
                note.contains(&expected_str),
                "{}: Unexpected Fever servant speed note: {} (expected {})",
                fname,
                note,
                expected_str
            );
            // Also verify Servant HP scales from base HP (not double-dipping relic HP!)
            let rb_hp_cur = sim.final_stats(ID_ROBINS).hp;
            let sv_hp_cur = sim.servant_stats().hp;
            assert!(
                (sv_hp_cur - rb_hp_cur * 0.70).abs() < 1e-3,
                "{}: Servant HP ({:.2}) should equal 70% of RobinS live HP ({:.2})",
                fname,
                sv_hp_cur,
                rb_hp_cur * 0.70
            );
        }
    }

    #[test]
    fn test_huohuo_divine_provision_triggers_on_servant_turn() {
        let mut sim = load_default_sim(SimConfig::default());
        sim.run_auto();
        let has_servant_heal = sim.logs.iter().any(|l| {
            l.actor_id == ID_HUOHUO
                && l.skill_name.contains("禳命触发")
                && l.notes.iter().any(|n| n.contains("晴空乐手"))
        });
        assert!(
            has_servant_heal,
            "Enhanced Huohuo 【禳命】 should trigger on Memosprite 晴空乐手 turn start"
        );
    }

    #[test]
    fn test_damage_accounting_invariants_1_and_3_targets() {
        for enemy_count in [1usize, 3usize] {
            let mut cfg = SimConfig::default();
            cfg.enemy_count = enemy_count;
            let mut sim = load_default_sim(cfg);
            sim.run_auto();
            let rep = sim.build_report();
            let sum_chars: f64 = rep.characters.iter().map(|c| c.total_damage).sum();
            let sum_logs: f64 = rep.logs.iter().map(|l| l.total_damage).sum();
            let sum_enemies: f64 = rep.enemies.iter().map(|e| e.total_damage_taken).sum();
            assert!((sum_chars - rep.total_damage).abs() < 1e-3);
            assert!((sum_logs - rep.total_damage).abs() < 1e-3);
            assert!((sum_enemies - rep.total_damage).abs() < 1e-3);
        }
    }

    #[test]
    fn test_astra_no_recursive_atk_conversion_and_e0_vs_freesr() {
        let mut sim_freesr = load_default_sim(SimConfig::default());
        sim_freesr.run_auto();
        let rep_freesr = sim_freesr.build_report();

        // Astra's non-convertible ATK must remain strictly less than total ATK when Skill02 is active
        let astra_panel = &rep_freesr
            .characters
            .iter()
            .find(|c| c.char_id == ID_ASTRA)
            .unwrap()
            .current_panel;
        assert!(astra_panel.atk_non_convert < astra_panel.atk);

        // E0 team must deal strictly less damage than freesr E1/E1/E2/E1 team
        let mut cfg_e0 = SimConfig::default();
        cfg_e0.rank_overrides.insert(ID_ELLEN.to_string(), 0);
        cfg_e0.rank_overrides.insert(ID_ASTRA.to_string(), 0);
        cfg_e0.rank_overrides.insert(ID_ROBINS.to_string(), 0);
        cfg_e0.rank_overrides.insert(ID_HUOHUO.to_string(), 0);
        let mut sim_e0 = load_default_sim(cfg_e0);
        sim_e0.run_auto();
        let rep_e0 = sim_e0.build_report();
        assert!(
            rep_e0.total_damage < rep_freesr.total_damage * 0.65,
            "E0 dmg ({}) should be significantly below E1/E1/E2/E1 dmg ({})",
            rep_e0.total_damage,
            rep_freesr.total_damage
        );
    }

    #[test]
    fn test_optimized_freesr_legality_and_performance() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let base_fsr = load_freesr(&root.join("freesr-data").join("8-cost-freesr-data.json")).unwrap();
        let opt_path = root.join("freesr-data").join("8-cost-optimized-freesr-data.json");
        if !opt_path.exists() {
            return;
        }
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let fsr_opt = load_freesr(&opt_path).unwrap();
        assert_eq!(
            fsr_opt.battle_config, base_fsr.battle_config,
            "optimized-freesr-data.json must carry identical battle_config as freesr-data.json"
        );
        let mut sim = BattleSim::new(gd, &fsr_opt, SimConfig::default()).unwrap();

        // 1. Strict lightcone legality constraints
        assert_eq!(sim.build(ID_ELLEN).lightcone_id, crate::optimizer::ELLEN_LOCKED_LC);
        assert_eq!(sim.build(ID_ELLEN).lightcone_rank, 1);
        assert!(crate::optimizer::ASTRA_LEGAL_LCS.contains(&sim.build(ID_ASTRA).lightcone_id.as_str()));
        assert!(crate::optimizer::ROBINS_LEGAL_LCS.contains(&sim.build(ID_ROBINS).lightcone_id.as_str()));
        assert!(crate::optimizer::HUOHUO_LEGAL_LCS.contains(&sim.build(ID_HUOHUO).lightcone_id.as_str()));

        // 2. Strict 5* Lv15 relic legality + per-char effective rolls <= 40 + single effective sub <= 20
        for aid in [1514u32, 1515, 1512, 1217] {
            let rels: Vec<_> = fsr_opt
                .relics
                .iter()
                .filter(|r| r.equip_avatar == Some(aid))
                .collect();
            assert_eq!(rels.len(), 6);
            let planar_set = rels
                .iter()
                .find(|r| r.relic_id % 10 == 5)
                .map(|r| r.relic_set_id)
                .unwrap_or(0);
            let eff_ids = crate::optimizer::effective_sub_ids_for_char(aid, planar_set);
            let mut eff_map = std::collections::BTreeMap::<u32, u32>::new();
            let mut total_eff = 0u32;
            for r in rels {
                assert_eq!(r.level, Some(15));
                let subs = r.sub_affixes.as_ref().unwrap();
                assert_eq!(subs.len(), 4);
                let sum_c: u32 = subs.iter().map(|s| s.count).sum();
                let sum_st: u32 = subs.iter().map(|s| s.step).sum();
                assert_eq!(sum_c, 9);
                assert_eq!(sum_st, 9);
                for s in subs {
                    assert!((1..=6).contains(&s.count));
                    if eff_ids.contains(&s.sub_affix_id) {
                        *eff_map.entry(s.sub_affix_id).or_insert(0) += s.count;
                        total_eff += s.count;
                    }
                }
            }
            assert!(
                total_eff <= 40,
                "Avatar {} total effective rolls {} > 40",
                aid,
                total_eff
            );
            for (sid, cnt) in eff_map {
                assert!(
                    cnt <= 20,
                    "Avatar {} sub {} total count {} > 20",
                    aid,
                    sid,
                    cnt
                );
            }
        }

        // 3. Auto simulation performance with upgraded default AI (4.7.54 Ellen mechanics + real-HSR TurnEnd split)
        let mut base_sim = load_default_sim(SimConfig::default());
        base_sim.run_auto();
        sim.run_auto();
        assert!(
            sim.total_damage > base_sim.total_damage * 1.15 && sim.total_damage > 95_000_000.0,
            "Optimized <=40/<=20 loadout should beat 4.7.54 baseline ({:.1}) by >15%, got {:.1}",
            base_sim.total_damage,
            sim.total_damage
        );
    }

    #[test]
    fn test_ellen_4754_eidolons_e1_e2_e4_e6() {
        // 1. E1: +20% Ice RES PEN (NOT 36% DEF ignore!) on 冰海潜游式
        let mut cfg_e1 = SimConfig::default();
        cfg_e1.rank_overrides.insert(ID_ELLEN.to_string(), 1);
        let mut sim1 = load_default_sim(cfg_e1);
        sim1.ellen.charge_points = 6;
        sim1.ellen_cast_enhanced_basic(false, "测试4.7.54-E1");
        let eb1 = sim1
            .logs
            .iter()
            .find(|l| l.skill_name == "测试4.7.54-E1")
            .expect("E1 enhanced basic log");
        let h1 = eb1.hits.first().expect("main hit");
        // 1 primary + 3 bounces = 4 hits on single target
        assert_eq!(eb1.hits.len(), 4);
        // E1 gives 0% DEF ignore (only LC 23066 冰饮 12% + 好心情 12% = 24% DEF ignore)
        assert!(
            (h1.breakdown.def_ignore - 0.24).abs() < 1e-6,
            "4.7.54 E1 should NOT add DEF ignore (expected 0.24 from LC, got {})",
            h1.breakdown.def_ignore
        );
        // E1 gives +20% Ice RES PEN + RobinS E2 18% = 38% RES PEN -> res_zone = 1.38
        assert!(
            (h1.breakdown.res_zone - 1.38).abs() < 1e-6,
            "4.7.54 E1 should add +20% Ice RES PEN (expected res_zone 1.38, got {})",
            h1.breakdown.res_zone
        );

        // 2. E2: Sharkboo restores ONLY base 5*(1+ERR) energy (NO +5 E2 energy!), +1 extra Bite, +40% CDMG
        let mut cfg_e2 = SimConfig::default();
        cfg_e2.rank_overrides.insert(ID_ELLEN.to_string(), 2);
        let mut sim2 = load_default_sim(cfg_e2);
        sim2.energies.insert(ID_ELLEN.to_string(), 0.0);
        sim2.ellen.charge_points = 0;
        let err = sim2.final_stats(ID_ELLEN).energy_regen;
        sim2.ellen_sharkboo_act(0.0);
        let expected_e = 5.0 * (1.0 + err);
        assert!(
            (sim2.energy(ID_ELLEN) - expected_e).abs() < 1e-4,
            "4.7.54 E2 Sharkboo should ONLY restore base 5*(1+ERR)={:.4} (no extra +5 E2 energy), got {:.4}",
            expected_e,
            sim2.energy(ID_ELLEN)
        );
        // A6 (+1) + E2 (+1) = 2 Bite
        assert_eq!(sim2.ellen.charge_points, 2);
        assert!(sim2.ellen.has_e2_cdmg_buff);

        // 3. E4: +24% DEF ignore on 冰海潜游式 (LC 24% + E4 24% = 48%)
        let mut cfg_e4 = SimConfig::default();
        cfg_e4.rank_overrides.insert(ID_ELLEN.to_string(), 4);
        let mut sim4 = load_default_sim(cfg_e4);
        sim4.ellen.charge_points = 6;
        sim4.ellen_cast_enhanced_basic(false, "测试4.7.54-E4");
        let eb4 = sim4
            .logs
            .iter()
            .find(|l| l.skill_name == "测试4.7.54-E4")
            .expect("E4 enhanced basic log");
        let h4 = eb4.hits.first().expect("main hit");
        assert!(
            (h4.breakdown.def_ignore - 0.48).abs() < 1e-6,
            "4.7.54 E4 should add +24% DEF ignore (expected 0.48, got {})",
            h4.breakdown.def_ignore
        );
        assert!(
            (h4.breakdown.res_zone - 1.38).abs() < 1e-6,
            "4.7.54 E4 should NOT add RES PEN (expected 1.38, got {})",
            h4.breakdown.res_zone
        );

        // 4. E6: NO +3 extra bounces, +20% extra Ice RES PEN (total 58% -> 1.58), and max 2 【狂宴时刻】 stacks
        let mut cfg_e6 = SimConfig::default();
        cfg_e6.rank_overrides.insert(ID_ELLEN.to_string(), 6);
        let mut sim6 = load_default_sim(cfg_e6);
        sim6.ellen.charge_points = 6;
        sim6.ellen_cast_enhanced_basic(false, "测试4.7.54-E6");
        let eb6 = sim6
            .logs
            .iter()
            .find(|l| l.skill_name == "测试4.7.54-E6")
            .expect("E6 enhanced basic log");
        // Still 1 primary + 3 bounces = 4 hits (NO +3 E6 bounces!)
        assert_eq!(eb6.hits.len(), 4, "4.7.54 E6 must NOT add +3 bounces");
        let h6 = eb6.hits.first().expect("main hit");
        assert!(
            (h6.breakdown.res_zone - 1.58).abs() < 1e-6,
            "4.7.54 E6 should add +20% Ice RES PEN (expected res_zone 1.58, got {})",
            h6.breakdown.res_zone
        );
        // Verify 【狂宴时刻】 stack cap is 2 (from param[1])
        assert_eq!(sim6.gd().characters[ID_ELLEN].rank_params(6).get(1).copied(), Some(2.0));
    }

    #[test]
    fn test_real_hsr_post_action_ult_before_turn_end_a4_and_ddd() {
        // Real-game verified regression guardrail:
        // When Ellen (E6) enters her normal turn with A4 already capped (2/2), casts 冰海潜游式 (hitting 240 E),
        // and immediately inserts Ellen Q (post-action Ult BEFORE OnTurnEnd):
        //   1) `active_turn_owner` is still Ellen and `a4_pull_count_this_cycle` is STILL 2/2 (NOT reset yet!).
        //   2) Therefore Zero-Link + E6 +6 咬合力 triggers 0% A4 advance!
        //   3) Only AFTER `finish_pending_turn_end()` (`OnTurnEnd` 05 28) does `a4_pull_count_this_cycle` reset to 0!
        //   4) By contrast, if Ellen lets OnTurnEnd finish first and casts Q after OnTurnEnd, E6 +6 咬合力 gets full 2/2 (+20%) A4!
        let mut cfg = SimConfig::default();
        cfg.rank_overrides.insert(ID_ELLEN.to_string(), 6);
        let mut sim_in_turn = load_default_sim(cfg.clone());

        // Set up Ellen at the start of her normal turn with 2/2 A4 used and 6/6 Bite, 230/240 energy
        sim_in_turn.queue.get_mut(ID_ELLEN).unwrap().current_av = 0.0;
        sim_in_turn.active_turn_owner = Some(ID_ELLEN.to_string());
        sim_in_turn.is_extra_turn = false;
        sim_in_turn.turn_action_done = false;
        sim_in_turn.pending_actor = Some((ID_ELLEN.to_string(), crate::av::UnitKind::Avatar));
        sim_in_turn.ellen.charge_points = 6;
        sim_in_turn.ellen.a4_pull_count_this_cycle = 2;
        sim_in_turn.energies.insert(ID_ELLEN.to_string(), 230.0);

        let mut sim_after_turn = sim_in_turn.clone();

        // Branch A: Ellen A -> immediate Post-Action Ellen Q (BEFORE OnTurnEnd)
        sim_in_turn.execute_player_action(ActionChoice::Basic).unwrap();
        assert!(sim_in_turn.turn_action_done);
        assert_eq!(sim_in_turn.active_turn_owner.as_deref(), Some(ID_ELLEN));
        assert_eq!(
            sim_in_turn.ellen.a4_pull_count_this_cycle, 2,
            "A4 count must NOT reset before Ellen OnTurnEnd!"
        );
        let log_before_q = sim_in_turn.logs.len();
        sim_in_turn.execute_ultimate(ID_ELLEN, None).unwrap();
        let a4_triggered_in_q = sim_in_turn.logs[log_before_q..]
            .iter()
            .any(|l| l.notes.iter().any(|n| n.contains("艾莲潜水状态")));
        assert!(
            !a4_triggered_in_q,
            "Post-action Ellen Q before OnTurnEnd must NOT trigger A4 when A4 was already 2/2!"
        );
        // Now OnTurnEnd fires -> resets A4 to 0 and applies ONLY E1 25% (no A4 20%!)
        sim_in_turn.finish_pending_turn_end();
        assert_eq!(sim_in_turn.ellen.a4_pull_count_this_cycle, 0);
        let base_av = sim_in_turn.queue.get(ID_ELLEN).unwrap().base_av();
        let av_in_turn = sim_in_turn.queue.get(ID_ELLEN).unwrap().current_av;
        assert!(
            (av_in_turn - base_av * 0.75).abs() < 1e-4,
            "Expected AV = 0.75 * base_av ({:.3}), got {:.3}",
            base_av * 0.75,
            av_in_turn
        );

        // Branch B: Ellen A -> OnTurnEnd finishes first -> THEN Ellen Q (on next unit's turn)
        sim_after_turn.execute_player_action(ActionChoice::Basic).unwrap();
        sim_after_turn.finish_pending_turn_end();
        assert_eq!(sim_after_turn.ellen.a4_pull_count_this_cycle, 0);
        sim_after_turn.execute_ultimate(ID_ELLEN, None).unwrap();
        assert_eq!(
            sim_after_turn.ellen.a4_pull_count_this_cycle, 2,
            "Ellen Q AFTER OnTurnEnd should trigger full 2/2 (+20%) A4 from E6 +6 咬合力!"
        );
        let av_after_turn = sim_after_turn.queue.get(ID_ELLEN).unwrap().current_av;
        assert!(
            (av_after_turn - base_av * 0.55).abs() < 1e-4,
            "Expected AV = (0.75 - 0.20) * base_av ({:.3}), got {:.3}",
            base_av * 0.55,
            av_after_turn
        );

        // Branch C: Astra DDD timing split between pre-action (Phase 1) and post-action (Phase 3):
        //   - Phase 1 (pre-action Q before Astra's E/A): current_av is 0, so DDD self-advance is wasted (0%)!
        //   - Phase 3 (post-action Q right after Astra's E/A, before OnTurnEnd): queue.finish_turn ALREADY
        //     reset Astra's AV to base_av, so DDD immediately advances Astra by full 24%!
        let mut sim_ddd_pre = load_default_sim(SimConfig::default());
        sim_ddd_pre.queue.get_mut(ID_ASTRA).unwrap().current_av = 0.0;
        sim_ddd_pre.active_turn_owner = Some(ID_ASTRA.to_string());
        sim_ddd_pre.is_extra_turn = false;
        sim_ddd_pre.turn_action_done = false;
        sim_ddd_pre.pending_actor = Some((ID_ASTRA.to_string(), crate::av::UnitKind::Avatar));
        sim_ddd_pre
            .energies
            .insert(ID_ASTRA.to_string(), sim_ddd_pre.max_energy(ID_ASTRA));
        let mut sim_ddd_post = sim_ddd_pre.clone();

        // Phase 1: Q -> E/A -> OnTurnEnd => Astra AV equals full base_av (0% self-advance!)
        sim_ddd_pre.execute_ultimate(ID_ASTRA, None).unwrap();
        sim_ddd_pre.execute_player_action(ActionChoice::Basic).unwrap();
        sim_ddd_pre.finish_pending_turn_end();
        let astra_base_pre = sim_ddd_pre.queue.get(ID_ASTRA).unwrap().base_av();
        let astra_av_pre = sim_ddd_pre.queue.get(ID_ASTRA).unwrap().current_av;
        assert!(
            (astra_av_pre - astra_base_pre).abs() < 1e-4,
            "Pre-action DDD inside Astra's own normal turn must NOT self-advance Astra ({:.3} vs {:.3})",
            astra_av_pre,
            astra_base_pre
        );

        // Phase 3: E/A -> immediate Q (before OnTurnEnd!) -> OnTurnEnd => Astra gets FULL 24% DDD self-advance!
        sim_ddd_post.execute_player_action(ActionChoice::Basic).unwrap();
        assert!(sim_ddd_post.turn_action_done);
        assert_eq!(sim_ddd_post.active_turn_owner.as_deref(), Some(ID_ASTRA));
        sim_ddd_post.execute_ultimate(ID_ASTRA, None).unwrap();
        sim_ddd_post.finish_pending_turn_end();
        let astra_base_post = sim_ddd_post.queue.get(ID_ASTRA).unwrap().base_av();
        let astra_av_post = sim_ddd_post.queue.get(ID_ASTRA).unwrap().current_av;
        let ddd_adv = sim_ddd_post.build(ID_ASTRA).lightcone_params[0];
        let expected_post = astra_base_post * (1.0 - ddd_adv);
        assert!(
            (astra_av_post - expected_post).abs() < 1e-4,
            "Post-action DDD right after Astra E/A must advance Astra by full {:.0}% ({:.3} vs expected {:.3})",
            ddd_adv * 100.0,
            astra_av_post,
            expected_post
        );

        // Branch D (verified by real-game Step 8-11 at 48.93 -> 73.89 AV):
        // Ellen normal turn (A4=0/2) -> A (0.75*base) -> post-action Ellen Q (E6 uses A4 2/2 -> 0.55*base)
        // -> Astra Zero-Link Extra Turn & Ellen E6 Extra Turn BOTH run BEFORE Ellen's normal OnTurnEnd!
        // Therefore Astra Extra Turn sees A4 STILL 2/2 (0% advance!), Ellen E6 Extra Turn applies E1 -25%
        // (-> 0.30*base, NOT 0.20*base!), and ONLY AFTER both Extra Turns finish does Ellen's OnTurnEnd reset A4 to 0/2!
        let mut sim_extra = load_default_sim(cfg.clone());
        sim_extra.queue.get_mut(ID_ELLEN).unwrap().current_av = 0.0;
        sim_extra.active_turn_owner = Some(ID_ELLEN.to_string());
        sim_extra.pending_turn_end_owner = Some(ID_ELLEN.to_string());
        sim_extra.is_extra_turn = false;
        sim_extra.turn_action_done = false;
        sim_extra.pending_actor = Some((ID_ELLEN.to_string(), crate::av::UnitKind::Avatar));
        sim_extra.ellen.charge_points = 6;
        sim_extra.ellen.a4_pull_count_this_cycle = 0;
        sim_extra.energies.insert(ID_ELLEN.to_string(), 240.0);

        // Step 8: Ellen normal A (resets AV to 0.75*base)
        sim_extra.execute_player_action(ActionChoice::Basic).unwrap();
        // Step 9: Post-action Ellen Q (E6 uses A4 2/2 -> AV 0.55*base; queues [Astra, Ellen] Extra Turns)
        sim_extra.execute_ultimate(ID_ELLEN, None).unwrap();
        assert_eq!(sim_extra.ellen.a4_pull_count_this_cycle, 2);
        // Step 10: Astra Extra Turn runs BEFORE Ellen's OnTurnEnd -> A4 is STILL 2/2 -> 0% A4 advance!
        let (ex1, _) = sim_extra.step_to_next_event().unwrap();
        assert_eq!(ex1, ID_ASTRA);
        assert_eq!(
            sim_extra.ellen.a4_pull_count_this_cycle, 2,
            "Astra Extra Turn must run BEFORE Ellen's normal OnTurnEnd (A4 stays 2/2)!"
        );
        sim_extra.execute_player_action(ActionChoice::Basic).unwrap();
        // Step 11: Ellen E6 Extra Turn runs BEFORE Ellen's OnTurnEnd -> E1 -25% -> AV = 0.30*base!
        let (ex2, _) = sim_extra.step_to_next_event().unwrap();
        assert_eq!(ex2, ID_ELLEN);
        assert_eq!(sim_extra.ellen.a4_pull_count_this_cycle, 2);
        sim_extra.execute_player_action(ActionChoice::Basic).unwrap();
        let ex_base = sim_extra.queue.get(ID_ELLEN).unwrap().base_av();
        let ex_av = sim_extra.queue.get(ID_ELLEN).unwrap().current_av;
        assert!(
            (ex_av - ex_base * 0.30).abs() < 1e-4,
            "After Step 8->9->10->11, Ellen AV must be 0.30*base ({:.3}), NOT 0.20*base! got {:.3}",
            ex_base * 0.30,
            ex_av
        );
        // Now all Extra Turns drained -> finish_pending_turn_end resets A4 to 0/2!
        sim_extra.finish_pending_turn_end();
        assert_eq!(sim_extra.ellen.a4_pull_count_this_cycle, 0);

        // Branch E (verified by real-game Step 14 at 73.89 -> 136.28 AV):
        // At Ellen normal turn start (`05 0c`), E1 +4 Bite overflows 5 -> 6 (A4 triggers 2/2),
        // but because `in_normal_turn_action == false`, `ReduceActionDelay` hits `current_av == 0`
        // directly and is wasted (0%)! Then `冰海潜游式` (E1 25% inside `in_normal_turn_action == true`)
        // buffers 25% into `queue.finish_turn` => next AV = 0.75 * base_av (NOT 0.55 * base_av)!
        let mut sim_turn_start = load_default_sim(cfg);
        sim_turn_start.queue.get_mut(ID_ELLEN).unwrap().current_av = 0.0;
        sim_turn_start.active_turn_owner = Some(ID_ELLEN.to_string());
        sim_turn_start.is_extra_turn = false;
        sim_turn_start.turn_action_done = false;
        sim_turn_start.in_normal_turn_action = false;
        sim_turn_start.pending_actor = Some((ID_ELLEN.to_string(), crate::av::UnitKind::Avatar));
        sim_turn_start.ellen.charge_points = 5;
        sim_turn_start.ellen.a4_pull_count_this_cycle = 0;

        sim_turn_start.ellen_on_turn_start();
        assert_eq!(sim_turn_start.ellen.charge_points, 6);
        assert_eq!(
            sim_turn_start.ellen.a4_pull_count_this_cycle, 2,
            "OnTurnStart E1 +4 overflow still increments A4 counter to 2/2"
        );
        assert!(
            sim_turn_start.queue.get(ID_ELLEN).unwrap().pending_self_advance.abs() < 1e-9,
            "OnTurnStart A4 overflow must NOT buffer pending_self_advance (wasted on current_av == 0!)"
        );
        sim_turn_start.execute_player_action(ActionChoice::Basic).unwrap();
        sim_turn_start.finish_pending_turn_end();
        let ts_base = sim_turn_start.queue.get(ID_ELLEN).unwrap().base_av();
        let ts_av = sim_turn_start.queue.get(ID_ELLEN).unwrap().current_av;
        assert!(
            (ts_av - ts_base * 0.75).abs() < 1e-4,
            "After TurnStart E1 overflow + 冰海潜游式, Ellen AV must be 0.75*base ({:.3}, matching real-game 73.89->136.28 AV), NOT 0.55*base! got {:.3}",
            ts_base * 0.75,
            ts_av
        );
    }

    #[test]
    fn test_optimized_e6_freesr_legality_and_performance() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let base_fsr = load_freesr(&root.join("freesr-data").join("8-cost-freesr-data.json")).unwrap();
        let mut base_cfg = SimConfig::default();
        base_cfg.rank_overrides.insert(ID_ELLEN.to_string(), 6);
        let mut base_sim = load_default_sim(base_cfg);
        base_sim.run_auto();

        for (fname, min_ratio, min_auto_dmg) in [
            ("12-cost-optimized-e6-freesr-data.json", 1.20, 185_000_000.0),
            ("12-cost-optimized-e6-noqpq-freesr-data.json", 1.30, 200_000_000.0),
        ] {
            let opt_path = root.join("freesr-data").join(fname);
            assert!(opt_path.exists(), "Expected {} to exist under freesr-data/", fname);
            let fsr_opt = load_freesr(&opt_path).unwrap();
            assert_eq!(
                fsr_opt.battle_config, base_fsr.battle_config,
                "{} must carry identical battle_config as freesr-data.json",
                fname
            );
            let mut sim = BattleSim::new(gd.clone(), &fsr_opt, SimConfig::default()).unwrap();

            // 1. Ellen E6 & strict lightcone legality constraints
            assert_eq!(sim.build(ID_ELLEN).rank, 6);
            assert_eq!(sim.build(ID_ELLEN).lightcone_id, crate::optimizer::ELLEN_LOCKED_LC);
            assert_eq!(sim.build(ID_ELLEN).lightcone_rank, 1);
            assert!(crate::optimizer::ASTRA_LEGAL_LCS.contains(&sim.build(ID_ASTRA).lightcone_id.as_str()));
            assert!(crate::optimizer::ROBINS_LEGAL_LCS.contains(&sim.build(ID_ROBINS).lightcone_id.as_str()));
            assert!(crate::optimizer::HUOHUO_LEGAL_LCS.contains(&sim.build(ID_HUOHUO).lightcone_id.as_str()));
            if fname.contains("noqpq") {
                assert_ne!(sim.build(ID_HUOHUO).lightcone_id, "21021", "Non-QPQ config must not equip QPQ");
            }

            // 2. Strict 5* Lv15 relic legality + per-char effective rolls <= 40 + single effective sub <= 20
            for aid in [1514u32, 1515, 1512, 1217] {
                let rels: Vec<_> = fsr_opt
                    .relics
                    .iter()
                    .filter(|r| r.equip_avatar == Some(aid))
                    .collect();
                assert_eq!(rels.len(), 6);
                let planar_set = rels
                    .iter()
                    .find(|r| r.relic_id % 10 == 5)
                    .map(|r| r.relic_set_id)
                    .unwrap_or(0);
                let eff_ids = crate::optimizer::effective_sub_ids_for_char(aid, planar_set);
                let mut eff_map = std::collections::BTreeMap::<u32, u32>::new();
                let mut total_eff = 0u32;
                for r in rels {
                    assert_eq!(r.level, Some(15));
                    let subs = r.sub_affixes.as_ref().unwrap();
                    assert_eq!(subs.len(), 4);
                    let sum_c: u32 = subs.iter().map(|s| s.count).sum();
                    let sum_st: u32 = subs.iter().map(|s| s.step).sum();
                    assert_eq!(sum_c, 9);
                    assert_eq!(sum_st, 9);
                    for s in subs {
                        assert!((1..=6).contains(&s.count));
                        assert_eq!(s.step, s.count);
                        if eff_ids.contains(&s.sub_affix_id) {
                            *eff_map.entry(s.sub_affix_id).or_insert(0) += s.count;
                            total_eff += s.count;
                        }
                    }
                }
                assert!(total_eff <= 40, "{} Avatar {} total effective rolls {} > 40", fname, aid, total_eff);
                for (sid, cnt) in eff_map {
                    assert!(cnt <= 20, "{} Avatar {} sub {} total count {} > 20", fname, aid, sid, cnt);
                }
            }

            // 3. Real-HSR default Auto AI simulation must beat E6 freesr baseline cleanly
            sim.run_auto();
            assert!(
                sim.total_damage > base_sim.total_damage * min_ratio && sim.total_damage > min_auto_dmg,
                "{} should beat E6 baseline ({:.1}) by >{:.0}% and >{:.0}, got {:.1}",
                fname,
                base_sim.total_damage,
                (min_ratio - 1.0) * 100.0,
                min_auto_dmg,
                sim.total_damage
            );
        }
    }

    #[test]
    fn test_optimized_e6_23067_freesr_legality_and_performance() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let base_fsr = load_freesr(&root.join("freesr-data").join("8-cost-freesr-data.json")).unwrap();
        let mut base_cfg = SimConfig::default();
        base_cfg.rank_overrides.insert(ID_ELLEN.to_string(), 6);
        let mut base_sim = load_default_sim(base_cfg);
        base_sim.run_auto();

        for (fname, require_no_qpq, min_auto_dmg) in [
            ("13-cost-optimized-e6-23067-noqpq-freesr-data.json", true, 295_000_000.0),
            ("13-cost-optimized-e6-23067-freesr-data.json", false, 255_000_000.0),
        ] {
            let opt_path = root.join("freesr-data").join(fname);
            assert!(opt_path.exists(), "Expected {} to exist under freesr-data/", fname);
            let fsr_opt = load_freesr(&opt_path).unwrap();
            assert_eq!(
                fsr_opt.battle_config, base_fsr.battle_config,
                "{} must carry identical battle_config as freesr-data.json",
                fname
            );
            let mut sim = BattleSim::new(gd.clone(), &fsr_opt, SimConfig::default()).unwrap();

            // 1. Ellen E6, Astra locked to 23067 S1 (闪亮如她), others under standard LC constraints
            assert_eq!(sim.build(ID_ELLEN).rank, 6);
            assert_eq!(sim.build(ID_ELLEN).lightcone_id, crate::optimizer::ELLEN_LOCKED_LC);
            assert_eq!(sim.build(ID_ELLEN).lightcone_rank, 1);
            assert_eq!(sim.build(ID_ASTRA).lightcone_id, crate::optimizer::ASTRA_SIG_LC);
            assert_eq!(sim.build(ID_ASTRA).lightcone_rank, 1);
            assert!(crate::optimizer::ROBINS_LEGAL_LCS.contains(&sim.build(ID_ROBINS).lightcone_id.as_str()));
            assert!(crate::optimizer::HUOHUO_LEGAL_LCS.contains(&sim.build(ID_HUOHUO).lightcone_id.as_str()));
            if require_no_qpq {
                assert_ne!(sim.build(ID_HUOHUO).lightcone_id, "21021", "No-QPQ preset must not equip QPQ");
            }

            // 2. Strict 5* Lv15 relic legality + per-char effective rolls <= 40 + single effective sub <= 20
            for aid in [1514u32, 1515, 1512, 1217] {
                let rels: Vec<_> = fsr_opt
                    .relics
                    .iter()
                    .filter(|r| r.equip_avatar == Some(aid))
                    .collect();
                assert_eq!(rels.len(), 6);
                let planar_set = rels
                    .iter()
                    .find(|r| r.relic_id % 10 == 5)
                    .map(|r| r.relic_set_id)
                    .unwrap_or(0);
                let eff_ids = crate::optimizer::effective_sub_ids_for_char(aid, planar_set);
                let mut eff_map = std::collections::BTreeMap::<u32, u32>::new();
                let mut total_eff = 0u32;
                for r in rels {
                    assert_eq!(r.level, Some(15));
                    let subs = r.sub_affixes.as_ref().unwrap();
                    assert_eq!(subs.len(), 4);
                    let sum_c: u32 = subs.iter().map(|s| s.count).sum();
                    let sum_st: u32 = subs.iter().map(|s| s.step).sum();
                    assert_eq!(sum_c, 9);
                    assert_eq!(sum_st, 9);
                    for s in subs {
                        assert!((1..=6).contains(&s.count));
                        assert_eq!(s.step, s.count);
                        if eff_ids.contains(&s.sub_affix_id) {
                            *eff_map.entry(s.sub_affix_id).or_insert(0) += s.count;
                            total_eff += s.count;
                        }
                    }
                }
                assert!(total_eff <= 40, "{} Avatar {} total effective rolls {} > 40", fname, aid, total_eff);
                for (sid, cnt) in eff_map {
                    assert!(cnt <= 20, "{} Avatar {} sub {} total count {} > 20", fname, aid, sid, cnt);
                }
            }

            // 3. Auto AI simulation must significantly beat E6 baseline
            sim.run_auto();
            assert!(
                sim.total_damage > base_sim.total_damage * 1.60 && sim.total_damage > min_auto_dmg,
                "{} should beat E6 baseline ({:.1}) by >60% and >{:.0}, got {:.1}",
                fname,
                base_sim.total_damage,
                min_auto_dmg,
                sim.total_damage
            );
        }
    }

    #[test]
    fn test_gpu_opencl_parity_and_beam_search() {
        use crate::av::UnitKind;
        use std::sync::Arc;

        let t_init = std::time::Instant::now();
        let engine = match crate::gpu::GpuEngine::init() {
            Ok(e) => e,
            Err(err) => {
                panic!("OpenCL GPU init failed on local RTX 4060: {}", err);
            }
        };
        eprintln!(
            "[GPU Test] Device: {} ({} / {}, {} CUs, {} MiB) | init={:.1}ms",
            engine.info.device_name,
            engine.info.platform_name,
            engine.info.platform_version,
            engine.info.compute_units,
            engine.info.vram_mib,
            t_init.elapsed().as_secs_f64() * 1000.0,
        );

        let gd = Arc::new(load_game_data(Path::new("data/game_data.json")).unwrap());
        let configs = [
            "freesr-data/8-cost-freesr-data.json",
            "freesr-data/8-cost-optimized-freesr-data.json",
            "freesr-data/12-cost-optimized-e6-freesr-data.json",
            "freesr-data/12-cost-optimized-e6-noqpq-freesr-data.json",
            "freesr-data/13-cost-optimized-e6-23067-freesr-data.json",
            "freesr-data/13-cost-optimized-e6-23067-noqpq-freesr-data.json",
            "freesr-data/14-cost-optimized-e6-23067-23063-freesr-data.json",
            "freesr-data/14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json",
        ];

        let apply_ops_cpu = |base: &BattleSim, ops: &[crate::optimizer::CombatOp]| -> BattleSim {
            let mut s = base.clone();
            for op in ops {
                match op {
                    crate::optimizer::CombatOp::NextTurn => {
                        let _ = s.advance_to_next_player_turn();
                    }
                    crate::optimizer::CombatOp::StepEvent => {
                        let _ = s.step_to_next_event();
                    }
                    crate::optimizer::CombatOp::Ult(cid, tgt) => {
                        let _ = s.execute_ultimate(cid, tgt.as_deref());
                    }
                    crate::optimizer::CombatOp::Act(ch) => {
                        let _ = s.execute_player_action(*ch);
                    }
                }
            }
            s
        };

        for fname in configs {
            let fsr = load_freesr(Path::new(fname)).unwrap();
            for enemy_count in [1usize, 3usize] {
                let mut cfg = SimConfig::default();
                cfg.enemy_count = enemy_count;
                let init_sim = BattleSim::new_shared(Arc::clone(&gd), &fsr, cfg.clone()).unwrap();

                // Collect exact Auto AI op sequence on CPU
                let mut cpu_sim = init_sim.clone();
                let mut ops: Vec<crate::optimizer::CombatOp> = Vec::new();
                let mut guard = 0usize;
                while !cpu_sim.finished && guard < 1500 {
                    guard += 1;
                    for _ in 0..16 {
                        if let Some((cid, target)) = cpu_sim.ai_pick_ult() {
                            if cpu_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
                                ops.push(crate::optimizer::CombatOp::Ult(cid, target));
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    match cpu_sim.step_to_next_event() {
                        Some((actor, kind)) => {
                            ops.push(crate::optimizer::CombatOp::StepEvent);
                            if kind == UnitKind::Avatar {
                                for _ in 0..16 {
                                    if let Some((cid, target)) = cpu_sim.ai_pick_ult() {
                                        if cpu_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
                                            ops.push(crate::optimizer::CombatOp::Ult(cid, target));
                                        } else {
                                            break;
                                        }
                                    } else {
                                        break;
                                    }
                                }
                                let choice = cpu_sim.ai_pick_action(&actor);
                                if cpu_sim.execute_player_action(choice).is_ok() {
                                    ops.push(crate::optimizer::CombatOp::Act(choice));
                                }
                            }
                        }
                        None => {
                            ops.push(crate::optimizer::CombatOp::StepEvent);
                            break;
                        }
                    }
                }

                // Re-verify via exact prefix CPU replay
                let cpu_replay = apply_ops_cpu(&init_sim, &ops);
                let gpu_ops: Vec<u8> = ops.iter().map(crate::gpu::combat_op_to_gpu_op).collect();

                let params = crate::gpu::pack_team_params(&init_sim);
                let init_state = crate::gpu::pack_sim_state(&init_sim);
                let gpu_states = engine
                    .replay_batch(&params, &init_state, &[gpu_ops.clone()])
                    .unwrap();
                let gs = &gpu_states[0];

                let rel_err = (gs.total_damage - cpu_replay.total_damage).abs()
                    / cpu_replay.total_damage.max(1.0);
                let av_err = (gs.total_av - cpu_replay.total_av).abs();

                eprintln!(
                    "[Parity] {} ({}T): CPU={:.2} (AV={:.2}) vs GPU={:.2} (AV={:.2}) | rel_err={:.3e} | ops={}",
                    fname,
                    enemy_count,
                    cpu_replay.total_damage,
                    cpu_replay.total_av,
                    gs.total_damage,
                    gs.total_av,
                    rel_err,
                    ops.len()
                );

                if rel_err > 1e-6 || av_err > 1e-4 {
                    for (ci, cid) in [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO].iter().enumerate() {
                        let cpu_cd = cpu_replay.damage_by_char.get(*cid).copied().unwrap_or(0.0);
                        let cpu_en = cpu_replay.energies.get(*cid).copied().unwrap_or(0.0);
                        let cpu_av = cpu_replay.queue.get(cid).map(|e| e.current_av).unwrap_or(-1.0);
                        eprintln!(
                            "  char {} CPU dmg={:.2} en={:.2} av={:.2} | GPU dmg={:.2} en={:.2} av={:.2}",
                            cid, cpu_cd, cpu_en, cpu_av, gs.char_damage[ci], gs.energy[ci], gs.unit_av[ci]
                        );
                    }
                    // Batch all prefixes 1..=ops.len() in ONE single GPU kernel launch!
                    let prefixes: Vec<Vec<u8>> = (1..=ops.len()).map(|k| gpu_ops[..k].to_vec()).collect();
                    let g_all = engine.replay_batch(&params, &init_state, &prefixes).unwrap();
                    let mut c_step = init_sim.clone();
                    for k in 1..=ops.len() {
                        match &ops[k - 1] {
                            crate::optimizer::CombatOp::NextTurn => { let _ = c_step.advance_to_next_player_turn(); }
                            crate::optimizer::CombatOp::StepEvent => { let _ = c_step.step_to_next_event(); }
                            crate::optimizer::CombatOp::Ult(cid, tgt) => { let _ = c_step.execute_ultimate(cid, tgt.as_deref()); }
                            crate::optimizer::CombatOp::Act(ch) => { let _ = c_step.execute_player_action(*ch); }
                        }
                        let gk = &g_all[k - 1];
                        let d_err = (gk.total_damage - c_step.total_damage).abs();
                        let a_err = (gk.total_av - c_step.total_av).abs();
                        let mut en_diff = 0.0f64;
                        for (ci, cid) in [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO].iter().enumerate() {
                            en_diff = en_diff.max(
                                (gk.energy[ci] - c_step.energies.get(*cid).copied().unwrap_or(0.0)).abs()
                            );
                        }
                        let mut av_diff = 0.0f64;
                        for (ci, cid) in [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO].iter().enumerate() {
                            av_diff = av_diff.max(
                                (gk.unit_av[ci] - c_step.queue.get(*cid).map(|e| e.current_av).unwrap_or(0.0)).abs()
                            );
                        }
                        if d_err > 0.05 || a_err > 1e-4 || en_diff > 1e-3 || av_diff > 1e-3 || gk.sp != c_step.sp {
                            eprintln!(
                                "  FIRST DIVERGENCE at step {}/{} ({:?}):\n    CPU: dmg={:.2} av={:.4} sp={} fin={} actor={:?} en=[{:.2},{:.2},{:.2},{:.2}] avs=[{:.3},{:.3},{:.3},{:.3}] ch={} notes={} hv={:.2}\n    GPU: dmg={:.2} av={:.4} sp={} fin={} actor={} en=[{:.2},{:.2},{:.2},{:.2}] avs=[{:.3},{:.3},{:.3},{:.3}] ch={} notes={} hv={:.2}",
                                k,
                                ops.len(),
                                ops[k - 1],
                                c_step.total_damage,
                                c_step.total_av,
                                c_step.sp,
                                c_step.finished,
                                c_step.pending_actor,
                                c_step.energies.get(ID_ELLEN).copied().unwrap_or(0.0),
                                c_step.energies.get(ID_ASTRA).copied().unwrap_or(0.0),
                                c_step.energies.get(ID_ROBINS).copied().unwrap_or(0.0),
                                c_step.energies.get(ID_HUOHUO).copied().unwrap_or(0.0),
                                c_step.queue.get(ID_ELLEN).map(|e| e.current_av).unwrap_or(-1.0),
                                c_step.queue.get(ID_ASTRA).map(|e| e.current_av).unwrap_or(-1.0),
                                c_step.queue.get(ID_ROBINS).map(|e| e.current_av).unwrap_or(-1.0),
                                c_step.queue.get(ID_HUOHUO).map(|e| e.current_av).unwrap_or(-1.0),
                                c_step.ellen.charge_points,
                                c_step.buffs.get(ID_ASTRA, "astra_notes").map(|b| b.stacks).unwrap_or(0),
                                c_step.robins.hyper_value,
                                gk.total_damage,
                                gk.total_av,
                                gk.sp,
                                gk.finished,
                                gk.pending_actor,
                                gk.energy[0],
                                gk.energy[1],
                                gk.energy[2],
                                gk.energy[3],
                                gk.unit_av[0],
                                gk.unit_av[1],
                                gk.unit_av[2],
                                gk.unit_av[3],
                                gk.ellen_charge,
                                gk.astra_note_stacks,
                                gk.hyper_value,
                            );
                            if let Some(last_log) = c_step.logs.last() {
                                eprintln!("    CPU last log: AV={:.2} {} {} dmg={:.2}", last_log.av, last_log.actor_name, last_log.skill_name, last_log.total_damage);
                            }
                            break;
                        }
                    }
                }
                assert!(
                    rel_err < 1e-6 && av_err < 1e-4,
                    "GPU vs CPU parity mismatch on {} ({}T): CPU={:.4} vs GPU={:.4} (rel={:.3e}, av_err={:.4})",
                    fname,
                    enemy_count,
                    cpu_replay.total_damage,
                    gs.total_damage,
                    rel_err,
                    av_err
                );
            }
        }

        // Also test GPU Beam Search + 4096-thread GPU Rollout Refine directly on 12-cost-optimized-e6-noqpq-freesr-data.json
        let fsr_noqpq = load_freesr(Path::new("freesr-data/12-cost-optimized-e6-noqpq-freesr-data.json")).unwrap();
        let cfg = SimConfig::default();
        let mut auto_sim = BattleSim::new_shared(Arc::clone(&gd), &fsr_noqpq, cfg.clone()).unwrap();
        auto_sim.run_auto();
        let (best_dmg, best_ops, _best_sim, stats) =
            engine.beam_search_combat(&gd, &fsr_noqpq, &cfg, 256).unwrap();
        let (ref_dmg, _ref_ops, _ref_sim, ref_ms) =
            engine.rollout_refine(&gd, &fsr_noqpq, &cfg, &best_ops, 4096, 20261202).unwrap();
        eprintln!(
            "[GPU Beam-256] Auto={:.1} -> GPU Beam={:.1} (evals={}, kernels={}, elapsed={:.1}ms, parity_err={:.3e}) | Rollout-4096={:.1} ({:.1}ms)",
            auto_sim.total_damage,
            best_dmg,
            stats.total_gpu_evals,
            stats.total_kernel_launches,
            stats.elapsed_ms,
            stats.max_rel_parity_error,
            ref_dmg,
            ref_ms,
        );
        assert!(best_dmg >= auto_sim.total_damage - 1.0);
        assert!(ref_dmg >= best_dmg - 1e-3);
        assert!(stats.max_rel_parity_error < 1e-6);

        // Regression guard: bare default SimConfig (no --policy-from-summary) on 14-cost No-QPQ
        // must automatically discover the tuned conservative-Huohuo basin (>355M) via multi-policy seeding!
        let fsr_14_noqpq = load_freesr(Path::new(
            "freesr-data/14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json",
        ))
        .unwrap();
        let (dmg_14, _ops_14, _sim_14, st_14) = engine
            .beam_search_combat(&gd, &fsr_14_noqpq, &SimConfig::default(), 256)
            .unwrap();
        assert!(
            dmg_14 >= 350_000_000.0,
            "Bare GPU Beam on 14-cost No-QPQ should reach >= 350M via auto multi-policy seeding, got {:.1}",
            dmg_14
        );
        assert!(st_14.max_rel_parity_error < 1e-6);
    }

    #[test]
    fn test_fever_insert_ability_after_ddd_and_special_guest_blocks_ddd() {
        // Real-game verification on optimized-e6-noqpq-freesr-data.json:
        // Steps 1-12:
        //   32.07 AV Huohuo E -> 36.61 AV Astra E -> 40.36 AV RobinS E -> Huohuo Q ->
        //   Astra Q (triggers Fever InsertAbility AFTER DDD OnAfterUseSkill -> Servant enters at 40.36 + 26.99 = 67.35 AV!)
        //   -> RobinS Q on Astra (特邀嘉宾 2 turns) -> Astra A (ticks 2->1) -> Ellen Q -> Astra Extra A (stays 1)
        //   -> Ellen E6 Extra A -> Ellen A -> 50.00 AV Sharkboo -> Astra Q (blocked by 特邀嘉宾 on allies/Servant!)
        // Real game: 晴空乐手 1st turn lands at EXACTLY 67.35 AV (NOT 60.87 AV)!
        let gd = load_game_data(Path::new("data/game_data.json")).unwrap();
        let fsr = load_freesr(Path::new("freesr-data/12-cost-optimized-e6-noqpq-freesr-data.json")).unwrap();
        let mut sim = BattleSim::new(gd, &fsr, SimConfig::default()).unwrap();

        // Step 1: 32.07 Huohuo E
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_HUOHUO));
        sim.execute_player_action(ActionChoice::Skill).unwrap();
        // Step 2: 36.61 Astra E
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_ASTRA));
        sim.execute_player_action(ActionChoice::Skill).unwrap();
        // Step 3: 40.36 RobinS E
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_ROBINS));
        sim.execute_player_action(ActionChoice::Skill).unwrap();
        let fever_av = sim.total_av;
        // Step 4: 40.36 Huohuo Q
        sim.execute_ultimate(ID_HUOHUO, None).unwrap();
        // Step 5: 40.36 Astra Q -> triggers Fever InsertAbility AFTER DDD!
        sim.execute_ultimate(ID_ASTRA, None).unwrap();
        assert!(sim.robins.in_fever, "Astra 1st Ult should trigger Fever");
        let sv_av_after_ult1 = sim
            .queue
            .get(crate::sim::ID_ROBINS_SERVANT)
            .expect("Servant must be in queue")
            .current_av;
        let expected_sv_base_av = 10000.0 / sim.servant_stats().spd;
        assert!(
            (sv_av_after_ult1 - expected_sv_base_av).abs() < 1e-4,
            "Fever InsertAbility runs AFTER DDD OnAfterUseSkill -> Servant must start at full base AV {:.4}, got {:.4}",
            expected_sv_base_av,
            sv_av_after_ult1
        );

        // Step 6: 40.36 RobinS Q -> Astra (特邀嘉宾 2 turns)
        sim.execute_ultimate(ID_ROBINS, Some(ID_ASTRA)).unwrap();
        // Step 7: 40.36 Astra A (ticks 特邀嘉宾 2 -> 1)
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_ASTRA));
        sim.execute_player_action(ActionChoice::Basic).unwrap();
        // Step 8: 40.36 Ellen Q -> Step 9 Astra Extra A (stays 1) -> Step 10 Ellen E6 Extra A -> Step 11 Ellen A
        sim.execute_ultimate(ID_ELLEN, None).unwrap();
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_ASTRA));
        sim.execute_player_action(ActionChoice::Basic).unwrap();
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_ELLEN));
        sim.execute_player_action(ActionChoice::Basic).unwrap();
        assert_eq!(sim.advance_to_next_player_turn().as_deref(), Some(ID_ELLEN));
        sim.execute_player_action(ActionChoice::Basic).unwrap();

        // Advance to 50.00 AV Sharkboo, then Step 12: Astra 2nd Q (still holds 特邀嘉宾!)
        let (ev_uid, _) = sim.step_to_next_event().unwrap();
        assert_eq!(ev_uid, crate::sim::ID_SHARKBOO);
        assert!(
            sim.buffs.has_key("robins_special_guest", ID_ASTRA),
            "Astra must still hold 特邀嘉宾 at 50.00 AV after 1 normal turn + 1 extra turn"
        );
        let sv_av_before_ult2 = sim.queue.get(crate::sim::ID_ROBINS_SERVANT).unwrap().current_av;
        sim.execute_ultimate(ID_ASTRA, None).unwrap();
        let sv_av_after_ult2 = sim.queue.get(crate::sim::ID_ROBINS_SERVANT).unwrap().current_av;
        assert!(
            (sv_av_after_ult2 - sv_av_before_ult2).abs() < 1e-6,
            "特邀嘉宾 must block Astra's DDD from advancing Servant ({:.4} -> {:.4})",
            sv_av_before_ult2,
            sv_av_after_ult2
        );

        // Next event is 晴空乐手's 1st turn -> must land at 40.36 + 26.99 = 67.35 AV (matching real game 67.35!)
        let (sv_uid, _) = sim.step_to_next_event().unwrap();
        assert_eq!(sv_uid, crate::sim::ID_ROBINS_SERVANT);
        assert!(
            (sim.total_av - (fever_av + expected_sv_base_av)).abs() < 1e-3
                && (sim.total_av - 67.35).abs() < 0.02,
            "Real-game parity: 晴空乐手 1st turn must land at 67.35 AV, got {:.4} AV",
            sim.total_av
        );
    }

    #[test]
    fn test_gold_calculator_rules_and_astra_gilgamesh_parity() {
        use crate::gold::{
            apply_cost_prefix_to_path, calculate_gold, calculate_gold_with_classifiers,
            format_gold_title, parse_cost_prefix, CharGoldCategory, GoldCalculationInput,
            LcGoldCategory,
        };

        let member = |cid: u32, eidolon: u32, lc: Option<u32>, s: u32| GoldCalculationInput {
            cid,
            eidolon,
            lightcone_id: lc,
            superimposition: s,
        };

        // 1. Gilgamesh (1509) & Astra Yao (1515): free base copy (gold = eidolon, hidden = eidolon), sig LC = S gold
        for e in 0..=6 {
            let g_gil = calculate_gold(&[member(1509, e, None, 0)]);
            let g_astra = calculate_gold(&[member(1515, e, None, 0)]);
            assert_eq!(g_gil.gold_count, e);
            assert_eq!(g_gil.hidden_gold, e);
            assert_eq!(g_gil.permanent_gold, 0);
            assert_eq!(g_gil.hidden_gold_delta, 0);
            assert_eq!(g_astra, g_gil, "Astra (1515) E{} must match Gilgamesh (1509)", e);
        }
        for s in 1..=5 {
            let g_gil_lc = calculate_gold(&[member(1509, 0, Some(23062), s)]);
            let g_astra_lc = calculate_gold(&[member(1515, 0, Some(23067), s)]);
            assert_eq!(g_gil_lc.gold_count, s);
            assert_eq!(g_gil_lc.hidden_gold, s);
            assert_eq!(g_astra_lc, g_gil_lc);
        }

        // 2. aha-website gold-rules.md official verification table
        // 11景11日00鸟10藿 (鸟=知更鸟·晴歌 1512): raw 9, hidden 5
        let r1 = calculate_gold(&[
            member(1204, 1, Some(23010), 1),
            member(1313, 1, Some(23034), 1),
            member(1512, 0, None, 0),
            member(1217, 1, None, 0),
        ]);
        assert_eq!((r1.gold_count, r1.hidden_gold, r1.hidden_gold_delta), (9, 5, 4));
        assert_eq!(r1.display, "5(9)金");

        // 11景00花00鸟10藿: raw 7, hidden 3
        let r2 = calculate_gold(&[
            member(1204, 1, Some(23010), 1),
            member(1306, 0, None, 0),
            member(1512, 0, None, 0),
            member(1217, 1, None, 0),
        ]);
        assert_eq!((r2.gold_count, r2.hidden_gold, r2.hidden_gold_delta), (7, 3, 4));

        // 1魂景元 + 1魂丹恒·饮月: raw 4, hidden 2 (2 shared gift deductions)
        let r3 = calculate_gold(&[member(1204, 1, None, 0), member(1213, 1, None, 0)]);
        assert_eq!((r3.gold_count, r3.hidden_gold), (4, 2));

        // 单个1魂黄泉同时触发两次赠送: raw 2, hidden 0
        let r4 = calculate_gold(&[member(1308, 1, None, 0)]);
        assert_eq!((r4.gold_count, r4.hidden_gold), (2, 0));

        // 0魂景元的赠送减免不扣专武: raw 2, hidden 1
        let r5 = calculate_gold(&[member(1204, 0, Some(23010), 1)]);
        assert_eq!((r5.gold_count, r5.hidden_gold), (2, 1));

        // 1魂 Archer + 叠影3「于夜色中」(23001 商店光锥): raw 5, hidden 0
        let r6 = calculate_gold(&[member(1015, 1, Some(23001), 3)]);
        assert_eq!((r6.gold_count, r6.hidden_gold, r6.hidden_gold_delta), (5, 0, 5));

        // 2魂砂金 + 0魂丹恒·腾荒: raw 3, hidden 2
        let r7 = calculate_gold(&[member(1304, 2, None, 0), member(1414, 0, None, 0)]);
        assert_eq!((r7.gold_count, r7.hidden_gold), (3, 2));

        // Permanent, golden, herta_shop, free LC, shop LC, gift LC synthetic test (from gold-calculator.spec.ts)
        let r8 = calculate_gold_with_classifiers(
            &[
                member(10, 0, Some(20), 5),
                member(11, 2, Some(21), 2),
                member(12, 2, Some(22), 3),
                member(10, 0, Some(23), 1),
            ],
            |cid| match cid {
                10 | 11 => Some(CharGoldCategory::Gift),
                12 => Some(CharGoldCategory::CollabGift),
                _ => None,
            },
            |lc| match lc {
                20 => Some(LcGoldCategory::Free),
                21 => Some(LcGoldCategory::Shop),
                22 => Some(LcGoldCategory::Gift),
                23 => Some(LcGoldCategory::Limited),
                _ => None,
            },
        );
        assert_eq!(
            (r8.gold_count, r8.hidden_gold, r8.permanent_gold, r8.hidden_gold_delta),
            (14, 9, 5, 5)
        );

        // Cost prefix helpers
        assert_eq!(format_gold_title(10, 8), "8(10)金");
        assert_eq!(format_gold_title(8, 8), "8金");
        assert_eq!(parse_cost_prefix("13-cost-optimized-e6-23067-noqpq-freesr-data.json"), Some(13));
        assert_eq!(parse_cost_prefix("freesr-data.json"), None);
        assert_eq!(
            apply_cost_prefix_to_path(Path::new("freesr-data/optimized-e6.json"), 12),
            Path::new("freesr-data/12-cost-optimized-e6.json")
        );
        assert_eq!(
            apply_cost_prefix_to_path(Path::new("freesr-data/99-cost-optimized-e6.json"), 13),
            Path::new("freesr-data/13-cost-optimized-e6.json")
        );
    }

    #[test]
    fn test_all_freesr_data_cost_prefixes_match_calculated_gold() {
        use crate::gold::{calculate_gold_from_freesr, parse_cost_prefix};
        use std::collections::BTreeMap;

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let fsr_dir = root.join("freesr-data");
        let team_cids = [1514u32, 1515, 1512, 1217];

        let mut checked = 0usize;
        for entry in std::fs::read_dir(&fsr_dir).expect("read freesr-data dir") {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let fname = path.file_name().unwrap().to_str().unwrap();
            let prefix_cost = parse_cost_prefix(fname).unwrap_or_else(|| {
                panic!("freesr-data file `{}` must start with `<N>-cost-` prefix", fname)
            });

            let fsr = load_freesr(&path).unwrap();
            let gold_fsr = calculate_gold_from_freesr(&fsr, &team_cids, &BTreeMap::new());
            let sim = BattleSim::new(gd.clone(), &fsr, SimConfig::default()).unwrap();
            let gold_sim = sim.build_report().gold;

            assert_eq!(gold_fsr, gold_sim, "Gold mismatch between freesr and sim on {}", fname);
            assert_eq!(
                prefix_cost, gold_fsr.hidden_gold,
                "Filename prefix `{}-cost` does not match calculated hidden_gold `{}` ({}) for {}",
                prefix_cost, gold_fsr.hidden_gold, gold_fsr.display, fname
            );
            checked += 1;
        }
        assert!(checked >= 8, "Expected at least 8 freesr-data presets, checked {}", checked);
    }

    #[test]
    fn test_lc_23063_mechanics_and_aura_persistence() {
        let gd = load_game_data(Path::new("data/game_data.json")).unwrap();
        let fsr_14 = load_freesr(Path::new("freesr-data/14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json")).unwrap();
        let mut fsr_no23063 = fsr_14.clone();
        for lc in &mut fsr_no23063.lightcones {
            if lc.equip_avatar == Some(1512) {
                lc.item_id = 21054; // 愿旅程永远坦然 (no SPD aura)
                lc.rank = Some(5);
            }
        }

        let sim_no = BattleSim::new(gd.clone(), &fsr_no23063, SimConfig::default()).unwrap();
        let mut sim_14 = BattleSim::new(gd, &fsr_14, SimConfig::default()).unwrap();

        // 1. LC 23063 S1 equipped on RobinS -> battle-start 新声 buff active (2 turns) & team +20% white-base SPD
        assert_eq!(sim_14.build(ID_ROBINS).lightcone_id, "23063");
        assert_eq!(sim_14.build(ID_ROBINS).lightcone_rank, 1);
        assert!(sim_14.buffs.has_key("lc_23063_new_voice", ID_ROBINS));
        assert!(sim_14.buffs.has_key("lc_23063_new_voice_team", ID_ELLEN));
        assert!(sim_14.buffs.has_key("lc_23063_new_voice_team", ID_ROBINS));

        // 2. Ellen gets exact +20% white-base SPD from 新声 vs identical relics without 23063
        let ellen_base_spd = sim_14.build(ID_ELLEN).base_stats.spd_base;
        let ellen_spd_no = sim_no.final_stats(ID_ELLEN).spd;
        let ellen_spd_14 = sim_14.final_stats(ID_ELLEN).spd;
        assert!(
            ((ellen_spd_14 - ellen_spd_no) - ellen_base_spd * 0.20).abs() < 1e-4,
            "LC 23063 S1 新声 should grant exact +20% base SPD ({:.2}) to Ellen, got {:.4}",
            ellen_base_spd * 0.20,
            ellen_spd_14 - ellen_spd_no
        );

        // 3. Wave-start +30% advance stacks with RobinS technique +20% -> RobinS starts at 50% gauge
        let rb_spd = sim_14.final_stats(ID_ROBINS).spd;
        let rb_av = sim_14.queue.get(ID_ROBINS).unwrap().current_av;
        let expected_av = 5000.0 / rb_spd;
        assert!(
            (rb_av - expected_av).abs() < 0.05,
            "RobinS with 23063 S1 + technique should start at 50% gauge ({:.3} AV), got {:.3} AV",
            expected_av,
            rb_av
        );

        // 4. Advance to RobinS E -> Huohuo E -> Huohuo Q -> RobinS Q (verify +1 SP from 23063!)
        assert_eq!(sim_14.advance_to_next_player_turn().as_deref(), Some(ID_ROBINS));
        sim_14.execute_player_action(ActionChoice::Skill).unwrap();
        assert!(sim_14.buffs.has_key("lc_23063_new_voice", ID_ROBINS));
        assert_eq!(sim_14.advance_to_next_player_turn().as_deref(), Some(ID_HUOHUO));
        sim_14.execute_player_action(ActionChoice::Skill).unwrap();
        sim_14.execute_ultimate(ID_HUOHUO, None).unwrap();
        let sp_before_rb_ult = sim_14.sp;
        sim_14.execute_ultimate(ID_ROBINS, Some(ID_ELLEN)).unwrap();
        assert_eq!(
            sim_14.sp,
            (sp_before_rb_ult + 1).min(5),
            "LC 23063 should recover +1 SP after RobinS Ultimate"
        );
        // 5. Ellen enhanced basic triggers Fever -> 新声 persists and grants +20% white-base SPD to 晴空乐手!
        assert_eq!(sim_14.advance_to_next_player_turn().as_deref(), Some(ID_ELLEN));
        sim_14.execute_player_action(ActionChoice::Basic).unwrap();
        assert!(sim_14.robins.in_fever, "Ellen attack should enter Fever");
        assert!(sim_14.buffs.has_key("lc_23063_new_voice", ID_ROBINS));
        assert!(sim_14.servant_stats().spd > 350.0, "Servant should receive +20% 新声 SPD in Fever (got {:.2})", sim_14.servant_stats().spd);
    }

    #[test]
    fn test_optimized_e6_23067_23063_freesr_legality_and_performance() {
        let gd = load_game_data(Path::new("data/game_data.json")).unwrap();
        let base_fsr = load_freesr(Path::new("freesr-data/8-cost-freesr-data.json")).unwrap();
        let mut base_cfg = SimConfig::default();
        base_cfg.rank_overrides.insert(ID_ELLEN.to_string(), 6);
        let mut base_sim = BattleSim::new(gd.clone(), &base_fsr, base_cfg).unwrap();
        base_sim.run_auto();

        let cases = [
            ("freesr-data/14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json", true, 300_000_000.0),
            ("freesr-data/14-cost-optimized-e6-23067-23063-freesr-data.json", false, 280_000_000.0),
        ];

        for (fname, require_no_qpq, min_auto_dmg) in cases {
            let fsr_opt = load_freesr(Path::new(fname)).unwrap();
            assert_eq!(
                fsr_opt.battle_config, base_fsr.battle_config,
                "{} must carry identical battle_config as 8-cost-freesr-data.json",
                fname
            );
            let mut sim = BattleSim::new(gd.clone(), &fsr_opt, SimConfig::default()).unwrap();

            assert_eq!(sim.build(ID_ELLEN).rank, 6);
            assert_eq!(sim.build(ID_ELLEN).lightcone_id, crate::optimizer::ELLEN_LOCKED_LC);
            assert_eq!(sim.build(ID_ELLEN).lightcone_rank, 1);
            assert_eq!(sim.build(ID_ASTRA).lightcone_id, crate::optimizer::ASTRA_SIG_LC);
            assert_eq!(sim.build(ID_ASTRA).lightcone_rank, 1);
            assert_eq!(sim.build(ID_ROBINS).lightcone_id, crate::optimizer::ROBINS_SIG_LC);
            assert_eq!(sim.build(ID_ROBINS).lightcone_rank, 1);
            assert!(crate::optimizer::HUOHUO_LEGAL_LCS.contains(&sim.build(ID_HUOHUO).lightcone_id.as_str()));
            if require_no_qpq {
                assert_ne!(sim.build(ID_HUOHUO).lightcone_id, "21021");
            } else {
                assert_eq!(sim.build(ID_HUOHUO).lightcone_id, "21021");
            }

            for aid in [1514u32, 1515, 1512, 1217] {
                let rels: Vec<_> = fsr_opt
                    .relics
                    .iter()
                    .filter(|r| r.equip_avatar == Some(aid))
                    .collect();
                assert_eq!(rels.len(), 6);
                let planar_set = rels
                    .iter()
                    .find(|r| r.relic_id % 10 == 5)
                    .map(|r| r.relic_set_id)
                    .unwrap_or(0);
                let eff_ids = crate::optimizer::effective_sub_ids_for_char(aid, planar_set);
                let mut eff_map = std::collections::BTreeMap::<u32, u32>::new();
                let mut total_eff = 0u32;
                for r in rels {
                    assert_eq!(r.level, Some(15));
                    let subs = r.sub_affixes.as_ref().unwrap();
                    assert_eq!(subs.len(), 4);
                    let sum_c: u32 = subs.iter().map(|s| s.count).sum();
                    let sum_st: u32 = subs.iter().map(|s| s.step).sum();
                    assert_eq!(sum_c, 9);
                    assert_eq!(sum_st, 9);
                    for s in subs {
                        assert!((1..=6).contains(&s.count));
                        assert_eq!(s.step, s.count);
                        if eff_ids.contains(&s.sub_affix_id) {
                            *eff_map.entry(s.sub_affix_id).or_insert(0) += s.count;
                            total_eff += s.count;
                        }
                    }
                }
                assert!(total_eff <= 40, "{} Avatar {} total effective rolls {} > 40", fname, aid, total_eff);
                for (sid, cnt) in eff_map {
                    assert!(cnt <= 20, "{} Avatar {} sub {} total count {} > 20", fname, aid, sid, cnt);
                }
            }

            sim.run_auto();
            let rep = sim.build_report();
            assert_eq!(rep.gold.hidden_gold, 14);
            assert_eq!(rep.gold.gold_count, 16);
            assert!(
                sim.total_damage > base_sim.total_damage * 1.75 && sim.total_damage > min_auto_dmg,
                "{} should beat E6 baseline ({:.1}) by >75% and >{:.0}, got {:.1}",
                fname,
                base_sim.total_damage,
                min_auto_dmg,
                sim.total_damage
            );
        }
    }

    #[test]
    fn test_astra_4755_e2_and_ult_field_order() {
        use crate::av::UnitKind;
        use crate::sim::{ID_ASTRA, ID_ELLEN};

        // 1. Verify 4.7.55 game_data.json Astra E2 params = [0.12, 0.04, 0.4]
        let mut cfg_e1 = SimConfig::default();
        cfg_e1.rank_overrides.insert(ID_ASTRA.to_string(), 1);
        let mut sim_e1 = load_default_sim(cfg_e1);
        assert_eq!(
            sim_e1.gd().characters[ID_ASTRA].rank_params(2),
            &[0.12, 0.04, 0.4]
        );

        let mut cfg_e2 = SimConfig::default();
        cfg_e2.rank_overrides.insert(ID_ASTRA.to_string(), 2);
        let mut sim_e2 = load_default_sim(cfg_e2);

        // Set identical 5 stacks of 【切分音】 on both E1 and E2 (with Servant summoned)
        sim_e1.robins.servant_alive = true;
        sim_e2.robins.servant_alive = true;
        sim_e1.buffs.remove_all_by_key("astra_music_note_host");
        sim_e2.buffs.remove_all_by_key("astra_music_note_host");
        sim_e1.astra_add_music_notes(5);
        sim_e2.astra_add_music_notes(5);
        sim_e1.refresh_dynamic_buffs();
        sim_e2.refresh_dynamic_buffs();

        // Check Ellen stats at 5 stacks: +20% CDMG at E2, basic_dmg_bonus = +25%, dmg_bonus unchanged (A6 only)
        let e1_ellen = sim_e1.final_stats(ID_ELLEN);
        let e2_ellen = sim_e2.final_stats(ID_ELLEN);
        assert!(
            ((e2_ellen.crit_dmg - e1_ellen.crit_dmg) - 0.20).abs() < 1e-6,
            "4.7.55 E2 should grant +20% CDMG at 5 切分音 stacks, got delta {}",
            e2_ellen.crit_dmg - e1_ellen.crit_dmg
        );
        assert!(
            (e2_ellen.basic_dmg_bonus - e1_ellen.basic_dmg_bonus).abs() < 1e-6,
            "4.7.55 E2 should keep 切分音 on basic_dmg_bonus only (E1={}, E2={})",
            e1_ellen.basic_dmg_bonus,
            e2_ellen.basic_dmg_bonus
        );
        assert!(
            (e2_ellen.dmg_bonus - e1_ellen.dmg_bonus).abs() < 1e-6,
            "4.7.55 E2 must NOT move 切分音 to all-type dmg_bonus (E1={}, E2={})",
            e1_ellen.dmg_bonus,
            e2_ellen.dmg_bonus
        );

        // Check Skill02 +12% extra ATK transfer at E2
        let astra_non_conv = sim_e2.final_stats(ID_ASTRA).atk_non_convert;
        assert!(
            ((e2_ellen.atk - e1_ellen.atk) - astra_non_conv * 0.12).abs() < 1e-4,
            "4.7.55 E2 should still add +12% Astra non-convert ATK transfer"
        );

        // Check RobinS Servant (晴空乐手) also receives +20% CDMG at 5 stacks
        let e1_serv = sim_e1.servant_stats();
        let e2_serv = sim_e2.servant_stats();
        assert!(
            ((e2_serv.crit_dmg - e1_serv.crit_dmg) - 0.20).abs() < 1e-6,
            "4.7.55 E2 should grant +20% CDMG to memosprite 晴空乐手, got delta {}",
            e2_serv.crit_dmg - e1_serv.crit_dmg
        );

        // Push to 10 stacks -> verify +40% CDMG cap
        sim_e1.astra_add_music_notes(10);
        sim_e2.astra_add_music_notes(10);
        sim_e1.refresh_dynamic_buffs();
        sim_e2.refresh_dynamic_buffs();
        let e1_ellen10 = sim_e1.final_stats(ID_ELLEN);
        let e2_ellen10 = sim_e2.final_stats(ID_ELLEN);
        assert!(
            ((e2_ellen10.crit_dmg - e1_ellen10.crit_dmg) - 0.40).abs() < 1e-6,
            "4.7.55 E2 should cap at +40% CDMG at 10 切分音 stacks, got delta {}",
            e2_ellen10.crit_dmg - e1_ellen10.crit_dmg
        );

        // 2. Verify 4.7.55 Astra Ult deploys Field BEFORE Ult AoE damage (vuln +32% and E6 +20% RES PEN)
        let mut cfg_e6 = SimConfig::default();
        cfg_e6.rank_overrides.insert(ID_ASTRA.to_string(), 6);
        let mut sim_ult = load_default_sim(cfg_e6);
        assert!(!sim_ult.buffs.has_key("astra_ult_field", ID_ASTRA));
        sim_ult.energies.insert(ID_ASTRA.to_string(), 240.0);
        sim_ult.astra_cast_ult();
        let ult_log = sim_ult
            .logs
            .iter()
            .find(|l| l.actor_id == ID_ASTRA && l.skill_name == "星夜的安可曲")
            .expect("Astra ult log");
        let ult_hit = ult_log.hits.first().expect("Astra ult hit");
        // Ult Lv12 (E5+2) grants +35.2% vuln; enemy starts with 0 vuln before Ult
        let expected_vuln = sim_ult.gd().characters[ID_ASTRA]
            .skill_params("151503", sim_ult.build(ID_ASTRA).skill_levels.ultra)
            .get(2)
            .copied()
            .unwrap_or(0.32);
        assert!(
            ult_hit.breakdown.vuln_zone >= 1.0 + expected_vuln - 1e-6,
            "4.7.55 Astra Ult must deploy Field BEFORE damage (expected vuln_zone >= {:.4}, got {:.4})",
            1.0 + expected_vuln,
            ult_hit.breakdown.vuln_zone
        );
        // E6 +20% RES PEN + RobinS E2 +18% RES PEN = 38% -> res_zone = 1.38
        assert!(
            (ult_hit.breakdown.res_zone - 1.38).abs() < 1e-6,
            "4.7.55 Astra E6 Ult must benefit from its own Field +20% RES PEN (expected 1.38, got {})",
            ult_hit.breakdown.res_zone
        );

        // 3. Verify CPU-GPU OpenCL parity specifically with Astra E2 enabled!
        if let Ok(engine) = crate::gpu::GpuEngine::init() {
            let mut cfg_gpu = SimConfig::default();
            cfg_gpu.rank_overrides.insert(ID_ASTRA.to_string(), 2);
            let init_sim = load_default_sim(cfg_gpu);
            let mut cpu_sim = init_sim.clone();
            let mut ops: Vec<crate::optimizer::CombatOp> = Vec::new();
            let mut guard = 0usize;
            while !cpu_sim.finished && guard < 1500 {
                guard += 1;
                for _ in 0..16 {
                    if let Some((cid, target)) = cpu_sim.ai_pick_ult() {
                        if cpu_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
                            ops.push(crate::optimizer::CombatOp::Ult(cid, target));
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                match cpu_sim.step_to_next_event() {
                    Some((actor, kind)) => {
                        ops.push(crate::optimizer::CombatOp::StepEvent);
                        if kind == UnitKind::Avatar {
                            for _ in 0..16 {
                                if let Some((cid, target)) = cpu_sim.ai_pick_ult() {
                                    if cpu_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
                                        ops.push(crate::optimizer::CombatOp::Ult(cid, target));
                                    } else {
                                        break;
                                    }
                                } else {
                                    break;
                                }
                            }
                            let choice = cpu_sim.ai_pick_action(&actor);
                            if cpu_sim.execute_player_action(choice).is_ok() {
                                ops.push(crate::optimizer::CombatOp::Act(choice));
                            }
                        }
                    }
                    None => {
                        ops.push(crate::optimizer::CombatOp::StepEvent);
                        break;
                    }
                }
            }
            let gpu_ops: Vec<u8> = ops.iter().map(crate::gpu::combat_op_to_gpu_op).collect();
            let params = crate::gpu::pack_team_params(&init_sim);
            let init_state = crate::gpu::pack_sim_state(&init_sim);
            let gs = &engine.replay_batch(&params, &init_state, &[gpu_ops]).unwrap()[0];
            let rel_err = (gs.total_damage - cpu_sim.total_damage).abs() / cpu_sim.total_damage.max(1.0);
            assert!(
                rel_err < 1e-6,
                "4.7.55 Astra E2 CPU ({:.2}) vs GPU ({:.2}) parity diverged: rel_err={:.3e}",
                cpu_sim.total_damage,
                gs.total_damage,
                rel_err
            );
        }
    }

    #[test]
    fn test_saved_rotation_build_overwrite_policies_and_replay_parity() {
        use crate::optimizer::{beam_search_combat, replay_ops};
        use crate::rotation::{
            build_saved_rotation, freesr_path_for_rotation, load_saved_rotation,
            rotation_path_for_freesr, save_rotation_to_path, RotationSearchMeta, SaveOutcome,
            SavePolicy,
        };
        use crate::types::QpqMode;
        use std::sync::Arc;

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = Arc::new(load_game_data(&root.join("data").join("game_data.json")).unwrap());
        let fsr_path = root.join("freesr-data").join("8-cost-freesr-data.json");
        let fsr = load_freesr(&fsr_path).unwrap();
        let cfg = SimConfig::default();

        // Path pairing preserves exact filename
        let rot_dir = std::env::temp_dir().join("hsr_sim_rot_policy_test");
        let _ = std::fs::remove_dir_all(&rot_dir);
        let rot_path = rotation_path_for_freesr(&rot_dir, &fsr_path);
        assert_eq!(
            rot_path.file_name().unwrap(),
            fsr_path.file_name().unwrap(),
            "Rotation filename must exactly match freesr-data filename"
        );
        assert_eq!(
            freesr_path_for_rotation(&root.join("freesr-data"), &rot_path),
            fsr_path
        );

        let mut auto_sim = BattleSim::new_shared(Arc::clone(&gd), &fsr, cfg.clone()).unwrap();
        auto_sim.run_auto();
        let (dmg, ops, best_sim) = beam_search_combat(&gd, &fsr, &cfg, 8);
        let rep = best_sim.build_report();
        let saved = build_saved_rotation(
            "8-cost-freesr-data.json",
            "gpu-beam",
            auto_sim.total_damage,
            RotationSearchMeta {
                backend: "cpu".to_string(),
                beam_width: 8,
                rollouts: 0,
                op_count: ops.len(),
            },
            &rep,
            ops,
        );

        // Verify techniques & distilled player actions
        assert_eq!(saved.pre_battle_techniques.len(), 4);
        assert!(saved.pre_battle_techniques[0].contains("知更鸟•晴歌"));
        assert!(saved.pre_battle_techniques[1].contains("藿藿"));
        assert!(saved.pre_battle_techniques[2].contains("艾莲"));
        assert!(saved.pre_battle_techniques[3].contains("耀嘉音"));
        assert!(!saved.player_actions.is_empty());
        for act in &saved.player_actions {
            assert!(
                matches!(
                    act.action_kind.as_str(),
                    "basic" | "enhanced_basic" | "skill" | "ultra"
                ),
                "Unexpected non-player action_kind in player_actions: {}",
                act.action_kind
            );
            assert!(!act.skill_name.contains("(秘技)"));
            assert!(!act.skill_name.contains("(自动战技)"));
            assert!(!act.skill_name.contains("(零号连线"));
        }

        // First write succeeds
        let out1 =
            save_rotation_to_path(&rot_path, &saved, SavePolicy::KeepBestForSameConditions).unwrap();
        assert!(matches!(out1, SaveOutcome::Written { previous_damage: None, .. }));

        // Round-trip load & exact CPU replay parity
        let loaded = load_saved_rotation(&rot_path).unwrap();
        let replayed = replay_ops(&gd, &fsr, &loaded.config, &loaded.ops).unwrap();
        assert!(
            (replayed.total_damage - dmg).abs() < 1e-4,
            "Saved rotation replay mismatch: {} vs {}",
            replayed.total_damage,
            dmg
        );

        // Lower score under same battle conditions (even with different QPQ mode) must be kept!
        let mut lower = loaded.clone();
        lower.total_damage -= 1000.0;
        lower.config.qpq_mode = QpqMode::LowestEnergyRatio;
        let out2 =
            save_rotation_to_path(&rot_path, &lower, SavePolicy::KeepBestForSameConditions).unwrap();
        assert!(matches!(out2, SaveOutcome::KeptExisting { .. }));

        // Higher score under same battle conditions overwrites
        let mut higher = loaded.clone();
        higher.total_damage += 5000.0;
        let out3 =
            save_rotation_to_path(&rot_path, &higher, SavePolicy::KeepBestForSameConditions).unwrap();
        assert!(matches!(out3, SaveOutcome::Written { previous_damage: Some(_), .. }));

        // Different battle conditions (3 enemies) overwrites even if lower damage
        let mut diff_cond = lower.clone();
        diff_cond.config.enemy_count = 3;
        let out4 =
            save_rotation_to_path(&rot_path, &diff_cond, SavePolicy::KeepBestForSameConditions)
                .unwrap();
        assert!(matches!(out4, SaveOutcome::Written { previous_damage: Some(_), .. }));

        // AlwaysOverwrite always writes regardless of damage (used by `optimize --out-freesr`)
        let mut lower2 = diff_cond.clone();
        lower2.total_damage -= 50000.0;
        let out5 =
            save_rotation_to_path(&rot_path, &lower2, SavePolicy::AlwaysOverwrite).unwrap();
        assert!(matches!(out5, SaveOutcome::Written { previous_damage: Some(_), .. }));

        let _ = std::fs::remove_dir_all(&rot_dir);
    }

    #[test]
    fn test_all_saved_rotations_match_freesr_and_replay_exact() {
        use crate::optimizer::replay_ops;
        use crate::rotation::{freesr_path_for_rotation, load_saved_rotation};

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let rot_dir = root.join("rotations");
        if !rot_dir.exists() {
            return;
        }
        let gd = load_game_data(&root.join("data").join("game_data.json")).unwrap();
        let fsr_dir = root.join("freesr-data");

        for entry in std::fs::read_dir(&rot_dir).expect("read rotations dir") {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let fname = path.file_name().unwrap().to_str().unwrap();
            let paired_freesr = freesr_path_for_rotation(&fsr_dir, &path);
            assert!(
                paired_freesr.exists(),
                "Saved rotation `{}` must match an existing file in freesr-data/ (`{}`)",
                fname,
                paired_freesr.display()
            );

            let rot = load_saved_rotation(&path).unwrap();
            assert_eq!(
                rot.freesr_file, fname,
                "Rotation `{}` internal freesr_file field `{}` must match filename",
                fname, rot.freesr_file
            );
            assert!(
                !rot.player_actions.is_empty() && !rot.ops.is_empty(),
                "Rotation `{}` must have non-empty player_actions and ops",
                fname
            );

            let fsr = load_freesr(&paired_freesr).unwrap();
            let replayed = replay_ops(&gd, &fsr, &rot.config, &rot.ops).unwrap_or_else(|e| {
                panic!("Rotation `{}` failed to replay cleanly: {}", fname, e)
            });
            let diff = (replayed.total_damage - rot.total_damage).abs();
            assert!(
                diff < 1e-2,
                "Rotation `{}` replay damage ({:.2}) diverged from recorded ({:.2}), diff={:.4}",
                fname,
                replayed.total_damage,
                rot.total_damage,
                diff
            );
        }
    }

    #[test]
    fn test_lc_24000_fall_of_an_aeon_cpu_and_gpu_parity() {
        use crate::av::UnitKind;
        use std::sync::Arc;

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = Arc::new(load_game_data(&root.join("data").join("game_data.json")).unwrap());
        let mut fsr = load_freesr(&root.join("freesr-data").join("8-cost-freesr-data.json")).unwrap();
        for lc in &mut fsr.lightcones {
            if lc.equip_avatar == Some(1514) {
                lc.item_id = 24000;
                lc.rank = Some(5);
            }
        }

        let init_sim = BattleSim::new_shared(Arc::clone(&gd), &fsr, SimConfig::default()).unwrap();
        assert_eq!(init_sim.build(ID_ELLEN).lightcone_id, "24000");
        assert_eq!(init_sim.build(ID_ELLEN).lightcone_rank, 5);
        assert_eq!(init_sim.build_report().gold.hidden_gold, 7);
        // Permanent full-uptime +24% DMG buff active at battle start, plus 1/4 ATK stack from Ellen Technique
        assert!(init_sim.buffs.has_key("lc_24000_break_dmg", ID_ELLEN));
        assert_eq!(init_sim.buffs.stacks_of("lc_24000_atk", ID_ELLEN), 1);

        let mut cpu_sim = init_sim.clone();
        let mut ops: Vec<crate::optimizer::CombatOp> = Vec::new();
        let mut guard = 0usize;
        while !cpu_sim.finished && guard < 1500 {
            guard += 1;
            for _ in 0..16 {
                if let Some((cid, target)) = cpu_sim.ai_pick_ult() {
                    if cpu_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
                        ops.push(crate::optimizer::CombatOp::Ult(cid, target));
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            match cpu_sim.step_to_next_event() {
                Some((actor, kind)) => {
                    ops.push(crate::optimizer::CombatOp::StepEvent);
                    if kind == UnitKind::Avatar {
                        for _ in 0..16 {
                            if let Some((cid, target)) = cpu_sim.ai_pick_ult() {
                                if cpu_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
                                    ops.push(crate::optimizer::CombatOp::Ult(cid, target));
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                        let choice = cpu_sim.ai_pick_action(&actor);
                        if cpu_sim.execute_player_action(choice).is_ok() {
                            ops.push(crate::optimizer::CombatOp::Act(choice));
                        }
                    }
                }
                None => {
                    ops.push(crate::optimizer::CombatOp::StepEvent);
                    break;
                }
            }
        }
        cpu_sim.finish_pending_turn_end();
        assert_eq!(cpu_sim.buffs.stacks_of("lc_24000_atk", ID_ELLEN), 4);

        // Verify exact CPU-GPU OpenCL parity on LC 24000 S5!
        if let Ok(engine) = crate::gpu::GpuEngine::init() {
            let gpu_ops: Vec<u8> = ops.iter().map(crate::gpu::combat_op_to_gpu_op).collect();
            let params = crate::gpu::pack_team_params(&init_sim);
            let init_state = crate::gpu::pack_sim_state(&init_sim);
            let gs = &engine.replay_batch(&params, &init_state, &[gpu_ops]).unwrap()[0];
            let rel_err = (gs.total_damage - cpu_sim.total_damage).abs() / cpu_sim.total_damage.max(1.0);
            assert!(
                rel_err < 1e-6,
                "LC 24000 S5 CPU ({:.2}) vs GPU ({:.2}) parity diverged: rel_err={:.3e}",
                cpu_sim.total_damage,
                gs.total_damage,
                rel_err
            );
        }
    }

    #[test]
    fn test_nn_model_roundtrip_and_dataset_layout() {
        assert_eq!(std::mem::size_of::<crate::nn::SampleRecord>(), 480);
        let m = crate::nn::NnModel::new_random(424242);
        let tmp = std::env::temp_dir().join("test_hsrnn_roundtrip.hsrnn");
        m.save(&tmp).expect("save hsrnn");
        let loaded = crate::nn::NnModel::load(&tmp).expect("load hsrnn");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(m.team_weights, loaded.team_weights);
        assert_eq!(m.state_weights, loaded.state_weights);
    }

    #[test]
    fn test_nn_cpu_opencl_forward_and_search_parity() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let gd = std::sync::Arc::new(load_game_data(&root.join("data").join("game_data.json")).unwrap());
        let fsr = load_freesr(&root.join("freesr-data").join("8-cost-optimized-freesr-data.json")).unwrap();
        let cfg = SimConfig::default();

        let auto_scale = crate::gpu::canonical_auto_scale(&gd, &fsr, &cfg).unwrap();
        let mut sim = BattleSim::new_shared(std::sync::Arc::clone(&gd), &fsr, cfg.clone()).unwrap();
        let params = crate::gpu::pack_team_params(&sim);

        // Collect 32 diverse real states across a 300 AV battle
        let mut states = Vec::new();
        let mut guard = 0usize;
        while !sim.finished && states.len() < 32 && guard < 200 {
            guard += 1;
            states.push(crate::gpu::pack_sim_state(&sim));
            if let Some((cid, tgt)) = sim.ai_pick_ult() {
                let _ = sim.execute_ultimate(&cid, tgt.as_deref());
            } else if let Some((cid, _)) = sim.pending_actor.clone() {
                let c = sim.ai_pick_action(&cid);
                let _ = sim.execute_player_action(c);
            } else {
                let _ = sim.step_to_next_event();
            }
        }
        assert!(states.len() >= 16);

        let model = crate::nn::NnModel::new_random(20261208);
        let team_f = crate::nn::extract_team_features(&params, auto_scale);
        let film = model.encode_team(&team_f);
        let mut cpu_vals = Vec::with_capacity(states.len());
        let mut cpu_probs = Vec::with_capacity(states.len());
        for st in &states {
            let (sf, mask) = crate::nn::extract_state_features(&params, st, auto_scale);
            let (v, _, pr) = model.forward_state(&film, &sf, &mask);
            assert!(v.is_finite());
            cpu_vals.push(v);
            cpu_probs.push(pr);
        }

        if let Ok(engine) = crate::gpu::global_gpu_engine() {
            let gpu_w = engine.upload_nn_weights(model).expect("upload nn weights");
            let (gpu_vals, gpu_probs) = engine
                .nn_eval_states_batch(&gpu_w, &params, &states, auto_scale)
                .expect("gpu nn eval");
            let mut max_v_diff = 0.0f32;
            let mut max_p_diff = 0.0f32;
            for i in 0..states.len() {
                max_v_diff = max_v_diff.max((cpu_vals[i] - gpu_vals[i]).abs());
                for op in 0..8 {
                    max_p_diff = max_p_diff.max((cpu_probs[i][op] - gpu_probs[i][op]).abs());
                }
            }
            assert!(
                max_v_diff < 1e-4 && max_p_diff < 1e-4,
                "NN CPU vs OpenCL forward mismatch: max_v_diff={:.3e}, max_p_diff={:.3e}",
                max_v_diff,
                max_p_diff
            );

            // End-to-end smoke + parity test for NN-Beam and Lockstep NN-Policy Rollout
            let (ndmg, nops, _, nst) = engine
                .nn_beam_search_combat(
                    &gd,
                    &fsr,
                    &cfg,
                    &gpu_w,
                    64,
                    crate::gpu::NnSearchConfig::default(),
                )
                .expect("nn beam smoke");
            assert!(ndmg > auto_scale * 0.9, "nn_beam dmg={}", ndmg);
            assert!(
                nst.max_rel_parity_error < 1e-6,
                "nn_beam CPU-GPU parity err={:.3e}",
                nst.max_rel_parity_error
            );

            let (rdmg, _, _, _) = engine
                .nn_policy_rollout(&gd, &fsr, &cfg, &gpu_w, &nops, 256, 77)
                .expect("nn rollout smoke");
            assert!(rdmg >= ndmg - 1.0, "nn_policy_rollout should never underperform seed");
        }
    }
}
