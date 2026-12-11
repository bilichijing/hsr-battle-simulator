---
name: hsr-nn-rotation-training
description: >-
  Train, parity-check, benchmark, and single-config fine-tune the FiLM-ResMLP
  Policy+Value neural network for HSR 300 AV rotation search on local RTX 4060
  (PyTorch CUDA training + OpenCL float4 fused inference). Use when retraining
  or iterating on models/*.hsrnn, debugging NN parity/performance, or running
  nn-export, nn-search, nn-bench, or nn/finetune.py.
---

# HSR FiLM-ResMLP Neural Network Rotation Training & Search

## 1. Environment & Pre-Flight Parity
1. Ensure `.venv` has PyTorch CUDA (`cu126` wheel bundles CUDA runtime; `nvcc` is **not** required) and `numpy`:
   ```powershell
   python -m venv .venv
   .\.venv\Scripts\python.exe -m pip install numpy torch --index-url https://download.pytorch.org/whl/cu126
   .\.venv\Scripts\python.exe -c "import torch; assert torch.cuda.is_available(); print(torch.cuda.get_device_name(0), 'bf16:', torch.cuda.is_bf16_supported())"
   ```
2. Build release binary and verify **3-way numerical parity** (`PyTorch ↔ Rust CPU ↔ OpenCL`, must be `< 1e-4`, typically `< 2e-7`):
   ```powershell
   cargo build --release
   cargo test --release test_nn_
   .\.venv\Scripts\python.exe nn\check_parity.py
   ```

## 2. Multi-Round Dual-Preset Expert Iteration Training (`models/base_film_resmlp.hsrnn`, `HSRNN002`)
1. Run 6-round dual-preset self-play (`nn-export --dual-presets` over all canonical `freesr-data/` presets on BOTH `4032050` & `dummy` + 120 path-legal synthetic configs/round with 30% light enemy domain randomization; Rounds 1–2 add `--mix-heuristic` to prevent early mode collapse; RTX 4060 BF16 CUDA training with Global Best Gap alignment, balanced Value/Policy loss `25*v_loss + 0.15*p_loss`, Dropout/AdamW/team-noise regularization, EMA shadow weights, and per-preset stratified validation; supports `--start-round <k>` resume):
   ```powershell
   .\.venv\Scripts\python.exe -u nn\self_play.py `
     --rounds 6 --synthetic 120 --beam 1024 --synth-beam 512 --rollouts 8192 --synth-rollouts 4096 --epochs 36
   ```
2. **Calibration & Anti-Overfit Guardrails (Why Early-Stopping Stays Healthy)**:
   - Because `v_loss` (~0.002–0.004) is ~200× smaller numerically than Policy cross-entropy (~0.45–0.65), `nn/train.py` scales `val_weight = 25.0` vs `pol_weight = 0.15` for balanced ~50/50 gradient & checkpoint selection.
   - Always keep training-only regularization enabled for multi-config runs (`team_dropout=0.15`, `state_dropout=0.10`, decoupled AdamW `weight_decay=1e-2` on weights only, continuous `team_feats` Gaussian jitter `0.015`, legal-only `label_smoothing=0.06`, `logit_l2=1e-3`, and adaptive EMA), while single-config fine-tuning (`num_configs < 12`) automatically relaxes dropout/noise to specialize crisply.
   - Cross-round `ReplayBufferTensors` deduplicates configs by `team_feats` fingerprint, aligns `global_best` across all active shards before computing `gap`, and stratifies held-out validation configs across `4032050` vs `dummy` with zero cross-round config leakage.

## 3. Dual-Preset Benchmarking & Single-Config Fine-Tuning
1. Head-to-head dual-preset benchmark vs heuristic GPU Beam (tests BOTH `4032050` and `dummy` in one run; also supports `--enemies`, `--toughness`, `--enemy-speed`, `--max-av`):
   ```powershell
   .\target\release\hsr-battle-simulator.exe nn-bench `
     --freesr freesr-data\5-cost-optimized-24000-e0astra-e1robins-freesr-data.json `
     --nn-model models\base_film_resmlp.hsrnn `
     --dual-presets --beams 512,2048,4096 --rollouts 32768
   ```
2. Single-config test-time fine-tuning (~60s on RTX 4060, 2 focused rounds + `Beam=4096 / Rollouts=32768`; supports `--enemy-preset 4032050|dummy`, `--enemies`, `--toughness`, `--enemy-speed`, `--max-av`, `--all-weakness` with isolated per-preset checkpoint dirs):
   ```powershell
   .\.venv\Scripts\python.exe -u nn\finetune.py `
     --freesr freesr-data\5-cost-optimized-24000-e0astra-e1robins-freesr-data.json `
     --enemy-preset 4032050 `
     --rounds 2 --export-beam 1024 --export-rollouts 8192 `
     --final-beam 4096 --final-rollouts 32768 --save-rotation
   ```
3. Note: When `--qpq` is omitted, `nn-search` and `nn-bench` automatically inherit `qpq_mode` from paired `rotations/<name>.json`.

## 4. Architecture & Extension Guardrails (`HSRNN002`)
- **3-Way Alignment**: Any change to `TEAM_FEAT_DIM (96)`, `STATE_FEAT_DIM (176)`, `LEGAL_MASK_OFFSET (168)`, `NN_TEAM_H1 (192)`, `NN_TEAM_H2 (96)`, `NN_HIDDEN (256)`, `NN_BLOCKS (4)`, `is_op_legal_nn`, or `HSRNN002` / `HSRDS002` offsets must be mirrored identically in `src/nn.rs`, `src/gpu_kernel.cl`, and `nn/model.py`, keeping all weight matrix offsets `float4` (16-byte) aligned (`TEAM_WEIGHTS_LEN=261216`, `STATE_WEIGHTS_LEN=641164`, `SampleRecord=736B`).
- **Extensible Semantic Boss Slots**: Populate future boss mechanics into the reserved semantic slots (`team_feats[87..96]` for waves/phases/shield/traits and `state_feats[149..168]` for boss HP/wave/phase/shield/special stacks) before ever bumping feature dimensions again.
- **OpenCL Performance Split**: Keep `HIDDEN=256` (`x4[64]/h4[64]` fits in Ada SM registers with zero spill, 2.56 MB `state_weights` fits 12.5× inside RTX 4060 32 MB L2 cache), keep fp64 simulation (`expand_beam_nn_sim`) separate from lockstep FP32 `float4` NN evaluation (`nn_eval_states`), and enqueue lockstep rollout steps (`nn_eval_states` → `nn_rollout_step_apply`) with a single `clFinish` at the end.
- **Scale & Legality Invariants**: Always normalize damage targets with `canonical_auto_scale` (default `AiPolicy::default()` total damage), draw synthetic loadouts strictly from path-legal LC pools in `src/optimizer.rs`, and verify every saved rotation via `cargo test --release` (`test_all_saved_rotations_match_freesr_and_replay_exact`).
