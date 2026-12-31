//! Single-owner, write-through writer for bounded experimental volumes.
use super::*;
use alloc::{collections::BTreeSet, string::String, vec, vec::Vec};

type Sector = [u8; 512];
/// Completed barriers only. Initialization clears both sectors of a new zone.
#[derive(Clone, Copy, Debug)]
pub enum Purpose {
    Data,
    Inode,
    Bitmap,
    Directory,
    Indirect,
    Initialize,
    Mount,
    Explicit,
    Unmount,
    Shutdown,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Diagnostics {
    /// Uncertain mutation or lost lease. Offline inspection is required.
    pub fenced: bool,
    pub barriers: [u64; Purpose::Shutdown as usize + 1],
    pub orphan_reclaim_barriers: u64,
    pub orphans: usize,
    pub staged: usize,
    pub staged_payload_bytes: usize,
}

pub(super) struct Writer {
    barriers: [u64; Purpose::Shutdown as usize + 1],
    orphan_reclaim_barriers: u64,
    pub(super) failed: bool,
    pub(super) pending: Vec<(u32, Box<Sector>, Purpose)>,
    orphans: BTreeSet<u32>,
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
            barriers: [0; Purpose::Shutdown as usize + 1],
            orphan_reclaim_barriers: 0,
            orphans: BTreeSet::new(),
            failed: false,
            pending: Vec::new(),
            clock,
        });
        fs.barrier(Purpose::Mount)?;
        Ok(fs)
    }
    pub fn writable(&self) -> bool {
        self.writer.is_some()
    }
    /// Allocated inode and zone bitmap entries, including indirect zones.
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
    pub(crate) fn fence(&mut self) -> FsError {
        if let Some(w) = &mut self.writer {
            if !w.failed {
                w.failed = true;
                self.device.mutation_uncertain();
            }
        }
        Io
    }
    pub fn diagnostics(&self) -> Result<Diagnostics> {
        let w = self.writer.as_ref().ok_or(Unsupported)?;
        Ok(Diagnostics {
            fenced: w.failed,
            barriers: w.barriers,
            orphan_reclaim_barriers: w.orphan_reclaim_barriers,
            orphans: w.orphans.len(),
            staged: w.pending.len(),
            staged_payload_bytes: w.pending.len() * core::mem::size_of::<Sector>(),
        })
    }

    pub fn sync(&mut self) -> Result<()> {
        self.barrier(Purpose::Explicit)
    }

    pub(crate) fn sync_teardown(&mut self, shutdown: bool) -> Result<()> {
        self.barrier(if shutdown { Purpose::Shutdown } else { Purpose::Unmount })
    }
    fn barrier(&mut self, purpose: Purpose) -> Result<()> {
        if let Some(w) = &mut self.writer {
            if w.failed || !self.device.available() || self.device.flush().is_err() {
                return Err(self.fence());
            }
            let count = &mut w.barriers[purpose as usize];
            *count = count.saturating_add(1);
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
        for (lba, data, purpose) in pending {
            if self.device.write_block(lba.into(), &data).is_err() {
                return Err(self.fence());
            }
            self.barrier(purpose)?;
        }
        Ok(value)
    }
    fn stage(&mut self, z: u32, h: u32, b: Sector, purpose: Purpose) -> Result<()> {
        if z < 2 || z >= self.zones || h > 1 {
            return Err(Io);
        }
        let p = &mut self.writer.as_mut().ok_or(ReadOnlyFilesystem)?.pending;
        if p.len() >= 64 {
            return Err(NoMemory);
        }
        p.try_reserve(1).map_err(|_| NoMemory)?;
        p.push((z * 2 + h, Box::try_new(b).map_err(|_| NoMemory)?, purpose));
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
                    self.stage(z, h, b, Purpose::Bitmap)?;
                    if map == 2 {
                        return Ok(i);
                    }
                    let zone = self.first + i - 1;
                    for half in 0..2 {
                        self.stage(zone, half, [0; 512], Purpose::Initialize)?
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
            self.stage(z, h, b, Purpose::Bitmap)?;
        }
        Ok(())
    }
    fn save(&mut self, n: &Inode) -> Result<()> {
        let i = n.number - 1;
        let (z, h) = (self.table + i / 16, i / 8 % 2);
        let mut b = self.sector(z, h)?;
        let p = &mut b[(i % 8 * 64) as usize..][..64];
        p.fill(0);
        if n.mode != 0 {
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
        self.stage(z, h, b, Purpose::Inode)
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
            self.stage(z, i / 128, b, Purpose::Indirect)?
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
        self.stage(
            z,
            h,
            b,
            if node.kind == Kind::Directory {
                Purpose::Directory
            } else {
                Purpose::Data
            },
        )?;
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
                    self.stage(z, h, b, Purpose::Data)?;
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
                    self.stage(z, h, b, Purpose::Indirect)?
                }
            }
            if retained {
                return Ok(false);
            }
        } else if base < keep {
            return Ok(false);
        }
        free.try_reserve(1).map_err(|_| NoMemory)?;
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
    pub fn pending_unlink(&self, id: u32) -> bool {
        self.writer
            .as_ref()
            .is_some_and(|w| w.orphans.contains(&id))
    }

    fn reclaim(&mut self, mut node: Inode) -> Result<()> {
        node.mode = 0;
        self.shrink(&mut node, 0)?;
        self.release(2, &mut [node.number])
    }

    /// The namespace owner has retired the last handle. Even a preflight
    /// read failure now requires offline inspection of a zero-link inode.
    pub fn last_close(&mut self, id: u32) -> Result<()> {
        if !self.pending_unlink(id) {
            return Ok(());
        }
        let before = self.writer.as_ref().unwrap().barriers;
        let result = self.change(|fs, _| {
            let node = fs.inode(id)?;
            if node.links != 0 || !matches!(node.kind, Kind::Regular | Kind::Directory) {
                return Err(Io);
            }
            fs.reclaim(node)
        });
        let writer = self.writer.as_mut().unwrap();
        for (after, before) in writer.barriers.into_iter().zip(before) {
            writer.orphan_reclaim_barriers = writer.orphan_reclaim_barriers.saturating_add(after - before);
        }
        result.map_err(|_| self.fence())?;
        self.writer.as_mut().unwrap().orphans.remove(&id);
        Ok(())
    }

    fn drop_name(&mut self, mut node: Inode, open: bool, now: u32) -> Result<Option<u32>> {
        node.ctime = now;
        if node.kind == Kind::Directory {
            node.links = 0;
        } else {
            node.links = node.links.checked_sub(1).ok_or(Io)?;
        }
        if node.links != 0 {
            self.save(&node)?;
        } else if open {
            if !matches!(node.kind, Kind::Regular | Kind::Directory) {
                return Err(Busy);
            }
            self.save(&node)?;
            return Ok(Some(node.number));
        } else {
            self.reclaim(node)?;
        }
        Ok(None)
    }

    fn empty_directory(&mut self, node: &Inode, parent: u32) -> Result<()> {
        let mut empty = true;
        self.entries(node, parent, &mut |_, _| {
            empty = false;
            false
        })?;
        if !empty {
            return Err(NotEmpty);
        }
        if node.links != 2 {
            return Err(Io);
        }
        Ok(())
    }

    fn update_parent(&mut self, mut dir: Inode, now: u32) -> Result<()> {
        dir.mtime = now;
        dir.ctime = now;
        self.save(&dir)
    }

    pub fn remove(
        &mut self,
        path: &str,
        directory: bool,
        busy: impl FnOnce(u32) -> bool,
    ) -> Result<()> {
        let orphan = self.change(|fs, now| {
            let (mut parent, _, pos, node) = fs.slot(path)?;
            let node = node.ok_or(NotFound)?;
            let open = busy(node.number);
            if node.number == 1 {
                return Err(Busy);
            }
            match node.kind {
                Kind::Directory if directory => {
                    fs.empty_directory(&node, parent.number)?;
                    parent.links = parent.links.checked_sub(1).ok_or(Io)?;
                }
                Kind::Directory => return Err(IsDir),
                _ if directory => return Err(NotDir),
                Kind::Regular | Kind::Symlink => (),
                _ => return Err(Unsupported),
            }
            fs.patch(&mut parent, pos, &[0; 64])?;
            fs.update_parent(parent, now)?;
            fs.drop_name(node, open, now)
        })?;
        self.writer.as_mut().unwrap().orphans.extend(orphan);
        Ok(())
    }

    /// Returns false for an alias-to-self rename. Both paths are canonical,
    /// and writable admission forbids directory aliases and redirecting parents.
    pub fn rename(&mut self, old: &str, new: &str, busy: impl FnOnce(u32) -> bool) -> Result<bool> {
        let (changed, orphan) = self.change(|fs, now| {
            let (mut from, _, src, node) = fs.slot(old)?;
            let mut node = node.ok_or(NotFound)?;
            let (mut to, name, dst, victim) = fs.slot(new)?;
            let directory = node.kind == Kind::Directory;
            if directory && crate::path::strip_mount(new, old).is_some() && old != new {
                return Err(InvalidPath);
            }
            let mut open = false;
            if let Some(target) = victim {
                if target.number == node.number {
                    return Ok((false, None));
                }
                open = busy(target.number);
                if target.kind == Kind::Directory {
                    if !directory {
                        return Err(IsDir);
                    }
                    if open {
                        return Err(Busy);
                    }
                    fs.empty_directory(&target, to.number)?;
                    to.links = to.links.checked_sub(1).ok_or(Io)?;
                } else if directory {
                    return Err(NotDir);
                }
            }
            let moved = from.number != to.number;
            if !moved && victim.is_none() {
                fs.patch(&mut to, src, &record(node.number, name))?;
            } else {
                if dst >= MAX_ENTRIES * 64 {
                    return Err(NoSpace);
                }
                fs.patch(&mut to, dst, &record(node.number, name))?;
                if moved && directory {
                    to.links = to.links.checked_add(1).ok_or(NoSpace)?;
                    from.links = from.links.checked_sub(1).ok_or(Io)?;
                    fs.patch(&mut node, 64, &record(to.number, ".."))?;
                }
                fs.patch(&mut from, src, &[0; 64])?;
                if moved {
                    fs.update_parent(from, now)?
                }
            }
            fs.update_parent(to, now)?;
            node.ctime = now;
            fs.save(&node)?;
            let orphan = match victim {
                Some(v) => fs.drop_name(v, open, now)?,
                None => None,
            };
            Ok((true, orphan))
        })?;
        self.writer.as_mut().unwrap().orphans.extend(orphan);
        Ok(changed)
    }

    pub fn link(&mut self, old: &str, new: &str) -> Result<()> {
        self.change(|fs, now| {
            let mut node = fs.slot(old)?.3.ok_or(NotFound)?;
            if node.kind != Kind::Regular {
                return Err(OperationNotPermitted);
            }
            let (mut dir, name, pos, existing) = fs.slot(new)?;
            if existing.is_some() {
                return Err(AlreadyExists);
            }
            if pos >= MAX_ENTRIES * 64 {
                return Err(NoSpace);
            }
            node.links = node.links.checked_add(1).ok_or(NoSpace)?;
            node.ctime = now;
            fs.save(&node)?;
            fs.patch(&mut dir, pos, &record(node.number, name))?;
            fs.update_parent(dir, now)
        })
    }

    pub fn symlink(&mut self, target: &str, path: &str, uid: u32, gid: u32) -> Result<()> {
        self.change(|fs, now| {
            if target.is_empty() || target.as_bytes().contains(&0) {
                return Err(InvalidPath);
            }
            if target.len() > 255 {
                return Err(NameTooLong);
            }
            let (mut dir, name, pos, existing) = fs.slot(path)?;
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
                kind: Kind::Symlink,
                mode: 0o120777,
                links: 1,
                size: 0,
                atime: now,
                mtime: now,
                ctime: now,
                pointers: [0; 10],
            };
            fs.patch(&mut node, 0, target.as_bytes())?;
            fs.save(&node)?;
            fs.patch(&mut dir, pos, &record(node.number, name))?;
            fs.update_parent(dir, now)
        })
    }

    pub fn lookup_leaf(&mut self, path: &str) -> Result<Inode> {
        if path == "/" {
            self.inode(1)
        } else {
            self.slot(path)?.3.ok_or(NotFound)
        }
    }

    pub fn chmod(&mut self, path: &str, mode: u16) -> Result<()> {
        self.change(|fs, now| {
            if mode & !0o777 != 0 {
                return Err(OperationNotPermitted);
            }
            let mut node = fs.lookup(path)?;
            node.mode = node.mode & !0o777 | mode;
            node.ctime = now;
            fs.save(&node)
        })
    }
    pub fn chown(&mut self, path: &str, uid: u32, gid: u32) -> Result<()> {
        self.change(|fs, now| {
            let mut node = fs.lookup(path)?;
            node.uid = uid.try_into().map_err(|_| Unsupported)?;
            node.gid = gid.try_into().map_err(|_| Unsupported)?;
            node.ctime = now;
            fs.save(&node)
        })
    }
}
