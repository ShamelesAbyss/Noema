"""Qualify the native Frontier journal with independent, isolated app launches."""

import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zlib

from verify_frontier import png_extent, require


SLOT_NAMES = ("expedition-00.v1", "expedition-01.v1")
SLOT_SIZE = 1184
JOURNAL_GENERATION = 1
DUPLICATE_ERROR = "frontier journal create refused"
IDENTITY_ERROR = "frontier journal reopen refused"
PROFILE_PATHS = ("APPDATA/NOEMA", "XDG_DATA_HOME/noema", "HOME/.local/share/noema", ".noema_data")


def snapshot(journal):
    require(journal.is_dir() and not journal.is_symlink(),
            "Frontier fixture did not create a real journal directory")
    require(sorted(p.name for p in journal.iterdir()) == list(SLOT_NAMES),
            "Expected initial and exactly one saved Frontier journal entry")
    contents = {}
    for name in SLOT_NAMES:
        entry = journal / name
        require(entry.is_file() and not entry.is_symlink() and entry.stat().st_size == SLOT_SIZE,
                f"Invalid synthetic Frontier journal entry: {name}")
        contents[name] = entry.read_bytes()
    require(contents[SLOT_NAMES[0]] != contents[SLOT_NAMES[1]],
            "The Frontier save did not change the persisted entry")
    return contents


def decode_slot(data, expected_sequence, active_world):
    require(len(data) == SLOT_SIZE and data[:8] == b"NOEMAEX1",
            "Unexpected Frontier journal slot identity")
    seed, stored_generation, *rest = struct.unpack_from("<QIHHHBB", data, 8)
    maxima, sequence, world = rest[:3], rest[3], rest[4]
    require(seed == 41 and stored_generation == JOURNAL_GENERATION and world == active_world,
            "Frontier journal header did not record expected identity and active world")
    require(sequence == expected_sequence, "Unexpected Frontier journal sequence")
    require(all(0 < n <= 64 * 48 for n in maxima), "Invalid maximum generated district ID")
    require(zlib.crc32(data[:-4]) == struct.unpack_from("<I", data, SLOT_SIZE - 4)[0],
            "Corrupt Frontier journal record")
    ledgers = []
    # IDs are one-based anchor cells, not dense ordinals. The native loader
    # validates exact generated membership; the disk exposes maxima, not masks.
    for i, maximum in enumerate(maxima):
        start = 28 + i * 384
        bits = int.from_bytes(data[start:start + 384], "little")
        require(bits >> maximum == 0, "Out-of-range Frontier district bit")
        ledgers.append([n + 1 for n in range(maximum) if (bits >> n) & 1])
    return maxima, ledgers


def district_ledgers(value):
    require(isinstance(value, list) and len(value) == 3, "Expected three world ledgers")
    for ledger in value:
        require(isinstance(ledger, list) and
                all(type(n) is int and 0 < n <= 64 * 48 for n in ledger) and
                ledger == sorted(set(ledger)), "Invalid Frontier journal district ledger")
    require(bool(value[0]) and bool(value[1]) and not value[2],
            "Expected scout discoveries in Origin and Far Reach only")
    return value


def verify_phase(path, phase):
    receipt_path = path / "frontier-journal.json"
    image_path = path / "frontier-journal.png"
    for artifact in (receipt_path, image_path):
        require(artifact.is_file() and not artifact.is_symlink(),
                f"Missing or nonlocal Frontier journal evidence: {artifact.name}")
    receipt = json.loads(receipt_path.read_bytes())
    require(receipt["schema"] == "noema.frontier.journal.play.v1" and receipt["phase"] == phase,
            "Unexpected Frontier journal fixture schema or process phase")
    for name, expected in (("seed", 41), ("generation", JOURNAL_GENERATION), ("settled_world_id", 1),
                           ("audio_callback_count", 0)):
        require(type(receipt[name]) is int and receipt[name] == expected,
                f"Frontier phase {phase}: invalid {name}")
    require(receipt["normal_store_opened"] is False and receipt["network_disabled"] is True and
            receipt["audio_device_opened"] is False, "Fixture opened profile, web, or audio")
    expected_durability = ("confirmed", "file-only") if phase == "create" else ("read-only",)
    require(receipt["durability"] in expected_durability,
            f"Unexpected durability report in Frontier {phase}")
    district_ledgers(receipt["district_ledgers"])
    png = image_path.read_bytes()
    width, height = png_extent(png)
    require(width >= 480 and height >= 320 and [width, height] == [receipt["width"], receipt["height"]],
            f"Frontier {phase} image does not match the reported desktop viewport")
    return png, {**receipt, "png_sha256": hashlib.sha256(png).hexdigest()}


def main(executable, output):
    executable = executable.resolve(strict=True)
    output = output.resolve()
    require(not output.exists(), "Use a fresh Frontier journal evidence output directory")
    with tempfile.TemporaryDirectory(prefix="noema-frontier-journal-") as scratch:
        root = Path(scratch)
        env = os.environ.copy()
        for key in ("HOME", "USERPROFILE", "XDG_DATA_HOME", "APPDATA", "LOCALAPPDATA"):
            env[key] = str(root / key)
        command = []
        if os.name != "nt":
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
            if not env.get("DISPLAY"):
                command = ["xvfb-run", "-a", "-s", "-screen 0 1600x1000x24"]
        journal = root / "expedition"

        def untouched_profile():
            for path in PROFILE_PATHS:
                profile = root / path
                require(not profile.exists() and not profile.is_symlink(),
                        f"Unexpected baseline profile path: {path}")

        results = {}
        initial = None
        for phase in ("create", "reopen"):
            capture = root / phase
            subprocess.run(
                [*command, str(executable), "--verify-frontier-journal-v1", phase,
                 str(journal), str(capture)], check=True, timeout=90, cwd=root, env=env,
            )
            untouched_profile()
            results[phase] = verify_phase(capture, phase)
            state = snapshot(journal)
            if phase == "create":
                initial = state
            else:
                require(state == initial, "Reopen modified the Frontier journal bytes")

        _, created = results["create"]
        _, reopened = results["reopen"]
        require(created["district_ledgers"] == reopened["district_ledgers"],
                "Independent Frontier reopen lost or moved exact district records")

        old_maxima, old_ledgers = decode_slot(initial[SLOT_NAMES[0]], 0, 0)
        new_maxima, new_ledgers = decode_slot(initial[SLOT_NAMES[1]], 1, 1)
        require(old_maxima == new_maxima and old_ledgers == [[], [], []],
                "Saved Frontier topology or initial undiscovered state is invalid")
        require(new_ledgers == created["district_ledgers"],
                "Persisted district bits do not match actual scout evidence")

        # Additional fail-closed checks are performed on this same synthetic journal.
        for args, expected_message in (
            (["--verify-frontier-journal-v1", "create", str(journal), str(root / "duplicate")],
             DUPLICATE_ERROR),
            (["--open-frontier-journal-v1", "42", str(journal)], IDENTITY_ERROR),
        ):
            result = subprocess.run(
                [*command, str(executable), *args], check=False, timeout=20, cwd=root, env=env,
                stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            )
            diagnostic = result.stderr.decode("utf-8", errors="replace").lower()
            require(result.returncode != 0 and expected_message in diagnostic,
                    f"Frontier negative case did not fail for the expected reason: {args[0]}")
            untouched_profile()
            require(snapshot(journal) == initial,
                    f"Rejected Frontier command modified the journal: {args[0]}")
        require(not (root / "duplicate").exists(),
                "Duplicate creation emitted evidence despite failing")

        output.mkdir()
        for phase, (png, receipt) in results.items():
            (output / f"frontier-journal-{phase}.png").write_bytes(png)
            (output / f"frontier-journal-{phase}.json").write_text(
                json.dumps(receipt, indent=2) + "\n", encoding="utf-8",
            )
        proof = {"schema": "noema.frontier.journal.qualification.v1", "independent_processes": 2,
                 "exact_district_ledgers": True, "unchanged_journal_after_reopen": True,
                 "disk_schema_verified": True,
                 "duplicate_create_rejected": True, "wrong_seed_rejected": True,
                 "slots_sha256": {name: hashlib.sha256(data).hexdigest()
                                  for name, data in initial.items()}}
        (output / "frontier-journal-qualification.json").write_text(
            json.dumps(proof, indent=2) + "\n", encoding="utf-8",
        )
    print("PASS: Native Frontier create, independent exact reopen and two fail-closed journal checks.")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: verify_frontier_journal.py EXECUTABLE NEW_OUTPUT_DIRECTORY")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
