#!/usr/bin/env python3
"""Contract checks for the already cached, authorized UE skeletal fixtures."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path


EXPECTED = {
    "DefaultSkeletalMesh": dict(ue5=1004, bits=8, sections=1, slots=1, used=[0],
                                 vertices=24, triangles=12, bones=1),
    "14-SKM_Offroad": dict(ue5=1004, bits=8, sections=3, slots=3, used=[0, 1, 2],
                           vertices=35788, triangles=52620, bones=46),
    "15-SKM_ValveIndex": dict(ue5=1010, bits=16, sections=1, slots=1, used=[0],
                              vertices=7447, triangles=8933, bones=6),
    "17-SKM_OculusTouch": dict(ue5=1010, bits=16, sections=1, slots=1, used=[0],
                               vertices=11418, triangles=13232, bones=8),
    "24-SKM_Biped_Template": dict(ue5=1011, bits=16, sections=1, slots=2, used=[0],
                                  vertices=6, triangles=2, bones=161),
}
UNSUPPORTED = ("13-SK_Tree_01", "9-SKM_Mannequin", "12-SK_Mannequin", "5-SK_Mannequin")


def invoke(binary: Path, asset: Path) -> tuple[int, dict]:
    p = subprocess.run([str(binary), "skeleton", str(asset)], text=True,
                       capture_output=True, check=False, timeout=30)
    payload = (p.stdout or p.stderr).strip()
    return p.returncode, json.loads(payload)


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: ue_skeleton_contract.py SPECFORGE UE_LOCAL_DIR")
    binary, root = map(lambda value: Path(value).resolve(), sys.argv[1:])
    reports = {}
    for name, expected in EXPECTED.items():
        code, report = invoke(binary, root / f"{name}.uasset")
        assert code == 0 and report["ok"], (name, code, report)
        assert report["ue5"] == expected["ue5"]
        assert report["skin_weight_bits"] == expected["bits"]
        assert len(report["sections"]) == expected["sections"]
        assert len(report["material_slots"]) == expected["slots"]
        assert report["mesh"]["used_slots"] == expected["used"]
        assert report["skinned_vertices"] == expected["vertices"]
        assert report["mesh"]["triangles"] == expected["triangles"]
        assert len(report["bones"]) == expected["bones"]
        assert all(section["source_settings_applied"] for section in report["sections"])
        assert len(report["section_summary"]) == expected["sections"]
        for section, summary in zip(report["sections"], report["section_summary"]):
            assert summary["section"] == section["section"]
            assert summary["material_index"] == section["material_index"]
            assert summary["triangles"] == section["triangles"]
            assert summary["vertices"] == section["vertices"]
            assert summary["bone_map_count"] == len(section["bone_map"])
            assert summary["skin_weight_bits"] == expected["bits"]
            assert summary["source_settings_applied"] is True
        reports[name] = {"ue5": report["ue5"], "skin_weight_bits": report["skin_weight_bits"],
                         "sections": len(report["sections"]), "material_slots": len(report["material_slots"]),
                         "vertices": report["skinned_vertices"], "triangles": report["mesh"]["triangles"],
                         "bones": len(report["bones"]), "section_summary": report["section_summary"]}

    rejected = {}
    for name in UNSUPPORTED:
        code, report = invoke(binary, root / f"{name}.uasset")
        assert code == 2 and report["code"] == "E_SKELETAL", (name, code, report)
        rejected[name] = report["message"]
    print(json.dumps({"ok": True, "supported": reports, "legacy_rejected": list(rejected)},
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
