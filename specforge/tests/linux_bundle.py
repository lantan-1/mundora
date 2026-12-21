"""Acceptance test for locally generated tool and game archives. No editor or compiler SDK required."""
from hashlib import sha256
from pathlib import Path
import json
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
GAMES = {
    "voyage": ("1cbd8594", [(874, "3f4fdbd2"), (1950, "d0363371"), (2092, "7a90c428"), (3741, "38f5a520")]),
    "tideclock": ("98009c21", [(1367, "abf5546a")]),
    "skyloom": ("f45a6b30", [(583, "aeb1a77d")]),
}


def manifest(path):
    rows = (path / "SHA256SUMS").read_text().splitlines()
    expected = {}
    for row in rows:
        key, name = row.split("  ", 1)
        assert name not in expected and name != "SHA256SUMS"
        expected[name] = key
    found = {}
    for file in path.rglob("*"):
        assert not file.is_symlink(), file
        if file.is_dir() or file == path / "SHA256SUMS":
            continue
        assert file.is_file() and file.stat().st_nlink == 1
        assert file.suffix.lower() not in {".uasset", ".umap", ".sfs", ".sfrec", ".so", ".dll", ".o"}
        found[file.relative_to(path).as_posix()] = sha256(file.read_bytes()).hexdigest()
    assert expected == found, (path, set(expected) ^ set(found))
    return len(rows)


def main(folder):
    archive_count = manifest(folder)
    assert archive_count == 2
    with tempfile.TemporaryDirectory(prefix="SpecForge installed ") as tmp:
        work = Path(tmp)
        tools = work / "SpecForge-Linux-x64"
        games = work / "SpecForge-Games"

        def command(*args, parse=True, stdin=None, cwd=work):
            r = subprocess.run(args, cwd=cwd, input=stdin, text=True, capture_output=True, timeout=360)
            assert r.returncode == 0, (args, r.returncode, r.stderr, r.stdout[:500])
            return json.loads(r.stdout) if parse else r.stdout

        command("tar", "-xzf", folder / "SpecForge-Linux-x64.tar.gz", parse=False)
        command("unzip", "-q", folder / "SpecForge-Games.zip", parse=False)
        files = [manifest(tools), manifest(games)]
        exe = tools / "specforge"
        result = {"files_checked": sum(files), "games": {}}
        result["doctor"] = command(exe, "doctor", "--render")
        assert result["doctor"]["can_build"] and result["doctor"]["runtime"]["native_available"]
        assert command(exe, "schema", "2") == json.loads((tools / "schema2.json").read_text())
        assert command(exe, "prompt", parse=False).strip() == (tools / "AI-PROMPT.txt").read_text().strip()
        for name, (identity, ticks) in GAMES.items():
            path = games / name
            spec = tools / "examples" / (name + (".spec" if name == "voyage" else ".game"))
            recheck = command(exe, "check", spec, "--assets", "--strict")
            assert recheck["content_id"] == identity and recheck["verified_win"]
            checked = command(exe, "verify", path / "game.sfp", "--strict")
            assert checked["content_id"] == identity and checked["verified_win"]
            assert [(c["ticks"], c["digest"]) for c in checked["chapters"]] == ticks
            agent = command(sys.executable, HERE / "agent.py", exe, path)
            web = command("node", HERE / "wasm.mjs", path / "play.html")
            assert web["ok"] and agent["ok"]
            assert [(c["ticks"], c["digest"]) for c in web["chapters"]] == ticks
            result["games"][name] = dict(content_id=identity, agent=agent, web=web)
            print(f"{name} verified from extracted files", file=sys.stderr, flush=True)
        # Run the exact one-command build from the first page of the author guide.
        rebuilt = command("./specforge", "build", "examples/tideclock.game", "first-game",
                          "--strict", "--native", cwd=tools)
        assert rebuilt["verified_win"] and rebuilt["content_id"] == GAMES["tideclock"][0]
        rebuilt_dir = tools / "first-game"
        native = games / "tideclock" / "Voyager"
        for name in ("game.sfp", "play.html", "Voyager", "THIRD-PARTY.txt", "LICENSE.txt"):
            assert (rebuilt_dir / name).read_bytes() == (native.parent / name).read_bytes()
        rebuilt_dir.rename(work / "standalone-rebuild")
        result["rebuild"] = {"content_id": rebuilt["content_id"], "identical_game_and_players": True}
        result["solutions"] = command(sys.executable, HERE / "tideclock.py", exe, native.parent)
        result["smoke"] = command(native, "--smoke")
        assert result["smoke"]["rgb_matches"] and result["smoke"]["queued_pcm_bytes"] > 0
        command(native, "--verify", "native-check.json", parse=False)
        result["native"] = json.loads((work / "native-check.json").read_text())
        assert result["native"]["ok"] and result["native"]["chapters"][0]["digest"] == "abf5546a"
        assert [manifest(tools), manifest(games)] == files
        result["ok"] = True
        print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
