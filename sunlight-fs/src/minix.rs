//! Linux little-endian MINIX v3, 1 KiB zones. The owner must provide a
//! stable, isolated device. Only mount_rw admits ordered mutations.
mod writer;
use crate::{
    BlockDevice,
    FsError::{self, *},
};
use alloc::boxed::Box;
pub use writer::{Diagnostics, Purpose};

type Result<T> = core::result::Result<T, FsError>;
const ZONE: usize = 1024;
const MAX_ENTRIES: u32 = 4096;

pub struct Volume {
    writer: Option<writer::Writer>,
    device: Box<dyn BlockDevice + Send>,
    inodes: u32,
    zones: u32,
    zmap: u32,
    table: u32,
    first: u32,
    maximum: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Regular,
    Directory,
    Symlink,
    Special,
}

#[derive(Clone, Copy, Debug)]
pub struct Inode {
    pub number: u32,
    pub mode: u16,
    pub links: u16,
    pub uid: u16,
    pub gid: u16,
    pub size: u32,
    pub atime: u32,
    pub mtime: u32,
    pub ctime: u32,
    pub kind: Kind,
    pointers: [u32; 10],
}

fn word(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn long(b: &[u8], i: usize) -> u32 {
    u32::from(word(b, i)) | u32::from(word(b, i + 2)) << 16
}

impl Volume {
    pub fn mount(mut device: Box<dyn BlockDevice + Send>) -> Result<Self> {
        let mut b = [0; 512];
        if device.block_count() < 4 {
            return Err(Io);
        }
        device.read_block(2, &mut b).map_err(|_| Io)?;
        if word(&b, 24) != 0x4d5a
            || word(&b, 28) != 1024
            || word(&b, 12) != 0
            || word(&b, 4) != 0
            || word(&b, 14) != 0
            || word(&b, 26) != 0
            || b[30] != 0
        {
            return Err(Unsupported);
        }
        let inodes = long(&b, 0);
        let im = u32::from(word(&b, 6));
        let zm = u32::from(word(&b, 8));
        let table = 2 + im + zm;
        let first = u32::from(word(&b, 10));
        let maximum = long(&b, 16);
        let zones = long(&b, 20);
        if inodes == 0
            || im * 8192 <= inodes
            || first != table + inodes.div_ceil(16)
            || first >= zones
            || zm * 8192 <= zones - first
            || u64::from(zones) * 2 > device.block_count()
            || !(128..=0x7fff_ffff).contains(&maximum)
        {
            return Err(Io);
        }
        let mut fs = Self {
            writer: None,
            device,
            inodes,
            zones,
            zmap: 2 + im,
            table,
            first,
            maximum,
        };
        fs.allocated(2, 0)?;
        fs.allocated(fs.zmap, 0)?;
        let root = fs.inode(1)?;
        fs.entries(&root, 1, &mut |_, _| true)?;
        Ok(fs)
    }
    fn sector(&mut self, zone: u32, half: u32) -> Result<[u8; 512]> {
        if zone >= self.zones || half > 1 {
            return Err(Io);
        }
        if let Some(w) = &self.writer {
            if w.failed || !self.device.available() {
                return Err(Io);
            }
            if let Some((_, b, _)) = w
                .pending
                .iter()
                .rev()
                .find(|(l, _, _)| *l == zone * 2 + half)
            {
                return Ok(**b);
            }
        }
        let mut bytes = [0; 512];
        self.device
            .read_block(u64::from(zone) * 2 + u64::from(half), &mut bytes)
            .map_err(|_| Io)?;
        Ok(bytes)
    }
    fn allocated(&mut self, map: u32, bit: u32) -> Result<()> {
        let b = self.sector(map + bit / 8192, bit / 4096 % 2)?;
        if b[(bit / 8 % 512) as usize] & (1 << (bit % 8)) == 0 {
            return Err(Io);
        }
        Ok(())
    }
    fn check_zone(&mut self, z: u32) -> Result<()> {
        if z < self.first || z >= self.zones {
            return Err(Io);
        }
        self.allocated(self.zmap, z - self.first + 1)
    }
    pub fn inode(&mut self, number: u32) -> Result<Inode> {
        if number == 0 || number > self.inodes {
            return Err(Io);
        }
        self.allocated(2, number)?;
        let index = number - 1;
        let sector = self.sector(self.table + index / 16, index / 8 % 2)?;
        let b = &sector[(index % 8 * 64) as usize..];
        let mode = word(b, 0);
        let links = word(b, 2);
        let size = long(b, 8);
        let kind = match mode & 0o170000 {
            0o100000 => Kind::Regular,
            0o040000 if size >= 128 && size % 64 == 0 && size / 64 <= MAX_ENTRIES => {
                Kind::Directory
            }
            0o120000 if (1..=255).contains(&size) => Kind::Symlink,
            0o010000 | 0o020000 | 0o060000 | 0o140000 => Kind::Special,
            _ => return Err(Io),
        };
        if (links == 0 && !self.pending_unlink(number)) || size > self.maximum {
            return Err(Io);
        }
        let pointers = core::array::from_fn(|i| long(b, 24 + i * 4));
        if kind != Kind::Special {
            for (i, &z) in pointers.iter().enumerate() {
                if z != 0 {
                    let start = [0, 1, 2, 3, 4, 5, 6, 7, 263, 65799][i];
                    if start * 1024 >= size || pointers[..i].contains(&z) {
                        return Err(Io);
                    }
                    self.check_zone(z)?;
                }
            }
        }
        Ok(Inode {
            number,
            mode,
            links,
            uid: word(b, 4),
            gid: word(b, 6),
            size,
            atime: long(b, 12),
            mtime: long(b, 16),
            ctime: long(b, 20),
            kind,
            pointers,
        })
    }
    fn zone(&mut self, node: &Inode, n: u32) -> Result<u32> {
        let (slot, relative, depth) = address(n);
        let mut z = node.pointers[slot];
        let mut seen = [0; 3];
        for level in (0..depth).rev() {
            if z == 0 {
                break;
            }
            seen[level] = z;
            let index = (relative >> (8 * level)) & 255;
            let sector = self.sector(z, index / 128)?;
            z = long(&sector, (index % 128 * 4) as usize);
            if z != 0 {
                if seen.contains(&z) || node.pointers.contains(&z) {
                    return Err(Io);
                }
                self.check_zone(z)?;
            }
        }
        Ok(z)
    }
    fn data(&mut self, node: &Inode, offset: usize, out: &mut [u8]) -> Result<usize> {
        let len = out.len().min((node.size as usize).saturating_sub(offset));
        let mut done = 0;
        while done < len {
            let at = offset + done;
            let z = self.zone(node, (at / ZONE) as u32)?;
            let pos = at % 512;
            let count = (512 - pos).min(len - done);
            let dst = &mut out[done..done + count];
            if z == 0 {
                if node.kind != Kind::Regular {
                    return Err(Io);
                }
                dst.fill(0);
            } else {
                let b = self.sector(z, (at / 512 % 2) as u32)?;
                dst.copy_from_slice(&b[pos..pos + count]);
            }
            done += count;
        }
        Ok(done)
    }
    pub fn read(&mut self, number: u32, offset: usize, out: &mut [u8]) -> Result<usize> {
        let node = self.inode(number)?;
        match node.kind {
            Kind::Regular => self.data(&node, offset, out),
            Kind::Directory => Err(IsDir),
            _ => Err(Unsupported),
        }
    }
    pub fn read_link(&mut self, number: u32, out: &mut [u8]) -> Result<usize> {
        let node = self.inode(number)?;
        if node.kind != Kind::Symlink {
            return Err(UnexpectedType);
        }
        if out.len() < node.size as usize {
            return Err(BufferTooSmall);
        }
        let len = self.data(&node, 0, out)?;
        if out[..len].contains(&0) {
            return Err(Io);
        }
        Ok(len)
    }
    fn entries(
        &mut self,
        dir: &Inode,
        parent: u32,
        visit: &mut dyn FnMut(&str, Inode) -> bool,
    ) -> Result<()> {
        if dir.kind != Kind::Directory {
            return Err(NotDir);
        }
        let mut page = [0; 512];
        for offset in (0..dir.size as usize).step_by(512) {
            let count = self.data(dir, offset, &mut page)?;
            for (slot, record) in page[..count].chunks_exact(64).enumerate() {
                let id = long(record, 0);
                let name = &record[4..];
                let end = name.iter().position(|&b| b == 0).unwrap_or(60);
                let index = offset / 64 + slot;
                if index < 2 {
                    let (expected, bytes) = if index == 0 {
                        (dir.number, ".")
                    } else {
                        (parent, "..")
                    };
                    if id != expected || &name[..end] != bytes.as_bytes() {
                        return Err(Io);
                    }
                    continue;
                }
                if id == 0 {
                    continue;
                }
                let name = core::str::from_utf8(&name[..end]).map_err(|_| InvalidPath)?;
                if matches!(name, "" | "." | "..")
                    || name.contains('/')
                    || id == dir.number
                    || id == parent
                {
                    return Err(Io);
                }
                let child = self.inode(id)?;
                if !visit(name, child) {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
    fn child(&mut self, dir: &Inode, parent: u32, name: &str) -> Result<Inode> {
        if name.len() > 60 {
            return Err(NameTooLong);
        }
        let mut found = None;
        let mut duplicate = false;
        self.entries(dir, parent, &mut |n, node| {
            if name == n && found.replace(node).is_some() {
                duplicate = true;
                return false;
            }
            true
        })?;
        if duplicate {
            return Err(Io);
        }
        found.ok_or(NotFound)
    }
    // Only sibling links to regular files: never skip a VFS parent search
    // check, redirect a directory, or escape into another mount.
    fn resolve(&mut self, path: &str) -> Result<(Inode, u32)> {
        crate::path::validate_absolute(path)?;
        if path.len() > 255 {
            return Err(NameTooLong);
        }
        let mut node = self.inode(1)?;
        let mut parent = 1;
        let mut ancestors = [0; 32];
        for (depth, name) in path.split('/').filter(|s| !s.is_empty()).enumerate() {
            if depth >= ancestors.len() {
                return Err(InvalidPath);
            }
            ancestors[depth] = node.number;
            let mut next = self.child(&node, parent, name)?;
            let mut links = [0; 8];
            let mut hops = 0;
            while next.kind == Kind::Symlink {
                if hops == links.len() || links.contains(&next.number) {
                    return Err(InvalidPath);
                }
                links[hops] = next.number;
                hops += 1;
                let mut buf = [0; 255];
                let len = self.read_link(next.number, &mut buf)?;
                let target = core::str::from_utf8(&buf[..len]).map_err(|_| InvalidPath)?;
                if target.contains('/') || matches!(target, "." | "..") {
                    return Err(PermissionDenied);
                }
                next = self.child(&node, parent, target)?;
            }
            if hops != 0 && next.kind != Kind::Regular || next.kind == Kind::Special {
                return Err(Unsupported);
            }
            if ancestors.contains(&next.number) {
                return Err(Io);
            }
            parent = node.number;
            node = next;
        }
        Ok((node, parent))
    }
    pub fn lookup(&mut self, path: &str) -> Result<Inode> {
        self.resolve(path).map(|p| p.0)
    }
    pub fn list(&mut self, path: &str, visit: &mut dyn FnMut(&str, Inode) -> bool) -> Result<()> {
        let (dir, parent) = self.resolve(path)?;
        self.entries(&dir, parent, visit)
    }
}
fn address(n: u32) -> (usize, u32, usize) {
    match n {
        0..=6 => (n as usize, 0, 0),
        7..=262 => (7, n - 7, 1),
        263..=65798 => (8, n - 263, 2),
        _ => (9, n - 65799, 3),
    }
}
