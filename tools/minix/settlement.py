"""Join opt-in desktop, SYNC retirement or paired CLOSE settlement receipts.

Read one installed boot's serial log. Missing, duplicate or uncorrelated events
never earn a cancellation. A dispatched SYNC can complete after the caller
dies, even before its parent observes exit. Do not infer a media rollback.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re


RETIRE = re.compile(
    r"\[MINIX-SYNC\] retire pid=(\d+) incarnation=(\d+) id=(\d+) dispatched=(true|false) replied=(true|false)"
)
REPLY = re.compile(
    r"\[MINIX-SYNC\] settled pid=(\d+) incarnation=(\d+) id=(\d+) errno=(\d+)"
)
EXIT = re.compile(
    r"\[NATIVE-GROUP\] terminal pid=(\d+) incarnation=(\d+) vm=\d+ code=137 reason=signal\(SIGKILL\)"
)
VERIFIED = re.compile(r"\[MINIX\] interrupted child=(\d+) status=137 data_verified")


def summarize(lines):
    pending = {}
    exits = {}
    checks = {}
    settled = {}
    for number, line in enumerate(lines, 1):
        if event := RETIRE.fullmatch(line):
            pid, incarnation, request, sent, replied = event.groups()
            key = (pid, incarnation)
            if key in pending or key in checks:
                raise ValueError(f"duplicate retirement at line {number}")
            pending[key] = (request, sent, replied, number)
        elif event := REPLY.fullmatch(line):
            pid, incarnation, request, errno = event.groups()
            key = (pid, incarnation)
            if key in settled or pending.get(key, ())[:3] != (request, "true", "false"):
                raise ValueError(f"unmatched or repeated detached reply at line {number}")
            settled[key] = (int(errno), number)
        elif event := EXIT.fullmatch(line):
            pid, incarnation = event.groups()
            if pid in exits or (pid, incarnation) in checks:
                raise ValueError(f"ambiguous child identity at line {number}")
            exits[pid] = incarnation, number
        elif event := VERIFIED.fullmatch(line):
            pid = event[1]
            if pid not in exits:
                raise ValueError(f"missing terminal receipt at line {number}")
            incarnation, terminal = exits.pop(pid)
            checks[pid, incarnation] = terminal, number
        elif line.startswith("[MINIX-SYNC]"):
            raise ValueError(f"incomplete SYNC receipt at line {number}")

    ids = set()
    rows = []
    for key, (terminal, verified) in checks.items():
        request, sent, replied, retirement = pending.pop(key, (None,) * 4)
        errno, reply = settled.get(key, (None, None))
        if request is None:
            phase = "no_sync_at_exit"
        elif request in ids or retirement >= terminal:
            raise ValueError(f"invalid retirement identity or order at line {terminal}")
        elif replied == "true":
            phase = "already_terminal"
        elif sent == "false":
            phase = "cancelled_before_dispatch"
        elif errno is None:
            phase = "unsettled"
        elif errno == 0:
            phase = "detached_then_completed"
        else:
            phase = "detached_error"
        if request is not None:
            ids.add(request)
        rows.append([*map(int, key), int(request) if request else None, phase, errno,
                     retirement, terminal, reply, verified])
    counts = Counter(row[3] for row in rows)
    return {
        "verified_child_exits": len(rows),
        "phases": dict(counts),
        "unverified_retirements": len(pending),
        "unverified_signal_exits": len(exits),
        "columns": ["pid", "incarnation", "request", "phase", "detached_errno",
                    "retire_line", "terminal_line", "reply_line", "verification_line"],
        "rows": rows,
    }


def releases(lines, start=None):
    """Match one release workload, excluding the separate boot Runtime."""
    if start is None:
        start, = [i + 1 for i, line in enumerate(lines) if line.startswith("[VFS-LIFECYCLE] isolated channel ")]
    end, = [i for i, line in enumerate(lines) if line == "[TTY]  exit: storagectl minix 4 release -> 0"]
    summary = "[LC-A] rounds=200 faults=800 pairs=200 ordinary=1000 exits=50"
    if lines[start:end].count(summary) != 1:
        raise ValueError("missing or duplicate workload completion")
    receipts = {}
    denied = {}
    requests = set()
    pairs = []
    ids = set()
    for number, line in enumerate(lines[start:end], start + 1):
        if not line.startswith("[LC-A] "):
            continue
        event = line[7:]
        if match := re.fullmatch(r"full=64 pair=2 tokens=(\d+),(\d+) epoch=(\d+)", event):
            pairs.append([number, *map(int, match.groups())])
        elif match := re.fullmatch(r"request reserve denied id=(\d+)", event):
            if int(match[1]) in requests:
                raise ValueError(f"duplicate request failure at {number}")
            requests.add(int(match[1]))
        elif match := re.fullmatch(r"description denied token=(\d+)", event):
            token = int(match[1])
            if token in denied:
                raise ValueError(f"duplicate failed description at {number}")
            denied[token] = number
        elif match := re.fullmatch(
            r"(undelivered|withheld|ack) id=(\d+) token=(\d+)(?: errno=(\d+) compensation=(true|false) ticks=(\d+))?", event
        ):
            kind, request, token, errno, compensation, ticks = match.groups()
            events = receipts.setdefault(int(token), [])
            if kind == "ack":
                if request in ids:
                    raise ValueError(f"repeated close receipt at {number}")
                ids.add(request)
            events.append((kind, int(request), number, errno, compensation, int(ticks or 0)))
        elif line != summary:
            raise ValueError(f"unexpected release event at {number}")

    def check(token, after, sequence, compensation):
        events = receipts.pop(token, [])
        if not events:
            raise ValueError(f"missing receipt for token {token}")
        _, request, _, errno, flag, ticks = events[-1]
        if ([e[0] for e in events] != sequence or any(e[1] != request for e in events)
                or events[0][2] <= after or errno != "0" or flag != compensation):
            raise ValueError(f"unsettled token {token} after line {after}")
        return [request, ticks]

    if len(pairs) != 200 or len(denied) != 200 or len(requests) != 200 or len({p[3] for p in pairs}) != 1:
        raise ValueError("incomplete or mixed release workload")
    rows = []
    for line, first, second, epoch in pairs:
        a = check(first, line, ["ack"], "false")
        b = check(second, line, ["undelivered", "withheld", "ack"], "false")
        rows.append([line, first, second, *a, *b])
    compensations = [[token, *check(token, line, ["ack"], "true")] for token, line in denied.items()]
    first = next(i for i, line in enumerate(lines) if line.startswith("[LC-A] request reserve denied"))
    last = lines.index(summary)
    exits = {}
    reaped = set()
    for line in lines[first:last]:
        if event := re.fullmatch(r"\[NATIVE-GROUP\] terminal pid=(\d+) incarnation=(\d+) vm=\d+ code=0 reason=exit", line):
            pid, incarnation = map(int, event.groups())
            if pid in exits:
                raise ValueError(f"ambiguous child PID {pid}")
            exits[pid] = incarnation
        elif event := re.match(r"\[SCHED\] process_reaped pid=(\d+) name='storagectl' ", line):
            pid = int(event[1])
            if pid not in exits or pid in reaped:
                raise ValueError(f"unmatched child reap {pid}")
            reaped.add(pid)
    if len(exits) != 50 or reaped != exits.keys():
        raise ValueError("unsettled child processes")
    ordinary = [token for token, events in receipts.items()
                if first < events[0][2] <= last]
    if len(ordinary) != 1000:
        raise ValueError("incomplete ordinary release cohort")
    latency = Counter(check(token, first, ["ack"], "false")[1] for token in ordinary)
    return {
        "epoch": epoch, "request_denials": len(requests),
        "reaped_children_pid_incarnation": sorted(exits.items()),
        "ordinary_ticks": dict(latency),
        "pair_columns": ["line", "a", "b", "id_a", "ticks_a", "id_b", "ticks_b"],
        "pairs": rows, "compensation_columns": ["token", "id", "ticks"],
        "compensations": compensations,
        "pair_ticks": dict(Counter(t for row in rows for t in (row[4], row[6]))),
    }


def terminal(lines):
    """Correlate the single-client installed teardown and loss fixture."""
    start, = [i for i, line in enumerate(lines) if line.startswith("[VFS-LIFECYCLE] isolated channel ")]
    lines = lines[start + 1:]
    end = lines.index("[TTY]  exit: storagectl minix 4 teardown -> 0")
    children = {}
    counts = Counter(lines[:end])
    for line in lines[:end]:
        event = re.fullmatch(
            r"\[LC-B\] owner=(\d+) incarnation=(\d+) denied=true rows=\(1, 1\)->\(0, 0\)", line)
        if not event:
            continue
        pid, incarnation = event.groups()
        if (pid in children or not counts[f"[LC-B] retire pid={pid} denied=true service=(1, 1)"]
                or counts[f"[LC-B] reap pid={pid} denied=true service=(0, 0)"] != 1
                or sum(line.startswith(f"[NATIVE-GROUP] terminal pid={pid} incarnation={incarnation} ")
                       and line.endswith(" code=0 reason=exit") for line in counts) != 1):
            raise ValueError(f"unmatched owner {pid}")
        children[pid] = int(incarnation)
    if len(children) != 200 or any("denied=false" in line for line in lines):
        raise ValueError("incomplete teardown")
    log = "\n".join(lines[end:])
    withheld = re.findall(r"^\[LC-A\] withheld id=(\d+) token=(\d+)$", log, re.M)
    if len(withheld) != 2 or withheld[0] != withheld[1]:
        raise ValueError("expected two refusals of one receipt")
    request, token = withheld[0]
    if any(line.startswith(f"[LC-A] ack id={request} ") for line in lines[end:]):
        raise ValueError("refused release was acknowledged")
    read, = re.findall(r"\[LC-B\] retiring id=\d+ op=1 token=(\d+) replied=false dispatched=false", log)
    (parent, epoch, generation), = re.findall(
        r"\[VFS-SHUTDOWN\] parent=(\d+) lost epoch=(\d+) committed=Some\((\d+)\)", log)
    for marker in (
        f"committed parent={parent} lease={generation}",
        "[VFS] CLOSE receipt refused twice, withdrawing owner",
        f"retiring id={request} op=6 token={token} replied=false dispatched=true",
        f"stale close token={read} epoch={epoch} service=(0, 0) slots=(0, 0, 0, 0)",
        "exact service image retired lease=vacant pending=0 mapping_users=0",
        f"parent={parent} after drain rebind=fenced",
        f"after-loss parent={parent} recovery_required=true",
        "clean_shutdown_eligible=false",
        "close=Ok(()) read=Err(Failed) stale=Err(Failed) writable=Err(Failed)",
        "[TTY]  exit: storagectl minix 4 terminal -> 0",
    ):
        if log.count(marker) != 1:
            raise ValueError(f"missing or repeated {marker}")
    return dict(denied_children=children, refused=withheld, read_token=read,
                parent=parent, epoch=epoch, committed=generation)


def series(lines):
    """Keep the original single-workload checks for each completed interval."""
    start, = [i for i, line in enumerate(lines) if line.startswith("[VFS-LIFECYCLE] isolated channel ")]
    batches = []
    for end, line in enumerate(lines):
        if line.startswith("[TTY]  exit: storagectl minix 4 release ->"):
            batch = releases(lines[start + 1:end + 1], start=0)
            batches.append({k: batch[k] for k in ("epoch", "ordinary_ticks", "pair_ticks")})
            batches[-1]["compensation_ticks"] = dict(Counter(t for _, _, t in batch["compensations"]))
            start = end
    if not batches or any(line.startswith("[LC-A] full=") for line in lines[start:]):
        raise ValueError("missing or trailing workload")
    # One completed remount interval per release batch. The installed
    # workload uses either the 100-cycle client or an explicit detach/mount.
    intervals = []
    for line in lines[lines.index("[TTY]  exit: storagectl minix 4 release -> 0"):]:
        if line == "[TTY]  exit: storagectl minix 4 release -> 0":
            intervals.append([])
        elif line.startswith("[TTY]  exit: storagectl ") and line != "[TTY]  exit: storagectl mounts -> 0":
            intervals[-1].append(line.removeprefix("[TTY]  exit: storagectl "))
    cycles = sum(line.startswith("[MINIX] remounts=100 ms=") for line in lines)
    if len({b["epoch"] for b in batches}) != 1 or len(intervals) != len(batches):
        raise ValueError("mixed epochs or incomplete release interval")
    for batch, interval in zip(batches, intervals):
        if interval == ["minix 4 cycles -> 0"]:
            batch["remounts"] = 100
        elif interval == ["minix 4 detach -> 0", "mount 4 /mnt/minix-test -> 0"]:
            batch["remounts"] = 1
        else:
            raise ValueError(f"unmatched remount interval {interval}")
    if cycles != sum(b["remounts"] == 100 for b in batches):
        raise ValueError("missing remount completion")
    return dict(batches=batches, remounts=sum(b["remounts"] for b in batches))


def desktop(lines):
    """Check clean root desktop cycles with the original TTY retained."""
    receipt = re.compile(
        r"\[VFS-ACCT\] (ipc|file)=(\d+) heap=(\d+)->(\d+) names=(\d+) "
        r"sessions=(\d+)/(\d+) files=0/0 mounts=2 budget=\d+")
    baseline = names = None
    sessions = []
    active = None
    mkdir = []
    reaped = {}
    seen = set()
    for number, line in enumerate(lines, 1):
        if line.startswith("[VFS-ACCT] storage=") and not sessions and active is None:
            base = re.fullmatch(
                r"\[VFS-ACCT\] storage=0 heap=\d+->(\d+) names=(\d+) "
                r"sessions=0/0 files=0/0 mounts=2 budget=\d+", line)
            if base:
                baseline, names = map(int, base.groups())
        if active is not None:
            event = re.match(
                r"\[SCHED\] process_reaped pid=(\d+) name='(sunlight-vortex-shell|wayland|sunlight-pulse)' ", line)
            if event:
                pid, name = event.groups()
                if pid in seen:
                    raise ValueError(f"duplicate desktop reap at {number}")
                seen.add(pid)
                reaped[pid] = name
        if not line.startswith(("[VFS-ACCT] ipc=18 ", "[VFS-ACCT] ipc=19 ", "[VFS-ACCT] file=19 ")):
            continue
        match = receipt.fullmatch(line)
        if not match:
            raise ValueError(f"non-quiescent desktop boundary at {number}")
        route, *values = match.groups()
        op, before, after, capacity, count, reserve = map(int, values)
        if route == "file":
            if active is None or sessions or after - before != capacity - names:
                raise ValueError(f"unmatched directory growth at {number}")
            mkdir.append(after - before)
        elif op == 18:
            if baseline is None or active is not None or count != 1 or reserve != 96:
                raise ValueError(f"unexpected session at {number}")
            runtime = capacity - names
            expected = baseline + (165 if sessions else 0)
            if (not 39 <= runtime <= 77 or before != expected
                    or after != before + runtime + (0 if sessions else reserve)):
                raise ValueError(f"unattributed session creation at {number}")
            active = dict(create_line=number, runtime_names=runtime, created_heap=after)
        else:
            if active is None or count or reserve != 96 or mkdir != [12, 27, 30]:
                raise ValueError(f"unexpected retirement at {number}")
            if (after != baseline + 165 or before - after != active["runtime_names"]
                    or names - capacity != active["runtime_names"]
                    or Counter(reaped.values()) != Counter({"sunlight-vortex-shell": 2, "wayland": 1, "sunlight-pulse": 1})):
                raise ValueError(f"incomplete desktop settlement at {number}")
            sessions.append(dict(active, retire_line=number, retired_heap=after, reaped=reaped))
            reaped = {}
            active = None
        names = capacity
    if (active is not None or not sessions
            or lines.count("[SESSION-FOUNDATION] LOGOUT PASS") != len(sessions)
            or lines.count("[SESSION-FOUNDATION] SHELL_READY PASS") != len(sessions)):
        raise ValueError("unmatched desktop lifecycle")
    return dict(baseline=baseline, theme_names=mkdir, cycles=sessions)


def copy_resources(lines):
    """Only for the extra independent file checked by verify.sh contract."""
    if lines.count("[TTY]  exit: cat /mnt/minix-test/proof -> 0") != 1:
        raise ValueError("missing copy readback")
    return resources(lines, copied=True)


def registry_start(lines):
    budget = 6 * (1 << 29) - 1
    samples = [s for s in lines if s.startswith("[MOUNT-ID] tmpfs=")]
    if not samples:
        return budget, 3
    sample, = samples
    match = re.fullmatch(r"\[MOUNT-ID\] tmpfs=10000 ms=(\d+) busy=10000 peak=8 full=refused "
                         r"reclaimed=1 retired=10007 heap=(\d+)/(\d+)/(\d+) handles=\d+", sample)
    if not match or match[2] != match[4] or int(match[3]) <= int(match[2]):
        raise ValueError("invalid tmpfs lifecycle")
    # 10,000 single mounts, then each vacant slot once and slot two again.
    return budget - 10007, 3 + 8 * 10002


def resources(lines, *, copied=False):
    """Summarize clean accounting fixture receipts, including mounted shutdown."""
    allocation = 15 if copied else 14
    ready, = [line for line in lines if line.startswith("[VFS-ACCT] ready=")]
    # Historical 9-bit runs and the extended 32-bit StorageCtl local ID.
    initial, first = registry_start(lines)
    if first == 3 and ready.endswith(" mounts=2 budget=384"):
        initial = 384
    elif not ready.endswith(f" mounts=2 budget={initial}"):
        raise ValueError("unexpected initial mount topology")
    controller = "[VFS-SHUTDOWN] pre-S5 parent=3 status=Vacant committed=None active_lease=false " \
                 "pending_blocks=0 transport_pending=false mapping_users=Some(0) flush_pending=false " \
                 "retained_data=0 unresolved=false retained_dma=20480 reclaimed_dma=0"
    for marker in (controller, "[VFS-SHUTDOWN] pre-S5 descriptions=0 refs=0",
                   "[VFS-SHUTDOWN] settlement confirmed before ACPI S5"):
        if lines.count(marker) != 1:
            raise ValueError(f"unsettled shutdown: {marker}")
    samples = [line for line in lines if line.startswith("[VFS-ACCT] ")]
    snapshots = Counter(line.split(" ", 1)[1] for line in lines
                        if line.startswith("[MINIX-CENSUS] inventory="))
    releases = []
    opened = []
    mounted = []
    barriers = []
    shutdown = []
    leases = []
    heap = Counter()
    budget = []
    for line in lines:
        if line.startswith("[MINIX-CENSUS] pre-release "):
            match = re.fullmatch(
                r"\[MINIX-CENSUS\] pre-release id=(\d+) shutdown=(true|false) "
                rf"usage=Ok\(\(0, {allocation}, {allocation}\)\) global_handles=4 heap=(\d+)", line)
            if not match:
                raise ValueError(line)
            mounted.append((int(match[1]), int(match[3])))
            shutdown.append(match[2] == "true")
        if line.startswith("[MINIX-CENSUS] after barrier "):
            if ("fenced: false" not in line
                    or "orphans: 0, staged: 0, staged_payload_bytes: 0" not in line):
                raise ValueError(line)
            barriers.append(int(line.split("id=")[1].split()[0]))
        if line.startswith("[MINIX-CENSUS] opens id="):
            if not line.endswith("mount_handles: 0, inode_references: 0, distinct_inodes: 0, path_capacity_bytes: 0 })"):
                raise ValueError(line)
            opened.append(int(line.split("id=")[1].split()[0]))
        if line.startswith("[MINIX-CENSUS] post-release "):
            match = re.fullmatch(r".* id=(\d+) shutdown=(?:true|false) global_handles=4 heap=(\d+)", line)
            if not match:
                raise ValueError(line)
            if (len(mounted) != len(releases) + 1
                    or mounted[-1] != (int(match[1]), int(match[2]) + 1015)
                    or shutdown[-1] != ("shutdown=true" in line)):
                raise ValueError(f"unmatched release: {line}")
            releases.append(int(match[1]))
            heap[match[2]] += 1
        if line.startswith("[VFS-N1O] settled lease="):
            if "pending=0 mapping_users=0 " not in line or not line.endswith(" retained_bytes=20480"):
                raise ValueError(line)
            leases.append(int(line.split("lease=")[1].split()[0]))
        if line.startswith("[VFS-ACCT] storage="):
            before, after = map(int, line.split("heap=")[1].split()[0].split("->"))
            if after < before:
                if before - after != 1015 or "files=0/0 mounts=2 " not in line:
                    raise ValueError(line)
                budget.append(int(line.split("budget=")[1]))
    turns = 64 if initial == 384 else 1 << 29
    expected = [first + i // turns + 8 * (i % turns) for i in range(len(releases))]
    ordinary = len(releases) - sum(shutdown)
    detaches = [line for line in lines if line.startswith("[MINIX-CENSUS] inventory=false ")]
    if (len(detaches) != ordinary
            or lines.count("[MINIX-CENSUS] rows=0 descriptions=0") != ordinary
            or any("worker_fds=0 " not in row or not row.endswith(
                "service_rows=0 refs=0 stat_slots=0 file_slots=0 detached=0 closes=0")
                for row in detaches)):
        raise ValueError("unsettled detach")
    if (not releases or len(releases) > initial or releases != expected or releases != opened
            or releases != barriers or len(mounted) != len(releases) or any(shutdown[:-1])
            or leases != list(range(1, len(releases) + 1))
            or budget != list(range(initial - 1, initial - 1 - len(releases), -1))):
        raise ValueError("inconsistent release, inode, lease or identity receipts")
    if initial == len(releases) == 384:
        refusal, = [i for i, line in enumerate(lines) if line ==
                    "[KV-PERSIST] reservation failed: Filesystem(TooManyOpenFiles)"]
        if not any("post-release id=512 " in line for line in lines[:refusal]) or (
                "[TTY]  exit: storagectl minix 4 cycles -> 1" not in lines[refusal:]):
            raise ValueError("missing refusal after last identity")
    return dict(releases=len(releases), ordinary_detaches=ordinary, last_id=releases[-1], remaining=initial - len(releases),
                post_release_bytes=heap, inventory=snapshots, controller_bytes=20480,
                sampled_files=Counter(line.split("files=")[1].split()[0] for line in samples),
                records=len(samples), serial_bytes=sum(len(line) + 1 for line in samples))


def mount_ids(lines):
    """Check mountids, optional mountlong, explicit detach and orderly S5.

    A busy attempt also emits pre-release and inventory receipts. Match its
    positive references separately so it can never count as a retirement.
    """
    budget, first = registry_start(lines)
    ready, = [line for line in lines if line.startswith("[VFS-ACCT] ready=")]
    if not ready.endswith(f" mounts=2 budget={budget}"):
        raise ValueError("unexpected registry")
    progress = [tuple(map(int, m.groups())) for line in lines if (m := re.fullmatch(
        r"\[MINIX\] mountids=(\d+) mount=(\d+) ms=(\d+)", line))]
    if len(progress) < 20:
        raise ValueError("missing workload progress")
    long_run = len(progress) > 20
    if long_run != any(line.startswith("[TTY]  exit: storagectl minix 4 mountlong") for line in lines):
        raise ValueError("missing endurance checkpoint or exit")
    extra = progress[-1][0] if long_run else 0
    if long_run and progress[-1][2] < 1_800_000:
        raise ValueError("short endurance")
    for start, count, samples, mode in (
            (0, 500, progress[:20], "mountids"),
            (500, extra, progress[20:], "mountlong")):
        if not count:
            continue
        if lines.count(f"[TTY]  exit: storagectl minix 4 {mode} -> 0") != 1:
            raise ValueError(f"incomplete {mode}")
        if [n for n, _, _ in samples] != [*range(25, count, 25), count]:
            raise ValueError("missing checkpoint")
        previous = 0
        for n, token, elapsed in samples:
            if token != (1 << 63) + (1 << 32) + first + 8 * (start + n) or elapsed <= previous:
                raise ValueError("wrong checkpoint token or clock")
            previous = elapsed

    # Only the two busy probes in a paired iteration may have live pins.
    releases = 501 + extra
    paired = 100 + extra
    if sum(bool(re.fullmatch(r"\[MINIX\] child=\d+ rename unlink truncate busy replacement passed ms=\d+", s))
           for s in lines) != paired:
        raise ValueError("missing child completion")
    heap = Counter()
    deltas = Counter()
    records = iter(line for line in lines if line.startswith((
        "[MINIX-CENSUS] rows=", "[MINIX-CENSUS] pre-release ", "[MINIX-CENSUS] opens ",
        "[MINIX-CENSUS] post-release ", "[MINIX-CENSUS] after barrier ",
        "[MINIX-CENSUS] inventory=false ", "[VFS-N1O] settled lease=",
        "[VFS-N1O] released lease=", "[VFS-C2J1A-NATIVE] acquired parent=3 ")))

    def expect(pattern):
        line = next(records, "")
        match = re.fullmatch(pattern, line)
        if not match:
            raise ValueError(f"release {i + 1}, expected {pattern}, got {line}")
        return match

    for i in range(releases):
        local = first + 8 * i
        expect(rf"\[VFS-C2J1A-NATIVE\] acquired parent=3 source=4 start=2048 blocks=16384 lease={i+1} epoch=1")
        work = i < 100 or 500 <= i < releases - 1
        for pins, allocated in ([(1, 15), (1, 14), (0, 14)] if work else [(0, 14)]):
            expect(rf"\[MINIX-CENSUS\] rows={pins} descriptions={pins}")
            before = expect(rf"\[MINIX-CENSUS\] pre-release id={local} shutdown=false "
                            rf"usage=Ok\(\({pins}, {allocated}, {allocated}\)\) global_handles={4+pins} heap=(\d+)")
            expect(rf"\[MINIX-CENSUS\] opens id={local} Ok\(MinixOpenCensus {{ mount_handles: {pins}, "
                   rf"inode_references: {pins}, distinct_inodes: {pins}, path_capacity_bytes: {9*pins} }}\)")
            if not pins:
                expect(rf"\[VFS-N1O\] settled lease={i+1} pending=0 mapping_users=0 .*retained_bytes=20480")
                expect(rf"\[VFS-N1O\] released lease={i+1}")
                after = expect(rf"\[MINIX-CENSUS\] post-release id={local} shutdown=false global_handles=4 heap=(\d+)")
                delta = int(before[1]) - int(after[1])
                if delta != 1015 + 56 * work:
                    raise ValueError(f"unexpected backend charge at {local}")
                heap[int(after[1])] += 1
                deltas[delta] += 1
                expect(rf"\[MINIX-CENSUS\] after barrier id={local} Some\(Diagnostics {{ fenced: false, "
                       r".*orphans: 0, staged: 0, staged_payload_bytes: 0 }\)")
            slots = r"\d+" if pins else "0"
            expect(r"\[MINIX-CENSUS\] inventory=false owner_fds=\d+ worker_fds=0 .*"
                   rf"service_rows={pins} refs={pins} stat_slots={slots} file_slots={slots} detached=0 closes=0")
    if next(records, None) is not None or len(heap) != 1:
        raise ValueError("extra receipts or unstable released heap")
    remaining = [int(m[1]) for line in lines if (m := re.fullmatch(
        r"\[VFS-ACCT\] storage=0 .*files=0/0 mounts=2 budget=(\d+)", line))]
    if (not remaining or remaining[0] != budget or remaining[-1] != budget - releases
            or any(a - b not in (0, 1) for a, b in zip(remaining, remaining[1:]))):
        raise ValueError("missing budget")
    for marker in ("[TTY]  exit: storagectl minix 4 detach -> 0",
                   "[VFS-SHUTDOWN] pre-S5 descriptions=0 refs=0",
                   "[VFS-SHUTDOWN] pre-S5 parent=3 status=Vacant committed=None active_lease=false "
                   "pending_blocks=0 transport_pending=false mapping_users=Some(0) flush_pending=false "
                   "retained_data=0 unresolved=false retained_dma=20480 reclaimed_dma=0",
                   "[VFS-SHUTDOWN] settlement confirmed before ACPI S5"):
        if lines.count(marker) != 1:
            raise ValueError(marker)
    return dict(releases=releases, last_id=local, remaining=budget-releases, pairs=paired,
                busy=2*paired, descriptor_checks=10*paired, released_heap=heap, backend_bytes=deltas,
                focused_ms=progress[19][2], endurance_ms=progress[-1][2] if long_run else 0,
                endurance_remounts=extra)


def lifecycle(lines):
    """Audit the bounded killone series on the first lease of a clean boot."""
    events = summarize(lines)
    if (events["unverified_retirements"] or events["unverified_signal_exits"]
            or not 1 <= events["verified_child_exits"] <= 12
            or events["phases"].get("unsettled")):
        raise ValueError("incomplete or oversized child series")

    def unique(prefix):
        number, = [i for i, line in enumerate(lines, 1) if line.startswith(prefix)]
        return number

    registration = unique("[VFS-N1J] authenticated ")
    match = re.fullmatch(
        r"\[VFS-N1J\] authenticated Registration \{ owner: EndpointOwner \{ endpoint: (\d+), "
        r"pid: (\d+), incarnation: (\d+), address_space_generation: (\d+) \}, epoch: (\d+) \}",
        lines[registration - 1])
    if not match:
        raise ValueError("malformed registration")
    owner = dict(zip(("endpoint", "pid", "incarnation", "address_space_generation", "epoch"),
                     map(int, match.groups())))
    accounting = resources(lines)
    receipts = [(i, line) for i, line in enumerate(lines, 1) if line.startswith((
        "[VFS-C2J1A-NATIVE] acquired ", "[VFS-N1O] settled lease=", "[VFS-N1O] released lease="))]
    if len(receipts) != 3 * accounting["releases"]:
        raise ValueError("incomplete lease series")
    for offset in range(0, len(receipts), 3):
        lease = offset // 3 + 1
        (_, acquire), (_, drain), (_, release) = receipts[offset:offset + 3]
        if (acquire != f"[VFS-C2J1A-NATIVE] acquired parent=3 source=4 start=2048 blocks=16384 "
                       f"lease={lease} epoch={owner['epoch']}"
                or not drain.startswith(f"[VFS-N1O] settled lease={lease} ")
                or release != f"[VFS-N1O] released lease={lease}"):
            raise ValueError("out-of-order lease or registration mismatch")
    acquired, drained, released = (number for number, _ in receipts[:3])
    census = next((i for i, line in enumerate(lines, 1)
                   if line.startswith("[MINIX-CENSUS] inventory=false ")), 0)
    shutdown = unique("[VFS-SHUTDOWN] settlement confirmed before ACPI S5")
    if not registration < acquired < drained < released < census < shutdown:
        raise ValueError("out-of-order lease settlement")

    previous = acquired
    reaps = []
    for pid, _, _, _, _, retire, terminal, reply, verified in events["rows"]:
        # Reaping and parent verification have only PID. Reject ambiguous reuse.
        reap = unique(f"[SCHED] process_reaped pid={pid} ")
        if not (previous < (retire or terminal) <= terminal < reap < verified < drained):
            raise ValueError("ambiguous child interval")
        if reply is not None and not retire < reply < drained:
            raise ValueError("reply outside lease")
        reaps.append(dict(pid=pid, line=reap, reply_after_reap=reply > reap if reply else None))
        previous = verified
    events.update(registration_context=owner, reaps=reaps, lease_lines=dict(
        acquired=acquired, drained=drained, released=released, census=census, shutdown=shutdown),
        resources=accounting)
    return events


def storage(lines, *, copied=False):
    """Single registration, serialized non-USB VFS. Never infer from QMP totals."""
    registration, = [line for line in lines if line.startswith("[VFS-N1J] authenticated ")]
    epoch = int(registration.split("epoch: ")[1].split()[0])
    events = []
    calls = {}
    ranges = {}
    previous_end = 0
    expected = set()
    pending = active = None
    last = 0
    queue = None
    size = 0
    for i, line in enumerate(lines, 1):
        if line.startswith("[VFS-C2J1A-NATIVE] acquired "):
            if active is not None or not re.fullmatch(
                    rf"\[VFS-C2J1A-NATIVE\] acquired parent=3 source=4 start=2048 "
                    rf"blocks=16384 lease=\d+ epoch={epoch}", line):
                raise ValueError("unexpected lease")
            active = int(line.split("lease=")[1].split()[0])
        if line.startswith("[VFS-N1O] settled lease="):
            if active != int(line.split("lease=")[1].split()[0]) or pending:
                raise ValueError("unexpected drain")
            active = None
        if not line.startswith("[SC] "):
            continue
        size += len(line) + 1
        _, kind, *fields = line.split()
        values = list(map(int, fields))
        if kind == "device":
            n, owner, parent, lease, op, incarnation, generation = values
            if (pending or owner != epoch or parent != 3 or lease != active
                    or n != len(events) + 1 or n > 128 or op not in (258, 259)
                    or generation <= last or queue not in (None, incarnation)):
                raise ValueError("ambiguous device completion")
            queue, last = incarnation, generation
            pending = dict(n=n, lease=lease, op=op, generation=generation, line=i)
            if op == 259:
                pending["through"] = generation - 1
        elif kind == "return":
            if not pending or values != [pending[k] for k in ("n", "lease", "op")]:
                raise ValueError("unmatched lease return")
            pending["returned"] = i
            events.append(pending)
            pending = None
        else:
            owner, key, op, *rest = values
            if owner != epoch:
                raise ValueError("changed owner")
            if kind == "fs":
                before, after, errno, result = rest
                if (key in ranges or pending or not 0 <= before < after == len(events) < 128
                        or before < previous_end or events[before]["lease"] != active):
                    raise ValueError("ambiguous request range")
                ranges[key] = (before, after, op, errno, result, i)
                previous_end = after
            elif kind in ("admit", "publish", "take"):
                if kind == "publish" and active and len(events) < 128 and rest == [0]:
                    expected.add(key)
                row = calls.setdefault(key, {})
                if kind in row or op not in (2, 26, 38):
                    raise ValueError("duplicate or unknown channel event")
                row[kind] = (i, op, rest)
            else:
                raise ValueError("unknown observation")
    if expected - ranges.keys():
        raise ValueError("unattributed success during sampled lease")
    if pending or active is not None or not events:
        raise ValueError("incomplete storage prefix")
    joined = []
    for key, (start, end, op, errno, result, line) in ranges.items():
        if op not in (2, 26, 38) or key > 1024:
            continue
        row = calls.get(key, {})
        if set(row) != {"admit", "publish", "take"}:
            raise ValueError("missing channel event")
        admit, publish, take = (row[k][0] for k in ("admit", "publish", "take"))
        blocks = events[start:end]
        operations = [block["op"] for block in blocks]
        if (not admit < blocks[0]["line"] < line < publish < take
                or any(value[1] != op for value in row.values())
                or errno or row["publish"][2] != [0] or row["take"][2]
                or len(row["admit"][2]) != 2 or len({b["lease"] for b in blocks}) != 1
                or (op == 2 and (result <= 0 or operations != [258, 259] * (len(blocks) // 2)))
                or (op != 2 and (result or operations != [259]))):
            raise ValueError("unverified final barrier")
        joined.append(dict(id=key, caller=row["admit"][2], op=op, result=result,
                           first=start + 1, final=end, lines=[admit, line, publish, take]))
    if not joined:
        raise ValueError("no correlated completions")
    return dict(epoch=epoch, queue=queue, device=events, joined=joined,
                operations=Counter(r["op"] for r in joined), serial_bytes=size,
                resources=resources(lines, copied=copied))


def storage_control(lines):
    """Cold KEEP fixture with two expected-error clients observing success."""
    result = storage(lines, copied=True)
    events = result["device"]
    calls = result["joined"]
    if ([event["op"] for event in events] != [259] * 4
            or [(call["op"], call["final"]) for call in calls] != [(26, 2), (38, 3)]
            or result["resources"]["ordinary_detaches"] != 1
            or any(line.startswith("[VFS-BLOCK] failure") for line in lines)):
        raise ValueError("unexpected clean barrier sequence")

    def unique(prefix):
        index, = [i for i, line in enumerate(lines, 1) if line.startswith(prefix)]
        if prefix.startswith("[TTY]") and lines[index - 1] != prefix:
            raise ValueError("unexpected client exit")
        return index

    raw = [i for i, line in enumerate(lines, 1) if line.startswith("[SE] raw=")]
    if len(raw) != 2 or any(lines[i - 1] != "[SE] raw=0 unchanged=true" for i in raw):
        raise ValueError("missing successful application result")
    previous = unique("[TTY]  exit: storagectl minix 4 check -> 0")
    if not events[0]["returned"] < unique("[MINIX] verified keep bytes=18 ") < previous:
        raise ValueError("missing cold readback")
    for call, mode, index in zip(calls, ("errsync", "errdir"), raw):
        exit_line = unique(f"[TTY]  exit: storagectl minix 4 {mode} -> 1")
        admit, fs, _, take = call["lines"]
        event = events[call["final"] - 1]
        begin = unique(f"[SE] begin {result['epoch']} {call['id']} {call['op']} ")
        if not (previous < admit < begin < event["line"] < event["returned"] < fs
                < take < index < exit_line):
            raise ValueError("misordered application result")
        call.update(raw=0, raw_line=index)
        previous = exit_line
    if not (previous < unique("[MINIX-CENSUS] before barrier ") < events[-1]["line"]
            < events[-1]["returned"] < unique("[VFS-N1O] settled lease=1 ")
            < unique("[VFS-N1O] released lease=1") < unique("[MINIX-CENSUS] post-release ")
            < unique("[TTY]  exit: storagectl unmount 9223372041149743107 -> 0")):
        raise ValueError("unverified clean withdrawal")
    return result


def storage_error(lines):
    """One external EIO in a serialized disposable MINIX client invocation."""
    def one(pattern):
        regex = re.compile(pattern)
        (row,) = [(i, match) for i, line in enumerate(lines, 1)
                  if (match := regex.fullmatch(line))]
        return row

    def channel(key, op, errno):
        tag = "SE" if op in (0, 1, 12) else "SC"
        identity = f"{epoch} {key} {op}"
        for event in ("admit", "publish", "take"):
            if sum(row.startswith(f"[{t}] {event} {epoch} {key} ")
                   for row in lines for t in ("SC", "SE")) != 1:
                raise ValueError("ambiguous channel event")
        admit, caller = one(rf"\[{tag}\] admit {identity} (\d+) (\d+)")
        publish, _ = one(rf"\[{tag}\] publish {identity} {errno}")
        take, _ = one(rf"\[{tag}\] take {identity}")
        return admit, list(map(int, caller.groups())), publish, take

    _, registration = one(r"\[VFS-N1J\] authenticated .* epoch: (\d+) }")
    epoch = int(registration[1])
    acquired, lease = one(r"\[VFS-C2J1A-NATIVE\] acquired parent=3 source=4 start=2048 "
                          rf"blocks=16384 lease=(\d+) epoch={epoch}")
    failed, fault = one(r"\[VFS-BLOCK\] failure op=(Read|Write|Flush) lba=(\d+) retired=true "
                        r"receipt=IoOutcome \{ device: (DeviceIdentity \{ backend: VirtioLegacy, "
                        r"incarnation: \d+ \}), request: (Some\(RequestId \{ device: \3, "
                        r"queue_incarnation: \d+, generation: \d+, head: \d+ \}\)), "
                        r"operation: \1, lba: \2, .*completion: Failed, source: DeviceStatus\(1\), "
                        r"durability: (NotApplicable|Uncertain) \}")
    if any(sum(line.startswith(prefix) for line in lines) != 1 for prefix in (
            "[VFS-BLOCK] failure", "[SE] settled ", "[VFS-C2J1A-NATIVE] acquired ")):
        raise ValueError("ambiguous device errors")
    command, lba, _, ticket, durability = fault.groups()
    state = {"Read": "Active", "Write": "Fenced(AmbiguousIo)",
             "Flush": "Fenced(AmbiguousFlush)"}[command]
    settled, _ = one(r"\[SE\] settled " + re.escape(ticket + " " + state)
                     + r" outstanding=0 retained=0 flush=false")
    if any(line.startswith("[KV-PERSIST] preparation failed") for line in lines):
        # PREPARE_STORAGE uses the storage dispatcher and negative errno.
        # A fenced, uncommitted lease is deliberately still excluded.
        _, request = one(rf"\[SE\] admit {epoch} (\d+) 12 \d+ \d+")
        key = int(request[1])
        fs, _ = one(re.escape("[KV-PERSIST] preparation failed: Filesystem(Io)"))
        admit, caller, publish, take = channel(key, 12, 5)
        returned, _ = one(re.escape(
            r"[TTY]  cmd: storagectl mount 4 /mnt/minix-test -> storagectl: error -5\n"))
        empty, _ = one(re.escape("[TTY]  cmd: storagectl mounts -> <empty>"))
        stopped, _ = one(r"\[VFS-SHUTDOWN\] pre-S5 parent=3 status=Fenced\(AmbiguousFlush\) "
                         r"committed=None active_lease=true pending_blocks=0 transport_pending=false "
                         r"mapping_users=Some\(0\) flush_pending=false retained_data=0 unresolved=true .*")
        order = [admit, acquired, failed, settled, fs, publish, take, returned, empty, stopped]
        if (order != sorted(set(order)) or not 0 < key <= 1024
                or (command, lba, durability) != ("Flush", "0", "Uncertain")
                or any("lease acquisition rejected" in line for line in lines)):
            raise ValueError("ambiguous mount refusal")
        return dict(epoch=epoch, lease=int(lease[1]), request=key,
                    caller=caller, mode="mount", op=12,
                    command=command, lba=0, ticket=ticket, state=state, errno=5,
                    raw=-5, durability=durability, lines=order)
    starts = [(i, line) for i, line in enumerate(lines, 1) if line.startswith("[SE] begin ")
              and i < failed]
    if not starts:
        raise ValueError("missing dispatch")
    begin, line = starts[-1]
    owner, key, op, before = map(int, line.split()[2:])
    one(re.escape(line))
    if owner != epoch or not 0 < key <= 1024 or not 0 < before < 128:
        raise ValueError("outside sample")
    identity = f"{epoch} {key} {op}"
    if sum(row.startswith("[SE] raw=") for row in lines) != 1:
        raise ValueError("ambiguous app receipt")
    returned, app = one(r"\[SE\] raw=(-?\d+) unchanged=true")
    raw = int(app[1])
    if raw == 512 and op == 2:
        errno, count, label = 0, 512, "SC"
    elif raw == -9:
        errno, count, label = 5, 0, "SE"
    else:
        raise ValueError("unexpected client result")
    fs, result = one(rf"\[{label}\] fs {identity} {before} (\d+) {errno} {count}")
    admit, caller, publish, take = channel(key, op, errno)
    close, _ = one(r"\[SE\] followup and close passed")
    order = [acquired, admit, begin, failed, settled, fs, publish, take, returned, close]
    if order != sorted(set(order)) or any(
            row.startswith("[SE] begin ") for row in lines[begin:fs-1]):
        raise ValueError("ambiguous dispatch interval")
    expected = {(1, "Read", 2186): "errread", (2, "Write", 2186): "errwrite",
                (2, "Write", 2187): "errpartial", (2, "Write", 2056): "errwrite",
                (0, "Write", 2052): "errcreate", (2, "Flush", 0): "errwrite",
                (26, "Flush", 0): "errsync", (38, "Flush", 0): "errdir"}
    mode = expected.get((op, command, int(lba)))
    if (not mode or (mode == "errpartial") != bool(count)
            or (durability == "NotApplicable") != (command == "Read")):
        raise ValueError("unexpected fault target")
    # Each successful sector before the fault needs a matching return.
    # A short overwrite has committed both the first data sector and inode.
    ops = [258, 259] * 2 if count else (
        [258] if command == "Flush" and op == 2 else
        [258, 259] if int(lba) == 2056 else [])
    if int(result[1]) != before + len(ops):
        raise ValueError("unexpected successful prefix")
    if sum(line.startswith(("[SC] device ", "[SC] return "))
           for line in lines[begin:fs-1]) != 2 * len(ops):
        raise ValueError("unexpected command in dispatch")
    cursor = begin
    previous = 0
    generation = int(re.search(r"generation: (\d+)", ticket)[1])
    queue = int(re.search(r"queue_incarnation: (\d+)", ticket)[1])
    for n, operation in enumerate(ops, before + 1):
        device, _ = one(rf"\[SC\] device {n} {epoch} 3 {lease[1]} {operation} {queue} \d+")
        back, _ = one(rf"\[SC\] return {n} {lease[1]} {operation}")
        current = int(lines[device-1].split()[-1])
        if not cursor < device < back < failed or not previous < current < generation:
            raise ValueError("unordered sector prefix")
        cursor, previous = back, current
    exit_line, _ = one(rf"\[TTY\]  exit: storagectl minix 4 {mode} -> 0")
    if exit_line <= close or int(result[1]) >= 128:
        raise ValueError("missing completion or saturated trace")
    return dict(epoch=epoch, lease=int(lease[1]), request=key, caller=caller,
                mode=mode, op=op, command=command, lba=int(lba), ticket=ticket,
                state=state, errno=errno, raw=raw, durability=durability, lines=order)


def storage_endurance(lines, samples):
    """Match the paired storagectl workload to its raw QMP interval.

    Scope is one test device, starting just after mount and ending before S5.
    Each group of four completed batches includes one detach and remount.
    QMP totals are cohort checks only, never individual completion evidence.
    """
    batches = lines.count("[TTY]  exit: storagectl minix 4 contract -> 0")
    remounts = lines.count("[TTY]  exit: storagectl minix 4 detach -> 0")
    if not batches or remounts != batches // 4 or len(samples) != batches + remounts + 1:
        raise ValueError("incomplete workload")
    for writer in (0, 1):
        marker = f"[MINIX] writer={writer} writes=500 verified=500 sync=500 chmod=100 dirsync=102"
        if lines.count(marker) != batches:
            raise ValueError("missing writer")
    if sum(s.startswith("[MINIX] paired child=") for s in lines) != batches:
        raise ValueError("missing peer exit")
    first = samples[0]
    batch = mounts = 0
    for i, sample in enumerate(samples):
        if (sample["cache"] != {"direct": True, "writeback": True, "no-flush": False}
                or sample["failed"] != 0):
            raise ValueError("unexpected backend policy or error")
        if i:
            if i % 5 == 0:
                mounts += 1
            else:
                batch += 1
            if (sample["time"] <= samples[i - 1]["time"]
                    or sample["reads"] <= samples[i - 1]["reads"]):
                raise ValueError("unordered samples")
        # Each batch has 2,224 sector writes, each followed by a flush,
        # plus 1,000 strict file and 204 directory syncs. Remount has
        # teardown, release and new mount barriers.
        if (sample["batch"] != batch or sample["writes"] - first["writes"] != 2224 * batch
                or sample["flushes"] - first["flushes"] != 3428 * batch + 3 * mounts):
            raise ValueError("unexpected command delta")
    elapsed = samples[-1]["time"] - first["time"]
    if not 600 <= elapsed < float("inf"):
        raise ValueError("short or invalid host interval")
    after = [s for s in lines if s.startswith("[MINIX-CENSUS] after barrier ")]
    if len(after) != mounts + 1:
        raise ValueError("incomplete teardown")
    for index, row in enumerate(after):
        count = min(4, batches - 4 * index)
        actual = list(map(int, row.split("barriers: [")[1].split("]")[0].split(", ")))
        expected = [n * count for n in (1000, 1208, 8, 4, 0, 4)]
        expected.extend([1, 1204 * count, int(index < mounts), int(index == mounts)])
        if actual != expected:
            raise ValueError("inconsistent purpose counters")
    return dict(host_seconds=round(elapsed, 2), batches=batch, remounts=mounts,
                samples=len(samples), writes=2224 * batch, flushes=3428 * batch + 3 * mounts,
                reads=samples[-1]["reads"] - first["reads"], file_sync=1000 * batch,
                directory_sync=204 * batch, verified_reads=1000 * batch, chmod=200 * batch)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial", type=Path)
    parser.add_argument("version", type=Path, help="installed dev.sh version JSON")
    parser.add_argument("--samples", type=Path, help="paired --storage endurance QMP JSONL")
    mode = parser.add_mutually_exclusive_group()
    for flag, handler in (
        ("--storage-control", storage_control),
        ("--releases", releases), ("--terminal", terminal), ("--series", series),
        ("--storage", storage), ("--storage-error", storage_error), ("--desktop", desktop), ("--resources", resources), ("--mount-ids", mount_ids),
        ("--copy-resources", copy_resources), ("--lifecycle", lifecycle),
    ):
        mode.add_argument(flag, dest="handler", action="store_const", const=handler)
    parser.set_defaults(handler=summarize)
    args = parser.parse_args()
    version = json.loads(args.version.read_text())
    payload = version["installed"]
    if not payload or version["running"] != payload or version["expected"] != payload:
        raise ValueError("unverified installed build")
    if args.handler in (lifecycle, storage, storage_control, storage_error, copy_resources):
        limit = 8 * 1024 * 1024
        with args.serial.open("rb") as stream:
            data = stream.read(limit + 1)
        if len(data) > limit or data.count(b"\n") > 100_000:
            raise ValueError("oversized lifecycle trace")
    else:
        data = args.serial.read_bytes()
    lines = data.decode(errors="replace").splitlines()
    markers = [line for line in lines if line.startswith(("[DEV-BUILD]", "[DEV-RESOURCES]"))]
    if len(markers) != 2 or not all(
        any(digest in marker.split() for marker in markers) for digest in payload["sha256"].values()
    ):
        raise ValueError("mixed or mismatched serial boot")
    result = args.handler(lines)
    if args.samples:
        if args.handler is not storage or args.samples.stat().st_size > 128 * 1024:
            parser.error("--samples requires --storage and at most 128 KiB")
        samples = [json.loads(row) for row in args.samples.read_text().splitlines()]
        result["endurance"] = storage_endurance(lines, samples)
    result.update(generation=version["generation"], build=payload["id"],
                  serial_sha256=hashlib.sha256(data).hexdigest())
    print(json.dumps(result))


if __name__ == "__main__":
    main()
