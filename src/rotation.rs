use crate::gold::GoldCalculationResult;
use crate::optimizer::CombatOp;
use crate::sim::SimReport;
use crate::stats::FinalStats;
use crate::types::{ActionLog, SimConfig};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ROTATION_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotationSearchMeta {
    pub backend: String,
    pub beam_width: usize,
    pub rollouts: usize,
    pub op_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotationCharSummary {
    pub char_id: String,
    pub name: String,
    pub level: u32,
    pub rank: u32,
    pub lightcone_id: String,
    pub lightcone: String,
    pub lightcone_rank: u32,
    pub total_damage: f64,
    pub damage_share: f64,
    pub dps_per_av: f64,
    pub out_of_combat_panel: FinalStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerActionStep {
    pub step: usize,
    pub log_index: usize,
    pub av: f64,
    pub actor_id: String,
    pub actor_name: String,
    pub action: String,
    pub action_kind: String,
    pub skill_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub sp_before: i32,
    pub sp_after: i32,
    pub energy_after: f64,
    pub energy_max: f64,
    pub damage: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_events: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub index: usize,
    pub av: f64,
    pub delta_av: f64,
    pub actor_id: String,
    pub actor_name: String,
    pub action_kind: String,
    pub skill_name: String,
    pub sp_before: i32,
    pub sp_after: i32,
    pub energy_before: f64,
    pub energy_after: f64,
    pub energy_max: f64,
    pub total_damage: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRotation {
    pub schema_version: u32,
    pub freesr_file: String,
    pub source_command: String,
    pub saved_at_unix: u64,
    pub total_damage: f64,
    pub dpav: f64,
    pub auto_baseline_damage: f64,
    pub gold: GoldCalculationResult,
    pub search: RotationSearchMeta,
    pub config: SimConfig,
    pub characters: Vec<RotationCharSummary>,
    pub pre_battle_techniques: Vec<String>,
    pub player_actions: Vec<PlayerActionStep>,
    pub timeline: Vec<TimelineEvent>,
    pub ops: Vec<CombatOp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavePolicy {
    /// Always overwrite the target rotation file (used by `optimize --out-freesr`).
    AlwaysOverwrite,
    /// If an existing rotation file has the same battle conditions and >= damage, keep it.
    KeepBestForSameConditions,
}

#[derive(Debug, Clone)]
pub enum SaveOutcome {
    Written {
        path: PathBuf,
        previous_damage: Option<f64>,
    },
    KeptExisting {
        path: PathBuf,
        existing_damage: f64,
        candidate_damage: f64,
    },
}

/// Resolve `rotations/<same-filename-as-freesr>`.
pub fn rotation_path_for_freesr(rotations_dir: &Path, freesr_path: &Path) -> PathBuf {
    let fname = freesr_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("freesr-data.json");
    rotations_dir.join(fname)
}

/// Resolve `freesr-data/<same-filename-as-rotation>`.
pub fn freesr_path_for_rotation(freesr_dir: &Path, rotation_path: &Path) -> PathBuf {
    let fname = rotation_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("freesr-data.json");
    freesr_dir.join(fname)
}

/// Compare fixed battle environment conditions while ignoring search-tunable strategy knobs
/// (`qpq_mode`, `ai_policy`, `robins_ult_target`) so sweeping QPQ/policy keeps the best score.
pub fn same_battle_conditions(a: &SimConfig, b: &SimConfig) -> bool {
    (a.max_av - b.max_av).abs() < 1e-6
        && a.enemy_preset == b.enemy_preset
        && a.enemy_count == b.enemy_count
        && a.enemy_level == b.enemy_level
        && (a.enemy_toughness - b.enemy_toughness).abs() < 1e-6
        && (a.enemy_speed - b.enemy_speed).abs() < 1e-6
        && a.use_techniques == b.use_techniques
        && a.rank_overrides == b.rank_overrides
        && a.crit_mode == b.crit_mode
        && a.all_weakness == b.all_weakness
        && (a.non_weak_resistance - b.non_weak_resistance).abs() < 1e-6
}

fn is_player_input_log(log: &ActionLog) -> bool {
    matches!(
        log.action_kind.as_str(),
        "basic" | "enhanced_basic" | "skill" | "ultra"
    ) && !log.skill_name.contains("(秘技)")
        && !log.skill_name.contains("(自动战技)")
        && !log.skill_name.contains("(零号连线")
}

fn short_action_label(action_kind: &str) -> &'static str {
    match action_kind {
        "basic" => "A",
        "enhanced_basic" => "强A",
        "skill" => "E",
        "ultra" => "Q",
        _ => "?",
    }
}

fn extract_target_from_skill_name(skill_name: &str) -> Option<String> {
    skill_name
        .split_once("->")
        .map(|(_, rhs)| rhs.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn summarize_auto_event(log: &ActionLog) -> Option<String> {
    match log.action_kind.as_str() {
        "follow_up" | "memo_skill" | "countdown" | "chain" | "enemy" => {
            Some(format!("[{:.2} AV] {}·{}", log.av, log.actor_name, log.skill_name))
        }
        "lightcone" => {
            let detail = log.notes.first().cloned().unwrap_or_else(|| log.skill_name.clone());
            Some(format!("[{:.2} AV] {}", log.av, detail))
        }
        "passive" if log.skill_name.contains("额外回合") => {
            Some(format!("[{:.2} AV] {}·{}", log.av, log.actor_name, log.skill_name))
        }
        _ => None,
    }
}

pub fn build_saved_rotation(
    freesr_file: &str,
    source_command: &str,
    auto_baseline_damage: f64,
    search: RotationSearchMeta,
    report: &SimReport,
    ops: Vec<CombatOp>,
) -> SavedRotation {
    let saved_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let characters = report
        .characters
        .iter()
        .map(|c| RotationCharSummary {
            char_id: c.char_id.clone(),
            name: c.name.clone(),
            level: c.level,
            rank: c.rank,
            lightcone_id: c.lightcone_id.clone(),
            lightcone: c.lightcone.clone(),
            lightcone_rank: c.lightcone_rank,
            total_damage: c.total_damage,
            damage_share: c.damage_share,
            dps_per_av: c.dps_per_av,
            out_of_combat_panel: c.out_of_combat_panel.clone(),
        })
        .collect();

    let mut pre_battle_techniques = Vec::new();
    let mut player_actions = Vec::new();
    let mut timeline = Vec::with_capacity(report.logs.len());
    let mut pending_auto_events: Vec<String> = Vec::new();

    for log in &report.logs {
        timeline.push(TimelineEvent {
            index: log.index,
            av: log.av,
            delta_av: log.delta_av,
            actor_id: log.actor_id.clone(),
            actor_name: log.actor_name.clone(),
            action_kind: log.action_kind.clone(),
            skill_name: log.skill_name.clone(),
            sp_before: log.sp_before,
            sp_after: log.sp_after,
            energy_before: log.energy_before,
            energy_after: log.energy_after,
            energy_max: log.energy_max,
            total_damage: log.total_damage,
            notes: log.notes.clone(),
        });

        if log.action_kind == "technique" {
            pre_battle_techniques.push(format!("{}·{}", log.actor_name, log.skill_name));
            continue;
        }

        if is_player_input_log(log) {
            let step_num = player_actions.len() + 1;
            let target = if log.action_kind == "ultra" {
                extract_target_from_skill_name(&log.skill_name)
            } else {
                None
            };
            player_actions.push(PlayerActionStep {
                step: step_num,
                log_index: log.index,
                av: log.av,
                actor_id: log.actor_id.clone(),
                actor_name: log.actor_name.clone(),
                action: short_action_label(&log.action_kind).to_string(),
                action_kind: log.action_kind.clone(),
                skill_name: log.skill_name.clone(),
                target,
                sp_before: log.sp_before,
                sp_after: log.sp_after,
                energy_after: log.energy_after,
                energy_max: log.energy_max,
                damage: log.total_damage,
                after_events: std::mem::take(&mut pending_auto_events),
                notes: log.notes.clone(),
            });
        } else if let Some(summary) = summarize_auto_event(log) {
            pending_auto_events.push(summary);
        }
    }

    SavedRotation {
        schema_version: ROTATION_SCHEMA_VERSION,
        freesr_file: freesr_file.to_string(),
        source_command: source_command.to_string(),
        saved_at_unix,
        total_damage: report.total_damage,
        dpav: report.dpav,
        auto_baseline_damage,
        gold: report.gold.clone(),
        search,
        config: report.config.clone(),
        characters,
        pre_battle_techniques,
        player_actions,
        timeline,
        ops,
    }
}

pub fn load_saved_rotation(path: &Path) -> Result<SavedRotation, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read rotation file {}: {}", path.display(), e))?;
    serde_json::from_str::<SavedRotation>(&text)
        .map_err(|e| format!("Failed to parse rotation JSON {}: {}", path.display(), e))
}

pub fn save_rotation_to_path(
    path: &Path,
    rotation: &SavedRotation,
    policy: SavePolicy,
) -> Result<SaveOutcome, String> {
    let mut previous_damage: Option<f64> = None;

    if path.exists() {
        if let Ok(existing) = load_saved_rotation(path) {
            previous_damage = Some(existing.total_damage);
            if policy == SavePolicy::KeepBestForSameConditions
                && same_battle_conditions(&existing.config, &rotation.config)
                && rotation.total_damage <= existing.total_damage + 1e-6
            {
                return Ok(SaveOutcome::KeptExisting {
                    path: path.to_path_buf(),
                    existing_damage: existing.total_damage,
                    candidate_damage: rotation.total_damage,
                });
            }
        }
    }

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Failed to create rotations dir {}: {}", parent.display(), e)
            })?;
        }
    }

    let json = serde_json::to_string_pretty(rotation)
        .map_err(|e| format!("Failed to serialize rotation JSON: {}", e))?;
    fs::write(path, json)
        .map_err(|e| format!("Failed to write rotation file {}: {}", path.display(), e))?;

    Ok(SaveOutcome::Written {
        path: path.to_path_buf(),
        previous_damage,
    })
}
