#!/usr/bin/env python3
"""External CLI boundary checks for the M17, M18 and M19 additions."""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
import tempfile


def command(binary: Path, *args: str, stdin: str | None = None) -> tuple[int, dict]:
    result = subprocess.run([str(binary), *args], input=stdin, text=True,
                            capture_output=True, check=False)
    text = (result.stdout or result.stderr).strip()
    try:
        payload = json.loads(text)
    except json.JSONDecodeError as exc:
        raise AssertionError(f"non-JSON response for {args}: {text!r}") from exc
    return result.returncode, payload


def expect_error(binary: Path, expected: str, *args: str, stdin: str | None = None) -> dict:
    code, payload = command(binary, *args, stdin=stdin)
    assert code == 2 and payload.get("code") == expected, (args, code, payload)
    return payload


def weighted_scene(track: str) -> str:
    return f"""spec 2
title weighted boundary
chapter curve
brief test
seed 1
world isles 32 0.1 0
islet 0 0 12 12 0 0.1 0
spawn 0 0 0
camera 4 -4 40
player 4 4 170 34
reach 4
colors 63EEDA 84294D
part box box FFFFFF 0 0 =0 1 1 1 0 none
track box z pingpong cubic {track}
node finish exit 0 0 1 done
on start enable finish
on finish win
route finish
"""


def spline_scene(line: str) -> str:
    return f"""spec 2
title spline boundary
chapter path
brief test
seed 2
world isles 32 0.1 0
islet 0 0 12 12 0 0.1 0
spawn 0 0 0
camera 4 -4 40
player 4 4 170 34
reach 4
colors 63EEDA 84294D
spline route open cubic {line}
part box box FFFFFF 0 0 =0 1 1 1 0 none
travel box route 1 once linear face
node finish exit 0 0 1 done
on start enable finish
on finish win
route finish
"""


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: qa_milestone_boundaries.py SPECFORGE STARWHALE.sfp")
    binary, game = (Path(value).resolve() for value in sys.argv[1:])

    # M19 archive and chapter/reference bounds.
    expect_error(binary, "E_REFERENCE", "occlusion", game, "1", "missing", "0", "30", "15")
    expect_error(binary, "E_USAGE", "occlusion", game, "0", "whale", "0", "30", "1")
    expect_error(binary, "E_USAGE", "occlusion", game, "1", "whale", "0", "30", "0")
    expect_error(binary, "E_USAGE", "occlusion", game, "1", "whale", "30", "0", "1")

    with tempfile.TemporaryDirectory(prefix="SpecForge QA boundaries ") as directory:
        root = Path(directory)

        # M17 weighted handles accept explicit sides and reject out-of-range
        # weights before cooking.  The valid case is also required to win.
        valid = weighted_scene("0:0:0:1:auto:0.5 1:1:0:0:0.5:auto")
        code, report = command(binary, "cook", "-", str(root / "weighted.sfp"), "--strict", stdin=valid)
        assert code == 0 and report["verified_win"] and report["chapters"][0]["ticks"] > 0, report
        invalid_weight = weighted_scene("0:0:0:1:auto:-0.1 1:1:0:0:0.5:auto")
        expect_error(binary, "E_TRACK", "check", "-", "--assets", "--strict", stdin=invalid_weight)

        # M18 spline input needs enough distinct control points and a positive
        # travel duration.  These are parser boundaries that must fail cleanly.
        short_spline = spline_scene("0 0 0 0 0 0")
        expect_error(binary, "E_SPLINE", "check", "-", stdin=short_spline)
        zero_duration = spline_scene("0 0 0 1 1 1 2 0 0")
        zero_duration = zero_duration.replace("travel box route 1 once", "travel box route 0 once")
        expect_error(binary, "E_RANGE", "check", "-", stdin=zero_duration)

    print(json.dumps({"ok": True, "m17_weighted": True, "m18_spline": True,
                      "m19_occlusion_bounds": True}, ensure_ascii=False))


if __name__ == "__main__":
    main()
