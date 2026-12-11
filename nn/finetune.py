"""Single-config test-time fine-tuning on RTX 4060 (`HSRNN002`) supporting 4032050, dummy, and custom enemy settings."""

from __future__ import annotations

import argparse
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
    ap = argparse.ArgumentParser(description="Fine-tune FiLM-ResMLP HSRNN002 on a single freesr-data preset")
    ap.add_argument("--freesr", required=True, help="Target freesr-data JSON path")
    ap.add_argument("--base-ckpt", default="nn/checkpoints/base_film_resmlp.pt")
    ap.add_argument("--base-hsrnn", default="models/base_film_resmlp.hsrnn")
    ap.add_argument("--out-hsrnn", default="nn/checkpoints/finetuned.hsrnn")
    ap.add_argument("--rounds", type=int, default=2)
    ap.add_argument("--export-beam", type=int, default=1024)
    ap.add_argument("--export-rollouts", type=int, default=8192)
    ap.add_argument("--final-beam", type=int, default=4096)
    ap.add_argument("--final-rollouts", type=int, default=32768)
    ap.add_argument("--epochs", type=int, default=24)
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--enemy-preset", default=None, help="Enemy preset: 4032050 or dummy")
    ap.add_argument("--enemies", type=int, default=None)
    ap.add_argument("--toughness", type=float, default=None)
    ap.add_argument("--enemy-speed", type=float, default=None)
    ap.add_argument("--max-av", type=float, default=None)
    ap.add_argument("--all-weakness", action="store_true")
    ap.add_argument("--no-all-weakness", action="store_true")
    ap.add_argument("--save-rotation", action="store_true")
    ap.add_argument("--exe", default="target/release/hsr-battle-simulator.exe")
    args = ap.parse_args()

    root = Path(__file__).resolve().parent.parent
    exe = root / args.exe
    target = Path(args.freesr)
    if not target.is_absolute():
        target = root / target
    preset_tag = args.enemy_preset or "default"
    stem = f"{target.stem}_{preset_tag}"

    data_dir = root / "nn" / "data" / f"ft_{stem}"
    data_dir.mkdir(parents=True, exist_ok=True)
    ft_ckpt = root / "nn" / "checkpoints" / f"ft_{stem}.pt"
    ft_hsrnn = root / args.out_hsrnn

    env_flags: list[str] = []
    if args.enemy_preset is not None:
        env_flags.extend(["--enemy-preset", str(args.enemy_preset)])
    if args.enemies is not None:
        env_flags.extend(["--enemies", str(args.enemies)])
    if args.toughness is not None:
        env_flags.extend(["--toughness", str(args.toughness)])
    if args.enemy_speed is not None:
        env_flags.extend(["--enemy-speed", str(args.enemy_speed)])
    if args.max_av is not None:
        env_flags.extend(["--max-av", str(args.max_av)])
    if args.all_weakness:
        env_flags.append("--all-weakness")
    if args.no_all_weakness:
        env_flags.append("--no-all-weakness")

    t0 = time.time()
    cur_hsrnn = root / args.base_hsrnn
    cur_ckpt = root / args.base_ckpt
    shards: list[str] = []

    for r in range(args.rounds):
        shard_p = data_dir / f"ft_round{r}.bin"
        cmd = [
            str(exe),
            "nn-export",
            "--single-freesr",
            str(target),
            "--out",
            str(shard_p),
            "--nn-model",
            str(cur_hsrnn),
            "--beam",
            str(args.export_beam),
            "--rollouts",
            str(args.export_rollouts),
            "--seed",
            str(991000 + r * 3571),
        ] + env_flags
        run_cmd(cmd, root)
        shards.append(str(shard_p))

        train_model(
            shards=shards,
            out_hsrnn=str(ft_hsrnn),
            out_ckpt=str(ft_ckpt),
            resume=str(cur_ckpt) if cur_ckpt.exists() else None,
            epochs=args.epochs,
            batch_size=1024,
            lr=args.lr * (0.7 ** r),
            pol_temp=0.010,
            pol_weight=0.45,
            ent_weight=0.004,
            seed=777 + r,
        )
        cur_hsrnn = ft_hsrnn
        cur_ckpt = ft_ckpt

    # Final high-width NN search + policy rollout on target preset
    search_cmd = [
        str(exe),
        "nn-search",
        "--freesr",
        str(target),
        "--nn-model",
        str(ft_hsrnn),
        "--beam",
        str(args.final_beam),
        "--rollouts",
        str(args.final_rollouts),
        "--no-timeline",
    ] + env_flags
    if args.save_rotation:
        search_cmd.append("--save-rotation")
    run_cmd(search_cmd, root)
    print(f"\n[FineTune] Completed in {time.time() - t0:.1f}s -> {ft_hsrnn}")


if __name__ == "__main__":
    main()
