"""Verify four pinned real editor packages and replay in a disposable local project."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from ue_source import command

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tools"))
from ue_fixture import SAMPLES

CASES = {
    # version, main, release, branch, weight bits, bones, vertices, triangles, local mapping
    "default": (1004,59,33,59,8,1,24,12,[0]),
    "index": (1010,118,47,124,16,6,7447,8933,[2,3,1,4,5]),
    "touch": (1010,118,47,124,16,8,11418,13232,[1,4,3,6,5,2,7]),
    "biped": (1011,119,51,134,16,161,6,2,[0]),
}


def validate(tool, key, asset):
    ver, main, release, branch, bits, bones, vertices, tris, mapping = CASES[key]
    assert asset.stat().st_size < 8 << 20
    assert hashlib.sha256(asset.read_bytes()).hexdigest() == SAMPLES[key][1]
    probe = command(tool, "probe", asset)["asset"]
    assert probe["custom_versions"]["697DD581-E64F41AB-AA4A51EC-BEB7B628"] == main
    report = command(tool, "skeleton", asset)
    assert report["ue5"] == probe["ue5"] == ver and report["skin_weight_bits"] == bits
    assert report["streams"] == dict(ue5_main=main,ue5_release=release,fortnite_main=branch)
    assert report["limits"]["soft_vertex_bytes"] == (136 if bits == 16 else 124)
    assert len(report["bones"]) == bones and report["skinned_vertices"] == vertices
    section, = report["sections"]
    assert section["bone_map"] == mapping and section["cloth_mapping_lods"] == int(key == "default")
    assert section["triangles"] == tris and section["vertices"] == vertices
    summary, = report["section_summary"]
    assert summary == {
        "section": section["section"],
        "material_index": section["material_index"],
        "triangles": section["triangles"],
        "vertices": section["vertices"],
        "bone_map_count": len(section["bone_map"]),
        "skin_weight_bits": report["skin_weight_bits"],
        "original_section": section["original_section"],
        "source_settings_applied": True,
    }
    assert report["mesh"]["used_slots"] == [0]
    if key == "biped":
        assert len(report["material_slots"]) == 2
    return dict(ue5=ver,bits=bits,bones=bones,vertices=vertices,triangles=tris,
                empty_cloth_lods=section["cloth_mapping_lods"])


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tool",type=Path)
    for key in CASES:
        ap.add_argument("--"+key,type=Path,required=True)
    ap.add_argument("--wasm",type=Path)
    ap.add_argument("--render",action="store_true")
    args=ap.parse_args()
    tool=args.tool.resolve()
    scene=HERE / "fixtures/ue-streams.game"
    result=dict(ok=True,local_only=True,sources={})
    with tempfile.TemporaryDirectory(prefix="specforge-streams-") as temp:
        project=Path(temp)
        content=project / "Content"
        content.mkdir()
        for key in CASES:
            path=getattr(args,key)
            result["sources"][key]=validate(tool,key,path)
            shutil.copyfile(path,content / Path(SAMPLES[key][0]).name)
        opts=["--project",project,"--strict"]
        check=command(tool,"check",scene,"--assets",*opts)
        assert check["verified_win"] and check["asset_files_checked"] and not check["wrote_files"]
        chapter,=check["chapters"]
        assert [(r["positions"],r["triangles"],r["source"]) for r in chapter["imported_meshes"]] == [
            (case[6],case[7],"file") for case in CASES.values()]
        assert (chapter["ticks"],chapter["digest"]) == (90,"ef5bdc26")
        archive=project/"only-local.sfp"
        cook=command(tool,"cook",scene,archive,*opts)
        assert cook["chapters"] == check["chapters"]
        shutil.rmtree(content)
        verify=command(tool,"verify",archive,"--strict")
        for row in (cook,verify):
            assert row["verified_win"] and row["content_id"] == check["content_id"]
            assert row["content_crc32"] == check["content_crc32"]
            assert row["chapters"][0]["digest"] == chapter["digest"]
        result.update(content_id=check["content_id"], ticks=90, digest=chapter["digest"], verified_without_source=True)
        actions="replay 15\ninspect\nreplay 75\ninspect\nreplay 90\nquit\n"
        run=subprocess.run([tool,"agent",archive],input=actions,capture_output=True,text=True,timeout=30,check=True)
        ready,first,start,second,end,won,closed=map(json.loads,run.stdout.splitlines())
        assert all(r["ok"] for r in (ready,first,start,second,end,won,closed))
        assert won["digest"] == "ef5bdc26" and won["phase"] == "won" and closed["closed"]
        assert len(start["parts"]) == len(end["parts"]) == 4
        assert all(p["tracks"][0]["value"]==0 and p["play_tick"]==15 for p in start["parts"])
        assert [p["tracks"][0]["value"] for p in end["parts"]] == [27,32,29,0.5]
        if args.wasm:
            with archive.open("rb") as data:
                out=subprocess.check_output(["node",HERE/"ue_streams.mjs",args.wasm],stdin=data,timeout=60)
            result["wasm"]=json.loads(out)
            assert result["wasm"]["content_id"] == check["content_id"]
        if args.render:
            images=[]
            for tick in (15,75):
                dest=project/f"{tick}.png"
                r=command(tool,"render",archive,dest,"1",str(tick),"0","-10","5","0","0","1.5","43",
                          "--size","640x360","--clean")
                assert dest.read_bytes().startswith(b"\x89PNG\r\n\x1a\n") and r["image"]["luma_levels"]>32
                images.append(r["image"])
            assert images[0]["rgba_bottom_up_crc32"] != images[1]["rgba_bottom_up_crc32"]
            result["images"]=images
    print(json.dumps(result,indent=2))


if __name__=="__main__":
    main()
