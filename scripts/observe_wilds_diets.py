"""Audit actual paid meals from synthetic hosted Wilds checkpoints."""
from collections import Counter
from pathlib import Path
import argparse
import json

KINDS = ("plant", "carrion", "prey")


def load(path):
    snapshot = json.loads(Path(path).read_text())
    state = snapshot["state"]
    life = json.loads(state["life"])
    records = {record["id"]: record for record in life["records"]}
    memory = {}
    for ident, food in state.get("diet_memories", []):
        assert ident not in memory and ident in records and records[ident]["death"] is None
        counts = food["meals"]
        assert food["version"] == 1 and len(counts) == 3
        assert all(type(count) is int and count >= 0 for count in counts)
        last = food["last"]
        assert type(last) is int and 0 <= last < 3 and counts[last] > 0
        memory[ident] = (tuple(counts), last)
    return snapshot["seed"], life["elapsed"], records, memory


def audit(paths):
    frames = sorted(map(load, paths), key=lambda frame: frame[1])
    assert len(frames) >= 2 and len({frame[0] for frame in frames}) == 1
    known = {}
    switchers = set()
    switches = Counter()
    resumed = 0
    for frame in frames:
        for ident, (counts, last) in frame[3].items():
            record = frame[2][ident]
            if ident in known:
                prior, previous, genome, parents = known[ident]
                assert record["genome"] == genome and record["parents"] == parents
                assert all(a <= b for a, b in zip(prior, counts))
                if previous != last and counts[last] > prior[last]:
                    switches[f"{KINDS[previous]}_to_{KINDS[last]}"] += 1
                    switchers.add(ident)
            known[ident] = (counts, last, record["genome"], record["parents"])
    if len(frames) > 2:
        resumed = len(frames[-1][3].keys() & frames[-2][3].keys())
    totals = {kind: sum(row[0][index] for row in known.values()) for index, kind in enumerate(KINDS)}
    return {
        "seed": frames[0][0], "matching_world_checkpoints": len(frames),
        "known_meals_minimum": totals, "individuals_with_meals": len(known),
        "individuals_with_multiple_observed_food_types": sum(sum(x > 0 for x in r[0]) > 1 for r in known.values()),
        "last_meal_switches_across_captures": dict(switches), "individuals_with_switch_witness": len(switchers),
        "memory_ids_shared_by_final_two_captures": resumed,
        "scope": "Native actual resource/catch outcomes. Snapshot coverage undercounts actions; switches do not prove a genetic change or identify its cause.",
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkpoints", nargs="+")
    args = parser.parse_args()
    print(json.dumps(audit(args.checkpoints), indent=2, sort_keys=True))
