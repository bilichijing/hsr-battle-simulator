use hsr_battle_simulator::data::{load_freesr, load_game_data};
use hsr_battle_simulator::optimizer::{
    config_from_team, replay_ops, run_full_optimization_with_options, OptimizationSummary,
    OptimizerOptions,
};
use hsr_battle_simulator::server::run_server;
use hsr_battle_simulator::sim::BattleSim;
use hsr_battle_simulator::types::SimConfig;
use std::env;
use std::fs;
use std::path::PathBuf;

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
    let mut freesr_path = root.join("freesr-data").join("freesr-data.json");
    for i in 2..args.len() {
        if args[i] == "--freesr" && i + 1 < args.len() {
            freesr_path = PathBuf::from(&args[i + 1]);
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
                "HSR 4.7.54 Battle Simulator | {:.2} AV | {} Dummy Lv{} (Toughness {:.0})",
                report.total_av,
                report.config.enemy_count,
                report.config.enemy_level,
                report.config.enemy_toughness
            );
            println!("Config: {:?}", freesr_path);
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
            let mut fsr_opt = fsr.clone();
            let mut beam_width: usize = 64;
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
            let mut summary_path: Option<String> = None;
            let mut out_json: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--summary" if i + 1 < args.len() => {
                        summary_path = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--enemies" if i + 1 < args.len() => {
                        cfg.enemy_count = args[i + 1].parse().unwrap_or(1);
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
            let sp = summary_path.expect("replay requires --summary <path>");
            let txt = fs::read_to_string(&sp).expect("read summary JSON");
            let summary: OptimizationSummary =
                serde_json::from_str(&txt).expect("parse OptimizationSummary");
            let final_cfg = config_from_team(&cfg, &summary.best_team);
            let mut sim_auto = BattleSim::new(gd.clone(), &fsr, final_cfg.clone()).unwrap();
            sim_auto.run_auto();
            let sim_beam = replay_ops(&gd, &fsr, &final_cfg, &summary.best_beam_ops)
                .expect("replay best_beam_ops cleanly");
            println!(
                "REPLAY ({} enemies) | Auto: {:.1} | Beam Replay: {:.1} (DPAV {:.1})",
                final_cfg.enemy_count,
                sim_auto.total_damage,
                sim_beam.total_damage,
                sim_beam.total_damage / final_cfg.max_av
            );
            let rep = sim_beam.build_report();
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
        _ => {
            eprintln!("Usage: hsr-battle-simulator [sim | optimize [--beam 64] [--out-freesr path.json] [--out-summary path.json] | serve [--port 8765]]");
        }
    }
}
