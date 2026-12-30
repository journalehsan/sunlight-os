use super::*;
use crate::{
    prism::{ConsoleApi, Input},
    scoped::{Info, WriteMode},
};

fn item(path: &str, i: &Info) -> Object {
    Object::item(path, i.directory, i.length, i.time, i.readonly)
}

// Breadth-first traversal bounds the work and keeps parents before children.
// Reverse the plan for removal. Never descend through a filtered-out file.
fn walk(ns: &Namespace, path: &str, recurse: bool) -> Result<Vec<(String, Info)>> {
    let mut path_bytes = path.len();
    let mut nodes = vec![(
        String::from(path),
        ns.info(path).map_err(|e| error(path, e))?,
    )];
    let mut index = 0;
    while index < nodes.len() {
        if index > 0 && !recurse {
            break;
        }
        if nodes[index].1.directory {
            let parent = nodes[index].0.clone();
            let names = ns.entries(&parent).map_err(|e| error(&parent, e))?;
            if nodes.len() + names.len() > 4096 {
                return Err(error(path, Failure::Limit));
            }
            for name in names {
                let child = join(&parent, &name);
                path_bytes += child.len();
                if path_bytes > 1024 * 1024 {
                    return Err(error(path, Failure::Limit));
                }
                let info = ns.info(&child).map_err(|e| error(&child, e))?;
                nodes.push((child, info));
            }
        }
        index += 1;
    }
    Ok(nodes)
}
fn children(ns: &Namespace, path: &str, p: &Params, out: &mut Vec<Object>) -> Result<()> {
    let filter = p.get("Filter").unwrap_or("*");
    if filter.contains('/') || filter.contains("**") {
        return Err(invalid(filter, "Unsupported filter."));
    }
    let glob = p.get("Path").is_some_and(|s| s.contains(['*', '?']));
    let nodes = if glob && !p.has("Recurse") {
        vec![(
            String::from(path),
            ns.info(path).map_err(|e| error(path, e))?,
        )]
    } else {
        walk(ns, path, p.has("Recurse"))?
    };
    let is_dir = !glob && nodes.first().is_some_and(|n| n.1.directory);
    for (child, i) in nodes.into_iter().skip(usize::from(is_dir)) {
        if p.has("File") && i.directory
            || p.has("Directory") && !i.directory
            || !matches_name(filter, parts(&child).1)
        {
            continue;
        }
        let name = if is_dir {
            child
                .strip_prefix(path)
                .unwrap_or(&child)
                .trim_start_matches('/')
        } else {
            parts(&child).1
        };
        out.push(if p.has("Name") {
            string(name)
        } else {
            item(&child, &i)
        });
    }
    Ok(())
}
fn content(
    ns: &Namespace,
    path: &str,
    p: &Params,
    out: &mut Vec<Object>,
    remaining: &mut usize,
) -> Result<()> {
    let bytes = ns.read(path).map_err(|e| error(path, e))?;
    *remaining = remaining
        .checked_sub(bytes.len())
        .ok_or_else(|| error(path, Failure::Limit))?;
    let text = core::str::from_utf8(&bytes).map_err(|_| invalid(path, "Invalid UTF-8."))?;
    if p.has("Raw") {
        out.push(string(text));
        return Ok(());
    }
    let count = |key: &str| {
        p.get(key)
            .map(|v| {
                v.parse::<usize>()
                    .map_err(|_| invalid(v, "Expected a non-negative count."))
            })
            .transpose()
    };
    let total = count("TotalCount")?.unwrap_or(usize::MAX);
    let tail = count("Tail")?;
    let lines = text.split_terminator('\n');
    let skip = tail.map_or(0, |n| lines.clone().count().saturating_sub(n));
    for line in lines.skip(skip).take(total) {
        if out.len() >= 8192 {
            return Err(error(path, Failure::Limit));
        }
        out.push(string(line.strip_suffix('\r').unwrap_or(line)))
    }
    Ok(())
}
fn destination(ns: &Namespace, cwd: &str, path: &str, p: &Params) -> Result<String> {
    let mut dest = normalize(cwd, p.require("Destination")?)?;
    match ns.info(&dest) {
        Ok(i) if i.directory => dest = join(&dest, parts(path).1),
        Ok(_) | Err(Failure::Missing) => {}
        Err(e) => return Err(error(&dest, e)),
    }
    if path == "/" || dest == path || dest.strip_prefix(path).is_some_and(|s| s.starts_with('/')) {
        return Err(invalid(&dest, "Invalid destination."));
    }
    Ok(dest)
}
fn copy(ns: &Namespace, path: &str, dest: &str, recurse: bool) -> Result<()> {
    let nodes = walk(ns, path, recurse)?;
    for (src, i) in nodes {
        if !recurse && src != path {
            break;
        }
        let target = format!("{dest}{}", &src[path.len()..]);
        if i.directory {
            ns.mkdir(&target)
        } else {
            let bytes = ns.read(&src).map_err(|e| error(&src, e))?;
            ns.write(&target, &bytes, WriteMode::Create)
        }
        .map_err(|e| error(&target, e))?
    }
    Ok(())
}
fn confirmed(api: &mut impl ConsoleApi, path: &str) -> bool {
    if !api.interactive() {
        return true;
    }
    loop {
        api.begin_prompt();
        api.write_console_w(&format!("Remove '{path}'? [y/N] "));
        api.prompt_ready();
        match api.read_console_w() {
            Input::Resized => continue,
            Input::Closed => return false,
            Input::Line(s) => return matches!(s.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
        }
    }
}
pub(super) fn execute(
    ns: &Namespace,
    cwd: &str,
    cmd: &str,
    p: &Params,
    paths: Vec<String>,
    api: &mut impl ConsoleApi,
) -> Result<Vec<Object>> {
    let mut out = Vec::new();
    let mut remaining: usize = 1024 * 1024;
    for path in paths {
        let path = path.as_str();
        let fail = |e| error(path, e);
        if out.len() >= 8192 {
            return Err(fail(Failure::Limit));
        }
        match cmd {
            "Get-Item" => out.push(item(path, &ns.info(path).map_err(fail)?)),
            "Get-ChildItem" => children(ns, path, p, &mut out)?,
            "New-Item" => {
                match p
                    .get("ItemType")
                    .unwrap_or("File")
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "file" => ns.write(path, &[], WriteMode::Create),
                    "directory" => ns.mkdir(path),
                    _ => return Err(invalid(path, "Expected File or Directory.")),
                }
                .map_err(fail)?;
                out.push(item(path, &ns.info(path).map_err(fail)?))
            }
            "Get-Content" => content(ns, path, p, &mut out, &mut remaining)?,
            "Set-Content" | "Add-Content" => {
                if p.get("Encoding")
                    .is_some_and(|s| !s.eq_ignore_ascii_case("utf8"))
                {
                    return Err(invalid(path, "Only utf8 encoding is supported."));
                }
                let mut text = String::from(p.require("Value")?);
                if !p.has("NoNewline") {
                    text.push('\n')
                }
                let mode = if cmd == "Set-Content" {
                    WriteMode::Replace
                } else {
                    WriteMode::Append
                };
                ns.write(path, text.as_bytes(), mode).map_err(fail)?
            }
            "Copy-Item" => copy(ns, path, &destination(ns, cwd, path, p)?, p.has("Recurse"))?,
            "Move-Item" => ns
                .rename(path, &destination(ns, cwd, path, p)?, p.has("Force"))
                .map_err(fail)?,
            "Remove-Item" => {
                if path == "/" {
                    return Err(fail(Failure::Denied));
                }
                if p.has("Confirm") && !confirmed(api, path) {
                    continue;
                }
                if p.has("Recurse") {
                    for (child, _) in walk(ns, path, true)?.into_iter().rev() {
                        ns.remove(&child, p.has("Force"))
                            .map_err(|e| error(&child, e))?
                    }
                } else {
                    ns.remove(path, p.has("Force")).map_err(fail)?
                }
            }
            _ => return Err(invalid(cmd, "Unavailable command.")),
        }
    }
    Ok(out)
}
