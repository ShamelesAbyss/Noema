"""Qualify Aeterna using a built application, never a person's archive."""
import array
import hashlib
import json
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
    command = [str(executable), "--capture-aeterna", str(output)]
    env = dict(os.environ)
    if os.name != "nt" and not env.get("DISPLAY"):
        command = ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24", *command]
        env["LIBGL_ALWAYS_SOFTWARE"] = "1"
    subprocess.run(command, check=True, timeout=45, env=env)
    report = validate(output)
    (output / "aeterna-validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("AETERNA_NATIVE_CAPTURE_OK", report)
