# SUNLIGHT-DEVVM-00 — PARTIAL · 2026-12-24

The installed VM is stopped. No prior INST-1 installation, vars, SSH state or
recovery manifest was found under target, home or accessible temporary storage.
The only QCOW2 was ~/vmware/sunlight.qcow2, the secondary disk of runs.sh:
10 GiB, 324 KiB allocated, no backing, modified Dec 22 01:58:04 +0330.
Only its first 64 KiB mapped; no possible installed ESP. Preserved untouched
(state unknown). No running QEMU or active use detected. One new installation
used the existing INST-1 verified GPT/ESP installer, INST-1A lease, UUID/QMP
checks and ACPI stop. No snapshots, restoration or reformat of prior media.

**Build provenance.** HEAD 47bae5aad failed in Voice Recorder (unhandled
ReadOnly/NotEmpty); 2eb34f874 lacked runas/vfs_consent modules. Used archived
98a5db948 sources with two unused runner files from its successor, cached
build outputs and local hello-linux.elf. The first packaging attempt lacked
21 embedded inputs; built prerequisites using runs.sh recipes and retried.
This is an older SSH development baseline, not verification of HEAD.
The installer matched staging hashes; live info reported keep. After Cargo
clean comparison may be unknown until Limine is available again.

**Operation.** From the checkout use `./tools/vm/dev.sh status`,
`./tools/vm/dev.sh start` (optionally `--headless`), then
`./tools/vm/dev.sh info` after kernel entry. Log in normally on VGA,
use VirtIO for desktop. Use `./tools/vm/dev.sh ssh` or
`ssh -F vm/ssh/config sunlight-dev` in a real terminal, then `exit`.
Use `./tools/vm/dev.sh reboot` or `./tools/vm/dev.sh stop`.
Second start refused as busy. Keep private vm/ together outside Cargo;
SUNLIGHT_VM_DIR selects another prepared root (SSH config uses absolute paths).
Keep dev/{vm.json,installation.json,disk.qcow2,vars.fd}, ssh/ and its
64 MiB SUNSTATE sidecar together. Legacy snapshots do not cover SUNSTATE.
The sole staging.iso is offline; ELF/resources support freshness comparison.
Serial and QEMU logs keep one previous generation. QMP: vm/dev/qmp.sock.

**Storage.** df -h /home: 475G total, used/free 249G/221G to 247G/223G.
Repository du 255.3 to 189.5 GiB. File allocations are not exclusive blocks.
No build/ or release tree initially; root target only Cargo (536 MiB).
One cargo clean removed 1,741 files. Removed 744 generated native/Python
probe ISOs (39.5 GiB), their 744 iso_root trees (31.8 GiB) with serial
records preserved, and nine byte-identical FastLane staging kernels (2.1 GiB).
Removed temporary build sources and duplicate symbol output. Kept caches,
FastLane replay images, fault controls, SunFS/FAT fixtures, reports, logs
and screenshots with uncertain evidence requirements. Before: docs/audit
logs ~812 MiB, PNG ~132 MiB; .fastlane-evidence 114 GiB including ~1.9 GiB
logs and 16 GiB snapshots; tools/tests/fd-description 8.4 GiB; unrelated
/tmp/sunlight-files-ui-01a-baseline 1.4 GiB retained. Local per-file ledger
vm/run/images.jsonl: path, virtual bytes, allocated bytes, format, backing,
mtime. All 825 ISOs are generated test media, not installed state; 81 retained
(60 FastLane replay, 7 retirement controls, 14 SunFS). 276 raw fixtures kept
as potential evidence; three .raw icon assets are not disks.

**Qualification.** KVM q35 x86_64, OVMF, four CPUs, 2048 MiB, VirtIO
1280x720 requested, existing SATA boot. QMP and guest media=0 agreed.
Times in seconds from QEMU process start to first observed kernel banner,
authenticated F2 desktop switch and SSH listener; stop includes wrapper
and lease release. Listener is not authentication. No comparison to the
approximate five-second reference. Final series allowed 4.2 s after wallpaper
decode before connecting; this is an observation, not a readiness guarantee.

| Boot | Banner | Desktop | Listener | S5 stop | SSH |
|---|---:|---:|---:|---:|---|
| 1 | 4.9 | 6.9 | 6.3 | 0.5 | sized PTY passed after pipe refused |
| 2 | 3.0 | 5.2 | 4.5 | 0.4 | worker panic, reconnect passed |
| 3 | 3.1 | 5.2 | 4.6 | 0.7 | prompt then panic, rebind timeout |
| 4 | 2.9 | 5.1 | 4.5 | 0.4 | passed |
| 5 | 3.0 | 5.1 | 4.5 | 0.4 | passed |
| 6 | 3.0 | 5.1 | 4.5 | 0.6 | passed |

SSH-2A–2D.1 host identity, authorized key, UAC/Session Manager and native
PTY were reused. Strict loopback public-key login as user (1000:1000);
pwd /home/user, hostnamectl sunlight 0.3.11111-alpha.3, uptime and sysfetch
worked. Use QMP/serial for hardware: hostnamectl incorrectly reported BIOS.
Local Terminal PID 49 reached visible window and prompt alongside SSH PID 44.
KV devvm00e44c was absent, written alive on boot 1, recovered on 2/4/5/6,
deleted and read back absent on 6. This proves KV, not persistent home/root
or migration of existing UAC data. Machine, installation and host key stable.
DEVVM-01 can target this disk. Deployment remains unqualified: no update
path, HEAD build failure, and early SSH native readiness timeouts in Tokio.
See sunlight-devvm-00-results.json for exact bytes and identities.

Changes (+/-): .gitignore 1/0, AGENTS.md 29/1, tools/runs.sh 2/2,
tools/vm.py 18/1, tools/vm_install.py 3/0, tools/vm/dev.sh 13/0,
this report 82/0 and results 32/0. No new Python files.
