# SUNLIGHT-STORAGE-01A — canonical recovery and FAT resilience

The STORAGE-01 report is the historical Generation 10 refusal. The same
installation (38c48f7a-43bb-4dc0-ab08-68c4d3eb546f) is now stopped after
three clean Generation 12 cold starts. No repair was required.

## Recovery

Verified UUID e44cea13-571a-4ca5-99f5-d9b683f4869f, PID 657344 and all
three block paths. Private evidence under vm/logs: storage-01a-before.tar,
storage-01a-qmp.log and storage-01a-quit.log. QMP reported host-qmp-quit.
PID absent, dev.sh stopped, fuser clear before inspection.

* qemu-img check passed before deployment and after cleanup. GPT BIOS
  2048–4095, ESP 4096–1052671. Generation 8 dev-previous and Generation 9
  dev-pre-home remain alongside dev-home-previous (11).
* SUNHOME: GPT 2048–522239. Read-only offset FUSE export and fsck.fat -n:
  37 files, 21655/129534 clusters, then 34 files, 21653 clusters after
  cleanup (220940288 bytes free). stg01 21648, sub 21653, test.txt 21654,
  moved 21655, two words.txt 21656. No accented entry or lost chain.
* SUNSTATE: 18 files, 125 then 126 of 129022 clusters. Primary signature
  cleared at 510–511 by tools/ssh-dev/provision.py for BIOS exclusion.
  Both volumes had FAT[1]=0x0fffffff, no dirty indication or allocation
  errors. Unknown FSInfo free counts are deliberate (invalidate_fsinfo).
* KV SHA-256 at recovery f4467ed7367c2ec1fac50c8df8700fdadd807cd2c6ca63020fb27b9535d96377
  matched the original. Desktop use changed KV (9 to 10 live keys);
  e8b255eaff117eef8183b20dbc45c17497b765643595ed19f8a77bbbd7958153
  remained stable across the last two boots. No per-key equivalence claim.
  SSHKEY.BIN 7b90215da9c697d2faf65366718a9021acb8bdfaa59ed9e79af88dcc3882ed54
  and SSHAUTH.BIN 9b5cc3a3e5cdbb47e28317d5530d0ba1638005f3d12c6be877b7cf844f1c1655
  matched throughout. Public slot matched pinned known_hosts.

## Failure and repair

Generation 10 split_parent rejected café.txt as non-ASCII before any
directory write. FatFs::mutation poisoned Home on every error. Persian
and binary operations failed downstream. State released, Home could not
sync; the lost withdrawal left Settling, so ACPI EIO became guest EBUSY.

Generation 11 reused staged VFAT UTF-16 support and mutation tracking.
Generation 12 separates invalid names, unsupported encoding and ENOSPC,
and checks sampled free clusters before extending files. Missing entries
and permissions retain their own errors. Ambiguous partial mutations,
block errors and unsafe metadata failures remain fenced; metadata and
device failures can both surface as EIO. Shutdown walks each mount once,
retains the first failure, returns undetached work to Closing and keeps
the transport fence. Busy ownership, unclean media and failed sync
cannot claim clean release. No native media fault or disk-full injection.

The hosted failure was a fixture error: RESOLVE_PATH requires
vfs-c2e-candidate; default dispatch returned None. With that feature
enabled /etc/gitconfig exists since ab185c8c9. Check both readable and
missing paths in the enabled profile. Default publication, write and
retirement remain checked. Hosted: FAT 27, FS 153, VFS 111 default and
115 candidate, including malformed UTF-8 and independent attachments.

## Installed evidence

Canonical build/deploy/start/verify, Generation 12 kernel
97686bca3f88d1d3058d29aa143d60c812a630174d93bac8ef26de4ed29937f7,
resources fabfe3a5ff55d863fcab2b2f48961d1c72c843141145ba370d4a9374d69fdf76.
Serial logs 01a-11.log and 01a-12{a,b,c}.log: UEFI installed boots,
authenticated SSH UID 1000, both leases synchronized and released,
storage errno 0, zero descriptions, refs, mapping users, pending blocks,
transport, pending flush and retained data before S5. Each controller
still reports 20480 retained DMA bytes, not reclaimed before S5.

In /home/user/stg01a, in order: hello.txt, résumé.txt, Grüße.txt, Café.txt,
گزارش.txt, سلام دنیا.txt, آزمایش ذخیره‌سازی.txt, گزارش شماره ۱۲۳.txt,
Latin گزارش.txt. Wrote check-0 through check-8 plus LF, enumerated, read,
renamed with r- prefix, reread after full update and compared each via
mtype and cmp offline. bad? rejected before successful writes on both
builds. PDF copy 115543 bytes matched source and post-update SHA-256
9f0e3ad175e847529057fe01bbdf141068ac74b6b42817dd3a5a08e00186afd2.
Slow separate copy interrupted via PTY Ctrl+C at 13%; all 371200 bytes
matched the source prefix. No full multi-MiB throughput claim.

Files created Desktop/New Folder; desktop and SSH saw it after update.
Editor saved editor-after plus LF to an explicit Home path and reopened
it after update (01a-saved.ppm, 01a-reopened12.ppm). Untitled Save As
showed /tmp and was cancelled (01a-saveas.ppm); persistent default unverified.
Recorder's Music/Recordings existed, but capture returned microphone
unavailable or service failed (01a-capture.ppm); no WAV save claimed.
UID 1000 denied /root and creation under /state. Other-owner denial
covered on host only; protected directory metadata hiding remains open.
Removed named fixtures, including prior Documents/stg01 and empty sub.
Third boot confirmed absence. Application-managed settings were retained.
