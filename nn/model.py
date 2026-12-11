"""FiLM-ResMLP Policy + Value Network (HSRNN002).

Exact architecture & binary `.hsrnn` weight layout parity with `src/nn.rs` and `src/gpu_kernel.cl`.
"""

from __future__ import annotations

import struct
from pathlib import Path
import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

NN_MAGIC = b"HSRNN002"
NN_FORMAT_VERSION = 2

TEAM_FEAT_DIM = 96
STATE_FEAT_DIM = 176
NN_TEAM_H1 = 192
NN_TEAM_H2 = 96
NN_HIDDEN = 256
NN_HEAD_HIDDEN = 128
NN_BLOCKS = 4
NN_NUM_OPS = 8
LEGAL_MASK_OFFSET = STATE_FEAT_DIM - NN_NUM_OPS  # 168
TEAM_FEAT_IDX_IS_DUMMY = 70
TEAM_FEAT_IDX_IS_4032050 = 71
NN_FILM_DIM = (1 + 2 * NN_BLOCKS) * NN_HIDDEN  # 2304
NN_LN_EPS = 1e-5

TEAM_WEIGHTS_LEN = 261216
STATE_WEIGHTS_LEN = 641164


class FiLMResBlock(nn.Module):
    def __init__(self, hidden: int = NN_HIDDEN, dropout: float = 0.10):
        super().__init__()
        self.fc1 = nn.Linear(hidden, hidden)
        self.ln1 = nn.LayerNorm(hidden, eps=NN_LN_EPS)
        self.drop = nn.Dropout(dropout)
        self.fc2 = nn.Linear(hidden, hidden)
        # Small residual branch init for smooth optimization
        nn.init.normal_(self.fc2.weight, mean=0.0, std=0.02)
        nn.init.zeros_(self.fc2.bias)

    def forward(self, x: torch.Tensor, gamma: torch.Tensor, beta: torch.Tensor) -> torch.Tensor:
        h = self.ln1(self.fc1(x))
        h = F.silu(h * (1.0 + gamma) + beta)
        h = self.drop(h)
        return x + self.fc2(h)


class FiLMResMLP(nn.Module):
    """Dual-head FiLM-conditioned Residual MLP predicting remaining optimal damage & 8-op policy."""

    def __init__(self, team_dropout: float = 0.15, state_dropout: float = 0.10):
        super().__init__()
        # TeamEncoder (runs once per battle in Rust/OpenCL!)
        self.t_fc1 = nn.Linear(TEAM_FEAT_DIM, NN_TEAM_H1)
        self.t_ln1 = nn.LayerNorm(NN_TEAM_H1, eps=NN_LN_EPS)
        self.t_drop1 = nn.Dropout(team_dropout)
        self.t_fc2 = nn.Linear(NN_TEAM_H1, NN_TEAM_H2)
        self.t_ln2 = nn.LayerNorm(NN_TEAM_H2, eps=NN_LN_EPS)
        self.t_drop2 = nn.Dropout(team_dropout)
        self.t_out = nn.Linear(NN_TEAM_H2, NN_FILM_DIM)
        # Zero-init FiLM head so modulation starts as exact identity (1 + 0, + 0)
        nn.init.zeros_(self.t_out.weight)
        nn.init.zeros_(self.t_out.bias)

        # StateEncoder + 4 FiLM-ResBlocks
        self.s_fc1 = nn.Linear(STATE_FEAT_DIM, NN_HIDDEN)
        self.s_ln1 = nn.LayerNorm(NN_HIDDEN, eps=NN_LN_EPS)
        self.blocks = nn.ModuleList([FiLMResBlock(NN_HIDDEN, state_dropout) for _ in range(NN_BLOCKS)])

        # Value head: predicts normalized remaining optimal damage (D_final - D_cur) / D_auto
        self.val_fc1 = nn.Linear(NN_HIDDEN, NN_HEAD_HIDDEN)
        self.val_drop = nn.Dropout(state_dropout)
        self.val_fc2 = nn.Linear(NN_HEAD_HIDDEN, 1)

        # Policy head: 8 discrete ops (masked by legal_mask)
        self.pol_fc1 = nn.Linear(NN_HIDDEN, NN_HEAD_HIDDEN)
        self.pol_drop = nn.Dropout(state_dropout)
        self.pol_fc2 = nn.Linear(NN_HEAD_HIDDEN, NN_NUM_OPS)

    def encode_team(self, team_feats: torch.Tensor) -> torch.Tensor:
        h = self.t_drop1(F.silu(self.t_ln1(self.t_fc1(team_feats))))
        h = self.t_drop2(F.silu(self.t_ln2(self.t_fc2(h))))
        return self.t_out(h)

    def forward_from_film(
        self, film: torch.Tensor, state_feats: torch.Tensor
    ) -> tuple[torch.Tensor, torch.Tensor]:
        bias0 = film[:, :NN_HIDDEN]
        x = F.silu(self.s_ln1(self.s_fc1(state_feats) + bias0))
        for blk_idx, blk in enumerate(self.blocks):
            g_off = (1 + 2 * blk_idx) * NN_HIDDEN
            b_off = (2 + 2 * blk_idx) * NN_HIDDEN
            gamma = film[:, g_off : g_off + NN_HIDDEN]
            beta = film[:, b_off : b_off + NN_HIDDEN]
            x = blk(x, gamma, beta)

        vh = self.val_drop(F.silu(self.val_fc1(x)))
        val = self.val_fc2(vh).squeeze(-1)

        ph = self.pol_drop(F.silu(self.pol_fc1(x)))
        logits = self.pol_fc2(ph)
        return val, logits

    def forward(
        self, team_feats: torch.Tensor, state_feats: torch.Tensor
    ) -> tuple[torch.Tensor, torch.Tensor]:
        film = self.encode_team(team_feats)
        return self.forward_from_film(film, state_feats)


def _flat_f32(t: torch.Tensor) -> np.ndarray:
    return t.detach().cpu().to(torch.float32).contiguous().numpy().reshape(-1)


def export_hsrnn(model: FiLMResMLP, path: str | Path) -> Path:
    """Export PyTorch FiLMResMLP into compact `.hsrnn` binary file for Rust/OpenCL."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)

    tw_parts = [
        _flat_f32(model.t_fc1.weight),
        _flat_f32(model.t_fc1.bias),
        _flat_f32(model.t_ln1.weight),
        _flat_f32(model.t_ln1.bias),
        _flat_f32(model.t_fc2.weight),
        _flat_f32(model.t_fc2.bias),
        _flat_f32(model.t_ln2.weight),
        _flat_f32(model.t_ln2.bias),
        _flat_f32(model.t_out.weight),
        _flat_f32(model.t_out.bias),
    ]
    tw = np.concatenate(tw_parts).astype("<f4", copy=False)
    assert tw.size == TEAM_WEIGHTS_LEN, f"team_weights len {tw.size} != {TEAM_WEIGHTS_LEN}"

    sw_parts = [
        _flat_f32(model.s_fc1.weight),
        _flat_f32(model.s_fc1.bias),
        _flat_f32(model.s_ln1.weight),
        _flat_f32(model.s_ln1.bias),
    ]
    for blk in model.blocks:
        sw_parts.extend(
            [
                _flat_f32(blk.fc1.weight),
                _flat_f32(blk.fc1.bias),
                _flat_f32(blk.ln1.weight),
                _flat_f32(blk.ln1.bias),
                _flat_f32(blk.fc2.weight),
                _flat_f32(blk.fc2.bias),
            ]
        )
    sw_parts.extend(
        [
            _flat_f32(model.val_fc1.weight),
            _flat_f32(model.val_fc1.bias),
            _flat_f32(model.val_fc2.weight),
            _flat_f32(model.pol_fc1.weight),
            _flat_f32(model.pol_fc1.bias),
            _flat_f32(model.pol_fc2.weight),
            _flat_f32(model.pol_fc2.bias),
            _flat_f32(model.val_fc2.bias),
            np.zeros(3, dtype=np.float32),  # 16-byte float4 alignment pad
        ]
    )
    sw = np.concatenate(sw_parts).astype("<f4", copy=False)
    assert sw.size == STATE_WEIGHTS_LEN, f"state_weights len {sw.size} != {STATE_WEIGHTS_LEN}"

    header = struct.pack(
        "<8s8I",
        NN_MAGIC,
        NN_FORMAT_VERSION,
        TEAM_FEAT_DIM,
        STATE_FEAT_DIM,
        NN_HIDDEN,
        NN_BLOCKS,
        NN_NUM_OPS,
        TEAM_WEIGHTS_LEN,
        STATE_WEIGHTS_LEN,
    )
    with open(path, "wb") as f:
        f.write(header)
        f.write(tw.tobytes())
        f.write(sw.tobytes())
    return path


def load_hsrnn(path: str | Path, model: FiLMResMLP | None = None) -> FiLMResMLP:
    """Load a `.hsrnn` binary file back into a PyTorch FiLMResMLP instance."""
    if model is None:
        model = FiLMResMLP()
    data = Path(path).read_bytes()
    magic, ver, td, sd, hd, blks, ops, tw_len, sw_len = struct.unpack_from("<8s8I", data, 0)
    assert magic == NN_MAGIC and ver == NN_FORMAT_VERSION
    assert (td, sd, hd, blks, ops) == (
        TEAM_FEAT_DIM,
        STATE_FEAT_DIM,
        NN_HIDDEN,
        NN_BLOCKS,
        NN_NUM_OPS,
    )
    assert tw_len == TEAM_WEIGHTS_LEN and sw_len == STATE_WEIGHTS_LEN

    tw = np.frombuffer(data, dtype="<f4", count=tw_len, offset=40)
    sw = np.frombuffer(data, dtype="<f4", count=sw_len, offset=40 + tw_len * 4)

    def copy_into(arr: np.ndarray, off: int, param: torch.Tensor) -> int:
        n = param.numel()
        chunk = torch.from_numpy(arr[off : off + n].copy()).view_as(param)
        with torch.no_grad():
            param.copy_(chunk)
        return off + n

    off = 0
    for p in (
        model.t_fc1.weight,
        model.t_fc1.bias,
        model.t_ln1.weight,
        model.t_ln1.bias,
        model.t_fc2.weight,
        model.t_fc2.bias,
        model.t_ln2.weight,
        model.t_ln2.bias,
        model.t_out.weight,
        model.t_out.bias,
    ):
        off = copy_into(tw, off, p)
    assert off == TEAM_WEIGHTS_LEN

    off = 0
    for p in (model.s_fc1.weight, model.s_fc1.bias, model.s_ln1.weight, model.s_ln1.bias):
        off = copy_into(sw, off, p)
    for blk in model.blocks:
        for p in (
            blk.fc1.weight,
            blk.fc1.bias,
            blk.ln1.weight,
            blk.ln1.bias,
            blk.fc2.weight,
            blk.fc2.bias,
        ):
            off = copy_into(sw, off, p)
    for p in (
        model.val_fc1.weight,
        model.val_fc1.bias,
        model.val_fc2.weight,
        model.pol_fc1.weight,
        model.pol_fc1.bias,
        model.pol_fc2.weight,
        model.pol_fc2.bias,
        model.val_fc2.bias,
    ):
        off = copy_into(sw, off, p)
    assert off + 3 == STATE_WEIGHTS_LEN
    return model
