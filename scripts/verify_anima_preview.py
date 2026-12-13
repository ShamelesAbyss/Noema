"""CI-only package verification; NOEMA has no Python runtime dependency."""

import gzip
import hashlib
import io
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import struct
import tarfile
import time
import tomllib
import wave
from zipfile import ZIP_DEFLATED, ZipFile
from probe_fm_capture import evaluate as evaluate_fm

platform = sys.argv[1]
assert platform in {"windows-x64", "linux-x64"}
win = platform == "windows-x64"
executable = "noema.exe" if win else "noema"
lab_executable = "noema-lab.exe" if win else "noema-lab"
review = Path("review").resolve()
review.mkdir()
version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["version"]
extension_version = json.loads(Path("extension/manifest.json").read_bytes())["version"]
assert extension_version == version
stem = f"NOEMA-Anima-{version}-{platform}"
archive = review / (stem + (".zip" if win else ".tar.gz"))
readme = subprocess.check_output(["git", "show", "HEAD:README.md"])
marker = b"## In Loving Memory of Ashlan Haley Rapponotti"
assert readme.count(marker) == 1
dedication = hashlib.sha256(readme[readme.index(marker):]).hexdigest()
assert dedication == "8b08fab48d624cf645e50f0b0608131b971b5297913e2a86d2bc3fb3aaf83869"
payload = {
    "README.md": readme,
    executable: (Path("target/release") / executable).read_bytes(),
    lab_executable: (Path("target/release") / lab_executable).read_bytes(),
    "LICENSE": Path("LICENSE").read_bytes(),
    "docs/AETHERIUM.md": Path("docs/AETHERIUM.md").read_bytes(),
    "docs/ANIMA.md": Path("docs/ANIMA.md").read_bytes(),
    "docs/SYMPHONOGENESIS.md": Path("docs/SYMPHONOGENESIS.md").read_bytes(),
    "docs/OPEN-CIRCUITS-STUDY.md": Path("docs/OPEN-CIRCUITS-STUDY.md").read_bytes(),
    "CHANGELOG.md": Path("CHANGELOG.md").read_bytes(),
    "RELEASE-NOTES.md": (Path(".github/releases") / f"v{version}.md").read_bytes(),
}
for path in [
    "ROADMAP.md", "CONTRIBUTING.md", "docs/ARCHITECTURE.md", "extension/README.md",
    "assets/noema-metamorphosis.svg", "assets/screenshots/v0.5.0-emergence.png",
    "assets/screenshots/v0.5.0-inspector.png", "assets/screenshots/v0.5.0-gallery.png",
    "assets/screenshots/v0.4.0-web-habitat.png",
]:
    payload[path] = Path(path).read_bytes()
staged = review / "extracted"
if win:
    with ZipFile(archive, "w", compression=ZIP_DEFLATED) as package:
        for name, data in sorted(payload.items()):
            package.writestr(name, data)
    with ZipFile(archive) as package:
        assert package.testzip() is None
        assert all(package.read(name) == data for name, data in payload.items())
        package.extractall(staged)
else:
    with archive.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as compressed:
        with tarfile.open(fileobj=compressed, mode="w") as package:
            for name, data in sorted(payload.items()):
                info = tarfile.TarInfo(name)
                info.size = len(data)
                info.mode = 0o755 if name in {executable, lab_executable} else 0o644
                package.addfile(info, io.BytesIO(data))
    with tarfile.open(archive) as package:
        assert package.getmember(executable).mode == 0o755
        assert package.getmember(lab_executable).mode == 0o755
        assert all(package.extractfile(name).read() == data for name, data in payload.items())
        package.extractall(staged, filter="data")
    browser = review / f"NOEMA-Anima-{version}-chromium-extension.zip"
    with ZipFile(browser, "w", compression=ZIP_DEFLATED) as package:
        for path in sorted(Path("extension").rglob("*")):
            if path.is_file():
                package.write(path, path.relative_to("extension").as_posix())
        package.writestr("LICENSE", payload["LICENSE"])
        package.writestr("RELEASE-NOTES.md", payload["RELEASE-NOTES.md"])
    with ZipFile(browser) as package:
        assert package.testzip() is None
        manifest = json.loads(package.read("manifest.json"))
        assert manifest["manifest_version"] == 3 and manifest["version"] == version
        assert set(manifest["permissions"]) == {"activeTab", "scripting", "storage"}
        assert not manifest.get("host_permissions")
        assert all(not name.startswith("/") and ".." not in name.split("/") for name in package.namelist())
        browser_root = review / "browser-check"
        package.extractall(browser_root / "extension")
    fixture_dir = browser_root / "scripts"
    fixture_dir.mkdir(parents=True)
    fixture = fixture_dir / "test_habitat_visibility.html"
    shutil.copyfile(Path("scripts") / fixture.name, fixture)
    result = subprocess.run(
        ["google-chrome", "--headless", "--no-sandbox", "--disable-gpu", "--allow-file-access-from-files",
         "--window-size=1440,1000", "--dump-dom", fixture.as_uri()],
        timeout=35, check=True, capture_output=True, text=True,
    )
    assert '<output id="result">NOEMA_VISIBILITY_OK</output>' in result.stdout

app = staged / executable
b = app.read_bytes()
if win:
    offset = int.from_bytes(b[60:64], "little")
    assert b[:2] == b"MZ" and b[offset:offset + 6] == b"PE\0\0\x64\x86"
    shutil.copyfile(app, review / (stem + ".exe"))
else:
    assert b[:5] == b"\x7fELF\x02" and b[18:20] == b"\x3e\0"
    assert app.stat().st_mode & 0o111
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
if win:
    # Target only the window owned by the just-launched package. Miniquad must
    # deliver a signed Win32 detent to the actual release-build input path.
    import ctypes
    from ctypes import wintypes

    ui = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    ui.EnumWindows.argtypes = [callback_type, wintypes.LPARAM]
    ui.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    ui.IsWindowVisible.argtypes = [wintypes.HWND]
    ui.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    with subprocess.Popen(cmd, env=env) as proc:
        hwnds = []

        @callback_type
        def collect(hwnd, _):
            pid = wintypes.DWORD()
            ui.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            if pid.value == proc.pid and ui.IsWindowVisible(hwnd):
                hwnds.append(hwnd)
            return True

        try:
            deadline = time.monotonic() + 15
            while not hwnds and time.monotonic() < deadline and proc.poll() is None:
                ui.EnumWindows(collect, 0)
                if not hwnds:
                    time.sleep(0.05)
            assert hwnds, "Could not find the verified package's Win32 window"
            time.sleep(0.3)  # Let the packaged window render its first frame.
            # WM_MOUSEWHEEL, one downward detent encoded in the high word.
            assert ui.PostMessageW(hwnds[0], 0x020A, ((-120) & 0xffff) << 16, 0)
            assert proc.wait(timeout=75) == 0
        finally:
            if proc.poll() is None:
                proc.kill()
    move = json.loads((capture / "navigation-event.json").read_text(encoding="utf-8"))
    assert move["raw"] == -120
    assert 0 < move["after_y"] - move["before_y"] < 120, move
    assert -600 < move["after_y"] < move["bottom"], move
    print("ANIMA_NATIVE_WIN32_WHEEL_OK", move)
else:
    subprocess.run(cmd, check=True, timeout=75, env=env)
world = review / "aetherium"
world_cmd = [str(app), "--capture-aetherium", str(world)]
if not win:
    world_cmd = ["xvfb-run", "--auto-servernum", "--server-args=-screen 0 1600x1000x24", *world_cmd]
subprocess.run(world_cmd, check=True, timeout=80, env=env)
assay_path = world / "aetherium-render-assay.json"
assay_cmd = [str(app), "--benchmark-aetherium", str(assay_path)]
if not win:
    assay_cmd = ["xvfb-run", "--auto-servernum", "--server-args=-screen 0 1600x1000x24", *assay_cmd]
subprocess.run(assay_cmd, check=True, timeout=240, env=env)
assay = json.loads(assay_path.read_bytes())
assert assay["schema"] == "noema.aetherium.render-assay.v1"
assert all(600 <= axis <= 2400 for axis in assay["viewport"])
assert (assay["warmup_frames_per_repeat"], assay["samples_per_repeat"], assay["repetitions"]) == (12, 40, 2)
expected_cases = {(s, n, p) for s in ("forest", "river", "cathedral") for n in (3, 8) for p in ("low", "high")}
assert len(assay["cases"]) == len(expected_cases)
assert {(row["scene"], row["companions"], row["preset"]) for row in assay["cases"]} == expected_cases
for row in assay["cases"]:
    for metric in ("submit_ms", "wall_frame_ms"):
        measured = row[metric]
        assert measured["samples"] == 80 and math.isfinite(measured["p95"])
        assert 0 < measured["p50"] <= measured["p95"]
    assert row["submit_ms"]["p95"] <= row["wall_frame_ms"]["p95"]
print("AETHERIUM_NATIVE_RENDER_ASSAY_OK", assay["viewport"], len(expected_cases))
world_report = json.loads((world / "aetherium.json").read_bytes())
assert world_report["schema"] == "noema.aetherium.atlas-of-stays.v1"
rig = world_report["matched_rig"]
assert rig["columns"] == ["fields_on", "fields_off"]
assert rig["grove"][0] < rig["grove"][1] - 8
assert rig["open_ground"][0] == rig["open_ground"][1]
assert rig["river"][0] > rig["river"][1] + 14
assert world_report["forest_sites"] == "illustrative waystones only; no user cache loaded"
# Verify timing from actual stereo PCM, not just the renderer's report.
room = world_report["cathedral_strike"]
taps = room["taps"]
assert len(taps) == 3 and all(0 < tap["gain"] < .31 for tap in taps)
assert all(b["delay_ms"] - a["delay_ms"] >= 24 for a, b in zip(taps, taps[1:]))
room_audio = [world / "cathedral-dry.wav", world / "cathedral-wet.wav"]
room_frames = []
for record in room_audio:
    with wave.open(str(record), "rb") as audio:
        assert (audio.getnchannels(), audio.getsampwidth(), audio.getframerate(), audio.getnframes()) == (2, 2, 44100, 132300)
        room_frames.append(audio.readframes(audio.getnframes()))
dry_pcm, wet_pcm = room_frames
expected = room["dry_onset_frame"] + room["sample_rate"] * taps[0]["delay_ms"] // 1000
first = next(i for i in range(len(dry_pcm)//4) if dry_pcm[i*4:i*4+4] != wet_pcm[i*4:i*4+4])
assert expected <= first <= expected + 6, (expected, first)
assert max(abs(sample[0]) for sample in struct.iter_unpack("<h", wet_pcm)) < 16000
scenes = ("atlas-panorama", "mnemonic-forest", "harmonic-river", "genesis-grove", "obsidian-expanse", "resonance-cathedral", "glass-index", "understory", "vesper-echo")
assert [row["capture"] for row in world_report["captures"]] == list(scenes)
assert all(row["occupants"] == 3 for row in world_report["captures"])
assert len({tuple(row["camera"]) for row in world_report["captures"]}) == len(scenes)
atlas = world_report["atlas"]
assert atlas["capture"] == "atlas-of-stays"
assert atlas["fixture"] == "staged specimen positions; not autonomous travel"
assert [v["region"] for v in atlas["stays"]] == ["Mnemonic Forest", "Harmonic Rivers", "Genesis Groves", "Resonance Cathedral", "Mnemonic Forest"]
times = [(v["day"], v["second"]) for v in atlas["stays"]]
assert all(a < b for a, b in zip(times, times[1:]))
world_shots = [world / f"{scene}.png" for scene in (*scenes, atlas["capture"])]
for image in world_shots:
    shot = image.read_bytes()
    assert shot.startswith(bytes.fromhex("89504e470d0a1a0a")) and len(shot) > 30_000, image
assert len({hashlib.sha256(p.read_bytes()).digest() for p in world_shots}) == len(scenes) + 1
assert (capture / "build-version.txt").read_text(encoding="utf-8") == version
for scene in ("sanctuary", "inspector", "gallery", "emergence", "lineage", "constellation", "anatomy", "microfauna", "scope-whole", "scope-moth", "scope-beetle", "vesper-light", "tiny-brain"):
    shot = (capture / f"anima-{scene}.png").read_bytes()
    assert shot.startswith(b"\x89PNG\r\n\x1a\n") and len(shot) > 15_000, scene
scope_shots = [capture / f"anima-scope-{name}.png" for name in ("whole", "moth", "beetle")]
assert len({hashlib.sha256(p.read_bytes()).digest() for p in scope_shots}) == 3
motion = json.loads((capture / "anima-motion-audit.json").read_bytes())
assert motion["schema"] == "noema.motion-audit.v1" and motion["samples"] == 360
assert [s["name"] for s in motion["specimens"]] == ["Ant", "Centipede", "Spider", "Dragonfly"]
assert all(all(hits >= 3 for hits in s["footfalls"]) for s in motion["specimens"][:3])
assert all(hits == 0 for hits in motion["specimens"][-1]["footfalls"])
assert motion["specimens"][-1]["wing_span_range"] > 10
atlas = json.loads((capture / "anima-circuit-atlas.json").read_bytes())
assert atlas["schema"] == "noema.circuit-atlas.v1"
assert len(atlas["chambers"]) == 4 and len(atlas["network"]["contacts"]) > 15
assert any(route["bridge"] for route in atlas["network"]["routes"])
for route in atlas["network"]["routes"]:
    assert len(route["ports"]) == 2 and all(0 <= p < len(atlas["network"]["contacts"]) for p in route["ports"])
with wave.open(str(capture / "anima-contact-choir.wav"), "rb") as choir:
    assert (choir.getnchannels(), choir.getsampwidth(), choir.getframerate(), choir.getnframes()) == (2,2,44100,220500)
    pcm = struct.unpack("<441000h", choir.readframes(220500))
    assert 400 < max(map(abs,pcm)) < 24000
    assert sum(abs(l-r)>120 for l,r in zip(pcm[::2],pcm[1::2])) > 1500
nerve = json.loads((capture / "symphony-nervures.json").read_bytes())
assert nerve["schema"] == "noema.nervures.v1" and nerve["nerve_hz"] == 30
assert all(hits > 1 for hits in nerve["footfalls"][:2]) and nerve["footfalls"][2] == 0
assert all(1 < gain <= 1.12 for gain in nerve["peak_motor"][:2])
assert all(ticks > 0 for ticks in nerve["routed_ticks"][:2])
assert (capture / "symphony-nervures.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
with wave.open(str(capture / "symphony-nervures.wav"), "rb") as nerves:
    assert (nerves.getnchannels(), nerves.getsampwidth(), nerves.getframerate(), nerves.getnframes()) == (2,2,44100,220500)
    pcm = struct.unpack("<441000h", nerves.readframes(220500))
    assert 400 < max(map(abs,pcm)) < 24000
    assert sum(abs(l-r)>120 for l,r in zip(pcm[::2],pcm[1::2])) > 1500
lab = json.loads((capture / "symphony-signal-lab.json").read_bytes())
assert lab["schema"] == "noema.signal-lab.v1" and lab["trials_per_arm"] == 288
assert lab["signals_only"]["delayed_matches"] == lab["silent"]["delayed_matches"]
assert lab["delayed_signals_vs_silent"] == {"gains":0, "losses":0}
assert (capture / "symphony-live-scope.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
assert (capture / "symphony-wayfinder.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
ear = json.loads((capture / "symphony-aural-field.json").read_bytes())
assert ear["schema"] == "noema.ear-field.v1" and ear["probe_count"] == 32 and ear["distance"] == 165
assert ear["strong_gain"] > ear["weak_gain"] + 0.10 and ear["chamber_level"] > 0 and ear["heard"] == "greet"
assert (capture / "symphony-aural-field.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
motor = json.loads((capture / "symphony-motor-pulse.json").read_bytes())
assert motor["schema"] == "noema.motor-pulse.v1" and motor["frames"] == 360
assert [f["name"] for f in motor["forms"]] == ["Ant","Centipede","Dragonfly"]
for f in motor["forms"]:
    silent, quick, slow = f["arms"]
    assert quick["gain_max"] > 1 and slow["gain_min"] < 1
    assert all(a["max_bone_error"] < 0.015 for a in f["arms"])
    if f["name"] == "Dragonfly":
        assert all(a["footfalls"] == 0 for a in f["arms"])
    else:
        assert not quick["same_contact_frames_as_silent"] and not slow["same_contact_frames_as_silent"]
rhythm = json.loads((capture / "symphony-rhythm.json").read_bytes())
assert rhythm["schema"] == "noema.rhythm-weave.v1" and rhythm["pitch_cue"] == "invite"
assert rhythm["quick_start_matches"] == rhythm["late_start_matches"] == rhythm["control_inherited"] == rhythm["paired_genomes"] == 32
quick, late = rhythm["emitter_gaps_ms"]
assert quick[0] < quick[1] and late[0] > late[1] and sum(quick) == sum(late)
with wave.open(str(capture / "symphony-rhythm.wav"), "rb") as reading:
    assert (reading.getnchannels(), reading.getsampwidth(), reading.getframerate(), reading.getnframes()) == (2,2,44100,220500)
    pcm = struct.unpack("<441000h",reading.readframes(220500))
    assert 400 < max(map(abs,pcm)) < 20000
    assert sum(abs(l-r)>75 for l,r in zip(pcm[::2],pcm[1::2]))>1000
palimpsest = json.loads((capture / "symphony-palimpsest.json").read_bytes())
assert palimpsest["schema"] == "noema.experience.v1" and len(palimpsest["events"]) == 2
assert [e["type"] for e in palimpsest["events"]] == ["heard", "evidence"] and palimpsest["events"][1]["passed"]
with wave.open(str(capture / "symphony-palimpsest.wav"), "rb") as replay:
    assert (replay.getnchannels(), replay.getsampwidth(), replay.getframerate(), replay.getnframes()) == (2,2,44100,220500)
    assert 400 < max(map(abs, struct.unpack("<441000h", replay.readframes(220500)))) < 20000
group = json.loads((capture / "symphony-group-lab.json").read_bytes())
assert group["schema"] == "noema.spatial-stations.v1"
assert [d["listeners"] for d in group["densities"]] == [4, 10]
for d in group["densities"]:
    assert d["paired_epochs"] == 48
    assert d["signals_with_evidence"]["inspected_invites"] > 0
    for arm in ("silent", "signals_only", "signals_with_memory", "signals_with_evidence"):
        assert 0 <= d[arm]["arrivals"] <= d["listener_epochs_per_arm"]
        assert 0 <= d[arm]["false_rendezvous"] <= d["listener_epochs_per_arm"]
with wave.open(str(capture / "anima-tone-exchange.wav"), "rb") as tones:
    assert (tones.getnchannels(), tones.getsampwidth(), tones.getframerate(), tones.getnframes()) == (2,2,44100,220500)
    pcm = struct.unpack("<441000h", tones.readframes(220500))
    assert 400 < max(map(abs,pcm)) < 20000
    assert sum(abs(l-r)>120 for l,r in zip(pcm[::2],pcm[1::2])) > 1800
    first = pcm[44100:49000]
    assert sum(abs(p) for p in first[::2]) > sum(abs(p) for p in first[1::2])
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
exported = json.loads(exports[0].read_bytes())
assert exported["genome"]["generation"] == 1 and "individual_id" not in exported
collection = json.loads((isolated / "collection.json").read_bytes())
individual_ids = [bytes(a["individual_id"]) for a in collection["active_sanctuary"]]
assert len(individual_ids) >= 2 and len(set(individual_ids)) == len(individual_ids)
assert all(len(i) == 16 and any(i) for i in individual_ids)
archives = list((isolated / "sanctuary-archives").glob("sanctuary-*/START-HERE.txt"))
assert len(archives) == 1
assert (archives[0].parent / "collection.json").read_bytes() == (isolated / "collection.json").read_bytes()
prism = capture / "open-circuits"
portraits = sorted(prism.glob("*.png"))
genomes = sorted(prism.glob("*.noema.json"))
assert len(portraits) == len(genomes) == 10
assert len({hashlib.sha256(p.read_bytes()).digest() for p in portraits}) == 10
assert all(p.read_bytes().startswith(b"\x89PNG\r\n\x1a\n") and p.stat().st_size > 25_000 for p in portraits)
decoded = [json.loads(p.read_bytes()) for p in genomes]
assert all(d["schema"] == "noema.specimen.v2" for d in decoded)
assert len({d["seed_hex"] for d in decoded}) == 10
assert len({d["genome"]["glyph_tag"] for d in decoded}) == 8
brush = prism / "Open-Circuits-Brush.wav"
with wave.open(str(brush), "rb") as sample:
    assert (sample.getnchannels(), sample.getsampwidth(), sample.getframerate(), sample.getnframes()) == (2, 2, 44_100, 5*44_100)
    pcm = struct.unpack(f"<{2 * sample.getnframes()}h", sample.readframes(sample.getnframes()))
    assert 850 < max(map(abs, pcm)) < 24_000
    assert sum(abs(l-r) > 170 for l,r in zip(pcm[::2],pcm[1::2])) > 2000
lab_runs = []
for workers in (1,4):
    cfg = review / f"lab-{workers}.json"
    cfg.write_text(json.dumps({"initial_seed":1907,"scenarios":5,"repeats":1,"epochs":4,"workers":workers}))
    lab_runs.append(subprocess.check_output([str(staged / lab_executable),str(cfg)], timeout=35))
assert lab_runs[0] == lab_runs[1], "multiverse report changed under parallel scheduling"
study = json.loads(lab_runs[0])
assert len(study["scenarios"]) == 5
(capture / "symphony-multiverse.json").write_bytes(lab_runs[0])
archive_runs = []
lab_bin = str(staged / lab_executable)
for workers in (1,4):
    destination = review / f"study-{workers}.noema-study"
    cmd = [lab_bin,str(review / f"lab-{workers}.json"),"--archive",str(destination)]
    assert subprocess.check_output(cmd, timeout=35) == lab_runs[0]
    raw = destination.read_bytes()
    assert raw[:8] == b"NOEMAS\x01\x00" and hashlib.sha256(raw[:-32]).digest() == raw[-32:]
    assert subprocess.check_output([lab_bin,"--inspect-study",str(destination)], timeout=15) == lab_runs[0]
    design = subprocess.check_output([lab_bin,"--inspect-design",str(destination)], timeout=15)
    assert json.loads(design) == study["design"]
    refused = subprocess.run(cmd, timeout=35, capture_output=True)
    assert refused.returncode != 0 and destination.read_bytes() == raw
    archive_runs.append(raw)
assert archive_runs[0] == archive_runs[1]
damaged_path = review / "damaged-study.noema-study"
damaged_path.write_bytes(archive_runs[0][:-1] + bytes([archive_runs[0][-1] ^ 1]))
assert subprocess.run([lab_bin,"--inspect-study",str(damaged_path)], timeout=15, capture_output=True).returncode != 0
(capture / "symphony-studies.noema-study").write_bytes(archive_runs[0])
# Exercise isolated measured onsets through the shipped, display-free CLI.
rate = 16000
prefix_path = review / "isolated-interval.pcm"
samples = [0] * 8500
onsets = [76, 160, 296]
for start, freq in zip(onsets, (240.0, 240.0 * 2.0 ** (7 / 12), 480.0)):
    for j in range(960):
        envelope = min(j / 80, (960-j) / 140, 1.0)
        samples[start * 16 + j] = round(11500 * envelope * math.sin(2.0 * math.pi * freq * j / rate))
prefix_path.write_bytes(struct.pack("<8500h", *samples))
listen = [str(staged / lab_executable), "--listen", str(rate), str(prefix_path)]
decoded = json.loads(subprocess.check_output(listen, timeout=15))
assert decoded["cue"] == "invite" and decoded["cadence"] == "quick-start"
assert all(abs(found-intended) <= 3 for found,intended in zip(decoded["onset_ms"], onsets))
prefix_path.write_bytes(bytes(17000))
assert json.loads(subprocess.check_output(listen, timeout=15))["cue"] is None
(capture / "symphony-onset-study.json").write_text(json.dumps(decoded, indent=2), encoding="utf-8")
body_bench_bytes = subprocess.check_output([str(staged / lab_executable), "--bench-body"], timeout=40)
body_bench = json.loads(body_bench_bytes)
assert [r["creatures"] for r in body_bench["results"]] == [1,8,32]
for row in body_bench["results"]:
    assert [k["kernel"] for k in row["kernels"]] == ["solved_anatomy","chamber_nerve_and_motor","coupled_body"]
    for k in row["kernels"]:
        assert 0 < k["median_trial_ns"] <= k["p95_trial_ns"]
        assert k["witness"]["unchanged_scratch_capacity"]
    assert row["kernels"][2]["witness"]["injected_contact_impulses"] > 0
(capture / "symphony-body-benchmark.json").write_bytes(body_bench_bytes)
silence = json.loads((capture / "symphony-local-turns.json").read_bytes())
assert silence["schema"] == "noema.turn-floor.v1" and silence["snapshot_count"] == 3
t0, t1, t2 = silence["snapshots"]
assert t0["playing_zones"] == 3 and sum(t0["served"]) == 6 and t0["served"] == t1["served"]
assert all(t2["served"]) and t2["playing_zones"] == 1
assert [len(t["zones"]) for t in [t0, t1, t2]] == [3, 3, 1]
assert all(1010 < z["remaining_ms"] <= 1021 for z in t0["zones"] + t2["zones"])
for z0, z1 in zip(t0["zones"], t1["zones"]):
    assert (z0["x"], z0["y"]) == (z1["x"], z1["y"])
    assert 500 < z1["remaining_ms"] < 540
assert len({z["x"] for z in t0["zones"]}) == 3
scope_png = (capture / "symphony-sound-scope.png").read_bytes()
assert scope_png.startswith(b"\x89PNG\r\n\x1a\n") and len(scope_png) > 12000
assert min(struct.unpack(">II", scope_png[16:24])) >= 540
with wave.open(str(capture / "symphony-local-turns.wav"), "rb") as mix:
    assert (mix.getnchannels(), mix.getsampwidth(), mix.getframerate(), mix.getnframes()) == (2,2,44100,220500)
    pcm = struct.unpack("<441000h", mix.readframes(220500))
    assert 400 < max(map(abs,pcm)) < 24000 and sum(abs(l-r)>80 for l,r in zip(pcm[::2],pcm[1::2])) > 1000
accord = json.loads((capture / "symphony-accord.json").read_bytes())
assert accord["schema"] == "noema.accord.v1"
assert (accord["one_way_links"], accord["mutual_links"], accord["guided_links"]) == (0, 1, 0)
da, db, dc = accord["velocity_delta"]
assert 0.1 < da < 1.2 and abs(da - db) < 1e-5 and dc == 0
accord_png = (capture / "symphony-accord.png").read_bytes()
assert accord_png.startswith(bytes.fromhex("89504e470d0a1a0a")) and len(accord_png) > 12000
refrain = json.loads((capture / "symphony-refrain.json").read_bytes())
assert refrain["schema"] == "noema.refrain.v1"
assert [refrain[k] for k in ("one_way_links","before_restart_links","after_restart_links","after_expiry_links")] == [0,1,1,0]
assert refrain["fresh_routing_handles"] and not refrain["transient_hearing_restored"]
assert refrain["same_dna_control_velocity"] == 0 and 0.22 < refrain["restored_strength"] <= 0.48
cantus = json.loads((capture / "symphony-cantus.json").read_bytes())
assert cantus["schema"] == "noema.cantus.v1" and cantus["seeds"] == 32
assert cantus["parent_genetic"] == ["quick-start", "late-start"]
assert cantus["parent_learned"] == ["late-start", "quick-start"]
assert sum(cantus["linked_counts"]) == sum(cantus["ordinary_counts"]) == 32
assert cantus["linked_counts"][0] > 0 and cantus["linked_counts"][2] > 0
assert cantus["linked_counts"][1] == 0 and cantus["ordinary_counts"][1] > 0
assert cantus["changed_cadence"] > 0
assert all(cantus[key] for key in (
    "parents_unchanged", "new_identity_and_empty_experience",
    "bundle_round_trip", "unrelated_rejected",
))
# Exercise the existing browser bundle parser on the actual linked child.
subprocess.run(["node", "-e", """
const fs = require('node:fs');
const assert = require('node:assert/strict');
const G = require('./extension/src/genome.js');
const raw = JSON.parse(fs.readFileSync(process.argv[1], 'utf8')).portable_dna;
const specimen = G.parseBundleJson(raw);
const again = G.parseBundleJson(G.stringifyBundle(G.createSpecimenBundle(specimen.genome, specimen.profile)));
assert.deepEqual(again.genome, specimen.genome);
const original = JSON.parse(raw).genome.morph;
assert.equal(again.genome.morph.segments[0].flex, original.segments[0].flex);
assert.equal(again.genome.morph.appendages[0].speed, original.appendages[0].speed);
""", str(capture / "symphony-cantus.json")], check=True)
counterpoint = json.loads((capture / "symphony-counterpoint.json").read_bytes())
assert counterpoint["schema"] == "noema.counterpoint.v1"
assert counterpoint["shared"] == counterpoint["reversed"] == [0, 1]
assert counterpoint["unshared"] == counterpoint["distant"] == [0, 0]
assert all(counterpoint[key] for key in (
    "late_yields", "expired_released", "page_change_released",
    "unavailable_released", "cancelled_released",
))
survey = json.loads((capture / "symphony-marginalia.json").read_bytes())
assert survey["schema"] == "noema.marginalia.v1"
assert [survey[k] for k in ("neutral", "after_first", "no_learning", "after_reversal", "new_page")] == ["west", "east", "west", "west", "west"]
assert survey["observed"] == [8, 8]
assert survey["not_reached_observations"] == survey["new_page_observations"] == [0, 0]
witness = json.loads((capture / "symphony-witness.json").read_bytes())
assert witness["schema"] == "noema.witness.v1"
assert witness["before"] == witness["reopened"]
bad_invite, good_settle = witness["reopened"]
assert bad_invite[0] < 0.2 < 0.8 < good_settle[0]
assert bad_invite[1] == good_settle[1] == 4
assert all(witness[key] == [[0.5, 0], [0.5, 0]] for key in ("same_dna_stranger", "portable_copy", "expired"))
assert witness["no_heard_cue_on_reopen"] and witness["fresh_routing_handle"] and not witness["social_familiarity_written"]
reliable_invite, reliable_settle, unknown_invite = witness["cue_influence"]
assert reliable_invite < 0.06 and reliable_settle > 0.99 and abs(unknown_invite - 0.5) < 1e-5
room = json.loads((capture / "symphony-breathing-room.json").read_bytes())
assert room["schema"] == "noema.breathing-room.v1"
stages = room["stages"]
assert [s["offset"] for s in stages] == [150, 60, 0, 150]
assert [s["link_count"] for s in stages] == [1, 1, 0, 1]
assert all(s["untouched_bystander_velocity"] for s in stages)
clear, narrow, blocked, reopened = stages
assert clear["clearance"] == reopened["clearance"] == 1
assert abs(narrow["clearance"] - 0.5) < 1e-5 and blocked["clearance"] is None
assert clear["pull"] > 0.2 and abs(narrow["pull"] / clear["pull"] - 0.5) < 1e-5
assert blocked["pull"] == 0 and abs(reopened["pull"] - clear["pull"]) < 1e-5
harbor = json.loads((capture / "symphony-harbor.json").read_bytes())
assert harbor["schema"] == "noema.harbor.v1"
assert harbor["tie_stable_after_restart_and_order_reversal"] and harbor["new_voice_handles"]
assert 0.2 < harbor["resting_pull"] < 0.6
assert abs(harbor["resting_pull"] - harbor["reopened_pull"]) < 1e-5
assert harbor["already_closing_links"] == harbor["lateral_impulse"] == 0
assert harbor["projected_closing_speed_before"] < harbor["new_projected_closing_speed"] <= harbor["closing_budget"] < harbor["old_projected_closing_speed"]
voices = json.loads((capture / "symphony-voiceprint.json").read_bytes())
assert voices["schema"] == "noema.voiceprint.v1"
assert voices["correct"] >= 12 and voices["wrong"] == 0
assert voices["attempts"] == voices["correct"] + voices["wrong"] + voices["abstained"] == 18
assert voices["unknown_rejected"] >= 15 and voices["unknown_attempts"] == 18
assert voices["twins_rejected"] == voices["overlap_rejected"] == voices["silence_rejected"] == 3
assert voices["unlisted_acoustic_twin_matched_existing"]
pressure = json.loads((capture / "symphony-countervoice.json").read_bytes())
assert pressure["schema"] == "noema.countervoice.v1" and pressure["transient_events"] > 500
assert pressure["protected_voice_limit"] == 18 and pressure["pool_size"] == 48
assert pressure["start_frames"] == [mark * 44100 // 1000 for mark in (0,140,368,593,771,961)]
assert 0.001 < pressure["peak_abs"] < 0.99
native_fm = evaluate_fm(staged / lab_executable, capture)
assert len(native_fm["calls"]) == len(native_fm["replies"]) == 3
for item in native_fm["calls"] + native_fm["replies"]:
    assert item["measured"]["cue"] == item["expected"]
    assert item["shifted_middle_45ms"] is None
(capture / "symphony-fm-assay.json").write_text(json.dumps(native_fm, indent=2), encoding="utf-8")
files = sorted([*review.glob("NOEMA-Anima-*"), *world_shots, *room_audio, world / "aetherium.json", assay_path, *capture.glob("*.png"),
                capture / "anima-encounter-duets.wav", capture / "anima-contact-choir.wav", capture / "anima-tone-exchange.wav",
                capture / "anima-circuit-atlas.json", capture / "anima-motion-audit.json",
                capture / "symphony-nervures.wav", capture / "symphony-nervures.json", capture / "symphony-signal-lab.json",
                capture / "symphony-group-lab.json", capture / "symphony-palimpsest.json",
                capture / "symphony-palimpsest.wav", capture / "symphony-rhythm.json", capture / "symphony-rhythm.wav",
                capture / "symphony-multiverse.json", capture / "symphony-onset-study.json",
                capture / "symphony-motor-pulse.json", capture / "symphony-studies.noema-study",
                capture / "symphony-aural-field.json", capture / "symphony-body-benchmark.json",
                capture / "symphony-fm-assay.json", capture / "symphony-countervoice.json", capture / "symphony-local-turns.json",
                capture / "symphony-local-turns.wav", capture / "symphony-accord.json", capture / "symphony-refrain.json", capture / "symphony-voiceprint.json", capture / "symphony-harbor.json", capture / "symphony-breathing-room.json", capture / "symphony-witness.json", capture / "symphony-marginalia.json", capture / "symphony-counterpoint.json", capture / "symphony-cantus.json", *portraits, *genomes, brush])
asset_rows = [
    {"path": path.relative_to(review).as_posix(), "bytes": path.stat().st_size,
     "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
    for path in files
]
checksums = "".join(f"{row['sha256']}  {row['path']}\n" for row in asset_rows)
(review / "preview-sha256.txt").write_text(checksums, encoding="ascii")
(rev_manifest := review / f"review-manifest-{platform}.json").write_text(
    json.dumps({
        "version": version,
        "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        "platform": platform,
        "channel": "review (not published)",
        "native_executable_smoke": "software OpenGL, no audio-device or physical-device validation",
        "dedication_sha256": dedication,
        "assets": asset_rows,
    }, indent=2) + "\n", encoding="utf-8"
)
assert json.loads(rev_manifest.read_text(encoding="utf-8"))["assets"] == asset_rows
print(f"ANIMA_PACKAGE_NATIVE_CAPTURE_OK={platform}, version={version}")
