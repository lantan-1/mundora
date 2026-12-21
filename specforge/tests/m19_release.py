#!/usr/bin/env python3
"""Validate the Starwhale package has only the intended original-game payload."""
from __future__ import annotations

import base64
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def regular(path: Path) -> bytes:
    assert path.is_file() and not path.is_symlink() and path.stat().st_nlink == 1, path
    return path.read_bytes()


def main() -> None:
    if len(sys.argv) != 5:
        raise SystemExit("usage: m19_release.py SPECFORGE SOURCE.game PACKAGE_DIR voyager.wasm")
    tool, source, folder, wasm = map(Path, sys.argv[1:])
    source = source.resolve()
    folder = folder.resolve()
    payload = {"game.sfp", "play.html", "report.json", "events.jsonl", "inputs.jsonl",
               "preview.png", "LICENSE.txt", "THIRD-PARTY.txt", "Voyager"}
    entries = {p.name for p in folder.iterdir()}
    assert entries == payload, sorted(entries ^ payload)
    for name in entries:
        assert regular(folder / name)
    game = regular(folder / "game.sfp")
    report = json.loads(regular(folder / "report.json"))
    assert report["ok"] and report["verified_win"] and not report["ue_packaged"]
    assert report["content_id"] == "6d975ee9" and report["chapters"][0]["digest"] == "64ad4292"
    assert report["chapters"][0]["imported_meshes"][0]["source"] == "file"
    html = regular(folder / "play.html")
    marker = b',GAME="'
    start = html.index(marker) + len(marker)
    game_b64, rest = html[start:].split(b'",MODULE="', 1)
    wasm_b64 = rest.split(b'"', 1)[0]
    assert base64.b64decode(game_b64) == game
    assert base64.b64decode(wasm_b64) == regular(wasm)
    assert b"UE5/" not in html and b"SkeletalCube" not in html
    assert all(".uasset" not in name and "Oodle" not in name and ".sfrec" not in name
               for name in entries)
    with tempfile.TemporaryDirectory(prefix="specforge-m19-") as temp:
        cooked = Path(temp) / "fresh.sfp"
        subprocess.run([str(tool), "cook", str(source), str(cooked), "--strict"],
                       check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180)
        assert cooked.read_bytes() == game
    print(json.dumps({"ok": True, "files": len(entries), "archive_bytes": len(game),
                      "sha256": hashlib.sha256(game).hexdigest(),
                      "embedded_game_equal": True, "embedded_wasm_equal": True,
                      "fresh_cook_equal": True, "editor_assets_excluded": True}))


if __name__ == "__main__":
    main()
