#!/usr/bin/env python3
"""Measure isolated Wise Owl requests with the existing Context-02 host launcher."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import hashlib
import itertools
import json
import math
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import statistics
import struct
import subprocess
import sys
import threading
import time

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "wiseowl-context-02"))
from bench import CORPUS, Stack, cgroup_values, digest, isolated_group, prepare, save, size

FIXTURES = HERE / "fixtures.json"
TRACES = ("guidance_turn", "grounded_thinking", "thinking_turn")
SERVICES = ("memorydb", "memoryd", "indexd", "braind")
BINARIES = (*("wiseowl-" + name for name in SERVICES),
            "wiseowl", "wiseowl-memorydbctl", "wiseowl-memoryctl",
            "wiseowl-indexctl", "wiseowl-brainctl")


def metrics(samples):
    ordered = sorted(samples)
    if not ordered:
        return {"n": 0}
    out = {"n": len(ordered), "median": round(statistics.median(ordered), 3),
           "max": ordered[-1]}
    for percentile in (95, 99):
        out[f"p{percentile}"] = ordered[math.ceil(percentile * len(ordered) / 100) - 1]
    return out


def environment(args):
    try:
        with socket.socket(socket.AF_INET):
            inet = True
    except OSError:
        inet = False
    manifest = CORPUS / "qualification.tsv"
    files = sorted(p for p in CORPUS.rglob("*") if p.is_file())
    corpus_hash = hashlib.sha256()
    for path in files:
        corpus_hash.update(f"{path.relative_to(CORPUS)}\t{digest(path)}\n".encode())
    return {
        "os_release": Path("/etc/os-release").read_text(),
        "kernel": os.uname().release, "glibc": os.confstr("CS_GNU_LIBC_VERSION"),
        "cpu": next(line.split(":", 1)[1].strip()
                    for line in Path("/proc/cpuinfo").read_text().splitlines()
                    if line.startswith("model name")),
        "logical_cpu_count": os.cpu_count(),
        "mem_total_kib": int(Path("/proc/meminfo").read_text().splitlines()[0].split()[1]),
        "disk_free_bytes": shutil.disk_usage(args.out).free,
        "clock_ticks_per_second": os.sysconf("SC_CLK_TCK"),
        "network_namespace": os.readlink("/proc/self/ns/net"),
        "network_interfaces": sorted(p.name for p in Path("/sys/class/net").iterdir()),
        "network_interface_states": {
            name.strip(): {"rx_bytes": int(counters.split()[0]), "tx_bytes": int(counters.split()[8])}
            for line in Path("/proc/net/dev").read_text().splitlines()[2:]
            for name, counters in [line.split(":", 1)]
        },
        "ipv4_routes": Path("/proc/net/route").read_text().splitlines()[1:],
        "inet_socket_creation_permitted": inet,
        "release_binaries": {name: digest(args.bin / name) for name in BINARIES},
        "corpus": {"manifest_sha256": digest(manifest), "tree_sha256": corpus_hash.hexdigest(),
                   "files": len(files), "bytes": sum(p.stat().st_size for p in files)},
        "fixture_sha256": digest(args.fixtures),
        "profile": {"inference": "unconfigured", "local_only": True, "workers_per_daemon": 2,
                    "release": True, "transport": "Unix domain sockets"},
    }


def snapshot_identity(stack, args):
    return {name: {"path": str(Path(f"/proc/{pid}/exe").readlink()),
                   "running_sha256": digest(Path(f"/proc/{pid}/exe")),
                   "matches_artifact": digest(Path(f"/proc/{pid}/exe")) ==
                   digest(args.bin / ("wiseowl" if name == "console" else f"wiseowl-{name}"))}
            for name, pid in stack.pids.items()}


@contextmanager
def stack_open(args, profile, label, corpus=CORPUS, ui=False):
    with isolated_group("owlq-" + label, 0) as group:
        stack = Stack(profile, group, corpus, args, label, ui=ui)
        try:
            startup = stack.wait_ready()
            if startup is None:
                raise RuntimeError(f"services not ready: {stack.logpath}")
            stack.startup = startup
            stack.identity = snapshot_identity(stack, args)
            if set(stack.pids) != set(SERVICES) | ({"console"} if ui else set()):
                raise RuntimeError("unexpected service census")
            if not all(row["matches_artifact"] for row in stack.identity.values()):
                raise RuntimeError("running executable identity mismatch")
            yield stack
        finally:
            stack.close()


def trace_rows(stack):
    result = {key: {} for key in TRACES}
    for line in stack.logpath.read_text().splitlines():
        prefix, sep, payload = line.partition(" ")
        if sep and prefix in result:
            row = json.loads(payload)
            result[prefix][row["request_id"]] = row
    return result


def trace_summary(rows):
    guidance = list(rows["guidance_turn"].values())
    grounded = list(rows["grounded_thinking"].values())
    return {"guidance_records": len(guidance), "countered_requests": sum("model_calls" in r for r in guidance),
            "model_calls": sum(r.get("model_calls", 0) for r in guidance),
            "thinking_calls": sum(r.get("thinking_calls", 0) for r in guidance),
            "procedure_calls": sum(r.get("procedure_calls", 0) for r in guidance),
            "outcomes": dict(Counter(r["outcome"] for r in guidance)),
            "grounded_proofs": len(grounded),
            "max_grounded_retained_bytes": max((r["retained_bytes"] for r in grounded), default=None),
            "max_grounded_retained_items": max((r["retained_items"] for r in grounded), default=None),
            "max_items_after_grounded_cleanup": max((r["context_items_after_cleanup"] for r in grounded), default=None),
            "max_pins_after_grounded_cleanup": max((r["context_pins_after_cleanup"] for r in grounded), default=None)}


def evaluate(case, reply, actual):
    proof = actual.get("grounded_thinking")
    if case.get("expected") == "observe":
        return "observed_only"
    if reply.get("error"):
        return "execution_failure"
    sources = sorted({row[0] for row in reply["citations"]})
    expected_sources = sorted(case.get("sources", sources))
    if sources != expected_sources:
        if set(sources) - set(expected_sources):
            return "unexpected_citation"
        return "missing_required_evidence"
    if "outcome" in case and actual.get("guidance_turn", {}).get("outcome") != case["outcome"]:
        return "incorrect"
    answer = reply["text"].casefold()
    if any(fragment.casefold() not in answer for fragment in case.get("contains", [])):
        return "incorrect"
    if any(fragment.casefold() in answer for fragment in case.get("excludes", [])):
        return "incorrect"
    if "value" in case:
        value = re.escape(case["value"].casefold())
        if not re.search(rf"(?<![\w./-]){value}(?![\w./])", answer.rstrip(".")):
            return "incorrect"
    if "mode" in case and reply["mode"] != case["mode"]:
        return "route_mismatch"
    if case.get("proof") == "unconditional" and not (proof and proof["goal_established"] and not proof["conditional"]):
        return "incorrect"
    if case.get("proof") == "conditional" and not (proof and proof["verified"] and proof["conditional"]):
        return "incorrect"
    if case.get("proof") == "withdrawn" and proof and proof["goal_established"]:
        return "incorrect_unsupported_claim"
    if "code" in case and reply["code"] != case["code"]:
        return "incorrect"
    return "correct_" + case.get("expected", "completed")


def run_case(stack, case, conversation=1):
    try:
        reply = stack.submit(case["request"], conversation=conversation)
    except (OSError, EOFError, ValueError, RuntimeError, struct.error) as error:
        reply = {"error": type(error).__name__, "detail": str(error)}
    return {"case": case, "reply": reply}


def finish_cases(records, rows):
    for record in records:
        request_id = record["reply"].get("id")
        actual = {key: entries[request_id] for key, entries in rows.items() if request_id in entries}
        record["actual_trace"] = actual
        record["verification"] = evaluate(record["case"], record["reply"], actual)
    return records


def ticks(sample):
    return sum(row["user_ticks"] + row["system_ticks"] for row in sample["processes"].values())


def checkpoint(stack, include_storage=True):
    state = stack.snapshot()
    if os.environ.get("OWL_QUAL_ISOLATED_CONTAINER") == "1":
        state["container_cgroup_including_observer"] = cgroup_values(Path("/sys/fs/cgroup"))
    if include_storage:
        state["state_storage"] = size(stack.profile / "state")
    return state


def case_by_id(cases, case_id):
    return next(case for case in cases if case["id"] == case_id)


def finish_stack(stack):
    rows = trace_rows(stack)
    return {"startup_ms": stack.startup, "executable_identity": stack.identity,
            "trace_summary": trace_summary(rows), "resource_timeline": stack.samples}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path, help="new directory for owned evidence")
    parser.add_argument("--repetitions", type=int, default=120)
    parser.add_argument("--interval-ms", type=float, default=25)
    parser.add_argument("--settle", type=float, default=0.4)
    parser.add_argument("--idle-seconds", type=float, default=30)
    parser.add_argument("--stage", choices=("smoke", "smoke-b", "A", "B", "C"))
    parser.add_argument("--previous", type=Path, help="completed previous stage result")
    parser.add_argument("--fixtures", type=Path)
    args = parser.parse_args()
    args.fixtures = args.fixtures or (FIXTURES if args.stage else HERE / "fixtures-reviewed.json")
    if (args.repetitions < 1 or args.interval_ms <= 0 or args.idle_seconds < 0
            or args.settle < 0):
        parser.error("repetitions and sampling interval must be positive, waits nonnegative")
    args.bin = args.bin.resolve(strict=True)
    args.out = args.out.resolve()
    cases = json.loads(args.fixtures.read_text())
    args.out.mkdir(mode=0o700)
    env = environment(args)
    if not args.stage:
        qualification(args, cases, env)
        return
    try:
        endurance(args, cases, env)
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        path = args.out / "endurance.json"
        if path.exists():
            record = json.loads(path.read_text())
            if "startup_ms" not in record:
                record["status"] = "BLOCKED"
            record["execution_error"] = str(error)
            save(path, record)
        raise


def stage_trace(stream):
    rows = {key: {} for key in TRACES}
    while True:
        position = stream.tell()
        line = stream.readline()
        if not line.endswith("\n"):
            stream.seek(position)
            return rows
        prefix, _, payload = line.partition(" ")
        if prefix in rows:
            row = json.loads(payload)
            rows[prefix][row["request_id"]] = row


def endurance(args, cases, env):
    durations = {"smoke": 20, "smoke-b": 20, "A": 1800, "B": 7200, "C": 86400}
    predecessors = {"B": "A", "C": "B"}
    if args.stage in predecessors:
        earlier = json.loads(args.previous.read_text()) if args.previous else {}
        if earlier.get("stage") != predecessors[args.stage] or earlier.get("status") != "PASS":
            raise RuntimeError("previous full stage must pass")
        for identity in ("release_binaries", "fixture_sha256", "corpus", "os_release", "kernel"):
            if earlier["environment"][identity] != env[identity]:
                raise RuntimeError(f"prior stage differs in {identity}")
    args.interval_ms = max(args.interval_ms, 5000)
    duration = durations[args.stage]
    smoke = args.stage.startswith("smoke")
    interval = 5 if smoke else 60
    record = {"stage": args.stage, "status": "PARTIAL", "required_seconds": duration,
              "uninterrupted_session": True, "environment": env, "checkpoints": []}
    target = args.out / "endurance.json"
    durable = {"id": "endurance-memory", "category": "memory",
               "request": "/recall qual orchard RAM", "contains": ["13 GiB"], "sources": []}
    memory_proof = {"id": "endurance-memory-proof", "category": "grounded",
                    "request": "How much RAM remains after reserving memoryd quota from remembered qual orchard RAM?",
                    "value": "12.998046875", "sources": ["WOK-OWL-001"], "proof": "conditional",
                    "expected": "conditional"}
    plan = [case_by_id(cases, case) for case in (
        "hello", "precedence", "percent-procedure", "ownership", "two-source", "three-source")] + [durable]
    if args.stage in ("smoke-b", "B", "C"):
        plan += [case_by_id(cases, case) for case in ("share", "proof-shuffled", "no-result", "unsupported")]
        plan.append(memory_proof)
    profile = prepare(args.out / "profile")
    save(target, record)
    with stack_open(args, profile, "endurance") as stack, stack.logpath.open() as trace:
        seed = stack.submit("/remember qual orchard RAM = 13 GiB")
        if "saved" not in seed["text"].casefold():
            raise RuntimeError("could not seed synthetic endurance record")
        record["seed_result"] = seed
        record["startup_ms"] = stack.startup
        record["executable_identity"] = stack.identity
        record["baseline"] = checkpoint(stack)
        save(target, record)
        start = time.monotonic()
        accumulated = Counter()
        model_calls = 0
        completed = 0
        batches = itertools.cycle(plan)
        trace_start = time.monotonic()
        try:
            while time.monotonic() - start < duration:
                deadline = min(start + duration, start + (len(record["checkpoints"]) + 1) * interval)
                active_until = deadline - min(10, interval / 5)
                turns = []
                while time.monotonic() < active_until:
                    turns.append(run_case(stack, next(batches), conversation=10 + completed % 8))
                    completed += 1
                    time.sleep(0.5)
                # The pause is part of each stage and gives idle resources time to settle.
                time.sleep(max(0, deadline - time.monotonic()))
                rows = stage_trace(trace)
                measurements = trace_summary(rows)
                model_calls += measurements["model_calls"]
                finish_cases(turns, rows)
                outcomes = Counter(turn["verification"] for turn in turns)
                accumulated.update(outcomes)
                failures = [turn for turn in turns if not turn["verification"].startswith("correct_")]
                resource = checkpoint(stack)
                health = {}
                for service, operation in (("brain", "health"), ("index", "health"),
                                           ("memorydb", "health"), ("memory", "status")):
                    try:
                        health[service] = stack.control(service, operation).strip().splitlines()[0]
                    except (OSError, subprocess.SubprocessError, IndexError) as error:
                        health[service] = {"error": type(error).__name__}
                point = {"elapsed_seconds": time.monotonic() - start, "completed_total": completed,
                         "verification": outcomes, "verification_total": accumulated.copy(),
                         "model_calls_total": model_calls, "trace": measurements,
                         "latency_us": metrics([t["reply"]["us"] for t in turns if "us" in t["reply"]]),
                         "cpu_ticks_since_start": ticks(resource) - ticks(record["baseline"]),
                         "health": health, "resources": resource, "failed_cases": failures}
                record["checkpoints"].append(point)
                save(target, record)
                if (failures or model_calls or any(isinstance(status, dict) for status in health.values())
                        or set(resource["processes"]) != set(SERVICES)
                        or measurements["max_pins_after_grounded_cleanup"] not in (0, None)
                        or measurements["max_items_after_grounded_cleanup"] not in (0, None)):
                    record["status"] = "FAIL"
                    break
            else:
                record["status"] = "NOT_RUN" if smoke else "PASS"
                record["workload_checks_passed"] = True
        finally:
            record["elapsed_seconds"] = time.monotonic() - start
            record["model_calls"] = model_calls
            record["completed"] = completed
            record["trace_elapsed_seconds"] = time.monotonic() - trace_start
            save(target, record)


def memory_cases():
    prefix = "qualification tundra RAM"
    problem = f"How much RAM remains after reserving memoryd quota from remembered {prefix.removesuffix(' RAM')} RAM?"
    def memory(case_id, request, fragment, **checks):
        return {"id": case_id, "category": "memory", "request": request,
                "contains": [fragment], "sources": [], **checks}
    def grounded(case_id, expected):
        return {"id": case_id, "category": "grounded_memory", "request": problem,
                "mode": "IndependentThinking", "value": expected, "sources": ["WOK-OWL-001"],
                "proof": "conditional", "expected": "conditional"}
    return {
        "seed": memory("remember", f"/remember {prefix} = 19 GiB", "saved"),
        "recall": memory("recall", f"/recall {prefix}", "19 GiB"),
        "grounded": grounded("combine-memory-and-knowledge", "18.998046875"),
        "correct": memory("correct", f"/correct {prefix} = 19 GiB => {prefix} = 23 GiB", "corrected"),
        "corrected": grounded("use-corrected-value", "22.998046875"),
        "forget": memory("forget", f"/forget {prefix}", "forgotten"),
        "no-recall": memory("recall-absent", f"/recall {prefix}", "no matching", expected="abstention"),
        "add-conflict": memory("add-conflicting-memory", f"/remember {prefix} = 29 GiB", "saved"),
        "conflict": {"id": "conflicting-premise", "category": "grounded_memory", "request": problem,
                     "mode": "IndependentThinking", "contains": ["conflict"], "sources": [],
                     "expected": "abstention", "proof": "withdrawn"},
        "remove-conflict": memory("remove-conflicting-memory", f"/forget {prefix} = 29 GiB", "forgotten"),
        "no-proof": {"id": "forgotten-premise", "category": "grounded_memory", "request": problem,
                     "mode": "IndependentThinking", "contains": ["need all"], "sources": [],
                     "expected": "abstention", "proof": "withdrawn"},
        "ordinary": memory("ordinary-chat-no-write", "/recall ownership", "no matching", expected="abstention"),
        "db-outage": memory("db-outage", "/remember qualification synthetic interrupted write", "",
                            code=503, expected="abstention"),
        "no-commit": memory("outage-write-absent", "/recall qualification synthetic interrupted write",
                            "no matching", expected="abstention"),
    }


def run_sequence(stack, cases):
    records = []
    for i, case in enumerate(cases):
        before = stack.snapshot()
        record = run_case(stack, case, 1 + i % 31)
        after = stack.snapshot()
        record["process_pss_before_kib"] = {name: p["rollup_kib"]["Pss"] for name, p in before["processes"].items()}
        record["process_pss_after_kib"] = {name: p["rollup_kib"]["Pss"] for name, p in after["processes"].items()}
        records.append(record)
    return finish_cases(records, trace_rows(stack))


def performance(stack, cases, repetitions):
    perf = {}
    for case in cases:
        stack.phase = case["id"]
        before = stack.snapshot()
        start = time.monotonic()
        turns = []
        for i in range(repetitions):
            turns.append(run_case(stack, case, 100 + i % 8))
        workload_seconds = time.monotonic() - start
        after = stack.snapshot()
        finish_cases(turns, trace_rows(stack))
        perf[case["id"]] = {
            "latency_us": metrics([t["reply"]["us"] for t in turns if "us" in t["reply"]]),
            "brain_duration_us": metrics([g["duration_us"] for t in turns
                                         if "duration_us" in (g := t["actual_trace"].get("guidance_turn", {}))]),
            "seconds": workload_seconds, "correct_per_second": sum(
                t["verification"].startswith("correct_") for t in turns) / workload_seconds,
            "cpu_ticks": ticks(after) - ticks(before),
            "verification": Counter(t["verification"] for t in turns),
            "before": before, "after": after, "representative": turns[0],
            "samples_us": [t["reply"].get("us") for t in turns],
        }
    return perf


def concurrent(stack, case, repetitions):
    outputs = {}
    for width in (1, 2, 4, 8):
        stack.phase = f"concurrent-{width}"
        before = stack.snapshot()
        start = time.monotonic()
        with ThreadPoolExecutor(max_workers=width) as workers:
            turns = []
            for _ in range(repetitions):
                barrier = threading.Barrier(width)
                def perform(session):
                    try:
                        reply = stack.submit(case["request"], conversation=1000 + session, ready=barrier)
                    except (OSError, EOFError, ValueError, RuntimeError, struct.error, threading.BrokenBarrierError) as error:
                        reply = {"error": type(error).__name__, "detail": str(error)}
                    return {"case": case, "reply": reply}
                turns.extend(workers.map(perform, range(width)))
        elapsed = time.monotonic() - start
        finish_cases(turns, trace_rows(stack))
        accepted = [t for t in turns if t["verification"].startswith("correct_")]
        busy = [t for t in turns if t["reply"].get("code") == 429]
        outputs[str(width)] = {"submitted": len(turns), "correct": len(accepted), "busy": len(busy),
                              "other": len(turns) - len(accepted) - len(busy), "elapsed_seconds": elapsed,
                              "goodput_per_second": len(accepted) / elapsed,
                              "latency_us": metrics([t["reply"]["us"] for t in accepted]),
                              "before": before, "settled": stack.settle(f"concurrent-{width}-settled"),
                              "attempts": [{"id": t["reply"].get("id"), "us": t["reply"].get("us"),
                                            "code": t["reply"].get("code"),
                                            "verification": t["verification"]} for t in turns]}
    return outputs


def parallel_memory(stack):
    barrier = threading.Barrier(4)
    clients = (
        (201, "/remember qual parallel heath RAM = 31 GiB"),
        (202, "/remember qual parallel vale RAM = 37 GiB"),
        (203, "/recall qual parallel heath"),
        (204, "/recall qual parallel vale"),
    )

    def exchange(client):
        session, request = client
        return stack.submit(request, conversation=session, ready=barrier)

    with ThreadPoolExecutor(max_workers=4) as workers:
        concurrent = list(workers.map(exchange, clients))
    post = [stack.submit(query, conversation=205) for _, query in clients[2:]]
    correct = (
        all("saved" in reply["text"] for reply in concurrent[:2])
        and all(any(word in reply["text"] for word in (value, "no matching"))
                for reply, value in zip(concurrent[2:], ("31 GiB", "37 GiB")))
        and all(value in reply["text"] for reply, value in zip(post, ("31 GiB", "37 GiB")))
        and "37 GiB" not in post[0]["text"] and "31 GiB" not in post[1]["text"]
    )
    for term in ("heath", "vale"):
        stack.submit(f"/forget qual parallel {term}", conversation=205)
    return {"correct": correct, "requests": [request for _, request in clients],
            "simultaneous_replies": concurrent, "after_both_commits": post}


def qualification(args, cases, env):
    report = {"environment": env, "runs": {}}
    target = args.out / "qualification.json"
    profile = prepare(args.out / "private")
    corpus = args.out / "corpus"
    shutil.copytree(CORPUS, corpus)
    memory = memory_cases()
    two, three = (case_by_id(cases, key) for key in ("two-source", "three-source"))
    with stack_open(args, profile, "production", corpus) as stack:
        stack.settle("cold-settled")
        cold = checkpoint(stack)
        time.sleep(args.idle_seconds)
        idle = checkpoint(stack)
        measurements = {"cold": cold, "idle": idle, "idle_cpu_ticks": ticks(idle) - ticks(cold),
                        "idle_seconds": (idle["elapsed_ms"] - cold["elapsed_ms"]) / 1000}
        results = run_sequence(stack, cases + [memory[key] for key in ("ordinary", "seed", "recall", "grounded", "add-conflict", "conflict", "remove-conflict")])
        matching = [case_by_id(cases, key) for key in (
            "hello", "precedence", "percent-procedure", "ownership", "os-alias", "sequential", "three-source")]
        matching.append(memory["recall"])
        perf = performance(stack, matching, args.repetitions)
        parallel = concurrent(stack, three, max(1, args.repetitions // 10))
        parallel_records = parallel_memory(stack)
        measurements["post_workload"] = checkpoint(stack)
        index = stack.pids["indexd"]
        os.kill(index, signal.SIGSTOP)
        try:
            disconnected = stack.submit(three["request"], conversation=1002, disconnect_delay=0.1)
            timed = run_case(stack, {**three, "id": "index-timeout", "expected": "abstention",
                                    "contains": ["timed out"], "sources": [], "proof": "withdrawn",
                                    "code": 504, "mode": None, "outcome": "Timeout"})
        finally:
            os.kill(index, signal.SIGCONT)
        recovery = run_case(stack, {**three, "id": "index-recovered"})
        os.kill(index, signal.SIGTERM)
        wait_stopped(index)
        index_outage = run_case(stack, {**two, "id": "index-outage", "expected": "abstention",
                                       "contains": ["could not read"], "sources": [], "proof": "withdrawn"})
        math_outage = run_case(stack, {**case_by_id(cases, "precedence"), "id": "math-during-index-outage"})
        os.kill(stack.pids["memoryd"], signal.SIGTERM)
        wait_stopped(stack.pids["memoryd"])
        memoryd = run_case(stack, {**memory["recall"], "id": "recall-during-memoryd-outage"})
        os.kill(stack.pids["memorydb"], signal.SIGTERM)
        wait_stopped(stack.pids["memorydb"])
        bad_write = run_case(stack, memory["db-outage"])
        rows = trace_rows(stack)
        report["runs"]["production"] = {
            **finish_stack(stack), "resources": measurements, "cases": results,
            "performance": perf, "concurrency": parallel, "parallel_memory": parallel_records,
            "cancellation": {"disconnected_request": disconnected,
                             "trace": rows["guidance_turn"].get(disconnected)},
            "faults": finish_cases([timed, recovery, index_outage, math_outage, memoryd, bad_write], rows),
        }
        save(target, report)

    with stack_open(args, profile, "reopen", corpus) as stack:
        selected = [memory[key] for key in ("no-commit", "recall", "correct", "corrected", "forget", "no-recall", "no-proof")]
        report["runs"]["reopen"] = {**finish_stack(stack), "idle": stack.settle("warm-idle"),
                                     "cases": run_sequence(stack, selected)}
        report["runs"]["reopen"].update(finish_stack(stack))
        save(target, report)

    manifest = corpus / "qualification.tsv"
    original = manifest.read_text()
    manifest.write_text("".join(line for line in original.splitlines(keepends=True)
                                if not line.startswith("WOK-SUN-006\t")))
    with stack_open(args, profile, "withdrawn", corpus) as stack:
        removed = {**three, "id": "withdrawn-essential-source", "expected": "abstention",
                   "contains": ["do not establish"], "sources": [], "proof": "withdrawn",
                   "outcome": "InsufficientEvidence"}
        output = run_sequence(stack, [memory["no-recall"], memory["no-proof"], two, removed])
        report["runs"]["withdrawn"] = {**finish_stack(stack), "cases": output}
        save(target, report)


def wait_stopped(pid):
    until = time.monotonic() + 5
    status = Path(f"/proc/{pid}/stat")
    while time.monotonic() < until:
        try:
            if status.read_text().rsplit(")", 1)[1].split()[0] == "Z":
                return
        except FileNotFoundError:
            return
        time.sleep(0.015)
    raise RuntimeError(f"owned PID {pid} did not terminate")


if __name__ == "__main__":
    main()
