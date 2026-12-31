//! Opt-in installed-kernel exercise. No user entry point, live endpoint,
//! descriptor table or device. Only kernel-origin replies reach the scheduler.
use super::*;
use core::sync::atomic::{AtomicBool, Ordering};

#[inline(never)]
pub(super) fn run_once(sched: &mut Scheduler) {
    static DONE: AtomicBool = AtomicBool::new(false);
    static TEST: spin::Mutex<Runtime> = spin::Mutex::new(Runtime::new());
    if DONE.swap(true, Ordering::Relaxed) {
        return;
    }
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
    crate::serial_println!("[VFS-LIFECYCLE] isolated channel saturation=200 no_frame=12800 copyout=12800 stale_ack=12800 retire_files=100 settled=0 reserve_bytes={}",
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
