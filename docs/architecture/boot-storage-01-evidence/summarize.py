"""Summarize preserved installed lab serial files and QMP block observations."""
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import sys

lab = Path(sys.argv[1])
out = Path(sys.argv[2])
ledger = []
receipts = []
blocks = {}


def sha(f):
    return hashlib.sha256(f.read_bytes()).hexdigest()


def read(f):
    return json.loads(f.read_text())


def record(label, folder, serial, version, block, profile):
    text = serial.read_text(errors="replace")
    v = read(version)
    assert v["running"] == v["expected"] == v["installed"]
    build = v["running"]
    assert all(value in text for value in build["sha256"].values())
    if block.suffix == ".qmp":
        devices = json.loads(block.read_text().splitlines()[2])["return"]
    else:
        devices = read(block)
    settings = {row["device"]: {k: row["inserted"][k] for k in ("file", "ro", "cache", "drv")}
                for row in devices}
    assert settings["test"]["cache"] == {"writeback": True, "direct": True, "no-flush": False}
    assert settings["guard"]["ro"] and not settings["os"]["cache"]["no-flush"]
    config = "fat" if "fat.raw" in settings["test"]["file"] else "minix"
    assert blocks.setdefault(config, settings) == settings
    def has(marker):
        return marker in text
    def numbers(pattern):
        return list(map(int, re.findall(pattern, text, re.M)))
    row = dict(attempt=label, launch=profile, devices=config, generation=v["generation"],
               build=build["id"], serial_sha256=sha(serial), version_sha256=sha(version),
               block_capture_sha256=sha(block), registered=has("Registered as 'vfs'"),
               retained=has("retained parent=3"), root=has("VFS namespace ready before service spawn"),
               open_begin=has("[SE] begin 1 1 0 "), fstab=has("[FSTAB] boot apply complete"),
               login_surface=has("Login screen ready"), eligible=has("ELIGIBLE_BUNDLES PASS"),
               shell=has("shell cap lookup succeeded"), desktop=has("[VORTEX] session component ready")
               and has("[DISPLAY] [SESSION] activated"), s5=has("[ACPI] Writing S5"),
               settled=has("pre-S5 descriptions=0 refs=0") and has("settlement confirmed before ACPI S5")
               and has("status=Vacant committed=None active_lease=false pending_blocks=0 transport_pending=false mapping_users=Some(0) flush_pending=false retained_data=0 unresolved=false retained_dma=20480"),
               first_draw=has("Vortex Shell phase=first_frame_or_first_draw"),
               visible=has("Vortex Shell phase=window_visible_on_screen"),
               on_ready_done=has("Vortex Shell phase=on_ready_done"),
               power_requests=text.count("[SHUTDOWN] acpi_button at_ms="),
               refused=text.count("[SHUTDOWN] application_drain_refused"),
               wiseowl_state_missing=has("identity storage unavailable"),
               verified=has("verified keep bytes=18"), resets=text.count("[SYSCALL] reboot requested"),
               released_heap=dict(Counter(numbers(r"^\[MINIX-CENSUS\] post-release .* heap=(\d+)"))),
               kernel_heap={k:int(n) for k,n in re.findall(r"^\[BOOT-MEM\] stage=(\S+) .*?heap_used=(\d+)",text,re.M)})
    if folder:
        row["observed_ms"] = read(folder/"times.json")
        row["runner_pass"] = (folder/"pass").exists()
        row["fixture_ns"] = [int(b)-int(a) for a,b in re.findall(r"fixture start_ns=(\d+) end_ns=(\d+)",text)]
        if (folder/"uart.trace").exists():
            row["uart_sha256"] = sha(folder/"uart.trace")
    if row["generation"] == 7:
        assert row["settled"] and row["s5"], label
        if label == "ring/1":
            assert not row["runner_pass"]
            row["host_error"] = "post-S5 QMP read after quit, connection reset"
        else:
            assert row["runner_pass"], label
        assert text.index("isolated channel saturation") < text.index("Entering scheduler")
        assert "first OPEN expired" not in text and "REQUIRED FAILURE" not in text
        assert "KERNEL PANIC" not in text and "fenced: true" not in text
        if label.startswith("visible/"):
            assert row["on_ready_done"] and row["visible"], label
        if label.startswith(("desktop/", "control/", "visible/")):
            assert row["first_draw"] and has("desktop layer registered, entering event loop"), label
            assert row["desktop"] and row["verified"] and row["shell"], label
            assert row["released_heap"] and has("storagectl mounts -> <empty>")
            assert has("files=0/0 mounts=2 budget=3221215464")
            assert has("service_rows=0 refs=0 stat_slots=0 file_slots=0 detached=0 closes=0")
            assert has("mount_handles: 0, inode_references: 0")
    row["outcome"] = "S5" if row["s5"] else "required storage stopped" if has("REQUIRED FAILURE") else "incomplete"
    if row["generation"] == 8:
        row["optional_absent"]=has("[FSTAB] optional missing")
        row["fat_published"]=has("[FSTAB] mounted")
        row["fat_readback"]=has("cat /mnt/fat/keep.txt -> mount-id-fixture")
        row["expected_denial"]=(folder/"expected-denial").exists()
    if label == "warm/1":
        boots=text.split("[CPU-ID] logical=0")[1:]
        data=[]
        for i, segment in enumerate(boots):
            assert all(value in segment for value in build["sha256"].values())
            assert all(key in segment for key in ["verified keep bytes=18", "post-release id=80019",
                        "shell cap lookup succeeded", "boot apply complete","storagectl mounts -> <empty>",
                        "root stat reply validated=true","storagectl minix 4 detach -> 0",
                        "media=0 installation=1431a452-6a67-413b-bf3d-4af52f511d4c"])
            assert ("[SYSCALL] reboot requested" in segment) == (i<10)
            data.append(dict(cycle=i, payload_match=True, fstab=True, shell=True, verified=True,
                             detached=True, release_bytes=int(re.search(r"post-release .* heap=(\d+)",segment)[1]),
                             terminal="reboot" if i<10 else "S5"))
        assert len(data)==11
        row["incarnations"]=data
    ledger.append(row)
    receipts.append("=== " + label + " ===")
    chosen = re.compile(r"^\[(BOOT-SOURCE|DEV-BUILD|DEV-RESOURCES|MOUNT-ID|VFS-LIFECYCLE|FSTAB)\]|^\[(?:VFS-ACCT\] ready|VFS-C2J1A\] retained|SE\] (?:admit|begin) 1 1 |VFS-SHUTDOWN\] pre-S5|ACPI\] Writing S5|init\] (?:VFS namespace|required storage)|VORTEX\] session component ready|DISPLAY\] \[SESSION\] activated|TTY\]  (?:Login screen ready|exit: storagectl)|TTY-IPC\] shell cap|MINIX-CENSUS\] post-release|MINIX\] verified keep|SYSCALL\] reboot requested)")
    matches = [f"{i} {line}" for i,line in enumerate(text.splitlines(),1) if chosen.search(line)
               or "Vortex Shell phase=window_visible_on_screen" in line or "Vortex Shell phase=on_ready_done" in line
               or "[SHUTDOWN] application_drain_refused" in line or "[SHUTDOWN] acpi_button" in line]
    receipts.extend(matches if len(matches)<100 else matches[:35]+["..."]+matches[-35:])


for b in ["b1", "b2"]:
    record(b, None, lab/(b+".serial"), lab/(b+".version"), lab/(b+".qmp"), "launch")
for name, profile in [("d1","trace"), ("control","trace"), ("desktop","launch"),
                      ("visible","launch"), ("endurance","long-launch"), ("warm","warm-launch"), ("ring","ring-launch"),
                      ("ring-repeat","ring-launch"), ("extra","full-trace"), ("fat","fat-launch"), ("required-present","fat-launch"), ("required-missing","launch")]:
    for serial in sorted((lab/name).glob("*/serial"), key=lambda f:int(f.parent.name)):
        d=serial.parent
        record(name+"/"+d.name,d,serial,d/"version.json",d/"blocks.json",profile)


def stats(samples):
    return dict(min=min(samples), median=statistics.median(samples),
                p95=sorted(samples)[math.ceil(.95*len(samples))-1], max=max(samples))


runs = [r for r in ledger if r["attempt"].startswith("visible/")]
if not runs:
    runs = [r for r in ledger if r["attempt"].startswith("desktop/")]
for r in runs:
    t=r["observed_ms"]
    t["kernel_to_scheduler"]=t["scheduler"]-t["kernel"]
    t["fixture_guest_ms"]=round(r["fixture_ns"][0]/1e6,3)
    for k in ("storage","root","fstab","tty","session","desktop"):
        t["from_first_"+k]=t[k]-t["first"]
metrics = {key:stats([r["observed_ms"][key] for r in runs]) for key in runs[0]["observed_ms"]}
for key, data in [("ledger",ledger),("latency-ms",metrics),("devices",blocks)]:
    (out/(key+".json")).write_text(json.dumps(data,indent=2)+"\n")
(out/"receipts.txt").write_text("\n".join(receipts)+"\n")
print(len(ledger), "attempts,",len(runs),"ordinary Desktop passes")
