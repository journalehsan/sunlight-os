# SUNLIGHT-SSH-2D.1 — Manual desktop SSH

From the repository root, run:

```sh
./tools/run.sh --sdl --cpus 12 --resolution 1280x720 --uefi --build
```

Wait for the development SSH banner. In a second Linux terminal:

```sh
ssh -F target/ssh-dev/ssh_config sunlight-dev
```

Type `sysfetch`, `pwd`, `help`, then `exit`. Run the same SSH command again.
For a direct connection with the default port:

```sh
ssh -F /dev/null -i target/ssh-dev/id_ed25519 -p 2020 -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile=target/ssh-dev/known_hosts user@127.0.0.1
```

SSH defaults on for networked QEMU Alpha runs. Use `--ssh --ssh-port 21202`
to change the forward and generated config. Use `--ssh-config PATH` for a
dedicated file. No global SSH config edits are needed. The runner reserves
8080 for the existing HTTP forward. SSH maps only IPv4 loopback to
10.0.2.15:22022 on QEMU user networking. Ordinary guest NAT remains active.
Use `--no-ssh --build` to build the separate ordinary ISO, then
`--no-ssh` to reuse it. Debug, offline, screenshot and other hypervisor
paths omit the development profile.

## Provisioning and ownership

The host needs OpenSSH, Python cryptography, dosfstools, mtools, flock,
the Alpha build prerequisites and the [SSH-2D](sunlight-ssh-2d.md) native
toolchain and cached dependencies. The runner creates a private
`target/ssh-dev/` directory. It generates an Ed25519 client pair and
authorizes only the public key for the existing enabled development account
`user` (UID/GID 1000). The client private key stays on Linux. To enroll
your own pair, place the matching OpenSSH Ed25519 private and public files
there as `id_ed25519` (mode 0600) and `id_ed25519.pub` before startup.

The dedicated FAT SUNSTATE disk holds the server identity and an
SSHAUTH.BIN public policy slot. Preserve this directory across rebuilds;
removing target also removes both identities. The server seed is private
but not encrypted on that disk. The host pins the public key before login.
The volume is first in VirtIO discovery; the ordinary secondary qcow2 uses
a temporary overlay, so changes to that secondary disk are discarded.
Development firmware variables and desktop.iso are separate from ordinary
build outputs. Do not distribute the development image or its state.

sunlightd starts the embedded worker after UAC, Session Manager, net and
random service registration. The kernel stamps worker identity only at
supervised launch. UAC checks the protected slot and native account twice.
Root, UID/GID zero and password authentication are excluded. Session
Manager consumes the proof, launches /bin/sshl and controls the broker
PTY. Remote login needs no local desktop login. The shell uses its own
plain prompt; sysfetch still uses native guest sysinfo, CPU brand, online
thread count and physical memory accounting. No host metrics are supplied.

## Native qualification — December 23, 2026

KVM, SDL, OVMF, 12 vCPUs, Alpha 0.3.11109-alpha.3. Built with
`--build-only --no-version-update` and launched separately. The runner
accepted 1280x720; the live SDL desktop capture was 1876x1085. Exact
scanout at the requested dimensions was not verified.

- [Interactive OpenSSH transcript](sunlight-ssh-2d-1-session.txt):
  edited pwz with Backspace, completed pwd, full help, UTF-8 café and
  colored sysfetch. Guest uptime 31 s, 12 threads, 362 / 3960 MiB.
  The text copy normalizes editing, ANSI/OSC and trailing whitespace.
  Original bytes: `target/ssh-dev/manual.raw`.
- OpenSSH resized from 96x32 to 114x40; guest logged the new dimensions.
  Ctrl+C ended foreground cat with status 130 and returned the prompt.
- [Local Terminal during SSH](../graphics/ssh-2d-1-desktop.png) ran its
  own sysfetch as local root while remote user held a separate shell.
  [After logout](../graphics/ssh-2d-1-after.png), local pwd returned /.
  The QEMU captures show the guest desktop, not the Linux SSH client.
- Serial log `target/ssh-dev/vm4.log`: remote PIDs 46, 49 and 50,
  Account sessions 2, 3 and 4. Each retired with status 0 and zero
  remaining remote sessions. QEMU stayed running. Port 21202 also passed
  login, sysfetch and exit with a dedicated alternate config. Both ports
  showed only 127.0.0.1 listeners. A held 2020 failed before launch.
- The same public fingerprint survived rebuilds and boots:
  `SHA256:duErsSVSx5LgZF2gnAB/ZPS7DQ8CWr/MS+PGg0EmNtI`.
  Your provisioned fingerprint will differ. The existing ordinary ISO
  with --no-ssh loaded 22 units, no worker and refused port 2020.

Earlier logs vm1–3 preserve a readiness name mismatch, denied authorization
read and a transient Mio lookup failure that ended a session. The selector
now reports an interrupted wait on missed lookup before arming. Short
retests passed; long idle and restart recovery remain unqualified.
Use one remote shell at a time: the manager binds ownership to the worker
and retains the 30-minute lease. This is interactive PTY development only.
Production installation, simultaneous remote shells, persistent enrollment
upgrades and a fresh full SSH-2D negative-policy matrix were not qualified.
