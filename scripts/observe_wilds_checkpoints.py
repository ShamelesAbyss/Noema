#!/usr/bin/env python3
"""Summarize native NOEMA checkpoints captured from a synthetic Wilds QA world.

This is a read-only observation tool, not a save importer. Raw checkpoint contents,
resident identities and genomes are not copied to stdout. Reported sectors are
900-unit map bins, not geography-defined habitats or proof of off-screen rendering.
"""
import argparse
from collections import Counter
from itertools import combinations
import json
import math
from pathlib import Path
import statistics
import sys

MAX_BYTES = 4 * 1024 * 1024
MAX_RECORDS = 4096
RADIUS = 3600.0
# Snapshot approximation of Life::plan_courtship in src/biosphere/life.rs.
# Durable checkpoints don't include current water, tactics or available nests,
# so these are upper bounds on eligible adults and rendezvous pairs.
MATURE, ELDER = 18.0, 100.0
COURTSHIP_RESERVE, RENDEZVOUS_RADIUS = 0.65, 185.0
DESCENDANT_RENDEZVOUS_RADIUS = 540.0


def expect(condition, message):
    if not condition:
        raise ValueError(message)


def number(value):
    return type(value) in (int, float) and math.isfinite(value)


def integer(value):
    return type(value) is int and value >= 0


def cell(position):
    return tuple(math.floor((v + RADIUS) / 900.0) for v in position)


def courtship_bounds(records, now):
    ready = [
        r for r in records
        if r["death"] is None and MATURE <= r.get("age", -1) < ELDER
        and r.get("energy", -1) >= COURTSHIP_RESERVE and r.get("next_breed_at", math.inf) <= now
    ]
    possible = involving_descendants = within_descendant_rendezvous = 0
    nearest_descendant_pair = math.inf
    for a, b in combinations(ready, 2):
        pa, pb = a["parents"] or (), b["parents"] or ()
        if a["id"] in pb or b["id"] in pa or any(k in pb for k in pa):
            continue
        distance = math.dist(a["position"], b["position"])
        if pa or pb:
            nearest_descendant_pair = min(nearest_descendant_pair, distance)
            within_descendant_rendezvous += distance <= DESCENDANT_RENDEZVOUS_RADIUS
        if distance <= RENDEZVOUS_RADIUS:
            possible += 1
            involving_descendants += bool(pa or pb)
    return {
        "ready_adults_before_tactics_and_water": len(ready),
        "ready_descendants_before_tactics_and_water": sum(r["parents"] is not None for r in ready),
        "near_unrelated_ready_pairs_upper_bound": possible,
        "near_ready_pairs_with_descendant_upper_bound": involving_descendants,
        "extended_ready_pairs_with_descendant_upper_bound": within_descendant_rendezvous,
        "nearest_unrelated_ready_pair_with_descendant_world_units": (
            round(nearest_descendant_pair, 1) if math.isfinite(nearest_descendant_pair) else None
        ),
    }


def read_checkpoint(path):
    with path.open("rb") as file:
        raw = file.read(MAX_BYTES + 1)
    expect(len(raw) <= MAX_BYTES, "checkpoint exceeds native byte limit")
    envelope = json.loads(raw)
    expect(envelope["schema"] == envelope["generator"] == 1, "unknown checkpoint format")
    seed = envelope["seed"]
    expect(integer(seed) and seed < 2**64, "invalid world seed")
    state = envelope["state"]
    life = json.loads(state["life"])
    habitat = json.loads(state["habitat"])
    expect(life["schema"] == habitat["version"] == 1, "unknown subsystem format")
    expect(life["world_seed"] == habitat["seed"] == seed, "checkpoint seed mismatch")
    time = life["elapsed"]
    tick = habitat["tick"]
    expect(number(time) and time >= 0 and integer(tick), "invalid simulation clocks")
    records = life["records"]
    expect(isinstance(records, list) and len(records) <= MAX_RECORDS, "invalid record bound")
    generations = {}
    living = {}
    founders = []
    births = deaths = 0
    for r in records:
        ident = r["id"]
        expect(integer(ident) and ident not in generations, "invalid or duplicate resident ID")
        parents = r["parents"]
        if parents is None:
            founders.append(r["position"])
            generations[ident] = 0
        else:
            expect(
                isinstance(parents, list) and len(parents) == 2
                and all(integer(k) and k in generations for k in parents)
                and parents[0] != parents[1],
                "unknown or duplicate parents",
            )
            births += 1
            generations[ident] = 1 + max(generations[k] for k in parents)
        pos = r["position"]
        expect(
            isinstance(pos, list) and len(pos) == 2
            and all(number(x) and abs(x) <= 1_000_000 for x in pos),
            "invalid resident position",
        )
        if r["death"] is None:
            living[ident] = pos
        else:
            expect(number(r["death"]) and 0 <= r["death"] <= time, "invalid death time")
            deaths += 1
    capacity = life["capacity"]
    expect(integer(capacity) and 1 <= capacity <= 512, "invalid population capacity")
    expect(len(living) <= capacity and life["next_birth"] == births, "population bounds disagree")
    sites = habitat["sites"]
    expect(isinstance(sites, list) and len(sites) == 32 * 32, "invalid habitat grid")
    producer = [site["producer"] for site in sites]
    expect(all(integer(x) and x <= 4096 for x in producer), "invalid producer stock")
    expect(
        sorted(s["genome"]["seed"] for s in state["profiles"]) == sorted(living),
        "active profile roster and resident roster disagree",
    )
    living_founders = sum(generations[k] == 0 for k in living)
    sector_sizes = Counter(cell(pos) for pos in living.values())
    notes = state["notes"]
    expect(isinstance(notes, list) and all(isinstance(x, str) for x in notes), "invalid journal")
    return seed, living, producer, {
        "simulation_seconds": round(time, 3),
        "habitat_tick": tick,
        "living": len(living),
        "founders_in_history": len(founders),
        "living_founders": living_founders,
        "living_descendants": len(living) - living_founders,
        "founder_sectors": len(set(map(cell, founders))),
        "occupied_sectors": len(sector_sizes),
        "largest_sector_living": max(sector_sizes.values(), default=0),
        "deepest_living_generation": max((generations[k] for k in living), default=0),
        "deepest_historical_generation": max(generations.values(), default=0),
        "lineage_births": births,
        "deaths": deaths,
        "median_producer_stock": statistics.median(producer),
        "depleted_producer_cells": producer.count(0),
        "catches_in_recent_journal": sum(
            " caught " in note and "% energy)" in note for note in notes
        ),
        "courtship_bounds": courtship_bounds(records, time),
    }, {r["id"]: r for r in records}


def summarize(paths, require_progress=False, require_founders_dispersed=False):
    readings = [read_checkpoint(path) for path in paths]
    expect(bool(readings), "no checkpoints supplied")
    seed = readings[0][0]
    expect(all(r[0] == seed for r in readings), "different worlds in one observation")
    metrics = [r[3] for r in readings]
    for previous, current in zip(metrics, metrics[1:]):
        expect(
            all(
                current[key] >= previous[key]
                for key in ("simulation_seconds", "habitat_tick", "lineage_births", "deaths")
            ),
            "checkpoints must follow a single forward-playing world timeline",
        )
    start, end = metrics[0], metrics[-1]
    deltas = {
        "simulation_seconds": round(end["simulation_seconds"] - start["simulation_seconds"], 3),
        "habitat_ticks": end["habitat_tick"] - start["habitat_tick"],
        "births": end["lineage_births"] - start["lineage_births"],
        "deaths": end["deaths"] - start["deaths"],
        "producer_cells_changed": sum(a != b for a, b in zip(readings[0][2], readings[-1][2])),
        "residents_moved": sum(
            math.dist(pos, readings[-1][1][ident]) > 1.0
            for ident, pos in readings[0][1].items() if ident in readings[-1][1]
        ),
    }
    if require_progress:
        expect(
            deltas["simulation_seconds"] >= 10 and deltas["habitat_ticks"] >= 10
            and deltas["residents_moved"] > 0 and deltas["producer_cells_changed"] > 0,
            "no sustained simulation progression or ecology movement",
        )
    if require_founders_dispersed:
        expect(
            start["founders_in_history"] >= 32 and start["founder_sectors"] >= 6,
            "initial world founders were not spread across at least six sectors",
        )
    return {
        "scope": "native save observations; not renderer, brain-state, or performance proof",
        "seed": seed,
        "checkpoints": metrics,
        "deltas": deltas,
        "minimum_observed_living": min(m["living"] for m in metrics),
    }


def verify_resume(before, after):
    first, second = map(read_checkpoint, [before, after])
    seed, _, _, baseline, old_records = first
    reopened_seed, _, _, current, new_records = second
    expect(seed == reopened_seed, "resume opened a different world")
    expect(
        current["simulation_seconds"] > baseline["simulation_seconds"]
        and current["habitat_tick"] > baseline["habitat_tick"],
        "resume did not write an advancing world checkpoint",
    )
    expect(old_records.keys() <= new_records.keys(), "resume lost known lineage records")
    same_clock = lambda a, b: number(a) and number(b) and math.isclose(a, b, abs_tol=1e-8, rel_tol=0)
    for ident, record in old_records.items():
        successor = new_records[ident]
        # Rust JSON can round an f64 by one ULP on reload. The tolerance is
        # far below the 50ms simulation tick; it cannot hide a changed event.
        expect(all(record[k] == successor[k] for k in ("parents", "genome"))
               and same_clock(record["born_at"], successor["born_at"]),
               "resume changed ancestry, inherited traits, or birth time")
        if record["death"] is not None:
            expect(same_clock(record["death"], successor["death"]), "resume changed a recorded death")
    return {
        "scope": "synthetic hosted cold-resume checkpoint comparison",
        "seed": seed,
        "before_simulation_seconds": baseline["simulation_seconds"],
        "after_simulation_seconds": current["simulation_seconds"],
        "retained_records": len(old_records),
        "retained_descendant_records": baseline["lineage_births"],
        "pre_restart_living_descendants": baseline["living_descendants"],
        "post_restart_living_descendants": current["living_descendants"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkpoints", nargs="+", type=Path)
    parser.add_argument("--require-progress", action="store_true")
    parser.add_argument("--require-founders-dispersed", action="store_true")
    parser.add_argument("--verify-resume", action="store_true")
    args = parser.parse_args()
    try:
        if args.verify_resume:
            expect(len(args.checkpoints) == 2, "resume requires before and after checkpoints")
            summary = verify_resume(*args.checkpoints)
        else:
            summary = summarize(
                args.checkpoints, args.require_progress, args.require_founders_dispersed
            )
    except (OSError, ValueError, KeyError, TypeError, OverflowError) as exc:
        print(f"Wilds checkpoint check failed: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(summary, indent=2, allow_nan=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
