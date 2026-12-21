#!/usr/bin/env python3
"""Cross-sample section_summary ordering and material-slot consistency checks."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

SAMPLES = (
    "DefaultSkeletalMesh",
    "14-SKM_Offroad",
    "15-SKM_ValveIndex",
    "17-SKM_OculusTouch",
    "24-SKM_Biped_Template",
)
UNSUPPORTED = (
    "13-SK_Tree_01",
    "9-SKM_Mannequin",
    "12-SK_Mannequin",
    "5-SK_Mannequin",
)


def invoke(binary: Path, asset: Path) -> dict:
    process = subprocess.run(
        [str(binary), "skeleton", str(asset)],
        capture_output=True,
        timeout=30,
        check=False,
    )
    raw = process.stdout or process.stderr
    report = json.loads(raw)
    assert process.returncode == 0 and report.get("ok") is True, (asset.name, process.returncode, report)
    return report


def invoke_rejected(binary: Path, asset: Path) -> dict:
    process = subprocess.run(
        [str(binary), "skeleton", str(asset)],
        capture_output=True,
        timeout=30,
        check=False,
    )
    raw = process.stdout or process.stderr
    report = json.loads(raw)
    assert process.returncode == 2 and report.get("code") == "E_SKELETAL", (asset.name, process.returncode, report)
    assert "section_summary" not in report
    return report


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: ue_skeleton_cross_sample.py SPECFORGE UE_LOCAL_DIR")
    binary, root = (Path(value).resolve() for value in sys.argv[1:])
    checked = {}
    for name in SAMPLES:
        report = invoke(binary, root / f"{name}.uasset")
        sections = report["sections"]
        summaries = report["section_summary"]
        material_slots = report["material_slots"]
        used_slots = report["mesh"]["used_slots"]
        indices = [row["section"] for row in summaries]
        originals = [row["original_section"] for row in summaries]
        materials = [row["material_index"] for row in summaries]

        assert len(summaries) == len(sections) > 0
        assert indices == list(range(len(summaries)))
        assert originals == sorted(originals) and len(set(originals)) == len(originals)
        assert all(0 <= material < len(material_slots) for material in materials)
        assert sorted(set(materials)) == sorted(used_slots)
        assert all(row["source_settings_applied"] is True for row in summaries)
        assert all(row["skin_weight_bits"] == report["skin_weight_bits"] for row in summaries)
        assert sum(row["triangles"] for row in summaries) == report["mesh"]["triangles"]
        assert sum(row["vertices"] for row in summaries) == report["mesh"]["positions"]
        for section, summary in zip(sections, summaries):
            assert summary["section"] == section["section"]
            assert summary["original_section"] == section["original_section"]
            assert summary["material_index"] == section["material_index"]
            assert summary["triangles"] == section["triangles"]
            assert summary["vertices"] == section["vertices"]

        checked[name] = {
            "sections": len(summaries),
            "material_slots_declared": len(material_slots),
            "material_slots_used": sorted(set(materials)),
            "skin_weight_bits": report["skin_weight_bits"],
            "vertices": report["mesh"]["positions"],
            "triangles": report["mesh"]["triangles"],
        }

    rejected = {}
    for name in UNSUPPORTED:
        rejected[name] = invoke_rejected(binary, root / f"{name}.uasset")["code"]

    print(json.dumps({"ok": True, "samples": checked, "legacy_rejected": rejected},
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
