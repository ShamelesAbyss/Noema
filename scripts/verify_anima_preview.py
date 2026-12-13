"""CI-only package verification; NOEMA has no Python runtime dependency."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import struct
import wave
from zipfile import ZipFile

platform = sys.argv[1]
assert platform in {"windows-x64", "linux-x64"}
win = platform == "windows-x64"
executable = "noema.exe" if win else "noema"
review = Path("review").resolve()
review.mkdir()
archive = review / f"NOEMA-Anima-{platform}.zip"
readme = subprocess.check_output(["git", "show", "HEAD:README.md"])
marker = b"## In Loving Memory of Ashlan Haley Rapponotti"
assert readme.count(marker) == 1
assert hashlib.sha256(readme[readme.index(marker):]).hexdigest() == "8b08fab48d624cf645e50f0b0608131b971b5297913e2a86d2bc3fb3aaf83869"
with ZipFile(archive, "w") as package:
    for path in [Path("target/release") / executable, Path("LICENSE"), Path("docs/ANIMA.md")]:
        package.write(path, path.name)
    package.writestr("README.md", readme)
staged = review / "extracted"
with ZipFile(archive) as package:
    assert package.testzip() is None
    assert package.read("README.md") == readme
    package.extractall(staged)
app = staged / executable
b = app.read_bytes()
if win:
    offset = int.from_bytes(b[60:64], "little")
    assert b[:2] == b"MZ" and b[offset:offset + 6] == b"PE\0\0\x64\x86"
    shutil.copyfile(app, review / "NOEMA-Anima-windows-x64.exe")
else:
    assert b[:5] == b"\x7fELF\x02" and b[18:20] == b"\x3e\0"
    app.chmod(0o755)
capture = review / "capture"
cmd = [str(app), "--capture-demo", str(capture)]
env = dict(os.environ)
if win:
    driver = Path(env["NOEMA_CI_OPENGL"])
    for name in ("opengl32.dll", "libgallium_wgl.dll", "libglapi.dll"):
        if name == "libglapi.dll" and not (driver / name).is_file():
            continue
        shutil.copyfile(driver / name, staged / name)
    env["GALLIUM_DRIVER"] = "llvmpipe"
    print("ANIMA_TEST_OPENGL=pin-verified Mesa llvmpipe, smoke-test directory only")
else:
    cmd = ["xvfb-run", "--auto-servernum", "--server-args=-screen 0 1600x1000x24", *cmd]
    env["LIBGL_ALWAYS_SOFTWARE"] = "1"
subprocess.run(cmd, check=True, timeout=75, env=env)
for scene in ("sanctuary", "inspector", "gallery", "emergence", "lineage", "constellation"):
    shot = (capture / f"anima-{scene}.png").read_bytes()
    assert shot.startswith(b"\x89PNG\r\n\x1a\n") and len(shot) > 15_000, scene
with wave.open(str(capture / "anima-encounter-duets.wav"), "rb") as audio:
    assert (audio.getnchannels(), audio.getsampwidth(), audio.getframerate()) == (2, 2, 44_100)
    assert audio.getnframes() == 7 * 44_100
    samples = struct.unpack(f"<{2 * audio.getnframes()}h", audio.readframes(audio.getnframes()))
    peak = max(abs(sample) for sample in samples)
    assert 600 < peak < 24_000, peak
    assert sum(abs(l - r) > 200 for l, r in zip(samples[::2], samples[1::2])) > 4_410
    assert max(abs(n) for n in samples[:1500]) < 35
    assert max(abs(n) for n in samples[-1500:]) < 35
isolated = capture / "isolated-noema-data"
assert not (isolated / "wikipedia-trail.json").exists(), "synthetic capture was persisted"
exports = list((isolated / "exports").glob("*.noema.json"))
assert len(exports) == 1
assert json.loads(exports[0].read_bytes())["genome"]["generation"] == 1
archives = list((isolated / "sanctuary-archives").glob("sanctuary-*/START-HERE.txt"))
assert len(archives) == 1
assert (archives[0].parent / "collection.json").read_bytes() == (isolated / "collection.json").read_bytes()
checksums = "".join(
    f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.relative_to(review).as_posix()}\n"
    for f in sorted([*review.glob("NOEMA-Anima-*"), capture / "anima-encounter-duets.wav"])
)
(review / "preview-sha256.txt").write_text(checksums, encoding="ascii")
print(f"ANIMA_PACKAGE_NATIVE_CAPTURE_OK={platform}")
