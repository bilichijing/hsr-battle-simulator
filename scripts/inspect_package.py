"""Inspect HSR 4.7.53 binary ConfigAbility archives in D:/StarRail_4.5.51.

Parses DesignV_*.bytes and slices character/lightcone/relic ConfigAbility binaries
using their companion offset-index files, outputting human-readable token summaries.
"""

from __future__ import annotations

import argparse
import struct
from pathlib import Path

DEFAULT_GAME_DIR = Path(r"D:\StarRail_4.5.51\StarRail_Data\Persistent\DesignData\Windows")


def read_varint(buf: bytes, pos: int) -> tuple[int, int]:
    val, shift = 0, 0
    while pos < len(buf):
        b = buf[pos]
        pos += 1
        val |= (b & 0x7F) << shift
        if not (b & 0x80):
            return val, pos
        shift += 7
    raise EOFError("Truncated varint")


def zigzag(n: int) -> int:
    return (n >> 1) ^ -(n & 1)


def parse_bundle1_entries(design_dir: Path) -> tuple[list[tuple[int, int, int]], bytes]:
    dv_files = sorted(design_dir.glob("DesignV_*.bytes"))
    if not dv_files:
        raise FileNotFoundError(f"No DesignV_*.bytes in {design_dir}")
    dv = dv_files[0].read_bytes()
    # Bundle 1 starts at offset 71 (after 16-byte header + 55-byte Bundle 0)
    pos = 71
    md5_hex = dv[pos + 8 : pos + 24].hex()
    cnt = struct.unpack(">I", dv[pos + 32 : pos + 36])[0]
    epos = pos + 36
    entries = [struct.unpack(">QII", dv[epos + i * 16 : epos + (i + 1) * 16]) for i in range(cnt)]
    blob = (design_dir / f"{md5_hex}.bytes").read_bytes()
    return entries, blob


def parse_mod_idx(buf: bytes) -> list[tuple[str, str, int]]:
    pos = 1
    _, pos = read_varint(buf, pos)
    items: list[tuple[str, str, int]] = []
    while pos < len(buf):
        tag = buf[pos]
        pos += 1
        L, pos = read_varint(buf, pos)
        name = buf[pos : pos + L].decode("utf-8", errors="replace")
        pos += L
        if tag == 0x05:
            ro, pos = read_varint(buf, pos)
            items.append(("Modifier", name, zigzag(ro)))
        elif tag == 0x0D:
            ro, pos = read_varint(buf, pos)
            lcnt, pos = read_varint(buf, pos)
            for _ in range(lcnt >> 1):
                sL, pos = read_varint(buf, pos)
                pos += sL
            items.append(("ModifierEx", name, zigzag(ro)))
        elif tag == 0x07:
            sub = buf[pos]
            pos += 1
            ro, pos = read_varint(buf, pos)
            kinds = {1: "Ability", 2: "TaskTemplate", 3: "TargetEval", 4: "Custom", 6: "Camera"}
            items.append((kinds.get(sub, f"Sub{sub}"), name, zigzag(ro)))
        else:
            break
    return sorted(items, key=lambda x: x[2])


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--game-dir", type=Path, default=DEFAULT_GAME_DIR)
    parser.add_argument("--search", type=str, default="Avatar_Ellen_00_Skill01_Phase01")
    args = parser.parse_args()

    entries, blob = parse_bundle1_entries(args.game_dir)
    needle = args.search.encode("utf-8")
    for idx, (eh, esz, eoff) in enumerate(entries):
        chunk = blob[eoff : eoff + esz]
        if needle in chunk:
            print(f"Hit entry={idx} hash={eh:#018x} size={esz}")
            if idx + 1 < len(entries):
                _, sz2, off2 = entries[idx + 1]
                sections = parse_mod_idx(blob[off2 : off2 + sz2])
                if sections:
                    print(f"  Companion index entry={idx+1} ({len(sections)} sections):")
                    for kind, name, off in sections[:25]:
                        print(f"    [{off:5d}] {kind:12s} {name}")
            break


if __name__ == "__main__":
    main()
