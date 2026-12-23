# SUNLIGHT-UAC-VFS-03 — Sanitized evidence

The first release attempt stopped before boot in pre-existing work on the
launcher: `ResolvedApp::from_path` returned `Result` at two `Option::and_then`
call sites. The unrelated workspace edits were preserved. This attempt is
kept in `target/uac-vfs-03/build.log`.

The hosted VFS suite ran with the new feature. It retained the independent
UAC-VFS-02 fixture failure: `/etc/gitconfig` stat returned success (0) where
`boot_root_seed_precedes_registration_and_writable_service_publication`
expected ENOENT (2). The other 113 tests passed.

The first console harness waited for markers beyond the 200-byte TTY
transcript limit. It reported false failures despite successful VFS commit
events and zero exit statuses. R2 used the VFS/UAC events, exit status and
ordinary readback. The live and installed guests report their boot source:

```text
[BOOT-SOURCE] media=1 installation=none
[BOOT-SOURCE] media=0 installation=75dd2f63-faa5-4fda-8190-b3236e4b928a
```

The four primary console cells each created and read back a file, replaced
its contents, created and listed a directory, and rejected ordinary removal.
Each successful frontend required the same UID/GID before and after commit
and a stale reply from the second commit to exit zero. The installed KVM
guest recorded these independent lifecycle events:

```text
[UAC-VFS-03] committed Create slot=a pid=42 uid=0 gid=0 session=1:1
[UAC-VFS-03] committed Replace slot=a pid=44 uid=0 gid=0 session=1:1
[UAC-VFS-03] committed Mkdir slot=b pid=46 uid=0 gid=0 session=1:1
[UAC-VFS-03] Cancelled id=67:5
[UAC-VFS-03] SaveOrdinary id=67:6
[UAC-VFS-03] expired id=67:7
[UAC-VFS-03] retired id=67:8
```

The live KVM race used two real processes in the same console session.
An ordinary native executable resolved and completed while the first
request was pending. The second process replaced the same leaf after
separate approval. The first process then retried with its approved but
stale destination. A regular `cat` returned `racewin`:

```text
[UAC-VFS-03] unrelated native spawn settled while request pending
[UAC-VFS-03] committed Replace slot=a pid=44 uid=0 gid=0 session=1:1
[UAC-VFS-03] consumed id=67:3 result=3
[UAC-VFS-03] consumed id=67:2 result=7
[UAC-VFS-03] stale destination retry refused
```

In Graphical Terminal, the `desktop-kvm/terminal.ppm` capture showed numeric
UID/GID 1001, the ordinary protected mkdir denial, RunAs refusal, requester
cancellation and stale retry, and primary-console review refusal. This was
one graphical login and did not involve a second local login or a nested
PTY. No graphical approval was asserted.

The live RunAs probe exercised real ticket delivery and `/bin/id` spawn.
Replay published one UID/GID 1000 child in total. The six-second expiry case
published no child. The retirement case exited with an unused delivered
ticket; the broker logged its removal. A new ordinary RunAs request then
published a child:

```text
runas probe: completed ticket denied=true
runas probe: expired ticket denied=true
[UAC-VFS-03] RunAs recipient retired pid=44 tickets=1
```

The default Alpha console refused both commands and published no child.
The isolated mounted KVM guest explicitly mounted the disposable auxiliary
FAT volume at `/mnt`: RunAs read the synthetic marker and its ordinary child
could not copy data onto the attachment. The two live console runs without
this topology could not find the FAT read control.

The VFS restart attempt reached the supervisor, which replied `not-found`
for `vfs_server`. That command's zero exit status does not indicate a
restart. For UAC, separate live KVM guests held a delivered RunAs ticket and
an approved consent request across supervisor restart. The old RunAs ticket
failed its spawn 60 ms after delivery and published no child. The stale
consent endpoint rejected the commit and VFS logged no publication for the
target. The follow-up shell read did not complete, so there is no separate
readback after restart:

```text
[UAC-VFS-03] RunAs ticket delivered before issuer restart
[UAC] Registered as 'uac'
runas probe: old issuer ticket denied=true elapsed-ms=60
[UAC-VFS-03] Approved id=67:1
[UAC-VFS-03] old consent issuer endpoint unavailable
```

The attempt with incorrectly typed unit names is preserved separately.

See the [results ledger](sunlight-uac-vfs-03-results.json) for the observed
qualification scope. Prior UAC-VFS-02 evidence remains separate and does not
qualify either new operations or outstanding launch-ticket races.
