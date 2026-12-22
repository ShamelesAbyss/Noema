"""Exercise the Frontier route in the built desktop app with synthetic data only."""

import hashlib
import json
import math
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zlib


def require(condition, message):
    if not condition:
        raise ValueError(message)


def png_extent(data):
    require(data[:8] == b"\x89PNG\r\n\x1a\n" and len(data) > 10_000,
            "Frontier frame is not a substantive PNG")
    offset, width, height, pixels = 8, 0, 0, 0
    while offset + 12 <= len(data):
        size, kind = struct.unpack(">I4s", data[offset:offset + 8])
        end = offset + 12 + size
        require(end <= len(data), "Truncated Frontier PNG chunk")
        chunk = data[offset + 8:end - 4]
        crc = struct.unpack(">I", data[end - 4:end])[0]
        require(zlib.crc32(kind + chunk) == crc, "Corrupt Frontier PNG chunk")
        if offset == 8:
            require(kind == b"IHDR" and size == 13, "Missing Frontier PNG dimensions")
            width, height = struct.unpack(">II", chunk[:8])
        if kind == b"IDAT":
            pixels += size
        if kind == b"IEND":
            require(size == 0 and end == len(data) and pixels > 0,
                    "Incomplete Frontier frame")
            return width, height
        offset = end
    raise ValueError("Frontier PNG did not finish")


def point(receipt, name):
    value = receipt[name]
    require(isinstance(value, list) and len(value) == 2 and
            all(type(coord) in (float, int) and math.isfinite(coord) for coord in value),
            f"Invalid synthetic scout {name} point")
    return value


def verify_capture(capture):
    receipt = json.loads((capture / "frontier.json").read_bytes())
    require(receipt["schema"] == "noema.frontier.play.v1" and receipt["seed"] == 41,
            "Unexpected Frontier route or nonstandard fixture seed")
    require(receipt["network_disabled"] is True and receipt["normal_store_opened"] is False,
            "Frontier fixture did not report isolated offline execution")
    require(receipt["fixed_ticks"] == 360, "Frontier fixture did not finish all simulation ticks")
    start, end = point(receipt, "start"), point(receipt, "end")
    require(math.dist(start, end) >= 1.0, "Scout did not move")
    districts = receipt["visited_districts"]
    require(type(districts) is int and districts >= 2, "Scout did not cross a district boundary")
    current = receipt["nonzero_current_ticks"]
    require(type(current) is int and 0 <= current <= receipt["fixed_ticks"],
            "Invalid current coverage count")
    png = (capture / "frontier.png").read_bytes()
    width, height = png_extent(png)
    require(width >= 480 and height >= 320 and [width, height] == [receipt["width"], receipt["height"]],
            "Frontier image does not match the reported desktop viewport")
    return png, {**receipt, "png_sha256": hashlib.sha256(png).hexdigest()}


def main(executable, output):
    executable = executable.resolve(strict=True)
    output = output.resolve()
    require(not output.exists(), "Use a fresh Frontier verification output directory")
    with tempfile.TemporaryDirectory(prefix="noema-frontier-qualification-") as scratch:
        root = Path(scratch)
        capture = root / "capture"
        env = os.environ.copy()
        for key in ("HOME", "USERPROFILE", "XDG_DATA_HOME", "APPDATA", "LOCALAPPDATA"):
            env[key] = str(root / key)
        command = []
        if os.name != "nt":
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
            if not env.get("DISPLAY"):
                command = ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24"]
        subprocess.run(
            [*command, str(executable), "--verify-frontier-v1", str(capture)],
            check=True, timeout=90, cwd=root, env=env,
        )
        for path in ("APPDATA/NOEMA", "XDG_DATA_HOME/noema", "HOME/.local/share/noema", ".noema_data"):
            require(not (root / path).exists(), f"Unexpected baseline profile path: {path}")
        png, receipt = verify_capture(capture)
        output.mkdir()
        (output / "frontier.png").write_bytes(png)
        (output / "frontier.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print("PASS: Native offline Frontier scout traversed districts and rendered a verified frame.")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: verify_frontier.py EXECUTABLE NEW_OUTPUT_DIRECTORY")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
