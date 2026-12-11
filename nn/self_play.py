"""Multi-round Dual-Preset Expert Iteration self-play orchestrator on local RTX 4060 (`HSRNN002`).

Round 0: Heuristic bootstrap across ALL canonical presets on BOTH `4032050` & `dummy` (~40 configs)
         + synthetic perturbed configs (70% standard dual-preset, 30% light enemy domain randomization).
Rounds 1..2: NN-Guided Expert Iteration + Heuristic Beam fusion (`--mix-heuristic`) to prevent mode collapse.
Rounds 3..R-1: Pure NN-Guided Expert Iteration (`blend=1.00`) + Lockstep NN Policy Rollouts,
               retraining FiLM-ResMLP-v2 with cross-round Global Best Gap alignment & EMA.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import time
from pathlib import Path

from train import train_model


def run_cmd(cmd: list[str], cwd: Path) -> None:
    print(f"\n>>> {' '.join(cmd)}", flush=True)
    res = subprocess.run(cmd, cwd=str(cwd))
    if res.returncode != 0:
        raise RuntimeError(f"Command failed (exit {res.returncode}): {' '.join(cmd)}")


def main():
    ap = argparse.ArgumentParser(description="Dual-preset Expert Iteration self-play for HSRNN002")
    ap.add_argument("--rounds", type=int, default=6, help="Total rounds (Round 0 bootstrap + R-1 NN self-play)")
    ap.add_argument("--start-round", type=int, default=0, help="Resume from a specific round")
    ap.add_argument("--synthetic", type=int, default=120, help="Synthetic perturbed configs per round")
    ap.add_argument("--beam", type=int, default=1024, help="Beam width for canonical presets during export")
    ap.add_argument("--synth-beam", type=int, default=512, help="Beam width for synthetic configs during export")
    ap.add_argument("--rollouts", type=int, default=8192, help="GPU rollouts per canonical preset")
    ap.add_argument("--synth-rollouts", type=int, default=4096, help="GPU rollouts per synthetic config")
    ap.add_argument("--epochs", type=int, default=36, help="Round-0 training epochs (later rounds decay cleanly)")
    ap.add_argument("--batch-size", type=int, default=4096)
    ap.add_argument("--lr", type=float, default=1.5e-3)
    ap.add_argument("--no-dual-presets", action="store_true", help="Disable dual-preset export for canonical freesr-data")
    ap.add_argument("--out-model", default="models/base_film_resmlp.hsrnn")
    ap.add_argument("--exe", default="target/release/hsr-battle-simulator.exe")
    args = ap.parse_args()

    root = Path(__file__).resolve().parent.parent
    exe = root / args.exe
    if not exe.exists():
        raise FileNotFoundError(f"Simulator binary not found at {exe}; build with `cargo build --release` first.")

    data_dir = root / "nn" / "data" / "v2"
    ckpt_dir = root / "nn" / "checkpoints" / "v2"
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

    epoch_sched = [args.epochs, max(24, args.epochs - 4), max(24, args.epochs - 8), max(24, args.epochs - 8), max(22, args.epochs - 10), max(22, args.epochs - 10)]

    for r in range(args.start_round, args.rounds):
        print("=" * 88)
        print(f"HSRNN002 DUAL-PRESET EXPERT ITERATION ROUND {r}/{args.rounds - 1}  (elapsed {(time.time() - t_global)/60.0:.1f} min)")
        print("=" * 88, flush=True)

        shard_path = data_dir / f"round{r}.bin"
        prev_hsrnn = ckpt_dir / f"round{r - 1}.hsrnn"
        prev_ckpt = ckpt_dir / f"round{r - 1}.pt"
        cur_hsrnn = ckpt_dir / f"round{r}.hsrnn"
        cur_ckpt = ckpt_dir / f"round{r}.pt"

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
            "--synth-rollouts",
            str(args.synth_rollouts),
            "--seed",
            str(20261211 + r * 7919),
        ]
        if not args.no_dual_presets:
            export_cmd.append("--dual-presets")
        if r > 0:
            if not prev_hsrnn.exists():
                raise FileNotFoundError(f"Expected previous round weights at {prev_hsrnn}")
            export_cmd.extend(["--nn-model", str(prev_hsrnn)])
            if r == 1:
                blend = 0.85
                export_cmd.append("--mix-heuristic")
            elif r == 2:
                blend = 0.95
                export_cmd.append("--mix-heuristic")
            else:
                blend = 1.00
            export_cmd.extend(["--nn-blend", f"{blend:.2f}"])

        run_cmd(export_cmd, root)
        shards.append(str(shard_path))

        # Keep up to last 4 rounds in rolling replay buffer
        active_shards = shards[-4:]
        round_lr = args.lr * (0.76 ** r)
        round_epochs = epoch_sched[r] if r < len(epoch_sched) else epoch_sched[-1]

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

        # Always keep canonical base model synced to latest completed round
        final_model = root / args.out_model
        shutil.copy2(cur_hsrnn, final_model)
        shutil.copy2(cur_ckpt, root / "nn" / "checkpoints" / "base_film_resmlp.pt")
        print(f"[Round {r}] Updated {final_model} (total elapsed {(time.time() - t_global)/60.0:.1f} min)", flush=True)

    print(f"\nAll {args.rounds} rounds completed in {(time.time() - t_global) / 60.0:.2f} min!")


if __name__ == "__main__":
    main()
