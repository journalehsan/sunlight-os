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


if __name__ == "__main__":
    print(json.dumps({Path(p).name: observations(p) for p in sys.argv[1:]}, indent=2))
