//! SunlightOS Open Resolver (v1).
//!
//! Resolves a file path to a default application using extension-based MIME
//! typing and a static association table, then launches via [`sun_exec`].
//!
//! Future direction:
//! - Extension detection will become content-based MIME sniffing.
//! - Associations will come from app manifests / desktop metadata.
//! - Per-user and per-type overrides will be supported.
//! - An "Open With" menu can layer on top of this resolver.
//! - Additional apps can register handlers later.

use sunlight_ipc::launch_trace::{LaunchSource, LaunchTrace};

use crate::{self as libc, MAX_PATH};

use super::sun_exec::{self, LaunchError, LaunchRequest, LaunchResult};

const MAX_EXT: usize = 16;
const MAX_DESKTOP_FILE: usize = crate::desktop_entry::MAX_DESKTOP_BYTES;
const MAX_EXEC_LINE: usize = crate::desktop_entry::MAX_EXEC_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    MissingPath,
    PathTooLong,
    NoAssociation,
    InvalidDesktopEntry,
    LaunchFailed(LaunchError),
}

/// Map a file path to a MIME type using its extension (lowercased).
pub fn mime_from_path(path: &[u8]) -> &'static [u8] {
    let mut ext = [0u8; MAX_EXT];
    let Some(ext_len) = extension_bytes(path, &mut ext) else {
        return b"application/octet-stream";
    };
    mime_from_extension(&ext[..ext_len])
}

/// Container identification only. The media reader must still check RIFF
/// lengths, stream headers and codec support before playback.
pub fn has_avi_signature(prefix: &[u8]) -> bool {
    prefix.starts_with(b"RIFF") && prefix.get(8..12) == Some(b"AVI ")
}

/// Look up the default application path for a MIME type.
pub fn app_for_mime(mime: &[u8]) -> Option<&'static [u8]> {
    match mime {
        b"text/plain" | b"text/markdown" | b"text/toml" | b"text/rust" | b"application/json" => {
            Some(crate::desktop_apps::TextEditor.path.as_bytes())
        }
        b"image/x-sunlight-simg" | b"image/x-tga" | b"image/png" | b"image/jpeg" => {
            Some(b"/bin/light-lens")
        }
        b"video/x-msvideo" | b"video/avi" => Some(crate::desktop_apps::Scene.path.as_bytes()),
        b"application/pkix-cert" => Some(crate::desktop_apps::CertificateManager.path.as_bytes()),
        b"application/pdf"
        | b"application/postscript"
        | b"application/oxps"
        | b"application/vnd.comicbook+zip"
        | b"application/epub+zip" => Some(crate::desktop_apps::DocumentViewer.path.as_bytes()),
        _ => None,
    }
}

/// Resolve and launch the default application for `path`.
pub fn open_path(
    trace: LaunchTrace,
    source: LaunchSource,
    path: &[u8],
) -> Result<LaunchResult, OpenError> {
    if path.is_empty() {
        return Err(OpenError::MissingPath);
    }
    if path.len() >= MAX_PATH || path.contains(&0) {
        return Err(OpenError::PathTooLong);
    }

    let target = match libc::stat(path) {
        Ok(target) => target,
        Err(_) if sun_exec::registered_application_available(path) => {
            return sun_exec::launch(LaunchRequest {
                trace,
                source,
                command: path,
                args: &[],
                require_display: true,
            })
            .map_err(OpenError::LaunchFailed);
        }
        Err(_) => return Err(OpenError::MissingPath),
    };
    if target.file_type == libc::FT_DIR {
        if path.ends_with(b".sunapp") {
            return sun_exec::launch(LaunchRequest {
                trace,
                source,
                command: path,
                args: &[],
                require_display: true,
            })
            .map_err(OpenError::LaunchFailed);
        }
        return sun_exec::launch(LaunchRequest {
            trace,
            source,
            command: b"files",
            args: &[path],
            require_display: true,
        })
        .map_err(OpenError::LaunchFailed);
    }

    let mut ext = [0u8; MAX_EXT];
    if let Some(ext_len) = extension_bytes(path, &mut ext) {
        if &ext[..ext_len] == b"desktop" {
            return launch_desktop_entry(trace, source, path);
        }
    }

    if target.file_type == libc::FT_FILE && target.mode & 0o111 != 0 {
        return sun_exec::launch(LaunchRequest {
            trace,
            source,
            command: path,
            args: &[],
            require_display: true,
        })
        .map_err(OpenError::LaunchFailed);
    }
    let mime = mime_from_path(path);
    let app = app_for_mime(mime).ok_or(OpenError::NoAssociation)?;

    sun_exec::launch(sun_exec::LaunchRequest {
        trace,
        source,
        command: app,
        args: &[path],
        require_display: true,
    })
    .map_err(OpenError::LaunchFailed)
}

/// Launch the application described by a freedesktop `.desktop` entry (v1: `Exec=` only).
pub fn launch_desktop_entry(
    trace: LaunchTrace,
    source: LaunchSource,
    path: &[u8],
) -> Result<LaunchResult, OpenError> {
    let mut buf = [0u8; MAX_DESKTOP_FILE];
    let len = read_file_bytes(path, &mut buf)?;
    let exec_value = find_exec_value(&buf[..len]).ok_or(OpenError::InvalidDesktopEntry)?;

    let mut normalized = [0u8; MAX_EXEC_LINE];
    let norm_len =
        normalize_exec_line(exec_value, &mut normalized).ok_or(OpenError::InvalidDesktopEntry)?;

    let mut words = [&[][..]; libc::MAX_ARGS - 1];
    let word_count = sun_exec::split_words(&normalized[..norm_len], &mut words)
        .map_err(OpenError::LaunchFailed)?;
    if word_count == 0 {
        return Err(OpenError::InvalidDesktopEntry);
    }

    sun_exec::launch_from_words(trace, source, &words[..word_count], true)
        .map_err(OpenError::LaunchFailed)
}

fn read_file_bytes(path: &[u8], buf: &mut [u8]) -> Result<usize, OpenError> {
    let fd = libc::open(path).map_err(|_| OpenError::InvalidDesktopEntry)?;
    let mut total = 0usize;
    while total < buf.len() {
        let n = libc::read(fd, &mut buf[total..]).map_err(|_| OpenError::InvalidDesktopEntry)?;
        if n == 0 {
            break;
        }
        total += n;
    }
    let _ = libc::close(fd);
    if total == 0 {
        return Err(OpenError::InvalidDesktopEntry);
    }
    Ok(total)
}

fn find_exec_value(data: &[u8]) -> Option<&[u8]> {
    crate::desktop_entry::parse(data)
        .ok()
        .map(|entry| entry.exec)
}

fn normalize_exec_line(value: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut out_len = 0usize;
    let mut idx = 0usize;
    while idx < value.len() {
        if value[idx] == b'%' {
            if idx + 1 >= value.len() || value[idx + 1] != b'%' {
                return None;
            }
            if out_len >= out.len() {
                return None;
            }
            out[out_len] = b'%';
            out_len += 1;
            idx += 2;
            continue;
        }
        if value[idx].is_ascii_whitespace() {
            if out_len > 0 && out_len < out.len() && out[out_len - 1] != b' ' {
                out[out_len] = b' ';
                out_len += 1;
            }
            while idx < value.len() && value[idx].is_ascii_whitespace() {
                idx += 1;
            }
            continue;
        }
        if out_len < out.len() {
            out[out_len] = value[idx];
            out_len += 1;
        }
        idx += 1;
    }
    while out_len > 0 && out[out_len - 1] == b' ' {
        out_len -= 1;
    }
    if out_len == 0 {
        None
    } else {
        Some(out_len)
    }
}

fn mime_from_extension(ext: &[u8]) -> &'static [u8] {
    match ext {
        b"txt" | b"log" | b"conf" => b"text/plain",
        b"md" => b"text/markdown",
        b"toml" => b"text/toml",
        b"rs" => b"text/rust",
        b"json" => b"application/json",
        b"cer" | b"crt" | b"der" | b"pem" => b"application/pkix-cert",
        b"pdf" => b"application/pdf",
        b"ps" | b"eps" => b"application/postscript",
        b"xps" => b"application/oxps",
        b"cbz" => b"application/vnd.comicbook+zip",
        b"epub" => b"application/epub+zip",
        b"simg" => b"image/x-sunlight-simg",
        b"tga" => b"image/x-tga",
        b"png" => b"image/png",
        b"jpg" | b"jpeg" => b"image/jpeg",
        b"ogg" | b"oga" => b"audio/ogg",
        b"wav" => b"audio/wav",
        b"avi" => b"video/x-msvideo",
        b"mp3" => b"audio/mpeg",
        _ => b"application/octet-stream",
    }
}

/// Extract the final path component's extension into `out` (lowercased, no dot).
fn extension_bytes(path: &[u8], out: &mut [u8; MAX_EXT]) -> Option<usize> {
    let base_start = path
        .iter()
        .rposition(|&b| b == b'/')
        .map(|idx| idx + 1)
        .unwrap_or(0);
    let base = &path[base_start..];
    if base.is_empty() {
        return None;
    }

    let dot = base.iter().rposition(|&b| b == b'.')?;
    if dot == 0 || dot + 1 >= base.len() {
        return None;
    }

    let ext = &base[dot + 1..];
    if ext.is_empty() || ext.len() > out.len() {
        return None;
    }

    for (i, &b) in ext.iter().enumerate() {
        out[i] = b.to_ascii_lowercase();
    }
    Some(ext.len())
}

#[cfg(test)]
mod tests {
    use super::mime_from_path;

    #[test]
    fn scene_picker_and_dispatch_accept_avi() {
        for path in [
            b"/home/user/Videos/sunlight-scene-sample.avi".as_slice(),
            b"First Light.AVI",
            b"a.AvI",
        ] {
            let mime = mime_from_path(path);
            assert!(
                mime == b"video/avi" || mime == b"video/x-msvideo",
                "{mime:?}"
            );
            assert_eq!(
                super::app_for_mime(mime),
                Some(b"/bin/sunlight-scene".as_slice())
            );
        }
        assert_eq!(mime_from_path(b"a.avi/b"), b"application/octet-stream");
    }

    #[test]
    fn avi_signature_distinguishes_riff_forms() {
        let header = b"RIFF\x04\0\0\0AVI ";
        for n in 0..12 {
            assert!(!super::has_avi_signature(&header[..n]));
        }
        assert!(super::has_avi_signature(header));
        assert!(!super::has_avi_signature(b"RIFF....WAVE"));
        assert!(!super::has_avi_signature(b"....RIFFAVI "));
    }

    #[test]
    fn pdf_files_resolve_to_document_viewer() {
        for path in [b"/root/Documents/Test PDF.pdf".as_slice(), b"manual.PDF"] {
            let mime = mime_from_path(path);
            assert_eq!(mime, b"application/pdf");
            assert_eq!(
                super::app_for_mime(mime),
                Some(b"/bin/sunlight-docview".as_slice())
            );
        }
    }

    #[test]
    fn png_and_jpeg_open_in_light_lens() {
        for path in [b"/Pictures/a.PNG".as_slice(), b"a.jpg", b"a.JPEG"] {
            let mime = mime_from_path(path);
            assert!(mime == b"image/png" || mime == b"image/jpeg");
            assert_eq!(
                super::app_for_mime(mime),
                Some(b"/bin/light-lens".as_slice())
            );
        }
    }

    #[test]
    fn audio_extensions_have_selectable_audio_mimes() {
        assert_eq!(mime_from_path(b"/root/Music/song.ogg"), b"audio/ogg");
        assert_eq!(mime_from_path(b"/root/Music/song.oga"), b"audio/ogg");
        assert_eq!(mime_from_path(b"/root/Music/song.WAV"), b"audio/wav");
        assert_eq!(mime_from_path(b"/root/Music/song.MP3"), b"audio/mpeg");
    }

    #[test]
    fn certificate_files_open_in_the_gui_manager() {
        for path in [
            b"root.cer".as_slice(),
            b"chain.CRT",
            b"leaf.der",
            b"bundle.pem",
        ] {
            let mime = mime_from_path(path);
            assert_eq!(mime, b"application/pkix-cert");
            assert_eq!(
                super::app_for_mime(mime),
                Some(b"/bin/certificate-manager".as_slice())
            );
        }
    }
}
