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


def verify_capture(capture, network=False):
    stem = "frontier-network" if network else "frontier"
    schema = "noema.frontier.network.play.v2" if network else "noema.frontier.play.v1"
    receipt = json.loads((capture / f"{stem}.json").read_bytes())
    require(receipt["schema"] == schema and receipt["seed"] == 41,
            "Unexpected Frontier route or nonstandard fixture seed")
    require(receipt["network_disabled"] is True and receipt["normal_store_opened"] is False,
            "Frontier fixture did not report isolated offline execution")
    callbacks = receipt["audio_callback_count"]
    require(receipt["audio_device_opened"] is False and type(callbacks) is int and callbacks == 0,
            "Synthetic Frontier opened an audio device or ran an output callback")
    atlas = receipt["material_atlas_width"], receipt["material_atlas_height"]
    require(atlas == (768, 576), "Detailed Frontier material atlas was not active")
    distinct = receipt["material_distinct_count"]
    require(type(distinct) is int and 1 < distinct <= atlas[0] * atlas[1],
            "Detailed Frontier material atlas lacks valid distinct samples")

    if network:
        crossings, settled = receipt["world_crossings"], receipt["settled_world_id"]
        require(type(crossings) is int and crossings == 4 and type(settled) is int and settled == 0,
                "Frontier network did not complete a round trip")
        require(receipt["home_topology_restored"] is True and
                receipt["district_isolation_verified"] is True,
                "Frontier network did not preserve each world's topology and districts")
        legs = receipt["legs"]
        require(isinstance(legs, list) and len(legs) == crossings,
                "Frontier round trip lacks individual crossing evidence")
        expected = ((0, 1), (1, 2), (2, 1), (1, 0))
        saved = [set(), set(), set()]
        for index, (leg, (source, destination)) in enumerate(zip(legs, expected)):
            require((leg["from"], leg["to"]) == (source, destination),
                    f"Unexpected Frontier crossing at leg {index + 1}")
            start = point(leg, "approach_start")
            departure = point(leg, "departure")
            arrival = point(leg, "arrival")
            reciprocal = point(leg, "reciprocal_gate")
            require(arrival == reciprocal, f"Leg {index + 1} missed the reciprocal gate")
            if index in (0, 1, 3):
                minimum = 32 if index == 0 else 640
                require(math.dist(start, departure) > minimum,
                        f"Leg {index + 1} lacked a substantial scout approach")
            require(leg["material_extent"] == list(atlas) and
                    type(leg["material_distinct_count"]) is int and
                    1 < leg["material_distinct_count"] <= atlas[0] * atlas[1],
                    f"Leg {index + 1} lacks a detailed world atlas")
            accounted = []
            for name in ("departed_districts", "arrived_districts"):
                values = leg[name]
                require(isinstance(values, list) and
                        all(type(n) is int and 0 < n <= 64 * 48 for n in values) and
                        values == sorted(set(values)), f"Invalid world district ledger for {name}")
                accounted.append(set(values))
            departed, arrived = accounted
            require(departed and saved[source] <= departed and arrived == saved[destination],
                    f"World crossing lost or mixed a district ledger on leg {index + 1}")
            saved[source] = departed
    else:
        require(receipt["fixed_ticks"] == 360, "Frontier fixture did not finish all simulation ticks")
        start, end = point(receipt, "start"), point(receipt, "end")
        require(math.dist(start, end) >= 1.0, "Scout did not move")
        districts = receipt["visited_districts"]
        require(type(districts) is int and districts >= 2, "Scout did not cross a district boundary")
        current = receipt["nonzero_current_ticks"]
        require(type(current) is int and 0 < current <= receipt["fixed_ticks"],
                "Scout did not enter a valid current during traversal")

    png = (capture / f"{stem}.png").read_bytes()
    width, height = png_extent(png)
    require(width >= 480 and height >= 320 and [width, height] == [receipt["width"], receipt["height"]],
            "Frontier image does not match the reported desktop viewport")
    return png, {**receipt, "png_sha256": hashlib.sha256(png).hexdigest()}


def verify_life_capture(capture):
    receipt = json.loads((capture / "frontier-life.json").read_bytes())
    require(receipt["schema"] == "noema.frontier.life.play.v1" and
            receipt["seed"] == 41 and receipt["fixed_ticks"] == 360,
            "Unexpected Frontier life fixture")
    require(receipt["network_disabled"] is True and receipt["normal_store_opened"] is False and
            receipt["audio_device_opened"] is False and
            type(receipt["audio_callback_count"]) is int and receipt["audio_callback_count"] == 0,
            "Life fixture must stay offline, isolated and silent")
    def bounded(key, lo, hi):
        value = receipt[key]
        require(type(value) is int and lo <= value <= hi, f"Invalid life fixture {key}")
        return value
    require(receipt["resident_cap"] == 8 and receipt["plot_cap"] == 9,
            "Unexpected Frontier life resource bounds")
    count = bounded("resident_count", 4, 8)
    bounded("cached_plots", 1, 9)
    bounded("district", 1, 64 * 48)
    require(receipt["terrain_anchor_verified"] is True and
            isinstance(receipt["habitat"], str) and bool(receipt["habitat"]),
            "Resident positions were not tied to actual terrain")
    drawn = bounded("rendered_markers", 4, count)
    bounded("descendants", 1, count - 3)
    selected = bounded("inspected", 4, count)
    parents = receipt["inspected_parents"]
    require(isinstance(parents, list) and len(parents) == 2 and parents[0] != parents[1] and
            all(type(p) is int and 1 <= p < selected for p in parents),
            "No valid distinct ancestors for the selected resident")
    png = (capture / "frontier-life.png").read_bytes()
    width, height = png_extent(png)
    require(width >= 480 and height >= 320 and [width, height] == [receipt["width"], receipt["height"]],
            "Life image does not match the reported desktop viewport")
    bounded("marker_pixels", drawn, width * height)
    return png, {**receipt, "png_sha256": hashlib.sha256(png).hexdigest()}


def main(executable, output):
    executable = executable.resolve(strict=True)
    output = output.resolve()
    require(not output.exists(), "Use a fresh Frontier verification output directory")
    with tempfile.TemporaryDirectory(prefix="noema-frontier-qualification-") as scratch:
        root = Path(scratch)
        env = os.environ.copy()
        for key in ("HOME", "USERPROFILE", "XDG_DATA_HOME", "APPDATA", "LOCALAPPDATA"):
            env[key] = str(root / key)
        command = []
        if os.name != "nt":
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
            if not env.get("DISPLAY"):
                command = ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24"]
        results = {}
        for stem in ("frontier", "frontier-network", "frontier-life"):
            capture = root / stem
            subprocess.run(
                [*command, str(executable), f"--verify-{stem}-v1", str(capture)],
                check=True, timeout=150 if stem == "frontier-network" else 90, cwd=root, env=env,
            )
            for path in ("APPDATA/NOEMA", "XDG_DATA_HOME/noema", "HOME/.local/share/noema", ".noema_data"):
                require(not (root / path).exists(), f"Unexpected baseline profile path: {path}")
            results[stem] = (verify_life_capture(capture) if stem == "frontier-life"
                             else verify_capture(capture, network=stem == "frontier-network"))
        output.mkdir()
        for stem, (png, receipt) in results.items():
            (output / f"{stem}.png").write_bytes(png)
            (output / f"{stem}.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print("PASS: Native Frontier traversal, world round trip and ecology observation rendered with no synthetic audio output.")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: verify_frontier.py EXECUTABLE NEW_OUTPUT_DIRECTORY")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
