"""Audit local original-game exports before staging them for delivery.

Checks the embedded archive, source text, editor-independent input allowlist,
and exact bytes from a fresh cook. Does not ingest UE files or legacy saves.
"""
import argparse
import base64
from hashlib import sha256
import json
from pathlib import Path
import re
from struct import pack, unpack_from
import subprocess
from tempfile import TemporaryDirectory
from zlib import crc32

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
GAMES = {"voyage": ("windward", "ember", "frost", "tidefall"),
         "skyloom": ("skyloom",), "tideclock": ("tideclock",),
         "starwhale": ("starwhale",)}
SOURCES = {
    "starwhale": {"asset": {"leviathan": "assets/starwhale.glb"},
                  "texture": {"galaxy": "assets/starwhale.glb#0"}},
    "skyloom": {"asset": {"loom": "assets/sunweaver.glb", "vase": "assets/spindle.obj"},
                "texture": {"jade": "assets/sunweaver.glb#0", "kiln": "assets/spindle.png"}},
    "tideclock": {"asset": {"clock": "assets/tideclock.glb"}, "texture": {"scales": "assets/tideclock.glb#0"}},
}
ASSETS = {
    "assets/starwhale.glb": "c1b8e02f81cb03bc492e07246632acc8e65fef4f2c60554d9a850623f0e47e5a",
    "assets/spindle.obj": "0a3c133dcd2911ee3dcba9cd7f6bf2ec22d2990f53f1f1e24b61d701b7a86372",
    "assets/spindle.png": "ff74e7282ae1b238ad2f9ef944cc0ea032fa5c775cd767a803f20e639620cca9",
    "assets/sunweaver.glb": "89e7a361b66f95474a1b7e898b9fbf91d60edd880708ff63a694074d3a029224",
    "assets/tideclock.glb": "e0a2ecbb31816d84989fc5295d952aa6f51efd548ff36f059eb843ccaddf4f77",
}
BASE_FILES = {"game.sfp", "play.html", "report.json", "events.jsonl", "inputs.jsonl", "preview.png", "LICENSE.txt"}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def regular(file):
    require(not file.is_symlink() and file.is_file() and file.stat().st_nlink == 1, f"not a regular standalone file: {file}")
    return file.read_bytes()


def code(data):
    return f"{crc32(data):08x}"


def u32(data, pos):
    require(pos + 4 <= len(data), "short integer")
    return unpack_from("<I", data, pos)[0]


def chapters(data):
    require(24 <= len(data) <= 160 * 1024 ** 2, "invalid book length")
    require(crc32(data[:-4]) == u32(data, len(data) - 4), "book checksum")
    if data.startswith(b"SFC3\x01\0\0\0"):
        count, pos = u32(data, 8), 12
        require(1 <= count <= 24, "invalid chapter count")
        blocks = []
        for _ in range(count):
            n = u32(data, pos)
            pos += 4
            require(pos + n <= len(data) - 4, "short chapter")
            blocks.append(data[pos:pos+n])
            pos += n
        require(pos == len(data) - 4, "trailing data")
    else:
        blocks = [data]
    for b in blocks:
        require(24 <= len(b) <= 96 * 1024 ** 2 and b[:4] == b"SFR3" and 1 <= u32(b, 4) <= 3, "invalid SFR3")
        require(crc32(b[:-4]) == u32(b, len(b) - 4), "chapter checksum")
        require(0 < u32(b, 8) <= min(262144, len(b) - 16), "invalid specification length")
    return blocks


def check_source(name, text):
    allowed = SOURCES.get(name, {})
    refs = {"asset": {}, "texture": {}}
    for row in text.decode("utf8").splitlines():
        parts = row.split()
        if parts and parts[0] in refs:
            require(len(parts) == 3, "unexpected source declaration")
            kind, key, path = parts
            require(key not in refs[kind] and allowed.get(kind, {}).get(key) == path, f"unapproved source: {path}")
            asset = path.partition("#")[0]
            require(asset in ASSETS and not (EXAMPLES / "assets").is_symlink(), "unapproved asset path")
            require(sha256(regular(EXAMPLES / asset)).hexdigest() == ASSETS[asset], f"asset changed: {asset}")
            refs[kind][key] = path
    for k, entries in refs.items():
        require(entries == allowed.get(k, {}), "missing approved asset")
    return refs


def inspect(tool, folder, game, runtime=None):
    names = GAMES[game]
    require(folder.is_dir() and not folder.is_symlink(), "expected an ordinary output directory")
    report = json.loads(regular(folder / "report.json"))
    expect = BASE_FILES | {f"chapter-{i:02d}.png" for i in range(2, len(names) + 1)}
    if report["native"] is not None:
        require(report["native"] == "Voyager", "unexpected native player")
        expect |= {"Voyager", "THIRD-PARTY.txt"}
    entries = list(folder.iterdir())
    require({f.name for f in entries} == expect, f"unexpected or missing files in {folder}")
    for entry in entries:
        require(not entry.is_symlink() and entry.is_file() and entry.stat().st_nlink == 1 and entry.stat().st_size,
                f"link, empty file or directory: {entry}")
    require(report["ok"] and report["verified_win"] and not report["ue_packaged"], "report flags")
    raw = (folder / "game.sfp").read_bytes()
    content = (folder / "play.html").read_bytes()
    pattern = rb',GAME="([A-Za-z0-9+/=]+)",MODULE="([A-Za-z0-9+/=]+)"'
    matches = re.findall(pattern, content)
    require(len(matches) == 1 and base64.b64decode(matches[0][0], validate=True) == raw, "web archive differs")
    wasm = base64.b64decode(matches[0][1], validate=True)
    require(wasm.startswith(b"\0asm\x01\0\0\0"), "bad runtime")
    if runtime:
        require(wasm == runtime.read_bytes(), "web runtime differs from the selected build")
    blocks = chapters(raw)
    identity = code(b"".join(pack("<I", len(b)) + b[-4:] for b in blocks))
    require(len(blocks) == len(report["chapters"]) == len(names), "wrong chapter count")
    require(len(raw) == report["archive_bytes"] and code(raw[:-4]) == report["content_crc32"]
            and identity == report["content_id"], "reported archive identity")
    inputs = []
    for b, name, c in zip(blocks, names, report["chapters"]):
        text = b[12:12 + u32(b, 8)]
        require(text == regular(EXAMPLES / (name + ".game")), f"embedded spec differs: {name}")
        refs = check_source(name, text)
        for key, kind in [("imported_meshes", "asset"), ("imported_textures", "texture")]:
            sources = c[key]
            require(len(sources) == len(refs[kind]) and {a["id"] for a in sources} == refs[kind].keys()
                    and all(a["source"] == "file" for a in sources), "missing or reused asset")
            inputs.extend(refs[kind].values())
    # A matching text alone cannot prove the provenance of baked geometry.
    spec = EXAMPLES / (game + (".spec" if len(names) > 1 else ".game"))
    if len(names) > 1:
        require(regular(spec).decode().splitlines() == ["journey 1", *["chapter " + n + ".game" for n in names]],
                "unexpected journey references")
    with TemporaryDirectory(prefix="SpecForge original ") as temp:
        dest = Path(temp) / "original.sfp"
        subprocess.run([tool, "cook", spec, dest, "--strict"], check=True, stdout=subprocess.PIPE, timeout=180)
        require(dest.read_bytes() == raw, "fresh cook differs from released archive")
    return dict(name=game, chapters=len(blocks), native=report["native"], files=len(entries), content_id=identity,
                sha256=sha256(raw).hexdigest(), web_archive_equal=True, fresh_cook_equal=True, inputs=inputs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    for name in GAMES:
        parser.add_argument("--" + name, type=Path)
    parser.add_argument("--wasm", type=Path, help="also check the exact embedded runtime")
    args = parser.parse_args()
    results = [inspect(args.compiler.resolve(), getattr(args, name), name, args.wasm)
               for name in GAMES if getattr(args, name)]
    require(results, "select at least one original game")
    rejected = []
    for fixture, prefix in ((EXAMPLES / "ue-source.game", "ue/"),
                            (Path(__file__).resolve().parent / "fixtures/ue-offroad.game", "project/"),
                            (Path(__file__).resolve().parent / "fixtures/ue-streams.game", "project/")):
        try:
            check_source(fixture.stem, regular(fixture))
        except ValueError as e:
            require(f"unapproved source: {prefix}" in str(e), "wrong rejection reason")
            rejected.append(fixture.name)
        else:
            raise ValueError("editor-only fixture escaped release policy")
    print(json.dumps(dict(ok=True, original_games=results, editor_fixture_rejected=True,
                          rejected_fixtures=rejected), indent=2))


if __name__ == "__main__":
    main()
