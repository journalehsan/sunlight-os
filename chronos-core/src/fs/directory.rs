//! An adapter is authority for exactly one directory. Only the host constructs it.
//! Relative paths passed to it already use the host's exact component spelling.
use super::*;
use alloc::rc::Rc;

pub trait DirectoryBackend: core::fmt::Debug {
    fn owner(&self) -> u64;
    fn entries(&self, parent: &str) -> Result<Vec<DirectoryEntry>, DosError>;
    fn read(&self, file: &str, offset: usize, limit: usize) -> Result<Vec<u8>, DosError>;
    fn write(&self, file: &str, offset: usize, bytes: &[u8]) -> Result<usize, DosError>;
    fn create(&self, path: &str, directory: bool) -> Result<(), DosError>;
    fn remove(&self, file: &str) -> Result<(), DosError>;
    fn rename(&self, file: &str, target: &str) -> Result<(), DosError>;
}

#[derive(Clone, Debug)]
pub(super) struct Directory(pub Rc<dyn DirectoryBackend>);

fn valid(name: &str) -> bool {
    name.bytes()
        .all(|b| is_valid_component_byte(b) && !is_separator(b))
        && is_short_search_name(&name.to_ascii_uppercase())
}

impl Directory {
    // A collision poisons that name, even for an exact-case open or create.
    fn index(&self, parent: &str) -> Result<BTreeMap<String, Option<DirectoryEntry>>, DosError> {
        let mut map = BTreeMap::new();
        for entry in self.0.entries(parent)? {
            if valid(&entry.name) {
                map.entry(entry.name.to_ascii_uppercase())
                    .and_modify(|e| *e = None)
                    .or_insert(Some(entry));
            }
        }
        Ok(map)
    }

    pub(super) fn resolve(
        &self,
        relative: &str,
        vacant: bool,
    ) -> Result<(String, DirectoryEntry), DosError> {
        if relative.len() > MAX_DOS_PATH {
            return Err(DosError::PathNotFound);
        }
        let mut path = String::new();
        let mut item = DirectoryEntry {
            name: String::new(),
            attributes: ATTR_DIRECTORY,
            size: 0,
            modified: 0,
        };
        if relative.is_empty() {
            return if vacant {
                Err(DosError::AccessDenied)
            } else {
                Ok((path, item))
            };
        }
        let mut parts = relative.split('/').peekable();
        while let Some(part) = parts.next() {
            if !valid(part) || item.attributes & ATTR_DIRECTORY == 0 {
                return Err(DosError::AccessDenied);
            }
            let key = part.to_ascii_uppercase();
            let found = self.index(&path)?.remove(&key);
            if !path.is_empty() {
                path.push('/');
            }
            if vacant && parts.peek().is_none() {
                if found.is_some() {
                    return Err(DosError::AccessDenied);
                }
                path.push_str(&key);
                return Ok((path, item));
            }
            item = found
                .ok_or(DosError::FileNotFound)?
                .ok_or(DosError::AccessDenied)?;
            path.push_str(&item.name);
        }
        Ok((path, item))
    }

    pub(super) fn file(
        &self,
        relative: &str,
        writable: bool,
    ) -> Result<(String, DirectoryEntry), DosError> {
        let (path, entry) = self.resolve(relative, false)?;
        if entry.attributes & ATTR_DIRECTORY != 0
            || writable && entry.attributes & ATTR_READ_ONLY != 0
        {
            return Err(DosError::AccessDenied);
        }
        Ok((path, entry))
    }

    pub(super) fn list(
        &self,
        relative: &str,
        pattern: &[u8],
        mask: u16,
        readonly: bool,
    ) -> Result<Vec<DirectoryEntry>, DosError> {
        let (parent, entry) = self.resolve(relative, false)?;
        if entry.attributes & ATTR_DIRECTORY == 0 {
            return Err(DosError::PathNotFound);
        }
        Ok(self
            .index(&parent)?
            .into_iter()
            .filter_map(|(name, item)| {
                let mut item = item?;
                if !attributes_visible(item.attributes, mask)
                    || !wildcard_matches(pattern, name.as_bytes())
                {
                    return None;
                }
                item.name = name;
                if readonly {
                    item.attributes |= ATTR_READ_ONLY;
                }
                Some(item)
            })
            .take(MAX_SEARCH_RESULTS)
            .collect())
    }
}

impl DriveTable {
    pub fn mappings(&self) -> impl Iterator<Item = (DosDrive, DriveAccess, Option<u64>)> + '_ {
        self.drives
            .iter()
            .map(|(&letter, m)| (letter, m.access, m.directory.as_ref().map(|d| d.0.owner())))
    }

    /// Expose the original program tree without C's changes or tombstones.
    pub fn mount_resources(&mut self) -> Result<(), DosError> {
        if self.drives.contains_key(&DosDrive::R) {
            return Err(DosError::AccessDenied);
        }
        let mut resources = MountedDrive::new(DriveAccess::ReadOnly);
        resources.base = self.drives[&DosDrive::C].base.clone();
        self.drives.insert(DosDrive::R, resources);
        Ok(())
    }

    pub(crate) fn mount(
        &mut self,
        letter: DosDrive,
        access: DriveAccess,
        backend: Rc<dyn DirectoryBackend>,
    ) -> Result<(), DosError> {
        if !matches!(letter, DosDrive::D | DosDrive::S | DosDrive::H)
            || letter == self.current_drive
            || self.drives.get(&letter).is_some_and(|m| {
                m.directory.is_some()
                    || !m.base.is_empty()
                    || !m.overlay.is_empty()
                    || !m.current_directory.is_empty()
            })
        {
            return Err(DosError::AccessDenied);
        }
        backend.entries("")?;
        let mut m = MountedDrive::new(access);
        m.directory = Some(Directory(backend));
        self.drives.insert(letter, m);
        Ok(())
    }

    pub(crate) fn unmount(&mut self, letter: DosDrive) -> Result<(), DosError> {
        if self.current_drive == letter
            || !matches!(letter, DosDrive::D | DosDrive::S | DosDrive::H)
        {
            return Err(DosError::AccessDenied);
        }
        let m = self.drives.get(&letter).ok_or(DosError::InvalidDrive)?;
        if m.directory.is_none() && (!m.base.is_empty() || !m.overlay.is_empty()) {
            return Err(DosError::AccessDenied);
        }
        self.drives.remove(&letter);
        Ok(())
    }
}

impl DirectoryEntry {
    pub fn dos_timestamp(seconds: u64) -> u32 {
        if !(315532800..4354819200).contains(&seconds) {
            return 0;
        }
        let (y, m, d) = crate::runtime::civil_from_days((seconds / 86400) as i64);
        ((y as u32 - 1980) << 25)
            | (u32::from(m) << 21)
            | (u32::from(d) << 16)
            | (((seconds / 3600 % 24) as u32) << 11)
            | (((seconds / 60 % 60) as u32) << 5)
            | ((seconds % 60) as u32 / 2)
    }
}
