"""Synthetic fixtures pin interpretation; they are not gameplay evidence."""
import json
import math
from pathlib import Path
import tempfile
import unittest

from observe_wilds_checkpoints import courtship_bounds, summarize, verify_resume


def fixture(elapsed, positions, *, seed=41, child=False):
    records = [
        {"id": i, "parents": None, "position": [x, y], "death": None}
        for i, (x, y) in enumerate(positions, 1)
    ]
    if child:
        records[0]["death"] = elapsed - 1
        records.append({"id": 100, "parents": [2, 3], "position": [0, 3], "death": None})
    life = {
        "schema": 1, "world_seed": seed, "elapsed": elapsed,
        "records": records, "capacity": 64, "next_birth": int(child),
    }
    habitat = {
        "version": 1, "seed": seed, "tick": int(elapsed * 2),
        "sites": [{"producer": 70 + int(elapsed)}] * 1024,
    }
    return {
        "schema": 1, "generator": 1, "seed": seed, "state": {
            "life": json.dumps(life), "habitat": json.dumps(habitat), "profiles": [
                {"genome": {"seed": r["id"]}}
                for r in records if r["death"] is None
            ], "notes": ["29s: Hunter caught Grazer (12% energy)"] if child else [],
        },
    }


class ObservationTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.directory = Path(directory.name)
        self.positions = [(x, y) for x in [-3150, -2250, 2250, 3150]
                          for y in [-3150, -2250, -1350, -450, 450, 1350, 2250, 3150]]

    def write(self, name, checkpoint):
        path = self.directory / name
        path.write_text(json.dumps(checkpoint), encoding="utf-8")
        return path

    def test_spread_playback_and_descendant(self):
        first = self.write("early", fixture(12, self.positions))
        second = self.write("later", fixture(34, [(x + 22, y) for x, y in self.positions], child=True))
        result = summarize([first, second], True, True)
        self.assertEqual(result["deltas"]["residents_moved"], 31)
        self.assertEqual(result["deltas"]["births"], 1)
        self.assertEqual(result["deltas"]["deaths"], 1)
        self.assertEqual(result["checkpoints"][0]["founder_sectors"], 32)
        self.assertEqual(result["checkpoints"][1]["catches_in_recent_journal"], 1)
        self.assertEqual(result["checkpoints"][1]["deepest_living_generation"], 1)
        self.assertEqual(result["checkpoints"][1]["living_founders"], 31)
        self.assertEqual(result["checkpoints"][1]["living_descendants"], 1)
        self.assertNotIn("id", result["checkpoints"][1])

    def test_static_clump_and_foreign_world_are_not_success(self):
        first = self.write("first", fixture(12, [(0, 0)] * 32))
        with self.assertRaisesRegex(ValueError, "not spread"):
            summarize([first], require_founders_dispersed=True)
        with self.assertRaisesRegex(ValueError, "no sustained"):
            summarize([first, first], require_progress=True)
        foreign = self.write("foreign", fixture(22, self.positions, seed=7))
        with self.assertRaisesRegex(ValueError, "different worlds"):
            summarize([first, foreign])

    def test_tampered_roster_is_rejected(self):
        checkpoint = fixture(12, self.positions)
        checkpoint["state"]["profiles"].pop()
        with self.assertRaisesRegex(ValueError, "roster"):
            summarize([self.write("corrupt", checkpoint)])

    def test_resume_preserves_lineage_and_continues_clock(self):
        def snapshot(elapsed, parents):
            envelope = fixture(elapsed, self.positions, child=True)
            life = json.loads(envelope["state"]["life"])
            for record in life["records"]:
                record["born_at"] = 12 if record["parents"] else 0
                record["genome"] = {"seed": record["id"]}
            life["records"][0]["death"] = 20
            life["records"][-1]["parents"] = parents
            envelope["state"]["life"] = json.dumps(life)
            return envelope

        first = self.write("before-restart", snapshot(24, [2, 3]))
        second = self.write("after-restart", snapshot(36, [2, 3]))
        self.assertEqual(verify_resume(first, second)["retained_descendant_records"], 1)
        self.assertEqual(verify_resume(first, second)["retained_records"], 33)
        changed = self.write("changed-parents", snapshot(36, [2, 4]))
        with self.assertRaisesRegex(ValueError, "changed ancestry"):
            verify_resume(first, changed)
        with self.assertRaisesRegex(ValueError, "advancing"):
            verify_resume(first, first)
        envelope = snapshot(36, [2, 3])
        life = json.loads(envelope["state"]["life"])
        life["records"][0]["death"] = math.nextafter(20.0, 0.0)
        envelope["state"]["life"] = json.dumps(life)
        verify_resume(first, self.write("one-ulp", envelope))
        life["records"][0]["death"] = 20.05
        envelope["state"]["life"] = json.dumps(life)
        with self.assertRaisesRegex(ValueError, "changed a recorded death"):
            verify_resume(first, self.write("changed-death", envelope))

    def test_courtship_bounds_filter_cooldown_kin_and_isolated_adults(self):
        residents = [
            dict(id=ident, parents=parents, age=age, energy=energy,
                 next_breed_at=cooldown, position=[x, 0], death=None)
            for ident, parents, age, energy, cooldown, x in [
                (1, None, 30, .8, 10, 0),
                (2, [3, 4], 30, .8, 10, 90),
                (3, None, 30, .8, 10, 185),
                (4, None, 30, .8, 80, 60),
                (5, None, 110, .8, 10, 60),
                (6, None, 30, .5, 10, 60),
                (7, [3, 4], 30, .8, 10, 2000),
            ]
        ]
        self.assertEqual(courtship_bounds(residents, 48), {
            "ready_adults_before_tactics_and_water": 4,
            "ready_descendants_before_tactics_and_water": 2,
            "near_unrelated_ready_pairs_upper_bound": 2,
            "near_ready_pairs_with_descendant_upper_bound": 1,
            "extended_ready_pairs_with_descendant_upper_bound": 1,
            "nearest_unrelated_ready_pair_with_descendant_world_units": 90.0,
        })


if __name__ == "__main__":
    unittest.main()
