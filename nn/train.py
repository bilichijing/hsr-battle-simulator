"""RTX 4060 CUDA trainer for FiLM-ResMLP (Expectile Value + Advantage-Weighted Policy)."""

from __future__ import annotations

import argparse
import math
import time
from pathlib import Path

import torch
import torch.nn.functional as F

from dataset import ReplayBufferTensors
from model import FiLMResMLP, export_hsrnn


def expectile_loss(pred: torch.Tensor, target: torch.Tensor, tau: float = 0.85) -> torch.Tensor:
    """Asymmetric expectile loss learning the upper-envelope optimal remaining damage."""
    diff = target - pred
    weight = torch.where(diff >= 0.0, tau, 1.0 - tau)
    # Mild Huber tail beyond 0.5 normalized damage prevents gradient spikes from outlier states
    abs_d = diff.abs()
    quad = torch.minimum(abs_d, torch.tensor(0.5, device=diff.device, dtype=diff.dtype))
    lin = abs_d - quad
    huber_sq = 0.5 * quad * quad + 0.5 * lin
    return weight * (2.0 * huber_sq)


def compute_batch_loss(
    model: FiLMResMLP,
    teams: torch.Tensor,
    batch: dict[str, torch.Tensor],
    tau: float = 0.85,
    pol_temp: float = 0.018,
    pol_weight: float = 0.35,
    ent_weight: float = 0.006,
    label_smoothing: float = 0.04,
) -> tuple[torch.Tensor, dict[str, float]]:
    t_feats = teams[batch["cfg_idx"]]
    states = batch["states"]
    actions = batch["actions"]
    rem = batch["rem"]
    gap = batch["gap"]
    base_w = batch["weights"]
    src = batch["src"]

    val_pred, logits = model(t_feats, states)

    # 1. Value loss: asymmetric expectile regression over ALL states (including explore rollouts!)
    v_per = expectile_loss(val_pred.float(), rem.float(), tau=tau)
    v_w = torch.clamp(base_w.float(), min=0.25, max=2.5)
    v_loss = (v_per * v_w).sum() / v_w.sum().clamp_min(1.0)

    # 2. Policy loss: masked cross-entropy with legal-only label smoothing weighted toward elite trajectories
    legal_mask = states[:, 104:112] > 0.5
    legal_cnt = legal_mask.sum(dim=-1)
    is_decision = legal_cnt >= 2

    masked_logits = logits.float().masked_fill(~legal_mask, -1e9)
    log_probs = F.log_softmax(masked_logits, dim=-1)
    probs = log_probs.exp()
    nll_hard = -log_probs.gather(dim=-1, index=actions.unsqueeze(-1)).squeeze(-1)
    if label_smoothing > 0.0:
        # Smooth strictly across legal actions only (zero mass on illegal actions!)
        safe_lp = torch.where(legal_mask, log_probs, torch.zeros_like(log_probs))
        nll_uni = -safe_lp.sum(dim=-1) / legal_cnt.float().clamp_min(1.0)
        nll = (1.0 - label_smoothing) * nll_hard + label_smoothing * nll_uni
    else:
        nll = nll_hard

    # Exponential advantage weighting by optimality gap; drop bad explore rollouts from policy imitation
    opt_w = torch.exp(-gap.float() / max(pol_temp, 1e-4))
    bad_explore = (src == 4) & (gap > 0.025)
    p_w = torch.where(is_decision & (~bad_explore), base_w.float() * opt_w, torch.zeros_like(opt_w))
    p_w_sum = p_w.sum()
    if p_w_sum > 1e-4:
        p_loss = (nll * p_w).sum() / p_w_sum
        ent = -(probs * log_probs.clamp_min(-30.0)).sum(dim=-1)
        ent_mean = (ent * p_w).sum() / p_w_sum
    else:
        p_loss = torch.zeros((), device=states.device)
        ent_mean = torch.zeros((), device=states.device)

    total_loss = v_loss + pol_weight * p_loss - ent_weight * ent_mean

    with torch.no_grad():
        mae = (val_pred.float() - rem.float()).abs().mean().item()
        elite_dec = is_decision & (gap <= 0.01)
        if elite_dec.any():
            pred_a = masked_logits[elite_dec].argmax(dim=-1)
            top1 = (pred_a == actions[elite_dec]).float().mean().item()
        else:
            top1 = 0.0

    metrics = {
        "loss": total_loss.item(),
        "v_loss": v_loss.item(),
        "p_loss": p_loss.item(),
        "mae": mae,
        "top1": top1,
        "ent": ent_mean.item(),
    }
    return total_loss, metrics


@torch.no_grad()
def evaluate(
    model: FiLMResMLP,
    buf: ReplayBufferTensors,
    device: torch.device,
    batch_size: int = 8192,
    tau: float = 0.85,
    pol_temp: float = 0.018,
    pol_weight: float = 0.35,
    ent_weight: float = 0.006,
) -> dict[str, float]:
    model.eval()
    teams_gpu = buf.teams.to(device, non_blocking=True)
    n = buf.n_val
    acc = {"loss": 0.0, "v_loss": 0.0, "p_loss": 0.0, "mae": 0.0, "top1": 0.0, "ent": 0.0}
    total_cnt = 0
    for start in range(0, n, batch_size):
        end = min(start + batch_size, n)
        b = {k: v[start:end].to(device, non_blocking=True) for k, v in buf.val.items()}
        with torch.amp.autocast(device_type=device.type, dtype=torch.bfloat16, enabled=(device.type == "cuda")):
            _, m = compute_batch_loss(model, teams_gpu, b, tau, pol_temp, pol_weight, ent_weight)
        bs = end - start
        for k in acc:
            acc[k] += m[k] * bs
        total_cnt += bs
    return {k: v / max(total_cnt, 1) for k, v in acc.items()}


def train_model(
    shards: list[str],
    out_hsrnn: str,
    out_ckpt: str,
    resume: str | None = None,
    epochs: int = 35,
    batch_size: int = 4096,
    lr: float = 1.5e-3,
    weight_decay: float = 1e-4,
    tau: float = 0.85,
    pol_temp: float = 0.018,
    pol_weight: float = 0.35,
    ent_weight: float = 0.006,
    round_decay: float = 0.85,
    seed: int = 42,
) -> dict[str, float]:
    torch.manual_seed(seed)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    if device.type == "cuda":
        torch.backends.cuda.matmul.allow_tf32 = True
        torch.backends.cudnn.allow_tf32 = True
        gpu_name = torch.cuda.get_device_name(0)
    else:
        gpu_name = "CPU"

    t0 = time.time()
    buf = ReplayBufferTensors(shards, round_decay=round_decay, seed=seed, device=device)
    print(
        f"[Train] Device={gpu_name} | Shards={len(shards)} | Configs={buf.num_configs} "
        f"| Train={buf.n_train:,} | Val={buf.n_val:,} | BufferOn={buf.store_device}"
    )

    model = FiLMResMLP().to(device)
    if resume and Path(resume).exists():
        ckpt = torch.load(resume, map_location=device, weights_only=True)
        state_dict = ckpt["model"] if isinstance(ckpt, dict) and "model" in ckpt else ckpt
        model.load_state_dict(state_dict)
        print(f"[Train] Warm-started weights from {resume}")

    n_params = sum(p.numel() for p in model.parameters())
    print(f"[Train] FiLMResMLP params={n_params:,} ({n_params * 4 / 1e6:.2f} MB FP32)")

    opt = torch.optim.AdamW(model.parameters(), lr=lr, weight_decay=weight_decay)
    steps_per_epoch = max(1, math.ceil(buf.n_train / batch_size))
    total_steps = epochs * steps_per_epoch
    warmup_steps = min(steps_per_epoch * 2, max(1, total_steps // 10))

    def lr_lambda(step: int) -> float:
        if step < warmup_steps:
            return float(step + 1) / float(warmup_steps)
        prog = float(step - warmup_steps) / float(max(1, total_steps - warmup_steps))
        return 0.05 + 0.95 * 0.5 * (1.0 + math.cos(math.pi * prog))

    sched = torch.optim.lr_scheduler.LambdaLR(opt, lr_lambda)
    teams_gpu = buf.teams.to(device, non_blocking=True)

    best_val_loss = float("inf")
    best_metrics: dict[str, float] = {}
    Path(out_ckpt).parent.mkdir(parents=True, exist_ok=True)
    Path(out_hsrnn).parent.mkdir(parents=True, exist_ok=True)

    for ep in range(1, epochs + 1):
        model.train()
        perm = torch.randperm(buf.n_train, device=buf.store_device)
        tr_loss = 0.0
        tr_mae = 0.0
        tr_top1 = 0.0
        n_batches = 0

        for start in range(0, buf.n_train, batch_size):
            idx = perm[start : start + batch_size]
            b = {k: v[idx].to(device, non_blocking=True) for k, v in buf.train.items()}
            opt.zero_grad(set_to_none=True)
            with torch.amp.autocast(
                device_type=device.type, dtype=torch.bfloat16, enabled=(device.type == "cuda")
            ):
                loss, m = compute_batch_loss(
                    model, teams_gpu, b, tau, pol_temp, pol_weight, ent_weight
                )
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            opt.step()
            sched.step()
            tr_loss += m["loss"]
            tr_mae += m["mae"]
            tr_top1 += m["top1"]
            n_batches += 1

        val_m = evaluate(model, buf, device, batch_size * 2, tau, pol_temp, pol_weight, ent_weight)
        improved = val_m["loss"] < best_val_loss
        if improved:
            best_val_loss = val_m["loss"]
            best_metrics = dict(val_m)
            torch.save({"model": model.state_dict(), "val": val_m, "epoch": ep}, out_ckpt)
            export_hsrnn(model, out_hsrnn)

        if ep == 1 or ep % 5 == 0 or ep == epochs or improved:
            star = "*" if improved else " "
            print(
                f"  Ep {ep:02d}/{epochs:02d} {star} | tr_loss={tr_loss/n_batches:.4f} mae={tr_mae/n_batches:.4f} top1={tr_top1/n_batches*100:.1f}% "
                f"| val_loss={val_m['loss']:.4f} v={val_m['v_loss']:.4f} p={val_m['p_loss']:.4f} "
                f"mae={val_m['mae']:.4f} top1={val_m['top1']*100:.1f}% ent={val_m['ent']:.3f} "
                f"| lr={sched.get_last_lr()[0]:.2e}"
            )

    elapsed = time.time() - t0
    print(
        f"[Train] Done in {elapsed:.1f}s | Best val_loss={best_val_loss:.4f} "
        f"(mae={best_metrics.get('mae', 0):.4f}, top1={best_metrics.get('top1', 0)*100:.1f}%) "
        f"-> {out_hsrnn}"
    )
    return best_metrics


def main():
    ap = argparse.ArgumentParser(description="Train FiLM-ResMLP on RTX 4060")
    ap.add_argument("--shards", nargs="+", required=True, help="One or more HSRDS001 .bin shards")
    ap.add_argument("--out-hsrnn", default="models/base_film_resmlp.hsrnn")
    ap.add_argument("--out-ckpt", default="nn/checkpoints/base_film_resmlp.pt")
    ap.add_argument("--resume", default=None)
    ap.add_argument("--epochs", type=int, default=35)
    ap.add_argument("--batch-size", type=int, default=4096)
    ap.add_argument("--lr", type=float, default=1.5e-3)
    ap.add_argument("--tau", type=float, default=0.85)
    ap.add_argument("--pol-temp", type=float, default=0.018)
    ap.add_argument("--pol-weight", type=float, default=0.35)
    ap.add_argument("--ent-weight", type=float, default=0.006)
    ap.add_argument("--round-decay", type=float, default=0.85)
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args()

    train_model(
        shards=args.shards,
        out_hsrnn=args.out_hsrnn,
        out_ckpt=args.out_ckpt,
        resume=args.resume,
        epochs=args.epochs,
        batch_size=args.batch_size,
        lr=args.lr,
        tau=args.tau,
        pol_temp=args.pol_temp,
        pol_weight=args.pol_weight,
        ent_weight=args.ent_weight,
        round_decay=args.round_decay,
        seed=args.seed,
    )


if __name__ == "__main__":
    main()
