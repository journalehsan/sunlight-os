use super::*;
use libc::sunapp_remove::{self, update as transaction, Target};
use sunlight_ipc::sunapp_install as wire;

// Publish a unique contender before scanning. A competing live process
// causes a refusal, never a wait while holding an installer IPC call.
pub(super) struct Guard(String);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = libc::with_native_path(self.0.as_bytes(), libc::rmdir_v1);
    }
}

pub(super) fn lock() -> Result<Guard, &'static str> {
    let mut buf = [0; MAX_PATH];
    let (root, uid) = user_root(&NativeFiles, &mut buf)?;
    let (home, _) = root.rsplit_once('/').ok_or("invalid Applications root")?;
    let pid = libc::getpid();
    let gen = sunlight_ipc::current_process_generation();
    if gen == 0 || !sunlight_ipc::process_is_alive_generation(pid, gen) {
        return Err("cannot verify installer process");
    }
    let mine = format!(".sunpkg-op-{pid}-{gen}");
    let path = format!("{home}/{mine}");
    libc::with_native_path(path.as_bytes(), |p| libc::mkdir_v1(p, 0o700))
        .map_err(|_| "cannot reserve user installer")?;
    let guard = Guard(path);
    for e in libc::file_ops::read_directory(home, 4096)? {
        let Ok(name) = core::str::from_utf8(e.name_bytes()) else {
            continue;
        };
        if name == mine {
            continue;
        }
        let Some((pid, gen)) = name
            .strip_prefix(".sunpkg-op-")
            .and_then(|v| v.split_once('-'))
        else {
            continue;
        };
        if let (Ok(p), Ok(g)) = (pid.parse(), gen.parse()) {
            if sunlight_ipc::process_is_alive_generation(p, g) {
                return Err("another user package operation is active");
            }
            let _ = libc::with_native_path(format!("{home}/{name}").as_bytes(), libc::rmdir_v1);
        }
    }
    if libc::stat(root.as_bytes()).is_ok() {
        transaction::recover(root, uid as u32).map_err(|_| "unresolved application switch")?;
    }
    Ok(guard)
}

pub(super) fn resolve(scope: Scope, id: &str) -> Result<Target, &'static str> {
    sunapp_remove::resolve(libc::getuid() as u32, scope == Scope::System, id)
}

pub(super) fn rollback(scope: Scope, id: &str, out: &mut impl Write) -> Result<(), String> {
    let target = resolve(scope, id)?;
    let (digest, version) =
        transaction::previous(&target, id).map_err(|_| "no verified previous version")?;
    apply(scope, id, &target, None, digest, &version, out)
}

pub(super) fn apply(
    scope: Scope,
    id: &str,
    target: &Target,
    source: Option<&str>,
    digest: [u8; 32],
    version: &str,
    out: &mut impl Write,
) -> Result<(), String> {
    let label = if source.is_some() {
        wire::UPDATE
    } else {
        wire::ROLLBACK
    };
    writeln!(
        out,
        "{id} ({}) {} -> {version}",
        scope.label(),
        target.version
    )
    .map_err(|_| "output failed")?;
    let start = sunlight_ipc::monotonic_millis();
    let authorize = || removal::request(scope, id, target, label, &digest);
    let result = if scope == Scope::User {
        transaction::replace(target, id, digest, source, |_| Ok(()), authorize)
    } else if let Some(src) = source {
        let parent = format!("/tmp/.sunpkg-update-{}", libc::getpid());
        libc::with_native_path(parent.as_bytes(), |p| libc::mkdir_v1(p, 0o755))
            .map_err(|_| "system staging unavailable")?;
        let copy = libc::file_ops::copy_tree_no_replace(src, &format!("{parent}/payload"));
        let result = copy.map(|_| authorize());
        let _ = libc::file_ops::remove_tree(&parent);
        result?
    } else {
        authorize()
    };
    result.map_err(|code| match code {
        200 => "installer unavailable",
        201 => "authorization cancelled",
        wire::BUSY => "close the running application before switching versions",
        wire::CHANGED => "changed or incompatible bundle, or insufficient storage",
        wire::CLEANUP_PENDING | wire::SYNC_PENDING => {
            "switch pending recovery, verify the scoped catalog"
        }
        1 => "denied by UAC or system policy",
        _ => "switch outcome unknown, check the scoped catalog",
    })?;
    let live = resolve(scope, id)?;
    if live.path != target.path || live.digest != digest || live.version != version {
        return Err("published application failed catalog reconciliation".into());
    }
    writeln!(
        out,
        "Published {id} {version} in {} ms",
        sunlight_ipc::monotonic_millis().saturating_sub(start)
    )
    .map_err(|_| "output failed".into())
}
