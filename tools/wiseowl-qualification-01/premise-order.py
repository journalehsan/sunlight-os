#!/usr/bin/env python3
"""Check reproducible randomized explicit-premise order in live release Brain."""
import argparse
import itertools
from pathlib import Path
import random
import sys

sys.dont_write_bytecode = True
from qualify import finish_stack, prepare, run_sequence, save, stack_open

PREMISES = ("pavers is true", "pavers implies laid", "laid implies cured", "cured implies rated")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--seed", type=int, default=48271)
    args = parser.parse_args()
    args.bin = args.bin.resolve(strict=True)
    args.out = args.out.resolve()
    args.out.mkdir(mode=0o700)
    args.interval_ms, args.settle = 25, 0.4
    rng = random.Random(args.seed)
    orders = list(itertools.permutations(PREMISES))
    rng.shuffle(orders)
    cases = []
    for index, order in enumerate(orders):
        for essential_removed in (False, True):
            chain = [premise for premise in order if not essential_removed or premise != "laid implies cured"]
            cases.append({"id": f"order-{index + 1}-" + ("missing" if essential_removed else "complete"),
                          "category": "explicit_implication", "kind": "randomized",
                          "request": "Given " + "; ".join(chain) + "; does rated follow?",
                          "expected": "abstention" if essential_removed else "completed",
                          "contains": ["do not establish"] if essential_removed else ["rated follows"],
                          "outcome": "InsufficientEvidence" if essential_removed else "Success",
                          "mode": "IndependentThinking", "sources": []})
    profile = prepare(args.out / "profile")
    with stack_open(args, profile, "premise-order") as stack:
        results = run_sequence(stack, cases)
        save(args.out / "premise-order.json",
             {"seed": args.seed, "cases": results, **finish_stack(stack)})


if __name__ == "__main__":
    main()
