//! Exercise the real copied channel and Ring 3 dispatcher synchronously.
//! The memory disk exposes exact callbacks, not a physical durability model.
use super::*;
use std::sync::{Arc, Mutex};
use sunlight_fs::{BlockDevice, BlockError, Credential, Tmpfs, Vfs};
use sunlight_ipc::vfs_rpc::retention::wire;
use sunlight_vfs_server::{directory::DirectoryNamespace, open::Access, runtime::control::Control};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cut {
    ServiceRead,
    WritePending,
    WrittenBeforeFlush,
    BeforeReply,
    AfterReply,
    OrphanClose,
    PermanentRefusal,
}

struct Harness {
    rt: Runtime,
    sched: Scheduler,
    identity: AdmissionIdentity,
    armed: Option<Cut>,
    writes: usize,
    barriers: usize,
    refusals: usize,
}

impl Harness {
    fn hit(&mut self, point: Cut) {
        if self.armed != Some(point) {
            return;
        }
        self.armed = None;
        let caller = self.identity.caller;
        self.sched.processes[0].exiting = true;
        self.rt.retire_process(caller);
        self.rt.retire_process(caller);
        if point != Cut::AfterReply && point != Cut::OrphanClose {
            assert!(self
                .rt
                .file_publications
                .iter()
                .flatten()
                .any(|p| p.detached));
            assert_eq!(self.rt.next_control(self.identity.registration), Ok(None));
        }
    }
}

struct Disk(Vec<u8>, Arc<Mutex<Harness>>);

impl BlockDevice for Disk {
    fn block_count(&self) -> u64 {
        (self.0.len() / 512) as u64
    }
    fn read_block(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<(), BlockError> {
        self.1.lock().unwrap().hit(Cut::ServiceRead);
        let offset = lba as usize * 512;
        out.copy_from_slice(&self.0[offset..offset + 512]);
        Ok(())
    }
    fn write_block(&mut self, lba: u64, bytes: &[u8; 512]) -> Result<(), BlockError> {
        let mut h = self.1.lock().unwrap();
        h.hit(Cut::WritePending);
        h.hit(Cut::OrphanClose);
        let offset = lba as usize * 512;
        self.0[offset..offset + 512].copy_from_slice(bytes);
        h.writes += 1;
        Ok(())
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        let mut h = self.1.lock().unwrap();
        if h.writes > 0 {
            h.hit(Cut::WrittenBeforeFlush);
        }
        h.barriers += 1;
        Ok(())
    }
}

struct Channel(Arc<Mutex<Harness>>);

impl Control for Channel {
    fn close_receipt_lost(&mut self) {
        let mut h = self.0.lock().unwrap();
        assert_eq!(h.armed.take(), Some(Cut::PermanentRefusal));
        assert_eq!(h.refusals, 2);
        let reg = h.identity.registration;
        h.rt.retire_registration(reg);
    }

    fn snapshot(&mut self) -> Option<Registration> {
        None
    }
    fn status(&mut self, _: u64) -> Result<(Registration, bool), ()> {
        unreachable!()
    }
    fn next(&mut self, _: u64) -> Result<Option<[u8; wire::FRAME_BYTES]>, ()> {
        unreachable!()
    }
    fn reply(&mut self, _: u64, _: &[u8; wire::FRAME_BYTES]) -> bool {
        unreachable!()
    }
    fn file_reply(&mut self, epoch: u64, bytes: &[u8; api::FRAME_BYTES]) -> bool {
        let mut h = self.0.lock().unwrap();
        let reply = api::Reply::decode(bytes).unwrap();
        let reg = h.identity.registration;
        assert_eq!(
            (epoch, reply.caller, reply.errno),
            (reg.epoch, h.identity.caller, 0)
        );
        assert!(h.writes > 0 && h.barriers >= h.writes);
        if h.armed == Some(Cut::PermanentRefusal) {
            assert_eq!(reply.op, api::CLOSE);
            assert_eq!(h.rt.file_publications.iter().flatten().count(), 1);
            h.refusals += 1;
            return false;
        }
        h.hit(Cut::BeforeReply);
        let Harness { rt, sched, .. } = &mut *h;
        rt.reply_file(reg, bytes, sched).unwrap();
        h.hit(Cut::AfterReply);
        let Harness { rt, sched, .. } = &mut *h;
        assert_eq!(rt.reply_file(reg, bytes, sched), Err(Error::Identity));
        true
    }
}

#[test]
#[ignore = "set MINIX_FIXTURES for tools/test_vfs_registration_host.py"]
fn retirement_during_io_and_reply() {
    let path = std::path::PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap());
    let image = std::fs::read(path.join("empty.img")).unwrap();
    for cut in [
        Cut::ServiceRead,
        Cut::WritePending,
        Cut::WrittenBeforeFlush,
        Cut::BeforeReply,
        Cut::AfterReply,
        Cut::OrphanClose,
    ] {
        for _ in 0..200 {
            exercise(&image, cut);
        }
    }
}

#[test]
#[ignore = "set MINIX_FIXTURES for tools/test_vfs_registration_host.py"]
fn refused_orphan_receipt_withdraws_without_reexecuting_close() {
    let path = std::path::PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap());
    let image = std::fs::read(path.join("empty.img")).unwrap();
    for _ in 0..100 {
        exercise(&image, Cut::PermanentRefusal);
    }
}

fn exercise(image: &[u8], cut: Cut) {
    let (mut rt, sched, identity) = setup();
    let reg = identity.registration;
    insert_acked_caller(&mut rt, identity.caller);
    let shared = Arc::new(Mutex::new(Harness {
        rt,
        sched,
        identity,
        armed: None,
        writes: 0,
        barriers: 0,
        refusals: 0,
    }));
    let mut fs = Vfs::new();
    fs.mount_tmpfs("/", Tmpfs::new(&[])).unwrap();
    let root = "/mnt/minix-test";
    let path = "/mnt/minix-test/data";
    fs.mkdir("/mnt", 0, 0, 0o755).unwrap();
    fs.mkdir(root, 0, 0, 0o755).unwrap();
    let mount = fs
        .mount_minix_rw(
            root,
            42,
            Box::new(Disk(image.to_vec(), shared.clone())),
            || 0,
        )
        .unwrap();
    let baseline = fs.minix_usage(mount).unwrap();
    let f = fs
        .create_file_exclusive(path, identity.uid, identity.gid, 0o600)
        .unwrap();
    fs.write(f, 0, b"old").unwrap();
    fs.close(f).unwrap();
    let ns = DirectoryNamespace::mounted(fs).unwrap();
    let owner = ns.shared();
    let mut server = sunlight_vfs_server::runtime::Runtime::<2, 2, 2>::new();
    server.bind(reg).unwrap();
    let scope = Scope {
        caller: identity.caller,
        namespace_id: 21,
        namespace_generation: 22,
    };
    server.install(reg, scope, &ns, "/", root).unwrap();
    let request = wire::PendingRetain::new(reg, scope, 1)
        .unwrap()
        .request()
        .encode()
        .unwrap();
    let Frame::Retained(receipt) = server.request(reg, &request).unwrap() else {
        panic!()
    };
    let token = server
        .open_file(
            reg,
            receipt,
            "data",
            Credential {
                uid: identity.uid,
                gid: identity.gid,
            },
            Access::ReadWrite,
            || true,
        )
        .unwrap();
    // The setup installed an already acknowledged metadata-retirement record.
    server
        .request(reg, &Frame::Release(receipt).encode().unwrap())
        .unwrap();
    server.retire_caller(identity.caller);
    let closing = matches!(cut, Cut::OrphanClose | Cut::PermanentRefusal);
    if closing {
        owner.lock().unlink(path).unwrap();
    }
    let mut frame = [0; api::FRAME_BYTES];
    {
        let mut h = shared.lock().unwrap();
        let Harness { rt, sched, .. } = &mut *h;
        if closing {
            rt.publish_file_close(reg, identity.caller, token, 0)
                .unwrap();
        } else {
            rt.publish_file(
                identity,
                FileOperation::Write {
                    token,
                    append: false,
                    payload: b"new",
                },
                None,
                sched,
            )
            .unwrap();
        }
        rt.next_file(reg, &mut frame).unwrap().unwrap();
        h.writes = 0;
        h.barriers = 0;
        h.armed = Some(cut);
    }
    let accepted = server.dispatch_file(&mut Channel(shared.clone()), reg, &frame);
    if cut == Cut::PermanentRefusal {
        assert!(!accepted);
        let mut h = shared.lock().unwrap();
        assert_eq!(h.armed, None);
        assert!(h.rt.file_publications.iter().all(Option::is_none));
        assert_eq!(
            h.rt.publish_file_close(reg, identity.caller, token, 1),
            Err(Error::NotReady)
        );
        let counts = (h.writes, h.barriers);
        drop(h);
        assert!(server.close_file(reg, identity.caller, token).is_err());
        let h = shared.lock().unwrap();
        assert_eq!((h.writes, h.barriers), counts);
        drop(h);
        let mut fs = owner.lock();
        assert_eq!(fs.minix_open_census(mount).unwrap().inode_references, 0);
        assert_eq!(fs.minix_usage(mount).unwrap(), baseline);
        return;
    }
    assert!(accepted);
    {
        let mut h = shared.lock().unwrap();
        assert_eq!(h.armed, None);
        assert!(h.rt.file_publications.iter().all(Option::is_none));
        assert!(
            matches!(h.rt.next_control(reg),Ok(Some(Frame::FileOwnerRetired {caller,..})) if caller==identity.caller)
        );
    }
    server.retire_file_owner(identity.caller);
    server.retire_file_owner(identity.caller);
    let mut fs = owner.lock();
    assert_eq!(fs.minix_open_census(mount).unwrap().inode_references, 0);
    if !closing {
        let fd = fs.open(path).unwrap();
        let mut bytes = [0; 3];
        assert_eq!(fs.read(fd, 0, &mut bytes).unwrap(), 3);
        assert_eq!(&bytes, b"new");
        fs.close(fd).unwrap();
        fs.unlink(path).unwrap();
    }
    assert_eq!(fs.minix_usage(mount).unwrap(), baseline);
    fs.unmount(mount).unwrap();
}

#[test]
fn withdrawal_wakes_the_exact_waiter_and_invalidates_the_old_epoch() {
    for dispatched in [false, true] {
        for _ in 0..100 {
            let (mut rt, mut sched, identity) = setup();
            let reg = identity.registration;
            let sync = FileOperation::Sync {
                token: 119,
                allow_volatile: false,
            };
            rt.publish_file(identity, sync, None, &mut sched).unwrap();
            let mut frame = [0; api::FRAME_BYTES];
            if dispatched {
                rt.next_file(reg, &mut frame).unwrap().unwrap();
            }
            assert_eq!(sched.processes[0].state, ProcessState::BlockedOnIpc);
            let late = reply_frame(identity, 1, api::SYNC, 0, 0, &[]);
            rt.retire_registration(reg);
            rt.retire_registration(reg);
            rt.wake_file_callers(&mut sched);
            assert_eq!(sched.processes[0].state, ProcessState::Ready);
            assert_eq!(rt.reply_file(reg, &late, &mut sched), Err(Error::Identity));
            assert!(rt.continuation_slot(identity.caller, api::READ, None).is_none());
            let sibling = Caller { pid: identity.caller.pid + 1, ..identity.caller };
            assert!(rt.continuation_slot(sibling, api::SYNC, None).is_none());
            let slot = rt.continuation_slot(identity.caller, api::SYNC, None).unwrap();
            assert_eq!(rt.take_file_at(slot, api::SYNC).unwrap().errno, 5);
            assert!(rt.take_file(identity.caller, api::SYNC).is_none());
            let next = rt.register(reg.owner).unwrap();
            assert!(next.epoch > reg.epoch);
            assert_eq!(rt.reply_file(next, &late, &mut sched), Err(Error::Identity));
            assert_eq!(
                rt.publish_file_close(reg, identity.caller, 119, 0),
                Err(Error::NotReady)
            );
            assert!(rt.file_publications.iter().all(Option::is_none));
        }
    }
}

#[test]
fn old_incarnation_cannot_complete_a_reused_pid_and_token() {
    for _ in 0..200 {
        let (mut rt, mut sched, identity) = setup();
        let reg = identity.registration;
        let sync = || FileOperation::Sync {
            token: 119,
            allow_volatile: false,
        };
        rt.publish_file(identity, sync(), None, &mut sched).unwrap();
        let mut frame = [0; api::FRAME_BYTES];
        let first = rt.next_file(reg, &mut frame).unwrap().unwrap();
        rt.retire_process(identity.caller);
        let late = reply_frame(identity, first, api::SYNC, 0, 0, &[]);
        rt.reply_file(reg, &late, &mut sched).unwrap();
        sched.processes[0].foreground.incarnation += 1;
        sched.processes[0].address_space.generation += 1;
        sched.processes[0].state = ProcessState::Running;
        let mut new = identity;
        new.caller = process_identity(&sched.processes[0]);
        rt.publish_file(new, sync(), None, &mut sched).unwrap();
        let second = rt.next_file(reg, &mut frame).unwrap().unwrap();
        assert_ne!(first, second);
        let wrong = reply_frame(identity, second, api::SYNC, 0, 0, &[]);
        for stale in [late, wrong] {
            assert_eq!(rt.reply_file(reg, &stale, &mut sched), Err(Error::Identity));
            assert_eq!(sched.processes[0].state, ProcessState::BlockedOnIpc);
        }
        let valid = reply_frame(new, second, api::SYNC, 0, 0, &[]);
        rt.reply_file(reg, &valid, &mut sched).unwrap();
        assert!(rt.take_file(identity.caller, api::SYNC).is_none());
        assert_eq!(rt.take_file(new.caller, api::SYNC).unwrap().errno, 0);
        assert!(rt.file_publications.iter().all(Option::is_none));
    }
}

#[test]
fn full_release_and_request_ranges_leave_open_compensation_reachable() {
    for _ in 0..200 {
        let (mut rt, mut sched, identity) = setup();
        let reg = identity.registration;
        let id = complete_open(&mut rt, &mut sched, identity);
        let slot = rt.caller_publication(identity.caller).unwrap();
        let sibling = Caller {
            pid: 20,
            incarnation: 21,
            ..identity.caller
        };
        for token in 1..FILE_SLOTS as u64 {
            rt.publish_file_transfer(reg, identity.caller, sibling, token + 200, 0)
                .unwrap();
        }
        for token in 1..=CLOSE_SLOTS as u64 {
            rt.publish_file_close(reg, identity.caller, token + 100, 0)
                .unwrap();
        }
        assert!(rt.file_publications.iter().all(Option::is_some));
        let result = rt
            .finish_open(slot, |_, _| panic!("no release credit"))
            .unwrap();
        assert_eq!(result.errno, 24);
        let mut frame = [0; api::FRAME_BYTES];
        assert_eq!(rt.next_file(reg, &mut frame), Ok(Some(id)));
        let req = api::Request::decode(&frame).unwrap();
        assert_eq!((req.op, req.token), (api::CLOSE, id));
        let ack = reply_frame(identity, id, api::CLOSE, 0, 0, &[]);
        rt.reply_file(reg, &ack, &mut sched).unwrap();
        assert!(rt.file_publications[slot].is_none());
        rt.expire_files(TIMEOUT_TICKS);
        let pending = rt.next_file(reg, &mut frame).unwrap().unwrap();
        assert_eq!(api::Request::decode(&frame).unwrap().op, api::CLOSE);
        rt.retire_registration(reg);
        assert!(rt.file_publications.iter().all(Option::is_none));
        let late = reply_frame(identity, pending, api::CLOSE, 0, 0, &[]);
        assert_eq!(rt.reply_file(reg, &late, &mut sched), Err(Error::Identity));
    }
}

#[test]
fn missing_close_receipt_holds_credit_until_exact_reply_or_withdrawal() {
    for withdraw in [false, true] {
        let (mut rt, mut sched, identity) = setup();
        let reg = identity.registration;
        let caller = identity.caller;
        for token in 1..=CLOSE_SLOTS as u64 {
            rt.publish_file_close(reg, caller, token, 0).unwrap();
        }
        let mut frame = [0; api::FRAME_BYTES];
        let id = rt.next_file(reg, &mut frame).unwrap().unwrap();
        rt.retire_process(caller);
        rt.expire_files(TIMEOUT_TICKS * 2);
        rt.publish_file_close(reg, caller, 1, 0).unwrap();
        assert_eq!(rt.publish_file_close(reg, caller, 99, 0), Err(Error::Capacity));
        let ack = reply_frame(identity, id, api::CLOSE, 0, 0, &[]);
        if withdraw {
            rt.retire_registration(reg);
            assert_eq!(rt.publish_file_close(reg, caller, 99, 0), Err(Error::NotReady));
        } else {
            rt.reply_file(reg, &ack, &mut sched).unwrap();
            rt.publish_file_close(reg, caller, 99, 0).unwrap();
            assert_eq!(rt.file_publications.iter().flatten().count(), CLOSE_SLOTS);
            rt.retire_registration(reg);
        }
        assert!(rt.file_publications.iter().all(Option::is_none));
        assert_eq!(rt.reply_file(reg, &ack, &mut sched), Err(Error::Identity));
    }
}
