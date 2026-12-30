//! Single-owner, write-through writer for bounded experimental volumes.
use super::*;
use alloc::{collections::BTreeSet, string::String, vec, vec::Vec};

type Sector = [u8; 512];
pub(super) struct Writer {
    pub(super) failed: bool,
    pub(super) pending: Vec<(u32, Box<Sector>)>,
    clock: fn() -> u64,
}

fn put(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes())
}
fn record(id: u32, name: &str) -> [u8; 64] {
    let mut b = [0; 64];
    put(&mut b, 0, id);
    b[4..4 + name.len()].copy_from_slice(name.as_bytes());
    b
}
fn bit(b: &Sector, i: u32) -> bool {
    b[(i / 8 % 512) as usize] & (1 << (i % 8)) != 0
}

impl Volume {
    /// Caller supplies an exclusive stable lease and Unix nanosecond clock.
    pub fn mount_rw(device: Box<dyn BlockDevice + Send>, clock: fn() -> u64) -> Result<Self> {
        if device.is_read_only() {
            return Err(ReadOnlyFilesystem);
        }
        if !device.available() {
            return Err(Io);
        }
        let mut fs = Self::mount(device)?;
        if fs.inodes > 4096 || fs.zones > 32768 {
            return Err(Unsupported);
        }
        fs.verify()?;
        fs.writer = Some(Writer {
            failed: false,
            pending: Vec::new(),
            clock,
        });
        fs.sync()?;
        Ok(fs)
    }
    pub fn writable(&self) -> bool {
        self.writer.is_some()
    }
    /// Exact data-zone accounting for bounded writable volumes.
    pub fn allocation(&mut self) -> Result<(u32, u32)> {
        if !self.writable() {
            return Err(Unsupported);
        }
        let mut used = [0; 2];
        for (total, (map, end)) in used
            .iter_mut()
            .zip([(2, self.inodes), (self.zmap, self.zones - self.first)])
        {
            let mut page = [0; 512];
            for i in 0..=end {
                if i % 4096 == 0 {
                    page = self.sector(map + i / 8192, i / 4096 % 2)?
                }
                if i != 0 && bit(&page, i) {
                    *total += 1
                }
            }
        }
        Ok((used[0], used[1]))
    }
    #[cfg(any(not(target_os = "none"), feature = "attachment-transactions"))]
    pub(crate) fn capacity(&mut self) -> Result<(u32, u32, u32)> {
        let (_, used) = self.allocation()?;
        let total = self.zones - self.first;
        Ok((1024, total, total - used))
    }
    fn verify(&mut self) -> Result<()> {
        let mut refs = vec![0u16; self.inodes as usize + 1];
        let mut zones = vec![false; self.zones as usize];
        let mut todo = vec![(1, 1)];
        refs[1] = 1; // root's ".."
        while let Some((id, parent)) = todo.pop() {
            let node = self.inode(id)?;
            if node.kind == Kind::Special || node.mode & 0o7000 != 0 {
                return Err(Unsupported);
            }
            for (slot, z) in node.pointers.into_iter().enumerate() {
                if z != 0 {
                    self.check_tree(
                        z,
                        slot.saturating_sub(6),
                        [0, 1, 2, 3, 4, 5, 6, 7, 263, 65799][slot],
                        node.size.div_ceil(1024),
                        &mut zones,
                    )?;
                }
            }
            if node.kind == Kind::Directory {
                refs[id as usize] = refs[id as usize].checked_add(1).ok_or(Io)?;
                let mut names = BTreeSet::new();
                let mut valid = true;
                self.entries(&node, parent, &mut |name, child| {
                    let count = &mut refs[child.number as usize];
                    if !names.insert(String::from(name))
                        || (*count != 0 && child.kind == Kind::Directory)
                        || *count == u16::MAX
                    {
                        valid = false;
                        return false;
                    }
                    if *count == 0 {
                        todo.push((child.number, id))
                    }
                    *count += 1;
                    if child.kind == Kind::Directory {
                        refs[id as usize] += 1;
                    }
                    true
                })?;
                if !valid {
                    return Err(Io);
                }
            }
        }
        for (map, end) in [(2, self.inodes), (self.zmap, self.zones - self.first)] {
            let mut page = [0; 512];
            for i in 0..=end {
                if i % 4096 == 0 {
                    page = self.sector(map + i / 8192, i / 4096 % 2)?
                }
                if i == 0 {
                    continue;
                }
                let used = if map == 2 {
                    let n = refs[i as usize];
                    if n != 0 && self.inode(i)?.links != n {
                        return Err(Io);
                    }
                    n != 0
                } else {
                    zones[(self.first + i - 1) as usize]
                };
                if bit(&page, i) != used {
                    return Err(Io);
                }
            }
        }
        Ok(())
    }
    fn check_tree(
        &mut self,
        z: u32,
        depth: usize,
        base: u32,
        end: u32,
        seen: &mut [bool],
    ) -> Result<()> {
        if base >= end
            || z < self.first
            || z >= self.zones
            || core::mem::replace(&mut seen[z as usize], true)
        {
            return Err(Io);
        }
        if depth > 0 {
            let mut any = false;
            for h in 0..2 {
                let b = self.sector(z, h)?;
                for i in 0..128 {
                    let child = long(&b, i * 4);
                    if child != 0 {
                        any = true;
                        self.check_tree(
                            child,
                            depth - 1,
                            base + ((128 * h + i as u32) << (8 * (depth - 1))),
                            end,
                            seen,
                        )?;
                    }
                }
            }
            if !any {
                return Err(Io);
            }
        }
        Ok(())
    }
    fn fence(&mut self) -> FsError {
        if let Some(w) = &mut self.writer {
            if !w.failed {
                w.failed = true;
                self.device.mutation_uncertain();
            }
        }
        Io
    }
    pub fn sync(&mut self) -> Result<()> {
        if let Some(w) = &self.writer {
            if w.failed || !self.device.available() || self.device.flush().is_err() {
                return Err(self.fence());
            }
        }
        Ok(())
    }
    // Reads consult the newest staged sector. Abort before submission costs
    // no disk writes. After submission never try compensating writes.
    fn change<T>(&mut self, f: impl FnOnce(&mut Self, u32) -> Result<T>) -> Result<T> {
        let w = self.writer.as_ref().ok_or(ReadOnlyFilesystem)?;
        if w.failed || !self.device.available() || self.device.is_read_only() {
            return Err(self.fence());
        }
        let now = ((w.clock)() / 1_000_000_000)
            .try_into()
            .map_err(|_| Unsupported)?;
        let result = f(self, now);
        let pending = core::mem::take(&mut self.writer.as_mut().unwrap().pending);
        let value = result?;
        for (lba, data) in pending {
            if self.device.write_block(lba.into(), &data).is_err() {
                return Err(self.fence());
            }
            self.sync()?;
        }
        Ok(value)
    }
    fn stage(&mut self, z: u32, h: u32, b: Sector) -> Result<()> {
        if z < 2 || z >= self.zones || h > 1 {
            return Err(Io);
        }
        let p = &mut self.writer.as_mut().ok_or(ReadOnlyFilesystem)?.pending;
        if p.len() >= 64 {
            return Err(NoMemory);
        }
        p.push((z * 2 + h, Box::new(b)));
        Ok(())
    }
    fn allocate(&mut self, map: u32) -> Result<u32> {
        let end = if map == 2 {
            self.inodes
        } else {
            self.zones - self.first
        };
        for start in (0..=end).step_by(4096) {
            let (z, h) = (map + start / 8192, start / 4096 % 2);
            let mut b = self.sector(z, h)?;
            for i in start.max(if map == 2 { 2 } else { 1 })..=end.min(start + 4095) {
                if !bit(&b, i) {
                    b[(i / 8 % 512) as usize] |= 1 << (i % 8);
                    self.stage(z, h, b)?;
                    if map == 2 {
                        return Ok(i);
                    }
                    let zone = self.first + i - 1;
                    for half in 0..2 {
                        self.stage(zone, half, [0; 512])?
                    }
                    return Ok(zone);
                }
            }
        }
        Err(NoSpace)
    }
    fn release(&mut self, map: u32, bits: &mut [u32]) -> Result<()> {
        bits.sort_unstable();
        for group in bits.chunk_by(|a, b| a / 4096 == b / 4096) {
            let i = group[0];
            let (z, h) = (map + i / 8192, i / 4096 % 2);
            let mut b = self.sector(z, h)?;
            for &i in group {
                if i == 0 || (map == 2 && i == 1) || !bit(&b, i) {
                    return Err(Io);
                }
                b[(i / 8 % 512) as usize] &= !(1 << (i % 8));
            }
            self.stage(z, h, b)?;
        }
        Ok(())
    }
    fn save(&mut self, n: &Inode) -> Result<()> {
        let i = n.number - 1;
        let (z, h) = (self.table + i / 16, i / 8 % 2);
        let mut b = self.sector(z, h)?;
        let p = &mut b[(i % 8 * 64) as usize..][..64];
        p.fill(0);
        if n.links != 0 {
            for (s, v) in p.chunks_exact_mut(2).zip([n.mode, n.links, n.uid, n.gid]) {
                s.copy_from_slice(&v.to_le_bytes())
            }
            for (s, v) in p[8..].chunks_exact_mut(4).zip(
                [n.size, n.atime, n.mtime, n.ctime]
                    .into_iter()
                    .chain(n.pointers),
            ) {
                s.copy_from_slice(&v.to_le_bytes())
            }
        }
        self.stage(z, h, b)
    }
    fn branch(&mut self, mut z: u32, depth: usize, index: u32) -> Result<(u32, u32)> {
        if z == 0 {
            z = self.allocate(self.zmap)?
        }
        if depth == 0 {
            return Ok((z, z));
        }
        let i = (index >> (8 * (depth - 1))) & 255;
        let mut b = self.sector(z, i / 128)?;
        let at = (i % 128 * 4) as usize;
        let old = long(&b, at);
        let (child, leaf) = self.branch(old, depth - 1, index)?;
        if old == 0 {
            put(&mut b, at, child);
            self.stage(z, i / 128, b)?
        }
        Ok((z, leaf))
    }
    fn patch(&mut self, node: &mut Inode, offset: u32, bytes: &[u8]) -> Result<()> {
        let end = offset
            .checked_add(bytes.len() as u32)
            .filter(|e| *e <= self.maximum)
            .ok_or(NoSpace)?;
        let (slot, index, depth) = address(offset / 1024);
        let (root, z) = self.branch(node.pointers[slot], depth, index)?;
        node.pointers[slot] = root;
        let h = offset / 512 % 2;
        let mut b = self.sector(z, h)?;
        let i = (offset % 512) as usize;
        b[i..i + bytes.len()].copy_from_slice(bytes);
        self.stage(z, h, b)?;
        node.size = node.size.max(end);
        Ok(())
    }
    // Clear the old EOF tail before exposing offsets beyond that block.
    fn gap(&mut self, n: &Inode, offset: u32) -> Result<()> {
        if offset > n.size && n.size % 1024 != 0 {
            let z = self.zone(n, n.size / 1024)?;
            if z != 0 {
                for h in n.size / 512 % 2..2 {
                    let mut b = self.sector(z, h)?;
                    let start = (n.size % 1024).saturating_sub(h * 512) as usize;
                    b[start..].fill(0);
                    self.stage(z, h, b)?;
                }
            }
        }
        Ok(())
    }
    pub fn write(&mut self, id: u32, offset: usize, data: &[u8]) -> Result<usize> {
        if !self.writable() {
            return Err(ReadOnlyFilesystem);
        }
        let mut node = self.inode(id)?;
        if node.kind != Kind::Regular {
            return Err(UnexpectedType);
        }
        let mut done = 0;
        while done < data.len() {
            let at = offset.checked_add(done).ok_or(InvalidPath)?;
            let len = (512 - at % 512)
                .min(data.len() - done)
                .min((self.maximum as usize).saturating_sub(at));
            let r = self.change(|fs, now| {
                if len == 0 {
                    return Err(NoSpace);
                }
                fs.gap(&node, at as u32)?;
                fs.patch(&mut node, at as u32, &data[done..done + len])?;
                node.mtime = now;
                node.ctime = now;
                fs.save(&node)
            });
            if let Err(e) = r {
                return if done == 0 { Err(e) } else { Ok(done) };
            }
            done += len;
        }
        Ok(done)
    }
    // Only the branch straddling EOF needs edits. Detached subtrees
    // are walked for accounting without rewriting their contents.
    fn prune(
        &mut self,
        z: u32,
        depth: usize,
        base: u32,
        keep: u32,
        free: &mut Vec<u32>,
    ) -> Result<bool> {
        if depth > 0 {
            let mut retained = false;
            for h in 0..2 {
                let mut b = self.sector(z, h)?;
                let mut changed = false;
                for i in 0..128 {
                    let child = long(&b, i * 4);
                    if child == 0 {
                        continue;
                    }
                    let span = 1 << (8 * (depth - 1));
                    let start = base + (h * 128 + i as u32) * span;
                    if start + span <= keep || !self.prune(child, depth - 1, start, keep, free)? {
                        retained = true
                    } else {
                        put(&mut b, i * 4, 0);
                        changed = true
                    }
                }
                if changed && base < keep {
                    self.stage(z, h, b)?
                }
            }
            if retained {
                return Ok(false);
            }
        } else if base < keep {
            return Ok(false);
        }
        free.push(z - self.first + 1);
        Ok(true)
    }
    fn shrink(&mut self, node: &mut Inode, size: u32) -> Result<()> {
        let mut free = Vec::new();
        for (i, p) in node.pointers.iter_mut().enumerate() {
            if *p != 0
                && self.prune(
                    *p,
                    i.saturating_sub(6),
                    [0, 1, 2, 3, 4, 5, 6, 7, 263, 65799][i],
                    size.div_ceil(1024),
                    &mut free,
                )?
            {
                *p = 0
            }
        }
        node.size = size;
        self.save(node)?;
        self.release(self.zmap, &mut free)
    }
    pub fn truncate(&mut self, id: u32, size: usize) -> Result<()> {
        self.change(|fs, now| {
            if size > fs.maximum as usize {
                return Err(NoSpace);
            }
            let mut node = fs.inode(id)?;
            if node.kind != Kind::Regular {
                return Err(UnexpectedType);
            }
            node.mtime = now;
            node.ctime = now;
            fs.gap(&node, size as u32)?;
            fs.shrink(&mut node, size as u32)
        })
    }
    fn slot<'a>(&mut self, path: &'a str) -> Result<(Inode, &'a str, u32, Option<Inode>)> {
        crate::path::validate_absolute(path)?;
        if path.len() > 255 || path.split('/').count() > 33 {
            return Err(NameTooLong);
        }
        let (parent, name) = path.rsplit_once('/').ok_or(InvalidPath)?;
        if name.is_empty() || path.contains("//") {
            return Err(InvalidPath);
        }
        if name.len() > 60 {
            return Err(NameTooLong);
        }
        let dir = self.lookup(if parent.is_empty() { "/" } else { parent })?;
        if dir.kind != Kind::Directory {
            return Err(NotDir);
        }
        let mut empty = dir.size;
        let mut b = [0; 512];
        for at in (0..dir.size).step_by(512) {
            let len = self.data(&dir, at as usize, &mut b)?;
            for (i, r) in b[..len].chunks_exact(64).enumerate() {
                let id = long(r, 0);
                let pos = at + i as u32 * 64;
                if id == 0 {
                    empty = empty.min(pos)
                } else if r[4..].split(|b| *b == 0).next() == Some(name.as_bytes()) {
                    return Ok((dir, name, pos, Some(self.inode(id)?)));
                }
            }
        }
        Ok((dir, name, empty, None))
    }
    pub fn create(
        &mut self,
        path: &str,
        uid: u32,
        gid: u32,
        mode: u16,
        directory: bool,
    ) -> Result<u32> {
        self.change(|fs, now| {
            let (mut parent, name, pos, existing) = fs.slot(path)?;
            if existing.is_some() {
                return Err(AlreadyExists);
            }
            if pos >= MAX_ENTRIES * 64 {
                return Err(NoSpace);
            }
            let mut node = Inode {
                number: fs.allocate(2)?,
                uid: uid.try_into().map_err(|_| Unsupported)?,
                gid: gid.try_into().map_err(|_| Unsupported)?,
                kind: if directory {
                    Kind::Directory
                } else {
                    Kind::Regular
                },
                mode: mode & 0o777 | if directory { 0o40000 } else { 0o100000 },
                links: if directory { 2 } else { 1 },
                size: 0,
                atime: now,
                mtime: now,
                ctime: now,
                pointers: [0; 10],
            };
            let id = node.number;
            if directory {
                fs.patch(&mut node, 0, &record(id, "."))?;
                fs.patch(&mut node, 64, &record(parent.number, ".."))?;
                parent.links = parent.links.checked_add(1).ok_or(NoSpace)?;
            }
            fs.save(&node)?;
            fs.patch(&mut parent, pos, &record(id, name))?;
            parent.mtime = now;
            parent.ctime = now;
            fs.save(&parent)?;
            Ok(id)
        })
    }
    pub fn remove(
        &mut self,
        path: &str,
        directory: bool,
        busy: impl FnOnce(u32) -> bool,
    ) -> Result<()> {
        self.change(|fs, now| {
            let (mut parent, _, pos, node) = fs.slot(path)?;
            let mut node = node.ok_or(NotFound)?;
            if node.number == 1 || busy(node.number) {
                return Err(Busy);
            }
            match node.kind {
                Kind::Directory if directory => {
                    let mut empty = true;
                    fs.entries(&node, parent.number, &mut |_, _| {
                        empty = false;
                        false
                    })?;
                    if !empty {
                        return Err(NotEmpty);
                    }
                    parent.links -= 1;
                    node.links = 0;
                }
                Kind::Directory => return Err(IsDir),
                _ if directory => return Err(NotDir),
                Kind::Regular => node.links -= 1,
                _ => return Err(Unsupported),
            }
            fs.patch(&mut parent, pos, &[0; 64])?;
            parent.mtime = now;
            parent.ctime = now;
            fs.save(&parent)?;
            node.ctime = now;
            if node.links != 0 {
                return fs.save(&node);
            }
            fs.shrink(&mut node, 0)?;
            fs.release(2, &mut [node.number])
        })
    }
}
