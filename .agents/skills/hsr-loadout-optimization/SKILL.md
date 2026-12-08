---
name: hsr-loadout-optimization
description: >-
  Run and audit 300 AV loadout and combat rotation optimization for the HSR battle
  simulator under strict lightcone and 5-star Lv15 relic constraints (<=40 total
  effective rolls, <=20 per single effective substat). Use when searching for optimal
  gear/rotations or re-optimizing after a game version update.
---

# HSR Loadout & Rotation Optimization Workflow

## 1. Pre-Flight Checks
1. Verify `data/game_data.json` matches the target game version and `cargo test --release` passes.
2. Confirm constraints in `src/optimizer.rs`:
   - `ELLEN_LOCKED_LC = "23066"` (S1 only); `ASTRA_LEGAL_LCS`, `ROBINS_LEGAL_LCS` (includes `24005`), `HUOHUO_LEGAL_LCS` (all `<= 4★` Lv80 S5).
   - `BUDGET_* = 40`, `MAX_SINGLE_EFF_SUB = 20`, piece-aware packing in `build_legal_relics`, and pure `dead_pool_for_char` isolation.
3. Ensure `seed_archetypes()` and Round 0 joint sweeps cover coupled energy/rope/LC combinations (e.g., Ellen `ERR` vs `ATK%` rope x Huohuo `21055`/`21021`/`21007`/`21000`/`20015` x QPQ presets).

## 2. Execute Multi-Stage + Beam Search Optimization (CPU or OpenCL GPU)
```powershell
cargo build --release --manifest-path D:\CODE\hsr-battle-simulator\Cargo.toml
Set-Location D:\CODE\hsr-battle-simulator

# Full loadout + rotation optimization (recommended: --gpu on local RTX 4060 via OpenCL 3.0)
# Note: `--out-freesr` automatically prepends/normalizes the `{hidden_gold}-cost-` prefix
#       AND auto-saves the exact same-name optimal rotation JSON under `rotations/{hidden_gold}-cost-*.json`!
.\target\release\hsr-battle-simulator.exe optimize --gpu --beam 512 --rollouts 16384 `
  --out-freesr D:\CODE\hsr-battle-simulator\freesr-data\optimized-freesr-data.json `
  --out-summary <scratch_dir>\opt_summary.json

# Ultra-wide GPU rotation-only search on an existing freesr-data JSON (4096 beam + 32768 LNS rollouts)
# Pass `--save-rotation` to save/update `rotations/<same-freesr-filename>.json` (keeps existing record if higher under same battle conditions).
# Pass `--policy-from-summary` or `--policy-from-rotation` when a tuned AI policy exists!
.\target\release\hsr-battle-simulator.exe gpu-beam `
  --freesr D:\CODE\hsr-battle-simulator\freesr-data\14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json `
  --policy-from-summary <scratch_dir>\opt_summary.json `
  --beam 4096 --rollouts 32768 --save-rotation

# Verify exact 100% replay parity of any saved rotation (auto-pairs with freesr-data/<same-filename>)
.\target\release\hsr-battle-simulator.exe replay `
  --rotation D:\CODE\hsr-battle-simulator\rotations\14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json

# Neural-network-guided rotation search (FiLM-ResMLP via OpenCL, optional --nn-model also supported on gpu-beam & optimize)
.\target\release\hsr-battle-simulator.exe nn-search `
  --freesr freesr-data\12-cost-optimized-e6-freesr-data.json `
  --nn-model models\base_film_resmlp.hsrnn `
  --beam 2048 --rollouts 16384 --save-rotation

# Optional ~35s single-config fine-tuning on local RTX 4060 (PyTorch CUDA .venv) for record pushing
.\.venv\Scripts\python.exe -u nn\finetune.py `
  --freesr freesr-data\8-cost-optimized-freesr-data.json `
  --rounds 2 --export-beam 1024 --export-rollouts 4096 --final-beam 4096 --final-rollouts 32768 --save-rotation
```
- Omit `--gpu` (and use `--beam 64`) if running in a CPU-only environment; add `--no-qpq` for 100% deterministic non-QPQ searches, `--rank 1514:6` for Ellen E6, and `--astra-lc 23067:1` / `--robins-lc 23063:1` / `--huohuo-lc 21021:5` to lock specific lightcones.
- **Locked QPQ Search Requirement**: When comparing QPQ vs No-QPQ, ALWAYS run QPQ as a separate run with **`--huohuo-lc 21021:5`**. Open-pool Stage 1 Auto AI strongly favors `21055` and prematurely drops `21021`, whereas Beam-4096 on a QPQ-locked shell can beat No-QPQ.
- **Cross-Shell LC Verification & QPQ Preset ID Trap**:
  - Before declaring a winner, cross-test swapping Huohuo LCs (`21055`/`21021`/`21007`/`20015`) between the No-QPQ and QPQ winning shells at `gpu-beam --beam 4096 --rollouts 32768` (passing `--policy-from-summary`).
  - Note the differing QPQ preset numbering:
    - `gpu-beam --qpq`: `0` = `1514→1515→1512`, `1` = `1515→1514→1512`, `2` = `1512→1514→1515`, `3` = `LowestEnergyRatio`.
    - `optimizer.rs`: `0` = `1515→1514→1512`, `1` = `1514→1515→1512`, `2` = `1512→1515→1514`, `3` = `LowestEnergyRatio`.
  - Always sweep `--qpq 0`, `1`, `2`, `3` on QPQ winners!
- Store all `freesr-data` JSON files under `D:\CODE\hsr-battle-simulator\freesr-data\` with their hidden-gold `{N}-cost-` prefix (`src/gold.rs`, Astra `1515` = Gilgamesh `E`-only rule), never overwrite `D:\CODE\hsr-battle-simulator\freesr-data\8-cost-freesr-data.json`, and ensure every exported JSON carries the exact same `battle_config` as `freesr-data\8-cost-freesr-data.json`.
- If the binary in `target\release\` is locked (`os error 5`), build with `--target-dir <scratch_dir>\cargo_target` instead of terminating the user's server.

## 3. Post-Search Substat & Rotation Verification
1. **Check Thresholds & 40/40 Unused-Roll Micro-Polish**:
   - Inspect all 24 pieces in the exported `freesr-data/<N>-cost-*.json`: verify every character uses `<= 40` total effective rolls, `<= 20` per single effective substat, `sum(count) == 9`, `step == count`, 4 distinct substats != main stat, zero dead-slot leakage (pure dead pool strictly `{DEF_FLAT (3), DEF% (6), EHR (10), BE (12)}`), exact `<N>-cost-` hidden-gold prefix match, and exact `battle_config` parity with `freesr-data/8-cost-freesr-data.json`.
   - If any character sits below `40/40` due to single-stat `20`-roll caps or piece-eligibility limits (e.g., `HP%` on Body+Boots+Orb+Rope leaves only 2 pieces eligible for `HP%` subs = max 12 rolls), fill the remaining rolls (typically `CR`/`CD` on supports) **without changing any SPD rolls**, and re-verify strict damage gain via `replay` / `gpu-beam`.
   - Check Astra A2 stepped ATK thresholds (`2000 + 200*k`, max `4000` — e.g., 1 roll of flat ATK can cross a `+20%` CDMG step).
   - Check RobinS Max HP saturation (`HP%` + `HP_FLAT` maximizes both Servant damage and A2 44% HP-to-ATK transfer; test `CR`/`CD` only for leftover rolls once `HP%` and `HP_FLAT` are capped).
2. **Run Full Test Suite**:
   - Execute `cargo test --release` and confirm `test_all_freesr_data_cost_prefixes_match_calculated_gold`, `test_optimized_*_freesr_legality_and_performance`, `test_gpu_opencl_parity_and_beam_search`, and all other tests pass.
3. **Deliverable Format & Clean Rotation Distillation**:
   - Report 1-target and 3-target 300 AV damage (Auto AI + Beam Search) vs `8-cost-freesr-data.json` baseline and key competing archetypes (ERR rope, QPQ, Shared Feeling, Tomorrow), along with the team gold cost (`hidden(raw)金`).
   - Output the complete 24-piece relic breakdown (slot, set, main stat, all 4 substats with counts/mid-roll values, and `总计 X/40，单条最高 Y/20` audit).
   - When distilling player-input rotations from `SimReport`, keep ONLY `action_kind in ("basic", "enhanced_basic", "skill", "ultra")` and filter out `(秘技)`, `(自动战技)`, `(零号连线`, `talent`, `passive`, and `gear` (`等价交换` log rows) while attaching exact timing triggers (e.g., after Sharkboo / 晴空乐手) and QPQ proc targets. List the exact pre-battle technique order and every player-input step (AV, actor, E/A/Q + target, SP).
