use crate::av::{ActionEntry, ActionQueue, UnitKind};
use crate::buff::{Buff, BuffManager, BuffTickKind};
use crate::damage::{compute_damage, DamageInput};
use crate::data::{
    build_team_from_freesr, CharacterBuild, FreesrRoot, GameData, RelicPieceView, SkillLevels,
};
use crate::enemy::EnemyUnit;
use crate::gold::{calculate_gold_from_builds, GoldCalculationResult};
use crate::stats::{BaseStats, FinalStats, StatBonus};
use crate::types::{
    ActionChoice, ActionLog, DamageRecord, DamageType, Element, EnemyPreset, SimpleRng, SimConfig,
    SkillType,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const MAX_SP: i32 = 5;
pub const INITIAL_SP: i32 = 3;

pub const ID_ELLEN: &str = "1514";
pub const ID_ASTRA: &str = "1515";
pub const ID_ROBINS: &str = "1512";
pub const ID_HUOHUO: &str = "1217";
pub const ID_SHARKBOO: &str = "__sharkboo__";
pub const ID_ROBINS_SERVANT: &str = "__robins_servant__";
pub const ID_ROBINS_COUNTDOWN: &str = "__robins_countdown__";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EllenState {
    pub charge_points: u32,
    pub a4_pull_count_this_cycle: u32,
    pub has_e2_cdmg_buff: bool,
    pub e6_hunt_stacks: u32,
    pub sharkboo_active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AstraState {
    pub ult_count: u32,
    pub current_attack_is_basic: bool,
    pub current_attack_basic_dmg_sum: f64,
    pub current_attack_hit_targets: Vec<usize>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RobinSState {
    pub hyper_value: f64,
    pub servant_alive: bool,
    pub member_count: u32,
    pub in_fever: bool,
    pub rhythm_stacks: u32,
    pub a4_used_this_turn: bool,
    pub e2_used_this_turn_by: BTreeSet<String>,
    pub heal_charge_used_this_turn_by: BTreeSet<String>,
    pub currently_using_skill: Option<String>,
    pub e1_recorded_damage: f64,
    pub entered_fever_once: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HuohuoState {
    pub relic_125_used_this_turn: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimSnapshot {
    pub total_av: f64,
    pub sp: i32,
    pub energies: BTreeMap<String, f64>,
    pub queue: ActionQueue,
    pub buffs: BuffManager,
    pub enemies: Vec<EnemyUnit>,
    pub rng: SimpleRng,
    pub logs: Vec<ActionLog>,
    pub total_damage: f64,
    pub damage_by_char: BTreeMap<String, f64>,
    pub active_turn_owner: Option<String>,
    pub pending_turn_end_owner: Option<String>,
    pub is_extra_turn: bool,
    pub turn_action_done: bool,
    pub pending_extra_turns: Vec<String>,
    pub pending_actor: Option<(String, UnitKind)>,
    #[serde(default)]
    pub suspended_normal_actor: Option<String>,
    pub finished: bool,
    pub ellen: EllenState,
    pub astra: AstraState,
    pub robins: RobinSState,
    pub huohuo: HuohuoState,
    pub lc_attack_energy_used_this_turn: BTreeMap<String, u32>,
    pub lc_20021_used: bool,
    pub lc_20022_stacks: u32,
    pub ally_hp: BTreeMap<String, f64>,
    pub ally_max_hp: BTreeMap<String, f64>,
    pub ally_erosion: BTreeMap<String, f64>,
    pub ally_huanxin: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleSim {
    #[serde(skip)]
    pub game_data: Option<Arc<GameData>>,
    pub config: SimConfig,
    pub builds: Vec<CharacterBuild>,
    pub total_av: f64,
    pub sp: i32,
    pub energies: BTreeMap<String, f64>,
    pub queue: ActionQueue,
    pub buffs: BuffManager,
    pub enemies: Vec<EnemyUnit>,
    pub rng: SimpleRng,
    pub logs: Vec<ActionLog>,
    pub total_damage: f64,
    pub damage_by_char: BTreeMap<String, f64>,
    pub active_turn_owner: Option<String>,
    pub pending_turn_end_owner: Option<String>,
    pub is_extra_turn: bool,
    pub turn_action_done: bool,
    #[serde(default)]
    pub in_normal_turn_action: bool,
    pub pending_extra_turns: Vec<String>,
    pub pending_actor: Option<(String, UnitKind)>,
    #[serde(default)]
    pub suspended_normal_actor: Option<String>,
    pub finished: bool,
    pub ellen: EllenState,
    pub astra: AstraState,
    pub robins: RobinSState,
    pub huohuo: HuohuoState,
    pub lc_attack_energy_used_this_turn: BTreeMap<String, u32>,
    pub lc_20021_used: bool,
    pub lc_20022_stacks: u32,
    /// Exact ally HP / MaxHP / 【侵蚀】 / 【焕新】 tracking (4 avatars + ID_ROBINS_SERVANT)
    #[serde(default)]
    pub ally_hp: BTreeMap<String, f64>,
    #[serde(default)]
    pub ally_max_hp: BTreeMap<String, f64>,
    #[serde(default)]
    pub ally_erosion: BTreeMap<String, f64>,
    #[serde(default)]
    pub ally_huanxin: BTreeMap<String, bool>,
    /// Transient per-attack tracking for post-attack erosion heal, 【焕新】 consumption, and Entanglement stacking
    #[serde(default)]
    pub cur_attack_hit_enemy_mask: u32,
    #[serde(default)]
    pub cur_attack_entangle_eligible_mask: u32,
    #[serde(default)]
    pub cur_attack_huanxin_used: bool,
    #[serde(skip)]
    pub history: Vec<SimSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharSummary {
    pub char_id: String,
    pub name: String,
    pub level: u32,
    pub rank: u32,
    pub enhanced_id: u32,
    pub lightcone_id: String,
    pub lightcone: String,
    pub lightcone_level: u32,
    pub lightcone_rank: u32,
    pub skill_levels: SkillLevels,
    pub relic_sets: BTreeMap<String, u32>,
    pub relic_set_names: BTreeMap<String, String>,
    pub relic_pieces: Vec<RelicPieceView>,
    pub total_damage: f64,
    pub damage_share: f64,
    pub dps_per_av: f64,
    pub out_of_combat_panel: FinalStats,
    pub current_panel: FinalStats,
    pub energy: f64,
    pub max_energy: f64,
    pub ult_ready: bool,
    #[serde(default)]
    pub current_hp: f64,
    #[serde(default)]
    pub max_hp: f64,
    #[serde(default)]
    pub erosion_hp: f64,
    #[serde(default)]
    pub has_huanxin: bool,
    pub active_buffs: Vec<BuffView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuffView {
    pub key: String,
    pub name: String,
    pub source_id: String,
    pub remaining_turns: u32,
    pub stacks: u32,
    pub permanent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimReport {
    pub config: SimConfig,
    pub total_av: f64,
    pub max_av: f64,
    pub finished: bool,
    pub sp: i32,
    pub total_damage: f64,
    pub dpav: f64,
    pub gold: GoldCalculationResult,
    pub characters: Vec<CharSummary>,
    pub enemies: Vec<EnemyUnit>,
    pub queue: Vec<ActionEntry>,
    pub pending_actor: Option<(String, UnitKind)>,
    pub can_undo: bool,
    pub ellen: EllenState,
    pub robins: RobinSState,
    #[serde(default)]
    pub servant_hp: f64,
    #[serde(default)]
    pub servant_max_hp: f64,
    #[serde(default)]
    pub servant_erosion_hp: f64,
    #[serde(default)]
    pub servant_has_huanxin: bool,
    pub logs: Vec<ActionLog>,
}

impl BattleSim {
    pub fn new(game_data: GameData, freesr: &FreesrRoot, config: SimConfig) -> Result<Self, String> {
        Self::new_shared(Arc::new(game_data), freesr, config)
    }

    pub fn new_shared(
        game_data: Arc<GameData>,
        freesr: &FreesrRoot,
        config: SimConfig,
    ) -> Result<Self, String> {
        let team_ids = [ID_ELLEN, ID_ASTRA, ID_ROBINS, ID_HUOHUO];
        let builds = build_team_from_freesr(&game_data, freesr, &team_ids, &config.rank_overrides)?;

        let mut energies = BTreeMap::new();
        let mut damage_by_char = BTreeMap::new();
        let mut ally_hp = BTreeMap::new();
        let mut ally_max_hp = BTreeMap::new();
        let mut ally_erosion = BTreeMap::new();
        let mut ally_huanxin = BTreeMap::new();
        for b in &builds {
            energies.insert(b.char_id.clone(), b.initial_energy);
            damage_by_char.insert(b.char_id.clone(), 0.0);
            ally_hp.insert(b.char_id.clone(), b.out_of_combat_panel.hp);
            ally_max_hp.insert(b.char_id.clone(), b.out_of_combat_panel.hp);
            ally_erosion.insert(b.char_id.clone(), 0.0);
            ally_huanxin.insert(b.char_id.clone(), false);
        }

        let enemy_count = config.enemy_count.clamp(1, 5);
        let mut enemies = Vec::with_capacity(enemy_count);
        for slot in 0..enemy_count {
            enemies.push(EnemyUnit::from_config(slot, &config));
        }

        let rng = SimpleRng::new(config.rng_seed);

        let mut sim = Self {
            game_data: Some(game_data),
            config,
            builds,
            total_av: 0.0,
            sp: INITIAL_SP,
            energies,
            queue: ActionQueue::default(),
            buffs: BuffManager::default(),
            enemies,
            rng,
            logs: Vec::new(),
            total_damage: 0.0,
            damage_by_char,
            active_turn_owner: None,
            pending_turn_end_owner: None,
            is_extra_turn: false,
            turn_action_done: false,
            in_normal_turn_action: false,
            pending_extra_turns: Vec::new(),
            pending_actor: None,
            suspended_normal_actor: None,
            finished: false,
            ellen: EllenState::default(),
            astra: AstraState::default(),
            robins: RobinSState::default(),
            huohuo: HuohuoState::default(),
            lc_attack_energy_used_this_turn: BTreeMap::new(),
            lc_20021_used: false,
            lc_20022_stacks: 0,
            ally_hp,
            ally_max_hp,
            ally_erosion,
            ally_huanxin,
            cur_attack_hit_enemy_mask: 0,
            cur_attack_entangle_eligible_mask: 0,
            cur_attack_huanxin_used: false,
            history: Vec::new(),
        };
        sim.setup_battle();
        Ok(sim)
    }

    pub fn take_snapshot(&self) -> SimSnapshot {
        SimSnapshot {
            total_av: self.total_av,
            sp: self.sp,
            energies: self.energies.clone(),
            queue: self.queue.clone(),
            buffs: self.buffs.clone(),
            enemies: self.enemies.clone(),
            rng: self.rng.clone(),
            logs: self.logs.clone(),
            total_damage: self.total_damage,
            damage_by_char: self.damage_by_char.clone(),
            active_turn_owner: self.active_turn_owner.clone(),
            pending_turn_end_owner: self.pending_turn_end_owner.clone(),
            is_extra_turn: self.is_extra_turn,
            turn_action_done: self.turn_action_done,
            pending_extra_turns: self.pending_extra_turns.clone(),
            pending_actor: self.pending_actor.clone(),
            suspended_normal_actor: self.suspended_normal_actor.clone(),
            finished: self.finished,
            ellen: self.ellen.clone(),
            astra: self.astra.clone(),
            robins: self.robins.clone(),
            huohuo: self.huohuo.clone(),
            lc_attack_energy_used_this_turn: self.lc_attack_energy_used_this_turn.clone(),
            lc_20021_used: self.lc_20021_used,
            lc_20022_stacks: self.lc_20022_stacks,
            ally_hp: self.ally_hp.clone(),
            ally_max_hp: self.ally_max_hp.clone(),
            ally_erosion: self.ally_erosion.clone(),
            ally_huanxin: self.ally_huanxin.clone(),
        }
    }

    pub fn push_history(&mut self) {
        let snap = self.take_snapshot();
        self.history.push(snap);
        if self.history.len() > 200 {
            self.history.remove(0);
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some(snap) = self.history.pop() {
            self.total_av = snap.total_av;
            self.sp = snap.sp;
            self.energies = snap.energies;
            self.queue = snap.queue;
            self.buffs = snap.buffs;
            self.enemies = snap.enemies;
            self.rng = snap.rng;
            self.logs = snap.logs;
            self.total_damage = snap.total_damage;
            self.damage_by_char = snap.damage_by_char;
            self.active_turn_owner = snap.active_turn_owner;
            self.pending_turn_end_owner = snap.pending_turn_end_owner;
            self.is_extra_turn = snap.is_extra_turn;
            self.turn_action_done = snap.turn_action_done;
            self.in_normal_turn_action = false;
            self.pending_extra_turns = snap.pending_extra_turns;
            self.pending_actor = snap.pending_actor;
            self.suspended_normal_actor = snap.suspended_normal_actor;
            self.finished = snap.finished;
            self.ellen = snap.ellen;
            self.astra = snap.astra;
            self.robins = snap.robins;
            self.huohuo = snap.huohuo;
            self.lc_attack_energy_used_this_turn = snap.lc_attack_energy_used_this_turn;
            self.lc_20021_used = snap.lc_20021_used;
            self.lc_20022_stacks = snap.lc_20022_stacks;
            self.ally_hp = snap.ally_hp;
            self.ally_max_hp = snap.ally_max_hp;
            self.ally_erosion = snap.ally_erosion;
            self.ally_huanxin = snap.ally_huanxin;
            self.cur_attack_hit_enemy_mask = 0;
            self.cur_attack_entangle_eligible_mask = 0;
            self.cur_attack_huanxin_used = false;
            true
        } else {
            false
        }
    }

    pub fn gd(&self) -> &GameData {
        self.game_data.as_deref().expect("game_data loaded")
    }

    pub fn gd_arc(&self) -> Arc<GameData> {
        Arc::clone(self.game_data.as_ref().expect("game_data loaded"))
    }

    pub fn build(&self, cid: &str) -> &CharacterBuild {
        self.builds
            .iter()
            .find(|b| b.char_id == cid)
            .unwrap_or_else(|| panic!("Unknown char_id: {}", cid))
    }

    pub fn build_opt(&self, cid: &str) -> Option<&CharacterBuild> {
        self.builds.iter().find(|b| b.char_id == cid)
    }

    pub fn char_ids(&self) -> Vec<String> {
        self.builds.iter().map(|b| b.char_id.clone()).collect()
    }

    pub fn energy(&self, cid: &str) -> f64 {
        self.energies.get(cid).copied().unwrap_or(0.0)
    }

    pub fn max_energy(&self, cid: &str) -> f64 {
        let b = self.build(cid);
        if cid == ID_ROBINS && b.rank >= 6 && self.robins.in_fever {
            b.max_energy * 2.0
        } else {
            b.max_energy
        }
    }

    pub fn can_cast_ult(&self, cid: &str) -> bool {
        if self.finished {
            return false;
        }
        let b = self.build(cid);
        self.energy(cid) + 1e-6 >= b.max_energy
    }

    /// Add energy to `cid`. If `fixed == false`, scales by `(1 + energy_regen)`.
    pub fn add_energy(&mut self, cid: &str, amount: f64, fixed: bool) -> f64 {
        if amount <= 0.0 {
            return 0.0;
        }
        let gained = if fixed {
            amount
        } else {
            let err = self.final_stats(cid).energy_regen;
            amount * (1.0 + err)
        };
        let cap = self.max_energy(cid);
        let cur = self.energy(cid);
        let next = (cur + gained).min(cap);
        self.energies.insert(cid.to_string(), next);
        next - cur
    }

    pub fn spend_sp(&mut self, amount: i32) {
        self.sp = (self.sp - amount).max(0);
    }

    pub fn gain_sp(&mut self, amount: i32) {
        self.sp = (self.sp + amount).min(MAX_SP);
    }

    // ── Exact Ally HP / 【侵蚀】 / 【焕新】 Helpers (4 avatars + 晴空乐手) ──

    pub fn ally_display_name(&self, tid: &str) -> String {
        if tid == ID_ROBINS_SERVANT {
            "晴空乐手".to_string()
        } else {
            self.build_opt(tid)
                .map(|b| b.name.clone())
                .unwrap_or_else(|| tid.to_string())
        }
    }

    pub fn ally_max_hp(&self, tid: &str) -> f64 {
        if let Some(&v) = self.ally_max_hp.get(tid) {
            if v > 0.0 {
                return v;
            }
        }
        if tid == ID_ROBINS_SERVANT {
            self.servant_stats().hp
        } else if self.build_opt(tid).is_some() {
            self.final_stats(tid).hp
        } else {
            0.0
        }
    }

    pub fn ally_hp(&self, tid: &str) -> f64 {
        self.ally_hp
            .get(tid)
            .copied()
            .unwrap_or_else(|| self.ally_max_hp(tid))
    }

    pub fn ally_hp_ratio(&self, tid: &str) -> f64 {
        let max_hp = self.ally_max_hp(tid);
        if max_hp <= 1e-9 {
            1.0
        } else {
            (self.ally_hp(tid) / max_hp).clamp(0.0, 1.0)
        }
    }

    pub fn ally_erosion(&self, tid: &str) -> f64 {
        self.ally_erosion.get(tid).copied().unwrap_or(0.0)
    }

    pub fn ally_has_huanxin(&self, tid: &str) -> bool {
        self.ally_huanxin.get(tid).copied().unwrap_or(false)
    }

    pub fn init_servant_health(&mut self) {
        let sv_max = self.servant_stats().hp;
        self.ally_max_hp.insert(ID_ROBINS_SERVANT.to_string(), sv_max);
        self.ally_hp.insert(ID_ROBINS_SERVANT.to_string(), sv_max);
        self.ally_erosion.insert(ID_ROBINS_SERVANT.to_string(), 0.0);
        self.ally_huanxin.insert(ID_ROBINS_SERVANT.to_string(), false);
    }

    pub fn clear_servant_health(&mut self) {
        self.ally_erosion.insert(ID_ROBINS_SERVANT.to_string(), 0.0);
        self.ally_huanxin.insert(ID_ROBINS_SERVANT.to_string(), false);
    }

    /// Synchronize MaxHP changes (e.g. Relic 127 +24% HP) proportionally so full-HP allies stay 100% HP.
    pub fn sync_ally_max_hp(&mut self) {
        for cid in self.char_ids() {
            let new_max = self.final_stats(&cid).hp.max(1.0);
            let old_max = self.ally_max_hp.get(&cid).copied().unwrap_or(new_max);
            let cur = self.ally_hp.get(&cid).copied().unwrap_or(new_max);
            if old_max > 1e-9 && (new_max - old_max).abs() > 1e-9 {
                let scaled = (cur * (new_max / old_max)).clamp(1.0, new_max);
                self.ally_hp.insert(cid.clone(), scaled);
                let er = self.ally_erosion(&cid).min((new_max - scaled).max(0.0));
                self.ally_erosion.insert(cid.clone(), er);
            } else if !self.ally_hp.contains_key(&cid) {
                self.ally_hp.insert(cid.clone(), new_max);
            }
            self.ally_max_hp.insert(cid, new_max);
        }
        if self.robins.servant_alive {
            let new_max = self.servant_stats().hp.max(1.0);
            let old_max = self.ally_max_hp.get(ID_ROBINS_SERVANT).copied().unwrap_or(new_max);
            let cur = self.ally_hp.get(ID_ROBINS_SERVANT).copied().unwrap_or(new_max);
            if old_max > 1e-9 && (new_max - old_max).abs() > 1e-9 {
                let scaled = (cur * (new_max / old_max)).clamp(1.0, new_max);
                self.ally_hp.insert(ID_ROBINS_SERVANT.to_string(), scaled);
                let er = self.ally_erosion(ID_ROBINS_SERVANT).min((new_max - scaled).max(0.0));
                self.ally_erosion.insert(ID_ROBINS_SERVANT.to_string(), er);
            } else if !self.ally_hp.contains_key(ID_ROBINS_SERVANT) {
                self.ally_hp.insert(ID_ROBINS_SERVANT.to_string(), new_max);
            }
            self.ally_max_hp.insert(ID_ROBINS_SERVANT.to_string(), new_max);
        }
    }

    /// Apply real HP recovery & 【侵蚀】 clearance to an ally unit (4 avatars or 晴空乐手).
    /// When 【侵蚀】 transitions from `> 0` to `0`, immediately grants 【焕新】 (`+50%` DMG in dmg_zone, non-stacking).
    pub fn apply_ally_heal(&mut self, target_id: &str, heal_amount: f64, log: &mut ActionLog) {
        if heal_amount <= 0.0 {
            return;
        }
        if target_id != ID_ROBINS_SERVANT && self.build_opt(target_id).is_none() {
            return;
        }
        let max_hp = self.ally_max_hp(target_id);
        let cur_hp = self.ally_hp(target_id);
        let new_hp = (cur_hp + heal_amount).min(max_hp);
        self.ally_hp.insert(target_id.to_string(), new_hp);

        let er_before = self.ally_erosion(target_id);
        if er_before > 1e-9 {
            let new_er = (er_before - heal_amount).max(0.0);
            if new_er <= 1e-9 {
                self.ally_erosion.insert(target_id.to_string(), 0.0);
                self.ally_huanxin.insert(target_id.to_string(), true);
                let name = self.ally_display_name(target_id);
                log.notes.push(format!("{} 解除【侵蚀】获得【焕新】(+50%增伤)", name));
            } else {
                self.ally_erosion.insert(target_id.to_string(), new_er);
            }
        }
    }

    /// Compute full live stats for a character (out-of-combat base + panel bonus + active battle buffs).
    pub fn final_stats(&self, cid: &str) -> FinalStats {
        let b = self.build(cid);
        let mut bonus = b.panel_bonus.clone();
        bonus.add_assign(&self.buffs.total_bonus_for(cid));
        FinalStats::compute(&b.base_stats, &bonus)
    }

    /// Compute full live stats for RobinS's memosprite 「晴空乐手」.
    /// Official HSR Memosprite Stat Inheritance rule (verified in-game: RobinS 205 -> 晴空乐手 370):
    /// - Base stats inherit Summoner's BASE stats (character + lightcone white values) scaled by inherit ratio:
    ///     hp_base  = rb.base_stats.hp_base  * hp_inherit (70%)
    ///     spd_base = rb.base_stats.spd_base * spd_inherit (95 * 180% = 171.0)
    ///     atk_base = rb.base_stats.atk_base
    ///     def_base = rb.base_stats.def_base
    /// - Out-of-combat panel bonuses (relics, traces, static LC passives) are inherited separately:
    ///     % bonuses apply to Servant's own base stat; flat bonuses are scaled by inherit ratio.
    ///   Thus out-of-combat Servant SPD == rb.ooc.spd * 1.80, and in-combat %SPD / %HP buffs
    ///   (翁法罗斯 +8%, 藿藿 E1 +12%, E4, 救世主 4pc +24% HP) multiply ONLY Servant's base stats!
    pub fn servant_stats(&self) -> FinalStats {
        let rb = self.build(ID_ROBINS);
        let r_ch = self.gd().characters.get(ID_ROBINS).unwrap();
        let p_talent = r_ch.skill_params("151204", rb.skill_levels.talent);
        let hp_inherit = p_talent.first().copied().unwrap_or(0.70);
        let spd_inherit = p_talent.get(1).copied().unwrap_or(1.80);

        let base = BaseStats {
            hp_base: rb.base_stats.hp_base * hp_inherit,
            atk_base: rb.base_stats.atk_base,
            def_base: rb.base_stats.def_base,
            spd_base: rb.base_stats.spd_base * spd_inherit,
            crit_rate: rb.base_stats.crit_rate,
            crit_dmg: rb.base_stats.crit_dmg,
            energy_max: 0.0,
            aggro: 100.0,
        };
        let mut bonus = StatBonus::default();
        // Inherit out-of-combat panel bonuses (percent stats apply to Servant's base; flat HP/SPD scale by inherit ratio)
        bonus.hp_pct = rb.panel_bonus.hp_pct;
        bonus.hp_flat = rb.panel_bonus.hp_flat * hp_inherit;
        bonus.atk_pct = rb.panel_bonus.atk_pct;
        bonus.atk_flat = rb.panel_bonus.atk_flat;
        bonus.def_pct = rb.panel_bonus.def_pct;
        bonus.def_flat = rb.panel_bonus.def_flat;
        bonus.spd_pct = rb.panel_bonus.spd_pct;
        bonus.spd_flat = rb.panel_bonus.spd_flat * spd_inherit;
        bonus.crit_rate = rb.panel_bonus.crit_rate;
        bonus.crit_dmg = rb.panel_bonus.crit_dmg;
        bonus.elem_dmg = rb.panel_bonus.elem_dmg.clone();
        bonus.dmg_bonus = rb.panel_bonus.dmg_bonus;
        bonus.break_effect = rb.panel_bonus.break_effect;
        // Add servant-targeted battle buffs (127 4pc +24% HP, 323 +8% SPD, Huohuo E1 +12% SPD, Fever DMG/DEF ignore, A6 +50% CR, E2 +18% RES PEN, 23067 +40% CDMG, etc.)
        bonus.add_assign(&self.buffs.total_bonus_for(ID_ROBINS_SERVANT));
        FinalStats::compute(&base, &bonus)
    }

    pub fn setup_battle(&mut self) {
        // 1. Add all 4 characters to ActionQueue with initial out-of-combat speeds
        for b in &self.builds {
            self.queue.add(ActionEntry::new(
                b.char_id.clone(),
                b.name.clone(),
                UnitKind::Avatar,
                b.out_of_combat_panel.spd,
            ));
        }
        // Add dummy enemies to ActionQueue ONLY if enemy_speed > 0
        if self.config.enemy_speed > 0.0 {
            for e in &self.enemies {
                self.queue.add(ActionEntry::new(
                    e.unit_id.clone(),
                    e.name.clone(),
                    UnitKind::Enemy,
                    e.speed,
                ));
            }
        }

        // 2. Battle-start passives & gear setup (Lightcones -> Relics -> Characters)
        self.gear_on_battle_start();
        self.ellen_on_battle_start();
        self.astra_on_battle_start();
        self.robins_on_battle_start();
        self.huohuo_on_battle_start();

        // 3. Refresh all dynamic buffs & sync speeds (e.g. Huohuo E1 +12% SPD applies immediately at 0 AV!)
        self.refresh_dynamic_buffs();
        // Recalculate initial AV with battle-start speeds BEFORE pre-battle advances (Vonwacq 40%, RobinS Maze 20%)
        for b in &self.builds {
            let spd = self.final_stats(&b.char_id).spd;
            if let Some(e) = self.queue.get_mut(&b.char_id) {
                e.speed = spd;
                e.current_av = crate::av::AV_PER_ACTION / spd;
            }
        }

        // 4. Apply battle-start action advances & Techniques in exact 4.7.53 execution order:
        //    - RobinS Maze (`SkillMazeInLevel`: +20% adv, +6 气氛值, +30% team DMG)
        //    - Huohuo Maze (`SkillMazeInLevel`: enemy -25% ATK)
        //    - Ellen Maze (`SkillMazeInLevel`: entry Ice attack — fires BEFORE Astra's OnWaveStart auto-Skill!)
        //    - Astra Maze (`MAstra_00_MazeSkill` -> `07 ca 01 6d` OnWaveStart insert Skill02 游梦序曲 — fires AFTER Ellen's entry attack!)
        self.gear_on_battle_start_advances();
        if self.config.use_techniques {
            self.robins_on_technique();
            self.huohuo_on_technique();
            self.ellen_on_technique();
            self.astra_on_technique();
        }
        self.refresh_dynamic_buffs();
    }

    /// Recomputes all dynamic / aura / stat-conversion buffs and synchronizes ActionQueue speeds.
    pub fn refresh_dynamic_buffs(&mut self) {
        let ally_ids = self.char_ids();
        let mut all_ally_targets = ally_ids.clone();
        if self.robins.servant_alive {
            all_ally_targets.push(ID_ROBINS_SERVANT.to_string());
        }

        // 1. Static conditional gear auras (Relic 318, 310, 323, 125, LC 23066 Tide, LC 23067 Echo)
        self.gear_refresh_dynamic(&all_ally_targets);

        // 2. Huohuo E1 speed aura (+12% SPD while 禳命 is active)
        let hh_rank = self.build(ID_HUOHUO).rank;
        let has_dp = self.buffs.has_key("huohuo_divine_provision", ID_HUOHUO);
        if has_dp && hh_rank >= 1 {
            let p_e1 = self.gd().characters[ID_HUOHUO].rank_params(1);
            let heal_up = p_e1.get(1).copied().unwrap_or(0.20);
            let spd_up = p_e1.get(2).copied().unwrap_or(0.12);
            let mut hb = StatBonus::default();
            hb.outgoing_heal = heal_up;
            self.buffs.upsert(Buff {
                key: "huohuo_e1_heal".to_string(),
                name: "藿藿E1·治疗量".to_string(),
                source_id: ID_HUOHUO.to_string(),
                target_id: ID_HUOHUO.to_string(),
                tick_kind: BuffTickKind::Permanent,
                remaining_turns: 0,
                stacks: 1,
                max_stacks: 1,
                bonus_per_stack: hb,
                is_positive: true,
                skip_next_end_tick: false,
            });
            for tid in &all_ally_targets {
                let mut sb = StatBonus::default();
                sb.spd_pct = spd_up;
                self.buffs.upsert(Buff {
                    key: "huohuo_e1_spd".to_string(),
                    name: "藿藿E1·全队加速".to_string(),
                    source_id: ID_HUOHUO.to_string(),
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
            self.buffs.remove_all_by_key("huohuo_e1_heal");
            self.buffs.remove_all_by_key("huohuo_e1_spd");
        }

        // 3. RobinS E2 RES PEN aura (+18%) + A6 CR (+50%) + Fever Field (DEF Ignore + DMG%) + Enemy Vuln
        self.robins_refresh_dynamic(&all_ally_targets);

        // 4. Astra Ult Field Enemy Vuln (+32%) + E6 RES PEN + MusicNote (切分音) + A6 +40% DMG
        self.astra_refresh_dynamic_pre_atk(&all_ally_targets);

        // 5. Astra Skill02 dynamic ATK transfer (excluding atk_convert) & Astra A2 stepped Crit DMG
        self.astra_refresh_dynamic_atk_and_a2(&all_ally_targets);

        // 6. Ellen A2 (漫游模式): count distinct non-Ellen allies currently providing >= 1 positive buff to Ellen
        self.ellen_refresh_dynamic(&ally_ids);

        // 7. Sync all speeds into ActionQueue and MaxHP proportionally
        for cid in &ally_ids {
            let spd = self.final_stats(cid).spd;
            self.queue.update_speed(cid, spd);
        }
        if self.robins.servant_alive && self.robins.in_fever {
            let s_spd = self.servant_stats().spd;
            self.queue.update_speed(ID_ROBINS_SERVANT, s_spd);
        }
        self.sync_ally_max_hp();
    }

    /// Apply Action Advance respecting RobinS's 【特邀嘉宾】 whitelist:
    /// A unit holding 【特邀嘉宾】 CANNOT advance OTHER allies (but CAN advance themselves/summons/servants).
    /// Applies immediately to the action bar (per real HSR: Ult advances like DDD/Eagle cast during the
    /// caster's own active turn before acting advance 0 AV and do NOT carry over to the next turn).
    pub fn apply_action_advance(&mut self, source_id: &str, target_id: &str, rate: f64) -> bool {
        if rate <= 0.0 {
            return false;
        }
        let source_is_guest = self.buffs.has_key("robins_special_guest", source_id);
        if source_is_guest && source_id != target_id {
            // Whitelist allows self / own servant / own summon, blocks other teammates
            return false;
        }
        self.queue.apply_advance(target_id, rate, false);
        true
    }

    /// Official HSR global `ReduceActionDelay` TaskTemplate (`entry=23171`):
    /// - Respects RobinS 【特邀嘉宾】 whitelist (holder cannot advance other allies).
    /// - Buffers into `9d 0e` (`ModifyActionDelayAfterTurn` -> `pending_self_advance`, applied at `queue.finish_turn`)
    ///   ONLY while `target_id` is actively executing its own normal turn's main Basic/Skill (`in_normal_turn_action && !is_extra_turn`,
    ///   e.g. Ellen E1 25% on `Skill11_Phase02`, LC 20015 蕃息).
    /// - At `OnTurnStart` (`05 0c`, e.g. Ellen E1 +4 Bite overflow A4) and Pre-Action Ult (`InsertAction`), `in_normal_turn_action`
    ///   is false, so `ReduceActionDelay` executes direct `90 0e 0a` against `current_av == 0` (0% wasted — verified by real-game
    ///   Step 14 `73.89 -> 136.28 AV = 73.89 + 0.75 * base_av`!).
    /// - After E/A (`turn_action_done == true`), during Extra Turns, or during another unit's turn, immediately reduces `current_av` (`90 0e 0a`).
    pub fn apply_reduce_action_delay(&mut self, source_id: &str, target_id: &str, rate: f64) -> bool {
        if rate <= 0.0 {
            return false;
        }
        let source_is_guest = self.buffs.has_key("robins_special_guest", source_id);
        if source_is_guest && source_id != target_id {
            return false;
        }
        let buffer_until_action_end = self.in_normal_turn_action
            && self.active_turn_owner.as_deref() == Some(target_id)
            && !self.is_extra_turn;
        self.queue
            .apply_advance(target_id, rate, buffer_until_action_end);
        true
    }

    /// Apply turn-ending self-advance (e.g. Ellen E1 on 冰海潜游式, LC 20015 蕃息 on Basic Attack):
    /// buffers advance onto next turn's AV reset when triggered during the unit's own normal turn.
    pub fn apply_turn_end_self_advance(&mut self, unit_id: &str, rate: f64) -> bool {
        self.apply_reduce_action_delay(unit_id, unit_id, rate)
    }

    /// Find primary enemy index (prioritizes enemy with Ellen's 【咬痕】 when requested, else slot 0 / highest HP).
    pub fn primary_enemy_index(&self, prefer_hunt_mark: bool) -> usize {
        if prefer_hunt_mark {
            if let Some(pos) = self.enemies.iter().position(|e| e.has_ellen_hunt_mark) {
                return pos;
            }
        }
        0
    }

    /// Ensure Ellen's 【咬痕】 exists on an enemy whenever an ally starts turn or acts.
    pub fn ensure_ellen_hunt_mark(&mut self) {
        if self.enemies.is_empty() {
            return;
        }
        if !self.enemies.iter().any(|e| e.has_ellen_hunt_mark) {
            let lv = self.build(ID_ELLEN).skill_levels.skill;
            let vuln = self.gd().characters[ID_ELLEN]
                .skill_params("151402", lv)
                .get(4)
                .copied()
                .unwrap_or(0.20);
            self.enemies[0].has_ellen_hunt_mark = true;
            self.enemies[0].ellen_hunt_mark_vuln = vuln;
        }
    }

    pub fn set_ellen_hunt_mark(&mut self, target_idx: usize) {
        if target_idx >= self.enemies.len() {
            return;
        }
        let lv = self.build(ID_ELLEN).skill_levels.skill;
        let vuln = self.gd().characters[ID_ELLEN]
            .skill_params("151402", lv)
            .get(4)
            .copied()
            .unwrap_or(0.20);
        for (i, e) in self.enemies.iter_mut().enumerate() {
            if i == target_idx {
                e.has_ellen_hunt_mark = true;
                e.ellen_hunt_mark_vuln = vuln;
            } else {
                e.has_ellen_hunt_mark = false;
                e.ellen_hunt_mark_vuln = 0.0;
            }
        }
    }

    /// Core unified hit resolution: deals damage, reduces toughness, triggers Break Damage,
    /// accumulates Astra E1 Basic Attack damage, and records non-true damage for RobinS E1!
    #[allow(clippy::too_many_arguments)]
    pub fn apply_hit(
        &mut self,
        log: &mut ActionLog,
        source_id: &str,
        source_name: &str,
        attributed_char_id: &str,
        target_idx: usize,
        skill_name: &str,
        skill_type: SkillType,
        damage_type: DamageType,
        element: Element,
        attacker_stats: &FinalStats,
        base_stat_label: &str,
        base_stat_value: f64,
        skill_multiplier: f64,
        override_base_value: Option<f64>,
        toughness_dmg: f64,
        extra_dmg_bonus: f64,
        extra_crit_dmg: f64,
        extra_def_ignore: f64,
        extra_res_pen: f64,
        is_ellen_enhanced_normal: bool,
        is_attack_hit: bool,
        note: String,
    ) -> f64 {
        if target_idx >= self.enemies.len() {
            return 0.0;
        }

        // Snapshot enemy state for this hit
        let (enemy_id, enemy_lv, enemy_max_t, enemy_def_red, enemy_vuln, enemy_res, was_broken) = {
            let e = &self.enemies[target_idx];
            (
                e.unit_id.clone(),
                e.level,
                e.max_toughness,
                e.def_reduce,
                e.total_vuln(skill_type.is_basic_attack() && damage_type == DamageType::Normal),
                e.resistance_for(element),
                e.is_broken,
            )
        };

        // 1. Reduce toughness BEFORE or WITH hit (in HSR, the hit that breaks the bar still uses unbroken 0.9,
        //    and the Break Damage itself uses broken 1.0!)
        let broke_now = if toughness_dmg > 0.0 {
            self.enemies[target_idx].reduce_toughness(toughness_dmg, element)
        } else {
            false
        };

        // Track hit targets for post-attack erosion heal & Entanglement stacking, and apply 【焕新】 (+50% DMG% zone)
        let mut eff_extra_dmg = extra_dmg_bonus;
        let mut hit_note = note;
        if is_attack_hit && damage_type == DamageType::Normal {
            if target_idx < 32 {
                self.cur_attack_hit_enemy_mask |= 1u32 << target_idx;
            }
            if self.ally_has_huanxin(source_id) {
                eff_extra_dmg += 0.50;
                self.cur_attack_huanxin_used = true;
                if !hit_note.is_empty() {
                    hit_note.push_str(" + 焕新(+50%增伤)");
                } else {
                    hit_note = "焕新(+50%增伤)".to_string();
                }
            }
        }

        let attacker_lv = self.build_opt(attributed_char_id).map(|b| b.level).unwrap_or(80);
        let inp = DamageInput {
            damage_type,
            skill_type,
            element,
            attacker_level: attacker_lv,
            defender_level: enemy_lv,
            attacker_stats,
            base_stat_label,
            base_stat_value,
            skill_multiplier,
            override_base_value,
            extra_dmg_bonus: eff_extra_dmg,
            extra_crit_dmg,
            extra_def_ignore,
            enemy_def_reduce: enemy_def_red,
            enemy_vuln,
            enemy_res,
            extra_res_pen,
            is_broken: was_broken,
            is_ellen_enhanced_normal,
            enemy_max_toughness: enemy_max_t,
            crit_mode: self.config.crit_mode,
            note: hit_note,
        };
        let bd = compute_damage(&inp, &mut self.rng);
        let dmg = bd.final_damage;

        self.record_damage_internal(
            log,
            source_id,
            source_name,
            attributed_char_id,
            target_idx,
            &enemy_id,
            skill_name,
            skill_type,
            damage_type,
            element,
            dmg,
            bd,
            is_attack_hit,
        );

        // 2. If this hit broke the enemy's toughness bar -> deal official Break Damage + 7-element break status & delay!
        if broke_now {
            let break_inp = DamageInput {
                damage_type: DamageType::Break,
                skill_type,
                element,
                attacker_level: attacker_lv,
                defender_level: enemy_lv,
                attacker_stats,
                base_stat_label: "弱点击破",
                base_stat_value: 0.0,
                skill_multiplier: element.break_multiplier(),
                override_base_value: None,
                extra_dmg_bonus: 0.0,
                extra_crit_dmg: 0.0,
                extra_def_ignore: 0.0,
                enemy_def_reduce: enemy_def_red,
                enemy_vuln: self.enemies[target_idx].total_vuln(false),
                enemy_res,
                extra_res_pen: 0.0,
                is_broken: true,
                is_ellen_enhanced_normal: false,
                enemy_max_toughness: enemy_max_t,
                crit_mode: self.config.crit_mode,
                note: format!("{}属性弱点击破", element.zh_name()),
            };
            let b_bd = compute_damage(&break_inp, &mut self.rng);
            let b_dmg = b_bd.final_damage;
            self.record_damage_internal(
                log,
                source_id,
                source_name,
                attributed_char_id,
                target_idx,
                &enemy_id,
                &format!("{}·弱点击破", element.zh_name()),
                skill_type,
                DamageType::Break,
                element,
                b_dmg,
                b_bd,
                false,
            );
            log.notes.push(format!("{} 韧性击破！", self.enemies[target_idx].name));
            // Standard 25% Break delay + full 7-element Break debuffs (per 击破机制.md, 150% base prob vs 10% res -> deterministic 100%)
            if self.enemies[target_idx].speed > 0.0 {
                let mut delay = 0.25;
                let is_elite = self.enemies[target_idx].is_elite;
                match element {
                    Element::Ice => {
                        self.enemies[target_idx].frozen_by = Some(attributed_char_id.to_string());
                        log.notes.push("触发【冻结】(1回合)".to_string());
                    }
                    Element::Quantum => {
                        let q_delay = 0.20 * (1.0 + attacker_stats.break_effect);
                        delay += q_delay;
                        self.enemies[target_idx].entanglement_by =
                            Some((attributed_char_id.to_string(), 1));
                        log.notes.push(format!("触发【纠缠】(1层，额外延后{:.1}%)", q_delay * 100.0));
                    }
                    Element::Wind => {
                        let init_stacks = if is_elite { 3 } else { 1 };
                        EnemyUnit::upsert_break_dot(
                            &mut self.enemies[target_idx].wind_shear_entries,
                            attributed_char_id,
                            init_stacks,
                            5,
                            2,
                        );
                        let cur_s = self.enemies[target_idx]
                            .wind_shear_entries
                            .iter()
                            .find(|w| w.caster_id == attributed_char_id)
                            .map(|w| w.stacks)
                            .unwrap_or(init_stacks);
                        log.notes.push(format!("触发【风化】({}层，2回合)", cur_s));
                    }
                    Element::Physical => {
                        EnemyUnit::upsert_break_dot(
                            &mut self.enemies[target_idx].bleed_entries,
                            attributed_char_id,
                            1,
                            1,
                            2,
                        );
                        log.notes.push("触发【裂伤】(2回合)".to_string());
                    }
                    Element::Fire => {
                        EnemyUnit::upsert_break_dot(
                            &mut self.enemies[target_idx].burn_entries,
                            attributed_char_id,
                            1,
                            1,
                            2,
                        );
                        log.notes.push("触发【灼烧】(2回合)".to_string());
                    }
                    Element::Thunder => {
                        EnemyUnit::upsert_break_dot(
                            &mut self.enemies[target_idx].shock_entries,
                            attributed_char_id,
                            1,
                            1,
                            2,
                        );
                        log.notes.push("触发【触电】(2回合)".to_string());
                    }
                    Element::Imaginary => {
                        let i_delay = 0.30 * (1.0 + attacker_stats.break_effect);
                        delay += i_delay;
                        if !self.enemies[target_idx].imprisoned_spd_down {
                            self.enemies[target_idx].imprisoned_spd_down = true;
                            let slowed = self.enemies[target_idx].speed * 0.90;
                            self.queue.update_speed(&enemy_id, slowed);
                        }
                        log.notes.push(format!(
                            "触发【禁锢】(减速10%，额外延后{:.1}%)",
                            i_delay * 100.0
                        ));
                    }
                }
                self.queue.apply_delay(&enemy_id, delay);
            }
            // Lightcone OnWeaknessBreak hooks (e.g. LC 24000 记一位星神的陨落 +24% DMG for 2 turns;
            // applies after this breaking hit to subsequent attacks, including Sharkboo breaks attributed to Ellen)
            self.gear_on_weakness_break(attributed_char_id, log);
        }

        dmg
    }

    #[allow(clippy::too_many_arguments)]
    fn record_damage_internal(
        &mut self,
        log: &mut ActionLog,
        source_id: &str,
        source_name: &str,
        attributed_char_id: &str,
        target_idx: usize,
        enemy_id: &str,
        skill_name: &str,
        skill_type: SkillType,
        damage_type: DamageType,
        element: Element,
        dmg: f64,
        bd: crate::types::DamageBreakdown,
        is_attack_hit: bool,
    ) {
        self.enemies[target_idx].total_damage_taken += dmg;
        self.total_damage += dmg;
        *self
            .damage_by_char
            .entry(attributed_char_id.to_string())
            .or_insert(0.0) += dmg;
        log.total_damage += dmg;
        log.hits.push(DamageRecord {
            source_id: source_id.to_string(),
            source_name: source_name.to_string(),
            attributed_char_id: attributed_char_id.to_string(),
            target_id: enemy_id.to_string(),
            skill_name: skill_name.to_string(),
            skill_type,
            damage_type,
            element,
            damage: dmg,
            breakdown: bd,
        });

        // Astra E1: accumulate damage of current ally attack if it is a Basic Attack (and not True/Additional)
        if is_attack_hit
            && self.buffs.has_key("astra_ult_field", ID_ASTRA)
            && self.build(ID_ASTRA).rank >= 1
            && damage_type != DamageType::True
        {
            self.astra.current_attack_basic_dmg_sum += dmg;
            if skill_type.is_basic_attack() {
                self.astra.current_attack_is_basic = true;
            }
            if !self.astra.current_attack_hit_targets.contains(&target_idx) {
                self.astra.current_attack_hit_targets.push(target_idx);
            }
        } else if is_attack_hit && skill_type.is_basic_attack() {
            if !self.astra.current_attack_hit_targets.contains(&target_idx) {
                self.astra.current_attack_hit_targets.push(target_idx);
            }
        }

        // RobinS E1: record 100% of ALL non-true ally damage while Servant is on field!
        if self.robins.servant_alive
            && self.build(ID_ROBINS).rank >= 1
            && damage_type != DamageType::True
        {
            let rate = self.gd().characters[ID_ROBINS]
                .rank_params(1)
                .get(2)
                .copied()
                .unwrap_or(1.0);
            self.robins.e1_recorded_damage += dmg * rate;
        }
    }

    pub fn begin_attack_tracking(&mut self) {
        self.astra.current_attack_is_basic = false;
        self.astra.current_attack_basic_dmg_sum = 0.0;
        self.astra.current_attack_hit_targets.clear();
        self.cur_attack_hit_enemy_mask = 0;
        self.cur_attack_huanxin_used = false;
        let mut ent_mask = 0u32;
        for (i, e) in self.enemies.iter().enumerate() {
            if i < 32 && e.entanglement_by.is_some() {
                ent_mask |= 1u32 << i;
            }
        }
        self.cur_attack_entangle_eligible_mask = ent_mask;
    }

    /// Unified pre-attack hook (`05 2c` `OnAttack` + `05 9c 01` `OnAnyEntityAttack` — fires BEFORE hit damage lands!):
    /// - Grants RobinS 气氛值 (+1 base, +2 if 【特邀嘉宾】, +2 if E2 first skill this turn)
    /// - Snapshots RobinS A2 【偏离和弦】 on `attacker_id` using the newly updated `hyper_value`
    ///   (NEVER dynamically updated later when `hyper_value` changes; only refreshes when `attacker_id` triggers again!)
    /// - Grants Astra Talent 【切分音】 (+1 stack; +2 on Basic Attack via A6) BEFORE battle attack damage lands
    ///   (Ellen Technique Maze attack adds 1 stack after its hit so #3 matches real-game 12884 and #13 reaches 8 stacks)
    /// - Refreshes dynamic buffs (e.g. 切分音 layers, Ellen A2, Fever DEF ignore) without touching existing 【偏离和弦】 snapshots.
    pub fn on_ally_attack_start(
        &mut self,
        log: &mut ActionLog,
        attacker_id: &str,
        skill_type: SkillType,
        can_trigger_e2: bool,
    ) {
        self.robins_on_ally_attack(attacker_id, can_trigger_e2, log);
        self.gear_on_attack_start(attacker_id, skill_type, log);
        if skill_type != SkillType::Technique {
            let stacks = self.astra_on_ally_attack(skill_type.is_basic_attack());
            log.notes.push(format!("切分音({}层)", stacks));
        }
        self.refresh_dynamic_buffs();
    }

    /// Unified post-attack hooks (`05 a2 01` `OnAnyEntityAfterAttack` / `05 c0 01` `OnAnyEntityAfterUseSkill` — fires AFTER hit damage lands):
    /// 1. Astra Ult Field: FIRST E1 24% True Damage, SECOND 40% ATK Quantum Additional Damage
    /// 2. Ellen Talent 邦布帮帮 (+1 咬合力 on ally Normal/Skill/Ultra attack, NOT Ellen 冰海潜游式)
    /// 3. RobinS Servant hyper-value threshold check (6 -> 啾米, 12 -> 派丁 + Fever!)
    pub fn on_ally_attack_finished(
        &mut self,
        log: &mut ActionLog,
        attacker_id: &str,
        skill_type: SkillType,
        is_ellen_enhanced_normal: bool,
        is_summon_or_servant: bool,
        triggers_ellen_talent: bool,
    ) {
        // 0a. Quantum Entanglement stacking (+1 stack per attack on an already-entangled enemy, max 5)
        let ent_hits = self.cur_attack_entangle_eligible_mask & self.cur_attack_hit_enemy_mask;
        if ent_hits != 0 {
            for idx in 0..self.enemies.len() {
                if (ent_hits & (1u32 << idx)) != 0 {
                    let mut bumped_stacks = None;
                    if let Some((_, ref mut stacks)) = self.enemies[idx].entanglement_by {
                        if *stacks < 5 {
                            *stacks += 1;
                            bumped_stacks = Some(*stacks);
                        }
                    }
                    if let Some(ns) = bumped_stacks {
                        log.notes.push(format!("{} 纠缠叠层 -> {}层", self.enemies[idx].name, ns));
                    }
                }
            }
        }

        // 0b. Consume 【焕新】 if used during this attack (`OnAfterAttack`), then run post-attack 【侵蚀】 recovery
        //     (`20% * unique_hit_targets` of current erosion_hp; if that clears erosion to 0, grants fresh 【焕新】!)
        let huanxin_owner: Option<&str> = if attacker_id == ID_ROBINS_SERVANT {
            Some(ID_ROBINS_SERVANT)
        } else if !is_summon_or_servant {
            Some(attacker_id)
        } else {
            None
        };
        if let Some(owner) = huanxin_owner {
            if self.cur_attack_huanxin_used {
                self.ally_huanxin.insert(owner.to_string(), false);
                self.cur_attack_huanxin_used = false;
                log.notes.push("消耗【焕新】(+50%增伤)".to_string());
            }
            let hit_cnt = self.cur_attack_hit_enemy_mask.count_ones();
            let cur_er = self.ally_erosion(owner);
            if hit_cnt > 0 && cur_er > 1e-9 {
                let pct = (0.20 * (hit_cnt as f64)).min(1.0);
                let heal_amt = cur_er * pct;
                self.apply_ally_heal(owner, heal_amt, log);
            }
        } else {
            self.cur_attack_huanxin_used = false;
        }

        // 1. Astra Ult Field (E1 True DMG FIRST, then 40% ATK Quantum Additional DMG)
        if !is_summon_or_servant && skill_type.is_basic_attack() {
            self.astra_on_after_ally_basic_attack(log);
        }

        // 2. Ellen Talent 邦布帮帮
        if triggers_ellen_talent && !is_ellen_enhanced_normal {
            self.ellen_gain_charge(1, log, "邦布帮帮");
        }

        // 3. Post-attack Lightcone triggers (LC 20012 轮契, LC 21004 记忆中的模样, LC 21048 梦的蒙太奇)
        if !is_summon_or_servant {
            self.gear_on_after_attack(attacker_id, skill_type, log);
        }

        // 4. Refresh dynamic stats (existing 【偏离和弦】 snapshots stay untouched).
        // NOTE: Fever entry (`robins_check_hyper_thresholds`) runs as an `InsertAbility` AFTER
        // `gear_on_after_skill` (`OnAfterUseSkill` e.g. DDD 21018 / Eagle 110 / Relic 127),
        // matching real-HSR `Servant_RobinSServant_00_Skill02_2_InsertAbility_Phase01`!
        self.refresh_dynamic_buffs();
    }

    /// Unified heal event (triggered by Huohuo Skill / Huohuo 禳命 / RobinS Skill):
    /// - Triggers Relic 125 (女武神 4pc) if healer is Huohuo and target != Huohuo
    /// - Triggers RobinS A4 (即兴蓝调 -> 12 stacks) if target is RobinS or Servant and healer != target
    /// - Triggers RobinS Passive (+1 气氛值, once per turn per healer)
    pub fn on_heal_event(&mut self, healer_id: &str, target_id: &str, log: &mut ActionLog) {
        // Relic 125 on Huohuo
        if healer_id == ID_HUOHUO && target_id != ID_HUOHUO {
            self.gear_on_huohuo_heal_ally(log);
        }
        // RobinS A4: when RobinS or Servant is healed by a teammate
        if (target_id == ID_ROBINS || target_id == ID_ROBINS_SERVANT) && healer_id != ID_ROBINS {
            self.robins_on_received_heal();
        }
        // RobinS Passive: first heal by an ally in any turn grants +1 气氛值
        self.robins_on_ally_heal(healer_id, log);
        self.refresh_dynamic_buffs();
    }

    /// Reset per-turn flags on ANY unit's turn start (for RobinS A4/E2/heal-once-per-turn & LC energy caps).
    pub fn reset_global_per_turn_flags(&mut self) {
        self.robins.a4_used_this_turn = false;
        self.robins.e2_used_this_turn_by.clear();
        self.robins.heal_charge_used_this_turn_by.clear();
        self.lc_attack_energy_used_this_turn.clear();
    }

    pub fn make_log(&self, actor_id: &str, actor_name: &str, action_kind: &str, skill_name: &str, delta_av: f64) -> ActionLog {
        let (e_cur, e_max) = if self.build_opt(actor_id).is_some() {
            (self.energy(actor_id), self.max_energy(actor_id))
        } else {
            (0.0, 0.0)
        };
        ActionLog {
            index: self.logs.len() + 1,
            av: (self.total_av * 100.0).round() / 100.0,
            delta_av: (delta_av * 100.0).round() / 100.0,
            actor_id: actor_id.to_string(),
            actor_name: actor_name.to_string(),
            action_kind: action_kind.to_string(),
            skill_name: skill_name.to_string(),
            sp_before: self.sp,
            sp_after: self.sp,
            energy_before: e_cur,
            energy_after: e_cur,
            energy_max: e_max,
            total_damage: 0.0,
            hits: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub fn finalize_log(&mut self, mut log: ActionLog) {
        log.sp_after = self.sp;
        if self.build_opt(&log.actor_id).is_some() {
            log.energy_after = self.energy(&log.actor_id);
        }
        self.logs.push(log);
    }

    /// Finish the enclosing normal Avatar turn's formal `OnTurnEnd` (`05 28`) after all
    /// post-action Ults AND queued Extra Turns triggered during that turn have completed.
    pub fn finish_pending_turn_end(&mut self) {
        if self.pending_actor.is_some() || self.suspended_normal_actor.is_some() {
            return;
        }
        if !self.turn_action_done && self.pending_turn_end_owner.is_none() {
            return;
        }
        self.turn_action_done = false;
        if let Some(cid) = self.pending_turn_end_owner.take() {
            self.on_avatar_turn_end(&cid);
            self.refresh_dynamic_buffs();
        } else {
            // Extra Turn triggered outside any normal Avatar turn (e.g. after 晴空乐手/鲨牙布)
            self.active_turn_owner = None;
            self.is_extra_turn = false;
            self.pending_actor = None;
        }
    }

    /// Advance by ONE player-interruptible combat turn event:
    /// - Queued Extra Turns (`pending_extra_turns`) execute BEFORE the enclosing normal turn's
    ///   formal `OnTurnEnd` (`05 28`), matching real HSR (Ellen A4 counter & 1-turn TargetTurnEnd buffs
    ///   remain untouched through Astra Zero-Link Extra Turn & Ellen E6 Extra Turn!).
    /// - Once `pending_extra_turns` drains, formal `OnTurnEnd` (`05 28`) fires and then time advances.
    /// - For an Avatar turn (normal or Extra Turn): stops BEFORE player Basic/Skill input (`pending_actor = Some(...)`).
    /// - For a Summon / Memosprite / Enemy (`鲨牙布` / `晴空乐手` / `木桩`): executes that unit's action,
    ///   finishes its turn (`active_turn_owner = None`), and returns `Some((uid, kind))` so AI/Beam Search
    ///   can legally insert Ults during/after that unit's action (after any previous Avatar's `OnTurnEnd`!).
    /// - For a `Countdown` (`Fever倒计时`): resolves seamlessly without creating a fake Ult window, matching real HSR!
    pub fn step_to_next_event(&mut self) -> Option<(String, UnitKind)> {
        if self.finished {
            return None;
        }

        // If there is already a pending player actor waiting for input, return it
        if let Some((ref uid, UnitKind::Avatar)) = self.pending_actor {
            return Some((uid.clone(), UnitKind::Avatar));
        }

        // 1. Run any queued Extra Turns BEFORE resuming a suspended normal turn or formal `OnTurnEnd` (`05 28`)!
        if let Some(extra_uid) = self.pending_extra_turns.first().cloned() {
            self.pending_extra_turns.remove(0);
            self.is_extra_turn = true;
            self.turn_action_done = false;
            self.active_turn_owner = Some(extra_uid.clone());
            self.pending_actor = Some((extra_uid.clone(), UnitKind::Avatar));
            self.reset_global_per_turn_flags();
            self.ensure_ellen_hunt_mark();
            return Some((extra_uid, UnitKind::Avatar));
        }

        // 1b. If a normal turn was preempted before acting by an Extra Turn (e.g., Ellen Q inserted during
        //     Huohuo's turn before Huohuo acts -> Astra Extra Turn ran first), resume the suspended normal actor
        //     WITHOUT re-triggering OnTurnStart or advancing AV!
        if let Some(resumed_uid) = self.suspended_normal_actor.take() {
            self.is_extra_turn = false;
            self.turn_action_done = false;
            self.active_turn_owner = Some(resumed_uid.clone());
            self.pending_turn_end_owner = Some(resumed_uid.clone());
            self.pending_actor = Some((resumed_uid.clone(), UnitKind::Avatar));
            self.reset_global_per_turn_flags();
            self.ensure_ellen_hunt_mark();
            return Some((resumed_uid, UnitKind::Avatar));
        }

        // 2. All post-action Ults and Extra Turns for the enclosing normal turn are done ->
        //    now execute formal `OnTurnEnd` (`05 28`: resets Ellen A4, ticks TargetTurnEnd buffs!)
        self.finish_pending_turn_end();

        // In case `OnTurnEnd` itself queued an Extra Turn (e.g. Ellen E6 without Astra Zero-Link)
        if let Some(extra_uid) = self.pending_extra_turns.first().cloned() {
            self.pending_extra_turns.remove(0);
            self.is_extra_turn = true;
            self.turn_action_done = false;
            self.active_turn_owner = Some(extra_uid.clone());
            self.pending_actor = Some((extra_uid.clone(), UnitKind::Avatar));
            self.reset_global_per_turn_flags();
            self.ensure_ellen_hunt_mark();
            return Some((extra_uid, UnitKind::Avatar));
        }

        for _ in 0..100 {
            let next = match self.queue.peek_next() {
                Some(n) => n.clone(),
                None => {
                    self.finished = true;
                    return None;
                }
            };
            if self.total_av + next.current_av > self.config.max_av + 1e-9 {
                self.total_av = self.config.max_av;
                self.finished = true;
                self.pending_actor = None;
                return None;
            }
            let (uid, kind, dt) = self.queue.advance_time_to_next().unwrap();
            self.total_av += dt;

            match kind {
                UnitKind::Avatar => {
                    self.is_extra_turn = false;
                    self.turn_action_done = false;
                    self.active_turn_owner = Some(uid.clone());
                    self.pending_turn_end_owner = Some(uid.clone());
                    self.pending_actor = Some((uid.clone(), UnitKind::Avatar));
                    self.on_avatar_turn_start(&uid, dt);
                    return Some((uid, UnitKind::Avatar));
                }
                UnitKind::Summon => {
                    // 鲨牙布
                    self.reset_global_per_turn_flags();
                    self.ensure_ellen_hunt_mark();
                    self.ellen_sharkboo_act(dt);
                    self.queue.finish_turn(&uid);
                    return Some((uid, UnitKind::Summon));
                }
                UnitKind::Memosprite => {
                    // 晴空乐手: ticks Servant buffs and triggers Enhanced Huohuo 【禳命】 (AllTeamMemberWithUnselectable)!
                    self.active_turn_owner = Some(ID_ROBINS_SERVANT.to_string());
                    self.reset_global_per_turn_flags();
                    self.ensure_ellen_hunt_mark();
                    let _ = self.buffs.tick_turn_start(ID_ROBINS_SERVANT);
                    self.gear_on_servant_turn_start();
                    self.huohuo_trigger_divine_provision(ID_ROBINS_SERVANT, "回合开始");
                    self.refresh_dynamic_buffs();
                    self.robins_servant_act(dt);
                    let _ = self.buffs.tick_turn_end(ID_ROBINS_SERVANT);
                    self.active_turn_owner = None;
                    self.refresh_dynamic_buffs();
                    self.queue.finish_turn(&uid);
                    return Some((uid, UnitKind::Memosprite));
                }
                UnitKind::Countdown => {
                    // Fever 倒计时 (140 SPD): resolves automatically with no player Ult window in real HSR
                    self.reset_global_per_turn_flags();
                    self.robins_countdown_act(dt);
                    self.queue.finish_turn(&uid);
                    continue;
                }
                UnitKind::Enemy => {
                    self.reset_global_per_turn_flags();
                    self.enemy_act(&uid, dt);
                    self.queue.finish_turn(&uid);
                    return Some((uid, UnitKind::Enemy));
                }
            }
        }
        self.finished = true;
        None
    }

    /// Advance simulation until the next interactive Avatar turn (automatically resolving
    /// Sharkboo, RobinS Servant, Fever Countdown, and Dummy turns along the way!).
    /// Returns `Some(actor_id)` if a character turn is ready for input, or `None` if `max_av` reached.
    pub fn advance_to_next_player_turn(&mut self) -> Option<String> {
        for _ in 0..500 {
            let (uid, kind) = self.step_to_next_event()?;
            if kind == UnitKind::Avatar {
                return Some(uid);
            }
        }
        self.finished = true;
        None
    }

    fn on_avatar_turn_start(&mut self, cid: &str, _dt: f64) {
        self.reset_global_per_turn_flags();
        self.ensure_ellen_hunt_mark();

        // 1. Tick TurnStart buffs (SourceTurnStart for caster, TargetTurnStart for target)
        let expired = self.buffs.tick_turn_start(cid);
        if !expired.is_empty() {
            self.refresh_dynamic_buffs();
        }

        // 2. Character & Gear TurnStart hooks
        // Huohuo LC 21021 (等价交换) & Relic 125 flag reset
        if cid == ID_HUOHUO {
            self.huohuo.relic_125_used_this_turn = false;
            self.gear_on_huohuo_turn_start();
        }

        // Ellen E1 (+4 咬合力 at turn start)
        if cid == ID_ELLEN {
            self.ellen_on_turn_start();
        }

        // Huohuo Talent 【禳命】 triggers on ally turn start!
        self.huohuo_trigger_divine_provision(cid, "回合开始");

        self.refresh_dynamic_buffs();
    }

    fn on_avatar_turn_end(&mut self, cid: &str) {
        // Formal `OnTurnEnd` (`05 28`) for the enclosing normal turn owner `cid`
        // (called only when `pending_turn_end_owner` was set by a normal turn, AFTER all Extra Turns drain!).
        if cid == ID_ELLEN {
            self.ellen.a4_pull_count_this_cycle = 0;
        }
        // Tick TargetTurnEnd buffs (note: `queue.finish_turn(cid)` already reset AV right after E/A;
        // `refresh_dynamic_buffs()` rescales `current_av` if any TurnEnd SPD buff expired here!)
        let _ = self.buffs.tick_turn_end(cid);
        self.refresh_dynamic_buffs();

        self.active_turn_owner = None;
        self.is_extra_turn = false;
        self.pending_actor = None;

        // Check Ellen E6 extra turn if applicable (e.g. without Astra Zero-Link)
        if cid == ID_ELLEN {
            self.ellen_try_e6_extra_turn();
        }
    }

    /// Execute the pending player's chosen action (Basic or Skill).
    pub fn execute_player_action(&mut self, choice: ActionChoice) -> Result<(), String> {
        let (cid, kind) = self
            .pending_actor
            .clone()
            .ok_or_else(|| "当前没有等待行动的角色".to_string())?;
        if kind != UnitKind::Avatar {
            return Err("当前行动单位不是我方角色".to_string());
        }

        // Fallback to Basic if Skill requested with 0 SP
        let actual_choice = if choice == ActionChoice::Skill && self.sp <= 0 {
            ActionChoice::Basic
        } else {
            choice
        };

        self.in_normal_turn_action = !self.is_extra_turn;
        match cid.as_str() {
            ID_ELLEN => self.ellen_act(actual_choice),
            ID_ASTRA => self.astra_act(actual_choice),
            ID_ROBINS => self.robins_act(actual_choice),
            ID_HUOHUO => self.huohuo_act(actual_choice),
            _ => {}
        }
        self.in_normal_turn_action = false;
        self.robins.currently_using_skill = None;
        self.pending_actor = None;
        self.refresh_dynamic_buffs();

        // Exact real-HSR split between Action Completion and formal `OnTurnEnd` (`05 28`):
        // 1) Immediately reset the actor's action value (`queue.finish_turn`) and consume any
        //    `pending_self_advance` buffered during the normal turn's main action (e.g. Ellen E1 25%),
        //    so post-action Ults at ΔAV=0 (Eagle 4pc / DDD / RobinS Q) and Extra Turn E1 advances act on the reset `current_av`!
        // 2) Record `pending_turn_end_owner = Some(cid)` for normal turns and defer formal `OnTurnEnd`
        //    (`05 28`) until all post-action Ults AND queued Extra Turns have finished!
        if !self.is_extra_turn {
            self.queue.finish_turn(&cid);
            self.pending_turn_end_owner = Some(cid);
        }
        self.turn_action_done = true;
        Ok(())
    }

    /// Insert an Ultimate for `cid` at current AV (does NOT consume turn or advance AV!).
    pub fn execute_ultimate(&mut self, cid: &str, target_ally_override: Option<&str>) -> Result<(), String> {
        if !self.can_cast_ult(cid) {
            return Err(format!("角色 {} 能量不足，无法施放终结技", cid));
        }
        self.ensure_ellen_hunt_mark();

        // Spend Ult energy (RobinS E6 can store 2 charges -> subtract base max_energy)
        let cost = self.build(cid).max_energy;
        let new_e = (self.energy(cid) - cost).max(0.0);
        self.energies.insert(cid.to_string(), new_e);

        // Huohuo 【禳命】 triggers on ally Ultimate cast!
        self.huohuo_trigger_divine_provision(cid, "终结技");

        match cid {
            ID_ELLEN => self.ellen_cast_ult(),
            ID_ASTRA => self.astra_cast_ult(),
            ID_ROBINS => self.robins_cast_ult(target_ally_override),
            ID_HUOHUO => self.huohuo_cast_ult(),
            _ => {}
        }
        self.robins.currently_using_skill = None;

        // If an Ultimate inserted BEFORE an unacted normal turn's action queued an Extra Turn
        // (e.g. Ellen Q -> Astra Extra Turn, or Ellen E6 Extra Turn), suspend the normal actor
        // so all queued Extra Turns execute FIRST before returning control to the normal actor!
        if !self.is_extra_turn && !self.pending_extra_turns.is_empty() {
            if let Some((uid, UnitKind::Avatar)) = self.pending_actor.take() {
                self.suspended_normal_actor = Some(uid);
            }
        }

        self.refresh_dynamic_buffs();
        Ok(())
    }

    fn finish_enemy_turn_debuffs(&mut self, idx: usize, enemy_id: &str) {
        if self.enemies[idx].atk_down_turns > 0 {
            self.enemies[idx].atk_down_turns -= 1;
        }
        if self.enemies[idx].imprisoned_spd_down {
            self.enemies[idx].imprisoned_spd_down = false;
            let base_spd = self.enemies[idx].speed;
            self.queue.update_speed(enemy_id, base_spd);
        }
    }

    fn settle_break_dot_list(
        &mut self,
        log: &mut ActionLog,
        idx: usize,
        entries: Vec<crate::enemy::BreakDotEntry>,
        element: Element,
        skill_name: &str,
        base_label: &'static str,
        coeff_per_stack: f64,
        scale_by_toughness: bool,
    ) -> Vec<crate::enemy::BreakDotEntry> {
        let max_t_mult = if scale_by_toughness {
            self.enemies[idx].max_toughness / 40.0 + 0.5
        } else {
            1.0
        };
        let mut next = Vec::with_capacity(entries.len());
        for mut e in entries {
            let st = self.final_stats(&e.caster_id);
            let cname = self.build(&e.caster_id).name.clone();
            let base_val =
                crate::damage::BREAK_BASE_COEFF_LV80 * coeff_per_stack * (e.stacks as f64) * max_t_mult;
            self.apply_hit(
                log,
                &e.caster_id,
                &cname,
                &e.caster_id,
                idx,
                skill_name,
                SkillType::Additional,
                DamageType::Dot,
                element,
                &st,
                base_label,
                base_val,
                1.0,
                Some(base_val),
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                format!("击破{}({}层)", skill_name, e.stacks),
            );
            if e.remaining_turns > 1 {
                e.remaining_turns -= 1;
                next.push(e);
            }
        }
        next
    }

    fn enemy_act(&mut self, enemy_id: &str, dt: f64) {
        let idx = match self.enemies.iter().position(|e| e.unit_id == enemy_id) {
            Some(i) => i,
            None => return,
        };
        let ename = self.enemies[idx].name.clone();
        let preset = self.enemies[idx].preset;
        let skill_title = match preset {
            EnemyPreset::BlackTideArcher4032050 => "恶潮飞矢",
            EnemyPreset::Dummy => "木桩空过回合",
        };
        let mut log = self.make_log(enemy_id, &ename, "enemy", skill_title, dt);

        // 1. Settle Break DoTs at Turn Start BEFORE toughness recovery (broken Turn-1 gets 1.0 reduction; Turn-2 gets 0.9)
        let ws = std::mem::take(&mut self.enemies[idx].wind_shear_entries);
        if !ws.is_empty() {
            self.enemies[idx].wind_shear_entries = self.settle_break_dot_list(
                &mut log,
                idx,
                ws,
                Element::Wind,
                "风化伤害",
                "风化基础",
                1.0,
                false,
            );
        }
        let bl = std::mem::take(&mut self.enemies[idx].bleed_entries);
        if !bl.is_empty() {
            self.enemies[idx].bleed_entries = self.settle_break_dot_list(
                &mut log,
                idx,
                bl,
                Element::Physical,
                "裂伤伤害",
                "裂伤基础",
                2.0,
                true,
            );
        }
        let bn = std::mem::take(&mut self.enemies[idx].burn_entries);
        if !bn.is_empty() {
            self.enemies[idx].burn_entries = self.settle_break_dot_list(
                &mut log,
                idx,
                bn,
                Element::Fire,
                "灼烧伤害",
                "灼烧基础",
                1.0,
                false,
            );
        }
        let sh = std::mem::take(&mut self.enemies[idx].shock_entries);
        if !sh.is_empty() {
            self.enemies[idx].shock_entries = self.settle_break_dot_list(
                &mut log,
                idx,
                sh,
                Element::Thunder,
                "触电伤害",
                "触电基础",
                2.0,
                false,
            );
        }

        // 2. Ice Break 【冻结】: settle Freeze Additional DMG (`1.0 * BREAK_BASE * (1+BE)`, NO toughness mult, broken 1.0),
        //    skip toughness recovery & attack, advance enemy by 50% (HSR Freeze rule!)
        if let Some(caster_id) = self.enemies[idx].frozen_by.take() {
            let st = self.final_stats(&caster_id);
            let cname = self.build(&caster_id).name.clone();
            let base_freeze = crate::damage::BREAK_BASE_COEFF_LV80 * 1.0;
            self.apply_hit(
                &mut log,
                &caster_id,
                &cname,
                &caster_id,
                idx,
                "冻结附加伤害",
                SkillType::Additional,
                DamageType::Dot,
                Element::Ice,
                &st,
                "冻结基础",
                base_freeze,
                1.0,
                Some(base_freeze),
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                "冰弱点击破冻结结算".to_string(),
            );
            log.skill_name = "冻结跳过行动".to_string();
            log.notes.push("冻结跳过攻击与韧性恢复，行动提前50%".to_string());
            self.finish_enemy_turn_debuffs(idx, enemy_id);
            self.queue.apply_advance(enemy_id, 0.50, true);
            self.finalize_log(log);
            return;
        }

        // 3. Quantum Break 【纠缠】: settle Entanglement Additional DMG BEFORE toughness recovery (broken 1.0 reduction!)
        if let Some((caster_id, stacks)) = self.enemies[idx].entanglement_by.take() {
            let st = self.final_stats(&caster_id);
            let cname = self.build(&caster_id).name.clone();
            let max_t_mult = self.enemies[idx].max_toughness / 40.0 + 0.5;
            let base_ent =
                crate::damage::BREAK_BASE_COEFF_LV80 * 0.6 * (stacks as f64) * max_t_mult;
            self.apply_hit(
                &mut log,
                &caster_id,
                &cname,
                &caster_id,
                idx,
                "纠缠附加伤害",
                SkillType::Additional,
                DamageType::Dot,
                Element::Quantum,
                &st,
                "纠缠基础",
                base_ent,
                1.0,
                Some(base_ent),
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                false,
                false,
                format!("量子纠缠{}层", stacks),
            );
        }

        // 4. Recover toughness on normal (non-frozen) turn start
        if self.enemies[idx].is_broken {
            self.enemies[idx].recover_toughness();
            log.notes.push("韧性恢复".to_string());
        }

        // 5. Monster 4032050 【黑潮朽弓】: Skill01 【恶潮飞矢】 AoE Physical attack on all 4 avatars + on-field 晴空乐手
        //    - Base damage: `base_atk * (0.75 if atk_down else 1.0) * 2.5` mitigated by ally DEF `def_denom / (ally_def + def_denom)`
        //    - 50% of HP lost converts to 【侵蚀】 (`TransferRatio = 0.5`)
        //    - All 4 avatars receive `10.0 * (1 + ERR)` hit energy (`SPHitBase = 10.0`)
        if preset == EnemyPreset::BlackTideArcher4032050 {
            let atk_down = self.enemies[idx].atk_down_turns > 0;
            let atk_mult = if atk_down { 0.75 } else { 1.0 };
            let raw_dmg = self.enemies[idx].base_atk * atk_mult * 2.5;
            let def_denom = 200.0 + 10.0 * (self.enemies[idx].level as f64);

            let mut hit_targets: Vec<String> = self.char_ids();
            if self.robins.servant_alive {
                hit_targets.push(ID_ROBINS_SERVANT.to_string());
            }

            let mut dmg_parts = Vec::with_capacity(hit_targets.len());
            let mut e_parts = Vec::with_capacity(4);
            for tid in &hit_targets {
                let ally_def = if tid == ID_ROBINS_SERVANT {
                    self.servant_stats().defense
                } else {
                    self.final_stats(tid).defense
                };
                let def_mult = def_denom / (ally_def + def_denom);
                let taken = raw_dmg * def_mult;
                let hp_before = self.ally_hp(tid);
                let hp_after = (hp_before - taken).max(1.0);
                let actual_lost = (hp_before - hp_after).max(0.0);
                self.ally_hp.insert(tid.clone(), hp_after);

                let max_hp = self.ally_max_hp(tid);
                let er_add = actual_lost * 0.5;
                let new_er = (self.ally_erosion(tid) + er_add).min((max_hp - hp_after).max(0.0));
                self.ally_erosion.insert(tid.clone(), new_er);

                let name = self.ally_display_name(tid);
                dmg_parts.push(format!("{}-{:.0}(侵蚀{:.0})", name, actual_lost, new_er));
                if tid != ID_ROBINS_SERVANT {
                    let eg = self.add_energy(tid, 10.0, false);
                    e_parts.push(format!("{}+{:.2}", name, eg));
                }
            }
            log.notes.push(format!(
                "群攻{}: {}",
                if atk_down { "(藿藿秘技-25%攻)" } else { "" },
                dmg_parts.join(" / ")
            ));
            log.notes.push(format!("受击回能(10×充能): {}", e_parts.join(" / ")));
            self.refresh_dynamic_buffs();
        }

        // 6. Enemy turn end debuff ticks
        self.finish_enemy_turn_debuffs(idx, enemy_id);
        self.finalize_log(log);
    }

    pub fn build_report(&self) -> SimReport {
        let total = self.total_damage;
        let denom_av = if self.total_av > 1e-6 {
            self.total_av
        } else {
            self.config.max_av.max(1.0)
        };
        let mut chars = Vec::new();
        for b in &self.builds {
            let dmg = self.damage_by_char.get(&b.char_id).copied().unwrap_or(0.0);
            let share = if total > 0.0 { dmg / total } else { 0.0 };
            let cur_panel = self.final_stats(&b.char_id);
            let active_buffs = self
                .buffs
                .list_for(&b.char_id)
                .into_iter()
                .map(|bf| BuffView {
                    key: bf.key.clone(),
                    name: bf.name.clone(),
                    source_id: bf.source_id.clone(),
                    remaining_turns: bf.remaining_turns,
                    stacks: bf.stacks,
                    permanent: bf.tick_kind == BuffTickKind::Permanent,
                })
                .collect();
            chars.push(CharSummary {
                char_id: b.char_id.clone(),
                name: b.name.clone(),
                level: b.level,
                rank: b.rank,
                enhanced_id: b.enhanced_id,
                lightcone_id: b.lightcone_id.clone(),
                lightcone: if b.lightcone_id.is_empty() {
                    b.lightcone_name.clone()
                } else {
                    format!("{} (Lv{} S{})", b.lightcone_name, b.lightcone_level, b.lightcone_rank)
                },
                lightcone_level: b.lightcone_level,
                lightcone_rank: b.lightcone_rank,
                skill_levels: b.skill_levels.clone(),
                relic_sets: b.relic_sets.clone(),
                relic_set_names: b.relic_set_names.clone(),
                relic_pieces: b.relic_pieces.clone(),
                total_damage: dmg,
                damage_share: share,
                dps_per_av: dmg / denom_av,
                out_of_combat_panel: b.out_of_combat_panel.clone(),
                current_panel: cur_panel,
                energy: self.energy(&b.char_id),
                max_energy: self.max_energy(&b.char_id),
                ult_ready: self.can_cast_ult(&b.char_id),
                current_hp: self.ally_hp(&b.char_id),
                max_hp: self.ally_max_hp(&b.char_id),
                erosion_hp: self.ally_erosion(&b.char_id),
                has_huanxin: self.ally_has_huanxin(&b.char_id),
                active_buffs,
            });
        }
        SimReport {
            config: self.config.clone(),
            total_av: (self.total_av * 100.0).round() / 100.0,
            max_av: self.config.max_av,
            finished: self.finished,
            sp: self.sp,
            total_damage: total,
            dpav: total / denom_av,
            gold: calculate_gold_from_builds(&self.builds),
            characters: chars,
            enemies: self.enemies.clone(),
            queue: self.queue.sorted_snapshot(),
            pending_actor: self.pending_actor.clone(),
            can_undo: !self.history.is_empty(),
            ellen: self.ellen.clone(),
            robins: self.robins.clone(),
            servant_hp: if self.robins.servant_alive {
                self.ally_hp(ID_ROBINS_SERVANT)
            } else {
                0.0
            },
            servant_max_hp: if self.robins.servant_alive {
                self.ally_max_hp(ID_ROBINS_SERVANT)
            } else {
                0.0
            },
            servant_erosion_hp: if self.robins.servant_alive {
                self.ally_erosion(ID_ROBINS_SERVANT)
            } else {
                0.0
            },
            servant_has_huanxin: self.robins.servant_alive && self.ally_has_huanxin(ID_ROBINS_SERVANT),
            logs: self.logs.clone(),
        }
    }
}
