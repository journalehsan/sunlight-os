# SUNLIGHT-STORAGE-01B — persistent desktop defaults

Generation 15 installed and stopped. Both artifact hashes matched after
each of two consecutive cold boots. See sunlight-storage-01b-results.json
and private vm/logs/01b-15{a,b,c,d}.log (creation, two boots, cleanup).

* **Defaults PASS for UID 1000.** Shared file operations match the process
  UID to the account Home in the first 4096 bytes of /etc/passwd. Files
  showed Home. Editor and Writer retain selected parents, otherwise use
  Documents, then Home. Calendar uses Home for legacy import; KV remains
  primary. Writer and Calendar changes were built, not exercised visually.
  Generation 13 still embedded an old Editor; independent deployment
  changed its live digest after reopening. Added both missing document
  apps to kernel prebuilds. Shared libc and resident Dialog required full
  deployments. An unsaved Editor blocked ACPI; discarded only test edits
  and used guest shutdown. No forced stop.
* **Editor PASS for persistent default and bytes, PARTIAL for Persian UI.**
  Dialog previously replaced inaccessible paths with /root. Save now keeps
  the requested path and shows the filename field. Dialog cannot list
  private Home or stat the target; a second Save explicitly authorizes
  possible replacement even for new names. The app performs the write.
  Cancelled untitled Save As, reopened and saved mixed clipboard/keyboard
  text as stg01b.txt. Dialog clipboard paste was denied. Renamed via SSH
  to گزارش.txt, reopened via Files in a fresh Editor, appended “ edited”,
  verified unchanged bytes after first Save As confirmation, then saved
  under that Persian name. Exact UTF-8, no LF. Persian displayed as
  question marks in Editor and Files. No native Persian IME demonstrated.
  Screens: 01b-15default, 01b-overwrite, 01b-reopen (.ppm).
* **Virtual capture and storage PASS; physical BLOCKED.** Host PipeWire
  sources available; dev QEMU omitted audio despite registered audiod.
  Reused test.sh intel-hda/hda-micro with backend none. HDA detected
  input; Recorder passed input_available/open/start and audiod owner
  checks. Two captures failed with FAT-backed scratch; moving transient
  sessions to /tmp restored capture without changing service deadlines.
  Silent 917 ms preview ended, Save As published to Music/Recordings
  (slow FAT staging), ffprobe confirmed PCM. After Recorder exit and
  reboot, Melody Mina reopened the saved WAV through EOF (01b-played.ppm).
  No host capture, audible output or Recorder file import claim.
* **Secondary identity BLOCKED.** SSH useradd denied; root Terminal
  useradd stg01b failed at the first passwd write. Account list and /home
  unchanged. No secondary login or cross-user read/write/delete proof.
  UID 1000 could not list /root directly or via parent traversal, nor
  create /state/stg01b. State names were visible; no protected content
  confidentiality claim. Hosted private_home_roundtrip_and_rejected_names passed.
* **Regression PASS.** Files-created Desktop/New Folder survived. First
  cold boot exceeded SSH listener deadline; same PID subsequently passed
  verification. Both boots matched installed hashes and authenticated.
  SSH key and authorization hashes matched 01A. KV reopened with 10 keys;
  store hash stable on first reboot, changed with desktop use and stable
  through cleanup (no per-key claim). Both leases released with zero
  pending work before S5; 20480 DMA bytes retained per controller.
  Guest and offline listings confirmed cleanup, original Home free count
  restored. qemu-img check clean. Final system allocation 1339052032
  bytes; retained generations 8, 9 and 14 add 801308672 data bytes.

## Capacity before deployment (Generation 12, stopped)

Read-only QEMU FUSE, sfdisk, FAT metadata and mtools. Units below are
bytes; used/free counts cover data clusters, excluding filesystem overhead.

| Device | Virtual | Host allocated | Layout (512-byte LBAs) | Used | Free |
|---|---:|---:|---|---:|---:|
| disk.qcow2 | 17179869184 | 1137725440 | GPT BIOS 2048–4095 (1 MiB, no FS); FAT32 ESP 4096–1052671 (512 MiB) | 211718144 | 324083712 |
| home.raw | 268435456 | 45969408 | GPT FAT32 2048–522239 (254 MiB) | 44345344 | 220940288 |
| state.raw | 67108864 | 1118208 | protected FAT32 at offset zero (64 MiB), no partition table | 64512 | 65994752 |

The 16 GiB disk has 15,871 MiB outside partitions including alignment
and GPT metadata (15,870 MiB after the ESP including backup GPT).
Home is a separate 256 MiB device with 2 MiB outside the partition.
Its 129,534 × 2,048-byte data area minus 21,653 occupied clusters leaves
210.71 MiB. State has 129,022 × 512-byte data clusters.

Generation 12 kernel and resources total 211,219,029 bytes. Counting
distinct mapped qcow2 data clusters beyond the active map, generations
8, 9 and 11 together retain 599,982,080 bytes (incremental in that order:
532,742,144; 58,785,792; 8,454,144). Shared clusters count once; qcow2
metadata is excluded. These snapshots do not cover Home or State.

For multi-GiB Home, a larger dedicated virtio volume fits the current
ownership model. Qualify larger FAT geometry, free-space accounting,
sync cost and recovery first. Using the system disk tail requires a
supported writable attachment path and separating Home from system
snapshot rollback. For SunFS, qualify VFS attachment, ownership, Unicode,
crash recovery and lease withdrawal before a verified offline copy,
identity switch and rollback exercise. No layout changes made.
