#!/usr/bin/env python3
"""Check that the human and machine protocol documents index the same contract."""
from __future__ import annotations

import json
from pathlib import Path


def main() -> None:
    root = Path(__file__).resolve().parents[1]
    readme = (root / "README.md").read_text()
    prompt = (root / "AI-PROMPT.txt").read_text()
    schema = json.loads((root / "schema2.json").read_text())
    ue = schema["ue_skeletal"]
    required = [
        "section_summary", "material_index", "triangles", "vertices",
        "bone_map_count", "skin_weight_bits", "original_section",
        "source_settings_applied",
    ]
    assert all(word in readme for word in required)
    assert all(word in prompt for word in ("skeleton", "section_summary"))
    assert all(word in ue["sections"] for word in required)
    contract = ue["section_summary_contract"]
    assert contract["ordered"] is True
    assert "section_summary[i]" in contract["correspondence"]
    expected_contract_fields = ["section", *required[1:]]
    assert [field["name"] for field in contract["fields"]] == expected_contract_fields
    assert [field["type"] for field in contract["fields"]] == [
        "integer", "integer", "integer", "integer", "integer", "integer", "integer", "boolean"
    ]
    assert contract["fields"][5]["enum"] == [8, 16]
    for test in ("tests/ue_skeleton_contract.py", "tests/ue_skeleton_summary_stability.py",
                 "tests/ue_skeleton_cross_sample.py", "tests/ue_sections.py"):
        assert test in readme
        assert (root / test).is_file()
    print(json.dumps({"ok": True, "schema_command": ue["command"],
                      "indexed_tests": ["ue_skeleton_contract.py", "ue_skeleton_summary_stability.py",
                                        "ue_skeleton_cross_sample.py", "ue_sections.py"],
                      "summary_fields": required}, ensure_ascii=False))


if __name__ == "__main__":
    main()
