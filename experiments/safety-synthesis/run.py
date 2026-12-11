"""Linux local runner. Each completed task is an atomic checkpoint."""

import argparse
from collections import Counter
from concurrent.futures import FIRST_COMPLETED, ProcessPoolExecutor, wait
from dataclasses import asdict, replace
import fcntl
import hashlib
import json
import os
from pathlib import Path
import resource
from time import monotonic

from model import fault, states, tasks
from search import METHODS, solve


def write_json(path, data):
    tmp = path.with_suffix(".tmp")
    with tmp.open("w", encoding="utf-8") as handle:
        json.dump(data, handle, sort_keys=True, indent=2)
        handle.write("\n")
        handle.flush()
        os.fsync(handle.fileno())
    tmp.replace(path)


def mutate(task):
    checked = []
    for good in states(task):
        if fault(good, task.write, task.limit) is not None:
            continue
        for fields in (
            {"offset": -1}, {"offset": good.size}, {"offset": good.offset + 1},
            {"live": False}, {"provenance": False}, {"permission": False},
            {"initialized": 0},
        ):
            bad = replace(good, **fields)
            reason = fault(bad, task.write, task.limit)
            if reason is not None and all(item["fault"] != reason for item in checked):
                checked.append({"original": asdict(good), "mutation": asdict(bad), "fault": reason})
        if len(checked) >= (5 if task.write else 6):
            break
    return checked


def job(task, methods, budget, seed):
    mutations = mutate(task)
    results = {method: solve(task, method, budget, seed) for method in methods}
    return {"task": asdict(task), "mutations": mutations, "methods": results,
            "worker_peak_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}


def run(args, output):
    selected = list(tasks())[:args.count]
    pending = []
    checkpoints = output / "checkpoints"
    checkpoints.mkdir(exist_ok=True)
    config_path = output / "config.json"
    config = vars(args) | {"output": str(output)}
    config["implementation"] = {
        name: hashlib.sha256(Path(__file__).with_name(name).read_bytes()).hexdigest()
        for name in ("model.py", "search.py", "run.py")
    }
    if config_path.exists():
        if json.loads(config_path.read_text(encoding="utf-8")) != config:
            raise SystemExit("checkpoint configuration or implementation changed; use a new directory")
    else:
        write_json(config_path, config)
    write_json(output / "process.json", {"pid": os.getpid()})

    results = {}
    for i, task in enumerate(selected):
        path = checkpoints / (task.name + ".json")
        if path.is_file():
            results[task.name] = json.loads(path.read_text(encoding="utf-8"))
        else:
            pending.append((task, i))

    started = monotonic()
    deadline = started + args.seconds
    print(f"pid={os.getpid()} tasks={len(selected)} resumed={len(results)}", flush=True)
    with ProcessPoolExecutor(max_workers=args.workers) as pool:
        active = {}
        items = iter(pending)
        while True:
            while len(active) < args.workers and monotonic() < deadline:
                item = next(items, None)
                if item is None:
                    break
                task, index = item
                # Small verification universes don't need the full budget.
                budget = min(args.candidates, 256 if task.size < 3 else 512)
                future = pool.submit(job, task, args.methods, budget, args.seed + index)
                active[future] = task.name
            if not active:
                break
            completed, _ = wait(active, return_when=FIRST_COMPLETED)
            for future in completed:
                name = active.pop(future)
                result = future.result()
                write_json(checkpoints / (name + ".json"), result)
                results[name] = result
                print(f"{len(results)}/{len(selected)} {name} " + " ".join(
                    f"{method}:{entry['status']}/{entry['candidates']}"
                    for method, entry in result["methods"].items()
                ), flush=True)

    totals = {}
    for method in args.methods:
        entries = [result["methods"][method] for result in results.values()]
        totals[method] = {
            "status": dict(Counter(result["status"] for result in entries)),
            "distinct_certified_guards": len({
                tuple(result["guard"]) for result in entries if result["status"] == "bounded-exact"
            }),
            **{key: sum(result.get(key, 0) for result in entries)
               for key in ("candidates", "seconds", "learning_seconds")},
            "certified_false_accept": sum(r["false_accept"] for r in entries
                                          if r["status"] == "bounded-exact"),
            "certified_false_reject": sum(r["false_reject"] for r in entries
                                          if r["status"] == "bounded-exact"),
        }
    summary = {"completed": len(results), "requested": len(selected), "resumed": len(selected) - len(pending),
               "wall_seconds_this_invocation": monotonic() - started, "methods": totals,
               "validated_mutations": sum(len(result["mutations"]) for result in results.values()),
               "worker_peak_kib": max((result["worker_peak_kib"] for result in results.values()), default=0)}
    write_json(output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--workers", type=int, default=2)
    parser.add_argument("--memory-mib", type=int, default=256, help="address space cap per process")
    parser.add_argument("--cpu-seconds", type=int, default=120, help="CPU cap per process")
    parser.add_argument("--seconds", type=int, default=120, help="stop submitting after this many seconds")
    parser.add_argument("--count", type=int, default=100)
    parser.add_argument("--candidates", type=int, default=512)
    parser.add_argument("--seed", type=int, default=4)
    parser.add_argument("--methods", choices=METHODS, nargs="+", default=list(METHODS))
    args = parser.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    if (not 1 <= args.workers <= len(cpus) or not 1 <= args.count <= 100
            or min(args.memory_mib, args.cpu_seconds, args.seconds, args.candidates) < 1
            or len(args.methods) != len(set(args.methods))):
        parser.error("invalid resource limits, task count or duplicate method")
    os.sched_setaffinity(0, cpus[:args.workers])
    os.nice(10)
    memory = args.memory_mib * 1024**2
    resource.setrlimit(resource.RLIMIT_AS, (memory, memory))
    resource.setrlimit(resource.RLIMIT_CPU, (args.cpu_seconds, args.cpu_seconds))
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with (output / "lock").open("a", encoding="utf-8") as lock:
        fcntl.flock(lock.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        run(args, output)


if __name__ == "__main__":
    main()
