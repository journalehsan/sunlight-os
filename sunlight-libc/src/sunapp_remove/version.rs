//! Repository ordering. Only Sunlight packaging revisions have precedence
//! within one SemVer release. Other build metadata remains unordered.
use core::cmp::Ordering;

pub fn compare(left: &str, right: &str) -> Option<Ordering> {
    let parse = |s: &str| {
        let v = semver::Version::parse(s).ok()?;
        let revision = if v.build.is_empty() {
            0
        } else {
            let digits = v.build.as_str().strip_prefix("sunlight.")?;
            if digits.starts_with('0') || !digits.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            digits.parse::<u64>().ok()?
        };
        Some((v, revision))
    };
    let (a, ar) = parse(left)?;
    let (b, br) = parse(right)?;
    Some(a.cmp_precedence(&b).then_with(|| ar.cmp(&br)))
}

#[test]
fn repository_order() {
    let ordered = [
        "2.9.9",
        "2.56.1-rc.2",
        "2.56.1-rc.10",
        "2.56.1",
        "2.56.1+sunlight.1",
        "2.56.1+sunlight.10",
        "2.56.2",
    ];
    for pair in ordered.windows(2) {
        assert_eq!(compare(pair[0], pair[1]), Some(Ordering::Less));
        assert_eq!(compare(pair[1], pair[0]), Some(Ordering::Greater));
    }
    for bad in [
        "v1",
        "1.0.0+build",
        "1.0.0+sunlight.01",
        "1.0.0+sunlight.18446744073709551616",
    ] {
        assert_eq!(compare(bad, "1.0.0"), None);
    }
}
