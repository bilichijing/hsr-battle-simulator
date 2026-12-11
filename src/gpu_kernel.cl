#pragma OPENCL EXTENSION cl_khr_fp64 : enable
#define NOINLINE __attribute__((noinline))

// Unit indices: 0=Ellen, 1=Astra, 2=RobinS, 3=Huohuo, 4=Sharkboo, 5=Servant, 6=Countdown
#define U_ELLEN 0
#define U_ASTRA 1
#define U_ROBINS 2
#define U_HUOHUO 3
#define U_SHARKBOO 4
#define U_SERVANT 5
#define U_COUNTDOWN 6

// Target indices for 5-slot arrays: 0..3 = avatars, 4 = Servant
#define T_SERVANT 4

// Skill types
#define SK_NORMAL 0
#define SK_ENH_NORMAL 1
#define SK_SKILL 2
#define SK_ULTRA 3
#define SK_FUA 4
#define SK_MEMO 5
#define SK_ADD 6

// Elements (7-element order matching Rust Element enum)
#define EL_PHYSICAL 0
#define EL_FIRE 1
#define EL_ICE 2
#define EL_THUNDER 3
#define EL_WIND 4
#define EL_QUANTUM 5
#define EL_IMAGINARY 6

#define ENEMY_PRESET_DUMMY 0u
#define ENEMY_PRESET_4032050 1u

// GPU Ops (0..7)
#define OP_STEP 0
#define OP_BASIC 1
#define OP_SKILL 2
#define OP_ULT_ELLEN 3
#define OP_ULT_ASTRA 4
#define OP_ULT_ROBINS_ELLEN 5
#define OP_ULT_ROBINS_ASTRA 6
#define OP_ULT_HUOHUO 7
#define NUM_OPS 8

#define AV_PER_ACTION 10000.0
#define BREAK_BASE_LV80 3767.5533
#define MAX_SP 5

typedef struct {
    double base_hp[4];
    double base_atk[4];
    double base_def[4];
    double base_spd[4];
    double base_cr[4];
    double base_cd[4];
    double max_energy[4];

    double st_hp_pct[4];
    double st_hp_flat[4];
    double st_atk_pct[4];
    double st_atk_flat[4];
    double st_spd_pct[4];
    double st_spd_flat[4];
    double st_cr[4];
    double st_cd[4];
    double st_dmg[4];
    double st_elem_dmg[4];
    double st_basic_dmg[4];
    double st_skill_dmg[4];
    double st_ultra_dmg[4];
    double st_fua_dmg[4];
    double st_be[4];
    double st_err[4];
    double st_res_pen[4];
    double st_def_ig_all[4];
    double st_def_ig_basic[4];
    double st_def_ig_ultra[4];

    double serv_base_hp;
    double serv_base_atk;
    double serv_base_spd;
    double serv_st_hp_pct;
    double serv_st_hp_flat;
    double serv_st_atk_pct;
    double serv_st_atk_flat;
    double serv_st_spd_pct;
    double serv_st_spd_flat;
    double serv_st_cr;
    double serv_st_cd;
    double serv_st_dmg;
    double serv_st_elem_dmg;
    double serv_st_be;
    double serv_st_res_pen;
    double serv_st_def_ig_all;

    double ellen_basic_mult;
    double ellen_skill_main;
    double ellen_skill_adj;
    double ellen_skill_vuln;
    double ellen_eb_main;
    double ellen_eb_adj;
    double ellen_eb_bounce;
    double ellen_ult_aoe;
    double ellen_ult_mark;
    double ellen_shark_mult;
    double ellen_a2_cd;
    double ellen_a2_dmg;
    double ellen_a4_pull;
    double ellen_e1_adv;
    double ellen_e1_pen;
    double ellen_e2_cdmg;
    double ellen_e4_defig;
    double ellen_e6_pen;

    double astra_basic_mult;
    double astra_eb_mult;
    double astra_dance_main;
    double astra_dance_adj;
    double astra_ult_mult;
    double astra_ult_vuln;
    double astra_ult_pursued;
    double astra_sk2_ratio;
    double astra_sk2_flat;
    double astra_note_per;
    double astra_a6_dmg;
    double astra_a2_cr;
    double astra_a2_thresh;
    double astra_a2_step;
    double astra_a2_cd_step;
    double astra_a2_cd_max;
    double astra_a4_energy;
    double astra_e1_true_ratio;
    double astra_e2_cd_per;
    double astra_e2_cd_max;
    double astra_e6_res_pen;

    double rb_basic_mult;
    double rb_ult_adv;
    double rb_ult_guest_hyper;
    double rb_ult_sp_pct;
    double rb_max_hyper;
    double rb_fever_def_base;
    double rb_fever_def_per;
    double rb_fever_dmg_base;
    double rb_fever_dmg_per;
    double rb_serv_mult;
    double rb_serv_vuln1;
    double rb_serv_vuln2;
    double rb_serv_vuln3;
    double rb_cd_spd;
    double rb_cd_min_cost;
    double rb_cd_ratio_cost;
    double rb_a2_hp_base;
    double rb_a2_hp_hyper;
    double rb_a2_cd_base;
    double rb_a2_cd_hyper;
    double rb_a4_energy;
    double rb_a6_cr;
    double rb_e1_base;
    double rb_e1_hyper;
    double rb_e1_rec_rate;
    double rb_e1_clear;
    double rb_e2_extra_hyper;
    double rb_e2_res_pen;
    double rb_e4_hyper;
    double rb_e4_spd_base;
    double rb_e4_spd_per;
    double rb_exit_adv;

    double hh_basic_mult;
    double hh_ult_sp_pct;
    double hh_ult_atk_base;
    double hh_ult_atk_extra;
    double hh_ult_sp_thresh;
    double hh_a6_energy;
    double hh_e1_spd;
    double hh_e6_dmg;

    double lc_p[16];
    double relic_134_atk;
    double relic_110_adv;
    double relic_114_spd;
    double relic_125_spd;
    double relic_125_cd;
    double relic_127_hp;
    double relic_127_dmg;
    double relic_323_spd;
    double relic_121_cd;
    double relic_104_cd;
    double relic_301_atk;
    double relic_311_d1;
    double relic_311_d2;
    double relic_318_cd;
    double robins_maze_dmg;

    double max_av;
    double enemy_max_toughness;
    double enemy_non_weak_res;
    double enemy_speed;
    double st_def_pct[4];
    double st_def_flat[4];
    double st_out_heal[4];
    double serv_base_def;
    double serv_st_def_pct;
    double serv_st_def_flat;
    double hh_e1_heal;
    double hh_e4_heal;
    double hh_sk_main_pct;
    double hh_sk_main_flat;
    double hh_sk_adj_pct;
    double hh_sk_adj_flat;
    double hh_dp_pct;
    double hh_dp_flat;
    double hh_dp_low_thresh;
    double rb_sk_heal_pct;
    double lc21055_dmg;
    double lc21055_thresh;
    double enemy_base_atk;

    uint rank[4];
    uint level[4];
    uint lc_id[4];
    uint relic_mask[4];
    uint ellen_skill_charge;
    uint ellen_e1_turn_charge;
    uint ellen_e2_shark_charge;
    uint ellen_e6_max_stacks;
    uint ellen_e6_charge;
    uint ellen_a4_max_pulls;
    uint astra_sk2_dur;
    uint astra_ult_dur;
    uint astra_note_dur;
    uint astra_note_max;
    uint hh_dp_dur;
    uint hh_ult_dur;
    uint enemy_count;
    uint enemy_level;
    uint all_weakness;
    uint crit_mode;
    uint qpq_mode;
    uint qpq_prio[3];
    uint enemy_preset;
    uint enemy_is_elite;
    uint enemy_weak_mask;
    uint has_lc21055;
    uint _pad0;
} GpuTeamParams;

typedef struct {
    double total_av;
    double total_damage;
    double char_damage[4];
    double unit_av[7];
    double unit_spd[7];
    double pending_self_adv[4];
    double energy[4];
    double enemy_toughness[5];
    double hyper_value;
    double e1_recorded_damage;
    double chord_atk[5];
    double chord_cdmg[5];
    double astra_sk2_atk_cached;
    double astra_a2_cd_cached;
    double astra_cur_basic_dmg;
    ulong rng_state;
    double enemy_av[5];
    double enemy_spd[5];
    double enemy_pending_adv[5];
    double ally_hp[5];
    double ally_max_hp[5];
    double ally_erosion[5];

    uint unit_present[7];
    uint enemy_broken[5];
    int enemy_hunt_mark;
    int sp;
    uint finished;
    int active_turn_owner;
    int pending_turn_end_owner;
    uint is_extra_turn;
    uint turn_action_done;
    uint in_normal_turn_action;
    int pending_actor;
    uint extra_queue[4];
    uint extra_len;
    uint ult_chain_depth;

    uint ellen_charge;
    uint ellen_a4_pulls;
    uint ellen_e6_stacks;
    uint ellen_e2_cdmg;

    uint astra_sk2_turns;
    uint astra_ult_turns;
    uint astra_note_turns;
    uint astra_note_stacks;
    uint astra_ult_count;
    uint astra_cur_is_basic;
    uint astra_cur_hit_mask;

    uint rb_servant_alive;
    uint rb_member_count;
    uint rb_in_fever;
    uint rb_entered_fever_once;
    uint rb_rhythm_stacks;
    uint rb_a4_used_this_turn;
    uint rb_e2_used_mask;
    uint rb_heal_used_mask;
    int rb_cur_skill_unit;
    int rb_guest_target;
    uint rb_guest_turns;

    uint hh_dp_turns;
    uint hh_ult_turns[4];
    uint hh_ult_skip[4];
    uint hh_e6_turns[4];
    uint hh_e6_skip[4];
    uint hh_r125_used;

    uint rb_maze_turns[4];
    uint chord_turns[5];
    uint chord_skip[5];
    uint lc23066_wave_turns;
    uint lc23066_hunt_turns;
    uint lc23066_hunt_skip;
    uint lc23067_echo_turns;
    uint lc24005_dmg_turns[5];
    uint lc24005_dmg_skip[5];
    uint lc22002_turns[4];
    uint lc22002_skip[4];
    uint lc22005_stacks[4];
    uint lc21036_mode;
    uint lc20019_turns[4];
    uint lc20021_used;
    uint lc20022_stacks;
    uint lc_atk_e_used[4];
    uint r134_atk_turns[4];
    uint r125_rain_turns;
    uint r127_active;
    uint r114_spd_turns[5];
    uint r114_spd_skip[5];
    uint r104_cd_turns[4];
    uint r104_cd_skip[4];
    uint r121_cd_turns[4];
    uint r121_cd_stacks[4];
    uint r121_cd_skip[4];
    uint lc23063_new_voice_turns;
    uint lc24000_stacks;
    uint enemy_present[5];
    uint enemy_atk_down_turns[5];
    uint enemy_imprison_spd[5];
    int enemy_frozen_by[5];
    int enemy_entangle_by[5];
    uint enemy_entangle_stacks[5];
    uint enemy_wind_stacks[20];
    uint enemy_wind_turns[20];
    uint enemy_bleed_turns[20];
    uint enemy_burn_turns[20];
    uint enemy_shock_turns[20];
    uint ally_huanxin[5];
    uint cur_attack_hit_enemy_mask;
    uint cur_attack_entangle_mask;
    uint cur_attack_huanxin_used;
    int suspended_normal_actor;
    uint lc24000_dmg_turns;
    uint lc24000_dmg_skip;
    uint _pad_ext;
} GpuSimState;

typedef struct {
    double score;
    double total_damage;
    double total_av;
    ulong dedup_hash;
    uint valid;
    uint finished;
} GpuEvalMeta;

typedef struct {
    double hp;
    double hp_non_conv;
    double atk;
    double atk_non_conv;
    double spd;
    double cr;
    double cd;
    double dmg;
    double elem_dmg;
    double basic_dmg;
    double skill_dmg;
    double ultra_dmg;
    double fua_dmg;
    double be;
    double err;
    double res_pen;
    double def_ig_all;
    double def_ig_basic;
    double def_ig_ultra;
    double defense;
    double outgoing_heal;
} LiveStats;

// ── Exact SimpleRng (matches Rust src/types.rs xorshift64*) ──
static inline ulong rng_next_u64(GpuSimState* s) {
    ulong x = s->rng_state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    s->rng_state = x;
    return x * 0x2545F4914F6CDD1DUL;
}

static inline double rng_next_f64(GpuSimState* s) {
    return (double)(rng_next_u64(s) >> 11) / (double)(1UL << 53);
}

static inline uint rng_gen_range(GpuSimState* s, uint upper) {
    if (upper <= 1) return 0;
    return (uint)(rng_next_u64(s) % (ulong)upper);
}

static inline double clamp_d(double v, double lo, double hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

static inline double max_d(double a, double b) { return a > b ? a : b; }
static inline double min_d(double a, double b) { return a < b ? a : b; }

static inline double add_energy(const __global GpuTeamParams* p, GpuSimState* s, int cid, double base_amt, int is_fixed) {
    if (cid < 0 || cid >= 4 || base_amt <= 0.0) return 0.0;
    double err = p->st_err[cid];
    double gained = is_fixed ? base_amt : base_amt * (1.0 + err);
    double cap = p->max_energy[cid];
    if (cid == U_ROBINS && p->rank[U_ROBINS] >= 6) cap *= 2.0;
    double cur = s->energy[cid];
    double nxt = min_d(cur + gained, cap);
    s->energy[cid] = nxt;
    return nxt - cur;
}

static inline void spend_sp(GpuSimState* s, int amt) {
    s->sp -= amt;
    if (s->sp < 0) s->sp = 0;
}

static inline void gain_sp(GpuSimState* s, int amt) {
    s->sp += amt;
    if (s->sp > MAX_SP) s->sp = MAX_SP;
}

// ── Action Queue helpers (matches src/av.rs!) ──

static inline void queue_update_speed(GpuSimState* s, int uid, double new_spd) {
    if (uid < 0 || uid >= 7 || s->unit_present[uid] == 0 || new_spd <= 0.0) return;
    double old_spd = s->unit_spd[uid];
    if (fabs(old_spd - new_spd) < 1e-9) return;
    if (old_spd < 1.0) old_spd = 1.0;
    if (s->unit_present[uid] == 1) {
        double nav = s->unit_av[uid] * (old_spd / new_spd);
        s->unit_av[uid] = nav > 0.0 ? nav : 0.0;
    }
    s->unit_spd[uid] = new_spd;
}

static inline void queue_apply_advance(GpuSimState* s, int uid, double rate, int buffer_self) {
    if (uid < 0 || uid >= 7 || rate <= 0.0 || s->unit_present[uid] != 1) return;
    if (buffer_self && uid < 4) {
        s->pending_self_adv[uid] += rate;
    } else {
        double spd = s->unit_spd[uid] > 1.0 ? s->unit_spd[uid] : 1.0;
        double delta = (AV_PER_ACTION / spd) * rate;
        double nav = s->unit_av[uid] - delta;
        s->unit_av[uid] = nav > 0.0 ? nav : 0.0;
    }
}

static inline void queue_finish_turn(GpuSimState* s, int uid) {
    if (uid < 0 || uid >= 7 || s->unit_present[uid] != 1) return;
    double spd = s->unit_spd[uid] > 1.0 ? s->unit_spd[uid] : 1.0;
    double base_av = AV_PER_ACTION / spd;
    double adv = (uid < 4) ? s->pending_self_adv[uid] : 0.0;
    if (uid < 4) s->pending_self_adv[uid] = 0.0;
    double nav = base_av * (1.0 - adv);
    s->unit_av[uid] = nav > 0.0 ? nav : 0.0;
}

static inline void enemy_update_speed(GpuSimState* s, int ei, double new_spd) {
    if (ei < 0 || ei >= 5 || s->enemy_present[ei] == 0u || new_spd <= 0.0) return;
    double old_spd = s->enemy_spd[ei];
    if (fabs(old_spd - new_spd) < 1e-9) return;
    if (old_spd < 1.0) old_spd = 1.0;
    if (s->enemy_present[ei] == 1u) {
        double nav = s->enemy_av[ei] * (old_spd / new_spd);
        s->enemy_av[ei] = nav > 0.0 ? nav : 0.0;
    }
    s->enemy_spd[ei] = new_spd;
}

static inline void enemy_apply_delay(GpuSimState* s, int ei, double rate) {
    if (ei < 0 || ei >= 5 || rate <= 0.0 || s->enemy_present[ei] != 1u) return;
    double spd = s->enemy_spd[ei] > 1.0 ? s->enemy_spd[ei] : 1.0;
    s->enemy_av[ei] += (AV_PER_ACTION / spd) * rate;
}

static inline void enemy_finish_turn(GpuSimState* s, int ei) {
    if (ei < 0 || ei >= 5 || s->enemy_present[ei] != 1u) return;
    double spd = s->enemy_spd[ei] > 1.0 ? s->enemy_spd[ei] : 1.0;
    double base_av = AV_PER_ACTION / spd;
    double adv = s->enemy_pending_adv[ei];
    s->enemy_pending_adv[ei] = 0.0;
    double nav = base_av * (1.0 - adv);
    s->enemy_av[ei] = nav > 0.0 ? nav : 0.0;
}

static inline double ally_hp_ratio_cl(const GpuSimState* s, int u) {
    if (u < 0 || u >= 5 || s->ally_max_hp[u] <= 1e-9) return 1.0;
    return clamp_d(s->ally_hp[u] / s->ally_max_hp[u], 0.0, 1.0);
}

static inline void apply_ally_heal_cl(GpuSimState* s, int u, double amt) {
    if (u < 0 || u >= 5 || amt <= 0.0) return;
    double max_hp = s->ally_max_hp[u];
    double new_hp = min_d(s->ally_hp[u] + amt, max_hp);
    s->ally_hp[u] = new_hp;
    double er_before = s->ally_erosion[u];
    if (er_before > 1e-9) {
        double new_er = er_before - amt;
        if (new_er <= 1e-9) {
            s->ally_erosion[u] = 0.0;
            s->ally_huanxin[u] = 1u;
        } else {
            s->ally_erosion[u] = new_er;
        }
    }
}

static inline void apply_action_advance(GpuSimState* s, int src, int tgt, double rate) {
    if (rate <= 0.0) return;
    // RobinS 【特邀嘉宾】 whitelist: holder cannot advance OTHER allies
    if (s->rb_guest_target == src && s->rb_guest_turns > 0 && src != tgt) {
        return;
    }
    queue_apply_advance(s, tgt, rate, 0);
}

static inline void apply_reduce_action_delay(GpuSimState* s, int src, int tgt, double rate) {
    if (rate <= 0.0) return;
    if (s->rb_guest_target == src && s->rb_guest_turns > 0 && src != tgt) {
        return;
    }
    // Exact real-HSR rule verified by Step 11 (73.89 AV) & Step 14 (136.28 AV):
    // Only buffers into pending_self_adv during normal turn's main Basic/Skill!
    int buf = (s->in_normal_turn_action != 0 && s->active_turn_owner == tgt && s->is_extra_turn == 0) ? 1 : 0;
    queue_apply_advance(s, tgt, rate, buf);
}

// ── Live Stats Computation (matches src/stats.rs + src/sim.rs + src/gear.rs!) ──

static inline uint ellen_a2_provider_count(const __global GpuTeamParams* p, const GpuSimState* s) {
    uint cnt = 0;
    // Astra provides positive buff to Ellen?
    int astra_p = (s->astra_sk2_turns > 0) || (s->astra_note_stacks > 0) || (s->lc23067_echo_turns > 0)
        || (s->lc21036_mode > 0 && p->lc_id[U_ASTRA] == 21036)
        || (s->astra_ult_turns > 0 && p->rank[U_ASTRA] >= 6)
        || (p->lc_id[U_ASTRA] == 20005)
        || (s->lc20019_turns[U_ELLEN] > 0 && p->lc_id[U_ASTRA] == 20019);
    if (astra_p) cnt++;

    // RobinS provides positive buff to Ellen?
    int rb_p = (p->rank[U_ROBINS] >= 2) || (s->rb_maze_turns[U_ELLEN] > 0) || (s->rb_in_fever != 0)
        || (s->chord_turns[U_ELLEN] > 0) || (s->rb_guest_target == U_ELLEN && s->rb_guest_turns > 0)
        || (s->lc24005_dmg_turns[U_ELLEN] > 0) || (s->lc23063_new_voice_turns > 0) || (s->r127_active != 0)
        || ((p->relic_mask[U_ROBINS] & (1u << 5)) != 0 && s->rb_servant_alive != 0)
        || (s->r114_spd_turns[U_ELLEN] > 0 && (p->relic_mask[U_ROBINS] & (1u << 2)) != 0)
        || (s->r121_cd_turns[U_ELLEN] > 0);
    if (rb_p) cnt++;

    // Huohuo provides positive buff to Ellen?
    int hh_p = (s->hh_dp_turns > 0 && p->rank[U_HUOHUO] >= 1) || (s->hh_ult_turns[U_ELLEN] > 0)
        || (s->hh_e6_turns[U_ELLEN] > 0) || (s->r125_rain_turns > 0)
        || (p->lc_id[U_HUOHUO] == 21055u && ally_hp_ratio_cl(s, U_ELLEN) >= p->lc21055_thresh - 1e-9)
        || (s->r114_spd_turns[U_ELLEN] > 0 && (p->relic_mask[U_HUOHUO] & (1u << 2)) != 0);
    if (hh_p) cnt++;

    return cnt > 2 ? 2 : cnt;
}

static NOINLINE LiveStats compute_char_stats(const __global GpuTeamParams* p, const GpuSimState* s, int cid, int include_dynamic_astra_a2_sk2) {
    LiveStats st;
    double hp_pct = p->st_hp_pct[cid];
    double hp_flat = p->st_hp_flat[cid];
    double atk_pct = p->st_atk_pct[cid];
    double atk_flat = p->st_atk_flat[cid];
    double atk_conv = 0.0;
    double spd_pct = p->st_spd_pct[cid];
    double spd_flat = p->st_spd_flat[cid];
    double cr = p->base_cr[cid] + p->st_cr[cid];
    double cd = p->base_cd[cid] + p->st_cd[cid];
    double dmg = p->st_dmg[cid];
    double elem_dmg = p->st_elem_dmg[cid];
    double basic_dmg = p->st_basic_dmg[cid];
    double skill_dmg = p->st_skill_dmg[cid];
    double ultra_dmg = p->st_ultra_dmg[cid];
    double fua_dmg = p->st_fua_dmg[cid];
    double res_pen = p->st_res_pen[cid];
    double def_ig_all = p->st_def_ig_all[cid];
    double def_ig_basic = p->st_def_ig_basic[cid];
    double def_ig_ultra = p->st_def_ig_ultra[cid];
    double out_heal = p->st_out_heal[cid];

    // Huohuo E1 +12% SPD aura & +20% Outgoing Heal on Huohuo
    if (s->hh_dp_turns > 0 && p->rank[U_HUOHUO] >= 1) {
        spd_pct += p->hh_e1_spd;
        if (cid == U_HUOHUO) out_heal += p->hh_e1_heal;
    }
    // LC 21055 (直到明天的明天): +12%..20% DMG while ally HP% >= 50%
    if (p->has_lc21055 != 0u && ally_hp_ratio_cl(s, cid) >= p->lc21055_thresh - 1e-9) {
        dmg += p->lc21055_dmg;
    }
    // Huohuo Ult ATK%
    if (s->hh_ult_turns[cid] > 0) {
        double a = p->hh_ult_atk_base;
        if (p->max_energy[cid] >= p->hh_ult_sp_thresh) a += p->hh_ult_atk_extra;
        atk_pct += a;
    }
    // Huohuo E6 DMG%
    if (s->hh_e6_turns[cid] > 0) {
        dmg += p->hh_e6_dmg;
    }
    // Relic 125 (女武神 4pc): Huohuo +6% SPD, Team +15% CDMG
    if (s->r125_rain_turns > 0) {
        if (cid == U_HUOHUO) spd_pct += p->relic_125_spd;
        cd += p->relic_125_cd;
    }
    // Relic 323 (翁法罗斯) on RobinS: while Servant alive -> Team +8% SPD
    if ((p->relic_mask[U_ROBINS] & (1u << 5)) != 0 && s->rb_servant_alive != 0) {
        spd_pct += p->relic_323_spd;
    }
    // Relic 127 (救世主 4pc): RobinS +24% HP, Team +15% DMG
    if (s->r127_active != 0) {
        if (cid == U_ROBINS) hp_pct += p->relic_127_hp;
        dmg += p->relic_127_dmg;
    }
    // Relic 114 (信使 4pc): Team +12% SPD
    if (s->r114_spd_turns[cid] > 0) {
        spd_pct += p->relic_114_spd;
    }
    // LC 20019 (调和)
    if (s->lc20019_turns[cid] > 0) {
        for (int k = 0; k < 4; k++) {
            if (p->lc_id[k] == 20019) { spd_flat += p->lc_p[k * 4 + 0]; break; }
        }
    }
    // RobinS Maze +30% DMG
    if (s->rb_maze_turns[cid] > 0) {
        dmg += p->robins_maze_dmg;
    }
    // RobinS Fever DEF Ignore + Self DMG
    if (s->rb_in_fever != 0) {
        def_ig_all += p->rb_fever_def_base + s->hyper_value * p->rb_fever_def_per;
        if (cid == U_ROBINS) {
            dmg += p->rb_fever_dmg_base + s->hyper_value * p->rb_fever_dmg_per;
        }
    }
    // RobinS A2 snapshotted 【偏离和弦】
    if (s->chord_turns[cid] > 0) {
        atk_conv += s->chord_atk[cid];
        cd += s->chord_cdmg[cid];
    }
    // Astra MusicNote + A6 + 4.7.55 E2 CRIT DMG
    if (s->astra_note_stacks > 0) {
        double n_dmg = p->astra_note_per * (double)s->astra_note_stacks;
        basic_dmg += n_dmg;
        dmg += p->astra_a6_dmg;
        if (p->rank[U_ASTRA] >= 2) {
            double e2_cd = p->astra_e2_cd_per * (double)s->astra_note_stacks;
            if (e2_cd > p->astra_e2_cd_max) e2_cd = p->astra_e2_cd_max;
            cd += e2_cd;
        }
    }
    // Astra Ult E6 RES PEN
    if (s->astra_ult_turns > 0 && p->rank[U_ASTRA] >= 6) {
        res_pen += p->astra_e6_res_pen;
    }
    // Astra A2 & Skill02 dynamic cached values
    if (include_dynamic_astra_a2_sk2) {
        if (cid == U_ASTRA) {
            cr += p->astra_a2_cr;
            cd += s->astra_a2_cd_cached;
        }
        if (s->astra_sk2_turns > 0) {
            atk_conv += s->astra_sk2_atk_cached;
        }
    }
    // Ellen A2 【漫游模式】
    if (cid == U_ELLEN) {
        uint cnt = ellen_a2_provider_count(p, s);
        if (cnt > 0) {
            cd += p->ellen_a2_cd * (double)cnt;
            if (cnt >= 2) dmg += p->ellen_a2_dmg;
        }
    }
    // LC 23066 (Ellen Sig)
    if (cid == U_ELLEN && p->lc_id[U_ELLEN] == 23066) {
        if (s->lc23066_wave_turns > 0) atk_pct += p->lc_p[1];
        if (s->lc23066_hunt_turns > 0) {
            def_ig_basic += p->lc_p[2];
            def_ig_ultra += p->lc_p[2];
        }
        if (s->lc23066_wave_turns > 0 && s->lc23066_hunt_turns > 0) {
            def_ig_basic += p->lc_p[3];
            def_ig_ultra += p->lc_p[3];
        }
    }
    // LC 24000 (记一位星神的陨落): +p0 ATK% per stack (max 4) + p2 DMG% for p3 turns after weakness break
    if (cid == U_ELLEN && p->lc_id[U_ELLEN] == 24000) {
        if (s->lc24000_stacks > 0) {
            atk_pct += p->lc_p[0] * (double)s->lc24000_stacks;
        }
        if (s->lc24000_dmg_turns > 0) {
            dmg += p->lc_p[2];
        }
    }
    // LC 23067 (Astra Sig Echo +40% Team CDMG)
    if (s->lc23067_echo_turns > 0) {
        cd += p->lc_p[U_ASTRA * 4 + 2];
    }
    // LC 23063 (RobinS Sig 【新声】 +20%..40% Team SPD)
    if (s->lc23063_new_voice_turns > 0) {
        spd_pct += p->lc_p[U_ROBINS * 4 + 2];
    }
    // LC 24005 (记忆永不落幕 +16% Team DMG)
    if (s->lc24005_dmg_turns[cid] > 0) {
        dmg += p->lc_p[U_ROBINS * 4 + 1];
    }
    // LC 22002 / 22005 / 21036
    if (s->lc22002_turns[cid] > 0) dmg += p->lc_p[cid * 4 + 1];
    if (s->lc22005_stacks[cid] > 0) atk_pct += p->lc_p[cid * 4 + 1] * (double)s->lc22005_stacks[cid];
    if (s->lc21036_mode > 0) {
        double d = p->lc_p[U_ASTRA * 4 + 0];
        if (s->lc21036_mode == 1) basic_dmg += d;
        else if (s->lc21036_mode == 2) skill_dmg += d;
        else if (s->lc21036_mode == 3) ultra_dmg += d;
    }
    // RobinS Memory LCs: 21052, 20022
    if (cid == U_ROBINS && s->rb_servant_alive != 0) {
        if (p->lc_id[U_ROBINS] == 21052) dmg += p->lc_p[U_ROBINS * 4 + 1];
        if (p->lc_id[U_ROBINS] == 20022 && s->lc20022_stacks > 0) {
            dmg += p->lc_p[U_ROBINS * 4 + 0] * (double)s->lc20022_stacks;
        }
    }
    // Relic 134 ATK% (2 turns after Basic)
    if (s->r134_atk_turns[cid] > 0) atk_pct += p->relic_134_atk;
    // Relic 104 CDMG
    if (s->r104_cd_turns[cid] > 0) cd += p->relic_104_cd;
    // Relic 121 CDMG
    if (s->r121_cd_turns[cid] > 0) cd += p->relic_121_cd * (double)s->r121_cd_stacks[cid];
    // Relic 318 (蕉乐园): +32% CD when summon/servant alive
    if ((p->relic_mask[cid] & (1u << 8)) != 0) {
        if (cid == U_ELLEN || (cid == U_ROBINS && s->rb_servant_alive != 0)) {
            cd += p->relic_318_cd;
        }
    }

    double spd = p->base_spd[cid] * (1.0 + spd_pct) + spd_flat;
    if (spd < 1.0) spd = 1.0;

    // Speed-threshold planars: 301 (>=120 -> +12% ATK), 311 (>=135/160 -> +12%/18% DMG)
    if ((p->relic_mask[cid] & (1u << 6)) != 0 && spd >= 120.0) {
        atk_pct += p->relic_301_atk;
    }
    if ((p->relic_mask[cid] & (1u << 7)) != 0) {
        if (spd >= 160.0) dmg += p->relic_311_d2;
        else if (spd >= 135.0) dmg += p->relic_311_d1;
    }

    st.hp_non_conv = p->base_hp[cid] * (1.0 + hp_pct) + hp_flat;
    st.hp = st.hp_non_conv;
    st.atk_non_conv = p->base_atk[cid] * (1.0 + atk_pct) + atk_flat;
    st.atk = st.atk_non_conv + atk_conv;
    st.spd = spd;
    st.cr = cr;
    st.cd = cd;
    st.dmg = dmg;
    st.elem_dmg = elem_dmg;
    st.basic_dmg = basic_dmg;
    st.skill_dmg = skill_dmg;
    st.ultra_dmg = ultra_dmg;
    st.fua_dmg = fua_dmg;
    st.be = p->st_be[cid];
    st.err = p->st_err[cid];
    st.res_pen = res_pen;
    st.def_ig_all = def_ig_all;
    st.def_ig_basic = def_ig_basic;
    st.def_ig_ultra = def_ig_ultra;
    st.defense = p->base_def[cid] * (1.0 + p->st_def_pct[cid]) + p->st_def_flat[cid];
    st.outgoing_heal = out_heal;
    return st;
}

static NOINLINE LiveStats compute_servant_stats(const __global GpuTeamParams* p, const GpuSimState* s) {
    LiveStats st;
    double hp_pct = p->serv_st_hp_pct;
    double atk_pct = p->serv_st_atk_pct;
    double atk_conv = 0.0;
    double spd_pct = p->serv_st_spd_pct;
    double cr = p->serv_st_cr;
    double cd = p->serv_st_cd;
    double dmg = p->serv_st_dmg;
    double basic_dmg = 0.0;
    double res_pen = p->serv_st_res_pen;
    double def_ig_all = p->serv_st_def_ig_all;

    if (s->hh_dp_turns > 0 && p->rank[U_HUOHUO] >= 1) spd_pct += p->hh_e1_spd;
    if (p->has_lc21055 != 0u && ally_hp_ratio_cl(s, T_SERVANT) >= p->lc21055_thresh - 1e-9) {
        dmg += p->lc21055_dmg;
    }
    if (s->r125_rain_turns > 0) cd += p->relic_125_cd;
    if ((p->relic_mask[U_ROBINS] & (1u << 5)) != 0 && s->rb_servant_alive != 0) spd_pct += p->relic_323_spd;
    if (s->r127_active != 0) {
        hp_pct += p->relic_127_hp;
        dmg += p->relic_127_dmg;
    }
    if (s->r114_spd_turns[T_SERVANT] > 0) spd_pct += p->relic_114_spd;
    if (s->rb_in_fever != 0) {
        def_ig_all += p->rb_fever_def_base + s->hyper_value * p->rb_fever_def_per;
        dmg += p->rb_fever_dmg_base + s->hyper_value * p->rb_fever_dmg_per;
        if (p->rank[U_ROBINS] >= 4) {
            spd_pct += p->rb_e4_spd_base + s->hyper_value * p->rb_e4_spd_per;
        }
    }
    if (s->chord_turns[T_SERVANT] > 0) {
        atk_conv += s->chord_atk[T_SERVANT];
        cd += s->chord_cdmg[T_SERVANT];
    }
    if (s->astra_note_stacks > 0) {
        double n_dmg = p->astra_note_per * (double)s->astra_note_stacks;
        basic_dmg += n_dmg;
        dmg += p->astra_a6_dmg;
        if (p->rank[U_ASTRA] >= 2) {
            double e2_cd = p->astra_e2_cd_per * (double)s->astra_note_stacks;
            if (e2_cd > p->astra_e2_cd_max) e2_cd = p->astra_e2_cd_max;
            cd += e2_cd;
        }
    }
    if (s->astra_ult_turns > 0 && p->rank[U_ASTRA] >= 6) res_pen += p->astra_e6_res_pen;
    if (s->astra_sk2_turns > 0) atk_conv += s->astra_sk2_atk_cached;
    if (s->lc23067_echo_turns > 0) cd += p->lc_p[U_ASTRA * 4 + 2];
    if (s->lc23063_new_voice_turns > 0) spd_pct += p->lc_p[U_ROBINS * 4 + 2];
    if (s->lc24005_dmg_turns[T_SERVANT] > 0) dmg += p->lc_p[U_ROBINS * 4 + 1];
    if (s->lc21036_mode == 1) basic_dmg += p->lc_p[U_ASTRA * 4 + 0];
    if (p->lc_id[U_ROBINS] == 21057 && s->rb_servant_alive != 0) cd += p->lc_p[U_ROBINS * 4 + 1];
    if (p->lc_id[U_ROBINS] == 21052 && s->rb_servant_alive != 0) dmg += p->lc_p[U_ROBINS * 4 + 1];
    if (p->lc_id[U_ROBINS] == 20022 && s->rb_servant_alive != 0 && s->lc20022_stacks > 0) {
        dmg += p->lc_p[U_ROBINS * 4 + 0] * (double)s->lc20022_stacks;
    }

    st.hp_non_conv = p->serv_base_hp * (1.0 + hp_pct) + p->serv_st_hp_flat;
    st.hp = st.hp_non_conv;
    st.atk_non_conv = p->serv_base_atk * (1.0 + atk_pct) + p->serv_st_atk_flat;
    st.atk = st.atk_non_conv + atk_conv;
    st.spd = max_d(p->serv_base_spd * (1.0 + spd_pct) + p->serv_st_spd_flat, 1.0);
    st.cr = cr;
    st.cd = cd;
    st.dmg = dmg;
    st.elem_dmg = p->serv_st_elem_dmg;
    st.basic_dmg = basic_dmg;
    st.skill_dmg = 0.0;
    st.ultra_dmg = 0.0;
    st.fua_dmg = 0.0;
    st.be = p->serv_st_be;
    st.err = 0.0;
    st.res_pen = res_pen;
    st.def_ig_all = def_ig_all;
    st.def_ig_basic = 0.0;
    st.def_ig_ultra = 0.0;
    st.defense = p->serv_base_def * (1.0 + p->serv_st_def_pct) + p->serv_st_def_flat;
    st.outgoing_heal = 0.0;
    return st;
}

static inline void sync_one_ally_max_hp(GpuSimState* s, int u, double new_max) {
    if (new_max < 1.0) new_max = 1.0;
    double old_max = s->ally_max_hp[u];
    double cur = s->ally_hp[u];
    if (old_max > 1e-9 && fabs(new_max - old_max) > 1e-9) {
        double scaled = clamp_d(cur * (new_max / old_max), 1.0, new_max);
        s->ally_hp[u] = scaled;
        double max_er = max_d(new_max - scaled, 0.0);
        if (s->ally_erosion[u] > max_er) s->ally_erosion[u] = max_er;
    } else if (old_max <= 1e-9) {
        s->ally_hp[u] = new_max;
    }
    s->ally_max_hp[u] = new_max;
}

static NOINLINE void refresh_dynamic_buffs(const __global GpuTeamParams* p, GpuSimState* s) {
    // Recompute Astra A2 & Skill02 from Astra's non-convertible ATK (matches astra_refresh_dynamic_atk_and_a2!)
    LiveStats as = compute_char_stats(p, s, U_ASTRA, 0);
    double steps = floor(max_d(as.atk_non_conv - p->astra_a2_thresh, 0.0) / p->astra_a2_step);
    s->astra_a2_cd_cached = min_d(steps * p->astra_a2_cd_step, p->astra_a2_cd_max);
    if (s->astra_sk2_turns > 0) {
        s->astra_sk2_atk_cached = max_d(as.atk_non_conv * p->astra_sk2_ratio, 0.0) + p->astra_sk2_flat;
    } else {
        s->astra_sk2_atk_cached = 0.0;
    }

    // Sync speeds & proportional MaxHP for all 4 avatars + Servant
    for (int i = 0; i < 4; i++) {
        LiveStats st = compute_char_stats(p, s, i, 1);
        queue_update_speed(s, i, st.spd);
        sync_one_ally_max_hp(s, i, st.hp);
    }
    if (s->rb_servant_alive != 0u) {
        LiveStats sv = compute_servant_stats(p, s);
        if (s->rb_in_fever != 0u) {
            queue_update_speed(s, U_SERVANT, sv.spd);
        }
        sync_one_ally_max_hp(s, T_SERVANT, sv.hp);
    }
}

// ── Damage & Hit Resolution (matches src/damage.rs + src/sim.rs!) ──

static inline double calc_def_zone(uint atk_lv, uint def_lv, double def_ig) {
    double al = (double)(atk_lv > 100 ? 100 : atk_lv);
    double dl = (double)def_lv;
    double red = clamp_d(def_ig, 0.0, 1.0);
    double num = al + 20.0;
    return num / (num + (dl + 20.0) * (1.0 - red));
}

static inline double calc_res_zone(double base_res, double res_pen) {
    double r = clamp_d(base_res - res_pen, -1.0, 0.90);
    return 1.0 - r;
}

static inline double enemy_total_vuln(const __global GpuTeamParams* p, const GpuSimState* s, int tidx, int is_basic_normal) {
    double v = 0.0;
    if (s->astra_ult_turns > 0) v += p->astra_ult_vuln;
    if (s->rb_member_count == 1) v += p->rb_serv_vuln1;
    else if (s->rb_member_count == 2) v += p->rb_serv_vuln2;
    else if (s->rb_member_count >= 3) v += p->rb_serv_vuln3;
    if (is_basic_normal && s->enemy_hunt_mark == tidx) v += p->ellen_skill_vuln;
    return v;
}

static inline double elem_break_mult(int elem) {
    if (elem == EL_PHYSICAL || elem == EL_FIRE) return 2.0;
    if (elem == EL_WIND) return 1.5;
    if (elem == EL_ICE || elem == EL_THUNDER) return 1.0;
    return 0.5; // Quantum / Imaginary
}

static void record_dmg(const __global GpuTeamParams* p, GpuSimState* s, int attr_cid, int tidx, int sk_type, int is_true, double dmg, int is_attack_hit) {
    s->total_damage += dmg;
    s->char_damage[attr_cid] += dmg;

    if (is_attack_hit && s->astra_ult_turns > 0 && p->rank[U_ASTRA] >= 1 && !is_true) {
        s->astra_cur_basic_dmg += dmg;
        if (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL) {
            s->astra_cur_is_basic = 1;
        }
        s->astra_cur_hit_mask |= (1u << tidx);
    } else if (is_attack_hit && (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL)) {
        s->astra_cur_hit_mask |= (1u << tidx);
    }

    if (s->rb_servant_alive != 0 && p->rank[U_ROBINS] >= 1 && !is_true) {
        s->e1_recorded_damage += dmg * p->rb_e1_rec_rate;
    }
}

static NOINLINE void apply_hit(
    const __global GpuTeamParams* p,
    GpuSimState* s,
    int attr_cid,
    int tidx,
    int sk_type,
    int is_true,
    int elem,
    const LiveStats* st,
    double base_val_stat,
    double mult,
    double override_val,
    int has_override,
    double tough_dmg,
    double extra_cdmg,
    double extra_def_ig,
    double extra_res_pen,
    int is_attack_hit
) {
    if (tidx < 0 || (uint)tidx >= p->enemy_count) return;

    if (is_true) {
        double v = has_override ? override_val : (base_val_stat * mult);
        if (v < 0.0) v = 0.0;
        record_dmg(p, s, attr_cid, tidx, sk_type, 1, v, is_attack_hit);
        return;
    }

    int is_basic_norm = (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL) ? 1 : 0;
    double vuln = enemy_total_vuln(p, s, tidx, is_basic_norm);
    int is_weak = ((p->enemy_weak_mask & (1u << elem)) != 0u) ? 1 : 0;
    double base_res = is_weak ? 0.0 : p->enemy_non_weak_res;
    int was_broken = (s->enemy_broken[tidx] != 0) ? 1 : 0;

    int broke_now = 0;
    if (tough_dmg > 0.0 && !was_broken && is_weak && p->enemy_max_toughness > 0.0) {
        s->enemy_toughness[tidx] -= tough_dmg;
        if (s->enemy_toughness[tidx] <= 1e-9) {
            s->enemy_toughness[tidx] = 0.0;
            s->enemy_broken[tidx] = 1;
            broke_now = 1;
        }
    }

    // Track hit enemy targets & apply 【焕新】 (+50% DMG in dmg_zone, non-stacking)
    double huanxin_dmg = 0.0;
    if (is_attack_hit) {
        s->cur_attack_hit_enemy_mask |= (1u << tidx);
        int hx_u = (sk_type == SK_MEMO) ? T_SERVANT : ((sk_type == SK_FUA || sk_type == SK_ADD) ? -1 : attr_cid);
        if (hx_u >= 0 && hx_u < 5 && s->ally_huanxin[hx_u] != 0u) {
            huanxin_dmg = 0.50;
            s->cur_attack_huanxin_used = 1u;
        }
    }

    double base_val = has_override ? override_val : (base_val_stat * mult);
    double sk_dmg = 0.0;
    if (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL) sk_dmg = st->basic_dmg;
    else if (sk_type == SK_SKILL) sk_dmg = st->skill_dmg;
    else if (sk_type == SK_ULTRA) sk_dmg = st->ultra_dmg;
    else if (sk_type == SK_FUA) sk_dmg = st->fua_dmg;

    double dmg_zone = 1.0 + st->dmg + st->elem_dmg + sk_dmg + huanxin_dmg;
    double vuln_zone = 1.0 + vuln;
    double def_ig = st->def_ig_all + extra_def_ig;
    if (is_basic_norm) def_ig += st->def_ig_basic;
    if (sk_type == SK_ULTRA) def_ig += st->def_ig_ultra;
    double def_zone = calc_def_zone(p->level[attr_cid], p->enemy_level, def_ig);
    double res_zone = calc_res_zone(base_res, st->res_pen + extra_res_pen);
    double red_zone = was_broken ? 1.0 : 0.9;

    double cr = clamp_d(st->cr, 0.0, 1.0);
    double cd = st->cd + extra_cdmg;
    double crit_zone;
    if (p->crit_mode == 0) crit_zone = 1.0 + cr * cd;
    else if (p->crit_mode == 1) crit_zone = 1.0 + cd;
    else crit_zone = (rng_next_f64(s) < cr) ? (1.0 + cd) : 1.0;

    double dmg = base_val * dmg_zone * vuln_zone * red_zone * res_zone * def_zone * crit_zone;
    record_dmg(p, s, attr_cid, tidx, sk_type, 0, dmg, is_attack_hit);

    if (broke_now) {
        double max_t_mult = p->enemy_max_toughness / 40.0 + 0.5;
        double b_base = BREAK_BASE_LV80 * max_t_mult * elem_break_mult(elem);
        double b_be = 1.0 + st->be;
        double b_def = calc_def_zone(p->level[attr_cid], p->enemy_level, st->def_ig_all);
        double b_vuln = 1.0 + enemy_total_vuln(p, s, tidx, 0);
        double b_res = calc_res_zone(base_res, st->res_pen);
        double b_dmg = b_base * b_be * b_vuln * b_def * b_res;
        record_dmg(p, s, attr_cid, tidx, sk_type, 0, b_dmg, 0);

        if (p->enemy_speed > 0.0 && s->enemy_present[tidx] == 1u) {
            double delay = 0.25;
            if (elem == EL_ICE) {
                s->enemy_frozen_by[tidx] = attr_cid;
            } else if (elem == EL_QUANTUM) {
                delay += 0.20 * (1.0 + st->be);
                s->enemy_entangle_by[tidx] = attr_cid;
                s->enemy_entangle_stacks[tidx] = 1u;
            } else if (elem == EL_WIND) {
                uint add_s = (p->enemy_is_elite != 0u) ? 3u : 1u;
                int slot = tidx * 4 + attr_cid;
                uint ns = (s->enemy_wind_turns[slot] > 0u ? s->enemy_wind_stacks[slot] : 0u) + add_s;
                s->enemy_wind_stacks[slot] = ns > 5u ? 5u : ns;
                s->enemy_wind_turns[slot] = 2u;
            } else if (elem == EL_PHYSICAL) {
                s->enemy_bleed_turns[tidx * 4 + attr_cid] = 2u;
            } else if (elem == EL_FIRE) {
                s->enemy_burn_turns[tidx * 4 + attr_cid] = 2u;
            } else if (elem == EL_THUNDER) {
                s->enemy_shock_turns[tidx * 4 + attr_cid] = 2u;
            } else if (elem == EL_IMAGINARY) {
                delay += 0.30 * (1.0 + st->be);
                if (s->enemy_imprison_spd[tidx] == 0u) {
                    s->enemy_imprison_spd[tidx] = 1u;
                    enemy_update_speed(s, tidx, p->enemy_speed * 0.90);
                }
            }
            enemy_apply_delay(s, tidx, delay);
        }
        // LC 24000 (记一位星神的陨落): OnWeaknessBreak -> +24% DMG for 2 TargetTurnEnd turns (includes Sharkboo breaks!)
        if (attr_cid == U_ELLEN && p->lc_id[U_ELLEN] == 24000) {
            uint dur = (uint)(p->lc_p[3] + 0.5);
            s->lc24000_dmg_turns = dur > 0u ? dur : 2u;
            s->lc24000_dmg_skip = (s->pending_turn_end_owner == U_ELLEN) ? 1u : 0u;
        }
    }
}

static void apply_break_dot_hit(const __global GpuTeamParams* p, GpuSimState* s, int caster, int tidx, int elem, double base_val) {
    if (caster < 0 || caster >= 4 || tidx < 0 || (uint)tidx >= p->enemy_count) return;
    LiveStats st = compute_char_stats(p, s, caster, 1);
    int is_weak = ((p->enemy_weak_mask & (1u << elem)) != 0u) ? 1 : 0;
    double base_res = is_weak ? 0.0 : p->enemy_non_weak_res;
    double be_zone = 1.0 + st.be;
    double vuln_zone = 1.0 + enemy_total_vuln(p, s, tidx, 0);
    double def_zone = calc_def_zone(p->level[caster], p->enemy_level, st.def_ig_all);
    double res_zone = calc_res_zone(base_res, st.res_pen);
    double red_zone = (s->enemy_broken[tidx] != 0u) ? 1.0 : 0.9;
    double dmg = base_val * be_zone * vuln_zone * red_zone * res_zone * def_zone;
    record_dmg(p, s, caster, tidx, SK_ADD, 0, dmg, 0);
}

// ── Character & Gear Event Hooks ──

static void ellen_gain_charge(const __global GpuTeamParams* p, GpuSimState* s, uint amount) {
    if (amount == 0) return;
    uint total = s->ellen_charge + amount;
    uint overflow = (total > 6) ? (total - 6) : 0;
    s->ellen_charge = (total > 6) ? 6 : total;
    if (overflow > 0 && s->ellen_a4_pulls < p->ellen_a4_max_pulls) {
        uint rem = p->ellen_a4_max_pulls - s->ellen_a4_pulls;
        uint pulls = overflow < rem ? overflow : rem;
        if (pulls > 0) {
            s->ellen_a4_pulls += pulls;
            apply_reduce_action_delay(s, U_ELLEN, U_ELLEN, p->ellen_a4_pull * (double)pulls);
        }
    }
}

static void robins_add_hyper(const __global GpuTeamParams* p, GpuSimState* s, int provider, double amount, int check_e2) {
    if (amount <= 0.0) return;
    if (s->rb_a4_used_this_turn == 0 && s->rb_rhythm_stacks > 0) {
        s->rb_a4_used_this_turn = 1;
        s->rb_rhythm_stacks -= 1;
        add_energy(p, s, U_ROBINS, p->rb_a4_energy, 1);
    }
    double extra_e2 = 0.0;
    if (check_e2 && p->rank[U_ROBINS] >= 2 && s->rb_cur_skill_unit == provider
        && provider >= 0 && provider < 5 && ((s->rb_e2_used_mask & (1u << provider)) == 0)) {
        s->rb_e2_used_mask |= (1u << provider);
        extra_e2 = p->rb_e2_extra_hyper;
    }
    s->hyper_value = min_d(s->hyper_value + amount + extra_e2, p->rb_max_hyper);

    if (provider >= 0 && provider < 5) {
        // Remove previous chord before comparing OwnerAtk vs RobinS Atk (exact binary rule!)
        s->chord_turns[provider] = 0;
        s->chord_atk[provider] = 0.0;
        s->chord_cdmg[provider] = 0.0;
        LiveStats r_st = compute_char_stats(p, s, U_ROBINS, 1);
        LiveStats p_st = (provider == T_SERVANT) ? compute_servant_stats(p, s) : compute_char_stats(p, s, provider, 1);
        if (p_st.atk > r_st.atk) {
            s->chord_atk[provider] = r_st.hp_non_conv * (p->rb_a2_hp_base + s->hyper_value * p->rb_a2_hp_hyper);
            s->chord_cdmg[provider] = 0.0;
        } else {
            s->chord_atk[provider] = 0.0;
            s->chord_cdmg[provider] = p->rb_a2_cd_base + s->hyper_value * p->rb_a2_cd_hyper;
        }
        s->chord_turns[provider] = 2;
        s->chord_skip[provider] = (s->active_turn_owner == provider) ? 1 : 0;
    }
}

static void robins_enter_fever(const __global GpuTeamParams* p, GpuSimState* s) {
    if (s->rb_in_fever != 0) return;
    s->rb_in_fever = 1;
    if (p->rank[U_ROBINS] >= 4) {
        s->hyper_value = min_d(s->hyper_value + p->rb_e4_hyper, p->rb_max_hyper);
    }
    if (p->rank[U_ROBINS] >= 6 && s->rb_entered_fever_once == 0) {
        s->rb_entered_fever_once = 1;
        add_energy(p, s, U_ROBINS, 140.0, 1);
    }
    s->unit_present[U_ROBINS] = 2; // paused
    refresh_dynamic_buffs(p, s);
    LiveStats sv = compute_servant_stats(p, s);
    s->unit_present[U_SERVANT] = 1;
    s->unit_spd[U_SERVANT] = sv.spd;
    s->unit_av[U_SERVANT] = AV_PER_ACTION / sv.spd;

    s->unit_present[U_COUNTDOWN] = 1;
    s->unit_spd[U_COUNTDOWN] = p->rb_cd_spd;
    s->unit_av[U_COUNTDOWN] = AV_PER_ACTION / p->rb_cd_spd;
}

static void robins_check_thresholds(const __global GpuTeamParams* p, GpuSimState* s) {
    if (s->rb_servant_alive == 0) return;
    if (s->rb_member_count < 2 && s->hyper_value >= 6.0) s->rb_member_count = 2;
    if (s->rb_member_count < 3 && s->hyper_value >= 12.0) {
        s->rb_member_count = 3;
        robins_enter_fever(p, s);
    }
}

static void on_heal_event(const __global GpuTeamParams* p, GpuSimState* s, int healer, int target) {
    // Relic 125 on Huohuo
    if (healer == U_HUOHUO && target != U_HUOHUO && (p->relic_mask[U_HUOHUO] & (1u << 3)) != 0 && s->hh_r125_used == 0) {
        s->hh_r125_used = 1;
        s->r125_rain_turns = 2;
    }
    // RobinS A4 -> 12 Rhythm stacks
    if ((target == U_ROBINS || target == T_SERVANT) && healer != U_ROBINS) {
        s->rb_rhythm_stacks = 12;
    }
    // RobinS Passive: +1 hyper per turn per healer
    if (healer >= 0 && healer < 5 && ((s->rb_heal_used_mask & (1u << healer)) == 0)) {
        s->rb_heal_used_mask |= (1u << healer);
        robins_add_hyper(p, s, healer, 1.0, 1);
    }
    refresh_dynamic_buffs(p, s);
}

static inline double huohuo_calc_heal_cl(const __global GpuTeamParams* p, const GpuSimState* s, int tgt_u, double hp_pct, double flat) {
    LiveStats hh = compute_char_stats(p, s, U_HUOHUO, 1);
    double e4_bonus = 0.0;
    if (p->rank[U_HUOHUO] >= 4u) {
        double miss = clamp_d(1.0 - ally_hp_ratio_cl(s, tgt_u), 0.0, 1.0);
        e4_bonus = p->hh_e4_heal * miss;
    }
    return (hh.hp * hp_pct + flat) * (1.0 + hh.outgoing_heal + e4_bonus);
}

static void huohuo_trigger_dp(const __global GpuTeamParams* p, GpuSimState* s, int acting_unit) {
    if (s->hh_dp_turns == 0) return;

    int max_cands = (s->rb_servant_alive != 0u) ? 5 : 4;
    int lowest_u = U_ELLEN;
    double lowest_r = 1e30;
    for (int c = 0; c < max_cands; c++) {
        double r = ally_hp_ratio_cl(s, c);
        if (r < lowest_r - 1e-9) {
            lowest_r = r;
            lowest_u = c;
        }
    }
    uint extra_low_mask = 0u;
    for (int c = 0; c < max_cands; c++) {
        if (c != acting_unit && c != lowest_u && ally_hp_ratio_cl(s, c) <= p->hh_dp_low_thresh + 1e-9) {
            extra_low_mask |= (1u << c);
        }
    }

    // 1. Heal acting unit
    double h1 = huohuo_calc_heal_cl(p, s, acting_unit, p->hh_dp_pct, p->hh_dp_flat);
    apply_ally_heal_cl(s, acting_unit, h1);
    add_energy(p, s, U_HUOHUO, p->hh_a6_energy, 0);
    on_heal_event(p, s, U_HUOHUO, acting_unit);
    if (p->rank[U_HUOHUO] >= 6 && acting_unit >= 0 && acting_unit < 4) {
        s->hh_e6_turns[acting_unit] = 2;
        s->hh_e6_skip[acting_unit] = (s->active_turn_owner == acting_unit) ? 1 : 0;
    }

    // 2. Heal dynamically lowest HP% ally
    double h2 = huohuo_calc_heal_cl(p, s, lowest_u, p->hh_dp_pct, p->hh_dp_flat);
    apply_ally_heal_cl(s, lowest_u, h2);
    add_energy(p, s, U_HUOHUO, p->hh_a6_energy, 0);
    on_heal_event(p, s, U_HUOHUO, lowest_u);
    if (p->rank[U_HUOHUO] >= 6 && lowest_u >= 0 && lowest_u < 4) {
        s->hh_e6_turns[lowest_u] = 2;
        s->hh_e6_skip[lowest_u] = (s->active_turn_owner == lowest_u) ? 1 : 0;
    }

    // 3. Heal any additional allies currently <= 50% HP
    for (int c = 0; c < max_cands; c++) {
        if ((extra_low_mask & (1u << c)) != 0u) {
            double hx = huohuo_calc_heal_cl(p, s, c, p->hh_dp_pct, p->hh_dp_flat);
            apply_ally_heal_cl(s, c, hx);
            add_energy(p, s, U_HUOHUO, p->hh_a6_energy, 0);
            on_heal_event(p, s, U_HUOHUO, c);
            if (p->rank[U_HUOHUO] >= 6 && c >= 0 && c < 4) {
                s->hh_e6_turns[c] = 2;
                s->hh_e6_skip[c] = (s->active_turn_owner == c) ? 1 : 0;
            }
        }
    }
}

static void astra_on_after_basic(const __global GpuTeamParams* p, GpuSimState* s) {
    if (s->astra_ult_turns == 0 || s->astra_cur_hit_mask == 0) return;
    LiveStats st = compute_char_stats(p, s, U_ASTRA, 1);
    if (p->rank[U_ASTRA] >= 1 && s->astra_cur_is_basic != 0 && s->astra_cur_basic_dmg > 0.0) {
        int main_t = 0;
        for (uint t = 0; t < p->enemy_count; t++) {
            if ((s->astra_cur_hit_mask & (1u << t)) != 0) { main_t = (int)t; break; }
        }
        double true_v = s->astra_cur_basic_dmg * p->astra_e1_true_ratio;
        apply_hit(p, s, U_ASTRA, main_t, SK_ADD, 1, EL_QUANTUM, &st, 0.0, 0.0, true_v, 1, 0.0, 0.0, 0.0, 0.0, 0);
    }
    for (uint t = 0; t < p->enemy_count; t++) {
        if ((s->astra_cur_hit_mask & (1u << t)) != 0) {
            apply_hit(p, s, U_ASTRA, (int)t, SK_ADD, 0, EL_QUANTUM, &st, st.atk, p->astra_ult_pursued, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 0);
        }
    }
}

static void gear_on_before_skill(const __global GpuTeamParams* p, GpuSimState* s, int cid, int sk_type) {
    s->rb_cur_skill_unit = cid;
    if (cid == U_ELLEN && p->lc_id[U_ELLEN] == 23066) {
        if (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL) {
            s->lc23066_wave_turns = 2;
        } else if (sk_type == SK_ULTRA) {
            s->lc23066_hunt_turns = 3;
            s->lc23066_hunt_skip = (s->active_turn_owner == cid) ? 1 : 0;
        }
    }
    if ((p->relic_mask[cid] & (1u << 0)) != 0 && (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL)) {
        s->r134_atk_turns[cid] = 2;
    }
    refresh_dynamic_buffs(p, s);
}

static void gear_on_after_attack(const __global GpuTeamParams* p, GpuSimState* s, int cid) {
    uint lc = p->lc_id[cid];
    if (lc == 20012 || lc == 21004) {
        if (s->lc_atk_e_used[cid] < 1) {
            s->lc_atk_e_used[cid] += 1;
            double eb = (lc == 20012) ? p->lc_p[cid * 4 + 0] : p->lc_p[cid * 4 + 1];
            add_energy(p, s, cid, eb, 0);
        }
    } else if (lc == 21048) {
        uint cap = (uint)p->lc_p[cid * 4 + 2];
        if (cap == 0) cap = 2;
        int any_broken = 0;
        for (uint t = 0; t < p->enemy_count; t++) if (s->enemy_broken[t] != 0) any_broken = 1;
        if (s->lc_atk_e_used[cid] < cap && any_broken) {
            s->lc_atk_e_used[cid] += 1;
            add_energy(p, s, cid, p->lc_p[cid * 4 + 1], 0);
        }
    }
}

static NOINLINE void gear_on_after_skill(const __global GpuTeamParams* p, GpuSimState* s, int cid, int sk_type) {
    uint lc = p->lc_id[cid];
    if (lc == 23067 && sk_type == SK_ULTRA) {
        double adv = p->lc_p[cid * 4 + 1];
        for (int t = 0; t < 4; t++) apply_action_advance(s, cid, t, adv);
        if (s->rb_servant_alive != 0 && s->rb_in_fever != 0) apply_action_advance(s, cid, U_SERVANT, adv);
        s->lc23067_echo_turns = (uint)p->lc_p[cid * 4 + 3];
        if (s->lc23067_echo_turns == 0) s->lc23067_echo_turns = 4;
    }
    if (lc == 23063 && sk_type == SK_ULTRA) {
        if (s->sp < 5) s->sp += 1;
    }
    if (lc == 21018 && sk_type == SK_ULTRA) {
        double adv = p->lc_p[cid * 4 + 0];
        for (int t = 0; t < 4; t++) apply_action_advance(s, cid, t, adv);
        if (s->rb_servant_alive != 0 && s->rb_in_fever != 0) apply_action_advance(s, cid, U_SERVANT, adv);
    }
    if (lc == 21007 && sk_type == SK_SKILL) {
        double eb = p->lc_p[cid * 4 + 1];
        for (int t = 0; t < 4; t++) add_energy(p, s, t, eb, 0);
    }
    if (lc == 20015 && (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL)) {
        apply_reduce_action_delay(s, cid, cid, p->lc_p[cid * 4 + 0]);
    }
    if (lc == 21036 && (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL || sk_type == SK_SKILL || sk_type == SK_ULTRA)) {
        if (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL) s->lc21036_mode = 1;
        else if (sk_type == SK_SKILL) s->lc21036_mode = 2;
        else s->lc21036_mode = 3;
    }
    if (lc == 22002 && sk_type == SK_ULTRA) {
        s->lc22002_turns[cid] = 1;
        s->lc22002_skip[cid] = (s->active_turn_owner == cid) ? 1 : 0;
    }
    if (lc == 22005 && sk_type == SK_SKILL) {
        if (s->lc22005_stacks[cid] < 3) s->lc22005_stacks[cid] += 1;
    }
    if ((p->relic_mask[cid] & (1u << 9)) != 0 && sk_type == SK_ULTRA) {
        s->r104_cd_turns[cid] = 2;
        s->r104_cd_skip[cid] = (s->active_turn_owner == cid) ? 1 : 0;
    }
    if (lc == 24005 && sk_type == SK_SKILL) {
        for (int t = 0; t < 4; t++) {
            s->lc24005_dmg_turns[t] = 3;
            s->lc24005_dmg_skip[t] = (s->active_turn_owner == t) ? 1 : 0;
        }
        if (s->rb_servant_alive != 0) {
            s->lc24005_dmg_turns[T_SERVANT] = 3;
            s->lc24005_dmg_skip[T_SERVANT] = (s->active_turn_owner == T_SERVANT) ? 1 : 0;
        }
    }
    if ((p->relic_mask[cid] & (1u << 1)) != 0 && sk_type == SK_ULTRA) {
        apply_action_advance(s, cid, cid, p->relic_110_adv);
    }
    if ((p->relic_mask[cid] & (1u << 2)) != 0 && sk_type == SK_ULTRA && (cid == U_HUOHUO || cid == U_ROBINS)) {
        for (int t = 0; t < 4; t++) {
            s->r114_spd_turns[t] = 1;
            s->r114_spd_skip[t] = (s->active_turn_owner == t) ? 1 : 0;
        }
        if (s->rb_servant_alive != 0) {
            s->r114_spd_turns[T_SERVANT] = 1;
            s->r114_spd_skip[T_SERVANT] = (s->active_turn_owner == T_SERVANT) ? 1 : 0;
        }
    }
    if ((p->relic_mask[cid] & (1u << 4)) != 0 && (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL || sk_type == SK_SKILL)) {
        if (cid == U_ROBINS && s->rb_servant_alive != 0) s->r127_active = 1;
        else if (cid == U_ROBINS) s->r127_active = 0;
    }
    if (s->rb_cur_skill_unit == cid) s->rb_cur_skill_unit = -1;
    refresh_dynamic_buffs(p, s);
    // Fever InsertAbility executes AFTER OnAfterUseSkill (DDD 21018 / 23067 / Eagle 110 / Relic 127)!
    robins_check_thresholds(p, s);
}

static void on_ally_attack_start(const __global GpuTeamParams* p, GpuSimState* s, int attacker, int sk_type, int can_e2) {
    double gain = 1.0;
    int gcheck = (attacker == T_SERVANT) ? U_ROBINS : attacker;
    if (s->rb_guest_target == gcheck && s->rb_guest_turns > 0) {
        gain += p->rb_ult_guest_hyper;
    }
    robins_add_hyper(p, s, attacker, gain, can_e2);
    if (attacker == U_ELLEN && sk_type != SK_FUA && p->lc_id[U_ELLEN] == 24000) {
        uint max_st = (uint)(p->lc_p[1] + 0.5);
        if (max_st == 0) max_st = 4;
        if (s->lc24000_stacks < max_st) s->lc24000_stacks += 1;
    }
    uint add_notes = (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL) ? 2 : 1;
    uint ns = s->astra_note_stacks + add_notes;
    s->astra_note_stacks = (ns > p->astra_note_max) ? p->astra_note_max : ns;
    s->astra_note_turns = p->astra_note_dur;
    refresh_dynamic_buffs(p, s);
}

static NOINLINE void on_ally_attack_finished(const __global GpuTeamParams* p, GpuSimState* s, int attacker, int sk_type, int is_ellen_eb, int is_summon, int trig_ellen_tal) {
    // 0a. Quantum Entanglement hit stacking (+1 stack per attack on already-entangled enemy, max 5)
    uint ent_hits = s->cur_attack_entangle_mask & s->cur_attack_hit_enemy_mask;
    if (ent_hits != 0u) {
        for (uint t = 0; t < p->enemy_count; t++) {
            if ((ent_hits & (1u << t)) != 0u && s->enemy_entangle_by[t] >= 0 && s->enemy_entangle_stacks[t] < 5u) {
                s->enemy_entangle_stacks[t] += 1u;
            }
        }
    }
    // 0b. Consume 【焕新】 if used, then post-attack 【侵蚀】 recovery (20% * hit_cnt of erosion_hp)
    int hx_u = (sk_type == SK_MEMO) ? T_SERVANT : (is_summon ? -1 : attacker);
    if (hx_u >= 0 && hx_u < 5) {
        if (s->cur_attack_huanxin_used != 0u) {
            s->ally_huanxin[hx_u] = 0u;
            s->cur_attack_huanxin_used = 0u;
        }
        uint hit_mask = s->cur_attack_hit_enemy_mask;
        if (hit_mask != 0u && s->ally_erosion[hx_u] > 1e-9) {
            uint hit_cnt = popcount(hit_mask);
            double pct = min_d(1.0, 0.20 * (double)hit_cnt);
            apply_ally_heal_cl(s, hx_u, s->ally_erosion[hx_u] * pct);
        }
    } else {
        s->cur_attack_huanxin_used = 0u;
    }

    if (!is_summon && (sk_type == SK_NORMAL || sk_type == SK_ENH_NORMAL)) {
        astra_on_after_basic(p, s);
    }
    if (trig_ellen_tal && !is_ellen_eb) {
        ellen_gain_charge(p, s, 1);
    }
    if (!is_summon && attacker >= 0 && attacker < 4) {
        gear_on_after_attack(p, s, attacker);
    }
    refresh_dynamic_buffs(p, s);
}

static inline void begin_attack_tracking(const __global GpuTeamParams* p, GpuSimState* s) {
    s->astra_cur_is_basic = 0;
    s->astra_cur_basic_dmg = 0.0;
    s->astra_cur_hit_mask = 0;
    s->cur_attack_hit_enemy_mask = 0u;
    s->cur_attack_huanxin_used = 0u;
    uint em = 0u;
    for (uint t = 0; t < p->enemy_count; t++) {
        if (s->enemy_entangle_by[t] >= 0) em |= (1u << t);
    }
    s->cur_attack_entangle_mask = em;
}

static inline int primary_enemy_index(const GpuSimState* s, int prefer_mark) {
    if (prefer_mark && s->enemy_hunt_mark >= 0) return s->enemy_hunt_mark;
    return 0;
}

static inline void ensure_hunt_mark(GpuSimState* s) {
    if (s->enemy_hunt_mark < 0) s->enemy_hunt_mark = 0;
}

// ── Character Skills & Ults ──

static void ellen_try_e6_extra(const __global GpuTeamParams* p, GpuSimState* s) {
    if (s->ellen_e6_stacks > 0) {
        s->ellen_e6_stacks -= 1;
        ellen_gain_charge(p, s, p->ellen_e6_charge);
        if (s->extra_len < 4) {
            s->extra_queue[s->extra_len++] = U_ELLEN;
        }
    }
}

static NOINLINE void ellen_sharkboo_act(const __global GpuTeamParams* p, GpuSimState* s) {
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ELLEN, SK_FUA, 0);
    int primary = primary_enemy_index(s, 1);
    LiveStats st = compute_char_stats(p, s, U_ELLEN, 1);
    apply_hit(p, s, U_ELLEN, primary, SK_FUA, 0, EL_ICE, &st, st.atk, p->ellen_shark_mult, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    add_energy(p, s, U_ELLEN, 5.0, 0);
    ellen_gain_charge(p, s, 1);
    if (p->rank[U_ELLEN] >= 2) {
        ellen_gain_charge(p, s, p->ellen_e2_shark_charge);
        s->ellen_e2_cdmg = 1;
    }
    on_ally_attack_finished(p, s, U_ELLEN, SK_FUA, 0, 1, 0);
    robins_check_thresholds(p, s);
}

static NOINLINE void ellen_cast_basic(const __global GpuTeamParams* p, GpuSimState* s, int is_zero_link) {
    gear_on_before_skill(p, s, U_ELLEN, SK_NORMAL);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ELLEN, SK_NORMAL, 1);
    int primary = primary_enemy_index(s, 1);
    LiveStats st = compute_char_stats(p, s, U_ELLEN, 1);
    apply_hit(p, s, U_ELLEN, primary, SK_NORMAL, 0, EL_ICE, &st, st.atk, p->ellen_basic_mult, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    if (!is_zero_link) gain_sp(s, 1);
    add_energy(p, s, U_ELLEN, 20.0, 0);
    if (is_zero_link) {
        ellen_gain_charge(p, s, 1);
    }
    on_ally_attack_finished(p, s, U_ELLEN, SK_NORMAL, 0, 0, 1);
    gear_on_after_skill(p, s, U_ELLEN, SK_NORMAL);
}

static NOINLINE void ellen_cast_skill(const __global GpuTeamParams* p, GpuSimState* s) {
    spend_sp(s, 1);
    gear_on_before_skill(p, s, U_ELLEN, SK_SKILL);
    begin_attack_tracking(p, s);
    ellen_gain_charge(p, s, p->ellen_skill_charge);
    int primary = primary_enemy_index(s, 1);
    s->enemy_hunt_mark = primary;
    on_ally_attack_start(p, s, U_ELLEN, SK_SKILL, 1);
    LiveStats st = compute_char_stats(p, s, U_ELLEN, 1);
    apply_hit(p, s, U_ELLEN, primary, SK_SKILL, 0, EL_ICE, &st, st.atk, p->ellen_skill_main, 0.0, 0, 20.0, 0.0, 0.0, 0.0, 1);
    if (primary > 0) apply_hit(p, s, U_ELLEN, primary - 1, SK_SKILL, 0, EL_ICE, &st, st.atk, p->ellen_skill_adj, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    if ((uint)(primary + 1) < p->enemy_count) apply_hit(p, s, U_ELLEN, primary + 1, SK_SKILL, 0, EL_ICE, &st, st.atk, p->ellen_skill_adj, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    add_energy(p, s, U_ELLEN, 30.0, 0);
    on_ally_attack_finished(p, s, U_ELLEN, SK_SKILL, 0, 0, 1);
    gear_on_after_skill(p, s, U_ELLEN, SK_SKILL);
}

static NOINLINE void ellen_cast_eb(const __global GpuTeamParams* p, GpuSimState* s, int is_zero_link) {
    gear_on_before_skill(p, s, U_ELLEN, SK_ENH_NORMAL);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ELLEN, SK_ENH_NORMAL, 1);

    uint consumed = 0;
    if (!is_zero_link) {
        consumed = s->ellen_charge;
        s->ellen_charge = 0;
    }
    uint bounces = is_zero_link ? 3 : ((consumed > 3) ? (consumed - 3) : 0);
    int primary = primary_enemy_index(s, 1);
    if (!is_zero_link || s->enemy_hunt_mark < 0) s->enemy_hunt_mark = primary;

    double extra_def_ig = (p->rank[U_ELLEN] >= 4) ? p->ellen_e4_defig : 0.0;
    double extra_res_pen = 0.0;
    if (p->rank[U_ELLEN] >= 1) extra_res_pen += p->ellen_e1_pen;
    if (p->rank[U_ELLEN] >= 6) extra_res_pen += p->ellen_e6_pen;
    double extra_cdmg = 0.0;
    if (s->ellen_e2_cdmg != 0) {
        s->ellen_e2_cdmg = 0;
        extra_cdmg = p->ellen_e2_cdmg;
    }

    LiveStats st = compute_char_stats(p, s, U_ELLEN, 1);
    apply_hit(p, s, U_ELLEN, primary, SK_ENH_NORMAL, 0, EL_ICE, &st, st.atk, p->ellen_eb_main, 0.0, 0, 20.0, extra_cdmg, extra_def_ig, extra_res_pen, 1);

    int pool[3];
    uint pool_len = 0;
    pool[pool_len++] = primary;
    if (primary > 0) {
        pool[pool_len++] = primary - 1;
        apply_hit(p, s, U_ELLEN, primary - 1, SK_ENH_NORMAL, 0, EL_ICE, &st, st.atk, p->ellen_eb_adj, 0.0, 0, 10.0, extra_cdmg, extra_def_ig, extra_res_pen, 1);
    }
    if ((uint)(primary + 1) < p->enemy_count) {
        pool[pool_len++] = primary + 1;
        apply_hit(p, s, U_ELLEN, primary + 1, SK_ENH_NORMAL, 0, EL_ICE, &st, st.atk, p->ellen_eb_adj, 0.0, 0, 10.0, extra_cdmg, extra_def_ig, extra_res_pen, 1);
    }
    for (uint bi = 0; bi < bounces; bi++) {
        int bt = pool[rng_gen_range(s, pool_len)];
        apply_hit(p, s, U_ELLEN, bt, SK_ENH_NORMAL, 0, EL_ICE, &st, st.atk, p->ellen_eb_bounce, 0.0, 0, 0.0, extra_cdmg, extra_def_ig, extra_res_pen, 1);
    }

    add_energy(p, s, U_ELLEN, 20.0, 0);
    if (!is_zero_link && consumed >= 6 && p->rank[U_ELLEN] >= 1) {
        apply_reduce_action_delay(s, U_ELLEN, U_ELLEN, p->ellen_e1_adv);
    }
    on_ally_attack_finished(p, s, U_ELLEN, SK_ENH_NORMAL, 1, 0, 0);
    gear_on_after_skill(p, s, U_ELLEN, SK_ENH_NORMAL);

    if (p->rank[U_ELLEN] >= 2) {
        ellen_sharkboo_act(p, s);
    }
}

static NOINLINE void astra_cast_basic(const __global GpuTeamParams* p, GpuSimState* s) {
    gear_on_before_skill(p, s, U_ASTRA, SK_NORMAL);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ASTRA, SK_NORMAL, 1);
    int primary = primary_enemy_index(s, 1);
    LiveStats st = compute_char_stats(p, s, U_ASTRA, 1);
    apply_hit(p, s, U_ASTRA, primary, SK_NORMAL, 0, EL_QUANTUM, &st, st.atk, p->astra_basic_mult, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    gain_sp(s, 1);
    add_energy(p, s, U_ASTRA, 20.0, 0);
    on_ally_attack_finished(p, s, U_ASTRA, SK_NORMAL, 0, 0, 1);
    gear_on_after_skill(p, s, U_ASTRA, SK_NORMAL);
}

static NOINLINE void astra_cast_eb(const __global GpuTeamParams* p, GpuSimState* s, int is_zero_link) {
    gear_on_before_skill(p, s, U_ASTRA, SK_ENH_NORMAL);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ASTRA, SK_ENH_NORMAL, 1);
    LiveStats st = compute_char_stats(p, s, U_ASTRA, 1);
    for (uint t = 0; t < p->enemy_count; t++) {
        apply_hit(p, s, U_ASTRA, (int)t, SK_ENH_NORMAL, 0, EL_QUANTUM, &st, st.atk, p->astra_eb_mult, 0.0, 0, 20.0, 0.0, 0.0, 0.0, 1);
    }
    if (!is_zero_link) gain_sp(s, 1);
    add_energy(p, s, U_ASTRA, p->astra_a4_energy, 0);
    add_energy(p, s, U_ASTRA, 30.0, 0);
    on_ally_attack_finished(p, s, U_ASTRA, SK_ENH_NORMAL, 0, 0, 1);
    gear_on_after_skill(p, s, U_ASTRA, SK_ENH_NORMAL);
}

static NOINLINE void astra_cast_dance(const __global GpuTeamParams* p, GpuSimState* s) {
    gear_on_before_skill(p, s, U_ASTRA, SK_NORMAL);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ASTRA, SK_NORMAL, 1);
    int primary = primary_enemy_index(s, 1);
    LiveStats st = compute_char_stats(p, s, U_ASTRA, 1);
    apply_hit(p, s, U_ASTRA, primary, SK_NORMAL, 0, EL_QUANTUM, &st, st.atk, p->astra_dance_main, 0.0, 0, 20.0, 0.0, 0.0, 0.0, 1);
    if (primary > 0) apply_hit(p, s, U_ASTRA, primary - 1, SK_NORMAL, 0, EL_QUANTUM, &st, st.atk, p->astra_dance_adj, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    if ((uint)(primary + 1) < p->enemy_count) apply_hit(p, s, U_ASTRA, primary + 1, SK_NORMAL, 0, EL_QUANTUM, &st, st.atk, p->astra_dance_adj, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    add_energy(p, s, U_ASTRA, 10.0, 0);
    on_ally_attack_finished(p, s, U_ASTRA, SK_NORMAL, 0, 0, 1);
    gear_on_after_skill(p, s, U_ASTRA, SK_NORMAL);
}

static NOINLINE void ellen_cast_ult(const __global GpuTeamParams* p, GpuSimState* s) {
    gear_on_before_skill(p, s, U_ELLEN, SK_ULTRA);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ELLEN, SK_ULTRA, 1);
    LiveStats st = compute_char_stats(p, s, U_ELLEN, 1);
    for (uint t = 0; t < p->enemy_count; t++) {
        int has_mark = (s->enemy_hunt_mark == (int)t) ? 1 : 0;
        apply_hit(p, s, U_ELLEN, (int)t, SK_ULTRA, 0, EL_ICE, &st, st.atk, p->ellen_ult_aoe, 0.0, 0, 20.0, 0.0, 0.0, 0.0, 1);
        if (has_mark) {
            apply_hit(p, s, U_ELLEN, (int)t, SK_ULTRA, 0, EL_ICE, &st, st.atk, p->ellen_ult_mark, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 1);
        }
    }
    add_energy(p, s, U_ELLEN, 5.0, 0);
    if (p->rank[U_ELLEN] >= 6) {
        uint ns = s->ellen_e6_stacks + 1;
        s->ellen_e6_stacks = (ns > p->ellen_e6_max_stacks) ? p->ellen_e6_max_stacks : ns;
    }
    on_ally_attack_finished(p, s, U_ELLEN, SK_ULTRA, 0, 0, 1);
    gear_on_after_skill(p, s, U_ELLEN, SK_ULTRA);

    // Zero-Link: Ellen auto 冰海潜游式 -> Astra 共舞 -> Astra Extra Turn -> Ellen E6 Extra Turn!
    ellen_cast_eb(p, s, 1);
    astra_cast_dance(p, s);
    if (s->extra_len < 4) s->extra_queue[s->extra_len++] = U_ASTRA;
    ellen_try_e6_extra(p, s);
}

static NOINLINE void astra_cast_ult(const __global GpuTeamParams* p, GpuSimState* s) {
    gear_on_before_skill(p, s, U_ASTRA, SK_ULTRA);
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, U_ASTRA, SK_ULTRA, 1);
    // 4.7.55 binary (`Avatar_Astra_00_Skill03_Phase02`): deploy Ult Field BEFORE Ult AoE damage
    s->astra_ult_turns = p->astra_ult_dur;
    LiveStats st = compute_char_stats(p, s, U_ASTRA, 1);
    for (uint t = 0; t < p->enemy_count; t++) {
        apply_hit(p, s, U_ASTRA, (int)t, SK_ULTRA, 0, EL_QUANTUM, &st, st.atk, p->astra_ult_mult, 0.0, 0, 20.0, 0.0, 0.0, 0.0, 1);
    }
    add_energy(p, s, U_ASTRA, 5.0, 0);
    if (p->rank[U_ASTRA] >= 6) {
        s->astra_ult_count += 1;
        if (s->astra_ult_count == 1 || ((s->astra_ult_count - 1) % 4) == 0) {
            add_energy(p, s, U_ASTRA, 240.0, 1);
        }
    }
    on_ally_attack_finished(p, s, U_ASTRA, SK_ULTRA, 0, 0, 1);
    gear_on_after_skill(p, s, U_ASTRA, SK_ULTRA);

    // Zero-Link: Astra auto 高歌 -> Ellen 利齿修剪法 -> Ellen 冰海潜游式 -> E6 Extra Turn!
    astra_cast_eb(p, s, 1);
    ellen_cast_basic(p, s, 1);
    ellen_cast_eb(p, s, 1);
    ellen_try_e6_extra(p, s);
}

static NOINLINE void robins_cast_ult(const __global GpuTeamParams* p, GpuSimState* s, int tgt) {
    if (tgt < 0 || tgt >= 4 || tgt == U_ROBINS) tgt = U_ELLEN;
    gear_on_before_skill(p, s, U_ROBINS, SK_ULTRA);
    apply_reduce_action_delay(s, U_ROBINS, tgt, p->rb_ult_adv);
    add_energy(p, s, tgt, p->max_energy[tgt] * p->rb_ult_sp_pct, 1);
    s->rb_guest_target = tgt;
    s->rb_guest_turns = 2;
    add_energy(p, s, U_ROBINS, 5.0, 0);
    // Relic 121 (司铎 4pc)
    if ((p->relic_mask[U_ROBINS] & (1u << 10)) != 0) {
        if (s->r121_cd_stacks[tgt] < 2) s->r121_cd_stacks[tgt] += 1;
        s->r121_cd_turns[tgt] = 2;
        s->r121_cd_skip[tgt] = (s->active_turn_owner == tgt) ? 1 : 0;
    }
    gear_on_after_skill(p, s, U_ROBINS, SK_ULTRA);
}

static NOINLINE void huohuo_cast_ult(const __global GpuTeamParams* p, GpuSimState* s) {
    gear_on_before_skill(p, s, U_HUOHUO, SK_ULTRA);
    for (int t = 0; t < 3; t++) {
        add_energy(p, s, t, p->max_energy[t] * p->hh_ult_sp_pct, 1);
        s->hh_ult_turns[t] = p->hh_ult_dur;
        s->hh_ult_skip[t] = (s->active_turn_owner == t) ? 1 : 0;
    }
    s->hh_dp_turns = p->hh_dp_dur;
    add_energy(p, s, U_HUOHUO, 5.0, 0);
    gear_on_after_skill(p, s, U_HUOHUO, SK_ULTRA);
}

static NOINLINE void robins_servant_act(const __global GpuTeamParams* p, GpuSimState* s) {
    s->rb_cur_skill_unit = T_SERVANT;
    begin_attack_tracking(p, s);
    on_ally_attack_start(p, s, T_SERVANT, SK_MEMO, 1);
    LiveStats st = compute_servant_stats(p, s);
    for (uint t = 0; t < p->enemy_count; t++) {
        apply_hit(p, s, U_ROBINS, (int)t, SK_MEMO, 0, EL_WIND, &st, st.hp, p->rb_serv_mult, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
    }
    if (p->rank[U_ROBINS] >= 1 && s->e1_recorded_damage > 0.0) {
        double ratio = p->rb_e1_base + s->hyper_value * p->rb_e1_hyper;
        double td = s->e1_recorded_damage * ratio;
        apply_hit(p, s, U_ROBINS, 0, SK_ADD, 1, EL_WIND, &st, 0.0, 0.0, td, 1, 0.0, 0.0, 0.0, 0.0, 0);
        s->e1_recorded_damage *= (1.0 - p->rb_e1_clear);
    }
    add_energy(p, s, U_ROBINS, 20.0, 0);
    on_ally_attack_finished(p, s, T_SERVANT, SK_MEMO, 0, 1, 0);
    robins_check_thresholds(p, s);
    if (s->rb_cur_skill_unit == T_SERVANT) s->rb_cur_skill_unit = -1;
}

static void robins_countdown_act(const __global GpuTeamParams* p, GpuSimState* s) {
    if (p->rank[U_ROBINS] >= 6) add_energy(p, s, U_ROBINS, 140.0, 1);
    double cost = max_d(s->hyper_value * p->rb_cd_ratio_cost, p->rb_cd_min_cost);
    s->hyper_value = max_d(s->hyper_value - cost, 0.0);
    if (s->hyper_value <= 1e-6) {
        s->hyper_value = 0.0;
        s->rb_in_fever = 0;
        s->rb_servant_alive = 0;
        s->rb_member_count = 0;
        s->e1_recorded_damage = 0.0;
        s->lc20022_stacks = 0;
        s->ally_erosion[T_SERVANT] = 0.0;
        s->ally_huanxin[T_SERVANT] = 0u;
        s->unit_present[U_SERVANT] = 0;
        s->unit_present[U_COUNTDOWN] = 0;
        s->unit_present[U_ROBINS] = 1;
        refresh_dynamic_buffs(p, s);
        apply_action_advance(s, U_SERVANT, U_ROBINS, p->rb_exit_adv);
    } else {
        refresh_dynamic_buffs(p, s);
    }
}

// ── Turn Lifecycle (100% Real-HSR Parity!) ──

static inline void reset_global_per_turn_flags(GpuSimState* s) {
    s->rb_a4_used_this_turn = 0;
    s->rb_e2_used_mask = 0;
    s->rb_heal_used_mask = 0;
    for (int i = 0; i < 4; i++) s->lc_atk_e_used[i] = 0;
}

static inline void tick_dec(uint* turns, uint* skip) {
    if (*turns == 0) return;
    if (*skip != 0) {
        *skip = 0;
        return;
    }
    *turns -= 1;
}

static void tick_turn_start(GpuSimState* s, int actor) {
    // SourceTurnStart buffs
    if (actor == U_ASTRA) {
        if (s->astra_sk2_turns > 0) s->astra_sk2_turns -= 1;
        if (s->astra_ult_turns > 0) s->astra_ult_turns -= 1;
        if (s->astra_note_turns > 0) {
            s->astra_note_turns -= 1;
            if (s->astra_note_turns == 0) s->astra_note_stacks = 0;
        }
        if (s->lc23067_echo_turns > 0) s->lc23067_echo_turns -= 1;
    } else if (actor == U_HUOHUO) {
        if (s->hh_dp_turns > 0) s->hh_dp_turns -= 1;
    } else if (actor == U_ROBINS) {
        if (s->lc23063_new_voice_turns > 0) s->lc23063_new_voice_turns -= 1;
    }
    // TargetTurnStart: RobinS 特邀嘉宾
    if (s->rb_guest_target == actor && s->rb_guest_turns > 0) {
        s->rb_guest_turns -= 1;
        if (s->rb_guest_turns == 0) s->rb_guest_target = -1;
    }
}

static void tick_turn_end(GpuSimState* s, int actor) {
    if (actor < 0 || actor >= 5) return;
    tick_dec(&s->chord_turns[actor], &s->chord_skip[actor]);
    if (s->chord_turns[actor] == 0) { s->chord_atk[actor] = 0.0; s->chord_cdmg[actor] = 0.0; }
    tick_dec(&s->lc24005_dmg_turns[actor], &s->lc24005_dmg_skip[actor]);
    tick_dec(&s->r114_spd_turns[actor], &s->r114_spd_skip[actor]);
    if (actor < 4) {
        if (s->rb_maze_turns[actor] > 0) s->rb_maze_turns[actor] -= 1;
        tick_dec(&s->hh_ult_turns[actor], &s->hh_ult_skip[actor]);
        tick_dec(&s->hh_e6_turns[actor], &s->hh_e6_skip[actor]);
        if (s->r134_atk_turns[actor] > 0) s->r134_atk_turns[actor] -= 1;
        if (s->lc20019_turns[actor] > 0) s->lc20019_turns[actor] -= 1;
        tick_dec(&s->lc22002_turns[actor], &s->lc22002_skip[actor]);
        tick_dec(&s->r104_cd_turns[actor], &s->r104_cd_skip[actor]);
        tick_dec(&s->r121_cd_turns[actor], &s->r121_cd_skip[actor]);
        if (s->r121_cd_turns[actor] == 0) s->r121_cd_stacks[actor] = 0;
        if (actor == U_ELLEN) {
            if (s->lc23066_wave_turns > 0) s->lc23066_wave_turns -= 1;
            tick_dec(&s->lc23066_hunt_turns, &s->lc23066_hunt_skip);
            tick_dec(&s->lc24000_dmg_turns, &s->lc24000_dmg_skip);
        }
        if (actor == U_HUOHUO) {
            if (s->r125_rain_turns > 0) s->r125_rain_turns -= 1;
        }
    }
}

static NOINLINE void on_avatar_turn_end(const __global GpuTeamParams* p, GpuSimState* s, int cid) {
    if (cid == U_ELLEN) s->ellen_a4_pulls = 0;
    tick_turn_end(s, cid);
    refresh_dynamic_buffs(p, s);
    s->active_turn_owner = -1;
    s->is_extra_turn = 0;
    s->pending_actor = -1;
    if (cid == U_ELLEN) ellen_try_e6_extra(p, s);
}

static void finish_pending_turn_end(const __global GpuTeamParams* p, GpuSimState* s) {
    if (s->pending_actor >= 0 || s->suspended_normal_actor >= 0) return;
    if (s->turn_action_done == 0 && s->pending_turn_end_owner < 0) return;
    s->turn_action_done = 0;
    if (s->pending_turn_end_owner >= 0) {
        int cid = s->pending_turn_end_owner;
        s->pending_turn_end_owner = -1;
        on_avatar_turn_end(p, s, cid);
        refresh_dynamic_buffs(p, s);
    } else {
        s->active_turn_owner = -1;
        s->is_extra_turn = 0;
        s->pending_actor = -1;
    }
}

static void huohuo_qpq_turn_start(const __global GpuTeamParams* p, GpuSimState* s) {
    if (p->lc_id[U_HUOHUO] != 21021) return;
    double thresh = p->lc_p[U_HUOHUO * 4 + 0];
    double amt = p->lc_p[U_HUOHUO * 4 + 1];
    int elig[3];
    uint ecnt = 0;
    for (int i = 0; i < 3; i++) {
        if ((s->energy[i] / p->max_energy[i]) < thresh - 1e-9) {
            elig[ecnt++] = i;
        }
    }
    if (ecnt == 0) return;
    int picked = elig[0];
    if (p->qpq_mode == 0) {
        for (int k = 0; k < 3; k++) {
            int want = (int)p->qpq_prio[k];
            for (uint j = 0; j < ecnt; j++) {
                if (elig[j] == want) { picked = want; k = 3; break; }
            }
        }
    } else if (p->qpq_mode == 1) {
        double best_r = 999.0;
        for (uint j = 0; j < ecnt; j++) {
            int id = elig[j];
            double r = s->energy[id] / p->max_energy[id];
            if (r < best_r) { best_r = r; picked = id; }
        }
    } else {
        picked = elig[rng_gen_range(s, ecnt)];
    }
    add_energy(p, s, picked, amt, 0);
}

static NOINLINE void on_avatar_turn_start(const __global GpuTeamParams* p, GpuSimState* s, int cid) {
    reset_global_per_turn_flags(s);
    ensure_hunt_mark(s);
    tick_turn_start(s, cid);
    refresh_dynamic_buffs(p, s);
    if (cid == U_HUOHUO) {
        s->hh_r125_used = 0;
        huohuo_qpq_turn_start(p, s);
    }
    if (cid == U_ELLEN && p->rank[U_ELLEN] >= 1) {
        ellen_gain_charge(p, s, p->ellen_e1_turn_charge);
    }
    huohuo_trigger_dp(p, s, cid);
    refresh_dynamic_buffs(p, s);
}

static void finish_enemy_turn_debuffs_cl(const __global GpuTeamParams* p, GpuSimState* s, int ei) {
    if (s->enemy_atk_down_turns[ei] > 0u) s->enemy_atk_down_turns[ei] -= 1u;
    if (s->enemy_imprison_spd[ei] != 0u) {
        s->enemy_imprison_spd[ei] = 0u;
        enemy_update_speed(s, ei, p->enemy_speed);
    }
}

static NOINLINE void enemy_act_cl(const __global GpuTeamParams* p, GpuSimState* s, int ei) {
    double max_t_mult = p->enemy_max_toughness / 40.0 + 0.5;
    // 1. Settle Break DoTs at Turn Start BEFORE toughness recovery
    for (int c = 0; c < 4; c++) {
        int slot = ei * 4 + c;
        if (s->enemy_wind_turns[slot] > 0u) {
            double bv = BREAK_BASE_LV80 * 1.0 * (double)s->enemy_wind_stacks[slot];
            apply_break_dot_hit(p, s, c, ei, EL_WIND, bv);
            s->enemy_wind_turns[slot] -= 1u;
            if (s->enemy_wind_turns[slot] == 0u) s->enemy_wind_stacks[slot] = 0u;
        }
    }
    for (int c = 0; c < 4; c++) {
        int slot = ei * 4 + c;
        if (s->enemy_bleed_turns[slot] > 0u) {
            double bv = BREAK_BASE_LV80 * 2.0 * max_t_mult;
            apply_break_dot_hit(p, s, c, ei, EL_PHYSICAL, bv);
            s->enemy_bleed_turns[slot] -= 1u;
        }
    }
    for (int c = 0; c < 4; c++) {
        int slot = ei * 4 + c;
        if (s->enemy_burn_turns[slot] > 0u) {
            double bv = BREAK_BASE_LV80 * 1.0;
            apply_break_dot_hit(p, s, c, ei, EL_FIRE, bv);
            s->enemy_burn_turns[slot] -= 1u;
        }
    }
    for (int c = 0; c < 4; c++) {
        int slot = ei * 4 + c;
        if (s->enemy_shock_turns[slot] > 0u) {
            double bv = BREAK_BASE_LV80 * 2.0;
            apply_break_dot_hit(p, s, c, ei, EL_THUNDER, bv);
            s->enemy_shock_turns[slot] -= 1u;
        }
    }

    // 2. Ice Freeze: Freeze Additional DMG (NO toughness mult, broken 1.0), skip recovery & attack, 50% advance
    if (s->enemy_frozen_by[ei] >= 0) {
        int caster = s->enemy_frozen_by[ei];
        s->enemy_frozen_by[ei] = -1;
        apply_break_dot_hit(p, s, caster, ei, EL_ICE, BREAK_BASE_LV80 * 1.0);
        finish_enemy_turn_debuffs_cl(p, s, ei);
        s->enemy_pending_adv[ei] += 0.50;
        return;
    }

    // 3. Quantum Entanglement: BEFORE toughness recovery (broken 1.0)
    if (s->enemy_entangle_by[ei] >= 0) {
        int caster = s->enemy_entangle_by[ei];
        uint stacks = s->enemy_entangle_stacks[ei];
        s->enemy_entangle_by[ei] = -1;
        s->enemy_entangle_stacks[ei] = 0u;
        double bv = BREAK_BASE_LV80 * 0.6 * (double)stacks * max_t_mult;
        apply_break_dot_hit(p, s, caster, ei, EL_QUANTUM, bv);
    }

    // 4. Recover toughness
    if (s->enemy_broken[ei] != 0u && p->enemy_max_toughness > 0.0) {
        s->enemy_toughness[ei] = p->enemy_max_toughness;
        s->enemy_broken[ei] = 0u;
    }

    // 5. Monster 4032050 【黑潮朽弓】 Skill01 【恶潮飞矢】 AoE Physical + 50% erosion + 10*(1+ERR) hit energy
    if (p->enemy_preset == ENEMY_PRESET_4032050) {
        double atk_mult = (s->enemy_atk_down_turns[ei] > 0u) ? 0.75 : 1.0;
        double raw_dmg = p->enemy_base_atk * atk_mult * 2.5;
        double def_denom = 200.0 + 10.0 * (double)p->enemy_level;
        int n_tgts = (s->rb_servant_alive != 0u) ? 5 : 4;
        for (int u = 0; u < n_tgts; u++) {
            double ally_def = (u == T_SERVANT)
                ? compute_servant_stats(p, s).defense
                : compute_char_stats(p, s, u, 1).defense;
            double def_mult = def_denom / (ally_def + def_denom);
            double taken = raw_dmg * def_mult;
            double hp_before = s->ally_hp[u];
            double hp_after = hp_before - taken;
            if (hp_after < 1.0) hp_after = 1.0;
            double actual_lost = max_d(hp_before - hp_after, 0.0);
            s->ally_hp[u] = hp_after;

            double max_er = max_d(s->ally_max_hp[u] - hp_after, 0.0);
            s->ally_erosion[u] = min_d(s->ally_erosion[u] + actual_lost * 0.5, max_er);
            if (u < 4) {
                add_energy(p, s, u, 10.0, 0);
            }
        }
        refresh_dynamic_buffs(p, s);
    }

    // 6. Enemy turn end debuff ticks
    finish_enemy_turn_debuffs_cl(p, s, ei);
}

static NOINLINE int step_to_next_event(const __global GpuTeamParams* p, GpuSimState* s) {
    if (s->finished != 0) return 0;
    if (s->pending_actor >= 0) return 1;

    // 1. Run queued Extra Turns BEFORE enclosing normal turn's OnTurnEnd (48.93 -> 73.89 AV parity!)
    if (s->extra_len > 0) {
        int ex = (int)s->extra_queue[0];
        for (uint k = 1; k < s->extra_len; k++) s->extra_queue[k - 1] = s->extra_queue[k];
        s->extra_len -= 1;
        s->is_extra_turn = 1;
        s->turn_action_done = 0;
        s->active_turn_owner = ex;
        s->pending_actor = ex;
        reset_global_per_turn_flags(s);
        ensure_hunt_mark(s);
        return 1;
    }

    // 1b. Resume a normal turn suspended before acting by a pre-action Ult Extra Turn (e.g. Huohuo turn -> Ellen Q -> Astra Extra -> Huohuo A)
    if (s->suspended_normal_actor >= 0) {
        int res = s->suspended_normal_actor;
        s->suspended_normal_actor = -1;
        s->is_extra_turn = 0;
        s->turn_action_done = 0;
        s->active_turn_owner = res;
        s->pending_turn_end_owner = res;
        s->pending_actor = res;
        reset_global_per_turn_flags(s);
        ensure_hunt_mark(s);
        return 1;
    }

    // 2. Formal OnTurnEnd (05 28)
    finish_pending_turn_end(p, s);

    if (s->extra_len > 0) {
        int ex = (int)s->extra_queue[0];
        for (uint k = 1; k < s->extra_len; k++) s->extra_queue[k - 1] = s->extra_queue[k];
        s->extra_len -= 1;
        s->is_extra_turn = 1;
        s->turn_action_done = 0;
        s->active_turn_owner = ex;
        s->pending_actor = ex;
        reset_global_per_turn_flags(s);
        ensure_hunt_mark(s);
        return 1;
    }

    for (int guard = 0; guard < 100; guard++) {
        // Peek next active unit in exact Rust insertion order: Avatars (0..3) -> Enemies (0..N) -> Sharkboo/Servant/Countdown (4..6)!
        int best_u = -1;
        int best_e = -1;
        double best_av = 1e30;
        for (int u = 0; u < 4; u++) {
            if (s->unit_present[u] == 1 && s->unit_av[u] < best_av) {
                best_av = s->unit_av[u];
                best_u = u;
                best_e = -1;
            }
        }
        for (uint ei = 0; ei < p->enemy_count; ei++) {
            if (s->enemy_present[ei] == 1u && s->enemy_av[ei] < best_av) {
                best_av = s->enemy_av[ei];
                best_u = -1;
                best_e = (int)ei;
            }
        }
        for (int u = 4; u < 7; u++) {
            if (s->unit_present[u] == 1 && s->unit_av[u] < best_av) {
                best_av = s->unit_av[u];
                best_u = u;
                best_e = -1;
            }
        }
        if (best_u < 0 && best_e < 0) { s->finished = 1; return 0; }
        if (s->total_av + best_av > p->max_av + 1e-9) {
            s->total_av = p->max_av;
            s->finished = 1;
            s->pending_actor = -1;
            return 0;
        }
        double dt = best_av > 0.0 ? best_av : 0.0;
        for (int u = 0; u < 7; u++) {
            if (s->unit_present[u] == 1) {
                double nv = s->unit_av[u] - dt;
                s->unit_av[u] = nv > 0.0 ? nv : 0.0;
            }
        }
        for (uint ei = 0; ei < p->enemy_count; ei++) {
            if (s->enemy_present[ei] == 1u) {
                double nv = s->enemy_av[ei] - dt;
                s->enemy_av[ei] = nv > 0.0 ? nv : 0.0;
            }
        }
        s->total_av += dt;

        if (best_e >= 0) {
            reset_global_per_turn_flags(s);
            enemy_act_cl(p, s, best_e);
            enemy_finish_turn(s, best_e);
            return 1;
        } else if (best_u < 4) {
            s->is_extra_turn = 0;
            s->turn_action_done = 0;
            s->active_turn_owner = best_u;
            s->pending_turn_end_owner = best_u;
            s->pending_actor = best_u;
            on_avatar_turn_start(p, s, best_u);
            return 1;
        } else if (best_u == U_SHARKBOO) {
            reset_global_per_turn_flags(s);
            ensure_hunt_mark(s);
            ellen_sharkboo_act(p, s);
            queue_finish_turn(s, U_SHARKBOO);
            return 1;
        } else if (best_u == U_SERVANT) {
            s->active_turn_owner = T_SERVANT;
            reset_global_per_turn_flags(s);
            ensure_hunt_mark(s);
            tick_turn_start(s, T_SERVANT);
            if (p->lc_id[U_ROBINS] == 20022 && s->lc20022_stacks < 4) s->lc20022_stacks += 1;
            huohuo_trigger_dp(p, s, T_SERVANT);
            refresh_dynamic_buffs(p, s);
            robins_servant_act(p, s);
            tick_turn_end(s, T_SERVANT);
            s->active_turn_owner = -1;
            refresh_dynamic_buffs(p, s);
            queue_finish_turn(s, U_SERVANT);
            return 1;
        } else if (best_u == U_COUNTDOWN) {
            reset_global_per_turn_flags(s);
            robins_countdown_act(p, s);
            queue_finish_turn(s, U_COUNTDOWN);
            continue;
        }
    }
    s->finished = 1;
    return 0;
}

static NOINLINE int execute_player_action(const __global GpuTeamParams* p, GpuSimState* s, int is_skill) {
    if (s->pending_actor < 0 || s->pending_actor >= 4) return 0;
    int cid = s->pending_actor;
    int use_sk = (is_skill && s->sp > 0) ? 1 : 0;

    s->in_normal_turn_action = (s->is_extra_turn == 0) ? 1 : 0;
    if (cid == U_ELLEN) {
        if (use_sk) ellen_cast_skill(p, s);
        else if (s->ellen_charge >= 3) ellen_cast_eb(p, s, 0);
        else ellen_cast_basic(p, s, 0);
    } else if (cid == U_ASTRA) {
        if (use_sk) {
            spend_sp(s, 1);
            gear_on_before_skill(p, s, U_ASTRA, SK_SKILL);
            s->astra_sk2_turns = p->astra_sk2_dur;
            add_energy(p, s, U_ASTRA, 30.0, 0);
            refresh_dynamic_buffs(p, s);
            gear_on_after_skill(p, s, U_ASTRA, SK_SKILL);
        } else if (s->astra_sk2_turns > 0) {
            astra_cast_eb(p, s, 0);
        } else {
            astra_cast_basic(p, s);
        }
    } else if (cid == U_ROBINS) {
        if (use_sk) {
            spend_sp(s, 1);
            gear_on_before_skill(p, s, U_ROBINS, SK_SKILL);
            if (s->rb_servant_alive == 0) {
                s->rb_servant_alive = 1;
                s->rb_member_count = 1;
                LiveStats sv0 = compute_servant_stats(p, s);
                s->ally_max_hp[T_SERVANT] = sv0.hp;
                s->ally_hp[T_SERVANT] = sv0.hp;
                s->ally_erosion[T_SERVANT] = 0.0;
                s->ally_huanxin[T_SERVANT] = 0u;
                add_energy(p, s, U_ROBINS, 20.0, 0);
                if (p->lc_id[U_ROBINS] == 20021 && s->lc20021_used == 0) {
                    s->lc20021_used = 1;
                    gain_sp(s, 1);
                    add_energy(p, s, U_ROBINS, p->lc_p[U_ROBINS * 4 + 1], 0);
                }
            } else {
                double sv_heal = s->ally_max_hp[T_SERVANT] * p->rb_sk_heal_pct;
                apply_ally_heal_cl(s, T_SERVANT, sv_heal);
                on_heal_event(p, s, U_ROBINS, T_SERVANT);
                robins_add_hyper(p, s, U_ROBINS, 6.0, 1);
            }
            add_energy(p, s, U_ROBINS, 30.0, 0);
            gear_on_after_skill(p, s, U_ROBINS, SK_SKILL);
        } else {
            gear_on_before_skill(p, s, U_ROBINS, SK_NORMAL);
            begin_attack_tracking(p, s);
            on_ally_attack_start(p, s, U_ROBINS, SK_NORMAL, 1);
            int primary = primary_enemy_index(s, 1);
            LiveStats st = compute_char_stats(p, s, U_ROBINS, 1);
            apply_hit(p, s, U_ROBINS, primary, SK_NORMAL, 0, EL_WIND, &st, st.hp, p->rb_basic_mult, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
            gain_sp(s, 1);
            add_energy(p, s, U_ROBINS, 20.0, 0);
            on_ally_attack_finished(p, s, U_ROBINS, SK_NORMAL, 0, 0, 1);
            gear_on_after_skill(p, s, U_ROBINS, SK_NORMAL);
        }
    } else if (cid == U_HUOHUO) {
        if (use_sk) {
            spend_sp(s, 1);
            gear_on_before_skill(p, s, U_HUOHUO, SK_SKILL);
            int targets[3] = {U_ASTRA, U_ROBINS, U_HUOHUO};
            for (int k = 0; k < 3; k++) {
                int tgt = targets[k];
                double amt = (tgt == U_ROBINS)
                    ? huohuo_calc_heal_cl(p, s, tgt, p->hh_sk_main_pct, p->hh_sk_main_flat)
                    : huohuo_calc_heal_cl(p, s, tgt, p->hh_sk_adj_pct, p->hh_sk_adj_flat);
                apply_ally_heal_cl(s, tgt, amt);
                on_heal_event(p, s, U_HUOHUO, tgt);
                if (p->rank[U_HUOHUO] >= 6) {
                    s->hh_e6_turns[tgt] = 2;
                    s->hh_e6_skip[tgt] = (s->active_turn_owner == tgt) ? 1 : 0;
                }
            }
            s->hh_dp_turns = p->hh_dp_dur;
            add_energy(p, s, U_HUOHUO, 30.0, 0);
            gear_on_after_skill(p, s, U_HUOHUO, SK_SKILL);
        } else {
            gear_on_before_skill(p, s, U_HUOHUO, SK_NORMAL);
            begin_attack_tracking(p, s);
            on_ally_attack_start(p, s, U_HUOHUO, SK_NORMAL, 1);
            int primary = primary_enemy_index(s, 1);
            LiveStats st = compute_char_stats(p, s, U_HUOHUO, 1);
            apply_hit(p, s, U_HUOHUO, primary, SK_NORMAL, 0, EL_WIND, &st, st.hp, p->hh_basic_mult, 0.0, 0, 10.0, 0.0, 0.0, 0.0, 1);
            gain_sp(s, 1);
            add_energy(p, s, U_HUOHUO, 20.0, 0);
            on_ally_attack_finished(p, s, U_HUOHUO, SK_NORMAL, 0, 0, 1);
            gear_on_after_skill(p, s, U_HUOHUO, SK_NORMAL);
        }
    }
    s->in_normal_turn_action = 0;
    s->rb_cur_skill_unit = -1;
    s->pending_actor = -1;
    refresh_dynamic_buffs(p, s);

    if (s->is_extra_turn == 0) {
        queue_finish_turn(s, cid);
        s->pending_turn_end_owner = cid;
    }
    s->turn_action_done = 1;
    return 1;
}

static inline int can_cast_ult(const __global GpuTeamParams* p, const GpuSimState* s, int cid) {
    if (s->finished != 0 || cid < 0 || cid >= 4) return 0;
    return (s->energy[cid] + 1e-6 >= p->max_energy[cid]) ? 1 : 0;
}

static NOINLINE int execute_ultimate(const __global GpuTeamParams* p, GpuSimState* s, int cid, int tgt) {
    if (!can_cast_ult(p, s, cid)) return 0;
    ensure_hunt_mark(s);
    double ne = s->energy[cid] - p->max_energy[cid];
    s->energy[cid] = ne > 0.0 ? ne : 0.0;
    huohuo_trigger_dp(p, s, cid);
    if (cid == U_ELLEN) ellen_cast_ult(p, s);
    else if (cid == U_ASTRA) astra_cast_ult(p, s);
    else if (cid == U_ROBINS) robins_cast_ult(p, s, tgt);
    else if (cid == U_HUOHUO) huohuo_cast_ult(p, s);
    s->rb_cur_skill_unit = -1;
    if (s->is_extra_turn == 0 && s->extra_len > 0 && s->pending_actor >= 0) {
        s->suspended_normal_actor = s->pending_actor;
        s->pending_actor = -1;
    }
    refresh_dynamic_buffs(p, s);
    return 1;
}

static NOINLINE int apply_gpu_op(const __global GpuTeamParams* p, GpuSimState* s, uchar op) {
    if (op == OP_STEP) {
        s->ult_chain_depth = 0;
        step_to_next_event(p, s);
        return 1;
    } else if (op == OP_BASIC) {
        s->ult_chain_depth = 0;
        return execute_player_action(p, s, 0);
    } else if (op == OP_SKILL) {
        s->ult_chain_depth = 0;
        return execute_player_action(p, s, 1);
    } else if (op == OP_ULT_ELLEN) {
        s->ult_chain_depth += 1;
        return execute_ultimate(p, s, U_ELLEN, -1);
    } else if (op == OP_ULT_ASTRA) {
        s->ult_chain_depth += 1;
        return execute_ultimate(p, s, U_ASTRA, -1);
    } else if (op == OP_ULT_ROBINS_ELLEN) {
        s->ult_chain_depth += 1;
        return execute_ultimate(p, s, U_ROBINS, U_ELLEN);
    } else if (op == OP_ULT_ROBINS_ASTRA) {
        s->ult_chain_depth += 1;
        return execute_ultimate(p, s, U_ROBINS, U_ASTRA);
    } else if (op == OP_ULT_HUOHUO) {
        s->ult_chain_depth += 1;
        return execute_ultimate(p, s, U_HUOHUO, -1);
    }
    return 0;
}

// ── Heuristic State Value & 64-bit Dedup Hash (matches src/optimizer.rs!) ──

static double heuristic_value(const __global GpuTeamParams* p, const GpuSimState* s) {
    double rem = max_d(p->max_av - s->total_av, 0.0);
    double frac = rem / max_d(p->max_av, 1.0);
    double val = s->total_damage;
    if (s->finished != 0 || rem <= 1e-6) return val;

    double e_scale = 0.25 + 0.75 * frac;
    val += (s->energy[U_ELLEN] / p->max_energy[U_ELLEN]) * 2.8e6 * e_scale;
    val += (s->energy[U_ASTRA] / p->max_energy[U_ASTRA]) * 3.0e6 * e_scale;
    val += (s->energy[U_ROBINS] / p->max_energy[U_ROBINS]) * 2.6e6 * e_scale;
    val += (s->energy[U_HUOHUO] / p->max_energy[U_HUOHUO]) * 2.0e6 * e_scale;

    if (s->rb_servant_alive != 0 && s->rb_in_fever != 0) {
        double ratio = p->rb_e1_base + s->hyper_value * p->rb_e1_hyper;
        double sv_av = (s->unit_present[U_SERVANT] == 1) ? s->unit_av[U_SERVANT] : 999.0;
        if (sv_av <= rem + 1e-6) val += s->e1_recorded_damage * ratio * 0.92;
    }

    val += (double)s->ellen_charge * 1.4e5 * frac;
    val += (double)s->ellen_e6_stacks * 2.5e6 * e_scale;
    val += (double)s->extra_len * 2.2e6 * e_scale;
    if (s->rb_in_fever != 0) val += 1.2e6 * frac + s->hyper_value * 1.4e4 * frac;
    if (s->astra_ult_turns > 0) val += 1.4e6 * frac;
    if (s->astra_sk2_turns > 0) val += 6.0e5 * frac;
    if (s->hh_dp_turns > 0) val += 4.0e5 * frac;
    if (s->unit_present[U_ELLEN] == 1) {
        double eb = AV_PER_ACTION / max_d(s->unit_spd[U_ELLEN], 1.0);
        val += clamp_d(1.0 - s->unit_av[U_ELLEN] / eb, 0.0, 1.0) * 1.2e6 * e_scale;
    }
    if (s->unit_present[U_ASTRA] == 1) {
        double ab = AV_PER_ACTION / max_d(s->unit_spd[U_ASTRA], 1.0);
        val += clamp_d(1.0 - s->unit_av[U_ASTRA] / ab, 0.0, 1.0) * 6.0e5 * e_scale;
    }
    val += (double)s->sp * 1.0e5 * frac;
    return val;
}

static inline ulong mix64(ulong h, ulong k) {
    h ^= k + 0x9e3779b97f4a7c15UL + (h << 6) + (h >> 2);
    return h;
}

static ulong compute_dedup_hash(const GpuSimState* s) {
    // Exclude total_damage so paths reaching the SAME future-relevant battle state
    // strictly Pareto-prune lower-damage duplicates instead of flooding the beam!
    ulong h = 0x123456789ABCDEF0UL;
    h = mix64(h, (ulong)(long)floor(s->total_av * 2.0 + 0.5));
    h = mix64(
        h,
        (ulong)(s->sp + 16)
            | ((ulong)s->ellen_charge << 8)
            | ((ulong)s->ellen_e6_stacks << 12)
            | ((ulong)s->ellen_a4_pulls << 16)
            | ((ulong)s->ellen_e2_cdmg << 20)
            | ((ulong)(s->astra_note_stacks / 2u) << 24)
    );
    h = mix64(
        h,
        ((ulong)(s->pending_actor + 2))
            | ((ulong)(s->active_turn_owner + 2) << 4)
            | ((ulong)(s->pending_turn_end_owner + 2) << 8)
            | ((ulong)s->turn_action_done << 12)
            | ((ulong)s->is_extra_turn << 13)
            | ((ulong)s->extra_len << 14)
            | ((ulong)s->in_normal_turn_action << 18)
            | ((ulong)(s->suspended_normal_actor + 2) << 20)
    );
    for (int i = 0; i < 4; i++) {
        h = mix64(h, (ulong)(uint)(s->energy[i] / 6.0));
        h = mix64(h, (ulong)(uint)(s->unit_av[i] * 1.5));
    }
    h = mix64(
        h,
        ((ulong)s->astra_sk2_turns)
            | ((ulong)s->astra_ult_turns << 4)
            | ((ulong)s->hh_dp_turns << 8)
            | ((ulong)s->rb_in_fever << 12)
            | ((ulong)s->rb_servant_alive << 13)
            | ((ulong)(uint)(s->hyper_value / 4.0) << 14)
            | ((ulong)s->lc23067_echo_turns << 24)
            | ((ulong)s->lc23063_new_voice_turns << 28)
            | ((ulong)s->lc24000_stacks << 32)
            | ((ulong)s->lc24000_dmg_turns << 36)
            | ((ulong)s->lc24000_dmg_skip << 40)
    );
    h = mix64(h, (ulong)(uint)(s->e1_recorded_damage / 1500000.0));
    ulong hx_er_bits = 0UL;
    for (int u = 0; u < 5; u++) {
        if (s->ally_huanxin[u] != 0u) hx_er_bits |= (1UL << u);
        if (s->ally_erosion[u] > 1e-9) hx_er_bits |= (1UL << (5 + u));
    }
    ulong en_bits = ((ulong)(s->enemy_broken[0] != 0u ? 1u : 0u))
        | ((ulong)(s->enemy_frozen_by[0] >= 0 ? 1u : 0u) << 1)
        | ((ulong)(s->enemy_entangle_stacks[0] & 7u) << 2)
        | ((ulong)(uint)(s->enemy_av[0] * 1.5) << 8)
        | (hx_er_bits << 24);
    h = mix64(h, en_bits);
    return h;
}

// ── Legal Branch Filter for Beam Search ──

static int is_op_sensible(const __global GpuTeamParams* p, const GpuSimState* s, uchar op) {
    if (s->finished != 0) return 0;
    double rem = p->max_av - s->total_av;

    if (op == OP_STEP) {
        return (s->pending_actor < 0) ? 1 : 0;
    }
    if (op == OP_BASIC || op == OP_SKILL) {
        if (s->pending_actor < 0) return 0;
        int actor = s->pending_actor;
        if (op == OP_SKILL && s->sp <= 0) return 0;
        if (actor == U_ELLEN) {
            if (s->ellen_charge >= 3) {
                if (op == OP_BASIC) return 1;
                return (s->sp >= 2 && s->energy[U_ELLEN] + 45.0 >= p->max_energy[U_ELLEN] && s->energy[U_ELLEN] + 22.0 < p->max_energy[U_ELLEN]) ? 1 : 0;
            }
            return 1;
        }
        if (actor == U_ASTRA) {
            if (s->astra_sk2_turns == 0 && s->sp > 0) return (op == OP_SKILL) ? 1 : 0;
            if (op == OP_BASIC) return 1;
            // Allow Astra Skill both for refreshing sk2 AND as +30E energy battery when SP allows!
            return ((s->astra_sk2_turns <= 1 && s->sp >= 1) || s->sp >= 2) ? 1 : 0;
        }
        if (actor == U_ROBINS) {
            if (s->rb_servant_alive == 0 && s->sp > 0) return (op == OP_SKILL) ? 1 : 0;
            return 1;
        }
        if (actor == U_HUOHUO) {
            if (s->hh_dp_turns == 0 && s->sp > 0) return (op == OP_SKILL) ? 1 : 0;
            return 1;
        }
        return 1;
    }

    // Ultimate branches
    if (s->ult_chain_depth >= 4) return 0;
    int cid = -1;
    if (op == OP_ULT_ELLEN) cid = U_ELLEN;
    else if (op == OP_ULT_ASTRA) cid = U_ASTRA;
    else if (op == OP_ULT_ROBINS_ELLEN || op == OP_ULT_ROBINS_ASTRA) cid = U_ROBINS;
    else if (op == OP_ULT_HUOHUO) cid = U_HUOHUO;
    if (!can_cast_ult(p, s, cid)) return 0;

    // Skip clearly wasteful self-advance Ult BEFORE acting on caster's own active normal turn
    // (allow during Extra Turns even when suspended_normal_actor == cid so Beam can deploy Ult Field / avoid energy overcap!)
    int has_adv = (p->lc_id[cid] == 21018 || p->lc_id[cid] == 23067 || (p->relic_mask[cid] & (1u << 1)) != 0) ? 1 : 0;
    if (rem > 15.0 && has_adv && s->active_turn_owner == cid && s->is_extra_turn == 0 && s->turn_action_done == 0) {
        return 0;
    }
    if (op == OP_ULT_ROBINS_ELLEN) {
        int el_unacted = ((s->active_turn_owner == U_ELLEN && s->is_extra_turn == 0 && s->turn_action_done == 0)
            || s->suspended_normal_actor == U_ELLEN) ? 1 : 0;
        if (rem > 15.0 && el_unacted) return 0;
        return 1;
    }
    if (op == OP_ULT_ROBINS_ASTRA) {
        int as_unacted = ((s->active_turn_owner == U_ASTRA && s->is_extra_turn == 0 && s->turn_action_done == 0)
            || s->suspended_normal_actor == U_ASTRA) ? 1 : 0;
        if (rem > 15.0 && as_unacted) return 0;
        return 1;
    }
    return 1;
}

// ── GPU Kernels ──

__kernel void check_struct_sizes(__global uint* out_sizes) {
    if (get_global_id(0) == 0) {
        out_sizes[0] = (uint)sizeof(GpuTeamParams);
        out_sizes[1] = (uint)sizeof(GpuSimState);
        out_sizes[2] = (uint)sizeof(GpuEvalMeta);
        out_sizes[3] = 4060u;
    }
}

__kernel void replay_op_batch(
    __global const GpuTeamParams* params,
    __global const GpuSimState* init_state,
    __global const uchar* flat_ops,
    __global const uint* offsets,
    __global const uint* lengths,
    __global GpuSimState* out_states,
    const uint count
) {
    uint gid = get_global_id(0);
    if (gid >= count) return;
    GpuSimState s = init_state[0];
    uint off = offsets[gid];
    uint len = lengths[gid];
    for (uint i = 0; i < len && s.finished == 0; i++) {
        apply_gpu_op(params, &s, flat_ops[off + i]);
    }
    finish_pending_turn_end(params, &s);
    out_states[gid] = s;
}

__kernel void expand_beam_batch(
    __global const GpuTeamParams* params,
    __global const GpuSimState* parents,
    __global GpuSimState* children,
    __global GpuEvalMeta* metas,
    const uint num_parents
) {
    uint gid = get_global_id(0);
    uint total = num_parents * NUM_OPS;
    if (gid >= total) return;

    uint p_idx = gid / NUM_OPS;
    uchar op = (uchar)(gid % NUM_OPS);

    GpuSimState s = parents[p_idx];
    GpuEvalMeta m;
    m.valid = 0;
    m.finished = 0;
    m.score = -1e30;
    m.total_damage = 0.0;
    m.total_av = s.total_av;
    m.dedup_hash = 0;

    if (is_op_sensible(params, &s, op)) {
        if (apply_gpu_op(params, &s, op)) {
            if (s.finished != 0) {
                finish_pending_turn_end(params, &s);
            }
            m.valid = 1;
            m.finished = s.finished;
            m.total_damage = s.total_damage;
            m.total_av = s.total_av;
            m.score = heuristic_value(params, &s);
            m.dedup_hash = compute_dedup_hash(&s);
            children[gid] = s;
        }
    }
    metas[gid] = m;
}

__kernel void gather_states(
    __global const GpuSimState* src,
    __global const uint* indices,
    __global GpuSimState* dst,
    const uint count
) {
    uint gid = get_global_id(0);
    if (gid >= count) return;
    dst[gid] = src[indices[gid]];
}

// Massively parallel Large Neighborhood Search / perturbed rollout around a seed rotation
__kernel void rollout_perturb_batch(
    __global const GpuTeamParams* params,
    __global const GpuSimState* init_state,
    __global const uchar* seed_ops,
    const uint seed_len,
    const ulong base_seed,
    __global double* out_dmg,
    __global uchar* out_ops,
    __global uint* out_lens,
    const uint count
) {
    uint gid = get_global_id(0);
    if (gid >= count) return;

    GpuSimState s = init_state[0];
    ulong r = base_seed ^ ((ulong)(gid + 1) * 0x9E3779B97F4A7C15UL);
    r ^= r >> 12; r ^= r << 25; r ^= r >> 27;
    uint mode = gid & 3u; // 0,1 = local 1..6-op window mutation + rejoin seed; 2,3 = suffix re-rollout
    uint split_step = (gid == 0) ? 9999u : (uint)((r >> 16) % (ulong)(seed_len > 2 ? seed_len : 2));
    uint window_len = (mode < 2u) ? (1u + (uint)((r >> 8) % 6u)) : 9999u;
    uint out_off = gid * 256u;
    uint out_len = 0;

    uint si = 0;
    for (uint guard = 0; guard < 250 && s.finished == 0 && out_len < 256u; guard++) {
        uchar chosen = OP_STEP;
        int picked = 0;

        int in_window = (out_len >= split_step && out_len < split_step + window_len) ? 1 : 0;
        if (!in_window && si < seed_len) {
            uchar cand = seed_ops[si++];
            if (is_op_sensible(params, &s, cand)) {
                chosen = cand;
                picked = 1;
            }
        } else if (in_window && si < seed_len) {
            si++;
        }
        if (!picked) {
            uchar legal[NUM_OPS];
            uint lcnt = 0;
            for (uchar op = 0; op < NUM_OPS; op++) {
                if (is_op_sensible(params, &s, op)) {
                    legal[lcnt++] = op;
                }
            }
            if (lcnt == 0) break;
            r ^= r >> 12; r ^= r << 25; r ^= r >> 27;
            ulong rv = r * 0x2545F4914F6CDD1DUL;
            // In late battle (rem <= 25 AV), strongly bias toward firing ready Ults
            if (params->max_av - s.total_av <= 25.0 && (rv & 3u) != 0u) {
                for (uint k = 0; k < lcnt; k++) {
                    if (legal[k] >= OP_ULT_ELLEN) {
                        chosen = legal[k];
                        picked = 1;
                        break;
                    }
                }
            }
            if (!picked) {
                chosen = legal[(uint)(rv % (ulong)lcnt)];
            }
        }
        if (!apply_gpu_op(params, &s, chosen)) {
            if (!apply_gpu_op(params, &s, OP_STEP)) break;
            chosen = OP_STEP;
        }
        out_ops[out_off + out_len] = chosen;
        out_len += 1;
    }
    finish_pending_turn_end(params, &s);
    out_dmg[gid] = s.total_damage;
    out_lens[gid] = out_len;
}

// ============================================================================
// FiLM-ResMLP Policy + Value Neural Network OpenCL Kernels (HSRNN002)
// Exact parity with src/nn.rs & nn/model.py!
// ============================================================================

#define NN_STATE_DIM 176
#define NN_STATE_F4 44
#define NN_LEGAL_MASK_OFF 168
#define NN_H 256
#define NN_HH 128
#define NN_BLOCKS 4
#define NN_LN_EPS 1e-5f

#define S_OFF_FC1_W 0
#define S_OFF_FC1_B 45056
#define S_OFF_LN1_G 45312
#define S_OFF_LN1_B 45568
#define S_OFF_BLOCKS 45824

#define BLK_FC1_W 0
#define BLK_FC1_B 65536
#define BLK_LN1_G 65792
#define BLK_LN1_B 66048
#define BLK_FC2_W 66304
#define BLK_FC2_B 131840
#define BLK_STRIDE 132096

#define S_OFF_VAL_FC1_W 574208
#define S_OFF_VAL_FC1_B 606976
#define S_OFF_VAL_FC2_W 607104
#define S_OFF_POL_FC1_W 607232
#define S_OFF_POL_FC1_B 640000
#define S_OFF_POL_FC2_W 640128
#define S_OFF_POL_FC2_B 641152
#define S_OFF_VAL_FC2_B 641160

static inline float nn_silu(float x) {
    return x / (1.0f + exp(-x));
}

static inline int is_op_legal_nn(const __global GpuTeamParams* p, const GpuSimState* s, uchar op) {
    if (s->finished != 0) return 0;
    if (op == OP_STEP) return (s->pending_actor < 0) ? 1 : 0;
    if (op == OP_BASIC) return (s->pending_actor >= 0) ? 1 : 0;
    if (op == OP_SKILL) return (s->pending_actor >= 0 && s->sp > 0) ? 1 : 0;
    if (s->ult_chain_depth >= 4u) return 0;
    int cid = -1;
    if (op == OP_ULT_ELLEN) cid = U_ELLEN;
    else if (op == OP_ULT_ASTRA) cid = U_ASTRA;
    else if (op == OP_ULT_ROBINS_ELLEN || op == OP_ULT_ROBINS_ASTRA) cid = U_ROBINS;
    else if (op == OP_ULT_HUOHUO) cid = U_HUOHUO;
    return can_cast_ult(p, s, cid);
}

static void extract_state_features_cl(
    const __global GpuTeamParams* p,
    const GpuSimState* s,
    double auto_scale,
    float* f,
    uchar* mask
) {
    for (int i = 0; i < NN_STATE_DIM; i++) f[i] = 0.0f;
    for (uchar op = 0; op < NUM_OPS; op++) {
        mask[op] = (uchar)is_op_legal_nn(p, s, op);
    }

    double inv_scale = 1.0 / max_d(auto_scale, 1.0);
    double inv_max_av = 1.0 / max_d(p->max_av, 1.0);

    f[0] = (float)(s->total_av * inv_max_av);
    f[1] = (float)(max_d(p->max_av - s->total_av, 0.0) * inv_max_av);
    f[2] = (float)(s->total_damage * inv_scale);
    for (int i = 0; i < 4; i++) {
        f[3 + i] = (float)(s->char_damage[i] * inv_scale);
    }
    for (int i = 0; i < 7; i++) {
        double av_cl = clamp_d(s->unit_av[i], 0.0, 200.0);
        f[7 + i] = (float)(av_cl / 100.0);
        f[14 + i] = (float)(s->unit_spd[i] / 400.0);
        f[21 + i] = (s->unit_present[i] == 1u) ? 1.0f : ((s->unit_present[i] == 2u) ? 0.5f : 0.0f);
    }
    for (int i = 0; i < 4; i++) {
        double me = max_d(p->max_energy[i], 1.0);
        f[28 + i] = (float)(s->energy[i] / me);
        f[32 + i] = (s->energy[i] + 1e-6 >= p->max_energy[i]) ? 1.0f : 0.0f;
        f[36 + i] = (float)(s->pending_self_adv[i]);
    }
    f[40] = (float)s->sp / 5.0f;
    f[41] = (s->sp > 0) ? 1.0f : 0.0f;
    f[42] = (float)(s->enemy_toughness[0] / max_d(p->enemy_max_toughness, 1.0));
    f[43] = (s->enemy_broken[0] != 0u) ? 1.0f : 0.0f;
    uint broken_cnt = s->enemy_broken[0] + s->enemy_broken[1] + s->enemy_broken[2] + s->enemy_broken[3] + s->enemy_broken[4];
    f[44] = (float)broken_cnt / (float)(p->enemy_count > 0u ? p->enemy_count : 1u);

    if (s->pending_actor >= 0 && s->pending_actor < 4) {
        f[45 + s->pending_actor] = 1.0f;
    } else {
        f[49] = 1.0f;
    }
    if (s->active_turn_owner >= 0 && s->active_turn_owner < 5) {
        f[50 + s->active_turn_owner] = 1.0f;
    }
    if (s->pending_turn_end_owner >= 0 && s->pending_turn_end_owner < 4) {
        f[55 + s->pending_turn_end_owner] = 1.0f;
    }
    f[59] = (s->turn_action_done != 0u) ? 1.0f : 0.0f;
    f[60] = (s->is_extra_turn != 0u) ? 1.0f : 0.0f;
    f[61] = (s->in_normal_turn_action != 0u) ? 1.0f : 0.0f;
    f[62] = (float)s->extra_len / 4.0f;
    f[63] = (float)s->ult_chain_depth / 4.0f;

    f[64] = (float)s->ellen_charge / 6.0f;
    f[65] = (s->ellen_charge >= 3u) ? 1.0f : 0.0f;
    f[66] = (float)s->ellen_a4_pulls / 2.0f;
    f[67] = (float)s->ellen_e6_stacks / 2.0f;
    f[68] = (s->ellen_e2_cdmg != 0u) ? 1.0f : 0.0f;

    f[69] = (float)s->astra_sk2_turns / 3.0f;
    f[70] = (float)s->astra_ult_turns / 4.0f;
    f[71] = (float)s->astra_note_turns / 3.0f;
    f[72] = (float)s->astra_note_stacks / 10.0f;
    f[73] = (float)(s->astra_ult_count < 8u ? s->astra_ult_count : 8u) / 8.0f;

    f[74] = (s->rb_servant_alive != 0u) ? 1.0f : 0.0f;
    f[75] = (s->rb_in_fever != 0u) ? 1.0f : 0.0f;
    f[76] = (s->rb_entered_fever_once != 0u) ? 1.0f : 0.0f;
    f[77] = (float)(s->hyper_value / max_d(p->rb_max_hyper, 1.0));
    f[78] = (float)(s->e1_recorded_damage * inv_scale);
    f[79] = (s->rb_guest_target == 0) ? 1.0f : 0.0f;
    f[80] = (s->rb_guest_target == 1) ? 1.0f : 0.0f;
    f[81] = (float)s->rb_guest_turns / 2.0f;
    f[82] = (float)s->rb_rhythm_stacks / 3.0f;
    f[83] = (s->rb_a4_used_this_turn != 0u) ? 1.0f : 0.0f;

    f[84] = (float)s->hh_dp_turns / 2.0f;
    for (int i = 0; i < 4; i++) {
        f[85 + i] = (float)s->hh_ult_turns[i] / 2.0f;
    }
    f[89] = (float)s->hh_e6_turns[0] / 2.0f;
    f[90] = (float)s->chord_turns[0] / 2.0f;
    f[91] = (float)(s->chord_atk[0] / 3000.0);
    f[92] = (float)s->chord_cdmg[0];
    f[93] = (float)s->lc23066_wave_turns / 3.0f;
    f[94] = (float)s->lc23066_hunt_turns / 3.0f;
    f[95] = (float)s->lc23067_echo_turns / 3.0f;
    f[96] = (float)s->lc23063_new_voice_turns / 2.0f;
    f[97] = (float)s->lc24000_stacks / 4.0f;
    f[98] = (float)s->lc24005_dmg_turns[0] / 3.0f;
    f[99] = (float)s->r134_atk_turns[0] / 2.0f;
    f[100] = (float)s->r125_rain_turns / 2.0f;
    f[101] = (s->r127_active != 0u) ? 1.0f : 0.0f;
    f[102] = (float)s->r114_spd_turns[0] / 2.0f;
    f[103] = (float)s->r121_cd_stacks[0] / 2.0f;

    // ── HSRNN002 Dynamic Enemy, Survival, Erosion/Huanxin, LC24000 & Preemption State (104..149) ──
    int ec = (int)(p->enemy_count > 0u ? p->enemy_count : 1u);
    if (ec > 5) ec = 5;
    double max_t = max_d(p->enemy_max_toughness, 1.0);
    f[104] = (s->enemy_present[0] != 0u) ? (float)(clamp_d(s->enemy_av[0], 0.0, 200.0) / 100.0) : 2.0f;
    f[105] = (float)(s->enemy_spd[0] / 300.0);
    f[106] = (s->enemy_present[0] != 0u) ? 1.0f : 0.0f;
    double min_en_av = 200.0;
    double sum_tough_ratio = 0.0;
    uint alive_en = 0u;
    uint ctrl_en = 0u;
    for (int e = 0; e < ec; e++) {
        if (s->enemy_present[e] != 0u) {
            alive_en += 1u;
            if (s->enemy_av[e] < min_en_av) min_en_av = s->enemy_av[e];
        }
        sum_tough_ratio += clamp_d(s->enemy_toughness[e] / max_t, 0.0, 1.0);
        if (s->enemy_frozen_by[e] >= 0 || s->enemy_entangle_by[e] >= 0) ctrl_en += 1u;
    }
    f[107] = (float)(clamp_d(min_en_av, 0.0, 200.0) / 100.0);
    f[108] = (float)(sum_tough_ratio / (double)ec);
    f[109] = (float)alive_en / (float)ec;
    f[110] = (s->enemy_frozen_by[0] >= 0) ? 1.0f : 0.0f;
    f[111] = (s->enemy_entangle_by[0] >= 0) ? 1.0f : 0.0f;
    uint ent_st = s->enemy_entangle_stacks[0] < 5u ? s->enemy_entangle_stacks[0] : 5u;
    uint atk_dn = s->enemy_atk_down_turns[0] < 2u ? s->enemy_atk_down_turns[0] : 2u;
    f[112] = (float)ent_st / 5.0f;
    f[113] = (float)atk_dn / 2.0f;
    int wind0 = 0;
    int other_dot0 = 0;
    for (int c = 0; c < 4; c++) {
        if (s->enemy_wind_turns[c] > 0u) wind0 = 1;
        if (s->enemy_bleed_turns[c] > 0u || s->enemy_burn_turns[c] > 0u || s->enemy_shock_turns[c] > 0u) other_dot0 = 1;
    }
    f[114] = wind0 ? 1.0f : 0.0f;
    f[115] = other_dot0 ? 1.0f : 0.0f;
    f[116] = (s->enemy_imprison_spd[0] != 0u) ? 1.0f : 0.0f;
    f[117] = (float)ctrl_en / (float)ec;

    int any_erosion = 0;
    double min_hp_ratio = 1.0;
    for (int u = 0; u < 5; u++) {
        double mhp = s->ally_max_hp[u];
        double hp_r = (mhp > 1.0) ? clamp_d(s->ally_hp[u] / mhp, 0.0, 1.0) : 1.0;
        double er_r = (mhp > 1.0) ? clamp_d(s->ally_erosion[u] / mhp, 0.0, 1.0) : 0.0;
        f[118 + u] = (float)hp_r;
        f[123 + u] = (float)er_r;
        f[128 + u] = (s->ally_huanxin[u] != 0u) ? 1.0f : 0.0f;
        if (s->ally_erosion[u] > 1e-6) any_erosion = 1;
        if ((u < 4 || s->rb_servant_alive != 0u) && mhp > 1.0 && hp_r < min_hp_ratio) {
            min_hp_ratio = hp_r;
        }
    }
    f[133] = any_erosion ? 1.0f : 0.0f;
    f[134] = (float)min_hp_ratio;
    f[135] = (min_hp_ratio < 0.5) ? 1.0f : 0.0f;
    uint lc24_t = s->lc24000_dmg_turns < 2u ? s->lc24000_dmg_turns : 2u;
    f[136] = (float)lc24_t / 2.0f;
    f[137] = (s->lc24000_dmg_skip != 0u) ? 1.0f : 0.0f;

    if (s->suspended_normal_actor >= 0 && s->suspended_normal_actor < 4) {
        f[138 + s->suspended_normal_actor] = 1.0f;
    } else {
        f[142] = 1.0f;
    }
    if (s->extra_len > 0u && s->extra_queue[0] < 4u) {
        f[143 + s->extra_queue[0]] = 1.0f;
    } else {
        f[147] = 1.0f;
    }
    f[148] = (s->cur_attack_huanxin_used != 0u) ? 1.0f : 0.0f;
    // f[149..168]: 19 zero-padded reserved slots for future boss dynamics

    for (int op = 0; op < NUM_OPS; op++) {
        f[NN_LEGAL_MASK_OFF + op] = (mask[op] != 0u) ? 1.0f : 0.0f;
    }
}

// Fast 4-row unrolled float4 FiLM-ResMLP forward pass (lockstep L2 broadcast on RTX 4060!)
static void nn_forward_cl(
    const __global float* nn_w,
    const __global float* film,
    const float* state_f,
    const uchar* legal_mask,
    float* out_val,
    float* out_probs
) {
    float4 x4[64];
    float4 h4[64];

    // Pack 176 input features into 44 float4s in h4
    for (int k = 0; k < NN_STATE_F4; k++) {
        h4[k] = (float4)(state_f[k * 4 + 0], state_f[k * 4 + 1], state_f[k * 4 + 2], state_f[k * 4 + 3]);
    }

    // StateEncoder fc1: 176 -> 256 + bias + film_bias0
    const __global float4* w_sfc1 = (const __global float4*)(nn_w + S_OFF_FC1_W);
    const __global float* b_sfc1 = nn_w + S_OFF_FC1_B;
    for (int o = 0; o < 256; o += 4) {
        float4 a0 = (float4)(0.0f);
        float4 a1 = (float4)(0.0f);
        float4 a2 = (float4)(0.0f);
        float4 a3 = (float4)(0.0f);
        const __global float4* r0 = w_sfc1 + (o + 0) * NN_STATE_F4;
        const __global float4* r1 = w_sfc1 + (o + 1) * NN_STATE_F4;
        const __global float4* r2 = w_sfc1 + (o + 2) * NN_STATE_F4;
        const __global float4* r3 = w_sfc1 + (o + 3) * NN_STATE_F4;
        for (int k = 0; k < NN_STATE_F4; k++) {
            float4 xv = h4[k];
            a0 = fma(r0[k], xv, a0);
            a1 = fma(r1[k], xv, a1);
            a2 = fma(r2[k], xv, a2);
            a3 = fma(r3[k], xv, a3);
        }
        float v0 = (a0.x + a0.y) + (a0.z + a0.w) + b_sfc1[o + 0] + film[o + 0];
        float v1 = (a1.x + a1.y) + (a1.z + a1.w) + b_sfc1[o + 1] + film[o + 1];
        float v2 = (a2.x + a2.y) + (a2.z + a2.w) + b_sfc1[o + 2] + film[o + 2];
        float v3 = (a3.x + a3.y) + (a3.z + a3.w) + b_sfc1[o + 3] + film[o + 3];
        x4[o >> 2] = (float4)(v0, v1, v2, v3);
    }

    // LayerNorm + SiLU on x4[64]
    {
        float sum = 0.0f;
        for (int k = 0; k < 64; k++) {
            float4 v = x4[k];
            sum += (v.x + v.y) + (v.z + v.w);
        }
        float mean = sum * (1.0f / 256.0f);
        float var = 0.0f;
        for (int k = 0; k < 64; k++) {
            float4 d = x4[k] - mean;
            var += dot(d, d);
        }
        float inv_std = rsqrt(var * (1.0f / 256.0f) + NN_LN_EPS);
        const __global float4* ln_g = (const __global float4*)(nn_w + S_OFF_LN1_G);
        const __global float4* ln_b = (const __global float4*)(nn_w + S_OFF_LN1_B);
        for (int k = 0; k < 64; k++) {
            float4 v = (x4[k] - mean) * inv_std * ln_g[k] + ln_b[k];
            x4[k] = (float4)(nn_silu(v.x), nn_silu(v.y), nn_silu(v.z), nn_silu(v.w));
        }
    }

    // 3 FiLM-ResBlocks (256 -> 256 -> 256)
    for (int blk = 0; blk < NN_BLOCKS; blk++) {
        int base = S_OFF_BLOCKS + blk * BLK_STRIDE;
        const __global float4* w1 = (const __global float4*)(nn_w + base + BLK_FC1_W);
        const __global float* b1 = nn_w + base + BLK_FC1_B;
        for (int o = 0; o < 256; o += 4) {
            float4 a0 = (float4)(0.0f);
            float4 a1 = (float4)(0.0f);
            float4 a2 = (float4)(0.0f);
            float4 a3 = (float4)(0.0f);
            const __global float4* r0 = w1 + (o + 0) * 64;
            const __global float4* r1 = w1 + (o + 1) * 64;
            const __global float4* r2 = w1 + (o + 2) * 64;
            const __global float4* r3 = w1 + (o + 3) * 64;
            for (int k = 0; k < 64; k++) {
                float4 xv = x4[k];
                a0 = fma(r0[k], xv, a0);
                a1 = fma(r1[k], xv, a1);
                a2 = fma(r2[k], xv, a2);
                a3 = fma(r3[k], xv, a3);
            }
            float v0 = (a0.x + a0.y) + (a0.z + a0.w) + b1[o + 0];
            float v1 = (a1.x + a1.y) + (a1.z + a1.w) + b1[o + 1];
            float v2 = (a2.x + a2.y) + (a2.z + a2.w) + b1[o + 2];
            float v3 = (a3.x + a3.y) + (a3.z + a3.w) + b1[o + 3];
            h4[o >> 2] = (float4)(v0, v1, v2, v3);
        }

        // LayerNorm + FiLM + SiLU on h4[64]
        float sum = 0.0f;
        for (int k = 0; k < 64; k++) {
            float4 v = h4[k];
            sum += (v.x + v.y) + (v.z + v.w);
        }
        float mean = sum * (1.0f / 256.0f);
        float var = 0.0f;
        for (int k = 0; k < 64; k++) {
            float4 d = h4[k] - mean;
            var += dot(d, d);
        }
        float inv_std = rsqrt(var * (1.0f / 256.0f) + NN_LN_EPS);
        const __global float4* ln_g = (const __global float4*)(nn_w + base + BLK_LN1_G);
        const __global float4* ln_b = (const __global float4*)(nn_w + base + BLK_LN1_B);
        const __global float4* fg = (const __global float4*)(film + (1 + 2 * blk) * NN_H);
        const __global float4* fb = (const __global float4*)(film + (2 + 2 * blk) * NN_H);
        for (int k = 0; k < 64; k++) {
            float4 v = (h4[k] - mean) * inv_std * ln_g[k] + ln_b[k];
            v = v * (1.0f + fg[k]) + fb[k];
            h4[k] = (float4)(nn_silu(v.x), nn_silu(v.y), nn_silu(v.z), nn_silu(v.w));
        }

        // fc2 + residual add into x4[64]
        const __global float4* w2 = (const __global float4*)(nn_w + base + BLK_FC2_W);
        const __global float* b2 = nn_w + base + BLK_FC2_B;
        for (int o = 0; o < 256; o += 4) {
            float4 a0 = (float4)(0.0f);
            float4 a1 = (float4)(0.0f);
            float4 a2 = (float4)(0.0f);
            float4 a3 = (float4)(0.0f);
            const __global float4* r0 = w2 + (o + 0) * 64;
            const __global float4* r1 = w2 + (o + 1) * 64;
            const __global float4* r2 = w2 + (o + 2) * 64;
            const __global float4* r3 = w2 + (o + 3) * 64;
            for (int k = 0; k < 64; k++) {
                float4 hv = h4[k];
                a0 = fma(r0[k], hv, a0);
                a1 = fma(r1[k], hv, a1);
                a2 = fma(r2[k], hv, a2);
                a3 = fma(r3[k], hv, a3);
            }
            float v0 = (a0.x + a0.y) + (a0.z + a0.w) + b2[o + 0];
            float v1 = (a1.x + a1.y) + (a1.z + a1.w) + b2[o + 1];
            float v2 = (a2.x + a2.y) + (a2.z + a2.w) + b2[o + 2];
            float v3 = (a3.x + a3.y) + (a3.z + a3.w) + b2[o + 3];
            x4[o >> 2] += (float4)(v0, v1, v2, v3);
        }
    }

    // Value Head: 256 -> 128 (SiLU) -> 1
    {
        const __global float4* vw1 = (const __global float4*)(nn_w + S_OFF_VAL_FC1_W);
        const __global float* vb1 = nn_w + S_OFF_VAL_FC1_B;
        const __global float4* vw2 = (const __global float4*)(nn_w + S_OFF_VAL_FC2_W);
        float4 vacc = (float4)(0.0f);
        for (int o = 0; o < 128; o += 4) {
            float4 a0 = (float4)(0.0f);
            float4 a1 = (float4)(0.0f);
            float4 a2 = (float4)(0.0f);
            float4 a3 = (float4)(0.0f);
            const __global float4* r0 = vw1 + (o + 0) * 64;
            const __global float4* r1 = vw1 + (o + 1) * 64;
            const __global float4* r2 = vw1 + (o + 2) * 64;
            const __global float4* r3 = vw1 + (o + 3) * 64;
            for (int k = 0; k < 64; k++) {
                float4 xv = x4[k];
                a0 = fma(r0[k], xv, a0);
                a1 = fma(r1[k], xv, a1);
                a2 = fma(r2[k], xv, a2);
                a3 = fma(r3[k], xv, a3);
            }
            float4 vh = (float4)(
                nn_silu((a0.x + a0.y) + (a0.z + a0.w) + vb1[o + 0]),
                nn_silu((a1.x + a1.y) + (a1.z + a1.w) + vb1[o + 1]),
                nn_silu((a2.x + a2.y) + (a2.z + a2.w) + vb1[o + 2]),
                nn_silu((a3.x + a3.y) + (a3.z + a3.w) + vb1[o + 3])
            );
            vacc = fma(vw2[o >> 2], vh, vacc);
        }
        *out_val = (vacc.x + vacc.y) + (vacc.z + vacc.w) + nn_w[S_OFF_VAL_FC2_B];
    }

    // Policy Head: 256 -> 128 (SiLU) -> 8 (masked softmax)
    {
        const __global float4* pw1 = (const __global float4*)(nn_w + S_OFF_POL_FC1_W);
        const __global float* pb1 = nn_w + S_OFF_POL_FC1_B;
        for (int o = 0; o < 128; o += 4) {
            float4 a0 = (float4)(0.0f);
            float4 a1 = (float4)(0.0f);
            float4 a2 = (float4)(0.0f);
            float4 a3 = (float4)(0.0f);
            const __global float4* r0 = pw1 + (o + 0) * 64;
            const __global float4* r1 = pw1 + (o + 1) * 64;
            const __global float4* r2 = pw1 + (o + 2) * 64;
            const __global float4* r3 = pw1 + (o + 3) * 64;
            for (int k = 0; k < 64; k++) {
                float4 xv = x4[k];
                a0 = fma(r0[k], xv, a0);
                a1 = fma(r1[k], xv, a1);
                a2 = fma(r2[k], xv, a2);
                a3 = fma(r3[k], xv, a3);
            }
            h4[o >> 2] = (float4)(
                nn_silu((a0.x + a0.y) + (a0.z + a0.w) + pb1[o + 0]),
                nn_silu((a1.x + a1.y) + (a1.z + a1.w) + pb1[o + 1]),
                nn_silu((a2.x + a2.y) + (a2.z + a2.w) + pb1[o + 2]),
                nn_silu((a3.x + a3.y) + (a3.z + a3.w) + pb1[o + 3])
            );
        }

        const __global float4* pw2 = (const __global float4*)(nn_w + S_OFF_POL_FC2_W);
        const __global float* pb2 = nn_w + S_OFF_POL_FC2_B;
        float logits[NUM_OPS];
        float max_l = -1e30f;
        int legal_cnt = 0;
        for (int op = 0; op < NUM_OPS; op++) {
            float4 acc = (float4)(0.0f);
            const __global float4* row = pw2 + op * 32;
            for (int k = 0; k < 32; k++) {
                acc = fma(row[k], h4[k], acc);
            }
            float l = (acc.x + acc.y) + (acc.z + acc.w) + pb2[op];
            logits[op] = l;
            if (legal_mask[op] != 0u) {
                legal_cnt += 1;
                if (l > max_l) max_l = l;
            }
        }
        if (legal_cnt > 0) {
            float sum_e = 0.0f;
            for (int op = 0; op < NUM_OPS; op++) {
                if (legal_mask[op] != 0u) {
                    float e = exp(logits[op] - max_l);
                    out_probs[op] = e;
                    sum_e += e;
                } else {
                    out_probs[op] = 0.0f;
                }
            }
            float inv_s = 1.0f / (sum_e > 1e-12f ? sum_e : 1e-12f);
            for (int op = 0; op < NUM_OPS; op++) {
                out_probs[op] *= inv_s;
            }
        } else {
            for (int op = 0; op < NUM_OPS; op++) out_probs[op] = 0.0f;
        }
    }
}

// Relaxed-legality beam expansion kernel (simulation only, zero MLP register pressure!)
__kernel void expand_beam_nn_sim(
    __global const GpuTeamParams* params,
    __global const GpuSimState* parents,
    __global GpuSimState* children,
    __global GpuEvalMeta* metas,
    const uint num_parents
) {
    uint gid = get_global_id(0);
    uint total = num_parents * NUM_OPS;
    if (gid >= total) return;

    uint p_idx = gid / NUM_OPS;
    uchar op = (uchar)(gid % NUM_OPS);

    GpuSimState s = parents[p_idx];
    GpuEvalMeta m;
    m.valid = 0;
    m.finished = 0;
    m.score = -1e30;
    m.total_damage = 0.0;
    m.total_av = s.total_av;
    m.dedup_hash = 0;

    if (is_op_legal_nn(params, &s, op)) {
        if (apply_gpu_op(params, &s, op)) {
            if (s.finished != 0) {
                finish_pending_turn_end(params, &s);
            }
            m.valid = 1;
            m.finished = s.finished;
            m.total_damage = s.total_damage;
            m.total_av = s.total_av;
            // Fallback heuristic stored in m.score; non-finished states get NN Value scored right after!
            m.score = heuristic_value(params, &s);
            m.dedup_hash = compute_dedup_hash(&s);
            children[gid] = s;
        }
    }
    metas[gid] = m;
}

// Lockstep batched FiLM-ResMLP evaluation kernel over an indexed subset of states
__kernel void nn_eval_states(
    __global const GpuTeamParams* params,
    __global const float* nn_w,
    __global const float* team_film,
    __global const GpuSimState* states,
    __global const uint* state_indices,
    const double auto_scale,
    __global float* out_vals,
    __global float* out_probs,
    const uint count
) {
    uint gid = get_global_id(0);
    if (gid >= count) return;

    uint idx = state_indices[gid];
    GpuSimState s = states[idx];
    if (s.finished != 0u) {
        out_vals[gid] = 0.0f;
        for (int op = 0; op < NUM_OPS; op++) out_probs[gid * NUM_OPS + op] = 0.0f;
        return;
    }

    float feat[NN_STATE_DIM];
    uchar mask[NUM_OPS];
    extract_state_features_cl(params, &s, auto_scale, feat, mask);

    float val = 0.0f;
    float probs[NUM_OPS];
    nn_forward_cl(nn_w, team_film, feat, mask, &val, probs);

    out_vals[gid] = val;
    for (int op = 0; op < NUM_OPS; op++) {
        out_probs[gid * NUM_OPS + op] = probs[op];
    }
}

// Initialize N parallel NN-policy rollouts directly in VRAM
__kernel void nn_rollout_init(
    __global const GpuSimState* init_state,
    const ulong base_seed,
    const uint seed_len,
    __global GpuSimState* states,
    __global ulong* rng_states,
    __global uint* split_steps,
    __global uint* win_lens,
    __global uint* seed_cursors,
    __global uint* out_lens,
    __global double* out_dmg,
    __global uint* identity_idx,
    const uint count
) {
    uint gid = get_global_id(0);
    if (gid >= count) return;

    states[gid] = init_state[0];
    ulong r = base_seed ^ ((ulong)(gid + 1u) * 0x9E3779B97F4A7C15UL);
    r ^= r >> 12; r ^= r << 25; r ^= r >> 27;
    rng_states[gid] = r;

    uint eff_len = (seed_len > 2u) ? seed_len : 2u;
    uint mode = gid & 3u;
    if (gid == 0u || seed_len == 0u) {
        split_steps[gid] = 0u;
        win_lens[gid] = 9999u;
    } else if (mode == 1u) {
        // Local 1..5 op NN-guided window mutation + rejoin seed
        split_steps[gid] = (uint)((r >> 16) % (ulong)eff_len);
        win_lens[gid] = 1u + (uint)((r >> 8) % 5u);
    } else if (mode == 2u) {
        // Follow seed prefix then NN-policy suffix rollout
        split_steps[gid] = (uint)((r >> 16) % (ulong)eff_len);
        win_lens[gid] = 9999u;
    } else {
        // Pure NN-policy rollout from step 0
        split_steps[gid] = 0u;
        win_lens[gid] = 9999u;
    }
    seed_cursors[gid] = 0u;
    out_lens[gid] = 0u;
    out_dmg[gid] = 0.0;
    identity_idx[gid] = gid;
}

// Single lockstep policy sampling + sim step across all N rollouts (zero host sync!)
__kernel void nn_rollout_step_apply(
    __global const GpuTeamParams* params,
    __global GpuSimState* states,
    __global const float* probs_buf,
    __global ulong* rng_states,
    __global const uchar* seed_ops,
    const uint seed_len,
    __global const uint* split_steps,
    __global const uint* win_lens,
    __global uint* seed_cursors,
    __global uchar* out_ops,
    __global uint* out_lens,
    __global double* out_dmg,
    const uint step_idx,
    const uint count
) {
    uint gid = get_global_id(0);
    if (gid >= count) return;

    GpuSimState s = states[gid];
    if (s.finished != 0u || step_idx >= 256u) {
        out_dmg[gid] = s.total_damage;
        return;
    }

    ulong r = rng_states[gid];
    uint split = split_steps[gid];
    uint wlen = win_lens[gid];
    uint si = seed_cursors[gid];
    uint mode = gid & 3u;

    uchar chosen = OP_STEP;
    int picked = 0;

    int in_window = (step_idx >= split && step_idx < split + wlen) ? 1 : 0;
    if (seed_len > 0u && (mode == 1u || mode == 2u) && !in_window && si < seed_len) {
        uchar cand = seed_ops[si++];
        if (is_op_legal_nn(params, &s, cand)) {
            chosen = cand;
            picked = 1;
        }
    } else if (seed_len > 0u && (mode == 1u || mode == 2u) && in_window && si < seed_len) {
        si++;
    }
    seed_cursors[gid] = si;

    if (!picked) {
        const __global float* p = probs_buf + gid * NUM_OPS;
        if (gid == 0u) {
            // Thread 0: strictly greedy argmax of NN policy
            float best_p = -1.0f;
            for (uchar op = 0; op < NUM_OPS; op++) {
                if (is_op_legal_nn(params, &s, op) && p[op] > best_p) {
                    best_p = p[op];
                    chosen = op;
                    picked = 1;
                }
            }
        } else {
            // Multi-temperature power-scaling sampling (p_i^(1/T)) + small uniform exploration
            float inv_t = 1.0f;
            uint t_bucket = (gid >> 2) & 7u;
            if (t_bucket == 0u) inv_t = 4.0f;       // T = 0.25 (sharp)
            else if (t_bucket == 1u) inv_t = 2.5f;  // T = 0.40
            else if (t_bucket == 2u) inv_t = 1.8f;  // T = 0.56
            else if (t_bucket == 3u) inv_t = 1.3f;  // T = 0.77
            else if (t_bucket == 4u) inv_t = 1.0f;  // T = 1.00
            else if (t_bucket == 5u) inv_t = 0.75f; // T = 1.33
            else if (t_bucket == 6u) inv_t = 0.55f; // T = 1.82
            else inv_t = 0.40f;                     // T = 2.50 (broad explore)

            float eps = (mode == 3u) ? 0.08f : 0.015f;
            float weights[NUM_OPS];
            float wsum = 0.0f;
            uint lcnt = 0u;
            for (uchar op = 0; op < NUM_OPS; op++) {
                if (is_op_legal_nn(params, &s, op)) {
                    float pr = p[op] > 1e-7f ? p[op] : 1e-7f;
                    float w = pow(pr, inv_t);
                    weights[op] = w;
                    wsum += w;
                    lcnt += 1u;
                } else {
                    weights[op] = 0.0f;
                }
            }
            if (lcnt > 0u) {
                r ^= r >> 12; r ^= r << 25; r ^= r >> 27;
                ulong rv = r * 0x2545F4914F6CDD1DUL;
                float u = (float)(rv >> 40) * (1.0f / 16777216.0f);
                if (wsum > 1e-12f) {
                    float inv_wsum = 1.0f / wsum;
                    float uni = 1.0f / (float)lcnt;
                    float cdf = 0.0f;
                    for (uchar op = 0; op < NUM_OPS; op++) {
                        if (weights[op] > 0.0f) {
                            float q = (1.0f - eps) * (weights[op] * inv_wsum) + eps * uni;
                            cdf += q;
                            chosen = op;
                            picked = 1;
                            if (u <= cdf) break;
                        }
                    }
                }
            }
        }
    }

    rng_states[gid] = r;
    if (!apply_gpu_op(params, &s, chosen)) {
        if (!apply_gpu_op(params, &s, OP_STEP)) {
            s.finished = 1u;
        } else {
            chosen = OP_STEP;
        }
    }
    if (s.finished != 0u) {
        finish_pending_turn_end(params, &s);
    }
    out_ops[gid * 256u + step_idx] = chosen;
    out_lens[gid] = step_idx + 1u;
    out_dmg[gid] = s.total_damage;
    states[gid] = s;
}
