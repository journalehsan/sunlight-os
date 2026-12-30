Sunrise and Compact share the segmented PTY colours. Copy sunlight.json to
`$HOME/.config/sunlight/sunlight.json` and restart sshl. The same file is
compiled into sshl for missing, unreadable, invalid or oversized overrides
(limit 8192 bytes). Unknown keys are ignored.

Each slot names a palette entry. Canonical true colour is `rgb` in #RRGGBB.
The optional `index` (0–255) selects the 256-colour equivalent and the required
`ansi` (0–15) supplies the basic fallback. Omit higher tiers to inherit a
lower one. The cursor slot styles the bold input marker. The terminal owns
the insertion caret. Layout and attributes stay in the shell.
