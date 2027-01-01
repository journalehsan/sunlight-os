"""Summarize lifecycle events after the isolated close fixture, excluding synthetic ACKs."""
from collections import Counter
import json
from pathlib import Path
import re
import sys

lab, out = map(Path, sys.argv[1:])
report = {}
for group in ["desktop", "visible", "endurance", "warm", "ring", "ring-repeat", "extra", "fat", "control", "required-present", "required-missing"]:
    observations = []
    acks = Counter()
    inventory = Counter()
    releases = Counter()
    errno9 = Counter()
    first = Counter()
    for path in (lab / group).glob("*/serial"):
        log = path.read_text(errors="replace")
        for boot in log.split("[CPU-ID] logical=0")[1:]:
            text = boot.split("[VFS-LIFECYCLE] isolated channel saturation=")[1]
            lines = text.splitlines()
            for i, line in enumerate(lines):
                if line.startswith("[LC-A] ack "):
                    errno = int(re.search(r"errno=(\d+)", line)[1])
                    acks[errno] += 1
                    if errno == 9:
                        recent = "\n".join(lines[max(i-20,0):i])
                        errno9["after_storagectl_reap" if "name='storagectl' user_frames=" in recent else "other"] += 1
                        if "ack id=4 " in line:
                            first["fstab_close_ebadf"] += 1
                if line.startswith("[MINIX-CENSUS] inventory="):
                    inventory[line.split("service_rows=")[1]] += 1
                if line.startswith("[MINIX-CENSUS] post-release"):
                    releases[int(line.split("heap=")[1])] += 1
            phases = {}
            for name, anchor in [("ready","[VFS-ACCT] ready="), ("fstab","[FSTAB] boot apply complete"),
                                 ("eligible","ELIGIBLE_BUNDLES PASS"), ("shell","shell cap lookup succeeded"),
                                 ("desktop","Vortex Shell phase=on_ready_done"), ("shutdown","pre-S5 descriptions=")]:
                idx = text.find(anchor)
                if idx < 0:
                    continue
                rows = re.findall(r"^\[VFS-ACCT\] .*?heap=\d+->(\d+)", text[:text.find("\n",idx)],re.M)
                if rows:
                    phases[name] = int(rows[-1])
            observations.append(phases)
    if observations:
        report[group] = dict(boots=len(observations), ack_errno=acks, ebadf_context_20_lines=errno9,
                             first_close=first, inventory_rows_refs_stat_files_detached_closes=inventory,
                             released_heap=releases,
                             last_reported_vfs_bytes={key:Counter(obs[key] for obs in observations if key in obs)
                                                     for key in ["ready","fstab","eligible","shell","desktop","shutdown"]})
(out/"accounting.json").write_text(json.dumps(report,indent=2)+"\n")
