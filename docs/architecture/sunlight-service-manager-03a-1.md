# SUNLIGHT-SERVICE-MANAGER-03A.1

The SSH disconnect was caused by a development image embedding a PTY server
without the development shell handlers. The kernel now embeds the PTY server
built for its own Cargo profile. Single-session development SSH is restored.
**SERVICE-MANAGER-03B: NO-GO.** The development fixture still admits one shell
per worker, and complete resource parity is a separate acceptance gate.

This investigation uses the boundaries in [SERVICE-MANAGER-03A](sunlight-service-manager-03a.md),
[SSH-2B](sunlight-ssh-2b.md), [SSH-2C](sunlight-ssh-2c.md),
[SSH-2D](sunlight-ssh-2d.md), [SSH-2D.1](sunlight-ssh-2d-1.md), and
[SHELL-HOME-01](sunlight-shell-home-01.md). Full identities and gate results
are in the [results ledger](sunlight-service-manager-03a-1-results.json).

## Matched reproduction

| Image | Fresh boots | Public-key authentication | Interactive shells |
| --- | ---: | ---: | --- |
| Historical development image | 5 | 5/5 first connections | 2 sequential per boot |
| Repacked failing ELF and its exact resource archive | 5 | 5/5 | 0; disconnect after channel PTY request |
| Rebuilt pre-03A runtime | 5 | 5/5 first connections | 2 sequential per boot |
| Rebuilt post-03A runtime | 5 | 5/5 first connections | 2 sequential per boot |
| Failing ELF with only the fixture PTY bytes replaced | 5 | 5/5 first connections | 2 sequential per boot |
| Rebuilt pre-03A ELF with only the failing PTY bytes installed | 5 | 5/5 | 0 |
| Repaired development release | 5 | 5/5 first connections | 2 sequential per boot |

All rows used a fresh byte-checked copy of one provisioned SUNSTATE image,
with the same isolated host identity, dedicated test client, sole enrolled
account (`user`, UID/GID 1000, `/home/user`), default development Session
Manager bundle configuration, and strict server identity verification. The CD
guests used BIOS, Q35/KVM, host CPU, 2 vCPUs, 2 GiB, VirtIO VGA, legacy VirtIO
block and net, and one loopback SSH forward. Each host port was allocated
locally. No physical disks or developer VM state were used.

The exact historical working tree is unavailable. The older image is therefore
an artifact control. The source control pair used the pre-03A tree and applied
only the IPC, kernel, and service delta of 03A, with the same release features,
compiler, resource archive and initial state. This was a rebuild with staged
native inputs, including the existing SSH worker and `hello-linux.elf`,
rather than a clean-room build. The failing artifact's symbols and stripped
kernel matched the recorded historical hashes; the repack's ISO hash differs.
Three earlier runs also reproduced the original disconnect; two others did not
reach the session test. They remain separate from the matched five-run series.

## First divergent operation

The OpenSSH transport negotiated, verified the host and accepted the public
key. The guest reached the development listener and the Session Manager bundle
checks, and the transport reported a bound account. In the repack and both
matched controls, the PTY broker registered before Session Manager reached
`SERVICE_READY`; both prerequisites were present before the client connected.
OpenSSH opened a channel and got a successful `pty-req` reply, which
only acknowledged the channel request. The SSH worker subsequently resolved
both the Session Manager and PTY service (reply code `0x3`); its Session
Manager open call returned Account `ERROR (0xc2fe)`. No native shell
launched. The debugger recorded operation names, reply codes, and variants;
it did not inspect credentials.

The failing kernel contains a 33,280-byte PTY ELF without the
`SSH_PTY_CREATE (0xc214)` dispatch branch. The working PTY ELF is the same
length and handles the request. Session Manager issues this privileged call
before spawning the shell. Replacing only these bytes restores the original
kernel; the reverse substitution breaks the pre-03A control. The experiment
keeps the worker, Session Manager, resource archive, and guest setup fixed in
each direction. A current registry entry did not mean its binary supported
the development operation. There was no evidence of a stale endpoint or
reaping notification in the failing open. The earlier shared-address debugger
breakpoint without a matching instruction signature is inconclusive and
excluded from the causal trace.

The PTY server had been staged under a common release target path shared by
ordinary and development builds. The bad bytes establish a mixed profile;
the historical command that put them there was not recovered. The repair
stages and embeds the PTY server under the kernel build's `OUT_DIR`. The
existing `ssh_dev` feature still controls whether it gets
`ssh-shell-fixture`. The isolated native C guest still supplies its existing
broker. No runtime changes to Account, PTY operations, service ownership,
capability checks, generations, or reap-before-replacement are needed.
An ordinary Alpha build after the development build embedded the ordinary
PTY ELF and registered that service on boot.

## Native qualification and limits

The repaired fixture passed ten consecutive normal login/logouts and one
abrupt client kill. The probe observed UID/GID 1000, the shell prompt,
`pwd` returning `/home/user`, `sysfetch --plain`, command output and a
117×43 resize. It observed each shell PID reap and Session Manager retirement
with zero session records, PTY destruction, and distinct TCP sockets reaching
`Closed`. A second
authenticated client was refused while the first shell was usable. This is the
one-shell-per-worker rule documented by SSH-2D.1; the two-shell historical
runner check was sequential. The repair preserves the established admission
rule. Overlapping independent remote shells remain unqualified.

The 50-cycle native timezone probe passed in the repaired SSH guest, a
retained ordinary 03A guest, and the repaired ordinary guest with the same
disposable trusted-state option as the 03A pilot. In the repaired SSH guest
an established client
ran commands before and after the cycle series, and a fresh one connected
afterwards. Each timezone incarnation owned one live PID at readiness and
advanced generation after the prior exact reap. The probe checked stale
endpoint rejection, status ownership and PID/generation, fresh client replies,
and refusal to restart MemoryDB. It did not enable manager recovery or a
storage-owner restart.

The SDL runner was built and booted in an isolated checkout using 12 vCPUs,
UEFI, a disposable disk, and the requested 1280×720 option. The guest
screendump measured 1876×1085. A native screenshot shows the local graphical
Terminal's command output during a live remote shell. A separate close
action on the same boot detached the Terminal window and reaped its process.
Both the SDL run and the 2-vCPU SSH lifecycle run settled VFS before S5.

Read-only QMP snapshots after a single remote logout matched the post-03A
control: 37 IPC endpoints, 74 broker capabilities, 5 shared regions, no
service file references or auth grants, and 215,244,800 managed bytes in use
in both guests. After the full SSH and 50-restart series, both kept their local
console shell and one timezone instance; neither retained an SSH shell PID.
The counts matched again (38 endpoints, 76 capabilities, 5 shared regions,
one local auth grant, zero service file references), with 217,509,888 managed
bytes in use in both guests. Short idle windows measured 96.97% on the
control and 96.30% on the repair after the full series; that is not an idle
soak. PTY destroy and TCP close events are recorded for every successful
shell in the lifecycle run; independent server slot counts were not taken.
The repair does not change default Alpha authorization, loopback admission
or scheduler policy.

Raw diagnostic runs and failed attempts produced here are kept under
`target/sm03a-1/evidence/` (local, ignored). The
`sanitized-session-events.jsonl` file records allowlisted lifecycle events
with their source log and line number. Original 03A tracked evidence
was preserved. Some original local artifacts disappeared during execution;
the exact recovered ELF and archive identities and the original recorded
failures are retained in the ledger.
