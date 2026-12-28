use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::fmt::Write;

use ed25519_dalek::VerifyingKey;
use serde::Deserialize;
use sunlight_fetch::http::ParsedUrl;
use sunlight_ipc::{ipc_call_timeout, nameserver_lookup_timeout, IpcMsg, NtpSyncState, TimeMsg};
use sunlight_libc as libc;

use super::{Command, NativeFiles, RuntimeKind, Scope, MANIFEST_LIMIT};

mod archive;
mod index;
mod transport;

#[cfg(test)]
mod tests;

type Result<T> = core::result::Result<T, String>;
const MAX_INDEX_BYTES: usize = 8 * 1024 * 1024;
const MAX_ARTIFACT_BYTES: u64 = 128 * 1024 * 1024;
const MAX_CATALOG_BYTES: usize = 512 * 1024;
const SYNC_STATUS_TIMEOUT: u64 = 500;

pub(super) fn valid_package_id(id: &str) -> bool {
    valid_component(id, 80, b".-_")
}

fn valid_version(value: &str) -> bool {
    valid_component(value, 128, b".-_+~")
}

fn valid_component(value: &str, max: usize, punctuation: &[u8]) -> bool {
    !value.is_empty()
        && value.len() <= max
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || punctuation.contains(&b))
}

pub(super) fn valid_package_selector(value: &str) -> bool {
    let (id, version) = selector(value);
    valid_package_id(id) && version.is_none_or(valid_version)
}

fn selector(value: &str) -> (&str, Option<&str>) {
    match value.split_once('@') {
        Some((id, version)) => (id, Some(version)),
        None => (value, None),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    origin: String,
    public_key: String,
    #[serde(default = "stable")]
    channel: String,
}

fn stable() -> String {
    "stable".into()
}

struct Repository {
    root: String,
    uid: u64,
    origin: ParsedUrl,
    key: VerifyingKey,
    channel: String,
}

impl Repository {
    fn open() -> Result<Self> {
        let mut home = [0; libc::MAX_PATH];
        let len = libc::account::home_path(&mut home)
            .map_err(|_| "cannot resolve the authenticated home directory")?;
        let home = core::str::from_utf8(&home[..len]).map_err(|_| "home directory is not UTF-8")?;
        let root = path(home, ".sunpkg")?;
        let uid = libc::getuid();
        let stat = libc::with_native_path(root.as_bytes(), libc::stat_v1)
            .map_err(|_| "configure <home>/.sunpkg/repository.json first")?;
        if stat.file_type != libc::FT_DIR || u64::from(stat.uid) != uid || stat.mode & 0o077 != 0 {
            return Err(
                "repository directory must be private and owned by the authenticated user".into(),
            );
        }
        let config_path = path(&root, "repository.json")?;
        let raw = read_optional(&config_path, uid, 4096)?
            .ok_or("configure <home>/.sunpkg/repository.json first")?;
        let config: ConfigFile =
            serde_json::from_slice(&raw).map_err(|_| "invalid repository configuration JSON")?;
        let mut key = [0; 32];
        hex::decode_to_slice(&config.public_key, &mut key)
            .map_err(|_| "expected a separately provisioned 32-byte Ed25519 public key in hex")?;
        let key =
            VerifyingKey::from_bytes(&key).map_err(|_| "invalid configured Ed25519 public key")?;
        if key.is_weak() || !index::valid_channel(&config.channel) {
            return Err("invalid signing key or repository channel".into());
        }
        Ok(Self {
            root,
            uid,
            origin: transport::origin(&config.origin)?,
            key,
            channel: config.channel,
        })
    }

    fn accepted(&self) -> Result<Option<Vec<u8>>> {
        read_optional(&path(&self.root, "index.json")?, self.uid, MAX_INDEX_BYTES)
    }

    fn sync(&self, out: &mut impl Write) -> Result<()> {
        trusted_time()?;
        let raw = transport::json(&self.origin, "/api/v1/repository/index", MAX_INDEX_BYTES)?;
        let candidate = index::verify(&raw, &self.key)?;
        candidate.require_current(trusted_time()?)?;
        let mut stage = Stage::begin(&self.root)?;
        if let Some(previous) = self.accepted()? {
            let previous = index::verify(&previous, &self.key).map_err(|_| {
                "stored sequence cannot be verified with the configured repository key"
            })?;
            candidate.check_floor(&previous)?;
        }

        let (temporary, file) = stage.create("index", 0o600)?;
        libc::write_all(file.0, &raw).map_err(|_| "cannot write repository index")?;
        file.sync()?;
        file.close()?;
        let index = path(&self.root, "index.json")?;
        rename(&temporary, &index)?;
        libc::dir_sync(self.root.as_bytes())
            .map_err(|_| "cannot confirm durable repository sequence publication")?;
        writeln!(
            out,
            "Synchronized repository sequence {} ({} releases)",
            candidate.signed.sequence,
            candidate.signed.releases.len()
        )
        .map_err(|_| "could not write output".into())
    }

    fn search_pages(
        &self,
        query: &str,
        mut visit: impl FnMut(Package) -> Result<()>,
    ) -> Result<()> {
        if query.chars().count() > 120 || query.chars().any(char::is_control) {
            return Err("search requires 1–120 characters without control characters".into());
        }
        let query = encode_query(query);
        self.pages(&format!("/api/v1/search?q={query}&"), &mut visit)
    }

    fn pages<T: serde::de::DeserializeOwned>(
        &self,
        endpoint: &str,
        visit: &mut impl FnMut(T) -> Result<()>,
    ) -> Result<()> {
        let mut offset = 0;
        loop {
            let uri = format!(
                "{endpoint}architecture=x86_64&channel={}&limit=50&offset={offset}",
                self.channel
            );
            let bytes = transport::json(&self.origin, &uri, MAX_CATALOG_BYTES)?;
            let page: Page<T> =
                serde_json::from_slice(&bytes).map_err(|_| "invalid registry catalog page")?;
            if page.pagination.offset != offset
                || page.pagination.limit != 50
                || page.data.len() > 50
            {
                return Err("invalid registry catalog page bounds".into());
            }
            for entry in page.data {
                visit(entry)?;
            }
            match page.pagination.next_offset {
                None => return Ok(()),
                Some(next) if next == offset + 50 && next <= 1_000_000 => offset = next,
                _ => return Err("invalid registry pagination offset".into()),
            }
        }
    }

    fn info(&self, package: &str, out: &mut impl Write) -> Result<()> {
        let mut exact = None;
        let mut short = None;
        let mut ambiguous = false;
        self.search_pages(package, |entry| {
            if entry.id == package {
                exact = Some(entry.id);
            } else if valid_package_id(&entry.id) && entry.id.rsplit('.').next() == Some(package) {
                ambiguous |= short.is_some();
                short = Some(entry.id);
            }
            Ok(())
        })?;
        let id = exact
            .or_else(|| if ambiguous { None } else { short })
            .ok_or("package not found or ambiguous. Specify the full package ID")?;
        let base = format!("/api/v1/packages/{id}");
        let filters = format!("architecture=x86_64&channel={}", self.channel);
        let raw = transport::json(
            &self.origin,
            &format!("{base}?{filters}"),
            MAX_CATALOG_BYTES,
        )?;
        let summary: Data<Package> =
            serde_json::from_slice(&raw).map_err(|_| "invalid package metadata")?;
        let entry = summary.data;
        if entry.id != id {
            return Err("registry returned metadata for a different package".into());
        }
        writeln!(
            out,
            "{} — {:?}\n{:?}\nPublisher: {:?}",
            id, entry.display_name, entry.description, entry.publisher
        )
        .map_err(|_| "could not write output")?;
        self.pages(
            &format!("{base}/versions?"),
            &mut |release: CatalogRelease| {
                writeln!(
                    out,
                    "  {:?} {:?} {:?}",
                    release.version, release.architecture, release.channel
                )
                .map_err(|_| "could not write output".into())
            },
        )
    }

    fn outdated(&self, scope: Scope, out: &mut impl Write) -> Result<()> {
        use libc::sunapp_catalog as catalog;
        let raw = self
            .accepted()?
            .ok_or("no accepted repository index. Run sunpkg sync")?;
        let verified = index::verify(&raw, &self.key)?;
        verified.require_current(trusted_time()?)?;
        let selected = if scope == Scope::System {
            catalog::Scope::System
        } else {
            catalog::Scope::User
        };
        catalog::snapshot(self.uid, Some(selected), |entries| -> Result<()> {
            for app in entries {
                let Some(version) = app.version else { continue };
                if app.runtime != RuntimeKind::Helios
                    || !verified
                        .signed
                        .releases
                        .iter()
                        .any(|r| r.package_id == app.id)
                {
                    continue;
                }
                if entries.iter().filter(|e| e.id == app.id).count() != 1 {
                    return Err("ambiguous installed package".into());
                }
                if let Some(new) = index::newer(&verified.signed, app.id, version, &self.channel)? {
                    writeln!(
                        out,
                        "{} {} -> {} ({})",
                        app.id,
                        version,
                        new.version,
                        scope.label()
                    )
                    .map_err(|_| "output failed")?;
                }
            }
            Ok(())
        })
        .ok_or("catalog unavailable")?
    }

    fn install(
        &self,
        scope: Scope,
        requested: &str,
        updating: bool,
        out: &mut impl Write,
    ) -> Result<()> {
        trusted_time()?;
        // The per-account guard also excludes sync. No persistent scratch
        // directory is needed while transferring a release.
        let raw = self
            .accepted()?
            .ok_or("no accepted repository index. Run sunpkg sync")?;
        let verified = index::verify(&raw, &self.key)?;
        verified.require_current(trusted_time()?)?;
        let (name, version) = selector(requested);
        let target = if updating {
            Some(super::update::resolve(scope, name)?)
        } else {
            None
        };
        let release = if let Some(t) = &target {
            index::newer(&verified.signed, name, &t.version, &self.channel)?
                .ok_or("no newer compatible release")?
        } else {
            index::select(&verified.signed, name, version, &self.channel)?
        };
        // Private volatile scratch preserves archive modes even on a FAT Home.
        // Publication still stages and synchronizes on the destination volume.
        let mut stage = Stage::private(format!("/tmp/.sunpkg-download-{}", libc::getpid()))?;

        let (_, mut artifact) = stage.create("artifact.tar", 0o600)?;
        transport::artifact(&self.origin, release, |chunk| {
            libc::write_all(artifact.0, chunk).map_err(|_| "cannot write staged artifact".into())
        })?;
        let plan = archive::plan(&mut artifact, release.byte_size)?;
        let bundle = stage.extract(&mut artifact, &plan)?;
        artifact.close()?;

        let mut manifest = [0; MANIFEST_LIMIT + 1];
        let (metadata, architecture) =
            super::package(&NativeFiles, &bundle, &mut manifest, Some(self.uid))?;
        check_manifest(&metadata, architecture, release)?;
        let entry = format!("{}/{}", plan.root, metadata.entry.trim_start_matches('/'));
        if !plan.files.get(&entry).is_some_and(|entry| entry.executable) {
            return Err("SunApp entry is missing or not executable".into());
        }
        let executable = path(&stage.root, &entry)?;
        let stat = libc::with_native_path(executable.as_bytes(), libc::stat_v1)
            .map_err(|_| "cannot inspect the staged executable")?;
        if stat.mode & 0o111 == 0 {
            return Err(
                "the configured home filesystem cannot preserve SunApp executable permission"
                    .into(),
            );
        }
        verified.require_current(trusted_time()?)?;
        if let Some(t) = target {
            let hash = libc::sunapp_remove::update::digest(&bundle, self.uid as u32)
                .map_err(|_| "cannot hash staged SunApp")?;
            return super::update::apply(
                scope,
                name,
                &t,
                Some(&bundle),
                hash,
                release.version,
                out,
            );
        }
        super::install_native(scope, &bundle)?;
        writeln!(
            out,
            "Installed {} {} ({})",
            release.package_id,
            release.version,
            scope.label()
        )
        .map_err(|_| "could not write output".into())
    }
}

fn check_manifest(
    metadata: &libc::sun_exec::bundle_inspection::Metadata<'_>,
    architecture: &str,
    release: &index::Release<'_>,
) -> Result<()> {
    if metadata.id != release.package_id
        || metadata.version != Some(release.version)
        || metadata.runtime != RuntimeKind::Helios
        || architecture != release.architecture
    {
        return Err(
            "extracted SunApp identity or compatibility differs from the signed release".into(),
        );
    }
    Ok(())
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    limit: u64,
    offset: u64,
    next_offset: Option<u64>,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    display_name: String,
    description: String,
    publisher: String,
}

#[derive(Deserialize)]
struct CatalogRelease {
    version: String,
    architecture: String,
    channel: String,
}

fn encode_query(query: &str) -> String {
    let mut encoded = String::new();
    for byte in query.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn trusted_time() -> Result<u64> {
    let timed = nameserver_lookup_timeout("timed", SYNC_STATUS_TIMEOUT)
        .ok_or("trusted UTC time is unavailable")?;
    let query = |label| {
        ipc_call_timeout(timed, IpcMsg::with_label(label), SYNC_STATUS_TIMEOUT)
            .ok()
            .filter(|reply| reply.label == TimeMsg::REPLY)
            .ok_or("trusted UTC time is unavailable")
    };
    let status = query(TimeMsg::GET_SYNC_STATUS)?;
    let clock = query(TimeMsg::GET_STATE)?;
    checked_time(status.words, clock.words)
}

fn checked_time(status: [u64; 8], clock: [u64; 8]) -> Result<u64> {
    let now = clock[0];
    if clock[3] != 1
        || status[0] & 0xff != NtpSyncState::SYNCHRONIZED
        || status[3] == 0
        || !matches!(now.checked_sub(status[3]), Some(0..=86_400))
    {
        return Err(
            "trusted UTC time is unavailable. Synchronize the SunlightOS clock first".into(),
        );
    }
    Ok(now)
}

fn path(parent: &str, child: &str) -> Result<String> {
    let value = format!("{}/{child}", parent.trim_end_matches('/'));
    if value.len() >= libc::MAX_PATH || value.contains('\0') {
        return Err("staging path exceeds the native SunApp path limit".into());
    }
    Ok(value)
}

fn rename(source: &str, destination: &str) -> Result<()> {
    libc::with_native_path(source.as_bytes(), |source| {
        libc::with_native_path(destination.as_bytes(), |destination| {
            libc::rename_v1(source, destination)
        })
    })
    .map_err(|_| "cannot atomically publish the accepted repository index".into())
}

struct File(libc::Fd);

impl File {
    fn sync(&self) -> Result<()> {
        libc::file_sync(self.0).map_err(|_| "cannot synchronize staged data".into())
    }

    fn close(mut self) -> Result<()> {
        let fd = core::mem::replace(&mut self.0, libc::Fd(u32::MAX));
        libc::close(fd).map_err(|_| "cannot close staged file".into())
    }
}

impl Drop for File {
    fn drop(&mut self) {
        if self.0 .0 != u32::MAX {
            let _ = libc::close(self.0);
        }
    }
}

impl archive::Reader for File {
    fn read_exact(&mut self, mut data: &mut [u8]) -> Result<()> {
        while !data.is_empty() {
            let count = libc::read(self.0, data).map_err(|_| "cannot read staged file")?;
            if count == 0 {
                return Err("truncated staged file".into());
            }
            data = &mut data[count..];
        }
        Ok(())
    }

    fn seek(&mut self, offset: u64) -> Result<()> {
        libc::lseek(self.0, offset as i64, libc::SEEK_SET)
            .map_err(|_| "cannot seek in staged file")?;
        Ok(())
    }
}

fn read_optional(path: &str, uid: u64, bound: usize) -> Result<Option<Vec<u8>>> {
    use archive::Reader;

    let mut file = match libc::with_native_path(path.as_bytes(), |path| {
        libc::open_v1(path, libc::O_RDONLY | libc::O_NOFOLLOW, 0)
    }) {
        Ok(fd) => File(fd),
        Err(libc::Errno::NoEntry) => return Ok(None),
        Err(_) => return Err("cannot open repository configuration or sequence state".into()),
    };
    let stat = libc::fstat(file.0).map_err(|_| "cannot inspect repository state file")?;
    if stat.file_type != libc::FT_FILE
        || u64::from(stat.uid) != uid
        || stat.mode & 0o077 != 0
        || stat.size > bound as u64
    {
        return Err(
            "repository file must be a bounded, private file owned by the authenticated user"
                .into(),
        );
    }
    let mut bytes = vec![0; stat.size as usize];
    file.read_exact(&mut bytes)?;
    if libc::read(file.0, &mut [0]).map_err(|_| "cannot finish reading repository state")? != 0 {
        return Err("repository file changed during read".into());
    }
    Ok(Some(bytes))
}

// Exclusive directory creation serializes acceptance and installation. All
// materialized members are owned by this transaction and removed in reverse order.
struct Stage {
    root: String,
    entries: Vec<(String, bool)>,
}

impl Stage {
    fn begin(parent: &str) -> Result<Self> {
        Self::private(path(parent, ".transaction")?)
    }
    fn private(root: String) -> Result<Self> {
        libc::with_native_path(root.as_bytes(), |path| libc::mkdir_v1(path, 0o700))
            .map_err(|_| "cannot create exclusive repository staging directory")?;
        Ok(Self {
            root,
            entries: Vec::new(),
        })
    }

    fn create(&mut self, relative: &str, mode: u16) -> Result<(String, File)> {
        let target = path(&self.root, relative)?;
        let fd = libc::with_native_path(target.as_bytes(), |path| {
            libc::open_v1(
                path,
                libc::O_RDWR | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW,
                mode,
            )
        })
        .map_err(|_| "cannot create an exclusive staged file")?;
        self.entries.push((target.clone(), false));
        Ok((target, File(fd)))
    }

    fn extract(&mut self, artifact: &mut File, plan: &archive::Plan) -> Result<String> {
        use archive::Reader;

        for directory in &plan.directories {
            let target = path(&self.root, directory)?;
            libc::with_native_path(target.as_bytes(), |path| libc::mkdir_v1(path, 0o700))
                .map_err(|_| "cannot create a SunApp staging directory")?;
            self.entries.push((target, true));
        }
        let mut buffer = [0; 4096];
        for (name, member) in &plan.files {
            let mode = if member.executable { 0o700 } else { 0o600 };
            let (_, file) = self.create(name, mode)?;
            artifact.seek(member.offset)?;
            let mut size = member.size;
            while size > 0 {
                let count = size.min(buffer.len() as u64) as usize;
                artifact.read_exact(&mut buffer[..count])?;
                libc::write_all(file.0, &buffer[..count])
                    .map_err(|_| "cannot write extracted SunApp file")?;
                size -= count as u64;
            }
            file.close()?;
        }
        path(&self.root, &plan.root)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        for (path, directory) in self.entries.iter().rev() {
            let remove = if *directory {
                libc::rmdir_v1
            } else {
                libc::unlink_v1
            };
            let _ = libc::with_native_path(path.as_bytes(), remove);
        }
        let _ = libc::with_native_path(self.root.as_bytes(), libc::rmdir_v1);
    }
}

pub(super) fn execute(command: Command<'_>, out: &mut impl Write) -> Result<()> {
    if let Command::Rollback(scope, id) = command {
        return super::update::rollback(scope, id, out);
    }
    let repository = Repository::open()?;
    match command {
        Command::Sync => repository.sync(out),
        Command::Search(query) => repository.search_pages(query, |entry| {
            if !valid_package_id(&entry.id) {
                return Err("registry returned an invalid package ID".into());
            }
            writeln!(
                out,
                "{}\t{:?}\t{:?}",
                entry.id, entry.display_name, entry.description
            )
            .map_err(|_| "could not write output".into())
        }),
        Command::Info(package) => repository.info(package, out),
        Command::RemoteInstall(scope, package) => repository.install(scope, package, false, out),
        Command::Outdated(scope) => repository.outdated(scope, out),
        Command::Update(scope, id) => repository.install(scope, id, true, out),
        _ => Err("invalid repository command".into()),
    }
}
