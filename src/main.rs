use hsr_battle_simulator::data::{load_freesr, load_game_data};
use hsr_battle_simulator::gpu::global_gpu_engine;
use hsr_battle_simulator::optimizer::{
    beam_search_combat, collect_seed_policies, config_from_team, replay_ops,
    run_full_optimization_with_options, OptimizationSummary, OptimizerOptions,
};
use hsr_battle_simulator::rotation::{
    build_saved_rotation, freesr_path_for_rotation, load_saved_rotation, rotation_path_for_freesr,
    save_rotation_to_path, RotationSearchMeta, SaveOutcome, SavePolicy,
};
use hsr_battle_simulator::server::run_server;
use hsr_battle_simulator::sim::BattleSim;
use hsr_battle_simulator::types::{QpqMode, SimConfig};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

fn project_root() -> PathBuf {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("data").join("game_data.json").exists() {
        return cwd;
    }
    if let Ok(exe) = env::current_exe() {
        for anc in exe.ancestors() {
            if anc.join("data").join("game_data.json").exists() {
                return anc.to_path_buf();
            }
        }
    }
    cwd
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("sim");

    let root = project_root();
    let mut freesr_path = root.join("freesr-data").join("8-cost-freesr-data.json");
    let mut freesr_explicit = false;
    let mut rotation_arg: Option<String> = None;
    for i in 2..args.len() {
        if args[i] == "--freesr" && i + 1 < args.len() {
            freesr_path = PathBuf::from(&args[i + 1]);
            freesr_explicit = true;
        } else if args[i] == "--rotation" && i + 1 < args.len() {
            rotation_arg = Some(args[i + 1].clone());
        }
    }
    if mode == "replay" && !freesr_explicit {
        if let Some(ref rot_p) = rotation_arg {
            freesr_path = freesr_path_for_rotation(&root.join("freesr-data"), std::path::Path::new(rot_p));
        }
    }

    let gd = load_game_data(&root.join("data").join("game_data.json"))
        .expect("Failed to load data/game_data.json (run scripts/extract_game_data.py first)");
    let fsr = load_freesr(&freesr_path)
        .unwrap_or_else(|e| panic!("Failed to load {:?}: {}", freesr_path, e));

    match mode {
        "serve" => {
            let mut port: u16 = 8765;
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--port" && i + 1 < args.len() {
                    port = args[i + 1].parse().unwrap_or(8765);
                    i += 2;
                } else if args[i] == "--freesr" && i + 1 < args.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if let Err(e) = run_server(port, gd, fsr, freesr_path, root.join("web")) {
                eprintln!("Server error: {}", e);
                std::process::exit(1);
            }
        }
        "sim" => {
            let mut cfg = SimConfig::default();
            let mut out_json: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--max-av" if i + 1 < args.len() => {
                        cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemies" if i + 1 < args.len() => {
                        cfg.enemy_count = args[i + 1].parse().unwrap_or(1);
                        i += 2;
                    }
                    "--toughness" if i + 1 < args.len() => {
                        cfg.enemy_toughness = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemy-speed" if i + 1 < args.len() => {
                        cfg.enemy_speed = args[i + 1].parse().unwrap_or(0.0);
                        i += 2;
                    }
                    "--no-tech" => {
                        cfg.use_techniques = false;
                        i += 1;
                    }
                    "--json" if i + 1 < args.len() => {
                        out_json = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--rank" if i + 1 < args.len() => {
                        if let Some((cid, rk)) = args[i + 1].split_once(':') {
                            if let Ok(r) = rk.parse::<u32>() {
                                cfg.rank_overrides.insert(cid.to_string(), r.min(6));
                            }
                        }
                        i += 2;
                    }
                    "--freesr" if i + 1 < args.len() => {
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            let mut sim = BattleSim::new(gd, &fsr, cfg).expect("Failed to initialize BattleSim");
            sim.run_auto();
            let report = sim.build_report();

            println!("=========================================================================");
            println!(
                "HSR 4.7.55 Battle Simulator | {:.2} AV | {} Dummy Lv{} (Toughness {:.0})",
                report.total_av,
                report.config.enemy_count,
                report.config.enemy_level,
                report.config.enemy_toughness
            );
            println!("Config: {:?}", freesr_path);
            println!(
                "Gold Cost: {}  [{}-cost | 原金 {} | 隐去 {} | 常驻 {}]",
                report.gold.display,
                report.gold.hidden_gold,
                report.gold.gold_count,
                report.gold.hidden_gold_delta,
                report.gold.permanent_gold
            );
            println!("=========================================================================");
            println!(
                "Total Damage: {:>14.1}  |  DPAV (Dmg/AV): {:>10.1}",
                report.total_damage, report.dpav
            );
            println!("-------------------------------------------------------------------------");
            for c in &report.characters {
                println!(
                    "  {:<12} Lv{} E{} {:<22} | {:>13.1} ({:>5.2}%) | DPAV {:>8.1}",
                    c.name,
                    c.level,
                    c.rank,
                    c.lightcone,
                    c.total_damage,
                    c.damage_share * 100.0,
                    c.dps_per_av
                );
            }
            println!("-------------------------------------------------------------------------");
            println!("Action Timeline ({} events):", report.logs.len());
            for l in &report.logs {
                if l.total_damage > 0.0
                    || l.action_kind == "ultra"
                    || l.action_kind == "skill"
                    || l.action_kind == "countdown"
                    || l.action_kind == "technique"
                {
                    let note = if l.notes.is_empty() {
                        String::new()
                    } else {
                        format!(" | {}", l.notes.join("; "))
                    };
                    println!(
                        "  [{:>6.2} AV] {:<10} {:<26} SP:{}>{} E:{:>5.1}/{:<5.0} Dmg:{:>11.1}{}",
                        l.av,
                        l.actor_name,
                        l.skill_name,
                        l.sp_before,
                        l.sp_after,
                        l.energy_after,
                        l.energy_max,
                        l.total_damage,
                        note
                    );
                }
            }

            if let Some(p) = out_json {
                let text = serde_json::to_string_pretty(&report).unwrap();
                fs::write(&p, text).expect("Failed to write JSON output");
                println!("\nSaved JSON report to {}", p);
            }
        }
        "optimize" => {
            let mut cfg = SimConfig::default();
            let mut opts = OptimizerOptions::default();
            opts.save_rotation_dir = Some(root.join("rotations"));
            let mut fsr_opt = fsr.clone();
            let mut beam_width: usize = 64;
            let mut beam_explicit = false;
            let mut out_freesr: Option<String> = None;
            let mut out_summary: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--max-av" if i + 1 < args.len() => {
                        cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemies" if i + 1 < args.len() => {
                        cfg.enemy_count = args[i + 1].parse().unwrap_or(1);
                        i += 2;
                    }
                    "--toughness" if i + 1 < args.len() => {
                        cfg.enemy_toughness = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--beam" if i + 1 < args.len() => {
                        beam_width = args[i + 1].parse().unwrap_or(64);
                        beam_explicit = true;
                        i += 2;
                    }
                    "--gpu" => {
                        opts.use_gpu = true;
                        i += 1;
                    }
                    "--rollouts" if i + 1 < args.len() => {
                        opts.gpu_rollouts = args[i + 1].parse().unwrap_or(8192);
                        i += 2;
                    }
                    "--rank" if i + 1 < args.len() => {
                        if let Some((cid, rk)) = args[i + 1].split_once(':') {
                            if let Ok(r) = rk.parse::<u32>() {
                                let r_clamped = r.min(6);
                                if let Some(av) = fsr_opt.avatars.get_mut(cid) {
                                    av.data.get_or_insert_with(Default::default).rank = Some(r_clamped);
                                }
                            }
                        }
                        i += 2;
                    }
                    "--no-quantum" => {
                        opts.allow_quantum_ellen = false;
                        i += 1;
                    }
                    "--no-qpq" => {
                        opts.allow_qpq = false;
                        i += 1;
                    }
                    "--ellen-lc" if i + 1 < args.len() => {
                        let spec = &args[i + 1];
                        if let Some((lc_id, rk_str)) = spec.split_once(':') {
                            let rk = rk_str.parse::<u32>().unwrap_or(5).clamp(1, 5);
                            opts.ellen_locked_lc = Some((lc_id.to_string(), rk));
                        } else {
                            let default_rk = if spec == "23066" { 1 } else { 5 };
                            opts.ellen_locked_lc = Some((spec.to_string(), default_rk));
                        }
                        i += 2;
                    }
                    "--astra-lc" if i + 1 < args.len() => {
                        let spec = &args[i + 1];
                        if let Some((lc_id, rk_str)) = spec.split_once(':') {
                            let rk = rk_str.parse::<u32>().unwrap_or(1).clamp(1, 5);
                            opts.astra_locked_lc = Some((lc_id.to_string(), rk));
                        } else {
                            let default_rk = if spec == "23067" { 1 } else { 5 };
                            opts.astra_locked_lc = Some((spec.to_string(), default_rk));
                        }
                        i += 2;
                    }
                    "--robins-lc" if i + 1 < args.len() => {
                        let spec = &args[i + 1];
                        if let Some((lc_id, rk_str)) = spec.split_once(':') {
                            let rk = rk_str.parse::<u32>().unwrap_or(1).clamp(1, 5);
                            opts.robins_locked_lc = Some((lc_id.to_string(), rk));
                        } else {
                            let default_rk = if spec == "23063" { 1 } else { 5 };
                            opts.robins_locked_lc = Some((spec.to_string(), default_rk));
                        }
                        i += 2;
                    }
                    "--huohuo-lc" if i + 1 < args.len() => {
                        let spec = &args[i + 1];
                        if let Some((lc_id, rk_str)) = spec.split_once(':') {
                            let rk = rk_str.parse::<u32>().unwrap_or(5).clamp(1, 5);
                            opts.huohuo_locked_lc = Some((lc_id.to_string(), rk));
                        } else {
                            opts.huohuo_locked_lc = Some((spec.to_string(), 5));
                        }
                        i += 2;
                    }
                    "--out-freesr" if i + 1 < args.len() => {
                        out_freesr = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--out-summary" if i + 1 < args.len() => {
                        out_summary = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--freesr" if i + 1 < args.len() => {
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            if opts.use_gpu && !beam_explicit {
                beam_width = 512;
            }
            let _ = run_full_optimization_with_options(
                &gd,
                &fsr_opt,
                &cfg,
                beam_width,
                out_freesr.as_deref(),
                out_summary.as_deref(),
                opts,
            );
        }
        "replay" => {
            let mut cfg = SimConfig::default();
            let mut enemies_override: Option<usize> = None;
            let mut summary_path: Option<String> = None;
            let mut rotation_path: Option<String> = None;
            let mut out_json: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--summary" if i + 1 < args.len() => {
                        summary_path = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--rotation" if i + 1 < args.len() => {
                        rotation_path = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--enemies" if i + 1 < args.len() => {
                        enemies_override = args[i + 1].parse().ok();
                        i += 2;
                    }
                    "--json" if i + 1 < args.len() => {
                        out_json = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--freesr" if i + 1 < args.len() => {
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let (final_cfg, ops, expected_damage) = if let Some(rp) = rotation_path {
                let rot = load_saved_rotation(std::path::Path::new(&rp))
                    .unwrap_or_else(|e| panic!("{}", e));
                let mut rcfg = rot.config.clone();
                if let Some(ec) = enemies_override {
                    rcfg.enemy_count = ec;
                }
                let expected = if enemies_override.is_none() {
                    Some(rot.total_damage)
                } else {
                    None
                };
                println!(
                    "Loaded rotation {} ({} player actions, {} ops, recorded {:.1}) | freesr={:?}",
                    rp,
                    rot.player_actions.len(),
                    rot.ops.len(),
                    rot.total_damage,
                    freesr_path
                );
                (rcfg, rot.ops, expected)
            } else {
                if let Some(ec) = enemies_override {
                    cfg.enemy_count = ec;
                }
                let sp = summary_path
                    .expect("replay requires --rotation <path> or --summary <path>");
                let txt = fs::read_to_string(&sp).expect("read summary JSON");
                let summary: OptimizationSummary =
                    serde_json::from_str(&txt).expect("parse OptimizationSummary");
                let fcfg = config_from_team(&cfg, &summary.best_team);
                let expected = if enemies_override.is_none() {
                    Some(summary.best_beam_damage)
                } else {
                    None
                };
                (fcfg, summary.best_beam_ops, expected)
            };
            let mut sim_auto = BattleSim::new(gd.clone(), &fsr, final_cfg.clone()).unwrap();
            sim_auto.run_auto();
            let sim_beam = replay_ops(&gd, &fsr, &final_cfg, &ops)
                .expect("replay ops cleanly");
            println!(
                "REPLAY ({} enemies) | Auto: {:.1} | Replay: {:.1} (DPAV {:.1})",
                final_cfg.enemy_count,
                sim_auto.total_damage,
                sim_beam.total_damage,
                sim_beam.total_damage / final_cfg.max_av
            );
            if let Some(exp) = expected_damage {
                let diff = (sim_beam.total_damage - exp).abs();
                println!(
                    "Parity vs Recorded : diff = {:.4} (rel = {:.3e})",
                    diff,
                    diff / exp.max(1.0)
                );
            }
            let rep = sim_beam.build_report();
            println!(
                "Gold Cost: {} [{}-cost | 原金 {} | 隐去 {} | 常驻 {}]",
                rep.gold.display,
                rep.gold.hidden_gold,
                rep.gold.gold_count,
                rep.gold.hidden_gold_delta,
                rep.gold.permanent_gold
            );
            if let Some(p) = out_json {
                let s = serde_json::to_string_pretty(&rep).unwrap();
                fs::write(&p, s).expect("write replay JSON");
            }
            for c in &rep.characters {
                let p = &c.out_of_combat_panel;
                println!(
                    "  {:<10} [HP {:>6.1} | ATK {:>6.1} | SPD {:>5.1} | CR {:>5.1}% | CD {:>5.1}% | ERR {:>4.1}%] -> {:>13.1} ({:>5.2}%)",
                    c.name,
                    p.hp,
                    p.atk,
                    p.spd,
                    p.crit_rate * 100.0,
                    p.crit_dmg * 100.0,
                    p.energy_regen * 100.0,
                    c.total_damage,
                    c.damage_share * 100.0
                );
            }
            println!("QPQ events:");
            for l in &rep.logs {
                for n in &l.notes {
                    if n.contains("等价交换") {
                        println!("  [{:>6.2} AV] {} -> {}", l.av, l.actor_name, n);
                    }
                }
            }
        }
        "gpu-beam" => {
            let mut cfg = SimConfig::default();
            let mut beam_width: usize = 2048;
            let mut num_rollouts: usize = 16384;
            let mut out_report: Option<String> = None;
            let mut out_ops: Option<String> = None;
            let mut save_rotation = false;
            let mut show_timeline = true;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--max-av" if i + 1 < args.len() => {
                        cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemies" if i + 1 < args.len() => {
                        cfg.enemy_count = args[i + 1].parse().unwrap_or(1);
                        i += 2;
                    }
                    "--beam" if i + 1 < args.len() => {
                        beam_width = args[i + 1].parse().unwrap_or(2048);
                        i += 2;
                    }
                    "--rollouts" if i + 1 < args.len() => {
                        num_rollouts = args[i + 1].parse().unwrap_or(16384);
                        i += 2;
                    }
                    "--rank" if i + 1 < args.len() => {
                        if let Some((cid, rk)) = args[i + 1].split_once(':') {
                            if let Ok(r) = rk.parse::<u32>() {
                                cfg.rank_overrides.insert(cid.to_string(), r.min(6));
                            }
                        }
                        i += 2;
                    }
                    "--qpq" if i + 1 < args.len() => {
                        cfg.qpq_mode = match args[i + 1].as_str() {
                            "0" => QpqMode::PriorityList(vec!["1514".into(), "1515".into(), "1512".into()]),
                            "1" => QpqMode::PriorityList(vec!["1515".into(), "1514".into(), "1512".into()]),
                            "2" => QpqMode::PriorityList(vec!["1512".into(), "1514".into(), "1515".into()]),
                            "3" => QpqMode::LowestEnergyRatio,
                            _ => QpqMode::default(),
                        };
                        i += 2;
                    }
                    "--policy-from-summary" if i + 1 < args.len() => {
                        let txt = fs::read_to_string(&args[i + 1]).expect("read summary JSON");
                        let summary: OptimizationSummary =
                            serde_json::from_str(&txt).expect("parse OptimizationSummary");
                        cfg.ai_policy = summary.best_team.policy;
                        i += 2;
                    }
                    "--policy-from-rotation" if i + 1 < args.len() => {
                        let rot = load_saved_rotation(std::path::Path::new(&args[i + 1]))
                            .unwrap_or_else(|e| panic!("{}", e));
                        cfg.ai_policy = rot.config.ai_policy;
                        i += 2;
                    }
                    "--save-rotation" => {
                        save_rotation = true;
                        i += 1;
                    }
                    "--out-report" if i + 1 < args.len() => {
                        out_report = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--out-ops" if i + 1 < args.len() => {
                        out_ops = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--no-timeline" => {
                        show_timeline = false;
                        i += 1;
                    }
                    "--freesr" if i + 1 < args.len() => {
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            let t_init = Instant::now();
            let engine = global_gpu_engine().unwrap_or_else(|e| {
                eprintln!("GPU init error: {}", e);
                std::process::exit(1);
            });
            let init_ms = t_init.elapsed().as_secs_f64() * 1000.0;

            let gd_arc = Arc::new(gd);
            let mut auto_sim =
                BattleSim::new_shared(Arc::clone(&gd_arc), &fsr, cfg.clone()).unwrap();
            auto_sim.run_auto();

            // Auto-tune AiPolicy seeds upfront (~30ms) so bare `gpu-beam` never misses higher policy basins
            let seed_policies = collect_seed_policies(&gd_arc, &fsr, &cfg);
            let mut tuned_auto_dmg = auto_sim.total_damage;
            if let Some((top_dmg, top_pol)) = seed_policies.first() {
                if *top_dmg > tuned_auto_dmg + 1e-3 {
                    tuned_auto_dmg = *top_dmg;
                    cfg.ai_policy = top_pol.clone();
                }
            }

            let (mut best_dmg, mut best_ops, mut best_sim, stats) = engine
                .beam_search_combat(&gd_arc, &fsr, &cfg, beam_width)
                .unwrap_or_else(|e| {
                    eprintln!("GPU beam search error: {}", e);
                    std::process::exit(1);
                });

            let mut rollout_ms = 0.0;
            let mut rollout_gain = 0.0;
            if num_rollouts > 0 {
                match engine.rollout_refine(&gd_arc, &fsr, &cfg, &best_ops, num_rollouts, 20261202) {
                    Ok((rdmg, rops, rsim, rms)) => {
                        rollout_ms = rms;
                        if rdmg > best_dmg {
                            rollout_gain = rdmg - best_dmg;
                            best_dmg = rdmg;
                            best_ops = rops;
                            best_sim = rsim;
                        }
                    }
                    Err(e) => eprintln!("GPU rollout warning: {}", e),
                }
            }

            let evals_per_sec = if stats.elapsed_ms > 0.0 {
                (stats.total_gpu_evals as f64) / (stats.elapsed_ms / 1000.0)
            } else {
                0.0
            };

            println!("=========================================================================");
            println!(
                "GPU Rotation Search | {} ({} CUs, {} MiB VRAM | OpenCL init {:.0} ms)",
                engine.info.device_name,
                engine.info.compute_units,
                engine.info.vram_mib,
                init_ms
            );
            println!(
                "Config: {:?} | {:.0} AV | {} Target(s) | Beam={} | Rollouts={}",
                freesr_path, cfg.max_av, cfg.enemy_count, beam_width, num_rollouts
            );
            println!("=========================================================================");
            println!("  Default Auto AI    : {:>14.1}", auto_sim.total_damage);
            if tuned_auto_dmg > auto_sim.total_damage + 1.0 {
                println!(
                    "  Tuned Auto AI      : {:>14.1} (+{:.2}% vs Default | {} seed policies)",
                    tuned_auto_dmg,
                    (tuned_auto_dmg / auto_sim.total_damage - 1.0) * 100.0,
                    seed_policies.len()
                );
            }
            println!(
                "  GPU Beam Search    : {:>14.1} (+{:.2}% vs Auto | {:.1} ms | {} evals | {:.0} evals/s)",
                stats.best_cpu_verified_damage,
                (stats.best_cpu_verified_damage / auto_sim.total_damage - 1.0) * 100.0,
                stats.elapsed_ms,
                stats.total_gpu_evals,
                evals_per_sec
            );
            if num_rollouts > 0 {
                println!(
                    "  + GPU Rollout x{:<5}: {:>14.1} (+{:.1} gain | {:.1} ms)",
                    num_rollouts, best_dmg, rollout_gain, rollout_ms
                );
            }
            println!(
                "  CPU-Verified Parity: max_rel_err = {:.3e} (Top-{} candidates verified)",
                stats.max_rel_parity_error, stats.verified_top_candidates
            );
            println!("  DPAV (Dmg / AV)    : {:>14.1}", best_dmg / cfg.max_av);
            println!("-------------------------------------------------------------------------");

            let rep = best_sim.build_report();
            println!(
                "  Gold Cost          : {} ({}-cost | 原金 {} | 隐去 {} | 常驻 {})",
                rep.gold.display,
                rep.gold.hidden_gold,
                rep.gold.gold_count,
                rep.gold.hidden_gold_delta,
                rep.gold.permanent_gold
            );
            for c in &rep.characters {
                let p = &c.out_of_combat_panel;
                println!(
                    "  {:<10} E{} {:<16} [ATK {:>6.1} | SPD {:>5.1} | CR {:>5.1}% | CD {:>5.1}% | ERR {:>4.1}%] -> {:>13.1} ({:>5.2}%)",
                    c.name,
                    c.rank,
                    c.lightcone,
                    p.atk,
                    p.spd,
                    p.crit_rate * 100.0,
                    p.crit_dmg * 100.0,
                    p.energy_regen * 100.0,
                    c.total_damage,
                    c.damage_share * 100.0
                );
            }

            if show_timeline {
                println!("-------------------------------------------------------------------------");
                println!("CPU-Verified Optimal Timeline ({} events):", rep.logs.len());
                for (idx, l) in rep.logs.iter().enumerate() {
                    let note = if l.notes.is_empty() {
                        String::new()
                    } else {
                        format!(" | {}", l.notes.join("; "))
                    };
                    println!(
                        "  {:>2}. [{:>6.2} AV] {:<10} {:<24} SP:{}>{} E:{:>5.1}/{:<5.0} Dmg:{:>11.1}{}",
                        idx + 1,
                        l.av,
                        l.actor_name,
                        l.skill_name,
                        l.sp_before,
                        l.sp_after,
                        l.energy_after,
                        l.energy_max,
                        l.total_damage,
                        note
                    );
                }
            }

            if let Some(p) = out_report {
                fs::write(&p, serde_json::to_string_pretty(&rep).unwrap())
                    .expect("Failed to write report JSON");
                println!("\nSaved full CPU-verified SimReport to {}", p);
            }
            if let Some(p) = out_ops {
                fs::write(&p, serde_json::to_string_pretty(&best_ops).unwrap())
                    .expect("Failed to write ops JSON");
                println!("Saved CombatOp sequence ({} ops) to {}", best_ops.len(), p);
            }
            if save_rotation {
                let rot_path = rotation_path_for_freesr(&root.join("rotations"), &freesr_path);
                let freesr_fname = freesr_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("freesr-data.json");
                let saved = build_saved_rotation(
                    freesr_fname,
                    "gpu-beam",
                    auto_sim.total_damage,
                    RotationSearchMeta {
                        backend: "gpu".to_string(),
                        beam_width,
                        rollouts: num_rollouts,
                        op_count: best_ops.len(),
                    },
                    &rep,
                    best_ops.clone(),
                );
                match save_rotation_to_path(&rot_path, &saved, SavePolicy::KeepBestForSameConditions) {
                    Ok(SaveOutcome::Written { path, previous_damage }) => {
                        if let Some(prev) = previous_damage {
                            println!(
                                "\nUpdated optimal rotation ({} player actions, {} ops | {:.1} -> {:.1}) at {}",
                                saved.player_actions.len(),
                                saved.ops.len(),
                                prev,
                                saved.total_damage,
                                path.display()
                            );
                        } else {
                            println!(
                                "\nSaved optimal rotation ({} player actions, {} ops) to {}",
                                saved.player_actions.len(),
                                saved.ops.len(),
                                path.display()
                            );
                        }
                    }
                    Ok(SaveOutcome::KeptExisting {
                        path,
                        existing_damage,
                        candidate_damage,
                    }) => {
                        println!(
                            "\nKept existing higher-scoring rotation at {} (existing {:.1} >= candidate {:.1})",
                            path.display(),
                            existing_damage,
                            candidate_damage
                        );
                    }
                    Err(e) => {
                        eprintln!("Failed to save rotation JSON: {}", e);
                        std::process::exit(1);
                    }
                }
            }
        }
        "gpu-bench" => {
            let mut cfg = SimConfig::default();
            let mut cpu_beam: usize = 64;
            let mut gpu_beams: Vec<usize> = vec![256, 1024, 2048, 4096];
            let mut num_rollouts: usize = 16384;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--enemies" if i + 1 < args.len() => {
                        cfg.enemy_count = args[i + 1].parse().unwrap_or(1);
                        i += 2;
                    }
                    "--cpu-beam" if i + 1 < args.len() => {
                        cpu_beam = args[i + 1].parse().unwrap_or(64);
                        i += 2;
                    }
                    "--gpu-beams" if i + 1 < args.len() => {
                        let parsed: Vec<usize> = args[i + 1]
                            .split(',')
                            .filter_map(|s| s.trim().parse::<usize>().ok())
                            .collect();
                        if !parsed.is_empty() {
                            gpu_beams = parsed;
                        }
                        i += 2;
                    }
                    "--rollouts" if i + 1 < args.len() => {
                        num_rollouts = args[i + 1].parse().unwrap_or(16384);
                        i += 2;
                    }
                    "--freesr" if i + 1 < args.len() => {
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            let t_init = Instant::now();
            let engine = global_gpu_engine().unwrap_or_else(|e| {
                eprintln!("GPU init error: {}", e);
                std::process::exit(1);
            });
            let init_ms = t_init.elapsed().as_secs_f64() * 1000.0;
            let gd_arc = Arc::new(gd);

            let mut auto_sim =
                BattleSim::new_shared(Arc::clone(&gd_arc), &fsr, cfg.clone()).unwrap();
            auto_sim.run_auto();

            println!("==========================================================================================");
            println!(
                "CPU vs GPU Rotation Search Benchmark | {} ({} CUs, {} MiB VRAM | OpenCL init {:.0} ms)",
                engine.info.device_name,
                engine.info.compute_units,
                engine.info.vram_mib,
                init_ms
            );
            println!(
                "Config: {:?} | {} Target(s) | Auto AI Baseline: {:.1}",
                freesr_path, cfg.enemy_count, auto_sim.total_damage
            );
            println!("==========================================================================================");
            println!(
                "{:<18} | {:>13} | {:>9} | {:>10} | {:>11} | {:>11} | {:>10}",
                "Backend / Mode", "Verified Dmg", "vs Auto", "Elapsed", "GPU Evals", "Throughput", "Parity Err"
            );
            println!("------------------------------------------------------------------------------------------");

            // CPU baseline benchmark
            let t_cpu = Instant::now();
            let (cpu_dmg, _, _) = beam_search_combat(&gd_arc, &fsr, &cfg, cpu_beam);
            let cpu_ms = t_cpu.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{:<18} | {:>13.1} | {:>+8.2}% | {:>8.1}ms | {:>11} | {:>11} | {:>10}",
                format!("CPU Beam-{}", cpu_beam),
                cpu_dmg,
                (cpu_dmg / auto_sim.total_damage - 1.0) * 100.0,
                cpu_ms,
                "-",
                "-",
                "0.000e0"
            );

            // GPU benchmarks across widths
            let mut best_overall_ops = Vec::new();
            let mut best_overall_dmg = cpu_dmg;
            for bw in gpu_beams {
                let (gdmg, gops, _, st) = engine
                    .beam_search_combat(&gd_arc, &fsr, &cfg, bw)
                    .expect("gpu beam");
                let eps = (st.total_gpu_evals as f64) / (st.elapsed_ms / 1000.0).max(1e-6);
                println!(
                    "{:<18} | {:>13.1} | {:>+8.2}% | {:>8.1}ms | {:>11} | {:>9.0}/s | {:>10.2e}",
                    format!("GPU Beam-{}", bw),
                    gdmg,
                    (gdmg / auto_sim.total_damage - 1.0) * 100.0,
                    st.elapsed_ms,
                    st.total_gpu_evals,
                    eps,
                    st.max_rel_parity_error
                );
                if gdmg >= best_overall_dmg {
                    best_overall_dmg = gdmg;
                    best_overall_ops = gops;
                }
            }

            if num_rollouts > 0 && !best_overall_ops.is_empty() {
                let (rdmg, _, _, rms) = engine
                    .rollout_refine(&gd_arc, &fsr, &cfg, &best_overall_ops, num_rollouts, 20261202)
                    .expect("gpu rollout");
                let bps = (num_rollouts as f64) / (rms / 1000.0).max(1e-6);
                println!(
                    "{:<18} | {:>13.1} | {:>+8.2}% | {:>8.1}ms | {:>11} | {:>7.0} b/s | {:>10}",
                    format!("GPU Rollout-{}", num_rollouts),
                    rdmg,
                    (rdmg / auto_sim.total_damage - 1.0) * 100.0,
                    rms,
                    format!("{} battles", num_rollouts),
                    bps,
                    "CPU-replayed"
                );
            }
            println!("==========================================================================================");
        }
        _ => {
            eprintln!("Usage: hsr-battle-simulator [sim | gpu-beam [--beam 2048] [--rollouts 16384] [--save-rotation] | gpu-bench | optimize [--gpu] [--beam 512] [--out-freesr path.json] [--out-summary path.json] | replay (--rotation path.json | --summary path.json) | serve [--port 8765]]");
        }
    }
}
