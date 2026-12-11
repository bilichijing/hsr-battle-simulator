use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Element {
    Physical,
    Fire,
    Ice,
    Thunder,
    Wind,
    Quantum,
    Imaginary,
}

impl Element {
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "Physical" => Some(Self::Physical),
            "Fire" => Some(Self::Fire),
            "Ice" => Some(Self::Ice),
            "Thunder" => Some(Self::Thunder),
            "Wind" => Some(Self::Wind),
            "Quantum" => Some(Self::Quantum),
            "Imaginary" => Some(Self::Imaginary),
            _ => None,
        }
    }

    pub fn zh_name(&self) -> &'static str {
        match self {
            Self::Physical => "物理",
            Self::Fire => "火",
            Self::Ice => "冰",
            Self::Thunder => "雷",
            Self::Wind => "风",
            Self::Quantum => "量子",
            Self::Imaginary => "虚数",
        }
    }

    pub fn break_multiplier(&self) -> f64 {
        match self {
            Self::Physical | Self::Fire => 2.0,
            Self::Wind => 1.5,
            Self::Ice | Self::Thunder => 1.0,
            Self::Quantum | Self::Imaginary => 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Path {
    Knight,
    Warrior,
    Mage,
    Warlock,
    Shaman,
    Priest,
    Rogue,
    Memory,
    Elation,
}

impl Path {
    pub fn from_str_default(s: &str) -> Self {
        match s {
            "Knight" => Self::Knight,
            "Warrior" => Self::Warrior,
            "Mage" => Self::Mage,
            "Warlock" => Self::Warlock,
            "Shaman" => Self::Shaman,
            "Priest" => Self::Priest,
            "Rogue" => Self::Rogue,
            "Memory" => Self::Memory,
            "Elation" => Self::Elation,
            _ => Self::Warrior,
        }
    }

    pub fn zh_name(&self) -> &'static str {
        match self {
            Self::Knight => "存护",
            Self::Warrior => "毁灭",
            Self::Mage => "智识",
            Self::Warlock => "虚无",
            Self::Shaman => "同谐",
            Self::Priest => "丰饶",
            Self::Rogue => "巡猎",
            Self::Memory => "记忆",
            Self::Elation => "欢愉",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillType {
    Normal,
    EnhancedNormal,
    Skill,
    Ultra,
    FollowUp,
    MemospriteSkill,
    Technique,
    Additional,
}

impl SkillType {
    pub fn is_basic_attack(&self) -> bool {
        matches!(self, Self::Normal | Self::EnhancedNormal)
    }

    pub fn zh_name(&self) -> &'static str {
        match self {
            Self::Normal => "普攻",
            Self::EnhancedNormal => "强化普攻",
            Self::Skill => "战技",
            Self::Ultra => "终结技",
            Self::FollowUp => "追加攻击",
            Self::MemospriteSkill => "忆灵技",
            Self::Technique => "秘技",
            Self::Additional => "附加伤害",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageType {
    Normal,
    Break,
    SuperBreak,
    Dot,
    Elation,
    True,
}

impl DamageType {
    pub fn zh_name(&self) -> &'static str {
        match self {
            Self::Normal => "常规",
            Self::Break => "击破",
            Self::SuperBreak => "超击破",
            Self::Dot => "持续",
            Self::Elation => "欢愉",
            Self::True => "真实",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CritMode {
    Expected,
    AlwaysCrit,
    SeededRandom,
}

impl Default for CritMode {
    fn default() -> Self {
        Self::Expected
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "priority")]
pub enum QpqMode {
    PriorityList(Vec<String>),
    LowestEnergyRatio,
    SeededRandom,
}

impl Default for QpqMode {
    fn default() -> Self {
        Self::PriorityList(vec![
            "1514".to_string(),
            "1515".to_string(),
            "1512".to_string(),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionChoice {
    Basic,
    Skill,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiPolicy {
    /// Hold Ult during caster's own active turn (before acting) if caster has DDD(21018) or Eagle 4pc(110)
    pub hold_adv_ult_on_own_turn: bool,
    /// Cast Huohuo Skill when it immediately fills Huohuo's Ult while Basic would fall short
    pub huohuo_skill_to_cap_ult: bool,
    /// Minimum SP to cast Huohuo Skill even when 禳命 is active (1..=5, 99=only refresh when missing)
    pub huohuo_skill_sp_min: i32,
    /// Prefer Huohuo Basic if Astra 切分音 < this value (0 = disabled)
    pub huohuo_basic_if_notes_below: u32,
    /// Minimum target AV before RobinS fires Ult (avoid wasting 100% pull when target is about to act)
    pub robins_ult_min_target_av: f64,
    /// Hold Astra Ult if Ellen is within this AV of acting (avoid wasting DDD 24% pull)
    pub astra_ddd_hold_ellen_av: f64,
    /// Max AV to hold Astra Ult waiting for RobinS to summon Betsy
    pub astra_wait_betsy_max_av: f64,
    /// Hold Huohuo Ult if Ellen & Astra are both within this margin of max energy (0 = don't hold)
    pub huohuo_avoid_overcap_margin: f64,
    /// Require Astra Ult Field (or near end) before Ellen Ults
    pub ellen_ult_wait_astra_field: bool,
    /// Hold Astra/Ellen Ult until Fever starts (up to this AV; 0 = disabled)
    pub wait_fever_max_av: f64,
    /// If Ellen & Huohuo Ults are both ready and Ellen is near full energy, cast Ellen Ult first
    pub ellen_ult_before_huohuo_if_full: bool,
    /// Cast RobinS Ult BEFORE Astra/Ellen Ult when ready and target AV >= min_target_av
    pub robins_ult_before_dps: bool,
    /// Allow RobinS Ult to target Astra when Astra is near Ult and does NOT hold DDD
    pub robins_ult_target_astra_if_no_ddd: bool,
    /// Cast RobinS Skill even after Fever (if RobinS exits Fever)
    pub robins_skill_sp_min: i32,
    /// Fire all ready Ults unconditionally when remaining AV <= this value
    pub end_dump_av: f64,
}

impl Default for AiPolicy {
    fn default() -> Self {
        Self {
            hold_adv_ult_on_own_turn: true,
            huohuo_skill_to_cap_ult: true,
            huohuo_skill_sp_min: 4,
            huohuo_basic_if_notes_below: 0,
            robins_ult_min_target_av: 15.0,
            astra_ddd_hold_ellen_av: 0.0,
            astra_wait_betsy_max_av: 55.0,
            huohuo_avoid_overcap_margin: 0.0,
            ellen_ult_wait_astra_field: true,
            wait_fever_max_av: 0.0,
            ellen_ult_before_huohuo_if_full: false,
            robins_ult_before_dps: false,
            robins_ult_target_astra_if_no_ddd: false,
            robins_skill_sp_min: 2,
            end_dump_av: 15.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyPreset {
    /// 黑潮朽弓 (MonsterID 4032050 / Monster_W4_Shooter_01, 普通怪, Lv95 204.6速, 30韧性, 物理/冰/量子弱点)
    #[serde(alias = "4032050", alias = "blacktide_4032050", alias = "black_tide_archer_4032050")]
    BlackTideArcher4032050,
    /// 旧版无交互木桩 (300韧性, 0速, 全弱点)
    #[serde(alias = "dummy")]
    Dummy,
}

impl EnemyPreset {
    /// Used as serde field default so legacy `rotations/*.json` without `enemy_preset` deserialize as `Dummy`.
    pub fn legacy_dummy() -> Self {
        Self::Dummy
    }

    pub fn from_cli_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "4032050" | "blacktide" | "blacktide4032050" | "blacktide_4032050" | "blacktidearcher4032050" => {
                Some(Self::BlackTideArcher4032050)
            }
            "dummy" | "0" => Some(Self::Dummy),
            _ => None,
        }
    }

    pub fn zh_name(&self) -> &'static str {
        match self {
            Self::BlackTideArcher4032050 => "黑潮朽弓(4032050)",
            Self::Dummy => "无交互木桩",
        }
    }
}

impl Default for EnemyPreset {
    fn default() -> Self {
        Self::BlackTideArcher4032050
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SimConfig {
    pub max_av: f64,
    #[serde(default = "EnemyPreset::legacy_dummy")]
    pub enemy_preset: EnemyPreset,
    pub enemy_count: usize,
    pub enemy_level: u32,
    pub enemy_toughness: f64,
    pub enemy_speed: f64,
    pub all_weakness: bool,
    pub non_weak_resistance: f64,
    pub use_techniques: bool,
    pub crit_mode: CritMode,
    pub qpq_mode: QpqMode,
    pub rng_seed: u64,
    /// Optional eidolon overrides { char_id -> rank 0..6 }
    pub rank_overrides: BTreeMap<String, u32>,
    /// Target for RobinS Ult (default "1514" Ellen)
    pub robins_ult_target: String,
    /// Auto-combat AI policy parameters
    pub ai_policy: AiPolicy,
}

impl SimConfig {
    /// Legacy non-interactive dummy preset (300 toughness, 0 speed, all weakness).
    pub fn dummy_preset() -> Self {
        Self {
            max_av: 300.0,
            enemy_preset: EnemyPreset::Dummy,
            enemy_count: 1,
            enemy_level: 95,
            enemy_toughness: 300.0,
            enemy_speed: 0.0,
            all_weakness: true,
            non_weak_resistance: 0.20,
            use_techniques: true,
            crit_mode: CritMode::Expected,
            qpq_mode: QpqMode::default(),
            rng_seed: 42,
            rank_overrides: BTreeMap::new(),
            robins_ult_target: "1514".to_string(),
            ai_policy: AiPolicy::default(),
        }
    }

    /// Apply default stats (toughness, speed, weakness) for the chosen enemy preset.
    pub fn apply_enemy_preset(&mut self, preset: EnemyPreset) {
        self.enemy_preset = preset;
        match preset {
            EnemyPreset::BlackTideArcher4032050 => {
                self.enemy_toughness = 30.0;
                self.enemy_speed = 204.6;
                self.all_weakness = false;
                self.non_weak_resistance = 0.20;
            }
            EnemyPreset::Dummy => {
                self.enemy_toughness = 300.0;
                self.enemy_speed = 0.0;
                self.all_weakness = true;
                self.non_weak_resistance = 0.20;
            }
        }
    }
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            max_av: 300.0,
            enemy_preset: EnemyPreset::BlackTideArcher4032050,
            enemy_count: 1,
            enemy_level: 95,
            enemy_toughness: 30.0,
            enemy_speed: 204.6,
            all_weakness: false,
            non_weak_resistance: 0.20,
            use_techniques: true,
            crit_mode: CritMode::Expected,
            qpq_mode: QpqMode::default(),
            rng_seed: 42,
            rank_overrides: BTreeMap::new(),
            robins_ult_target: "1514".to_string(),
            ai_policy: AiPolicy::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamageBreakdown {
    pub damage_type: DamageType,
    pub element: Element,
    pub base_stat_label: String,
    pub base_stat_value: f64,
    pub skill_multiplier: f64,
    pub base_value: f64,
    pub dmg_bonus_total: f64,
    pub dmg_zone: f64,
    pub vuln_total: f64,
    pub vuln_zone: f64,
    pub def_ignore: f64,
    pub def_reduce: f64,
    pub def_zone: f64,
    pub res_base: f64,
    pub res_pen: f64,
    pub res_zone: f64,
    pub reduction_zone: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub crit_zone: f64,
    pub break_effect_zone: f64,
    pub final_damage: f64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamageRecord {
    pub source_id: String,
    pub source_name: String,
    pub attributed_char_id: String,
    pub target_id: String,
    pub skill_name: String,
    pub skill_type: SkillType,
    pub damage_type: DamageType,
    pub element: Element,
    pub damage: f64,
    pub breakdown: DamageBreakdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionLog {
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
    pub hits: Vec<DamageRecord>,
    pub notes: Vec<String>,
}

/// Simple deterministic PRNG (xorshift64*) for reproducible random bounces / QPQ / crit rolls.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimpleRng {
    pub state: u64,
}

impl SimpleRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E3779B97F4A7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    pub fn gen_range(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            0
        } else {
            (self.next_u64() as usize) % upper
        }
    }
}
