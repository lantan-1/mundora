"""Local acceptance for a pinned three-section UE mesh. No export survives this test."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from ue_source import command

HERE = Path(__file__).resolve().parent
SCENE = HERE / "fixtures/ue-offroad.game"
SHA256 = "286b2ddb6094603f7cf689b9b6a1bf6269d52068468fd1c1cfdef659c2e4ccea"


def inspect(tool, path):
    assert path.stat().st_size == 8905356 and hashlib.sha256(path.read_bytes()).hexdigest() == SHA256
    sk = command(tool, "skeleton", path)
    assert (len(sk["bones"]), len(sk["active_bones"]), sk["max_influences"]) == (46, 22, 2)
    assert sk["bones"][12]["name"] == "HUB_FR"
    assert sk["skinned_vertices"] == 35788 and sk["mesh"]["triangles"] == 52620
    assert sk["mesh"]["used_slots"] == [0, 1, 2]
    slots = ["MI_Vehicle_Advanced_Vehicle_" + k for k in ("Suspension_Engine", "Wheels", "Body")]
    assert sk["material_slots"] == [dict(index=i, name=n, imported_name=n) for i, n in enumerate(slots)]
    sections = sk["sections"]
    assert len(sections) == 3
    expected = [
        (0, 47308, 0, 31086, [11, 10, 12, 7, 45, 5, 21, 20, 15, 22, 17, 28, 25, 31, 34, 33, 35, 41, 43, 44, 38]),
        (141924, 3392, 31086, 2940, [12, 22, 28, 38]),
        (152100, 1920, 34026, 1762, [7, 17, 25, 28, 31, 35, 38, 41]),
    ]
    for i, (section, row) in enumerate(zip(sections, expected)):
        assert section["material_index"] == section["section"] == section["original_section"] == i
        assert section["source_settings_applied"] and section["chunk_parent"] == -1
        assert tuple(section[k] for k in ("base_index", "triangles", "base_vertex_index", "vertices", "bone_map")) == row
    summaries = sk["section_summary"]
    assert len(summaries) == len(sections) == 3
    for section, summary in zip(sections, summaries):
        assert summary == {
            "section": section["section"],
            "material_index": section["material_index"],
            "triangles": section["triangles"],
            "vertices": section["vertices"],
            "bone_map_count": len(section["bone_map"]),
            "skin_weight_bits": sk["skin_weight_bits"],
            "original_section": section["original_section"],
            "source_settings_applied": True,
        }
    return dict(sha256=SHA256, sections=3, bones=46, vertices=35788, triangles=52620, slots=slots)


def replay(tool, archive):
    commands = ["inspect"]
    for tick in (29, 30, 60, 90, 120):
        commands += [f"replay {tick}", "inspect"]
    run = subprocess.run([tool, "agent", archive], input="\n".join(commands + ["events", "quit"]) + "\n",
                         text=True, capture_output=True, timeout=30, check=True)
    rows = [json.loads(r) for r in run.stdout.splitlines()]
    assert all(r["ok"] for r in rows) and rows[-1]["closed"]
    snapshots = {r["tick"]: r for r in rows if "parts" in r}
    for tick, angle in ((0, 0), (29, 0), (30, 0), (60, 17), (90, 34), (120, 34)):
        rig, control = snapshots[tick]["parts"]
        assert rig["id"] == "rig" and control["id"] == "control"
        assert rig["shape"] == control["shape"] == "vehicle"
        assert rig["play_tick"] == (None if tick < 30 else 30)
        assert rig["tracks"][0]["bone"] == "HUB_FR" and abs(rig["tracks"][0]["value"] - angle) < 1e-4
        assert not control["tracks"]
        for part in (rig, control):
            wheel = "A63F52" if part is rig and tick >= 30 else "1B2739"
            assert [part["slot_overrides"][str(i)]["rgb"] for i in range(3)] == ["427BA9", wheel, "E18C27"]
    assert [(e["tick"], e["event"], e["target"]) for e in rows[-2]["events"]
            if e["event"] in ("paint", "play", "win")] == [(30, "play", "rig"), (30, "paint", "rig.1"), (120, "win", "")]
    assert snapshots[120]["phase"] == "won" and snapshots[120]["digest"] == "18c1f7b0"
    return dict(paint_tick=30, turn_finished=90, ticks=120, digest=snapshots[120]["digest"])


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tool", type=Path)
    ap.add_argument("asset", type=Path)
    ap.add_argument("--wasm", type=Path)
    ap.add_argument("--render", action="store_true")
    args = ap.parse_args()
    tool = args.tool.resolve()
    result = dict(ok=True, local_only=True, mesh=inspect(tool, args.asset))
    source = SCENE.read_text(encoding="utf8")
    with tempfile.TemporaryDirectory(prefix="specforge-ue-offroad-") as temp:
        root = Path(temp)
        raw = root / "Content/OffroadCar/SKM_Offroad.uasset"
        raw.parent.mkdir(parents=True)
        shutil.copyfile(args.asset, raw)
        opts = ["--project", root, "--strict"]
        check = command(tool, "check", SCENE, "--assets", *opts)
        assert check["verified_win"] and not check["wrote_files"]
        chapter, = check["chapters"]
        assert chapter["imported_meshes"] == [dict(id="vehicle", positions=35788, triangles=52620,
                                                    used_slots=[0, 1, 2], source="file")]
        assert (chapter["ticks"], chapter["digest"]) == (120, "18c1f7b0")
        for old, new, code in (("slot rig 2", "slot rig 3", "E_SLOT"),
                               ("paint rig 1", "paint rig 3", "E_SLOT"),
                               ("rig.HUB_FR", "rig.Missing", "E_BONE")):
            row = command(tool, "check", "-", "--assets", *opts, source=source.replace(old, new), error=code)
            assert row["line"] == source[:source.index(old)].count("\n") + 1
        command(tool, "check", SCENE, "--assets", "--strict", error="E_PROJECT")
        archive = root / "local.sfp"
        cooked = command(tool, "cook", SCENE, archive, *opts)
        raw.unlink()  # Everything below must work without resolving the original file.
        verify = command(tool, "verify", archive, "--strict")
        for report in (cooked, verify):
            assert report["verified_win"] and report["content_id"] == check["content_id"]
            assert report["content_crc32"] == check["content_crc32"]
            assert report["chapters"][0]["digest"] == chapter["digest"]
        assert cooked["chapters"] == check["chapters"]
        result.update(content_id=check["content_id"], archive_bytes=archive.stat().st_size,
                      verified_without_source=True, rejected_invalid=4, agent=replay(tool, archive))
        if args.wasm:
            with archive.open("rb") as data:
                out = subprocess.check_output(["node", HERE / "ue_offroad.mjs", args.wasm], stdin=data, timeout=90)
            result["wasm"] = json.loads(out)
            assert result["wasm"]["content_id"] == check["content_id"]
        if args.render:
            images = []
            for tick in (29, 90):
                dest = root / f"{tick}.png"
                report = command(tool, "render", archive, dest, "1", str(tick), "4", "-8", "5",
                                 "0", "0", "0.75", "47", "--size", "640x360", "--clean")
                assert dest.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
                assert report["image"]["luma_levels"] > 32
                images.append(report["image"])
            assert images[0]["rgba_bottom_up_crc32"] != images[1]["rgba_bottom_up_crc32"]
            result["images"] = images
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
