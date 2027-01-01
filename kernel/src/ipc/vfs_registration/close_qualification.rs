//! Opt-in isolated boot checks and a separate installed close fixture.
use super::*;
use core::sync::atomic::{AtomicBool, Ordering};

#[inline(never)]
pub(super) fn run_once(sched: &mut Scheduler) {
    static DONE: AtomicBool = AtomicBool::new(false);
    static TEST: spin::Mutex<Runtime> = spin::Mutex::new(Runtime::new());
    if DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    #[cfg(not(test))]
    let start = sched.now_ns();
    crate::process::fd_table::FdTable::qualify_service_allocation();
    let mut runtime = TEST.lock();
    let reg = runtime
        .register(EndpointOwner {
            endpoint: 0,
            pid: 3,
            incarnation: 4,
            address_space_generation: 5,
        })
        .unwrap();
    let owner = Caller {
        pid: 10,
        incarnation: 11,
        address_space_generation: 12,
    };
    let other = Caller {
        pid: 13,
        incarnation: 14,
        ..owner
    };
    for _ in 0..200 {
        assert_eq!(
            runtime.transfer_with(reg, owner, other, 1, 0, |_| Err(Error::Capacity)),
            Err(Error::Capacity)
        );
        assert!(runtime.file_publications.iter().all(Option::is_none));
        runtime.publish_file_close(reg, other, 100, 0).unwrap();
        // Transfers use the same ordinary admission path and frame allocator.
        for token in 1..=FILE_SLOTS as u64 {
            runtime
                .publish_file_transfer(reg, owner, other, token, 0)
                .unwrap();
        }
        assert_eq!(
            runtime.publish_file_transfer(reg, owner, other, 99, 0),
            Err(Error::Capacity)
        );
        // The older obligation can settle while admission is still full.
        runtime.retire_file_publications(other);
        exercise(&mut runtime, sched, reg, other, 100);
        assert!(runtime.file_publications[..FILE_SLOTS]
            .iter()
            .all(Option::is_some));
        for token in 101..=100 + CLOSE_SLOTS as u64 {
            for _ in 0..2 {
                runtime.publish_file_close(reg, owner, token, 0).unwrap();
            }
        }
        assert!(runtime.file_publications[FILE_SLOTS..]
            .iter()
            .all(|slot| slot.as_ref().is_some_and(|p| p.buffer.capacity() == 0)));
        runtime.retire_file_publications(owner);
        runtime.expire_files(TIMEOUT_TICKS);
        for token in 101..=100 + CLOSE_SLOTS as u64 {
            exercise(&mut runtime, sched, reg, owner, token);
        }
        assert!(runtime.file_publications.iter().all(Option::is_none));
    }
    for _ in 0..100 {
        runtime.publish_file_close(reg, owner, 119, 0).unwrap();
        runtime.retire_file_registration(reg);
        assert!(runtime.file_publications.iter().all(Option::is_none));
    }
    #[cfg(not(test))]
    crate::serial_println!(
        "[VFS-LIFECYCLE] fixture start_ns={} end_ns={} scheduler_tick={}",
        start,
        sched.now_ns(),
        sched.global_tick
    );
    crate::serial_println!("[VFS-LIFECYCLE] isolated channel saturation=200 description_fail=200 transfer_fail=200 queued_release=200 no_frame=12800 copyout=13000 stale_ack=13000 retire_files=100 settled=0 reserve_bytes={}",
        CLOSE_SLOTS * core::mem::size_of::<Option<Publication>>());
}

#[inline(never)]
fn exercise(
    rt: &mut Runtime,
    sched: &mut Scheduler,
    reg: Registration,
    caller: Caller,
    token: u64,
) {
    let mut frame = [0; api::FRAME_BYTES];
    let id = rt.next_file_at(reg, &mut frame, 0).unwrap().unwrap();
    assert_eq!(api::Request::decode(&frame).unwrap().token, token);
    rt.backing_copy_failed(&frame);
    let ack = |caller| {
        api::Reply {
            registration: reg,
            caller,
            request_id: id,
            op: api::CLOSE,
            errno: 0,
            result0: 0,
            result1: 0,
            length: 0,
            payload: &[],
        }
        .encode()
        .unwrap()
    };
    let valid = ack(caller);
    assert_eq!(rt.reply_file(reg, &valid, sched), Err(Error::Identity));
    assert_eq!(rt.next_file_at(reg, &mut frame, 0), Ok(Some(id)));
    let stale = ack(Caller {
        incarnation: caller.incarnation + 1,
        ..caller
    });
    assert_eq!(rt.reply_file(reg, &stale, sched), Err(Error::Identity));
    rt.reply_file(reg, &valid, sched).unwrap();
    assert_eq!(rt.reply_file(reg, &valid, sched), Err(Error::Identity));
}

// Installed fixture only. Serialize a single pair under RUNTIME. The service
// still executes both real releases, with ordinary authorization and replies.
use core::sync::atomic::AtomicU64;
static FIRST: AtomicU64 = AtomicU64::new(0);
static SECOND: AtomicU64 = AtomicU64::new(0);
static COPY_FAILURE: AtomicU64 = AtomicU64::new(0);
static PERMANENT: AtomicU64 = AtomicU64::new(0);
static REJECT: AtomicU64 = AtomicU64::new(0);

pub(super) fn opened(request: &[u8], token: u64) {
    let Ok(req) = api::Request::decode(request) else {
        return;
    };
    if req.uid != 0 {
        return;
    }
    match req.payload {
        b"/mnt/minix-test/lcstop" => PERMANENT.store(token, Ordering::Relaxed),
        b"/mnt/minix-test/lca" => FIRST.store(token, Ordering::Relaxed),
        b"/mnt/minix-test/lcb" => SECOND.store(token, Ordering::Relaxed),
        #[cfg(not(test))]
        b"/mnt/minix-test/lcfd" => {
            crate::process::fd_table::FAIL_DESCRIPTION.store(token, Ordering::Relaxed)
        }
        _ => {}
    }
}

pub(super) fn defer(p: &Publication) -> bool {
    p.close_obligation()
        && !p.orphaned
        && SECOND.load(Ordering::Relaxed) != 0
        && p.token == FIRST.load(Ordering::Relaxed)
}

pub(super) fn fail_copy(token: u64) -> bool {
    token != 0
        && COPY_FAILURE
            .compare_exchange(token, 0, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
}

pub(super) fn reject(token: u64) -> bool {
    if token != 0 && PERMANENT.load(Ordering::Relaxed) == token {
        return true;
    }
    token != 0
        && REJECT
            .compare_exchange(token, 0, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
}

pub(super) fn pressure(
    rt: &mut Runtime,
    reg: Registration,
    caller: Caller,
    token: u64,
    tick: u64,
) -> Result<(), Error> {
    SECOND.store(0, Ordering::Relaxed);
    let first = FIRST.swap(0, Ordering::Relaxed);
    let other = Caller {
        pid: caller.pid + 1,
        ..caller
    };
    // Fill only vacant ordinary slots. Synthetic transfers are removed
    // under the same lock before NEXT can observe them.
    let mut filled = [false; FILE_SLOTS];
    for (i, flag) in filled.iter_mut().enumerate() {
        if rt.file_publications[i].is_none() {
            rt.publish_file_transfer(reg, caller, other, token, tick)
                .unwrap();
            *flag = true;
        }
    }
    assert_eq!(
        rt.publish_file_transfer(reg, caller, other, token, tick),
        Err(Error::Capacity)
    );
    let result = rt
        .publish_file_close(reg, caller, token, tick)
        .and_then(|_| rt.publish_file_close(reg, caller, token, tick));
    let count = rt.file_publications[FILE_SLOTS..]
        .iter()
        .flatten()
        .filter(|p| {
            p.identity.caller == caller
                && (p.token == token || p.token == first)
                && p.buffer.capacity() == 0
        })
        .count();
    crate::serial_println!(
        "[LC-A] full={} pair={} tokens={},{} epoch={}",
        FILE_SLOTS,
        count,
        first,
        token,
        reg.epoch
    );
    for (i, flag) in filled.iter().enumerate() {
        if *flag {
            rt.file_publications[i] = None;
        }
    }
    result?;
    COPY_FAILURE.store(token, Ordering::Relaxed);
    REJECT.store(token, Ordering::Relaxed);
    Ok(())
}

pub(super) fn second(token: u64) -> bool {
    token != 0 && SECOND.load(Ordering::Relaxed) == token
}
