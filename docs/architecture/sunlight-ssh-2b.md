# SUNLIGHT-SSH-2B — native public-key authentication

December 22, 2026. Isolated development fixture only. See the
[results ledger](sunlight-ssh-2b-results.json). The fixture identifies a
connection. It does not create a Session Manager session or grant a shell,
command, PTY, forwarding, file transfer or filesystem access.

## Lifecycle and authority

1. The [SSH-2A identity owner](sunlight-ssh-2a.md) loads
   `/state/SSHKEY.BIN` before binding. The harness checks the presented
   public key against the externally enrolled fingerprint and uses strict
   OpenSSH host verification. The one-use listener closes upon accepting a
   peer. QEMU is restricted and only forwards a temporary host loopback port.
2. The russh offer callback may solicit Ed25519 proof. It does not check
   eligibility or change authentication state. Only russh's verified-key
   callback may ask UAC for authorization. Password, keyboard-interactive,
   anonymous and root login are disabled.
3. The kernel admits this request only between the designated fixture and
   the boot-selected UAC process. UAC uses the live Account backing records
   in `/etc/passwd` and `/etc/shadow`. The account must have a non-root UID
   and GID, a unique login and a single, unlocked Argon2id shadow entry.
   UAC checks account status without validating a password. An enabled
   account still needs an explicit public key policy entry. Any mismatch
   or unavailable service or record denies the request.
4. UAC reads the current `/state/SSHAUTH.BIN` on each proven attempt. This
   fixed 512-byte slot holds up to eight Ed25519 grants bound to login, UID
   and GID. VFS admits an exact read only from the isolated UAC owner on
   protected FAT. Ordinary opens, case aliases and metadata or namespace
   changes of the record are denied. The SSH process has no raw access to
   that record. User keys and the server host identity remain separate.
5. UAC returns UID/GID without a capability. The handler records the values
   by connection and drops them when the connection ends. No code switches
   the process UID, creates an Account session or issues a spawn grant.

The fictional fixture uses the normal Account backing format. The public
key index cannot create users. A removed or disabled account is denied
even with a matching key. Account does not expose a durable per-creation
ID, so the operator must remove rows before recycling an exact login/UID/GID
tuple. This milestone does not add Account mutation or installed startup.

## Offline provision, display, remove and replace

Use the existing SSH-2A host operator authority. Stop the fixture, hold
the exclusive operator lock in the private state directory, and use IDs
from the intended Account inventory. Pass public key files only. The tool
prints the account association and public SHA-256 fingerprint.

```sh
python3 tools/ssh-russh/authorized_keys.py "$slot" \
  --allow iris 2101 2101 "$first_public_key" \
  --allow iris 2101 2101 "$second_public_key"
python3 tools/ssh-russh/authorized_keys.py "$slot" --list
```

Build a complete replacement slot. Omit a row to remove a key; substitute a
new public key to replace it. Omit all rows for an account to revoke SSH
eligibility; no `--allow` options yields an empty policy. Copy the enrolled
state volume offline into a fresh private generation and install the slot:

```sh
mcopy -o -i "$new_disposable_state_disk" "$slot" ::SSHAUTH.BIN
mcopy -i "$new_disposable_state_disk" ::SSHAUTH.BIN "$verification_slot"
cmp "$slot" "$verification_slot"
```

Sync the detached volume and use SSH-2A generation publication discipline.
Keep the same external host pin, attach only the approved generation and
never automatically fall back to older keys. Subsequent attempts on the new
generation read the replacement without a cache or grace period. This path
has no live key mutation RPC or revocation of already authenticated
connections. Client private keys stay on the host client.

FAT is plaintext at rest. Raw disk access, backups or rollback can expose the
host identity or restore authorization. No physical power-loss guarantee,
secure erasure, encrypted store or production credential readiness is claimed.

## Reproduce

```sh
bash tools/ssh-russh/prepare.sh
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh \
  build --release --locked --offline --manifest-path tools/ssh-russh/Cargo.toml \
  --target-dir target/ssh2b/app --bin ssh-1g
python3 tools/native-c/guest.py --identity-test --ssh-auth-test --isolated-release \
  --build-only --net --restrict-net --cpus 4 --cases tools/ssh-russh/ssh-2b-cases.json \
  --out target/ssh2b/new-build
python3 tools/ssh-russh/auth_vm.py target/ssh2b/new-build target/ssh2b/new-matrix
```

The positive check requires OpenSSH to report authentication and the server
to refuse its channel open. A public-only client file exercises discovery
without a signing key. Timing separates Account lookup from OpenSSH process
wall time, which also includes transport and shutdown. Mapped bytes are
samples rather than resident high water measurements. Quota reacquisition
does not test memory pressure or targeted eviction.

All five rows passed: KVM at 1 and 4 vCPUs with 512 MiB and 2 GiB,
and TCG at 4 vCPUs and 2 GiB. OpenSSH completed six authentications and
received six channel refusals; 24 attempts were denied. The original
generation accepted two different authorized keys. Across three cold
boots of its replacement, the old keys were denied and the replacement
key worked with the same externally pinned host identity. The offer-only
client reached discovery and exited without a verified-key callback.

Each connection ran in a newly launched SSH owner. The runner observed
30 peer reaps with zero owned frames and descriptor references; sampled
live socket and waiter counts returned to zero, all Tokio tasks joined,
and every owner reacquired its 1 MiB protected allocation after worker
exit. The peak sampled mapping was 8,753,152 bytes. UAC creates no
connection record or capability; a live UAC-only restart and a full IPC
and Mio census are separate gaps. Account lookup was below the 10 ms
clock resolution in KVM and at most 20 ms in TCG. OpenSSH process wall
times were 279–620 ms including the handshake, fixed denials and shutdown.

The [sanitized matrix](sunlight-ssh-2b-evidence/matrix.json) contains
the per-round verdicts and resource samples. The raw private run is in
`target/ssh2b/matrix`; it does not contain exported client private keys
or raw state images. The SSH-2A and SSH-1G native regressions passed.

## Baseline VFS regression

Both failures reproduce on pristine `ad1ee4894`. With default VFS
features the test unwraps a missing wire reply at `file_channel.rs:111`.
With `native-c-guest-seed,vfs-c2i1-candidate`, its `/etc/gitconfig`
check returns success where it expects ENOENT. The seed file was added by
`ab185c8c9`. Neither failure originates in SSH identity integration.

## SSH-2C entry criteria

1. Qualify managed enrollment and upgrade, VFS restart and stale handles,
   read-only refusal, interruption recovery, and storage confidentiality
   and rollback policy. Add authorized live administration with a stable
   account creation generation or transactional key removal before reuse.
2. Use the existing supervisor for authenticated service identity and
   non-inheritable capabilities. Prove exact peer identity and retirement
   across restart, exec, timeout and PID reuse. Qualify unrelated-service
   denial and descriptor transfer in the intended installed profile.
3. Define a short-lived, single-use Account grant bound to one proven
   connection, account generation, purpose and recipient. Session Manager
   must consume it once and fence cancellation, disconnect, eligibility
   changes, restart and reuse. Qualify Account mutation and session authority
   before launch; leave the listener and host identity with the SSH owner.
4. Qualify concurrent connection, socket, waiter, Mio, IPC and grant
   settlement; separately prove protected-memory pressure and targeted
   eviction refusal. Retain the independent ring, AWS-LC, VFS, storage
   and OpenSSH disconnect receipt gaps from SSH-1G and SSH-2A.
5. Keep PTY, shell, remote command, file transfer, password login and
   persistent startup outside SSH-2C unless separately qualified.
