//! Trusted local Linux application input. Keep this out of browser bindings.
use std::{fs::File, os::unix::fs::FileExt, path::Path};
use sunlight_media::{
    decoder::WavSource,
    source::{MediaSource, SourceError},
    MediaError, MediaErrorKind,
};
pub struct LocalFile {
    file: File,
    size: usize,
    position: u64,
}
impl LocalFile {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, SourceError> {
        let file = File::open(path).map_err(|_| SourceError::InvalidRead)?;
        let info = file.metadata().map_err(|_| SourceError::InvalidRead)?;
        if !info.is_file() {
            return Err(SourceError::NotRegularFile);
        }
        Ok(Self {
            file,
            size: info
                .len()
                .try_into()
                .map_err(|_| SourceError::InvalidOffset)?,
            position: 0,
        })
    }
}
impl MediaSource for LocalFile {
    fn length(&self) -> Option<u64> {
        Some(self.size as u64)
    }
    fn position(&self) -> u64 {
        self.position
    }
    fn is_seekable(&self) -> bool {
        true
    }
    fn seek_absolute(&mut self, p: u64) -> Result<(), SourceError> {
        if p > self.size as u64 {
            return Err(SourceError::InvalidOffset);
        }
        self.position = p;
        Ok(())
    }
    fn read(&mut self, out: &mut [u8]) -> Result<usize, SourceError> {
        let n = out.len().min(self.size - self.position as usize);
        let got = self
            .file
            .read_at(&mut out[..n], self.position)
            .map_err(|_| SourceError::InvalidRead)?;
        self.position += got as u64;
        Ok(got)
    }
}
impl WavSource for LocalFile {
    fn len(&self) -> usize {
        self.size
    }
    fn read_at(&mut self, p: usize, out: &mut [u8]) -> Result<(), MediaError> {
        let error = MediaError::new(MediaErrorKind::FileRead, 0);
        if out.len() > self.size.saturating_sub(p) {
            return Err(error);
        }
        self.file.read_exact_at(out, p as u64).map_err(|_| error)
    }
}
