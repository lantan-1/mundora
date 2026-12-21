#!/usr/bin/env python3
"""Verify one pinned editor test fixture against the local UE dependency manifest.

Offline by default. --fetch downloads only the selected official dependency pack.
Run from a licensed UE checkout. Outputs stay in the private local test cache.
"""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import tempfile
from xml.parsers import expat

UE = Path(__file__).resolve().parents[5]
CACHE = UE.parent / "Build/Cloud/checks/ue-local"
CDN = "https://cdn.unrealengine.com/dependencies"
SAMPLES = {
    "offroad": ("Templates/TemplateResources/Standard/Vehicles/Content/OffroadCar/SKM_Offroad.uasset",
                "286b2ddb6094603f7cf689b9b6a1bf6269d52068468fd1c1cfdef659c2e4ccea"),
    "default": ("Engine/Content/EditorMeshes/SkeletalMesh/DefaultSkeletalMesh.uasset",
                "dbd898bc57a5be3a79d91a523a6c57391d060f5af90cb8b9359323223c91203d"),
    "index": ("Engine/Plugins/VirtualProduction/VirtualScouting/Content/Art/IndexKnuckle/SKM_ValveIndex.uasset",
              "4b648a315a30c84a758fb9bf5ec45eb3f013cfae1a078165a2cf58390e741365"),
    "touch": ("Engine/Plugins/VirtualProduction/VirtualScouting/Content/Art/OculusTouch/SKM_OculusTouch.uasset",
              "4f74f4733b8fa3f91203a8c40a870925cf6357d98338d31ad86a666bed48aff7"),
    "biped": ("Engine/Plugins/Animation/ControlRigModules/Content/Modules/Meshes/SKM_Biped_Template.uasset",
              "4905bd60577df2486f520f07b32137c9fb0d16abea8efc593663bc1fce56e10f"),
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def dependency(name):
    """Read Files, Blobs and Packs in GitDependencies order, without a full XML tree."""
    found = {}

    def start(tag, a):
        match = ((tag == "DependencyManifest") or
                 (tag == "File" and a["Name"] == name) or
                 (tag == "Blob" and a["Hash"] == found.get("File", {}).get("Hash")) or
                 (tag == "Pack" and a["Hash"] == found.get("Blob", {}).get("PackHash")))
        if match:
            require(tag not in found, f"duplicate {tag}")
            found[tag] = a

    xml = expat.ParserCreate()
    xml.StartElementHandler = start
    with (UE / "Engine/Build/Commit.gitdeps.xml").open("rb") as source:
        xml.ParseFile(source)
    require(len(found) == 4, f"incomplete manifest entry for {name}")
    require(found["DependencyManifest"]["BaseUrl"] == CDN, "unexpected CDN")
    blob, pack = found["Blob"], found["Pack"]
    for item in (blob, pack):
        require(re.fullmatch("[0-9a-f]{40}", item["Hash"]), "invalid dependency hash")
    require(re.fullmatch("UnrealEngine-[0-9]+", pack["RemotePath"]), "invalid dependency path")
    size, compressed = int(pack["Size"]), int(pack["CompressedSize"])
    start, length = int(blob["PackOffset"]), int(blob["Size"])
    require(0 < compressed <= 16 << 20 and 0 < size <= 64 << 20, "pack outside test budget")
    require(0 <= start < start + length <= size, "blob outside dependency pack")
    return dict(file=name, sha1=blob["Hash"], size=length, offset=start, pack=pack["Hash"],
                remote=pack["RemotePath"], pack_size=size, compressed=compressed)


def download(dep):
    url = f'{CDN}/{dep["remote"]}/{dep["pack"]}'
    return subprocess.check_output(["curl", "-q", "-fsS", "--proto", "=https",
                                    "--connect-timeout", "8", "--max-time", "60",
                                    "--max-filesize", str(dep["compressed"]), url], timeout=70)


def unpack(data, dep):
    require(len(data) == dep["compressed"], "compressed length mismatch")
    with gzip.GzipFile(fileobj=io.BytesIO(data)) as src:
        buf = src.read(dep["pack_size"] + 1)
    require(len(buf) == dep["pack_size"] and hashlib.sha1(buf).hexdigest() == dep["pack"],
            "uncompressed pack mismatch")
    offset = dep["offset"]
    return buf[offset:offset + dep["size"]]


def validate(data, dep, digest):
    require(len(data) == dep["size"] and hashlib.sha1(data).hexdigest() == dep["sha1"],
            "manifest blob mismatch")
    require(hashlib.sha256(data).hexdigest() == digest, "unrecognized test asset revision")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample", choices=SAMPLES)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--source", type=Path, help="verify an existing .uasset in place")
    source.add_argument("--fetch", action="store_true", help="allow HTTPS download on cache miss")
    source.add_argument("--pack", type=Path, help="extract a local GitDependencies gzip pack")
    args = parser.parse_args()
    name, digest = SAMPLES[args.sample]
    dep = dependency(name)
    target = CACHE / Path(name).name
    path = args.source or (UE / name if (UE / name).is_file() else target)
    if args.source or (path.is_file() and not args.pack):
        require(path.is_file() and path.stat().st_size == dep["size"], "missing or wrong-sized asset")
        validate(path.read_bytes(), dep, digest)
    else:
        if args.pack:
            require(args.pack.stat().st_size == dep["compressed"], "wrong-sized pack")
            data = args.pack.read_bytes()
        elif args.fetch:
            data = download(dep)
        else:
            parser.error("asset unavailable offline, specify --source, --pack or --fetch")
        asset = unpack(data, dep)
        validate(asset, dep, digest)
        CACHE.mkdir(exist_ok=True, parents=True)
        path = target
        if path.exists():
            require(path.stat().st_size == len(asset) and path.read_bytes() == asset,
                    "different cache entry exists, refusing to overwrite")
        else:
            # Only a fully written verified asset can become the cache entry.
            with tempfile.NamedTemporaryFile(dir=CACHE) as temp:
                temp.write(asset)
                temp.flush()
                path.hardlink_to(temp.name)
    print(json.dumps(dict(ok=True, local_only=True, sample=args.sample, path=str(path.resolve()),
                          sha256=digest, dependency=dep), indent=2))


if __name__ == "__main__":
    main()
