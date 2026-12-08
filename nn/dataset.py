"""Fast binary shard loader (`HSRDS001`) for HSR FiLM-ResMLP training on RTX 4060."""

from __future__ import annotations

import struct
from pathlib import Path
import numpy as np
import torch

DS_MAGIC = b"HSRDS001"
TEAM_FEAT_DIM = 64
STATE_FEAT_DIM = 112
SAMPLE_RECORD_SIZE = 480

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
    """Load one `.bin` shard -> `(teams[C, 64], samples[N] structured array)`."""
    path = Path(path)
    with open(path, "rb") as f:
        hdr = f.read(32)
        magic, ver, n_cfg, n_samp, t_dim, s_dim, rec_sz = struct.unpack("<8s6I", hdr)
        if magic != DS_MAGIC or ver != 1:
            raise ValueError(f"Bad dataset header in {path}: magic={magic!r}, ver={ver}")
        if (t_dim, s_dim, rec_sz) != (TEAM_FEAT_DIM, STATE_FEAT_DIM, SAMPLE_RECORD_SIZE):
            raise ValueError(f"Schema mismatch in {path}: {(t_dim, s_dim, rec_sz)}")
        teams = np.fromfile(f, dtype="<f4", count=n_cfg * TEAM_FEAT_DIM).reshape(
            n_cfg, TEAM_FEAT_DIM
        )
        samples = np.fromfile(f, dtype=SAMPLE_DTYPE, count=n_samp)
    return teams, samples


class ReplayBufferTensors:
    """Merged multi-round dataset kept in contiguous pinned/GPU tensors for blazing-fast epochs."""

    def __init__(
        self,
        shard_paths: list[str | Path],
        round_decay: float = 0.85,
        val_frac: float = 0.08,
        seed: int = 42,
        device: torch.device | str = "cuda",
    ):
        teams_list: list[np.ndarray] = []
        state_list: list[np.ndarray] = []
        cfg_idx_list: list[np.ndarray] = []
        act_list: list[np.ndarray] = []
        rem_list: list[np.ndarray] = []
        gap_list: list[np.ndarray] = []
        wt_list: list[np.ndarray] = []
        src_list: list[np.ndarray] = []

        cfg_offset = 0
        n_shards = len(shard_paths)
        for s_idx, sp in enumerate(shard_paths):
            teams, samps = load_shard(sp)
            if samps.size == 0:
                continue
            # Newer Expert Iteration rounds receive higher sample weight
            recency = round_decay ** (n_shards - 1 - s_idx)
            teams_list.append(teams)
            state_list.append(samps["state"])
            cfg_idx_list.append(samps["config_idx"].astype(np.int64) + cfg_offset)
            act_list.append(samps["action"].astype(np.int64))
            rem_list.append(samps["rem_norm_dmg"])
            gap = np.maximum(samps["best_config_norm_dmg"] - samps["final_norm_dmg"], 0.0)
            gap_list.append(gap)
            wt_list.append(samps["sample_weight"] * np.float32(recency))
            src_list.append(samps["source_kind"].astype(np.int64))
            cfg_offset += teams.shape[0]

        if not state_list:
            raise ValueError("No samples loaded from shards!")

        all_teams = np.concatenate(teams_list, axis=0)
        all_states = np.concatenate(state_list, axis=0)
        all_cfg_idx = np.concatenate(cfg_idx_list, axis=0)
        all_actions = np.concatenate(act_list, axis=0)
        all_rem = np.concatenate(rem_list, axis=0)
        all_gap = np.concatenate(gap_list, axis=0)
        all_wt = np.concatenate(wt_list, axis=0)
        all_src = np.concatenate(src_list, axis=0)

        # Split train / val cleanly
        rng = np.random.default_rng(seed)
        n_total = all_states.shape[0]
        if all_teams.shape[0] >= 12:
            # Hold out whole configs when multi-config to test true cross-loadout generalization
            perm_cfg = rng.permutation(all_teams.shape[0])
            n_val_cfg = max(2, int(round(all_teams.shape[0] * val_frac)))
            val_cfgs = set(perm_cfg[:n_val_cfg].tolist())
            val_mask = np.isin(all_cfg_idx, list(val_cfgs))
            if val_mask.sum() < 256 or (~val_mask).sum() < 256:
                val_mask = rng.random(n_total) < val_frac
        else:
            # Single-config fine-tuning: split by random sample subset
            val_mask = rng.random(n_total) < val_frac

        train_idx = np.nonzero(~val_mask)[0]
        val_idx = np.nonzero(val_mask)[0]

        # Decide storage device: store directly on RTX 4060 VRAM when <= 1.8 GB!
        est_bytes = all_states.nbytes + all_teams.nbytes + n_total * 32
        store_dev = torch.device(device) if (str(device).startswith("cuda") and est_bytes < 1_800_000_000) else torch.device("cpu")
        self.store_device = store_dev
        self.num_configs = all_teams.shape[0]
        self.num_total = n_total

        self.teams = torch.from_numpy(all_teams.copy()).to(store_dev)

        def pack_split(idx: np.ndarray) -> dict[str, torch.Tensor]:
            return {
                "states": torch.from_numpy(all_states[idx].copy()).to(store_dev),
                "cfg_idx": torch.from_numpy(all_cfg_idx[idx].copy()).to(store_dev),
                "actions": torch.from_numpy(all_actions[idx].copy()).to(store_dev),
                "rem": torch.from_numpy(all_rem[idx].copy()).to(store_dev),
                "gap": torch.from_numpy(all_gap[idx].copy()).to(store_dev),
                "weights": torch.from_numpy(all_wt[idx].copy()).to(store_dev),
                "src": torch.from_numpy(all_src[idx].copy()).to(store_dev),
            }

        self.train = pack_split(train_idx)
        self.val = pack_split(val_idx)
        self.n_train = len(train_idx)
        self.n_val = len(val_idx)
