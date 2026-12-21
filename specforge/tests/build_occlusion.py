#!/usr/bin/env python3
"""Regression for optional strict build-time cinematic occlusion validation."""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path


def invoke(tool: Path, *args: str) -> tuple[int, dict]:
    p = subprocess.run([str(tool), *args], text=True, capture_output=True, timeout=180)
    payload = (p.stdout or p.stderr).strip()
    return p.returncode, json.loads(payload)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: build_occlusion.py /path/to/specforge")
    tool = Path(sys.argv[1]).resolve()
    tiny = """spec 2
title 镜头验收
stage 0 6C889A
spawn 0 -8 0
part target box FFFFFF 0 0 =1 2 2 2 0 none
spline water open linear 0 0 1 0 2 1
spline eye open linear 0 -8 3 0 -7 3
travel target water 2 once linear fixed
railshot reveal 2 linear eye 0 0 2 60
timer bell 0.1
timer end 3
on bell play target
on bell shot reveal
on end win
route bell end
"""
    with tempfile.TemporaryDirectory(prefix="specforge-build-occlusion-") as temp:
        root = Path(temp)
        scene = root / "tiny.game"
        blocked = root / "blocked.game"
        scene.write_text(tiny)
        blocked.write_text(tiny.replace("part target", "part blocker box FF0000 0 -4 0 10 1 8 0 none\npart target"))

        code, result = invoke(tool, "build", str(scene), str(root / "plain"), "--strict", "--size", "320x180")
        assert code == 0 and result["ok"] and "occlusion" not in result and "occlusion" not in result["stages"], result

        code, result = invoke(tool, "build", str(scene), str(root / "checked"), str(root), "--project", str(root), "--strict", "--occlusion", "target", "--shot", "reveal", "--size", "320x180")
        assert code == 0 and result["ok"], result
        assert result["occlusion"][0]["shot_samples"] == 120
        assert result["occlusion"][0]["blocked_samples"] == 0
        assert result["occlusion"][0]["shot_filter"] == "reveal" and "occlusion" in result["stages"]
        assert json.loads((root / "checked" / "report.json").read_text()) == result
        assert (root / "checked/game.sfp").read_bytes() == (root / "plain/game.sfp").read_bytes()

        code, result = invoke(tool, "build", str(blocked), str(root / "blocked-out"), "--strict", "--occlusion", "target", "--size", "320x180")
        assert code == 2 and result["code"] == "E_OCCLUSION", result
        assert (result["blocker"], result["line"], result["chapter"]) == ("blocker", 5, 1)
        assert not (root / "blocked-out").exists()

        code, result = invoke(tool, "build", str(scene), str(root / "missing"), "--strict", "--occlusion", "missing")
        assert code == 2 and result["code"] == "E_REFERENCE", result
        assert not (root / "missing").exists()

        code, result = invoke(tool, "build", str(scene), str(root / "no-strict"), "--occlusion", "target")
        assert code == 2 and result["code"] == "E_USAGE", result
        assert not (root / "no-strict").exists()

        print(json.dumps({"ok": True, "plain_build_compatible": True,
                          "checked_samples": 120, "same_archive": True, "blocked_rejected": True,
                          "missing_target_rejected": True, "requires_strict": True},
                         ensure_ascii=False))


if __name__ == "__main__":
    main()
