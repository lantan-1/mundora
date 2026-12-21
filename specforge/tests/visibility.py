"""No GPU needed. Cross-check agent queries, diagnostics and recorded center-ray scans."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from build_occlusion import invoke

BASE = """spec 2
title 两个机位
stage 0 6C889A
spawn 0 -7 0
part target box FFFFFF 0 2 0 2 2 2 0 none
shot reveal 1 linear 0 -8 1 0 2 1 60
shot side 0.5 linear 8 2 1 0 2 1 60
timer begin 0.1
timer later 1.5
timer finish 2.5
on begin shot reveal
on later shot side
on finish win
route begin later finish
"""
WALLS = """part far box FFAACC 0 -1 0 2 1 2 0 none
part near box CCAAFF 0 -5 0 2 1 2 0 none
"""
BLOCKED = BASE.replace("part target", WALLS + "part target")
EMPTY = BASE.replace("on begin shot reveal\n", "").replace("on later shot side\n", "")


def main():
    tool = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="specforge-visibility-") as temp:
        root = Path(temp)
        for name, src in [("clear", BASE), ("blocked", BLOCKED), ("empty", EMPTY)]:
            (root / (name + ".game")).write_text(src, encoding="utf8")
        book = root / "test.spec"
        book.write_text("journey 1\nchapter clear.game\nchapter blocked.game\nchapter empty.game\n", encoding="utf8")
        archive = root / "test.sfp"
        code, cooked = invoke(tool, "cook", book, archive, "--strict")
        assert code == 0 and len(cooked["chapters"]) == 3, cooked

        def scan(ch, *args, error=None):
            code, row = invoke(tool, "occlusion", archive, str(ch), "target", *map(str, args))
            if error:
                assert code == 2 and row["code"] == error, row
            else:
                assert code == 0 and row["ok"] and row["chapter"] == ch, row
            return row

        clear = scan(1, 0, 150, 1)
        assert clear["checked"] and clear["samples"] == 90 and clear["blocked_samples"] == 0, clear
        assert clear["static_triangles"] == 24 and clear["offscreen_samples"] == 0
        blocked = scan(2, 0, 9999, 1)
        assert blocked["to"] == 150 and blocked["blocked_samples"] == 60 and blocked["skipped_non_shot"] == 61
        assert blocked["samples"] == 90 and blocked["static_triangles"] == 48
        interval, = blocked["blocked_ranges"]
        assert (interval["from"], interval["to"], interval["samples"]) == (6, 65, 60)
        assert [v["tick"] for v in blocked["blocked"]] == list(range(6,66))
        for hit in [interval, *blocked["blocked"]]:
            assert hit["blocker_kind"] == "part" and hit["blocker"] == "near" and hit["blocker_line"] == 6
            assert hit["shot"] == "reveal" and hit["shot_start"] == 6
            assert hit["distance"] == 10 and hit["hit_distance"] == 2.5
        side = scan(2, 0, 150, 1, "--shot", "side", "--size", "960x540")
        assert side["samples"] == 30 and side["skipped_other_shot"] == 60 and side["blocked_samples"] == 0
        assert side["viewport"] == [960,540] and side["shot_filter"] == "side"
        short = scan(2, 10, 23, 4, "--shot", "reveal")
        assert [v["tick"] for v in short["blocked"]] == [10,14,18,22]
        assert short["blocked_ranges"][0]["to"] == 22
        assert not scan(2, 70, 75, 1)["checked"] and not scan(3,0,150,1)["checked"]
        scan(2, "--shot", "missing", error="E_REFERENCE")
        for invalid in [("x",), ("0","-1"), (0,10,"nan"), (0,10,0), (8,7,1), ("--shot",),
                        ("--shot","reveal","--shot","reveal"), ("--size","21x15"), (0,1,2,3)]:
            scan(1, *invalid, error="E_USAGE")

        def reject(src, error, *args):
            dest = root / "rejected"
            code, row = invoke(tool, "build", src, dest, "--strict", *args)
            assert code == 2 and row["code"] == error and not dest.exists(), row
            assert not any(x.name.endswith(".partial") for x in root.iterdir())
            return row

        error = reject(book, "E_OCCLUSION", "--occlusion", "target")
        assert error["line"] == 6 and error["target_line"] == 7 and error["chapter"] == 2
        assert all(error[k] == v for k, v in interval.items()), error
        empty = reject(book, "E_NO_SHOT", "--occlusion", "target", "--shot", "side")
        assert empty["chapter"] == 3 and empty["target"] == "target" and empty["shot"] == "side"
        reject(root / "empty.game", "E_NO_SHOT", "--occlusion", "target")
        for bad in [("--occlusion",), ("--occlusion","target","--occlusion","target"),
                    ("--shot","side"), ("--occlusion","--shot","side")]:
            reject(book, "E_USAGE", *bad)

        prompts = ["help", "replay 10", "visibility target", "chapter 2", "replay 10", "state",
                   dict(id="检查",cmd="visibility",target="target",width=960,height=540),
                   "visibility target 960 540", dict(id=8,cmd="visibility",target="missing"),
                   dict(id=9,cmd="visibility",target="target",width=0),
                   dict(id=10,cmd="visibility",target="target",dry_run=True),
                   dict(id=11,cmd="visibility"), "visibility target 320", "state", "replay 98",
                   "visibility target", "chapter 1", "replay 10", "visibility target", "quit"]
        commands = "\n".join(v if isinstance(v, str) else json.dumps(v) for v in prompts) + "\n"
        result = subprocess.run([tool, "agent", archive], input=commands, text=True, encoding="utf8",
                                capture_output=True, check=True, timeout=30)
        ready, *rows = map(json.loads, result.stdout.splitlines())
        assert ready["ready"] and ready["protocol"] == 2 and len(rows) == len(prompts)
        assert any(s.startswith("visibility ") for s in rows[0]["commands"])
        assert rows[2]["visibility"]["visible"] and rows[18]["visibility"] == rows[2]["visibility"]
        assert rows[6]["id"] == "检查" and rows[6]["visibility"] == rows[7]["visibility"]
        current = rows[6]["visibility"]
        assert current["shot"] == "reveal" and current["target_line"] == 7 and current["position"] == [0,2,1]
        assert current["in_frame"] and not current["visible"] and current["occluded"]
        assert current["screen_px"] == [480,270] and current["viewport"] == [960,540]
        assert all(blocked["blocked"][4][k] == v for k,v in current["hit"].items())
        for i in range(8,13):
            assert not rows[i]["ok"] and rows[i]["code"] == "E_ACTION"
            if i < 12:
                assert rows[i]["id"] == i
        assert rows[5] == rows[13] and rows[5]["tick"] == 10
        assert rows[15]["visibility"]["shot"] == "side" and rows[15]["visibility"]["visible"]
        assert rows[-1]["closed"]
        print(json.dumps(dict(ok=True, chapters=3, inspected_frames=90, blocked_frames=60,
                              nearest=interval, other_shot=30, invalid_cli=17, agent_requests=len(prompts),
                              read_only=True, cache_switches=2, no_publication=True), ensure_ascii=False))


if __name__ == "__main__":
    main()
