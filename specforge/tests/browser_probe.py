"""Probe the available local Chromium WebGL 2 path without opening a network port."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile
import os

PROBE = Path(__file__).resolve().parents[6] / "Build/Cloud/checks/browser/probe.html"


def main():
    shell = Path.home() / ".cache/ms-playwright/chromium_headless_shell-1255/chrome-headless-shell-linux64/chrome-headless-shell"
    if not shell.is_file():
        raise SystemExit("local Chromium Headless Shell is unavailable")
    with tempfile.TemporaryDirectory(prefix="specforge-browser-probe-") as home:
        p = subprocess.run([shell, "--no-sandbox", "--headless", "--disable-gpu",
                            "--use-angle=swiftshader", "--enable-unsafe-swiftshader",
                            "--no-first-run", "--no-default-browser-check", "--disable-background-networking",
                            "--disable-component-update", "--disable-sync", "--disable-dev-shm-usage",
                            "--disable-breakpad", "--disable-crash-reporter", "--user-data-dir="+home,
                            "--dump-dom", PROBE.resolve().as_uri()],
                           cwd=home, env=dict(os.environ, HOME=home),
                           text=True, capture_output=True, timeout=20)
    assert p.returncode == 0
    start, end = p.stdout.index("<pre>") + 5, p.stdout.index("</pre>")
    result = json.loads(p.stdout[start:end])
    assert result["webgl2"] and "SwiftShader" in result["device"]
    print(json.dumps(dict(ok=True, webgl2=True, version=result["version"],
                          device=result["device"], game_page_readback=False,
                          game_page_limit="Headless Shell renderer stalls on continuous software ReadPixels"),
                     ensure_ascii=False))


if __name__ == "__main__":
    main()
