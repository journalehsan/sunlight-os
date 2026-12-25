//! Shared flag parsing for `tzutils` (host-testable).
//!
//! Combined short options: `-sf` is exactly equivalent to `--sync --force`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TzutilsArgs {
    pub automatic: Option<bool>,
    pub manual: Option<u64>,
    pub sync: bool,
    pub force: bool,
    pub status: bool,
    pub help: bool,
    /// An option or positional argument not supported by the NTP client.
    pub invalid: bool,
}

/// Parse `tzutils` argv tokens (including optional program name at index 0).
pub fn parse_tzutils_args(argv: &[&str]) -> TzutilsArgs {
    let mut args = TzutilsArgs {
        automatic: None,
        manual: None,
        sync: false,
        force: false,
        status: false,
        help: false,
        invalid: false,
    };
    let skip0 = argv
        .first()
        .map(|s| s.contains("tzutils") || s.ends_with("tzutils"))
        .unwrap_or(false);
    let iter = if skip0 { &argv[1..] } else { argv };
    match iter {
        ["--automatic", mode] => {
            args.automatic = match *mode {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            };
            args.invalid = args.automatic.is_none();
            args.status = !args.invalid;
            return args;
        }
        ["--set-utc", seconds] => {
            args.manual = seconds.parse().ok();
            args.invalid = args.manual.is_none();
            return args;
        }
        _ => {}
    }
    for a in iter {
        if *a == "--sync" || *a == "-s" {
            args.sync = true;
        } else if *a == "--force" || *a == "-f" {
            args.force = true;
        } else if *a == "--status" || *a == "-S" {
            args.status = true;
        } else if *a == "--help" || *a == "-h" {
            args.help = true;
        } else if a.starts_with('-') && !a.starts_with("--") {
            for ch in a.bytes().skip(1) {
                match ch {
                    b's' => args.sync = true,
                    b'f' => args.force = true,
                    b'S' => args.status = true,
                    b'h' => args.help = true,
                    _ => args.invalid = true,
                }
            }
        } else {
            args.invalid = true;
        }
    }
    if args.force {
        args.sync = true;
    }
    if !args.sync && !args.status && !args.help && !args.invalid {
        args.status = true;
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_is_not_an_immediate_sync() {
        let args = parse_tzutils_args(&["tzutils", "--automatic", "off"]);
        assert_eq!(args.automatic, Some(false));
        assert!(args.status && !args.sync);
        assert!(parse_tzutils_args(&["--automatic", "off", "--sync"]).invalid);
        assert!(parse_tzutils_args(&["--set-utc", "-1"]).invalid);
    }

    #[test]
    fn sf_equals_sync_force() {
        let a = parse_tzutils_args(&["tzutils", "-sf"]);
        let b = parse_tzutils_args(&["tzutils", "--sync", "--force"]);
        assert_eq!(a, b);
        assert!(a.sync && a.force);
    }

    #[test]
    fn short_s_only() {
        let a = parse_tzutils_args(&["-s"]);
        assert!(a.sync && !a.force);
    }

    #[test]
    fn default_is_status() {
        let a = parse_tzutils_args(&["tzutils"]);
        assert!(a.status && !a.sync);
    }

    #[test]
    fn timezone_set_syntax_is_rejected_instead_of_becoming_status() {
        let a = parse_tzutils_args(&["tzutils", "set", "Asia/Tehran"]);
        assert!(a.invalid);
        assert!(!a.status && !a.sync);
    }

    #[test]
    fn unknown_short_option_is_rejected() {
        let a = parse_tzutils_args(&["tzutils", "-x"]);
        assert!(a.invalid);
    }
}
