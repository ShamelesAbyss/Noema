"""Negative controls for the hosted native Frontier evidence validator."""

import json
from pathlib import Path
import random
import struct
import tempfile
import unittest
import zlib

from verify_frontier import verify_capture


def synthetic_png(width, height):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))
    rng = random.Random(41)
    scanlines = b"".join(b"\0" + rng.randbytes(width * 3) for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(scanlines))
            + chunk(b"IEND", b""))


class FrontierReceiptTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="frontier-validator-control-")
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name)
        self.receipt = {
            "schema": "noema.frontier.play.v1", "seed": 41, "width": 480, "height": 320,
            "fixed_ticks": 360, "start": [0, 0], "end": [9, 1], "visited_districts": 2,
            "nonzero_current_ticks": 1, "network_disabled": True, "normal_store_opened": False,
            "audio_device_opened": False, "audio_callback_count": 0,
            "material_atlas_width": 768, "material_atlas_height": 576, "material_distinct_count": 32,
        }
        (self.path / "frontier.png").write_bytes(synthetic_png(480, 320))

    def check(self, network=False):
        stem = "frontier-network" if network else "frontier"
        (self.path / f"{stem}.json").write_text(json.dumps(self.receipt), encoding="utf-8")
        return verify_capture(self.path, network=network)

    def network_fixture(self):
        self.receipt.update({
            "schema": "noema.frontier.network.play.v1",
            "world_crossings": 2, "settled_world_id": 0,
            "home_topology_restored": True, "district_isolation_verified": True,
            "home_districts_before": 3, "home_districts_return": 3, "away_districts": 1,
        })
        frame = (self.path / "frontier.png").read_bytes()
        (self.path / "frontier-network.png").write_bytes(frame)

    def test_baseline_fixture_accepts_positive_current(self):
        _, receipt = self.check()
        self.assertEqual(len(receipt["png_sha256"]), 64)

    def test_baseline_fixture_rejects_zero_current(self):
        self.receipt["nonzero_current_ticks"] = 0
        with self.assertRaisesRegex(ValueError, "valid current"):
            self.check()


    def test_rejects_synthetic_audio_device_or_callback(self):
        for name, value in (("audio_device_opened", True), ("audio_callback_count", 1)):
            with self.subTest(name=name):
                original = self.receipt[name]
                self.receipt[name] = value
                with self.assertRaisesRegex(ValueError, "audio device"):
                    self.check()
                self.receipt[name] = original

    def test_rejects_flat_or_missing_detailed_atlas(self):
        self.receipt["material_distinct_count"] = 1
        with self.assertRaisesRegex(ValueError, "distinct samples"):
            self.check()
        self.receipt["material_atlas_width"] = 96
        with self.assertRaisesRegex(ValueError, "not active"):
            self.check()

    def test_network_accepts_two_crossings_and_isolated_ledgers(self):
        self.network_fixture()
        _, receipt = self.check(network=True)
        self.assertEqual(len(receipt["png_sha256"]), 64)

    def test_network_rejects_incomplete_crossing_or_lost_home_district(self):
        self.network_fixture()
        self.receipt["world_crossings"] = 1
        with self.assertRaisesRegex(ValueError, "round trip"):
            self.check(network=True)
        self.receipt["world_crossings"] = 2
        self.receipt["home_districts_return"] = 2
        with self.assertRaisesRegex(ValueError, "district ledger"):
            self.check(network=True)


if __name__ == "__main__":
    unittest.main()
