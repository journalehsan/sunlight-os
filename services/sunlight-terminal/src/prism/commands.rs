pub(super) mod files;
use super::{
    object::{extension, parts, PipelineObject as Object, PropertyValue as Value},
    Namespace,
};
use crate::scoped::Failure;
use alloc::{format, string::String, vec, vec::Vec};
type Result<T> = core::result::Result<T, Object>;
const COMMANDS: &[(&str, &str, &str)] = &[
    ("Format-Table", "Property", "AutoSize Wrap"),
    ("Format-List", "Property", "AutoSize Wrap"),
    ("Out-File", "FilePath Encoding", "Append"),
    ("Tee-Object", "FilePath Variable", ""),
    ("Sort-Object", "Property", "Descending Unique CaseSensitive"),
    (
        "Select-Object",
        "Property First Last Skip ExpandProperty",
        "Unique",
    ),
    ("Measure-Object", "Property", ""),
    ("Where-Object", "Property Operator Value FilterScript", ""),
    ("ForEach-Object", "Process MemberName", ""),
    ("Get-Location", "", ""),
    ("Set-Location", "Path LiteralPath", ""),
    ("Resolve-Path", "Path", ""),
    ("Join-Path", "Path ChildPath", ""),
    ("Split-Path", "Path", "Leaf Parent Extension"),
    ("Test-Path", "Path LiteralPath", ""),
    ("Get-Command", "", ""),
    ("Get-Item", "Path LiteralPath", ""),
    (
        "Get-ChildItem",
        "Path LiteralPath Filter",
        "Name File Directory Recurse",
    ),
    ("New-Item", "Path ItemType", ""),
    ("Get-Content", "Path LiteralPath TotalCount Tail", "Raw"),
    (
        "Set-Content",
        "Path LiteralPath Value Encoding",
        "NoNewline",
    ),
    (
        "Add-Content",
        "Path LiteralPath Value Encoding",
        "NoNewline",
    ),
    ("Copy-Item", "Path Destination", "Recurse"),
    ("Move-Item", "Path Destination", "Force"),
    ("Remove-Item", "Path LiteralPath", "Recurse Force Confirm"),
];
fn aliases() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("aliases.toml").lines().filter_map(|line| {
        let (alias, cmd) = line.split_once('=')?;
        Some((alias.trim(), cmd.trim().trim_matches('"')))
    })
}
pub fn resolve(name: &str) -> Option<&'static str> {
    COMMANDS
        .iter()
        .map(|c| c.0)
        .find(|c| c.eq_ignore_ascii_case(name))
        .or_else(|| {
            aliases()
                .find(|(a, _)| a.eq_ignore_ascii_case(name))
                .map(|(_, c)| c)
        })
}
pub(super) fn invalid(target: &str, msg: &str) -> Object {
    Object::error("InvalidArgument", "ParameterBinding", target, msg)
}
pub(super) fn error(path: &str, f: Failure) -> Object {
    let (category, id, msg) = match f {
        Failure::Missing => {
            return Object::error(
                "ObjectNotFound",
                "PathNotFound",
                path,
                &format!("Cannot find path '{path}' because it does not exist."),
            )
        }
        Failure::Unavailable => ("PermissionDenied", "BrokerUnavailable", "Access denied."),
        Failure::UnknownBundle => ("PermissionDenied", "UnknownBundle", "Access denied."),
        Failure::Stale => ("PermissionDenied", "StaleHandle", "Access denied."),
        Failure::Malformed => ("PermissionDenied", "MalformedReply", "Access denied."),
        Failure::ReadOnly | Failure::Denied => {
            ("PermissionDenied", "AccessDenied", "Access denied.")
        }
        Failure::Exists => (
            "ResourceExists",
            "AlreadyExists",
            "The item already exists.",
        ),
        Failure::Limit => (
            "LimitsExceeded",
            "SizeLimit",
            "The operation exceeds the session limit.",
        ),
        Failure::Io => ("ReadError", "IOError", "The filesystem operation failed."),
    };
    Object::error(category, id, path, msg)
}
pub(super) struct Params<'a>(Vec<(&'static str, &'a str)>);
impl<'a> Params<'a> {
    pub(super) fn parse(cmd: &str, args: &'a [String]) -> Result<Self> {
        let (_, values, switches) = COMMANDS
            .iter()
            .find(|s| s.0 == cmd)
            .ok_or_else(|| invalid(cmd, "Unavailable command."))?;
        let mut p = Self(Vec::new());
        let mut positional = Vec::new();
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            let Some(raw) = arg
                .strip_prefix('-')
                .filter(|s| !s.starts_with(|c: char| c.is_ascii_digit()))
            else {
                positional.push(arg.as_str());
                continue;
            };
            let (key, inline) = raw
                .split_once(':')
                .map_or((raw, None), |(k, v)| (k, Some(v)));
            if cmd == "Where-Object" && super::pipeline::predicate(key) && inline.is_none() {
                if p.has("Operator") {
                    return Err(invalid(key, "Duplicate parameter."));
                }
                p.0.push(("Operator", key));
                continue;
            }
            let (name, value) = if let Some(name) = switches
                .split_whitespace()
                .find(|n| n.eq_ignore_ascii_case(key))
            {
                if inline.is_some() {
                    return Err(invalid(key, "Switch parameters take no argument."));
                }
                (name, "")
            } else if let Some(name) = values
                .split_whitespace()
                .chain(["ErrorAction"])
                .find(|n| n.eq_ignore_ascii_case(key))
            {
                if inline.is_none() {
                    if let Some(next) = iter
                        .as_slice()
                        .first()
                        .and_then(|s| s.strip_prefix('-'))
                        .filter(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()))
                    {
                        let key = next.split(':').next().unwrap_or_default();
                        if !values
                            .split_whitespace()
                            .chain(switches.split_whitespace())
                            .chain(["ErrorAction"])
                            .any(|n| n.eq_ignore_ascii_case(key))
                        {
                            return Err(unknown(key));
                        }
                        return Err(missing(name));
                    }
                }
                let val = inline
                    .or_else(|| iter.next().map(String::as_str))
                    .ok_or_else(|| missing(name))?;
                (name, val)
            } else {
                return Err(unknown(key));
            };
            if p.has(name) {
                return Err(invalid(name, "Duplicate parameter."));
            }
            p.0.push((name, value));
        }
        if p.has("Path") && p.has("LiteralPath") {
            return Err(invalid(cmd, "Path and LiteralPath cannot be combined."));
        }
        let mut slots = values.split_whitespace().filter(|n| {
            matches!(
                *n,
                "FilePath"
                    | "Property"
                    | "Operator"
                    | "Path"
                    | "Value"
                    | "Destination"
                    | "ChildPath"
            )
        });
        for v in positional {
            if v.starts_with('{') && matches!(cmd, "Where-Object" | "ForEach-Object") {
                let name = if cmd == "Where-Object" {
                    "FilterScript"
                } else {
                    "Process"
                };
                if p.has(name) {
                    return Err(invalid(name, "Duplicate parameter."));
                }
                p.0.push((name, v));
                continue;
            }
            if cmd == "Measure-Object" {
                return Err(invalid(
                    v,
                    &format!("A positional parameter cannot be found that accepts argument '{v}'."),
                ));
            }
            let name = slots
                .find(|n| !p.has(n) && !(*n == "Path" && p.has("LiteralPath")))
                .ok_or_else(|| invalid(v, "Unexpected positional argument."))?;
            p.0.push((name, v));
        }
        for name in ["Tail", "TotalCount"] {
            if let Some(v) = p.get(name) {
                if v.parse::<usize>().is_err() {
                    return Err(invalid(v, "Expected a non-negative count."));
                }
            }
        }
        Ok(p)
    }
    pub(super) fn get(&self, n: &str) -> Option<&'a str> {
        self.0.iter().find(|(k, _)| *k == n).map(|(_, v)| *v)
    }
    pub(super) fn has(&self, n: &str) -> bool {
        self.get(n).is_some()
    }
    pub(super) fn require(&self, n: &str) -> Result<&'a str> {
        self.get(n).ok_or_else(|| missing(n))
    }
}
fn unknown(key: &str) -> Object {
    invalid(
        key,
        &format!("A parameter cannot be found that matches parameter name '{key}'."),
    )
}
fn missing(name: &str) -> Object {
    invalid(
        name,
        &format!(
            "Cannot process command because of one or more missing mandatory parameters: {name}."
        ),
    )
}
pub(super) fn normalize(cwd: &str, path: &str) -> Result<String> {
    if path.is_empty() || path.contains(char::is_control) {
        return Err(invalid(path, "Invalid path."));
    }
    let path = if path == "~" {
        "/"
    } else {
        if path.starts_with("~/") {
            &path[1..]
        } else {
            path
        }
    };
    let mut components = Vec::new();
    let base = if path.starts_with('/') { "" } else { cwd };
    for c in base.split('/').chain(path.split('/')) {
        match c {
            "" | "." => {}
            ".." => {
                components.pop();
            }
            _ => components.push(c),
        }
    }
    Ok(format!("/{}", components.join("/")))
}
fn join(parent: &str, leaf: &str) -> String {
    format!(
        "{}/{}",
        parent.trim_end_matches('/'),
        leaf.trim_start_matches('/')
    )
}
fn matches_name(pat: &str, name: &str) -> bool {
    let (p, s) = (pat.as_bytes(), name.as_bytes());
    let (mut i, mut j, mut star, mut back) = (0, 0, None, 0);
    while j < s.len() {
        match p.get(i) {
            Some(b'*') => {
                i += 1;
                star = Some(i);
                back = j
            }
            Some(c) if *c == b'?' || *c == s[j] => {
                i += 1;
                j += 1
            }
            _ => {
                if let Some(next) = star {
                    back += 1;
                    j = back;
                    i = next
                } else {
                    return false;
                }
            }
        }
    }
    p[i..].iter().all(|c| *c == b'*')
}
fn expand(ns: &Namespace, path: &str, literal: bool) -> Result<Vec<String>> {
    if literal || !path.contains(['*', '?']) {
        return Ok(vec![path.into()]);
    }
    let (parent, pattern) = parts(path);
    if parent.contains(['*', '?']) || pattern.contains("**") {
        return Err(invalid(
            path,
            "Only final-segment * and ? wildcards are supported.",
        ));
    }
    let names = ns.entries(parent).map_err(|e| error(path, e))?;
    let paths: Vec<_> = names
        .iter()
        .filter(|n| matches_name(pattern, n))
        .map(|n| join(parent, n))
        .collect();
    if paths.is_empty() {
        return Err(error(path, Failure::Missing));
    }
    Ok(paths)
}
fn string(s: &str) -> Object {
    Object::new("String", [("Value", s.into())])
}
fn path_info(s: &str) -> Object {
    Object::new("PathInfo", [("Path", s.into()), ("ProviderPath", s.into())])
}
pub(super) fn child_stream<'a>(
    ns: &'a Namespace,
    cwd: &str,
    p: Params<'a>,
) -> Result<super::pipeline::Source<'a>> {
    let raw = p.get("LiteralPath").or(p.get("Path")).unwrap_or(".");
    if !p.has("LiteralPath") && parts(raw).0.contains(['*', '?']) {
        return Err(invalid(
            raw,
            "Only final-segment * and ? wildcards are supported.",
        ));
    }
    let path = normalize(cwd, raw)?;
    let paths = expand(ns, &path, p.has("LiteralPath") || !raw.contains(['*', '?']))?;
    files::children(ns, paths, p)
}
pub(super) fn binding_error(e: &Object) -> bool {
    matches!(e.get("FullyQualifiedErrorId"),Some(Value::String(id)) if id=="ParameterBinding")
}
pub(super) fn execute(
    ns: &Namespace,
    cwd: &mut String,
    cmd: &str,
    p: &Params,
    api: &core::cell::RefCell<&mut impl super::ConsoleApi>,
    report: impl Fn(Object) -> bool,
) -> Result<Vec<Object>> {
    if cmd == "Get-Command" {
        let entries = COMMANDS
            .iter()
            .map(|c| (c.0, "Cmdlet"))
            .chain(aliases().map(|(a, _)| (a, "Alias")));
        return Ok(entries
            .map(|(name, kind)| {
                Object::new(
                    "CommandInfo",
                    [
                        ("Name", name.into()),
                        ("CommandType", kind.into()),
                        ("Source", "Prism".into()),
                    ],
                )
            })
            .collect());
    }
    if cmd == "Get-Location" {
        return Ok(vec![path_info(cwd)]);
    }
    let raw = p
        .get("LiteralPath")
        .or(p.get("Path"))
        .ok_or_else(|| missing("Path"))?;
    if cmd == "Join-Path" {
        return Ok(vec![string(&join(raw, p.require("ChildPath")?))]);
    }
    if cmd == "Split-Path" {
        let (parent, name) = parts(raw.trim_end_matches('/'));
        return Ok(vec![string(if p.has("Leaf") {
            name
        } else if p.has("Extension") {
            extension(name)
        } else {
            parent
        })]);
    }
    if !p.has("LiteralPath") && parts(raw).0.contains(['*', '?']) {
        return Err(invalid(
            raw,
            "Only final-segment * and ? wildcards are supported.",
        ));
    }
    let path = normalize(cwd, raw)?;
    let paths = expand(ns, &path, p.has("LiteralPath") || !raw.contains(['*', '?']));
    if cmd == "Test-Path" {
        let found = match paths {
            Ok(paths) => match ns.info(
                paths
                    .first()
                    .ok_or_else(|| error(&path, Failure::Missing))?,
            ) {
                Ok(_) => true,
                Err(Failure::Missing) => false,
                Err(e) => return Err(error(&path, e)),
            },
            Err(e) if e.get("CategoryInfo") == Some(&"ObjectNotFound".into()) => false,
            Err(e) => return Err(e),
        };
        return Ok(vec![Object::new("Bool", [("Value", Value::Bool(found))])]);
    }
    let paths = paths?;
    if !matches!(cmd, "Set-Location" | "Resolve-Path") {
        return files::execute(ns, cwd, cmd, p, paths, api, report);
    }
    if cmd == "Set-Location" && paths.len() != 1 {
        return Err(invalid(raw, "Expected one directory."));
    }
    let mut out = Vec::new();
    for path in paths {
        let info = match ns.info(&path) {
            Ok(info) => info,
            Err(e) => {
                if !report(error(&path, e)) {
                    break;
                }
                continue;
            }
        };
        if cmd == "Set-Location" {
            if !info.directory {
                return Err(invalid(&path, "Expected a directory."));
            }
            *cwd = path;
        } else {
            out.push(path_info(&path))
        }
    }
    Ok(out)
}
