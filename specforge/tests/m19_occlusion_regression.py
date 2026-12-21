#!/usr/bin/env python3
"""Pin the Starwhale composition frames that regressed in M19.

The second archive is always checked at the three reported frames and over the
whole shot interval.  Passing a first-version archive is optional.  The old
archive expectations use the actual static center-ray contract.  Frame 188 was
a composition regression in the saved image, but its target center ray was
clear, so it must remain zero under the occlusion command.
"""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys

REGRESSION_FRAMES = (88, 188, 403)
# M19 v1 image review found foliage/roof composition problems at all three
# frames.  Only 88 and 403 intersect the target's static center ray.  Do not
# turn an image-composition note into a false positive for occlusion.
OLD_CENTER_RAY_BLOCKED = {88: True, 188: False, 403: True}


def invoke(binary: Path, game: Path, start: int, end: int, step: int = 1) -> dict:
    result = subprocess.run(
        [str(binary), "occlusion", str(game), "1", "whale", str(start), str(end), str(step)],
        text=True,
        capture_output=True,
        check=False,
    )
    payload = (result.stdout or result.stderr).strip()
    try:
        report = json.loads(payload)
    except json.JSONDecodeError as exc:
        raise AssertionError(f"occlusion returned non-JSON: {payload!r}") from exc
    assert result.returncode == 0 and report.get("ok"), (result.returncode, report)
    return report


def main() -> None:
    if len(sys.argv) not in (3, 4):
        raise SystemExit("usage: m19_occlusion_regression.py SPECFORGE V2.sfp [V1.sfp]")
    binary, repaired = (Path(value).resolve() for value in sys.argv[1:3])

    # Keep each historical frame explicit.  A coarse sample can skip all three.
    repaired_frames = {}
    for frame in REGRESSION_FRAMES:
        report = invoke(binary, repaired, frame, frame)
        assert report["shot_samples"] == 1 and report["blocked_samples"] == 0, report
        repaired_frames[frame] = report["blocked_samples"]

    # Check every frame around the original reports, including the transition
    # between the opening canopy and the roof shot.
    span = invoke(binary, repaired, min(REGRESSION_FRAMES), max(REGRESSION_FRAMES))
    assert span["shot_samples"] == max(REGRESSION_FRAMES) - min(REGRESSION_FRAMES) + 1
    assert span["blocked_samples"] == 0, span

    old_frames = None
    if len(sys.argv) == 4:
        original = Path(sys.argv[3]).resolve()
        old_frames = {}
        for frame in REGRESSION_FRAMES:
            report = invoke(binary, original, frame, frame)
            expected = int(OLD_CENTER_RAY_BLOCKED[frame])
            assert report["shot_samples"] == 1
            assert report["blocked_samples"] == expected, report
            old_frames[frame] = report["blocked_samples"]

    print(json.dumps({"ok": True, "repaired_frames": repaired_frames,
                      "span_blocked_samples": span["blocked_samples"],
                      "old_frames": old_frames}, ensure_ascii=False))


if __name__ == "__main__":
    main()
