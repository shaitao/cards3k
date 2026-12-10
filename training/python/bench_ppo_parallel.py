"""Measure multi-core environment replay on the same PPO trace in Rust and Python.

Build the Rust example with the project's LibTorch configuration:
  cargo build --release -p training --example bench_ppo_parallel
  python training/python/bench_ppo_parallel.py output/ppo-env-1000.jsonl
"""
import argparse
import json
import multiprocessing
import os
import subprocess
import sys
import threading
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from itertools import groupby
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from typing import NamedTuple

from bench_ppo_env import verify
from ppo_env import TrainingGame


class Deal(NamedTuple):
    seed: int
    actions: tuple
    expected: tuple  # Total legal ID count, cards spent and final winner.


def partition(deals, workers):
    """Keep games intact, balancing the number of trace decisions per worker."""
    shards = [[] for _ in range(workers)]
    load = [0] * workers
    for deal in sorted(deals, key=lambda d: len(d.actions), reverse=True):
        index = min(range(workers), key=load.__getitem__)
        shards[index].append(deal)
        load[index] += len(deal.actions)
    return shards


def play(game, ids):
    legal_count = spent = 0
    for action in ids:
        game.tokens()
        legal, mask = game.choices()
        legal_count += len(legal)
        cards, winner = game.step(action, legal)
        spent += cards
    return legal_count, spent, winner


def init_worker(barrier):
    # A native multiprocessing Barrier must be inherited at spawn, before submitting work.
    global gate
    gate = barrier


def worker(shard, repeats):
    windows = []
    try:
        for iteration in range(repeats + 1):
            games = [TrainingGame(deal.seed) for deal in shard]
            gate.wait()
            start = perf_counter_ns()
            outcomes = [play(game, deal.actions) for game, deal in zip(games, shard)]
            end = perf_counter_ns()
            gate.wait()
            for deal, outcome in zip(shard, outcomes):
                if outcome != deal.expected:
                    raise ValueError(f"deal {deal.seed}: expected {deal.expected}, got {outcome}")
            if iteration:
                windows.append((start, end))
    except BaseException:
        gate.abort()
        raise
    return windows


def python_times(shards, repeats, processes):
    workers = len(shards)
    if processes:
        context = multiprocessing.get_context("spawn")
        barrier = context.Barrier(workers, timeout=60)
        pool = ProcessPoolExecutor(workers, mp_context=context, initializer=init_worker,
                                   initargs=(barrier,))
    else:
        barrier = threading.Barrier(workers, timeout=60)
        pool = ThreadPoolExecutor(workers, initializer=init_worker, initargs=(barrier,))
    with pool:
        futures = [pool.submit(worker, shard, repeats) for shard in shards]
        windows = [f.result() for f in futures]
    # perf_counter_ns uses a common monotonic clock across local processes.
    return [(max(end for _, end in batch) - min(start for start, _ in batch)) / 1e9
            for batch in zip(*windows)]


def rust_times(binary, shards, repeats):
    lines = [" ".join(map(str, (i, d.seed, *d.expected, *d.actions)))
             for i, shard in enumerate(shards) for d in shard]
    result = subprocess.run([binary, str(len(shards)), str(repeats)], input="\n".join(lines),
                            text=True, stdout=subprocess.PIPE, check=True)
    times = list(map(float, result.stdout.split()))
    if len(times) != repeats:
        raise ValueError("missing Rust replay timings")
    return times


def main():
    suffix = ".exe" if os.name == "nt" else ""
    default_bin = Path(__file__).resolve().parents[2] / "target/release/examples" / ("bench_ppo_parallel" + suffix)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--rust-bin", type=Path, default=default_bin)
    parser.add_argument("--workers", type=int, nargs="+")
    parser.add_argument("--repeats", type=int, default=9)
    parser.add_argument("--save-timings", type=Path)
    args = parser.parse_args()
    with args.trace.open(encoding="utf-8") as source:
        rows = [r for line in source if "action" in (r := json.loads(line))]
    groups = [(seed, list(g)) for seed, g in groupby(rows, key=lambda r: r["seed"])]
    cpu_count = getattr(os, "process_cpu_count", os.cpu_count)() or 1
    counts = args.workers or [w for w in (1, 2, 4, 8, 12, 24) if w <= min(cpu_count, len(groups))]
    if not counts or args.repeats < 1 or any(w < 1 or w > len(groups) for w in counts):
        parser.error("expected positive repeat and worker counts, with at most one worker per deal")
    finished = verify(groups)
    deals = [Deal(seed, tuple(row["action"] for row in group),
                  (sum(len(row["legal"]) for row in group), sum(row["spent"] for row in group), group[-1]["winner"]))
             for seed, group in groups]
    gil = getattr(sys, "_is_gil_enabled", lambda: True)()
    print(f"{len(rows)} decisions, {len(deals)} deals ({finished} completed), Python {sys.version.split()[0]}, "
          f"GIL={gil}, {cpu_count} available logical CPUs.")
    print(f"Wall time in ms, median of {args.repeats} batches after one warm-up; "
          "observation, legal actions, mask and step. Startup and dealing excluded.")
    print("Workers   Rust threads   Python threads   Python processes", flush=True)
    samples = {}
    for count in counts:
        shards = partition(deals, count)
        rust = rust_times(args.rust_bin.resolve(), shards, args.repeats)
        threads = python_times(shards, args.repeats, processes=False)
        processes = python_times(shards, args.repeats, processes=True)
        samples[count] = dict(rust_threads=rust, python_threads=threads, python_processes=processes)
        print(f"{count:7} {median(rust)*1000:14.3f} {median(threads)*1000:16.3f} "
              f"{median(processes)*1000:18.3f}", flush=True)
    if args.save_timings:
        args.save_timings.write_text(json.dumps(dict(steps=len(rows), deals=len(deals), repeats=args.repeats,
                                                     python=sys.version, gil=gil, seconds=samples), indent=2),
                                     encoding="utf-8")


if __name__ == "__main__":
    main()
