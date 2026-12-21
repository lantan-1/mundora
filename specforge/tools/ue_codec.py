#!/usr/bin/env python3
"""Check or restore the licensed UE Linux x64 offline importer dependency.

Run only inside an authorized UE checkout. Check-only by default. This tool
never replaces existing files and the library must not be staged for release.
"""
import argparse
import json
from pathlib import Path
import tempfile

from ue_fixture import UE, dependency, download, require, unpack, validate

NAME = "Engine/Source/Programs/Shared/EpicGames.Oodle/2.9.10/runtimes/linux-x64/native/liboo2core.so"
SHA256 = "ed7e98f70be1254a80644efd3ae442ff61f854a2fe9debb0b978b95289884e9c"


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install", action="store_true", help="create the missing file at its official path")
    source=parser.add_mutually_exclusive_group()
    source.add_argument("--source",type=Path,help="check a local copy of liboo2core.so")
    source.add_argument("--fetch",action="store_true",help="allow downloading the listed Epic dependency pack")
    args=parser.parse_args()
    dep=dependency(NAME)
    target=UE / NAME
    require(target.resolve().is_relative_to(UE.resolve()),"unexpected development path")
    require(not target.is_symlink(),"refusing a linked target")
    created=False
    if args.fetch and not target.exists():
        data=unpack(download(dep),dep)
    else:
        path=args.source or target
        if not path.is_file():
            parser.error("missing developer library, use --source FILE or --fetch and --install")
        require(path.stat().st_size==dep["size"],"wrong-sized developer library")
        data=path.read_bytes()
    validate(data,dep,SHA256)
    if args.install:
        if target.exists():
            require(target.is_file() and target.stat().st_size==len(data) and target.read_bytes()==data,
                    "an unrecognized developer file already exists")
        else:
            target.parent.mkdir(parents=True,exist_ok=True)
            with tempfile.NamedTemporaryFile(dir=target.parent) as f:
                f.write(data)
                f.flush()
                target.hardlink_to(f.name)
            created=True
    print(json.dumps(dict(ok=True, created=created, local_only=True, sha256=SHA256, dependency=dep),indent=2))


if __name__=="__main__":
    main()
