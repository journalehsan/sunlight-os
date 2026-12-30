# PRISM-01 — Terminal sessions and Prism Shell

A tab owns a [session](../../sunlight-ui-terminal/src/backend.rs) and a view.
The session retains its backend, input backlog, TerminalCore and exit status
when the view detaches. The application pumps hidden tabs as well as visible
ones. A view borrows the session for input and painting. Only the owner closes
the backend. The old stream trait remains available at the crate root.
New callers can use `backend::TerminalSession<B>` and `TerminalBackend`.

| Menu entry | ID | Kind | Backend | Palette | Default program |
| --- | --- | --- | --- | --- | --- |
| Sunlight Shell (Native) | shell | native | pty | sunlight | sshl |
| Prism Shell (Windows) | prism | windows | console | moonlight | prism |
| Chronos (DOS) | chronos | dos | vga | vga | COMMAND.COM |
| SSH Session (Remote) | ssh | ssh | ssh | sunlight | ssh |

Settings reloads `~/.config/sunlight/terminal.toml` for new tabs. DOS Navigator
retains its legacy `navigator` ID. Chronos keeps its VGA/CP437 surface.
Hosted SSH launches OpenSSH on a PTY with the configured `ssh_host`.
Native outbound SSH is unavailable. The existing inbound SSH service is separate.

Use Ctrl+Shift+2 or set `default_profile="prism"`. To customize a new tab,
copy [Moonlight](../../sunshell/themes/moonlight.json) to
`~/.config/sunlight/moonlight.json`. The loader accepts up to 8192 bytes and
falls back to the bundled palette. ANSI indices 0–7 and 8–15 provide the
normal and bright colors. Selection, cursor and sshl prompt slots share
that file.

The [console host](../../services/sunlight-terminal/src/conhost.rs) runs
in a second invocation of the native Terminal ELF with `--prism-conhost`.
Hosted tests use a worker thread. Both use separate anonymous pipes for
control/input and output. Only the service owns the console input queue,
editing state, attributes and screen. It reuses TerminalCore for cell
semantics, translates rectangle differences into cursor and attribute
updates and filters OSC in VT mode. The same TerminalView paints all stream
sessions. Mouse reporting and bracketed paste start disabled. OSC 52 has
no clipboard path.

[Prism](../../services/sunlight-terminal/src/prism.rs) calls ConsoleApi and
uses sshl's structured prompt segments. It runs one foreground command at a
time. Ctrl+C is a control record. A waiting console read returns CtrlCEvent.
The child bridge signals a private group on Linux and the direct child on
SunlightOS. Native group-wide delivery remains open. See the
[qualification record](PRISM-01-results.md) for limits and commands.

## Next

Build Prism as a Windows PE that calls the compat layer's kernel32 console
functions directly. Run that PE as the console adapter conformance client.
