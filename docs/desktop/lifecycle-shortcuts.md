# Desktop lifecycle shortcuts

Orderly machine shutdown uses the same application close callbacks. Display
snapshots non-system owners once and waits for both window removal and
process exit. A Terminal session can require confirmation. Text Editor
retains dirty tabs until a save or explicit user decision. See the
[installed lifecycle evidence](../architecture/SHUTDOWN-LIFECYCLE-01.md).

| Shortcut | Action | Owner |
| --- | --- | --- |
| Ctrl+W | Close active tab | Application |
| Ctrl+Shift+T | Reopen closed tab where supported | Application |
| Ctrl+T | New tab | Application |
| Ctrl+N | New window | Application |
| Ctrl+Q | Request orderly application quit | Application |
| Alt+F4 | Close focused window | Display, then window owner |
| Ctrl+Tab | Next tab | Application |
| Ctrl+Shift+Tab | Previous tab | Application |

Display previously consumed Ctrl+W on key press, even with Shift, and used
the same destructive legacy close as the title-bar button. This blocked
Terminal's tab shortcut and could signal the last-window process before
editors or workers could shut down. Even a toolkit app's own Ctrl+Q could
hit this race after it sent CLOSE_WINDOW. Alt+F4 was already used in some
boot gates but there was no corresponding window-manager binding.

Display now owns Alt+F4 and consumes the matching repeats and release.
The title-bar button and shortcut call the same close operation. Native
toolkit windows register owner-managed close using their existing window ID
and authenticated IPC badge. Display sends a pending request in the window
snapshot and detaches the window upon owner acknowledgement. It observes
process exit through the existing sweep; no termination signal is scheduled
for an owner-managed last window. The Wayland listener's established close
notification and separate keyboard and pointer rules are unchanged.

`sunlight-ui` classifies exact physical chords and gives the app the choice
to consume them. `Window::run` defaults Ctrl+Q to the same confirmation and
cleanup hook as a window close. Multi-window apps with a custom loop own
the distinction between quitting the app and closing one window: use
`manage_close`, `take_window_close_requested`, and `notify_close` per window
and route Quit through the application's own state. The toolkit does not
broadcast a process-wide quit or find other windows by title.

- **Edit, Writer and Light Lens:** both close commands go through their existing
  unsaved-document flow. Edit's Cancel leaves the document open. Writer's
  Escape path also uses its existing save confirmation.
- **Files and Edit:** Ctrl+N opens an independent process via SunApp
  resolution. Ctrl+Q quits the focused instance. Files' Ctrl+Shift+N still
  creates a folder. Files, Melody Mina, Calculator and Tasks Monitor have no
  closable tabs. Fixed views in apps such as API Lab are not document tabs.
- **Terminal:** Ctrl+T opens a tab, Ctrl+W tears down the current PTY and
  closes the window only if it was the last tab, and Ctrl+N opens an
  independent window. Ctrl+Shift+T has no restore action because a closed
  shell session is gone. Foreground PTY apps get control letters (including
  Ctrl+W/T/N/Q); Ctrl+Tab/Shift+Tab remain tab navigation. Alt+F4 closes
  the window and cleans up all its PTYs. The F1 console is a separate TTY
  mux and retains its existing shortcuts. Terminal restores the main screen
  when the shell reports foreground completion, including after Ctrl+C if
  a program exits without sending its display reset.
- **Compatibility:** Chronos keeps guest Ctrl chords. System desktop and
  lock presenters do not interpret Ctrl+Q as quit. Dialogs dismiss through
  their own result path. Unmigrated custom SGP loops and old binaries
  retain the legacy title-bar close policy, including its process
  termination fallback. They must register and handle close before that
  fallback can be retired. Ctrl+N and reopen are capability-dependent;
  unsupported apps do not acquire them through Display.

## Desktop test contract

Use application quit to exercise app cleanup or Alt+F4/title-bar close to
exercise the window lifecycle. Use Ctrl+W only when testing a tab operation
or proving it cannot close a non-tabbed window. Sending a key or seeing the
desktop underneath is insufficient. Correlate the presented window with
its PID; require window detachment, normal process exit, scheduler reap,
resource cleanup, and Display instance removal. For a tab close, require
PTY/child settlement and continued use of the remaining window. For a
cancellation, check the window and edited content survive.

Run `python3 tools/desktop_shortcuts_gate.py <release.iso> --out <evidence>`
on an ordinary image with native release clients and physical QMP key input.
The gate uses a diskless guest. Screenshots identify confirmation and retained
content, and serial evidence establishes lifecycle completion. Use
`--accel tcg` if KVM is unavailable.

## Verification on December 20, 2026

The BIOS/KVM release run passed Calculator, Edit, Files, Melody Mina, Tasks
Monitor, and Terminal. Edit confirmed both close routes, and Cancel preserved
the draft. Files and Terminal each opened a second instance and closed it
without closing the first. Terminal switched tabs in both directions,
released the active PTY on Ctrl+W, retained input for foreground `top`, and
restored the shell prompt after Ctrl+C. Four PTY destroys and four shell
reaps settled. The GUI process receipts show exit code zero, window
detachment, scheduler reap and cleanup, and Display instance removal. The
Files and Melody Mina worker reaps are also present. Melody Mina was tested
from its collection view; active audio playback was outside this run.

Host suites passed for UI, Display (with `sunlight-ui/app` enabled), Terminal,
and the shared TTY grid. The dedicated native gate output is under
`target/desktop-shortcuts/guest-final/`. Earlier attempts retained there
include the UEFI boot failure, a login before SessionD readiness, the optional
Welcome assumption, and the stale alternate screen after interrupting
`top`. Writer, Light Lens, Chronos, Wayland, and the remaining legacy SGP
clients were not exercised in the focused guest matrix.
