//! Strict Phase 1a profile. Validate the entire table before admitting a
//! single RX code section. Never execute arbitrary instructions from a file.
use crate::fixture::CODE;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Dos,
    Signature,
    Machine,
    OptionalHeader,
    ImageBase,
    LoaderConflict,
    Layout,
    Directory(usize),
    Section,
    Overlap,
    Characteristics,
    Entry,
}

#[derive(Debug)]
pub struct Image<'a> {
    pub base: usize,
    pub size: usize,
    pub rva: usize,
    pub code: &'a [u8],
    pub headers: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()) as usize
}
fn dword(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

pub fn parse(file: &[u8]) -> Result<Image<'_>, Error> {
    use Error::*;
    let dos = file.get(..64).ok_or(Truncated)?;
    let offset = dword(dos, 60);
    if &dos[..2] != b"MZ" || offset < 64 || offset % 4 != 0 {
        return Err(Dos);
    }
    let nt = file
        .get(offset..)
        .filter(|b| b.len() >= 24)
        .ok_or(Truncated)?;
    if &nt[..4] != b"PE\0\0" {
        return Err(Signature);
    }
    if word(nt, 4) != 0x8664 {
        return Err(Machine);
    }
    let count = word(nt, 6);
    if count == 0 || word(nt, 20) != 240 || word(nt, 22) != 0x23 {
        return Err(Layout);
    }
    let opt = nt.get(24..264).ok_or(Truncated)?;
    if word(opt, 0) != 0x20b || dword(opt, 108) != 16 || word(opt, 68) != 3 {
        return Err(OptionalHeader);
    }
    for (index, dir) in opt[112..].chunks_exact(8).enumerate() {
        if dir != [0; 8] {
            return Err(Directory(index));
        }
    }
    let base = u64::from_le_bytes(opt[24..32].try_into().unwrap()) as usize;
    let size = dword(opt, 56);
    if base == 0 || base % 65536 != 0 || base.checked_add(size).is_none_or(|end| end > 1 << 47) {
        return Err(ImageBase);
    }
    // services/user-space.ld anchors the first ELF text page here.
    // NOREPLACE remains authoritative for all other live mappings.
    if (base..base + size).contains(&0x400000) {
        return Err(LoaderConflict);
    }
    let table = nt.get(264..264 + count * 40).ok_or(Truncated)?;
    if dword(opt, 32) != 4096
        || dword(opt, 36) != 512
        || dword(opt, 60) != 512
        || offset + 264 + table.len() > 512
        || size != 8192
    {
        return Err(Layout);
    }
    let headers = file.get(..512).ok_or(Truncated)?;
    let mut section = None;
    for row in table.chunks_exact(40) {
        let (len, rva, raw_len, raw) = (
            dword(row, 8),
            dword(row, 12),
            dword(row, 16),
            dword(row, 20),
        );
        if rva != 4096
            || len == 0
            || len > raw_len
            || raw_len != 512
            || raw != 512
            || rva + raw_len > size
        {
            return Err(Section);
        }
        let data = file.get(raw..raw + raw_len).ok_or(Truncated)?;
        if dword(row, 36) != 0x60000020 || row[24..36] != [0; 12] {
            return Err(Characteristics);
        }
        // This profile has exactly one non-header page. Any second valid
        // section necessarily overlaps both its RVA and file span.
        if section.replace((rva, &data[..len])).is_some() {
            return Err(Overlap);
        }
    }
    let (rva, code) = section.ok_or(Section)?;
    if dword(opt, 16) != rva || code != CODE || file.len() != 1024 {
        return Err(Entry);
    }
    Ok(Image {
        base,
        size,
        rva,
        code,
        headers,
    })
}

#[cfg(test)]
mod tests {
    use super::{parse, Error::*};
    use crate::fixture::{build, CODE};
    const OPT: usize = 0x98;
    const TEXT: usize = OPT + 240;

    #[test]
    fn minimal() {
        let f = build();
        let image = parse(&f).unwrap();
        assert_eq!(image.base + image.rva, 0x140001000);
        assert_eq!(image.code, CODE);
    }

    #[test]
    fn all_truncations() {
        let f = build();
        for end in 0..f.len() {
            assert!(parse(&f[..end]).is_err());
        }
    }

    #[test]
    fn headers_and_sections() {
        for (offset, error) in [
            (0, Dos),
            (0x80, Signature),
            (0x84, Machine),
            (OPT, OptionalHeader),
            (TEXT + 8, Entry),
            (TEXT + 12, Section),
            (TEXT + 16, Section),
            (TEXT + 20, Section),
            (TEXT + 39, Characteristics),
            (OPT + 16, Entry),
            (513, Entry),
        ] {
            let mut f = build();
            f[offset] ^= 1;
            assert_eq!(parse(&f).unwrap_err(), error);
        }
        let mut f = build();
        f[60..64].copy_from_slice(&0xfffffffc_u32.to_le_bytes());
        assert_eq!(parse(&f).unwrap_err(), Truncated);
        let mut f = build();
        f[TEXT + 39] |= 0x80;
        assert_eq!(parse(&f).unwrap_err(), Characteristics);
    }

    #[test]
    fn rejects_nonempty_directories_including_import_exception_reloc_tls() {
        for index in 0..16 {
            for field in [0, 4] {
                let mut f = build();
                f[OPT + 112 + index * 8 + field] = 1;
                assert_eq!(parse(&f).unwrap_err(), Directory(index));
            }
        }
    }

    #[test]
    fn overlapping_sections() {
        let mut f = build();
        f[0x86] = 2;
        f.copy_within(TEXT..TEXT + 40, TEXT + 40);
        assert_eq!(parse(&f).unwrap_err(), Overlap);
    }

    #[test]
    fn conflicts_with_native_loader() {
        let mut f = build();
        f[OPT + 24..OPT + 32].copy_from_slice(&0x400000u64.to_le_bytes());
        assert_eq!(parse(&f).unwrap_err(), LoaderConflict);
    }

    #[test]
    fn invalid_bases() {
        for base in [0u64, 1, 1 << 47, u64::MAX - 65535] {
            let mut f = build();
            f[OPT + 24..OPT + 32].copy_from_slice(&base.to_le_bytes());
            assert_eq!(parse(&f).unwrap_err(), ImageBase);
        }
    }
}
