"""Qualify Aeterna using a built application, never a person's archive."""
import array
import hashlib
import json
import math
import os
from pathlib import Path
import struct
import subprocess
import sys
import wave


def validate(output):
    png = (output / "aeterna-garden.png").read_bytes()
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    w, h = struct.unpack(">II", png[16:24])
    assert w >= 800 and h >= 500 and len(png) > 25_000, (w, h, len(png))
    sound = {}
    for name in ("aeterna-moonlit-piano.wav", "aeterna-quiet-garden.wav"):
        path = output / name
        with wave.open(str(path), "rb") as wav:
            assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (
                2, 2, 44_100, 529_200
            )
            samples = array.array("h", wav.readframes(wav.getnframes()))
        if sys.byteorder != "little":
            samples.byteswap()
        peak = max(abs(x) for x in samples)
        assert 180 < peak < 28_000, (name, peak)
        assert len(samples) == 1_058_400
        assert any(a != b for a, b in zip(samples[::2], samples[1::2]))
        sound[name] = {"pcm_peak": peak, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
    assert len({e["sha256"] for e in sound.values()}) == 2
    return {
        "schema": "noema.aeterna.capture.v1",
        "viewport": [w, h],
        "png_sha256": hashlib.sha256(png).hexdigest(),
        "procedural_pcm": sound,
        "private_content": False,
    }


if __name__ == "__main__":
    executable = Path(sys.argv[1]).resolve(strict=True)
    output = Path(sys.argv[2]).resolve()
    command = []
    env = dict(os.environ)
    if os.name != "nt" and not env.get("DISPLAY"):
        command = ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24"]
        env["LIBGL_ALWAYS_SOFTWARE"] = "1"
    subprocess.run([*command, str(executable), "--capture-aeterna", str(output)], check=True, timeout=45, env=env)
    report = validate(output)
    first_launch = output.with_name(output.name + "-first-launch")
    subprocess.run([*command, str(executable), "--verify-first-launch", str(first_launch)], check=True, timeout=45, env=env)
    boot = json.loads((first_launch / "first-launch.json").read_bytes())
    assert boot["schema"] == "noema.first-launch.v1" and boot["scene"] == "aetherium"
    assert not boot["wikipedia_article"] and boot["frames"] == 30 and boot["population"] == 2
    assert boot["forms"] == ["Ant", "Moth"] and boot["regional_music_enabled"]
    assert boot["terrain_shader_loaded"] is True
    assert boot["background_autosave_dispatched"] is True
    assert json.loads((first_launch / "normal-close.json").read_bytes()) == {"normal_close": True}
    saves = first_launch / "isolated-noema-data"
    world = json.loads((saves / "aetherium-v1.json").read_bytes())
    previous = json.loads((saves / "aetherium-v1.previous.json").read_bytes())
    assert abs(world["clock"] - boot["closing_world_clock"]) < 0.00001
    assert abs(previous["clock"] - boot["previous_world_clock"]) < 0.00001
    assert world["clock"] > previous["clock"] > 0
    for name in ("collection.json", "collection.json.bak"):
        companions = json.loads((saves / name).read_bytes())["active_sanctuary"]
        assert len(companions) == len({item["seed_hex"] for item in companions}) == 2
    settings = json.loads((saves / "settings.json").read_bytes())
    assert settings["garden"]["region_music"] is True
    boot_image = (first_launch / "first-launch.png").read_bytes()
    assert boot_image[:8] == b"\x89PNG\r\n\x1a\n" and len(boot_image) > 25_000
    report["first_launch"] = {**boot, "sha256": hashlib.sha256(boot_image).hexdigest()}
    report["first_launch_close_check"] = {"native_close": True, "durable_readback": True}
    thresholds = output / "thresholds.png"
    subprocess.run([*command, str(executable), "--capture-thresholds", str(thresholds)], check=True, timeout=45, env=env)
    panel = thresholds.read_bytes()
    assert panel[:8] == b"\x89PNG\r\n\x1a\n" and len(panel) > 4_000
    report["thresholds_render"] = {"sha256": hashlib.sha256(panel).hexdigest()}
    replay = output.with_name(output.name + "-waymark-replay")
    subprocess.run([*command, str(executable), "--verify-waymarks", str(replay)], check=True, timeout=45, env=env)
    measures = (replay / "waymark-trials.json").read_bytes()
    study = json.loads(measures)
    assert study["schema"] == "noema.waymark-trials.v1" and study["steps_per_arm"] == 360
    assert {(case["form"], case["seed"]) for case in study["cases"]} == {
        (form, seed) for form in ("Ant", "Moth", "Centipede", "Spider") for seed in (7, 19, 41, 71)
    }
    assert len(study["cases"]) == 16
    returns = [0, 0]
    for case in study["cases"]:
        assert [arm["recall_enabled"] for arm in case["arms"]] == [False, True]
        for idx, arm in enumerate(case["arms"]):
            assert arm["persisted_identity"] and arm["saved_first_visit"] and arm["step_ms"] == 20
            assert math.isfinite(arm["nearest_distance"]) and arm["nearest_distance"] >= 0.
            if not idx:
                assert arm["first_choice_step"] is None
            for key in ("second_visit_step", "first_choice_step"):
                assert arm[key] is None or (type(arm[key]) is int and 1 <= arm[key] <= 360)
            returns[idx] += arm["second_visit_step"] is not None
    assert returns[1] >= 14 and returns[1] >= returns[0] + 8
    # Only anonymized metrics enter the package, not the test saves or identities.
    (output / "waymark-trials.json").write_bytes(measures)
    report["waymark_trials"] = {"sha256": hashlib.sha256(measures).hexdigest(),
                                 "return_without_recall": returns[0], "return_with_recall": returns[1]}
    aftertone_dir = output.with_name(output.name + "-aftertones-replay")
    subprocess.run([str(executable), "--verify-aftertones", str(aftertone_dir)],
                   check=True, timeout=45, env=env)
    routes = (aftertone_dir / "aftertone-routes.json").read_bytes()
    route_test = json.loads(routes)
    assert route_test["schema"] == "noema.aftertone-routes.v1"
    assert route_test["step_ms"] == 20 and route_test["steps_per_arm"] == 180
    assert {(case["form"], case["seed"]) for case in route_test["cases"]} == {
        (form, seed) for form in ("Ant", "Moth", "Centipede", "Spider") for seed in (7, 19, 41, 71)
    }
    assert len(route_test["cases"]) == 16
    paired = 0
    for case in route_test["cases"]:
        assert [arm["preferred"] for arm in case["arms"]] == [1, 2]
        for arm in case["arms"]:
            assert arm["restored_identity"] is True and arm["visit_counts_before"] == [1, 1]
            assert arm["choice"] in (None, 1, 2) and arm["arrival"] in (None, 1, 2)
            step = arm["arrival_step"]
            assert (arm["arrival"] is None and step is None) or (type(step) is int and 1 <= step <= 180)
        paired += all(a["choice"] == a["arrival"] == a["preferred"] for a in case["arms"])
    assert paired >= 14, "Reversed memories must lead to real paired returns"
    (output / "aftertone-routes.json").write_bytes(routes)
    comparisons = {"aftertone-routes.json": hashlib.sha256(routes).hexdigest()}
    wave_path = output / "aftertone-voices.wav"
    subprocess.run([str(executable), "--capture-aftertones", str(wave_path)],
                   check=True, timeout=45, env=env)
    with wave.open(str(wave_path), "rb") as wav:
        assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (2, 2, 44100, 308700)
        samples = array.array("h", wav.readframes(wav.getnframes()))
    if sys.byteorder != "little":
        samples.byteswap()
    assert not any(samples[:44_100])
    peaks, onsets = [], []
    for moment in (0.5, 2.5, 4.5):
        start = int(moment * 88200)
        note = samples[start : start + 39690]
        peak = max(map(abs, note))
        onset = next((i // 2 for i, value in enumerate(note) if abs(value) >= 8), None)
        assert 100 < peak < 16000 and onset is not None and onset < 441
        peaks.append(peak)
        onsets.append(onset)
    assert len(set(peaks)) == 3
    comparisons[wave_path.name] = hashlib.sha256(wave_path.read_bytes()).hexdigest()
    panel_path = output / "aftertone-panel.png"
    subprocess.run([*command, str(executable), "--capture-aftertones-panel", str(panel_path)],
                   check=True, timeout=45, env=env)
    pixels = panel_path.read_bytes()
    assert pixels[:8] == b"\x89PNG\r\n\x1a\n" and len(pixels) > 8_000
    assert list(struct.unpack(">II", pixels[16:24])) == report["viewport"]
    comparisons[panel_path.name] = hashlib.sha256(pixels).hexdigest()
    report["aftertones"] = {"sha256": comparisons, "paired_returns": paired,
                           "pcm_peak": peaks, "onset_frames": onsets}
    # Read back both dry PCM arms. Only the unmuted excerpt is shipped.
    chorus_dir = output.with_name(output.name + "-chorus-replay")
    subprocess.run([str(executable), "--verify-waystone-chorus", str(chorus_dir)],
                   check=True, timeout=45, env=env)
    record = (chorus_dir / "chorus-receipt.json").read_bytes()
    chorus = json.loads(record)
    assert chorus["schema"] == "noema.chorus-receipt.v2"
    paired_hearing = chorus["listening_window"]
    assert paired_hearing["head_distance"] == 175
    facing, turned = paired_hearing["arms"]
    assert facing["accepted"] is True and turned["accepted"] is False
    assert facing["offsets_ms"] == turned["offsets_ms"] == [0, 100, 200]
    for arm in (facing, turned):
        assert len(arm["onsets"]) == 3
        assert all(o["state"] == "sampled" and isinstance(o["antenna"], int) for o in arm["onsets"])
    good, weak = facing["onsets"], turned["onsets"]
    assert all(o["pitch_hz"] is not None and o["level"] >= 0.29 for o in good)
    assert good[0] == weak[0] and good[2] == weak[2]
    assert weak[1]["pitch_hz"] is None and 0 < weak[1]["level"] < 0.29
    played, muted = chorus["runs"]
    assert played["muted"] is False and muted["muted"] is True
    assert {k: v for k, v in played.items() if k != "muted"} == {
        k: v for k, v in muted.items() if k != "muted"
    }
    assert played["acceptances"] == 1 and played["unfamiliar_accepted"] is False
    assert played["favorable_return_count"] == 2
    start = played["call_at_frame"]
    assert 35000 <= start < 44000
    offsets = played["offsets_ms"]
    assert len(offsets) == 3 and offsets[0] == 0 and 48 <= offsets[1] < offsets[2] <= 368
    notes = played["notes_hz"]
    assert len(notes) == 3 and all(80. <= hz <= 900. for hz in notes)
    assert [round(12 * math.log2(hz / notes[0])) for hz in notes] == [0, 7, 12]

    def chorus_pcm(path):
        with wave.open(str(path), "rb") as wav:
            assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (2, 2, 44100, 88200)
            data = array.array("h", wav.readframes(wav.getnframes()))
        if sys.byteorder != "little":
            data.byteswap()
        return data

    chorus_audio = chorus_dir / "chorus-call.wav"
    data = chorus_pcm(chorus_audio)
    assert not any(data[:2 * start]) and not any(chorus_pcm(chorus_dir / "muted.wav"))
    peak = max(map(abs, data))
    assert 250 < peak < 16000

    # In each early note window, the scheduled fundamental must dominate the
    # other two candidate fundamentals. This examines actual PCM, not headers.
    ratios = []
    for i, offset in enumerate(offsets):
        at = start + offset * 44100 // 1000
        segment = data[2 * (at + 150):2 * (at + 1900):2]
        levels = []
        for hz in notes:
            real = sum(sample * math.cos(math.tau * hz * j / 44100) for j, sample in enumerate(segment))
            imag = sum(sample * math.sin(math.tau * hz * j / 44100) for j, sample in enumerate(segment))
            levels.append(math.hypot(real, imag))
        other = max(level for j, level in enumerate(levels) if j != i)
        assert levels[i] >= 1.5 * other > 0, levels
        ratios.append(round(levels[i] / other, 3))

    panel = output / "chorus-panel.png"
    subprocess.run([*command, str(executable), "--capture-chorus-panel", str(panel)],
                   check=True, timeout=45, env=env)
    picture = panel.read_bytes()
    assert picture[:8] == b"\x89PNG\r\n\x1a\n" and len(picture) > 8000
    assert list(struct.unpack(">II", picture[16:24])) == report["viewport"]
    clip = chorus_audio.read_bytes()
    (output / "chorus-call.wav").write_bytes(clip)
    (output / "chorus-receipt.json").write_bytes(record)
    report["waystone_chorus"] = {
        "sha256": {name: hashlib.sha256(payload).hexdigest() for name, payload in (
            (panel.name, picture), ("chorus-call.wav", clip), ("chorus-receipt.json", record))},
        "pcm_peak": peak, "fundamental_dominance": ratios, "mute_pcm_zero": True,
    }
    bench = output / "aeterna-native-timing.json"
    subprocess.run([*command, str(executable), "--benchmark-aeterna", str(bench)], check=True, timeout=90, env=env)
    timing = json.loads(bench.read_bytes())
    assert timing["schema"] == "noema.aeterna.native-timing.v1"
    assert timing["viewport"] == report["viewport"]
    assert timing["warmup"] == 12 and timing["samples_per_case"] == 40
    assert [row["case"] for row in timing["cases"]] == ["normal", "still", "subtle", "high"]
    for row in timing["cases"]:
        for metric in ("submit_ms", "wall_ms"):
            p50, p95 = row[metric]["p50"], row[metric]["p95"]
            assert all(map(math.isfinite, (p50, p95))) and 0. < p50 <= p95
        assert row["submit_ms"]["p95"] <= row["wall_ms"]["p95"]
    region_dir = output / "regional"
    subprocess.run([*command, str(executable), "--capture-region-score", str(region_dir)], check=True, timeout=45, env=env)
    control, companion = (region_dir / "regional-control.wav"), (region_dir / "regional-companion.wav")
    def read_pcm(path):
        with wave.open(str(path), "rb") as wav:
            assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (2, 2, 44100, 661500)
            return wav.readframes(wav.getnframes())
    dry, wet = read_pcm(control), read_pcm(companion)
    assert dry[:44100 * 4 // 2] == wet[:44100 * 4 // 2], "underlay starts before stable terrain dwell"
    assert dry[-44100 * 4:] == wet[-44100 * 4:], "original mix did not return after fade"
    for second in (2, 5, 8):
        a, b = second * 44100 * 4, (second + 1) * 44100 * 4
        assert dry[a:b] != wet[a:b], f"no audible regional bed at {second}s"
    report["regional_pcm_sha256"] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in (control, companion)}
    atlas = output / "intervals-listening-atlas.png"
    subprocess.run([*command, str(executable), "--capture-listening-atlas", str(atlas)], check=True, timeout=45, env=env)
    pixels = atlas.read_bytes()
    assert pixels[:8] == b"\x89PNG\r\n\x1a\n" and len(pixels) > 10_000
    assert list(struct.unpack(">II", pixels[16:24])) == report["viewport"]
    report["listening_atlas_sha256"] = hashlib.sha256(pixels).hexdigest()
    weather_dir = output / "weather"
    subprocess.run([*command, str(executable), "--capture-aeterna-weather", str(weather_dir)], check=True, timeout=45, env=env)
    weather_files = {p.name: p.read_bytes() for p in weather_dir.glob("*.wav")}
    assert set(weather_files) == {"dry.wav", "garden.wav", "rain.wav", "wind.wav", "night.wav"}
    assert len(set(weather_files.values())) == 5
    assert weather_files["garden.wav"] == (output / "aeterna-quiet-garden.wav").read_bytes()
    for name in weather_files:
        with wave.open(str(weather_dir / name), "rb") as wav:
            assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (2, 2, 44_100, 529_200)
    report["weather_pcm_sha256"] = {name: hashlib.sha256(raw).hexdigest() for name, raw in weather_files.items()}
    weather_frames = {p.name: p.read_bytes() for p in weather_dir.glob("*.png")}
    assert set(weather_frames) == {"rain.png", "wind.png", "night.png"}
    assert len(set(weather_frames.values())) == 3
    for pixels in weather_frames.values():
        assert pixels[:8] == b"\x89PNG\r\n\x1a\n"
        assert list(struct.unpack(">II", pixels[16:24])) == report["viewport"]
    report["weather_png_sha256"] = {name: hashlib.sha256(raw).hexdigest() for name, raw in weather_frames.items()}
    solo_dir = output / "solo"
    subprocess.run([*command, str(executable), "--capture-aeterna-weather-solo", str(solo_dir)], check=True, timeout=45, env=env)
    solo = {p.name: p.read_bytes() for p in solo_dir.glob("*.wav")}
    assert set(solo) == {"solo.wav", "solo-control.wav", "with-score.wav"}
    assert solo["solo.wav"] == solo["solo-control.wav"]
    assert solo["solo.wav"] != solo["with-score.wav"]
    for name in solo:
        with wave.open(str(solo_dir / name), "rb") as wav:
            assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (2, 2, 44_100, 529_200)
            samples = array.array("h", wav.readframes(wav.getnframes()))
        if sys.byteorder != "little":
            samples.byteswap()
        assert 0 < max(abs(sample) for sample in samples) < 28_000
    report["solo_pcm_sha256"] = {name: hashlib.sha256(raw).hexdigest() for name, raw in solo.items()}
    listening_dir = output / "listening"
    subprocess.run([*command, str(executable), "--capture-aeterna-listening", str(listening_dir)], check=True, timeout=45, env=env)
    listening = {p.name: p.read_bytes() for p in listening_dir.glob("*.png")}
    assert set(listening) == {"still-a.png", "still-b.png", "listening-room.png"}
    assert listening["still-a.png"] == listening["still-b.png"], "Reduced motion must freeze the native frame despite a changing audio envelope"
    assert listening["listening-room.png"] != listening["still-a.png"]
    for pixels in listening.values():
        assert pixels[:8] == b"\x89PNG\r\n\x1a\n"
        assert list(struct.unpack(">II", pixels[16:24])) == report["viewport"]
    report["listening_png_sha256"] = {name: hashlib.sha256(raw).hexdigest() for name, raw in listening.items()}
    (output / "aeterna-validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("AETERNA_NATIVE_CAPTURE_OK", report)
