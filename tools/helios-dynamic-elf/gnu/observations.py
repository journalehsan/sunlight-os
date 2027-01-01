#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Summarize sequential SunApp serial traces. Check PTY output separately."""
import json
import math
import re
import statistics
import sys
from pathlib import Path


def observations(path):
    launches = []
    current = None
    samples = []
    snapshots = []
    failures = []
    for line in Path(path).read_text().splitlines():
        fields = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)\b", line)}
        if "[EXEC] authenticated acquisition error=" in line:
            failures.append(line)
        if "[VFS-EXEC]" in line:
            snapshots.append(dict(fields, allocated="] allocated " in line))
        if line.startswith("[DEV-MEM]"):
            samples.append(fields)
            if current is not None:
                for key in ("heap", "used", "private"):
                    current[key] = max(current.get(key, 0), fields[key])
        if "[EXEC] snapshot=" in line and ".sunapp/Program/" in line:
            name = line.split("/")[-1]
            if name.endswith(".so.2"):
                if current is not None:
                    current["interpreter_capacity"] = fields["loader_capacity"]
                continue
            current = dict(name=name, file=fields["snapshot"],
                           capacity=fields["loader_capacity"])
            if snapshots and snapshots[-1]["allocated"] and snapshots[-1]["size"] == fields["snapshot"]:
                current["vfs_heap"] = snapshots[-1]["heap"]
            launches.append(current)
        if current is None:
            continue
        if "[EXEC] acquired=" in line:
            key = "ld_ns" if line.endswith(".so.2") else "acquire_ns"
            current[key] = fields["elapsed_ns"]
            current[key.replace("_ns", "_heap")] = fields["heap"]
        if "[EXEC] pid=" in line and "plan_ns=" in line:
            for key in ("pid", "plan_ns", "map_ns", "free_pages"):
                current[key] = fields[key]
            current["map_heap"] = fields["heap"]
        if "[EXEC] released_pages=" in line:
            current["released_pages"] = fields["released_pages"]
            if "window_pages" in fields:
                current["window_pages"] = fields["window_pages"]
                current["new_tables"] = fields["new_tables"]
                current["staging_bytes"] = fields["released_pages"] * 4096
                current["zero_aliases"] = fields["window_pages"] - fields["released_pages"]
        if "[VFS-D2A] committed" in line and fields["pid"] == current.get("pid"):
            current["private_file_maps"] = current.get("private_file_maps", 0) + 1
        if line.startswith("[DEV-REAP]") and fields["pid"] == current.get("pid"):
            current["open_at_reap"] = fields["open"]
        if f"name='{current['name']}'" in line:
            if "process_mark_finished" in line and "reason=exit" in line:
                current["exit"] = fields.get("code")
            if "process_reaped" in line:
                current["reaped"] = fields["pid"]
                current["frames"] = fields["user_frames"]
                current["tables"] = fields["page_tables"]
                current = None
    summary = {}
    for name in sorted({item["name"] for item in launches}):
        rows = [item for item in launches if item["name"] == name]
        stats = {"opened": len(rows)}
        if any("window_pages" in row for row in rows):
            stats["new_table_pages"] = sum(row.get("new_tables", 0) for row in rows)
            stats["released_frames"] = sum(row.get("released_pages", 0) for row in rows)
        for key in ("acquire_ns", "ld_ns", "plan_ns", "map_ns", "used", "heap", "staging_bytes", "zero_aliases"):
            values = sorted(item[key] for item in rows if key in item)
            if values:
                stats[key] = dict(n=len(values), minimum=min(values),
                                  median=statistics.median(values), maximum=max(values))
                if len(values) >= 20:
                    stats[key]["p95"] = values[math.ceil(0.95 * len(values)) - 1]
        summary[name] = stats
    return dict(launches=launches, summary=summary, samples=len(samples),
                acquisition_errors=failures,
                allocations=sum(s["allocated"] for s in snapshots),
                unmaps=sum(not s["allocated"] for s in snapshots),
                vfs_heap_high_water=max((s["high_water"] for s in snapshots), default=None),
                peak_used=max((s["used"] for s in samples), default=None),
                peak_heap=max((s["heap"] for s in samples), default=None))


# Stack observations use PID, including for the native loader's borrowers.
# Match events within one boot. A repeated PID invalidates this correlation.
def stacks(path):
    from collections import Counter, defaultdict

    rows = {}
    growth = Counter()
    releases = defaultdict(Counter)
    exits = {}
    descriptors = {}
    groups = defaultdict(Counter)
    samples = []
    errors = []
    for line in Path(path).read_text().splitlines():
        fields = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)\b", line)}
        pid = fields.get("pid")
        if line.startswith("[DEV-STACK]"):
            if "seed_pages" in fields:
                if pid in rows:
                    errors.append(line)
                rows[pid] = fields
            else:
                growth[pid] += fields["committed_pages"]
        elif line.startswith("[DEV-THREAD-MAP]"):
            if "ok=true" not in line:
                errors.append(line)
            releases[pid][(fields["bytes"], fields["freed_pages"])] += 1
        elif line.startswith("[DEV-REAP]"):
            descriptors[pid] = fields["open"]
        elif "process_mark_finished" in line:
            exits[pid] = fields.get("code") if "reason=exit" in line else None
        elif "process_reaped" in line:
            name = line.split("name='", 1)[1].split("'")[0]
            seed = rows.get(pid, {}).get("seed_pages")
            pages = seed + growth[pid] if seed is not None else None
            key = (exits.get(pid), descriptors.get(pid), seed, growth[pid], pages,
                   fields["user_frames"], fields["page_tables"],
                   tuple(sorted(releases[pid].items())))
            groups[name][key] += 1
        elif line.startswith("[DEV-MEM]"):
            samples.append(fields)
    result = {}
    for name, counts in sorted(groups.items()):
        result[name] = [
            dict(count=count, exit=status, open_at_reap=fds, seed=seed, growth=extra,
                 committed=pages, reaped_frames=frames, tables=pts,
                 unmaps=[dict(bytes=size, freed_pages=freed, count=n)
                         for (size, freed), n in unmaps])
            for (status, fds, seed, extra, pages, frames, pts, unmaps), count in counts.items()
        ]
    return dict(by_name=result, errors=errors, samples=len(samples),
                peaks={k: max(row[k] for row in samples)
                       for k in ("used", "private", "heap", "tasks")} if samples else {})


def shell_runs(path, allow_incomplete=False):
    """Correlate script(1) byte counts with foreground shell markers."""
    from bisect import bisect_left
    from collections import Counter

    path = Path(path)
    body = path.read_bytes().split(b"\n", 1)[1]
    ends = []
    times = []
    offset = 0
    elapsed = 0.0
    for line in path.with_suffix(".time").read_text().splitlines():
        delay, size = line.split()
        offset += int(size)
        elapsed += float(delay)
        ends.append(offset)
        times.append(elapsed)
    body = body[:offset]
    start = b"\x1b]9001;app_start;sh\x07"
    stop = b"\x1b]9001;app_done\x07"
    runs = []
    for match in re.finditer(re.escape(start), body):
        end = body.find(stop, match.end())
        incomplete = end < 0
        if incomplete and not allow_incomplete:
            raise ValueError(f"{path}: missing foreground completion")
        if incomplete:
            end = len(body)
        command = body[:match.start()].rsplit(b"sh -c ", 1)[-1].split(b"\r", 1)[0]
        lines = body[match.end():end].decode().splitlines()
        first = times[bisect_left(ends, match.end())]
        elapsed = None if incomplete else round(times[bisect_left(ends, end + len(stop))] - first, 6)
        runs.append(dict(command=command.decode(), elapsed_s=elapsed,
                         output=Counter(line for line in lines if line)))
        if incomplete:
            runs[-1]["incomplete"] = True
    return runs


def lifecycle(path):
    """Sequential foreground thread fixtures, one serial file per boot."""
    from collections import Counter

    launches = []
    current = None
    samples = []
    checkpoints = []
    for line in Path(path).read_text().splitlines():
        fields = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)\b", line)}
        if line.startswith("[DEV-MEM]"):
            samples.append(fields)
        if line.startswith("[EXEC] acquired="):
            checkpoints.append(fields["heap"])
            name = line.split("/")[-1]
            if name in {"threads", "native", "syncnat", "syncgnu", "overlap"}:
                current = dict(name=name, leader=None, workers=0, returned=0,
                               clears=0, wakes=0, stacks=0, tls=0, exit=None, frames=None)
                launches.append(current)
        if current is None:
            continue
        if line.startswith("[DEV-STACK]") and "seed_pages" in fields and current["leader"] is None:
            current["leader"] = fields["pid"]
        if line.startswith("[DEV-THREAD-MAP]") and fields["pid"] == current["leader"] and "ok=true" in line:
            if fields["bytes"] in (2097152, 8192):
                current["stacks" if fields["bytes"] == 2097152 else "tls"] += 1
        if line.startswith("[HELIOS-THREAD] clear_child_tid") and fields["tid"] != current["leader"]:
            current["clears"] += 1
            current["wakes"] += fields["woken"]
        if "name='" + current["name"] + "'" not in line:
            continue
        leader = fields.get("pid") == current["leader"]
        if "process_mark_finished" in line:
            if leader:
                current["exit"] = fields["code"]
            elif "reason=exit code=0" in line:
                current["returned"] += 1
        if "process_reaped" in line:
            if leader:
                current["frames"] = fields["user_frames"]
                current = None
            else:
                current["workers"] += 1
    totals = Counter()
    for row in launches:
        if row["exit"] == 0 and row["frames"] and row["workers"] == row["returned"]:
            totals[row["name"]] += row["workers"]
    return dict(launches=launches, reaped_in_successful_runs=totals,
                exec_heap_max=max(checkpoints, default=None),
                sample_max={k: max(s[k] for s in samples)
                            for k in ("used", "private", "heap", "tasks")} if samples else {})


def batch_times(path, allow_incomplete=False):
    """Group successful timed batches by guest executable and worker count."""
    from collections import defaultdict

    values = defaultdict(list)
    for run in shell_runs(path, allow_incomplete):
        if run.get("incomplete"):
            continue
        programs = re.findall(r"\./(syncgnu|syncnat)\b", run["command"])
        if len(set(programs)) != 1:
            continue
        for line, count in run["output"].items():
            match = re.fullmatch(r"workers=(\d+) error=0 create_ns=(\d+) work_ns=(\d+) join_ns=(\d+)", line)
            if match:
                n, *times = map(int, match.groups())
                for key, value in zip(("create", "work", "join"), times):
                    values[f"{programs[0]}-{n}-{key}"].extend([value] * count)
    result = {}
    for key, items in sorted(values.items()):
        items.sort()
        result[key] = dict(n=len(items), minimum=items[0], median=statistics.median(items),
                           p95=items[math.ceil(.95 * len(items)) - 1] if len(items) >= 20 else None,
                           maximum=items[-1])
    return result


if __name__ == "__main__":
    paths = sys.argv[1:]
    report = observations
    if paths[:1] == ["--lifecycle"]:
        report, paths = lifecycle, paths[1:]
    elif paths[:1] == ["--times"]:
        report, paths = batch_times, paths[1:]
    if paths[:1] == ["--stacks"]:
        report = stacks
        paths = paths[1:]
    elif paths[:1] == ["--shell"]:
        report = shell_runs
        paths = paths[1:]
    if report in (shell_runs, batch_times) and paths[:1] == ["--allow-incomplete"]:
        from functools import partial
        report = partial(report, allow_incomplete=True)
        paths = paths[1:]
    print(json.dumps({Path(p).name: report(p) for p in paths}, indent=2))
