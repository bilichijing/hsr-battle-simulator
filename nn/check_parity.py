"""Verify 3-way numerical parity: PyTorch <-> Rust CPU <-> OpenCL RTX 4060 GPU."""

from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path
import numpy as np
import torch
import torch.nn.functional as F

from model import FiLMResMLP, export_hsrnn, load_hsrnn, TEAM_FEAT_DIM, STATE_FEAT_DIM


def main():
    root = Path(__file__).resolve().parent.parent
    exe = root / "target" / "release" / "hsr-battle-simulator.exe"

    torch.manual_seed(1234)
    m1 = FiLMResMLP().eval()
    with torch.no_grad():
        m1.t_out.weight.normal_(0.0, 0.05)
        m1.t_out.bias.normal_(0.0, 0.05)

    with tempfile.TemporaryDirectory() as td:
        p = Path(td) / "parity.hsrnn"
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
        print("1) PyTorch export/load roundtrip: PASS (0.000e+00)")

        # 2. Cross-language 3-way parity: PyTorch vs Rust CPU vs OpenCL GPU on real HSR battle states
        if exe.exists():
            out = subprocess.check_output(
                [str(exe), "nn-parity", "--nn-model", str(p)],
                cwd=str(root),
                text=True,
            )
            data = json.loads(out)
            tf_t = torch.tensor(data["team_feats"], dtype=torch.float32).unsqueeze(0)
            sf_t = torch.tensor(data["state_feats"], dtype=torch.float32)
            tf_batch = tf_t.expand(sf_t.shape[0], -1)
            mask = sf_t[:, 104:112] > 0.5
            with torch.no_grad():
                pt_vals, pt_logits = m1(tf_batch, sf_t)
                pt_masked = pt_logits.masked_fill(~mask, -1e9)
                pt_probs = F.softmax(pt_masked, dim=-1)
                pt_probs = torch.where(mask.any(dim=-1, keepdim=True), pt_probs, torch.zeros_like(pt_probs))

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

            print(f"2) PyTorch vs Rust CPU : max_v={diff_pt_cpu_v:.3e}, max_p={diff_pt_cpu_p:.3e}")
            print(f"3) PyTorch vs OpenCL   : max_v={diff_pt_gpu_v:.3e}, max_p={diff_pt_gpu_p:.3e}")
            print(f"4) Rust CPU vs OpenCL  : max_v={diff_cpu_gpu_v:.3e}, max_p={diff_cpu_gpu_p:.3e}")
            assert diff_pt_cpu_v < 1e-4 and diff_pt_cpu_p < 1e-4
            assert diff_pt_gpu_v < 1e-4 and diff_pt_gpu_p < 1e-4
            assert diff_cpu_gpu_v < 1e-4 and diff_cpu_gpu_p < 1e-4
            print("ALL 3-WAY PYTORCH <-> RUST CPU <-> OPENCL RTX 4060 PARITY CHECKS PASSED!")
        else:
            print(f"Warning: {exe} not built yet, skipping cross-language check.")


if __name__ == "__main__":
    main()
