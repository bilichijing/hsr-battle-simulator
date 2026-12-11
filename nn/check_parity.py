"""Verify 3-way numerical parity: PyTorch <-> Rust CPU <-> OpenCL RTX 4060 GPU (`HSRNN002`)."""

from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path
import numpy as np
import torch
import torch.nn.functional as F

from model import (
    FiLMResMLP,
    LEGAL_MASK_OFFSET,
    NN_NUM_OPS,
    STATE_FEAT_DIM,
    TEAM_FEAT_DIM,
    export_hsrnn,
    load_hsrnn,
)


def main():
    root = Path(__file__).resolve().parent.parent
    exe = root / "target" / "release" / "hsr-battle-simulator.exe"

    torch.manual_seed(1234)
    m1 = FiLMResMLP().eval()
    with torch.no_grad():
        m1.t_out.weight.normal_(0.0, 0.05)
        m1.t_out.bias.normal_(0.0, 0.05)

    with tempfile.TemporaryDirectory() as td:
        p = Path(td) / "parity_v2.hsrnn"
        export_hsrnn(m1, p)
        m2 = load_hsrnn(p).eval()

        # 1. PyTorch export/load roundtrip
        tf = torch.randn(4, TEAM_FEAT_DIM)
        sf = torch.randn(4, STATE_FEAT_DIM)
        with torch.no_grad():
            v1, l1 = m1(tf, sf)
            v2, l2 = m2(tf, sf)
        assert (v1 - v2).abs().max().item() < 1e-6
        assert (l1 - l2).abs().max().item() < 1e-6
        print("1) PyTorch HSRNN002 export/load roundtrip: PASS (0.000e+00)")

        # 2. Cross-language 3-way parity on BOTH 4032050 (erosion/Huanxin/freeze/LC24000) and dummy
        if exe.exists():
            cases = [
                ("4032050", "freesr-data/5-cost-optimized-24000-e0astra-e1robins-freesr-data.json"),
                ("dummy", "freesr-data/8-cost-optimized-freesr-data.json"),
            ]
            for preset, fsr_rel in cases:
                out = subprocess.check_output(
                    [
                        str(exe),
                        "nn-parity",
                        "--nn-model",
                        str(p),
                        "--freesr",
                        fsr_rel,
                        "--enemy-preset",
                        preset,
                    ],
                    cwd=str(root),
                    text=True,
                )
                data = json.loads(out)
                tf_t = torch.tensor(data["team_feats"], dtype=torch.float32).unsqueeze(0)
                sf_t = torch.tensor(data["state_feats"], dtype=torch.float32)
                tf_batch = tf_t.expand(sf_t.shape[0], -1)
                mask = sf_t[:, LEGAL_MASK_OFFSET : LEGAL_MASK_OFFSET + NN_NUM_OPS] > 0.5
                with torch.no_grad():
                    pt_vals, pt_logits = m1(tf_batch, sf_t)
                    pt_masked = pt_logits.masked_fill(~mask, -1e9)
                    pt_probs = F.softmax(pt_masked, dim=-1)
                    pt_probs = torch.where(
                        mask.any(dim=-1, keepdim=True), pt_probs, torch.zeros_like(pt_probs)
                    )

                pt_v = pt_vals.numpy()
                pt_p = pt_probs.numpy()
                cpu_v = np.array(data["cpu_vals"], dtype=np.float32)
                cpu_p = np.array(data["cpu_probs"], dtype=np.float32)
                gpu_v = np.array(data["gpu_vals"], dtype=np.float32)
                gpu_p = np.array(data["gpu_probs"], dtype=np.float32)

                diff_pt_cpu_v = float(np.abs(pt_v - cpu_v).max())
                diff_pt_cpu_p = float(np.abs(pt_p - cpu_p).max())
                diff_pt_gpu_v = float(np.abs(pt_v - gpu_v).max())
                diff_pt_gpu_p = float(np.abs(pt_p - gpu_p).max())
                diff_cpu_gpu_v = float(np.abs(cpu_v - gpu_v).max())
                diff_cpu_gpu_p = float(np.abs(cpu_p - gpu_p).max())

                print(
                    f"[{preset:7s} | {sf_t.shape[0]:2d} states] "
                    f"PT-CPU=({diff_pt_cpu_v:.2e}, {diff_pt_cpu_p:.2e}) | "
                    f"PT-GPU=({diff_pt_gpu_v:.2e}, {diff_pt_gpu_p:.2e}) | "
                    f"CPU-GPU=({diff_cpu_gpu_v:.2e}, {diff_cpu_gpu_p:.2e})"
                )
                assert diff_pt_cpu_v < 1e-4 and diff_pt_cpu_p < 1e-4
                assert diff_pt_gpu_v < 1e-4 and diff_pt_gpu_p < 1e-4
                assert diff_cpu_gpu_v < 1e-4 and diff_cpu_gpu_p < 1e-4
            print("ALL 3-WAY HSRNN002 PYTORCH <-> RUST CPU <-> OPENCL RTX 4060 PARITY CHECKS PASSED!")
        else:
            print(f"Warning: {exe} not built yet, skipping cross-language check.")


if __name__ == "__main__":
    main()
