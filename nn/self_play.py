"""Multi-round Expert Iteration self-play orchestrator on local RTX 4060.

Round 0: Bootstrap from 18 canonical presets + synthetic perturbed configs using heuristic GPU Beam & Rollout.
Rounds 1..R-1: Export improved trajectories using current NN-Guided Beam + Lockstep NN Policy Rollouts,
               merge into cumulative replay buffer, and retrain FiLM-ResMLP on RTX 4060 CUDA.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import time
from pathlib import Path

from train import train_model


def run_cmd(cmd: list[str], cwd: Path) -> None:
    print(f"\n>>> {' '.join(cmd)}", flush=True)
    res = subprocess.run(cmd, cwd=str(cwd))
    if res.returncode != 0:
        raise RuntimeError(f"Command failed (exit {res.returncode}): {' '.join(cmd)}")


def main():
    ap = argparse.ArgumentParser(description="Expert Iteration self-play training for HSR NN rotation search")
    ap.add_argument("--rounds", type=int, default=4, help="Total rounds (Round 0 bootstrap + R-1 NN self-play)")
    ap.add_argument("--start-round", type=int, default=0, help="Resume from a specific round")
    ap.add_argument("--synthetic", type=int, default=48, help="Synthetic perturbed configs per round")
    ap.add_argument("--beam", type=int, default=512, help="Beam width for canonical presets during export")
    ap.add_argument("--synth-beam", type=int, default=256, help="Beam width for synthetic configs during export")
    ap.add_argument("--rollouts", type=int, default=2048, help="GPU rollouts per config during export")
    ap.add_argument("--epochs", type=int, default=32, help="Training epochs per round")
    ap.add_argument("--batch-size", type=int, default=4096)
    ap.add_argument("--lr", type=float, default=1.5e-3)
    ap.add_argument("--out-model", default="models/base_film_resmlp.hsrnn")
    ap.add_argument("--exe", default="target/release/hsr-battle-simulator.exe")
    args = ap.parse_args()

    root = Path(__file__).resolve().parent.parent
    exe = root / args.exe
    if not exe.exists():
        raise FileNotFoundError(f"Simulator binary not found at {exe}; build with `cargo build --release` first.")

    data_dir = root / "nn" / "data"
    ckpt_dir = root / "nn" / "checkpoints"
    models_dir = root / "models"
    data_dir.mkdir(parents=True, exist_ok=True)
    ckpt_dir.mkdir(parents=True, exist_ok=True)
    models_dir.mkdir(parents=True, exist_ok=True)

    t_global = time.time()
    shards: list[str] = []
    for r in range(args.start_round):
        sp = data_dir / f"round{r}.bin"
        if sp.exists():
            shards.append(str(sp))

    for r in range(args.start_round, args.rounds):
        print("=" * 80)
        print(f"EXPERT ITERATION ROUND {r}/{args.rounds - 1}  (elapsed {time.time() - t_global:.0f}s)")
        print("=" * 80, flush=True)

        shard_path = data_dir / f"round{r}.bin"
        prev_hsrnn = ckpt_dir / f"round{r - 1}.hsrnn"
        prev_ckpt = ckpt_dir / f"round{r - 1}.pt"
        cur_hsrnn = ckpt_dir / f"round{r}.hsrnn"
        cur_ckpt = ckpt_dir / f"round{r}.pt"

        # Step A: Export trajectories via Rust + OpenCL RTX 4060
        export_cmd = [
            str(exe),
            "nn-export",
            "--out",
            str(shard_path),
            "--synthetic",
            str(args.synthetic),
            "--beam",
            str(args.beam),
            "--synth-beam",
            str(args.synth_beam),
            "--rollouts",
            str(args.rollouts),
            "--seed",
            str(20261208 + r * 7919),
        ]
        if r > 0:
            if not prev_hsrnn.exists():
                raise FileNotFoundError(f"Expected previous round weights at {prev_hsrnn}")
            export_cmd.extend(["--nn-model", str(prev_hsrnn)])
            # Early round uses slight heuristic safety blend (0.85), later rounds use pure NN (1.0)
            blend = 0.85 if r == 1 else 1.0
            export_cmd.extend(["--nn-blend", f"{blend:.2f}"])

        run_cmd(export_cmd, root)
        shards.append(str(shard_path))

        # Keep up to last 4 rounds in replay buffer
        active_shards = shards[-4:]
        round_lr = args.lr * (0.75 ** r)
        round_epochs = args.epochs if r == 0 else max(22, args.epochs - 4 * min(r, 2))

        train_model(
            shards=active_shards,
            out_hsrnn=str(cur_hsrnn),
            out_ckpt=str(cur_ckpt),
            resume=str(prev_ckpt) if (r > 0 and prev_ckpt.exists()) else None,
            epochs=round_epochs,
            batch_size=args.batch_size,
            lr=round_lr,
            seed=42 + r * 101,
        )

        # Always keep final output synced to latest completed round
        final_model = root / args.out_model
        shutil.copy2(cur_hsrnn, final_model)
        shutil.copy2(cur_ckpt, ckpt_dir / "base_film_resmlp.pt")
        print(f"[Round {r}] Updated {final_model}", flush=True)

    print(f"\nAll {args.rounds} rounds completed in {(time.time() - t_global) / 60.0:.2f} min!")


if __name__ == "__main__":
    main()
