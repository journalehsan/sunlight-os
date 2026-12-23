# SUNLIGHT-SHELL-HOME-01 — Native shell home

UAC authenticates against the native account database. Session Manager binds
the authenticated session to the initial process, including the development
SSH-2D.1 PTY. Terminal uses the numbered sshl aliases for PTY routing.
The shell reads the same /etc/passwd through VFS using the process UID and
primary GID. It requires a unique UID and matching GID, takes the login and
absolute home from that record, and retains SSH login-name validation.
Missing, ambiguous, malformed or oversized account input (8 KiB buffer)
stops interactive startup with a diagnostic. Environment values cannot
select another account.

The shell checks directory resolution and UID ownership. It changes the
real cwd before the prompt and exports HOME, USER, LOGNAME, SHELL=/bin/sshl
and PWD from getcwd. Terminal and SSH start at home; the native initial
TTY entry does likewise. Normal argv children and terminal applications
inherit cwd. Desktop Open Terminal passes --cwd=/absolute/path to the
first tab (argument under 128 bytes); new tabs default to home.
Bare cd uses HOME. Unquoted ~ and ~/ paths expand without field splitting;
quoted tildes and ~name remain literal. Native fetch now uses VFS relative
paths instead of prepending /root.

## Storage and authorization

The existing VFS BootRoot::Writable provision_seed_homes reads trusted seed
accounts, creates missing /root or matching /home/login directories and
standard folders with account UID/GID and mode 0700, and preserves existing
entries. Compatibility RAMFS uses preinstalled directories. The shell
never creates, claims or changes ownership of a home. A configured custom
directory must already exist. Missing, inaccessible or foreign-owned home
storage logs a diagnostic and selects / for HOME and default cwd. A failed
starting chdir falls back to / without granting write access. This cannot
recover a failed boot mount. No new installed-volume provisioning or
post-boot account repair is provided.

RunAs and VFS authorization are unchanged. Shell variables do not grant
access. No elevation is requested for /, /tmp, /state or another home.
RunAs behavior and protected-state enforcement were not independently
qualified. Existing directory modes remain authoritative.

## Native results — 2026-12-23

Isolated KVM, Alpha SSH development profile, disposable SUNSTATE snapshot,
loopback OpenSSH and graphical keyboard/mouse input. No developer VM disks.

- SSH before desktop login and a graphical Terminal tab during SSH both
  printed /home/user and the five values /home/user, user, user, /bin/sshl,
  /home/user. Both wrote and read home and /tmp files, denied writes under
  / and cd /root, and ran sshl -c pwd in /tmp. SSH remained in /tmp while
  Terminal opened /home/user/Desktop from the context menu. A new tab and
  SSH reconnect returned home. SSH read the local file through ~/local.txt.
- SSH mkdir and cd into the new directory succeeded. Bare cd, cd ~ and
  cd ~/Documents worked. rmdir failed; rm -r reported directory removal
  unsupported. The utility uses unlink. No policy workaround was added.
- Native console root printed /root and /root root root /bin/sshl /root.
  Concurrent ordinary SSH could neither read nor overwrite root's private
  test file. Two distinct non-root accounts were not exercised.
- Relative fetch initially received HTTP 200 then failed saving under /root.
  Absolute home output worked. After rebuilding fetch, the final ISO
  (SHA256 38c3670fff89e043af374e6cf7bd0c45f0b0e0e21ba68268c9c44d54dffce50e)
  saved home.txt from an isolated HTTP server. cat returned
  `SunlightOS home download 01` plus newline and wc -c reported 28 bytes
  at /home/user/home.txt, matching the source. Existing fetch copy behavior
  can leave a .part file.
- Hosted tests: UAC 19, Terminal 30 and sunshell 38 passed. VFS default
  109 passed, one failure in boot_root_seed_precedes_registration_and_writable_service_publication
  (RESOLVE_PATH dispatch disabled). With vfs-c2e-candidate, 112 passed;
  the same test passed home checks then expected ENOENT for the shipped
  /etc/gitconfig and got success. SSH fixture pwd expectations were updated;
  the full fixture matrix was not run.

Installed boot, fallback injection, a second ordinary user and a nested
interactive PTY remain unqualified. The nested test used command mode.
