#!/usr/bin/env python3
"""Headless static-triangle composition checks for the Starwhale rail shot."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path


def run(binary: Path, *args: str) -> tuple[int, dict]:
    p = subprocess.run(
        [str(binary), *args],
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    payload = (p.stdout or p.stderr).strip()
    try:
        data = json.loads(payload)
    except json.JSONDecodeError as exc:
        raise AssertionError(f"invalid JSON from {' '.join(args)}: {payload!r}") from exc
    return p.returncode, data


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: m19_occlusion.py SPECFORGE GAME.sfp")
    binary, game = map(Path, sys.argv[1:])
    code, report = run(binary, "occlusion", str(game), "1", "whale", "0", "1329", "15")
    assert code == 0 and report["ok"]
    assert report["static_triangles"] > 700_000
    assert report["shot_samples"] == 28
    assert report["skipped_non_shot"] == 61
    assert report["blocked_samples"] == 0, report

    code, full = run(binary, "occlusion", str(game), "1", "whale", "0", "1329", "1")
    assert code == 0 and full["ok"]
    assert full["shot_samples"] == 421
    assert full["skipped_non_shot"] == 909
    assert full["blocked_samples"] == 0, full

    code, error = run(binary, "occlusion", str(game), "1", "missing", "0", "30", "15")
    assert code != 0 and error["code"] == "E_REFERENCE", error
    print(json.dumps({"ok": True, "sampled": report["shot_samples"],
                      "full_frame_samples": full["shot_samples"],
                      "skipped_non_shot": full["skipped_non_shot"],
                      "static_triangles": full["static_triangles"],
                      "blocked_samples": full["blocked_samples"]}, ensure_ascii=False))


if __name__ == "__main__":
    main()
