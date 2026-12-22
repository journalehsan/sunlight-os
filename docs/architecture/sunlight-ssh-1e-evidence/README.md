# SSH-1E evidence

The milestone report and results ledger describe the scope of each
pass. Serial logs are from disposable native release guests and include
the runner's process cleanup records. Guest stdout is hex encoded in
`[NATIVE-C-STREAM]` lines; it is also shown decoded in the guest driver
logs. ISO build identities record the exact executable hashes. ISOs and
packet capture files stay under `target/ssh1e/`.

`unpatched-check.log` reproduces the four TCP and two UDP descriptor
imports and the unresolved `libc::EINPROGRESS`. The first patched build
exposed missing `into_std` return paths, socket TOS methods, and the
linger borrow. Two guest attempts exited with `InvalidInput` before
the conversions marker: first the TcpSocket listener registered both
directions, then `TcpListener::from_std` bypassed the corrected native
registration. These attempts are retained separately.

`compile-*.log` records the locked SSH dependency checks. The AWS-LC
log is an excerpt; the full local log is under `target/ssh1e/`.
