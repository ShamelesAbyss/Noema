"""Negative controls for the hosted native Frontier evidence validator."""

import json
from pathlib import Path
import random
import struct
import tempfile
import unittest
import zlib

from verify_frontier import verify_capture, verify_life_capture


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
            "schema": "noema.frontier.network.play.v2",
            "world_crossings": 4, "settled_world_id": 0,
            "home_topology_restored": True, "district_isolation_verified": True,
            "legs": [],
        })
        for source, destination, x, from_log, to_log in (
            (0, 1, 80, [7, 8], []), (1, 2, 700, [6, 9], []),
            (2, 1, 0, [6], [6, 9]), (1, 0, -700, [6, 9, 11], [7, 8]),
        ):
            self.receipt["legs"].append({
                "from": source, "to": destination,
                "approach_start": [0, 0], "departure": [x, 0],
                "arrival": [13, 1], "reciprocal_gate": [13, 1],
                "material_extent": [768, 576], "material_distinct_count": 32,
                "departed_districts": from_log, "arrived_districts": to_log,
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

    def test_network_accepts_four_crossings_and_isolated_ledgers(self):
        self.network_fixture()
        _, receipt = self.check(network=True)
        self.assertEqual(len(receipt["png_sha256"]), 64)

    def test_network_rejects_incomplete_crossing_or_lost_home_district(self):
        self.network_fixture()
        self.receipt["world_crossings"] = 1
        with self.assertRaisesRegex(ValueError, "round trip"):
            self.check(network=True)
        self.receipt["world_crossings"] = 4
        self.receipt["legs"][3]["arrived_districts"] = [7, 9]
        with self.assertRaisesRegex(ValueError, "district ledger"):
            self.check(network=True)

    def test_network_rejects_wrong_destination_short_leg_or_coarse_atlas(self):
        self.network_fixture()
        leg = self.receipt["legs"][1]
        for field, bad, reason in (
            ("to", 0, "Unexpected Frontier crossing"),
            ("departure", [600, 0], "substantial scout approach"),
            ("arrival", [200, 1], "missed the reciprocal gate"),
            ("material_extent", [96, 72], "detailed world atlas"),
        ):
            original = leg[field]
            leg[field] = bad
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, reason):
                self.check(network=True)
            leg[field] = original


    def life_fixture(self):
        receipt = {
            "schema": "noema.frontier.life.play.v1", "seed": 41, "fixed_ticks": 360,
            "width": 480, "height": 320, "district": 17, "habitat": "Forest",
            "resident_cap": 8, "plot_cap": 9, "resident_count": 5, "cached_plots": 1,
            "rendered_markers": 5, "marker_pixels": 57, "descendants": 1,
            "inspected": 5, "inspected_parents": [1, 3], "terrain_anchor_verified": True,
            "network_disabled": True, "normal_store_opened": False,
            "audio_device_opened": False, "audio_callback_count": 0,
        }
        (self.path / "frontier-life.png").write_bytes((self.path / "frontier.png").read_bytes())
        return receipt

    def check_life(self, receipt):
        (self.path / "frontier-life.json").write_text(json.dumps(receipt), encoding="utf-8")
        return verify_life_capture(self.path)

    def test_life_accepts_rendered_anchored_lineage(self):
        _, report = self.check_life(self.life_fixture())
        self.assertEqual(len(report["png_sha256"]), 64)

    def test_life_rejects_wrong_ancestry_budget_or_profile(self):
        for field, value in (("inspected_parents", [1, 1]), ("resident_count", 9),
                             ("terrain_anchor_verified", False), ("marker_pixels", 0),
                             ("normal_store_opened", True), ("audio_callback_count", 1)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check_life({**self.life_fixture(), field: value})


if __name__ == "__main__":
    unittest.main()
