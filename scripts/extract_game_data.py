"""Extract and normalize HSR 4.7.54 data for the Rust battle simulator.

Sources:
1. Local nanoka cache (data/nanoka/*.json) - optionally refreshed via --fetch / --fetch-all-lc
2. Local freesr-data.json (team loadout: avatars, lightcones, relics)
3. Verified ability mechanics from D:/StarRail_4.5.51 DesignData binary configs

Outputs:
- data/game_data.json : normalized static data loaded directly by Rust engine
  * 4 characters with full promotion rows (0..6) and per-point_id trace stat nodes
  * All Warrior / Shaman / Memory / Priest lightcones (full promotion rows 0..6 + static panel bonuses)
  * All 64 relic sets (names + 2pc/4pc params + unconditional 2pc static panel bonuses)
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import re
import shutil
import urllib.request
from pathlib import Path
from typing import Any

PROJECT_ROOT = Path(__file__).resolve().parent.parent
NANOKA_DIR = PROJECT_ROOT / "data" / "nanoka"
OUT_GAME_DATA = PROJECT_ROOT / "data" / "game_data.json"
FREESR_PATH = PROJECT_ROOT / "freesr-data" / "8-cost-freesr-data.json"

TARGET_CHARS = [
    ("1514", False),  # 艾莲
    ("1515", False),  # 耀嘉音
    ("1512", False),  # 知更鸟•晴歌
    ("1217", True),   # 藿藿 (加强版 enhanced_id=1)
]
TEAM_PATHS = {"Warrior", "Shaman", "Memory", "Priest"}

# Exact 5-star Lv15 main affix table (base + level_add * level)
RELIC_MAIN_AFFIX_5STAR = {
    1: {1: ("hp_flat", 112.896, 39.5136, None, False)},
    2: {1: ("atk_flat", 56.448, 19.7568, None, False)},
    3: {
        1: ("hp_pct", 6.912, 2.4192, None, True),
        2: ("atk_pct", 6.912, 2.4192, None, True),
        3: ("def_pct", 8.64, 3.024, None, True),
        4: ("crit_rate", 5.184, 1.8144, None, True),
        5: ("crit_dmg", 10.368, 3.6288, None, True),
        6: ("outgoing_heal", 5.5296, 1.93536, None, True),
        7: ("effect_hit", 6.912, 2.4192, None, True),
    },
    4: {
        1: ("hp_pct", 6.912, 2.4192, None, True),
        2: ("atk_pct", 6.912, 2.4192, None, True),
        3: ("def_pct", 8.64, 3.024, None, True),
        4: ("spd_flat", 4.032, 1.4, None, False),
    },
    5: {
        1: ("hp_pct", 6.912, 2.4192, None, True),
        2: ("atk_pct", 6.912, 2.4192, None, True),
        3: ("def_pct", 8.64, 3.024, None, True),
        4: ("elem_dmg", 6.2208, 2.17728, "Physical", True),
        5: ("elem_dmg", 6.2208, 2.17728, "Fire", True),
        6: ("elem_dmg", 6.2208, 2.17728, "Ice", True),
        7: ("elem_dmg", 6.2208, 2.17728, "Thunder", True),
        8: ("elem_dmg", 6.2208, 2.17728, "Wind", True),
        9: ("elem_dmg", 6.2208, 2.17728, "Quantum", True),
        10: ("elem_dmg", 6.2208, 2.17728, "Imaginary", True),
    },
    6: {
        1: ("break_effect", 10.368, 3.6288, None, True),
        2: ("energy_regen", 3.1104, 1.08864, None, True),
        3: ("hp_pct", 6.912, 2.4192, None, True),
        4: ("atk_pct", 6.912, 2.4192, None, True),
        5: ("def_pct", 8.64, 3.024, None, True),
    },
}

# Exact 5-star sub affix table: id -> (field, base_val, step_val, is_pct)
RELIC_SUB_AFFIXES = {
    1: ("hp_flat", 33.870, 4.233751, False),
    2: ("atk_flat", 16.935, 2.116875, False),
    3: ("def_flat", 16.935, 2.116875, False),
    4: ("hp_pct", 3.456, 0.432, True),
    5: ("atk_pct", 3.456, 0.432, True),
    6: ("def_pct", 4.320, 0.540, True),
    7: ("spd_flat", 2.0, 0.3, False),
    8: ("crit_rate", 2.592, 0.324, True),
    9: ("crit_dmg", 5.184, 0.648, True),
    10: ("effect_hit", 3.456, 0.432, True),
    11: ("effect_res", 3.456, 0.432, True),
    12: ("break_effect", 5.184, 0.648, True),
}

TRACE_PROP_MAP = {
    "HPAddedRatio": ("hp_pct", None),
    "AttackAddedRatio": ("atk_pct", None),
    "DefenceAddedRatio": ("def_pct", None),
    "SpeedDelta": ("spd_flat", None),
    "CriticalChanceBase": ("crit_rate", None),
    "CriticalDamageBase": ("crit_dmg", None),
    "BreakDamageAddedRatioBase": ("break_effect", None),
    "StatusProbabilityBase": ("effect_hit", None),
    "EffectHitRateBase": ("effect_hit", None),
    "StatusResistanceBase": ("effect_res", None),
    "EffectResistanceBase": ("effect_res", None),
    "HealRatioBase": ("outgoing_heal", None),
    "PhysicalAddedRatio": ("elem_dmg", "Physical"),
    "FireAddedRatio": ("elem_dmg", "Fire"),
    "IceAddedRatio": ("elem_dmg", "Ice"),
    "ThunderAddedRatio": ("elem_dmg", "Thunder"),
    "WindAddedRatio": ("elem_dmg", "Wind"),
    "QuantumAddedRatio": ("elem_dmg", "Quantum"),
    "ImaginaryAddedRatio": ("elem_dmg", "Imaginary"),
}

# Explicit panel specs for core team lightcones (overrides auto-parser)
EXPLICIT_LC_PANEL_BONUSES: dict[str, list[list[Any]]] = {
    "23066": [["crit_dmg", 0], ["energy_regen", 4]],  # 雨天请勿排班
    "23067": [["atk_pct", 0]],                         # 闪亮如她
    "24005": [["spd_pct", 0]],                         # 记忆永不落幕
    "21021": [],                                       # 等价交换
}

# Patterns for unconditional percentage stat clauses in Chinese descriptions
STAT_CLAUSE_PATTERNS: list[tuple[str, str]] = [
    (r"生命上限提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "hp_pct"),
    (r"攻击力提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "atk_pct"),
    (r"防御力提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "def_pct"),
    (r"(?<!基础)速度提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "spd_pct"),
    (r"暴击率提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "crit_rate"),
    (r"暴击伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "crit_dmg"),
    (r"击破特攻提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "break_effect"),
    (r"效果命中提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "effect_hit"),
    (r"效果抵抗提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "effect_res"),
    (r"能量恢复效率提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "energy_regen"),
    (r"(?<!受到的)治疗量提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "outgoing_heal"),
    (r"物理属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Physical"),
    (r"火属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Fire"),
    (r"冰属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Ice"),
    (r"雷属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Thunder"),
    (r"风属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Wind"),
    (r"量子属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Quantum"),
    (r"虚数属性伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "elem_dmg:Imaginary"),
    (r"追加攻击造成的伤害提高(?:<[^>]*>)*#(\d+)\[[^\]]*\]%", "fua_dmg_bonus"),
]


def infer_unconditional_panel_specs(desc: str) -> list[list[Any]]:
    """Parse unconditional stat clauses from the leading sentence (before any conditional trigger)."""
    if not desc:
        return []
    cond_tokens = (
        "当",
        "进入战斗",
        "施放",
        "如果",
        "若",
        "回合",
        "受到",
        "消灭",
        "最多",
        "等同于",
        "攻击后",
        "攻击时",
        "攻击处于",
        "对受",
        "对陷入",
    )
    first_sent = desc.split("。")[0]
    if any(tok in first_sent for tok in cond_tokens):
        # Keep only leading comma-separated clauses that are unconditional
        clean_clauses = []
        for sub in first_sent.split("，"):
            if any(tok in sub for tok in cond_tokens):
                break
            clean_clauses.append(sub)
        if not clean_clauses:
            return []
        first_sent = "，".join(clean_clauses)

    found: list[list[Any]] = []
    seen = set()
    for pat, field in STAT_CLAUSE_PATTERNS:
        for m in re.finditer(pat, first_sent):
            pidx = int(m.group(1)) - 1
            key = (field, pidx)
            if pidx >= 0 and key not in seen:
                seen.add(key)
                found.append([field, pidx])
    return found


def fetch_nanoka(fetch_all_team_lcs: bool = False) -> None:
    NANOKA_DIR.mkdir(parents=True, exist_ok=True)
    base = "https://static.nanoka.cc"
    headers = {"User-Agent": "hsr-battle-simulator/0.2"}

    def get_json(url: str) -> Any:
        req = urllib.request.Request(url, headers=headers)
        with urllib.request.urlopen(req, timeout=20) as resp:
            return json.loads(resp.read().decode("utf-8"))

    manifest = get_json(f"{base}/manifest.json")
    (NANOKA_DIR / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    ver = manifest["hsr"]["latest"]

    for name in ("character.json", "lightcone.json", "relicset.json"):
        data = get_json(f"{base}/hsr/{ver}/{name}")
        (NANOKA_DIR / name).write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")

    for cid, _ in TARGET_CHARS:
        data = get_json(f"{base}/hsr/{ver}/zh/character/{cid}.json")
        (NANOKA_DIR / f"char_{cid}.json").write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")

    lc_index = json.loads((NANOKA_DIR / "lightcone.json").read_text(encoding="utf-8"))
    if fetch_all_team_lcs:
        lc_ids = [lid for lid, meta in lc_index.items() if meta.get("baseType") in TEAM_PATHS]
    else:
        lc_ids = list(EXPLICIT_LC_PANEL_BONUSES.keys())

    missing_lcs = [lid for lid in lc_ids if not (NANOKA_DIR / f"lc_{lid}.json").exists()]
    if missing_lcs:
        print(f"Fetching {len(missing_lcs)} lightcone JSONs from nanoka ({ver})...")

        def _dl(lid: str) -> tuple[str, Any]:
            return lid, get_json(f"{base}/hsr/{ver}/zh/lightcone/{lid}.json")

        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
            for lid, data in ex.map(_dl, missing_lcs):
                (NANOKA_DIR / f"lc_{lid}.json").write_text(
                    json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8"
                )


def normalize_character(cid: str, use_enhanced: bool) -> dict[str, Any]:
    raw = json.loads((NANOKA_DIR / f"char_{cid}.json").read_text(encoding="utf-8"))

    # Full promotion table 0..6 so any level/promotion in freesr-data.json is supported accurately
    promo_stats: dict[str, Any] = {}
    for pk, row in (raw.get("stats") or {}).items():
        promo_stats[str(pk)] = {
            "hp_base": float(row["hp_base"]),
            "hp_add": float(row["hp_add"]),
            "atk_base": float(row["attack_base"]),
            "atk_add": float(row["attack_add"]),
            "def_base": float(row["defence_base"]),
            "def_add": float(row["defence_add"]),
            "spd_base": float(row.get("speed_base", 100.0)),
            "crit_rate": float(row.get("critical_chance", 0.05)),
            "crit_dmg": float(row.get("critical_damage", 0.50)),
            "aggro": float(row.get("base_aggro", 100.0)),
        }

    st6 = raw["stats"]["6"]
    hp_base = float(st6["hp_base"]) + float(st6["hp_add"]) * 79
    atk_base = float(st6["attack_base"]) + float(st6["attack_add"]) * 79
    def_base = float(st6["defence_base"]) + float(st6["defence_add"]) * 79

    src = raw["enhanced"]["1"] if (use_enhanced and raw.get("enhanced") and "1" in raw["enhanced"]) else raw
    skills_raw = src.get("skills") or raw["skills"]
    trees_raw = src.get("skill_trees") or raw["skill_trees"]
    ranks_raw = src.get("ranks") or raw["ranks"]
    memo_raw = src.get("memosprite") or raw.get("memosprite")

    skills: dict[str, Any] = {}
    for sid, sk in skills_raw.items():
        levels = {}
        for lv_str, lv_obj in (sk.get("level") or {}).items():
            levels[lv_str] = [float(x) for x in (lv_obj.get("param_list") or [])]
        skills[str(sid)] = {
            "id": str(sid),
            "name": sk.get("name", ""),
            "skill_type": sk.get("type") or "",
            "tag": sk.get("tag") or "",
            "sp_base": float(sk.get("sp_base") or 0.0),
            "bp_need": int(sk.get("bp_need") if sk.get("bp_need") is not None else -1),
            "bp_add": int(sk.get("bp_add") or 0),
            "stance": [float(x) for x in (sk.get("show_stance_list") or [0, 0, 0])],
            "levels": levels,
        }

    memosprite = None
    if memo_raw:
        m_skills = {}
        for sid, sk in (memo_raw.get("skills") or {}).items():
            levels = {}
            for lv_str, lv_obj in (sk.get("level") or {}).items():
                levels[lv_str] = [float(x) for x in (lv_obj.get("param_list") or [])]
            m_skills[str(sid)] = {
                "id": str(sid),
                "name": sk.get("name", ""),
                "skill_type": sk.get("type") or "",
                "tag": sk.get("tag") or "",
                "sp_base": float(sk.get("sp_base") or 0.0),
                "stance": [float(x) for x in (sk.get("show_stance_list") or [0, 0, 0])],
                "levels": levels,
            }
        memosprite = {
            "name": memo_raw.get("name", ""),
            "skills": m_skills,
        }

    trace_stats: dict[str, float] = {}
    trace_elem_dmg: dict[str, float] = {}
    trace_nodes: list[dict[str, Any]] = []
    major_traces: list[dict[str, Any]] = []
    for pk, pdict in trees_raw.items():
        node = pdict.get("1") or {}
        pid = str(node.get("point_id", ""))
        if node.get("point_type") == 3 or node.get("point_desc"):
            major_traces.append({
                "anchor": pk,
                "point_id": pid,
                "name": node.get("point_name", ""),
                "params": [float(x) for x in (node.get("param_list") or [])],
            })
        for st in node.get("status_add_list") or []:
            mapped = TRACE_PROP_MAP.get(st.get("property_type", ""))
            if not mapped:
                continue
            field, elem = mapped
            val = float(st.get("value", 0.0))
            trace_nodes.append({
                "point_id": pid,
                "anchor": pk,
                "field": field,
                "elem": elem,
                "value": round(val, 8),
            })
            if field == "elem_dmg" and elem:
                trace_elem_dmg[elem] = round(trace_elem_dmg.get(elem, 0.0) + val, 8)
            else:
                trace_stats[field] = round(trace_stats.get(field, 0.0) + val, 8)

    ranks: dict[str, Any] = {}
    for rk_str, rk_obj in ranks_raw.items():
        ranks[str(rk_str)] = {
            "name": rk_obj.get("name", ""),
            "params": [float(x) for x in (rk_obj.get("param_list") or [])],
        }

    return {
        "id": cid,
        "name": raw.get("name", ""),
        "path": raw.get("base_type", ""),
        "element": raw.get("damage_type", ""),
        "enhanced_id": 1 if use_enhanced else 0,
        "sp_max": float(raw.get("sp_need") or 100.0),
        "base_stats": {
            "hp_base": round(hp_base, 6),
            "atk_base": round(atk_base, 6),
            "def_base": round(def_base, 6),
            "spd_base": float(st6.get("speed_base", 100.0)),
            "crit_rate": float(st6.get("critical_chance", 0.05)),
            "crit_dmg": float(st6.get("critical_damage", 0.50)),
            "aggro": float(st6.get("base_aggro", 100.0)),
        },
        "promo_stats": promo_stats,
        "trace_stats": trace_stats,
        "trace_elem_dmg": trace_elem_dmg,
        "trace_nodes": trace_nodes,
        "major_traces": major_traces,
        "skills": skills,
        "memosprite": memosprite,
        "ranks": ranks,
    }


def normalize_lightcone(lcid: str) -> dict[str, Any]:
    raw = json.loads((NANOKA_DIR / f"lc_{lcid}.json").read_text(encoding="utf-8"))
    st = raw["stats"]
    promo_stats: dict[str, Any] = {}
    if isinstance(st, list):
        for idx, row in enumerate(st):
            promo_stats[str(idx)] = {
                "hp_base": float(row["base_hp"]),
                "hp_add": float(row["base_hp_add"]),
                "atk_base": float(row["base_attack"]),
                "atk_add": float(row["base_attack_add"]),
                "def_base": float(row["base_defence"]),
                "def_add": float(row["base_defence_add"]),
            }
        st6 = st[6]
    else:
        for pk, row in st.items():
            promo_stats[str(pk)] = {
                "hp_base": float(row["base_hp"]),
                "hp_add": float(row["base_hp_add"]),
                "atk_base": float(row["base_attack"]),
                "atk_add": float(row["base_attack_add"]),
                "def_base": float(row["base_defence"]),
                "def_add": float(row["base_defence_add"]),
            }
        st6 = st["6"]

    hp_base = float(st6["base_hp"]) + float(st6["base_hp_add"]) * 79
    atk_base = float(st6["base_attack"]) + float(st6["base_attack_add"]) * 79
    def_base = float(st6["base_defence"]) + float(st6["base_defence_add"]) * 79
    ref = raw.get("refinements") or {}
    levels = {}
    for rk, obj in (ref.get("level") or {}).items():
        levels[str(rk)] = [float(x) for x in (obj.get("param_list") or [])]

    if lcid in EXPLICIT_LC_PANEL_BONUSES:
        panel_spec = EXPLICIT_LC_PANEL_BONUSES[lcid]
    else:
        panel_spec = infer_unconditional_panel_specs(ref.get("desc") or "")

    return {
        "id": lcid,
        "name": raw.get("name", ""),
        "path": raw.get("base_type", ""),
        "base_stats": {
            "hp_base": round(hp_base, 6),
            "atk_base": round(atk_base, 6),
            "def_base": round(def_base, 6),
        },
        "promo_stats": promo_stats,
        "refinements": levels,
        "panel_bonus_spec": panel_spec,
    }


def normalize_all_relic_sets() -> dict[str, Any]:
    relic_idx = json.loads((NANOKA_DIR / "relicset.json").read_text(encoding="utf-8"))
    out: dict[str, Any] = {}
    for rid, meta in sorted(relic_idx.items(), key=lambda kv: int(kv[0])):
        effects: dict[str, list[float]] = {}
        set_map = meta.get("set") or {}
        for k, v in set_map.items():
            effects[str(k)] = [float(x) for x in (v.get("ParamList") or [])]
        desc_2pc = (set_map.get("2") or {}).get("zh") or ""
        panel_2pc = infer_unconditional_panel_specs(desc_2pc)
        out[str(rid)] = {
            "id": str(rid),
            "name": meta.get("zh") or meta.get("en") or f"套装 {rid}",
            "effects": effects,
            "panel_bonus_2pc_spec": panel_2pc,
        }
    return out


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--fetch", action="store_true", help="Re-download core JSON files from static.nanoka.cc")
    parser.add_argument("--fetch-all-lc", action="store_true", help="Fetch all Warrior/Shaman/Memory/Priest lightcones")
    parser.add_argument("--copy-from", type=str, default="", help="Copy cached nanoka JSONs from directory")
    args = parser.parse_args()

    NANOKA_DIR.mkdir(parents=True, exist_ok=True)
    if args.copy_from:
        src = Path(args.copy_from)
        for fp in src.glob("*.json"):
            shutil.copy2(fp, NANOKA_DIR / fp.name)
    if args.fetch or args.fetch_all_lc:
        fetch_nanoka(fetch_all_team_lcs=args.fetch_all_lc)

    # Normalize all cached lc_*.json files
    lightcones: dict[str, Any] = {}
    for fp in sorted(NANOKA_DIR.glob("lc_*.json")):
        lcid = fp.stem.removeprefix("lc_")
        lightcones[lcid] = normalize_lightcone(lcid)

    relic_sets = normalize_all_relic_sets()

    game_data = {
        "version": "4.7.54",
        "characters": {cid: normalize_character(cid, enh) for cid, enh in TARGET_CHARS},
        "lightcones": lightcones,
        "relic_sets": relic_sets,
    }
    OUT_GAME_DATA.parent.mkdir(parents=True, exist_ok=True)
    OUT_GAME_DATA.write_text(json.dumps(game_data, ensure_ascii=False, indent=2), encoding="utf-8")
    print(
        f"Wrote {OUT_GAME_DATA} ({OUT_GAME_DATA.stat().st_size} bytes) | "
        f"{len(game_data['characters'])} chars, {len(lightcones)} lightcones, {len(relic_sets)} relic sets"
    )


if __name__ == "__main__":
    main()
