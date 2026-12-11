//! Native NVIDIA GPU (OpenCL 3.0 via Windows `OpenCL.dll`) battle simulation &
//! massive-width rotation Beam Search engine.
//!
//! - Zero external crate dependencies: dynamically loads `OpenCL.dll` via `kernel32.dll`.
//! - Uses full IEEE-754 `double` precision inside the GPU kernel for exact parity with Rust `BattleSim`.
//! - Every GPU-discovered best rotation is replayed and verified bit-for-bit on the authoritative CPU `BattleSim`.

use crate::av::UnitKind;
use crate::data::{FreesrRoot, GameData};
use crate::optimizer::{replay_ops, CombatOp};
use crate::sim::{
    BattleSim, ID_ASTRA, ID_ELLEN, ID_HUOHUO, ID_ROBINS, ID_ROBINS_COUNTDOWN, ID_ROBINS_SERVANT,
    ID_SHARKBOO,
};
use crate::types::{ActionChoice, CritMode, Element, QpqMode, SimConfig};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::{Arc, OnceLock};

// ── Minimal Windows FFI for dynamic OpenCL.dll loading (zero crates!) ──

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const c_char) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
}

type ClPlatformId = *mut c_void;
type ClDeviceId = *mut c_void;
type ClContext = *mut c_void;
type ClCommandQueue = *mut c_void;
type ClProgram = *mut c_void;
type ClKernel = *mut c_void;
type ClMem = *mut c_void;
type ClInt = i32;
type ClUint = u32;
type ClUlong = u64;

const CL_DEVICE_TYPE_GPU: ClUlong = 1 << 2;
const CL_DEVICE_TYPE_ALL: ClUlong = 0xFFFF_FFFF;
const CL_PLATFORM_NAME: ClUint = 0x0902;
const CL_PLATFORM_VERSION: ClUint = 0x0901;
const CL_DEVICE_NAME: ClUint = 0x102B;
const CL_DEVICE_MAX_COMPUTE_UNITS: ClUint = 0x1002;
const CL_DEVICE_GLOBAL_MEM_SIZE: ClUint = 0x101F;
const CL_PROGRAM_BINARY_SIZES: ClUint = 0x1165;
const CL_PROGRAM_BINARIES: ClUint = 0x1166;
const CL_PROGRAM_BUILD_LOG: ClUint = 0x1183;

const CL_MEM_READ_WRITE: ClUlong = 1 << 0;
const CL_MEM_WRITE_ONLY: ClUlong = 1 << 1;
const CL_MEM_READ_ONLY: ClUlong = 1 << 2;
const CL_MEM_COPY_HOST_PTR: ClUlong = 1 << 5;

#[allow(non_snake_case)]
struct ClApi {
    clGetPlatformIDs: unsafe extern "system" fn(ClUint, *mut ClPlatformId, *mut ClUint) -> ClInt,
    clGetPlatformInfo:
        unsafe extern "system" fn(ClPlatformId, ClUint, usize, *mut c_void, *mut usize) -> ClInt,
    clGetDeviceIDs:
        unsafe extern "system" fn(ClPlatformId, ClUlong, ClUint, *mut ClDeviceId, *mut ClUint) -> ClInt,
    clGetDeviceInfo:
        unsafe extern "system" fn(ClDeviceId, ClUint, usize, *mut c_void, *mut usize) -> ClInt,
    clCreateContext: unsafe extern "system" fn(
        *const isize,
        ClUint,
        *const ClDeviceId,
        *const c_void,
        *mut c_void,
        *mut ClInt,
    ) -> ClContext,
    clCreateCommandQueueWithProperties:
        unsafe extern "system" fn(ClContext, ClDeviceId, *const ClUlong, *mut ClInt) -> ClCommandQueue,
    clCreateProgramWithSource: unsafe extern "system" fn(
        ClContext,
        ClUint,
        *const *const c_char,
        *const usize,
        *mut ClInt,
    ) -> ClProgram,
    clCreateProgramWithBinary: unsafe extern "system" fn(
        ClContext,
        ClUint,
        *const ClDeviceId,
        *const usize,
        *const *const u8,
        *mut ClInt,
        *mut ClInt,
    ) -> ClProgram,
    clGetProgramInfo: unsafe extern "system" fn(
        ClProgram,
        ClUint,
        usize,
        *mut c_void,
        *mut usize,
    ) -> ClInt,
    clReleaseProgram: unsafe extern "system" fn(ClProgram) -> ClInt,
    clBuildProgram: unsafe extern "system" fn(
        ClProgram,
        ClUint,
        *const ClDeviceId,
        *const c_char,
        *const c_void,
        *mut c_void,
    ) -> ClInt,
    clGetProgramBuildInfo: unsafe extern "system" fn(
        ClProgram,
        ClDeviceId,
        ClUint,
        usize,
        *mut c_void,
        *mut usize,
    ) -> ClInt,
    clCreateKernel: unsafe extern "system" fn(ClProgram, *const c_char, *mut ClInt) -> ClKernel,
    clCreateBuffer:
        unsafe extern "system" fn(ClContext, ClUlong, usize, *mut c_void, *mut ClInt) -> ClMem,
    clReleaseMemObject: unsafe extern "system" fn(ClMem) -> ClInt,
    clSetKernelArg: unsafe extern "system" fn(ClKernel, ClUint, usize, *const c_void) -> ClInt,
    clEnqueueNDRangeKernel: unsafe extern "system" fn(
        ClCommandQueue,
        ClKernel,
        ClUint,
        *const usize,
        *const usize,
        *const usize,
        ClUint,
        *const c_void,
        *mut c_void,
    ) -> ClInt,
    clEnqueueReadBuffer: unsafe extern "system" fn(
        ClCommandQueue,
        ClMem,
        ClUint,
        usize,
        usize,
        *mut c_void,
        ClUint,
        *const c_void,
        *mut c_void,
    ) -> ClInt,
    clEnqueueWriteBuffer: unsafe extern "system" fn(
        ClCommandQueue,
        ClMem,
        ClUint,
        usize,
        usize,
        *const c_void,
        ClUint,
        *const c_void,
        *mut c_void,
    ) -> ClInt,
    clFinish: unsafe extern "system" fn(ClCommandQueue) -> ClInt,
}

unsafe fn load_sym<T>(dll: *mut c_void, name: &str) -> Result<T, String> {
    let c = CString::new(name).unwrap();
    let ptr = GetProcAddress(dll, c.as_ptr());
    if ptr.is_null() {
        return Err(format!("OpenCL.dll 缺少符号 {}", name));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

impl ClApi {
    fn load() -> Result<Self, String> {
        unsafe {
            let cname = CString::new("OpenCL.dll").unwrap();
            let dll = LoadLibraryA(cname.as_ptr());
            if dll.is_null() {
                return Err("无法加载 OpenCL.dll（未安装 GPU 驱动或系统缺少 OpenCL 运行时）".to_string());
            }
            Ok(Self {
                clGetPlatformIDs: load_sym(dll, "clGetPlatformIDs")?,
                clGetPlatformInfo: load_sym(dll, "clGetPlatformInfo")?,
                clGetDeviceIDs: load_sym(dll, "clGetDeviceIDs")?,
                clGetDeviceInfo: load_sym(dll, "clGetDeviceInfo")?,
                clCreateContext: load_sym(dll, "clCreateContext")?,
                clCreateCommandQueueWithProperties: load_sym(
                    dll,
                    "clCreateCommandQueueWithProperties",
                )?,
                clCreateProgramWithSource: load_sym(dll, "clCreateProgramWithSource")?,
                clCreateProgramWithBinary: load_sym(dll, "clCreateProgramWithBinary")?,
                clGetProgramInfo: load_sym(dll, "clGetProgramInfo")?,
                clReleaseProgram: load_sym(dll, "clReleaseProgram")?,
                clBuildProgram: load_sym(dll, "clBuildProgram")?,
                clGetProgramBuildInfo: load_sym(dll, "clGetProgramBuildInfo")?,
                clCreateKernel: load_sym(dll, "clCreateKernel")?,
                clCreateBuffer: load_sym(dll, "clCreateBuffer")?,
                clReleaseMemObject: load_sym(dll, "clReleaseMemObject")?,
                clSetKernelArg: load_sym(dll, "clSetKernelArg")?,
                clEnqueueNDRangeKernel: load_sym(dll, "clEnqueueNDRangeKernel")?,
                clEnqueueReadBuffer: load_sym(dll, "clEnqueueReadBuffer")?,
                clEnqueueWriteBuffer: load_sym(dll, "clEnqueueWriteBuffer")?,
                clFinish: load_sym(dll, "clFinish")?,
            })
        }
    }
}

#[derive(Debug, Clone)]
pub struct GpuDeviceInfo {
    pub platform_name: String,
    pub platform_version: String,
    pub device_name: String,
    pub compute_units: u32,
    pub vram_mib: u64,
}

pub struct GpuEngine {
    api: ClApi,
    pub info: GpuDeviceInfo,
    ctx: ClContext,
    queue: ClCommandQueue,
    k_check_sizes: ClKernel,
    k_replay_ops: ClKernel,
    k_expand_beam: ClKernel,
    k_gather_states: ClKernel,
    k_rollout_batch: ClKernel,
    k_expand_beam_nn: ClKernel,
    k_nn_eval: ClKernel,
    k_nn_rollout_init: ClKernel,
    k_nn_rollout_step: ClKernel,
}

pub struct GpuNnWeights {
    pub model: crate::nn::NnModel,
    b_state_w: ClMem,
    cl_release: unsafe extern "system" fn(ClMem) -> ClInt,
}

unsafe impl Send for GpuNnWeights {}
unsafe impl Sync for GpuNnWeights {}

impl Drop for GpuNnWeights {
    fn drop(&mut self) {
        if !self.b_state_w.is_null() {
            unsafe {
                (self.cl_release)(self.b_state_w);
            }
            self.b_state_w = std::ptr::null_mut();
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NnSearchConfig {
    /// Blend factor for NN predicted total damage vs heuristic_value (1.0 = pure NN Value).
    pub nn_value_blend: f64,
    /// Small log-policy prior weight scaled by auto_scale (e.g. 0.002).
    pub policy_prior_weight: f64,
}

impl Default for NnSearchConfig {
    fn default() -> Self {
        Self {
            nn_value_blend: 1.0,
            policy_prior_weight: 0.002,
        }
    }
}

/// Canonical deterministic damage scale for a `(freesr, config)` pair (Default Auto AI total damage).
pub fn canonical_auto_scale(
    gd: &Arc<GameData>,
    fsr: &FreesrRoot,
    cfg: &SimConfig,
) -> Result<f64, String> {
    let mut base_cfg = cfg.clone();
    base_cfg.ai_policy = crate::types::AiPolicy::default();
    let mut sim = BattleSim::new_shared(Arc::clone(gd), fsr, base_cfg)?;
    sim.run_auto();
    Ok(sim.total_damage.max(1.0))
}

unsafe impl Send for GpuEngine {}
unsafe impl Sync for GpuEngine {}

static GLOBAL_GPU: OnceLock<Result<GpuEngine, String>> = OnceLock::new();

pub fn global_gpu_engine() -> Result<&'static GpuEngine, String> {
    GLOBAL_GPU
        .get_or_init(GpuEngine::init)
        .as_ref()
        .map_err(|e| e.clone())
}

// ── Shared C-ABI Structs (100% 8-byte aligned, asserted against OpenCL `sizeof`!) ──

/// Static team & combat constants uploaded once to GPU per team configuration.
/// Order: ALL `f64` fields first, then ALL `u32`/`i32` fields (total size multiple of 8).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct GpuTeamParams {
    // ── Per-char base stats (0=Ellen, 1=Astra, 2=RobinS, 3=Huohuo) ──
    pub base_hp: [f64; 4],
    pub base_atk: [f64; 4],
    pub base_def: [f64; 4],
    pub base_spd: [f64; 4],
    pub base_cr: [f64; 4],
    pub base_cd: [f64; 4],
    pub max_energy: [f64; 4],

    // ── Static panel + battle-start permanent stat bonuses (excludes dynamic/timed buffs!) ──
    pub st_hp_pct: [f64; 4],
    pub st_hp_flat: [f64; 4],
    pub st_atk_pct: [f64; 4],
    pub st_atk_flat: [f64; 4],
    pub st_spd_pct: [f64; 4],
    pub st_spd_flat: [f64; 4],
    pub st_cr: [f64; 4],
    pub st_cd: [f64; 4],
    pub st_dmg: [f64; 4],
    pub st_elem_dmg: [f64; 4],
    pub st_basic_dmg: [f64; 4],
    pub st_skill_dmg: [f64; 4],
    pub st_ultra_dmg: [f64; 4],
    pub st_fua_dmg: [f64; 4],
    pub st_be: [f64; 4],
    pub st_err: [f64; 4],
    pub st_res_pen: [f64; 4],
    pub st_def_ig_all: [f64; 4],
    pub st_def_ig_basic: [f64; 4],
    pub st_def_ig_ultra: [f64; 4],

    // ── Servant inherited base + static bonuses ──
    pub serv_base_hp: f64,
    pub serv_base_atk: f64,
    pub serv_base_spd: f64,
    pub serv_st_hp_pct: f64,
    pub serv_st_hp_flat: f64,
    pub serv_st_atk_pct: f64,
    pub serv_st_atk_flat: f64,
    pub serv_st_spd_pct: f64,
    pub serv_st_spd_flat: f64,
    pub serv_st_cr: f64,
    pub serv_st_cd: f64,
    pub serv_st_dmg: f64,
    pub serv_st_elem_dmg: f64,
    pub serv_st_be: f64,
    pub serv_st_res_pen: f64,
    pub serv_st_def_ig_all: f64,

    // ── Ellen exact params ──
    pub ellen_basic_mult: f64,
    pub ellen_skill_main: f64,
    pub ellen_skill_adj: f64,
    pub ellen_skill_vuln: f64,
    pub ellen_eb_main: f64,
    pub ellen_eb_adj: f64,
    pub ellen_eb_bounce: f64,
    pub ellen_ult_aoe: f64,
    pub ellen_ult_mark: f64,
    pub ellen_shark_mult: f64,
    pub ellen_a2_cd: f64,
    pub ellen_a2_dmg: f64,
    pub ellen_a4_pull: f64,
    pub ellen_e1_adv: f64,
    pub ellen_e1_pen: f64,
    pub ellen_e2_cdmg: f64,
    pub ellen_e4_defig: f64,
    pub ellen_e6_pen: f64,

    // ── Astra exact params ──
    pub astra_basic_mult: f64,
    pub astra_eb_mult: f64,
    pub astra_dance_main: f64,
    pub astra_dance_adj: f64,
    pub astra_ult_mult: f64,
    pub astra_ult_vuln: f64,
    pub astra_ult_pursued: f64,
    pub astra_sk2_ratio: f64,
    pub astra_sk2_flat: f64,
    pub astra_note_per: f64,
    pub astra_a6_dmg: f64,
    pub astra_a2_cr: f64,
    pub astra_a2_thresh: f64,
    pub astra_a2_step: f64,
    pub astra_a2_cd_step: f64,
    pub astra_a2_cd_max: f64,
    pub astra_a4_energy: f64,
    pub astra_e1_true_ratio: f64,
    pub astra_e2_cd_per: f64,
    pub astra_e2_cd_max: f64,
    pub astra_e6_res_pen: f64,

    // ── RobinS exact params ──
    pub rb_basic_mult: f64,
    pub rb_ult_adv: f64,
    pub rb_ult_guest_hyper: f64,
    pub rb_ult_sp_pct: f64,
    pub rb_max_hyper: f64,
    pub rb_fever_def_base: f64,
    pub rb_fever_def_per: f64,
    pub rb_fever_dmg_base: f64,
    pub rb_fever_dmg_per: f64,
    pub rb_serv_mult: f64,
    pub rb_serv_vuln1: f64,
    pub rb_serv_vuln2: f64,
    pub rb_serv_vuln3: f64,
    pub rb_cd_spd: f64,
    pub rb_cd_min_cost: f64,
    pub rb_cd_ratio_cost: f64,
    pub rb_a2_hp_base: f64,
    pub rb_a2_hp_hyper: f64,
    pub rb_a2_cd_base: f64,
    pub rb_a2_cd_hyper: f64,
    pub rb_a4_energy: f64,
    pub rb_a6_cr: f64,
    pub rb_e1_base: f64,
    pub rb_e1_hyper: f64,
    pub rb_e1_rec_rate: f64,
    pub rb_e1_clear: f64,
    pub rb_e2_extra_hyper: f64,
    pub rb_e2_res_pen: f64,
    pub rb_e4_hyper: f64,
    pub rb_e4_spd_base: f64,
    pub rb_e4_spd_per: f64,
    pub rb_exit_adv: f64,

    // ── Huohuo exact params ──
    pub hh_basic_mult: f64,
    pub hh_ult_sp_pct: f64,
    pub hh_ult_atk_base: f64,
    pub hh_ult_atk_extra: f64,
    pub hh_ult_sp_thresh: f64,
    pub hh_a6_energy: f64,
    pub hh_e1_spd: f64,
    pub hh_e6_dmg: f64,

    // ── Lightcone & Relic numeric params (4 params per char, 0..15) ──
    pub lc_p: [f64; 16],
    pub relic_134_atk: f64,
    pub relic_110_adv: f64,
    pub relic_114_spd: f64,
    pub relic_125_spd: f64,
    pub relic_125_cd: f64,
    pub relic_127_hp: f64,
    pub relic_127_dmg: f64,
    pub relic_323_spd: f64,
    pub relic_121_cd: f64,
    pub relic_104_cd: f64,
    pub relic_301_atk: f64,
    pub relic_311_d1: f64,
    pub relic_311_d2: f64,
    pub relic_318_cd: f64,
    pub robins_maze_dmg: f64,

    // ── Enemy & Sim config ──
    pub max_av: f64,
    pub enemy_max_toughness: f64,
    pub enemy_non_weak_res: f64,
    pub enemy_speed: f64,
    pub st_def_pct: [f64; 4],
    pub st_def_flat: [f64; 4],
    pub st_out_heal: [f64; 4],
    pub serv_base_def: f64,
    pub serv_st_def_pct: f64,
    pub serv_st_def_flat: f64,
    pub hh_e1_heal: f64,
    pub hh_e4_heal: f64,
    pub hh_sk_main_pct: f64,
    pub hh_sk_main_flat: f64,
    pub hh_sk_adj_pct: f64,
    pub hh_sk_adj_flat: f64,
    pub hh_dp_pct: f64,
    pub hh_dp_flat: f64,
    pub hh_dp_low_thresh: f64,
    pub rb_sk_heal_pct: f64,
    pub lc21055_dmg: f64,
    pub lc21055_thresh: f64,
    pub enemy_base_atk: f64,

    // ── Integer fields (packed to multiple of 8 bytes!) ──
    pub rank: [u32; 4],
    pub level: [u32; 4],
    pub lc_id: [u32; 4],
    /// Bitmask of dynamic/key relic sets per char:
    /// bit0=134, bit1=110, bit2=114, bit3=125, bit4=127, bit5=323, bit6=301, bit7=311, bit8=318, bit9=104, bit10=121, bit11=308, bit12=302, bit13=108
    pub relic_mask: [u32; 4],
    pub ellen_skill_charge: u32,
    pub ellen_e1_turn_charge: u32,
    pub ellen_e2_shark_charge: u32,
    pub ellen_e6_max_stacks: u32,
    pub ellen_e6_charge: u32,
    pub ellen_a4_max_pulls: u32,
    pub astra_sk2_dur: u32,
    pub astra_ult_dur: u32,
    pub astra_note_dur: u32,
    pub astra_note_max: u32,
    pub hh_dp_dur: u32,
    pub hh_ult_dur: u32,
    pub enemy_count: u32,
    pub enemy_level: u32,
    pub all_weakness: u32,
    pub crit_mode: u32,
    pub qpq_mode: u32,      // 0=PriorityList, 1=LowestRatio, 2=SeededRandom
    pub qpq_prio: [u32; 3], // indices in 0..3
    pub enemy_preset: u32,    // 0=Dummy, 1=BlackTideArcher4032050
    pub enemy_is_elite: u32,  // 0=Minion, 1=Elite
    pub enemy_weak_mask: u32, // 7-bit mask: Phys,Fire,Ice,Thunder,Wind,Quantum,Imaginary
    pub has_lc21055: u32,
    pub _pad0: u32,
}

/// Complete mutable combat state on GPU (zero pointers, zero heap, full `double` precision!).
/// Units in ActionQueue: 0=Ellen, 1=Astra, 2=RobinS, 3=Huohuo, 4=Sharkboo, 5=Servant, 6=Countdown.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct GpuSimState {
    // ── All 8-byte fields first ──
    pub total_av: f64,
    pub total_damage: f64,
    pub char_damage: [f64; 4],
    pub unit_av: [f64; 7],
    pub unit_spd: [f64; 7],
    pub pending_self_adv: [f64; 4],
    pub energy: [f64; 4],
    pub enemy_toughness: [f64; 5],
    pub hyper_value: f64,
    pub e1_recorded_damage: f64,
    /// Snapshotted RobinS A2 【偏离和弦】 per target (0..3 avatars, 4=Servant):
    pub chord_atk: [f64; 5],
    pub chord_cdmg: [f64; 5],
    pub astra_sk2_atk_cached: f64,
    pub astra_a2_cd_cached: f64,
    pub astra_cur_basic_dmg: f64,
    pub rng_state: u64,
    pub enemy_av: [f64; 5],
    pub enemy_spd: [f64; 5],
    pub enemy_pending_adv: [f64; 5],
    pub ally_hp: [f64; 5],
    pub ally_max_hp: [f64; 5],
    pub ally_erosion: [f64; 5],

    // ── All 4-byte fields (even count -> multiple of 8 bytes!) ──
    pub unit_present: [u32; 7], // 0=absent, 1=active, 2=paused
    pub enemy_broken: [u32; 5],
    pub enemy_hunt_mark: i32, // -1 or 0..4
    pub sp: i32,
    pub finished: u32,
    pub active_turn_owner: i32,      // -1 or 0..4 (4=Servant)
    pub pending_turn_end_owner: i32, // -1 or 0..3
    pub is_extra_turn: u32,
    pub turn_action_done: u32,
    pub in_normal_turn_action: u32,
    pub pending_actor: i32, // -1 or 0..3
    pub extra_queue: [u32; 4],
    pub extra_len: u32,
    pub ult_chain_depth: u32,

    // Ellen state
    pub ellen_charge: u32,
    pub ellen_a4_pulls: u32,
    pub ellen_e6_stacks: u32,
    pub ellen_e2_cdmg: u32,

    // Astra state
    pub astra_sk2_turns: u32,
    pub astra_ult_turns: u32,
    pub astra_note_turns: u32,
    pub astra_note_stacks: u32,
    pub astra_ult_count: u32,
    pub astra_cur_is_basic: u32,
    pub astra_cur_hit_mask: u32,

    // RobinS state
    pub rb_servant_alive: u32,
    pub rb_member_count: u32,
    pub rb_in_fever: u32,
    pub rb_entered_fever_once: u32,
    pub rb_rhythm_stacks: u32,
    pub rb_a4_used_this_turn: u32,
    pub rb_e2_used_mask: u32,   // bit i = unit i (0..4)
    pub rb_heal_used_mask: u32, // bit i = unit i (0..4)
    pub rb_cur_skill_unit: i32, // -1 or 0..4
    pub rb_guest_target: i32,   // -1 or 0..3
    pub rb_guest_turns: u32,

    // Huohuo state
    pub hh_dp_turns: u32,
    pub hh_ult_turns: [u32; 4],
    pub hh_ult_skip: [u32; 4],
    pub hh_e6_turns: [u32; 4],
    pub hh_e6_skip: [u32; 4],
    pub hh_r125_used: u32,

    // Timed buff counters (TargetTurnEnd / SourceTurnStart)
    pub rb_maze_turns: [u32; 4],
    pub chord_turns: [u32; 5],
    pub chord_skip: [u32; 5],
    pub lc23066_wave_turns: u32,
    pub lc23066_hunt_turns: u32,
    pub lc23066_hunt_skip: u32,
    pub lc23067_echo_turns: u32,
    pub lc24005_dmg_turns: [u32; 5],
    pub lc24005_dmg_skip: [u32; 5],
    pub lc22002_turns: [u32; 4],
    pub lc22002_skip: [u32; 4],
    pub lc22005_stacks: [u32; 4],
    pub lc21036_mode: u32, // 0=none, 1=basic, 2=skill, 3=ultra
    pub lc20019_turns: [u32; 4],
    pub lc20021_used: u32,
    pub lc20022_stacks: u32,
    pub lc_atk_e_used: [u32; 4],
    pub r134_atk_turns: [u32; 4],
    pub r125_rain_turns: u32,
    pub r127_active: u32,
    pub r114_spd_turns: [u32; 5],
    pub r114_spd_skip: [u32; 5],
    pub r104_cd_turns: [u32; 4],
    pub r104_cd_skip: [u32; 4],
    pub r121_cd_turns: [u32; 4],
    pub r121_cd_stacks: [u32; 4],
    pub r121_cd_skip: [u32; 4],
    pub lc23063_new_voice_turns: u32,
    pub lc24000_stacks: u32,
    pub enemy_present: [u32; 5],
    pub enemy_atk_down_turns: [u32; 5],
    pub enemy_imprison_spd: [u32; 5],
    pub enemy_frozen_by: [i32; 5],
    pub enemy_entangle_by: [i32; 5],
    pub enemy_entangle_stacks: [u32; 5],
    pub enemy_wind_stacks: [u32; 20],
    pub enemy_wind_turns: [u32; 20],
    pub enemy_bleed_turns: [u32; 20],
    pub enemy_burn_turns: [u32; 20],
    pub enemy_shock_turns: [u32; 20],
    pub ally_huanxin: [u32; 5],
    pub cur_attack_hit_enemy_mask: u32,
    pub cur_attack_entangle_mask: u32,
    pub cur_attack_huanxin_used: u32,
    pub suspended_normal_actor: i32, // -1 or 0..3
    pub lc24000_dmg_turns: u32,
    pub lc24000_dmg_skip: u32,
    pub _pad_ext: u32,
}

/// Compact 32-byte metadata written per candidate child by GPU beam expansion kernel.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuEvalMeta {
    pub score: f64,
    pub total_damage: f64,
    pub total_av: f64,
    pub dedup_hash: u64,
    pub valid: u32,
    pub finished: u32,
}

pub const GPU_OP_STEP: u8 = 0;
pub const GPU_OP_BASIC: u8 = 1;
pub const GPU_OP_SKILL: u8 = 2;
pub const GPU_OP_ULT_ELLEN: u8 = 3;
pub const GPU_OP_ULT_ASTRA: u8 = 4;
pub const GPU_OP_ULT_ROBINS_ELLEN: u8 = 5;
pub const GPU_OP_ULT_ROBINS_ASTRA: u8 = 6;
pub const GPU_OP_ULT_HUOHUO: u8 = 7;
pub const GPU_NUM_OPS: usize = 8;

pub fn gpu_op_to_combat_op(op: u8) -> CombatOp {
    match op {
        GPU_OP_STEP => CombatOp::StepEvent,
        GPU_OP_BASIC => CombatOp::Act(ActionChoice::Basic),
        GPU_OP_SKILL => CombatOp::Act(ActionChoice::Skill),
        GPU_OP_ULT_ELLEN => CombatOp::Ult(ID_ELLEN.to_string(), None),
        GPU_OP_ULT_ASTRA => CombatOp::Ult(ID_ASTRA.to_string(), None),
        GPU_OP_ULT_ROBINS_ELLEN => CombatOp::Ult(ID_ROBINS.to_string(), Some(ID_ELLEN.to_string())),
        GPU_OP_ULT_ROBINS_ASTRA => CombatOp::Ult(ID_ROBINS.to_string(), Some(ID_ASTRA.to_string())),
        GPU_OP_ULT_HUOHUO => CombatOp::Ult(ID_HUOHUO.to_string(), None),
        _ => CombatOp::StepEvent,
    }
}

pub fn combat_op_to_gpu_op(op: &CombatOp) -> u8 {
    match op {
        CombatOp::StepEvent | CombatOp::NextTurn => GPU_OP_STEP,
        CombatOp::Act(ActionChoice::Basic) => GPU_OP_BASIC,
        CombatOp::Act(ActionChoice::Skill) => GPU_OP_SKILL,
        CombatOp::Ult(cid, tgt) => match cid.as_str() {
            ID_ELLEN => GPU_OP_ULT_ELLEN,
            ID_ASTRA => GPU_OP_ULT_ASTRA,
            ID_HUOHUO => GPU_OP_ULT_HUOHUO,
            ID_ROBINS => {
                if tgt.as_deref() == Some(ID_ASTRA) {
                    GPU_OP_ULT_ROBINS_ASTRA
                } else {
                    GPU_OP_ULT_ROBINS_ELLEN
                }
            }
            _ => GPU_OP_STEP,
        },
    }
}

// ── OpenCL Engine Initialization & Buffer Helpers ──

const GPU_KERNEL_SRC: &str = include_str!("gpu_kernel.cl");

impl GpuEngine {
    pub fn init() -> Result<Self, String> {
        let api = ClApi::load()?;
        unsafe {
            let mut num_plats: ClUint = 0;
            let err = (api.clGetPlatformIDs)(0, std::ptr::null_mut(), &mut num_plats);
            if err != 0 || num_plats == 0 {
                return Err(format!("未发现可用 OpenCL 平台 (err={})", err));
            }
            let mut plats = vec![std::ptr::null_mut(); num_plats as usize];
            (api.clGetPlatformIDs)(num_plats, plats.as_mut_ptr(), std::ptr::null_mut());

            let mut chosen: Option<(ClPlatformId, ClDeviceId, GpuDeviceInfo)> = None;
            for &p in &plats {
                let pname = get_platform_str(&api, p, CL_PLATFORM_NAME);
                let pver = get_platform_str(&api, p, CL_PLATFORM_VERSION);
                let mut num_devs: ClUint = 0;
                let e = (api.clGetDeviceIDs)(p, CL_DEVICE_TYPE_GPU, 0, std::ptr::null_mut(), &mut num_devs);
                if e != 0 || num_devs == 0 {
                    let _ = (api.clGetDeviceIDs)(p, CL_DEVICE_TYPE_ALL, 0, std::ptr::null_mut(), &mut num_devs);
                }
                if num_devs == 0 {
                    continue;
                }
                let mut devs = vec![std::ptr::null_mut(); num_devs as usize];
                let e2 = (api.clGetDeviceIDs)(p, CL_DEVICE_TYPE_GPU, num_devs, devs.as_mut_ptr(), std::ptr::null_mut());
                if e2 != 0 {
                    (api.clGetDeviceIDs)(p, CL_DEVICE_TYPE_ALL, num_devs, devs.as_mut_ptr(), std::ptr::null_mut());
                }
                for &d in &devs {
                    let dname = get_device_str(&api, d, CL_DEVICE_NAME);
                    let mut cus: ClUint = 0;
                    (api.clGetDeviceInfo)(
                        d,
                        CL_DEVICE_MAX_COMPUTE_UNITS,
                        std::mem::size_of::<ClUint>(),
                        &mut cus as *mut _ as *mut c_void,
                        std::ptr::null_mut(),
                    );
                    let mut vram: ClUlong = 0;
                    (api.clGetDeviceInfo)(
                        d,
                        CL_DEVICE_GLOBAL_MEM_SIZE,
                        std::mem::size_of::<ClUlong>(),
                        &mut vram as *mut _ as *mut c_void,
                        std::ptr::null_mut(),
                    );
                    let info = GpuDeviceInfo {
                        platform_name: pname.clone(),
                        platform_version: pver.clone(),
                        device_name: dname.clone(),
                        compute_units: cus,
                        vram_mib: vram / (1024 * 1024),
                    };
                    let is_nv = dname.to_uppercase().contains("NVIDIA")
                        || dname.to_uppercase().contains("RTX")
                        || pname.to_uppercase().contains("NVIDIA");
                    if chosen.is_none() || is_nv {
                        chosen = Some((p, d, info));
                        if is_nv {
                            break;
                        }
                    }
                }
            }

            let (_plat, dev, info) =
                chosen.ok_or_else(|| "未找到可用的 GPU OpenCL 设备".to_string())?;

            let mut err: ClInt = 0;
            let ctx = (api.clCreateContext)(
                std::ptr::null(),
                1,
                &dev,
                std::ptr::null(),
                std::ptr::null_mut(),
                &mut err,
            );
            if ctx.is_null() || err != 0 {
                return Err(format!("clCreateContext 失败 (err={})", err));
            }
            let queue = (api.clCreateCommandQueueWithProperties)(
                ctx,
                dev,
                std::ptr::null(),
                &mut err,
            );
            if queue.is_null() || err != 0 {
                return Err(format!("clCreateCommandQueueWithProperties 失败 (err={})", err));
            }

            let cache_path = {
                let mut h: u64 = 0xcbf29ce484222325;
                for &b in GPU_KERNEL_SRC
                    .as_bytes()
                    .iter()
                    .chain(info.device_name.as_bytes())
                    .chain(info.platform_version.as_bytes())
                {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x100000001b3);
                }
                std::path::PathBuf::from(format!("target/.opencl_ptx_cache_{:016x}.bin", h))
            };

            let mut prog: ClProgram = std::ptr::null_mut();
            let opts = CString::new("-cl-std=CL3.0").unwrap();

            // Try loading cached NVIDIA PTX binary first (~50ms vs ~3.1s cold JIT!)
            if let Ok(cached_bin) = std::fs::read(&cache_path) {
                if !cached_bin.is_empty() {
                    let bin_len = cached_bin.len();
                    let bin_ptr = cached_bin.as_ptr();
                    let mut bin_status: ClInt = 0;
                    let p_bin = (api.clCreateProgramWithBinary)(
                        ctx,
                        1,
                        &dev,
                        &bin_len,
                        &bin_ptr,
                        &mut bin_status,
                        &mut err,
                    );
                    if !p_bin.is_null() && err == 0 && bin_status == 0 {
                        let berr = (api.clBuildProgram)(
                            p_bin,
                            1,
                            &dev,
                            std::ptr::null(),
                            std::ptr::null(),
                            std::ptr::null_mut(),
                        );
                        if berr == 0 {
                            prog = p_bin;
                        } else {
                            (api.clReleaseProgram)(p_bin);
                        }
                    }
                }
            }

            if prog.is_null() {
                let c_src = CString::new(GPU_KERNEL_SRC).map_err(|e| e.to_string())?;
                let src_ptr = c_src.as_ptr();
                let src_len = GPU_KERNEL_SRC.len();
                prog = (api.clCreateProgramWithSource)(ctx, 1, &src_ptr, &src_len, &mut err);
                if prog.is_null() || err != 0 {
                    return Err(format!("clCreateProgramWithSource 失败 (err={})", err));
                }
                let berr = (api.clBuildProgram)(
                    prog,
                    1,
                    &dev,
                    opts.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if berr != 0 {
                    let mut log_sz: usize = 0;
                    (api.clGetProgramBuildInfo)(
                        prog,
                        dev,
                        CL_PROGRAM_BUILD_LOG,
                        0,
                        std::ptr::null_mut(),
                        &mut log_sz,
                    );
                    let mut buf = vec![0u8; log_sz.max(1)];
                    (api.clGetProgramBuildInfo)(
                        prog,
                        dev,
                        CL_PROGRAM_BUILD_LOG,
                        buf.len(),
                        buf.as_mut_ptr() as *mut c_void,
                        std::ptr::null_mut(),
                    );
                    let log_str = String::from_utf8_lossy(&buf);
                    return Err(format!("OpenCL 内核编译失败 (err={}):\n{}", berr, log_str));
                }

                // Save compiled PTX binary to disk cache for near-instant future startups
                let mut bin_size: usize = 0;
                if (api.clGetProgramInfo)(
                    prog,
                    CL_PROGRAM_BINARY_SIZES,
                    std::mem::size_of::<usize>(),
                    &mut bin_size as *mut _ as *mut c_void,
                    std::ptr::null_mut(),
                ) == 0
                    && bin_size > 0
                {
                    let mut bin_buf = vec![0u8; bin_size];
                    let mut bin_ptr = bin_buf.as_mut_ptr();
                    if (api.clGetProgramInfo)(
                        prog,
                        CL_PROGRAM_BINARIES,
                        std::mem::size_of::<*mut u8>(),
                        &mut bin_ptr as *mut _ as *mut c_void,
                        std::ptr::null_mut(),
                    ) == 0
                    {
                        if let Some(parent) = cache_path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(&cache_path, &bin_buf);
                    }
                }
            }

            let make_kernel = |name: &str| -> Result<ClKernel, String> {
                let cn = CString::new(name).unwrap();
                let mut ke: ClInt = 0;
                let k = (api.clCreateKernel)(prog, cn.as_ptr(), &mut ke);
                if k.is_null() || ke != 0 {
                    return Err(format!("clCreateKernel({}) 失败 (err={})", name, ke));
                }
                Ok(k)
            };

            let k_check_sizes = make_kernel("check_struct_sizes")?;
            let k_replay_ops = make_kernel("replay_op_batch")?;
            let k_expand_beam = make_kernel("expand_beam_batch")?;
            let k_gather_states = make_kernel("gather_states")?;
            let k_rollout_batch = make_kernel("rollout_perturb_batch")?;
            let k_expand_beam_nn = make_kernel("expand_beam_nn_sim")?;
            let k_nn_eval = make_kernel("nn_eval_states")?;
            let k_nn_rollout_init = make_kernel("nn_rollout_init")?;
            let k_nn_rollout_step = make_kernel("nn_rollout_step_apply")?;

            let engine = Self {
                api,
                info,
                ctx,
                queue,
                k_check_sizes,
                k_replay_ops,
                k_expand_beam,
                k_gather_states,
                k_rollout_batch,
                k_expand_beam_nn,
                k_nn_eval,
                k_nn_rollout_init,
                k_nn_rollout_step,
            };
            engine.verify_abi_sizes()?;
            Ok(engine)
        }
    }

    pub fn verify_abi_sizes(&self) -> Result<(), String> {
        unsafe {
            let mut sizes = [0u32; 4];
            let mut err: ClInt = 0;
            let buf = (self.api.clCreateBuffer)(
                self.ctx,
                CL_MEM_WRITE_ONLY,
                std::mem::size_of_val(&sizes),
                std::ptr::null_mut(),
                &mut err,
            );
            if err != 0 {
                return Err(format!("verify_abi clCreateBuffer err={}", err));
            }
            (self.api.clSetKernelArg)(
                self.k_check_sizes,
                0,
                std::mem::size_of::<ClMem>(),
                &buf as *const _ as *const c_void,
            );
            let g: usize = 1;
            let e = (self.api.clEnqueueNDRangeKernel)(
                self.queue,
                self.k_check_sizes,
                1,
                std::ptr::null(),
                &g,
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            (self.api.clFinish)(self.queue);
            (self.api.clEnqueueReadBuffer)(
                self.queue,
                buf,
                1,
                0,
                std::mem::size_of_val(&sizes),
                sizes.as_mut_ptr() as *mut c_void,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            (self.api.clReleaseMemObject)(buf);
            if e != 0 {
                return Err(format!("check_struct_sizes launch err={}", e));
            }
            let r_params = std::mem::size_of::<GpuTeamParams>() as u32;
            let r_state = std::mem::size_of::<GpuSimState>() as u32;
            let r_meta = std::mem::size_of::<GpuEvalMeta>() as u32;
            if sizes[0] != r_params || sizes[1] != r_state || sizes[2] != r_meta {
                return Err(format!(
                    "GPU/CPU 结构体 ABI 尺寸不匹配! Params(GPU={} vs CPU={}), State(GPU={} vs CPU={}), Meta(GPU={} vs CPU={})",
                    sizes[0], r_params, sizes[1], r_state, sizes[2], r_meta
                ));
            }
            Ok(())
        }
    }

    fn alloc_ro<T>(&self, data: &[T]) -> Result<ClMem, String> {
        let bytes = std::mem::size_of_val(data).max(8);
        let mut err: ClInt = 0;
        let ptr = if data.is_empty() {
            std::ptr::null_mut()
        } else {
            data.as_ptr() as *mut c_void
        };
        let flags = if data.is_empty() {
            CL_MEM_READ_ONLY
        } else {
            CL_MEM_READ_ONLY | CL_MEM_COPY_HOST_PTR
        };
        let mem = unsafe { (self.api.clCreateBuffer)(self.ctx, flags, bytes, ptr, &mut err) };
        if err != 0 || mem.is_null() {
            return Err(format!("clCreateBuffer RO ({} bytes) err={}", bytes, err));
        }
        Ok(mem)
    }

    fn alloc_rw(&self, bytes: usize) -> Result<ClMem, String> {
        let mut err: ClInt = 0;
        let mem = unsafe {
            (self.api.clCreateBuffer)(
                self.ctx,
                CL_MEM_READ_WRITE,
                bytes.max(8),
                std::ptr::null_mut(),
                &mut err,
            )
        };
        if err != 0 || mem.is_null() {
            return Err(format!("clCreateBuffer RW ({} bytes) err={}", bytes, err));
        }
        Ok(mem)
    }

    fn write_buf<T>(&self, mem: ClMem, data: &[T]) -> Result<(), String> {
        if data.is_empty() {
            return Ok(());
        }
        let bytes = std::mem::size_of_val(data);
        let err = unsafe {
            (self.api.clEnqueueWriteBuffer)(
                self.queue,
                mem,
                1,
                0,
                bytes,
                data.as_ptr() as *const c_void,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            )
        };
        if err != 0 {
            return Err(format!("clEnqueueWriteBuffer err={}", err));
        }
        Ok(())
    }

    fn read_buf<T>(&self, mem: ClMem, out: &mut [T]) -> Result<(), String> {
        if out.is_empty() {
            return Ok(());
        }
        let bytes = std::mem::size_of_val(out);
        let err = unsafe {
            (self.api.clEnqueueReadBuffer)(
                self.queue,
                mem,
                1,
                0,
                bytes,
                out.as_mut_ptr() as *mut c_void,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            )
        };
        if err != 0 {
            return Err(format!("clEnqueueReadBuffer err={}", err));
        }
        Ok(())
    }

    fn release(&self, mem: ClMem) {
        if !mem.is_null() {
            unsafe {
                let _ = (self.api.clReleaseMemObject)(mem);
            }
        }
    }

    /// Replay a batch of identical-length or variable-length op sequences on GPU (for parity testing & benchmarking).
    pub fn replay_batch(
        &self,
        params: &GpuTeamParams,
        init_state: &GpuSimState,
        op_seqs: &[Vec<u8>],
    ) -> Result<Vec<GpuSimState>, String> {
        let n = op_seqs.len();
        if n == 0 {
            return Ok(Vec::new());
        }
        let mut flat_ops = Vec::new();
        let mut offsets = Vec::with_capacity(n);
        let mut lengths = Vec::with_capacity(n);
        for s in op_seqs {
            offsets.push(flat_ops.len() as u32);
            lengths.push(s.len() as u32);
            flat_ops.extend_from_slice(s);
        }
        if flat_ops.is_empty() {
            flat_ops.push(0);
        }

        let b_params = self.alloc_ro(std::slice::from_ref(params))?;
        let b_init = self.alloc_ro(std::slice::from_ref(init_state))?;
        let b_ops = self.alloc_ro(&flat_ops)?;
        let b_off = self.alloc_ro(&offsets)?;
        let b_len = self.alloc_ro(&lengths)?;
        let b_out = self.alloc_rw(n * std::mem::size_of::<GpuSimState>())?;

        let n_u32 = n as u32;
        unsafe {
            (self.api.clSetKernelArg)(self.k_replay_ops, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_replay_ops, 1, std::mem::size_of::<ClMem>(), &b_init as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_replay_ops, 2, std::mem::size_of::<ClMem>(), &b_ops as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_replay_ops, 3, std::mem::size_of::<ClMem>(), &b_off as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_replay_ops, 4, std::mem::size_of::<ClMem>(), &b_len as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_replay_ops, 5, std::mem::size_of::<ClMem>(), &b_out as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_replay_ops, 6, std::mem::size_of::<u32>(), &n_u32 as *const _ as *const c_void);

            let local: usize = 64;
            let global: usize = ((n + local - 1) / local) * local;
            let err = (self.api.clEnqueueNDRangeKernel)(
                self.queue,
                self.k_replay_ops,
                1,
                std::ptr::null(),
                &global,
                &local,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            (self.api.clFinish)(self.queue);
            if err != 0 {
                self.release(b_params);
                self.release(b_init);
                self.release(b_ops);
                self.release(b_off);
                self.release(b_len);
                self.release(b_out);
                return Err(format!("replay_op_batch err={}", err));
            }
        }

        let mut out = vec![*init_state; n];
        self.read_buf(b_out, &mut out)?;
        self.release(b_params);
        self.release(b_init);
        self.release(b_ops);
        self.release(b_off);
        self.release(b_len);
        self.release(b_out);
        Ok(out)
    }

    /// Run massively-parallel GPU Time-Bucketed Beam Search on RTX 4060!
    /// Returns `(cpu_verified_damage, best_ops, best_cpu_sim, gpu_stats)`.
    pub fn beam_search_combat(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        beam_width: usize,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, GpuBeamStats), String> {
        let (dmg, ops, sim, stats, _) = self.beam_search_combat_with_top(gd, fsr, cfg, beam_width)?;
        Ok((dmg, ops, sim, stats))
    }

    /// Same as `beam_search_combat`, also returning up to Top-24 CPU-verified finished trajectories.
    pub fn beam_search_combat_with_top(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        beam_width: usize,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, GpuBeamStats, Vec<(f64, Vec<CombatOp>)>), String> {
        let t0 = std::time::Instant::now();
        let bw = beam_width.max(32);

        let init_cpu = BattleSim::new_shared(Arc::clone(gd), fsr, cfg.clone())?;
        let params = pack_team_params(&init_cpu);
        let init_state = pack_sim_state(&init_cpu);

        let bucket_size = 10.0;
        let num_buckets = ((cfg.max_av / bucket_size).ceil() as usize).max(1) + 1;

        // Parent-pointer op arena: node_id -> (parent_node_id, gpu_op); node 0 = root (no op).
        let mut op_arena: Vec<(u32, u8)> = Vec::with_capacity(bw * 120);
        op_arena.push((u32::MAX, 0));

        // Seed diverse fast Auto AI trajectories into all buckets so GPU Beam never gets trapped by
        // short-horizon heuristic pruning (e.g. conservative Huohuo Basic `sp_min=99` vs aggressive Skill).
        let seed_policies = crate::optimizer::collect_fast_seed_policies(gd, fsr, cfg);

        // Per-bucket stored states (host staging between buckets: small, only `bw` states × 30 buckets)
        // Inside each bucket, ALL frontier states stay resident in GPU VRAM!
        let mut bucket_states: Vec<Vec<(GpuSimState, u32, f64, f64, u64)>> =
            vec![Vec::new(); num_buckets];
        let mut best_auto_ops: Vec<CombatOp> = Vec::new();
        let mut best_auto_dmg: f64 = -1.0;

        for (_, pol) in &seed_policies {
            let mut seeded_cpu = init_cpu.clone();
            seeded_cpu.config.ai_policy = pol.clone();
            let (auto_states, auto_ops_list, auto_dmg) =
                seed_auto_gpu_states(&seeded_cpu, bucket_size, num_buckets, &mut op_arena);
            for (b_idx, st, node_id, sc, dmg, h) in auto_states {
                if b_idx < num_buckets {
                    bucket_states[b_idx].push((st, node_id, sc, dmg, h));
                }
            }
            if auto_dmg > best_auto_dmg {
                best_auto_dmg = auto_dmg;
                best_auto_ops = auto_ops_list;
            }
        }
        bucket_states[0].push((init_state, 0, 0.0, init_state.total_damage, 0));

        // Top finished candidates: (gpu_dmg, node_id)
        let mut finished_top: Vec<(f64, u32)> = Vec::new();

        // Pre-allocate GPU VRAM buffers (reused across all buckets!)
        let max_children = bw * GPU_NUM_OPS;
        let state_bytes = std::mem::size_of::<GpuSimState>();
        let meta_bytes = std::mem::size_of::<GpuEvalMeta>();

        let b_params = self.alloc_ro(std::slice::from_ref(&params))?;
        let b_parents = self.alloc_rw(bw * state_bytes)?;
        let b_children = self.alloc_rw(max_children * state_bytes)?;
        let b_meta = self.alloc_rw(max_children * meta_bytes)?;
        let b_gather_idx = self.alloc_rw(bw * std::mem::size_of::<u32>())?;
        let b_bucket_gather_idx = self.alloc_rw(max_children * std::mem::size_of::<u32>())?;
        let b_bucket_out = self.alloc_rw(max_children * state_bytes)?;

        let mut host_meta = vec![GpuEvalMeta::default(); max_children];
        let mut total_gpu_evals: u64 = 0;
        let mut total_kernel_launches: u32 = 0;

        for b in 0..num_buckets {
            let mut cur_bucket = std::mem::take(&mut bucket_states[b]);
            if cur_bucket.is_empty() {
                continue;
            }
            // Prune initial bucket states to `bw` (75% heuristic + 25% raw damage, deduped!)
            let selected = prune_bucket_entries(&mut cur_bucket, bw);
            let mut frontier_len = selected.len();
            let mut frontier_node_ids: Vec<u32> = selected.iter().map(|x| x.1).collect();
            let init_frontier_states: Vec<GpuSimState> = selected.iter().map(|x| x.0).collect();
            self.write_buf(b_parents, &init_frontier_states)?;

            let target_av = ((b + 1) as f64) * bucket_size;

            // Inner-bucket expansion loop (handles up to 48 chained Ults + Extra Turns inside 10 AV!)
            for _step in 0..48 {
                if frontier_len == 0 {
                    break;
                }
                let n_cand = frontier_len * GPU_NUM_OPS;
                let f_u32 = frontier_len as u32;
                unsafe {
                    (self.api.clSetKernelArg)(self.k_expand_beam, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam, 1, std::mem::size_of::<ClMem>(), &b_parents as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam, 2, std::mem::size_of::<ClMem>(), &b_children as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam, 3, std::mem::size_of::<ClMem>(), &b_meta as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam, 4, std::mem::size_of::<u32>(), &f_u32 as *const _ as *const c_void);

                    let local: usize = 128;
                    let global: usize = ((n_cand + local - 1) / local) * local;
                    let err = (self.api.clEnqueueNDRangeKernel)(
                        self.queue,
                        self.k_expand_beam,
                        1,
                        std::ptr::null(),
                        &global,
                        &local,
                        0,
                        std::ptr::null(),
                        std::ptr::null_mut(),
                    );
                    (self.api.clFinish)(self.queue);
                    if err != 0 {
                        self.release(b_params);
                        self.release(b_parents);
                        self.release(b_children);
                        self.release(b_meta);
                        self.release(b_gather_idx);
                        self.release(b_bucket_gather_idx);
                        self.release(b_bucket_out);
                        return Err(format!("expand_beam_batch err={}", err));
                    }
                }
                total_gpu_evals += n_cand as u64;
                total_kernel_launches += 1;

                // Read ONLY compact 32-byte metadata back from GPU!
                self.read_buf(b_meta, &mut host_meta[..n_cand])?;

                // Classify valid children: finished vs future-bucket vs stay-in-current-bucket
                let mut stay_cands: Vec<(usize, f64, f64, u64)> = Vec::new();
                let mut promote_cands: Vec<(usize, usize, f64, f64, u64)> = Vec::new();

                for idx in 0..n_cand {
                    let m = host_meta[idx];
                    if m.valid == 0 {
                        continue;
                    }
                    if m.finished != 0 {
                        let p_idx = idx / GPU_NUM_OPS;
                        let op = (idx % GPU_NUM_OPS) as u8;
                        let nid = op_arena.len() as u32;
                        op_arena.push((frontier_node_ids[p_idx], op));
                        finished_top.push((m.total_damage, nid));
                    } else if m.total_av >= target_av - 1e-9 {
                        let nb = ((m.total_av / bucket_size).floor() as usize)
                            .min(num_buckets - 1)
                            .max(b + 1);
                        promote_cands.push((idx, nb, m.score, m.total_damage, m.dedup_hash));
                    } else {
                        stay_cands.push((idx, m.score, m.total_damage, m.dedup_hash));
                    }
                }

                // Move promoted future-bucket states (prune per future bucket first to avoid reading junk!)
                if !promote_cands.is_empty() {
                    let mut by_b: HashMap<usize, Vec<(usize, f64, f64, u64)>> = HashMap::new();
                    for (cidx, nb, sc, dmg, h) in promote_cands {
                        by_b.entry(nb).or_default().push((cidx, sc, dmg, h));
                    }
                    let mut pull_indices: Vec<u32> = Vec::new();
                    let mut pull_meta: Vec<(usize, u32, f64, f64, u64)> = Vec::new();
                    for (nb, mut list) in by_b {
                        let kept = select_top_indices(&mut list, bw);
                        for (cidx, sc, dmg, h) in kept {
                            let p_idx = cidx / GPU_NUM_OPS;
                            let op = (cidx % GPU_NUM_OPS) as u8;
                            let nid = op_arena.len() as u32;
                            op_arena.push((frontier_node_ids[p_idx], op));
                            pull_indices.push(cidx as u32);
                            pull_meta.push((nb, nid, sc, dmg, h));
                        }
                    }
                    if !pull_indices.is_empty() {
                        let cnt = pull_indices.len();
                        self.write_buf(b_bucket_gather_idx, &pull_indices)?;
                        self.launch_gather(b_children, b_bucket_gather_idx, b_bucket_out, cnt)?;
                        let mut pulled = vec![init_state; cnt];
                        self.read_buf(b_bucket_out, &mut pulled)?;
                        for (i, (nb, nid, sc, dmg, h)) in pull_meta.into_iter().enumerate() {
                            bucket_states[nb].push((pulled[i], nid, sc, dmg, h));
                            if bucket_states[nb].len() > bw * 3 {
                                bucket_states[nb].sort_by(|a, b| {
                                    b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)
                                });
                                bucket_states[nb].truncate(bw * 2);
                            }
                        }
                    }
                }

                // Prune staying states to `bw` and compact directly in VRAM via `gather_states`!
                let kept_stay = select_top_indices(&mut stay_cands, bw);
                if kept_stay.is_empty() {
                    frontier_len = 0;
                    break;
                }
                let mut gather_idx: Vec<u32> = Vec::with_capacity(kept_stay.len());
                let mut next_node_ids: Vec<u32> = Vec::with_capacity(kept_stay.len());
                for (cidx, _sc, _dmg, _h) in kept_stay {
                    let p_idx = cidx / GPU_NUM_OPS;
                    let op = (cidx % GPU_NUM_OPS) as u8;
                    let nid = op_arena.len() as u32;
                    op_arena.push((frontier_node_ids[p_idx], op));
                    gather_idx.push(cidx as u32);
                    next_node_ids.push(nid);
                }
                frontier_len = gather_idx.len();
                frontier_node_ids = next_node_ids;
                self.write_buf(b_gather_idx, &gather_idx)?;
                self.launch_gather(b_children, b_gather_idx, b_parents, frontier_len)?;
            }

            // Trim finished_top periodically to keep memory tiny
            if finished_top.len() > 256 {
                finished_top.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                finished_top.truncate(64);
            }
        }

        // Release VRAM buffers
        self.release(b_params);
        self.release(b_parents);
        self.release(b_children);
        self.release(b_meta);
        self.release(b_gather_idx);
        self.release(b_bucket_gather_idx);
        self.release(b_bucket_out);

        // Verify Top-24 finished GPU candidates on authoritative Rust CPU BattleSim!
        finished_top.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        finished_top.truncate(24);

        let mut best_cpu_sim = replay_ops(gd, fsr, cfg, &best_auto_ops)
            .unwrap_or_else(|_| {
                let mut s = init_cpu.clone();
                s.run_auto();
                s
            });
        let mut best_cpu_dmg = best_cpu_sim.total_damage.max(best_auto_dmg);
        let mut best_ops = best_auto_ops;
        let mut best_gpu_reported = 0.0f64;
        let mut max_parity_err = 0.0f64;
        let mut verified_count = 0usize;

        let mut top_verified: Vec<(f64, Vec<CombatOp>)> = Vec::new();
        for &(gpu_dmg, nid) in &finished_top {
            let ops = reconstruct_ops(&op_arena, nid);
            if let Ok(cpu_sim) = replay_ops(gd, fsr, cfg, &ops) {
                verified_count += 1;
                let rel_err = if cpu_sim.total_damage > 1.0 {
                    ((gpu_dmg - cpu_sim.total_damage) / cpu_sim.total_damage).abs()
                } else {
                    0.0
                };
                if rel_err > max_parity_err {
                    max_parity_err = rel_err;
                }
                top_verified.push((cpu_sim.total_damage, ops.clone()));
                if cpu_sim.total_damage > best_cpu_dmg {
                    best_cpu_dmg = cpu_sim.total_damage;
                    best_gpu_reported = gpu_dmg;
                    best_ops = ops;
                    best_cpu_sim = cpu_sim;
                }
            }
        }
        if best_gpu_reported == 0.0 && !finished_top.is_empty() {
            best_gpu_reported = finished_top[0].0;
        }
        let _ = best_auto_dmg;

        let stats = GpuBeamStats {
            device_name: self.info.device_name.clone(),
            beam_width: bw,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
            total_gpu_evals,
            total_kernel_launches,
            verified_top_candidates: verified_count,
            best_gpu_damage: best_gpu_reported,
            best_cpu_verified_damage: best_cpu_dmg,
            max_rel_parity_error: max_parity_err,
        };
        Ok((best_cpu_dmg, best_ops, best_cpu_sim, stats, top_verified))
    }

    /// Run `num_rollouts` massively-parallel full-300AV perturbed rollouts around `seed_ops` on RTX 4060!
    pub fn rollout_refine(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        seed_ops: &[CombatOp],
        num_rollouts: usize,
        rng_seed: u64,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, f64), String> {
        let (dmg, ops, sim, ms, _) =
            self.rollout_refine_with_samples(gd, fsr, cfg, seed_ops, num_rollouts, rng_seed, 16, 0)?;
        Ok((dmg, ops, sim, ms))
    }

    /// Perturbed GPU rollouts returning `(best_dmg, best_ops, best_sim, elapsed_ms, sampled_trajs)`.
    /// Each `sampled_trajs` entry is `(cpu_verified_dmg, ops, is_elite)`.
    pub fn rollout_refine_with_samples(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        seed_ops: &[CombatOp],
        num_rollouts: usize,
        rng_seed: u64,
        num_elite: usize,
        num_explore: usize,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, f64, Vec<(f64, Vec<CombatOp>, bool)>), String> {
        let t0 = std::time::Instant::now();
        let init_cpu = BattleSim::new_shared(Arc::clone(gd), fsr, cfg.clone())?;
        let params = pack_team_params(&init_cpu);
        let init_state = pack_sim_state(&init_cpu);

        let seed_gpu: Vec<u8> = seed_ops.iter().map(combat_op_to_gpu_op).collect();
        let max_ops: usize = 256;
        let mut seed_padded = vec![GPU_OP_STEP; max_ops];
        let seed_len = seed_gpu.len().min(max_ops);
        seed_padded[..seed_len].copy_from_slice(&seed_gpu[..seed_len]);

        let n = num_rollouts.max(256);
        let b_params = self.alloc_ro(std::slice::from_ref(&params))?;
        let b_init = self.alloc_ro(std::slice::from_ref(&init_state))?;
        let b_seed = self.alloc_ro(&seed_padded)?;
        let b_out_dmg = self.alloc_rw(n * std::mem::size_of::<f64>())?;
        let b_out_ops = self.alloc_rw(n * max_ops)?;
        let b_out_lens = self.alloc_rw(n * std::mem::size_of::<u32>())?;

        let n_u32 = n as u32;
        let sl_u32 = seed_len as u32;
        unsafe {
            (self.api.clSetKernelArg)(self.k_rollout_batch, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 1, std::mem::size_of::<ClMem>(), &b_init as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 2, std::mem::size_of::<ClMem>(), &b_seed as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 3, std::mem::size_of::<u32>(), &sl_u32 as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 4, std::mem::size_of::<u64>(), &rng_seed as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 5, std::mem::size_of::<ClMem>(), &b_out_dmg as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 6, std::mem::size_of::<ClMem>(), &b_out_ops as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 7, std::mem::size_of::<ClMem>(), &b_out_lens as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_rollout_batch, 8, std::mem::size_of::<u32>(), &n_u32 as *const _ as *const c_void);

            let local: usize = 128;
            let global: usize = ((n + local - 1) / local) * local;
            let err = (self.api.clEnqueueNDRangeKernel)(
                self.queue,
                self.k_rollout_batch,
                1,
                std::ptr::null(),
                &global,
                &local,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            (self.api.clFinish)(self.queue);
            if err != 0 {
                self.release(b_params);
                self.release(b_init);
                self.release(b_seed);
                self.release(b_out_dmg);
                self.release(b_out_ops);
                self.release(b_out_lens);
                return Err(format!("rollout_perturb_batch err={}", err));
            }
        }

        let mut dmgs = vec![0.0f64; n];
        self.read_buf(b_out_dmg, &mut dmgs)?;

        // Pick top-`num_elite` elite rollout indices + `num_explore` diverse percentile indices
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| dmgs[b].partial_cmp(&dmgs[a]).unwrap_or(std::cmp::Ordering::Equal));
        let elite_take = num_elite.min(n).max(1);
        let mut picked_indices: Vec<(usize, bool)> = Vec::with_capacity(elite_take + num_explore);
        for &idx in order.iter().take(elite_take) {
            picked_indices.push((idx, true));
        }
        if num_explore > 0 && n > elite_take {
            let span = n - elite_take;
            for k in 0..num_explore {
                let pos = elite_take + ((k * span) / num_explore.max(1)).min(span - 1);
                picked_indices.push((order[pos], false));
            }
        }

        let mut all_ops = vec![0u8; n * max_ops];
        let mut all_lens = vec![0u32; n];
        self.read_buf(b_out_ops, &mut all_ops)?;
        self.read_buf(b_out_lens, &mut all_lens)?;

        self.release(b_params);
        self.release(b_init);
        self.release(b_seed);
        self.release(b_out_dmg);
        self.release(b_out_ops);
        self.release(b_out_lens);

        let mut best_sim = replay_ops(gd, fsr, cfg, seed_ops)?;
        let mut best_dmg = best_sim.total_damage;
        let mut best_ops = seed_ops.to_vec();
        let mut sampled_trajs: Vec<(f64, Vec<CombatOp>, bool)> = Vec::with_capacity(picked_indices.len());

        for (idx, is_elite) in picked_indices {
            let l = (all_lens[idx] as usize).min(max_ops);
            let ops: Vec<CombatOp> = all_ops[idx * max_ops..idx * max_ops + l]
                .iter()
                .map(|&b| gpu_op_to_combat_op(b))
                .collect();
            if let Ok(sim) = replay_ops(gd, fsr, cfg, &ops) {
                sampled_trajs.push((sim.total_damage, ops.clone(), is_elite));
                if sim.total_damage > best_dmg {
                    best_dmg = sim.total_damage;
                    best_ops = ops;
                    best_sim = sim;
                }
            }
        }

        Ok((
            best_dmg,
            best_ops,
            best_sim,
            t0.elapsed().as_secs_f64() * 1000.0,
            sampled_trajs,
        ))
    }

    // ── Neural Network (FiLM-ResMLP) OpenCL Upload, Evaluation, Beam Search & Policy Rollouts ──

    pub fn upload_nn_weights(&self, model: crate::nn::NnModel) -> Result<GpuNnWeights, String> {
        let b_state_w = self.alloc_ro(&model.state_weights)?;
        Ok(GpuNnWeights {
            model,
            b_state_w,
            cl_release: self.api.clReleaseMemObject,
        })
    }

    /// Evaluate FiLM-ResMLP directly on GPU for a slice of `GpuSimState` (used for CPU-GPU parity tests & diagnostics).
    pub fn nn_eval_states_batch(
        &self,
        weights: &GpuNnWeights,
        params: &GpuTeamParams,
        states: &[GpuSimState],
        auto_scale: f64,
    ) -> Result<(Vec<f32>, Vec<[f32; GPU_NUM_OPS]>), String> {
        if states.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        let n = states.len();
        let team_feats = crate::nn::extract_team_features(params, auto_scale);
        let film = weights.model.encode_team(&team_feats);
        let indices: Vec<u32> = (0..n as u32).collect();

        let b_params = self.alloc_ro(std::slice::from_ref(params))?;
        let b_film = self.alloc_ro(&film)?;
        let b_states = self.alloc_ro(states)?;
        let b_idx = self.alloc_ro(&indices)?;
        let b_vals = self.alloc_rw(n * std::mem::size_of::<f32>())?;
        let b_probs = self.alloc_rw(n * GPU_NUM_OPS * std::mem::size_of::<f32>())?;

        let cnt_u32 = n as u32;
        let run_res = unsafe {
            (self.api.clSetKernelArg)(self.k_nn_eval, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 1, std::mem::size_of::<ClMem>(), &weights.b_state_w as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 2, std::mem::size_of::<ClMem>(), &b_film as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 3, std::mem::size_of::<ClMem>(), &b_states as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 4, std::mem::size_of::<ClMem>(), &b_idx as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 5, std::mem::size_of::<f64>(), &auto_scale as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 6, std::mem::size_of::<ClMem>(), &b_vals as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 7, std::mem::size_of::<ClMem>(), &b_probs as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 8, std::mem::size_of::<u32>(), &cnt_u32 as *const _ as *const c_void);

            let local: usize = 64;
            let global: usize = ((n + local - 1) / local) * local;
            let err = (self.api.clEnqueueNDRangeKernel)(
                self.queue,
                self.k_nn_eval,
                1,
                std::ptr::null(),
                &global,
                &local,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            (self.api.clFinish)(self.queue);
            err
        };
        if run_res != 0 {
            self.release(b_params);
            self.release(b_film);
            self.release(b_states);
            self.release(b_idx);
            self.release(b_vals);
            self.release(b_probs);
            return Err(format!("nn_eval_states err={}", run_res));
        }

        let mut vals = vec![0.0f32; n];
        let mut flat_probs = vec![0.0f32; n * GPU_NUM_OPS];
        self.read_buf(b_vals, &mut vals)?;
        self.read_buf(b_probs, &mut flat_probs)?;

        self.release(b_params);
        self.release(b_film);
        self.release(b_states);
        self.release(b_idx);
        self.release(b_vals);
        self.release(b_probs);

        let mut probs = Vec::with_capacity(n);
        for i in 0..n {
            let mut arr = [0.0f32; GPU_NUM_OPS];
            arr.copy_from_slice(&flat_probs[i * GPU_NUM_OPS..(i + 1) * GPU_NUM_OPS]);
            probs.push(arr);
        }
        Ok((vals, probs))
    }

    pub fn nn_beam_search_combat(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        weights: &GpuNnWeights,
        beam_width: usize,
        nn_cfg: NnSearchConfig,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, GpuBeamStats), String> {
        let (dmg, ops, sim, stats, _) =
            self.nn_beam_search_combat_with_top(gd, fsr, cfg, weights, beam_width, nn_cfg)?;
        Ok((dmg, ops, sim, stats))
    }

    /// NN-Guided GPU Beam Search using relaxed legality (`is_op_legal_nn`) + fused FiLM-ResMLP Value & Policy prior.
    pub fn nn_beam_search_combat_with_top(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        weights: &GpuNnWeights,
        beam_width: usize,
        nn_cfg: NnSearchConfig,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, GpuBeamStats, Vec<(f64, Vec<CombatOp>)>), String> {
        let t0 = std::time::Instant::now();
        let bw = beam_width.max(32);

        let auto_scale = canonical_auto_scale(gd, fsr, cfg)?;
        let init_cpu = BattleSim::new_shared(Arc::clone(gd), fsr, cfg.clone())?;
        let params = pack_team_params(&init_cpu);
        let init_state = pack_sim_state(&init_cpu);

        let team_feats = crate::nn::extract_team_features(&params, auto_scale);
        let film = weights.model.encode_team(&team_feats);

        let bucket_size = 10.0;
        let num_buckets = ((cfg.max_av / bucket_size).ceil() as usize).max(1) + 1;

        let mut op_arena: Vec<(u32, u8)> = Vec::with_capacity(bw * 120);
        op_arena.push((u32::MAX, 0));

        let seed_policies = crate::optimizer::collect_fast_seed_policies(gd, fsr, cfg);
        let mut bucket_states: Vec<Vec<(GpuSimState, u32, f64, f64, u64)>> =
            vec![Vec::new(); num_buckets];
        let mut best_auto_ops: Vec<CombatOp> = Vec::new();
        let mut best_auto_dmg: f64 = -1.0;

        for (_, pol) in &seed_policies {
            let mut seeded_cpu = init_cpu.clone();
            seeded_cpu.config.ai_policy = pol.clone();
            let (auto_states, auto_ops_list, auto_dmg) =
                seed_auto_gpu_states(&seeded_cpu, bucket_size, num_buckets, &mut op_arena);
            for (b_idx, st, node_id, sc, dmg, h) in auto_states {
                if b_idx < num_buckets {
                    bucket_states[b_idx].push((st, node_id, sc, dmg, h));
                }
            }
            if auto_dmg > best_auto_dmg {
                best_auto_dmg = auto_dmg;
                best_auto_ops = auto_ops_list;
            }
        }
        bucket_states[0].push((init_state, 0, 0.0, init_state.total_damage, 0));

        let mut finished_top: Vec<(f64, u32)> = Vec::new();
        let max_children = bw * GPU_NUM_OPS;
        let state_bytes = std::mem::size_of::<GpuSimState>();
        let meta_bytes = std::mem::size_of::<GpuEvalMeta>();

        let b_params = self.alloc_ro(std::slice::from_ref(&params))?;
        let b_film = self.alloc_ro(&film)?;
        let b_parents = self.alloc_rw(bw * state_bytes)?;
        let b_children = self.alloc_rw(max_children * state_bytes)?;
        let b_meta = self.alloc_rw(max_children * meta_bytes)?;
        let b_gather_idx = self.alloc_rw(bw * std::mem::size_of::<u32>())?;
        let b_bucket_gather_idx = self.alloc_rw(max_children * std::mem::size_of::<u32>())?;
        let b_bucket_out = self.alloc_rw(max_children * state_bytes)?;
        let b_eval_idx = self.alloc_rw(max_children * std::mem::size_of::<u32>())?;
        let b_eval_vals = self.alloc_rw(max_children * std::mem::size_of::<f32>())?;
        let b_eval_probs = self.alloc_rw(max_children * GPU_NUM_OPS * std::mem::size_of::<f32>())?;
        let b_parent_idx = self.alloc_ro(&(0..bw as u32).collect::<Vec<u32>>())?;
        let b_parent_vals = self.alloc_rw(bw * std::mem::size_of::<f32>())?;
        let b_parent_probs = self.alloc_rw(bw * GPU_NUM_OPS * std::mem::size_of::<f32>())?;

        let mut host_meta = vec![GpuEvalMeta::default(); max_children];
        let mut host_eval_vals = vec![0.0f32; max_children];
        let mut host_parent_probs = vec![0.0f32; bw * GPU_NUM_OPS];
        let mut eval_indices: Vec<u32> = Vec::with_capacity(max_children);
        let mut total_gpu_evals: u64 = 0;
        let mut total_kernel_launches: u32 = 0;

        let blend = nn_cfg.nn_value_blend.clamp(0.0, 1.0);
        let prior_w = nn_cfg.policy_prior_weight.max(0.0);

        let release_all = || {
            self.release(b_params);
            self.release(b_film);
            self.release(b_parents);
            self.release(b_children);
            self.release(b_meta);
            self.release(b_gather_idx);
            self.release(b_bucket_gather_idx);
            self.release(b_bucket_out);
            self.release(b_eval_idx);
            self.release(b_eval_vals);
            self.release(b_eval_probs);
            self.release(b_parent_idx);
            self.release(b_parent_vals);
            self.release(b_parent_probs);
        };

        for b in 0..num_buckets {
            let mut cur_bucket = std::mem::take(&mut bucket_states[b]);
            if cur_bucket.is_empty() {
                continue;
            }
            let selected = prune_bucket_entries(&mut cur_bucket, bw);
            let mut frontier_len = selected.len();
            let mut frontier_node_ids: Vec<u32> = selected.iter().map(|x| x.1).collect();
            let init_frontier_states: Vec<GpuSimState> = selected.iter().map(|x| x.0).collect();
            if let Err(e) = self.write_buf(b_parents, &init_frontier_states) {
                release_all();
                return Err(e);
            }

            let target_av = ((b + 1) as f64) * bucket_size;

            for _step in 0..48 {
                if frontier_len == 0 {
                    break;
                }
                let n_cand = frontier_len * GPU_NUM_OPS;
                let f_u32 = frontier_len as u32;

                // Optional parent policy prior evaluation (fast: only `frontier_len` states!)
                if prior_w > 0.0 {
                    let err = unsafe {
                        (self.api.clSetKernelArg)(self.k_nn_eval, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 1, std::mem::size_of::<ClMem>(), &weights.b_state_w as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 2, std::mem::size_of::<ClMem>(), &b_film as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 3, std::mem::size_of::<ClMem>(), &b_parents as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 4, std::mem::size_of::<ClMem>(), &b_parent_idx as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 5, std::mem::size_of::<f64>(), &auto_scale as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 6, std::mem::size_of::<ClMem>(), &b_parent_vals as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 7, std::mem::size_of::<ClMem>(), &b_parent_probs as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 8, std::mem::size_of::<u32>(), &f_u32 as *const _ as *const c_void);
                        let local: usize = 64;
                        let global: usize = ((frontier_len + local - 1) / local) * local;
                        (self.api.clEnqueueNDRangeKernel)(
                            self.queue,
                            self.k_nn_eval,
                            1,
                            std::ptr::null(),
                            &global,
                            &local,
                            0,
                            std::ptr::null(),
                            std::ptr::null_mut(),
                        )
                    };
                    if err != 0 {
                        release_all();
                        return Err(format!("nn_eval_states(parents) err={}", err));
                    }
                    total_kernel_launches += 1;
                }

                // Expand all 8 ops per parent with relaxed legality (`expand_beam_nn_sim`)
                let err = unsafe {
                    (self.api.clSetKernelArg)(self.k_expand_beam_nn, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam_nn, 1, std::mem::size_of::<ClMem>(), &b_parents as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam_nn, 2, std::mem::size_of::<ClMem>(), &b_children as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam_nn, 3, std::mem::size_of::<ClMem>(), &b_meta as *const _ as *const c_void);
                    (self.api.clSetKernelArg)(self.k_expand_beam_nn, 4, std::mem::size_of::<u32>(), &f_u32 as *const _ as *const c_void);
                    let local: usize = 128;
                    let global: usize = ((n_cand + local - 1) / local) * local;
                    let e = (self.api.clEnqueueNDRangeKernel)(
                        self.queue,
                        self.k_expand_beam_nn,
                        1,
                        std::ptr::null(),
                        &global,
                        &local,
                        0,
                        std::ptr::null(),
                        std::ptr::null_mut(),
                    );
                    (self.api.clFinish)(self.queue);
                    e
                };
                if err != 0 {
                    release_all();
                    return Err(format!("expand_beam_nn_sim err={}", err));
                }
                total_gpu_evals += n_cand as u64;
                total_kernel_launches += 1;

                if let Err(e) = self.read_buf(b_meta, &mut host_meta[..n_cand]) {
                    release_all();
                    return Err(e);
                }
                if prior_w > 0.0 {
                    if let Err(e) = self.read_buf(b_parent_probs, &mut host_parent_probs[..frontier_len * GPU_NUM_OPS]) {
                        release_all();
                        return Err(e);
                    }
                }

                // Compact valid non-finished child indices for 100%-lockstep NN Value scoring!
                eval_indices.clear();
                for idx in 0..n_cand {
                    let m = host_meta[idx];
                    if m.valid != 0 && m.finished == 0 {
                        eval_indices.push(idx as u32);
                    }
                }

                if !eval_indices.is_empty() && blend > 0.0 {
                    let eval_n = eval_indices.len();
                    let eval_u32 = eval_n as u32;
                    if let Err(e) = self.write_buf(b_eval_idx, &eval_indices) {
                        release_all();
                        return Err(e);
                    }
                    let err = unsafe {
                        (self.api.clSetKernelArg)(self.k_nn_eval, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 1, std::mem::size_of::<ClMem>(), &weights.b_state_w as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 2, std::mem::size_of::<ClMem>(), &b_film as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 3, std::mem::size_of::<ClMem>(), &b_children as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 4, std::mem::size_of::<ClMem>(), &b_eval_idx as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 5, std::mem::size_of::<f64>(), &auto_scale as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 6, std::mem::size_of::<ClMem>(), &b_eval_vals as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 7, std::mem::size_of::<ClMem>(), &b_eval_probs as *const _ as *const c_void);
                        (self.api.clSetKernelArg)(self.k_nn_eval, 8, std::mem::size_of::<u32>(), &eval_u32 as *const _ as *const c_void);
                        let local: usize = 64;
                        let global: usize = ((eval_n + local - 1) / local) * local;
                        let e = (self.api.clEnqueueNDRangeKernel)(
                            self.queue,
                            self.k_nn_eval,
                            1,
                            std::ptr::null(),
                            &global,
                            &local,
                            0,
                            std::ptr::null(),
                            std::ptr::null_mut(),
                        );
                        (self.api.clFinish)(self.queue);
                        e
                    };
                    if err != 0 {
                        release_all();
                        return Err(format!("nn_eval_states(children) err={}", err));
                    }
                    total_kernel_launches += 1;
                    if let Err(e) = self.read_buf(b_eval_vals, &mut host_eval_vals[..eval_n]) {
                        release_all();
                        return Err(e);
                    }
                    for (k, &cidx_u32) in eval_indices.iter().enumerate() {
                        let cidx = cidx_u32 as usize;
                        let heur = host_meta[cidx].score;
                        let nn_total = host_meta[cidx].total_damage
                            + (host_eval_vals[k] as f64).max(-0.5) * auto_scale;
                        let mut combined = blend * nn_total + (1.0 - blend) * heur;
                        if prior_w > 0.0 {
                            let pr = (host_parent_probs[cidx] as f64).clamp(1e-4, 1.0);
                            combined += prior_w * auto_scale * pr.ln();
                        }
                        host_meta[cidx].score = combined;
                    }
                }

                // Classify valid children
                let mut stay_cands: Vec<(usize, f64, f64, u64)> = Vec::new();
                let mut promote_cands: Vec<(usize, usize, f64, f64, u64)> = Vec::new();

                for idx in 0..n_cand {
                    let m = host_meta[idx];
                    if m.valid == 0 {
                        continue;
                    }
                    if m.finished != 0 {
                        let p_idx = idx / GPU_NUM_OPS;
                        let op = (idx % GPU_NUM_OPS) as u8;
                        let nid = op_arena.len() as u32;
                        op_arena.push((frontier_node_ids[p_idx], op));
                        finished_top.push((m.total_damage, nid));
                    } else if m.total_av >= target_av - 1e-9 {
                        let nb = ((m.total_av / bucket_size).floor() as usize)
                            .min(num_buckets - 1)
                            .max(b + 1);
                        promote_cands.push((idx, nb, m.score, m.total_damage, m.dedup_hash));
                    } else {
                        stay_cands.push((idx, m.score, m.total_damage, m.dedup_hash));
                    }
                }

                if !promote_cands.is_empty() {
                    let mut by_b: HashMap<usize, Vec<(usize, f64, f64, u64)>> = HashMap::new();
                    for (cidx, nb, sc, dmg, h) in promote_cands {
                        by_b.entry(nb).or_default().push((cidx, sc, dmg, h));
                    }
                    let mut pull_indices: Vec<u32> = Vec::new();
                    let mut pull_meta: Vec<(usize, u32, f64, f64, u64)> = Vec::new();
                    for (nb, mut list) in by_b {
                        let kept = select_top_indices(&mut list, bw);
                        for (cidx, sc, dmg, h) in kept {
                            let p_idx = cidx / GPU_NUM_OPS;
                            let op = (cidx % GPU_NUM_OPS) as u8;
                            let nid = op_arena.len() as u32;
                            op_arena.push((frontier_node_ids[p_idx], op));
                            pull_indices.push(cidx as u32);
                            pull_meta.push((nb, nid, sc, dmg, h));
                        }
                    }
                    if !pull_indices.is_empty() {
                        let cnt = pull_indices.len();
                        if let Err(e) = self.write_buf(b_bucket_gather_idx, &pull_indices) {
                            release_all();
                            return Err(e);
                        }
                        if let Err(e) = self.launch_gather(b_children, b_bucket_gather_idx, b_bucket_out, cnt) {
                            release_all();
                            return Err(e);
                        }
                        let mut pulled = vec![init_state; cnt];
                        if let Err(e) = self.read_buf(b_bucket_out, &mut pulled) {
                            release_all();
                            return Err(e);
                        }
                        for (i, (nb, nid, sc, dmg, h)) in pull_meta.into_iter().enumerate() {
                            bucket_states[nb].push((pulled[i], nid, sc, dmg, h));
                            if bucket_states[nb].len() > bw * 3 {
                                bucket_states[nb].sort_by(|a, b| {
                                    b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)
                                });
                                bucket_states[nb].truncate(bw * 2);
                            }
                        }
                    }
                }

                let kept_stay = select_top_indices(&mut stay_cands, bw);
                if kept_stay.is_empty() {
                    frontier_len = 0;
                    break;
                }
                let mut gather_idx: Vec<u32> = Vec::with_capacity(kept_stay.len());
                let mut next_node_ids: Vec<u32> = Vec::with_capacity(kept_stay.len());
                for (cidx, _sc, _dmg, _h) in kept_stay {
                    let p_idx = cidx / GPU_NUM_OPS;
                    let op = (cidx % GPU_NUM_OPS) as u8;
                    let nid = op_arena.len() as u32;
                    op_arena.push((frontier_node_ids[p_idx], op));
                    gather_idx.push(cidx as u32);
                    next_node_ids.push(nid);
                }
                frontier_len = gather_idx.len();
                frontier_node_ids = next_node_ids;
                if let Err(e) = self.write_buf(b_gather_idx, &gather_idx) {
                    release_all();
                    return Err(e);
                }
                if let Err(e) = self.launch_gather(b_children, b_gather_idx, b_parents, frontier_len) {
                    release_all();
                    return Err(e);
                }
            }

            if finished_top.len() > 256 {
                finished_top.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                finished_top.truncate(64);
            }
        }

        release_all();

        finished_top.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        finished_top.truncate(24);

        let mut best_cpu_sim = replay_ops(gd, fsr, cfg, &best_auto_ops).unwrap_or_else(|_| {
            let mut s = init_cpu.clone();
            s.run_auto();
            s
        });
        let mut best_cpu_dmg = best_cpu_sim.total_damage.max(best_auto_dmg);
        let mut best_ops = best_auto_ops;
        let mut best_gpu_reported = 0.0f64;
        let mut max_parity_err = 0.0f64;
        let mut verified_count = 0usize;
        let mut top_verified: Vec<(f64, Vec<CombatOp>)> = Vec::new();

        for &(gpu_dmg, nid) in &finished_top {
            let ops = reconstruct_ops(&op_arena, nid);
            if let Ok(cpu_sim) = replay_ops(gd, fsr, cfg, &ops) {
                verified_count += 1;
                let rel_err = if cpu_sim.total_damage > 1.0 {
                    ((gpu_dmg - cpu_sim.total_damage) / cpu_sim.total_damage).abs()
                } else {
                    0.0
                };
                if rel_err > max_parity_err {
                    max_parity_err = rel_err;
                }
                top_verified.push((cpu_sim.total_damage, ops.clone()));
                if cpu_sim.total_damage > best_cpu_dmg {
                    best_cpu_dmg = cpu_sim.total_damage;
                    best_gpu_reported = gpu_dmg;
                    best_ops = ops;
                    best_cpu_sim = cpu_sim;
                }
            }
        }
        if best_gpu_reported == 0.0 && !finished_top.is_empty() {
            best_gpu_reported = finished_top[0].0;
        }
        let _ = best_auto_dmg;

        let stats = GpuBeamStats {
            device_name: self.info.device_name.clone(),
            beam_width: bw,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
            total_gpu_evals,
            total_kernel_launches,
            verified_top_candidates: verified_count,
            best_gpu_damage: best_gpu_reported,
            best_cpu_verified_damage: best_cpu_dmg,
            max_rel_parity_error: max_parity_err,
        };
        Ok((best_cpu_dmg, best_ops, best_cpu_sim, stats, top_verified))
    }

    pub fn nn_policy_rollout(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        weights: &GpuNnWeights,
        seed_ops: &[CombatOp],
        num_rollouts: usize,
        rng_seed: u64,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, f64), String> {
        let (dmg, ops, sim, ms, _) = self.nn_policy_rollout_with_samples(
            gd,
            fsr,
            cfg,
            weights,
            seed_ops,
            num_rollouts,
            rng_seed,
            16,
            0,
        )?;
        Ok((dmg, ops, sim, ms))
    }

    /// Lockstep multi-temperature NN Policy Rollouts (zero host-device sync across all 220 steps!).
    pub fn nn_policy_rollout_with_samples(
        &self,
        gd: &Arc<GameData>,
        fsr: &FreesrRoot,
        cfg: &SimConfig,
        weights: &GpuNnWeights,
        seed_ops: &[CombatOp],
        num_rollouts: usize,
        rng_seed: u64,
        num_elite: usize,
        num_explore: usize,
    ) -> Result<(f64, Vec<CombatOp>, BattleSim, f64, Vec<(f64, Vec<CombatOp>, bool)>), String> {
        let t0 = std::time::Instant::now();
        let auto_scale = canonical_auto_scale(gd, fsr, cfg)?;
        let init_cpu = BattleSim::new_shared(Arc::clone(gd), fsr, cfg.clone())?;
        let params = pack_team_params(&init_cpu);
        let init_state = pack_sim_state(&init_cpu);

        let team_feats = crate::nn::extract_team_features(&params, auto_scale);
        let film = weights.model.encode_team(&team_feats);

        let seed_gpu: Vec<u8> = seed_ops.iter().map(combat_op_to_gpu_op).collect();
        let max_ops: usize = 256;
        let max_steps: u32 = 220;
        let mut seed_padded = vec![GPU_OP_STEP; max_ops];
        let seed_len = seed_gpu.len().min(max_ops);
        seed_padded[..seed_len].copy_from_slice(&seed_gpu[..seed_len]);

        let n = num_rollouts.max(64);
        let n_u32 = n as u32;
        let sl_u32 = seed_len as u32;

        let b_params = self.alloc_ro(std::slice::from_ref(&params))?;
        let b_init = self.alloc_ro(std::slice::from_ref(&init_state))?;
        let b_film = self.alloc_ro(&film)?;
        let b_seed = self.alloc_ro(&seed_padded)?;
        let b_states = self.alloc_rw(n * std::mem::size_of::<GpuSimState>())?;
        let b_rng = self.alloc_rw(n * std::mem::size_of::<u64>())?;
        let b_split = self.alloc_rw(n * std::mem::size_of::<u32>())?;
        let b_wlen = self.alloc_rw(n * std::mem::size_of::<u32>())?;
        let b_scur = self.alloc_rw(n * std::mem::size_of::<u32>())?;
        let b_out_ops = self.alloc_rw(n * max_ops)?;
        let b_out_lens = self.alloc_rw(n * std::mem::size_of::<u32>())?;
        let b_out_dmg = self.alloc_rw(n * std::mem::size_of::<f64>())?;
        let b_id_idx = self.alloc_rw(n * std::mem::size_of::<u32>())?;
        let b_vals = self.alloc_rw(n * std::mem::size_of::<f32>())?;
        let b_probs = self.alloc_rw(n * GPU_NUM_OPS * std::mem::size_of::<f32>())?;

        let release_all = || {
            self.release(b_params);
            self.release(b_init);
            self.release(b_film);
            self.release(b_seed);
            self.release(b_states);
            self.release(b_rng);
            self.release(b_split);
            self.release(b_wlen);
            self.release(b_scur);
            self.release(b_out_ops);
            self.release(b_out_lens);
            self.release(b_out_dmg);
            self.release(b_id_idx);
            self.release(b_vals);
            self.release(b_probs);
        };

        let local: usize = 64;
        let global: usize = ((n + local - 1) / local) * local;

        // 1. Initialize N rollout slots in VRAM
        let init_err = unsafe {
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 0, std::mem::size_of::<ClMem>(), &b_init as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 1, std::mem::size_of::<u64>(), &rng_seed as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 2, std::mem::size_of::<u32>(), &sl_u32 as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 3, std::mem::size_of::<ClMem>(), &b_states as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 4, std::mem::size_of::<ClMem>(), &b_rng as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 5, std::mem::size_of::<ClMem>(), &b_split as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 6, std::mem::size_of::<ClMem>(), &b_wlen as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 7, std::mem::size_of::<ClMem>(), &b_scur as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 8, std::mem::size_of::<ClMem>(), &b_out_lens as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 9, std::mem::size_of::<ClMem>(), &b_out_dmg as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 10, std::mem::size_of::<ClMem>(), &b_id_idx as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_init, 11, std::mem::size_of::<u32>(), &n_u32 as *const _ as *const c_void);
            (self.api.clEnqueueNDRangeKernel)(
                self.queue,
                self.k_nn_rollout_init,
                1,
                std::ptr::null(),
                &global,
                &local,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            )
        };
        if init_err != 0 {
            release_all();
            return Err(format!("nn_rollout_init err={}", init_err));
        }

        // Bind invariant kernel args once outside the step loop
        unsafe {
            (self.api.clSetKernelArg)(self.k_nn_eval, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 1, std::mem::size_of::<ClMem>(), &weights.b_state_w as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 2, std::mem::size_of::<ClMem>(), &b_film as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 3, std::mem::size_of::<ClMem>(), &b_states as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 4, std::mem::size_of::<ClMem>(), &b_id_idx as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 5, std::mem::size_of::<f64>(), &auto_scale as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 6, std::mem::size_of::<ClMem>(), &b_vals as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 7, std::mem::size_of::<ClMem>(), &b_probs as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_eval, 8, std::mem::size_of::<u32>(), &n_u32 as *const _ as *const c_void);

            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 0, std::mem::size_of::<ClMem>(), &b_params as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 1, std::mem::size_of::<ClMem>(), &b_states as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 2, std::mem::size_of::<ClMem>(), &b_probs as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 3, std::mem::size_of::<ClMem>(), &b_rng as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 4, std::mem::size_of::<ClMem>(), &b_seed as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 5, std::mem::size_of::<u32>(), &sl_u32 as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 6, std::mem::size_of::<ClMem>(), &b_split as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 7, std::mem::size_of::<ClMem>(), &b_wlen as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 8, std::mem::size_of::<ClMem>(), &b_scur as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 9, std::mem::size_of::<ClMem>(), &b_out_ops as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 10, std::mem::size_of::<ClMem>(), &b_out_lens as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 11, std::mem::size_of::<ClMem>(), &b_out_dmg as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_nn_rollout_step, 13, std::mem::size_of::<u32>(), &n_u32 as *const _ as *const c_void);
        }

        // 2. Enqueue all lockstep [nn_eval_states -> nn_rollout_step_apply] steps without host sync!
        for step in 0..max_steps {
            let err1 = unsafe {
                (self.api.clEnqueueNDRangeKernel)(
                    self.queue,
                    self.k_nn_eval,
                    1,
                    std::ptr::null(),
                    &global,
                    &local,
                    0,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                )
            };
            if err1 != 0 {
                release_all();
                return Err(format!("nn_eval_states(rollout step {}) err={}", step, err1));
            }
            let err2 = unsafe {
                (self.api.clSetKernelArg)(self.k_nn_rollout_step, 12, std::mem::size_of::<u32>(), &step as *const _ as *const c_void);
                (self.api.clEnqueueNDRangeKernel)(
                    self.queue,
                    self.k_nn_rollout_step,
                    1,
                    std::ptr::null(),
                    &global,
                    &local,
                    0,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                )
            };
            if err2 != 0 {
                release_all();
                return Err(format!("nn_rollout_step_apply(step {}) err={}", step, err2));
            }
        }
        unsafe {
            (self.api.clFinish)(self.queue);
        }

        let mut dmgs = vec![0.0f64; n];
        if let Err(e) = self.read_buf(b_out_dmg, &mut dmgs) {
            release_all();
            return Err(e);
        }

        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| dmgs[b].partial_cmp(&dmgs[a]).unwrap_or(std::cmp::Ordering::Equal));
        let elite_take = num_elite.min(n).max(1);
        let mut picked_indices: Vec<(usize, bool)> = Vec::with_capacity(elite_take + num_explore);
        for &idx in order.iter().take(elite_take) {
            picked_indices.push((idx, true));
        }
        if num_explore > 0 && n > elite_take {
            let span = n - elite_take;
            for k in 0..num_explore {
                let pos = elite_take + ((k * span) / num_explore.max(1)).min(span - 1);
                picked_indices.push((order[pos], false));
            }
        }

        let mut all_ops = vec![0u8; n * max_ops];
        let mut all_lens = vec![0u32; n];
        if let Err(e) = self.read_buf(b_out_ops, &mut all_ops) {
            release_all();
            return Err(e);
        }
        if let Err(e) = self.read_buf(b_out_lens, &mut all_lens) {
            release_all();
            return Err(e);
        }
        release_all();

        let mut best_sim = if !seed_ops.is_empty() {
            replay_ops(gd, fsr, cfg, seed_ops)?
        } else {
            let mut s = init_cpu.clone();
            s.run_auto();
            s
        };
        let mut best_dmg = best_sim.total_damage;
        let mut best_ops = seed_ops.to_vec();
        let mut sampled_trajs: Vec<(f64, Vec<CombatOp>, bool)> = Vec::with_capacity(picked_indices.len());

        for (idx, is_elite) in picked_indices {
            let l = (all_lens[idx] as usize).min(max_ops);
            let ops: Vec<CombatOp> = all_ops[idx * max_ops..idx * max_ops + l]
                .iter()
                .map(|&b| gpu_op_to_combat_op(b))
                .collect();
            if let Ok(sim) = replay_ops(gd, fsr, cfg, &ops) {
                sampled_trajs.push((sim.total_damage, ops.clone(), is_elite));
                if sim.total_damage > best_dmg {
                    best_dmg = sim.total_damage;
                    best_ops = ops;
                    best_sim = sim;
                }
            }
        }

        Ok((
            best_dmg,
            best_ops,
            best_sim,
            t0.elapsed().as_secs_f64() * 1000.0,
            sampled_trajs,
        ))
    }

    fn launch_gather(
        &self,
        src: ClMem,
        indices: ClMem,
        dst: ClMem,
        count: usize,
    ) -> Result<(), String> {
        let cnt_u32 = count as u32;
        unsafe {
            (self.api.clSetKernelArg)(self.k_gather_states, 0, std::mem::size_of::<ClMem>(), &src as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_gather_states, 1, std::mem::size_of::<ClMem>(), &indices as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_gather_states, 2, std::mem::size_of::<ClMem>(), &dst as *const _ as *const c_void);
            (self.api.clSetKernelArg)(self.k_gather_states, 3, std::mem::size_of::<u32>(), &cnt_u32 as *const _ as *const c_void);
            let local: usize = 64;
            let global: usize = ((count + local - 1) / local) * local;
            let err = (self.api.clEnqueueNDRangeKernel)(
                self.queue,
                self.k_gather_states,
                1,
                std::ptr::null(),
                &global,
                &local,
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if err != 0 {
                return Err(format!("gather_states err={}", err));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct GpuBeamStats {
    pub device_name: String,
    pub beam_width: usize,
    pub elapsed_ms: f64,
    pub total_gpu_evals: u64,
    pub total_kernel_launches: u32,
    pub verified_top_candidates: usize,
    pub best_gpu_damage: f64,
    pub best_cpu_verified_damage: f64,
    pub max_rel_parity_error: f64,
}

// ── Packing BattleSim -> GpuTeamParams & GpuSimState ──

fn char_idx(cid: &str) -> i32 {
    match cid {
        ID_ELLEN => 0,
        ID_ASTRA => 1,
        ID_ROBINS => 2,
        ID_HUOHUO => 3,
        ID_ROBINS_SERVANT => 4,
        _ => -1,
    }
}

fn relic_param(gd: &GameData, set_id: &str, pcs: &str, idx: usize, def: f64) -> f64 {
    gd.relic_sets
        .get(set_id)
        .and_then(|rs| rs.effects.get(pcs))
        .and_then(|v| v.get(idx))
        .copied()
        .unwrap_or(def)
}

pub fn pack_team_params(sim: &BattleSim) -> GpuTeamParams {
    let gd = sim.gd_arc();
    let cids = [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO];
    let elems = [Element::Ice, Element::Quantum, Element::Wind, Element::Wind];

    let mut p: GpuTeamParams = unsafe { std::mem::zeroed() };

    // Precompute permanent team-wide bonuses from gear_on_battle_start & static gear_refresh_dynamic
    let mut team_cd_perm = 0.0;
    let mut team_atk_perm = 0.0;
    let mut slot0_atk_perm = 0.0;
    let team_dmg_perm = 0.0;

    // Relic 310 (折断的龙骨), 302 (仙舟), 317 (露莎卡), LC 20005 (齐颂), LC 21055 (直到明天的明天)
    let req310 = relic_param(&gd, "310", "2", 1, 0.30);
    let cd310 = relic_param(&gd, "310", "2", 2, 0.10);
    let req302 = relic_param(&gd, "302", "2", 1, 120.0);
    let atk302 = relic_param(&gd, "302", "2", 2, 0.08);
    let atk317 = relic_param(&gd, "317", "2", 1, 0.12);
    let dmg312 = relic_param(&gd, "312", "2", 1, 0.10);

    let mut has_20005 = false;
    let mut has_21055 = false;
    let mut lc20005_atk = 0.0;
    let mut lc21055_dmg = 0.0;
    let mut lc21055_thresh = 0.50;

    for (i, &cid) in cids.iter().enumerate() {
        let b = sim.build(cid);
        if b.relic_sets.get("310").copied().unwrap_or(0) >= 2 && b.out_of_combat_panel.effect_res >= req310 {
            team_cd_perm += cd310;
        }
        if b.relic_sets.get("302").copied().unwrap_or(0) >= 2 && b.out_of_combat_panel.spd >= req302 {
            team_atk_perm += atk302;
        }
        if i != 0 && b.relic_sets.get("317").copied().unwrap_or(0) >= 2 {
            slot0_atk_perm += atk317;
        }
        if !has_20005 && b.lightcone_id == "20005" {
            has_20005 = true;
            lc20005_atk = b.lightcone_params.first().copied().unwrap_or(0.12);
        }
        if !has_21055 && b.lightcone_id == "21055" {
            has_21055 = true;
            lc21055_thresh = b.lightcone_params.get(1).copied().unwrap_or(0.50);
            lc21055_dmg = b.lightcone_params.get(2).copied().unwrap_or(0.20);
        }
    }
    team_atk_perm += lc20005_atk;
    p.has_lc21055 = if has_21055 { 1 } else { 0 };
    p.lc21055_dmg = lc21055_dmg;
    p.lc21055_thresh = lc21055_thresh;

    // RobinS E2 permanent +18% team RES PEN
    let rb_ch = &gd.characters[ID_ROBINS];
    let rb_b = sim.build(ID_ROBINS);
    let rb_e2_pen = if rb_b.rank >= 2 {
        rb_ch.rank_params(2).get(2).copied().unwrap_or(0.18)
    } else {
        0.0
    };

    for (i, &cid) in cids.iter().enumerate() {
        let b = sim.build(cid);
        p.rank[i] = b.rank;
        p.level[i] = b.level;
        p.max_energy[i] = b.max_energy;
        p.lc_id[i] = b.lightcone_id.parse::<u32>().unwrap_or(0);
        for k in 0..4 {
            p.lc_p[i * 4 + k] = b.lightcone_params.get(k).copied().unwrap_or(0.0);
        }

        p.base_hp[i] = b.base_stats.hp_base;
        p.base_atk[i] = b.base_stats.atk_base;
        p.base_def[i] = b.base_stats.def_base;
        p.base_spd[i] = b.base_stats.spd_base;
        p.base_cr[i] = b.base_stats.crit_rate;
        p.base_cd[i] = b.base_stats.crit_dmg;

        let pb = &b.panel_bonus;
        p.st_hp_pct[i] = pb.hp_pct;
        p.st_hp_flat[i] = pb.hp_flat;
        p.st_atk_pct[i] = pb.atk_pct + team_atk_perm + if i == 0 { slot0_atk_perm } else { 0.0 };
        p.st_atk_flat[i] = pb.atk_flat;
        p.st_spd_pct[i] = pb.spd_pct;
        p.st_spd_flat[i] = pb.spd_flat;
        p.st_cr[i] = pb.crit_rate;
        p.st_cd[i] = pb.crit_dmg + team_cd_perm;
        p.st_dmg[i] = pb.dmg_bonus + team_dmg_perm;
        p.st_elem_dmg[i] = pb.elem_dmg.get(&elems[i]).copied().unwrap_or(0.0);
        p.st_basic_dmg[i] = pb.basic_dmg_bonus;
        p.st_skill_dmg[i] = pb.skill_dmg_bonus;
        p.st_ultra_dmg[i] = pb.ultra_dmg_bonus;
        p.st_fua_dmg[i] = pb.fua_dmg_bonus;
        p.st_be[i] = pb.break_effect;
        p.st_err[i] = pb.energy_regen;
        p.st_res_pen[i] = pb.res_pen + rb_e2_pen;
        p.st_def_ig_all[i] = pb.def_ignore_all;
        p.st_def_ig_basic[i] = pb.def_ignore_basic;
        p.st_def_ig_ultra[i] = pb.def_ignore_ultra;
        p.st_def_pct[i] = pb.def_pct;
        p.st_def_flat[i] = pb.def_flat;
        p.st_out_heal[i] = pb.outgoing_heal;

        // Bake static battle-start relic bonuses matching gear.rs
        if b.relic_sets.get("108").copied().unwrap_or(0) >= 4 {
            let mut ig = relic_param(&gd, "108", "4", 0, 0.10);
            let has_quantum_weak = sim.config.all_weakness
                || sim.enemies.iter().any(|e| e.is_weak_to(Element::Quantum));
            if has_quantum_weak {
                ig += relic_param(&gd, "108", "4", 1, 0.10);
            }
            p.st_def_ig_all[i] += ig;
        }
        if b.relic_sets.get("130").copied().unwrap_or(0) >= 4 {
            let spd = b.out_of_combat_panel.spd;
            if spd >= relic_param(&gd, "130", "4", 1, 160.0) {
                p.st_cr[i] += relic_param(&gd, "130", "4", 3, 0.18);
            } else if spd >= relic_param(&gd, "130", "4", 0, 120.0) {
                p.st_cr[i] += relic_param(&gd, "130", "4", 2, 0.10);
            }
        }
        if b.relic_sets.get("328").copied().unwrap_or(0) >= 2 {
            let th = relic_param(&gd, "328", "2", 0, 200.0);
            let per = relic_param(&gd, "328", "2", 1, 0.002);
            let cap = relic_param(&gd, "328", "2", 2, 0.32);
            if b.max_energy >= th {
                p.st_dmg[i] += ((b.max_energy - th) * per).min(cap);
            }
        }
        if b.relic_sets.get("134").copied().unwrap_or(0) >= 4 {
            p.st_basic_dmg[i] += relic_param(&gd, "134", "4", 0, 0.36);
        }
        if b.relic_sets.get("102").copied().unwrap_or(0) >= 4 {
            p.st_spd_pct[i] += relic_param(&gd, "102", "4", 0, 0.06);
            p.st_basic_dmg[i] += relic_param(&gd, "102", "4", 1, 0.10);
        }
        if b.relic_sets.get("122").copied().unwrap_or(0) >= 4 {
            let v = relic_param(&gd, "122", "4", 0, 0.20);
            p.st_skill_dmg[i] += v;
            p.st_ultra_dmg[i] += v;
        }
        if b.relic_sets.get("309").copied().unwrap_or(0) >= 2
            && b.out_of_combat_panel.crit_rate >= relic_param(&gd, "309", "2", 1, 0.70)
        {
            let d = relic_param(&gd, "309", "2", 2, 0.20);
            p.st_basic_dmg[i] += d;
            p.st_skill_dmg[i] += d;
        }
        if b.relic_sets.get("319").copied().unwrap_or(0) >= 2
            && b.out_of_combat_panel.hp >= relic_param(&gd, "319", "2", 1, 5000.0)
        {
            p.st_cd[i] += relic_param(&gd, "319", "2", 2, 0.28);
        }
        // Relic 312 (Penacony): same-element ally DMG +10%
        for (j, &other_cid) in cids.iter().enumerate() {
            if j != i
                && sim.build(other_cid).relic_sets.get("312").copied().unwrap_or(0) >= 2
                && elems[j] == elems[i]
            {
                p.st_dmg[i] += dmg312;
            }
        }

        // Dynamic relic mask
        let mut mask = 0u32;
        if b.relic_sets.get("134").copied().unwrap_or(0) >= 4 { mask |= 1 << 0; }
        if b.relic_sets.get("110").copied().unwrap_or(0) >= 4 { mask |= 1 << 1; }
        if b.relic_sets.get("114").copied().unwrap_or(0) >= 4 { mask |= 1 << 2; }
        if b.relic_sets.get("125").copied().unwrap_or(0) >= 4 { mask |= 1 << 3; }
        if b.relic_sets.get("127").copied().unwrap_or(0) >= 4 { mask |= 1 << 4; }
        if b.relic_sets.get("323").copied().unwrap_or(0) >= 2 { mask |= 1 << 5; }
        if b.relic_sets.get("301").copied().unwrap_or(0) >= 2 { mask |= 1 << 6; }
        if b.relic_sets.get("311").copied().unwrap_or(0) >= 2 { mask |= 1 << 7; }
        if b.relic_sets.get("318").copied().unwrap_or(0) >= 2 { mask |= 1 << 8; }
        if b.relic_sets.get("104").copied().unwrap_or(0) >= 4 { mask |= 1 << 9; }
        if b.relic_sets.get("121").copied().unwrap_or(0) >= 4 { mask |= 1 << 10; }
        if b.relic_sets.get("308").copied().unwrap_or(0) >= 2 { mask |= 1 << 11; }
        if b.relic_sets.get("302").copied().unwrap_or(0) >= 2 { mask |= 1 << 12; }
        if b.relic_sets.get("108").copied().unwrap_or(0) >= 4 { mask |= 1 << 13; }
        p.relic_mask[i] = mask;
    }

    // RobinS permanent A6 +50% CR on RobinS itself
    let rb_a6_cr = rb_ch.trace_params("point08").first().copied().unwrap_or(0.50);
    p.st_cr[2] += rb_a6_cr;

    // Servant inherited base + static bonuses (exact official HSR Memosprite rule!)
    let p_rb_tal = rb_ch.skill_params("151204", rb_b.skill_levels.talent);
    let hp_inh = p_rb_tal.first().copied().unwrap_or(0.70);
    let spd_inh = p_rb_tal.get(1).copied().unwrap_or(1.80);
    p.serv_base_hp = rb_b.base_stats.hp_base * hp_inh;
    p.serv_st_hp_pct = rb_b.panel_bonus.hp_pct;
    p.serv_st_hp_flat = rb_b.panel_bonus.hp_flat * hp_inh;
    p.serv_base_atk = rb_b.base_stats.atk_base;
    p.serv_st_atk_pct = rb_b.panel_bonus.atk_pct + team_atk_perm;
    p.serv_st_atk_flat = rb_b.panel_bonus.atk_flat;
    p.serv_base_spd = rb_b.base_stats.spd_base * spd_inh;
    p.serv_st_spd_pct = rb_b.panel_bonus.spd_pct;
    p.serv_st_spd_flat = rb_b.panel_bonus.spd_flat * spd_inh;
    p.serv_st_cr = rb_b.base_stats.crit_rate + rb_b.panel_bonus.crit_rate + rb_a6_cr;
    p.serv_st_cd = rb_b.base_stats.crit_dmg + rb_b.panel_bonus.crit_dmg + team_cd_perm;
    if rb_b.relic_sets.get("319").copied().unwrap_or(0) >= 2
        && rb_b.out_of_combat_panel.hp >= relic_param(&gd, "319", "2", 1, 5000.0)
    {
        p.serv_st_cd += relic_param(&gd, "319", "2", 2, 0.28);
    }
    p.serv_st_dmg = rb_b.panel_bonus.dmg_bonus + team_dmg_perm;
    // Penacony Wind ally (Huohuo) buffs Servant too
    if sim.build(ID_HUOHUO).relic_sets.get("312").copied().unwrap_or(0) >= 2 {
        p.serv_st_dmg += dmg312;
    }
    p.serv_st_elem_dmg = rb_b.panel_bonus.elem_dmg.get(&Element::Wind).copied().unwrap_or(0.0);
    p.serv_st_be = rb_b.panel_bonus.break_effect;
    p.serv_st_res_pen = rb_e2_pen;
    p.serv_st_def_ig_all = 0.0;
    p.serv_base_def = rb_b.base_stats.def_base;
    p.serv_st_def_pct = rb_b.panel_bonus.def_pct;
    p.serv_st_def_flat = rb_b.panel_bonus.def_flat;

    // Ellen skill/trace/rank params
    let el_ch = &gd.characters[ID_ELLEN];
    let el_b = sim.build(ID_ELLEN);
    p.ellen_basic_mult = el_ch.skill_params("151401", el_b.skill_levels.basic).first().copied().unwrap_or(1.0);
    let ep2 = el_ch.skill_params("151402", el_b.skill_levels.skill);
    p.ellen_skill_main = ep2.first().copied().unwrap_or(4.0);
    p.ellen_skill_adj = ep2.get(1).copied().unwrap_or(2.4);
    p.ellen_skill_charge = ep2.get(2).copied().unwrap_or(1.0) as u32;
    p.ellen_skill_vuln = ep2.get(4).copied().unwrap_or(0.20);
    let ep8 = el_ch.skill_params("151408", el_b.skill_levels.basic);
    p.ellen_eb_main = ep8.first().copied().unwrap_or(4.0);
    p.ellen_eb_adj = ep8.get(1).copied().unwrap_or(2.4);
    p.ellen_eb_bounce = ep8.get(2).copied().unwrap_or(2.0);
    let ep3 = el_ch.skill_params("151403", el_b.skill_levels.ultra);
    p.ellen_ult_aoe = ep3.first().copied().unwrap_or(4.0);
    p.ellen_ult_mark = ep3.get(1).copied().unwrap_or(2.4);
    p.ellen_shark_mult = el_ch.skill_params("151404", el_b.skill_levels.talent).get(1).copied().unwrap_or(6.0);
    let ea2 = el_ch.trace_params("point06");
    p.ellen_a2_cd = ea2.first().copied().unwrap_or(0.64);
    p.ellen_a2_dmg = ea2.get(1).copied().unwrap_or(0.48);
    let ea4 = el_ch.trace_params("point07");
    p.ellen_a4_pull = ea4.get(1).copied().unwrap_or(0.10);
    p.ellen_a4_max_pulls = ea4.get(2).copied().unwrap_or(2.0) as u32;
    let er1 = el_ch.rank_params(1);
    p.ellen_e1_adv = er1.first().copied().unwrap_or(0.25);
    p.ellen_e1_turn_charge = er1.get(1).copied().unwrap_or(4.0) as u32;
    p.ellen_e1_pen = er1.get(2).copied().unwrap_or(0.20);
    let er2 = el_ch.rank_params(2);
    p.ellen_e2_shark_charge = er2.first().copied().unwrap_or(1.0) as u32;
    p.ellen_e2_cdmg = er2.get(1).copied().unwrap_or(0.40);
    p.ellen_e4_defig = el_ch.rank_params(4).first().copied().unwrap_or(0.24);
    let er6 = el_ch.rank_params(6);
    p.ellen_e6_max_stacks = er6.get(1).copied().unwrap_or(2.0) as u32;
    p.ellen_e6_charge = er6.get(2).copied().unwrap_or(6.0) as u32;
    p.ellen_e6_pen = er6.get(3).copied().unwrap_or(0.20);

    // Astra params
    let as_ch = &gd.characters[ID_ASTRA];
    let as_b = sim.build(ID_ASTRA);
    p.astra_basic_mult = as_ch.skill_params("151501", as_b.skill_levels.basic).first().copied().unwrap_or(1.0);
    let mut as_eb = as_ch.skill_params("151508", as_b.skill_levels.basic).first().copied().unwrap_or(1.6);
    if as_b.rank >= 4 {
        as_eb *= 1.0 + as_ch.rank_params(4).get(1).copied().unwrap_or(0.60);
    }
    p.astra_eb_mult = as_eb;
    let ap12 = as_ch.skill_params("151512", as_b.skill_levels.basic);
    p.astra_dance_main = ap12.first().copied().unwrap_or(1.8);
    p.astra_dance_adj = ap12.get(1).copied().unwrap_or(0.9);
    let ap3 = as_ch.skill_params("151503", as_b.skill_levels.ultra);
    let mut as_um = ap3.first().copied().unwrap_or(3.2);
    if as_b.rank >= 4 {
        as_um *= 1.0 + as_ch.rank_params(4).first().copied().unwrap_or(1.0);
    }
    p.astra_ult_mult = as_um;
    p.astra_ult_dur = ap3.get(1).copied().unwrap_or(4.0) as u32;
    p.astra_ult_vuln = ap3.get(2).copied().unwrap_or(0.32);
    p.astra_ult_pursued = ap3.get(3).copied().unwrap_or(0.40);
    let ap2 = as_ch.skill_params("151502", as_b.skill_levels.skill);
    let mut sk2_r = ap2.first().copied().unwrap_or(0.24);
    if as_b.rank >= 2 {
        sk2_r += as_ch.rank_params(2).first().copied().unwrap_or(0.12);
    }
    p.astra_sk2_ratio = sk2_r;
    p.astra_sk2_dur = ap2.get(1).copied().unwrap_or(3.0) as u32;
    p.astra_sk2_flat = ap2.get(2).copied().unwrap_or(300.0);
    let ap4 = as_ch.skill_params("151504", as_b.skill_levels.talent);
    p.astra_note_per = ap4.first().copied().unwrap_or(0.05);
    p.astra_note_dur = ap4.get(1).copied().unwrap_or(3.0) as u32;
    p.astra_note_max = ap4.get(2).copied().unwrap_or(10.0) as u32;
    p.astra_a6_dmg = as_ch.trace_params("point08").first().copied().unwrap_or(0.40);
    let aa2 = as_ch.trace_params("point06");
    p.astra_a2_cr = aa2.first().copied().unwrap_or(0.50);
    p.astra_a2_thresh = aa2.get(1).copied().unwrap_or(2000.0);
    p.astra_a2_step = aa2.get(2).copied().unwrap_or(200.0).max(1.0);
    p.astra_a2_cd_step = aa2.get(3).copied().unwrap_or(0.20);
    p.astra_a2_cd_max = aa2.get(4).copied().unwrap_or(2.00);
    p.astra_a4_energy = if as_b.rank >= 1 {
        as_ch.rank_params(1).get(1).copied().unwrap_or(20.0)
    } else {
        as_ch.trace_params("point07").first().copied().unwrap_or(10.0)
    };
    p.astra_e1_true_ratio = as_ch.rank_params(1).first().copied().unwrap_or(0.24);
    p.astra_e2_cd_per = as_ch.rank_params(2).get(1).copied().unwrap_or(0.04);
    p.astra_e2_cd_max = as_ch.rank_params(2).get(2).copied().unwrap_or(0.40);
    p.astra_e6_res_pen = as_ch.rank_params(6).first().copied().unwrap_or(0.20);

    // RobinS params
    p.rb_basic_mult = rb_ch.skill_params("151201", rb_b.skill_levels.basic).first().copied().unwrap_or(0.50);
    let rp3 = rb_ch.skill_params("151203", rb_b.skill_levels.ultra);
    p.rb_ult_adv = rp3.first().copied().unwrap_or(1.0);
    p.rb_ult_guest_hyper = rp3.get(1).copied().unwrap_or(2.0);
    p.rb_ult_sp_pct = rp3.get(2).copied().unwrap_or(0.20);
    p.rb_max_hyper = sim.robins_max_hyper();
    p.rb_fever_def_base = p_rb_tal.get(7).copied().unwrap_or(0.15);
    p.rb_fever_def_per = p_rb_tal.get(8).copied().unwrap_or(0.005);
    let mp3 = rb_ch.memo_params("1151203", rb_b.skill_levels.memo_talent);
    p.rb_fever_dmg_base = mp3.first().copied().unwrap_or(0.60);
    p.rb_fever_dmg_per = mp3.get(1).copied().unwrap_or(0.02);
    p.rb_serv_vuln1 = mp3.get(2).copied().unwrap_or(0.08);
    p.rb_serv_vuln2 = mp3.get(3).copied().unwrap_or(0.12);
    p.rb_serv_vuln3 = mp3.get(4).copied().unwrap_or(0.16);
    p.rb_cd_min_cost = mp3.get(5).copied().unwrap_or(12.0);
    p.rb_cd_spd = mp3.get(8).copied().unwrap_or(140.0);
    p.rb_cd_ratio_cost = mp3.get(9).copied().unwrap_or(0.50);
    let mut sm = rb_ch.memo_params("1151201", rb_b.skill_levels.memo_skill).get(1).copied().unwrap_or(1.50);
    if rb_b.rank >= 6 {
        sm *= 1.0 + rb_ch.rank_params(6).first().copied().unwrap_or(1.0);
    }
    p.rb_serv_mult = sm;
    let ra2 = rb_ch.trace_params("point06");
    p.rb_a2_hp_base = ra2.first().copied().unwrap_or(0.16);
    p.rb_a2_hp_hyper = ra2.get(1).copied().unwrap_or(0.004);
    p.rb_a2_cd_base = ra2.get(2).copied().unwrap_or(0.40);
    p.rb_a2_cd_hyper = ra2.get(3).copied().unwrap_or(0.015);
    p.rb_a4_energy = rb_ch.trace_params("point07").get(1).copied().unwrap_or(3.0);
    p.rb_a6_cr = rb_a6_cr;
    let rr1 = rb_ch.rank_params(1);
    p.rb_e1_base = rr1.first().copied().unwrap_or(0.11);
    p.rb_e1_hyper = rr1.get(1).copied().unwrap_or(0.001);
    p.rb_e1_rec_rate = rr1.get(2).copied().unwrap_or(1.0);
    p.rb_e1_clear = rr1.get(3).copied().unwrap_or(0.50);
    p.rb_e2_extra_hyper = rb_ch.rank_params(2).get(1).copied().unwrap_or(2.0);
    p.rb_e2_res_pen = rb_e2_pen;
    let rr4 = rb_ch.rank_params(4);
    p.rb_e4_hyper = rr4.first().copied().unwrap_or(12.0);
    p.rb_e4_spd_base = rr4.get(1).copied().unwrap_or(0.20);
    p.rb_e4_spd_per = rr4.get(2).copied().unwrap_or(0.005);
    p.rb_exit_adv = rb_ch.memo_params("1151206", rb_b.skill_levels.memo_talent).first().copied().unwrap_or(0.50);
    p.robins_maze_dmg = rb_ch.skill_params("151207", 1).get(1).copied().unwrap_or(0.30);
    p.rb_sk_heal_pct = rb_ch
        .skill_params("151202", rb_b.skill_levels.skill)
        .first()
        .copied()
        .unwrap_or(1.0);

    // Huohuo params
    let hh_ch = &gd.characters[ID_HUOHUO];
    let hh_b = sim.build(ID_HUOHUO);
    p.hh_basic_mult = hh_ch.skill_params("1121701", hh_b.skill_levels.basic).first().copied().unwrap_or(0.50);
    let hp2 = hh_ch.skill_params("1121702", hh_b.skill_levels.skill);
    p.hh_sk_main_pct = hp2.first().copied().unwrap_or(0.24);
    p.hh_sk_main_flat = hp2.get(1).copied().unwrap_or(640.0);
    p.hh_sk_adj_pct = hp2.get(2).copied().unwrap_or(0.192);
    p.hh_sk_adj_flat = hp2.get(3).copied().unwrap_or(512.0);
    let hp3 = hh_ch.skill_params("1121703", hh_b.skill_levels.ultra);
    p.hh_ult_sp_pct = hp3.first().copied().unwrap_or(0.20);
    p.hh_ult_atk_base = hp3.get(1).copied().unwrap_or(0.40);
    p.hh_ult_dur = hp3.get(2).copied().unwrap_or(2.0) as u32;
    let ha4 = hh_ch.trace_params("point07");
    p.hh_ult_sp_thresh = ha4.get(1).copied().unwrap_or(160.0);
    p.hh_ult_atk_extra = ha4.get(2).copied().unwrap_or(0.24);
    p.hh_a6_energy = hh_ch.trace_params("point08").first().copied().unwrap_or(1.0);
    let hp4 = hh_ch.skill_params("1121704", hh_b.skill_levels.talent);
    let hh_base_dp = hp4.first().copied().unwrap_or(3.0) as u32;
    p.hh_dp_pct = hp4.get(2).copied().unwrap_or(0.045);
    p.hh_dp_flat = hp4.get(4).copied().unwrap_or(120.0);
    p.hh_dp_low_thresh = hp4.get(5).copied().unwrap_or(0.50);
    p.hh_dp_dur = hh_base_dp + if hh_b.rank >= 1 { hh_ch.rank_params(1).first().copied().unwrap_or(1.0) as u32 } else { 0 };
    p.hh_e1_heal = hh_ch.rank_params(1).get(1).copied().unwrap_or(0.20);
    p.hh_e1_spd = hh_ch.rank_params(1).get(2).copied().unwrap_or(0.12);
    p.hh_e4_heal = hh_ch.rank_params(4).first().copied().unwrap_or(0.80);
    p.hh_e6_dmg = hh_ch.rank_params(6).first().copied().unwrap_or(0.50);

    // Gear params
    p.relic_134_atk = relic_param(&gd, "134", "4", 1, 0.20);
    p.relic_110_adv = relic_param(&gd, "110", "4", 0, 0.25);
    p.relic_114_spd = relic_param(&gd, "114", "4", 0, 0.12);
    p.relic_125_spd = relic_param(&gd, "125", "4", 0, 0.06);
    p.relic_125_cd = relic_param(&gd, "125", "4", 1, 0.15);
    p.relic_127_hp = relic_param(&gd, "127", "4", 0, 0.24);
    p.relic_127_dmg = relic_param(&gd, "127", "4", 1, 0.15);
    p.relic_323_spd = relic_param(&gd, "323", "2", 1, 0.08);
    p.relic_121_cd = relic_param(&gd, "121", "4", 0, 0.18);
    p.relic_104_cd = relic_param(&gd, "104", "4", 0, 0.25);
    p.relic_301_atk = relic_param(&gd, "301", "2", 2, 0.12);
    p.relic_311_d1 = relic_param(&gd, "311", "2", 3, 0.12);
    p.relic_311_d2 = relic_param(&gd, "311", "2", 4, 0.18);
    p.relic_318_cd = relic_param(&gd, "318", "2", 1, 0.32);

    // Enemy & config
    p.max_av = sim.config.max_av;
    p.enemy_count = sim.enemies.len() as u32;
    p.enemy_level = sim.config.enemy_level;
    p.enemy_max_toughness = sim.config.enemy_toughness;
    p.all_weakness = if sim.config.all_weakness { 1 } else { 0 };
    p.enemy_non_weak_res = sim.config.non_weak_resistance;
    p.enemy_speed = sim.config.enemy_speed;
    p.enemy_preset = match sim.config.enemy_preset {
        crate::types::EnemyPreset::Dummy => 0,
        crate::types::EnemyPreset::BlackTideArcher4032050 => 1,
    };
    p.enemy_is_elite = if sim.enemies.first().map(|e| e.is_elite).unwrap_or(false) {
        1
    } else {
        0
    };
    p.enemy_weak_mask = sim.enemies.first().map(|e| e.weakness_bitmask()).unwrap_or(0x7F);
    p.enemy_base_atk = sim.enemies.first().map(|e| e.base_atk).unwrap_or(0.0);
    p.crit_mode = match sim.config.crit_mode {
        CritMode::Expected => 0,
        CritMode::AlwaysCrit => 1,
        CritMode::SeededRandom => 2,
    };
    match &sim.config.qpq_mode {
        QpqMode::PriorityList(list) => {
            p.qpq_mode = 0;
            for k in 0..3 {
                p.qpq_prio[k] = list
                    .get(k)
                    .map(|s| char_idx(s).max(0) as u32)
                    .unwrap_or(k as u32);
            }
        }
        QpqMode::LowestEnergyRatio => {
            p.qpq_mode = 1;
            p.qpq_prio = [0, 1, 2];
        }
        QpqMode::SeededRandom => {
            p.qpq_mode = 2;
            p.qpq_prio = [0, 1, 2];
        }
    }

    p
}

pub fn pack_sim_state(sim: &BattleSim) -> GpuSimState {
    let mut s: GpuSimState = unsafe { std::mem::zeroed() };
    let cids = [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO];
    let q_ids = [
        ID_ELLEN,
        ID_ASTRA,
        ID_ROBINS,
        ID_HUOHUO,
        ID_SHARKBOO,
        ID_ROBINS_SERVANT,
        ID_ROBINS_COUNTDOWN,
    ];
    let tgt_ids = [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO, ID_ROBINS_SERVANT];

    s.total_av = sim.total_av;
    s.total_damage = sim.total_damage;
    for i in 0..4 {
        s.char_damage[i] = sim.damage_by_char.get(cids[i]).copied().unwrap_or(0.0);
        s.energy[i] = sim.energy(cids[i]);
    }
    for i in 0..7 {
        if let Some(e) = sim.queue.get(q_ids[i]) {
            s.unit_present[i] = if e.paused { 2 } else { 1 };
            s.unit_av[i] = e.current_av;
            s.unit_spd[i] = e.speed;
            if i < 4 {
                s.pending_self_adv[i] = e.pending_self_advance;
            }
        }
    }
    s.enemy_hunt_mark = -1;
    for i in 0..5 {
        s.enemy_frozen_by[i] = -1;
        s.enemy_entangle_by[i] = -1;
    }
    for (i, e) in sim.enemies.iter().enumerate().take(5) {
        s.enemy_toughness[i] = e.current_toughness;
        s.enemy_broken[i] = if e.is_broken { 1 } else { 0 };
        if e.has_ellen_hunt_mark {
            s.enemy_hunt_mark = i as i32;
        }
        if let Some(qe) = sim.queue.get(&e.unit_id) {
            s.enemy_present[i] = if qe.paused { 2 } else { 1 };
            s.enemy_av[i] = qe.current_av;
            s.enemy_spd[i] = qe.speed;
            s.enemy_pending_adv[i] = qe.pending_self_advance;
        }
        s.enemy_atk_down_turns[i] = e.atk_down_turns;
        s.enemy_imprison_spd[i] = if e.imprisoned_spd_down { 1 } else { 0 };
        if let Some(ref cid) = e.frozen_by {
            s.enemy_frozen_by[i] = char_idx(cid);
        }
        if let Some((ref cid, st)) = e.entanglement_by {
            s.enemy_entangle_by[i] = char_idx(cid);
            s.enemy_entangle_stacks[i] = st;
        }
        for w in &e.wind_shear_entries {
            let ci = char_idx(&w.caster_id);
            if (0..4).contains(&ci) {
                s.enemy_wind_stacks[i * 4 + ci as usize] = w.stacks;
                s.enemy_wind_turns[i * 4 + ci as usize] = w.remaining_turns;
            }
        }
        for b in &e.bleed_entries {
            let ci = char_idx(&b.caster_id);
            if (0..4).contains(&ci) {
                s.enemy_bleed_turns[i * 4 + ci as usize] = b.remaining_turns;
            }
        }
        for b in &e.burn_entries {
            let ci = char_idx(&b.caster_id);
            if (0..4).contains(&ci) {
                s.enemy_burn_turns[i * 4 + ci as usize] = b.remaining_turns;
            }
        }
        for b in &e.shock_entries {
            let ci = char_idx(&b.caster_id);
            if (0..4).contains(&ci) {
                s.enemy_shock_turns[i * 4 + ci as usize] = b.remaining_turns;
            }
        }
    }
    for (u, &tid) in tgt_ids.iter().enumerate() {
        s.ally_max_hp[u] = sim.ally_max_hp(tid);
        s.ally_hp[u] = sim.ally_hp(tid);
        s.ally_erosion[u] = sim.ally_erosion(tid);
        s.ally_huanxin[u] = if sim.ally_has_huanxin(tid) { 1 } else { 0 };
    }
    s.cur_attack_hit_enemy_mask = sim.cur_attack_hit_enemy_mask;
    s.cur_attack_entangle_mask = sim.cur_attack_entangle_eligible_mask;
    s.cur_attack_huanxin_used = if sim.cur_attack_huanxin_used { 1 } else { 0 };

    s.sp = sim.sp;
    s.finished = if sim.finished { 1 } else { 0 };
    s.active_turn_owner = sim.active_turn_owner.as_deref().map(char_idx).unwrap_or(-1);
    s.pending_turn_end_owner = sim.pending_turn_end_owner.as_deref().map(char_idx).unwrap_or(-1);
    s.is_extra_turn = if sim.is_extra_turn { 1 } else { 0 };
    s.turn_action_done = if sim.turn_action_done { 1 } else { 0 };
    s.in_normal_turn_action = if sim.in_normal_turn_action { 1 } else { 0 };
    s.pending_actor = sim
        .pending_actor
        .as_ref()
        .map(|(u, _)| char_idx(u))
        .unwrap_or(-1);
    s.extra_len = sim.pending_extra_turns.len().min(4) as u32;
    for i in 0..(s.extra_len as usize) {
        s.extra_queue[i] = char_idx(&sim.pending_extra_turns[i]).max(0) as u32;
    }

    s.rng_state = sim.rng.state;
    s.ellen_charge = sim.ellen.charge_points;
    s.ellen_a4_pulls = sim.ellen.a4_pull_count_this_cycle;
    s.ellen_e6_stacks = sim.ellen.e6_hunt_stacks;
    s.ellen_e2_cdmg = if sim.ellen.has_e2_cdmg_buff { 1 } else { 0 };

    s.astra_sk2_turns = sim.buffs.get("astra_skill02_host", ID_ASTRA).map(|b| b.remaining_turns).unwrap_or(0);
    s.astra_ult_turns = sim.buffs.get("astra_ult_field", ID_ASTRA).map(|b| b.remaining_turns).unwrap_or(0);
    if let Some(mn) = sim.buffs.get("astra_music_note_host", ID_ASTRA) {
        s.astra_note_turns = mn.remaining_turns;
        s.astra_note_stacks = mn.stacks;
    }
    s.astra_ult_count = sim.astra.ult_count;
    s.astra_sk2_atk_cached = sim
        .buffs
        .get("astra_skill02_atk", ID_ELLEN)
        .map(|b| b.bonus_per_stack.atk_convert)
        .unwrap_or(0.0);
    s.astra_a2_cd_cached = sim
        .buffs
        .get("astra_a2_fantasy", ID_ASTRA)
        .map(|b| b.bonus_per_stack.crit_dmg)
        .unwrap_or(0.0);

    s.hyper_value = sim.robins.hyper_value;
    s.e1_recorded_damage = sim.robins.e1_recorded_damage;
    s.rb_servant_alive = if sim.robins.servant_alive { 1 } else { 0 };
    s.rb_member_count = sim.robins.member_count;
    s.rb_in_fever = if sim.robins.in_fever { 1 } else { 0 };
    s.rb_entered_fever_once = if sim.robins.entered_fever_once { 1 } else { 0 };
    s.rb_rhythm_stacks = sim.robins.rhythm_stacks;
    s.rb_a4_used_this_turn = if sim.robins.a4_used_this_turn { 1 } else { 0 };
    s.rb_cur_skill_unit = sim.robins.currently_using_skill.as_deref().map(char_idx).unwrap_or(-1);
    for (i, &tid) in tgt_ids.iter().enumerate() {
        if sim.robins.e2_used_this_turn_by.contains(tid) {
            s.rb_e2_used_mask |= 1 << i;
        }
        if sim.robins.heal_charge_used_this_turn_by.contains(tid) {
            s.rb_heal_used_mask |= 1 << i;
        }
        if let Some(ch) = sim.buffs.get("robins_a2_chord", tid) {
            s.chord_turns[i] = ch.remaining_turns;
            s.chord_skip[i] = if ch.skip_next_end_tick { 1 } else { 0 };
            s.chord_atk[i] = ch.bonus_per_stack.atk_convert;
            s.chord_cdmg[i] = ch.bonus_per_stack.crit_dmg;
        }
        if let Some(b) = sim.buffs.get("lc_24005_dmg", tid) {
            s.lc24005_dmg_turns[i] = b.remaining_turns;
            s.lc24005_dmg_skip[i] = if b.skip_next_end_tick { 1 } else { 0 };
        }
        if let Some(b) = sim.buffs.get("relic_114_spd", tid) {
            s.r114_spd_turns[i] = b.remaining_turns;
            s.r114_spd_skip[i] = if b.skip_next_end_tick { 1 } else { 0 };
        }
    }
    s.rb_guest_target = -1;
    for i in 0..4 {
        if let Some(g) = sim.buffs.get("robins_special_guest", cids[i]) {
            s.rb_guest_target = i as i32;
            s.rb_guest_turns = g.remaining_turns;
        }
        if let Some(m) = sim.buffs.get("robins_maze_dmg", cids[i]) {
            s.rb_maze_turns[i] = m.remaining_turns;
        }
        if let Some(h) = sim.buffs.get("huohuo_ult_atk", cids[i]) {
            s.hh_ult_turns[i] = h.remaining_turns;
            s.hh_ult_skip[i] = if h.skip_next_end_tick { 1 } else { 0 };
        }
        if let Some(h6) = sim.buffs.get("huohuo_e6_dmg", cids[i]) {
            s.hh_e6_turns[i] = h6.remaining_turns;
            s.hh_e6_skip[i] = if h6.skip_next_end_tick { 1 } else { 0 };
        }
        if let Some(b) = sim.buffs.get("relic_134_atk", cids[i]) {
            s.r134_atk_turns[i] = b.remaining_turns;
        }
        if let Some(b) = sim.buffs.get("lc_20019_spd", cids[i]) {
            s.lc20019_turns[i] = b.remaining_turns;
        }
        if let Some(b) = sim.buffs.get("lc_22002_dmg", cids[i]) {
            s.lc22002_turns[i] = b.remaining_turns;
            s.lc22002_skip[i] = if b.skip_next_end_tick { 1 } else { 0 };
        }
        if let Some(b) = sim.buffs.get("lc_22005_atk", cids[i]) {
            s.lc22005_stacks[i] = b.stacks;
        }
        if let Some(b) = sim.buffs.get("relic_104_cd", cids[i]) {
            s.r104_cd_turns[i] = b.remaining_turns;
            s.r104_cd_skip[i] = if b.skip_next_end_tick { 1 } else { 0 };
        }
        s.lc_atk_e_used[i] = sim.lc_attack_energy_used_this_turn.get(cids[i]).copied().unwrap_or(0);
    }

    s.hh_dp_turns = sim.buffs.get("huohuo_divine_provision", ID_HUOHUO).map(|b| b.remaining_turns).unwrap_or(0);
    s.hh_r125_used = if sim.huohuo.relic_125_used_this_turn { 1 } else { 0 };
    s.r125_rain_turns = sim.buffs.get("relic_125_rain", ID_HUOHUO).map(|b| b.remaining_turns).unwrap_or(0);
    s.r127_active = if sim.buffs.has_key("relic_127_active", ID_ROBINS) { 1 } else { 0 };
    s.lc23066_wave_turns = sim.buffs.get("lc_23066_wave", ID_ELLEN).map(|b| b.remaining_turns).unwrap_or(0);
    s.lc23066_hunt_turns = sim.buffs.get("lc_23066_hunt", ID_ELLEN).map(|b| b.remaining_turns).unwrap_or(0);
    s.lc23066_hunt_skip = sim.buffs.get("lc_23066_hunt", ID_ELLEN).map(|b| if b.skip_next_end_tick { 1 } else { 0 }).unwrap_or(0);
    s.lc23067_echo_turns = sim.buffs.get("lc_23067_echo", ID_ASTRA).map(|b| b.remaining_turns).unwrap_or(0);
    s.lc23063_new_voice_turns = sim.buffs.get("lc_23063_new_voice", ID_ROBINS).map(|b| b.remaining_turns).unwrap_or(0);
    s.lc24000_stacks = sim.buffs.stacks_of("lc_24000_atk", ID_ELLEN);
    s.lc24000_dmg_turns = sim.buffs.get("lc_24000_break_dmg", ID_ELLEN).map(|b| b.remaining_turns).unwrap_or(0);
    s.lc24000_dmg_skip = sim.buffs.get("lc_24000_break_dmg", ID_ELLEN).map(|b| if b.skip_next_end_tick { 1 } else { 0 }).unwrap_or(0);
    s.suspended_normal_actor = sim.suspended_normal_actor.as_deref().map(char_idx).unwrap_or(-1);
    s._pad_ext = 0;
    s.lc20021_used = if sim.lc_20021_used { 1 } else { 0 };
    s.lc20022_stacks = sim.lc_20022_stacks;

    s
}

// ── Beam Selection & Auto Seeding Helpers ──

fn reconstruct_ops(arena: &[(u32, u8)], mut nid: u32) -> Vec<CombatOp> {
    let mut rev = Vec::new();
    while nid != 0 && (nid as usize) < arena.len() {
        let (parent, op) = arena[nid as usize];
        rev.push(gpu_op_to_combat_op(op));
        if parent == u32::MAX {
            break;
        }
        nid = parent;
    }
    rev.reverse();
    rev
}

fn select_top_indices(
    cands: &mut Vec<(usize, f64, f64, u64)>,
    limit: usize,
) -> Vec<(usize, f64, f64, u64)> {
    if cands.is_empty() || limit == 0 {
        return Vec::new();
    }
    cands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut seen = HashSet::with_capacity(limit * 2);
    let mut out = Vec::with_capacity(limit);
    let heur_cap = ((limit * 3) / 4).max(1);
    for &c in cands.iter() {
        if out.len() >= heur_cap {
            break;
        }
        if seen.insert(c.3) {
            out.push(c);
        }
    }
    cands.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    for &c in cands.iter() {
        if out.len() >= limit {
            break;
        }
        if seen.insert(c.3) {
            out.push(c);
        }
    }
    out
}

fn prune_bucket_entries(
    entries: &mut Vec<(GpuSimState, u32, f64, f64, u64)>,
    limit: usize,
) -> Vec<(GpuSimState, u32)> {
    if entries.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut idx_list: Vec<(usize, f64, f64, u64)> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (i, e.2, e.3, e.4))
        .collect();
    let kept = select_top_indices(&mut idx_list, limit);
    kept.into_iter()
        .map(|(i, _, _, _)| (entries[i].0, entries[i].1))
        .collect()
}

fn seed_auto_gpu_states(
    init_cpu: &BattleSim,
    bucket_size: f64,
    num_buckets: usize,
    op_arena: &mut Vec<(u32, u8)>,
) -> (Vec<(usize, GpuSimState, u32, f64, f64, u64)>, Vec<CombatOp>, f64) {
    let mut sim = init_cpu.clone();
    let mut ops: Vec<CombatOp> = Vec::new();
    let mut cur_nid: u32 = 0;
    let mut last_bucket = 0usize;
    let mut seeds = Vec::new();

    let push_op = |op: CombatOp, ops: &mut Vec<CombatOp>, nid: &mut u32, arena: &mut Vec<(u32, u8)>| {
        let g = combat_op_to_gpu_op(&op);
        let next_id = arena.len() as u32;
        arena.push((*nid, g));
        *nid = next_id;
        ops.push(op);
    };

    let drain = |s: &mut BattleSim, ops: &mut Vec<CombatOp>, nid: &mut u32, arena: &mut Vec<(u32, u8)>| {
        for _ in 0..16 {
            if let Some((cid, target)) = s.ai_pick_ult() {
                if s.execute_ultimate(&cid, target.as_deref()).is_ok() {
                    push_op(CombatOp::Ult(cid, target), ops, nid, arena);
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
        drain(&mut sim, &mut ops, &mut cur_nid, op_arena);
        let (_actor, kind) = match sim.step_to_next_event() {
            Some(ev) => {
                push_op(CombatOp::StepEvent, &mut ops, &mut cur_nid, op_arena);
                ev
            }
            None => break,
        };
        if kind == UnitKind::Avatar {
            drain(&mut sim, &mut ops, &mut cur_nid, op_arena);
            if let Some((cur_actor, UnitKind::Avatar)) = sim.pending_actor.clone() {
                let choice = sim.ai_pick_action(&cur_actor);
                if sim.execute_player_action(choice).is_ok() {
                    push_op(CombatOp::Act(choice), &mut ops, &mut cur_nid, op_arena);
                }
                drain(&mut sim, &mut ops, &mut cur_nid, op_arena);
            }
        } else {
            drain(&mut sim, &mut ops, &mut cur_nid, op_arena);
        }
        if !sim.finished {
            let nb = ((sim.total_av / bucket_size).floor() as usize).min(num_buckets - 1);
            if nb > last_bucket {
                last_bucket = nb;
                let gs = pack_sim_state(&sim);
                let h = 0x517cc1b727220a95u64.wrapping_mul(cur_nid as u64 + 1);
                seeds.push((nb, gs, cur_nid, sim.total_damage + 1e9, sim.total_damage, h));
            }
        }
    }
    sim.finish_pending_turn_end();
    (seeds, ops, sim.total_damage)
}

unsafe fn get_platform_str(api: &ClApi, plat: ClPlatformId, param: ClUint) -> String {
    let mut buf = [0u8; 512];
    let mut len: usize = 0;
    let err = (api.clGetPlatformInfo)(
        plat,
        param,
        buf.len(),
        buf.as_mut_ptr() as *mut c_void,
        &mut len,
    );
    if err != 0 {
        return String::new();
    }
    CStr::from_ptr(buf.as_ptr() as *const c_char)
        .to_string_lossy()
        .into_owned()
}

unsafe fn get_device_str(api: &ClApi, dev: ClDeviceId, param: ClUint) -> String {
    let mut buf = [0u8; 512];
    let mut len: usize = 0;
    let err = (api.clGetDeviceInfo)(
        dev,
        param,
        buf.len(),
        buf.as_mut_ptr() as *mut c_void,
        &mut len,
    );
    if err != 0 {
        return String::new();
    }
    CStr::from_ptr(buf.as_ptr() as *const c_char)
        .to_string_lossy()
        .into_owned()
}
