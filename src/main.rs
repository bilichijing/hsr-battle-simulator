use hsr_battle_simulator::data::{load_freesr, load_game_data};
use hsr_battle_simulator::gpu::{
    canonical_auto_scale, combat_op_to_gpu_op, global_gpu_engine, pack_team_params, NnSearchConfig,
};
use hsr_battle_simulator::nn::{
    extract_samples_from_ops, extract_team_features, record_auto_ops, write_dataset_shard, NnModel,
    SampleRecord, SRC_AUTO_SEED, SRC_BEAM_TOP, SRC_ROLLOUT_ELITE, SRC_ROLLOUT_EXPLORE,
    SRC_SAVED_ROTATION, TEAM_FEAT_DIM,
};
use hsr_battle_simulator::optimizer::{
    beam_search_combat, collect_seed_policies, config_from_team, generate_synthetic_configs,
    replay_ops, run_full_optimization_with_options, CombatOp, OptimizationSummary,
    OptimizerOptions,
};
use hsr_battle_simulator::rotation::{
    build_saved_rotation, freesr_path_for_rotation, load_saved_rotation, rotation_path_for_freesr,
    same_battle_conditions, save_rotation_to_path, RotationSearchMeta, SaveOutcome, SavePolicy,
};
use hsr_battle_simulator::server::run_server;
use hsr_battle_simulator::sim::BattleSim;
use hsr_battle_simulator::types::{EnemyPreset, QpqMode, SimConfig};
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

/// Apply `--enemy-preset <4032050|dummy>` first, then explicit enemy overrides (`--enemies`,
/// `--enemy-level`, `--toughness`, `--enemy-speed`, `--all-weakness`, `--no-all-weakness`).
/// Returns `true` if `--enemy-preset` was explicitly provided on CLI.
fn apply_enemy_cli_flags(args: &[String], cfg: &mut SimConfig) -> bool {
    let mut preset_explicit = false;
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--enemy-preset" && i + 1 < args.len() {
            if let Some(p) = EnemyPreset::from_cli_str(&args[i + 1]) {
                cfg.apply_enemy_preset(p);
                preset_explicit = true;
            } else {
                eprintln!(
                    "Unknown --enemy-preset `{}` (expected `4032050` or `dummy`)",
                    args[i + 1]
                );
                std::process::exit(1);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    let mut j = 2;
    while j < args.len() {
        match args[j].as_str() {
            "--enemies" if j + 1 < args.len() => {
                cfg.enemy_count = args[j + 1].parse().unwrap_or(1);
                j += 2;
            }
            "--enemy-level" if j + 1 < args.len() => {
                cfg.enemy_level = args[j + 1].parse().unwrap_or(95);
                j += 2;
            }
            "--toughness" if j + 1 < args.len() => {
                cfg.enemy_toughness = args[j + 1].parse().unwrap_or(cfg.enemy_toughness);
                j += 2;
            }
            "--enemy-speed" if j + 1 < args.len() => {
                cfg.enemy_speed = args[j + 1].parse().unwrap_or(cfg.enemy_speed);
                j += 2;
            }
            "--all-weakness" => {
                cfg.all_weakness = true;
                j += 1;
            }
            "--no-all-weakness" => {
                cfg.all_weakness = false;
                j += 1;
            }
            _ => j += 1,
        }
    }
    preset_explicit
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
            apply_enemy_cli_flags(&args, &mut cfg);
            let mut out_json: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--max-av" if i + 1 < args.len() => {
                        cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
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
                    "--freesr" | "--enemy-preset" | "--enemies" | "--enemy-level"
                    | "--toughness" | "--enemy-speed"
                        if i + 1 < args.len() =>
                    {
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
                "HSR 4.7.55 Battle Simulator | {:.2} AV | {} {} Lv{} (SPD {:.1}, Toughness {:.0})",
                report.total_av,
                report.config.enemy_count,
                report.config.enemy_preset.zh_name(),
                report.config.enemy_level,
                report.config.enemy_speed,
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
                    || l.action_kind == "enemy"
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
            apply_enemy_cli_flags(&args, &mut cfg);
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
                    "--enemy-preset" | "--enemies" | "--enemy-level" | "--toughness"
                    | "--enemy-speed"
                        if i + 1 < args.len() =>
                    {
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
                    "--nn-model" if i + 1 < args.len() => {
                        opts.nn_model_path = Some(PathBuf::from(&args[i + 1]));
                        opts.use_gpu = true;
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
            apply_enemy_cli_flags(&args, &mut cfg);
            let mut beam_width: usize = 2048;
            let mut num_rollouts: usize = 16384;
            let mut out_report: Option<String> = None;
            let mut out_ops: Option<String> = None;
            let mut nn_model_path: Option<String> = None;
            let mut nn_blend: f64 = 1.0;
            let mut nn_prior: f64 = 0.002;
            let mut save_rotation = false;
            let mut show_timeline = true;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--max-av" if i + 1 < args.len() => {
                        cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemy-preset" | "--enemies" | "--enemy-level" | "--toughness"
                    | "--enemy-speed"
                        if i + 1 < args.len() =>
                    {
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
                    "--nn-model" if i + 1 < args.len() => {
                        nn_model_path = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--nn-blend" if i + 1 < args.len() => {
                        nn_blend = args[i + 1].parse().unwrap_or(1.0);
                        i += 2;
                    }
                    "--prior" if i + 1 < args.len() => {
                        nn_prior = args[i + 1].parse().unwrap_or(0.002);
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

            // Auto-tune AiPolicy seeds upfront (~30ms) so bare `gpu-beam` never misses higher policy basins
            let seed_policies = collect_seed_policies(&gd_arc, &fsr, &cfg);
            let mut tuned_auto_dmg = auto_sim.total_damage;
            if let Some((top_dmg, top_pol)) = seed_policies.first() {
                if *top_dmg > tuned_auto_dmg + 1e-3 {
                    tuned_auto_dmg = *top_dmg;
                    cfg.ai_policy = top_pol.clone();
                }
            }

            let gpu_nn = nn_model_path.as_ref().map(|p| {
                let model = NnModel::load(std::path::Path::new(p))
                    .unwrap_or_else(|e| panic!("Failed to load NN model {}: {}", p, e));
                engine
                    .upload_nn_weights(model)
                    .unwrap_or_else(|e| panic!("Failed to upload NN model to GPU: {}", e))
            });
            let nn_cfg = NnSearchConfig {
                nn_value_blend: nn_blend,
                policy_prior_weight: nn_prior,
            };

            let (mut best_dmg, mut best_ops, mut best_sim, stats) = if let Some(ref w) = gpu_nn {
                engine
                    .nn_beam_search_combat(&gd_arc, &fsr, &cfg, w, beam_width, nn_cfg)
                    .unwrap_or_else(|e| {
                        eprintln!("GPU NN beam search error: {}", e);
                        std::process::exit(1);
                    })
            } else {
                engine
                    .beam_search_combat(&gd_arc, &fsr, &cfg, beam_width)
                    .unwrap_or_else(|e| {
                        eprintln!("GPU beam search error: {}", e);
                        std::process::exit(1);
                    })
            };

            let mut rollout_ms = 0.0;
            let mut rollout_gain = 0.0;
            if num_rollouts > 0 {
                let rres = if let Some(ref w) = gpu_nn {
                    engine.nn_policy_rollout(&gd_arc, &fsr, &cfg, w, &best_ops, num_rollouts, 20261208)
                } else {
                    engine.rollout_refine(&gd_arc, &fsr, &cfg, &best_ops, num_rollouts, 20261202)
                };
                match rres {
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
                    if gpu_nn.is_some() { "nn-search" } else { "gpu-beam" },
                    auto_sim.total_damage,
                    RotationSearchMeta {
                        backend: if gpu_nn.is_some() { "gpu-nn" } else { "gpu" }.to_string(),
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
            apply_enemy_cli_flags(&args, &mut cfg);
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
        "nn-export" => {
            let t_all = Instant::now();
            let mut base_enemy_cfg = SimConfig::default();
            let enemy_preset_explicit = apply_enemy_cli_flags(&args, &mut base_enemy_cfg);
            let mut out_path = root.join("nn").join("data").join("round0.bin");
            let mut nn_model_path: Option<PathBuf> = None;
            let mut single_freesr: Option<PathBuf> = None;
            let mut num_synthetic: usize = 48;
            let mut preset_beam: usize = 512;
            let mut synth_beam: usize = 256;
            let mut num_rollouts: usize = 2048;
            let mut synth_rollouts_opt: Option<usize> = None;
            let mut rng_seed: u64 = 20261208;
            let mut nn_blend: f64 = 1.0;
            let mut nn_prior: f64 = 0.002;
            let mut enemies_override: Option<usize> = None;
            let mut max_av_override: Option<f64> = None;
            let mut dual_presets = false;
            let mut mix_heuristic = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--out" if i + 1 < args.len() => {
                        out_path = PathBuf::from(&args[i + 1]);
                        i += 2;
                    }
                    "--nn-model" if i + 1 < args.len() => {
                        nn_model_path = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--single-freesr" if i + 1 < args.len() => {
                        single_freesr = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--synthetic" if i + 1 < args.len() => {
                        num_synthetic = args[i + 1].parse().unwrap_or(48);
                        i += 2;
                    }
                    "--beam" if i + 1 < args.len() => {
                        preset_beam = args[i + 1].parse().unwrap_or(512);
                        synth_beam = (preset_beam / 2).max(128);
                        i += 2;
                    }
                    "--synth-beam" if i + 1 < args.len() => {
                        synth_beam = args[i + 1].parse().unwrap_or(256);
                        i += 2;
                    }
                    "--rollouts" if i + 1 < args.len() => {
                        num_rollouts = args[i + 1].parse().unwrap_or(2048);
                        i += 2;
                    }
                    "--synth-rollouts" if i + 1 < args.len() => {
                        synth_rollouts_opt = args[i + 1].parse().ok();
                        i += 2;
                    }
                    "--seed" if i + 1 < args.len() => {
                        rng_seed = args[i + 1].parse().unwrap_or(20261208);
                        i += 2;
                    }
                    "--nn-blend" if i + 1 < args.len() => {
                        nn_blend = args[i + 1].parse().unwrap_or(1.0);
                        i += 2;
                    }
                    "--prior" if i + 1 < args.len() => {
                        nn_prior = args[i + 1].parse().unwrap_or(0.002);
                        i += 2;
                    }
                    "--enemies" if i + 1 < args.len() => {
                        enemies_override = args[i + 1].parse().ok();
                        i += 2;
                    }
                    "--max-av" if i + 1 < args.len() => {
                        max_av_override = args[i + 1].parse().ok();
                        i += 2;
                    }
                    "--dual-presets" => {
                        dual_presets = true;
                        i += 1;
                    }
                    "--mix-heuristic" => {
                        mix_heuristic = true;
                        i += 1;
                    }
                    "--freesr" | "--enemy-preset" | "--enemy-level" | "--toughness"
                    | "--enemy-speed"
                        if i + 1 < args.len() =>
                    {
                        i += 2;
                    }
                    "--all-weakness" | "--no-all-weakness" => {
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            if let Some(mav) = max_av_override {
                base_enemy_cfg.max_av = mav;
            }
            let synth_rollouts = synth_rollouts_opt.unwrap_or(num_rollouts);

            let engine = global_gpu_engine().unwrap_or_else(|e| {
                eprintln!("GPU init error: {}", e);
                std::process::exit(1);
            });
            let gpu_nn = nn_model_path.as_ref().map(|p| {
                let model = NnModel::load(p)
                    .unwrap_or_else(|e| panic!("Failed to load NN model {:?}: {}", p, e));
                engine
                    .upload_nn_weights(model)
                    .unwrap_or_else(|e| panic!("GPU NN upload failed: {}", e))
            });
            let nn_cfg = NnSearchConfig {
                nn_value_blend: nn_blend,
                policy_prior_weight: nn_prior,
            };
            let gd_arc = Arc::new(gd);

            // Build config pool: (label, fsr, sim_cfg, beam_w, rollouts_n, optional_saved_rot_path)
            let mut configs: Vec<(String, hsr_battle_simulator::data::FreesrRoot, SimConfig, usize, usize, Option<PathBuf>)> = Vec::new();
            if let Some(ref single_p) = single_freesr {
                let single_fsr = load_freesr(single_p)
                    .unwrap_or_else(|e| panic!("load {:?}: {}", single_p, e));
                let mut scfg = base_enemy_cfg.clone();
                let rot_p = rotation_path_for_freesr(&root.join("rotations"), single_p);
                let mut rot_opt = None;
                if rot_p.exists() {
                    if let Ok(r) = load_saved_rotation(&rot_p) {
                        if !enemy_preset_explicit && max_av_override.is_none() && enemies_override.is_none() {
                            scfg = r.config.clone();
                            rot_opt = Some(rot_p);
                        } else {
                            scfg.qpq_mode = r.config.qpq_mode.clone();
                            if same_battle_conditions(&r.config, &scfg) {
                                rot_opt = Some(rot_p);
                            }
                        }
                    }
                }
                if let Some(ec) = enemies_override {
                    scfg.enemy_count = ec;
                    rot_opt = None;
                }
                if let Some(mav) = max_av_override {
                    scfg.max_av = mav;
                    rot_opt = None;
                }
                let lbl = single_p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("single")
                    .to_string();
                configs.push((lbl, single_fsr, scfg, preset_beam, num_rollouts, rot_opt));
            } else {
                let mut preset_files: Vec<PathBuf> = fs::read_dir(root.join("freesr-data"))
                    .expect("read freesr-data dir")
                    .filter_map(|e| e.ok().map(|x| x.path()))
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
                    .collect();
                preset_files.sort();
                for p in &preset_files {
                    if let Ok(pfsr) = load_freesr(p) {
                        let rot_p = rotation_path_for_freesr(&root.join("rotations"), p);
                        let saved_rec = if rot_p.exists() {
                            load_saved_rotation(&rot_p).ok()
                        } else {
                            None
                        };
                        let base_lbl = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("preset")
                            .to_string();
                        if dual_presets {
                            for preset in [
                                EnemyPreset::BlackTideArcher4032050,
                                EnemyPreset::Dummy,
                            ] {
                                let mut scfg = SimConfig::default();
                                scfg.apply_enemy_preset(preset);
                                if let Some(mav) = max_av_override {
                                    scfg.max_av = mav;
                                }
                                let mut rot_opt = None;
                                if let Some(ref r) = saved_rec {
                                    scfg.qpq_mode = r.config.qpq_mode.clone();
                                    if same_battle_conditions(&r.config, &scfg) {
                                        rot_opt = Some(rot_p.clone());
                                    }
                                }
                                let ptag = match preset {
                                    EnemyPreset::BlackTideArcher4032050 => "bt",
                                    EnemyPreset::Dummy => "dm",
                                };
                                configs.push((
                                    format!("[{}] {}", ptag, base_lbl),
                                    pfsr.clone(),
                                    scfg,
                                    preset_beam,
                                    num_rollouts,
                                    rot_opt,
                                ));
                            }
                        } else {
                            let mut scfg = base_enemy_cfg.clone();
                            let mut rot_opt = None;
                            if let Some(ref r) = saved_rec {
                                if !enemy_preset_explicit {
                                    scfg = r.config.clone();
                                    rot_opt = Some(rot_p);
                                } else {
                                    scfg.qpq_mode = r.config.qpq_mode.clone();
                                    if same_battle_conditions(&r.config, &scfg) {
                                        rot_opt = Some(rot_p);
                                    }
                                }
                            }
                            configs.push((base_lbl, pfsr, scfg, preset_beam, num_rollouts, rot_opt));
                        }
                    }
                }
                if num_synthetic > 0 {
                    let synths = generate_synthetic_configs(&gd_arc, &fsr, num_synthetic, rng_seed);
                    for (lbl, sfsr, mut scfg) in synths {
                        if enemy_preset_explicit && !dual_presets {
                            scfg.apply_enemy_preset(base_enemy_cfg.enemy_preset);
                            scfg.enemy_toughness = base_enemy_cfg.enemy_toughness;
                            scfg.enemy_speed = base_enemy_cfg.enemy_speed;
                            scfg.all_weakness = base_enemy_cfg.all_weakness;
                        }
                        configs.push((lbl, sfsr, scfg, synth_beam, synth_rollouts, None));
                    }
                }
            }

            println!(
                "NN-Export | {} configs ({} mode, dual={}, mix_heur={}, beam={}/{}, rollouts={}/{}) -> {}",
                configs.len(),
                if gpu_nn.is_some() { "NN-Guided Expert Iteration" } else { "Round-0 Heuristic Bootstrap" },
                dual_presets,
                mix_heuristic,
                preset_beam,
                synth_beam,
                num_rollouts,
                synth_rollouts,
                out_path.display()
            );

            let mut team_table: Vec<[f32; TEAM_FEAT_DIM]> = Vec::with_capacity(configs.len());
            let mut all_samples: Vec<SampleRecord> = Vec::with_capacity(configs.len() * 6000);
            let mut total_trajs: usize = 0;

            for (c_idx, (lbl, cfsr, ccfg, bw, cfg_rollouts, rot_opt)) in configs.iter().enumerate() {
                let auto_scale = canonical_auto_scale(&gd_arc, cfsr, ccfg).unwrap_or(1.0);
                let init_sim = BattleSim::new_shared(Arc::clone(&gd_arc), cfsr, ccfg.clone()).unwrap();
                let params = pack_team_params(&init_sim);
                let t_feats = extract_team_features(&params, auto_scale);
                team_table.push(t_feats);

                // Tune policy seeds upfront for stronger beam seeding
                let seed_pols = collect_seed_policies(&gd_arc, cfsr, ccfg);
                let mut work_cfg = ccfg.clone();
                if let Some((_, top_pol)) = seed_pols.first() {
                    work_cfg.ai_policy = top_pol.clone();
                }

                // Collect candidate trajectories: (ops, dmg_hint, source_kind, weight)
                let mut trajs: Vec<(Vec<CombatOp>, f64, u32, f32)> = Vec::new();

                // 1. Saved canonical rotation (if matching conditions)
                if let Some(rp) = rot_opt {
                    if let Ok(saved) = load_saved_rotation(rp) {
                        if same_battle_conditions(&saved.config, ccfg) {
                            if let Ok(sim_chk) = replay_ops(&gd_arc, cfsr, ccfg, &saved.ops) {
                                trajs.push((saved.ops, sim_chk.total_damage, SRC_SAVED_ROTATION, 3.0));
                            }
                        }
                    }
                }

                // 2. Diverse Auto AI seed trajectories (up to 4)
                for (_, pol) in seed_pols.iter().take(4) {
                    let mut pcfg = ccfg.clone();
                    pcfg.ai_policy = pol.clone();
                    if let Ok((admg, aops)) = record_auto_ops(&gd_arc, cfsr, &pcfg) {
                        trajs.push((aops, admg, SRC_AUTO_SEED, 0.7));
                    }
                }

                // 3. GPU Beam Search (NN-guided when model provided, optionally mixed with Heuristic Beam)
                let (mut beam_dmg, mut beam_ops, top_beam) = if let Some(ref w) = gpu_nn {
                    let (d, ops, _, _, tops) = engine
                        .nn_beam_search_combat_with_top(&gd_arc, cfsr, &work_cfg, w, *bw, nn_cfg)
                        .unwrap_or_else(|e| panic!("nn_beam error on {}: {}", lbl, e));
                    (d, ops, tops)
                } else {
                    let (d, ops, _, _, tops) = engine
                        .beam_search_combat_with_top(&gd_arc, cfsr, &work_cfg, *bw)
                        .unwrap_or_else(|e| panic!("beam error on {}: {}", lbl, e));
                    (d, ops, tops)
                };
                for (rank_i, (tdmg, tops)) in top_beam.into_iter().take(20).enumerate() {
                    let wt = if rank_i < 4 { 2.2 } else { 1.3 };
                    trajs.push((tops, tdmg, SRC_BEAM_TOP, wt));
                }
                if gpu_nn.is_some() && mix_heuristic {
                    let hbw = (*bw / 2).max(128);
                    if let Ok((hd, hops, _, _, htops)) =
                        engine.beam_search_combat_with_top(&gd_arc, cfsr, &work_cfg, hbw)
                    {
                        if hd > beam_dmg {
                            beam_dmg = hd;
                            beam_ops = hops;
                        }
                        for (rank_i, (tdmg, tops)) in htops.into_iter().take(10).enumerate() {
                            let wt = if rank_i < 3 { 1.8 } else { 1.1 };
                            trajs.push((tops, tdmg, SRC_BEAM_TOP, wt));
                        }
                    }
                }

                // 4. GPU Rollouts (NN policy rollouts if model provided, else random perturbed rollouts)
                let roll_seed = rng_seed.wrapping_add((c_idx as u64).wrapping_mul(1000003));
                let mut best_roll_dmg = beam_dmg;
                if *cfg_rollouts > 0 {
                    let roll_res = if let Some(ref w) = gpu_nn {
                        engine.nn_policy_rollout_with_samples(
                            &gd_arc,
                            cfsr,
                            &work_cfg,
                            w,
                            &beam_ops,
                            *cfg_rollouts,
                            roll_seed,
                            16,
                            20,
                        )
                    } else {
                        engine.rollout_refine_with_samples(
                            &gd_arc,
                            cfsr,
                            &work_cfg,
                            &beam_ops,
                            *cfg_rollouts,
                            roll_seed,
                            16,
                            20,
                        )
                    };
                    if let Ok((rdmg, _, _, _, sampled)) = roll_res {
                        best_roll_dmg = best_roll_dmg.max(rdmg);
                        for (sdmg, sops, is_elite) in sampled {
                            let (sk, wt) = if is_elite {
                                (SRC_ROLLOUT_ELITE, 1.8)
                            } else {
                                (SRC_ROLLOUT_EXPLORE, 0.5)
                            };
                            trajs.push((sops, sdmg, sk, wt));
                        }
                    }
                    // Also add pure zero-seed NN rollouts when using NN model to escape Beam basins!
                    if let Some(ref w) = gpu_nn {
                        let pure_n = (*cfg_rollouts / 2).max(512);
                        if let Ok((pdmg, _, _, _, sampled)) = engine.nn_policy_rollout_with_samples(
                            &gd_arc,
                            cfsr,
                            &work_cfg,
                            w,
                            &[],
                            pure_n,
                            roll_seed ^ 0x55AA_9966,
                            12,
                            12,
                        ) {
                            best_roll_dmg = best_roll_dmg.max(pdmg);
                            for (sdmg, sops, is_elite) in sampled {
                                let (sk, wt) = if is_elite {
                                    (SRC_ROLLOUT_ELITE, 1.8)
                                } else {
                                    (SRC_ROLLOUT_EXPLORE, 0.5)
                                };
                                trajs.push((sops, sdmg, sk, wt));
                            }
                        }
                    }
                }

                // Deduplicate trajectories by exact op byte sequence (keeping highest weight)
                let mut best_cfg_dmg = best_roll_dmg.max(auto_scale);
                for (_, d, _, _) in &trajs {
                    if *d > best_cfg_dmg {
                        best_cfg_dmg = *d;
                    }
                }
                let mut seen_seqs: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
                // Sort by weight desc then dmg desc so elite duplicates win
                trajs.sort_by(|a, b| {
                    b.3.partial_cmp(&a.3)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                });
                let before_s = all_samples.len();
                let mut kept_t = 0usize;
                for (ops, _, sk, wt) in trajs {
                    let key: Vec<u8> = ops.iter().map(combat_op_to_gpu_op).collect();
                    if !seen_seqs.insert(key) {
                        continue;
                    }
                    if extract_samples_from_ops(
                        &gd_arc,
                        cfsr,
                        ccfg,
                        &params,
                        auto_scale,
                        c_idx as u32,
                        &ops,
                        best_cfg_dmg,
                        sk,
                        wt,
                        &mut all_samples,
                    )
                    .is_ok()
                    {
                        kept_t += 1;
                    }
                }
                total_trajs += kept_t;
                if c_idx < 20 || (c_idx + 1) % 10 == 0 || c_idx + 1 == configs.len() {
                    println!(
                        "  [{:>2}/{}] {:<48} auto={:>10.0} best={:>10.0} ({:+.2}%) | {:>2} trajs (+{} samples)",
                        c_idx + 1,
                        configs.len(),
                        lbl,
                        auto_scale,
                        best_cfg_dmg,
                        (best_cfg_dmg / auto_scale - 1.0) * 100.0,
                        kept_t,
                        all_samples.len() - before_s
                    );
                }
            }

            write_dataset_shard(&out_path, &team_table, &all_samples)
                .unwrap_or_else(|e| panic!("write_dataset_shard failed: {}", e));
            let file_mb = fs::metadata(&out_path).map(|m| m.len() as f64 / (1024.0 * 1024.0)).unwrap_or(0.0);
            println!(
                "Done! Exported {} configs, {} trajectories, {} samples ({:.2} MiB) to {} in {:.1}s",
                team_table.len(),
                total_trajs,
                all_samples.len(),
                file_mb,
                out_path.display(),
                t_all.elapsed().as_secs_f64()
            );
        }
        "nn-search" => {
            let mut cfg = SimConfig::default();
            apply_enemy_cli_flags(&args, &mut cfg);
            let mut qpq_explicit = false;
            let mut nn_model_path = root.join("models").join("base_film_resmlp.hsrnn");
            let mut beam_width: usize = 2048;
            let mut num_rollouts: usize = 16384;
            let mut nn_blend: f64 = 1.0;
            let mut nn_prior: f64 = 0.002;
            let mut rng_seed: u64 = 20261208;
            let mut save_rotation = false;
            let mut show_timeline = true;
            let mut out_report: Option<String> = None;
            let mut out_ops: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--nn-model" if i + 1 < args.len() => {
                        nn_model_path = PathBuf::from(&args[i + 1]);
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
                    "--nn-blend" if i + 1 < args.len() => {
                        nn_blend = args[i + 1].parse().unwrap_or(1.0);
                        i += 2;
                    }
                    "--prior" if i + 1 < args.len() => {
                        nn_prior = args[i + 1].parse().unwrap_or(0.002);
                        i += 2;
                    }
                    "--seed" if i + 1 < args.len() => {
                        rng_seed = args[i + 1].parse().unwrap_or(20261208);
                        i += 2;
                    }
                    "--max-av" if i + 1 < args.len() => {
                        cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemy-preset" | "--enemies" | "--enemy-level" | "--toughness"
                    | "--enemy-speed"
                        if i + 1 < args.len() =>
                    {
                        i += 2;
                    }
                    "--qpq" if i + 1 < args.len() => {
                        qpq_explicit = true;
                        cfg.qpq_mode = match args[i + 1].as_str() {
                            "0" => QpqMode::PriorityList(vec!["1514".into(), "1515".into(), "1512".into()]),
                            "1" => QpqMode::PriorityList(vec!["1515".into(), "1514".into(), "1512".into()]),
                            "2" => QpqMode::PriorityList(vec!["1512".into(), "1514".into(), "1515".into()]),
                            "3" => QpqMode::LowestEnergyRatio,
                            _ => QpqMode::default(),
                        };
                        i += 2;
                    }
                    "--save-rotation" => {
                        save_rotation = true;
                        i += 1;
                    }
                    "--no-timeline" => {
                        show_timeline = false;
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
                    "--freesr" if i + 1 < args.len() => {
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            if !qpq_explicit {
                let rot_p = rotation_path_for_freesr(&root.join("rotations"), &freesr_path);
                if rot_p.exists() {
                    if let Ok(rec) = load_saved_rotation(&rot_p) {
                        if same_battle_conditions(&rec.config, &cfg) {
                            cfg.qpq_mode = rec.config.qpq_mode;
                        }
                    }
                }
            }
            let engine = global_gpu_engine().unwrap_or_else(|e| {
                eprintln!("GPU init error: {}", e);
                std::process::exit(1);
            });
            let model = NnModel::load(&nn_model_path)
                .unwrap_or_else(|e| panic!("Failed to load NN model {:?}: {}", nn_model_path, e));
            let gpu_w = engine
                .upload_nn_weights(model)
                .unwrap_or_else(|e| panic!("GPU NN upload failed: {}", e));
            let nn_cfg = NnSearchConfig {
                nn_value_blend: nn_blend,
                policy_prior_weight: nn_prior,
            };

            let gd_arc = Arc::new(gd);
            let mut auto_sim = BattleSim::new_shared(Arc::clone(&gd_arc), &fsr, cfg.clone()).unwrap();
            auto_sim.run_auto();

            let seed_policies = collect_seed_policies(&gd_arc, &fsr, &cfg);
            if let Some((top_dmg, top_pol)) = seed_policies.first() {
                if *top_dmg > auto_sim.total_damage + 1e-3 {
                    cfg.ai_policy = top_pol.clone();
                }
            }

            let (mut best_dmg, mut best_ops, mut best_sim, stats) = engine
                .nn_beam_search_combat(&gd_arc, &fsr, &cfg, &gpu_w, beam_width, nn_cfg)
                .unwrap_or_else(|e| panic!("nn-search beam failed: {}", e));

            let mut rollout_ms = 0.0;
            let mut rollout_gain = 0.0;
            if num_rollouts > 0 {
                // Pass 1: seeded NN policy rollout around NN-Beam winner
                if let Ok((rdmg, rops, rsim, rms)) = engine.nn_policy_rollout(
                    &gd_arc,
                    &fsr,
                    &cfg,
                    &gpu_w,
                    &best_ops,
                    num_rollouts,
                    rng_seed,
                ) {
                    rollout_ms += rms;
                    if rdmg > best_dmg {
                        rollout_gain += rdmg - best_dmg;
                        best_dmg = rdmg;
                        best_ops = rops;
                        best_sim = rsim;
                    }
                }
                // Pass 2: pure zero-seed NN policy rollout to discover non-beam basins
                let pure_n = (num_rollouts / 2).max(2048);
                if let Ok((pdmg, pops, psim, pms)) = engine.nn_policy_rollout(
                    &gd_arc,
                    &fsr,
                    &cfg,
                    &gpu_w,
                    &[],
                    pure_n,
                    rng_seed ^ 0xDEAD_BEEF,
                ) {
                    rollout_ms += pms;
                    if pdmg > best_dmg {
                        rollout_gain += pdmg - best_dmg;
                        best_dmg = pdmg;
                        best_ops = pops;
                        best_sim = psim;
                    }
                }
            }

            println!("=========================================================================");
            println!(
                "NN-Guided GPU Rotation Search | {} | Model: {}",
                engine.info.device_name,
                nn_model_path.display()
            );
            println!(
                "Config: {:?} | {:.0} AV | {} Target(s) | Beam={} | NN-Rollouts={} | Blend={:.2}",
                freesr_path, cfg.max_av, cfg.enemy_count, beam_width, num_rollouts, nn_blend
            );
            println!("=========================================================================");
            println!("  Default Auto AI    : {:>14.1}", auto_sim.total_damage);
            println!(
                "  NN-Guided Beam     : {:>14.1} (+{:.2}% vs Auto | {:.1} ms | {} evals)",
                stats.best_cpu_verified_damage,
                (stats.best_cpu_verified_damage / auto_sim.total_damage - 1.0) * 100.0,
                stats.elapsed_ms,
                stats.total_gpu_evals
            );
            if num_rollouts > 0 {
                println!(
                    "  + NN Policy Rollout: {:>14.1} (+{:.1} gain | {:.1} ms)",
                    best_dmg, rollout_gain, rollout_ms
                );
            }
            println!(
                "  CPU-Verified Parity: max_rel_err = {:.3e} | DPAV = {:.1}",
                stats.max_rel_parity_error,
                best_dmg / cfg.max_av
            );
            println!("-------------------------------------------------------------------------");

            let rep = best_sim.build_report();
            if show_timeline {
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
                fs::write(&p, serde_json::to_string_pretty(&rep).unwrap()).unwrap();
            }
            if let Some(p) = out_ops {
                fs::write(&p, serde_json::to_string_pretty(&best_ops).unwrap()).unwrap();
            }
            if save_rotation {
                let rot_path = rotation_path_for_freesr(&root.join("rotations"), &freesr_path);
                let freesr_fname = freesr_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("freesr-data.json");
                let saved = build_saved_rotation(
                    freesr_fname,
                    "nn-search",
                    auto_sim.total_damage,
                    RotationSearchMeta {
                        backend: "gpu-nn".to_string(),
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
                                "\nNEW RECORD! Updated rotation ({:.1} -> {:.1}, +{:.1}) at {}",
                                prev,
                                saved.total_damage,
                                saved.total_damage - prev,
                                path.display()
                            );
                        } else {
                            println!("\nSaved optimal NN rotation to {}", path.display());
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
        "nn-bench" => {
            let mut base_cfg = SimConfig::default();
            let preset_explicit = apply_enemy_cli_flags(&args, &mut base_cfg);
            let mut nn_model_path = root.join("models").join("base_film_resmlp.hsrnn");
            let mut beams: Vec<usize> = vec![256, 512, 1024, 2048];
            let mut num_rollouts: usize = 16384;
            let mut nn_blend: f64 = 1.0;
            let mut nn_prior: f64 = 0.002;
            let mut save_rotation = false;
            let mut dual_presets = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--nn-model" if i + 1 < args.len() => {
                        nn_model_path = PathBuf::from(&args[i + 1]);
                        i += 2;
                    }
                    "--beams" if i + 1 < args.len() => {
                        let parsed: Vec<usize> = args[i + 1]
                            .split(',')
                            .filter_map(|s| s.trim().parse::<usize>().ok())
                            .collect();
                        if !parsed.is_empty() {
                            beams = parsed;
                        }
                        i += 2;
                    }
                    "--rollouts" if i + 1 < args.len() => {
                        num_rollouts = args[i + 1].parse().unwrap_or(16384);
                        i += 2;
                    }
                    "--nn-blend" if i + 1 < args.len() => {
                        nn_blend = args[i + 1].parse().unwrap_or(1.0);
                        i += 2;
                    }
                    "--prior" if i + 1 < args.len() => {
                        nn_prior = args[i + 1].parse().unwrap_or(0.002);
                        i += 2;
                    }
                    "--max-av" if i + 1 < args.len() => {
                        base_cfg.max_av = args[i + 1].parse().unwrap_or(300.0);
                        i += 2;
                    }
                    "--enemies" | "--enemy-preset" | "--enemy-level" | "--toughness"
                    | "--enemy-speed" | "--freesr"
                        if i + 1 < args.len() =>
                    {
                        i += 2;
                    }
                    "--all-weakness" | "--no-all-weakness" => {
                        i += 1;
                    }
                    "--dual-presets" => {
                        dual_presets = true;
                        i += 1;
                    }
                    "--save-rotation" => {
                        save_rotation = true;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }

            let rot_path = rotation_path_for_freesr(&root.join("rotations"), &freesr_path);
            let existing_rec = if rot_path.exists() {
                load_saved_rotation(&rot_path).ok()
            } else {
                None
            };

            let engine = global_gpu_engine().unwrap_or_else(|e| {
                eprintln!("GPU init error: {}", e);
                std::process::exit(1);
            });
            let model = NnModel::load(&nn_model_path)
                .unwrap_or_else(|e| panic!("Failed to load NN model {:?}: {}", nn_model_path, e));
            let gpu_w = engine.upload_nn_weights(model).unwrap();
            let nn_cfg = NnSearchConfig {
                nn_value_blend: nn_blend,
                policy_prior_weight: nn_prior,
            };
            let gd_arc = Arc::new(gd);

            let mut run_cfgs: Vec<SimConfig> = Vec::new();
            if dual_presets {
                for preset in [EnemyPreset::BlackTideArcher4032050, EnemyPreset::Dummy] {
                    let mut c = base_cfg.clone();
                    c.apply_enemy_preset(preset);
                    if let Some(ref rec) = existing_rec {
                        c.qpq_mode = rec.config.qpq_mode.clone();
                    }
                    run_cfgs.push(c);
                }
            } else {
                let mut c = base_cfg;
                if let Some(ref rec) = existing_rec {
                    if !preset_explicit && same_battle_conditions(&c, &rec.config) {
                        c = rec.config.clone();
                    } else {
                        c.qpq_mode = rec.config.qpq_mode.clone();
                    }
                }
                run_cfgs.push(c);
            }

            for cfg in run_cfgs {
                let mut auto_sim = BattleSim::new_shared(Arc::clone(&gd_arc), &fsr, cfg.clone()).unwrap();
                auto_sim.run_auto();
                let auto_dmg = auto_sim.total_damage;

                println!("=================================================================================================");
                println!(
                    "Heuristic GPU Beam vs FiLM-ResMLP NN-Guided Search | {} | {}",
                    engine.info.device_name,
                    nn_model_path.display()
                );
                println!(
                    "Config: {:?} | Enemy: {:?} | {} Target(s) | Auto: {:.1}{}",
                    freesr_path,
                    cfg.enemy_preset,
                    cfg.enemy_count,
                    auto_dmg,
                    existing_rec
                        .as_ref()
                        .filter(|r| same_battle_conditions(&cfg, &r.config))
                        .map(|r| format!(" | Existing Saved Record: {:.1}", r.total_damage))
                        .unwrap_or_default()
                );
                println!("=================================================================================================");
                println!(
                    "{:<22} | {:>14} | {:>9} | {:>10} | {:>10}",
                    "Method", "Verified Dmg", "vs Auto", "Elapsed", "Parity Err"
                );
                println!("-------------------------------------------------------------------------------------------------");

                let mut best_heur_dmg = 0.0f64;
                let mut best_heur_ops: Vec<CombatOp> = Vec::new();
                let mut best_nn_dmg = 0.0f64;
                let mut best_nn_ops: Vec<CombatOp> = Vec::new();
                let mut best_nn_sim: Option<BattleSim> = None;

                for &bw in &beams {
                    let (hd, hops, _, hst) = engine
                        .beam_search_combat(&gd_arc, &fsr, &cfg, bw)
                        .expect("heur beam");
                    println!(
                        "{:<22} | {:>14.1} | {:>+8.2}% | {:>8.1}ms | {:>10.2e}",
                        format!("Heur GPU Beam-{}", bw),
                        hd,
                        (hd / auto_dmg - 1.0) * 100.0,
                        hst.elapsed_ms,
                        hst.max_rel_parity_error
                    );
                    if hd > best_heur_dmg {
                        best_heur_dmg = hd;
                        best_heur_ops = hops;
                    }

                    let (nd, nops, nsim, nst) = engine
                        .nn_beam_search_combat(&gd_arc, &fsr, &cfg, &gpu_w, bw, nn_cfg)
                        .expect("nn beam");
                    println!(
                        "{:<22} | {:>14.1} | {:>+8.2}% | {:>8.1}ms | {:>10.2e}  (NN-Heur: {:+.1})",
                        format!("NN   GPU Beam-{}", bw),
                        nd,
                        (nd / auto_dmg - 1.0) * 100.0,
                        nst.elapsed_ms,
                        nst.max_rel_parity_error,
                        nd - hd
                    );
                    if nd > best_nn_dmg {
                        best_nn_dmg = nd;
                        best_nn_ops = nops;
                        best_nn_sim = Some(nsim);
                    }
                }

                if num_rollouts > 0 {
                    let (hrd, _, _, hrms) = engine
                        .rollout_refine(&gd_arc, &fsr, &cfg, &best_heur_ops, num_rollouts, 20261202)
                        .expect("heur rollout");
                    println!(
                        "{:<22} | {:>14.1} | {:>+8.2}% | {:>8.1}ms | {:>10}",
                        format!("Heur + Rollout-{}", num_rollouts),
                        hrd,
                        (hrd / auto_dmg - 1.0) * 100.0,
                        hrms,
                        "CPU-exact"
                    );
                    let (nrd, nrops, nrsim, nrms) = engine
                        .nn_policy_rollout(&gd_arc, &fsr, &cfg, &gpu_w, &best_nn_ops, num_rollouts, 20261208)
                        .expect("nn rollout");
                    let mut final_nn = nrd;
                    let mut final_ops = nrops;
                    let mut final_sim = nrsim;
                    if let Ok((pd, pops, psim, pms)) = engine.nn_policy_rollout(
                        &gd_arc,
                        &fsr,
                        &cfg,
                        &gpu_w,
                        &[],
                        (num_rollouts / 2).max(2048),
                        20261209,
                    ) {
                        println!(
                            "{:<22} | {:>14.1} | {:>+8.2}% | {:>8.1}ms | {:>10}",
                            format!("NN Pure Rollout-{}", (num_rollouts / 2).max(2048)),
                            pd,
                            (pd / auto_dmg - 1.0) * 100.0,
                            pms,
                            "CPU-exact"
                        );
                        if pd > final_nn {
                            final_nn = pd;
                            final_ops = pops;
                            final_sim = psim;
                        }
                    }
                    println!(
                        "{:<22} | {:>14.1} | {:>+8.2}% | {:>8.1}ms | {:>10}  (vs Heur+R: {:+.1})",
                        format!("NN   + Rollout-{}", num_rollouts),
                        final_nn,
                        (final_nn / auto_dmg - 1.0) * 100.0,
                        nrms,
                        "CPU-exact",
                        final_nn - hrd
                    );
                    if final_nn > best_nn_dmg {
                        best_nn_dmg = final_nn;
                        best_nn_ops = final_ops;
                        best_nn_sim = Some(final_sim);
                    }
                }
                let _ = best_nn_dmg;
                println!("=================================================================================================");

                if save_rotation && !dual_presets {
                    if let Some(sim) = best_nn_sim {
                        let rep = sim.build_report();
                        let freesr_fname = freesr_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("freesr-data.json");
                        let saved = build_saved_rotation(
                            freesr_fname,
                            "nn-search",
                            auto_dmg,
                            RotationSearchMeta {
                                backend: "gpu-nn".to_string(),
                                beam_width: *beams.iter().max().unwrap_or(&2048),
                                rollouts: num_rollouts,
                                op_count: best_nn_ops.len(),
                            },
                            &rep,
                            best_nn_ops,
                        );
                        match save_rotation_to_path(&rot_path, &saved, SavePolicy::KeepBestForSameConditions) {
                            Ok(SaveOutcome::Written { path, previous_damage }) => {
                                println!(
                                    "NEW RECORD saved to {} ({:?} -> {:.1})",
                                    path.display(),
                                    previous_damage,
                                    saved.total_damage
                                );
                            }
                            Ok(SaveOutcome::KeptExisting { existing_damage, candidate_damage, .. }) => {
                                println!(
                                    "Kept existing rotation ({:.1} >= {:.1})",
                                    existing_damage, candidate_damage
                                );
                            }
                            Err(e) => eprintln!("Save rotation error: {}", e),
                        }
                    }
                }
            }
        }
        "nn-parity" => {
            let mut nn_model_path = PathBuf::from("nn/checkpoints/parity_test.hsrnn");
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--nn-model" && i + 1 < args.len() {
                    nn_model_path = PathBuf::from(&args[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let engine = global_gpu_engine().expect("gpu init");
            let model = NnModel::load(&nn_model_path).expect("load hsrnn");
            let gd_arc = Arc::new(gd);
            let mut cfg = SimConfig::default();
            apply_enemy_cli_flags(&args, &mut cfg);
            let auto_scale = canonical_auto_scale(&gd_arc, &fsr, &cfg).unwrap();
            let mut sim = BattleSim::new_shared(Arc::clone(&gd_arc), &fsr, cfg).unwrap();
            let params = pack_team_params(&sim);
            let mut states = Vec::new();
            let mut step_n = 0usize;
            while !sim.finished && states.len() < 32 && step_n < 160 {
                if step_n % 4 == 0 {
                    states.push(hsr_battle_simulator::gpu::pack_sim_state(&sim));
                }
                step_n += 1;
                if let Some((cid, tgt)) = sim.ai_pick_ult() {
                    let _ = sim.execute_ultimate(&cid, tgt.as_deref());
                } else if let Some((cid, _)) = sim.pending_actor.clone() {
                    let c = sim.ai_pick_action(&cid);
                    let _ = sim.execute_player_action(c);
                } else {
                    let _ = sim.step_to_next_event();
                }
            }
            let tf = extract_team_features(&params, auto_scale);
            let film = model.encode_team(&tf);
            let gpu_w = engine.upload_nn_weights(model.clone()).unwrap();
            let (gpu_vals, gpu_probs) = engine
                .nn_eval_states_batch(&gpu_w, &params, &states, auto_scale)
                .unwrap();
            let mut state_vecs = Vec::new();
            let mut cpu_vals = Vec::new();
            let mut cpu_probs = Vec::new();
            for st in &states {
                let (sf, mask) = hsr_battle_simulator::nn::extract_state_features(&params, st, auto_scale);
                let (v, _, pr) = model.forward_state(&film, &sf, &mask);
                state_vecs.push(sf.to_vec());
                cpu_vals.push(v);
                cpu_probs.push(pr.to_vec());
            }
            let payload = serde_json::json!({
                "team_feats": tf.to_vec(),
                "state_feats": state_vecs,
                "cpu_vals": cpu_vals,
                "cpu_probs": cpu_probs,
                "gpu_vals": gpu_vals,
                "gpu_probs": gpu_probs.iter().map(|a| a.to_vec()).collect::<Vec<_>>(),
            });
            println!("{}", payload);
        }
        "sync-rotations" => {
            let mut beam_width: usize = 1024;
            let mut num_rollouts: usize = 8192;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--beam" if i + 1 < args.len() => {
                        beam_width = args[i + 1].parse().unwrap_or(1024);
                        i += 2;
                    }
                    "--rollouts" if i + 1 < args.len() => {
                        num_rollouts = args[i + 1].parse().unwrap_or(8192);
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            let rot_dir = root.join("rotations");
            let fsr_dir = root.join("freesr-data");
            let gd_arc = Arc::new(gd);
            let mut engine_opt: Option<hsr_battle_simulator::gpu::GpuEngine> = None;

            let mut files: Vec<PathBuf> = fs::read_dir(&rot_dir)
                .expect("read rotations dir")
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
                .collect();
            files.sort();

            let mut unchanged = 0usize;
            let mut updated = 0usize;
            for rot_path in files {
                let fname = rot_path.file_name().unwrap().to_str().unwrap().to_string();
                let fsr_path = freesr_path_for_rotation(&fsr_dir, &rot_path);
                let rot = load_saved_rotation(&rot_path).unwrap_or_else(|e| panic!("{}: {}", fname, e));
                let fsr = load_freesr(&fsr_path).unwrap_or_else(|e| panic!("{}: {}", fname, e));

                let replay_res = replay_ops(&gd_arc, &fsr, &rot.config, &rot.ops);
                if let Ok(ref sim_ok) = replay_res {
                    if (sim_ok.total_damage - rot.total_damage).abs() < 1e-2 {
                        unchanged += 1;
                        println!("[OK]     {:<58} | {:>12.1} (unchanged)", fname, rot.total_damage);
                        continue;
                    }
                }

                let reason = match &replay_res {
                    Ok(s) => format!("replayed {:.1} vs saved {:.1}", s.total_damage, rot.total_damage),
                    Err(e) => format!("old ops invalid: {}", e),
                };

                if engine_opt.is_none() {
                    engine_opt = Some(hsr_battle_simulator::gpu::GpuEngine::init().expect("GPU init"));
                }
                let engine = engine_opt.as_ref().unwrap();

                let mut cfg = rot.config.clone();
                let mut auto_sim = BattleSim::new_shared(Arc::clone(&gd_arc), &fsr, cfg.clone()).unwrap();
                auto_sim.run_auto();
                let seed_policies = collect_seed_policies(&gd_arc, &fsr, &cfg);
                if let Some((top_dmg, top_pol)) = seed_policies.first() {
                    if *top_dmg > auto_sim.total_damage + 1e-3 {
                        cfg.ai_policy = top_pol.clone();
                    }
                }

                let (mut best_dmg, mut best_ops, mut best_sim, _) = engine
                    .beam_search_combat(&gd_arc, &fsr, &cfg, beam_width)
                    .unwrap_or_else(|e| panic!("GPU beam failed on {}: {}", fname, e));
                if num_rollouts > 0 {
                    if let Ok((rdmg, rops, rsim, _)) =
                        engine.rollout_refine(&gd_arc, &fsr, &cfg, &best_ops, num_rollouts, 42)
                    {
                        if rdmg > best_dmg + 1e-3 {
                            best_dmg = rdmg;
                            best_ops = rops;
                            best_sim = rsim;
                        }
                    }
                }
                if let Ok(replayed_old) = replay_res {
                    if replayed_old.total_damage > best_dmg + 1e-3 {
                        best_dmg = replayed_old.total_damage;
                        best_ops = rot.ops.clone();
                        best_sim = replayed_old;
                    }
                }

                // Independent CPU replay verification before writing
                let verified = replay_ops(&gd_arc, &fsr, &best_sim.config, &best_ops)
                    .unwrap_or_else(|e| panic!("Verified replay failed on {}: {}", fname, e));
                assert!((verified.total_damage - best_dmg).abs() < 1e-2);
                let rep = verified.build_report();
                let saved = build_saved_rotation(
                    &fname,
                    "gpu-beam",
                    auto_sim.total_damage,
                    RotationSearchMeta {
                        backend: "gpu".to_string(),
                        beam_width,
                        rollouts: num_rollouts,
                        op_count: best_ops.len(),
                    },
                    &rep,
                    best_ops,
                );
                save_rotation_to_path(&rot_path, &saved, SavePolicy::AlwaysOverwrite)
                    .unwrap_or_else(|e| panic!("Failed to save {}: {}", fname, e));
                updated += 1;
                println!(
                    "[SYNCED] {:<58} | {:>12.1} -> {:>12.1} ({})",
                    fname, rot.total_damage, saved.total_damage, reason
                );
            }
            println!("\nRotation sync complete: {} unchanged, {} updated.", unchanged, updated);
        }
        _ => {
            eprintln!("Usage: hsr-battle-simulator [sim | gpu-beam [--beam 2048] [--rollouts 16384] [--nn-model path.hsrnn] [--save-rotation] | sync-rotations [--beam 1024] [--rollouts 8192] | gpu-bench | nn-export [--out nn/data/round0.bin] [--nn-model path.hsrnn] [--synthetic 48] | nn-search [--nn-model models/base_film_resmlp.hsrnn] [--beam 2048] [--rollouts 16384] [--save-rotation] | nn-bench [--nn-model models/base_film_resmlp.hsrnn] | optimize [--gpu] [--nn-model path.hsrnn] [--beam 512] [--out-freesr path.json] | replay (--rotation path.json | --summary path.json) | serve [--port 8765]]");
        }
    }
}
