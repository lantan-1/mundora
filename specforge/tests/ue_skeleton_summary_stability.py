#!/usr/bin/env python3
"""Small stability and malformed-input checks for the skeletal summary contract."""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path


SUMMARY_FIELDS = {
    "section", "material_index", "triangles", "vertices", "bone_map_count",
    "skin_weight_bits", "original_section", "source_settings_applied",
}


def invoke(binary: Path, asset: Path) -> tuple[int, bytes, dict]:
    p = subprocess.run([str(binary), "skeleton", str(asset)], capture_output=True,
                       timeout=30, check=False)
    raw = p.stdout or p.stderr
    return p.returncode, raw, json.loads(raw)


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: ue_skeleton_summary_stability.py SPECFORGE SKM_Offroad.uasset")
    binary, source = map(lambda value: Path(value).resolve(), sys.argv[1:])
    code_a, raw_a, first = invoke(binary, source)
    code_b, raw_b, second = invoke(binary, source)
    assert code_a == code_b == 0 and first == second and raw_a == raw_b
    assert len(first["sections"]) == len(first["section_summary"]) == 3
    assert all(set(row) == SUMMARY_FIELDS for row in first["section_summary"])
    assert all(row["source_settings_applied"] is True for row in first["section_summary"])

    rejected = []
    data = source.read_bytes()
    with tempfile.TemporaryDirectory(prefix="specforge-skeleton-summary-") as directory:
        root = Path(directory)
        for name, payload in (("short.uasset", data[:128]),
                              ("mid.uasset", data[:len(data) // 2])):
            candidate = root / name
            candidate.write_bytes(payload)
            code, _, report = invoke(binary, candidate)
            assert code == 2 and report["code"] == "E_SKELETAL", (name, code, report)
            rejected.append(name)

    print(json.dumps({"ok": True, "deterministic_bytes": True,
                      "summary_fields": sorted(SUMMARY_FIELDS),
                      "sections": len(first["section_summary"]),
                      "truncated_rejected": rejected}, ensure_ascii=False))


if __name__ == "__main__":
    main()
