#!/usr/bin/env python3
"""Explicit opt-in installed qualification. Never create or reinstall a VM."""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

from evidence import (
    HOME,
    ROOT,
    identity,
    payload,
    receipt,
    require,
    serial,
    settlement,
    snapshots,
)

TARGET = ROOT / ".sunterm-02-vm"
DEV = TARGET / "dev"
LOG = DEV / "serial.log"
MANIFEST = ROOT / "docs/architecture/helios-stack-01a-evidence/expected.sha256"
BOOTS = {"idle": 4096, "four": 4096, "one": 1024, "tight": 640, "cold": 4096}
PROMPT = "user@sunlight:~$ "
START = "\x1b]9001;app_start;sh\x07"
DONE = "\x1b]9001;app_done\x07"
PREFIX = "a=/home/user/Applications;cd $a/Stack.sunapp/Program;"
CLOCK = time.monotonic


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "stage", choices=["preflight", "build", "deploy", "all", *BOOTS, "integrity"]
    )
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--from-boot", choices=BOOTS)
    args = parser.parse_args(argv)
    if args.from_boot and args.stage != "all":
        parser.error("--from-boot requires all")
    return args


def target_check():
    require(
        Path(os.environ.get("SUNLIGHT_VM_DIR", TARGET)) == TARGET,
        "only the recorded isolated VM is eligible",
    )
    for path in (TARGET, DEV, TARGET / "ssh"):
        require(
            path.resolve(strict=True) == path
            and path.is_dir()
            and path.stat().st_uid == os.getuid()
            and not path.stat().st_mode & 0o077,
            f"unsafe directory {path}",
        )
    for path in (
        DEV / "disk.qcow2",
        DEV / "home.raw",
        TARGET / "ssh/state.raw",
        TARGET / "ssh/known_hosts",
        TARGET / "ssh/id_ed25519",
        TARGET / "ssh/id_ed25519.pub",
        TARGET / "ssh/config",
    ):
        require(
            path.is_file() and not path.is_symlink() and path.stat().st_nlink == 1,
            f"unexpected VM file {path}",
        )
    require((DEV / "home.partuuid").read_text().strip() == HOME, "Home mismatch")
    # Check before invoking even status, which may take a management lease.
    identity(
        dict(
            state="stopped",
            config=json.loads((DEV / "vm.json").read_text()),
            installation=json.loads((DEV / "installation.json").read_text()),
        )
    )


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


class Campaign:
    def __init__(self, out):
        self.out = out
        self.events = []
        self.results = {}
        self.plan = []
        self.env = dict(
            os.environ, SUNLIGHT_VM_DIR=str(TARGET), SUNLIGHT_HEAP_ATTRIBUTION="1"
        )

    def record(self, **data):
        with (self.out / "events.jsonl").open("a") as stream:
            print(json.dumps(dict(monotonic=CLOCK(), **data)), file=stream)

    @contextmanager
    def step(self, name):
        begin = CLOCK()
        stem = self.out / f"{len(self.events):04}-{name}"
        self.events.append(name)
        self.record(begin=name, file=stem.name)
        print(name, flush=True)
        try:
            yield stem
        except BaseException as exc:
            self.record(
                end=name, status="FAIL", seconds=CLOCK() - begin, error=str(exc)
            )
            raise
        self.record(end=name, status="PASS", seconds=CLOCK() - begin)

    def call(self, name, *cmd):
        with self.step(name) as stem:
            self.record(argv=list(map(str, cmd)))
            with stem.with_suffix(".out").open("wb") as out, stem.with_suffix(
                ".err"
            ).open("wb") as err:
                subprocess.run(
                    cmd, cwd=ROOT, env=self.env, stdout=out, stderr=err, check=True
                )
            return stem.with_suffix(".out").read_text(errors="replace")

    def dev(self, action, *args):
        return self.call(action, "tools/vm/dev.sh", action, *args)

    def stopped(self):
        target_check()
        return identity(json.loads(self.dev("status")))

    def version(self, level):
        with self.step("identity-" + level):
            payload(json.loads(self.dev("version")), self.revision, level)

    def fixtures(self):
        self.stopped()
        with self.step("fixtures"), tempfile.TemporaryDirectory(dir=self.out) as temp:
            for row in MANIFEST.read_text().splitlines():
                digest, name = row.split()
                dst = Path(temp) / "fixture"
                self.call(
                    "readback",
                    "mcopy",
                    "-i",
                    str(DEV / "home.raw") + "@@1048576",
                    "::/Applications/" + name,
                    dst,
                )
                require(sha(dst) == digest, "fixture mismatch " + name)
                dst.unlink()
                self.record(fixture=name, sha256=digest)

    def integrity(self):
        self.stopped()
        self.call("qcow", "qemu-img", "check", "-f", "qcow2", DEV / "disk.qcow2")
        self.call("state", "fsck.fat", "-n", TARGET / "ssh/state.raw")
        with tempfile.TemporaryDirectory(dir=self.out) as temp:
            part = Path(temp) / "home"
            self.call(
                "partition",
                "dd",
                "if=" + str(DEV / "home.raw"),
                "of=" + str(part),
                "bs=1M",
                "skip=1",
                "count=254",
                "status=none",
            )
            self.call("home", "fsck.fat", "-n", part)
        self.fixtures()

    def memory(self, mib):
        if self.stopped() != mib:
            self.call("memory", "tools/vm.sh", "config", "dev", "--memory", str(mib))
            require(self.stopped() == mib, "RAM not applied")

    def boundary(self, name):
        with self.step(name) as stem:
            start = LOG.stat().st_size
            time.sleep(8)
            with LOG.open("rb") as stream:
                stream.seek(start)
                window = stream.read().decode(errors="replace")
            data = snapshots(window)
            require(len(data) >= 3, "missing diagnostic checkpoints")
            stem.with_suffix(".json").write_text(json.dumps(data, indent=2))
            last = data[max(data)]
            require(
                last["STAGING"] == {"buffer": 0, "window": 0},
                "live executable acquisition",
            )
            return last

    @contextmanager
    def shell(self):
        import pexpect

        with self.step("pty") as stem, stem.with_suffix(".pty").open("w") as stream:
            offset = LOG.stat().st_size
            child = pexpect.spawn(
                "ssh",
                [
                    "-F",
                    str(TARGET / "ssh/config"),
                    "-oBatchMode=yes",
                    "-oHostName=127.0.0.1",
                    "-p",
                    "22953",
                    "sunlight-dev",
                ],
                encoding="utf8",
                dimensions=(40, 240),
                timeout=180,
            )
            child.logfile_read = stream
            try:
                child.expect_exact(PROMPT)
                yield child
                child.sendline("exit")
                child.expect(pexpect.EOF)
            finally:
                child.close()
            require(child.exitstatus == 0, "SSH transport or logout failed")
            time.sleep(3)
            with LOG.open("rb") as log:
                log.seek(offset)
                part = log.read().decode(errors="replace")
            launches = re.findall(r"\[SSH2D\] launched pid=(\d+) ", part)
            require(
                len(launches) == 1
                and f"[SSH2D] retired pid={launches[0]} status=0 sessions=0" in part,
                "session did not retire",
            )

    def command(self, shell, label, cmd, lines, plan=(), timed=0):
        with self.step(label):
            self.record(serial_offset=LOG.stat().st_size, command=cmd, expected=lines)
            shell.sendline("sh -c '" + PREFIX + cmd + "'")
            shell.expect_exact(START)
            shell.expect_exact(DONE)
            receipt(shell.before, lines, timed)
            shell.expect_exact(PROMPT)
            self.plan.extend(plan)
            self.record(completed=label, serial_end=LOG.stat().st_size, workers=plan)

    def tick(self):
        # Guest ticks are 10 ms. TCG time and host wall time can diverge.
        with LOG.open("rb") as stream:
            stream.seek(max(0, LOG.stat().st_size - 2**20))
            ticks = re.findall(rb"\[DEV-MEM\] ticks=(\d+)", stream.read())
        require(ticks, "missing guest clock")
        return int(ticks[-1])

    def workload(self, name):
        self.plan = []
        metrics = {}
        before = self.boundary("baseline")
        if name == "idle":
            with self.step("idle-two-periods"):
                start = self.tick()
                deadline = CLOCK() + 3600
                while self.tick() - start < 225000:
                    require(CLOCK() < deadline, "guest idle clock stalled")
                    time.sleep(15)
                metrics["idle_ticks"] = self.tick() - start
        else:
            with self.shell() as shell:
                if name == "tight":
                    self.command(
                        shell,
                        "refusal",
                        "cd $a/GnuLarge.sunapp/Program;./worker;echo $?;"
                        "./large;echo $?;./worker;echo $?;$a/Stack.sunapp/Program/stack L;echo $?",
                        {
                            "126": 2,
                            "0": 2,
                            "sshl: spawn failed (Failed)": 2,
                            "GNU startup OK": 1,
                            "stack 1536 KiB OK": 1,
                        },
                    )
                else:
                    self.command(
                        shell,
                        "focus",
                        "./native 8;echo $?;./threads 8;echo $?;./overlap 8;echo $?",
                        {"0": 3, "stack threads OK": 2, "overlap OK": 1},
                        [("native", 8), ("threads", 8), ("overlap", 8)],
                    )
                    self.command(
                        shell,
                        "musl",
                        "/bin/hello-linux;echo $?",
                        {"0": 1, "Hello from Linux musl on SunlightOS!": 1},
                    )
                    self.command(
                        shell,
                        "pe",
                        "cd $a/hello-exit42.sunapp/Program;"
                        "./windows-loader $a/hello-exit42.sunapp/Program/hello.exe;echo $?",
                        {"42": 1},
                    )
                if name in ("four", "one"):
                    self.command(
                        shell,
                        "native-only",
                        "for i in a b c d e;do ./native 8;echo $?;done",
                        {"0": 5, "stack threads OK": 5},
                        [("native", 8)] * 5,
                    )
                    self.command(
                        shell,
                        "gnu-only",
                        "./syncgnu 8;echo $?",
                        {"0": 1, "lifecycle OK": 1},
                        [("syncgnu", 80)],
                        10,
                    )
                    prompt = self.boundary("prompt-before")
                    first_tick = self.tick()
                    begin = CLOCK()
                    count = 0
                    while (
                        CLOCK() - begin < 1200
                        or count < 500
                        or self.tick() - first_tick < 120100
                    ):
                        # Keep worker-sized acquisition periodic within the fixed shell lease.
                        large = count % 100 == 0
                        self.command(
                            shell,
                            "mixed",
                            "for i in a b c d e f g h i j;do ./native 8;echo $?;done;./threads 8;echo $?;"
                            "./syncgnu 8;echo $?;$a/GnuStart.sunapp/Program/shared;echo $?;"
                            + (
                                "$a/GnuLarge.sunapp/Program/worker;echo $?"
                                if large
                                else ""
                            ),
                            {
                                "0": 13 + large,
                                "stack threads OK": 11,
                                "GNU startup OK": 1 + large,
                                "lifecycle OK": 1,
                            },
                            [("native", 8)] * 10 + [("threads", 8), ("syncgnu", 80)],
                            10,
                        )
                        count += 10
                        self.record(
                            batches=count,
                            elapsed=CLOCK() - begin,
                            offset=LOG.stat().st_size,
                        )
                    metrics.update(
                        seconds=CLOCK() - begin,
                        ticks=self.tick() - first_tick,
                        native_batches=count,
                        prompt=settlement(prompt, self.boundary("prompt-after")),
                    )
        after = self.boundary("logout")
        late = self.boundary("delayed")
        result = settlement(before, late)
        result.update(immediate=settlement(before, after), **metrics)
        if metrics.get("prompt", {}).get("changes"):
            result["status"] = "PARTIAL"
        return result

    def boot(self, name):
        self.memory(BOOTS[name])
        dest = self.out / (name + ".serial")
        for log in (
            "serial.log",
            "serial.log.old",
            "qemu.log",
            "qemu.log.old",
            "launch.json",
        ):
            if (DEV / log).is_file():
                shutil.copyfile(DEV / log, self.out / (name + ".prior." + log))
        started = False
        try:
            self.dev("start", "--headless")
            started = True
            self.dev("verify")
            self.version("running")
            result = self.workload(name)
        finally:
            try:
                if started:
                    self.dev("stop")
            finally:
                if LOG.exists():
                    shutil.copyfile(LOG, dest)
                for log in ("qemu.log", "launch.json"):
                    if (DEV / log).is_file():
                        shutil.copyfile(DEV / log, self.out / (name + "." + log))
        self.stopped()
        with self.step(name + "-serial"):
            result.update(serial(dest, self.plan, name == "tight"))
            if name in ("idle", "four", "one") and result["sync_successes"] < (
                3 if name == "idle" else 2
            ):
                result["status"] = "PARTIAL"
            if name in ("idle", "four", "one") and not any(
                "control" in w for w in result["correlation"]
            ):
                result["status"] = "PARTIAL"
            if result["gaps"]:
                result["status"] = "PARTIAL"
            self.results[name] = result

    def execute(self, args):
        with self.step("preflight"):
            target_check()
            import pexpect

            for tool in (
                "qemu-img",
                "qemu-system-x86_64",
                "mcopy",
                "fsck.fat",
                "ssh",
                "cargo",
            ):
                require(shutil.which(tool), "missing " + tool)
            original = self.stopped()
            self.record(original_memory=original)
            self.revision = self.call("revision", "git", "rev-parse", "HEAD").strip()
            require(
                not self.call("tree", "git", "status", "--porcelain"),
                "clean tree required",
            )
            resolved = self.call(
                "loopback", "ssh", "-G", "-F", TARGET / "ssh/config", "sunlight-dev"
            )
            require(
                "hostname 127.0.0.1\n" in resolved
                and "port 22953\n" in resolved
                and not re.search(r"^(proxycommand|proxyjump) ", resolved, re.M),
                "nonlocal SSH",
            )
        if args.stage == "integrity":
            return self.integrity()
        self.fixtures()
        if args.stage == "preflight":
            return
        if not args.from_boot and args.stage in ("build", "deploy", "all"):
            self.dev("build")
            self.version("expected")
            if args.stage == "build":
                return
            self.stopped()
            self.dev("deploy")
        self.version("installed")
        if args.stage == "deploy":
            return
        boots = list(BOOTS) if args.stage == "all" else [args.stage]
        try:
            for name in boots[boots.index(args.from_boot or boots[0]) :]:
                with self.step(name):
                    self.boot(name)
        finally:
            self.memory(original)
        self.integrity()


def main():
    args = arguments()
    if args.dry_run:
        print(
            json.dumps(
                dict(
                    target=str(TARGET),
                    options=vars(args),
                    boots=BOOTS,
                    minimum_seconds=1200,
                    minimum_native_batches=500,
                )
            )
        )
        return
    os.umask(0o077)
    base = ROOT / "target/helios-stack-01b"
    base.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(dir=base))
    print(out, flush=True)
    run = Campaign(out)
    status = "FAIL"
    try:
        run.execute(args)
        status = (
            "PARTIAL"
            if any(r["status"] != "PASS" for r in run.results.values())
            else "PASS"
        )
    finally:
        (out / "summary.json").write_text(
            json.dumps(
                dict(
                    stage=args.stage,
                    status=status,
                    boots=run.results,
                    graphical="NOT_RUN",
                    admission="PARTIAL",
                ),
                indent=2,
            )
        )
        files = sorted(out.iterdir())
        (out / "SHA256SUMS").write_text(
            "".join(f"{sha(p)}  {p.name}\n" for p in files if p.is_file())
        )
    print(status)


if __name__ == "__main__":
    main()
