use super::State;
use sunlight_fs::{mode, BlockDevice, FileType, FsError, RamEntry, Tmpfs, TmpfsLimits, Vfs};
use sunlight_ipc::vfs_consent::{self as wire, Action, Operation, Outcome, Peer, DIRECTORY};
use sunlight_ipc::{monotonic_millis, IpcMsg};

pub(super) struct Fixture {
    mount: u64,
    revisions: [u32; 26],
}

impl Fixture {
    pub(super) fn install<Device: BlockDevice>(fs: &mut Vfs<Device>) -> Result<Self, FsError> {
        const SEED: &[RamEntry] = &[RamEntry::dir("/", 0, 0, mode::DIR_700)];
        let tmpfs = Tmpfs::with_limits(SEED, TmpfsLimits::new(256 * 1024, 32))?;
        fs.mkdir(DIRECTORY, 0, 0, 0o700)?;
        fs.mount_tmpfs(DIRECTORY, tmpfs)?;
        let mount = (0..)
            .map_while(|index| fs.mount_info(index))
            .find(|mount| mount.path == DIRECTORY && mount.protected)
            .ok_or(FsError::NotFound)?
            .id;
        Ok(Self {
            mount,
            revisions: [1; 26],
        })
    }

    fn check<Device: BlockDevice>(
        &self,
        fs: &mut Vfs<Device>,
        target: &str,
        op: Operation,
    ) -> Result<(), FsError> {
        let mut found = false;
        for mount in (0..).map_while(|index| fs.mount_info(index)) {
            if mount.path == DIRECTORY {
                found = mount.id == self.mount && mount.protected;
            } else if wire::protected(mount.path) {
                return Err(FsError::PermissionDenied);
            }
        }
        let parent = fs.stat(DIRECTORY)?;
        if !found
            || parent.file_type != FileType::Directory
            || parent.uid != 0
            || parent.gid != 0
            || parent.mode != mode::DIR_700
        {
            return Err(FsError::PermissionDenied);
        }
        match (op.action, fs.stat(target)) {
            (Action::Create | Action::Mkdir, Err(FsError::NotFound)) => Ok(()),
            (Action::Replace, Ok(stat))
                if stat.file_type == FileType::File
                    && stat.mode == mode::FILE_600
                    && stat.uid == 0
                    && stat.gid == 0
                    && stat.nlinks == 1 =>
            {
                Ok(())
            }
            _ => Err(FsError::PermissionDenied),
        }
    }
}

pub(super) fn handle(state: &mut State, msg: IpcMsg) -> IpcMsg {
    let apply = msg.label == wire::APPLY;
    if msg.cap_count != 0 || msg.word_count != if apply { 4 } else { 2 } {
        return Outcome::Denied.reply();
    }
    let Some(op) = Operation::decode(msg.words[0] & 0xffff, msg.words[1]) else {
        return Outcome::Denied.reply();
    };
    let Some(caller) = wire::peer(Peer::Relay, 0) else {
        return Outcome::Denied.reply();
    };
    let Some(fixture) = state.consent.as_mut() else {
        return Outcome::Unavailable.reply();
    };
    let slot = usize::from(op.leaf - b'a');
    let Ok(incarnation) = u32::try_from(caller.observer_incarnation) else {
        return Outcome::Unavailable.reply();
    };
    let stamp = (u64::from(incarnation) << 32) | u64::from(fixture.revisions[slot]);
    let target = alloc::format!("{DIRECTORY}/{}", char::from(op.leaf));
    let mut fs = state.vfs.lock();
    if fixture.check(&mut fs, &target, op).is_err() {
        return Outcome::Stale.reply();
    }
    if !apply {
        return IpcMsg::with_label(wire::VFS_REPLY).word(0, stamp);
    }
    if msg.words[2] != stamp
        || msg.words[0] >> 16 != caller.revision
        || monotonic_millis() >= msg.words[3]
    {
        return Outcome::Stale.reply();
    }
    let Some(next) = fixture.revisions[slot].checked_add(1) else {
        return Outcome::Unavailable.reply();
    };
    let still_live =
        || wire::peer(Peer::Relay, 0) == Some(caller) && monotonic_millis() < msg.words[3];
    #[cfg(feature = "uac-gui-lifecycle-test")]
    if op.leaf == b'z' && op.action == Action::Create && op.contents().0.starts_with(b"probe") {
        sunlight_ipc::debug_log(&alloc::format!(
            "[GUI-01B] apply waiting pid={}\n",
            caller.pid
        ));
        let limit = monotonic_millis().saturating_add(600);
        while still_live() && monotonic_millis() < limit {
            let _ = sunlight_ipc::native_poll(&mut [], 5);
        }
        sunlight_ipc::debug_log(&alloc::format!(
            "[GUI-01B] apply resumed pid={} live={}\n",
            caller.pid,
            still_live()
        ));
    }
    let result = if op.action == Action::Mkdir {
        if !still_live() {
            return Outcome::Stale.reply();
        }
        fs.mkdir(&target, 0, 0, 0o700)
    } else {
        stage_file(&mut fs, &target, op, still_live)
    };
    if result.is_err() {
        return Outcome::Unavailable.reply();
    }
    fixture.revisions[slot] = next;
    sunlight_ipc::debug_log(&alloc::format!(
        "[UAC-VFS-03] committed {:?} slot={} pid={} uid={} gid={} session={}:{}\n",
        op.action,
        char::from(op.leaf),
        caller.pid,
        caller.uid,
        caller.gid,
        caller.session,
        caller.epoch
    ));
    Outcome::Completed.reply()
}

fn stage_file<Device: BlockDevice>(
    fs: &mut Vfs<Device>,
    target: &str,
    op: Operation,
    live: impl FnOnce() -> bool,
) -> Result<(), FsError> {
    const STAGE: &str = "/run/uac-vfs-03/.stage";
    let file = fs.create_private_file_exclusive(STAGE, 0, 0, 0o600)?;
    let (data, len) = op.contents();
    let write = fs.write(file, 0, &data[..len]);
    let close = fs.close(file);
    let result = (|| {
        if write? != len {
            return Err(FsError::Io);
        }
        close?;
        fs.publish_private_if(
            STAGE,
            target,
            0,
            0,
            0o600,
            op.action == Action::Replace,
            live,
        )
    })();
    if result.is_err() {
        fs.unlink(STAGE)?;
    }
    result
}
