use crate::stats::{BaseStats, FinalStats, StatBonus};
use crate::types::{Element, Path};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path as FsPath;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameData {
    pub version: String,
    pub characters: BTreeMap<String, CharStatic>,
    pub lightcones: BTreeMap<String, LightconeStatic>,
    pub relic_sets: BTreeMap<String, RelicSetStatic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharBaseStatsRaw {
    pub hp_base: f64,
    pub atk_base: f64,
    pub def_base: f64,
    pub spd_base: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub aggro: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharPromoStatsRaw {
    pub hp_base: f64,
    pub hp_add: f64,
    pub atk_base: f64,
    pub atk_add: f64,
    pub def_base: f64,
    pub def_add: f64,
    pub spd_base: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub aggro: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceNodeStatic {
    pub point_id: String,
    pub anchor: String,
    pub field: String,
    pub elem: Option<String>,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MajorTraceStatic {
    pub anchor: String,
    pub point_id: String,
    pub name: String,
    pub params: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillStatic {
    pub id: String,
    pub name: String,
    pub skill_type: String,
    pub tag: String,
    pub sp_base: f64,
    pub bp_need: i32,
    pub bp_add: i32,
    pub stance: Vec<f64>,
    pub levels: BTreeMap<String, Vec<f64>>,
}

impl SkillStatic {
    pub fn params_at(&self, lv: u32) -> Vec<f64> {
        if let Some(p) = self.levels.get(&lv.to_string()) {
            return p.clone();
        }
        self.levels
            .iter()
            .filter_map(|(k, v)| k.parse::<u32>().ok().map(|kl| (kl, v)))
            .max_by_key(|(kl, _)| *kl)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoSkillStatic {
    pub id: String,
    pub name: String,
    pub skill_type: String,
    pub tag: String,
    pub sp_base: f64,
    pub stance: Vec<f64>,
    pub levels: BTreeMap<String, Vec<f64>>,
}

impl MemoSkillStatic {
    pub fn params_at(&self, lv: u32) -> Vec<f64> {
        if let Some(p) = self.levels.get(&lv.to_string()) {
            return p.clone();
        }
        self.levels
            .iter()
            .filter_map(|(k, v)| k.parse::<u32>().ok().map(|kl| (kl, v)))
            .max_by_key(|(kl, _)| *kl)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemospriteStatic {
    pub name: String,
    pub skills: BTreeMap<String, MemoSkillStatic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankStatic {
    pub name: String,
    pub params: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharStatic {
    pub id: String,
    pub name: String,
    pub path: String,
    pub element: String,
    pub enhanced_id: u32,
    pub sp_max: f64,
    pub base_stats: CharBaseStatsRaw,
    #[serde(default)]
    pub promo_stats: BTreeMap<String, CharPromoStatsRaw>,
    pub trace_stats: BTreeMap<String, f64>,
    pub trace_elem_dmg: BTreeMap<String, f64>,
    #[serde(default)]
    pub trace_nodes: Vec<TraceNodeStatic>,
    pub major_traces: Vec<MajorTraceStatic>,
    pub skills: BTreeMap<String, SkillStatic>,
    pub memosprite: Option<MemospriteStatic>,
    pub ranks: BTreeMap<String, RankStatic>,
}

impl CharStatic {
    pub fn skill_params(&self, skill_id: &str, lv: u32) -> Vec<f64> {
        self.skills
            .get(skill_id)
            .map(|s| s.params_at(lv))
            .unwrap_or_default()
    }

    pub fn memo_params(&self, skill_id: &str, lv: u32) -> Vec<f64> {
        self.memosprite
            .as_ref()
            .and_then(|m| m.skills.get(skill_id))
            .map(|s| s.params_at(lv))
            .unwrap_or_default()
    }

    pub fn rank_params(&self, rank: u32) -> Vec<f64> {
        self.ranks
            .get(&rank.to_string())
            .map(|r| r.params.clone())
            .unwrap_or_default()
    }

    pub fn trace_params(&self, anchor: &str) -> Vec<f64> {
        self.major_traces
            .iter()
            .find(|t| t.anchor == anchor)
            .map(|t| t.params.clone())
            .unwrap_or_default()
    }

    pub fn base_stats_at(&self, level: u32, promotion: u32) -> BaseStats {
        let lv = level.clamp(1, 80);
        let promo_key = promotion.min(6).to_string();
        if let Some(row) = self.promo_stats.get(&promo_key) {
            let steps = (lv.saturating_sub(1)) as f64;
            return BaseStats {
                hp_base: row.hp_base + row.hp_add * steps,
                atk_base: row.atk_base + row.atk_add * steps,
                def_base: row.def_base + row.def_add * steps,
                spd_base: row.spd_base,
                crit_rate: row.crit_rate,
                crit_dmg: row.crit_dmg,
                energy_max: self.sp_max,
                aggro: row.aggro,
            };
        }
        BaseStats {
            hp_base: self.base_stats.hp_base,
            atk_base: self.base_stats.atk_base,
            def_base: self.base_stats.def_base,
            spd_base: self.base_stats.spd_base,
            crit_rate: self.base_stats.crit_rate,
            crit_dmg: self.base_stats.crit_dmg,
            energy_max: self.sp_max,
            aggro: self.base_stats.aggro,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LcBaseStatsRaw {
    pub hp_base: f64,
    pub atk_base: f64,
    pub def_base: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LcPromoStatsRaw {
    pub hp_base: f64,
    pub hp_add: f64,
    pub atk_base: f64,
    pub atk_add: f64,
    pub def_base: f64,
    pub def_add: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightconeStatic {
    pub id: String,
    pub name: String,
    pub path: String,
    pub base_stats: LcBaseStatsRaw,
    #[serde(default)]
    pub promo_stats: BTreeMap<String, LcPromoStatsRaw>,
    pub refinements: BTreeMap<String, Vec<f64>>,
    pub panel_bonus_spec: Vec<(String, usize)>,
}

impl LightconeStatic {
    pub fn params(&self, rank: u32) -> Vec<f64> {
        self.refinements
            .get(&rank.clamp(1, 5).to_string())
            .cloned()
            .unwrap_or_default()
    }

    pub fn stats_at(&self, level: u32, promotion: u32) -> (f64, f64, f64) {
        let lv = level.clamp(1, 80);
        let pk = promotion.min(6).to_string();
        if let Some(row) = self.promo_stats.get(&pk) {
            let steps = (lv.saturating_sub(1)) as f64;
            return (
                row.hp_base + row.hp_add * steps,
                row.atk_base + row.atk_add * steps,
                row.def_base + row.def_add * steps,
            );
        }
        (
            self.base_stats.hp_base,
            self.base_stats.atk_base,
            self.base_stats.def_base,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelicSetStatic {
    pub id: String,
    pub name: String,
    pub effects: BTreeMap<String, Vec<f64>>,
    pub panel_bonus_2pc_spec: Vec<(String, usize)>,
}

// ── freesr-data.json deserialization (tolerant of optional/missing fields) ──

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FreesrRoot {
    pub avatars: BTreeMap<String, FreesrAvatarRaw>,
    pub relics: Vec<FreesrRelicRaw>,
    pub lightcones: Vec<FreesrLightconeRaw>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle_config: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FreesrAvatarRaw {
    pub avatar_id: u32,
    pub data: Option<FreesrAvatarData>,
    pub level: Option<u32>,
    pub promotion: Option<u32>,
    pub sp_value: Option<f64>,
    pub sp_max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhanced_id: Option<u32>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FreesrAvatarData {
    pub rank: Option<u32>,
    pub skills: Option<BTreeMap<String, u32>>,
    pub skills_by_anchor_type: Option<BTreeMap<String, u32>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FreesrSubAffixRaw {
    pub sub_affix_id: u32,
    pub count: u32,
    pub step: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FreesrRelicRaw {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_uid: Option<u32>,
    pub equip_avatar: Option<u32>,
    pub relic_id: u32,
    pub relic_set_id: u32,
    pub main_affix_id: u32,
    pub level: Option<u32>,
    pub sub_affixes: Option<Vec<FreesrSubAffixRaw>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FreesrLightconeRaw {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_uid: Option<u32>,
    pub equip_avatar: Option<u32>,
    pub item_id: u32,
    pub level: Option<u32>,
    pub promotion: Option<u32>,
    pub rank: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillLevels {
    pub basic: u32,
    pub skill: u32,
    pub ultra: u32,
    pub talent: u32,
    pub memo_skill: u32,
    pub memo_talent: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelicPieceView {
    pub slot: u32,
    pub slot_name: String,
    pub relic_id: u32,
    pub set_id: String,
    pub set_name: String,
    pub rarity: u32,
    pub level: u32,
    pub main_label: String,
    pub subs_label: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterBuild {
    pub char_id: String,
    pub name: String,
    pub path: Path,
    pub element: Element,
    pub level: u32,
    pub promotion: u32,
    pub rank: u32,
    pub enhanced_id: u32,
    pub initial_energy: f64,
    pub max_energy: f64,
    pub skill_levels: SkillLevels,
    pub lightcone_id: String,
    pub lightcone_name: String,
    pub lightcone_level: u32,
    pub lightcone_rank: u32,
    pub lightcone_params: Vec<f64>,
    pub relic_sets: BTreeMap<String, u32>,
    pub relic_set_names: BTreeMap<String, String>,
    pub relic_pieces: Vec<RelicPieceView>,
    pub base_stats: BaseStats,
    pub panel_bonus: StatBonus,
    pub out_of_combat_panel: FinalStats,
}

fn apply_field(bonus: &mut StatBonus, field: &str, val: f64, elem: Option<Element>) {
    if let Some(elem_str) = field.strip_prefix("elem_dmg:") {
        if let Some(e) = Element::from_str_opt(elem_str) {
            *bonus.elem_dmg.entry(e).or_insert(0.0) += val;
        }
        return;
    }
    match field {
        "hp_pct" => bonus.hp_pct += val,
        "hp_flat" => bonus.hp_flat += val,
        "atk_pct" => bonus.atk_pct += val,
        "atk_flat" => bonus.atk_flat += val,
        "def_pct" => bonus.def_pct += val,
        "def_flat" => bonus.def_flat += val,
        "spd_pct" => bonus.spd_pct += val,
        "spd_flat" => bonus.spd_flat += val,
        "crit_rate" => bonus.crit_rate += val,
        "crit_dmg" => bonus.crit_dmg += val,
        "break_effect" => bonus.break_effect += val,
        "effect_hit" => bonus.effect_hit += val,
        "effect_res" => bonus.effect_res += val,
        "energy_regen" => bonus.energy_regen += val,
        "outgoing_heal" => bonus.outgoing_heal += val,
        "fua_dmg_bonus" => bonus.fua_dmg_bonus += val,
        "basic_dmg_bonus" => bonus.basic_dmg_bonus += val,
        "skill_dmg_bonus" => bonus.skill_dmg_bonus += val,
        "ultra_dmg_bonus" => bonus.ultra_dmg_bonus += val,
        "dmg_bonus" => bonus.dmg_bonus += val,
        "elem_dmg" => {
            if let Some(e) = elem {
                *bonus.elem_dmg.entry(e).or_insert(0.0) += val;
            }
        }
        _ => {}
    }
}

fn relic_rarity_from_id(relic_id: u32) -> u32 {
    match relic_id / 10000 {
        6 => 5,
        5 => 4,
        4 => 3,
        3 => 2,
        _ => 5,
    }
}

fn slot_zh_name(slot: u32) -> &'static str {
    match slot {
        1 => "头部",
        2 => "手部",
        3 => "躯干",
        4 => "脚部",
        5 => "位面球",
        6 => "连结绳",
        _ => "未知",
    }
}

fn rarity_scale(rarity: u32) -> f64 {
    match rarity {
        5 => 1.0,
        4 => 0.8,
        3 => 0.6,
        2 => 0.4,
        _ => 1.0,
    }
}

/// Apply main affix using exact HSR `base + level_add * level` formula scaled by rarity.
fn apply_main_affix(bonus: &mut StatBonus, rarity: u32, slot: u32, main_id: u32, level: u32) -> String {
    let lv = level.min(match rarity {
        5 => 15,
        4 => 12,
        3 => 9,
        _ => 6,
    }) as f64;
    let sc = rarity_scale(rarity);

    let (label, val_str): (&str, String) = match (slot, main_id) {
        (1, 1) => {
            let v = (112.896 + 39.5136 * lv) * sc;
            bonus.hp_flat += v;
            ("生命", format!("{:.0}", v))
        }
        (2, 1) => {
            let v = (56.448 + 19.7568 * lv) * sc;
            bonus.atk_flat += v;
            ("攻击", format!("{:.0}", v))
        }
        (3, 1) | (4, 1) | (5, 1) | (6, 3) => {
            let v = (0.06912 + 0.024192 * lv) * sc;
            bonus.hp_pct += v;
            ("生命%", format!("{:.1}%", v * 100.0))
        }
        (3, 2) | (4, 2) | (5, 2) | (6, 4) => {
            let v = (0.06912 + 0.024192 * lv) * sc;
            bonus.atk_pct += v;
            ("攻击%", format!("{:.1}%", v * 100.0))
        }
        (3, 3) | (4, 3) | (5, 3) | (6, 5) => {
            let v = (0.0864 + 0.03024 * lv) * sc;
            bonus.def_pct += v;
            ("防御%", format!("{:.1}%", v * 100.0))
        }
        (3, 4) => {
            let v = (0.05184 + 0.018144 * lv) * sc;
            bonus.crit_rate += v;
            ("暴击率", format!("{:.1}%", v * 100.0))
        }
        (3, 5) => {
            let v = (0.10368 + 0.036288 * lv) * sc;
            bonus.crit_dmg += v;
            ("暴击伤害", format!("{:.1}%", v * 100.0))
        }
        (3, 6) => {
            let v = (0.055296 + 0.0193536 * lv) * sc;
            bonus.outgoing_heal += v;
            ("治疗量", format!("{:.1}%", v * 100.0))
        }
        (3, 7) => {
            let v = (0.06912 + 0.024192 * lv) * sc;
            bonus.effect_hit += v;
            ("效果命中", format!("{:.1}%", v * 100.0))
        }
        (4, 4) => {
            let v = if rarity == 4 {
                3.226 + 1.1 * lv
            } else {
                (4.032 + 1.4 * lv) * sc
            };
            bonus.spd_flat += v;
            ("速度", format!("{:.1}", v))
        }
        (5, id @ 4..=10) => {
            let v = (0.062208 + 0.0217728 * lv) * sc;
            let (elem, ename) = match id {
                4 => (Element::Physical, "物理增伤"),
                5 => (Element::Fire, "火增伤"),
                6 => (Element::Ice, "冰增伤"),
                7 => (Element::Thunder, "雷增伤"),
                8 => (Element::Wind, "风增伤"),
                9 => (Element::Quantum, "量子增伤"),
                _ => (Element::Imaginary, "虚数增伤"),
            };
            *bonus.elem_dmg.entry(elem).or_insert(0.0) += v;
            (ename, format!("{:.1}%", v * 100.0))
        }
        (6, 1) => {
            let v = (0.10368 + 0.036288 * lv) * sc;
            bonus.break_effect += v;
            ("击破特攻", format!("{:.1}%", v * 100.0))
        }
        (6, 2) => {
            let v = (0.031104 + 0.0108864 * lv) * sc;
            bonus.energy_regen += v;
            ("能量恢复", format!("{:.1}%", v * 100.0))
        }
        _ => ("未知", String::new()),
    };
    if val_str.is_empty() {
        label.to_string()
    } else {
        format!("{} +{}", label, val_str)
    }
}

/// Apply sub affix using exact HSR `BaseValue * count + StepValue * step` formula.
fn apply_sub_affix(bonus: &mut StatBonus, rarity: u32, sub_id: u32, count: u32, step: u32) -> String {
    let c = count as f64;
    let s = step as f64;
    let sc = rarity_scale(rarity);
    match sub_id {
        1 => {
            let v = (33.870 * c + 4.233751 * s) * sc;
            bonus.hp_flat += v;
            format!("生命+{:.0}", v)
        }
        2 => {
            let v = (16.935 * c + 2.116875 * s) * sc;
            bonus.atk_flat += v;
            format!("攻击+{:.0}", v)
        }
        3 => {
            let v = (16.935 * c + 2.116875 * s) * sc;
            bonus.def_flat += v;
            format!("防御+{:.0}", v)
        }
        4 => {
            let v = (0.03456 * c + 0.00432 * s) * sc;
            bonus.hp_pct += v;
            format!("生命+{:.1}%", v * 100.0)
        }
        5 => {
            let v = (0.03456 * c + 0.00432 * s) * sc;
            bonus.atk_pct += v;
            format!("攻击+{:.1}%", v * 100.0)
        }
        6 => {
            let v = (0.04320 * c + 0.00540 * s) * sc;
            bonus.def_pct += v;
            format!("防御+{:.1}%", v * 100.0)
        }
        7 => {
            let v = if rarity == 4 {
                1.6 * c + 0.2 * s
            } else {
                (2.0 * c + 0.3 * s) * sc
            };
            bonus.spd_flat += v;
            format!("速度+{:.1}", v)
        }
        8 => {
            let v = (0.02592 * c + 0.00324 * s) * sc;
            bonus.crit_rate += v;
            format!("暴击+{:.1}%", v * 100.0)
        }
        9 => {
            let v = (0.05184 * c + 0.00648 * s) * sc;
            bonus.crit_dmg += v;
            format!("暴伤+{:.1}%", v * 100.0)
        }
        10 => {
            let v = (0.03456 * c + 0.00432 * s) * sc;
            bonus.effect_hit += v;
            format!("命中+{:.1}%", v * 100.0)
        }
        11 => {
            let v = (0.03456 * c + 0.00432 * s) * sc;
            bonus.effect_res += v;
            format!("抵抗+{:.1}%", v * 100.0)
        }
        12 => {
            let v = (0.05184 * c + 0.00648 * s) * sc;
            bonus.break_effect += v;
            format!("击破+{:.1}%", v * 100.0)
        }
        _ => String::new(),
    }
}

pub fn load_game_data(path: &FsPath) -> Result<GameData, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Failed to read {:?}: {}", path, e))?;
    serde_json::from_str(&text).map_err(|e| format!("Failed to parse game_data.json: {}", e))
}

pub fn load_freesr(path: &FsPath) -> Result<FreesrRoot, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Failed to read {:?}: {}", path, e))?;
    parse_freesr_str(&text)
}

pub fn parse_freesr_str(text: &str) -> Result<FreesrRoot, String> {
    let cleaned = text.trim_start_matches('\u{feff}');
    serde_json::from_str(cleaned).map_err(|e| format!("解析 freesr-data.json 失败: {}", e))
}

pub fn build_team_from_freesr(
    game_data: &GameData,
    freesr: &FreesrRoot,
    team_ids: &[&str],
    rank_overrides: &BTreeMap<String, u32>,
) -> Result<Vec<CharacterBuild>, String> {
    let mut builds = Vec::new();
    for &cid in team_ids {
        let ch = game_data
            .characters
            .get(cid)
            .ok_or_else(|| format!("Character {} not in game_data.json", cid))?;
        let av = freesr
            .avatars
            .get(cid)
            .ok_or_else(|| format!("freesr-data.json 中缺少角色 {} ({})", ch.name, cid))?;
        let av_data = av.data.as_ref();
        let rank = rank_overrides
            .get(cid)
            .copied()
            .unwrap_or_else(|| av_data.and_then(|d| d.rank).unwrap_or(0))
            .min(6);

        let level = av.level.unwrap_or(80).clamp(1, 80);
        let promotion = av.promotion.unwrap_or(6).min(6);

        // Extract base skill levels from freesr (skills or skills_by_anchor_type fallback)
        let mut basic_lv = 6u32;
        let mut skill_lv = 10u32;
        let mut ultra_lv = 10u32;
        let mut talent_lv = 10u32;
        let mut memo_skill_lv = 6u32;
        let mut memo_talent_lv = 6u32;
        let skills_map = av_data.and_then(|d| d.skills.as_ref());
        if let Some(skmap) = skills_map {
            for (k, &lv) in skmap {
                if k.ends_with("001") {
                    basic_lv = lv.max(1);
                } else if k.ends_with("002") {
                    skill_lv = lv.max(1);
                } else if k.ends_with("003") {
                    ultra_lv = lv.max(1);
                } else if k.ends_with("004") {
                    talent_lv = lv.max(1);
                } else if k.ends_with("301") {
                    memo_skill_lv = lv.max(1);
                } else if k.ends_with("302") {
                    memo_talent_lv = lv.max(1);
                }
            }
        } else if let Some(anchor_map) = av_data.and_then(|d| d.skills_by_anchor_type.as_ref()) {
            if let Some(&lv) = anchor_map.get("1") { basic_lv = lv.max(1); }
            if let Some(&lv) = anchor_map.get("2") { skill_lv = lv.max(1); }
            if let Some(&lv) = anchor_map.get("3") { ultra_lv = lv.max(1); }
            if let Some(&lv) = anchor_map.get("4") { talent_lv = lv.max(1); }
            if let Some(&lv) = anchor_map.get("19") { memo_skill_lv = lv.max(1); }
            if let Some(&lv) = anchor_map.get("20") { memo_talent_lv = lv.max(1); }
        }

        // E3/E5 skill level bonuses
        if rank >= 3 {
            match cid {
                "1217" => {
                    ultra_lv = (ultra_lv + 2).min(15);
                    talent_lv = (talent_lv + 2).min(15);
                }
                "1512" => {
                    skill_lv = (skill_lv + 2).min(15);
                    talent_lv = (talent_lv + 2).min(15);
                    memo_talent_lv = (memo_talent_lv + 1).min(10);
                }
                _ => {
                    skill_lv = (skill_lv + 2).min(15);
                    talent_lv = (talent_lv + 2).min(15);
                }
            }
        }
        if rank >= 5 {
            match cid {
                "1217" => {
                    skill_lv = (skill_lv + 2).min(15);
                    basic_lv = (basic_lv + 1).min(10);
                }
                "1512" => {
                    ultra_lv = (ultra_lv + 2).min(15);
                    basic_lv = (basic_lv + 1).min(10);
                    memo_skill_lv = (memo_skill_lv + 1).min(10);
                }
                _ => {
                    ultra_lv = (ultra_lv + 2).min(15);
                    basic_lv = (basic_lv + 1).min(10);
                }
            }
        }

        let mut base = ch.base_stats_at(level, promotion);
        let mut bonus = StatBonus::default();

        // Trace stat nodes — respect unlocked minor traces from freesr `data.skills` when present
        if !ch.trace_nodes.is_empty() {
            let check_unlocked = skills_map.map(|m| !m.is_empty()).unwrap_or(false);
            for tn in &ch.trace_nodes {
                let unlocked = if !check_unlocked {
                    true
                } else if let Some(skmap) = skills_map {
                    let suffix = if tn.point_id.len() >= 3 {
                        &tn.point_id[tn.point_id.len() - 3..]
                    } else {
                        ""
                    };
                    skmap.get(&tn.point_id).copied().unwrap_or(0) >= 1
                        || (!suffix.is_empty()
                            && skmap
                                .iter()
                                .any(|(k, &v)| v >= 1 && k.ends_with(suffix)))
                } else {
                    true
                };
                if unlocked {
                    let elem = tn.elem.as_deref().and_then(Element::from_str_opt);
                    apply_field(&mut bonus, &tn.field, tn.value, elem);
                }
            }
        } else {
            for (k, &v) in &ch.trace_stats {
                apply_field(&mut bonus, k, v, None);
            }
            for (ek, &v) in &ch.trace_elem_dmg {
                if let Some(e) = Element::from_str_opt(ek) {
                    apply_field(&mut bonus, "elem_dmg", v, Some(e));
                }
            }
        }

        // Lightcone (uses exact level & promotion from freesr)
        let cid_u32: u32 = cid.parse().unwrap_or(0);
        let mut lc_id = String::new();
        let mut lc_name = "未装备光锥".to_string();
        let mut lc_level = 80u32;
        let mut lc_rank = 1u32;
        let mut lc_params = Vec::new();
        if let Some(lc_raw) = freesr.lightcones.iter().find(|l| l.equip_avatar == Some(cid_u32)) {
            lc_id = lc_raw.item_id.to_string();
            lc_level = lc_raw.level.unwrap_or(80).clamp(1, 80);
            let lc_promo = lc_raw.promotion.unwrap_or(6).min(6);
            lc_rank = lc_raw.rank.unwrap_or(1).clamp(1, 5);
            if let Some(lc_st) = game_data.lightcones.get(&lc_id) {
                lc_name = lc_st.name.clone();
                let (lhp, latk, ldef) = lc_st.stats_at(lc_level, lc_promo);
                base.hp_base += lhp;
                base.atk_base += latk;
                base.def_base += ldef;
                lc_params = lc_st.params(lc_rank);
                // Only activate lightcone passive if path matches wearer (standard HSR rule)
                if lc_st.path.is_empty() || lc_st.path == ch.path {
                    for (field, pidx) in &lc_st.panel_bonus_spec {
                        if let Some(&val) = lc_params.get(*pidx) {
                            apply_field(&mut bonus, field, val, None);
                        }
                    }
                }
            } else {
                lc_name = format!("光锥 #{}", lc_id);
            }
        }

        // Relics (uses exact rarity, level, main_affix_id, and sub_affixes from freesr)
        let mut relic_sets: BTreeMap<String, u32> = BTreeMap::new();
        let mut relic_pieces: Vec<RelicPieceView> = Vec::new();
        for r in freesr.relics.iter().filter(|r| r.equip_avatar == Some(cid_u32)) {
            let inferred_set = if r.relic_set_id > 0 {
                r.relic_set_id
            } else {
                (r.relic_id % 10000) / 10
            };
            let sid = inferred_set.to_string();
            *relic_sets.entry(sid.clone()).or_insert(0) += 1;

            let rarity = relic_rarity_from_id(r.relic_id);
            let slot = r.relic_id % 10;
            let r_lv = r.level.unwrap_or(15);
            let main_label = apply_main_affix(&mut bonus, rarity, slot, r.main_affix_id, r_lv);
            let mut subs_label = Vec::new();
            if let Some(subs) = &r.sub_affixes {
                for s in subs {
                    let lbl = apply_sub_affix(&mut bonus, rarity, s.sub_affix_id, s.count, s.step);
                    if !lbl.is_empty() {
                        subs_label.push(lbl);
                    }
                }
            }
            let set_name = game_data
                .relic_sets
                .get(&sid)
                .map(|rs| rs.name.clone())
                .unwrap_or_else(|| format!("套装 {}", sid));
            relic_pieces.push(RelicPieceView {
                slot,
                slot_name: slot_zh_name(slot).to_string(),
                relic_id: r.relic_id,
                set_id: sid,
                set_name,
                rarity,
                level: r_lv,
                main_label,
                subs_label,
            });
        }
        relic_pieces.sort_by_key(|p| p.slot);

        // Relic 2pc static panel bonuses (works for all 64 sets in game_data.json!)
        let mut relic_set_names: BTreeMap<String, String> = BTreeMap::new();
        for (sid, &cnt) in &relic_sets {
            if let Some(rs) = game_data.relic_sets.get(sid) {
                relic_set_names.insert(sid.clone(), rs.name.clone());
                if cnt >= 2 {
                    if let Some(p2) = rs.effects.get("2") {
                        for (field, pidx) in &rs.panel_bonus_2pc_spec {
                            if let Some(&val) = p2.get(*pidx) {
                                apply_field(&mut bonus, field, val, None);
                            }
                        }
                    }
                }
            } else {
                relic_set_names.insert(sid.clone(), format!("套装 {}", sid));
            }
        }

        let panel = FinalStats::compute(&base, &bonus);
        let max_sp = ch.sp_max;
        let init_sp = av.sp_value.unwrap_or(max_sp * 0.5).clamp(0.0, max_sp);

        builds.push(CharacterBuild {
            char_id: cid.to_string(),
            name: ch.name.clone(),
            path: Path::from_str_default(&ch.path),
            element: Element::from_str_opt(&ch.element).unwrap_or(Element::Physical),
            level,
            promotion,
            rank,
            enhanced_id: av.enhanced_id.unwrap_or(ch.enhanced_id),
            initial_energy: init_sp,
            max_energy: max_sp,
            skill_levels: SkillLevels {
                basic: basic_lv,
                skill: skill_lv,
                ultra: ultra_lv,
                talent: talent_lv,
                memo_skill: memo_skill_lv,
                memo_talent: memo_talent_lv,
            },
            lightcone_id: lc_id,
            lightcone_name: lc_name,
            lightcone_level: lc_level,
            lightcone_rank: lc_rank,
            lightcone_params: lc_params,
            relic_sets,
            relic_set_names,
            relic_pieces,
            base_stats: base,
            panel_bonus: bonus,
            out_of_combat_panel: panel,
        });
    }
    Ok(builds)
}
