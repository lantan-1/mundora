"""Local-only acceptance test using UE editor sources, without Oodle or --reuse.

    python3 tests/ue_source.py PATH_TO_SPECFORGE UE_ROOT [--check-only] [--wasm PATH] [--render]

The only retained output is a JSON summary on stdout. The temporary archive
and the optional rendered frames must not be included in downloadable demos.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def command(tool, *args, source=None, error=None):
    p = subprocess.run([tool, *args], input=source, capture_output=True,
                       encoding="utf8", timeout=120)
    assert p.returncode == (2 if error else 0), (args, p.stdout, p.stderr)
    result = json.loads(p.stderr if error else p.stdout)
    if error:
        assert not p.stdout and not result["ok"] and result["code"] == error, result
    else:
        assert result["ok"], result
    return result


def check_source(tool, root, scene):
    content = root / "Engine/Content"
    rig = command(tool, "skeleton", content / "EngineMeshes/SkeletalCube.uasset")
    assert rig["scope"] == "uncooked_1004_single_lod"
    assert [(b["name"], b["parent"]) for b in rig["bones"]] == [("Bone01", None), ("Bone02", 0)]
    assert abs(rig["bones"][1]["translation_cm"][0] - 14.325964) < 1e-4
    assert rig["skinned_vertices"] == 24 and rig["max_influences"] == 1
    assert rig["material_slots"] == [{"index": 0, "name": "MaterialSlot", "imported_name": "MaterialSlot"}]
    section, = rig["sections"]
    assert section["bone_map"] == [0, 1] and section["material_index"] == 0
    assert section["base_index"] == section["base_vertex_index"] == 0
    assert section["triangles"] == 12 and section["vertices"] == 24
    assert section["source_settings_applied"] and rig["active_bones"] == [0, 1]
    assert rig["mesh"]["used_slots"] == [0] and rig["mesh"]["uv0"] == 24

    textures = []
    for name, key, size, crc in [("DefaultTexture", "grid", 128, "e7fa4876"),
                                 ("WhiteSquareTexture", "white", 32, "956bac74")]:
        path = content / "EngineResources" / (name + ".uasset")
        tex = command(tool, "texture", path, root)
        assert tex["size"] == [size, size] and tex["cooked"] == [512, 512]
        assert tex["rgba_crc32"] == crc, tex
        textures.append(dict(id=key, rgba_crc32=crc, source="file"))

    check = command(tool, "check", "-", "--assets", root, "--strict", source=scene)
    assert check["asset_files_checked"] and not check["wrote_files"] and check["verified_win"]
    chapter, = check["chapters"]
    assert chapter["imported_textures"] == textures
    assert chapter["imported_meshes"] == [dict(id="beaconRig", positions=24, triangles=12,
                                                used_slots=[0], source="file")]
    assert (chapter["ticks"], chapter["digest"], chapter["events"]) == (313, "ded754e9", 14)
    bad = [("slot west 0", "slot west 1", "E_SLOT"),
           ("paint west 0", "paint west 1", "E_SLOT"),
           ("west.Bone02", "west.Missing", "E_BONE"),
           ("WhiteSquareTexture.uasset", "MissingSource.uasset", "E_ASSET")]
    for text, replacement, code in bad:
        assert scene.count(text) == 1
        altered = scene.replace(text, replacement)
        result = command(tool, "check", "-", "--assets", root, "--strict",
                         source=altered, error=code)
        assert result["line"] == scene[:scene.index(text)].count("\n") + 1
    command(tool, "check", "-", "--assets", "--strict", source=scene, error="E_ASSET")
    return check


def inspect_replay(rows, check):
    assert all(row["ok"] for row in rows), rows
    assert rows[0]["ready"] and rows[0]["content_id"] == check["content_id"]
    assert rows[-1]["closed"]
    snapshots = {row["tick"]: row for row in rows if "parts" in row}
    for tick, rgb, tex, angle in [(0, "2BCEC4", 0, 0), (74, "2BCEC4", 0, 0),
                                  (75, "FFDB78", 1, 0), (102, "FFDB78", 1, -46),
                                  (164, "FFDB78", 1, None), (165, "FFDB78", 1, 38),
                                  (313, "FFDB78", 1, 38)]:
        state = snapshots[tick]
        parts = {part["id"]: part for part in state["parts"]}
        west, east = parts["west"], parts["east"]
        assert west["shape"] == east["shape"] == "beaconRig"
        assert west["cued"] and not east["cued"]
        assert west["play_tick"] == (None if tick < 75 else 75)
        assert west["slot_overrides"]["0"]["rgb"] == rgb
        assert west["slot_overrides"]["0"]["texture"] == tex
        assert east["slot_overrides"]["0"]["rgb"] == "FF874C"
        assert east["slot_overrides"]["0"]["texture"] == 1
        assert state["gates"]["door"] == (tick >= 165)
        assert west["tracks"][0]["bone"] == east["tracks"][0]["bone"] == "Bone02"
        if angle is not None:
            assert abs(west["tracks"][0]["value"] - angle) < 0.001
    assert snapshots[313]["phase"] == "won" and snapshots[313]["digest"] == "ded754e9"
    events = rows[-2]["events"]
    assert len(events) == 14
    assert [(e["tick"], e["event"], e["target"]) for e in events
            if e["event"] in ("play", "paint", "open", "win")] == [
                (75, "play", "west"), (75, "paint", "west.0"),
                (165, "open", "door"), (313, "win", "")]
    return dict(trigger=75, open=165, final=313, events=len(events))


def replay_commands():
    commands = ["inspect"]
    for tick in (74, 75, 102, 164, 165, 313):
        commands.extend([f"replay {tick}", "inspect"])
    return commands + ["events", "quit"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tool", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("--wasm", type=Path)
    parser.add_argument("--render", action="store_true")
    args = parser.parse_args()
    if args.check_only and (args.wasm or args.render):
        parser.error("--check-only does not create an archive for --wasm or --render")
    tool, root = args.tool.resolve(), args.root.resolve()
    here = Path(__file__).resolve().parent
    source = here.parent / "examples/ue-source.game"
    check = check_source(tool, root, source.read_bytes().decode("utf-8"))
    result = dict(ok=True, check=check, local_only=True, reuse=False, cooked=False)
    if not args.check_only:
        with tempfile.TemporaryDirectory(prefix="specforge-ue-source-") as temp:
            archive = Path(temp) / "local.sfp"
            cook = command(tool, "cook", source, archive, root, "--strict")
            verified = command(tool, "verify", archive, "--strict")
            for report in (cook, verified):
                assert report["verified_win"] and report["content_id"] == check["content_id"]
                assert report["content_crc32"] == check["content_crc32"]
                assert report["chapters"][0]["digest"] == check["chapters"][0]["digest"]
            assert cook["chapters"] == check["chapters"]
            assert archive.stat().st_size == cook["archive_bytes"]
            result["cooked"] = True
            run = subprocess.run([tool, "agent", archive], text=True, encoding="utf8",
                                 input="\n".join(replay_commands())+"\n",
                                 capture_output=True, timeout=30, check=True)
            result["replay"] = inspect_replay([json.loads(r) for r in run.stdout.splitlines()], check)
            if args.wasm:
                with archive.open("rb") as stream:
                    out = subprocess.check_output(["node", here / "ue_pose.mjs", args.wasm.resolve()],
                                                  stdin=stream, timeout=60)
                result["wasm"] = json.loads(out)
                assert result["wasm"]["content_id"] == check["content_id"]
            if args.render:
                images = []
                for tick in (74, 102, 165, 225):
                    image = Path(temp) / f"tick-{tick}.png"
                    report = command(tool, "render", archive, image, "1", str(tick),
                                     "0", "-12", "4.7", "0", "0", "2", "55",
                                     "--size", "640x360", "--clean")
                    assert image.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
                    assert report["image"]["luma_levels"] > 32
                    images.append(report)
                assert len({r["image"]["rgba_bottom_up_crc32"] for r in images}) == len(images)
                result["images"] = images
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
