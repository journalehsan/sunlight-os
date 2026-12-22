# SUNLIGHT-SSH-2A — managed development host identity

December 22, 2026. [Results](sunlight-ssh-2a-results.json). Development only.
This owner runs offline in a separate, short-lived managed guest. The installed
desktop does not launch it. It needs neither persistent root nor a user home.
No inbound forwarding, authentication success, shell, or session is involved.

Two fresh managed state disks produced distinct fingerprints. The first
survived five cold boots, the second one. Two independently reaped owner
processes per boot completed 240 encrypted denials in total, recovered
protected allocation quota and returned socket references to zero. Both
disks refused changed manager bindings. These are isolated installations
of the owner, not upgraded desktop images. See the ledger for failure cases.

## Storage decision

* [SecretStore](../../sunlight-libc/src/secret_store.rs) uses HostKeyAdmin,
  private staging and atomic visibility under /etc/sunlight. This is tmpfs;
  RequireDurability fails. Its publication path is unsuitable across boots.
* [KV](../filesystems/vfs-persistent-kv-migration.md) selects protected FAT
  or session logs, with separate daemon attestation, replay and file sync.
  Its log ACLs, CRC and broker are neither an SSH owner nor encryption.
  No private material goes through KV. [SunFS](../filesystems/sunfs/sfs-5b6-real-backend-drain-allocator-reuse.md)
  has no qualified native mount for this purpose.
* [FAT assessment](sunlight-storage-persistence-01.md): existing-file overwrite
  and file sync are usable on a dedicated protected SUNSTATE superfloppy.
  Namespace creation and directory barriers are not reliable. The operator
  creates a fresh zero-filled 512-byte 8.3 file before attachment. VFS
  synthesizes root:root 0600 and rejects ordinary opens including case
  aliases. No generic create, rename or truncation authority is added.
  Never attach this volume to ordinary /mnt, /boot or another guest.
  The label selects a route; it does not authenticate the medium.
* **Plaintext at rest.** Require a trusted host, private operator directory
  on protected storage, controlled snapshots and exclusive offline ownership.
  Anyone with raw disk, hypervisor, backup or host account access can copy
  the identity. No rollback resistance, secure deletion or physical power-loss
  guarantee. FAT file sync, close and reopen are followed by host fsync of the
  detached image and atomic publication of a public generation pointer with
  directory sync. A single sector is not assumed atomic. Never retry an
  uncertain write on the same medium. Preserve and quarantine failed generations.

## Boundary and recovery

The isolated native-C bootstrap runner publishes the kernel-discovered
protected mount through the existing handoff. Only its selected native child
gets HostKeyAdmin, SecureRandom and Network. This is a trusted fixture build:
the operator controls the runner, cases, binary and boot configuration. Do not
accept arbitrary case files or boot media. The copied OPEN checks capability,
native owner and exact path; VFS rechecks resolved path and protected FAT
source. Ordinary desktop builds cannot opt into this owner by passing argv.
The unrelated root case has no owner grant. The runner serializes owners;
the host locks the audit file. This is not multiwriter filesystem CAS.

[Ring 3 owner](../../tools/ssh-russh/src/identity.rs) uses SSH-1F's entropy
guard and getrandom 0.4 callback, russh's Ed25519Keypair and SHA256 fingerprint.
The bounded record contains version, installation and independent manager
UUIDs, seed, corresponding public key and reserved zeros. The owner rederives
the public key and checks the external pin on every load. The buffer zeroizes
on normal drop; not all syscall, VFS, stack, panic or device copies have
proven scrubbing or residency. Never export disk contents or memory dumps.
The public pin is independent of the volume. A new VM must receive a fresh
manager UUID outside the image; copying both the image and manager identity
is indistinguishable from the original. The manager is the trust anchor.

Build from the repository root after [SSH-1F](sunlight-ssh-1f.md) preparation:

```sh
bash tools/ssh-russh/prepare.sh
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh \
  build --release --locked --offline --manifest-path tools/ssh-russh/Cargo.toml \
  --target-dir target/ssh1g/app --bin ssh-1g
python3 tools/native-c/guest.py --identity-test --isolated-release --build-only \
  --net --restrict-net --cpus 4 --cases tools/ssh-russh/ssh-2a-cases.json \
  --out target/identity-build
python3 tools/ssh-russh/identity_vm.py target/identity-build target/identity-check
```

The last command uses disposable state only. For development registration,
use a trusted installation.json from tools/vm_install.py, the stable external
VM UUID, and a new directory outside the checkout under a private, trusted
parent. Run only with the VM stopped. Use a dedicated generation volume.

```sh
python3 tools/ssh-russh/managed_identity.py initialize target/identity-build "$manifest" "$vm_uuid" "$state_dir"
python3 tools/ssh-russh/managed_identity.py verify target/identity-build "$manifest" "$vm_uuid" "$state_dir"
python3 tools/ssh-russh/managed_identity.py recover target/identity-build "$manifest" "$vm_uuid" "$state_dir" --previous "$old_fingerprint"
```

Initialize refuses an existing directory. Save the public current.json and
audit.jsonl separately. Verify after each compatible build change, preserving
both UUIDs, directory and external pin. No release hash enters key derivation.
For missing or invalid state stop, investigate and restore a known-good
matching generation offline or explicitly authorize recovery. Recovery
requires the prior pin (UNCOMMITTED only when there is no current pointer),
logs intent and completion, creates a new disk, retains old generations
and requires redistribution of the new pin. Audit records are local,
not tamper-proof. Loss of the entire external registration requires a
separately authorized new enrollment. Do not initialize a clone with the
original registration.

## SSH-2B prerequisites

1. Qualify a real managed installation and upgrade preserving the external
   binding; enforce unique manager IDs and exclude state from templates.
   Replace fixture-only authority with an authenticated, non-inheritable
   service grant before integrating a live service. Prove unrelated service,
   alias, FD transfer and concurrent writer denial.
2. Qualify live VFS loss/restart and stale handle refusal, interrupted writes,
   flush failures and power-cut recovery, clean read-only refusal, protected
   media custody and confidentiality. Resolve the VFS regression separately.
3. Complete independent CryptoVec pressure, targeted swap and wipe checks;
   measure Mio and IPC settlement. Prove OpenSSH disconnect receipt separately.
4. Before account integration specify protected authorized-key lookup,
   non-root Account binding, revocation and single-use session grants.
   No authentication, PTY or startup authorization follows from this gate.
