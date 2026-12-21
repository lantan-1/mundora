"""Interrupt an actual short recording, then compare against a clean replay.

Linux integration test. Requires a working offscreen renderer, FFmpeg and ffprobe.
No signals are sent outside the test's own new process group.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import wave


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("compiler", type=Path)
    p.add_argument("game", type=Path, help="original tideclock game.sfp")
    args = p.parse_args()
    compiler, game = args.compiler.resolve(), args.game.resolve()
    with tempfile.TemporaryDirectory(prefix="SpecForge record ") as directory:
        root = Path(directory)
        resumed, baseline = root / "after interruption", root / "baseline"
        cache = root / ".after interruption.sfrec"

        def command(dest, extra=()):
            return [compiler, "record", game, dest, "1", "--from", "431", "--to", "449",
                    "--hold", "9", "--fps", "15", "--size", "320x180", "--mp4", *extra]

        def run(dest, extra=(), error=None):
            r = subprocess.run(command(dest, extra), capture_output=True, timeout=180)
            assert r.returncode == (2 if error else 0), (r.returncode, r.stderr, r.stdout)
            info = json.loads(r.stderr if error else r.stdout)
            if error:
                assert not r.stdout and info["code"] == error, info
            else:
                assert info == json.loads((dest / "report.json").read_text())
            return info

        proc = subprocess.Popen(command(resumed, ["--resume"]), start_new_session=True,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        deadline = time.monotonic() + 120
        try:
            while not cache.exists() or cache.stat().st_size < 3 * (320*180*4 + 12):
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError(f"could not interrupt recording: {proc.poll()}")
                time.sleep(0.02)
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGKILL)
            out, err = proc.communicate(timeout=30)
        assert proc.returncode == -signal.SIGKILL and not resumed.exists(), (proc.returncode, out, err)
        initial = cache.read_bytes()
        head, data = initial.split(b"\n", 1)
        stride = 320 * 180 * 4 + 12
        complete = len(data) // stride
        assert head.startswith(b"SFREC1 ") and complete >= 3
        # One complete frame is damaged. The others remain individually recoverable.
        with cache.open("r+b") as f:
            f.seek(len(head) + 1 + stride + 12)
            byte = f.read(1)
            f.seek(-1, os.SEEK_CUR)
            f.write(bytes([byte[0] ^ 0x80]))
        checksum = digest(cache)
        run(resumed, ["--resume", "--clean"], "E_RECORD_CACHE")
        assert not resumed.exists() and digest(cache) == checksum
        info = run(resumed, ["--resume"])
        assert not cache.exists() and info["recovered_draws"] == complete - 1, info
        original = run(baseline)
        assert original["recovered_draws"] == 0 and not original["resume"] and info["resume"]
        for k in info.keys() - {"wall_seconds", "resume", "recovered_draws"}:
            assert original[k] == info[k], (k, original[k], info[k])
        same = {}
        for name in ["first.png", "last.png", "audio.wav", "frames.jsonl", "playthrough.mp4"]:
            same[name] = digest(resumed / name)
            assert same[name] == digest(baseline / name), name
        frames = [json.loads(line) for line in (resumed / "frames.jsonl").read_text().splitlines()]
        assert [f["tick"] for f in frames] == [431, 435, 439, 443, 447, 449, 449, 449]
        assert [f["frame"] for f in frames] == list(range(8))
        assert frames[1]["shot"] is None and frames[2]["shot"] == "tideRise"
        assert frames[-1]["digest"] == info["end_digest"]
        with wave.open(str(resumed / "audio.wav")) as f:
            assert (f.getnframes(), f.getframerate(), f.getsampwidth(), f.getnchannels()) == (12800, 24000, 2, 1)
        probe = subprocess.run(["ffprobe", "-v", "error", "-show_streams", "-of", "json",
                                resumed / "playthrough.mp4"], capture_output=True, check=True, timeout=30)
        v, a = json.loads(probe.stdout)["streams"]
        assert v["codec_name"] == "h264" and int(v["nb_frames"]) == len(frames) and a["codec_name"] == "aac"
        assert abs(float(v["duration"]) - float(a["duration"])) < 0.002
        run(resumed, ["--resume"], "E_EXISTS")
        assert not cache.exists() and digest(resumed / "playthrough.mp4") == same["playthrough.mp4"]
        print(json.dumps(dict(ok=True, checkpoint_records=complete, damaged_records=1,
                              recovered_draws=info["recovered_draws"], frames=len(frames),
                              samples=info["samples"], end_digest=info["end_digest"],
                              parameter_mismatch_refused=True, output_protected=True,
                              video_seconds=v["duration"], audio_seconds=a["duration"],
                              equal_sha256=same), indent=2))


if __name__ == "__main__":
    main()
