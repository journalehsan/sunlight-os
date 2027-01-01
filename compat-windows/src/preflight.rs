//! Read-only PE inspection. This does not confer execution authority.
use core::str;

type Result<T> = core::result::Result<T, &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol<'a> {
    Name(&'a str),
    Ordinal(u16),
}

pub struct Image<'a> {
    file: &'a [u8],
    table: &'a [u8],
    opt: &'a [u8],
}

fn bytes(b: &[u8], at: usize, n: usize) -> Result<&[u8]> {
    b.get(at..)
        .and_then(|s| s.get(..n))
        .ok_or("truncated PE range")
}
fn word(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize
}
fn dword(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn quad(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

impl<'a> Image<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Self> {
        let dos = bytes(file, 0, 64)?;
        let offset = dword(dos, 60);
        let nt = bytes(file, offset, 264)?;
        if &dos[..2] != b"MZ" || offset < 64 || &nt[..4] != b"PE\0\0" {
            return Err("invalid PE signature");
        }
        if word(nt, 4) != 0x8664 || word(nt, 20) != 240 || word(nt, 24) != 0x20b {
            return Err("expected AMD64 PE32+");
        }
        let opt = &nt[24..];
        let count = word(nt, 6);
        if !(1..=96).contains(&count)
            || word(nt, 22) & 0x2002 != 2
            || word(opt, 68) != 3
            || dword(opt, 108) != 16
        {
            return Err("expected console executable");
        }
        let table = bytes(file, offset + 264, count * 40)?;
        let image = Self { file, table, opt };
        let headers = dword(opt, 60);
        let size = image.size();
        if headers < offset + 264 + table.len()
            || headers > file.len()
            || size < headers
            || size > 64 << 20
            || size % 4096 != 0
            || dword(opt, 32) != 4096
            || dword(opt, 36) != 512
            || headers % 512 != 0
        {
            return Err("invalid image layout");
        }
        let mut end = headers;
        let mut entry = false;
        for (i, s) in table.chunks_exact(40).enumerate() {
            let (rva, n, raw, flags) = (dword(s, 12), dword(s, 16), dword(s, 20), dword(s, 36));
            end = if rva >= end && rva % 4096 == 0 {
                rva + dword(s, 8).max(n)
            } else {
                return Err("section overlap or alignment");
            };
            if end > size || end == rva || flags & 0xa0000000 == 0xa0000000 {
                return Err("invalid section or writable code");
            }
            if n > 0 {
                bytes(file, raw, n)?;
                if raw < headers
                    || raw % 512 != 0
                    || n % 512 != 0
                    || table[..i * 40].chunks_exact(40).any(|p| {
                        let start = dword(p, 20);
                        dword(p, 16) > 0 && raw < start + dword(p, 16) && start < raw + n
                    })
                {
                    return Err("invalid raw section");
                }
            }
            entry |= flags & 0x20000000 != 0
                && (rva..rva + n.min(dword(s, 8))).contains(&dword(opt, 16));
        }
        if !entry {
            return Err("invalid entry point");
        }
        if quad(opt, 112 + 13 * 8) != 0 {
            return Err("delay imports unsupported");
        }
        Ok(image)
    }
    pub fn size(&self) -> usize {
        dword(self.opt, 56)
    }
    fn raw(&self, rva: usize) -> Result<&'a [u8]> {
        for s in self.table.chunks_exact(40) {
            let start = dword(s, 12);
            let n = dword(s, 16);
            if (start..start + n).contains(&rva) {
                let raw = dword(s, 20);
                return Ok(&self.file[raw + (rva - start)..raw + n]);
            }
        }
        Err("unbacked RVA")
    }
    fn directory(&self, index: usize) -> Result<&'a [u8]> {
        let at = 112 + index * 8;
        if quad(self.opt, at) == 0 {
            return Ok(&[]);
        }
        let n = dword(self.opt, at + 4);
        if n == 0 {
            return Err("empty directory");
        }
        bytes(self.raw(dword(self.opt, at))?, 0, n)
    }
    fn name(&self, rva: usize) -> Result<&'a str> {
        let data = self.raw(rva)?;
        let n = data
            .iter()
            .take(256)
            .position(|&b| b == 0)
            .ok_or("unterminated name")?;
        if n == 0 || !data[..n].iter().all(u8::is_ascii_graphic) {
            return Err("invalid import name");
        }
        str::from_utf8(&data[..n]).map_err(|_| "invalid name")
    }
    /// Only publish collected observations after the complete walk succeeds.
    pub fn imports(&self, mut visit: impl FnMut(&'a str, Symbol<'a>, usize)) -> Result<usize> {
        let dir = self.directory(1)?;
        if dir.is_empty() {
            return Ok(0);
        }
        let mut count = 0;
        for desc in dir.chunks_exact(20).take(129) {
            if desc == [0; 20] {
                return Ok(count);
            }
            let dll = self.name(dword(desc, 12))?;
            if !dll
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                || dll.starts_with('.')
            {
                return Err("invalid module basename");
            }
            let iat = dword(desc, 16);
            let lookup = match dword(desc, 0) {
                0 => iat,
                rva => rva,
            };
            if (iat | lookup) % 8 != 0 {
                return Err("unaligned import table");
            }
            let slots = self.raw(iat)?.len() / 8;
            let mut rows = self.raw(lookup)?.chunks_exact(8);
            for i in 0.. {
                if i >= slots {
                    return Err("truncated IAT");
                }
                let value = quad(rows.next().ok_or("missing thunk terminator")?, 0);
                if value == 0 {
                    break;
                }
                count += 1;
                if count > 8192 {
                    return Err("too many imports");
                }
                let sym = if value >> 63 != 0 && value & 0x7fff_ffff_ffff_0000 == 0 {
                    Symbol::Ordinal(value as u16)
                } else if value <= u32::MAX as u64 {
                    bytes(self.raw(value as usize)?, 0, 2)?;
                    Symbol::Name(self.name(value as usize + 2)?)
                } else {
                    return Err("invalid thunk");
                };
                visit(dll, sym, iat + 8 * i);
            }
        }
        Err("missing import terminator")
    }

    /// Build a non-executable scratch copy. Discard output on any error.
    pub fn stage(&self, base: u64, out: &mut [u8]) -> Result<usize> {
        if out.len() != self.size()
            || base == 0
            || base % 65536 != 0
            || base > (1 << 47) - out.len() as u64
        {
            return Err("invalid staging range");
        }
        out.fill(0);
        let h = dword(self.opt, 60);
        out[..h].copy_from_slice(&self.file[..h]);
        for s in self.table.chunks_exact(40) {
            let (start, n, raw) = (dword(s, 12), dword(s, 16), dword(s, 20));
            if n != 0 {
                out[start..start + n].copy_from_slice(&self.file[raw..raw + n])
            }
        }
        let delta = base.wrapping_sub(quad(self.opt, 24));
        if delta == 0 {
            return Ok(0);
        }
        let mut blocks = self.directory(5)?;
        let mut count = 0;
        let mut end = h;
        while !blocks.is_empty() {
            let header = bytes(blocks, 0, 8)?;
            let (page, len) = (dword(header, 0), dword(header, 4));
            if page % 4096 != 0 || len < 8 || len % 4 != 0 {
                return Err("invalid relocation block");
            }
            for item in bytes(blocks, 8, len - 8)?.chunks_exact(2) {
                let fix = word(item, 0);
                if fix >> 12 == 0 {
                    continue;
                }
                let at = page + (fix & 4095);
                if fix >> 12 != 10 || at < end || at + 8 > out.len() {
                    return Err("unsupported or overlapping relocation");
                }
                end = at + 8;
                let value = quad(out, at).wrapping_add(delta);
                out[at..end].copy_from_slice(&value.to_le_bytes());
                count += 1;
            }
            blocks = &blocks[len..];
        }
        if count == 0 {
            return Err("no DIR64 relocations");
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;

    #[test]
    fn bounded_and_non_executing() {
        let mut f = fixture::build();
        for n in 0..f.len() {
            assert!(Image::parse(&f[..n]).is_err());
        }
        let image = Image::parse(&f).unwrap();
        let mut out = [0xff; 8192];
        assert_eq!(image.stage(0x140000000, &mut out), Ok(0));
        assert_eq!(&out[4096..4102], &fixture::CODE);
        assert!(out[4102..].iter().all(|&b| b == 0));
        assert!(image.stage(0x400000, &mut out).is_err());
        f[0x98 + 240 + 39] |= 0x80;
        assert!(Image::parse(&f).is_err());
    }
    fn put(f: &mut [u8], offset: usize, value: u32) {
        f[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
    }
    #[test]
    fn imports_and_relocations() {
        let mut f = fixture::build();
        let dirs = 0x98 + 112;
        put(&mut f, dirs + 8, 0x1040);
        put(&mut f, dirs + 12, 40);
        put(&mut f, 0x240 + 12, 0x1080);
        put(&mut f, 0x240 + 16, 0x1090);
        f[0x280..0x28a].copy_from_slice(b"msvcrt.dll");
        put(&mut f, 0x290, 0x10b0);
        f[0x298] = 7;
        f[0x29f] = 128;
        f[0x2b2..0x2b8].copy_from_slice(b"strlen");
        put(&mut f, dirs + 40, 0x1100);
        put(&mut f, dirs + 44, 12);
        put(&mut f, 0x300, 4096);
        put(&mut f, 0x304, 12);
        put(&mut f, 0x308, 0xa120);
        f[0x320..0x328].copy_from_slice(&0x140000123u64.to_le_bytes());
        let img = Image::parse(&f).unwrap();
        assert_eq!(
            img.imports(|dll, sym, iat| {
                assert_eq!(dll, "msvcrt.dll");
                assert_eq!(
                    sym,
                    if iat == 0x1090 {
                        Symbol::Name("strlen")
                    } else {
                        Symbol::Ordinal(7)
                    }
                );
            }),
            Ok(2)
        );
        assert_eq!(
            crate::bridge::check_managed(&img, "other.dll").unwrap_err(),
            "undeclared module msvcrt.dll"
        );
        assert_eq!(
            crate::bridge::check_managed(&img, "MSVCRT.DLL").unwrap_err(),
            "Export: msvcrt.dll!Ordinal(7)"
        );
        let mut out = [0; 8192];
        assert_eq!(img.stage(0x400000, &mut out), Ok(1));
        assert_eq!(quad(&out, 0x1120), 0x400123);
        put(&mut f, 0x308, 0xa120a120);
        assert!(Image::parse(&f).unwrap().stage(0x400000, &mut out).is_err());
        f[0x29e] = 1;
        assert!(Image::parse(&f).unwrap().imports(|_, _, _| {}).is_err());
        put(&mut f, dirs + 104, 1);
        assert!(Image::parse(&f).is_err());
    }
}
