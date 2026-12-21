#!/usr/bin/env python3
"""Validate the read-only UE material inspection contract on a local fixture."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: material_report.py SPECFORGE MATERIAL.uasset")
    tool, asset = map(lambda p: Path(p).resolve(), sys.argv[1:])
    run = subprocess.run([str(tool), "material", str(asset)], text=True,
                         capture_output=True, check=True, timeout=30)
    report = json.loads(run.stdout)
    assert report["ok"] and report["computed_graph"] is False
    assert report["graph_node_count"] == len(report["graph_nodes"]) >= 1
    assert report["graph_nodes"] == sorted(report["graph_nodes"])
    assert "Multiply" in report["graph_nodes"]
    assert any("复杂表达式" in issue for issue in report["unresolved"])
    assert set(report["fallback_channels"]) >= {"base_color", "roughness", "emission"}
    print(json.dumps({"ok": True, "graph_node_count": report["graph_node_count"],
                      "graph_nodes": report["graph_nodes"],
                      "computed_graph": False, "explicit_fallback": True},
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
