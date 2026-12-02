# HSR Battle Simulator — Workspace Rules

## 1. Data & Panel Ground-Truth Invariants
- **Never align panels to gameplay videos**: Character HP/ATK/DEF/SPD/CR/CD/ERR must be computed strictly from the imported `freesr-data/freesr-data.json` (level, promotion, unlocked `skills_by_anchor_type` trace nodes, lightcone promotion/level, relic main/sub affixes `base * count + step_val * step`) combined with `data/game_data.json`.
- **Unified `freesr-data/` directory & `battle_config` preservation**: All `freesr-data` JSON files MUST be stored under `D:\CODE\hsr-battle-simulator\freesr-data\`. Never overwrite the user's `freesr-data/freesr-data.json` baseline; write all optimizer outputs under `freesr-data/` (e.g., `freesr-data/optimized-freesr-data.json`, `freesr-data/optimized-e6-freesr-data.json`, `freesr-data/optimized-e6-noqpq-freesr-data.json`), and ALWAYS include the exact same `battle_config` (plus avatar metadata like `techniques`/`is_marked`) as `freesr-data/freesr-data.json`.
- **Verify mechanics in client binaries before coding**: Do not guess buff timing, stacking, or energy triggers from Chinese text descriptions alone; inspect `ConfigAbility` hooks (`OnAttack`, `OnBeforeUseSkill`, `OnAfterUseSkill`) and Excel `FixPoint` parameters in `D:\StarRail_4.5.51`.

## 2. Real-Game Verified Combat Invariants (Regression Guardrails)
- **Battle-start technique order**: Strictly `知更鸟•晴歌 (1512) -> 藿藿 (1217) -> 艾莲 (1514) -> 耀嘉音 (1515)` (so Ellen's Technique fires before Astra's auto-Skill ATK buff).
- **RobinS A2 【偏离和弦】**: Triggers pre-attack (`OnAttack`) and **snapshots** the ATK/CDMG value using `hyper_value` at the moment that unit attacks. It does NOT dynamically update when `hyper_value` changes later; it only refreshes when that unit attacks again.
- **Astra 【切分音】**: Settles **before** hit damage for normal battle attacks (`OnAnyEntityAttack`), while Ellen's Maze entry Technique adds +1 stack after hit (preserving baseline Ellen Technique `12884` damage and first `冰海潜游式` 8 stacks / `dmg_bonus_total = 2.7828`).
- **Ellen (`1514`, v4.7.54)**:
  - E1: `+4` Bite on turn start, `+25%` advance on 6-Bite Enhanced Basic, **`+20%` Ice RES PEN** (not DEF ignore).
  - E2: Sharkboo immediate FUA, **`+1` extra Bite + `+40%` next Enhanced Basic CDMG** (**no** E2 `+5` energy; Talent `151404` base `sp_base = 5` unchanged).
  - E4: **`+24%` DEF ignore** on Enhanced Basic.
  - E6: **`+20%` Ice RES PEN**, max **2 stacks** of 【狂宴时刻】, **no** `+3` extra bounces.
  - Zero-Link `Skill13` (`利齿修剪法`): grants `+1` extra Bite (`SkillP02_Phase02`) + `+1` Talent Bite (`PassiveSkill01` includes `Skill13`).
- Always run `cargo test --release` after any mechanic/data change and keep all regression tests green.

## 3. Loadout Optimization Hard Constraints
- **Lightcones**: Ellen locked to `雨天请勿排班 (23066) Lv80 S1`; Astra & Huohuo `<= 4★ Lv80 S5` only; RobinS `记忆永不落幕 (24005) Lv80 S5` + `<= 4★ Lv80 S5` only.
- **5★ Lv15 Relic Legality**: 6 pieces/char, 4 distinct substats != main stat, `1 <= count <= 6`, `sum(count) == 9`, exact mid-roll `step == count`.
- **Effective Substat Caps**: Per-character total effective rolls across 6 pieces **`<= 40`**, and any single effective substat total count **`<= 20`**. Non-effective slots must use character-specific pure dead filler pools (no hidden ATK/HP/ERES leakage).
- **Piece-Aware Packing**: Always allocate wanted substats sorted by fewest eligible pieces first (e.g., `HP%` on 4 pieces / `ATK%` on 3 pieces before `SPD`) so rolls are never silently dropped.

## 4. Engineering & Windows Execution Guardrails
- **Hot-path performance**: Keep `Arc<GameData>` shared inside `BattleSim` (`gd_arc()`); never clone `GameData` or `CharStatic` per turn/refresh.
- **Regex safety in `extract_game_data.py`**: Never put bare `"攻击"` in `cond_tokens` (it matches `"攻击力"` and breaks ATK% lightcone/relic parsing); use explicit trigger phrases (`"攻击后"`, `"攻击时"`, `"攻击处于"`).
- **Windows PowerShell & locked binaries**: Put non-trivial Python one-liners in scratch `.py` files to avoid `\"` quoting failures. If `target/release/hsr-battle-simulator.exe` fails with `os error 5` (locked by user's running `serve` process), do NOT kill the user's process—build/test with `--target-dir` in scratch and notify the user.
