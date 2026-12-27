#!/usr/bin/env python3
"""Condense benchmark runs while keeping per-service and cgroup measurements."""
import argparse
import hashlib
import json
from pathlib import Path


def load(path):
    return json.loads(path.read_text())


def resident(record):
    if record is None:
        return None
    fields = ("pss_kib", "uss_kib", "threads", "fds", "count", "processes", "cgroup", "elapsed_ms")
    result = {key: record[key] for key in fields}
    if record["cgroup"]:
        group = record["cgroup"]
        metrics = ("anon", "file", "kernel", "shmem", "file_mapped", "sock", "pgfault", "pgmajfault")
        result["cgroup"] = {key: value for key, value in group.items() if key != "memory.stat"}
        result["cgroup"]["memory.stat"] = {
            key: value for key, value in group.get("memory.stat", {}).items() if key in metrics}
    return result


def peak(samples, name=None):
    rows = [row for row in samples if name is None or row[1] == name]
    resident_samples = [row[2] for row in rows]
    group_samples = [row[4] for row in rows if row[4] is not None]
    return {"samples": len(rows),
            "pss_kib": max(resident_samples, default=None),
            "cgroup_bytes": max(group_samples, default=None)}


def phase(raw, workload, name):
    def point(sample):
        return {key: sample[key] for key in ("elapsed_ms", "pss_kib", "uss_kib", "count", "threads", "fds")}

    return {"before": point(workload["before"]),
            "immediate": point(workload["end"]),
            "settled": resident(workload.get("settled")),
            "sampled_peak": peak(raw["samples"], name),
            "result": workload["result"]}


def condense(run):
    traces = run["trace"]
    guidance = traces["guidance_turn"]
    grounded = traces["grounded_thinking"]
    idle = run.get("cold_idle")
    records = {
        "startup_ms": run["startup_ms"],
        "index_ready_ms": run["index_ready_ms"],
        "index": run["index"],
        "disk": run["disk"],
        "mtm_rows": run["mtm_rows"],
        "exit_code": run["exit_code"],
        "sampled_peak": peak(run["samples"]),
        "startup_sampled_peak": peak(run["samples"], "startup"),
        "cold_idle": resident(idle),
        "cgroup_final": run["cgroup_final"],
        "guidance_records": len(guidance),
        "model_count_records": sum("model_calls" in turn for turn in guidance),
        "model_invocations": sum(turn.get("model_calls", 0) for turn in guidance),
        "model_frames": sum(turn.get("mode") == "Generative" for turn in guidance),
        "proofs": {
            "n": len(grounded),
            "max_items": max((turn["retained_items"] for turn in grounded), default=None),
            "max_logged_bytes": max((turn["retained_bytes"] for turn in grounded), default=None),
            "max_items_after_cleanup": max((turn["context_items_after_cleanup"] for turn in grounded), default=None),
            "max_pins_after_cleanup": max((turn["context_pins_after_cleanup"] for turn in grounded), default=None),
        },
    }
    if idle and idle["cgroup"]:
        records["idle_membership_matches"] = sorted(p["pid"] for p in idle["processes"].values()) == idle["cgroup"]["cgroup.procs"]
    if "startup_failure" in run:
        records["startup_failure"] = run["startup_failure"]
    if "queries" in run:
        records["queries"] = phase(run, run["queries"], "synthetic_query")
    if "gui" in run:
        records["gui"] = run["gui"]
    if "durable_witness" in run:
        records["durable_witness"] = run["durable_witness"]
    if "turns" in run:
        records["turns"] = {name: phase(run, trial, name) if "result" in trial else trial
                            for name, trial in run["turns"].items()}
        records["conversation"] = run["conversation"]
        records["concurrency"] = {name: phase(run, trial, f"concurrent_{name}")
                                  for name, trial in run["concurrency"].items()}
        records["sustained"] = run["sustained"]
        records["post_workload"] = resident(run["post_workload"])
        records["failures"] = {name: phase(run, trial, name) for name, trial in run["failures"].items()}
        cancel = run["failures"]["cancel"]["result"]["request_id"]
        records["cancellation_trace"] = [turn for turn in guidance if turn["request_id"] == cancel]
        records["thinking_sample_series"] = [row for row in run["samples"] if row[1] in (
            "thinking_two", "thinking_two_settle", "thinking_three", "thinking_three_settle")]
        records["sample_columns"] = run["sample_columns"]
        for name in ("retrieval", "thinking_two", "thinking_three", "thinking_memory"):
            request_id = run["turns"][name]["result"]["first"]["id"]
            records.setdefault("sample_route_traces", {})[name] = {
                "guidance": [turn for turn in guidance if turn["request_id"] == request_id],
                "proof": [turn for turn in grounded if turn["request_id"] == request_id]}
    return records


def artifact(path):
    data = load(path)
    with path.open("rb") as stream:
        raw = hashlib.file_digest(stream, "sha256").hexdigest()
    data["raw_results_sha256"] = raw
    data["runs"] = {name: condense(run) for name, run in data["runs"].items()}
    return data


def comparison(baseline, changed, baseline_gui, changed_gui):
    def row(left, right):
        return {"baseline": left, "optimization_trial": right,
                "change": round(right - left, 3) if left is not None and right is not None else None}

    a, b = [v["runs"]["production"] for v in (baseline, changed)]
    output = {
        "headless_idle_pss_kib": row(a["cold_idle"]["pss_kib"], b["cold_idle"]["pss_kib"]),
        "headless_sampled_peak_pss_kib": row(a["sampled_peak"]["pss_kib"], b["sampled_peak"]["pss_kib"]),
        "headless_kernel_cgroup_peak_bytes": row(
            (a["cgroup_final"] or {}).get("memory.peak"), (b["cgroup_final"] or {}).get("memory.peak")),
        "conversation_1000_settled_pss_kib": row(
            a["conversation"]["1000"]["settled"]["pss_kib"], b["conversation"]["1000"]["settled"]["pss_kib"]),
        "synthetic_64_query_sampled_peak_pss_kib": row(*[
            v["runs"]["scale-64"]["queries"]["sampled_peak"]["pss_kib"] for v in (baseline, changed)]),
        "synthetic_retrieval_accuracy": row(*[
            sum(hit["correct"] for hit in v["runs"]["scale-64"]["queries"]["result"]["retrieval"])
            for v in (baseline, changed)]),
    }
    if baseline_gui and changed_gui:
        ga, gb = [v["runs"]["gui"] for v in (baseline_gui, changed_gui)]
        output["workspace_idle_pss_kib"] = row(ga["cold_idle"]["pss_kib"], gb["cold_idle"]["pss_kib"])
        output["workspace_1000_pss_kib"] = row(*[
            v["gui"]["checkpoints"]["1000"]["settled"]["pss_kib"] for v in (ga, gb)])
    for name in ("logic", "retrieval", "thinking_three"):
        output[name + "_median_us"] = row(*[
            v["turns"][name]["result"]["latency_us"]["median"] for v in (a, b)])
    output["three_source_reasoning_correct"] = row(*[
        v["turns"]["thinking_three"]["result"]["correct"] for v in (a, b)])
    output["repeat_answer_matches"] = {
        name: all(a["turns"][name]["result"]["first"][key] == b["turns"][name]["result"]["first"][key]
                  for key in ("tag", "mode", "text", "citations", "detail"))
        for name, trial in a["turns"].items() if "result" in trial}
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--trial", type=Path, required=True)
    parser.add_argument("--baseline-gui", type=Path)
    parser.add_argument("--trial-gui", type=Path)
    parser.add_argument("--pressure", type=Path)
    parser.add_argument("--gates", type=Path, help="qualification decisions and compile/regression evidence")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    base, trial = artifact(args.baseline), artifact(args.trial)
    base_gui = artifact(args.baseline_gui) if args.baseline_gui else None
    trial_gui = artifact(args.trial_gui) if args.trial_gui else None
    output = {"milestone": "OWL-CONTEXT-02", "baseline": base, "optimization_trial": trial,
              "gui_baseline": base_gui, "gui_optimization_trial": trial_gui,
              "pressure": artifact(args.pressure) if args.pressure else None,
              "comparison": comparison(base, trial, base_gui, trial_gui),
              "qualification": load(args.gates) if args.gates else None}
    args.out.write_text(json.dumps(output, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
