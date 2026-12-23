# SUNLIGHT-UAC-VFS-02 — Sanitized native evidence

The following excerpts are from disposable guests using the fixture ISO
and disk identified in the [results ledger](sunlight-uac-vfs-02-results.json).
Only synthetic account names, paths, and boot and process coordinates
are included. Numbers separated by colons are PID, incarnation, and
address-space generation.

Installed KVM and TCG both reported the same disk installation and no ISO.
The installed KVM run published both identities and the administrator
shell still returned UID/GID 0 afterwards:

```text
[BOOT-SOURCE] media=0 installation=d1789174-a8c1-49c2-bed7-e95b2fffd18b
[RUNAS] published command=/bin/id requester=44:93:104 uid=0 session=Some(SessionRef { id: 1, epoch: 1 }) child=45:94:106 uid=1000 gid=1000
[RUNAS] published command=/bin/id requester=46:95:108 uid=0 session=Some(SessionRef { id: 1, epoch: 1 }) child=47:96:110 uid=1001 gid=1001
```

| Installed console observation | Result |
| --- | --- |
| Wrong administrator password | Exit 1; no child published |
| Correct password, UID/GID 1000 and 1001 | Both exit 0 and report the assigned numeric credentials |
| Empty password entry followed by a fresh request | Cancel exits 1 and publishes no child; subsequent reauthentication succeeds |
| Ordinary child attempts synthetic root-private read | Exit 1; original administrator reads the same file successfully |
| UID 1000 creates and removes a home directory | Both exit 0 |
| UID 1001 attempts mkdir in UID 1000's home | Exit 1; permission denied after correct UID/GID publication |
| Copy from synthetic tmp source, then cat in own home | Both exit 0; copied bytes present |
| Root target and shell executable | Both refuse; no child published |

The live KVM FAT fixture shows the attachment and the same effective
identity for both operations. Reading returned the synthetic marker
`SUN-RUNAS-AUX`. Copy to the volume exited 1 with permission denied:

```text
[FSTAB] automatic VirtIO mounted runtime=2 /mnt
[RUNAS] published command=/bin/cat requester=43:94:100 uid=0 session=Some(SessionRef { id: 1, epoch: 1 }) child=44:95:102 uid=1000 gid=1000
[RUNAS] published command=/bin/cp requester=46:97:106 uid=0 session=Some(SessionRef { id: 1, epoch: 1 }) child=47:98:108 uid=1000 gid=1000
```

The isolated live SSH fixture passed 33 checks on each accelerator:
home and shared tmp operations, private-path denials, mounted read and
write refusal, ordinary RunAs refusal, and reconnect. The second
synthetic account passed 9 checks, including its own private home and
refusal to cross into the first user's home. A graphical Terminal in
the second account ran alongside SSH in the first account. Their
synthetic private files were isolated and the shared tmp control was
readable from SSH. The default Alpha image refused both old and new
command syntax without publishing a RunAs child.
