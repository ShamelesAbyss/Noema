"""Run the portable decoder against independently marked native mixer output."""
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import wave

def evaluate(lab: Path, capture: Path):
    marks = json.loads((capture / "symphony-fm-marks.json").read_bytes())
    with wave.open(str(capture / "anima-tone-exchange.wav"), "rb") as f:
        rate = f.getframerate()
        assert f.getnchannels() == 2 and f.getsampwidth() == 2 and rate == marks["sample_rate"] == 44100
        stereo = struct.unpack(f"<{f.getnframes()*2}h", f.readframes(f.getnframes()))
    mono = [(l + r) // 2 for l, r in zip(stereo[::2], stereo[1::2])]
    report = {"schema": "noema.fm-assay.v1", "sample_rate": rate, "calls": [], "replies": []}

    with tempfile.TemporaryDirectory() as d:
        trial = Path(d) / "note-window.pcm"
        for match in marks["exchanges"]:
            for key in ("call", "reply"):
                expected = match[key]
                if expected is None:
                    continue
                frames = expected["start_frames"]
                start = frames[0] - rate // 100
                clip = mono[start:frames[-1] + rate // 16]
                trial.write_bytes(struct.pack(f"<{len(clip)}h", *clip))
                rel = [mark - start for mark in frames]
                cmd = [str(lab.resolve()), "--match-fm", str(rate), str(trial)]
                found = json.loads(subprocess.check_output(cmd + [str(sample) for sample in rel], timeout=15))
                wrong = list(rel)
                wrong[1] += round(rate * .045)
                shifted = json.loads(subprocess.check_output(cmd + [str(sample) for sample in wrong], timeout=15))
                report["calls" if key == "call" else "replies"].append({
                    "expected": expected["cue"], "start_frames": frames, "measured": found,
                    "shifted_middle_45ms": shifted["cue"],
                })
    return report

if __name__ == "__main__":
    import sys
    print(json.dumps(evaluate(Path(sys.argv[1]), Path(sys.argv[2])), indent=2))
