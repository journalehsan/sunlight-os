# Sunrise prompt

In a native SunShell tab, run `prompt set sunrise`. The left side shows
the Sunlight mark, account and host, directory, previous result and input
mark. The right side shows the last slow command and local time when
space permits. The clock is a snapshot. The editor scrolls horizontally.

| Command | Effect |
| --- | --- |
| `prompt` | Show theme, threshold and enabled dynamic segments |
| `prompt list` | List classic, sunrise, midnight and minimal |
| `prompt preview` | Print sample values without switching themes |
| `prompt set midnight` | Blue, cyan and violet |
| `prompt set minimal` | Directory, status and input mark |
| `prompt segment git on` | Read a short symbolic HEAD at the current repository root |
| `prompt segment time off` | Skip timezone lookup and hide the clock |
| `prompt threshold 1500` | Show durations over 1500 whole milliseconds |
| `prompt set classic` | Restore the fixed native prompt; retain overrides |
| `prompt reset` | Clear overrides and restore Classic and 1000 ms |

Use `prompt segment NAME on` or `off` for `logo`, `user`, `host`, `cwd`,
`status`, `duration`, `time`, `git`, `privilege` and `input`. Overrides follow
theme changes within the session. Each new shell starts with Classic.
Run configuration commands directly in the interactive shell; a pipeline
child cannot modify the parent. No startup file or disk write is required.

A green + means success; red ! followed by a number is the last failure.
The optional # requires both the shell UID and process UID to be zero.
It grants no access and says nothing about individual capabilities.
Git and privilege are off initially. Git does not search parents, resolve
worktrees, show detached commits or run a dirty check.

Home abbreviates to ~ only at a component boundary. Long names may be
shortened; use `pwd` for the real path. The prompt treats control characters
as data. Narrow windows omit lower-priority information. The console uses
compact ASCII. The graphical footer supports NO_COLOR and TERM=dumb.
Font and icon availability depend on the existing Terminal configuration.
