"""Summarize synthetic native Android world checkpoints, not camera counts."""

import json
import math
import sys
from collections import Counter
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


def compare_seeds(primary, contrast):
    first_seed, first_life, first_habitat = checkpoint(primary)
    other_seed, other_life, other_habitat = checkpoint(contrast)
    assert (first_seed, other_seed) == (5952368954641599961, 1), "wrong contrast seeds"

    def field(habitat):
        # Immutable seed-derived water input, not rain or time-dependent stock.
        stock = [site["water_source"] for site in habitat["sites"]]
        assert len(stock) == 1024 and all(type(x) is int and 0 <= x <= 4096 for x in stock)
        return stock

    def body_plans(life):
        roster = founders(life)
        assert len(roster) >= 32, "contrast requires the starting founder roster"
        def shape(record):
            genome = record["genome"]
            morph = genome["morph"]
            return (
                genome["topology"],
                len(morph["segments"]),
                tuple(sorted(a["kind"] for a in morph["appendages"])),
            )
        return Counter(shape(record) for record in roster.values())

    a, b = map(field, (first_habitat, other_habitat))
    field_changes = sum(x != y for x, y in zip(a, b))
    footprint_changes = sum((x > 0) != (y > 0) for x, y in zip(a, b))
    assert field_changes >= 64 and footprint_changes >= 32, "no strong hydrology contrast"

    a, b = map(body_plans, (first_life, other_life))
    assert a.total() == b.total() >= 32, "mismatched founder roster sizes"
    form_replacements = a.total() - (a & b).total()
    assert form_replacements >= 2, "no nontrivial founder body-plan contrast"

    return {
        "primary_seed": first_seed,
        "contrast_seed": other_seed,
        "hydrology_input_cells_changed": field_changes,
        "hydrology_input_presence_cells_changed": footprint_changes,
        "founder_body_plan_replacements": form_replacements,
        "primary_body_plan_kinds": len(a),
        "contrast_body_plan_kinds": len(b),
        "scope": "native checkpoint hydrology inputs and founder body plans; not ancestry or rendering proof",
    }


if __name__ == "__main__":
    try:
        args = sys.argv[1:]
        if len(args) == 3 and args[0] == "--compare-seeds":
            report = compare_seeds(*args[1:])
        elif len(args) == 2:
            report = summarize(*args)
        else:
            raise ValueError("expected early/late paths or --compare-seeds primary/contrast paths")
        print(json.dumps(report, sort_keys=True, indent=2))
    except (AssertionError, KeyError, OSError, TypeError, ValueError) as error:
        sys.exit(f"Wilds checkpoint qualification not verified: {error}")
