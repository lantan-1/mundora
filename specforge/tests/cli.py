"""Exercise the installed compiler like an external author. No editor required."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

tool = Path(sys.argv[1]).resolve()
calls = 0

def run(*args, error=None, stdin=None, text=False, exe=tool):
    global calls
    calls += 1
    p = subprocess.run([exe, *args], input=stdin, text=True, encoding="utf8",
                       capture_output=True, cwd=work, timeout=90)
    assert p.returncode == (2 if error else 0), (args, p.returncode, p.stdout, p.stderr)
    if text:
        return p.stdout
    result = json.loads(p.stderr if error else p.stdout)
    if error:
        assert not p.stdout and not result["ok"], (args, result)
        if error != "doctor":
            assert result["code"] == error and result["fix"], (args, result)
    return result

with tempfile.TemporaryDirectory(prefix="SpecForge CLI ") as td:
    work = Path(td)
    help_text = run("--help", text=True)
    for op in ("check", "build", "render", "record", "verify", "agent", "map-info",
               "import-map", "prompt", "doctor", "model", "material", "skeleton", "catalog"):
        assert f"specforge {op}" in help_text
    prompt = run("prompt", text=True)
    for token in ("schema 2", "record", "--resume", "--native", "mesh.used_slots"):
        assert token in prompt
    schema = run("schema", "2")
    assert "--native" in schema["examples"]["build_linux_native"]
    assert "OriginalDataSectionIndex" in schema["ue_skeletal"]["sections"]
    assert "mesh.used_slots" in schema["material_slots"]["mapping"]
    recording = schema["workflow"]["record"]
    assert recording["limits"]["fps"] == [1, 60] and recording["defaults"]["fps"] == 24
    for flag in ("--from", "--to", "--hold", "--fps", "--size", "--clean", "--mp4", "--resume"):
        assert flag in recording["command"] and flag in help_text
    sample = "\n".join(schema["sample"]) + "\n"
    assert run("check", "-", stdin=sample)["verified_win"]
    assert run("check", "-", "--assets", "--strict", stdin=sample)["wrote_files"] is False
    assert list(work.iterdir()) == []
    doctor = run("doctor", "--render")
    assert doctor["can_build"] and doctor["graphics"]["readback"]
    assert doctor["graphics"]["image"]["width"] == 321
    for name in ("minimal", "windward", "ember", "frost", "tidefall"):
        file = name+".game"
        assert run("init", file, name)["spec"] == 2
        assert run("check", file)["verified_win"]
    old = (work/"minimal.game").read_bytes()
    run("init", "minimal.game", "ember", error="E_EXISTS")
    assert old == (work/"minimal.game").read_bytes()
    (work/"blocked").mkdir()
    (work/"blocked/keep").write_text("keep")
    run("build", "minimal.game", "blocked", error="E_EXISTS")
    assert (work/"blocked/keep").read_text() == "keep"
    run("build", "minimal.game", "bad-size", "--size", "64x64", error="E_USAGE")
    no_route = "\n".join(row for row in sample.splitlines() if not row.startswith("route "))
    assert not run("check", "-", stdin=no_route)["verified_win"]
    run("check", "-", "--assets", "--strict", error="E_ROUTE_REQUIRED", stdin=no_route)
    run("build", "-", "no-route", "--strict", error="E_ROUTE_REQUIRED", stdin=no_route)
    assert not run("cook", "-", "loose.sfp", stdin=no_route)["verified_win"]
    assert not run("verify", "loose.sfp")["verified_win"]
    run("record", "loose.sfp", "unplayable", error="E_ROUTE_REQUIRED")
    run("verify", "loose.sfp", "--strict", error="E_ROUTE_REQUIRED")
    broken = sample + "asset hull missing.obj\n"
    (work/"broken.game").write_text(broken)
    (work/"test.spec").write_text("journey 1\nchapter minimal.game\nchapter broken.game\n")
    assert run("check", "test.spec")["verified_win"]
    err = run("check", "test.spec", "--assets", "--strict", error="E_ASSET")
    assert err["chapter"] == 2 and err["line"] == len(broken.splitlines()), err
    run("build", "test.spec", "broken", "--strict", error="E_ASSET")
    bad_slot = sample + "asset hull ship.obj\npart boat hull CCCCCC 1 3 0 1 1 1 0 none\nslot boat 12 99BBCC\n"
    (work/"ship.obj").write_text("v 0 0 0\nv 0 0 1\nv 1 0 0\nf 1 2 3\n")
    err = run("check", "-", "--assets", "--strict", error="E_SLOT", stdin=bad_slot)
    assert err["line"] == len(bad_slot.splitlines()) and "[0]" in err["fix"]
    alt = work/tool.name
    shutil.copy2(tool, alt)
    err = run("doctor", error="doctor", exe=alt)
    assert not err["can_build"] and err["runtime"]["code"] == "E_RUNTIME"
    run("build", "minimal.game", "missing", error="E_RUNTIME", exe=alt)
    (work/"voyager.wasm").write_bytes(b"\x00asm\x01\x00\x00\x00wrong_stamp")
    run("build", "minimal.game", "mismatch", error="E_RUNTIME", exe=alt)
    assert not any((work/x).exists() for x in ("missing", "broken", "mismatch", "bad-size", "no-route"))
    assert not list(work.glob(".*.partial"))
    report = run("build", "minimal.game", "new game", "--strict", "--size", "321x181")
    assert report["verified_win"] and report == json.loads((work/"new game/report.json").read_text())
    archive = work/"new game/game.sfp"
    assert run("verify", archive, "--strict")["content_id"] == report["content_id"]
    original = archive.read_bytes()
    run("cook", "minimal.game", archive, error="E_EXISTS")
    assert archive.read_bytes() == original
    (work/"damaged.sfp").write_bytes(original[:-1] + bytes([original[-1]^1]))
    run("verify", "damaged.sfp", error="E_ARCHIVE")
    run("render", archive, "no.png", "1", "10000000000", error="E_USAGE")
    assert not (work/"no.png").exists()
    for opts in (["--fps", "0"], ["--resume", "--resume"], ["--mp4", "--size", "321x181"],
                 ["--from", "20", "--to", "19"], ["--hold", "601"]):
        run("record", archive, "invalid", *opts, error="E_USAGE")
    assert not (work/"invalid").exists() and not list(work.glob(".*.sfrec"))
    clip = run("record", archive, "clip", "1", "--from", "1", "--to", "1",
               "--resume", "--clean", "--size", "320x180")
    assert clip["frames"] == clip["unique_draws"] == 1 and clip["recovered_draws"] == 0
    assert clip["samples"] == 1000 and clip["clean"] and clip["resume"] and clip["video"] is None
    assert clip == json.loads((work/"clip/report.json").read_text())
    assert (work/"clip/frame-00000.png").is_file() and not list(work.glob(".*.sfrec"))
    run("record", archive, "clip", error="E_EXISTS")
    assert not list(work.glob(".*.partial"))
    print(json.dumps(dict(ok=True, commands=calls, backend=doctor["backend"],
                          software=doctor["graphics"]["software"], templates=5,
                          checked="diagnostics, original files, strict mode, runtime, cook, verify, preview, recording")))

