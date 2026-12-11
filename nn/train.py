"""RTX 4060 CUDA trainer for FiLM-ResMLP HSRNN002 (Expectile Value + Advantage Policy + EMA)."""

from __future__ import annotations

import argparse
import copy
import math
import time
from pathlib import Path

import torch
import torch.nn.functional as F

from dataset import ReplayBufferTensors
from model import (
    FiLMResMLP,
    LEGAL_MASK_OFFSET,
    NN_NUM_OPS,
    TEAM_FEAT_IDX_IS_4032050,
    export_hsrnn,
)


def expectile_loss(pred: torch.Tensor, target: torch.Tensor, tau: float = 0.88) -> torch.Tensor:
    """Asymmetric expectile loss learning the upper-envelope optimal remaining damage."""
    diff = target - pred
    weight = torch.where(diff >= 0.0, tau, 1.0 - tau)
    abs_d = diff.abs()
    quad = torch.minimum(abs_d, torch.tensor(0.5, device=diff.device, dtype=diff.dtype))
    lin = abs_d - quad
    huber_sq = 0.5 * quad * quad + 0.5 * lin
    return weight * (2.0 * huber_sq)


# Continuous indices in TEAM_FEAT_DIM=96 safe for tiny training-only Gaussian jitter
# (panels, speeds, toughness, max_av, enemy_atk, enemy_res, enemy_level, auto_scale — never binary flags!)
CONTINUOUS_TEAM_INDICES = list(range(0, 38)) + [63, 64, 66, 67, 76, 78, 86]


def compute_batch_loss(
    model: FiLMResMLP,
    teams: torch.Tensor,
    batch: dict[str, torch.Tensor],
    tau: float = 0.88,
    val_weight: float = 25.0,
    pol_temp: float = 0.018,
    pol_weight: float = 0.15,
    ent_weight: float = 0.004,
    label_smoothing: float = 0.06,
    logit_l2: float = 1e-3,
    team_noise_std: float = 0.0,
    cont_mask: torch.Tensor | None = None,
) -> tuple[torch.Tensor, dict[str, float]]:
    t_feats = teams[batch["cfg_idx"]]
    t_feats_in = t_feats
    if team_noise_std > 0.0 and model.training and cont_mask is not None:
        t_feats_in = t_feats + torch.randn_like(t_feats) * (team_noise_std * cont_mask)
    states = batch["states"]
    actions = batch["actions"]
    rem = batch["rem"]
    gap = batch["gap"]
    base_w = batch["weights"]
    src = batch["src"]

    val_pred, logits = model(t_feats_in, states)

    # 1. Value loss: asymmetric expectile regression over ALL states (including explore rollouts!)
    v_per = expectile_loss(val_pred.float(), rem.float(), tau=tau)
    v_w = torch.clamp(base_w.float(), min=0.25, max=2.5)
    v_loss = (v_per * v_w).sum() / v_w.sum().clamp_min(1.0)

    # 2. Policy loss: masked cross-entropy with legal-only label smoothing weighted toward elite trajectories
    legal_mask = states[:, LEGAL_MASK_OFFSET : LEGAL_MASK_OFFSET + NN_NUM_OPS] > 0.5
    legal_cnt = legal_mask.sum(dim=-1)
    is_decision = legal_cnt >= 2

    masked_logits = logits.float().masked_fill(~legal_mask, -1e9)
    log_probs = F.log_softmax(masked_logits, dim=-1)
    probs = log_probs.exp()
    nll_hard = -log_probs.gather(dim=-1, index=actions.unsqueeze(-1)).squeeze(-1)
    if label_smoothing > 0.0:
        safe_lp = torch.where(legal_mask, log_probs, torch.zeros_like(log_probs))
        nll_uni = -safe_lp.sum(dim=-1) / legal_cnt.float().clamp_min(1.0)
        nll = (1.0 - label_smoothing) * nll_hard + label_smoothing * nll_uni
    else:
        nll = nll_hard

    opt_w = torch.exp(-gap.float() / max(pol_temp, 1e-4))
    bad_explore = (src == 4) & (gap > 0.025)
    p_w = torch.where(is_decision & (~bad_explore), base_w.float() * opt_w, torch.zeros_like(opt_w))
    p_w_sum = p_w.sum()
    if p_w_sum > 1e-4:
        p_loss = (nll * p_w).sum() / p_w_sum
        ent = -(probs * log_probs.clamp_min(-30.0)).sum(dim=-1)
        ent_mean = (ent * p_w).sum() / p_w_sum
        # Mild L2 logit calibration keeps predicted probabilities well-calibrated on unseen configs
        safe_l = torch.where(legal_mask, logits.float(), torch.zeros_like(logits.float()))
        l2_per = (safe_l * safe_l).sum(dim=-1) / legal_cnt.float().clamp_min(1.0)
        l2_pen = (l2_per * p_w).sum() / p_w_sum
    else:
        p_loss = torch.zeros((), device=states.device)
        ent_mean = torch.zeros((), device=states.device)
        l2_pen = torch.zeros((), device=states.device)

    total_loss = val_weight * v_loss + pol_weight * (p_loss + logit_l2 * l2_pen) - ent_weight * ent_mean

    with torch.no_grad():
        abs_err = (val_pred.float() - rem.float()).abs()
        mae = abs_err.mean().item()
        elite_dec = is_decision & (gap <= 0.01)
        if elite_dec.any():
            pred_a = masked_logits[elite_dec].argmax(dim=-1)
            top1_hits = (pred_a == actions[elite_dec]).float().sum().item()
            top1_cnt = int(elite_dec.sum().item())
            top1 = top1_hits / max(top1_cnt, 1)
        else:
            top1_hits = 0.0
            top1_cnt = 0
            top1 = 0.0

        # Per-preset breakdown (4032050 vs dummy)
        is_bt = t_feats[:, TEAM_FEAT_IDX_IS_4032050] > 0.5
        bt_n = int(is_bt.sum().item())
        dm_n = int((~is_bt).sum().item())
        bt_mae_sum = abs_err[is_bt].sum().item() if bt_n > 0 else 0.0
        dm_mae_sum = abs_err[~is_bt].sum().item() if dm_n > 0 else 0.0
        bt_ed = elite_dec & is_bt
        dm_ed = elite_dec & (~is_bt)
        bt_t1_cnt = int(bt_ed.sum().item())
        dm_t1_cnt = int(dm_ed.sum().item())
        bt_t1_hits = (masked_logits[bt_ed].argmax(dim=-1) == actions[bt_ed]).float().sum().item() if bt_t1_cnt > 0 else 0.0
        dm_t1_hits = (masked_logits[dm_ed].argmax(dim=-1) == actions[dm_ed]).float().sum().item() if dm_t1_cnt > 0 else 0.0

    metrics = {
        "loss": total_loss.item(),
        "v_loss": v_loss.item(),
        "p_loss": p_loss.item(),
        "mae": mae,
        "top1": top1,
        "top1_hits": top1_hits,
        "top1_cnt": float(top1_cnt),
        "ent": ent_mean.item(),
        "bt_n": float(bt_n),
        "dm_n": float(dm_n),
        "bt_mae_sum": bt_mae_sum,
        "dm_mae_sum": dm_mae_sum,
        "bt_t1_hits": bt_t1_hits,
        "bt_t1_cnt": float(bt_t1_cnt),
        "dm_t1_hits": dm_t1_hits,
        "dm_t1_cnt": float(dm_t1_cnt),
    }
    return total_loss, metrics


@torch.no_grad()
def evaluate(
    model: FiLMResMLP,
    buf: ReplayBufferTensors,
    device: torch.device,
    batch_size: int = 8192,
    tau: float = 0.88,
    val_weight: float = 25.0,
    pol_temp: float = 0.018,
    pol_weight: float = 0.15,
    ent_weight: float = 0.004,
) -> dict[str, float]:
    model.eval()
    teams_gpu = buf.teams.to(device, non_blocking=True)
    n = buf.n_val
    acc = {"loss": 0.0, "v_loss": 0.0, "p_loss": 0.0, "mae": 0.0, "ent": 0.0}
    sums = {
        "top1_hits": 0.0,
        "top1_cnt": 0.0,
        "bt_n": 0.0,
        "dm_n": 0.0,
        "bt_mae_sum": 0.0,
        "dm_mae_sum": 0.0,
        "bt_t1_hits": 0.0,
        "bt_t1_cnt": 0.0,
        "dm_t1_hits": 0.0,
        "dm_t1_cnt": 0.0,
    }
    total_cnt = 0
    for start in range(0, n, batch_size):
        end = min(start + batch_size, n)
        b = {k: v[start:end].to(device, non_blocking=True) for k, v in buf.val.items()}
        with torch.amp.autocast(
            device_type=device.type, dtype=torch.bfloat16, enabled=(device.type == "cuda")
        ):
            _, m = compute_batch_loss(
                model, teams_gpu, b, tau, val_weight, pol_temp, pol_weight, ent_weight
            )
        bs = end - start
        for k in acc:
            acc[k] += m[k] * bs
        for k in sums:
            sums[k] += m[k]
        total_cnt += bs

    out = {k: v / max(total_cnt, 1) for k, v in acc.items()}
    out["top1"] = sums["top1_hits"] / max(sums["top1_cnt"], 1.0)
    out["bt_n"] = sums["bt_n"]
    out["dm_n"] = sums["dm_n"]
    out["bt_mae"] = sums["bt_mae_sum"] / max(sums["bt_n"], 1.0)
    out["dm_mae"] = sums["dm_mae_sum"] / max(sums["dm_n"], 1.0)
    out["bt_top1"] = sums["bt_t1_hits"] / max(sums["bt_t1_cnt"], 1.0)
    out["dm_top1"] = sums["dm_t1_hits"] / max(sums["dm_t1_cnt"], 1.0)
    return out


@torch.no_grad()
def update_ema(ema_model: FiLMResMLP, model: FiLMResMLP, decay: float) -> None:
    one_m = 1.0 - decay
    for ep, mp in zip(ema_model.parameters(), model.parameters()):
        ep.mul_(decay).add_(mp, alpha=one_m)


def train_model(
    shards: list[str],
    out_hsrnn: str,
    out_ckpt: str,
    resume: str | None = None,
    epochs: int = 35,
    batch_size: int = 4096,
    lr: float = 1.5e-3,
    weight_decay: float = 1e-2,
    tau: float = 0.88,
    val_weight: float = 25.0,
    pol_temp: float = 0.018,
    pol_weight: float = 0.15,
    ent_weight: float = 0.004,
    round_decay: float = 0.88,
    ema_decay: float = 0.995,
    team_noise_std: float = 0.015,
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
    is_single_cfg = buf.num_configs < 12
    eff_team_drop = 0.0 if is_single_cfg else 0.15
    eff_state_drop = 0.05 if is_single_cfg else 0.10
    eff_wd = min(weight_decay, 1e-3) if is_single_cfg else weight_decay
    eff_noise = 0.0 if is_single_cfg else team_noise_std
    print(
        f"[Train] Device={gpu_name} | Shards={len(shards)} | UniqCfgs={buf.num_configs} (raw={buf.num_raw_configs}) "
        f"| Train={buf.n_train:,} | Val={buf.n_val:,} | BufferOn={buf.store_device} "
        f"| Reg(tdrop={eff_team_drop:.2f}, sdrop={eff_state_drop:.2f}, wd={eff_wd:.0e}, tnoise={eff_noise:.3f})"
    )

    model = FiLMResMLP(team_dropout=eff_team_drop, state_dropout=eff_state_drop).to(device)
    if resume and Path(resume).exists():
        ckpt = torch.load(resume, map_location=device, weights_only=True)
        state_dict = ckpt["model"] if isinstance(ckpt, dict) and "model" in ckpt else ckpt
        model.load_state_dict(state_dict)
        print(f"[Train] Warm-started weights from {resume}")

    n_params = sum(p.numel() for p in model.parameters())
    print(f"[Train] FiLMResMLP-v2 params={n_params:,} ({n_params * 4 / 1e6:.2f} MB FP32)")

    decay_params = [p for n, p in model.named_parameters() if p.ndim >= 2]
    nodecay_params = [p for n, p in model.named_parameters() if p.ndim < 2]
    opt = torch.optim.AdamW(
        [
            {"params": decay_params, "weight_decay": eff_wd},
            {"params": nodecay_params, "weight_decay": 0.0},
        ],
        lr=lr,
    )
    steps_per_epoch = max(1, math.ceil(buf.n_train / batch_size))
    total_steps = epochs * steps_per_epoch
    warmup_steps = min(steps_per_epoch * 2, max(1, total_steps // 10))

    # Adaptive EMA decay so short single-config fine-tuning never lags behind
    eff_ema_decay = min(ema_decay, 1.0 - 1.0 / max(total_steps * 0.15, 20.0)) if ema_decay > 0.0 else 0.0
    ema_model = copy.deepcopy(model).eval() if eff_ema_decay > 0.0 else None

    def lr_lambda(step: int) -> float:
        if step < warmup_steps:
            return float(step + 1) / float(warmup_steps)
        prog = float(step - warmup_steps) / float(max(1, total_steps - warmup_steps))
        return 0.05 + 0.95 * 0.5 * (1.0 + math.cos(math.pi * prog))

    sched = torch.optim.lr_scheduler.LambdaLR(opt, lr_lambda)
    teams_gpu = buf.teams.to(device, non_blocking=True)
    cont_mask = torch.zeros(teams_gpu.shape[1], device=device, dtype=teams_gpu.dtype)
    cont_mask[CONTINUOUS_TEAM_INDICES] = 1.0

    best_val_loss = float("inf")
    best_metrics: dict[str, float] = {}
    Path(out_ckpt).parent.mkdir(parents=True, exist_ok=True)
    Path(out_hsrnn).parent.mkdir(parents=True, exist_ok=True)

    global_step = 0
    for ep in range(1, epochs + 1):
        model.train()
        perm = torch.randperm(buf.n_train, device=buf.store_device)
        tr_loss = 0.0
        tr_mae = 0.0
        tr_top1_hits = 0.0
        tr_top1_cnt = 0.0
        n_batches = 0

        for start in range(0, buf.n_train, batch_size):
            idx = perm[start : start + batch_size]
            b = {k: v[idx].to(device, non_blocking=True) for k, v in buf.train.items()}
            opt.zero_grad(set_to_none=True)
            with torch.amp.autocast(
                device_type=device.type, dtype=torch.bfloat16, enabled=(device.type == "cuda")
            ):
                loss, m = compute_batch_loss(
                    model,
                    teams_gpu,
                    b,
                    tau=tau,
                    val_weight=val_weight,
                    pol_temp=pol_temp,
                    pol_weight=pol_weight,
                    ent_weight=ent_weight,
                    team_noise_std=eff_noise,
                    cont_mask=cont_mask,
                )
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            opt.step()
            sched.step()
            global_step += 1
            if ema_model is not None:
                step_d = min(eff_ema_decay, (1.0 + global_step) / (10.0 + global_step))
                update_ema(ema_model, model, step_d)

            tr_loss += m["loss"]
            tr_mae += m["mae"]
            tr_top1_hits += m["top1_hits"]
            tr_top1_cnt += m["top1_cnt"]
            n_batches += 1

        val_raw = evaluate(
            model, buf, device, batch_size * 2, tau, val_weight, pol_temp, pol_weight, ent_weight
        )
        eval_model = model
        val_m = val_raw
        src_tag = "raw"
        if ema_model is not None:
            val_ema = evaluate(
                ema_model, buf, device, batch_size * 2, tau, val_weight, pol_temp, pol_weight, ent_weight
            )
            if val_ema["loss"] <= val_raw["loss"]:
                eval_model = ema_model
                val_m = val_ema
                src_tag = "ema"

        improved = val_m["loss"] < best_val_loss
        if improved:
            best_val_loss = val_m["loss"]
            best_metrics = dict(val_m)
            torch.save({"model": eval_model.state_dict(), "val": val_m, "epoch": ep, "src": src_tag}, out_ckpt)
            export_hsrnn(eval_model, out_hsrnn)

        if ep == 1 or ep % 5 == 0 or ep == epochs or improved:
            star = "*" if improved else " "
            tr_t1 = tr_top1_hits / max(tr_top1_cnt, 1.0) * 100.0
            preset_str = ""
            if val_m["bt_n"] > 0 and val_m["dm_n"] > 0:
                preset_str = (
                    f" | bt(4032050):mae={val_m['bt_mae']:.4f}/t1={val_m['bt_top1']*100:.1f}%"
                    f" dm:mae={val_m['dm_mae']:.4f}/t1={val_m['dm_top1']*100:.1f}%"
                )
            print(
                f"  Ep {ep:02d}/{epochs:02d} {star}[{src_tag}] | tr={tr_loss/n_batches:.4f} mae={tr_mae/n_batches:.4f} t1={tr_t1:.1f}% "
                f"| val={val_m['loss']:.4f} v={val_m['v_loss']:.4f} p={val_m['p_loss']:.4f} "
                f"mae={val_m['mae']:.4f} t1={val_m['top1']*100:.1f}%{preset_str} "
                f"| lr={sched.get_last_lr()[0]:.2e}",
                flush=True,
            )

    elapsed = time.time() - t0
    print(
        f"[Train] Done in {elapsed:.1f}s | Best val_loss={best_val_loss:.4f} "
        f"(mae={best_metrics.get('mae', 0):.4f}, top1={best_metrics.get('top1', 0)*100:.1f}%) "
        f"-> {out_hsrnn}",
        flush=True,
    )
    return best_metrics


def main():
    ap = argparse.ArgumentParser(description="Train FiLM-ResMLP HSRNN002 on RTX 4060")
    ap.add_argument("--shards", nargs="+", required=True, help="One or more HSRDS002 .bin shards")
    ap.add_argument("--out-hsrnn", default="models/base_film_resmlp.hsrnn")
    ap.add_argument("--out-ckpt", default="nn/checkpoints/base_film_resmlp.pt")
    ap.add_argument("--resume", default=None)
    ap.add_argument("--epochs", type=int, default=35)
    ap.add_argument("--batch-size", type=int, default=4096)
    ap.add_argument("--lr", type=float, default=1.5e-3)
    ap.add_argument("--tau", type=float, default=0.88)
    ap.add_argument("--val-weight", type=float, default=25.0)
    ap.add_argument("--pol-temp", type=float, default=0.018)
    ap.add_argument("--pol-weight", type=float, default=0.15)
    ap.add_argument("--ent-weight", type=float, default=0.004)
    ap.add_argument("--round-decay", type=float, default=0.88)
    ap.add_argument("--ema-decay", type=float, default=0.995)
    ap.add_argument("--team-noise", type=float, default=0.015)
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
        val_weight=args.val_weight,
        pol_temp=args.pol_temp,
        pol_weight=args.pol_weight,
        ent_weight=args.ent_weight,
        round_decay=args.round_decay,
        ema_decay=args.ema_decay,
        team_noise_std=args.team_noise,
        seed=args.seed,
    )


if __name__ == "__main__":
    main()
