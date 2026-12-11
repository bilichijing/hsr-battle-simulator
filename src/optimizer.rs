use crate::data::{
    FreesrLightconeRaw, FreesrRelicRaw, FreesrRoot, FreesrSubAffixRaw, GameData,
};
use crate::sim::{BattleSim, ID_ASTRA, ID_ELLEN, ID_HUOHUO, ID_ROBINS};
use crate::types::{ActionChoice, AiPolicy, QpqMode, SimConfig};
use serde::{Deserialize, Serialize};

// ── Strict Legal Constraints ──
// Ellen LC default locked to 23066 S1 (雨天请勿排班); optional Herta Shop 5* LC 24000 (记一位星神的陨落)
pub const ELLEN_LOCKED_LC: &str = "23066";
pub const ELLEN_HERTA_LC: &str = "24000";
// Astra: 4* & 3* Shaman LCs (Lv80 S5)
pub const ASTRA_LEGAL_LCS: &[&str] = &[
    "21018", // 舞！舞！舞！
    "21004", // 记忆中的模样
    "20012", // 轮契
    "21036", // 美梦小镇大冒险
    "22002", // 为了明日的旅途
    "22005", // 永远的迷境饭
    "20005", // 齐颂
    "20019", // 调和
];
// Astra signature 5* LC (闪亮如她), enabled explicitly via `--astra-lc 23067:<rank>`
pub const ASTRA_SIG_LC: &str = "23067";
// RobinS: 24005 (记忆永不落幕 S5) + 4* & 3* Memory LCs (Lv80 S5)
pub const ROBINS_LEGAL_LCS: &[&str] = &[
    "24005", // 记忆永不落幕
    "21054", // 故事的下一页
    "21057", // 花儿不会忘记
    "21052", // 多流汗，少流泪
    "21050", // 胜利只在朝夕间
    "20021", // 焚影
    "20022", // 溯忆
];
// RobinS signature 5* LC (你将起身歌唱), enabled explicitly via `--robins-lc 23063:<rank>`
pub const ROBINS_SIG_LC: &str = "23063";
// Huohuo: 4* & 3* Priest LCs (Lv80 S5)
pub const HUOHUO_LEGAL_LCS: &[&str] = &[
    "21055", // 直到明天的明天
    "21021", // 等价交换
    "21007", // 同一种心情
    "21000", // 一场术后对话
    "20015", // 蕃息
    "20008", // 嘉果
    "21048", // 梦的蒙太奇
];

// Strict substat effective roll limits requested by user:
// - Ellen (1514): total effective rolls {ATK%, ATK_FLAT, SPD, CR, CD} <= 45
//                 AND offensive rolls {ATK%, ATK_FLAT, CR, CD} <= 40
// - Teammates (Astra / RobinS / Huohuo): total effective rolls <= 40
// - Any single effective substat total count across 6 pieces <= 20
pub const BUDGET_ELLEN: u32 = 45;
pub const BUDGET_ELLEN_OFFENSIVE: u32 = 40;
pub const BUDGET_ASTRA: u32 = 40;
pub const BUDGET_ROBINS: u32 = 40;
pub const BUDGET_HUOHUO: u32 = 40;
pub const MAX_SINGLE_EFF_SUB: u32 = 20;

// Substat IDs
const SUB_HP_FLAT: u32 = 1;
const SUB_ATK_FLAT: u32 = 2;
const SUB_DEF_FLAT: u32 = 3;
const SUB_HP_PCT: u32 = 4;
const SUB_ATK_PCT: u32 = 5;
const SUB_DEF_PCT: u32 = 6;
const SUB_SPD: u32 = 7;
const SUB_CR: u32 = 8;
const SUB_CD: u32 = 9;
const SUB_EHR: u32 = 10;
const SUB_ERES: u32 = 11;
const SUB_BE: u32 = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharLoadout {
    pub lightcone_id: String,
    pub lightcone_rank: u32,
    pub outer_set_a: u32,
    pub outer_set_b: u32, // same as outer_set_a for 4pc, different for 2+2
    pub planar_set: u32,
    pub body_main: u32,
    pub boots_main: u32,
    pub orb_main: u32,
    pub rope_main: u32,
    pub spd_rolls: u32,
    pub stat_bias: u8, // character-specific split of remaining rolls
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamLoadout {
    pub ellen: CharLoadout,
    pub astra: CharLoadout,
    pub robins: CharLoadout,
    pub huohuo: CharLoadout,
    pub qpq_preset: u8,
    pub policy: AiPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizerOptions {
    /// Include Quantum 4pc (108 繁星璀璨的天才) in Ellen's outer relic candidate pool.
    pub allow_quantum_ellen: bool,
    /// Include Quid Pro Quo (21021 等价交换) in Huohuo's lightcone candidate pool.
    pub allow_qpq: bool,
    /// Optional locked lightcone `(lc_id, superimposition_rank)` for Ellen (default `23066` S1; e.g. `Some(("24000".into(), 5))`).
    #[serde(default)]
    pub ellen_locked_lc: Option<(String, u32)>,
    /// Optional locked lightcone `(lc_id, superimposition_rank)` for Astra (e.g. `Some(("23067".into(), 1))`).
    pub astra_locked_lc: Option<(String, u32)>,
    /// Optional locked lightcone `(lc_id, superimposition_rank)` for RobinS (e.g. `Some(("23063".into(), 1))`).
    pub robins_locked_lc: Option<(String, u32)>,
    /// Optional locked lightcone `(lc_id, superimposition_rank)` for Huohuo (e.g. `Some(("21021".into(), 5))`).
    pub huohuo_locked_lc: Option<(String, u32)>,
    /// Accelerate combat Beam Search & Rollout Refinement on local OpenCL GPU (e.g. RTX 4060).
    pub use_gpu: bool,
    /// Number of parallel GPU rollouts for final rotation refinement when `use_gpu` is true.
    pub gpu_rollouts: usize,
    /// When set and `save_freesr_path` is provided, also save the verified optimal rotation JSON
    /// under this directory using the exact normalized `{N}-cost-*.json` filename.
    #[serde(default)]
    pub save_rotation_dir: Option<std::path::PathBuf>,
    /// Optional `.hsrnn` neural network weights path for NN-guided GPU rotation search.
    #[serde(default)]
    pub nn_model_path: Option<std::path::PathBuf>,
}

impl Default for OptimizerOptions {
    fn default() -> Self {
        Self {
            allow_quantum_ellen: true,
            allow_qpq: true,
            ellen_locked_lc: None,
            astra_locked_lc: None,
            robins_locked_lc: None,
            huohuo_locked_lc: None,
            use_gpu: false,
            gpu_rollouts: 8192,
            save_rotation_dir: None,
            nn_model_path: None,
        }
    }
}

/// Dispatch combat Beam Search to local OpenCL GPU when `use_gpu` is true (with automatic CPU fallback).
pub fn beam_search_combat_auto(
    gd: &std::sync::Arc<GameData>,
    fsr: &FreesrRoot,
    cfg: &SimConfig,
    beam_width: usize,
    use_gpu: bool,
) -> (f64, Vec<CombatOp>, BattleSim) {
    if use_gpu {
        match crate::gpu::global_gpu_engine()
            .and_then(|eng| eng.beam_search_combat(gd, fsr, cfg, beam_width))
        {
            Ok((dmg, ops, sim, _stats)) => return (dmg, ops, sim),
            Err(e) => {
                eprintln!("[GPU fallback -> CPU] {}", e);
            }
        }
    }
    beam_search_combat(gd, fsr, cfg, beam_width)
}

fn forbidden_sub_for(slot: u32, main_id: u32) -> Option<u32> {
    match slot {
        1 => Some(SUB_HP_FLAT),
        2 => Some(SUB_ATK_FLAT),
        3 => match main_id {
            1 => Some(SUB_HP_PCT),
            2 => Some(SUB_ATK_PCT),
            3 => Some(SUB_DEF_PCT),
            4 => Some(SUB_CR),
            5 => Some(SUB_CD),
            7 => Some(SUB_EHR),
            _ => None,
        },
        4 => match main_id {
            1 => Some(SUB_HP_PCT),
            2 => Some(SUB_ATK_PCT),
            3 => Some(SUB_DEF_PCT),
            4 => Some(SUB_SPD),
            _ => None,
        },
        5 => match main_id {
            1 => Some(SUB_HP_PCT),
            2 => Some(SUB_ATK_PCT),
            3 => Some(SUB_DEF_PCT),
            _ => None,
        },
        6 => match main_id {
            1 => Some(SUB_BE),
            3 => Some(SUB_HP_PCT),
            4 => Some(SUB_ATK_PCT),
            5 => Some(SUB_DEF_PCT),
            _ => None,
        },
        _ => None,
    }
}

/// Pure dead filler substats guaranteed to have ZERO combat benefit for each character
/// (so dead rolls never accidentally contribute effective stats!).
fn dead_pool_for_char(avatar_id: u32, planar_set: u32) -> Vec<u32> {
    match avatar_id {
        // Ellen: strictly pure dead fillers {DEF_FLAT, DEF%, EHR, BE} (zero HP/ATK/ERES leakage)
        1514 => vec![SUB_DEF_FLAT, SUB_DEF_PCT, SUB_EHR, SUB_BE],
        // Astra: HP/DEF/EHR (+ ERES unless Keel 310) give zero damage/transfer/speed
        1515 => {
            let mut v = vec![SUB_DEF_FLAT, SUB_DEF_PCT, SUB_EHR, SUB_HP_FLAT, SUB_HP_PCT];
            if planar_set != 310 {
                v.push(SUB_ERES);
            }
            v.push(SUB_BE);
            v
        }
        // RobinS: DEF/EHR (+ ERES unless Keel 310) / BE / ATK_FLAT give zero HP/CR/CD/SPD (keep ATK low!)
        1512 => {
            let mut v = vec![SUB_DEF_FLAT, SUB_DEF_PCT, SUB_EHR, SUB_BE];
            if planar_set != 310 {
                v.push(SUB_ERES);
            }
            v.push(SUB_ATK_FLAT);
            v
        }
        // Huohuo: Basic scales on HP%, so DEF/ATK/EHR/BE give zero heal/HP/SPD/damage
        1217 => {
            let mut v = vec![SUB_DEF_FLAT, SUB_DEF_PCT, SUB_EHR, SUB_ATK_FLAT, SUB_ATK_PCT, SUB_BE];
            if planar_set != 310 {
                v.push(SUB_ERES);
            }
            v
        }
        _ => vec![SUB_DEF_FLAT, SUB_DEF_PCT, SUB_EHR, SUB_BE, SUB_HP_FLAT, SUB_ATK_FLAT],
    }
}

/// Offensive (non-SPD) effective substat IDs for Ellen (1514), strictly capped at `<= 40`.
pub fn ellen_offensive_sub_ids() -> Vec<u32> {
    vec![SUB_CR, SUB_CD, SUB_ATK_PCT, SUB_ATK_FLAT]
}

/// Per-character maximum total effective substat rolls across 6 pieces (45 for Ellen, 40 for teammates).
pub fn max_effective_budget_for_char(avatar_id: u32) -> u32 {
    if avatar_id == 1514 {
        BUDGET_ELLEN
    } else {
        40
    }
}

/// Effective substat IDs for strict auditing of each character.
pub fn effective_sub_ids_for_char(avatar_id: u32, planar_set: u32) -> Vec<u32> {
    match avatar_id {
        1514 => vec![SUB_SPD, SUB_CR, SUB_CD, SUB_ATK_PCT, SUB_ATK_FLAT],
        1515 => {
            let mut v = vec![SUB_SPD, SUB_CR, SUB_CD, SUB_ATK_PCT, SUB_ATK_FLAT];
            if planar_set == 310 {
                v.push(SUB_ERES);
            }
            v
        }
        1512 => {
            let mut v = vec![SUB_SPD, SUB_CR, SUB_CD, SUB_HP_PCT, SUB_HP_FLAT];
            if planar_set == 310 {
                v.push(SUB_ERES);
            }
            v
        }
        1217 => {
            let mut v = vec![SUB_SPD, SUB_HP_PCT, SUB_HP_FLAT, SUB_CR, SUB_CD];
            if planar_set == 310 {
                v.push(SUB_ERES);
            }
            v
        }
        _ => vec![],
    }
}

/// Strictly legal 5-star Lv15 relic generator:
/// - 6 pieces, 4 distinct substats each, none matching main stat
/// - sum(count) == 9 per piece, 1 <= count <= 6 per substat, exact mid-roll step == count
/// - Total effective substats strictly <= `max_effective_budget` (<= 40)
/// - Any single effective substat total count across 6 pieces strictly <= `MAX_SINGLE_EFF_SUB` (<= 20)
pub fn build_legal_relics(
    avatar_id: u32,
    lo: &CharLoadout,
    desired_subs: &[(u32, u32)],
    max_effective_budget: u32,
) -> Vec<FreesrRelicRaw> {
    let sets = [
        lo.outer_set_a,
        lo.outer_set_a,
        lo.outer_set_b,
        lo.outer_set_b,
        lo.planar_set,
        lo.planar_set,
    ];
    let mains = [1, 1, lo.body_main, lo.boots_main, lo.orb_main, lo.rope_main];
    let forbidden: [Option<u32>; 6] = [
        forbidden_sub_for(1, mains[0]),
        forbidden_sub_for(2, mains[1]),
        forbidden_sub_for(3, mains[2]),
        forbidden_sub_for(4, mains[3]),
        forbidden_sub_for(5, mains[4]),
        forbidden_sub_for(6, mains[5]),
    ];

    let mut piece_subs: [Vec<(u32, u32)>; 6] = Default::default();
    let mut upgrades_left: [u32; 6] = [5; 6];
    let mut eff_used = 0u32;

    // Trim desired effective substats to BOTH max_effective_budget (<=40) AND MAX_SINGLE_EFF_SUB (<=20)
    let mut capped: Vec<(u32, u32)> = Vec::new();
    for &(sub_id, want) in desired_subs {
        if want == 0 || eff_used >= max_effective_budget {
            continue;
        }
        let take = want.min(MAX_SINGLE_EFF_SUB).min(max_effective_budget - eff_used);
        if take > 0 {
            capped.push((sub_id, take));
            eff_used += take;
        }
    }

    // Phase 1: Piece-aware packing — sort wanted substats by FEWEST eligible pieces first, then highest count first!
    // This ensures constrained stats (like HP% on 4 pieces or ATK% on 3 pieces) never lose rolls to SPD.
    capped.sort_by(|&(sa, wa), &(sb, wb)| {
        let ea = (0..6).filter(|&i| forbidden[i] != Some(sa)).count();
        let eb = (0..6).filter(|&i| forbidden[i] != Some(sb)).count();
        ea.cmp(&eb).then_with(|| wb.cmp(&wa))
    });

    for idx_w in 0..capped.len() {
        let (sub_id, want) = capped[idx_w];
        let rem_stats: Vec<u32> = capped[idx_w + 1..].iter().map(|&(s, _)| s).collect();
        let mut eligible: Vec<usize> = (0..6)
            .filter(|&i| {
                forbidden[i] != Some(sub_id)
                    && piece_subs[i].len() < 4
                    && !piece_subs[i].iter().any(|&(s, _)| s == sub_id)
            })
            .collect();
        if eligible.is_empty() {
            continue;
        }
        // Prefer pieces with FEWER competing remaining stats, then MORE upgrades left, then fewer subs
        eligible.sort_by(|&a, &b| {
            let ca = rem_stats.iter().filter(|&&s| forbidden[a] != Some(s)).count();
            let cb = rem_stats.iter().filter(|&&s| forbidden[b] != Some(s)).count();
            ca.cmp(&cb)
                .then_with(|| upgrades_left[b].cmp(&upgrades_left[a]))
                .then_with(|| piece_subs[a].len().cmp(&piece_subs[b].len()))
        });

        let base_places = want.min(eligible.len() as u32) as usize;
        for &i in eligible.iter().take(base_places) {
            piece_subs[i].push((sub_id, 1));
        }
        let mut rem = want.saturating_sub(base_places as u32);

        while rem > 0 {
            let mut progressed = false;
            let mut cand: Vec<usize> = (0..6)
                .filter(|&i| {
                    upgrades_left[i] > 0
                        && piece_subs[i]
                            .iter()
                            .any(|&(s, c)| s == sub_id && c < 6)
                })
                .collect();
            cand.sort_by(|&a, &b| {
                let ca = rem_stats.iter().filter(|&&s| forbidden[a] != Some(s)).count();
                let cb = rem_stats.iter().filter(|&&s| forbidden[b] != Some(s)).count();
                ca.cmp(&cb).then_with(|| upgrades_left[b].cmp(&upgrades_left[a]))
            });
            for i in cand {
                if rem == 0 {
                    break;
                }
                if let Some(entry) = piece_subs[i].iter_mut().find(|(s, _)| *s == sub_id) {
                    if entry.1 < 6 && upgrades_left[i] > 0 {
                        entry.1 += 1;
                        upgrades_left[i] -= 1;
                        rem -= 1;
                        progressed = true;
                        break;
                    }
                }
            }
            if !progressed {
                break;
            }
        }
    }

    // Phase 1b: Rebalance upgrades so any 4-effective-substat piece (0 dead slots) reaches upgrades_left == 0
    // by shifting upgrades from <4-effective-substat pieces (which have dead slots to absorb leftover upgrades!),
    // preventing Phase 2 from ever converting an effective substat into a dead filler!
    loop {
        let mut shifted = false;
        for i in 0..6 {
            if piece_subs[i].len() < 4 || upgrades_left[i] == 0 {
                continue;
            }
            'donor: for j in 0..6 {
                if i == j || piece_subs[j].len() >= 4 {
                    continue;
                }
                for si in 0..piece_subs[i].len() {
                    let (sub_id, cnt_i) = piece_subs[i][si];
                    if cnt_i >= 6 {
                        continue;
                    }
                    if let Some(sj) = piece_subs[j].iter().position(|&(s, c)| s == sub_id && c > 1) {
                        piece_subs[j][sj].1 -= 1;
                        upgrades_left[j] += 1;
                        piece_subs[i][si].1 += 1;
                        upgrades_left[i] -= 1;
                        shifted = true;
                        break 'donor;
                    }
                }
            }
        }
        if !shifted {
            break;
        }
    }

    // Phase 2: Fill remaining substat slots to 4 distinct substats using ONLY character-specific pure dead stats!
    let dead_pool = dead_pool_for_char(avatar_id, lo.planar_set);
    for i in 0..6 {
        let mut dead_indices = Vec::new();
        for &dsub in &dead_pool {
            if piece_subs[i].len() >= 4 {
                break;
            }
            if forbidden[i] == Some(dsub) || piece_subs[i].iter().any(|&(s, _)| s == dsub) {
                continue;
            }
            dead_indices.push(piece_subs[i].len());
            piece_subs[i].push((dsub, 1));
        }
        // Dump leftover upgrades strictly into dead substats (never inflate effective substats!)
        while upgrades_left[i] > 0 {
            let mut placed = false;
            for &idx in &dead_indices {
                if upgrades_left[i] == 0 {
                    break;
                }
                if piece_subs[i][idx].1 < 6 {
                    piece_subs[i][idx].1 += 1;
                    upgrades_left[i] -= 1;
                    placed = true;
                }
            }
            if !placed {
                // Only if a piece had 4 effective substats and still had leftover upgrades:
                // swap out a dead-compatible slot shouldn't happen unless all 4 slots are effective with <9 rolls.
                // In that rare case, check per-substat <=20 and total <=40 before adding.
                break;
            }
        }
        // If a piece had 4 effective substats (0 dead slots) and upgrades_left > 0, convert 1 lowest-count effective
        // stat on that piece into a dead stat and assign leftover upgrades there so sum(count)==9 is ALWAYS strictly valid
        // without ever violating <=40 or <=20!
        if upgrades_left[i] > 0 && dead_indices.is_empty() {
            if let Some(dsub) = dead_pool
                .iter()
                .copied()
                .find(|&ds| forbidden[i] != Some(ds) && !piece_subs[i].iter().any(|&(s, _)| s == ds))
            {
                if let Some((min_idx, _)) = piece_subs[i]
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (_, c))| *c)
                {
                    let freed = piece_subs[i][min_idx].1;
                    let new_cnt = (freed + upgrades_left[i]).min(6);
                    let extra_rem = (freed + upgrades_left[i]).saturating_sub(new_cnt);
                    piece_subs[i][min_idx] = (dsub, new_cnt);
                    upgrades_left[i] = extra_rem;
                    // If still >0 (only possible if freed+upgrades_left > 6), convert second-lowest slot to another dead stat
                    if upgrades_left[i] > 0 {
                        if let Some(dsub2) = dead_pool.iter().copied().find(|&ds| {
                            forbidden[i] != Some(ds) && !piece_subs[i].iter().any(|&(s, _)| s == ds)
                        }) {
                            if let Some((idx2, _)) = piece_subs[i]
                                .iter()
                                .enumerate()
                                .filter(|&(k, _)| k != min_idx)
                                .min_by_key(|(_, (_, c))| *c)
                            {
                                let f2 = piece_subs[i][idx2].1;
                                piece_subs[i][idx2] = (dsub2, (f2 + upgrades_left[i]).min(6));
                                upgrades_left[i] = 0;
                            }
                        }
                    }
                }
            }
        }

        // Strict invariant assertions
        assert_eq!(piece_subs[i].len(), 4, "piece must have 4 substats");
        let sum_c: u32 = piece_subs[i].iter().map(|(_, c)| *c).sum();
        assert_eq!(sum_c, 9, "piece {} must sum to 9 rolls (got {:?})", i, piece_subs[i]);
    }

    // Strict effective-roll budget audit across all 6 pieces
    let eff_ids = effective_sub_ids_for_char(avatar_id, lo.planar_set);
    let mut eff_counts: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new();
    let mut total_eff = 0u32;
    for p in &piece_subs {
        for &(s, c) in p {
            if eff_ids.contains(&s) {
                *eff_counts.entry(s).or_insert(0) += c;
                total_eff += c;
            }
        }
    }
    assert!(
        total_eff <= max_effective_budget,
        "Avatar {} exceeded effective budget: {} > {}",
        avatar_id,
        total_eff,
        max_effective_budget
    );
    if avatar_id == 1514 {
        let off_ids = ellen_offensive_sub_ids();
        let off_eff: u32 = eff_counts
            .iter()
            .filter(|(s, _)| off_ids.contains(s))
            .map(|(_, &c)| c)
            .sum();
        assert!(
            off_eff <= BUDGET_ELLEN_OFFENSIVE,
            "Ellen exceeded offensive effective budget (ATK/CR/CD): {} > {}",
            off_eff,
            BUDGET_ELLEN_OFFENSIVE
        );
    }
    for (s, c) in &eff_counts {
        assert!(
            *c <= MAX_SINGLE_EFF_SUB,
            "Avatar {} sub {} exceeded single-stat cap: {} > {}",
            avatar_id,
            s,
            c,
            MAX_SINGLE_EFF_SUB
        );
    }

    (0..6)
        .map(|i| {
            let slot = (i + 1) as u32;
            let set_id = sets[i];
            FreesrRelicRaw {
                internal_uid: None,
                equip_avatar: Some(avatar_id),
                relic_id: 60000 + set_id * 10 + slot,
                relic_set_id: set_id,
                main_affix_id: mains[i],
                level: Some(15),
                sub_affixes: Some(
                    piece_subs[i]
                        .iter()
                        .map(|&(sub_id, cnt)| FreesrSubAffixRaw {
                            sub_affix_id: sub_id,
                            count: cnt,
                            step: cnt, // exact mid-roll (1.000 step per roll)
                        })
                        .collect(),
                ),
            }
        })
        .collect()
}

/// Compute desired effective substat rolls for each character within their strict budget
/// (Ellen: total effective <= 45 AND offensive ATK/CR/CD <= 40; teammates: total <= 40; single <= 20).
fn desired_subs_for_char(gd: &GameData, cid: &str, lo: &CharLoadout) -> (Vec<(u32, u32)>, u32) {
    match cid {
        ID_ELLEN => {
            let spd = lo.spd_rolls.min(MAX_SINGLE_EFF_SUB).min(BUDGET_ELLEN);
            let ch = &gd.characters[ID_ELLEN];
            let mut base_cr = ch.base_stats.crit_rate
                + ch.trace_stats.get("crit_rate").copied().unwrap_or(0.0);
            if lo.body_main == 4 {
                base_cr += 0.05184 + 0.018144 * 15.0; // 32.4%
            }
            if lo.planar_set == 309 || lo.planar_set == 323 {
                base_cr += 0.08;
            }
            if lo.outer_set_a == 127 || lo.outer_set_b == 127 || lo.outer_set_a == 122 {
                base_cr += 0.08;
            }
            let cr_needed = ((1.00 - base_cr).max(0.0) / 0.02916).round() as u32;
            // Dual Ellen cap: total (ATK/SPD/CR/CD) <= 45 AND offensive (ATK/CR/CD) <= 40!
            let off_budget = BUDGET_ELLEN
                .saturating_sub(spd)
                .min(BUDGET_ELLEN_OFFENSIVE);
            let cr = cr_needed.min(MAX_SINGLE_EFF_SUB).min(off_budget);
            let rem = off_budget.saturating_sub(cr);
            // Since CD is capped at 20, prioritize CD up to 20 then put leftover into ATK% (or shift extra into ATK%)
            let (cd, atk_pct) = match lo.stat_bias {
                0 => {
                    let cd_r = rem.min(MAX_SINGLE_EFF_SUB);
                    let atk_r = (rem - cd_r).min(MAX_SINGLE_EFF_SUB);
                    (cd_r, atk_r)
                }
                1 => {
                    let cd_r = rem.min(18);
                    let atk_r = (rem - cd_r).min(MAX_SINGLE_EFF_SUB);
                    (cd_r, atk_r)
                }
                2 => {
                    let cd_r = rem.min(15);
                    let atk_r = (rem - cd_r).min(MAX_SINGLE_EFF_SUB);
                    (cd_r, atk_r)
                }
                3 => {
                    let atk_r = rem.min(16);
                    let cd_r = (rem - atk_r).min(MAX_SINGLE_EFF_SUB);
                    (cd_r, atk_r)
                }
                _ => {
                    let atk_r = rem.min(MAX_SINGLE_EFF_SUB);
                    let cd_r = (rem - atk_r).min(MAX_SINGLE_EFF_SUB);
                    (cd_r, atk_r)
                }
            };
            let rem2 = rem.saturating_sub(cd + atk_pct);
            let atk_flat = rem2.min(MAX_SINGLE_EFF_SUB);
            (
                vec![
                    (SUB_SPD, spd),
                    (SUB_CR, cr),
                    (SUB_CD, cd),
                    (SUB_ATK_PCT, atk_pct),
                    (SUB_ATK_FLAT, atk_flat),
                ],
                BUDGET_ELLEN,
            )
        }
        ID_ASTRA => {
            let spd = lo.spd_rolls.min(MAX_SINGLE_EFF_SUB).min(BUDGET_ASTRA);
            let mut rem = BUDGET_ASTRA.saturating_sub(spd);
            let eres = if lo.planar_set == 310 {
                let r = 6.min(rem);
                rem -= r;
                r
            } else {
                0
            };
            // Max physical ATK% pieces on Astra (3 if Body+Boots+Orb are ATK%, else 4..6)
            let atk_elig_pieces = [
                Some(SUB_ATK_PCT) != forbidden_sub_for(1, 1),
                Some(SUB_ATK_PCT) != forbidden_sub_for(2, 1),
                Some(SUB_ATK_PCT) != forbidden_sub_for(3, lo.body_main),
                Some(SUB_ATK_PCT) != forbidden_sub_for(4, lo.boots_main),
                Some(SUB_ATK_PCT) != forbidden_sub_for(5, lo.orb_main),
                Some(SUB_ATK_PCT) != forbidden_sub_for(6, lo.rope_main),
            ]
            .into_iter()
            .filter(|&ok| ok)
            .count() as u32;
            let max_atk_r = (atk_elig_pieces * 6).min(MAX_SINGLE_EFF_SUB);
            let (atk_r, atkf_r, cr_r, cd_r) = match lo.stat_bias {
                0 => {
                    let a = rem.min(max_atk_r);
                    let r2 = rem - a;
                    let af = 1.min(r2); // +19.1 flat ATK often crosses 3800/4000 A2 step!
                    let r3 = r2 - af;
                    let c = r3.min(15);
                    (a, af, c, (r3 - c).min(MAX_SINGLE_EFF_SUB))
                }
                1 => {
                    let a = rem.min(max_atk_r);
                    let r2 = rem - a;
                    let c = r2.min(15);
                    (a, 0, c, (r2 - c).min(MAX_SINGLE_EFF_SUB))
                }
                2 => {
                    let c = rem.min(15);
                    let r2 = rem - c;
                    let a = r2.min(max_atk_r);
                    (a, 0, c, (r2 - a).min(MAX_SINGLE_EFF_SUB))
                }
                3 => {
                    // Pure max ATK% + ATK_FLAT for maximum Skill02 ATK transfer to Ellen
                    let a = rem.min(max_atk_r);
                    let r2 = rem - a;
                    let af = r2.min(MAX_SINGLE_EFF_SUB);
                    let r3 = r2 - af;
                    let c = r3.min(15);
                    (a, af, c, (r3 - c).min(MAX_SINGLE_EFF_SUB))
                }
                _ => {
                    // Threshold ATK% (14 rolls clears 4000 OOC ATK on SPD boots + 23067 S1) then max CR then extra ATK%
                    let a1 = rem.min(14).min(max_atk_r);
                    let r2 = rem - a1;
                    let c = r2.min(15);
                    let r3 = r2 - c;
                    let a2 = r3.min(max_atk_r.saturating_sub(a1));
                    (a1 + a2, 0, c, (r3 - a2).min(MAX_SINGLE_EFF_SUB))
                }
            };
            (
                vec![
                    (SUB_SPD, spd),
                    (SUB_ERES, eres),
                    (SUB_ATK_PCT, atk_r),
                    (SUB_ATK_FLAT, atkf_r),
                    (SUB_CR, cr_r),
                    (SUB_CD, cd_r),
                ],
                BUDGET_ASTRA,
            )
        }
        ID_ROBINS => {
            let spd = lo.spd_rolls.min(MAX_SINGLE_EFF_SUB).min(BUDGET_ROBINS);
            let mut rem = BUDGET_ROBINS.saturating_sub(spd);
            let eres = if lo.planar_set == 310 {
                let r = 3.min(rem);
                rem -= r;
                r
            } else {
                0
            };
            let mut base_cr: f64 = 0.55; // 5% base + 50% A6
            if lo.outer_set_a == 127 {
                base_cr += 0.08;
            }
            if lo.planar_set == 323 {
                base_cr += 0.08;
            }
            if lo.lightcone_id == "21052" {
                base_cr += 0.20;
            }
            if lo.body_main == 4 {
                base_cr += 0.324;
            }
            let cr_needed = ((1.00 - base_cr).max(0.0) / 0.02916).round() as u32;
            let hp_elig_pieces = [
                Some(SUB_HP_PCT) != forbidden_sub_for(1, 1),
                Some(SUB_HP_PCT) != forbidden_sub_for(2, 1),
                Some(SUB_HP_PCT) != forbidden_sub_for(3, lo.body_main),
                Some(SUB_HP_PCT) != forbidden_sub_for(4, lo.boots_main),
                Some(SUB_HP_PCT) != forbidden_sub_for(5, lo.orb_main),
                Some(SUB_HP_PCT) != forbidden_sub_for(6, lo.rope_main),
            ]
            .into_iter()
            .filter(|&ok| ok)
            .count() as u32;
            let max_hp_r = (hp_elig_pieces * 6).min(MAX_SINGLE_EFF_SUB);
            let (hp_r, hpf_r, cr_r, cd_r) = match lo.stat_bias {
                0 => {
                    // Max HP% (up to physical piece cap <= 20) + HP_FLAT for maximum fixed-crit Talent DMG & 44% HP->ATK transfer!
                    let h = rem.min(max_hp_r);
                    let r2 = rem - h;
                    let hf = r2.min(MAX_SINGLE_EFF_SUB);
                    (h, hf, 0, 0)
                }
                1 => {
                    let h = rem.min(max_hp_r);
                    let r2 = rem - h;
                    let c = r2.min(cr_needed).min(MAX_SINGLE_EFF_SUB);
                    (h, 0, c, (r2 - c).min(MAX_SINGLE_EFF_SUB))
                }
                _ => {
                    let c = rem.min(cr_needed).min(MAX_SINGLE_EFF_SUB);
                    let r2 = rem - c;
                    let h = r2.min(max_hp_r);
                    (h, 0, c, (r2 - h).min(MAX_SINGLE_EFF_SUB))
                }
            };
            (
                vec![
                    (SUB_SPD, spd),
                    (SUB_ERES, eres),
                    (SUB_HP_PCT, hp_r),
                    (SUB_HP_FLAT, hpf_r),
                    (SUB_CR, cr_r),
                    (SUB_CD, cd_r),
                ],
                BUDGET_ROBINS,
            )
        }
        ID_HUOHUO => {
            let spd = lo.spd_rolls.min(MAX_SINGLE_EFF_SUB).min(BUDGET_HUOHUO);
            let rem = BUDGET_HUOHUO.saturating_sub(spd);
            let eres = if lo.planar_set == 310 { 2.min(rem) } else { 0 };
            let hp = rem.saturating_sub(eres).min(MAX_SINGLE_EFF_SUB);
            (
                vec![(SUB_SPD, spd), (SUB_ERES, eres), (SUB_HP_PCT, hp)],
                BUDGET_HUOHUO,
            )
        }
        _ => (vec![], 0),
    }
}

/// Strip `FreesrRoot` to ONLY the 4 simulated characters (20x faster cloning during optimization).
fn strip_freesr_to_team(base_freesr: &FreesrRoot) -> FreesrRoot {
    let mut out = FreesrRoot::default();
    for cid in [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO] {
        if let Some(av) = base_freesr.avatars.get(cid) {
            let mut stripped_av = av.clone();
            stripped_av.extra.clear();
            if let Some(d) = stripped_av.data.as_mut() {
                d.extra.clear();
            }
            out.avatars.insert(cid.to_string(), stripped_av);
        }
    }
    for lc in &base_freesr.lightcones {
        if matches!(lc.equip_avatar, Some(1514 | 1515 | 1512 | 1217)) {
            out.lightcones.push(lc.clone());
        }
    }
    for r in &base_freesr.relics {
        if matches!(r.equip_avatar, Some(1514 | 1515 | 1512 | 1217)) {
            out.relics.push(r.clone());
        }
    }
    out
}

/// Strip `GameData` to ONLY the 4 characters, candidate lightcones, and candidate relic sets (10x faster cloning).
fn trim_game_data(gd: &GameData) -> GameData {
    let mut lcs = std::collections::BTreeMap::new();
    let mut keep_lcs: Vec<&str> = vec![ELLEN_LOCKED_LC, ELLEN_HERTA_LC, ASTRA_SIG_LC, ROBINS_SIG_LC];
    keep_lcs.extend_from_slice(ASTRA_LEGAL_LCS);
    keep_lcs.extend_from_slice(ROBINS_LEGAL_LCS);
    keep_lcs.extend_from_slice(HUOHUO_LEGAL_LCS);
    for id in keep_lcs {
        if let Some(v) = gd.lightcones.get(id) {
            lcs.insert(id.to_string(), v.clone());
        }
    }
    let keep_sets = [
        "101", "102", "104", "108", "110", "113", "114", "121", "122", "125", "127", "130", "132",
        "134", "301", "302", "308", "309", "310", "311", "312", "317", "318", "319", "320", "323",
        "328",
    ];
    let mut rsets = std::collections::BTreeMap::new();
    for id in keep_sets {
        if let Some(v) = gd.relic_sets.get(id) {
            rsets.insert(id.to_string(), v.clone());
        }
    }
    GameData {
        version: gd.version.clone(),
        characters: gd.characters.clone(),
        lightcones: lcs,
        relic_sets: rsets,
    }
}

/// Apply `TeamLoadout` onto a clone of `base_freesr` (preserving avatars, levels, ranks, traces, and Ellen's locked LC!).
pub fn apply_loadout_to_freesr(
    gd: &GameData,
    base_freesr: &FreesrRoot,
    team: &TeamLoadout,
) -> FreesrRoot {
    // Enforce strict LC legality
    assert!(
        (team.ellen.lightcone_id == ELLEN_LOCKED_LC && team.ellen.lightcone_rank == 1)
            || (team.ellen.lightcone_id == ELLEN_HERTA_LC && (1..=5).contains(&team.ellen.lightcone_rank))
    );
    assert!(
        ASTRA_LEGAL_LCS.contains(&team.astra.lightcone_id.as_str())
            || (team.astra.lightcone_id == ASTRA_SIG_LC && (1..=5).contains(&team.astra.lightcone_rank))
    );
    assert!(
        ROBINS_LEGAL_LCS.contains(&team.robins.lightcone_id.as_str())
            || (team.robins.lightcone_id == ROBINS_SIG_LC && (1..=5).contains(&team.robins.lightcone_rank))
    );
    assert!(HUOHUO_LEGAL_LCS.contains(&team.huohuo.lightcone_id.as_str()));

    let mut fsr = base_freesr.clone();
    let team_map: [(u32, &str, &CharLoadout); 4] = [
        (1514, ID_ELLEN, &team.ellen),
        (1515, ID_ASTRA, &team.astra),
        (1512, ID_ROBINS, &team.robins),
        (1217, ID_HUOHUO, &team.huohuo),
    ];

    // Replace lightcones for the 4 team avatars
    fsr.lightcones
        .retain(|lc| !matches!(lc.equip_avatar, Some(1514 | 1515 | 1512 | 1217)));
    let mut next_lc_uid = fsr
        .lightcones
        .iter()
        .filter_map(|lc| lc.internal_uid)
        .max()
        .map(|m| m + 1)
        .unwrap_or(0);
    for &(aid, _, lo) in &team_map {
        fsr.lightcones.push(FreesrLightconeRaw {
            internal_uid: Some(next_lc_uid),
            equip_avatar: Some(aid),
            item_id: lo.lightcone_id.parse::<u32>().unwrap(),
            level: Some(80),
            promotion: Some(6),
            rank: Some(lo.lightcone_rank),
        });
        next_lc_uid += 1;
    }

    // Replace relics for the 4 team avatars
    fsr.relics
        .retain(|r| !matches!(r.equip_avatar, Some(1514 | 1515 | 1512 | 1217)));
    let mut next_relic_uid = fsr
        .relics
        .iter()
        .filter_map(|r| r.internal_uid)
        .max()
        .map(|m| m + 1)
        .unwrap_or(1);
    for &(aid, cid, lo) in &team_map {
        let (desired, budget) = desired_subs_for_char(gd, cid, lo);
        let mut rels = build_legal_relics(aid, lo, &desired, budget);
        for r in &mut rels {
            r.internal_uid = Some(next_relic_uid);
            next_relic_uid += 1;
        }
        fsr.relics.extend(rels);
    }

    fsr
}

fn qpq_mode_from_preset(preset: u8) -> QpqMode {
    match preset {
        0 => QpqMode::PriorityList(vec![
            ID_ASTRA.to_string(),
            ID_ELLEN.to_string(),
            ID_ROBINS.to_string(),
        ]),
        1 => QpqMode::PriorityList(vec![
            ID_ELLEN.to_string(),
            ID_ASTRA.to_string(),
            ID_ROBINS.to_string(),
        ]),
        2 => QpqMode::PriorityList(vec![
            ID_ROBINS.to_string(),
            ID_ASTRA.to_string(),
            ID_ELLEN.to_string(),
        ]),
        _ => QpqMode::LowestEnergyRatio,
    }
}

pub fn config_from_team(base_cfg: &SimConfig, team: &TeamLoadout) -> SimConfig {
    let mut cfg = base_cfg.clone();
    cfg.qpq_mode = qpq_mode_from_preset(team.qpq_preset);
    cfg.ai_policy = team.policy.clone();
    cfg
}

pub fn eval_loadout(
    gd: &std::sync::Arc<GameData>,
    base_freesr: &FreesrRoot,
    base_cfg: &SimConfig,
    team: &TeamLoadout,
) -> f64 {
    let fsr = apply_loadout_to_freesr(gd, base_freesr, team);
    let cfg = config_from_team(base_cfg, team);
    let mut sim = BattleSim::new_shared(std::sync::Arc::clone(gd), &fsr, cfg).expect("valid loadout");
    sim.run_auto();
    sim.total_damage
}

// ── Exact Time-Bucketed Beam Search over Combat Decisions ──

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CombatOp {
    NextTurn,
    StepEvent,
    Ult(String, Option<String>),
    Act(ActionChoice),
}

#[derive(Clone)]
struct BeamNode {
    sim: BattleSim,
    ops: Vec<CombatOp>,
    score: f64,
}

fn heuristic_state_value(sim: &BattleSim) -> f64 {
    if sim.finished {
        return sim.total_damage;
    }
    let rem = (sim.config.max_av - sim.total_av).max(0.0);
    let frac = (rem / sim.config.max_av.max(1.0)).min(1.0);
    // Modest value for banked energy / E1 recorded damage / Fever state so setups aren't prematurely pruned
    let e_ellen = sim.energy(ID_ELLEN) / sim.max_energy(ID_ELLEN).max(1.0);
    let e_astra = sim.energy(ID_ASTRA) / sim.max_energy(ID_ASTRA).max(1.0);
    let e_robins = sim.energy(ID_ROBINS) / sim.max_energy(ID_ROBINS).max(1.0);
    let e_hh = sim.energy(ID_HUOHUO) / sim.max_energy(ID_HUOHUO).max(1.0);

    let e1_pending = if sim.robins.servant_alive && sim.build(ID_ROBINS).rank >= 1 {
        sim.robins.e1_recorded_damage * (0.11 + sim.robins.hyper_value * 0.001) * 0.9
    } else {
        0.0
    };
    let field_bonus = if sim.buffs.has_key("astra_ult_field", ID_ASTRA) {
        1_800_000.0 * frac
    } else {
        0.0
    };
    let fever_bonus = if sim.robins.in_fever {
        (1_500_000.0 + sim.robins.hyper_value * 40_000.0) * frac
    } else {
        sim.robins.hyper_value * 30_000.0 * frac
    };
    let e6_bonus = if sim.build(ID_ELLEN).rank >= 6 {
        (sim.ellen.e6_hunt_stacks as f64) * 6_000_000.0 * frac
            + (sim.pending_extra_turns.iter().filter(|id| id.as_str() == ID_ELLEN).count() as f64)
                * 6_000_000.0
                * frac
    } else {
        0.0
    };
    let charge_bonus = (sim.ellen.charge_points as f64) * 200_000.0 * frac;
    let energy_bonus = (e_ellen * 4_200_000.0
        + e_astra * 3_800_000.0
        + e_robins * 2_200_000.0
        + e_hh * 1_600_000.0)
        * frac;

    sim.total_damage + e1_pending + field_bonus + fever_bonus + energy_bonus + e6_bonus + charge_bonus
}

fn state_dedup_key(sim: &BattleSim) -> (i64, i32, u32, i32, i32, i32, i32, u32) {
    let pend_end_ellen = if sim.pending_turn_end_owner.as_deref() == Some(ID_ELLEN) {
        1u32
    } else {
        0u32
    };
    let susp_code: u32 = match sim.suspended_normal_actor.as_deref() {
        Some(ID_ELLEN) => 1,
        Some(ID_ASTRA) => 2,
        Some(ID_ROBINS) => 3,
        Some(ID_HUOHUO) => 4,
        _ => 0,
    };
    let packed_meta = (sim.robins.hyper_value.round() as u32) * 1000000
        + sim.ellen.e6_hunt_stacks.min(9) * 100000
        + sim.ellen.charge_points.min(9) * 10000
        + sim.ellen.a4_pull_count_this_cycle.min(3) * 1000
        + susp_code * 100
        + pend_end_ellen * 40
        + (if sim.turn_action_done { 10 } else { 0 })
        + (sim.pending_extra_turns.len() as u32).min(9);
    (
        (sim.total_damage / 100.0).round() as i64,
        (sim.total_av * 10.0).round() as i32,
        sim.sp as u32,
        sim.energy(ID_ELLEN).round() as i32,
        sim.energy(ID_ASTRA).round() as i32,
        sim.energy(ID_ROBINS).round() as i32,
        sim.energy(ID_HUOHUO).round() as i32,
        packed_meta,
    )
}

/// Generate candidate Ult-firing branches from `node` (0 or 1 Ult, recursively up to 4 chained Ults).
fn expand_ult_branches(node: &BeamNode, depth: usize, out: &mut Vec<BeamNode>) {
    // Always include the option of holding remaining Ults right now
    out.push(node.clone());
    if depth >= 4 || node.sim.finished {
        return;
    }

    let sim = &node.sim;
    let rem_av = sim.config.max_av - sim.total_av;
    let mut ult_candidates: Vec<(String, Option<String>)> = Vec::new();

    for cid in [ID_HUOHUO, ID_ASTRA, ID_ELLEN, ID_ROBINS] {
        if !sim.can_cast_ult(cid) {
            continue;
        }
        // Skip clearly wasteful self-advance Ult on caster's own active turn BEFORE acting (except near end);
        // AFTER acting (`turn_action_done == true`), allow testing BOTH immediate own-turn Ult vs holding past OnTurnEnd!
        let has_adv = sim.build(cid).lightcone_id == "21018"
            || sim.build(cid).lightcone_id == "23067"
            || sim.build(cid).relic_sets.get("110").copied().unwrap_or(0) >= 4;
        if rem_av > 15.0
            && has_adv
            && sim.active_turn_owner.as_deref() == Some(cid)
            && !sim.is_extra_turn
            && !sim.turn_action_done
        {
            continue;
        }
        if cid == ID_ROBINS {
            // Try pulling Ellen (allowed when not Ellen's unacted normal turn; post-action buffers via ReduceActionDelay!)
            let ellen_unacted = (sim.active_turn_owner.as_deref() == Some(ID_ELLEN)
                && !sim.is_extra_turn
                && !sim.turn_action_done)
                || sim.suspended_normal_actor.as_deref() == Some(ID_ELLEN);
            if !ellen_unacted || rem_av <= 15.0 {
                ult_candidates.push((ID_ROBINS.to_string(), Some(ID_ELLEN.to_string())));
            }
            // Also allow pulling Astra (aligned with GPU Beam Search; Beam decides if worth 【特邀嘉宾】 tradeoff!)
            let astra_unacted = (sim.active_turn_owner.as_deref() == Some(ID_ASTRA)
                && !sim.is_extra_turn
                && !sim.turn_action_done)
                || sim.suspended_normal_actor.as_deref() == Some(ID_ASTRA);
            if !astra_unacted || rem_av <= 15.0 {
                ult_candidates.push((ID_ROBINS.to_string(), Some(ID_ASTRA.to_string())));
            }
        } else {
            ult_candidates.push((cid.to_string(), None));
        }
    }

    for (cid, target) in ult_candidates {
        let mut child_sim = sim.clone();
        if child_sim.execute_ultimate(&cid, target.as_deref()).is_ok() {
            let mut child_ops = node.ops.clone();
            child_ops.push(CombatOp::Ult(cid, target));
            let score = heuristic_state_value(&child_sim);
            let child = BeamNode {
                sim: child_sim,
                ops: child_ops,
                score,
            };
            expand_ult_branches(&child, depth + 1, out);
        }
    }
}

fn prune_beam_nodes(mut nodes: Vec<BeamNode>, limit: usize) -> Vec<BeamNode> {
    if nodes.is_empty() || limit == 0 {
        return Vec::new();
    }
    nodes.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen = std::collections::HashSet::new();
    let mut pruned: Vec<BeamNode> = Vec::with_capacity(limit);
    let heur_cap = ((limit * 3) / 4).max(1);
    for n in &nodes {
        if pruned.len() >= heur_cap {
            break;
        }
        if seen.insert(state_dedup_key(&n.sim)) {
            pruned.push(n.clone());
        }
    }
    nodes.sort_by(|a, b| {
        b.sim
            .total_damage
            .partial_cmp(&a.sim.total_damage)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for n in nodes {
        if pruned.len() >= limit {
            break;
        }
        if seen.insert(state_dedup_key(&n.sim)) {
            pruned.push(n);
        }
    }
    pruned
}

/// Record the exact `run_auto()` trajectory as `CombatOp`s and seed every bucket + `finished_best`,
/// mathematically guaranteeing Beam Search is always >= Auto AI and can branch off its best states!
fn seed_auto_trajectory(
    init_sim: &BattleSim,
    bucket_size: f64,
    num_buckets: usize,
    buckets: &mut [Vec<BeamNode>],
    finished_best: &mut Option<BeamNode>,
) {
    let mut sim = init_sim.clone();
    let mut ops: Vec<CombatOp> = Vec::new();
    let mut last_bucket = 0usize;

    let drain = |s: &mut BattleSim, o: &mut Vec<CombatOp>| {
        for _ in 0..16 {
            if let Some((cid, target)) = s.ai_pick_ult() {
                if s.execute_ultimate(&cid, target.as_deref()).is_ok() {
                    o.push(CombatOp::Ult(cid, target));
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    };

    let mut guard = 0usize;
    while !sim.finished && guard < 1500 {
        guard += 1;
        drain(&mut sim, &mut ops);
        let (_actor, kind) = match sim.step_to_next_event() {
            Some(ev) => {
                ops.push(CombatOp::StepEvent);
                ev
            }
            None => break,
        };
        if kind == crate::av::UnitKind::Avatar {
            drain(&mut sim, &mut ops);
            if let Some((cur_actor, crate::av::UnitKind::Avatar)) = sim.pending_actor.clone() {
                let choice = sim.ai_pick_action(&cur_actor);
                if sim.execute_player_action(choice).is_ok() {
                    ops.push(CombatOp::Act(choice));
                }
                drain(&mut sim, &mut ops);
            }
        } else {
            drain(&mut sim, &mut ops);
        }

        if !sim.finished {
            let nb = ((sim.total_av / bucket_size).floor() as usize).min(num_buckets - 1);
            if nb > last_bucket {
                last_bucket = nb;
                let sc = heuristic_state_value(&sim);
                buckets[nb].push(BeamNode {
                    sim: sim.clone(),
                    ops: ops.clone(),
                    score: sc,
                });
            }
        }
    }
    sim.finish_pending_turn_end();

    let sc = sim.total_damage;
    let replace = finished_best
        .as_ref()
        .map(|fb| sim.total_damage > fb.sim.total_damage)
        .unwrap_or(true);
    if replace {
        *finished_best = Some(BeamNode { sim, ops, score: sc });
    }
}

/// Ultra-fast 12-archetype policy seed probe (~100ms) used inside inner-loop CPU/GPU Beam Search
/// calls (such as multi-stage `optimize`) so every search gets diverse long-horizon seeds
/// (including conservative Huohuo Basic `sp_min=99`, RobinS/Ellen Ult orderings, etc.) without
/// paying 1.4s of coordinate descent per candidate loadout.
pub fn collect_fast_seed_policies(
    gd: &std::sync::Arc<GameData>,
    fsr: &FreesrRoot,
    base_cfg: &SimConfig,
) -> Vec<(f64, AiPolicy)> {
    let base_sim = match BattleSim::new_shared(std::sync::Arc::clone(gd), fsr, base_cfg.clone()) {
        Ok(s) => s,
        Err(_) => return vec![(0.0, base_cfg.ai_policy.clone())],
    };

    let mut starts: Vec<AiPolicy> = Vec::with_capacity(12);
    starts.push(base_cfg.ai_policy.clone());
    starts.push(AiPolicy::default());

    let mut p_hh99 = AiPolicy::default();
    p_hh99.huohuo_skill_sp_min = 99;
    starts.push(p_hh99.clone());

    let mut p_hh99_nocap = p_hh99.clone();
    p_hh99_nocap.huohuo_skill_to_cap_ult = false;
    starts.push(p_hh99_nocap);

    let mut p_hh2 = AiPolicy::default();
    p_hh2.huohuo_skill_sp_min = 2;
    starts.push(p_hh2);

    let mut p_rb_first = AiPolicy::default();
    p_rb_first.robins_ult_before_dps = true;
    starts.push(p_rb_first);

    let mut p_rb_astra = AiPolicy::default();
    p_rb_astra.robins_ult_target_astra_if_no_ddd = true;
    starts.push(p_rb_astra);

    let mut p_el_first = AiPolicy::default();
    p_el_first.ellen_ult_before_huohuo_if_full = true;
    starts.push(p_el_first);

    let mut p_hh99_el = p_hh99.clone();
    p_hh99_el.ellen_ult_before_huohuo_if_full = true;
    starts.push(p_hh99_el);

    let mut p_hh99_astra = p_hh99.clone();
    p_hh99_astra.robins_ult_target_astra_if_no_ddd = true;
    starts.push(p_hh99_astra);

    let mut p_hh99_ddd = p_hh99.clone();
    p_hh99_ddd.astra_ddd_hold_ellen_av = 15.0;
    starts.push(p_hh99_ddd);

    let mut p_nohold = AiPolicy::default();
    p_nohold.hold_adv_ult_on_own_turn = false;
    starts.push(p_nohold);

    let mut scored: Vec<(f64, AiPolicy)> = starts
        .into_iter()
        .map(|p| {
            let mut s = base_sim.clone();
            s.config.ai_policy = p.clone();
            s.run_auto();
            (s.total_damage, p)
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut seen_scores = std::collections::HashSet::new();
    let mut out: Vec<(f64, AiPolicy)> = Vec::with_capacity(6);
    for (d, p) in scored {
        if seen_scores.insert(d.round() as i64) {
            out.push((d, p));
            if out.len() >= 6 {
                break;
            }
        }
    }
    if out.is_empty() {
        out.push((0.0, base_cfg.ai_policy.clone()));
    }
    out
}

/// Fast multi-basin AiPolicy auto-tuner and diverse seed collector.
/// Runs cheap `BattleSim::clone()` evaluations (preserving `base_cfg.qpq_mode` and battle setup)
/// across contrasting Huohuo/RobinS/Ellen/Astra policy basins + coordinate descent, returning up to
/// 8 distinct highest-scoring `(auto_damage, AiPolicy)` pairs sorted descending by damage.
/// Injecting these diverse seeds into CPU/GPU Beam Search prevents short-horizon heuristic pruning
/// from eliminating long-horizon trajectories (such as conservative Huohuo Basic `sp_min=99`).
pub fn collect_seed_policies(
    gd: &std::sync::Arc<GameData>,
    fsr: &FreesrRoot,
    base_cfg: &SimConfig,
) -> Vec<(f64, AiPolicy)> {
    let base_sim = match BattleSim::new_shared(std::sync::Arc::clone(gd), fsr, base_cfg.clone()) {
        Ok(s) => s,
        Err(_) => return vec![(0.0, base_cfg.ai_policy.clone())],
    };

    let mut all_candidates: Vec<(f64, AiPolicy)> = Vec::with_capacity(140);
    let mut eval_p = |p: &AiPolicy| -> f64 {
        let mut s = base_sim.clone();
        s.config.ai_policy = p.clone();
        s.run_auto();
        let dmg = s.total_damage;
        all_candidates.push((dmg, p.clone()));
        dmg
    };

    // Diverse starting archetypes covering key long-horizon branching axes
    let mut starts: Vec<AiPolicy> = Vec::with_capacity(12);
    starts.push(base_cfg.ai_policy.clone());
    starts.push(AiPolicy::default());

    let mut p_hh99 = AiPolicy::default();
    p_hh99.huohuo_skill_sp_min = 99;
    starts.push(p_hh99.clone());

    let mut p_hh99_nocap = p_hh99.clone();
    p_hh99_nocap.huohuo_skill_to_cap_ult = false;
    starts.push(p_hh99_nocap);

    let mut p_hh2 = AiPolicy::default();
    p_hh2.huohuo_skill_sp_min = 2;
    starts.push(p_hh2);

    let mut p_rb_first = AiPolicy::default();
    p_rb_first.robins_ult_before_dps = true;
    starts.push(p_rb_first);

    let mut p_rb_astra = AiPolicy::default();
    p_rb_astra.robins_ult_target_astra_if_no_ddd = true;
    starts.push(p_rb_astra);

    let mut p_el_first = AiPolicy::default();
    p_el_first.ellen_ult_before_huohuo_if_full = true;
    starts.push(p_el_first);

    let mut p_hh99_el = p_hh99.clone();
    p_hh99_el.ellen_ult_before_huohuo_if_full = true;
    starts.push(p_hh99_el);

    let mut p_hh99_astra = p_hh99.clone();
    p_hh99_astra.robins_ult_target_astra_if_no_ddd = true;
    starts.push(p_hh99_astra);

    let mut p_hh99_ddd = p_hh99.clone();
    p_hh99_ddd.astra_ddd_hold_ellen_av = 15.0;
    starts.push(p_hh99_ddd);

    let mut p_nohold = AiPolicy::default();
    p_nohold.hold_adv_ult_on_own_turn = false;
    starts.push(p_nohold);

    let mut scored_starts: Vec<(f64, AiPolicy)> = starts
        .into_iter()
        .map(|p| {
            let d = eval_p(&p);
            (d, p)
        })
        .collect();
    scored_starts.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    // Select #1 overall basin + best contrasting Huohuo SP basin (sp_min>=99 vs sp_min<99)
    let mut to_tune: Vec<(f64, AiPolicy, usize)> = Vec::new();
    if let Some((d0, p0)) = scored_starts.first() {
        to_tune.push((*d0, p0.clone(), 2));
        let top_is_conservative = p0.huohuo_skill_sp_min >= 99;
        if let Some((d1, p1)) = scored_starts
            .iter()
            .find(|(_, p)| (p.huohuo_skill_sp_min >= 99) != top_is_conservative)
        {
            to_tune.push((*d1, p1.clone(), 1));
        }
    }

    for (mut best, mut pol, rounds) in to_tune {
        for _round in 0..rounds {
            let prev_best = best;
            for v in [true, false] {
                if pol.hold_adv_ult_on_own_turn == v { continue; }
                let mut p2 = pol.clone();
                p2.hold_adv_ult_on_own_turn = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [true, false] {
                if pol.huohuo_skill_to_cap_ult == v { continue; }
                let mut p2 = pol.clone();
                p2.huohuo_skill_to_cap_ult = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [1, 2, 3, 4, 99] {
                if pol.huohuo_skill_sp_min == v { continue; }
                let mut p2 = pol.clone();
                p2.huohuo_skill_sp_min = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [0, 8, 10] {
                if pol.huohuo_basic_if_notes_below == v { continue; }
                let mut p2 = pol.clone();
                p2.huohuo_basic_if_notes_below = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [0.0, 10.0, 20.0, 35.0, 50.0, 65.0] {
                if (pol.robins_ult_min_target_av - v).abs() < 1e-6 { continue; }
                let mut p2 = pol.clone();
                p2.robins_ult_min_target_av = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [0.0, 8.0, 15.0, 25.0] {
                if (pol.astra_ddd_hold_ellen_av - v).abs() < 1e-6 { continue; }
                let mut p2 = pol.clone();
                p2.astra_ddd_hold_ellen_av = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [0.0, 55.0, 80.0] {
                if (pol.astra_wait_betsy_max_av - v).abs() < 1e-6 { continue; }
                let mut p2 = pol.clone();
                p2.astra_wait_betsy_max_av = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [0.0, 20.0, 45.0] {
                if (pol.huohuo_avoid_overcap_margin - v).abs() < 1e-6 { continue; }
                let mut p2 = pol.clone();
                p2.huohuo_avoid_overcap_margin = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [true, false] {
                if pol.ellen_ult_wait_astra_field == v { continue; }
                let mut p2 = pol.clone();
                p2.ellen_ult_wait_astra_field = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [0.0, 70.0] {
                if (pol.wait_fever_max_av - v).abs() < 1e-6 { continue; }
                let mut p2 = pol.clone();
                p2.wait_fever_max_av = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [true, false] {
                if pol.ellen_ult_before_huohuo_if_full == v { continue; }
                let mut p2 = pol.clone();
                p2.ellen_ult_before_huohuo_if_full = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [true, false] {
                if pol.robins_ult_before_dps == v { continue; }
                let mut p2 = pol.clone();
                p2.robins_ult_before_dps = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [true, false] {
                if pol.robins_ult_target_astra_if_no_ddd == v { continue; }
                let mut p2 = pol.clone();
                p2.robins_ult_target_astra_if_no_ddd = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [1, 2, 3, 4] {
                if pol.robins_skill_sp_min == v { continue; }
                let mut p2 = pol.clone();
                p2.robins_skill_sp_min = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            for v in [5.0, 15.0, 30.0] {
                if (pol.end_dump_av - v).abs() < 1e-6 { continue; }
                let mut p2 = pol.clone();
                p2.end_dump_av = v;
                let sc = eval_p(&p2);
                if sc > best { best = sc; pol = p2; }
            }
            if best <= prev_best + 1e-3 {
                break;
            }
        }
    }

    // Deduplicate by integer-rounded total damage & return up to 8 distinct highest-scoring policies
    all_candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen_scores = std::collections::HashSet::new();
    let mut out: Vec<(f64, AiPolicy)> = Vec::with_capacity(8);

    for (d, p) in all_candidates {
        let key = d.round() as i64;
        if seen_scores.insert(key) {
            out.push((d, p));
            if out.len() >= 8 {
                break;
            }
        }
    }
    if out.is_empty() {
        out.push((0.0, base_cfg.ai_policy.clone()));
    }
    out
}

/// Exact Time-Bucketed Beam Search over all Ult timings, RobinS targets, and Basic/Skill choices!
pub fn beam_search_combat(
    gd: &std::sync::Arc<GameData>,
    fsr: &FreesrRoot,
    cfg: &SimConfig,
    beam_width: usize,
) -> (f64, Vec<CombatOp>, BattleSim) {
    let bucket_size = 10.0;
    let num_buckets = ((cfg.max_av / bucket_size).ceil() as usize).max(1) + 1;
    let mut buckets: Vec<Vec<BeamNode>> = vec![Vec::new(); num_buckets];

    let init_sim =
        BattleSim::new_shared(std::sync::Arc::clone(gd), fsr, cfg.clone()).expect("valid sim");
    let init_score = heuristic_state_value(&init_sim);
    let mut finished_best: Option<BeamNode> = None;

    // Seed diverse fast Auto AI trajectories into buckets + finished_best (guarantees Beam >= best archetype!)
    let seed_policies = collect_fast_seed_policies(gd, fsr, cfg);
    for (_, pol) in &seed_policies {
        let mut seeded_sim = init_sim.clone();
        seeded_sim.config.ai_policy = pol.clone();
        seed_auto_trajectory(&seeded_sim, bucket_size, num_buckets, &mut buckets, &mut finished_best);
    }

    buckets[0].push(BeamNode {
        sim: init_sim,
        ops: Vec::new(),
        score: init_score,
    });

    for b in 0..num_buckets {
        let current = std::mem::take(&mut buckets[b]);
        if current.is_empty() {
            continue;
        }
        let mut frontier = prune_beam_nodes(current, beam_width);
        let target_av = ((b + 1) as f64) * bucket_size;

        // Shared inner-bucket frontier loop (handles up to 40 chained E6 turns inside one bucket!)
        for _step_guard in 0..40 {
            let mut next_frontier = Vec::new();
            for node in frontier {
                if node.sim.finished {
                    let replace = finished_best
                        .as_ref()
                        .map(|fb| node.sim.total_damage > fb.sim.total_damage)
                        .unwrap_or(true);
                    if replace {
                        finished_best = Some(node);
                    }
                    continue;
                }

                // 1. Pre-advance Ult branches (especially when an Ult is ready at current AV)
                let mut after_pre_ults = Vec::new();
                expand_ult_branches(&node, 0, &mut after_pre_ults);

                let mut pre_seen = std::collections::HashSet::new();
                for mut u_node in after_pre_ults {
                    if !pre_seen.insert(state_dedup_key(&u_node.sim)) {
                        continue;
                    }
                    // Advance to next combat event (finishes pending Avatar OnTurnEnd first!)
                    let (actor, kind) = match u_node.sim.step_to_next_event() {
                        Some(ev) => {
                            u_node.ops.push(CombatOp::StepEvent);
                            ev
                        }
                        None => {
                            let replace = finished_best
                                .as_ref()
                                .map(|fb| u_node.sim.total_damage > fb.sim.total_damage)
                                .unwrap_or(true);
                            if replace {
                                finished_best = Some(u_node);
                            }
                            continue;
                        }
                    };

                    if kind != crate::av::UnitKind::Avatar {
                        // Non-Avatar auto unit (鲨牙布 / 晴空乐手 / Countdown / Enemy) just acted -> active_turn_owner == None!
                        // Legal real-HSR Ult window after previous Avatar's OnTurnEnd settled!
                        u_node.score = heuristic_state_value(&u_node.sim);
                        let mut post_nodes = Vec::new();
                        expand_ult_branches(&u_node, 0, &mut post_nodes);
                        for pn in post_nodes {
                            if pn.sim.finished {
                                let replace = finished_best
                                    .as_ref()
                                    .map(|fb| pn.sim.total_damage > fb.sim.total_damage)
                                    .unwrap_or(true);
                                if replace {
                                    finished_best = Some(pn);
                                }
                            } else if pn.sim.total_av >= target_av - 1e-9 {
                                let nb = ((pn.sim.total_av / bucket_size).floor() as usize)
                                    .min(num_buckets - 1)
                                    .max(b + 1);
                                buckets[nb].push(pn);
                            } else {
                                next_frontier.push(pn);
                            }
                        }
                        continue;
                    }

                    // Determine sensible Basic/Skill choices for `actor`
                    let choices: Vec<ActionChoice> = if u_node.sim.sp <= 0 {
                        vec![ActionChoice::Basic]
                    } else {
                        match actor.as_str() {
                            ID_ELLEN => {
                                if u_node.sim.ellen.charge_points >= 3 {
                                    // Allow Skill when Ellen is close to Ult cap (E gives +30*(1+ERR) vs A +20*(1+ERR))
                                    if u_node.sim.sp >= 2
                                        && u_node.sim.energy(ID_ELLEN) + 45.0
                                            >= u_node.sim.max_energy(ID_ELLEN)
                                        && u_node.sim.energy(ID_ELLEN) + 22.0
                                            < u_node.sim.max_energy(ID_ELLEN)
                                    {
                                        vec![ActionChoice::Basic, ActionChoice::Skill]
                                    } else {
                                        vec![ActionChoice::Basic]
                                    }
                                } else {
                                    vec![ActionChoice::Skill, ActionChoice::Basic]
                                }
                            }
                            ID_ASTRA => {
                                if !u_node.sim.buffs.has_key("astra_skill02_host", ID_ASTRA) {
                                    vec![ActionChoice::Skill]
                                } else {
                                    vec![ActionChoice::Basic]
                                }
                            }
                            ID_ROBINS => {
                                if !u_node.sim.robins.servant_alive {
                                    vec![ActionChoice::Skill]
                                } else {
                                    vec![ActionChoice::Skill, ActionChoice::Basic]
                                }
                            }
                            ID_HUOHUO => {
                                if !u_node.sim.buffs.has_key("huohuo_divine_provision", ID_HUOHUO) {
                                    vec![ActionChoice::Skill]
                                } else {
                                    vec![ActionChoice::Skill, ActionChoice::Basic]
                                }
                            }
                            _ => vec![ActionChoice::Basic],
                        }
                    };

                    // Optional: fire ready Ult BEFORE acting (e.g. Huohuo Ult right before Ellen acts!)
                    let mut turn_start_nodes = Vec::new();
                    expand_ult_branches(&u_node, 0, &mut turn_start_nodes);
                    let mut ts_seen = std::collections::HashSet::new();

                    for ts_node in turn_start_nodes {
                        if !ts_seen.insert(state_dedup_key(&ts_node.sim)) {
                            continue;
                        }
                        // If a pre-action Ult queued an Extra Turn and suspended `actor`,
                        // keep this branch in `next_frontier` so the next `StepEvent` enters the Extra Turn!
                        if ts_node.sim.pending_actor.is_none() {
                            if ts_node.sim.finished {
                                let replace = finished_best
                                    .as_ref()
                                    .map(|fb| ts_node.sim.total_damage > fb.sim.total_damage)
                                    .unwrap_or(true);
                                if replace {
                                    finished_best = Some(ts_node);
                                }
                            } else if ts_node.sim.total_av >= target_av - 1e-9 {
                                let nb = ((ts_node.sim.total_av / bucket_size).floor() as usize)
                                    .min(num_buckets - 1)
                                    .max(b + 1);
                                buckets[nb].push(ts_node);
                            } else {
                                next_frontier.push(ts_node);
                            }
                            continue;
                        }
                        for &choice in &choices {
                            let mut act_sim = ts_node.sim.clone();
                            if act_sim.execute_player_action(choice).is_err() {
                                continue;
                            }
                            let mut act_ops = ts_node.ops.clone();
                            act_ops.push(CombatOp::Act(choice));
                            let act_score = heuristic_state_value(&act_sim);
                            let act_node = BeamNode {
                                sim: act_sim,
                                ops: act_ops,
                                score: act_score,
                            };

                            // Post-action / Pre-TurnEnd Ults (STILL inside actor's turn before OnTurnEnd;
                            // Beam Search explores BOTH casting here and holding past OnTurnEnd!)
                            let mut post_nodes = Vec::new();
                            expand_ult_branches(&act_node, 0, &mut post_nodes);

                            for pn in post_nodes {
                                if pn.sim.finished {
                                    let replace = finished_best
                                        .as_ref()
                                        .map(|fb| pn.sim.total_damage > fb.sim.total_damage)
                                        .unwrap_or(true);
                                    if replace {
                                        finished_best = Some(pn);
                                    }
                                } else if pn.sim.total_av >= target_av - 1e-9 {
                                    let nb = ((pn.sim.total_av / bucket_size).floor() as usize)
                                        .min(num_buckets - 1)
                                        .max(b + 1);
                                    buckets[nb].push(pn);
                                } else {
                                    next_frontier.push(pn);
                                }
                            }
                        }
                    }
                }
            }
            if next_frontier.is_empty() {
                frontier = Vec::new();
                break;
            }
            frontier = prune_beam_nodes(next_frontier, beam_width);
        }
        // Never discard survivors if a bucket exceeded 40 inner steps
        if !frontier.is_empty() && b + 1 < num_buckets {
            buckets[b + 1].extend(frontier);
        }
    }

    let best = finished_best.expect("beam search must find finished state");
    (best.sim.total_damage, best.ops, best.sim)
}

/// Replay a recorded `Vec<CombatOp>` from scratch to independently verify exact reproducibility!
pub fn replay_ops(
    gd: &GameData,
    fsr: &FreesrRoot,
    cfg: &SimConfig,
    ops: &[CombatOp],
) -> Result<BattleSim, String> {
    let mut sim = BattleSim::new(gd.clone(), fsr, cfg.clone())?;
    for op in ops {
        match op {
            CombatOp::NextTurn => {
                let _ = sim.advance_to_next_player_turn();
            }
            CombatOp::StepEvent => {
                let _ = sim.step_to_next_event();
            }
            CombatOp::Ult(cid, target) => {
                sim.execute_ultimate(cid, target.as_deref())?;
            }
            CombatOp::Act(choice) => {
                sim.execute_player_action(*choice)?;
            }
        }
    }
    while !sim.finished {
        if sim.advance_to_next_player_turn().is_some() {
            sim.execute_player_action(ActionChoice::Basic)?;
        }
    }
    sim.finish_pending_turn_end();
    Ok(sim)
}

fn baseline_loadout() -> TeamLoadout {
    TeamLoadout {
        ellen: CharLoadout {
            lightcone_id: ELLEN_LOCKED_LC.to_string(),
            lightcone_rank: 1,
            outer_set_a: 134,
            outer_set_b: 134,
            planar_set: 318,
            body_main: 4,
            boots_main: 2,
            orb_main: 6,
            rope_main: 4,
            spd_rolls: 6,
            stat_bias: 1,
        },
        astra: CharLoadout {
            lightcone_id: "21018".to_string(),
            lightcone_rank: 5,
            outer_set_a: 134,
            outer_set_b: 134,
            planar_set: 308,
            body_main: 2,
            boots_main: 2,
            orb_main: 2,
            rope_main: 2,
            spd_rolls: 8,
            stat_bias: 1,
        },
        robins: CharLoadout {
            lightcone_id: "24005".to_string(),
            lightcone_rank: 5,
            outer_set_a: 127,
            outer_set_b: 127,
            planar_set: 323,
            body_main: 1,
            boots_main: 1,
            orb_main: 1,
            rope_main: 3,
            spd_rolls: 21,
            stat_bias: 0,
        },
        huohuo: CharLoadout {
            lightcone_id: "21007".to_string(),
            lightcone_rank: 5,
            outer_set_a: 125,
            outer_set_b: 125,
            planar_set: 310,
            body_main: 6,
            boots_main: 4,
            orb_main: 1,
            rope_main: 2,
            spd_rolls: 15,
            stat_bias: 0,
        },
        qpq_preset: 0,
        policy: AiPolicy::default(),
    }
}

fn seed_archetypes(opts: &OptimizerOptions) -> Vec<(&'static str, TeamLoadout)> {
    let mut seeds = Vec::new();
    let base = baseline_loadout();
    seeds.push(("Baseline-Tuned", base.clone()));

    // Archetype 2: Hyper-Speed Wind+DDD Astra + ERR Ellen + Fast RobinS + 21055/QPQ Huohuo
    let mut s2 = base.clone();
    s2.ellen.rope_main = 2; // ERR
    s2.ellen.boots_main = 4; // SPD
    s2.ellen.spd_rolls = 10;
    s2.astra.outer_set_a = 110;
    s2.astra.outer_set_b = 110;
    s2.astra.planar_set = 308;
    s2.astra.boots_main = 4;
    s2.astra.spd_rolls = 24;
    s2.robins.boots_main = 4;
    s2.robins.rope_main = 2;
    s2.robins.spd_rolls = 24;
    s2.huohuo.lightcone_id = "21055".to_string();
    s2.huohuo.outer_set_a = 110;
    s2.huohuo.outer_set_b = 110;
    s2.huohuo.planar_set = 317;
    s2.huohuo.spd_rolls = 24;
    s2.policy.hold_adv_ult_on_own_turn = true;
    s2.policy.huohuo_skill_sp_min = 2;
    seeds.push(("HyperSpeed-WindDDD-21055", s2));

    // Archetype 3: Perpetual Energy Engine (Astra 21004/21018 + Huohuo 21021 QPQ + Wind4 + Lushaka)
    let mut s3 = base.clone();
    s3.ellen.outer_set_a = 110;
    s3.ellen.outer_set_b = 110;
    s3.ellen.rope_main = 2;
    s3.astra.lightcone_id = "21004".to_string();
    s3.astra.outer_set_a = 110;
    s3.astra.outer_set_b = 110;
    s3.astra.planar_set = 317;
    s3.astra.boots_main = 4;
    s3.astra.spd_rolls = 24;
    s3.robins.boots_main = 4;
    s3.robins.rope_main = 2;
    s3.robins.spd_rolls = 24;
    s3.huohuo.lightcone_id = "21021".to_string();
    s3.huohuo.outer_set_a = 110;
    s3.huohuo.outer_set_b = 110;
    s3.huohuo.planar_set = 308;
    s3.huohuo.spd_rolls = 24;
    s3.policy.hold_adv_ult_on_own_turn = true;
    s3.policy.huohuo_skill_sp_min = 2;
    seeds.push(("EnergyLoop-21004-QPQ", s3));

    // Archetype 4: Max Buff Aura (Ellen 134/318 ATK% + Astra 21036/21018 + RobinS 21054/24005 127/323 + Huohuo 21055 125/317)
    let mut s4 = base.clone();
    s4.ellen.boots_main = 2;
    s4.ellen.rope_main = 4;
    s4.ellen.spd_rolls = 0;
    s4.ellen.stat_bias = 0;
    s4.astra.lightcone_id = "21036".to_string();
    s4.astra.outer_set_a = 110;
    s4.astra.outer_set_b = 110;
    s4.astra.planar_set = 317;
    s4.astra.boots_main = 4;
    s4.astra.spd_rolls = 22;
    s4.robins.lightcone_id = "21054".to_string();
    s4.robins.outer_set_a = 127;
    s4.robins.outer_set_b = 127;
    s4.robins.planar_set = 323;
    s4.robins.boots_main = 4;
    s4.robins.spd_rolls = 24;
    s4.huohuo.lightcone_id = "21055".to_string();
    s4.huohuo.outer_set_a = 125;
    s4.huohuo.outer_set_b = 125;
    s4.huohuo.planar_set = 317;
    s4.huohuo.spd_rolls = 24;
    s4.policy.hold_adv_ult_on_own_turn = true;
    s4.policy.huohuo_skill_sp_min = 2;
    seeds.push(("MaxAura-21036-21054-21055", s4));

    // Archetype 5: Multiplication Huohuo (20015) + DDD Wind Astra + Fast Wind/Save RobinS + 134 Ellen
    let mut s5 = base.clone();
    s5.ellen.spd_rolls = 14;
    s5.astra.lightcone_id = "21018".to_string();
    s5.astra.outer_set_a = 110;
    s5.astra.outer_set_b = 110;
    s5.astra.planar_set = 308;
    s5.astra.boots_main = 4;
    s5.astra.spd_rolls = 24;
    s5.robins.lightcone_id = "24005".to_string();
    s5.robins.outer_set_a = 127;
    s5.robins.outer_set_b = 127;
    s5.robins.planar_set = 323;
    s5.robins.boots_main = 4;
    s5.robins.rope_main = 2;
    s5.robins.spd_rolls = 24;
    s5.huohuo.lightcone_id = "20015".to_string();
    s5.huohuo.outer_set_a = 125;
    s5.huohuo.outer_set_b = 125;
    s5.huohuo.planar_set = 308;
    s5.huohuo.spd_rolls = 24;
    s5.policy.hold_adv_ult_on_own_turn = true;
    s5.policy.huohuo_skill_sp_min = 99;
    seeds.push(("FastCycle-DDD-Multiplication", s5));

    // Archetype 6: Fine Fruit Huohuo (20008) / Post-Op (21000) + Wind DDD Astra + Wind Ellen
    let mut s6 = base.clone();
    s6.ellen.outer_set_a = 110;
    s6.ellen.outer_set_b = 110;
    s6.ellen.planar_set = 318;
    s6.ellen.boots_main = 2;
    s6.ellen.spd_rolls = 8;
    s6.astra.lightcone_id = "21018".to_string();
    s6.astra.outer_set_a = 110;
    s6.astra.outer_set_b = 110;
    s6.astra.planar_set = 308;
    s6.astra.boots_main = 4;
    s6.astra.spd_rolls = 24;
    s6.robins.lightcone_id = "24005".to_string();
    s6.robins.outer_set_a = 127;
    s6.robins.outer_set_b = 127;
    s6.robins.planar_set = 323;
    s6.robins.boots_main = 4;
    s6.robins.rope_main = 2;
    s6.robins.spd_rolls = 24;
    s6.huohuo.lightcone_id = "21000".to_string();
    s6.huohuo.outer_set_a = 110;
    s6.huohuo.outer_set_b = 110;
    s6.huohuo.planar_set = 317;
    s6.huohuo.spd_rolls = 24;
    s6.policy.hold_adv_ult_on_own_turn = true;
    s6.policy.huohuo_skill_sp_min = 1;
    seeds.push(("DoubleWind-PostOp-DDD", s6));

    // Archetype 7: Proven WindDDD + 21054 + 21055 shell clamped to <=40 / <=20
    let mut s7 = base.clone();
    s7.ellen.spd_rolls = 0;
    s7.ellen.stat_bias = 0;
    s7.astra.lightcone_id = "21018".to_string();
    s7.astra.outer_set_a = 110;
    s7.astra.outer_set_b = 110;
    s7.astra.planar_set = 308;
    s7.astra.boots_main = 2;
    s7.astra.spd_rolls = 18;
    s7.astra.stat_bias = 1;
    s7.robins.lightcone_id = "21054".to_string();
    s7.robins.outer_set_a = 127;
    s7.robins.outer_set_b = 127;
    s7.robins.planar_set = 323;
    s7.robins.boots_main = 4;
    s7.robins.rope_main = 2;
    s7.robins.spd_rolls = 19;
    s7.robins.stat_bias = 0;
    s7.huohuo.lightcone_id = "21055".to_string();
    s7.huohuo.outer_set_a = 125;
    s7.huohuo.outer_set_b = 125;
    s7.huohuo.planar_set = 308;
    s7.huohuo.spd_rolls = 20;
    s7.huohuo.stat_bias = 0;
    seeds.push(("WindDDD-21054-21055-40Cap", s7.clone()));

    // Archetype 8 (4.7.54): Ellen ERR Rope + Shared Feeling (21007) Huohuo spam E + WindDDD Astra + 21054 RobinS
    let mut s8 = s7.clone();
    s8.ellen.rope_main = 2; // ERR Rope!
    s8.huohuo.lightcone_id = "21007".to_string(); // 同一种心情 S5
    s8.policy.huohuo_skill_sp_min = 1;
    seeds.push(("4754-EllenERR-SharedFeeling", s8));

    // Archetype 9 (4.7.54): Ellen ERR Rope + QPQ (21021) Huohuo (Ellen-first) + WindDDD Astra + 21054 RobinS
    let mut s9 = s7.clone();
    s9.ellen.rope_main = 2; // ERR Rope!
    s9.huohuo.lightcone_id = "21021".to_string(); // 等价交换 S5
    s9.qpq_preset = 1; // Ellen -> Astra -> RobinS
    seeds.push(("4754-EllenERR-QPQ", s9));

    // Archetype 10 (4.7.54): Ellen ATK Rope + QPQ (21021) Wind4 Huohuo (Ellen-first) + WindDDD Astra + 21054 RobinS
    let mut s10 = s7.clone();
    s10.ellen.rope_main = 4; // ATK% Rope
    s10.huohuo.lightcone_id = "21021".to_string(); // 等价交换 S5
    s10.huohuo.outer_set_a = 110;
    s10.huohuo.outer_set_b = 110;
    s10.qpq_preset = 1;
    seeds.push(("4754-EllenATK-QPQ-WindHH", s10));

    // Archetype 11 (4.7.54): Ellen ERR Rope + 21055 Tomorrow Huohuo + WindDDD Astra + 21054 RobinS
    let mut s11 = s7.clone();
    s11.ellen.rope_main = 2; // ERR Rope!
    s11.huohuo.lightcone_id = "21055".to_string();
    seeds.push(("4754-EllenERR-21055", s11));

    // Archetype 12 (4.7.54): Ellen ATK Rope + Shared Feeling (21007) + 24005 RobinS + WindDDD Astra
    let mut s12 = s7.clone();
    s12.ellen.rope_main = 4;
    s12.robins.lightcone_id = "24005".to_string();
    s12.huohuo.lightcone_id = "21007".to_string();
    s12.policy.huohuo_skill_sp_min = 1;
    seeds.push(("4754-EllenATK-Shared-24005", s12));

    // Archetype 13 (E6): Wind4 Ellen + ERR Rope + Shared Feeling Huohuo + WindDDD Astra + 24005 RobinS
    let mut s13 = s7.clone();
    s13.ellen.outer_set_a = 110;
    s13.ellen.outer_set_b = 110;
    s13.ellen.rope_main = 2;
    s13.robins.lightcone_id = "24005".to_string();
    s13.huohuo.lightcone_id = "21007".to_string();
    s13.policy.huohuo_skill_sp_min = 1;
    seeds.push(("E6-Wind110-ERR-Shared", s13));

    // Archetype 13b (E6): Fast-Cycle ERR Ellen + Speed-Boots WindDDD Astra + 21054 HP-Rope RobinS + 21055 Tomorrow Huohuo
    let mut s13b = s7.clone();
    s13b.ellen.rope_main = 2;
    s13b.ellen.spd_rolls = 3;
    s13b.astra.boots_main = 4;
    s13b.astra.spd_rolls = 12;
    s13b.robins.rope_main = 3;
    s13b.robins.spd_rolls = 17;
    s13b.huohuo.lightcone_id = "21055".to_string();
    s13b.huohuo.spd_rolls = 20;
    seeds.push(("E6-FastCycle-ERR-21055", s13b.clone()));

    // Archetype 13c (E6): Fast-Cycle ERR Ellen + Shared Feeling (21007) Huohuo
    let mut s13c = s13b.clone();
    s13c.huohuo.lightcone_id = "21007".to_string();
    s13c.policy.huohuo_skill_sp_min = 1;
    seeds.push(("E6-FastCycle-ERR-Shared", s13c));

    if opts.allow_quantum_ellen {
        // Archetype 14 (E6): Quantum 4pc (108, 68% DEF ignore with E4+LC!) + ATK Rope + 21055 Huohuo
        let mut q1 = s7.clone();
        q1.ellen.outer_set_a = 108;
        q1.ellen.outer_set_b = 108;
        q1.ellen.rope_main = 4;
        seeds.push(("E6-Quantum108-ATK-21055", q1.clone()));

        // Archetype 15 (E6): Quantum 4pc (108) + ERR Rope + 21055 Huohuo
        let mut q2 = q1.clone();
        q2.ellen.rope_main = 2;
        seeds.push(("E6-Quantum108-ERR-21055", q2));

        // Archetype 16 (E6): Quantum 4pc (108) + ERR Rope + Shared Feeling (21007) Huohuo
        let mut q3 = q1.clone();
        q3.ellen.rope_main = 2;
        q3.huohuo.lightcone_id = "21007".to_string();
        q3.policy.huohuo_skill_sp_min = 1;
        seeds.push(("E6-Quantum108-ERR-Shared", q3));

        // Archetype 17 (E6): Quantum 4pc (108) + Rutilant 309 + ATK Rope + 21055 Huohuo
        let mut q4 = q1.clone();
        q4.ellen.planar_set = 309;
        seeds.push(("E6-Quantum108-Rutilant309", q4));

        if opts.allow_qpq {
            // Archetype 18 (E6): Quantum 4pc (108) + ATK Rope + QPQ (21021) Huohuo
            let mut q5 = q1.clone();
            q5.huohuo.lightcone_id = "21021".to_string();
            q5.qpq_preset = 1;
            seeds.push(("E6-Quantum108-ATK-QPQ", q5));

            // Archetype 19 (E6): Quantum 4pc (108) + ERR Rope + QPQ (21021) Huohuo
            let mut q6 = q1.clone();
            q6.ellen.rope_main = 2;
            q6.huohuo.lightcone_id = "21021".to_string();
            q6.qpq_preset = 1;
            seeds.push(("E6-Quantum108-ERR-QPQ", q6));
        }
    }

    if let Some((alc, ark)) = &opts.astra_locked_lc {
        // Dedicated seeds tailored to Astra wearing 23067 (high base ATK +36% ATK% +40% Team CDMG +24% Advance)
        let mut a1 = s7.clone();
        a1.ellen.rope_main = 2; // ERR
        a1.astra.boots_main = 4; // SPD boots still easily clears 4000 ATK with 23067!
        a1.astra.spd_rolls = 20;
        a1.astra.stat_bias = 3; // max ATK transfer
        a1.robins.lightcone_id = "24005".to_string();
        a1.robins.rope_main = 3; // HP% rope
        a1.robins.spd_rolls = 20;
        a1.huohuo.lightcone_id = "21055".to_string();
        a1.huohuo.spd_rolls = 20;
        seeds.push(("23067-SPDAstra-ERR-24005-21055", a1.clone()));

        let mut a2 = a1.clone();
        a2.ellen.planar_set = 309; // Rutilant (+8% CR +20% Basic DMG vs CDMG dilution from 23067!)
        a2.ellen.stat_bias = 4; // ATK% heavier
        seeds.push(("23067-Ellen309-ERR-24005-21055", a2));

        let mut a3 = a1.clone();
        a3.astra.planar_set = 317; // Lushaka (+12% ATK to Ellen +5% ERR)
        a3.astra.boots_main = 2; // ATK boots max Skill02 ATK transfer
        a3.astra.spd_rolls = 18;
        a3.huohuo.planar_set = 317;
        seeds.push(("23067-Lushaka-ATKAstra-21055", a3));

        let mut a4 = a1.clone();
        a4.ellen.rope_main = 4; // ATK rope
        a4.huohuo.lightcone_id = "21007".to_string(); // Shared Feeling
        a4.policy.huohuo_skill_sp_min = 1;
        seeds.push(("23067-SPDAstra-ATKRope-Shared", a4));

        if opts.allow_qpq {
            let mut a5 = a1.clone();
            a5.huohuo.lightcone_id = "21021".to_string(); // QPQ
            a5.qpq_preset = 1; // Ellen first
            seeds.push(("23067-SPDAstra-ERR-QPQ-Ellen", a5.clone()));

            let mut a6 = a5.clone();
            a6.qpq_preset = 0; // Astra first (faster 23067 Ult!)
            a6.ellen.rope_main = 4;
            seeds.push(("23067-SPDAstra-ATK-QPQ-Astra", a6));

            // 3-Vonwacq + Ellen SPD-boots + QPQ (directly mirrors the 304M 3-Vonwacq engine!)
            let mut a7 = a1.clone();
            a7.ellen.boots_main = 4;
            a7.ellen.spd_rolls = 3;
            a7.astra.spd_rolls = 15;
            a7.astra.stat_bias = 1;
            a7.robins.lightcone_id = "21054".to_string();
            a7.robins.planar_set = 308;
            a7.robins.spd_rolls = 14;
            a7.huohuo.lightcone_id = "21021".to_string();
            a7.huohuo.spd_rolls = 18;
            a7.qpq_preset = 1;
            seeds.push(("23067-3Vonwacq-SPDEllen-QPQ-E", a7.clone()));

            let mut a8 = a7.clone();
            a8.qpq_preset = 0;
            seeds.push(("23067-3Vonwacq-SPDEllen-QPQ-A", a8.clone()));

            let mut a9 = a7.clone();
            a9.ellen.rope_main = 4; // ATK% rope backed by QPQ!
            a9.qpq_preset = 1;
            seeds.push(("23067-3Vonwacq-ATKRope-QPQ", a9));
        }

        for (_, t) in &mut seeds {
            t.astra.lightcone_id = alc.clone();
            t.astra.lightcone_rank = *ark;
        }
    }

    if let Some((rlc, rrk)) = &opts.robins_locked_lc {
        // Dedicated seeds tailored to RobinS wearing 23063 (+30% HP, +30% start adv, +20% Team SPD 【新声】, +1 SP on Ult)
        let mut r1 = s7.clone();
        r1.ellen.boots_main = 2; // ATK% boots backed by 23063 +20% Team SPD!
        r1.ellen.rope_main = 2; // ERR rope
        r1.ellen.spd_rolls = 0;
        r1.astra.boots_main = 4;
        r1.astra.spd_rolls = 15;
        r1.astra.stat_bias = 1;
        r1.robins.planar_set = 323; // 翁法罗斯 (+8% Team SPD -> total +40% Team SPD!)
        r1.robins.rope_main = 3; // HP% rope
        r1.robins.spd_rolls = 16;
        r1.huohuo.lightcone_id = "21055".to_string();
        r1.huohuo.planar_set = 308;
        r1.huohuo.spd_rolls = 18;
        seeds.push(("23063-ATKEllen-ERR-323-21055", r1.clone()));

        let mut r2 = r1.clone();
        r2.ellen.boots_main = 4; // Hyper-speed SPD boots Ellen + 23063 +20% SPD!
        r2.ellen.spd_rolls = 3;
        seeds.push(("23063-SPDEllen-ERR-323-21055", r2.clone()));

        let mut r3 = r2.clone();
        r3.robins.planar_set = 308; // 3-Vonwacq + 23063 (90% start adv -> 5 AV RobinS!)
        seeds.push(("23063-3Vonwacq-SPDEllen-21055", r3.clone()));

        let mut r4 = r1.clone();
        r4.ellen.rope_main = 4; // ATK boots + ATK rope + Shared Feeling Huohuo (extra SP from 23063 Ult!)
        r4.huohuo.lightcone_id = "21007".to_string();
        r4.policy.huohuo_skill_sp_min = 1;
        seeds.push(("23063-ATKEllen-ATKRope-Shared", r4));

        let mut r5 = r2.clone();
        r5.huohuo.planar_set = 317; // Lushaka Huohuo (+12% Ellen ATK)
        r5.astra.spd_rolls = 20;
        r5.huohuo.spd_rolls = 20;
        seeds.push(("23063-SPDEllen-323-Lushaka", r5.clone()));

        if opts.allow_qpq {
            let mut rq1 = r5.clone();
            rq1.huohuo.lightcone_id = "21021".to_string();
            rq1.qpq_preset = 2; // RobinS -> Astra -> Ellen
            seeds.push(("23063-SPDEllen-323-QPQ-RB", rq1.clone()));

            let mut rq2 = r1.clone();
            rq2.huohuo.lightcone_id = "21021".to_string();
            rq2.huohuo.planar_set = 317;
            rq2.qpq_preset = 2;
            seeds.push(("23063-ATKEllen-323-QPQ-RB", rq2));
        }

        if let Some((alc, ark)) = &opts.astra_locked_lc {
            for (_, t) in &mut seeds {
                t.astra.lightcone_id = alc.clone();
                t.astra.lightcone_rank = *ark;
            }
        }
        for (_, t) in &mut seeds {
            t.robins.lightcone_id = rlc.clone();
            t.robins.lightcone_rank = *rrk;
        }
    }

    if let Some((elc, erk)) = &opts.ellen_locked_lc {
        for (_, t) in &mut seeds {
            t.ellen.lightcone_id = elc.clone();
            t.ellen.lightcone_rank = *erk;
        }
    }

    if let Some((hlc, hrk)) = &opts.huohuo_locked_lc {
        for (_, t) in &mut seeds {
            t.huohuo.lightcone_id = hlc.clone();
            t.huohuo.lightcone_rank = *hrk;
        }
    } else if !opts.allow_qpq {
        for (_, t) in &mut seeds {
            if t.huohuo.lightcone_id == "21021" {
                t.huohuo.lightcone_id = "21055".to_string();
            }
        }
    }

    seeds
}

fn optimize_policy(
    gd: &std::sync::Arc<GameData>,
    fsr: &FreesrRoot,
    base_cfg: &SimConfig,
    qpq_preset: &mut u8,
    pol: &mut AiPolicy,
) -> f64 {
    let eval_p = |q: u8, p: &AiPolicy| -> f64 {
        let mut c = base_cfg.clone();
        c.qpq_mode = qpq_mode_from_preset(q);
        c.ai_policy = p.clone();
        let mut s = BattleSim::new_shared(std::sync::Arc::clone(gd), fsr, c).unwrap();
        s.run_auto();
        s.total_damage
    };
    let mut best = eval_p(*qpq_preset, pol);

    for _round in 0..2 {
        for v in [true, false] {
            let mut p2 = pol.clone();
            p2.hold_adv_ult_on_own_turn = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [true, false] {
            let mut p2 = pol.clone();
            p2.huohuo_skill_to_cap_ult = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [1, 2, 3, 4, 99] {
            let mut p2 = pol.clone();
            p2.huohuo_skill_sp_min = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [0, 8, 10] {
            let mut p2 = pol.clone();
            p2.huohuo_basic_if_notes_below = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [0.0, 10.0, 20.0, 35.0, 50.0, 65.0] {
            let mut p2 = pol.clone();
            p2.robins_ult_min_target_av = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [0.0, 8.0, 15.0, 25.0] {
            let mut p2 = pol.clone();
            p2.astra_ddd_hold_ellen_av = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [0.0, 55.0, 80.0] {
            let mut p2 = pol.clone();
            p2.astra_wait_betsy_max_av = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [0.0, 20.0, 45.0] {
            let mut p2 = pol.clone();
            p2.huohuo_avoid_overcap_margin = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [true, false] {
            let mut p2 = pol.clone();
            p2.ellen_ult_wait_astra_field = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [0.0, 70.0] {
            let mut p2 = pol.clone();
            p2.wait_fever_max_av = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [true, false] {
            let mut p2 = pol.clone();
            p2.ellen_ult_before_huohuo_if_full = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [true, false] {
            let mut p2 = pol.clone();
            p2.robins_ult_before_dps = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [true, false] {
            let mut p2 = pol.clone();
            p2.robins_ult_target_astra_if_no_ddd = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for v in [5.0, 15.0, 30.0] {
            let mut p2 = pol.clone();
            p2.end_dump_av = v;
            let sc = eval_p(*qpq_preset, &p2);
            if sc > best {
                best = sc;
                *pol = p2;
            }
        }
        for q in 0..=3u8 {
            let sc = eval_p(q, pol);
            if sc > best {
                best = sc;
                *qpq_preset = q;
            }
        }
    }
    best
}

fn coordinate_descent_loadout(
    gd: &std::sync::Arc<GameData>,
    base_freesr: &FreesrRoot,
    base_cfg: &SimConfig,
    mut team: TeamLoadout,
    opts: &OptimizerOptions,
) -> (f64, TeamLoadout) {
    let mut best = eval_loadout(gd, base_freesr, base_cfg, &team);

    let ellen_outers: Vec<(u32, u32)> = if opts.allow_quantum_ellen {
        vec![(134, 134), (108, 108), (110, 110), (104, 104), (102, 102), (134, 104)]
    } else {
        vec![(134, 134), (110, 110), (104, 104), (102, 102), (134, 104)]
    };
    let astra_lcs: Vec<(String, u32)> = if let Some((alc, ark)) = &opts.astra_locked_lc {
        vec![(alc.clone(), *ark)]
    } else {
        ASTRA_LEGAL_LCS.iter().map(|&lc| (lc.to_string(), 5)).collect()
    };
    let robins_lcs: Vec<(String, u32)> = if let Some((rlc, rrk)) = &opts.robins_locked_lc {
        vec![(rlc.clone(), *rrk)]
    } else {
        ROBINS_LEGAL_LCS.iter().map(|&lc| (lc.to_string(), 5)).collect()
    };
    let huohuo_lcs: Vec<&str> = if let Some((hlc, _)) = &opts.huohuo_locked_lc {
        HUOHUO_LEGAL_LCS
            .iter()
            .copied()
            .filter(|&lc| lc == hlc.as_str())
            .collect()
    } else {
        HUOHUO_LEGAL_LCS
            .iter()
            .copied()
            .filter(|&lc| opts.allow_qpq || lc != "21021")
            .collect()
    };
    let ellen_planars: &[u32] = &[318, 309, 308, 317, 311, 301];
    let astra_outers: &[(u32, u32)] = &[
        (110, 110),
        (134, 134),
        (108, 108),
        (114, 125),
        (102, 102),
        (101, 101),
    ];
    let astra_planars: &[u32] = &[308, 317, 310, 302, 320, 311];
    let robins_outers: &[(u32, u32)] = &[
        (127, 127),
        (121, 121),
        (114, 114),
        (110, 110),
        (114, 125),
        (113, 132),
        (114, 113),
    ];
    let robins_planars: &[u32] = &[323, 317, 308, 310, 302, 319, 320];
    let huohuo_outers: &[(u32, u32)] = &[(125, 125), (110, 110), (114, 114), (114, 125), (101, 101)];
    let huohuo_planars: &[u32] = &[317, 308, 310, 302, 312, 320];

    for round in 0..3 {
        let prev_best = best;

        // 1. Joint Lightcone + Ellen Rope + QPQ sweep on round 0 (critical for 4.7.54 energy coupling!)
        if round == 0 {
            for &erope in &[2u32, 4] {
                for &hlc in &huohuo_lcs {
                    let qpq_opts: &[u8] = if hlc == "21021" { &[0, 1, 2, 3] } else { &[team.qpq_preset] };
                    for &qp in qpq_opts {
                        let mut cand = team.clone();
                        cand.ellen.rope_main = erope;
                        cand.huohuo.lightcone_id = hlc.to_string();
                        cand.qpq_preset = qp;
                        let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                        if sc > best {
                            best = sc;
                            team = cand;
                        }
                    }
                }
            }
            for (alc, ark) in &astra_lcs {
                for &hlc in &huohuo_lcs {
                    let mut cand = team.clone();
                    cand.astra.lightcone_id = alc.clone();
                    cand.astra.lightcone_rank = *ark;
                    cand.huohuo.lightcone_id = hlc.to_string();
                    let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                    if sc > best {
                        best = sc;
                        team = cand;
                    }
                }
            }
        } else {
            for (alc, ark) in &astra_lcs {
                let mut cand = team.clone();
                cand.astra.lightcone_id = alc.clone();
                cand.astra.lightcone_rank = *ark;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
            for &hlc in &huohuo_lcs {
                let mut cand = team.clone();
                cand.huohuo.lightcone_id = hlc.to_string();
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }
        for (rlc, rrk) in &robins_lcs {
            let mut cand = team.clone();
            cand.robins.lightcone_id = rlc.clone();
            cand.robins.lightcone_rank = *rrk;
            let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
            if sc > best {
                best = sc;
                team = cand;
            }
        }

        // 2. Ellen sets, mains, substats
        for &(oa, ob) in &ellen_outers {
            for &pl in ellen_planars {
                let mut cand = team.clone();
                cand.ellen.outer_set_a = oa;
                cand.ellen.outer_set_b = ob;
                cand.ellen.planar_set = pl;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }
        for &body in &[4u32, 5] {
            for &boots in &[2u32, 4] {
                for &orb in &[6u32, 2] {
                    for &rope in &[4u32, 2] {
                        let mut cand = team.clone();
                        cand.ellen.body_main = body;
                        cand.ellen.boots_main = boots;
                        cand.ellen.orb_main = orb;
                        cand.ellen.rope_main = rope;
                        let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                        if sc > best {
                            best = sc;
                            team = cand;
                        }
                    }
                }
            }
        }
        for spd in [0u32, 2, 4, 5, 6, 8, 10, 12, 14, 16, 18, 20] {
            let mut cand = team.clone();
            cand.ellen.spd_rolls = spd;
            let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
            if sc > best {
                best = sc;
                team = cand;
            }
        }
        let s0 = team.ellen.spd_rolls;
        for spd in s0.saturating_sub(2)..=(s0 + 2).min(20) {
            for bias in 0..=4u8 {
                let mut cand = team.clone();
                cand.ellen.spd_rolls = spd;
                cand.ellen.stat_bias = bias;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }

        // 3. Astra sets, mains, substats
        for &(oa, ob) in astra_outers {
            for &pl in astra_planars {
                let mut cand = team.clone();
                cand.astra.outer_set_a = oa;
                cand.astra.outer_set_b = ob;
                cand.astra.planar_set = pl;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }
        for &body in &[2u32, 4, 5] {
            for &boots in &[4u32, 2] {
                for &orb in &[2u32, 9] {
                    for &rope in &[2u32, 4] {
                        let mut cand = team.clone();
                        cand.astra.body_main = body;
                        cand.astra.boots_main = boots;
                        cand.astra.orb_main = orb;
                        cand.astra.rope_main = rope;
                        let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                        if sc > best {
                            best = sc;
                            team = cand;
                        }
                    }
                }
            }
        }
        for spd in (0..=20u32).step_by(2) {
            let mut cand = team.clone();
            cand.astra.spd_rolls = spd;
            let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
            if sc > best {
                best = sc;
                team = cand;
            }
        }
        let s0 = team.astra.spd_rolls;
        for spd in s0.saturating_sub(2)..=(s0 + 2).min(20) {
            for bias in 0..=4u8 {
                let mut cand = team.clone();
                cand.astra.spd_rolls = spd;
                cand.astra.stat_bias = bias;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }

        // 4. RobinS sets, mains, substats
        for &(oa, ob) in robins_outers {
            for &pl in robins_planars {
                let mut cand = team.clone();
                cand.robins.outer_set_a = oa;
                cand.robins.outer_set_b = ob;
                cand.robins.planar_set = pl;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }
        for &body in &[1u32, 5, 4] {
            for &boots in &[4u32, 1] {
                for &orb in &[1u32, 8] {
                    for &rope in &[2u32, 3] {
                        let mut cand = team.clone();
                        cand.robins.body_main = body;
                        cand.robins.boots_main = boots;
                        cand.robins.orb_main = orb;
                        cand.robins.rope_main = rope;
                        let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                        if sc > best {
                            best = sc;
                            team = cand;
                        }
                    }
                }
            }
        }
        for spd in (0..=20u32).step_by(2) {
            let mut cand = team.clone();
            cand.robins.spd_rolls = spd;
            let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
            if sc > best {
                best = sc;
                team = cand;
            }
        }
        let s0 = team.robins.spd_rolls;
        for spd in s0.saturating_sub(2)..=(s0 + 2).min(20) {
            for bias in 0..=2u8 {
                let mut cand = team.clone();
                cand.robins.spd_rolls = spd;
                cand.robins.stat_bias = bias;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }

        // 5. Huohuo sets, mains, substats
        for &(oa, ob) in huohuo_outers {
            for &pl in huohuo_planars {
                let mut cand = team.clone();
                cand.huohuo.outer_set_a = oa;
                cand.huohuo.outer_set_b = ob;
                cand.huohuo.planar_set = pl;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }
        for &boots in &[4u32, 1] {
            for &rope in &[2u32, 3] {
                let mut cand = team.clone();
                cand.huohuo.boots_main = boots;
                cand.huohuo.rope_main = rope;
                let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
                if sc > best {
                    best = sc;
                    team = cand;
                }
            }
        }
        for spd in (0..=20u32).step_by(2) {
            let mut cand = team.clone();
            cand.huohuo.spd_rolls = spd;
            let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
            if sc > best {
                best = sc;
                team = cand;
            }
        }
        let s0 = team.huohuo.spd_rolls;
        for spd in s0.saturating_sub(2)..=(s0 + 2).min(20) {
            let mut cand = team.clone();
            cand.huohuo.spd_rolls = spd;
            let sc = eval_loadout(gd, base_freesr, base_cfg, &cand);
            if sc > best {
                best = sc;
                team = cand;
            }
        }

        // 6. Optimize AI policy for current loadout
        let fsr_now = apply_loadout_to_freesr(gd, base_freesr, &team);
        let pol_best = optimize_policy(
            gd,
            &fsr_now,
            base_cfg,
            &mut team.qpq_preset,
            &mut team.policy,
        );
        if pol_best > best {
            best = pol_best;
        }

        if best <= prev_best + 100.0 && round >= 1 {
            break;
        }
    }

    (best, team)
}

fn describe_loadout(gd: &GameData, lo: &CharLoadout) -> String {
    let lc_name = gd
        .lightcones
        .get(&lo.lightcone_id)
        .map(|l| l.name.as_str())
        .unwrap_or(&lo.lightcone_id);
    let set_str = if lo.outer_set_a == lo.outer_set_b {
        format!(
            "{}4",
            gd.relic_sets
                .get(&lo.outer_set_a.to_string())
                .map(|r| r.name.as_str())
                .unwrap_or("?")
        )
    } else {
        format!(
            "{}2+{}2",
            gd.relic_sets
                .get(&lo.outer_set_a.to_string())
                .map(|r| r.name.as_str())
                .unwrap_or("?"),
            gd.relic_sets
                .get(&lo.outer_set_b.to_string())
                .map(|r| r.name.as_str())
                .unwrap_or("?")
        )
    };
    let pl_str = gd
        .relic_sets
        .get(&lo.planar_set.to_string())
        .map(|r| r.name.as_str())
        .unwrap_or("?");
    let body = match lo.body_main {
        1 => "生命衣",
        2 => "攻击衣",
        4 => "暴击衣",
        5 => "暴伤衣",
        6 => "治疗衣",
        _ => "衣?",
    };
    let boots = match lo.boots_main {
        1 => "生命鞋",
        2 => "攻击鞋",
        4 => "速度鞋",
        _ => "鞋?",
    };
    let orb = match lo.orb_main {
        1 => "生命球",
        2 => "攻击球",
        6 => "冰伤球",
        8 => "风伤球",
        9 => "量子球",
        _ => "球?",
    };
    let rope = match lo.rope_main {
        2 => "充能绳",
        3 => "生命绳",
        4 => "攻击绳",
        _ => "绳?",
    };
    format!(
        "{}({})S{} | {} + {} | {}/{}/{}/{} | 速词条={} bias={}",
        lc_name, lo.lightcone_id, lo.lightcone_rank, set_str, pl_str, body, boots, orb, rope, lo.spd_rolls, lo.stat_bias
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationSummary {
    pub baseline_auto_damage: f64,
    pub baseline_policy_damage: f64,
    pub baseline_beam_damage: f64,
    pub best_auto_damage: f64,
    pub best_beam_damage: f64,
    pub best_team: TeamLoadout,
    pub best_beam_ops: Vec<CombatOp>,
    pub best_3target_auto_damage: f64,
    pub best_3target_beam_damage: f64,
}

pub fn run_full_optimization(
    gd: &GameData,
    base_freesr: &FreesrRoot,
    base_cfg: &SimConfig,
    beam_width: usize,
    save_freesr_path: Option<&str>,
    save_summary_path: Option<&str>,
) -> OptimizationSummary {
    run_full_optimization_with_options(
        gd,
        base_freesr,
        base_cfg,
        beam_width,
        save_freesr_path,
        save_summary_path,
        OptimizerOptions::default(),
    )
}

pub fn run_full_optimization_with_options(
    gd: &GameData,
    base_freesr: &FreesrRoot,
    base_cfg: &SimConfig,
    beam_width: usize,
    save_freesr_path: Option<&str>,
    save_summary_path: Option<&str>,
    opts: OptimizerOptions,
) -> OptimizationSummary {
    let ellen_rank = base_cfg
        .rank_overrides
        .get(ID_ELLEN)
        .copied()
        .or_else(|| {
            base_freesr
                .avatars
                .get(ID_ELLEN)
                .and_then(|a| a.data.as_ref())
                .and_then(|d| d.rank)
        })
        .unwrap_or(0);
    println!("=========================================================================");
    println!(
        "HSR 4.7.55 Multi-Stage Loadout & Rotation Optimizer (300 AV | Ellen E{})",
        ellen_rank
    );
    let ellen_constraint = if let Some((elc, erk)) = &opts.ellen_locked_lc {
        format!("Ellen LC locked {} S{}", elc, erk)
    } else {
        "Ellen LC locked 23066 S1".to_string()
    };
    let astra_constraint = if let Some((alc, ark)) = &opts.astra_locked_lc {
        format!("Astra LC locked {} S{}", alc, ark)
    } else {
        "Astra <=4* S5".to_string()
    };
    let robins_constraint = if let Some((rlc, rrk)) = &opts.robins_locked_lc {
        format!("RobinS LC locked {} S{}", rlc, rrk)
    } else {
        "RobinS 24005 S5 + <=4*".to_string()
    };
    let huohuo_constraint = if let Some((hlc, hrk)) = &opts.huohuo_locked_lc {
        format!("Huohuo LC locked {} S{}", hlc, hrk)
    } else {
        "Huohuo <=4*".to_string()
    };
    println!(
        "Constraints: {} | {} | {} | {} | Quantum108={} | QPQ={}",
        ellen_constraint, astra_constraint, robins_constraint, huohuo_constraint, opts.allow_quantum_ellen, opts.allow_qpq
    );
    println!(
        "Relic Budget: 5* Lv15 legal mid-rolls (step=count), Ellen eff <= {} (ATK/CR/CD <= {}), teammates <= {}/{}/{}",
        BUDGET_ELLEN, BUDGET_ELLEN_OFFENSIVE, BUDGET_ASTRA, BUDGET_ROBINS, BUDGET_HUOHUO
    );
    println!("=========================================================================");
    if opts.use_gpu {
        match crate::gpu::global_gpu_engine() {
            Ok(eng) => println!(
                "GPU Backend: {} ({} | {} CUs | {} MiB VRAM | fp64 OpenCL 3.0)",
                eng.info.device_name,
                eng.info.platform_version,
                eng.info.compute_units,
                eng.info.vram_mib,
            ),
            Err(e) => println!("GPU Backend unavailable ({}), falling back to CPU", e),
        }
    }

    // Fast trimmed Arc<GameData> & stripped team FreesrRoot for zero-allocation hot search loops!
    let fast_gd = std::sync::Arc::new(trim_game_data(gd));
    let fast_base_fsr = strip_freesr_to_team(base_freesr);

    // Stage 0: Evaluate original freesr-data.json (at target ranks)
    let mut base_sim =
        BattleSim::new_shared(std::sync::Arc::clone(&fast_gd), &fast_base_fsr, base_cfg.clone())
            .unwrap();
    base_sim.run_auto();
    let baseline_auto = base_sim.total_damage;

    let mut base_qpq = 0u8;
    let mut base_pol = AiPolicy::default();
    let baseline_pol = optimize_policy(&fast_gd, &fast_base_fsr, base_cfg, &mut base_qpq, &mut base_pol);

    let base_w = if opts.use_gpu { beam_width.min(256) } else { beam_width.min(48) };
    let (baseline_beam, _, _) =
        beam_search_combat_auto(&fast_gd, &fast_base_fsr, base_cfg, base_w, opts.use_gpu);
    println!(
        "[Stage 0 - Original freesr-data.json (at Ellen E{})]\n  Default AI : {:>13.1}\n  Tuned AI   : {:>13.1} (+{:.2}%)\n  Beam Search: {:>13.1} (+{:.2}%)",
        ellen_rank,
        baseline_auto,
        baseline_pol,
        (baseline_pol / baseline_auto - 1.0) * 100.0,
        baseline_beam,
        (baseline_beam / baseline_auto - 1.0) * 100.0
    );

    // Stage 1: Multi-start Coordinate Descent across strategic archetypes
    println!("\n[Stage 1 - Multi-Archetype Loadout + Policy Coordinate Descent]");
    let mut candidates: Vec<(String, f64, TeamLoadout)> = Vec::new();
    for (name, seed) in seed_archetypes(&opts) {
        let (sc, opt_team) = coordinate_descent_loadout(&fast_gd, &fast_base_fsr, base_cfg, seed, &opts);
        println!(
            "  Archetype {:<28} -> Auto {:>13.1} (+{:.2}%)",
            name,
            sc,
            (sc / baseline_auto - 1.0) * 100.0
        );
        candidates.push((name.to_string(), sc, opt_team));
    }

    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let (best_auto_damage, mut best_auto_team) = (candidates[0].1, candidates[0].2.clone());

    // Print top 4 archetypes before Beam Search
    println!("\nTop Archetype Loadouts (Auto AI):");
    for (idx, (name, sc, t)) in candidates.iter().take(4).enumerate() {
        println!("  #{}: {} -> {:>13.1}", idx + 1, name, sc);
        println!("      艾莲  : {}", describe_loadout(gd, &t.ellen));
        println!("      耀嘉音: {}", describe_loadout(gd, &t.astra));
        println!("      晴歌  : {}", describe_loadout(gd, &t.robins));
        println!("      藿藿  : {}", describe_loadout(gd, &t.huohuo));
    }

    // Stage 2: Exact Beam Search over Combat Decisions on ALL unique converged archetypes
    let mut unique_candidates: Vec<(String, f64, TeamLoadout)> = Vec::new();
    for (name, auto_sc, team) in candidates {
        let dup = unique_candidates.iter().any(|(_, _, existing)| {
            existing.ellen == team.ellen
                && existing.astra == team.astra
                && existing.robins == team.robins
                && existing.huohuo == team.huohuo
                && existing.qpq_preset == team.qpq_preset
        });
        if !dup {
            unique_candidates.push((name, auto_sc, team));
        }
    }
    println!(
        "\n[Stage 2 - Exact Combat Tree Beam Search (width={}, {} unique loadouts)]",
        beam_width,
        unique_candidates.len()
    );
    let mut best_beam_damage = baseline_beam;
    let mut best_beam_team = best_auto_team.clone();
    let mut best_beam_ops: Vec<CombatOp> = Vec::new();
    let mut best_beam_sim: Option<BattleSim> = None;

    for (name, auto_sc, team) in &unique_candidates {
        let fsr = apply_loadout_to_freesr(&fast_gd, &fast_base_fsr, team);
        let cfg = config_from_team(base_cfg, team);
        let (b_dmg, b_ops, b_sim) =
            beam_search_combat_auto(&fast_gd, &fsr, &cfg, beam_width, opts.use_gpu);
        println!(
            "  {:<28} | Auto {:>13.1} -> Beam {:>13.1} (+{:.2}% vs baseline)",
            name,
            auto_sc,
            b_dmg,
            (b_dmg / baseline_auto - 1.0) * 100.0
        );
        if b_dmg > best_beam_damage {
            best_beam_damage = b_dmg;
            best_beam_team = team.clone();
            best_beam_ops = b_ops;
            best_beam_sim = Some(b_sim);
        }
    }

    // Stage 3: Fine Local Speed-Tuning + LC + Set Perturbation around Best Beam Winner (up to 2 iterative passes)
    println!("\n[Stage 3 - Fine Speed Breakpoint & Local Refinement around Best Winner]");
    let mut refined_team = best_beam_team.clone();
    let mut refined_beam_dmg = best_beam_damage;
    let mut refined_ops = best_beam_ops.clone();
    let mut refined_sim = best_beam_sim.take();

    let stage3_hlcs: Vec<&str> = if let Some((hlc, _)) = &opts.huohuo_locked_lc {
        ["21055", "21021", "20008", "20015", "21000", "21007"]
            .into_iter()
            .filter(|&lc| lc == hlc.as_str())
            .collect()
    } else {
        ["21055", "21021", "20008", "20015", "21000", "21007"]
            .into_iter()
            .filter(|&lc| opts.allow_qpq || lc != "21021")
            .collect()
    };
    let stage3_eouters: Vec<u32> = if opts.allow_quantum_ellen {
        vec![108, 134, 110]
    } else {
        vec![134, 110]
    };
    let screen_w = if opts.use_gpu { beam_width.min(128).max(64) } else { 24 };

    for pass in 0..2 {
        let pass_start_dmg = refined_beam_dmg;
        let mut local_cands: Vec<TeamLoadout> = Vec::new();
        let mut push_unique = |cand: TeamLoadout| {
            let same_as_cur = cand.ellen == refined_team.ellen
                && cand.astra == refined_team.astra
                && cand.robins == refined_team.robins
                && cand.huohuo == refined_team.huohuo
                && cand.qpq_preset == refined_team.qpq_preset;
            if same_as_cur {
                return;
            }
            let dup = local_cands.iter().any(|x| {
                x.ellen == cand.ellen
                    && x.astra == cand.astra
                    && x.robins == cand.robins
                    && x.huohuo == cand.huohuo
                    && x.qpq_preset == cand.qpq_preset
            });
            if !dup {
                local_cands.push(cand);
            }
        };

        for delta in [-4i32, -3, -2, -1, 1, 2, 3, 4] {
            let mut t1 = refined_team.clone();
            t1.ellen.spd_rolls = (t1.ellen.spd_rolls as i32 + delta).clamp(0, 20) as u32;
            push_unique(t1);

            let mut t2 = refined_team.clone();
            t2.astra.spd_rolls = (t2.astra.spd_rolls as i32 + delta).clamp(0, 20) as u32;
            push_unique(t2);

            let mut t3 = refined_team.clone();
            t3.robins.spd_rolls = (t3.robins.spd_rolls as i32 + delta).clamp(0, 20) as u32;
            push_unique(t3);

            let mut t4 = refined_team.clone();
            t4.huohuo.spd_rolls = (t4.huohuo.spd_rolls as i32 + delta).clamp(0, 20) as u32;
            push_unique(t4);
        }
        for &hlc in &stage3_hlcs {
            let qpq_opts: &[u8] = if hlc == "21021" { &[0, 1, 2, 3] } else { &[refined_team.qpq_preset] };
            for &qp in qpq_opts {
                for &erope in &[2u32, 4] {
                    let mut t = refined_team.clone();
                    t.huohuo.lightcone_id = hlc.to_string();
                    t.qpq_preset = qp;
                    t.ellen.rope_main = erope;
                    push_unique(t);
                }
            }
        }
        // Ellen sets/mains/bias
        for &eo in &stage3_eouters {
            let mut t = refined_team.clone();
            t.ellen.outer_set_a = eo;
            t.ellen.outer_set_b = eo;
            push_unique(t);
        }
        for &epl in &[318u32, 309, 317, 308] {
            let mut t = refined_team.clone();
            t.ellen.planar_set = epl;
            push_unique(t);
        }
        for &ebias in &[0u8, 1, 2, 3, 4] {
            let mut t = refined_team.clone();
            t.ellen.stat_bias = ebias;
            push_unique(t);
        }
        for &ebody in &[4u32, 5] {
            let mut t = refined_team.clone();
            t.ellen.body_main = ebody;
            push_unique(t);
        }
        for &eboots in &[2u32, 4] {
            let mut t = refined_team.clone();
            t.ellen.boots_main = eboots;
            push_unique(t);
        }
        for &eorb in &[6u32, 2] {
            let mut t = refined_team.clone();
            t.ellen.orb_main = eorb;
            push_unique(t);
        }
        // Astra LC (when not locked), sets, mains, bias
        if opts.astra_locked_lc.is_none() {
            for &alc in &["21018", "21004", "21036", "22002"] {
                let mut t = refined_team.clone();
                t.astra.lightcone_id = alc.to_string();
                push_unique(t);
            }
        }
        for &(aoa, aob) in &[(110u32, 110u32), (134, 134), (108, 108), (114, 125), (102, 102), (101, 101)] {
            let mut t = refined_team.clone();
            t.astra.outer_set_a = aoa;
            t.astra.outer_set_b = aob;
            push_unique(t);
        }
        for &apl in &[308u32, 317, 310, 302] {
            let mut t = refined_team.clone();
            t.astra.planar_set = apl;
            push_unique(t);
        }
        for &aboots in &[2u32, 4] {
            let mut t = refined_team.clone();
            t.astra.boots_main = aboots;
            push_unique(t);
        }
        for &abody in &[2u32, 4, 5] {
            let mut t = refined_team.clone();
            t.astra.body_main = abody;
            push_unique(t);
        }
        for &aorb in &[2u32, 9] {
            let mut t = refined_team.clone();
            t.astra.orb_main = aorb;
            push_unique(t);
        }
        for &abias in &[0u8, 1, 2, 3, 4] {
            let mut t = refined_team.clone();
            t.astra.stat_bias = abias;
            push_unique(t);
        }
        // RobinS LC (when not locked, including coupled LC x SPD sweep), rope, boots, planar
        if opts.robins_locked_lc.is_none() {
            for &rlc in &["24005", "21054", "20021", "21057"] {
                let mut t = refined_team.clone();
                t.robins.lightcone_id = rlc.to_string();
                push_unique(t);
            }
            for &rlc in &["24005", "21054"] {
                for &rspd in &[8u32, 9, 10, 11, 12, 14, 16, 18, 20] {
                    let mut t = refined_team.clone();
                    t.robins.lightcone_id = rlc.to_string();
                    t.robins.spd_rolls = rspd;
                    push_unique(t);
                }
            }
        } else {
            for &rspd in &[0u32, 4, 8, 10, 12, 14, 16, 18, 20] {
                let mut t = refined_team.clone();
                t.robins.spd_rolls = rspd;
                push_unique(t);
            }
        }
        for &rrope in &[2u32, 3] {
            let mut t = refined_team.clone();
            t.robins.rope_main = rrope;
            push_unique(t);
        }
        for &rboots in &[1u32, 4] {
            let mut t = refined_team.clone();
            t.robins.boots_main = rboots;
            push_unique(t);
        }
        for &rpl in &[323u32, 308, 317, 310] {
            let mut t = refined_team.clone();
            t.robins.planar_set = rpl;
            push_unique(t);
        }
        // Huohuo outer & planar
        for &(hoa, hob) in &[(125u32, 125u32), (110, 110), (114, 125), (101, 101)] {
            let mut t = refined_team.clone();
            t.huohuo.outer_set_a = hoa;
            t.huohuo.outer_set_b = hob;
            push_unique(t);
        }
        for &hpl in &[308u32, 317, 310, 302] {
            let mut t = refined_team.clone();
            t.huohuo.planar_set = hpl;
            push_unique(t);
        }

        let mut screened: Vec<(f64, TeamLoadout)> = Vec::new();
        for cand in local_cands {
            let fsr = apply_loadout_to_freesr(&fast_gd, &fast_base_fsr, &cand);
            let cfg = config_from_team(base_cfg, &cand);
            let (sc, _, _) = beam_search_combat_auto(&fast_gd, &fsr, &cfg, screen_w, opts.use_gpu);
            screened.push((sc, cand));
        }
        screened.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, cand) in screened.into_iter().take(10) {
            let fsr = apply_loadout_to_freesr(&fast_gd, &fast_base_fsr, &cand);
            let cfg = config_from_team(base_cfg, &cand);
            let (sc, ops, sim) =
                beam_search_combat_auto(&fast_gd, &fsr, &cfg, beam_width, opts.use_gpu);
            if sc > refined_beam_dmg {
                refined_beam_dmg = sc;
                refined_team = cand;
                refined_ops = ops;
                refined_sim = Some(sim);
            }
        }
        println!(
            "  [Stage 3 Pass {}] Best Beam = {:>13.1} (gain {:+.1})",
            pass + 1,
            refined_beam_dmg,
            refined_beam_dmg - pass_start_dmg
        );
        if refined_beam_dmg <= pass_start_dmg + 100.0 {
            break;
        }
    }

    // Final wide Beam Search + policy polish on final winner using FULL base_freesr & FULL gd (100% end-to-end!)
    let final_fsr = apply_loadout_to_freesr(gd, base_freesr, &refined_team);
    let prev_qpq = refined_team.qpq_preset;
    let final_auto_dmg = optimize_policy(
        &fast_gd,
        &strip_freesr_to_team(&final_fsr),
        base_cfg,
        &mut refined_team.qpq_preset,
        &mut refined_team.policy,
    );
    let mut final_cfg = config_from_team(base_cfg, &refined_team);
    let final_fast_fsr = strip_freesr_to_team(&final_fsr);
    let wide_w = if opts.use_gpu {
        (beam_width * 2).max(1024).min(4096)
    } else {
        (beam_width * 2).min(128)
    };
    let (wide_dmg, wide_ops, wide_sim) =
        beam_search_combat_auto(&fast_gd, &final_fast_fsr, &final_cfg, wide_w, opts.use_gpu);
    if wide_dmg >= refined_beam_dmg {
        refined_beam_dmg = wide_dmg;
        refined_ops = wide_ops;
        refined_sim = Some(wide_sim);
    } else if refined_team.qpq_preset != prev_qpq {
        // Restore the QPQ preset that produced `refined_ops` so replay/rollout stay 100% consistent!
        refined_team.qpq_preset = prev_qpq;
        final_cfg = config_from_team(base_cfg, &refined_team);
        let (wide_prev_dmg, wide_prev_ops, wide_prev_sim) =
            beam_search_combat_auto(&fast_gd, &final_fast_fsr, &final_cfg, wide_w, opts.use_gpu);
        if wide_prev_dmg >= refined_beam_dmg {
            refined_beam_dmg = wide_prev_dmg;
            refined_ops = wide_prev_ops;
            refined_sim = Some(wide_prev_sim);
        }
    }
    if opts.use_gpu && opts.gpu_rollouts > 0 {
        if let Ok(eng) = crate::gpu::global_gpu_engine() {
            if let Ok((rdmg, rops, rsim, rms)) = eng.rollout_refine(
                &fast_gd,
                &final_fast_fsr,
                &final_cfg,
                &refined_ops,
                opts.gpu_rollouts,
                20261202,
            ) {
                println!(
                    "  [GPU Rollout Refine x{}] {:.1} -> {:.1} ({:.1} ms)",
                    opts.gpu_rollouts, refined_beam_dmg, rdmg, rms
                );
                if rdmg > refined_beam_dmg {
                    refined_beam_dmg = rdmg;
                    refined_ops = rops;
                    refined_sim = Some(rsim);
                }
            }
            if let Some(ref nn_path) = opts.nn_model_path {
                if let Ok(model) = crate::nn::NnModel::load(nn_path) {
                    if let Ok(gpu_w) = eng.upload_nn_weights(model) {
                        let nn_cfg = crate::gpu::NnSearchConfig::default();
                        if let Ok((ndmg, nops, nsim, nst)) = eng.nn_beam_search_combat(
                            &fast_gd,
                            &final_fast_fsr,
                            &final_cfg,
                            &gpu_w,
                            wide_w,
                            nn_cfg,
                        ) {
                            println!(
                                "  [GPU NN-Beam-{}] {:.1} -> {:.1} ({:.1} ms)",
                                wide_w, refined_beam_dmg, ndmg, nst.elapsed_ms
                            );
                            if ndmg > refined_beam_dmg {
                                refined_beam_dmg = ndmg;
                                refined_ops = nops;
                                refined_sim = Some(nsim);
                            }
                        }
                        if let Ok((nrdmg, nrops, nrsim, nrms)) = eng.nn_policy_rollout(
                            &fast_gd,
                            &final_fast_fsr,
                            &final_cfg,
                            &gpu_w,
                            &refined_ops,
                            opts.gpu_rollouts,
                            20261208,
                        ) {
                            println!(
                                "  [GPU NN-Policy-Rollout x{}] {:.1} -> {:.1} ({:.1} ms)",
                                opts.gpu_rollouts, refined_beam_dmg, nrdmg, nrms
                            );
                            if nrdmg > refined_beam_dmg {
                                refined_beam_dmg = nrdmg;
                                refined_ops = nrops;
                                refined_sim = Some(nrsim);
                            }
                        }
                    }
                }
            }
        }
    }

    // Independently replay `refined_ops` on FULL gd & FULL final_fsr to prove 100% exact reproducibility!
    let verified_sim = replay_ops(gd, &final_fsr, &final_cfg, &refined_ops)
        .expect("optimal combat sequence must replay cleanly");
    assert!(
        (verified_sim.total_damage - refined_beam_dmg).abs() < 1.0,
        "Replay mismatch: {} vs {}",
        verified_sim.total_damage,
        refined_beam_dmg
    );
    let _ = refined_sim;
    let final_sim = verified_sim;

    // Also evaluate winning loadout on 3-target Lv95 dummy
    let mut cfg3 = final_cfg.clone();
    cfg3.enemy_count = 3;
    let mut sim3_auto = BattleSim::new(gd.clone(), &final_fsr, cfg3.clone()).unwrap();
    sim3_auto.run_auto();
    let best_3t_auto = sim3_auto.total_damage;
    let w3 = if opts.use_gpu { beam_width.min(512).max(256) } else { 48 };
    let (best_3t_beam, _, _) =
        beam_search_combat_auto(&fast_gd, &final_fast_fsr, &cfg3, w3, opts.use_gpu);

    // Print full winning report
    println!("\n=========================================================================");
    println!("FINAL OPTIMAL SOLUTION (Verified 100% Legal & Reproducible)");
    println!("=========================================================================");
    println!(
        "Baseline (Original freesr + Old AI): {:>14.1}",
        baseline_auto
    );
    println!(
        "Optimal Loadout + Tuned Auto AI    : {:>14.1} (+{:.2}%)",
        final_auto_dmg.max(best_auto_damage),
        (final_auto_dmg.max(best_auto_damage) / baseline_auto - 1.0) * 100.0
    );
    println!(
        "Optimal Loadout + Beam Search Ops  : {:>14.1} (+{:.2}%)",
        refined_beam_dmg,
        (refined_beam_dmg / baseline_auto - 1.0) * 100.0
    );
    println!(
        "3-Target Check (Auto / Beam)       : {:>14.1} / {:>14.1}",
        best_3t_auto, best_3t_beam
    );
    println!("-------------------------------------------------------------------------");
    println!("  艾莲  : {}", describe_loadout(gd, &refined_team.ellen));
    println!("  耀嘉音: {}", describe_loadout(gd, &refined_team.astra));
    println!("  晴歌  : {}", describe_loadout(gd, &refined_team.robins));
    println!("  藿藿  : {}", describe_loadout(gd, &refined_team.huohuo));
    println!("  QPQ预设={} | Policy={:?}", refined_team.qpq_preset, refined_team.policy);
    println!("-------------------------------------------------------------------------");
    let rep = final_sim.build_report();
    println!(
        "Gold Cost (隐金/原金/常驻)         : {} [{}-cost | 原金 {} | 隐去 {} | 常驻 {}]",
        rep.gold.display,
        rep.gold.hidden_gold,
        rep.gold.gold_count,
        rep.gold.hidden_gold_delta,
        rep.gold.permanent_gold
    );
    println!("-------------------------------------------------------------------------");
    for c in &rep.characters {
        let p = &c.out_of_combat_panel;
        println!(
            "  {:<10} [HP {:>6.1} | ATK {:>6.1} | SPD {:>5.1} | CR {:>5.1}% | CD {:>5.1}% | ERR {:>4.1}% | ERES {:>4.1}%] -> {:>13.1} ({:>5.2}%)",
            c.name,
            p.hp,
            p.atk,
            p.spd,
            p.crit_rate * 100.0,
            p.crit_dmg * 100.0,
            p.energy_regen * 100.0,
            p.effect_res * 100.0,
            c.total_damage,
            c.damage_share * 100.0
        );
    }
    println!("-------------------------------------------------------------------------");
    println!("Optimal Action Timeline ({} events):", rep.logs.len());
    for l in &rep.logs {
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

    if let Some(p) = save_freesr_path {
        let out_path = crate::gold::apply_cost_prefix_to_path(std::path::Path::new(p), rep.gold.hidden_gold);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let txt = serde_json::to_string_pretty(&final_fsr).unwrap();
        std::fs::write(&out_path, txt).expect("write optimized freesr-data.json");
        println!(
            "\nSaved optimized legal freesr config ({} / {}-cost) to {}",
            rep.gold.display,
            rep.gold.hidden_gold,
            out_path.display()
        );

        if let Some(rot_dir) = opts.save_rotation_dir.as_deref() {
            let rot_path = crate::rotation::rotation_path_for_freesr(rot_dir, &out_path);
            let freesr_fname = out_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("freesr-data.json");
            let saved = crate::rotation::build_saved_rotation(
                freesr_fname,
                "optimize",
                final_auto_dmg,
                crate::rotation::RotationSearchMeta {
                    backend: if opts.use_gpu { "gpu" } else { "cpu" }.to_string(),
                    beam_width: wide_w,
                    rollouts: if opts.use_gpu { opts.gpu_rollouts } else { 0 },
                    op_count: refined_ops.len(),
                },
                &rep,
                refined_ops.clone(),
            );
            crate::rotation::save_rotation_to_path(
                &rot_path,
                &saved,
                crate::rotation::SavePolicy::AlwaysOverwrite,
            )
            .expect("write optimal rotation JSON");
            println!(
                "Saved optimal rotation ({} player actions, {} ops) to {}",
                saved.player_actions.len(),
                saved.ops.len(),
                rot_path.display()
            );
        }
    }

    // Track true best auto team
    if final_auto_dmg >= best_auto_damage {
        best_auto_team = refined_team.clone();
    }
    let _ = best_auto_team;

    let summary = OptimizationSummary {
        baseline_auto_damage: baseline_auto,
        baseline_policy_damage: baseline_pol,
        baseline_beam_damage: baseline_beam,
        best_auto_damage: final_auto_dmg,
        best_beam_damage: refined_beam_dmg,
        best_team: refined_team,
        best_beam_ops: refined_ops,
        best_3target_auto_damage: best_3t_auto,
        best_3target_beam_damage: best_3t_beam,
    };

    if let Some(p) = save_summary_path {
        let txt = serde_json::to_string_pretty(&summary).unwrap();
        std::fs::write(p, txt).expect("write optimization summary");
        println!("Saved optimization summary JSON to {}", p);
    }

    summary
}

/// Generate diverse strictly-legal perturbed team configs (varying eidolons, LCs, relics/speeds,
/// QPQ modes, dual enemy presets `4032050` & `dummy`, 1–5 targets, plus 30% light environment
/// domain randomization over toughness, speed, max_av, and weakness/resistance) for cross-loadout
/// and cross-boss NN generalization.
pub fn generate_synthetic_configs(
    gd: &GameData,
    base_freesr: &FreesrRoot,
    count: usize,
    seed: u64,
) -> Vec<(String, FreesrRoot, SimConfig)> {
    let mut rng = crate::types::SimpleRng::new(seed ^ 0xA5A5_1514_1515_1512);
    let mut out = Vec::with_capacity(count);
    let stripped = strip_freesr_to_team(base_freesr);
    let base_lo = baseline_loadout();

    let ellen_ranks = [0u32, 1, 2, 2, 4, 6, 6];
    let astra_ranks = [0u32, 1, 1, 2, 2, 6];
    let robins_ranks = [0u32, 1, 1, 2, 2, 4];
    let hh_ranks = [0u32, 1, 1, 6];

    let ellen_lcs: &[(&str, u32)] = &[("23066", 1), ("24000", 5)];
    let astra_lcs: &[(&str, u32)] = &[("21018", 5), ("23067", 1), ("21004", 5), ("21036", 5)];
    let robins_lcs: &[(&str, u32)] = &[
        ("24005", 5),
        ("23063", 1),
        ("21054", 5),
        ("20021", 5),
        ("20022", 5),
    ];
    let hh_lcs: &[(&str, u32)] = &[
        ("21000", 5),
        ("21000", 5),
        ("21021", 5),
        ("21007", 5),
        ("21055", 5),
        ("20015", 5),
    ];

    let ellen_outer = [134u32, 134, 108, 108, 110];
    let ellen_planar = [318u32, 318, 301, 311];
    let astra_outer = [110u32, 110, 114];
    let astra_planar = [308u32, 308, 317, 323];
    let rb_outer = [127u32, 127, 110];
    let rb_planar = [323u32, 302, 302, 308, 317];
    let hh_outer = [125u32, 125, 110, 114];
    let hh_planar = [308u32, 308, 317, 323];
    let enemy_counts = [1usize, 1, 1, 1, 1, 2, 3, 3, 5];
    let dr_toughness = [30.0f64, 45.0, 60.0, 90.0, 120.0];
    let dr_speeds = [158.4f64, 175.0, 190.0, 204.6, 220.0, 240.0];
    let dr_max_avs = [150.0f64, 225.0, 300.0, 300.0, 350.0, 450.0];

    for idx in 0..count {
        let mut team = base_lo.clone();

        let (elc, er) = ellen_lcs[rng.gen_range(ellen_lcs.len())];
        team.ellen.lightcone_id = elc.to_string();
        team.ellen.lightcone_rank = er;
        let eo = ellen_outer[rng.gen_range(ellen_outer.len())];
        team.ellen.outer_set_a = eo;
        team.ellen.outer_set_b = eo;
        team.ellen.planar_set = ellen_planar[rng.gen_range(ellen_planar.len())];
        team.ellen.boots_main = if rng.gen_range(3) == 0 { 4 } else { 2 };
        team.ellen.rope_main = if rng.gen_range(3) == 0 { 2 } else { 4 };
        team.ellen.spd_rolls = (rng.gen_range(5) as u32) * 3;
        team.ellen.stat_bias = rng.gen_range(3) as u8;

        let (alc, ar) = astra_lcs[rng.gen_range(astra_lcs.len())];
        team.astra.lightcone_id = alc.to_string();
        team.astra.lightcone_rank = ar;
        let ao = astra_outer[rng.gen_range(astra_outer.len())];
        team.astra.outer_set_a = ao;
        team.astra.outer_set_b = ao;
        team.astra.planar_set = astra_planar[rng.gen_range(astra_planar.len())];
        team.astra.boots_main = 4;
        team.astra.rope_main = 2;
        team.astra.spd_rolls = 12 + (rng.gen_range(4) as u32) * 3;

        let (rlc, rr) = robins_lcs[rng.gen_range(robins_lcs.len())];
        team.robins.lightcone_id = rlc.to_string();
        team.robins.lightcone_rank = rr;
        let ro = rb_outer[rng.gen_range(rb_outer.len())];
        team.robins.outer_set_a = ro;
        team.robins.outer_set_b = ro;
        team.robins.planar_set = rb_planar[rng.gen_range(rb_planar.len())];
        team.robins.boots_main = if rng.gen_range(2) == 0 { 4 } else { 1 };
        team.robins.rope_main = if rng.gen_range(2) == 0 { 2 } else { 3 };
        team.robins.spd_rolls = 12 + (rng.gen_range(4) as u32) * 3;

        let (hlc, hr) = hh_lcs[rng.gen_range(hh_lcs.len())];
        team.huohuo.lightcone_id = hlc.to_string();
        team.huohuo.lightcone_rank = hr;
        let ho = hh_outer[rng.gen_range(hh_outer.len())];
        team.huohuo.outer_set_a = ho;
        team.huohuo.outer_set_b = ho;
        team.huohuo.planar_set = hh_planar[rng.gen_range(hh_planar.len())];
        team.huohuo.boots_main = 4;
        team.huohuo.rope_main = 2;
        team.huohuo.spd_rolls = 12 + (rng.gen_range(4) as u32) * 3;

        team.qpq_preset = rng.gen_range(4) as u8;

        let mut fsr = apply_loadout_to_freesr(gd, &stripped, &team);
        let r_e = ellen_ranks[rng.gen_range(ellen_ranks.len())];
        let r_a = astra_ranks[rng.gen_range(astra_ranks.len())];
        let r_r = robins_ranks[rng.gen_range(robins_ranks.len())];
        let r_h = hh_ranks[rng.gen_range(hh_ranks.len())];
        for (cid, rk) in [(ID_ELLEN, r_e), (ID_ASTRA, r_a), (ID_ROBINS, r_r), (ID_HUOHUO, r_h)] {
            if let Some(av) = fsr.avatars.get_mut(cid) {
                av.data.get_or_insert_with(Default::default).rank = Some(rk);
            }
        }

        // Balanced 50/50 split across 4032050 and Dummy; 70% standard 300 AV + 30% light domain randomization
        let preset = if idx % 2 == 0 {
            crate::types::EnemyPreset::BlackTideArcher4032050
        } else {
            crate::types::EnemyPreset::Dummy
        };
        let mut base_cfg = SimConfig::default();
        base_cfg.apply_enemy_preset(preset);
        let mut cfg = config_from_team(&base_cfg, &team);
        cfg.enemy_count = enemy_counts[rng.gen_range(enemy_counts.len())];
        let is_dr = (idx % 10) >= 7;
        if is_dr {
            cfg.enemy_toughness = dr_toughness[rng.gen_range(dr_toughness.len())];
            cfg.enemy_speed = dr_speeds[rng.gen_range(dr_speeds.len())];
            cfg.max_av = dr_max_avs[rng.gen_range(dr_max_avs.len())];
            cfg.all_weakness = rng.gen_range(100) < 35;
            if !cfg.all_weakness {
                cfg.non_weak_resistance = if rng.gen_range(2) == 0 { 0.2 } else { 0.4 };
            }
        }
        let ptag = match preset {
            crate::types::EnemyPreset::BlackTideArcher4032050 => "bt",
            crate::types::EnemyPreset::Dummy => "dm",
        };
        let dr_tag = if is_dr { "_dr" } else { "" };
        let name = format!(
            "synth_{:03}_{}{}_E{}{}{}{}_{}_{}_{}_{}_{}T",
            idx, ptag, dr_tag, r_e, r_a, r_r, r_h, elc, alc, rlc, hlc, cfg.enemy_count
        );
        out.push((name, fsr, cfg));
    }
    out
}
