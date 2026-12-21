"""Local-only Linux source acceptance. No --reuse and no persistent cooked UE output."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from ue_source import command
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tools"))
from ue_codec import NAME

MAPS = {
    # expected converted instances, external actor packages, digest
    "Maps/Templates/Template_Default": (1,0,"6d28c46d"),
    "Maps/Templates/TimeOfDay_Default": (2,0,"b4e1b456"),
    "Maps/Templates/VR-Basic": (16,0,"59c58992"),
    "WorldPartition/UnitTests/FourCubes": (6,8,"b61331a9"),
}
TEXTURES = {
    "EngineResources/DefaultTexture.uasset": (128,"e7fa4876",False),
    "EngineResources/WhiteSquareTexture.uasset": (32,"956bac74",False),
    "EngineMeshes/T_Mat_UnrealTech_01_D.uasset": (2048,"d69b25d2",True),
}


def check_library(tool, ue, content, temp):
    test = content / "BasicShapes/Cube.uasset"
    dummy = temp / "fake"
    lib = dummy / NAME
    lib.parent.mkdir(parents=True)
    data = (ue / NAME).read_bytes()
    assert len(data)==685360
    errors = []
    for kind in ("missing","short","altered","symlink"):
        if kind=="short":
            lib.write_bytes(data[:128])
        elif kind=="altered":
            lib.write_bytes(data[:-1]+bytes([data[-1]^1]))
        elif kind=="symlink":
            lib.symlink_to(ue / NAME)
        row = command(tool,"mesh",test,dummy,error="E_MESH")
        assert "Oodle" in row["message"]
        if kind=="altered":
            assert "SHA-256" in row["message"]
        errors.append(kind)
        if lib.exists():
            lib.unlink()
    return errors


def corpus(tool, ue, content, temp):
    entries=json.loads((HERE/"fixtures/ue-static-stats.json").read_text())
    result=dict(mesh_count=0, mesh_triangles=0, multi_material=0, texture_count=0, compressed_textures=0)
    for path, expected in entries.items():
        file=content/path
        mesh=command(tool,"mesh",file,ue)["mesh"]
        assert [mesh[k] for k in ("positions","instances","triangles","used_slots")] == expected, path
        assert mesh["normals"]==mesh["uv0"]==mesh["instances"]
        missing=command(tool,"mesh",file,temp,error="E_MESH")
        assert "Oodle" in missing["message"]
        result["mesh_count"]+=1
        result["mesh_triangles"]+=mesh["triangles"]
        result["multi_material"]+=len(mesh["used_slots"])>1
    for path, (size, crc, compressed) in TEXTURES.items():
        file=content/path
        t=command(tool,"texture",file,ue)
        assert t["size"]==[size,size] and t["rgba_crc32"]==crc and t["cooked"]==[512,512]
        if compressed:
            assert "Oodle" in command(tool,"texture",file,temp,error="E_TEXTURE")["message"]
        else:
            assert command(tool,"texture",file,temp)==t
        result["texture_count"]+=1
        result["compressed_textures"]+=compressed
    return result


def map_case(args, name, temp):
    tool,ue=args.tool,args.root
    source=ue / "Engine/Content" / (name+".umap")
    count,external,digest=MAPS[name]
    spec=temp / (source.stem+".game")
    archive=spec.with_suffix(".sfp")
    result=command(tool,"import-map",source,spec,ue)
    assert not result["original_scripts"] and not result["computed_material_graphs"]
    assert result["external_actor_packages"]==external and result["converted"]==count
    assert len(result["instances"])==count and all(not r["packed_mesh"] for r in result["instances"])
    details=result.get("override_fallback_details",[])
    assert len(details)==result["override_fallbacks"]
    assert all(set(row)=={"component","part","slot","asset","reason"} and isinstance(row["slot"],int)
               for row in details)
    if args.reference:
        reference=json.loads((args.reference / (source.stem+"-a.json")).read_text(encoding="utf-8-sig"))
        previous={v["component"]:v for v in reference["instances"]}
        assert len(previous)==count
        for obj in result["instances"]:
            old=previous[obj["component"]]
            assert old["asset"]==obj["asset"]
            for actual, expected in zip([obj["pivot_m"],*obj["aabb_m"]], [old["pivot_m"],*old["aabb_m"]]):
                assert len(actual)==len(expected)==3 and all(abs(a-b)<0.0001 for a,b in zip(actual,expected))
    strict=not result["skipped"] and result["override_fallbacks"]==0
    another=temp / (source.stem+"-strict.game")
    if strict:
        command(tool,"import-map",source,another,ue,"--strict")
        assert another.read_bytes()==spec.read_bytes()
    else:
        command(tool,"import-map",source,another,ue,"--strict",error="E_MAP")
        assert not another.exists()
    if source.stem=="FourCubes":
        assert strict and result["overrides_applied"]==2
    check=command(tool,"check",spec,"--assets",ue,"--strict")
    cooked=command(tool,"cook",spec,archive,ue,"--strict")
    verify=command(tool,"verify",archive,"--strict")
    for row in (check,cooked,verify):
        assert row["verified_win"] and row["content_id"]==check["content_id"]
        assert row["chapters"][0]["digest"]==digest and row["chapters"][0]["ticks"]==62
    imported=cooked["chapters"][0]["imported_meshes"]
    assert len(imported)==len({r["asset"] for r in result["instances"]})
    assert all(row["source"]=="file" for row in imported)
    summary=dict(name=source.stem,instances=count,meshes=len(imported),external=external,strict_import=strict,
                 strict_replay=True,content_id=cooked["content_id"],digest=digest,skipped=result["skipped"],
                 fallbacks=result["override_fallbacks"],mapped=result["overrides_applied"])
    if args.wasm:
        report=spec.with_suffix(".json")
        report.write_text(json.dumps(cooked))
        wasm=json.loads(subprocess.check_output(["node",HERE/"wasm.mjs",args.wasm,archive,report],timeout=90))
        assert wasm["ok"] and wasm["chapters"][0]["digest"]==digest
        summary["wasm"]=wasm["chapters"][0]
    if args.render:
        path=spec.with_suffix(".png")
        image=command(tool,"render",archive,path,"1","0","--size","481x271","--clean")["image"]
        assert image["luma_levels"]>32 and path.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        summary["image"]=image
    return summary


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tool",type=Path)
    parser.add_argument("root",type=Path)
    parser.add_argument("--reference",type=Path,help="optional previous Windows import JSONs, not cooked files")
    parser.add_argument("--wasm",type=Path)
    parser.add_argument("--render",action="store_true")
    args=parser.parse_args()
    args.tool=args.tool.resolve()
    args.root=args.root.resolve()
    content=args.root / "Engine/Content"
    with tempfile.TemporaryDirectory(prefix="specforge-ue-codec-") as folder:
        temp=Path(folder)
        errors=check_library(args.tool,args.root,content,temp)
        stats=corpus(args.tool,args.root,content,temp)
        maps=[map_case(args,k,temp) for k in MAPS]
        if args.render:
            diag=command(args.tool,"doctor","--render","--ue",args.root)
            assert diag["ue_import"]["hash_verified"] and diag["ue_import"]["symbol_loaded"]
            fail=subprocess.run([args.tool,"doctor","--ue",temp],text=True,capture_output=True,timeout=30)
            assert fail.returncode==2 and not fail.stdout
            row=json.loads(fail.stderr)
            assert row["can_build"] and not row["ok"] and row["ue_import"]["code"]=="E_CODEC"
    print(json.dumps(dict(ok=True,local_only=True,reuse=False,rejected_libraries=errors,corpus=stats,
                          compared_windows_metadata=bool(args.reference),maps=maps),ensure_ascii=False,indent=2))


if __name__=="__main__":
    main()
