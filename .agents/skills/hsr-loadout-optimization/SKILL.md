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
.\target\release\hsr-battle-simulator.exe optimize --gpu --beam 512 --rollouts 16384 `
  --out-freesr D:\CODE\hsr-battle-simulator\freesr-data\optimized-freesr-data.json `
  --out-summary <scratch_dir>\opt_summary.json

# Ultra-wide GPU rotation-only search on an existing freesr-data JSON (4096 beam + 32768 LNS rollouts)
.\target\release\hsr-battle-simulator.exe gpu-beam `
  --freesr D:\CODE\hsr-battle-simulator\freesr-data\optimized-e6-noqpq-freesr-data.json `
  --beam 4096 --rollouts 32768
```
- Omit `--gpu` (and use `--beam 64`) if running in a CPU-only environment; add `--no-qpq` for 100% deterministic non-QPQ searches and `--rank 1514:6` for Ellen E6.
- Store all `freesr-data` JSON files under `D:\CODE\hsr-battle-simulator\freesr-data\`, never overwrite `D:\CODE\hsr-battle-simulator\freesr-data\freesr-data.json`, and ensure every exported JSON carries the exact same `battle_config` as `freesr-data\freesr-data.json`.
- If the binary in `target\release\` is locked (`os error 5`), build with `--target-dir <scratch_dir>\cargo_target` instead of terminating the user's server.

## 3. Post-Search Substat & Rotation Verification
1. **Check Thresholds & Unused Rolls**:
   - Inspect all 24 pieces in `freesr-data/optimized-freesr-data.json`: verify every character uses `<= 40` total effective rolls, `<= 20` per single effective substat, `sum(count) == 9`, `step == count`, 4 distinct substats != main stat, zero dead-slot leakage, and exact `battle_config` parity with `freesr-data/freesr-data.json`.
   - Check Astra A2 stepped ATK thresholds (`2000 + 200*k`, max `4000` — e.g., 1 roll of flat ATK can cross a `+20%` CDMG step).
   - Check RobinS Max HP saturation (`20 HP% + HP_FLAT` maximizes both fixed-crit Talent damage and A2 44% HP-to-ATK transfer).
2. **Run Full Test Suite**:
   - Execute `cargo test --release` and confirm `test_optimized_freesr_legality_and_performance` and all other tests pass.
3. **Deliverable Format**:
   - Report 1-target and 3-target 300 AV damage (Auto AI + Beam Search) vs `freesr-data.json` baseline and key competing archetypes (ERR rope, QPQ, Shared Feeling, Tomorrow).
   - Output the complete 24-piece relic breakdown (slot, set, main stat, all 4 substats with counts/mid-roll values, and `总计 X/40，单条最高 Y/20` audit).
   - When presenting the rotation, list the exact pre-battle technique order and every player-input step (AV, actor, E/A/Q + target, SP) distilled from `best_beam_ops`.
