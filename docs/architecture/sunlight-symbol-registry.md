# Sunlight terminal symbols • material-v1

Use `sunlight-tui` without defaults, with feature `native`. Initialize
`sunlight_libc::env::init(envp)` at entry. Parse the complete option with
`IconMode::parse`, default to Auto and call `mode.detect(1)` for stdout.
Check stderr separately. The returned MaterialV1 implements SymbolProfile.
Use the semantic enum in applications, never paste PUA literals into labels.
`Icon::ALL` is the gallery. `Icon::ascii()` retains short legacy labels;
for a single ASCII cell the demo uses the first character. Names disambiguate
shared shapes. No allocation or runtime font discovery in this API.

Auto requires isatty on the actual descriptor, TERM other than dumb and
SUNLIGHT_SYMBOLS=material-v1. Always forces this profile on a tty, including
unknown terminals where replacement is possible. Never selects ASCII.
All modes decline non-ttys. Plain commands should omit decoration entirely.
NO_COLOR controls color separately. A mutable inherited hint is not proof
of authority or a live handshake across nested terminals.

All marks occupy one column; append a space for a two-column field. Folder
means directory. PowerlineRight and PowerlineLeft use geometry; the rest are
the Material subset. Several languages share the code glyph and configuration
types share a gear. Sunlight is a sun metaphor, not a branded logo.
The profile does not encode executable or service metadata.

| Icon | ASCII | Scalar |
| --- | --- | --- |
| Sunlight | `*` | U+E430 |
| Computer | `pc` | U+E30A |
| Cpu | `cp` | U+E30D |
| Memory | `me` | U+E322 |
| Storage | `st` | U+E1DB |
| Network | `ne` | U+E63E |
| Display | `ds` | U+E30B |
| Battery | `bt` | U+E1A4 |
| Temperature | `tm` | U+E80E |
| Clock | `@` | U+E8B5 |
| User | `u` | U+E7FD |
| Administrator | `#` | U+E8E8 |
| Terminal | `>` | U+E86F |
| Settings | `se` | U+E8B8 |
| Folder | `d` | U+E2C7 |
| OpenFolder | `D` | U+E2C8 |
| Home | `~` | U+E88A |
| Root | `/` | U+E2C9 |
| File | `f` | U+E24D |
| HiddenFile | `.` | U+E8F5 |
| Executable | `x` | U+E037 |
| Link | `l` | U+E157 |
| Archive | `z` | U+E149 |
| Device | `dv` | U+E1E0 |
| Pipe | `\|` | U+E8D4 |
| Socket | `so` | U+E335 |
| Rust | `rs` | U+E869 |
| C | `C` | U+E86F |
| Cpp | `C+` | U+E86F |
| Python | `py` | U+E86F |
| JavaScript | `js` | U+E86F |
| TypeScript | `ts` | U+E86F |
| Html | `ht` | U+E894 |
| Css | `cs` | U+E3AE |
| Shell | `sh` | U+E86F |
| Git | `gi` | U+E80D |
| Json | `{}` | U+E8B8 |
| Toml | `to` | U+E8B8 |
| Yaml | `ya` | U+E8B8 |
| Markdown | `md` | U+E242 |
| Makefile | `mk` | U+E869 |
| Cargo | `ca` | U+E8F6 |
| Image | `im` | U+E3F4 |
| Audio | `au` | U+E405 |
| Video | `vi` | U+E04B |
| Pdf | `pd` | U+E415 |
| Document | `do` | U+E873 |
| Font | `ft` | U+E167 |
| Spreadsheet | `xl` | U+E8F0 |
| Presentation | `pp` | U+E41B |
| NativeElf | `el` | U+E30A |
| SunApp | `sa` | U+E5C3 |
| Service | `sv` | U+E8B9 |
| Configuration | `cf` | U+E429 |
| Theme | `th` | U+E40A |
| Wallpaper | `wp` | U+E1BC |
| Success | `+` | U+E5CA |
| Warning | `!` | U+E8B2 |
| Error | `X` | U+E160 |
| Information | `i` | U+E88E |
| Lock | `L` | U+E897 |
| Unlock | `U` | U+E898 |
| Download | `dn` | U+E2C4 |
| Upload | `up` | U+E2C6 |
| Branch | `br` | U+E80D |
| DirectorySeparator | `/` | U+E5CC |
| Prompt | `>` | U+E315 |
| PowerlineRight | `>` | U+E0B0 |
| PowerlineLeft | `<` | U+E0B2 |

See [pilot and reproduction](sunlight-terminal-icon-01.md).
