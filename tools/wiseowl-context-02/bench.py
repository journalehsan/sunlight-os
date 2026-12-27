#!/usr/bin/env python3
"""Run the release host launcher against fresh private profiles."""
import argparse
import errno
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
import sqlite3
import statistics
import struct
import subprocess
import sys
import threading
import time

from corpus import generate
from gui import exercise

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "docs/wiseowl/informations"
FIXTURES = Path(__file__).with_name("workloads.json")
NAMES = ("memorydb", "memoryd", "indexd", "braind")
HEADER = struct.Struct("<HHIQII")
MODES = ("", "IndependentSynthesis", "FallbackExtractive", "IndependentAbstention",
         "IndependentConflict", "DeterministicConversation", "DirectComputation",
         "Procedure", "Extractive", "Generative", "IndependentThinking")
KIB_FIELDS = ("Rss", "Pss", "Pss_Anon", "Pss_File", "Pss_Shmem", "Shared_Clean",
              "Shared_Dirty", "Private_Clean", "Private_Dirty", "Private_Hugetlb",
              "Anonymous", "Swap", "SwapPss")
STATUS_KIB = ("VmSize", "VmHWM", "RssAnon", "RssFile", "RssShmem", "VmSwap")
CGROUP = Path("/sys/fs/cgroup")


def numeric_fields(path, fields):
    values = {}
    for line in path.read_text().splitlines():
        key, _, tail = line.partition(":")
        if key in fields:
            values[key] = int(tail.split()[0])
    return values


def process(pid):
    root = Path("/proc") / str(pid)
    stat = (root / "stat").read_text().rsplit(")", 1)[1].split()
    rollup = numeric_fields(root / "smaps_rollup", KIB_FIELDS)
    status = numeric_fields(root / "status", (*STATUS_KIB, "Threads", "Seccomp"))
    return {"pid": pid, "rollup_kib": rollup, "status": status,
            "uss_kib": rollup["Private_Clean"] + rollup["Private_Dirty"]
            + rollup.get("Private_Hugetlb", 0),
            "fds": len(list((root / "fd").iterdir())),
            "minor_faults": int(stat[7]), "major_faults": int(stat[9]),
            "user_ticks": int(stat[11]), "system_ticks": int(stat[12]),
            "exe": (root / "exe").readlink().name}


def cgroup_values(path):
    if path is None:
        return None
    values = {}
    for name in ("memory.current", "memory.peak", "memory.swap.current", "memory.stat",
                 "memory.events", "cpu.stat", "pids.current", "cgroup.procs", "memory.high",
                 "memory.max"):
        try:
            content = (path / name).read_text().strip()
        except (FileNotFoundError, PermissionError):
            continue
        if name == "cgroup.procs":
            values[name] = sorted(map(int, content.split()))
        elif name.endswith((".stat", ".events")):
            values[name] = {key: int(value) for key, value in map(str.split, content.splitlines())}
        else:
            values[name] = content if content == "max" else int(content)
    return values


@contextmanager
def isolated_group(name, memory_high):
    own = Path("/proc/self/cgroup").read_text().strip().split("::", 1)[1]
    parent = (CGROUP / own.lstrip("/")).parent
    group = None
    if Path(own).name == "observer":
        try:
            with (parent / "cgroup.subtree_control").open("w") as control:
                control.write("+memory +cpu +pids\n")
            group = parent / name
            group.mkdir()
            if memory_high:
                (group / "memory.high").write_text(str(memory_high))
        except OSError:
            if group is not None and group.exists():
                group.rmdir()
            group = None
    if memory_high and group is None:
        raise RuntimeError("memory.high requires a delegated benchmark cgroup")
    try:
        yield group
    finally:
        if group is not None:
            group.rmdir()


def stats(values):
    samples = sorted(values)
    return {"n": len(samples), "median": round(statistics.median(samples), 3),
            "p95": round(samples[math.ceil(0.95 * len(samples)) - 1], 3),
            "max": round(samples[-1], 3)} if samples else None


def size(path):
    files = [entry.stat() for entry in path.rglob("*") if entry.is_file()]
    return {"apparent_bytes": sum(entry.st_size for entry in files),
            "allocated_bytes": sum(entry.st_blocks * 512 for entry in files)}


def mtm_rows(profile):
    results = {}
    for path in (profile / "state").rglob("*.sqlite*"):
        if path.suffix not in (".sqlite", ".sqlite3"):
            continue
        with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as db:
            results[str(path.relative_to(profile))] = db.execute("SELECT COUNT(*) FROM mtm").fetchone()[0]
    return results


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


class Stack:
    def __init__(self, profile, group, corpus, args, label, ui=False):
        self.profile = profile
        self.group = group
        self.label = label
        self.events = profile / f"{label}.events"
        self.events.touch(exist_ok=False)
        self.logpath = profile / f"{label}.log"
        self.pids = {}
        self.sockets = {}
        self.sequence = itertools.count(1)
        self.start = time.monotonic()
        self.interval = args.interval_ms / 1000
        self.sample_time = args.settle
        self.ready = False
        self.env = {key: value for key, value in os.environ.items()
                    if not key.startswith(("WISEOWL_", "SUNLLM_", "OLLAMA_", "LLAMA_"))}
        self.env.update(WISEOWL_HOST_PREBUILT_BIN=str(args.bin), WISEOWL_QUALIFICATION_CORPUS=str(corpus),
                        WISEOWL_BENCH_PROFILE=str(profile), WISEOWL_BENCH_EVENTS=str(self.events))
        if group is not None:
            self.env["WISEOWL_BENCH_CGROUP"] = str(group)
        with self.logpath.open("xb") as log:
            self.launcher = subprocess.Popen(
                [ROOT / "tools/wiseowl-host.sh", "context-bench-ui" if ui else "context-bench"],
                cwd=ROOT, env=self.env, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.PIPE)
        self.phase = "startup"
        self.samples = []
        self.failure = None
        self.stop_event = threading.Event()
        self.thread = threading.Thread(target=self.observe)
        self.thread.start()

    def refresh(self):
        for line in self.events.read_text().splitlines():
            if line == "ready":
                self.ready = True
                continue
            fields = line.split("\t")
            if len(fields) == 3 and fields[1].isdigit():
                name, pid, path = fields
                self.pids[name] = int(pid)
                self.sockets[name] = path

    def snapshot(self):
        self.refresh()
        active = {}
        for name, pid in self.pids.copy().items():
            try:
                active[name] = process(pid)
            except (FileNotFoundError, ProcessLookupError, KeyError):
                continue
        pss = sum(p["rollup_kib"]["Pss"] for p in active.values())
        return {"elapsed_ms": round(1000 * (time.monotonic() - self.start), 3),
                "pss_kib": pss, "uss_kib": sum(p["uss_kib"] for p in active.values()),
                "threads": sum(p["status"]["Threads"] for p in active.values()),
                "fds": sum(p["fds"] for p in active.values()),
                "count": len(active), "processes": active, "cgroup": cgroup_values(self.group)}

    def observe(self):
        try:
            while not self.stop_event.is_set():
                sample = self.snapshot()
                cg = sample["cgroup"] or {}
                self.samples.append([sample["elapsed_ms"], self.phase, sample["pss_kib"],
                                     sample["count"], cg.get("memory.current"),
                                     cg.get("memory.stat", {}).get("anon"),
                                     cg.get("memory.stat", {}).get("file")])
                self.stop_event.wait(self.interval)
        except Exception as error:
            self.failure = error

    def wait_ready(self):
        while self.launcher.poll() is None and time.monotonic() - self.start < 35:
            self.refresh()
            if self.ready:
                return round(1000 * (time.monotonic() - self.start), 3)
            time.sleep(0.01)
        return None

    def close(self):
        self.stop_event.set()
        self.thread.join()
        self.launcher.stdin.close()
        if "console" in self.pids and self.launcher.poll() is None:
            self.launcher.terminate()
        try:
            self.launcher.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.launcher.terminate()
            self.launcher.wait(timeout=10)
        if self.failure:
            raise self.failure

    def submit(self, text, conversation=1, ready=None, disconnect_delay=None):
        request = next(self.sequence)
        content = text.encode("utf-8")
        payload = struct.pack("<BQQQQBH", 1, conversation, 1, request, 0, 5, len(content))
        payload += b"en-US" + content
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(8)
            stream.connect(self.sockets["braind"])
            if ready:
                ready.wait(timeout=8)
            start = time.perf_counter_ns()
            stream.sendall(HEADER.pack(1, 0xB020, 15, request, len(payload), 0) + payload)
            if disconnect_delay is not None:
                time.sleep(disconnect_delay)
                return request
            with stream.makefile("rb") as wire:
                version, operation, _, reply_id, length, _ = HEADER.unpack(wire.read(HEADER.size))
                if (version, operation, reply_id) != (1, 0xBF80, request) or length > 96 * 1024:
                    raise RuntimeError("unexpected Brain reply envelope")
                response = wire.read(length)
            elapsed = (time.perf_counter_ns() - start) / 1000
        if len(response) != length or response[0] != 2 or struct.unpack_from("<Q", response, 2)[0] != request:
            raise RuntimeError("unexpected Brain reply body")
        tag, fields = response[1], memoryview(response)[10:]
        citations, activity, mode, detail, code = [], [], None, None, None

        def field():
            nonlocal fields
            length = struct.unpack_from("<I", fields)[0]
            text = bytes(fields[4:4 + length]).decode("utf-8")
            fields = fields[4 + length:]
            return text

        if tag in (7, 8, 9):
            mode, count = MODES[fields[0]], fields[1]
            fields = fields[2:]
            body = field()
            citations = [[field(), field()] for _ in range(count)]
            if tag == 9:
                detail = field()
            if tag in (8, 9):
                count = fields[0]
                fields = fields[1:]
                activity = [struct.unpack_from("<BI", fields, i * 5) for i in range(count)]
                fields = fields[count * 5:]
        elif tag == 4:
            body = ""
        else:
            if tag == 2:
                code = struct.unpack_from("<H", fields)[0]
                fields = fields[2:]
            body = field()
            if tag == 5:
                citations = [[field(), field()]]
        if fields:
            raise RuntimeError("trailing Brain reply bytes")
        return {"id": request, "tag": tag, "code": code, "mode": mode, "text": body,
                "citations": citations, "activity": activity, "detail": detail,
                "request_bytes": len(content), "response_bytes": len(body.encode("utf-8")),
                "frame_bytes": len(response) + HEADER.size, "us": round(elapsed, 3)}

    def control(self, service, *command):
        key = {"index": "indexd", "memory": "memoryd", "memorydb": "memorydb", "brain": "braind"}[service]
        return subprocess.check_output(
            [Path(self.env["WISEOWL_HOST_PREBUILT_BIN"]) / f"wiseowl-{service}ctl", *command],
            env={**self.env, f"WISEOWL_{service.upper()}_SOCKET": self.sockets[key]},
            text=True, timeout=8)

    def settle(self, name):
        self.phase = name
        time.sleep(self.sample_time)
        return self.snapshot()

    def experiment(self, name, operation):
        before = self.snapshot()
        self.phase = name
        reply = operation()
        end = self.snapshot()
        settled = self.settle(name + "_settle")
        return {"before": before, "end": end, "settled": settled, "result": reply}


def verify(reply, fixture):
    _, mode, text, *documents = fixture
    return ((mode is None or reply["mode"] == mode)
            and text.casefold() in reply["text"].casefold()
            and (not documents or sorted(set(c[0] for c in reply["citations"])) == documents[0]))


def timed_case(stack, fixture, count):
    turns = [stack.submit(fixture[0]) for _ in range(count)]
    return {"latency_us": stats([r["us"] for r in turns]),
            "correct": sum(verify(r, fixture) for r in turns), "n": count,
            "first": turns[0], "last": turns[-1], "max_response_bytes": max(r["response_bytes"] for r in turns)}


def production(stack, fixtures, repetitions):
    turns = fixtures["turns"]
    out = {}
    out["memory_seed"] = stack.submit("/remember willow bench RAM = 11 GiB")
    regular = ("greeting", "identity", "logic", "procedure", "retrieval", "thinking_two",
               "thinking_three", "thinking_memory", "unsupported", "long")
    for key in regular:
        out[key] = stack.experiment(key, lambda: timed_case(stack, turns[key], repetitions))
    out["warm_idle"] = stack.settle("warm_idle")
    out["save_conflict"] = stack.submit("/remember willow bench RAM = 13 GiB")
    out["thinking_conflict"] = stack.experiment(
        "thinking_conflict", lambda: timed_case(stack, turns["thinking_conflict"], repetitions))
    out["forget_conflict"] = stack.submit("/forget willow bench RAM = 13 GiB")
    out["correct"] = stack.submit("/correct willow bench RAM = 11 GiB => willow bench RAM = 12 GiB")
    out["thinking_corrected"] = stack.experiment(
        "thinking_corrected", lambda: timed_case(stack, turns["thinking_corrected"], repetitions))
    out["forget"] = stack.submit("/forget willow bench")
    out["thinking_missing"] = stack.experiment(
        "thinking_missing", lambda: timed_case(stack, turns["thinking_missing"], repetitions))
    return out


def conversations(stack, fixtures):
    cycle = fixtures["conversation_cycle"]
    out, request_bytes, response_bytes, max_buffer, latencies = {}, 0, 0, 0, []
    stack.submit("/remember willow bench RAM = 11 GiB", conversation=21)
    checkpoints = fixtures["conversation_checkpoints"]
    for index in range(checkpoints[-1] // 2):
        stack.phase = "conversation"
        turn = cycle[index % len(cycle)]
        if turn == "arithmetic":
            turn = f"{index} + {index % 17}"
        reply = stack.submit(turn, conversation=22)
        request_bytes += reply["request_bytes"]
        response_bytes += reply["response_bytes"]
        max_buffer = max(max_buffer, reply["frame_bytes"])
        latencies.append(reply["us"])
        messages = 2 * (index + 1)
        if messages in checkpoints:
            storage = size(stack.profile / "state")
            out[str(messages)] = {"requests": index + 1, "messages": messages,
                                  "request_utf8_bytes": request_bytes, "response_utf8_bytes": response_bytes,
                                  "max_frame_bytes": max_buffer, "latency_us": stats(latencies),
                                  "settled": stack.settle(f"conversation_{messages}_settle"),
                                  "state": storage}
            latencies.clear()
    premise = stack.submit(fixtures["turns"]["thinking_memory"][0], conversation=22)
    out["early_premise_reacquired"] = verify(premise, fixtures["turns"]["thinking_memory"])
    stack.submit("/forget willow bench", conversation=22)
    return out


def concurrency(stack, fixtures, repetitions):
    out = {}
    for count in fixtures["concurrency"]:
        def execute():
            results = []
            fixture = fixtures["turns"]["thinking_three"]
            with ThreadPoolExecutor(max_workers=count) as workers:
                for _ in range(repetitions):
                    barrier = threading.Barrier(count)
                    jobs = [workers.submit(stack.submit, fixture[0], 50 + i, barrier)
                            for i in range(count)]
                    results.extend(job.result() for job in jobs)
            return {"n": len(results), "latency_us": stats([r["us"] for r in results]),
                    "correct": sum(verify(r, fixture) for r in results),
                    "busy": sum(r["code"] == 429 for r in results),
                    "other": sum(r["code"] != 429 and not verify(r, fixture) for r in results)}
        out[str(count)] = stack.experiment(f"concurrent_{count}", execute)
    return out


def failures(stack, fixtures):
    fixture = fixtures["turns"]["thinking_three"]
    index = stack.pids["indexd"]
    def cancel():
        os.kill(index, signal.SIGSTOP)
        try:
            request = stack.submit(fixture[0], conversation=100, disconnect_delay=0.08)
        finally:
            os.kill(index, signal.SIGCONT)
        time.sleep(0.2)
        return {"request_id": request, "next_request_correct": verify(stack.submit(fixture[0]), fixture)}
    def outage():
        os.kill(index, signal.SIGTERM)
        deadline = time.monotonic() + 5
        while Path(stack.sockets["indexd"]).exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        return timed_case(stack, fixtures["turns"]["outage"], 1)
    return {"cancel": stack.experiment("cancel", cancel), "outage": stack.experiment("outage", outage)}


def synth_queries(stack, fixtures, count):
    expected = [0, min(17, count - 4), count - 4]
    paths = dict(re.findall(r"^source_id=(\d+) .* path=(.*)$", stack.control("index", "sources"), re.M))
    def queries():
        results = []
        for i in expected:
            query = f"waypost{i:06d}"
            start = time.perf_counter_ns()
            output = stack.control("index", "search", query)
            latency = (time.perf_counter_ns() - start) / 1000
            hit = re.search(r"^  memory_id=\d+ source_id=Some\((\d+)\)", output, re.M)
            path = paths.get(hit[1], "") if hit else ""
            if hit and not path:
                details = stack.control("index", "inspect", hit[1])
                match = re.search(r"^source_id=\d+ path=(.*?) state=", details, re.M)
                path = match[1] if match else ""
            results.append({"query": query, "top_hit": path, "correct": path.endswith(f"/{query}.md"),
                            "command_round_trip_us": round(latency, 3)})
        return {"retrieval": results, "thinking": timed_case(stack, fixtures["turns"]["thinking_three"], 12)}
    return stack.experiment("synthetic_query", queries)


def sustained(stack, fixtures, seconds):
    cases = [fixtures["turns"][name] for name in
             ("greeting", "identity", "logic", "procedure", "retrieval", "thinking_three")]
    history = []
    start = time.monotonic()
    for window in range(3):
        stack.phase = f"sustained_{window + 1}"
        timings = []
        correct = 0
        deadline = start + (window + 1) * seconds / 3
        for case in itertools.cycle(cases):
            reply = stack.submit(case[0], conversation=102)
            timings.append(reply["us"])
            correct += verify(reply, case)
            if time.monotonic() >= deadline:
                break
            time.sleep(0.025)
        history.append({"latency_us": stats(timings), "correct": correct,
                        "settled": stack.settle(f"sustained_{window + 1}_settle")})
    return history


def work(profile, group, corpus, args, fixtures, label, workload, count=None):
    stack = Stack(profile, group, corpus, args, label, ui=workload == "gui")
    out = {}
    try:
        out["startup_ms"] = stack.wait_ready()
        if out["startup_ms"] is not None:
            out["cold_idle"] = stack.settle("cold_idle")
            if workload == "production":
                out["turns"] = production(stack, fixtures, args.repetitions)
                out["conversation"] = conversations(stack, fixtures)
                out["concurrency"] = concurrency(stack, fixtures, args.repetitions)
                out["sustained"] = sustained(stack, fixtures, args.sustained_seconds)
                out["post_workload"] = stack.settle("post_workload")
                out["failures"] = failures(stack, fixtures)
                out["durable_witness"] = stack.submit("/remember owl qualification witness RAM = 4 GiB")
            elif workload == "reopen":
                out["durable_witness"] = stack.submit("/recall owl qualification witness")
            elif workload == "synthetic":
                out["queries"] = synth_queries(stack, fixtures, count)
            elif workload == "gui":
                if args.hyprland_gui:
                    out["gui"] = exercise(stack, fixtures, process)
                else:
                    out["gui_settled"] = stack.settle("gui_settled")
        out["disk"] = size(profile / "state")
        out["mtm_rows"] = mtm_rows(profile)
    finally:
        stack.close()

    log = stack.logpath.read_text()
    out["exit_code"] = stack.launcher.returncode
    out["cgroup_final"] = cgroup_values(group)
    out["trace"] = {name: [json.loads(line[len(name) + 1:]) for line in log.splitlines()
                           if line.startswith(name + " ")]
                    for name in ("guidance_turn", "grounded_thinking", "thinking_turn")}
    out["sample_columns"] = ["elapsed_ms", "phase", "pss_kib", "processes", "cgroup_bytes", "cgroup_anon_bytes", "cgroup_file_bytes"]
    out["samples"] = stack.samples
    found = re.search(r"qualified documents=(\d+) chunks=(\d+) generations=(\d+) unchanged=(\d+)", log)
    out["index"] = dict(zip(("documents", "chunks", "generations", "unchanged"), map(int, found.groups()))) if found else None
    out["index_ready_ms"] = next((float(value) for value in re.findall(r"^indexd ready in (\S+) ms", log, re.M)), None)
    if out["startup_ms"] is None:
        out["startup_failure"] = log.splitlines()[-10:]
    return out


def save(path, data):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
    temporary.replace(path)


def prepare(directory):
    directory.mkdir(mode=0o700)
    (directory / ".owl-context-02").touch()
    return directory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True, help="new directory for owned evidence and profiles")
    parser.add_argument("--interval-ms", type=float, default=5)
    parser.add_argument("--settle", type=float, default=0.35)
    parser.add_argument("--repetitions", type=int, default=16)
    parser.add_argument("--sustained-seconds", type=float, default=24)
    parser.add_argument("--gui", action="store_true")
    parser.add_argument("--only-gui", action="store_true")
    parser.add_argument("--hyprland-gui", action="store_true", help="drive the Console in a private nested Hyprland runtime")
    parser.add_argument("--memory-high-mib", type=int)
    parser.add_argument("--max-corpus-documents", type=int, default=10_000)
    args = parser.parse_args()
    args.bin = args.bin.resolve(strict=True)
    args.out = args.out.resolve()
    args.out.mkdir(mode=0o700)
    fixtures = json.loads(FIXTURES.read_text())
    path = args.out / "results.json"
    os_release = dict(line.split("=", 1) for line in Path("/etc/os-release").read_text().splitlines() if "=" in line)
    cpu = next(line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines() if line.startswith("model name"))
    available = shutil.disk_usage(args.out).free
    try:
        with socket.socket(socket.AF_INET):
            internet_sockets_blocked = False
    except OSError as error:
        if error.errno not in (errno.EPERM, errno.EACCES, errno.EAFNOSUPPORT):
            raise
        internet_sockets_blocked = True
    result = {"os_release": os_release, "kernel": os.uname().release, "cpu": cpu,
              "machine": os.uname().machine, "clock_ticks": os.sysconf("SC_CLK_TCK"),
              "page_bytes": os.sysconf("SC_PAGE_SIZE"), "glibc": os.confstr("CS_GNU_LIBC_VERSION"),
              "git_head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
              "build_bins": {p.name: digest(p) for p in sorted(args.bin.iterdir()) if p.is_file() and p.name in (
                  "wiseowl", "wiseowl-braind", "wiseowl-brainctl", "wiseowl-indexd", "wiseowl-indexctl",
                  "wiseowl-memoryd", "wiseowl-memoryctl", "wiseowl-memorydb", "wiseowl-memorydbctl")},
              "accounting": {"interval_ms": args.interval_ms, "settle_seconds": args.settle,
                             "repetitions": args.repetitions, "uid": os.getuid(), "memory_high_mib": args.memory_high_mib,
                             "sustained_seconds": args.sustained_seconds,
                             "inet_socket_creation_blocked": internet_sockets_blocked},
              "workloads_sha256": digest(FIXTURES), "generator_sha256": digest(Path(__file__).with_name("corpus.py")),
              "qualified_corpus_files": {str(p.relative_to(CORPUS)): digest(p) for p in sorted(CORPUS.rglob("*")) if p.is_file()},
              "budgets": {"available_bytes": available, "keep_free_bytes": 4 * 1024**3,
                          "corpus_estimate_bytes_per_document": 8192, "generation_seconds": 60,
                          "startup_observation_seconds": 35,
                          "max_corpus_documents": args.max_corpus_documents},
              "runs": {}}

    def run(label, profile, corpus, workload, count=None):
        print(f"{label}...", flush=True)
        with isolated_group("owl-" + label, (args.memory_high_mib or 0) * 1024**2) as group:
            run_result = work(profile, group, corpus, args, fixtures, label, workload, count)
        result["runs"][label] = run_result
        save(path, result)
        return run_result

    if not args.only_gui:
        profile = prepare(args.out / "production")
        first = run("production", profile, CORPUS, "production")
        if first["startup_ms"] is None:
            raise RuntimeError("production stack did not start")
        run("production-reopen", profile, CORPUS, "reopen")
        if not args.memory_high_mib:
            for count in fixtures["corpora"]:
                if count > args.max_corpus_documents:
                    break
                if shutil.disk_usage(args.out).free - count * 8192 < 4 * 1024**3:
                    break
                corpus = args.out / f"corpus-{count}"
                subprocess.run([sys.executable, __file__, "--generate", str(corpus), str(count)],
                               check=True, timeout=60)
                profile = prepare(args.out / f"scale-{count}")
                measured = run(f"scale-{count}", profile, corpus, "synthetic", count)
                if measured["startup_ms"] is not None:
                    run(f"reopen-{count}", profile, corpus, "synthetic", count)
    if args.gui or args.only_gui:
        run("gui", prepare(args.out / "workspace"), CORPUS, "gui")

if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--generate":
        generate(Path(sys.argv[2]), int(sys.argv[3]), CORPUS)
    else:
        main()
