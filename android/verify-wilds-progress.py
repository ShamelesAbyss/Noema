"""Summarize synthetic native Android world checkpoints, not camera counts."""

import json
import math
import sys
from pathlib import Path


def checkpoint(path):
    document = json.loads(Path(path).read_text(encoding="utf-8"))
    seed = document["seed"]
    state = document["state"]
    life = json.loads(state["life"])
    habitat = json.loads(state["habitat"])
    assert life["world_seed"] == habitat["seed"] == seed
    assert math.isfinite(life["elapsed"]) and life["elapsed"] >= 0
    return seed, life, habitat


def founders(life):
    return {r["id"]: r for r in life["records"] if r["parents"] is None}


def summarize(first, second):
    seed, early, early_habitat = checkpoint(first)
    later_seed, late, late_habitat = checkpoint(second)
    assert seed == later_seed
    elapsed_delta = late["elapsed"] - early["elapsed"]
    assert elapsed_delta >= 8, elapsed_delta
    assert late_habitat["tick"] > early_habitat["tick"]
    before, after = founders(early), founders(late)
    assert len(before) >= 32 and before.keys() <= after.keys()
    assert len([record for record in late["records"] if record["death"] is None]) >= 1
    positions = [r["position"] for r in before.values()]
    assert all(len(p) == 2 and all(math.isfinite(v) for v in p) for p in positions)
    quadrants = {(p[0] >= 0, p[1] >= 0) for p in positions}
    footprint = max(math.dist(a, b) for a in positions for b in positions)
    assert len(quadrants) >= 3 and footprint >= 2400, (len(quadrants), footprint)
    moved = sum(
        math.dist(record["position"], after[resident]["position"]) >= 1
        for resident, record in before.items()
    )
    assert moved >= 2, moved
    return {
        "seed": seed,
        "elapsed_delta_s": round(elapsed_delta, 3),
        "habitat_tick_delta": late_habitat["tick"] - early_habitat["tick"],
        "founders": len(before),
        "founder_quadrants": len(quadrants),
        "founder_footprint_world_units": round(footprint, 2),
        "moved_founders": moved,
        "living_late": sum(r["death"] is None for r in late["records"]),
        "offspring_late": sum(r["parents"] is not None for r in late["records"]),
    }


if __name__ == "__main__":
    try:
        if len(sys.argv) != 3:
            raise ValueError("expected early and late checkpoint paths")
        print(json.dumps(summarize(*sys.argv[1:]), sort_keys=True, indent=2))
    except (AssertionError, KeyError, OSError, TypeError, ValueError) as error:
        sys.exit(f"Wilds simulation progression not verified: {error}")
