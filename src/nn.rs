//! FiLM-ResMLP Policy + Value Neural Network for HSR Rotation Search.
//!
//! Shares exact feature encoding, binary `.hsrnn` weight layout, and `.bin` dataset format
//! with `src/gpu_kernel.cl` (OpenCL RTX 4060 inference) and `nn/*.py` (PyTorch CUDA training).

use crate::data::{FreesrRoot, GameData};
use crate::gpu::{
    combat_op_to_gpu_op, pack_sim_state, GpuSimState, GpuTeamParams, GPU_NUM_OPS, GPU_OP_BASIC,
    GPU_OP_SKILL, GPU_OP_STEP, GPU_OP_ULT_ASTRA, GPU_OP_ULT_ELLEN, GPU_OP_ULT_HUOHUO,
    GPU_OP_ULT_ROBINS_ASTRA, GPU_OP_ULT_ROBINS_ELLEN,
};
use crate::optimizer::CombatOp;
use crate::sim::BattleSim;
use crate::types::{ActionChoice, SimConfig};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::sync::Arc;

pub const NN_MAGIC: [u8; 8] = *b"HSRNN002";
pub const DS_MAGIC: [u8; 8] = *b"HSRDS002";
pub const NN_FORMAT_VERSION: u32 = 2;

pub const TEAM_FEAT_DIM: usize = 96;
pub const STATE_FEAT_DIM: usize = 176;
pub const NN_TEAM_H1: usize = 192;
pub const NN_TEAM_H2: usize = 96;
pub const NN_HIDDEN: usize = 256;
pub const NN_HEAD_HIDDEN: usize = 128;
pub const NN_BLOCKS: usize = 4;
pub const NN_NUM_OPS: usize = GPU_NUM_OPS; // 8
pub const LEGAL_MASK_OFFSET: usize = STATE_FEAT_DIM - NN_NUM_OPS; // 168
pub const TEAM_FEAT_IDX_IS_DUMMY: usize = 70;
pub const TEAM_FEAT_IDX_IS_4032050: usize = 71;
pub const NN_FILM_DIM: usize = (1 + 2 * NN_BLOCKS) * NN_HIDDEN; // 9 * 256 = 2304
pub const NN_LN_EPS: f32 = 1e-5;

// ── Exact float4-aligned offsets inside `team_weights` ──
pub const T_OFF_FC1_W: usize = 0; // 192 * 96 = 18432
pub const T_OFF_FC1_B: usize = T_OFF_FC1_W + NN_TEAM_H1 * TEAM_FEAT_DIM; // 18432
pub const T_OFF_LN1_G: usize = T_OFF_FC1_B + NN_TEAM_H1; // 18624
pub const T_OFF_LN1_B: usize = T_OFF_LN1_G + NN_TEAM_H1; // 18816
pub const T_OFF_FC2_W: usize = T_OFF_LN1_B + NN_TEAM_H1; // 19008 (96 * 192 = 18432)
pub const T_OFF_FC2_B: usize = T_OFF_FC2_W + NN_TEAM_H2 * NN_TEAM_H1; // 37440
pub const T_OFF_LN2_G: usize = T_OFF_FC2_B + NN_TEAM_H2; // 37536
pub const T_OFF_LN2_B: usize = T_OFF_LN2_G + NN_TEAM_H2; // 37632
pub const T_OFF_OUT_W: usize = T_OFF_LN2_B + NN_TEAM_H2; // 37728 (2304 * 96 = 221184)
pub const T_OFF_OUT_B: usize = T_OFF_OUT_W + NN_FILM_DIM * NN_TEAM_H2; // 258912
pub const TEAM_WEIGHTS_LEN: usize = T_OFF_OUT_B + NN_FILM_DIM; // 261216

// ── Exact float4-aligned offsets inside `state_weights` (mirrored identically in src/gpu_kernel.cl!) ──
pub const S_OFF_FC1_W: usize = 0; // 256 * 176 = 45056
pub const S_OFF_FC1_B: usize = S_OFF_FC1_W + NN_HIDDEN * STATE_FEAT_DIM; // 45056
pub const S_OFF_LN1_G: usize = S_OFF_FC1_B + NN_HIDDEN; // 45312
pub const S_OFF_LN1_B: usize = S_OFF_LN1_G + NN_HIDDEN; // 45568
pub const S_OFF_BLOCKS: usize = S_OFF_LN1_B + NN_HIDDEN; // 45824

pub const BLK_FC1_W: usize = 0; // 256 * 256 = 65536
pub const BLK_FC1_B: usize = BLK_FC1_W + NN_HIDDEN * NN_HIDDEN; // 65536
pub const BLK_LN1_G: usize = BLK_FC1_B + NN_HIDDEN; // 65792
pub const BLK_LN1_B: usize = BLK_LN1_G + NN_HIDDEN; // 66048
pub const BLK_FC2_W: usize = BLK_LN1_B + NN_HIDDEN; // 66304 (256 * 256 = 65536)
pub const BLK_FC2_B: usize = BLK_FC2_W + NN_HIDDEN * NN_HIDDEN; // 131840
pub const BLK_STRIDE: usize = BLK_FC2_B + NN_HIDDEN; // 132096

pub const S_OFF_VAL_FC1_W: usize = S_OFF_BLOCKS + NN_BLOCKS * BLK_STRIDE; // 574208 (128 * 256 = 32768)
pub const S_OFF_VAL_FC1_B: usize = S_OFF_VAL_FC1_W + NN_HEAD_HIDDEN * NN_HIDDEN; // 606976
pub const S_OFF_VAL_FC2_W: usize = S_OFF_VAL_FC1_B + NN_HEAD_HIDDEN; // 607104 (1 * 128 = 128)
pub const S_OFF_POL_FC1_W: usize = S_OFF_VAL_FC2_W + NN_HEAD_HIDDEN; // 607232 (128 * 256 = 32768)
pub const S_OFF_POL_FC1_B: usize = S_OFF_POL_FC1_W + NN_HEAD_HIDDEN * NN_HIDDEN; // 640000
pub const S_OFF_POL_FC2_W: usize = S_OFF_POL_FC1_B + NN_HEAD_HIDDEN; // 640128 (8 * 128 = 1024)
pub const S_OFF_POL_FC2_B: usize = S_OFF_POL_FC2_W + NN_NUM_OPS * NN_HEAD_HIDDEN; // 641152
pub const S_OFF_VAL_FC2_B: usize = S_OFF_POL_FC2_B + NN_NUM_OPS; // 641160 (1 float + 3 pad)
pub const STATE_WEIGHTS_LEN: usize = S_OFF_VAL_FC2_B + 4; // 641164

// ── Relaxed Game-Rule Legality (mirrored identically by `is_op_legal_nn` in src/gpu_kernel.cl!) ──

#[inline]
pub fn can_cast_ult_cpu(p: &GpuTeamParams, s: &GpuSimState, cid: usize) -> bool {
    if s.finished != 0 || cid >= 4 {
        return false;
    }
    s.energy[cid] + 1e-6 >= p.max_energy[cid]
}

#[inline]
pub fn is_op_legal_nn_cpu(p: &GpuTeamParams, s: &GpuSimState, op: u8) -> bool {
    if s.finished != 0 {
        return false;
    }
    match op {
        GPU_OP_STEP => s.pending_actor < 0,
        GPU_OP_BASIC => s.pending_actor >= 0,
        GPU_OP_SKILL => s.pending_actor >= 0 && s.sp > 0,
        GPU_OP_ULT_ELLEN => s.ult_chain_depth < 4 && can_cast_ult_cpu(p, s, 0),
        GPU_OP_ULT_ASTRA => s.ult_chain_depth < 4 && can_cast_ult_cpu(p, s, 1),
        GPU_OP_ULT_ROBINS_ELLEN | GPU_OP_ULT_ROBINS_ASTRA => {
            s.ult_chain_depth < 4 && can_cast_ult_cpu(p, s, 2)
        }
        GPU_OP_ULT_HUOHUO => s.ult_chain_depth < 4 && can_cast_ult_cpu(p, s, 3),
        _ => false,
    }
}

pub fn legal_mask_nn(p: &GpuTeamParams, s: &GpuSimState) -> [u8; NN_NUM_OPS] {
    let mut mask = [0u8; NN_NUM_OPS];
    for op in 0..NN_NUM_OPS {
        mask[op] = if is_op_legal_nn_cpu(p, s, op as u8) { 1 } else { 0 };
    }
    mask
}

// ── Feature Extractors (exact parity with `extract_state_features_cl` in src/gpu_kernel.cl!) ──

pub fn extract_team_features(p: &GpuTeamParams, auto_scale: f64) -> [f32; TEAM_FEAT_DIM] {
    let mut f = [0.0f32; TEAM_FEAT_DIM];
    for i in 0..4 {
        f[i] = (p.rank[i] as f32) / 6.0;
        let ooc_atk = p.base_atk[i] * (1.0 + p.st_atk_pct[i]) + p.st_atk_flat[i];
        let ooc_hp = p.base_hp[i] * (1.0 + p.st_hp_pct[i]) + p.st_hp_flat[i];
        let ooc_spd = p.base_spd[i] * (1.0 + p.st_spd_pct[i]) + p.st_spd_flat[i];
        f[4 + i] = (ooc_atk / 4000.0) as f32;
        f[8 + i] = (ooc_hp / 8000.0) as f32;
        f[12 + i] = (ooc_spd / 200.0) as f32;
        f[16 + i] = (p.base_cr[i] + p.st_cr[i]) as f32;
        f[20 + i] = ((p.base_cd[i] + p.st_cd[i]) / 3.0) as f32;
        f[24 + i] = p.st_err[i] as f32;
        f[28 + i] = (p.max_energy[i] / 240.0) as f32;
        f[32 + i] = ((p.st_dmg[i] + p.st_elem_dmg[i] + p.st_basic_dmg[i]) / 2.0) as f32;
    }
    let serv_spd = p.serv_base_spd * (1.0 + p.serv_st_spd_pct) + p.serv_st_spd_flat;
    let serv_hp = p.serv_base_hp * (1.0 + p.serv_st_hp_pct) + p.serv_st_hp_flat;
    f[36] = (serv_spd / 400.0) as f32;
    f[37] = (serv_hp / 8000.0) as f32;

    // Key Lightcone flags (38..49)
    f[38] = if p.lc_id[0] == 23066 { 1.0 } else { 0.0 };
    f[39] = if p.lc_id[0] == 24000 { 1.0 } else { 0.0 };
    f[40] = if p.lc_id[1] == 23067 { 1.0 } else { 0.0 };
    f[41] = if p.lc_id[1] == 21018 { 1.0 } else { 0.0 };
    f[42] = if p.lc_id[2] == 23063 { 1.0 } else { 0.0 };
    f[43] = if p.lc_id[2] == 24005 { 1.0 } else { 0.0 };
    f[44] = if p.lc_id[2] == 20021 { 1.0 } else { 0.0 };
    f[45] = if p.lc_id[3] == 20019 || p.lc_id[3] == 21021 { 1.0 } else { 0.0 }; // QPQ
    f[46] = if p.lc_id[3] == 21007 { 1.0 } else { 0.0 }; // Shared Feeling
    f[47] = if p.lc_id[3] == 21055 || p.lc_id[3] == 20015 { 1.0 } else { 0.0 }; // 21055 / Multiplication
    f[48] = if p.lc_id[3] == 21000 { 1.0 } else { 0.0 }; // Post-Op Conversation

    // Key Relic Set flags (49..63; bits: 0=134, 1=110, 2=114, 3=125, 4=127, 5=323, 8=318, 11=308, 12=302, 13=108)
    f[49] = if (p.relic_mask[0] & (1 << 0)) != 0 { 1.0 } else { 0.0 };
    f[50] = if (p.relic_mask[0] & (1 << 1)) != 0 { 1.0 } else { 0.0 };
    f[51] = if (p.relic_mask[0] & (1 << 13)) != 0 { 1.0 } else { 0.0 }; // Ellen 108 Genius
    f[52] = if (p.relic_mask[0] & (1 << 8)) != 0 { 1.0 } else { 0.0 };  // Ellen 318 Banana
    f[53] = if (p.relic_mask[1] & (1 << 1)) != 0 { 1.0 } else { 0.0 };
    f[54] = if (p.relic_mask[2] & (1 << 1)) != 0 { 1.0 } else { 0.0 };
    f[55] = if (p.relic_mask[3] & (1 << 1)) != 0 { 1.0 } else { 0.0 };
    f[56] = if (p.relic_mask[2] & (1 << 4)) != 0 { 1.0 } else { 0.0 };  // RobinS 127 Savior
    f[57] = if (p.relic_mask[2] & (1 << 5)) != 0 { 1.0 } else { 0.0 };  // RobinS 323 Amphoreus
    f[58] = if (p.relic_mask[2] & (1 << 12)) != 0 { 1.0 } else { 0.0 }; // RobinS 302 Fleet
    f[59] = if (p.relic_mask[3] & (1 << 3)) != 0 { 1.0 } else { 0.0 };  // Huohuo 125 Valkyrie
    f[60] = if ((p.relic_mask[1] | p.relic_mask[3]) & (1 << 2)) != 0 { 1.0 } else { 0.0 };
    f[61] = if (p.relic_mask[1] & (1 << 11)) != 0 { 1.0 } else { 0.0 }; // Astra 308 Vonwacq
    f[62] = if (p.relic_mask[3] & (1 << 11)) != 0 { 1.0 } else { 0.0 }; // Huohuo 308 Vonwacq

    // Scale & Battle Config (63..70)
    f[63] = (((auto_scale.max(1.0)).log10() - 7.0) / 2.0) as f32;
    f[64] = (p.max_av / 300.0) as f32;
    f[65] = (p.enemy_count as f32) / 5.0;
    f[66] = (p.enemy_max_toughness / 600.0) as f32;
    f[67] = (p.enemy_speed / 200.0) as f32;
    f[68] = if p.qpq_mode == 0 { 1.0 } else { 0.0 };
    f[69] = if p.all_weakness != 0 { 1.0 } else { 0.0 };

    // Semantic Enemy Capability Descriptors (70..89; preset flags + generalizable boss mechanics)
    let is_4032050 = p.enemy_preset == 1;
    f[TEAM_FEAT_IDX_IS_DUMMY] = if p.enemy_preset == 0 { 1.0 } else { 0.0 };
    f[TEAM_FEAT_IDX_IS_4032050] = if is_4032050 { 1.0 } else { 0.0 };
    f[72] = if is_4032050 { 1.0 } else { 0.0 };           // enemy_attacks_team
    f[73] = if is_4032050 { 10.0 / 25.0 } else { 0.0 };   // enemy_hit_energy / 25
    f[74] = if is_4032050 { 1.0 } else { 0.0 };           // enemy_aoe_ratio (0/0.25/0.75/1.0)
    f[75] = if is_4032050 { 1.0 } else { 0.0 };           // enemy_has_erosion_huanxin
    f[76] = (p.enemy_base_atk / 1000.0) as f32;           // survival / HP pressure scale
    f[77] = if p.enemy_is_elite != 0 { 1.0 } else { 0.0 };
    f[78] = p.enemy_non_weak_res as f32;
    for bit in 0..7usize {
        f[79 + bit] = if p.all_weakness != 0 || (p.enemy_weak_mask & (1 << bit)) != 0 {
            1.0
        } else {
            0.0
        };
    }
    f[86] = (p.enemy_level as f32) / 100.0;
    f[87] = 1.0 / 3.0; // wave_count / 3 (reserved for multi-wave)
    f[88] = 1.0 / 3.0; // phase_count / 3 (reserved for multi-phase)
    // f[89..96]: 7 zero-padded reserved slots for future boss traits (shield/counter/energy-drain/etc.)
    f
}

pub fn extract_state_features(
    p: &GpuTeamParams,
    s: &GpuSimState,
    auto_scale: f64,
) -> ([f32; STATE_FEAT_DIM], [u8; NN_NUM_OPS]) {
    let mask = legal_mask_nn(p, s);
    let mut f = [0.0f32; STATE_FEAT_DIM];
    let inv_scale = 1.0 / auto_scale.max(1.0);
    let inv_max_av = 1.0 / p.max_av.max(1.0);

    f[0] = (s.total_av * inv_max_av) as f32;
    f[1] = ((p.max_av - s.total_av).max(0.0) * inv_max_av) as f32;
    f[2] = (s.total_damage * inv_scale) as f32;
    for i in 0..4 {
        f[3 + i] = (s.char_damage[i] * inv_scale) as f32;
    }
    for i in 0..7 {
        let av_clamped = s.unit_av[i].clamp(0.0, 200.0);
        f[7 + i] = (av_clamped / 100.0) as f32;
        f[14 + i] = (s.unit_spd[i] / 400.0) as f32;
        f[21 + i] = if s.unit_present[i] == 1 {
            1.0
        } else if s.unit_present[i] == 2 {
            0.5
        } else {
            0.0
        };
    }
    for i in 0..4 {
        let me = p.max_energy[i].max(1.0);
        f[28 + i] = (s.energy[i] / me) as f32;
        f[32 + i] = if s.energy[i] + 1e-6 >= p.max_energy[i] { 1.0 } else { 0.0 };
        f[36 + i] = s.pending_self_adv[i] as f32;
    }
    f[40] = (s.sp as f32) / 5.0;
    f[41] = if s.sp > 0 { 1.0 } else { 0.0 };
    f[42] = (s.enemy_toughness[0] / p.enemy_max_toughness.max(1.0)) as f32;
    f[43] = if s.enemy_broken[0] != 0 { 1.0 } else { 0.0 };
    let broken_cnt = s.enemy_broken[0]
        + s.enemy_broken[1]
        + s.enemy_broken[2]
        + s.enemy_broken[3]
        + s.enemy_broken[4];
    f[44] = (broken_cnt as f32) / (p.enemy_count.max(1) as f32);

    // One-hot pending_actor: 0..3 or none(-1 -> slot 49)
    if s.pending_actor >= 0 && s.pending_actor < 4 {
        f[45 + s.pending_actor as usize] = 1.0;
    } else {
        f[49] = 1.0;
    }
    // One-hot active_turn_owner: 0..4
    if s.active_turn_owner >= 0 && s.active_turn_owner < 5 {
        f[50 + s.active_turn_owner as usize] = 1.0;
    }
    // One-hot pending_turn_end_owner: 0..3
    if s.pending_turn_end_owner >= 0 && s.pending_turn_end_owner < 4 {
        f[55 + s.pending_turn_end_owner as usize] = 1.0;
    }
    f[59] = if s.turn_action_done != 0 { 1.0 } else { 0.0 };
    f[60] = if s.is_extra_turn != 0 { 1.0 } else { 0.0 };
    f[61] = if s.in_normal_turn_action != 0 { 1.0 } else { 0.0 };
    f[62] = (s.extra_len as f32) / 4.0;
    f[63] = (s.ult_chain_depth as f32) / 4.0;

    // Ellen state
    f[64] = (s.ellen_charge as f32) / 6.0;
    f[65] = if s.ellen_charge >= 3 { 1.0 } else { 0.0 };
    f[66] = (s.ellen_a4_pulls as f32) / 2.0;
    f[67] = (s.ellen_e6_stacks as f32) / 2.0;
    f[68] = if s.ellen_e2_cdmg != 0 { 1.0 } else { 0.0 };

    // Astra state
    f[69] = (s.astra_sk2_turns as f32) / 3.0;
    f[70] = (s.astra_ult_turns as f32) / 4.0;
    f[71] = (s.astra_note_turns as f32) / 3.0;
    f[72] = (s.astra_note_stacks as f32) / 10.0;
    f[73] = ((s.astra_ult_count.min(8)) as f32) / 8.0;

    // RobinS state
    f[74] = if s.rb_servant_alive != 0 { 1.0 } else { 0.0 };
    f[75] = if s.rb_in_fever != 0 { 1.0 } else { 0.0 };
    f[76] = if s.rb_entered_fever_once != 0 { 1.0 } else { 0.0 };
    f[77] = (s.hyper_value / p.rb_max_hyper.max(1.0)) as f32;
    f[78] = (s.e1_recorded_damage * inv_scale) as f32;
    f[79] = if s.rb_guest_target == 0 { 1.0 } else { 0.0 };
    f[80] = if s.rb_guest_target == 1 { 1.0 } else { 0.0 };
    f[81] = (s.rb_guest_turns as f32) / 2.0;
    f[82] = (s.rb_rhythm_stacks as f32) / 3.0;
    f[83] = if s.rb_a4_used_this_turn != 0 { 1.0 } else { 0.0 };

    // Huohuo + Chord + LC/Relic buff timers
    f[84] = (s.hh_dp_turns as f32) / 2.0;
    for i in 0..4 {
        f[85 + i] = (s.hh_ult_turns[i] as f32) / 2.0;
    }
    f[89] = (s.hh_e6_turns[0] as f32) / 2.0;
    f[90] = (s.chord_turns[0] as f32) / 2.0;
    f[91] = (s.chord_atk[0] / 3000.0) as f32;
    f[92] = s.chord_cdmg[0] as f32;
    f[93] = (s.lc23066_wave_turns as f32) / 3.0;
    f[94] = (s.lc23066_hunt_turns as f32) / 3.0;
    f[95] = (s.lc23067_echo_turns as f32) / 3.0;
    f[96] = (s.lc23063_new_voice_turns as f32) / 2.0;
    f[97] = (s.lc24000_stacks as f32) / 4.0;
    f[98] = (s.lc24005_dmg_turns[0] as f32) / 3.0;
    f[99] = (s.r134_atk_turns[0] as f32) / 2.0;
    f[100] = (s.r125_rain_turns as f32) / 2.0;
    f[101] = if s.r127_active != 0 { 1.0 } else { 0.0 };
    f[102] = (s.r114_spd_turns[0] as f32) / 2.0;
    f[103] = (s.r121_cd_stacks[0] as f32) / 2.0;

    // ── HSRNN002 Dynamic Enemy, Survival, Erosion/Huanxin, LC24000 & Preemption State (104..149) ──
    let ec = (p.enemy_count.max(1) as usize).min(5);
    let max_t = p.enemy_max_toughness.max(1.0);
    f[104] = if s.enemy_present[0] != 0 {
        (s.enemy_av[0].clamp(0.0, 200.0) / 100.0) as f32
    } else {
        2.0
    };
    f[105] = (s.enemy_spd[0] / 300.0) as f32;
    f[106] = if s.enemy_present[0] != 0 { 1.0 } else { 0.0 };
    let mut min_en_av = 200.0f64;
    let mut sum_tough_ratio = 0.0f64;
    let mut alive_en = 0u32;
    let mut ctrl_en = 0u32;
    for e in 0..ec {
        if s.enemy_present[e] != 0 {
            alive_en += 1;
            if s.enemy_av[e] < min_en_av {
                min_en_av = s.enemy_av[e];
            }
        }
        sum_tough_ratio += (s.enemy_toughness[e] / max_t).clamp(0.0, 1.0);
        if s.enemy_frozen_by[e] >= 0 || s.enemy_entangle_by[e] >= 0 {
            ctrl_en += 1;
        }
    }
    f[107] = (min_en_av.clamp(0.0, 200.0) / 100.0) as f32;
    f[108] = (sum_tough_ratio / (ec as f64)) as f32;
    f[109] = (alive_en as f32) / (ec as f32);
    f[110] = if s.enemy_frozen_by[0] >= 0 { 1.0 } else { 0.0 };
    f[111] = if s.enemy_entangle_by[0] >= 0 { 1.0 } else { 0.0 };
    f[112] = (s.enemy_entangle_stacks[0].min(5) as f32) / 5.0;
    f[113] = (s.enemy_atk_down_turns[0].min(2) as f32) / 2.0;
    let mut wind0 = false;
    let mut other_dot0 = false;
    for c in 0..4usize {
        if s.enemy_wind_turns[c] > 0 {
            wind0 = true;
        }
        if s.enemy_bleed_turns[c] > 0 || s.enemy_burn_turns[c] > 0 || s.enemy_shock_turns[c] > 0 {
            other_dot0 = true;
        }
    }
    f[114] = if wind0 { 1.0 } else { 0.0 };
    f[115] = if other_dot0 { 1.0 } else { 0.0 };
    f[116] = if s.enemy_imprison_spd[0] != 0 { 1.0 } else { 0.0 };
    f[117] = (ctrl_en as f32) / (ec as f32);

    // Ally survival, erosion, Huanxin (+50% DMG), and LC 24000 break DMG timer (118..138)
    let mut any_erosion = false;
    let mut min_hp_ratio = 1.0f64;
    for u in 0..5usize {
        let mhp = s.ally_max_hp[u];
        let hp_r = if mhp > 1.0 {
            (s.ally_hp[u] / mhp).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let er_r = if mhp > 1.0 {
            (s.ally_erosion[u] / mhp).clamp(0.0, 1.0)
        } else {
            0.0
        };
        f[118 + u] = hp_r as f32;
        f[123 + u] = er_r as f32;
        f[128 + u] = if s.ally_huanxin[u] != 0 { 1.0 } else { 0.0 };
        if s.ally_erosion[u] > 1e-6 {
            any_erosion = true;
        }
        if (u < 4 || s.rb_servant_alive != 0) && mhp > 1.0 && hp_r < min_hp_ratio {
            min_hp_ratio = hp_r;
        }
    }
    f[133] = if any_erosion { 1.0 } else { 0.0 };
    f[134] = min_hp_ratio as f32;
    f[135] = if min_hp_ratio < 0.5 { 1.0 } else { 0.0 };
    f[136] = (s.lc24000_dmg_turns.min(2) as f32) / 2.0;
    f[137] = if s.lc24000_dmg_skip != 0 { 1.0 } else { 0.0 };

    // Turn preemption & Extra-Turn FIFO head (138..149)
    if s.suspended_normal_actor >= 0 && s.suspended_normal_actor < 4 {
        f[138 + s.suspended_normal_actor as usize] = 1.0;
    } else {
        f[142] = 1.0;
    }
    if s.extra_len > 0 && s.extra_queue[0] < 4 {
        f[143 + s.extra_queue[0] as usize] = 1.0;
    } else {
        f[147] = 1.0;
    }
    f[148] = if s.cur_attack_huanxin_used != 0 { 1.0 } else { 0.0 };
    // f[149..168]: 19 zero-padded reserved slots for future boss HP/wave/phase/shield/stack dynamics

    for op in 0..NN_NUM_OPS {
        f[LEGAL_MASK_OFFSET + op] = if mask[op] != 0 { 1.0 } else { 0.0 };
    }
    (f, mask)
}

// ── CPU Reference FiLM-ResMLP Model & `.hsrnn` Serialization ──

#[derive(Debug, Clone)]
pub struct NnModel {
    pub team_weights: Vec<f32>,
    pub state_weights: Vec<f32>,
}

#[inline]
fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

fn linear(x: &[f32], w: &[f32], b: &[f32], out: &mut [f32]) {
    let in_dim = x.len();
    let out_dim = out.len();
    debug_assert_eq!(w.len(), out_dim * in_dim);
    debug_assert_eq!(b.len(), out_dim);
    for o in 0..out_dim {
        let row = &w[o * in_dim..(o + 1) * in_dim];
        let mut acc = b[o];
        for i in 0..in_dim {
            acc += row[i] * x[i];
        }
        out[o] = acc;
    }
}

fn layernorm_inplace(x: &mut [f32], g: &[f32], b: &[f32]) {
    let n = x.len() as f32;
    let mut mean = 0.0f32;
    for &v in x.iter() {
        mean += v;
    }
    mean /= n;
    let mut var = 0.0f32;
    for &v in x.iter() {
        let d = v - mean;
        var += d * d;
    }
    let inv_std = 1.0 / (var / n + NN_LN_EPS).sqrt();
    for i in 0..x.len() {
        x[i] = (x[i] - mean) * inv_std * g[i] + b[i];
    }
}

impl NnModel {
    /// Deterministic pseudo-random initialization (for parity unit tests before training).
    pub fn new_random(seed: u64) -> Self {
        let mut s = seed ^ 0x9E3779B97F4A7C15;
        let mut next_f = || -> f32 {
            s ^= s >> 12;
            s ^= s << 25;
            s ^= s >> 27;
            let u = s.wrapping_mul(0x2545F4914F6CDD1D);
            ((u >> 40) as f32 / ((1u64 << 24) as f32) - 0.5) * 0.16
        };
        let mut tw = vec![0.0f32; TEAM_WEIGHTS_LEN];
        for v in &mut tw {
            *v = next_f();
        }
        // Set LayerNorm gammas near 1.0
        for i in 0..NN_TEAM_H1 {
            tw[T_OFF_LN1_G + i] = 1.0;
        }
        for i in 0..NN_TEAM_H2 {
            tw[T_OFF_LN2_G + i] = 1.0;
        }

        let mut sw = vec![0.0f32; STATE_WEIGHTS_LEN];
        for v in &mut sw {
            *v = next_f();
        }
        for i in 0..NN_HIDDEN {
            sw[S_OFF_LN1_G + i] = 1.0;
        }
        for blk in 0..NN_BLOCKS {
            let base = S_OFF_BLOCKS + blk * BLK_STRIDE;
            for i in 0..NN_HIDDEN {
                sw[base + BLK_LN1_G + i] = 1.0;
            }
        }
        sw[S_OFF_VAL_FC2_B + 1] = 0.0;
        sw[S_OFF_VAL_FC2_B + 2] = 0.0;
        sw[S_OFF_VAL_FC2_B + 3] = 0.0;
        Self {
            team_weights: tw,
            state_weights: sw,
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if self.team_weights.len() != TEAM_WEIGHTS_LEN {
            return Err(format!(
                "Invalid team_weights len {} != {}",
                self.team_weights.len(),
                TEAM_WEIGHTS_LEN
            ));
        }
        if self.state_weights.len() != STATE_WEIGHTS_LEN {
            return Err(format!(
                "Invalid state_weights len {} != {}",
                self.state_weights.len(),
                STATE_WEIGHTS_LEN
            ));
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let file = File::create(path).map_err(|e| format!("create {:?}: {}", path, e))?;
        let mut w = BufWriter::new(file);
        w.write_all(&NN_MAGIC).map_err(|e| e.to_string())?;
        let header: [u32; 8] = [
            NN_FORMAT_VERSION,
            TEAM_FEAT_DIM as u32,
            STATE_FEAT_DIM as u32,
            NN_HIDDEN as u32,
            NN_BLOCKS as u32,
            NN_NUM_OPS as u32,
            TEAM_WEIGHTS_LEN as u32,
            STATE_WEIGHTS_LEN as u32,
        ];
        for v in header {
            w.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
        }
        for &v in &self.team_weights {
            w.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
        }
        for &v in &self.state_weights {
            w.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
        }
        w.flush().map_err(|e| e.to_string())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("open {:?}: {}", path, e))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() < 40 {
            return Err(format!("HSRNN file {:?} too short ({} bytes)", path, bytes.len()));
        }
        if &bytes[0..8] != &NN_MAGIC {
            return Err(format!("HSRNN bad magic in {:?}", path));
        }
        let read_u32 = |off: usize| -> u32 {
            u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
        };
        let ver = read_u32(8);
        let t_dim = read_u32(12) as usize;
        let s_dim = read_u32(16) as usize;
        let h_dim = read_u32(20) as usize;
        let blks = read_u32(24) as usize;
        let ops = read_u32(28) as usize;
        let tw_len = read_u32(32) as usize;
        let sw_len = read_u32(36) as usize;
        if ver != NN_FORMAT_VERSION
            || t_dim != TEAM_FEAT_DIM
            || s_dim != STATE_FEAT_DIM
            || h_dim != NN_HIDDEN
            || blks != NN_BLOCKS
            || ops != NN_NUM_OPS
            || tw_len != TEAM_WEIGHTS_LEN
            || sw_len != STATE_WEIGHTS_LEN
        {
            return Err(format!(
                "HSRNN header mismatch in {:?}: ver={} dims=({},{},{},{},{}) lens=({},{})",
                path, ver, t_dim, s_dim, h_dim, blks, ops, tw_len, sw_len
            ));
        }
        let expected_bytes = 40 + (tw_len + sw_len) * 4;
        if bytes.len() != expected_bytes {
            return Err(format!(
                "HSRNN size mismatch in {:?}: got {} bytes, expected {}",
                path,
                bytes.len(),
                expected_bytes
            ));
        }
        let mut off = 40usize;
        let mut read_vec = |n: usize| -> Vec<f32> {
            let mut v = Vec::with_capacity(n);
            for _ in 0..n {
                v.push(f32::from_le_bytes([
                    bytes[off],
                    bytes[off + 1],
                    bytes[off + 2],
                    bytes[off + 3],
                ]));
                off += 4;
            }
            v
        };
        let team_weights = read_vec(tw_len);
        let state_weights = read_vec(sw_len);
        Ok(Self {
            team_weights,
            state_weights,
        })
    }

    /// Run `TeamEncoder` once per battle to produce `[bias0(256), gamma0(256), beta0(256), gamma1, beta1, gamma2, beta2]`.
    pub fn encode_team(&self, team_feats: &[f32; TEAM_FEAT_DIM]) -> [f32; NN_FILM_DIM] {
        let tw = &self.team_weights;
        let mut h1 = [0.0f32; NN_TEAM_H1];
        linear(
            team_feats,
            &tw[T_OFF_FC1_W..T_OFF_FC1_B],
            &tw[T_OFF_FC1_B..T_OFF_LN1_G],
            &mut h1,
        );
        layernorm_inplace(
            &mut h1,
            &tw[T_OFF_LN1_G..T_OFF_LN1_B],
            &tw[T_OFF_LN1_B..T_OFF_FC2_W],
        );
        for v in &mut h1 {
            *v = silu(*v);
        }

        let mut h2 = [0.0f32; NN_TEAM_H2];
        linear(
            &h1,
            &tw[T_OFF_FC2_W..T_OFF_FC2_B],
            &tw[T_OFF_FC2_B..T_OFF_LN2_G],
            &mut h2,
        );
        layernorm_inplace(
            &mut h2,
            &tw[T_OFF_LN2_G..T_OFF_LN2_B],
            &tw[T_OFF_LN2_B..T_OFF_OUT_W],
        );
        for v in &mut h2 {
            *v = silu(*v);
        }

        let mut film = [0.0f32; NN_FILM_DIM];
        linear(
            &h2,
            &tw[T_OFF_OUT_W..T_OFF_OUT_B],
            &tw[T_OFF_OUT_B..TEAM_WEIGHTS_LEN],
            &mut film,
        );
        film
    }

    /// CPU reference forward pass for one state. Returns `(value, logits, masked_probs)`.
    pub fn forward_state(
        &self,
        film: &[f32; NN_FILM_DIM],
        state_feats: &[f32; STATE_FEAT_DIM],
        legal_mask: &[u8; NN_NUM_OPS],
    ) -> (f32, [f32; NN_NUM_OPS], [f32; NN_NUM_OPS]) {
        let sw = &self.state_weights;
        let mut x = [0.0f32; NN_HIDDEN];
        linear(
            state_feats,
            &sw[S_OFF_FC1_W..S_OFF_FC1_B],
            &sw[S_OFF_FC1_B..S_OFF_LN1_G],
            &mut x,
        );
        for i in 0..NN_HIDDEN {
            x[i] += film[i]; // bias0
        }
        layernorm_inplace(
            &mut x,
            &sw[S_OFF_LN1_G..S_OFF_LN1_B],
            &sw[S_OFF_LN1_B..S_OFF_BLOCKS],
        );
        for v in &mut x {
            *v = silu(*v);
        }

        let mut h = [0.0f32; NN_HIDDEN];
        let mut out = [0.0f32; NN_HIDDEN];
        for blk in 0..NN_BLOCKS {
            let base = S_OFF_BLOCKS + blk * BLK_STRIDE;
            linear(
                &x,
                &sw[base + BLK_FC1_W..base + BLK_FC1_B],
                &sw[base + BLK_FC1_B..base + BLK_LN1_G],
                &mut h,
            );
            layernorm_inplace(
                &mut h,
                &sw[base + BLK_LN1_G..base + BLK_LN1_B],
                &sw[base + BLK_LN1_B..base + BLK_FC2_W],
            );
            let g_off = (1 + 2 * blk) * NN_HIDDEN;
            let b_off = (2 + 2 * blk) * NN_HIDDEN;
            for i in 0..NN_HIDDEN {
                h[i] = silu(h[i] * (1.0 + film[g_off + i]) + film[b_off + i]);
            }
            linear(
                &h,
                &sw[base + BLK_FC2_W..base + BLK_FC2_B],
                &sw[base + BLK_FC2_B..base + BLK_STRIDE],
                &mut out,
            );
            for i in 0..NN_HIDDEN {
                x[i] += out[i];
            }
        }

        // Value head: 256 -> 128 -> 1
        let mut vh = [0.0f32; NN_HEAD_HIDDEN];
        linear(
            &x,
            &sw[S_OFF_VAL_FC1_W..S_OFF_VAL_FC1_B],
            &sw[S_OFF_VAL_FC1_B..S_OFF_VAL_FC2_W],
            &mut vh,
        );
        for v in &mut vh {
            *v = silu(*v);
        }
        let mut val = sw[S_OFF_VAL_FC2_B];
        for i in 0..NN_HEAD_HIDDEN {
            val += sw[S_OFF_VAL_FC2_W + i] * vh[i];
        }

        // Policy head: 256 -> 128 -> 8
        let mut ph = [0.0f32; NN_HEAD_HIDDEN];
        linear(
            &x,
            &sw[S_OFF_POL_FC1_W..S_OFF_POL_FC1_B],
            &sw[S_OFF_POL_FC1_B..S_OFF_POL_FC2_W],
            &mut ph,
        );
        for v in &mut ph {
            *v = silu(*v);
        }
        let mut logits = [0.0f32; NN_NUM_OPS];
        linear(
            &ph,
            &sw[S_OFF_POL_FC2_W..S_OFF_POL_FC2_B],
            &sw[S_OFF_POL_FC2_B..S_OFF_VAL_FC2_B],
            &mut logits,
        );

        let mut probs = [0.0f32; NN_NUM_OPS];
        let mut max_l = f32::NEG_INFINITY;
        let mut legal_cnt = 0u32;
        for op in 0..NN_NUM_OPS {
            if legal_mask[op] != 0 {
                legal_cnt += 1;
                if logits[op] > max_l {
                    max_l = logits[op];
                }
            }
        }
        if legal_cnt > 0 {
            let mut sum_e = 0.0f32;
            for op in 0..NN_NUM_OPS {
                if legal_mask[op] != 0 {
                    let e = (logits[op] - max_l).exp();
                    probs[op] = e;
                    sum_e += e;
                }
            }
            let inv_s = 1.0 / sum_e.max(1e-12);
            for op in 0..NN_NUM_OPS {
                probs[op] *= inv_s;
            }
        }
        (val, logits, probs)
    }
}

// ── Binary Training Dataset Shard (`HSRDS001`) ──

pub const SRC_SAVED_ROTATION: u32 = 0;
pub const SRC_AUTO_SEED: u32 = 1;
pub const SRC_BEAM_TOP: u32 = 2;
pub const SRC_ROLLOUT_ELITE: u32 = 3;
pub const SRC_ROLLOUT_EXPLORE: u32 = 4;

/// Fixed 736-byte binary sample record for zero-copy `numpy.memmap` loading in Python.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SampleRecord {
    pub state: [f32; STATE_FEAT_DIM], // 704 bytes (includes legal_mask at 168..176)
    pub config_idx: u32,
    pub action: u32,
    pub cur_norm_dmg: f32,
    pub final_norm_dmg: f32,
    pub rem_norm_dmg: f32,
    pub best_config_norm_dmg: f32,
    pub sample_weight: f32,
    pub source_kind: u32,
}

pub fn write_dataset_shard(
    path: &Path,
    team_feats: &[[f32; TEAM_FEAT_DIM]],
    samples: &[SampleRecord],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let file = File::create(path).map_err(|e| format!("create {:?}: {}", path, e))?;
    let mut w = BufWriter::with_capacity(1 << 20, file);
    w.write_all(&DS_MAGIC).map_err(|e| e.to_string())?;
    let header: [u32; 6] = [
        NN_FORMAT_VERSION,
        team_feats.len() as u32,
        samples.len() as u32,
        TEAM_FEAT_DIM as u32,
        STATE_FEAT_DIM as u32,
        std::mem::size_of::<SampleRecord>() as u32,
    ];
    for v in header {
        w.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    // Team feature table: num_configs * 64 * f32
    let team_bytes = unsafe {
        std::slice::from_raw_parts(
            team_feats.as_ptr() as *const u8,
            team_feats.len() * std::mem::size_of::<[f32; TEAM_FEAT_DIM]>(),
        )
    };
    w.write_all(team_bytes).map_err(|e| e.to_string())?;
    // Sample table: num_samples * 480 bytes
    let sample_bytes = unsafe {
        std::slice::from_raw_parts(
            samples.as_ptr() as *const u8,
            samples.len() * std::mem::size_of::<SampleRecord>(),
        )
    };
    w.write_all(sample_bytes).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

/// Replay `ops` once on authoritative CPU `BattleSim`, appending exact `(state, action, remaining_norm_dmg)` records.
/// Returns `Ok(final_cpu_damage)` when the battle completed cleanly.
pub fn extract_samples_from_ops(
    gd: &Arc<GameData>,
    fsr: &FreesrRoot,
    cfg: &SimConfig,
    params: &GpuTeamParams,
    auto_scale: f64,
    config_idx: u32,
    ops: &[CombatOp],
    best_config_dmg: f64,
    source_kind: u32,
    sample_weight: f32,
    out_samples: &mut Vec<SampleRecord>,
) -> Result<f64, String> {
    let mut sim = BattleSim::new_shared(Arc::clone(gd), fsr, cfg.clone())?;
    let start_len = out_samples.len();
    let inv_scale = 1.0 / auto_scale.max(1.0);

    for op in ops {
        if sim.finished {
            break;
        }
        let gpu_s = pack_sim_state(&sim);
        let (state_feats, mask) = extract_state_features(params, &gpu_s, auto_scale);
        let act_u8 = combat_op_to_gpu_op(op);
        if (act_u8 as usize) < NN_NUM_OPS && mask[act_u8 as usize] != 0 {
            out_samples.push(SampleRecord {
                state: state_feats,
                config_idx,
                action: act_u8 as u32,
                cur_norm_dmg: (gpu_s.total_damage * inv_scale) as f32,
                final_norm_dmg: 0.0,
                rem_norm_dmg: 0.0,
                best_config_norm_dmg: 0.0,
                sample_weight,
                source_kind,
            });
        }
        match op {
            CombatOp::NextTurn => {
                let _ = sim.advance_to_next_player_turn();
            }
            CombatOp::StepEvent => {
                let _ = sim.step_to_next_event();
            }
            CombatOp::Ult(cid, target) => {
                if sim.execute_ultimate(cid, target.as_deref()).is_err() {
                    out_samples.truncate(start_len);
                    return Err("invalid ult op during extraction".to_string());
                }
            }
            CombatOp::Act(choice) => {
                if sim.execute_player_action(*choice).is_err() {
                    out_samples.truncate(start_len);
                    return Err("invalid act op during extraction".to_string());
                }
            }
        }
    }
    while !sim.finished {
        if sim.advance_to_next_player_turn().is_some() {
            if sim.execute_player_action(ActionChoice::Basic).is_err() {
                break;
            }
        }
    }
    sim.finish_pending_turn_end();
    let final_dmg = sim.total_damage;
    if final_dmg <= 0.0 {
        out_samples.truncate(start_len);
        return Err("zero damage trajectory".to_string());
    }
    let final_norm = (final_dmg * inv_scale) as f32;
    let best_norm = (best_config_dmg.max(final_dmg) * inv_scale) as f32;
    for rec in &mut out_samples[start_len..] {
        rec.final_norm_dmg = final_norm;
        rec.rem_norm_dmg = (final_norm - rec.cur_norm_dmg).max(0.0);
        rec.best_config_norm_dmg = best_norm;
    }
    Ok(final_dmg)
}

/// Record exact `Vec<CombatOp>` produced by Auto AI under `cfg`.
pub fn record_auto_ops(
    gd: &Arc<GameData>,
    fsr: &FreesrRoot,
    cfg: &SimConfig,
) -> Result<(f64, Vec<CombatOp>), String> {
    let mut sim = BattleSim::new_shared(Arc::clone(gd), fsr, cfg.clone())?;
    let mut ops = Vec::with_capacity(140);
    let mut guard = 0usize;
    while !sim.finished && guard < 400 {
        guard += 1;
        while let Some((cid, tgt)) = sim.ai_pick_ult() {
            if sim.execute_ultimate(&cid, tgt.as_deref()).is_ok() {
                ops.push(CombatOp::Ult(cid, tgt));
            } else {
                break;
            }
            if sim.finished {
                break;
            }
        }
        if sim.finished {
            break;
        }
        if let Some((cid, _)) = sim.pending_actor.clone() {
            let choice = sim.ai_pick_action(&cid);
            if sim.execute_player_action(choice).is_ok() {
                ops.push(CombatOp::Act(choice));
            } else {
                break;
            }
        } else {
            let _ = sim.step_to_next_event();
            ops.push(CombatOp::StepEvent);
        }
    }
    sim.finish_pending_turn_end();
    Ok((sim.total_damage, ops))
}
