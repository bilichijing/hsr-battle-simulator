#!/usr/bin/env python3
"""
HSR 4.7.53 Battle Simulator — Automated Verification & Benchmark Runner

Runs the compiled Rust simulator binary across multiple dummy configurations
(1-target and 3-target, 300 AV), verifies numerical invariants, and tests the
built-in Rust HTTP API + JS frontend static serving + live freesr-data.json
import & reset endpoints end-to-end.
"""

from __future__ import annotations

import argparse
import copy
import json
import math
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN_RELEASE = ROOT / "target" / "release" / "hsr-battle-simulator.exe"
BIN_DEBUG = ROOT / "target" / "debug" / "hsr-battle-simulator.exe"
FREESR_PATH = ROOT / "freesr-data" / "8-cost-freesr-data.json"


def find_binary() -> Path:
    if BIN_RELEASE.exists():
        return BIN_RELEASE
    if BIN_DEBUG.exists():
        return BIN_DEBUG
    raise FileNotFoundError(
        "Compiled binary not found. Run `cargo build --release` first."
    )


def run_sim_scenario(binary: Path, enemies: int, max_av: float = 300.0, toughness: float = 300.0) -> dict:
    with tempfile.NamedTemporaryFile(suffix=".json", delete=False) as tmp:
        out_path = Path(tmp.name)
    try:
        cmd = [
            str(binary),
            "sim",
            "--max-av",
            str(max_av),
            "--enemies",
            str(enemies),
            "--toughness",
            str(toughness),
            "--json",
            str(out_path),
        ]
        res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, encoding="utf-8")
        if res.returncode != 0:
            raise RuntimeError(f"Simulator exited {res.returncode}:\n{res.stderr}\n{res.stdout}")
        return json.loads(out_path.read_text(encoding="utf-8"))
    finally:
        if out_path.exists():
            out_path.unlink()


def verify_report(report: dict, label: str) -> None:
    total = report["total_damage"]
    sum_chars = sum(c["total_damage"] for c in report["characters"])
    sum_logs = sum(l["total_damage"] for l in report["logs"])
    sum_enemies = sum(e["total_damage_taken"] for e in report["enemies"])

    assert abs(sum_chars - total) < 1e-2, f"[{label}] char sum mismatch: {sum_chars} vs {total}"
    assert abs(sum_logs - total) < 1e-2, f"[{label}] log sum mismatch: {sum_logs} vs {total}"
    assert abs(sum_enemies - total) < 1e-2, f"[{label}] enemy sum mismatch: {sum_enemies} vs {total}"
    assert report["finished"] is True, f"[{label}] simulation did not finish"
    assert abs(report["total_av"] - report["max_av"]) < 1e-3, f"[{label}] AV mismatch"
    assert len(report["characters"]) == 4

    for c in report["characters"]:
        assert c["out_of_combat_panel"]["hp"] > 1000.0
        assert len(c["relic_pieces"]) == 6

    assert any("零号连线" in l["skill_name"] for l in report["logs"]), f"[{label}] missing 零号连线"
    assert any("叽叽啾啾四重奏" in l["skill_name"] for l in report["logs"]), f"[{label}] missing 晴空乐手"
    assert any("邦布帮帮" in l["skill_name"] for l in report["logs"]), f"[{label}] missing 鲨牙布"

    print(f"\n[{label}] PASSED ALL INVARIANTS")
    print(f"  Total Damage : {total:>14,.1f}  |  DPAV: {report['dpav']:>10,.1f}  |  Events: {len(report['logs'])}")
    for c in report["characters"]:
        ooc = c["out_of_combat_panel"]
        print(
            f"  - {c['name']:<8} Lv{c['level']} E{c['rank']} ({c['lightcone']:<22}) "
            f"[HP {math.floor(ooc['hp'])} / ATK {round(ooc['atk'])} / SPD {ooc['spd']:.1f}]: "
            f"{c['total_damage']:>13,.1f} ({c['damage_share']*100:>5.2f}%)"
        )


def probe_http_server(binary: Path, port: int) -> None:
    proc = subprocess.Popen(
        [str(binary), "serve", "--port", str(port)],
        cwd=str(ROOT),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    base = f"http://127.0.0.1:{port}"
    try:
        for _ in range(30):
            try:
                with urllib.request.urlopen(f"{base}/api/health", timeout=1) as r:
                    if r.status == 200:
                        break
            except Exception:
                time.sleep(0.1)
        else:
            raise RuntimeError("Server did not start in time")

        def post(ep: str, obj: dict) -> dict:
            rq = urllib.request.Request(
                f"{base}{ep}",
                data=json.dumps(obj).encode("utf-8"),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urllib.request.urlopen(rq, timeout=5) as resp:
                return json.loads(resp.read().decode("utf-8"))

        # 1. Static files
        for path, needle in [
            ("/", "导入角色配装"),
            ("/styles.css", ".dropzone"),
            ("/app.js", "importFreesrFile"),
        ]:
            with urllib.request.urlopen(f"{base}{path}", timeout=3) as r:
                body = r.read().decode("utf-8")
                assert r.status == 200 and needle in body, f"Static probe failed for {path}"

        # 2. Initial freesr status
        with urllib.request.urlopen(f"{base}/api/freesr/status", timeout=3) as r:
            st_init = json.loads(r.read().decode("utf-8"))
            assert len(st_init["report"]["characters"]) == 4
            orig_ellen = next(c for c in st_init["report"]["characters"] if c["char_id"] == "1514")
            orig_hp = orig_ellen["out_of_combat_panel"]["hp"]
            orig_rank = orig_ellen["rank"]

        # 3. Import modified freesr-data.json (persist=False) and verify panels & ranks update!
        fsr_orig = json.loads(FREESR_PATH.read_text(encoding="utf-8"))
        fsr_mod = copy.deepcopy(fsr_orig)
        fsr_mod["avatars"]["1514"]["data"]["rank"] = 0
        for rel in fsr_mod["relics"]:
            if rel.get("equip_avatar") == 1514 and rel["relic_id"] % 10 == 4:
                rel["main_affix_id"] = 1  # switch Ellen boots ATK% -> HP%
        imp = post("/api/freesr/import", {
            "filename": "custom-test-freesr.json",
            "data": fsr_mod,
            "persist": False,
        })
        assert imp["source"] == "custom-test-freesr.json"
        assert imp["persisted"] is False
        assert imp["ranks"]["1514"] == 0
        mod_ellen = next(c for c in imp["report"]["characters"] if c["char_id"] == "1514")
        assert mod_ellen["out_of_combat_panel"]["hp"] > orig_hp + 800.0, "Imported HP% boots did not raise Ellen HP!"
        assert mod_ellen["rank"] == 0

        # 4. Reset back to disk freesr-data.json and verify restoration!
        rst = post("/api/freesr/reset", {})
        rst_ellen = next(c for c in rst["report"]["characters"] if c["char_id"] == "1514")
        assert abs(rst_ellen["out_of_combat_panel"]["hp"] - orig_hp) < 1e-3
        assert rst_ellen["rank"] == orig_rank

        # 5. Simulate & interactive start -> act -> undo -> auto-rest
        sim_rep = post("/api/simulate", {"max_av": 300, "enemy_count": 1})
        assert sim_rep["finished"] and sim_rep["total_damage"] > 1_000_000

        st0 = post("/api/interactive/start", {"max_av": 300, "enemy_count": 1})
        assert st0["pending_actor"] is not None
        st1 = post("/api/interactive/act", {"choice": "Skill"})
        assert st1["can_undo"] is True and len(st1["logs"]) > len(st0["logs"])
        st_undo = post("/api/interactive/undo", {})
        assert len(st_undo["logs"]) == len(st0["logs"])
        st_done = post("/api/interactive/auto-rest", {})
        assert st_done["finished"] is True and st_done["total_damage"] > 1_000_000

        print(
            f"\n[HTTP API, freesr Import/Reset & Static Frontend Probe @ :{port}] ALL ENDPOINTS PASSED\n"
            f"  Imported Ellen HP: {orig_hp:.1f} -> {mod_ellen['out_of_combat_panel']['hp']:.1f} (E{orig_rank} -> E0) -> Reset {rst_ellen['out_of_combat_panel']['hp']:.1f}"
        )
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify HSR 4.7.53 Rust+JS battle simulator")
    parser.add_argument("--probe-server", action="store_true", help="Also start & probe the HTTP server")
    parser.add_argument("--port", type=int, default=18765, help="Port for HTTP probe")
    args = parser.parse_args()

    binary = find_binary()
    print(f"Using binary: {binary}")

    r1 = run_sim_scenario(binary, enemies=1, max_av=300.0, toughness=300.0)
    verify_report(r1, "300 AV / 1-Target Lv95 Dummy (300 Toughness)")

    r3 = run_sim_scenario(binary, enemies=3, max_av=300.0, toughness=300.0)
    verify_report(r3, "300 AV / 3-Target Lv95 Dummy (300 Toughness)")
    assert r3["total_damage"] > r1["total_damage"], "3-target damage should exceed 1-target damage"

    if args.probe_server:
        probe_http_server(binary, args.port)

    print("\nALL VERIFICATION CHECKS PASSED.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
