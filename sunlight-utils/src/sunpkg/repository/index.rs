use alloc::{format, vec::Vec};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{valid_package_id, valid_version, Result, MAX_ARTIFACT_BYTES};

const SCHEMA: &str = "org.sunlight.repository-index.v1";
const REPOSITORY: &str = "org.sunlight.official";
const MAX_SEQUENCE: u64 = 9_007_199_254_740_991;
const MAX_RELEASES: usize = 10_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    #[serde(borrow)]
    data: SignedData<'a>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedData<'a> {
    algorithm: &'a str,
    signature: &'a str,
    #[serde(borrow)]
    signed: Signed<'a>,
}

// The v1 schema has fixed ASCII keys and only strings and safe JSON integers.
// Declare keys in RFC 8785 order; serde_json writes compact strings and integers.
// Borrowed strings and strict decoding bound allocations and reject duplicate keys.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Signed<'a> {
    expires_at: u64,
    issued_at: u64,
    key_id: &'a str,
    #[serde(borrow)]
    pub releases: Vec<Release<'a>>,
    repository_id: &'a str,
    schema: &'a str,
    pub sequence: u64,
    transport: &'a str,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Release<'a> {
    pub abi: &'a str,
    pub architecture: &'a str,
    pub artifact_url: &'a str,
    pub bundle_format: u16,
    pub byte_size: u64,
    pub channel: &'a str,
    pub package_id: &'a str,
    pub runtime: &'a str,
    pub sha256: &'a str,
    pub version: &'a str,
}

impl Release<'_> {
    fn valid(&self) -> bool {
        valid_package_id(self.package_id)
            && valid_version(self.version)
            && self.byte_size > 0
            && self.byte_size <= MAX_SEQUENCE
            && valid_artifact_path(self.artifact_url, self.sha256)
            && valid_channel(self.channel)
    }

    pub(super) fn compatible(&self, channel: &str) -> bool {
        self.channel == channel
            && self.architecture == "x86_64"
            && self.abi == "HLNX01"
            && self.runtime == "helios"
            && self.bundle_format == 1
            && self.byte_size <= MAX_ARTIFACT_BYTES
    }
}

pub(super) fn valid_channel(channel: &str) -> bool {
    matches!(channel, "stable" | "testing" | "experimental")
}

fn lowercase_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

fn valid_artifact_path(path: &str, digest: &str) -> bool {
    let Some((id, url_digest)) = path
        .strip_prefix("/api/v1/artifacts/")
        .and_then(|path| path.split_once('/'))
    else {
        return false;
    };
    lowercase_hex(digest, 64)
        && url_digest == digest
        && id.len() == 36
        && id.split('-').map(str::len).eq([8, 4, 4, 4, 12])
        && id.split('-').all(|field| lowercase_hex(field, field.len()))
}

pub(super) struct Verified<'a> {
    pub signed: Signed<'a>,
    digest: [u8; 32],
}

impl Verified<'_> {
    pub fn require_current(&self, now: u64) -> Result<()> {
        if now == 0 || self.signed.issued_at > now.saturating_add(120) {
            return Err("repository index issue time does not match the trusted clock".into());
        }
        if self.signed.expires_at <= now {
            return Err("repository index has expired".into());
        }
        Ok(())
    }

    pub fn check_floor(&self, previous: &Self) -> Result<()> {
        if self.signed.sequence < previous.signed.sequence {
            return Err("repository sequence rollback".into());
        }
        if self.signed.sequence == previous.signed.sequence && self.digest != previous.digest {
            return Err("conflicting repository content for an accepted sequence".into());
        }
        Ok(())
    }
}

pub(super) fn verify<'a>(bytes: &'a [u8], key: &VerifyingKey) -> Result<Verified<'a>> {
    let data = serde_json::from_slice::<Envelope<'a>>(bytes)
        .map_err(|_| "invalid signed repository JSON")?
        .data;
    let signed = data.signed;
    if data.algorithm != "Ed25519" {
        return Err("unsupported repository signature algorithm".into());
    }
    if signed.schema != SCHEMA || signed.repository_id != REPOSITORY || signed.transport != "ustar"
    {
        return Err("unexpected repository schema, identity, or transport".into());
    }
    let mut key_id = [0; 32];
    if !lowercase_hex(signed.key_id, 64)
        || hex::decode_to_slice(signed.key_id, &mut key_id).is_err()
        || key_id != <[u8; 32]>::from(Sha256::digest(key.as_bytes()))
    {
        return Err("repository signing key does not match the configured pin".into());
    }
    if !(1..=MAX_SEQUENCE).contains(&signed.sequence)
        || signed.issued_at == 0
        || !matches!(
            signed.expires_at.checked_sub(signed.issued_at),
            Some(1..=86_400)
        )
        || signed.expires_at > MAX_SEQUENCE
        || signed.releases.len() > MAX_RELEASES
        || !signed.releases.iter().all(Release::valid)
    {
        return Err("invalid signed repository metadata".into());
    }

    let mut signature = [0; 64];
    hex::decode_to_slice(data.signature, &mut signature)
        .map_err(|_| "invalid index signature encoding")?;
    let canonical =
        serde_json::to_vec(&signed).map_err(|_| "cannot canonicalize the signed index")?;
    key.verify_strict(&canonical, &Signature::from_bytes(&signature))
        .map_err(|_| "repository index signature verification failed")?;
    Ok(Verified {
        signed,
        digest: Sha256::digest(&canonical).into(),
    })
}

pub(super) fn select<'a, 'b>(
    signed: &'b Signed<'a>,
    package: &str,
    version: Option<&str>,
    channel: &str,
) -> Result<&'b Release<'a>> {
    let compatible = || {
        signed
            .releases
            .iter()
            .filter(|release| release.compatible(channel))
    };
    let package_id = if compatible().any(|release| release.package_id == package) {
        package
    } else {
        let mut ids = compatible()
            .map(|release| release.package_id)
            .filter(|id| id.rsplit('.').next() == Some(package));
        let id = ids.next().ok_or("no compatible published package")?;
        if ids.any(|other| other != id) {
            return Err("ambiguous package name. Specify the full package ID".into());
        }
        id
    };
    let mut releases = compatible().filter(|release| {
        release.package_id == package_id && version.is_none_or(|version| release.version == version)
    });
    let first = releases.next().ok_or("no compatible published release")?;
    let Some(second) = releases.next() else {
        return Ok(first);
    };
    if version.is_some() {
        return Err("signed index contains conflicting release entries".into());
    }
    let mut selected = first;
    let mut ambiguous = false;
    for candidate in core::iter::once(second).chain(releases) {
        match sunlight_libc::sunapp_remove::version::compare(candidate.version, selected.version)
            .ok_or_else(|| format!("package {package_id} uses opaque versions. Specify @version"))?
        {
            core::cmp::Ordering::Greater => {
                selected = candidate;
                ambiguous = false;
            }
            core::cmp::Ordering::Equal => ambiguous = true,
            core::cmp::Ordering::Less => {}
        }
    }
    if ambiguous {
        return Err("ambiguous latest release. Specify @version".into());
    }
    Ok(selected)
}

// A legacy install has no channel receipt. Require a unique signed
// baseline in the configured channel before offering a replacement.
pub(super) fn newer<'a, 'b>(
    signed: &'b Signed<'a>,
    id: &str,
    installed: &str,
    channel: &str,
) -> Result<Option<&'b Release<'a>>> {
    let mut baseline = signed
        .releases
        .iter()
        .filter(|r| r.package_id == id && r.version == installed && r.compatible(r.channel));
    let current = baseline
        .next()
        .ok_or("installed release is absent from the compatible signed index")?;
    if current.channel != channel || baseline.next().is_some() {
        return Err("ambiguous or different installed channel".into());
    }
    let candidate = select(signed, id, None, channel)?;
    if candidate.package_id != id {
        return Err("package identity mismatch".into());
    }
    match sunlight_libc::sunapp_remove::version::compare(candidate.version, installed) {
        Some(core::cmp::Ordering::Greater) => Ok(Some(candidate)),
        Some(_) => Ok(None),
        None => Err("unordered installed or repository version".into()),
    }
}
