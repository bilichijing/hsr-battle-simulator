"""Fast binary shard loader (`HSRDS002`) for HSR FiLM-ResMLP training on RTX 4060.

Upgrades over v1:
- `TEAM_FEAT_DIM = 96`, `STATE_FEAT_DIM = 176`, `SAMPLE_RECORD_SIZE = 736` bytes.
- Cross-round Global Best Gap alignment: groups identical `(loadout, enemy_env)` fingerprints
  across all loaded shards and computes `gap = max(global_best - final_norm_dmg, 0.0)`.
- Leakage-free stratified validation split by unique config fingerprint and enemy preset
  (`4032050` vs `dummy`), so both wooden dummies are evaluated cleanly without cross-round leak.
- Safe RTX 4060 VRAM placement up to 3.0 GB (seamless fallback to pinned CPU memory beyond 3.0 GB).
"""

from __future__ import annotations

import struct
from pathlib import Path
import numpy as np
import torch

from model import (
    TEAM_FEAT_DIM,
    STATE_FEAT_DIM,
    TEAM_FEAT_IDX_IS_4032050,
)

DS_MAGIC = b"HSRDS002"
DS_FORMAT_VERSION = 2
SAMPLE_RECORD_SIZE = STATE_FEAT_DIM * 4 + 32  # 736 bytes

SAMPLE_DTYPE = np.dtype(
    [
        ("state", "<f4", (STATE_FEAT_DIM,)),
        ("config_idx", "<u4"),
        ("action", "<u4"),
        ("cur_norm_dmg", "<f4"),
        ("final_norm_dmg", "<f4"),
        ("rem_norm_dmg", "<f4"),
        ("best_config_norm_dmg", "<f4"),
        ("sample_weight", "<f4"),
        ("source_kind", "<u4"),
    ]
)
assert SAMPLE_DTYPE.itemsize == SAMPLE_RECORD_SIZE


def load_shard(path: str | Path) -> tuple[np.ndarray, np.ndarray]:
    """Load one `.bin` shard -> `(teams[C, 96], samples[N] structured array)`."""
    path = Path(path)
    with open(path, "rb") as f:
        hdr = f.read(32)
        magic, ver, n_cfg, n_samp, t_dim, s_dim, rec_sz = struct.unpack("<8s6I", hdr)
        if magic != DS_MAGIC or ver != DS_FORMAT_VERSION:
            raise ValueError(f"Bad dataset header in {path}: magic={magic!r}, ver={ver}")
        if (t_dim, s_dim, rec_sz) != (TEAM_FEAT_DIM, STATE_FEAT_DIM, SAMPLE_RECORD_SIZE):
            raise ValueError(f"Schema mismatch in {path}: {(t_dim, s_dim, rec_sz)}")
        teams = np.fromfile(f, dtype="<f4", count=n_cfg * TEAM_FEAT_DIM).reshape(
            n_cfg, TEAM_FEAT_DIM
        )
        samples = np.fromfile(f, dtype=SAMPLE_DTYPE, count=n_samp)
    return teams, samples


class ReplayBufferTensors:
    """Merged multi-round dataset with global best-gap alignment and preset-stratified val split."""

    def __init__(
        self,
        shard_paths: list[str | Path],
        round_decay: float = 0.88,
        val_frac: float = 0.08,
        seed: int = 42,
        device: torch.device | str = "cuda",
    ):
        teams_list: list[np.ndarray] = []
        state_list: list[np.ndarray] = []
        cfg_idx_list: list[np.ndarray] = []
        act_list: list[np.ndarray] = []
        final_list: list[np.ndarray] = []
        best_list: list[np.ndarray] = []
        rem_list: list[np.ndarray] = []
        wt_list: list[np.ndarray] = []
        src_list: list[np.ndarray] = []

        cfg_offset = 0
        n_shards = len(shard_paths)
        for s_idx, sp in enumerate(shard_paths):
            teams, samps = load_shard(sp)
            if samps.size == 0:
                continue
            recency = round_decay ** (n_shards - 1 - s_idx)
            teams_list.append(teams)
            state_list.append(samps["state"])
            cfg_idx_list.append(samps["config_idx"].astype(np.int64) + cfg_offset)
            act_list.append(samps["action"].astype(np.int64))
            final_list.append(samps["final_norm_dmg"])
            best_list.append(samps["best_config_norm_dmg"])
            rem_list.append(samps["rem_norm_dmg"])
            wt_list.append(samps["sample_weight"] * np.float32(recency))
            src_list.append(samps["source_kind"].astype(np.int64))
            cfg_offset += teams.shape[0]

        if not state_list:
            raise ValueError("No samples loaded from shards!")

        all_teams = np.concatenate(teams_list, axis=0)
        all_states = np.concatenate(state_list, axis=0)
        all_cfg_idx = np.concatenate(cfg_idx_list, axis=0)
        all_actions = np.concatenate(act_list, axis=0)
        all_final = np.concatenate(final_list, axis=0)
        all_best = np.concatenate(best_list, axis=0)
        all_rem = np.concatenate(rem_list, axis=0)
        all_wt = np.concatenate(wt_list, axis=0)
        all_src = np.concatenate(src_list, axis=0)

        # Deduplicate configs by exact quantized `team_feats` fingerprint across rounds
        fp_to_uid: dict[bytes, int] = {}
        cfg_to_uid = np.empty(all_teams.shape[0], dtype=np.int64)
        uniq_teams: list[np.ndarray] = []
        for cid in range(all_teams.shape[0]):
            t = all_teams[cid]
            fp = np.round(t, 5).tobytes()
            uid = fp_to_uid.get(fp)
            if uid is None:
                uid = len(uniq_teams)
                fp_to_uid[fp] = uid
                uniq_teams.append(t)
            cfg_to_uid[cid] = uid

        uniq_teams_arr = np.stack(uniq_teams, axis=0).astype(np.float32, copy=False)
        all_uid = cfg_to_uid[all_cfg_idx]
        n_uniq = uniq_teams_arr.shape[0]

        # Global Best Gap alignment across ALL active rounds per unique config fingerprint!
        global_best = np.zeros(n_uniq, dtype=np.float32)
        np.maximum.at(global_best, all_uid, np.maximum(all_best, all_final))
        all_gap = np.maximum(global_best[all_uid] - all_final, 0.0).astype(np.float32, copy=False)

        # Split train / val cleanly: stratified by preset (`4032050` vs `dummy`) on unique configs
        rng = np.random.default_rng(seed)
        n_total = all_states.shape[0]
        if n_uniq >= 12:
            is_bt_cfg = uniq_teams_arr[:, TEAM_FEAT_IDX_IS_4032050] > 0.5
            bt_uids = np.nonzero(is_bt_cfg)[0]
            dm_uids = np.nonzero(~is_bt_cfg)[0]
            val_uids: list[int] = []
            for grp in (bt_uids, dm_uids):
                if grp.size >= 4:
                    perm = rng.permutation(grp)
                    nv = max(1, int(round(grp.size * val_frac)))
                    val_uids.extend(perm[:nv].tolist())
            if not val_uids:
                perm = rng.permutation(n_uniq)
                val_uids = perm[: max(2, int(round(n_uniq * val_frac)))].tolist()
            val_mask = np.isin(all_uid, val_uids)
            if val_mask.sum() < 256 or (~val_mask).sum() < 256:
                val_mask = rng.random(n_total) < val_frac
        else:
            # Single-config fine-tuning: split by random sample subset
            val_mask = rng.random(n_total) < val_frac

        train_idx = np.nonzero(~val_mask)[0]
        val_idx = np.nonzero(val_mask)[0]

        # Store directly on RTX 4060 VRAM when <= 3.0 GB; otherwise pinned CPU RAM
        est_bytes = all_states.nbytes + uniq_teams_arr.nbytes + n_total * 32
        use_vram = str(device).startswith("cuda") and est_bytes < 3_000_000_000
        store_dev = torch.device(device) if use_vram else torch.device("cpu")
        pin_cpu = (not use_vram) and str(device).startswith("cuda")

        self.store_device = store_dev
        self.num_configs = n_uniq
        self.num_raw_configs = all_teams.shape[0]
        self.num_total = n_total

        self.teams = torch.from_numpy(uniq_teams_arr.copy()).to(store_dev)

        def pack_split(idx: np.ndarray) -> dict[str, torch.Tensor]:
            d = {
                "states": torch.from_numpy(all_states[idx].copy()),
                "cfg_idx": torch.from_numpy(all_uid[idx].copy()),
                "actions": torch.from_numpy(all_actions[idx].copy()),
                "rem": torch.from_numpy(all_rem[idx].copy()),
                "gap": torch.from_numpy(all_gap[idx].copy()),
                "weights": torch.from_numpy(all_wt[idx].copy()),
                "src": torch.from_numpy(all_src[idx].copy()),
            }
            if use_vram:
                return {k: v.to(store_dev) for k, v in d.items()}
            if pin_cpu:
                return {k: v.pin_memory() for k, v in d.items()}
            return d

        self.train = pack_split(train_idx)
        self.val = pack_split(val_idx)
        self.n_train = len(train_idx)
        self.n_val = len(val_idx)
