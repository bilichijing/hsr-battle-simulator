use crate::data::{CharacterBuild, FreesrRoot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// ── Character classification sets (aligned with aha-website/server/modules/game-data/game-data/characters.ts
//    + local simulator rule: Astra Yao 1515 uses the same collab-gift rule as Gilgamesh 1509) ──

const FOUR_STAR_CIDS: &[u32] = &[
    1001, 1002, 1008, 1009, 1013, 1103, 1105, 1106, 1108, 1109, 1110, 1111, 1201, 1202, 1206,
    1207, 1210, 1214, 1215, 1223, 1224, 1301, 1312,
];

const TRAILBLAZER_CIDS: &[u32] = &[8001, 8002, 8003, 8004, 8005, 8006, 8007, 8008, 8009, 8010];

const PERMANENT_CIDS: &[u32] = &[
    1003, 1004, 1006, 1101, 1102, 1104, 1107, 1205, 1208, 1209, 1211, 1221, 1302,
];

/// 五星金灵（原金 E+1，全部隐去 → 隐金 0）：托帕&账账(1112)、罗刹(1203)、藿藿(1217)、阮·梅(1303)、知更鸟(1309)
/// 注：知更鸟·晴歌(1512) 属于普通五星限定，不在此集合内。
const GOLDEN_CIDS: &[u32] = &[1112, 1203, 1217, 1303, 1309];

/// 五星赠送（含单独免本体与共享免本体）
const GIFT_CIDS: &[u32] = &[1005, 1204, 1212, 1213, 1304, 1305, 1306, 1308, 1414];

/// 五星赠送·单独免本体（不占用共享名额，直接计 E 金）：真理医生(1305)、丹恒·腾荒(1414)
const GIFT_STACK_EXEMPT_CIDS: &[u32] = &[1305, 1414];

/// 五星第二次赠送·共享免本体（三选一，可与七选一叠加）：景元(1204)、丹恒·饮月(1213)、黄泉(1308)
const SECOND_GIFT_CIDS: &[u32] = &[1204, 1213, 1308];

/// 联动赠送：Archer(1015)（0魂隐去1金，1~6魂隐去2金）
const COLLAB_GIFT_ARCHER_CID: u32 = 1015;

/// 联动赠送·免本体（仅计星魂数 E 金，本体不计原金，专武仍按普通五星限定计 S 金）：
/// 吉尔伽美什(1509)、耀嘉音(1515)
const COLLAB_GIFT_FREE_BASE_CIDS: &[u32] = &[1509, 1515];

// ── Lightcone classification sets (aligned with aha-website/server/modules/game-data/game-data/lightcones.ts) ──

/// 五星常驻免费光锥（不计原金，计常驻金 S）：
/// 银河铁道之夜(23000)、无可取代的东西(23002)、但战斗还未结束(23003)、以世界之名(23004)、
/// 制胜的瞬间(23005)、如泥酣眠(23012)、时节不居(23013)
const FREE_5STAR_LC_IDS: &[u32] = &[23000, 23002, 23003, 23004, 23005, 23012, 23013];

/// 五星黑塔商店光锥（0 金，含记忆永不落幕 24005）
const HERTA_SHOP_5STAR_LC_IDS: &[u32] = &[24000, 24001, 24002, 24003, 24004, 24005, 24006];

/// 五星商店光锥（原金 S，全部隐去 → 隐金 0）
const SHOP_5STAR_LC_IDS: &[u32] = &[
    23001, 23007, 23008, 23009, 23011, 23016, 23017, 23018, 23019, 23026, 23030,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharGoldCategory {
    FourStar,
    Trailblazer,
    Permanent,
    Golden,
    Gift,
    CollabGift,
    Limited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LcGoldCategory {
    ThreeOrFourStar,
    HertaShop,
    Free,
    Shop,
    Gift,
    Limited,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldCalculationInput {
    pub cid: u32,
    pub eidolon: u32,
    pub lightcone_id: Option<u32>,
    pub superimposition: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GoldCalculationResult {
    /// 原始金数（未扣除隐去金数）
    pub gold_count: u32,
    /// 隐去后的有效金数（即 `x-cost` 中的 `x`）
    pub hidden_gold: u32,
    /// 常驻金（常驻角色 E+1 + 常驻免费五星光锥 S）
    pub permanent_gold: u32,
    /// 隐去的金数差值（gold_count - hidden_gold）
    pub hidden_gold_delta: u32,
    /// 展示文本：有隐金时为 `{hidden}({raw})金`，否则为 `{hidden}金`
    pub display: String,
}

pub fn classify_character(cid: u32) -> Option<CharGoldCategory> {
    if cid == 0 {
        return None;
    }
    if FOUR_STAR_CIDS.contains(&cid) {
        Some(CharGoldCategory::FourStar)
    } else if TRAILBLAZER_CIDS.contains(&cid) {
        Some(CharGoldCategory::Trailblazer)
    } else if PERMANENT_CIDS.contains(&cid) {
        Some(CharGoldCategory::Permanent)
    } else if GOLDEN_CIDS.contains(&cid) {
        Some(CharGoldCategory::Golden)
    } else if GIFT_CIDS.contains(&cid) {
        Some(CharGoldCategory::Gift)
    } else if cid == COLLAB_GIFT_ARCHER_CID || COLLAB_GIFT_FREE_BASE_CIDS.contains(&cid) {
        Some(CharGoldCategory::CollabGift)
    } else {
        Some(CharGoldCategory::Limited)
    }
}

pub fn classify_lightcone(lc_id: u32) -> Option<LcGoldCategory> {
    if lc_id < 20000 {
        return None;
    }
    if lc_id < 23000 {
        // 20000..=20999 (3★), 21000..=22999 (4★)
        Some(LcGoldCategory::ThreeOrFourStar)
    } else if HERTA_SHOP_5STAR_LC_IDS.contains(&lc_id) {
        Some(LcGoldCategory::HertaShop)
    } else if FREE_5STAR_LC_IDS.contains(&lc_id) {
        Some(LcGoldCategory::Free)
    } else if SHOP_5STAR_LC_IDS.contains(&lc_id) {
        Some(LcGoldCategory::Shop)
    } else {
        Some(LcGoldCategory::Limited)
    }
}

pub fn format_gold_title(gold_count: u32, hidden_gold: u32) -> String {
    if gold_count > hidden_gold {
        format!("{}({})金", hidden_gold, gold_count)
    } else {
        format!("{}金", hidden_gold)
    }
}

/// Core gold calculation matching `aha-website/shared/gold-calculator.ts`
/// with Astra Yao (1515) treated identically to Gilgamesh (1509).
pub fn calculate_gold_with_classifiers<FC, FL>(
    team: &[GoldCalculationInput],
    char_classifier: FC,
    lc_classifier: FL,
) -> GoldCalculationResult
where
    FC: Fn(u32) -> Option<CharGoldCategory>,
    FL: Fn(u32) -> Option<LcGoldCategory>,
{
    let mut gold_count = 0u32;
    let mut hidden_gold = 0u32;
    let mut permanent_gold = 0u32;

    let mut shared_gift_gold = 0u32;
    let mut has_second_gift = false;

    for m in team {
        if let Some(cat) = char_classifier(m.cid) {
            match cat {
                CharGoldCategory::FourStar | CharGoldCategory::Trailblazer => {
                    // 四星/开拓者 不计金
                }
                CharGoldCategory::Permanent => {
                    permanent_gold += m.eidolon + 1;
                }
                CharGoldCategory::Golden => {
                    // 五星金灵：原金 E+1，全部隐去（隐金 +0）
                    gold_count += m.eidolon + 1;
                }
                CharGoldCategory::Gift => {
                    if GIFT_STACK_EXEMPT_CIDS.contains(&m.cid) {
                        gold_count += m.eidolon;
                        hidden_gold += m.eidolon;
                    } else {
                        gold_count += m.eidolon + 1;
                        shared_gift_gold += m.eidolon + 1;
                        if SECOND_GIFT_CIDS.contains(&m.cid) {
                            has_second_gift = true;
                        }
                    }
                }
                CharGoldCategory::CollabGift => {
                    if COLLAB_GIFT_FREE_BASE_CIDS.contains(&m.cid) {
                        // 吉尔伽美什(1509) & 耀嘉音(1515)：仅计星魂 E 金，本体不计入原金数
                        gold_count += m.eidolon;
                        hidden_gold += m.eidolon;
                    } else if m.cid == COLLAB_GIFT_ARCHER_CID {
                        // Archer(1015)：0魂隐去1金，1~6魂隐去2金
                        gold_count += m.eidolon + 1;
                        hidden_gold += m.eidolon.saturating_sub(1);
                    } else {
                        gold_count += m.eidolon + 1;
                        hidden_gold += m.eidolon;
                    }
                }
                CharGoldCategory::Limited => {
                    gold_count += m.eidolon + 1;
                    hidden_gold += m.eidolon + 1;
                }
            }
        }

        if let Some(lc_id) = m.lightcone_id {
            if let Some(lcat) = lc_classifier(lc_id) {
                match lcat {
                    LcGoldCategory::ThreeOrFourStar | LcGoldCategory::HertaShop => {
                        // 三星/四星/五星黑塔商店不计金
                    }
                    LcGoldCategory::Free => {
                        permanent_gold += m.superimposition;
                    }
                    LcGoldCategory::Shop => {
                        // 五星商店光锥：原金 S，全部隐去
                        gold_count += m.superimposition;
                    }
                    LcGoldCategory::Gift => {
                        gold_count += m.superimposition;
                        hidden_gold += m.superimposition.saturating_sub(1);
                    }
                    LcGoldCategory::Limited => {
                        gold_count += m.superimposition;
                        hidden_gold += m.superimposition;
                    }
                }
            }
        }
    }

    // 两次赠送分别判断，合计减免最多扣到七选一组角色的原金数，不扣其他角色或光锥的金
    let gift_deduction = if has_second_gift { 2 } else { 1 };
    hidden_gold += shared_gift_gold.saturating_sub(gift_deduction);

    let hidden_gold_delta = gold_count.saturating_sub(hidden_gold);
    let display = format_gold_title(gold_count, hidden_gold);

    GoldCalculationResult {
        gold_count,
        hidden_gold,
        permanent_gold,
        hidden_gold_delta,
        display,
    }
}

pub fn calculate_gold(team: &[GoldCalculationInput]) -> GoldCalculationResult {
    calculate_gold_with_classifiers(team, classify_character, classify_lightcone)
}

pub fn calculate_gold_from_builds(builds: &[CharacterBuild]) -> GoldCalculationResult {
    let inputs: Vec<GoldCalculationInput> = builds
        .iter()
        .map(|b| {
            let cid = b.char_id.parse::<u32>().unwrap_or(0);
            let lc_id = if b.lightcone_id.is_empty() {
                None
            } else {
                b.lightcone_id.parse::<u32>().ok()
            };
            GoldCalculationInput {
                cid,
                eidolon: b.rank,
                lightcone_id: lc_id,
                superimposition: b.lightcone_rank,
            }
        })
        .collect();
    calculate_gold(&inputs)
}

pub fn calculate_gold_from_freesr(
    fsr: &FreesrRoot,
    team_cids: &[u32],
    rank_overrides: &BTreeMap<String, u32>,
) -> GoldCalculationResult {
    let mut inputs = Vec::with_capacity(team_cids.len());
    for &cid in team_cids {
        let cid_str = cid.to_string();
        let eidolon = rank_overrides
            .get(&cid_str)
            .copied()
            .or_else(|| {
                fsr.avatars
                    .get(&cid_str)
                    .and_then(|a| a.data.as_ref())
                    .and_then(|d| d.rank)
            })
            .unwrap_or(0);
        let lc = fsr.lightcones.iter().find(|l| l.equip_avatar == Some(cid));
        let (lightcone_id, superimposition) = match lc {
            Some(l) => (Some(l.item_id), l.rank.unwrap_or(1)),
            None => (None, 0),
        };
        inputs.push(GoldCalculationInput {
            cid,
            eidolon,
            lightcone_id,
            superimposition,
        });
    }
    calculate_gold(&inputs)
}

/// Parse leading `<N>-cost-` prefix from a filename (e.g. `13-cost-optimized-e6-23067-noqpq-freesr-data.json` -> `Some(13)`).
pub fn parse_cost_prefix(filename: &str) -> Option<u32> {
    let rest = filename.find("-cost-")?;
    let digits = &filename[..rest];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// Strip existing leading `<N>-cost-` prefix (if any) from a filename.
pub fn strip_cost_prefix(filename: &str) -> &str {
    if let Some(pos) = filename.find("-cost-") {
        let digits = &filename[..pos];
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return &filename[pos + "-cost-".len()..];
        }
    }
    filename
}

/// Ensure the file's basename starts with `{hidden_gold}-cost-` (replacing any stale `<M>-cost-` prefix).
pub fn apply_cost_prefix_to_path(path: &Path, hidden_gold: u32) -> PathBuf {
    let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
        return path.to_path_buf();
    };
    let clean = strip_cost_prefix(fname);
    let new_name = format!("{}-cost-{}", hidden_gold, clean);
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(new_name),
        _ => PathBuf::from(new_name),
    }
}
