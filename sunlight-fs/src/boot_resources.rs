use crate::{ramfs::RAMFS_MAX_ENTRIES, FsError, RamEntry};
use alloc::{boxed::Box, vec::Vec};

pub const MAGIC: &[u8; 8] = b"SUNRES01";
pub const BLOCK: usize = 4096;
pub const MAX_BYTES: usize = 256 * 1024 * 1024;
pub const USER_ADDRESS: u64 = 0x0000_0020_0000_0000;
pub const HEADER: usize = 24;
pub const ENTRY: usize = 24;
pub const DESCRIPTOR: usize = 12;

fn word(bytes: &[u8], offset: usize) -> Result<usize, FsError> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or(FsError::Io)?
            .try_into()
            .unwrap(),
    ) as usize)
}

pub fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2166136261u32, |hash, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16777619)
    })
}

pub fn archive_size(header: &[u8]) -> Result<usize, FsError> {
    let size = word(header, 8)?;
    if header.get(..8) != Some(MAGIC) || !(HEADER..=MAX_BYTES).contains(&size) {
        return Err(FsError::Io);
    }
    Ok(size)
}

#[derive(Clone)]
pub(crate) struct Resource {
    archive: &'static [u8],
    descriptors: &'static [u8],
    pub(crate) len: usize,
}

impl Resource {
    fn validate(&self, payload: usize, scratch: &mut [u8; BLOCK]) -> Result<(), FsError> {
        for (index, descriptor) in self.descriptors.chunks_exact(DESCRIPTOR).enumerate() {
            let start = word(descriptor, 0)?;
            let size = word(descriptor, 4)?;
            let expected = BLOCK.min(self.len - index * BLOCK);
            if start < payload || !(1..=expected).contains(&size) {
                return Err(FsError::Io);
            }
            let input = self.archive.get(start..start + size).ok_or(FsError::Io)?;
            let block = Self::decode(input, &mut scratch[..expected])?;
            if checksum(block) != word(descriptor, 8)? as u32 {
                return Err(FsError::Io);
            }
        }
        Ok(())
    }

    fn block(&self, index: usize) -> &[u8] {
        let at = index * DESCRIPTOR;
        let start = u32::from_le_bytes(self.descriptors[at..at + 4].try_into().unwrap()) as usize;
        let size =
            u32::from_le_bytes(self.descriptors[at + 4..at + 8].try_into().unwrap()) as usize;
        &self.archive[start..start + size]
    }

    fn decode<'a>(input: &'a [u8], target: &'a mut [u8]) -> Result<&'a [u8], FsError> {
        if input.len() == target.len() {
            return Ok(input);
        }
        if lz4_flex::block::decompress_into(input, target).map_err(|_| FsError::Io)? != target.len()
        {
            return Err(FsError::Io);
        }
        Ok(target)
    }

    pub(crate) fn read(&self, offset: usize, output: &mut [u8]) -> Result<usize, FsError> {
        let count = output.len().min(self.len.saturating_sub(offset));
        let mut done = 0;
        let mut scratch = [0; BLOCK];
        while done < count {
            let position = offset + done;
            let index = position / BLOCK;
            let expected = BLOCK.min(self.len - index * BLOCK);
            let within = position % BLOCK;
            let take = (expected - within).min(count - done);
            let input = self.block(index);
            let dest = &mut output[done..done + take];
            if input.len() != expected && take == expected {
                Self::decode(input, dest)?;
            } else {
                let block = Self::decode(input, &mut scratch[..expected])?;
                dest.copy_from_slice(&block[within..within + take]);
            }
            done += take;
        }
        Ok(done)
    }
}

pub fn entries(archive: &'static [u8]) -> Result<&'static [RamEntry], FsError> {
    let count = word(archive, 12)?;
    let payload = word(archive, 16)?;
    let inventory = word(archive, 20)?;
    if archive_size(archive)? != archive.len()
        || count > RAMFS_MAX_ENTRIES
        || !(HEADER..=payload).contains(&inventory)
        || payload > archive.len()
    {
        return Err(FsError::Io);
    }
    let mut entries: Vec<RamEntry> = Vec::new();
    entries
        .try_reserve_exact(count)
        .map_err(|_| FsError::NoMemory)?;
    let mut cursor = HEADER;
    let mut scratch = [0; BLOCK];
    for _ in 0..count {
        let record = archive.get(cursor..cursor + ENTRY).ok_or(FsError::Io)?;
        cursor += ENTRY;
        let end = cursor + word(record, 0)?;
        if end > inventory {
            return Err(FsError::Io);
        }
        let path = core::str::from_utf8(&archive[cursor..end]).map_err(|_| FsError::Io)?;
        if !path.starts_with('/') || path.contains('\0') {
            return Err(FsError::Io);
        }
        cursor = end;
        let uid = word(record, 4)? as u32;
        let gid = word(record, 8)? as u32;
        let mode = u16::from_le_bytes([record[12], record[13]]);
        let len = word(record, 16)?;
        let start = word(record, 20)?;
        let entry = match record[14..16] {
            [1, 0] if len == 0 && start == 0 => RamEntry::dir(path, uid, gid, mode),
            [0, 0] if len == 0 && start == 0 => RamEntry::file(path, uid, gid, mode, b""),
            [0, 0] if len <= MAX_BYTES && start >= inventory => {
                let end = start + len.div_ceil(BLOCK) * DESCRIPTOR;
                if end > payload {
                    return Err(FsError::Io);
                }
                let resource = Resource {
                    archive,
                    descriptors: &archive[start..end],
                    len,
                };
                if !entries.iter().any(|entry| {
                    entry.resource.as_ref().is_some_and(|prior| {
                        prior.len == len && core::ptr::eq(prior.descriptors, resource.descriptors)
                    })
                }) {
                    resource.validate(payload, &mut scratch)?;
                }
                let mut entry = RamEntry::file(path, uid, gid, mode, b"");
                entry.resource = Some(resource);
                entry
            }
            _ => return Err(FsError::Io),
        };
        entries.push(entry);
    }
    if cursor != inventory {
        return Err(FsError::Io);
    }
    Ok(Box::leak(entries.into_boxed_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive_at(path: &[u8], corrupt: bool) -> &'static [u8] {
        let raw = [0x41; BLOCK];
        let tail = [0x52; 127];
        let compressed = lz4_flex::block::compress(&raw);
        let inventory = HEADER + ENTRY + path.len();
        let payload = inventory + 2 * DESCRIPTOR;
        let end = payload + compressed.len() + tail.len();
        let mut image = Vec::new();
        image.extend_from_slice(MAGIC);
        for word in [end, 1, payload, inventory, path.len(), 0, 0] {
            image.extend_from_slice(&(word as u32).to_le_bytes());
        }
        image.extend_from_slice(&0o644u16.to_le_bytes());
        image.extend_from_slice(&[0, 0]);
        for word in [raw.len() + tail.len(), inventory] {
            image.extend_from_slice(&(word as u32).to_le_bytes());
        }
        image.extend_from_slice(path);
        for word in [
            payload,
            compressed.len(),
            checksum(&raw) as usize,
            payload + compressed.len(),
            tail.len(),
            checksum(&tail) as usize,
        ] {
            image.extend_from_slice(&(word as u32).to_le_bytes());
        }
        image.extend_from_slice(&compressed);
        image.extend_from_slice(&tail);
        if corrupt {
            image[end - 1] ^= 1;
        }
        Box::leak(image.into_boxed_slice())
    }

    fn archive(corrupt: bool) -> &'static [u8] {
        archive_at(b"/fixture", corrupt)
    }

    #[test]
    fn resource_with_long_name_round_trips_through_the_mount() {
        let path = alloc::format!("/فارسی {}", "a".repeat(255 - "فارسی ".len()));
        let seed = entries(archive_at(path.as_bytes(), false)).unwrap();
        let mut vfs = crate::Vfs::<crate::NullDevice>::new();
        vfs.mount_ramfs("/", crate::RamFs::new(seed)).unwrap();
        let root = vfs.open("/").unwrap();
        let caller = crate::Credential { uid: 0, gid: 0 };
        let mut seen = 0;
        vfs.read_dir_raw_beneath(root, root, "/", caller, &mut |name, kind, size| {
            assert_eq!(name, &path.as_bytes()[1..]);
            assert_eq!((kind, size), (crate::FileType::File, BLOCK + 127));
            seen += 1;
            true
        })
        .unwrap();
        assert_eq!(seen, 1);
        let handle = vfs
            .open_file_beneath(root, root, &path, caller, true, false)
            .unwrap();
        let mut bytes = [0; 2];
        assert_eq!(vfs.read(handle, BLOCK - 1, &mut bytes), Ok(2));
        assert_eq!(bytes, [0x41, 0x52]);
        vfs.close(handle).unwrap();
        vfs.close(root).unwrap();
    }

    #[test]
    fn validated_archive_reads_full_and_partial_blocks() {
        let file = &entries(archive(false)).unwrap()[0];
        let mut output = [0; BLOCK + 128];
        assert_eq!(file.read(0, &mut output), Ok(BLOCK + 127));
        assert_eq!(&output[..BLOCK], &[0x41; BLOCK]);
        assert_eq!(&output[BLOCK..BLOCK + 127], &[0x52; 127]);
        assert_eq!(output[BLOCK + 127], 0);
        assert_eq!(file.read(BLOCK - 2, &mut output[..4]), Ok(4));
        assert_eq!(&output[..4], &[0x41, 0x41, 0x52, 0x52]);
        assert_eq!(file.read(BLOCK + 127, &mut output), Ok(0));
    }

    #[test]
    fn corrupt_archive_is_rejected_before_files_are_published() {
        assert!(matches!(entries(archive(true)), Err(FsError::Io)));
    }
}
