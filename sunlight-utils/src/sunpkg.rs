//! SunApp inspection, installation, and scoped inventory through ordinary VFS access.

extern crate alloc;

use alloc::{format, string::String};
use core::fmt::{self, Write};
use sunlight_elf::{classify_personality, Personality, EM_X86_64, HELIOS_LINUX_MARKER};
use sunlight_ipc::sunapp_install::{self, State as InstallState};
use sunlight_ipc::{ipc_call_timeout, nameserver_lookup_timeout, shm_create, shm_free, IpcMsg};
use sunlight_libc::{
    self as libc,
    sun_exec::{
        bundle_inspection::{self, Metadata, MANIFEST_LIMIT},
        RuntimeKind,
    },
    Errno, FT_DIR, FT_FILE, MAX_PATH,
};
use sunlight_tui::output::writer;

mod removal;
mod repository;
mod update;

const SYSTEM_APPS: &str = "/Applications";
const INSTALL_UNAVAILABLE: i32 = 3;
const HELP: &str = "Usage: sunpkg --help | --version
       sunpkg inspect <bundle.sunapp>
       sunpkg install <bundle.sunapp> [--user | --system]
       sunpkg remove <application-id> (--user | --system)
       sunpkg list [--user | --system]
       sunpkg outdated (--user | --system)
       sunpkg update <application-id> (--user | --system)
       sunpkg rollback <application-id> (--user | --system)
       sunpkg sync
       sunpkg search <query>
       sunpkg info <package>
       sunpkg install <package>[@<version>] [--user | --system]

Bundles are directories containing Manifest.toml.
List scans both application directories by default.
Install defaults to --user. User installation stages and publishes atomically;
system installation requires the UAC-bound installer service.
Repository configuration is read from <home>/.sunpkg/repository.json.
";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Scope {
    User,
    System,
}

impl Scope {
    fn label(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::System => "system",
        }
    }

    fn flag(flag: &str) -> Option<Self> {
        match flag {
            "--user" => Some(Self::User),
            "--system" => Some(Self::System),
            _ => None,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Command<'a> {
    Help,
    Version,
    Inspect(&'a str),
    Install(Scope, &'a str),
    Remove(Scope, &'a str),
    List(Option<Scope>),
    Outdated(Scope),
    Update(Scope, &'a str),
    Rollback(Scope, &'a str),
    Sync,
    Search(&'a str),
    Info(&'a str),
    RemoteInstall(Scope, &'a str),
}

fn parse<'a>(args: &[&'a str]) -> Result<Command<'a>, &'static str> {
    let command = match *args {
        ["--help"] => Command::Help,
        ["--version"] => Command::Version,
        ["inspect", path] if bundle_argument(path) => Command::Inspect(path.trim_end_matches('/')),
        ["install", path] if bundle_argument(path) => Command::Install(Scope::User, path),
        ["install", path, flag] if bundle_argument(path) => Command::Install(
            Scope::flag(flag).ok_or("expected --user or --system")?,
            path,
        ),
        ["outdated", flag] => {
            Command::Outdated(Scope::flag(flag).ok_or("expected --user or --system")?)
        }
        ["update", id, flag] if sunapp_install::valid_id(id) => {
            Command::Update(Scope::flag(flag).ok_or("expected --user or --system")?, id)
        }
        ["rollback", id, flag] if sunapp_install::valid_id(id) => {
            Command::Rollback(Scope::flag(flag).ok_or("expected --user or --system")?, id)
        }
        ["sync"] => Command::Sync,
        ["search", query] if !query.trim().is_empty() => Command::Search(query),
        ["info", package] if repository::valid_package_id(package) => Command::Info(package),
        ["install", package] if repository::valid_package_selector(package) => {
            Command::RemoteInstall(Scope::User, package)
        }
        ["install", package, flag] if repository::valid_package_selector(package) => {
            Command::RemoteInstall(
                Scope::flag(flag).ok_or("expected --user or --system")?,
                package,
            )
        }
        ["remove", id, flag] if sunapp_install::valid_id(id) => {
            Command::Remove(Scope::flag(flag).ok_or("expected --user or --system")?, id)
        }
        ["list"] => Command::List(None),
        ["list", flag] => Command::List(Some(
            Scope::flag(flag).ok_or("expected --user or --system")?,
        )),
        _ => return Err("invalid command, package name, or arguments"),
    };
    Ok(command)
}

fn bundle_argument(path: &str) -> bool {
    !path.starts_with('-')
        && !path.contains('\0')
        && path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .is_some_and(bundle_name)
}

fn bundle_name(name: &str) -> bool {
    name.strip_suffix(".sunapp")
        .is_some_and(|stem| !stem.is_empty())
}

trait Files {
    fn home(&self, out: &mut [u8; MAX_PATH]) -> Result<(usize, u64), Errno>;
    fn stat(&self, path: &str) -> Result<(u8, u32), Errno>;
    fn read_prefix(&self, path: &str, out: &mut [u8]) -> Result<usize, Errno>;
    fn directory_page(&self, path: &str, offset: usize, out: &mut [u8]) -> Result<usize, Errno>;
    fn install(&self, scope: Scope, source: &str) -> Result<(), &'static str> {
        let _ = source;
        Err(match scope {
            Scope::User => "user installation is unavailable in this build. A native SunApp installer contract is required",
            Scope::System => "system installation is unavailable in this build. A native SunApp installer contract is required",
        })
    }
}

struct NativeFiles;

impl Files for NativeFiles {
    fn home(&self, out: &mut [u8; MAX_PATH]) -> Result<(usize, u64), Errno> {
        Ok((libc::account::home_path(out)?, libc::getuid()))
    }

    fn stat(&self, path: &str) -> Result<(u8, u32), Errno> {
        let stat = libc::with_native_path(path.as_bytes(), libc::stat_v1)?;
        Ok((stat.file_type, stat.uid))
    }

    fn read_prefix(&self, path: &str, out: &mut [u8]) -> Result<usize, Errno> {
        let fd = libc::with_native_path(path.as_bytes(), |path| {
            libc::open_v1(path, libc::O_RDONLY | libc::O_NOFOLLOW, 0)
        })?;
        let result = (|| {
            if libc::fstat(fd)?.file_type != FT_FILE {
                return Err(Errno::Inval);
            }
            let mut used = 0;
            while used < out.len() {
                let count = libc::read(fd, &mut out[used..])?;
                if count == 0 {
                    break;
                }
                used += count;
            }
            Ok(used)
        })();
        let close = libc::close(fd);
        result.and_then(|used| close.map(|()| used))
    }

    fn directory_page(&self, path: &str, offset: usize, out: &mut [u8]) -> Result<usize, Errno> {
        libc::with_native_path(path.as_bytes(), |path| libc::read_dir_v1(path, offset, out))
    }

    fn install(&self, scope: Scope, source: &str) -> Result<(), &'static str> {
        install_native(scope, source)
    }
}

pub fn run(args: &[&str]) -> i32 {
    let mut out = writer::<1024>(libc::STDOUT.0);
    let mut diagnostic = writer::<256>(libc::STDERR.0);
    let status = execute(args, &NativeFiles, &mut out, &mut diagnostic);
    let output = out.flush();
    let errors = diagnostic.flush();
    status
        .and_then(|code| output.and(errors).map(|()| code))
        .unwrap_or(1)
}

fn execute(
    args: &[&str],
    fs: &impl Files,
    out: &mut impl Write,
    diagnostic: &mut impl Write,
) -> Result<i32, fmt::Error> {
    let command = parse(args);
    let _guard = match command {
        Ok(
            Command::Install(Scope::User, _)
            | Command::Remove(Scope::User, _)
            | Command::RemoteInstall(_, _)
            | Command::Update(_, _)
            | Command::Rollback(Scope::User, _)
            | Command::Sync
            | Command::List(Some(Scope::User))
            | Command::Outdated(Scope::User),
        ) if cfg!(target_os = "none") => match update::lock() {
            Ok(guard) => Some(guard),
            Err(e) => {
                writeln!(diagnostic, "sunpkg: {e}")?;
                return Ok(1);
            }
        },
        _ => None,
    };
    match command {
        Err(reason) => {
            writeln!(diagnostic, "sunpkg: {reason}. See sunpkg --help.")?;
            return Ok(2);
        }
        Ok(Command::Remove(scope, id)) => match removal::run(scope, id) {
            Ok(()) => writeln!(out, "Removed {id} ({})", scope.label())?,
            Err(reason) => {
                writeln!(diagnostic, "sunpkg: {reason}")?;
                return Ok(if reason.contains("cancelled") {
                    130
                } else if reason.contains("unavailable") {
                    3
                } else {
                    1
                });
            }
        },
        Ok(Command::Help) => out.write_str(HELP)?,
        Ok(Command::Version) => writeln!(out, "sunpkg {}", env!("CARGO_PKG_VERSION"))?,
        Ok(Command::Install(scope, path)) => match fs.install(scope, path) {
            Ok(()) => writeln!(out, "Installed {path:?} ({})", scope.label())?,
            Err(reason) => {
                writeln!(diagnostic, "sunpkg: {path:?}: {reason}.")?;
                return Ok(if reason.contains("unavailable") {
                    INSTALL_UNAVAILABLE
                } else {
                    1
                });
            }
        },
        Ok(Command::Inspect(path)) => match package(fs, path, &mut [0; MANIFEST_LIMIT + 1], None) {
            Ok((meta, arch)) => {
                let name = meta.name;
                let id = meta.id;
                let version = meta.version.unwrap_or("undeclared");
                let kind = meta.kind;
                let runtime = runtime_label(meta.runtime);
                let entry = meta.entry;
                writeln!(
                    out,
                    "Name: {name:?}\nID: {id}\nVersion: {version:?}\nArchitecture: {arch}\nRuntime: {runtime}\nKind: {kind:?}\nEntry: {entry:?}\nScope: source\nBundle: {path:?}",
                )?;
            }
            Err(reason) => {
                writeln!(diagnostic, "sunpkg: {path:?}: {reason}")?;
                return Ok(1);
            }
        },
        Ok(Command::List(requested)) => {
            writeln!(
                out,
                "SCOPE\tID\tVERSION\tARCHITECTURE\tRUNTIME\tKIND\tNAME\tBUNDLE"
            )?;
            let mut failed = false;
            for scope in [Scope::System, Scope::User] {
                if requested.is_none_or(|requested| requested == scope) {
                    match list(fs, scope, out, diagnostic)? {
                        Ok(scope_failed) => failed |= scope_failed,
                        Err(reason) => {
                            writeln!(
                                diagnostic,
                                "sunpkg: {} applications: {reason}",
                                scope.label()
                            )?;
                            failed = true;
                        }
                    }
                }
            }
            return Ok(i32::from(failed));
        }
        Ok(command) => {
            if let Err(error) = repository::execute(command, out) {
                writeln!(diagnostic, "sunpkg: {error}")?;
                return Ok(if error.contains("cancelled") { 130 } else { 1 });
            }
        }
    }
    Ok(0)
}

fn absolute_source<'a>(source: &str, out: &'a mut [u8; MAX_PATH]) -> Result<&'a str, &'static str> {
    let mut path = [0; MAX_PATH];
    let len = if source.starts_with('/') {
        if source.len() >= path.len() {
            return Err("bundle path is too long");
        }
        path[..source.len()].copy_from_slice(source.as_bytes());
        source.len()
    } else {
        let cwd_len = libc::getcwd(&mut path).map_err(|_| "cannot resolve current directory")?;
        if cwd_len + 1 + source.len() >= path.len() {
            return Err("bundle path is too long");
        }
        path[cwd_len] = b'/';
        path[cwd_len + 1..cwd_len + 1 + source.len()].copy_from_slice(source.as_bytes());
        cwd_len + 1 + source.len()
    };
    let canonical_len =
        libc::resolve_path(&path[..len], out).map_err(|_| "cannot resolve bundle path")?;
    core::str::from_utf8(&out[..canonical_len]).map_err(|_| "bundle path is not UTF-8")
}

fn format_path(parent: &str, child: &str) -> Result<String, &'static str> {
    if child.is_empty() || child.contains('/') || child.contains('\0') {
        return Err("invalid installation path component");
    }
    let len = parent.len() + 1 + child.len();
    if len >= MAX_PATH {
        return Err("installation path is too long");
    }
    let mut path = String::new();
    path.push_str(parent.trim_end_matches('/'));
    path.push('/');
    path.push_str(child);
    Ok(path)
}

fn install_native(scope: Scope, source: &str) -> Result<(), &'static str> {
    let mut source_buf = [0; MAX_PATH];
    let source = absolute_source(source, &mut source_buf)?;
    let mut manifest = [0; MANIFEST_LIMIT + 1];
    let _ = package(&NativeFiles, source, &mut manifest, None)?;
    let bundle = source.rsplit('/').next().ok_or("invalid bundle path")?;
    if !bundle_name(bundle) {
        return Err("bundle directory must end in .sunapp");
    }
    if scope == Scope::System {
        return system_install_native(source);
    }

    let mut root_buf = [0; MAX_PATH];
    let (root, uid) = user_root(&NativeFiles, &mut root_buf)
        .map_err(|_| "cannot resolve the authenticated application directory")?;
    let root = String::from(root);
    if libc::stat(root.as_bytes()).is_err() {
        libc::mkdir_recursive(root.as_bytes())
            .map_err(|_| "cannot create user Applications directory")?;
    }
    let root_stat =
        libc::stat(root.as_bytes()).map_err(|_| "cannot verify user Applications directory")?;
    if root_stat.file_type != FT_DIR || u64::from(root_stat.uid) != uid {
        return Err("user Applications directory has the wrong owner or type");
    }
    let final_path = format_path(&root, bundle)?;
    // Reject a backend without directory sync before staging or recovery.
    libc::dir_sync(root.as_bytes())
        .map_err(|_| "cannot synchronize user Applications directory")?;
    libc::sunapp_remove::recover(&final_path, uid as u32)
        .map_err(|_| "unresolved removal transaction")?;
    if libc::stat(final_path.as_bytes()).is_ok() {
        return Err("an application with this bundle name is already installed");
    }
    let staged_name = format!(".sunpkg-staging-{bundle}");
    let staged = format_path(&root, &staged_name)?;
    if libc::stat(staged.as_bytes()).is_ok() {
        return Err("an abandoned staging transaction already exists for this bundle");
    }
    if let Err(error) = sunlight_libc::file_ops::copy_tree_no_replace(source, &staged) {
        let _ = sunlight_libc::file_ops::remove_tree(&staged);
        return Err(error);
    }
    if libc::rename_no_replace(staged.as_bytes(), final_path.as_bytes()).is_err() {
        let _ = sunlight_libc::file_ops::remove_tree(&staged);
        return Err("atomic publication failed; staged files were not published");
    }
    libc::dir_sync(root.as_bytes()).map_err(|_| {
        "application published but durability unconfirmed, check sunpkg list --user"
    })?;
    Ok(())
}

fn system_install_native(source: &str) -> Result<(), &'static str> {
    let Some(installer) = nameserver_lookup_timeout(sunapp_install::INSTALLER_SERVICE, 1000) else {
        return Err(
            "system installation is unavailable: the UAC-bound installer service is not present",
        );
    };
    let (mut password, length) = removal::password()?;
    let bundle = source.rsplit('/').next().ok_or("invalid bundle path")?;
    let stage_parent = format!("/tmp/.sunpkg-system-{}", sunlight_ipc::monotonic_millis());
    let staged = format!("{stage_parent}/{bundle}");
    libc::mkdir_recursive(stage_parent.as_bytes())
        .map_err(|_| "cannot create system-install staging directory")?;
    if let Err(error) = sunlight_libc::file_ops::copy_tree_no_replace(source, &staged) {
        let _ = sunlight_libc::file_ops::remove_tree(&stage_parent);
        return Err(error);
    }
    let source_bytes = staged.as_bytes();
    let size = source_bytes.len() + length;
    let (ptr, token) = match shm_create(size, 0) {
        Ok(value) => value,
        Err(_) => {
            let _ = sunlight_libc::file_ops::remove_tree(&stage_parent);
            return Err("cannot allocate installer request");
        }
    };
    unsafe {
        core::ptr::copy_nonoverlapping(source_bytes.as_ptr(), ptr, source_bytes.len());
        core::ptr::copy_nonoverlapping(password.as_ptr(), ptr.add(source_bytes.len()), length);
    }
    password.fill(0);
    let reply = ipc_call_timeout(
        installer,
        IpcMsg::with_label(sunapp_install::REQUEST)
            .word(0, source_bytes.len() as u64)
            .word(1, length as u64)
            .word(2, sunlight_ipc::current_process_generation())
            .word(
                3,
                sunlight_ipc::accounts::active_session()
                    .map(|value| value.0)
                    .unwrap_or(0),
            )
            .with_cap(0, token),
        45_000,
    );
    let _ = shm_free(token);
    let _ = sunlight_libc::file_ops::remove_tree(&stage_parent);
    match reply {
        Ok(reply)
            if reply.label == sunapp_install::REPLY
                && reply.words[0] == InstallState::Completed as u64 =>
        {
            Ok(())
        }
        Ok(reply)
            if reply.label == sunapp_install::REPLY
                && reply.words[1] == sunlight_ipc::SmMsg::ERR_DENIED =>
        {
            Err("system installation was denied by UAC")
        }
        Ok(_) => Err("system installation failed; no changes were made"),
        Err(_) => Err("system installation service did not respond"),
    }
}

fn child<'a>(
    out: &'a mut [u8; MAX_PATH],
    parent: &str,
    name: &str,
) -> Result<&'a str, &'static str> {
    let parent = parent.trim_end_matches('/');
    let len = parent.len() + 1 + name.len();
    if len >= out.len() {
        return Err("bundle path is too long");
    }
    out[..parent.len()].copy_from_slice(parent.as_bytes());
    out[parent.len()] = b'/';
    out[parent.len() + 1..len].copy_from_slice(name.as_bytes());
    core::str::from_utf8(&out[..len]).map_err(|_| "invalid path")
}

fn read_error(error: Errno) -> &'static str {
    match error {
        Errno::NoEntry => "file or directory is missing",
        Errno::Access => "access denied",
        Errno::NotDir => "expected a directory",
        Errno::Inval | Errno::IsDir => "expected a regular file",
        Errno::TooBig => "path or file exceeds the supported size",
        _ => "VFS read failed",
    }
}

fn package<'a>(
    fs: &impl Files,
    path: &str,
    manifest: &'a mut [u8; MANIFEST_LIMIT + 1],
    owner: Option<u64>,
) -> Result<(Metadata<'a>, &'static str), &'static str> {
    let (kind, uid) = fs.stat(path).map_err(read_error)?;
    if kind != FT_DIR {
        return Err("expected a .sunapp directory");
    }
    if owner.is_some_and(|owner| owner != u64::from(uid)) {
        return Err("bundle directory is owned by a different account");
    }
    let mut path_buf = [0; MAX_PATH];
    let manifest_path = child(&mut path_buf, path, "Manifest.toml")?;
    let len = fs.read_prefix(manifest_path, manifest).map_err(|error| {
        if error == Errno::NoEntry {
            "Manifest.toml is missing"
        } else {
            read_error(error)
        }
    })?;
    let meta = bundle_inspection::metadata(&manifest[..len])?;

    let architecture = if let Some(len) = meta.payload_path(path.as_bytes(), &mut path_buf)? {
        let payload = core::str::from_utf8(&path_buf[..len]).map_err(|_| "invalid payload path")?;
        let mut header = [0; 64];
        let read = fs.read_prefix(payload, &mut header).map_err(|error| {
            if error == Errno::NoEntry {
                "declared executable is missing"
            } else {
                read_error(error)
            }
        })?;
        if meta.runtime == RuntimeKind::Windows {
            if read < 64 || !header.starts_with(b"MZ") {
                return Err("missing Windows DOS header");
            }
            let loader = child(&mut path_buf, path, meta.loader.ok_or("missing runtime.loader")?)?;
            let read = fs.read_prefix(loader, &mut header).map_err(read_error)?;
            elf_architecture(&header[..read], RuntimeKind::Native)?;
            "x86_64 (Windows loader)"
        } else if meta.runtime == RuntimeKind::Chronos {
            if read == 0 {
                return Err("declared DOS executable is empty");
            }
            "x86 (DOS guest)"
        } else {
            if meta.runtime == RuntimeKind::Helios
                && meta.gnu_pie
            {
                if !sunlight_elf::gnu::pie_header(&header[..read]) {
                    return Err("expected x86_64 GNU PIE header");
                }
                "x86_64 (GNU PIE header)"
            } else {
                elf_architecture(&header[..read], meta.runtime)?
            }
        }
    } else {
        "x86_64 (native base image reference)"
    };
    Ok((meta, architecture))
}

fn elf_architecture(header: &[u8], runtime: RuntimeKind) -> Result<&'static str, &'static str> {
    if header.len() < 64 || !header.starts_with(b"\x7fELF\x02\x01\x01") {
        return Err("declared executable must be little-endian ELF64");
    }
    if u16::from_le_bytes([header[18], header[19]]) != EM_X86_64 {
        return Err("declared executable must target x86_64");
    }
    match runtime {
        RuntimeKind::Helios if header[9..15] == HELIOS_LINUX_MARKER => Ok("x86_64"),
        RuntimeKind::Native if classify_personality(header) == Personality::Native => Ok("x86_64"),
        _ => Err("executable ABI does not match the declared SunApp runtime"),
    }
}

fn show(
    out: &mut impl Write,
    meta: &Metadata<'_>,
    arch: &str,
    scope: &str,
    path: &str,
) -> fmt::Result {
    let version = meta.version.unwrap_or("undeclared");
    let runtime = runtime_label(meta.runtime);
    writeln!(
        out,
        "{scope}\t{}\t{version:?}\t{arch}\t{runtime}\t{:?}\t{:?}\t{path:?}",
        meta.id, meta.kind, meta.name,
    )
}

fn runtime_label(runtime: RuntimeKind) -> &'static str {
    match runtime {
        RuntimeKind::Helios => "helios",
        RuntimeKind::Windows => "windows",
        RuntimeKind::Chronos => "chronos",
        RuntimeKind::Native => "native",
    }
}

fn user_root<'a>(
    fs: &impl Files,
    out: &'a mut [u8; MAX_PATH],
) -> Result<(&'a str, u64), &'static str> {
    let mut path = [0; MAX_PATH];
    let (len, uid) = fs
        .home(&mut path)
        .map_err(|_| "cannot resolve the authenticated home directory")?;
    let home = core::str::from_utf8(&path[..len]).map_err(|_| "invalid home directory")?;
    let valid = home.strip_prefix('/').is_some_and(|relative| {
        !relative.contains(['\\', '\0'])
            && relative
                .split('/')
                .all(|part| !matches!(part, "" | "." | ".."))
    });
    if !valid {
        return Err("invalid home directory in the account record");
    }
    let (kind, owner) = fs.stat(home).map_err(read_error)?;
    if kind != FT_DIR || u64::from(owner) != uid {
        return Err("home directory is not owned by the authenticated account");
    }
    Ok((child(out, home, "Applications")?, uid))
}

fn list(
    fs: &impl Files,
    scope: Scope,
    out: &mut impl Write,
    diagnostic: &mut impl Write,
) -> Result<Result<bool, &'static str>, fmt::Error> {
    let mut root_buf = [0; MAX_PATH];
    let (root, owner) = match scope {
        Scope::System => (SYSTEM_APPS, 0),
        Scope::User => match user_root(fs, &mut root_buf) {
            Ok(root) => root,
            Err(reason) => return Ok(Err(reason)),
        },
    };
    match fs.stat(root) {
        Ok((FT_DIR, uid)) if u64::from(uid) == owner => {}
        Err(Errno::NoEntry) if scope == Scope::User => return Ok(Ok(false)),
        Ok(_) => return Ok(Err("application directory has the wrong type or owner")),
        Err(error) => return Ok(Err(read_error(error))),
    }

    let mut manifest = [0; MANIFEST_LIMIT + 1];
    let mut page = [0; libc::DIRECTORY_PAGE_BYTES];
    let mut path_buf = [0; MAX_PATH];
    let mut offset = 0;
    let mut failed = false;
    loop {
        let size = match fs.directory_page(root, offset, &mut page) {
            Ok(0) => return Ok(Ok(failed)),
            Ok(size) => size,
            Err(error) => return Ok(Err(read_error(error))),
        };
        for record in libc::directory_v1_records(&page[..size]) {
            let Some(record) = record else {
                return Ok(Err("invalid VFS directory record"));
            };
            let Some(next) = offset.checked_add(1) else {
                return Ok(Err("directory offset overflow"));
            };
            offset = next;
            if record.kind != FT_DIR
                || record.name.starts_with(b".")
                || !record.name.ends_with(b".sunapp")
            {
                continue;
            }
            let name = match core::str::from_utf8(record.name) {
                Ok(name) => name,
                Err(_) => {
                    writeln!(diagnostic, "sunpkg: {root:?}: bundle name must be UTF-8")?;
                    failed = true;
                    continue;
                }
            };
            let entry = child(&mut path_buf, root, name).and_then(|path| {
                package(fs, path, &mut manifest, Some(owner)).map(|(meta, arch)| (path, meta, arch))
            });
            match entry {
                Ok((path, meta, arch)) => show(out, &meta, arch, scope.label(), path)?,
                Err(reason) => {
                    writeln!(diagnostic, "sunpkg: {root:?} / {name:?}: {reason}")?;
                    failed = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
