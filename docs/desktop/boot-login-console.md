# Boot, login and console presentation

The kernel starts the existing framebuffer splash in Silent mode. It keeps
the 64-line splash log current behind the overlay; serial diagnostics remain
independent. Progress follows the existing boot milestones. Esc or Tab switches
views on the next boot paint. The final frame stays visible until handoff.

Before interrupts are enabled, the boot CPU polls the keyboard port at these
milestones. This is limited to translated PS/2 input (including firmware
emulation), not the later USB service. It skips auxiliary data and preserves
other keyboard bytes in the normal ring after controller setup. There is no
boot delay or wait for input. A key during controller reset or after the last
poll may miss this short window.

Login and the tabbed console run in tty_server. Both use the cached CPU,
memory, time and network snapshot; missing measurements appear as dashes.
The login clock repaints the header alone during idle updates. The fixed dark
palette is specific to the pre-desktop console. The framebuffer builds use
Fira Code and a build-time mask pack from the same pinned Tabler outlines
as the desktop. See `sunlight-icons/packs/console.txt` and the offline
refresh instructions in [ICONS-02](../architecture/sunlight-icons-02.md).

- Tab/Shift+Tab move focus. Left/Right move between account tiles. Enter
  selects the account or submits a password. Click the eye or use F8 in
  Password to reveal or mask it. Esc clears the password and returns to
  the selected account. Space or Up/Down changes the focused session selector.
- Ctrl+F1 and Ctrl+F2 retain the TTY and Desktop session routing and authentication
  checks. The TTY number denotes the virtual terminal, not its shell tab.
- In the idle shell composer, Tab completes a prefix from command history.
  Esc shows the tab shortcut menu. Up/Down recall history. Foreground programs
  retain their own keys and cursor.
- The console adds a result after a foreground command's confirmed shell
  completion reply. It is local scrollback decoration. Inline shell commands
  without a completion status get no guessed result. Pipes, redirected output
  and graphical PTYs do not receive the decoration.
