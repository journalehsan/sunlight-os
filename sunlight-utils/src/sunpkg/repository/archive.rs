use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
};

use super::{Result, MAX_ARTIFACT_BYTES};

const BLOCK: u64 = 512;
const MAX_ENTRIES: usize = 4096;

pub(super) trait Reader {
    fn read_exact(&mut self, data: &mut [u8]) -> Result<()>;
    fn seek(&mut self, offset: u64) -> Result<()>;
}

pub(super) struct Member {
    pub offset: u64,
    pub size: u64,
    pub executable: bool,
}

pub(super) struct Plan {
    pub root: String,
    pub directories: BTreeSet<String>,
    pub files: BTreeMap<String, Member>,
}

pub(super) fn plan(reader: &mut impl Reader, len: u64) -> Result<Plan> {
    if !(3 * BLOCK..=MAX_ARTIFACT_BYTES).contains(&len) || len % BLOCK != 0 {
        return Err("invalid ustar archive size".into());
    }

    reader.seek(0)?;
    let mut offset = 0;
    let mut root = None::<String>;
    let mut directories = BTreeSet::new();
    let mut explicit_dirs = BTreeSet::new();
    let mut files = BTreeMap::new();
    let mut header = [0; BLOCK as usize];

    loop {
        if len - offset < 2 * BLOCK {
            return Err("missing ustar end marker".into());
        }
        reader.read_exact(&mut header)?;
        offset += BLOCK;
        if header.iter().all(|&b| b == 0) {
            require_zeroes(reader, len - offset)?;
            break;
        }
        if &header[257..265] != b"ustar\x0000" || header[157..257].iter().any(|&b| b != 0) {
            return Err("unsupported ustar header or link target".into());
        }
        let checksum: u64 = header[..148]
            .iter()
            .chain(&header[156..])
            .map(|&b| u64::from(b))
            .sum();
        if octal(&header[148..156])? != checksum + 8 * u64::from(b' ') {
            return Err("invalid ustar header checksum".into());
        }
        let directory = match header[156] {
            b'5' => true,
            b'0' | 0 => false,
            _ => return Err("unsupported ustar member type".into()),
        };
        let mode = octal(&header[100..108])?;
        let size = octal(&header[124..136])?;
        let padded = size
            .checked_add(BLOCK - 1)
            .ok_or("ustar member size overflow")?
            / BLOCK
            * BLOCK;
        if mode > 0o777 || padded > len - offset || (directory && size != 0) {
            return Err("invalid ustar member size or permissions".into());
        }

        let path = member_path(&header, directory)?;
        let top = path.split('/').next().ok_or("missing ustar root")?;
        if !top
            .strip_suffix(".sunapp")
            .is_some_and(|stem| !stem.is_empty() && !stem.starts_with('.'))
            || root.as_deref().is_some_and(|root| root != top)
        {
            return Err("expected a single top-level .sunapp directory".into());
        }
        root.get_or_insert_with(|| top.to_string());

        for (split, _) in path.match_indices('/') {
            let parent = &path[..split];
            if files.contains_key(parent) {
                return Err("ustar file is an ancestor of another member".into());
            }
            directories.insert(parent.to_string());
        }
        if directory {
            if files.contains_key(&path) || !explicit_dirs.insert(path.clone()) {
                return Err("duplicate ustar member".into());
            }
            directories.insert(path);
        } else {
            if directories.contains(&path)
                || files
                    .insert(
                        path,
                        Member {
                            offset,
                            size,
                            executable: mode & 0o111 != 0,
                        },
                    )
                    .is_some()
            {
                return Err("duplicate ustar member or conflicting path type".into());
            }
        }
        if directories.len() + files.len() > MAX_ENTRIES {
            return Err("too many ustar members".into());
        }
        reader.seek(offset + size)?;
        require_zeroes(reader, padded - size)?;
        offset += padded;
    }

    let root = root.ok_or("empty ustar archive")?;
    if !explicit_dirs.contains(&root) || !files.contains_key(&format!("{root}/Manifest.toml")) {
        return Err("ustar archive lacks an explicit SunApp root or manifest".into());
    }
    Ok(Plan {
        root,
        directories,
        files,
    })
}

fn member_path(header: &[u8], directory: bool) -> Result<String> {
    fn name(value: &[u8]) -> Result<&str> {
        let end = value.iter().position(|&b| b == 0).unwrap_or(value.len());
        core::str::from_utf8(&value[..end]).map_err(|_| "ustar path must use UTF-8".into())
    }
    let name_part = name(&header[..100])?;
    let prefix = name(&header[345..500])?;
    let name_part = if directory {
        name_part.strip_suffix('/').unwrap_or(name_part)
    } else {
        name_part
    };
    let path = if prefix.is_empty() {
        name_part.to_string()
    } else {
        format!("{prefix}/{name_part}")
    };
    if path.len() > 255
        || path.contains('\\')
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("unsafe ustar path".into());
    }
    Ok(path)
}

fn octal(field: &[u8]) -> Result<u64> {
    let first = field.iter().position(|&b| b != b' ').unwrap_or(field.len());
    let field = &field[first..];
    let digits = field
        .iter()
        .position(|&b| matches!(b, b' ' | 0))
        .unwrap_or(field.len());
    if digits == 0 || !field[digits..].iter().all(|&b| matches!(b, b' ' | 0)) {
        return Err("invalid ustar octal value".into());
    }
    let text = core::str::from_utf8(&field[..digits]).map_err(|_| "invalid ustar number")?;
    if !text.bytes().all(|b| matches!(b, b'0'..=b'7')) {
        return Err("invalid ustar octal digits".into());
    }
    u64::from_str_radix(text, 8).map_err(|_| "ustar value overflow".into())
}

fn require_zeroes(reader: &mut impl Reader, mut bytes: u64) -> Result<()> {
    let mut padding = [0; BLOCK as usize];
    while bytes > 0 {
        let chunk = bytes.min(BLOCK) as usize;
        reader.read_exact(&mut padding[..chunk])?;
        if padding[..chunk].iter().any(|&b| b != 0) {
            return Err("nonzero ustar padding or data after the end marker".into());
        }
        bytes -= chunk as u64;
    }
    Ok(())
}
