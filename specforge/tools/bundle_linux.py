"""Stage the Linux tools and original SpecForge games for local licensed use.

    python3 tools/bundle_linux.py DIR_WITH_BINARIES DIR_WITH_GAMES NEW_DIRECTORY

The game directories must already contain fresh strict builds of the approved
examples. The download units use normalized dates, names, ownership and modes.
"""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
import release_assets as audit

TOOL = "SpecForge-Linux-x64"
PLAYER = "SpecForge-Games"
BINARIES = ("specforge", "Voyager", "voyager.wasm")
DOCS = ("README.md", "AI-PROMPT.txt", "schema2.json", "schema.json", "UE-LICENSE.txt")
NOTICES = ("THIRD-PARTY.txt", "dependencies.json")
UTF8 = "utf8"


def checksum(data):
    return hashlib.sha256(data).hexdigest()


def manifest(blob):
    return "".join(f"{checksum(blob[key])}  {key}\n" for key in sorted(blob)).encode()


def mode(name):
    return 0o755 if Path(name).name in {"Voyager", "specforge"} else 0o644


def tar(path, root, files):
    with path.open("xb") as f, gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=0, compresslevel=5) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as archive:
            for key in sorted(files):
                entry = tarfile.TarInfo(root + "/" + key)
                entry.size = len(files[key])
                entry.mode = mode(key)
                archive.addfile(entry, io.BytesIO(files[key]))


def zip_games(path, root, files):
    with zipfile.ZipFile(path, "x") as archive:
        for key in sorted(files):
            info = zipfile.ZipInfo(root + "/" + key)
            info.create_system = 3
            info.external_attr = (0o100000 | mode(key)) << 16
            archive.writestr(info, files[key], compress_type=zipfile.ZIP_DEFLATED, compresslevel=5)


def bundle(binary, games, dest):
    if dest.exists() or dest.is_symlink():
        raise FileExistsError(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    exe = binary / "specforge"
    wasm = binary / "voyager.wasm"
    for name in BINARIES:
        src = binary / name
        audit.require(src.is_file() and not src.is_symlink(), f"missing regular binary: {name}")
    version = subprocess.check_output([exe, "--version"], text=True).strip()
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    notices = {"RUST-COPYRIGHT.html": (sysroot / "share/doc/rust/COPYRIGHT-library.html").read_bytes()}
    notices.update({name: audit.regular(ROOT / "linux" / name) for name in NOTICES})
    tools = {name: (binary / name).read_bytes() for name in BINARIES}
    tools.update(notices)
    tools.update({name: audit.regular(ROOT / name) for name in DOCS})
    audit.require(json.loads(tools["schema2.json"]) == json.loads(subprocess.check_output([exe, "schema", "2"])),
                  "compiler and authoring schema differ")
    audit.require(tools["AI-PROMPT.txt"].strip() == subprocess.check_output([exe, "prompt"]).strip(),
                  "compiler and prompt differ")
    # Only the text of the optional editor test goes into the authoring kit.
    examples = ["voyage.spec", "ue-source.game", *audit.ASSETS]
    examples += [name + ".game" for chapters in audit.GAMES.values() for name in chapters]
    for name in examples:
        tools["examples/" + name] = audit.regular(audit.EXAMPLES / name)
    collection = {"PLAY.md": audit.regular(ROOT / "tools/PLAY.md"),
                  "RUST-COPYRIGHT.html": notices["RUST-COPYRIGHT.html"]}
    results = []
    for game in audit.GAMES:
        path = games / game
        result = audit.inspect(exe, path, game, wasm)
        audit.require(result["native"] == ("Voyager" if game == "tideclock" else None), f"{game} target")
        results.append(result)
        for file in path.iterdir():
            key = f"{game}/{file.name}"
            data = audit.regular(file)
            if file.name in ("Voyager", "THIRD-PARTY.txt"):
                audit.require(data == tools[file.name], f"wrong release binary or notice: {key}")
            if file.name == "LICENSE.txt":
                audit.require(data == tools["UE-LICENSE.txt"], f"wrong UE terms: {key}")
            collection[key] = data
    tools["SHA256SUMS"] = manifest(tools)
    collection["SHA256SUMS"] = manifest(collection)
    # Keep incomplete archives out of the public-facing destination, even
    # when compression or disk allocation fails.
    with tempfile.TemporaryDirectory(dir=dest.parent, prefix=".specforge-bundle-") as tmp:
        work = Path(tmp) / "ready"
        work.mkdir()
        tar(work / (TOOL + ".tar.gz"), TOOL, tools)
        zip_games(work / (PLAYER + ".zip"), PLAYER, collection)
        chunks = {f.name: f.read_bytes() for f in work.iterdir()}
        (work / "SHA256SUMS").write_bytes(manifest(chunks))
        if dest.exists() or dest.is_symlink():
            raise FileExistsError(dest)
        work.rename(dest)
    return dict(ok=True, version=version, original_games=results, files={TOOL: len(tools), PLAYER: len(collection)},
                archives={k: dict(bytes=len(v), sha256=checksum(v)) for k, v in chunks.items()})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "games", "dest"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(bundle(args.binary.resolve(), args.games.resolve(), args.dest.absolute()), indent=2))
