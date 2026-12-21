#!/usr/bin/env python3
"""Check that a pure-source map carries material graph metadata and strict fallback errors."""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path


def run(tool: Path, *args: str) -> tuple[int, dict]:
    p = subprocess.run([str(tool), *args], text=True, capture_output=True,
                       timeout=60)
    text = (p.stdout or p.stderr).strip()
    return p.returncode, json.loads(text)


def main() -> None:
    if len(sys.argv) != 4:
        raise SystemExit("usage: map_material.py SPECFORGE MAP.umap UE_ROOT")
    tool, level, root = map(lambda p: Path(p).resolve(), sys.argv[1:])
    with tempfile.TemporaryDirectory(prefix="specforge-map-material-") as temp:
        output = Path(temp) / "converted.game"
        code, report = run(tool, "import-map", str(level), str(output), str(root))
        assert code == 0 and report["ok"]
        assert report["computed_material_graphs"] is False
        assert report["override_fallbacks"] == 1
        entry = report["material_library"][0]
        inspection = entry["inspection"]
        assert inspection["computed_graph"] is False
        assert inspection["graph_node_count"] == len(inspection["graph_nodes"]) == 7
        assert "Multiply" in inspection["graph_nodes"]
        assert entry["declaration"] is None

        strict_path = Path(temp) / "strict.game"
        code, error = run(tool, "import-map", str(level), str(strict_path), str(root), "--strict")
        assert code == 2 and error["code"] == "E_MAP"
        assert error["fallback"]["slot"] == 0
        assert error["fallback"]["asset"].endswith("M_Floor_01")
        assert not strict_path.exists()
    print(json.dumps({"ok": True, "converted": report["converted"],
                      "graph_node_count": 7, "strict_fallback_rejected": True,
                      "top_level_fallback": True},
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
