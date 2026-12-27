#!/usr/bin/env python3
"""Publish evaluation records and plot measured qualification checkpoints."""
import argparse
from collections import Counter, defaultdict
import gzip
import hashlib
import json
from pathlib import Path
import re
import shutil


FILES = {
    "arch-live": "arch-live-final/qualification.json",
    "arch-knowledge": "arch-knowledge-reviewed/knowledge.json",
    "arch-premise-order": "arch-premise-order/premise-order.json",
    "arch-scale": "arch-scale/results.json",
    "arch-gui-history": "arch-gui/results.json",
    "arch-gui-controls": "arch-controls-final/visual.json",
    "mixed-service-group": "mixed-service-group/qualification.json",
    "mixed-hosted": "hosted-tests.log",
    "arch-hosted-contracts": "arch-hosted-gui-contracts-reviewed.log",
    "mixed-matched-procedure": "live-thinking.json",
    "mixed-grounded": "live-grounded.json",
    "mixed-refinement-initial": "live-index.log",
    "mixed-refinement-independent": "live-index-independent.log",
    "native-freestanding": "native-freestanding.log",
    "native-console": "native-console.log",
    "native-std": "native-std.log",
    "source-sha256": "source-sha256.txt",
    "source-drift": "source-drift.json",
    "build-environment": "build-environment.txt",
    "arch-endurance-a": "arch-endurance-a/endurance.json",
    "arch-endurance-b": "arch-endurance-b/endurance.json",
    "arch-endurance-b-initial-startup": "arch-endurance-b-startup-failed.log",
    "arch-endurance-b-initial-services": "arch-endurance-b-startup-services.log",
    "arch-endurance-b-initial-events": "arch-endurance-b-startup-services.events",
    "arch-endurance-b-enospc": "arch-endurance-b-enospc.log",
    "arch-endurance-b-enospc-services": "arch-endurance-b-enospc-services.log",
    "arch-endurance-b-enospc-attempt": "arch-endurance-b-enospc/endurance.json",
    "endurance-storage-pressure": "endurance-storage-pressure.txt",
    "arch-endurance-c": "arch-endurance-c/endurance.json",
    "arch-endurance-smoke-b": "arch-smoke-b/endurance.json",
}
GOVERNED_GATES = {
    "host_lifecycle": "PASS",
    "independent_no_model": "PASS",
    "conversation_language_coverage": "PARTIAL",
    "qualified_ingestion_and_revisions": "PASS",
    "retrieval_accuracy": "PARTIAL",
    "general_semantic_graph": "NOT_RUN",
    "exact_arithmetic_logic_and_procedures": "PASS",
    "reviewed_grounded_reasoning": "PASS",
    "general_grounded_reasoning": "PARTIAL",
    "live_personal_memory_single_uid": "PASS",
    "cross_uid_socket_dac": "PASS",
    "shared_multi_tenant_memory": "NOT_RUN",
    "request_context_use_and_settlement": "PASS",
    "live_context_coverage": "PARTIAL",
    "database_and_index_recovery": "PASS",
    "capacity_beyond_64_documents": "BLOCKED",
    "gui_workflow_and_transport": "PARTIAL",
    "stock_arch_workstation": "BLOCKED",
    "protected_native_runtime": "NOT_RUN",
}
COLORS = ("#367d73", "#ca8d30", "#5794b6", "#a74449", "#956985", "#9099a0")


def load(root, key):
    return json.loads((root / FILES[key]).read_text())


def compact_environment(full):
    return {key: value for key, value in full.items() if key != "network_namespace"}


def compact_resources(snapshot):
    keys = ("pss_kib", "uss_kib", "threads", "fds", "count", "cgroup", "state_storage",
            "container_cgroup_including_observer")
    return {key: snapshot[key] for key in keys if key in snapshot} | {
        "processes": snapshot["processes"],
    }


def endurance_summary(root, name):
    key = f"arch-endurance-{name.lower()}"
    if not (root / FILES[key]).exists():
        return {"stage": name, "status": "NOT_RUN"}
    stage = load(root, key)
    points = stage["checkpoints"]
    final = points[-1] if points else {}
    rows = []
    previous_seconds, previous_ticks = 0, 0
    hz = stage["environment"]["clock_ticks_per_second"]
    for point in points:
        resource = point["resources"]
        elapsed = point["elapsed_seconds"]
        ticks = point["cpu_ticks_since_start"]
        rows.append({
            "seconds": elapsed, "requests": point["completed_total"],
            "pss_kib": resource["pss_kib"], "fds": resource["fds"], "threads": resource["threads"],
            "anonymous_pss_kib": sum(proc["rollup_kib"].get("Pss_Anon", 0)
                                     for proc in resource["processes"].values()),
            "file_pss_kib": sum(proc["rollup_kib"].get("Pss_File", 0)
                                for proc in resource["processes"].values()),
            "swap_pss_kib": sum(proc["rollup_kib"].get("SwapPss", 0)
                                for proc in resource["processes"].values()),
            "container_cgroup_including_observer": resource.get("container_cgroup_including_observer"),
            "cpu_percent_of_one_cpu": 100 * (ticks - previous_ticks) / (elapsed - previous_seconds) / hz,
            "model_calls_total": point["model_calls_total"], "verification_total": point["verification_total"],
            "state_apparent_bytes": resource["state_storage"]["apparent_bytes"],
            "context": {k: v for k, v in point["trace"].items() if "grounded" in k},
        })
        previous_seconds, previous_ticks = elapsed, ticks
    return {"stage": name, "status": stage["status"], "required_seconds": stage["required_seconds"],
            "elapsed_seconds": stage.get("elapsed_seconds", final.get("elapsed_seconds")),
            "completed": stage.get("completed", final.get("completed_total")),
            "model_calls": stage.get("model_calls", final.get("model_calls_total")),
            "verification": final.get("verification_total"),
            "profile_storage": "tmpfs" if (root / f"arch-endurance-{name.lower()}").is_symlink() else "workspace filesystem",
            "gap_free_within_this_stage": stage["uninterrupted_session"], "checkpoints": rows}


def review_citations(corpus, scenarios):
    sources = {}
    for line in (corpus / "qualification.tsv").read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        document, path, status = line.split("\t")
        if status in ("qualified", "qualified_with_warnings"):
            content = (corpus / path).read_bytes()
            headings = set(re.findall(r"^#{1,6}\s+(.+)$", content.decode(), re.M))
            sources[document] = (headings, hashlib.sha256(content).hexdigest())
    citation_count = proof_sources = 0
    mismatches = []
    for scenario in scenarios:
        case_id = scenario["case"]["id"]
        for document, section in scenario["reply"].get("citations", []):
            citation_count += 1
            if document not in sources or section.rsplit("/", 1)[-1] not in sources[document][0]:
                mismatches.append({"case": case_id, "document": document, "section": section})
        proof = scenario["actual_trace"].get("grounded_thinking", {})
        for node in proof.get("proof", []):
            for source in node.get("sources", []):
                proof_sources += 1
                document = source["document"]
                if document not in sources or source["source_digest"] != sources[document][1]:
                    mismatches.append({"case": case_id, "document": document, "check": "source_digest"})
    return {"citations_resolved": citation_count, "proof_source_digests_checked": proof_sources,
            "mismatches": mismatches}


def summarize(root):
    live, knowledge, scale, history, visual, mixed, learning, proofs = (
        load(root, key) for key in ("arch-live", "arch-knowledge", "arch-scale", "arch-gui-history",
                                    "arch-gui-controls", "mixed-service-group",
                                    "mixed-matched-procedure", "mixed-grounded"))
    production = live["runs"]["production"]
    historical = history["runs"]["gui"]
    visual_checks = visual["verification"]
    categories = defaultdict(Counter)
    scenarios = []
    for name, run in live["runs"].items():
        for case in run["cases"]:
            categories[case["case"]["category"]][case["verification"]] += 1
            scenarios.append({"run": name, **case})
    premise = load(root, "arch-premise-order")
    for record in premise["cases"]:
        categories["explicit_implication_randomized"][record["verification"]] += 1
    stats = knowledge["production_ranking"]["stdout"]
    ranking = re.search(
        r"recall@1=(\d+)/(\d+) recall@5=(\d+)/(\d+) mrr=([\d.]+) no_result=(\d+)/(\d+) "
        r"median_us=(\d+) p95_us=(\d+)", stats)
    values = list(map(int, (*ranking.groups()[:4], *ranking.groups()[5:])))
    aliases = [line.split("\t")[1:] for line in stats.splitlines() if line.startswith("alias\t")]
    qualified_path = root / FILES["arch-scale"]
    corpus = {}
    for name, run in scale["runs"].items():
        corpus[name] = {key: run.get(key) for key in (
            "startup_ms", "index", "index_ready_ms", "disk", "startup_failure")}
        corpus[name]["cold_idle_pss_kib"] = run.get("cold_idle", {}).get("pss_kib")
        corpus[name]["sampled_peak_pss_kib"] = max(sample[2] for sample in run["samples"])
        if "queries" in run:
            corpus[name]["queries"] = run["queries"]["result"]
    conversations = {
        label: {length: {
            "pss_kib": row["settled"]["pss_kib"], "threads": row["settled"]["threads"],
            "fds": row["settled"]["fds"],
            "requests": row.get("requests", row.get("requests_observed")),
            "submitted_utf8_bytes": row.get("request_utf8_bytes", row.get("submitted_utf8_bytes")),
            "returned_utf8_bytes": row.get("response_utf8_bytes"),
        } for length, row in run.items() if length.isdigit()}
        for label, run in (("headless", scale["runs"]["production"]["conversation"]),
                           ("graphical", historical["gui"]["checkpoints"]))
    }
    hosted = [tuple(map(int, counts)) for counts in re.findall(
        r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored",
        (root / FILES["mixed-hosted"]).read_text())]
    hosted_totals = dict(zip(("passed", "failed", "ignored"), map(sum, zip(*hosted))))
    native = {case: ("PASS" if (root / f"native-{case}.exit").read_text().strip() == "0" else "FAIL")
              for case in ("freestanding", "console", "std")}
    attempt_failures = []
    if (root / FILES["arch-endurance-b-initial-services"]).exists():
        attempt_failures.append({"stage": "B", "attempt": 1, "status": "BLOCKED", "completed": 0,
                                 "detail": "Index readiness timed out before the workload"})
    if (root / FILES["arch-endurance-b-enospc-services"]).exists():
        attempt_failures.append({"stage": "B", "attempt": 2, "status": "FAIL",
                                 "detail": "Brain aborted on ENOSPC from stderr during the workload",
                                 "elapsed_seconds": load(root, "arch-endurance-b-enospc-attempt").get("elapsed_seconds"),
                                 "valid_completed_checkpoints": 0})
    corpus_root = root / "pinned-corpus"
    if not corpus_root.is_dir():
        corpus_root = Path(__file__).resolve().parents[2] / "docs/wiseowl/informations"
    citation_audit = review_citations(corpus_root, scenarios)
    gates = GOVERNED_GATES.copy()
    if any(not entry["matches_artifact"] for run in live["runs"].values()
           for entry in run["executable_identity"].values()):
        gates["host_lifecycle"] = "FAIL"
    if (any(run["trace_summary"]["model_calls"] for run in live["runs"].values())
            or visual["trace_summary"]["model_calls"]
            or any(row.get("model_calls", 0) for row in historical["trace"]["guidance_turn"])):
        gates["independent_no_model"] = "FAIL"
    gates["admitted_source_citation_identity"] = knowledge["malformed_header"]["status"]
    if not all(knowledge["revision_assertions"].values()):
        gates["qualified_ingestion_and_revisions"] = "FAIL"
    if knowledge["interrupted_ingestion"]["status"] != "PASS":
        gates["database_and_index_recovery"] = knowledge["interrupted_ingestion"]["status"]
    if citation_audit["mismatches"]:
        gates["reviewed_grounded_reasoning"] = "FAIL"
    if production["trace_summary"]["max_pins_after_grounded_cleanup"] != 0:
        gates["request_context_use_and_settlement"] = "FAIL"
    if not production["parallel_memory"]["correct"]:
        gates["live_personal_memory_single_uid"] = "FAIL"
    if not all(row["permission_denied"] for row in knowledge["revisions"][0]["unauthorized_peer"]["sockets"].values()):
        gates["cross_uid_socket_dac"] = "FAIL"
    return {
        "milestone": "OWL-QUALIFICATION-01", "schema_version": 1,
        "status": {"linux": "PARTIAL", "arch_userspace": "PARTIAL", "stock_arch_workstation": "BLOCKED",
                   "native_compatibility": "PASS" if all(value == "PASS" for value in native.values()) else "FAIL",
                   "native_runtime": "NOT_RUN"},
        "gates": gates, "native_compilation": native,
        "evidence_directory": "OWL-QUALIFICATION-01",
        "architecture_revision": scale["git_head"], "execution": compact_environment(live["environment"]),
        "source_changed_after_build": load(root, "source-drift") if (root / FILES["source-drift"]).exists() else [],
        "executable_identity": {name: data["executable_identity"] for name, data in live["runs"].items()}
        | {"arch-gui-controls": visual["executable_identity"]},
        "provider": {
            "arch_primary_and_reopens": {name: run["trace_summary"] for name, run in live["runs"].items()},
            "arch_gui_history": {
                "recorded_model_invocations": sum(row.get("model_calls", 0)
                                                  for row in historical["trace"]["guidance_turn"]),
                "countered_requests": sum("model_calls" in row
                                          for row in historical["trace"]["guidance_turn"]),
            },
            "arch_gui_controls": visual["trace_summary"],
            "mixed_grounded_rerun": proofs["model_invocations"],
            "notes": "Memory and admission-only paths can bypass Guidance counters. All Arch workloads use no network devices except loopback and no configured provider.",
        },
        "research_scope": {"graph_revision": None, "graph_scale_cases": "NOT_RUN",
                           "graph_explanation": "No general semantic graph or persistent relationship service was found.",
                           "qualified_loader_document_ceiling": 64},
        "held_out_and_lifecycle_cases_by_category": categories,
        "scenarios": scenarios,
        "citation_provenance_audit": citation_audit,
        "randomized_explicit_premises": {
            "seed": premise["seed"],
            "counts": Counter(record["verification"] for record in premise["cases"]),
            "trace_summary": premise["trace_summary"],
        },
        "retrieval": {
            "fixture": "OWL-KNOWLEDGE-02-evaluation.tsv",
            "recall_at_1": {"hits": values[0], "positive_cases": values[1], "fraction": values[0] / values[1]},
            "recall_at_5": {"hits": values[2], "positive_cases": values[3], "fraction": values[2] / values[3]},
            "mrr_at_5": float(ranking[5]),
            "negative_no_hit": {"no_hit": values[4], "negative_cases": values[5]},
            "raw_index_uds_us": {"median": values[6], "p95": values[7]},
            "aliases": [{"split": row[0], "category": row[1], "query": row[2],
                         "expected_source": row[3], "rank": int(row[4]), "hit_count": int(row[5]),
                         "microseconds": int(row[6])} for row in aliases],
        },
        "knowledge_durability": {k: knowledge[k] for k in ("revision_assertions", "interrupted_ingestion")},
        "admitted_source_citation_identity": knowledge["malformed_header"],
        "access_control": knowledge["revisions"][0]["unauthorized_peer"],
        "resources": {
            "arch_headless_idle": compact_resources(production["resources"]["idle"]),
            "arch_headless_fresh": compact_resources(production["resources"]["cold"]),
            "arch_headless_post_workload": compact_resources(production["resources"]["post_workload"]),
            "arch_gui_initial": compact_resources(historical["cold_idle"]),
            "arch_gui_control_surface": compact_resources(visual_checks["idle_processes"]),
            "arch_nested_compositor_initial": historical["gui"]["compositor_before"],
            "arch_headless_idle_cpu": {k: production["resources"][k] for k in ("idle_cpu_ticks", "idle_seconds")},
            "arch_headless_peak_sampled_pss_kib": max(row[2] for row in production["resource_timeline"]),
            "arch_gui_peak_sampled_pss_kib": max(row[2] for row in historical["samples"]),
            "mixed_true_service_group": {k: compact_resources(mixed["runs"]["production"]["resources"][k])
                                         for k in ("cold", "idle", "post_workload")},
            "arch_readiness_ms": {"fresh": production["startup_ms"],
                                  "reopen": live["runs"]["reopen"]["startup_ms"],
                                  "gui_stack": historical["startup_ms"],
                                  "gui_surface_observed": visual_checks["presentation_ms_since_launch"]},
            "arch_warm_idle_pss_kib": live["runs"]["reopen"]["idle"]["pss_kib"],
        },
        "performance_by_case": {label: {k: v for k, v in row.items()
                                        if k not in ("before", "after", "samples_us", "representative")}
                                for label, row in production["performance"].items()},
        "matched_pure_procedure_mixed_linux": learning["matched"],
        "procedure_lifecycle_mixed_linux": learning["learning"],
        "concurrency": {width: {k: v for k, v in row.items() if k != "attempts"}
                        for width, row in production["concurrency"].items()},
        "cancellation": production["cancellation"],
        "parallel_memory": production["parallel_memory"],
        "service_faults": production["faults"],
        "corpus_scaling": corpus, "conversation_scaling": conversations,
        "gui": {k: v for k, v in visual_checks.items() if not k.endswith("processes")},
        "transport_and_hosted": {"arch_selected_contracts_exit": int(
            (root / "arch-hosted-gui-contracts-reviewed.exit").read_text()),
            "hosted_release_totals": hosted_totals},
        "endurance": {key: endurance_summary(root, key) for key in ("A", "B", "C")},
        "endurance_attempt_failures": attempt_failures,
        "source_raw_sha256": hashlib.sha256((root / FILES["source-sha256"]).read_bytes()).hexdigest(),
        "arch_scale_raw_sha256": hashlib.sha256(qualified_path.read_bytes()).hexdigest(),
    }


def pack(root, evidence, data):
    raw = evidence / "raw"
    raw.mkdir(exist_ok=True)
    for name, relative in FILES.items():
        path = root / relative
        if not path.exists():
            continue
        with path.open("rb") as source, (raw / f"{name}{path.suffix}.gz").open("wb") as target:
            with gzip.GzipFile(fileobj=target, mode="wb", filename="", mtime=0) as compressed:
                shutil.copyfileobj(source, compressed)
    for screenshot in ("multiline-response", "table-dark", "table-light", "proof-citations",
                       "proof-details", "long-response-latest", "long-response-scrolled", "service-failure"):
        path = root / f"arch-controls-final/workspace/{screenshot}.png"
        if path.exists():
            shutil.copyfile(path, evidence / f"{screenshot}.png")
    for screenshot in ("console", "diagnostics"):
        path = root / f"arch-gui/workspace/{screenshot}.png"
        shutil.copyfile(path, evidence / f"narrow-{screenshot}.png")
    lines = ["# Endurance stage status", "",
             "Each stage below is a separate uninterrupted attempt. A partial checkpoint is not a completed stage.", "",
             "| Stage | Gate | Observed seconds | Checked requests | Recorded model calls |",
             "| --- | --- | ---: | ---: | ---: |"]
    for name, stage in data["endurance"].items():
        seconds = stage.get("elapsed_seconds")
        observed = f"{seconds:.1f}" if seconds is not None else "—"
        lines.append(f"| {name} | {stage['status']} | {observed} | "
                     f"{stage.get('completed') if stage.get('completed') is not None else '—'} | "
                     f"{stage.get('model_calls') if stage.get('model_calls') is not None else '—'} |")
    (evidence / "endurance-status.md").write_text("\n".join(lines) + "\n")
    path = evidence.parent / "OWL-QUALIFICATION-01-results.json"
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False) + "\n")


def plots(evidence, data):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"font.family": "DejaVu Sans", "axes.spines.top": False,
                         "axes.spines.right": False, "font.size": 10,
                         "savefig.dpi": 160})

    def output(fig, name, title):
        fig.suptitle(title, x=0.07, ha="left", fontsize=15, fontweight="bold")
        fig.tight_layout(rect=(0.02, 0.02, 0.99, 0.93))
        fig.savefig(evidence / (name + ".png"), facecolor="white")
        plt.close(fig)

    expected_verdicts = ("correct_completed", "correct_conditional", "correct_abstention",
                         "missing_required_evidence", "incorrect", "observed_only")
    groups = data["held_out_and_lifecycle_cases_by_category"]
    observed_verdicts = set().union(*groups.values())
    verdicts = (*expected_verdicts, *sorted(observed_verdicts - set(expected_verdicts)))
    fig, axis = plt.subplots(figsize=(10.5, 5))
    names = sorted(groups)
    left = [0] * len(names)
    for index, verdict in enumerate(verdicts):
        color = COLORS[index % len(COLORS)]
        values = [groups[name].get(verdict, 0) for name in names]
        if any(values):
            axis.barh([name.replace("_", " ") for name in names], values, left=left, label=verdict.replace("_", " "), color=color)
            left = [before + new for before, new in zip(left, values)]
    axis.set_xlabel(f"Cases (n={sum(left)}, correctness checked against fixture facts and values)")
    axis.legend(loc="lower center", bbox_to_anchor=(0.52, -0.33), ncol=3, frameon=False)
    axis.invert_yaxis()
    output(fig, "correctness", "Arch userspace evaluation outcomes by category")

    fig, (memory, latency) = plt.subplots(1, 2, figsize=(12.5, 5.3), gridspec_kw={"width_ratios": [1, 1.65]})
    snapshots = [data["resources"][key] for key in (
        "arch_headless_fresh", "arch_gui_control_surface")]
    left = [0, 0]
    for name, color in zip(("memorydb", "memoryd", "indexd", "braind", "console"), COLORS):
        values = [row["processes"].get(name, {}).get("rollup_kib", {}).get("Pss", 0) / 1024
                  for row in snapshots]
        memory.barh(("Headless", "With Console"), values, left=left, color=color, label=name)
        left = [before + new for before, new in zip(left, values)]
    memory.set_xlabel("Combined process PSS (MiB), fresh profile")
    memory.legend(fontsize=8, loc="lower center", bbox_to_anchor=(0.52, -0.38), ncol=2, frameon=False)
    keys = ("hello", "precedence", "percent-procedure", "ownership", "os-alias", "sequential",
            "three-source", "recall")
    labels = ("Greeting", "Direct arithmetic", "Procedure", "Text synthesis", "Alias fallback",
              "Local Thinking", "Three-source Thinking", "Personal recall")
    rows = [data["performance_by_case"][key]["latency_us"] for key in keys]
    for field, marker, color in (("median", "o", COLORS[0]), ("p95", "s", COLORS[1]), ("p99", "^", COLORS[3])):
        latency.scatter([row[field] / 1000 for row in rows], labels, label=field, marker=marker, color=color)
    latency.set_xlabel("Unix socket reply latency (ms), n=120 per case")
    latency.legend(frameon=False, loc="lower right")
    latency.invert_yaxis()
    output(fig, "footprint-and-latency", "Independent Arch userspace stack")

    fig, (left_axis, right_axis) = plt.subplots(1, 2, figsize=(11, 4.5))
    scale = data["corpus_scaling"]
    corpus_keys = ("production", "scale-64")
    left_axis.bar(["48 production", "64 synthetic"],
                  [scale[k]["cold_idle_pss_kib"] / 1024 for k in corpus_keys],
                  color=[COLORS[0], COLORS[2]])
    left_axis.set_xlabel("Documents (one fresh profile per corpus)")
    left_axis.set_ylabel("Settled stack PSS (MiB)")
    for i, key in enumerate(corpus_keys):
        row = scale[key]
        left_axis.text(i, row["cold_idle_pss_kib"] / 1024 * 0.7,
                       f'{row["index"]["chunks"]} chunks', ha="center", color="white")
    for name, rows in data["conversation_scaling"].items():
        x = sorted(map(int, rows))
        right_axis.plot(x, [rows[str(v)]["pss_kib"] / 1024 for v in x], marker="o", label=name.title())
    right_axis.set_xscale("log")
    right_axis.set_xticks([10, 100, 500, 1000], ["10", "100", "500", "1,000"])
    right_axis.set_xlabel("Submitted and returned messages (one run each)")
    right_axis.set_ylabel("Settled stack PSS (MiB)")
    right_axis.legend(frameon=False)
    output(fig, "scalability", "Measured corpus and conversation checkpoints")

    fig, axis = plt.subplots(figsize=(8, 3.8))
    matched = data["matched_pure_procedure_mixed_linux"]
    for row, label in ((matched["before_uds_us"], "Thinking before activation"),
                       (matched["after_uds_us"], "Validated procedure after restart")):
        axis.scatter(row["median"], label, color=COLORS[0], marker="o",
                     label="Median" if label.startswith("Thinking") else None)
        axis.scatter(row["p95"], label, color=COLORS[1], marker="s",
                     label="p95" if label.startswith("Thinking") else None)
        axis.hlines(label, row["median"], row["p95"], color="#b9c3c4", zorder=0)
    axis.invert_yaxis()
    axis.set_xlim(left=0)
    axis.set_xlabel("Unix socket reply latency (µs), n=90 per phase")
    axis.legend(frameon=False, loc="lower right")
    output(fig, "thinking-and-procedure", "Matched sequential percentage workload · mixed Linux")

    for name, stage in data["endurance"].items():
        rows = stage.get("checkpoints", [])
        if not rows:
            continue
        fig, (memory, cpu, context) = plt.subplots(3, 1, figsize=(10, 7), sharex=True)
        x = [r["seconds"] / 60 for r in rows]
        memory.plot(x, [r["pss_kib"] / 1024 for r in rows], marker=".", color=COLORS[0], label="Resident PSS")
        memory.plot(x, [r["swap_pss_kib"] / 1024 for r in rows], marker=".", color=COLORS[2], label="Proportional swap")
        memory.set_ylabel("MiB")
        memory.legend(frameon=False, loc="upper right")
        cpu.plot(x, [row["cpu_percent_of_one_cpu"] for row in rows], marker=".", color=COLORS[3])
        cpu.set_ylabel("CPU (% of one CPU)")
        for key, label, style in (
            ("max_grounded_retained_items", "Peak retained items", "-"),
            ("max_items_after_grounded_cleanup", "Items after cleanup", "--"),
            ("max_pins_after_grounded_cleanup", "Pins after cleanup", ":"),
        ):
            context.plot(x, [row["context"].get(key) for row in rows], style, label=label, linewidth=2)
        context.set_ylabel("Scoped proof objects")
        context.set_xlabel("Monotonic elapsed time (minutes), checkpoints every minute")
        context.legend(frameon=False, ncol=3, loc="upper right")
        output(fig, f"endurance-{name.lower()}",
               f"Stage {name} · {stage['status']} · {stage['completed']:,} checked requests")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", required=True, type=Path)
    parser.add_argument("--docs", required=True, type=Path)
    parser.add_argument("--plots", action="store_true", help="generate PNGs with matplotlib")
    args = parser.parse_args()
    evidence = args.docs / "OWL-QUALIFICATION-01"
    evidence.mkdir(exist_ok=True)
    data = summarize(args.run)
    pack(args.run, evidence, data)
    if args.plots:
        plots(evidence, data)


if __name__ == "__main__":
    main()
