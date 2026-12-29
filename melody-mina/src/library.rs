//! Lightweight Melody Mina media discovery, independent of decoding/playback.

extern crate alloc;

use crate::metadata;
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaSource {
    BuiltIn,
    UserMusic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaFormat {
    Mp3,
    OggVorbis,
    WavPcm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaEntry {
    pub path: String,
    pub display_title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub format: MediaFormat,
    pub source: MediaSource,
}

pub const BUILTIN_SAMPLE_PATH: &str = "/usr/share/sunlightos/media/melody-mina-sample.wav";

pub fn builtin_entry() -> MediaEntry {
    MediaEntry {
        path: String::from(BUILTIN_SAMPLE_PATH),
        display_title: String::from("Sunlight Audio Sample"),
        artist: None,
        album: None,
        duration_ms: Some(6_000),
        format: MediaFormat::WavPcm,
        source: MediaSource::BuiltIn,
    }
}

fn title_from_path(path: &str) -> String {
    let filename = path.rsplit('/').next().unwrap_or(path);
    let stem = filename
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(filename);
    String::from(if stem.is_empty() { filename } else { stem })
}

fn labels_for(
    path: &str,
    format: MediaFormat,
    bytes: &[u8],
) -> (String, Option<String>, Option<String>) {
    let metadata::SongMetadata {
        title,
        artist,
        album,
        ..
    } = metadata::parse_labels(format, bytes);
    (
        title.unwrap_or_else(|| title_from_path(path)),
        artist,
        album,
    )
}

pub fn supported_extension(path: &str) -> Option<MediaFormat> {
    let ext = path.rsplit_once('.')?.1;
    if ext.eq_ignore_ascii_case("ogg") || ext.eq_ignore_ascii_case("oga") {
        Some(MediaFormat::OggVorbis)
    } else if ext.eq_ignore_ascii_case("wav") {
        Some(MediaFormat::WavPcm)
    } else if ext.eq_ignore_ascii_case("mp3") {
        Some(MediaFormat::Mp3)
    } else {
        None
    }
}

#[cfg(target_os = "none")]
pub fn read_song_metadata(
    path: &str,
    format: MediaFormat,
    include_cover: bool,
) -> metadata::SongMetadata {
    if format == MediaFormat::OggVorbis {
        return sunlight_media::decoder::with_ogg_comments(path, |bytes| {
            let mut tags = metadata::SongMetadata::default();
            metadata::parse_vorbis_comments(bytes, &mut tags, include_cover);
            tags
        })
        .unwrap_or_default();
    }
    let Some(bytes) = read_metadata_bytes(path, format) else {
        return metadata::SongMetadata::default();
    };
    if include_cover {
        metadata::parse(format, &bytes)
    } else {
        metadata::parse_labels(format, &bytes)
    }
}

#[cfg(target_os = "none")]
fn read_metadata_bytes(path: &str, format: MediaFormat) -> Option<Vec<u8>> {
    use sunlight_libc::{self, O_RDONLY};
    let fd = sunlight_libc::open_with_flags(path.as_bytes(), O_RDONLY).ok()?;
    let result = (|| {
        let size = usize::try_from(sunlight_libc::fstat(fd).ok()?.size).ok()?;
        match format {
            MediaFormat::WavPcm => read_wav_metadata(fd, size),
            MediaFormat::Mp3 => read_mp3_metadata(fd, size),
            MediaFormat::OggVorbis => None,
        }
    })();
    let _ = sunlight_libc::close(fd);
    result
}

#[cfg(target_os = "none")]
fn read_mp3_metadata(fd: sunlight_libc::Fd, size: usize) -> Option<Vec<u8>> {
    use sunlight_libc::{lseek, SEEK_END};
    let mut header = [0; 10];
    let mut bytes = Vec::new();
    if size >= header.len() && read_exact(fd, &mut header).is_some() && &header[..3] == b"ID3" {
        if let Some(length) = metadata::synchsafe(&header[6..10])
            .filter(|length| *length <= metadata::MAX_TAG_BYTES && *length <= size - header.len())
        {
            let end = header.len() + length;
            bytes.try_reserve_exact(end + 128).ok()?;
            bytes.extend_from_slice(&header);
            bytes.resize(end, 0);
            read_exact(fd, &mut bytes[header.len()..])?;
        }
    }
    if size >= 128 && lseek(fd, -128, SEEK_END).is_ok() {
        let mut tail = [0; 128];
        if read_exact(fd, &mut tail).is_some() && &tail[..3] == b"TAG" {
            bytes.try_reserve_exact(tail.len()).ok()?;
            bytes.extend_from_slice(&tail);
        }
    }
    Some(bytes)
}

#[cfg(target_os = "none")]
fn read_exact(fd: sunlight_libc::Fd, bytes: &mut [u8]) -> Option<()> {
    let mut offset = 0;
    while offset < bytes.len() {
        let read = sunlight_libc::read(fd, &mut bytes[offset..]).ok()?;
        if read == 0 {
            return None;
        }
        offset += read;
    }
    Some(())
}

#[cfg(target_os = "none")]
fn read_wav_metadata(fd: sunlight_libc::Fd, size: usize) -> Option<Vec<u8>> {
    use sunlight_libc::SEEK_SET;
    let mut header = [0u8; 12];
    read_exact(fd, &mut header)?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return None;
    }
    let mut result = Vec::new();
    result.try_reserve_exact(header.len()).ok()?;
    result.extend_from_slice(&header);
    let mut offset = 12usize;
    while offset + 8 <= size {
        sunlight_libc::lseek(fd, offset as i64, SEEK_SET).ok()?;
        let mut chunk = [0u8; 8];
        read_exact(fd, &mut chunk)?;
        let length = u32::from_le_bytes(chunk[4..8].try_into().ok()?) as usize;
        let end = (offset + 8).checked_add(length)?;
        if end > size {
            break;
        }
        if (&chunk[..4] == b"LIST" || &chunk[..4] == b"id3 " || &chunk[..4] == b"ID3 ")
            && length <= metadata::MAX_TAG_BYTES
            && result.len() + 8 + length <= metadata::MAX_TAG_BYTES
        {
            let start = result.len();
            result.try_reserve_exact(8 + length + (length & 1)).ok()?;
            result.extend_from_slice(&chunk);
            result.resize(start + 8 + length, 0);
            read_exact(fd, &mut result[start + 8..])?;
            if length & 1 != 0 {
                result.push(0);
            }
        }
        offset = end + (length & 1);
    }
    Some(result)
}

#[cfg(target_os = "none")]
pub fn scan_music_directory(root: &str) -> Vec<MediaEntry> {
    use sunlight_libc::{self, DirEntry, FT_DIR, MAX_PATH};
    let mut result = Vec::new();
    let mut pending = Vec::new();
    pending.push(String::from(root));
    while let Some(directory) = pending.pop() {
        let mut entries = [DirEntry::zeroed(); 64];
        let Ok(count) = sunlight_libc::read_dir(directory.as_bytes(), &mut entries) else {
            continue;
        };
        for entry in entries.iter().take(count) {
            let name = core::str::from_utf8(entry.name_bytes()).ok();
            let Some(name) = name.filter(|name| !name.is_empty() && *name != "." && *name != "..")
            else {
                continue;
            };
            let mut path = directory.clone();
            if !path.ends_with('/') {
                path.push('/');
            }
            path.push_str(name);
            if path.len() >= MAX_PATH {
                continue;
            }
            if entry.file_type == FT_DIR {
                if path.matches('/').count() < 32 {
                    pending.push(path);
                }
                continue;
            }
            let Some(format) = supported_extension(&path) else {
                continue;
            };
            let Ok(info) = sunlight_media::player::probe_file(&path) else {
                continue;
            };
            if result.iter().any(|entry: &MediaEntry| entry.path == path) {
                continue;
            }
            let metadata::SongMetadata {
                title,
                artist,
                album,
                ..
            } = read_song_metadata(&path, format, false);
            let display_title = title.unwrap_or_else(|| title_from_path(&path));
            result.push(MediaEntry {
                display_title,
                path,
                artist,
                album,
                duration_ms: info.duration.map(|duration| duration.as_millis()),
                format,
                source: MediaSource::UserMusic,
            });
            if result.len() >= 256 {
                break;
            }
        }
    }
    result.sort_by(|a, b| {
        a.display_title
            .cmp(&b.display_title)
            .then_with(|| a.path.cmp(&b.path))
    });
    result
}

#[cfg(test)]
pub fn scan_music_directory(root: &std::path::Path) -> Vec<MediaEntry> {
    use std::fs;
    use std::vec;
    let mut paths = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(path);
                continue;
            }
            let path_string = path.to_string_lossy().into_owned();
            let Some(format) = supported_extension(&path_string) else {
                continue;
            };
            let Ok(bytes) = fs::read(&path) else { continue };
            let Ok(info) = sunlight_media::decoder::probe(&bytes) else {
                continue;
            };
            let normalized = path_string;
            let (display_title, artist, album) = labels_for(&normalized, format, &bytes);
            paths.push(MediaEntry {
                display_title,
                path: normalized,
                artist,
                album,
                duration_ms: info.duration.map(|duration| duration.as_millis()),
                format,
                source: MediaSource::UserMusic,
            });
        }
    }
    paths.sort_by(|a, b| {
        a.display_title
            .to_ascii_lowercase()
            .cmp(&b.display_title.to_ascii_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    paths.dedup_by(|a, b| a.path == b.path);
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{format, fs, path::Path};

    #[test]
    fn missing_and_empty_directories_are_harmless() {
        let root =
            std::env::temp_dir().join(format!("melody-library-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert!(scan_music_directory(&root).is_empty());
        fs::create_dir_all(&root).unwrap();
        assert!(scan_music_directory(&root).is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn recursively_discovers_valid_media_and_sorts_deterministically() {
        let root =
            std::env::temp_dir().join(format!("melody-library-recursive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("Album")).unwrap();
        let ogg = include_bytes!("../../assets/sounds/melody-mina-test-48k-stereo.ogg");
        // An untagged PCM frame exercises filename fallback. The album
        // sample carries a title which must take precedence when present.
        let wav = b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x04\0\0\0\0\0\0\0";
        fs::write(root.join("zeta.ogg"), ogg).unwrap();
        fs::write(root.join("Album/alpha.WAV"), wav).unwrap();
        fs::write(root.join("notes.txt"), b"ignore").unwrap();
        fs::write(root.join("fake.ogg"), b"not ogg").unwrap();
        let entries = scan_music_directory(Path::new(&root));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].display_title, "alpha");
        assert_eq!(entries[1].display_title, "zeta");
        assert_eq!(entries[0].format, MediaFormat::WavPcm);
        let sample = include_bytes!("../../assets/sounds/melody-mina-sample-48k-stereo.wav");
        fs::write(root.join("Album/alpha.WAV"), sample).unwrap();
        assert_eq!(scan_music_directory(&root)[0].display_title, "Sunlight Audio Sample");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn living_sunlight_preview_is_player_compatible() {
        let wav = include_bytes!("../../assets/sounds/the-living-sunlight-48k.wav");
        assert!(wav.len() <= sunlight_media::decoder::MAX_COMPRESSED_BYTES);
        let info = sunlight_media::decoder::probe(wav).unwrap();
        assert_eq!(info.sample_rate_hz, 48_000);
        assert_eq!(info.channels, 2);
        assert_eq!(info.duration.unwrap().as_millis(), 18_000);
    }

    #[test]
    fn bundled_mp3_examples_appear_in_music_scan_and_show_their_covers() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/sounds");
        let entries = scan_music_directory(&dir);
        for title in ["The Dawn We Made", "Leave a Little Sunlight On"] {
            let path = dir.join(format!("{title}.mp3"));
            let entry = entries
                .iter()
                .find(|entry| Path::new(&entry.path) == path)
                .unwrap();
            assert_eq!(entry.display_title, title);
            assert_eq!(entry.format, MediaFormat::Mp3);
            assert!(entry.duration_ms.unwrap() > 200_000);
            let tags = metadata::parse(entry.format, &fs::read(path).unwrap());
            assert_eq!(tags.title.as_deref(), Some(title));
            let cover = fs::read(dir.join(format!("{title}.jpeg"))).unwrap();
            assert_eq!(tags.cover.as_deref(), Some(cover.as_slice()));
            let image = sunlight_ui::image::decode_image(&cover).unwrap();
            assert_eq!((image.width, image.height), (360, 360));
        }
    }
}
