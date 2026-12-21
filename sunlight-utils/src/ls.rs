use sunlight_libc::{directory_v1_records, DirEntry, DirectoryRecord, Errno, FT_DIR};

mod presentation;
pub use presentation::{safe_name, Options};

pub fn list_v1(
    options: Options,
    output: sunlight_tui::output::Output,
    mut read: impl FnMut(&mut [u8], usize) -> Result<usize, Errno>,
    mut write: impl FnMut(&[u8]) -> Result<(), Errno>,
) -> Result<(usize, usize, usize), Error> {
    let marks = options.marks(output);
    let mut page = [0; sunlight_libc::DIRECTORY_PAGE_BYTES];
    let (mut offset, mut shown, mut pages) = (0usize, 0, 0);
    loop {
        let len = read(&mut page, offset).map_err(Error::Read)?;
        pages += 1;
        if len == 0 {
            return Ok((offset, shown, pages));
        }
        let mut rows = [DirectoryRecord {
            name: b"",
            kind: 0,
            size: 0,
        }; sunlight_libc::DIRECTORY_PAGE_BYTES / 24];
        let mut count = 0;
        for entry in directory_v1_records(page.get(..len).ok_or(Error::Read(Errno::Failed))?) {
            let entry = entry.ok_or(Error::Read(Errno::Failed))?;
            offset = offset.checked_add(1).ok_or(Error::Read(Errno::Failed))?;
            if !options.visible(entry.name) {
                continue;
            }
            if options.compatible(output) {
                write_entry(entry, true, options.long(), options.classify, &mut write)?;
            } else {
                *rows.get_mut(count).ok_or(Error::Read(Errno::Failed))? = entry;
                count += 1;
            }
            shown += 1;
        }
        if count != 0 {
            presentation::render(&rows[..count], options, output, marks, &mut write)?;
        }
    }
}

pub const PAGE_ENTRIES: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Read(Errno),
    Write(Errno),
}

pub fn list(
    show_all: bool,
    long_format: bool,
    classify: bool,
    mut read: impl FnMut(&mut [DirEntry], usize) -> Result<usize, Errno>,
    mut write: impl FnMut(&[u8]) -> Result<(), Errno>,
) -> Result<(usize, usize, usize), Error> {
    let mut entries = [DirEntry::zeroed(); PAGE_ENTRIES];
    let mut offset = 0usize;
    let mut shown = 0;
    let mut pages = 0;
    loop {
        let count = read(&mut entries, offset).map_err(Error::Read)?;
        pages += 1;
        if count == 0 {
            return Ok((offset, shown, pages));
        }
        let page = entries.get(..count).ok_or(Error::Read(Errno::Failed))?;
        offset = offset
            .checked_add(count)
            .ok_or(Error::Read(Errno::Failed))?;
        for entry in page {
            let name = entry
                .name
                .get(..usize::from(entry.name_len))
                .ok_or(Error::Read(Errno::Failed))?;
            shown += usize::from(write_entry(
                DirectoryRecord {
                    name,
                    kind: entry.file_type,
                    size: entry.size,
                },
                show_all,
                long_format,
                classify,
                &mut write,
            )?);
        }
    }
}

fn write_entry(
    entry: DirectoryRecord<'_>,
    show_all: bool,
    long_format: bool,
    classify: bool,
    write: &mut impl FnMut(&[u8]) -> Result<(), Errno>,
) -> Result<bool, Error> {
    let name = entry.name;
    if !show_all && name.first() == Some(&b'.') {
        return Ok(false);
    }
    let directory = entry.kind == FT_DIR;
    let mut row = [0; 11 + 20 + 1 + sunlight_libc::NATIVE_NAME_MAX + 1 + 1];
    let mut length = 0;
    if long_format {
        let mode = if directory {
            b"drwxr-xr-x "
        } else {
            b"-rw-r--r-- "
        };
        row[..mode.len()].copy_from_slice(mode);
        let mut digits = [0; 20];
        let mut first = digits.len();
        let mut size = entry.size;
        loop {
            first -= 1;
            digits[first] = b'0' + (size % 10) as u8;
            size /= 10;
            if size == 0 {
                break;
            }
        }
        length = mode.len() + digits.len() - first;
        row[mode.len()..length].copy_from_slice(&digits[first..]);
        row[length] = b' ';
        length += 1;
    }
    row[length..length + name.len()].copy_from_slice(name);
    length += name.len();
    if directory && (classify || !long_format) {
        row[length] = b'/';
        length += 1;
    }
    row[length] = b'\n';
    write(&row[..=length]).map_err(Error::Write)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{format, vec::Vec};
    use sunlight_tui::output::{Depth, Output};

    fn fixture(
        names: &[&str],
        flags: &[&str],
        terminal: bool,
        columns: u16,
        depth: Depth,
    ) -> Vec<u8> {
        let (options, _) = Options::parse(flags);
        let mut result = Vec::new();
        let stats = list_v1(
            options,
            Output::resolve(options.color, terminal, columns, depth, false),
            |page, offset| {
                let mut used = 0;
                for (index, name) in names.iter().enumerate().skip(offset) {
                    let length = (16 + name.len()).next_multiple_of(8);
                    if used + length > page.len() {
                        break;
                    }
                    let row = &mut page[used..used + length];
                    row.fill(0);
                    row[..8].copy_from_slice(&(index as u64 * 1024).to_le_bytes());
                    row[8..10].copy_from_slice(&(length as u16).to_le_bytes());
                    row[10] = if index == 0 { FT_DIR } else { 1 };
                    row[11] = name.len() as u8;
                    row[16..16 + name.len()].copy_from_slice(name.as_bytes());
                    used += length;
                }
                Ok(used)
            },
            |chunk| {
                result.extend_from_slice(chunk);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(stats.0, names.len());
        result
    }

    #[test]
    fn v1_preserves_order_identity_and_raw_redirects() {
        for count in [0, 1, 16, 49, 128, 512, 1024, 4096] {
            let names: Vec<_> = (0..count)
                .map(|index| format!("{} فارسی {index:04}.rs", "x".repeat(230)))
                .collect();
            let refs: Vec<_> = names.iter().map(|name| name.as_str()).collect();
            let expected: Vec<_> = names
                .iter()
                .enumerate()
                .flat_map(|(index, name)| {
                    name.bytes()
                        .chain(if index == 0 { "/\n" } else { "\n" }.bytes())
                })
                .collect();
            assert_eq!(fixture(&refs, &[], false, 80, Depth::Rgb), expected);
            assert_eq!(fixture(&refs, &[], true, 15, Depth::Plain), expected);
        }
    }

    #[test]
    fn marks_fit_or_wrap_and_never_leak_to_pipes() {
        let flags = ["--icons=always", "--color=never"];
        let names = ["dir", "界"];
        let text = fixture(&names, &flags, true, 13, Depth::Rgb);
        let line = core::str::from_utf8(&text).unwrap().trim_end();
        assert_eq!(sunlight_tui::width::cells(line), 12);
        assert_eq!(line.lines().count(), 1);
        assert_eq!(
            fixture(&names, &flags, true, 12, Depth::Rgb)
                .iter()
                .filter(|&&b| b == b'\n')
                .count(),
            2
        );
        assert_eq!(
            fixture(&names, &flags, false, 80, Depth::Rgb),
            "dir/\n界\n".as_bytes()
        );
        assert_eq!(
            fixture(
                &names,
                &["--plain", "--icons=always", "--color=always"],
                true,
                80,
                Depth::Rgb
            ),
            "dir/\n界\n".as_bytes()
        );
    }

    #[test]
    fn v1_safe_columns_color_and_long_metadata() {
        let names = ["a.rs", "界", "b\n\x1b"];
        assert_eq!(
            fixture(&names, &[], false, 80, Depth::Rgb),
            b"a.rs/\n\xe7\x95\x8c\nb\n\x1b\n"
        );
        assert_eq!(
            fixture(&names, &[], true, 80, Depth::Plain),
            "a.rs/  界  b\\n\\u{1b}\n".as_bytes()
        );
        assert_eq!(
            fixture(&["dir", "x"], &["-lh"], true, 80, Depth::Plain),
            b"d    0 B  dir\n-  1 KiB  x\n"
        );
        assert_eq!(
            fixture(&[".", "..", ".x"], &["-A"], false, 80, Depth::Ansi),
            b".x\n"
        );
        for (depth, start) in [
            (Depth::Rgb, "\x1b[38;2;112;201;237m"),
            (Depth::Indexed, "\x1b[38;5;81m"),
            (Depth::Ansi, "\x1b[96m"),
        ] {
            assert!(fixture(&names, &[], true, 80, depth).starts_with(start.as_bytes()));
        }
    }

    fn record(name: &[u8], directory: bool, size: u64) -> DirEntry {
        let mut entry = DirEntry::zeroed();
        entry.name[..name.len()].copy_from_slice(name);
        entry.name_len = name.len() as u8;
        entry.file_type = if directory { FT_DIR } else { 1 };
        entry.size = size;
        entry
    }

    #[test]
    fn short_pages_continue_and_hidden_entries_still_advance_offset() {
        for population in [0, 1, 16, 32, 48, 49, 50, 51, 64, 128, 256, 512, 1024, 4096] {
            let names: Vec<_> = (0..population)
                .map(|index| format!("{}élan {index:04}!", if index % 7 == 0 { "." } else { "" }))
                .collect();
            let expected: Vec<_> = names
                .iter()
                .filter(|name| !name.starts_with('.'))
                .flat_map(|name| name.bytes().chain([b'\n']))
                .collect();
            let mut output = Vec::new();
            let mut offsets = Vec::new();
            let stats = list(
                false,
                false,
                false,
                |page, offset| {
                    offsets.push(offset);
                    let count = (names.len() - offset).min(51);
                    for (slot, name) in page.iter_mut().zip(&names[offset..offset + count]) {
                        *slot = record(name.as_bytes(), false, 0);
                    }
                    Ok(count)
                },
                |row| {
                    output.extend_from_slice(row);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(output, expected);
            assert_eq!(
                offsets,
                (0..population)
                    .step_by(51)
                    .chain([population])
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                stats,
                (
                    population,
                    expected.iter().filter(|&&byte| byte == b'\n').count(),
                    offsets.len()
                )
            );
        }
    }

    #[test]
    fn formats_full_width_names_and_preserves_partial_read_failure() {
        let name = [b'x'; 64];
        let mut output = Vec::new();
        let result = list(
            true,
            true,
            true,
            |page, offset| match offset {
                0 => {
                    page[0] = record(&name, true, u64::MAX);
                    page[1] = record(b".empty", false, 0);
                    Ok(2)
                }
                2 => Err(Errno::Access),
                _ => panic!("unexpected offset"),
            },
            |row| {
                output.extend_from_slice(row);
                Ok(())
            },
        );
        assert_eq!(result, Err(Error::Read(Errno::Access)));
        assert_eq!(
            output,
            format!(
                "drwxr-xr-x {} {}/\n-rw-r--r-- 0 .empty\n",
                u64::MAX,
                core::str::from_utf8(&name).unwrap()
            )
            .as_bytes()
        );
    }

    #[test]
    fn stops_after_sink_failure_and_rejects_invalid_counts() {
        assert_eq!(
            list(
                false,
                false,
                false,
                |page, offset| {
                    assert_eq!(offset, 0);
                    page[0] = record(b"entry", false, 0);
                    Ok(1)
                },
                |_| Err(Errno::BrokenPipe)
            ),
            Err(Error::Write(Errno::BrokenPipe))
        );
        assert_eq!(
            list(
                false,
                false,
                false,
                |page, _| Ok(page.len() + 1),
                |_| panic!("invalid page reached output")
            ),
            Err(Error::Read(Errno::Failed))
        );
    }
}
