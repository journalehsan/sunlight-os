//! Terminal hosting is a presentation choice. Re-admit the installed entry
//! at consumption. No executable, environment or shell text travels over SGP.
use super::*;
use sunlight_ipc::{ipc_call, IpcMsg, SgpMsg};

pub const CHRONOS: &[u8] = b"/Applications/ChronosDosShell.sunapp";

pub struct Request<'a> {
    pub metadata: bundle_inspection::Metadata<'a>,
    pub program_directory: bool,
    pub args: [&'a str; 8],
}

pub fn inspect<'a>(bundle: &[u8], buf: &'a mut [u8; 8192]) -> Result<Request<'a>, LaunchError> {
    validate_command(bundle)?;
    if !bundle
        .strip_prefix(b"/Applications/")
        .is_some_and(|s| is_strict_identifier(s) && s.ends_with(b".sunapp") && !s.starts_with(b"."))
    {
        return Err(LaunchError::InvalidBundle);
    }
    let (manifest, n) = read_bundle_manifest(bundle)?;
    buf[..n].copy_from_slice(&manifest[..n]);
    let data = &buf[..n];
    let metadata = bundle_inspection::metadata(data).map_err(|_| LaunchError::InvalidBundle)?;
    if metadata.kind != "terminal" || metadata.runtime != RuntimeKind::Helios {
        return Err(LaunchError::InvalidBundle);
    }
    validate_helios_entry(bundle, data)?;
    let args = bundle_inspection::console_args(data).map_err(|_| LaunchError::InvalidBundle)?;
    let program_directory =
        match bundle_inspection::string_field(data, b"entry", b"working_directory") {
            Ok(None) => false,
            Ok(Some("Program")) => true,
            _ => return Err(LaunchError::InvalidBundle),
        };
    Ok(Request {
        metadata,
        args,
        program_directory,
    })
}

fn key(bundle: &[u8]) -> Option<[u64; 3]> {
    let name = bundle
        .strip_prefix(b"/Applications/")?
        .strip_suffix(b".sunapp")?;
    if !is_strict_identifier(name) || name.len() > 24 || name.starts_with(b".") {
        return None;
    }
    let mut result = [0; 3];
    for (i, &byte) in name.iter().enumerate() {
        result[i / 8] |= u64::from(byte) << (8 * (i % 8))
    }
    Some(result)
}

pub fn decode(words: [u64; 3], out: &mut [u8; 48]) -> Option<&[u8]> {
    let mut name = [0; 24];
    for (chunk, word) in name.chunks_exact_mut(8).zip(words) {
        chunk.copy_from_slice(&word.to_le_bytes())
    }
    let len = name.iter().position(|&b| b == 0).unwrap_or(24);
    out[..14].copy_from_slice(b"/Applications/");
    out[14..14 + len].copy_from_slice(&name[..len]);
    out[14 + len..21 + len].copy_from_slice(b".sunapp");
    let path = &out[..21 + len];
    (key(path) == Some(words)).then_some(path)
}

/// Only the active desktop shell can enqueue a request. Call before tracking
/// a new PID so an existing Terminal never becomes owned by the guest app.
pub fn activate(bundle: &[u8]) -> bool {
    let Some(words) = key(bundle) else {
        return false;
    };
    if bundle != CHRONOS && inspect(bundle, &mut [0; 8192]).is_err() {
        return false;
    }
    let Some(display) = sunlight_ipc::nameserver_lookup("display_server") else {
        return false;
    };
    let reply = ipc_call(
        display,
        IpcMsg::with_label(SgpMsg::ACTIVATE_CONSOLE)
            .word(0, words[0])
            .word(1, words[1])
            .word(2, words[2]),
    );
    reply.label == SgpMsg::REPLY && reply.words[0] != 0
}

#[test]
fn activation_carries_only_a_canonical_bundle() {
    let path = b"/Applications/Btop.sunapp";
    let words = key(path).unwrap();
    assert_eq!(decode(words, &mut [0; 48]), Some(path.as_slice()));
    assert!(decode([0, 0, 1], &mut [0; 48]).is_none());
    assert!(key(b"/Applications/../x.sunapp").is_none());
    assert!(key(b"/tmp/Btop.sunapp").is_none());
}
