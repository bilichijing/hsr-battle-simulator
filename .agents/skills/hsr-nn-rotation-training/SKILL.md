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

## 2. Multi-Round Expert Iteration Training (`models/base_film_resmlp.hsrnn`)
1. Run 4-round self-play (`nn-export` over 18 canonical presets + 48 path-legal synthetic configs/round → RTX 4060 BF16 CUDA training → `.hsrnn` export; supports `--start-round <k>` resume):
   ```powershell
   .\.venv\Scripts\python.exe -u nn\self_play.py `
     --rounds 4 --synthetic 48 --beam 512 --synth-beam 256 --rollouts 2048 --epochs 32
   ```
2. **Calibration Polish (Preventing CE Overconfidence Early Stopping)**:
   - Unsmoothed masked cross-entropy can trigger early stopping at Epoch 1–3 on held-out configs while `val_mae` is still improving.
   - Always keep **legal-action-only label smoothing** (`label_smoothing = 0.04` in `nn/train.py`, distributing smoothing mass strictly across `legal_mask == 1` ops only).
   - After multi-round self-play, run a ~1-minute calibrated polish pass across all collected shards (`round0..round3`) at low LR (`4e-4`):
     ```powershell
     .\.venv\Scripts\python.exe -u nn\train.py `
       --shards nn\data\round0.bin nn\data\round1.bin nn\data\round2.bin nn\data\round3.bin `
       --resume nn\checkpoints\round3.pt `
       --out-hsrnn models\base_film_resmlp.hsrnn `
       --out-ckpt nn\checkpoints\base_film_resmlp.pt `
       --epochs 20 --batch-size 4096 --lr 4e-4
     ```

## 3. Dual-Dimension Benchmarking & Single-Config Fine-Tuning
1. Head-to-head benchmark vs heuristic GPU Beam (also check unseen multi-target generalization with `--enemies 3`):
   ```powershell
   .\target\release\hsr-battle-simulator.exe nn-bench `
     --freesr freesr-data\12-cost-optimized-e6-freesr-data.json `
     --nn-model models\base_film_resmlp.hsrnn `
     --beams 256,512,1024,2048 --rollouts 16384 --save-rotation
   ```
2. Single-config test-time fine-tuning (~35s on RTX 4060, 2 focused rounds + `Beam=4096 / Rollouts=32768`):
   ```powershell
   .\.venv\Scripts\python.exe -u nn\finetune.py `
     --freesr freesr-data\8-cost-optimized-freesr-data.json `
     --rounds 2 --export-beam 1024 --export-rollouts 4096 `
     --final-beam 4096 --final-rollouts 32768 --save-rotation
   ```
3. Note: When `--qpq` is omitted, `nn-search` and `nn-bench` automatically inherit `qpq_mode` from paired `rotations/<name>.json` under matching battle conditions.

## 4. Architecture & Extension Guardrails
- **3-Way Alignment**: Any change to `TEAM_FEAT_DIM (64)`, `STATE_FEAT_DIM (112)`, `is_op_legal_nn`, or `HSRNN001` offsets must be mirrored identically in `src/nn.rs`, `src/gpu_kernel.cl`, and `nn/model.py`, keeping all weight matrix offsets `float4` (16-byte) aligned.
- **OpenCL Performance Split**: Keep fp64 simulation (`expand_beam_nn_sim`) separate from lockstep FP32 `float4` NN evaluation (`nn_eval_states` over compacted valid indices), and enqueue lockstep rollout steps (`nn_eval_states` → `nn_rollout_step_apply`) with a single `clFinish` at the end.
- **Scale & Legality Invariants**: Always normalize damage targets with `canonical_auto_scale` (default `AiPolicy::default()` total damage), draw synthetic loadouts strictly from path-legal LC pools in `src/optimizer.rs`, and verify every saved rotation via `cargo test --release` (`test_all_saved_rotations_match_freesr_and_replay_exact`).
