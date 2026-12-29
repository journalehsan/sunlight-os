//! Platform scheduling only. Media deadlines come from VideoSession.
use super::session::{run, Shared};
use alloc::sync::Arc;

#[cfg(not(target_os = "none"))]
mod imp {
    use super::*;
    use std::{
        sync::OnceLock,
        thread,
        time::{Duration, Instant},
    };
    pub struct Worker(thread::JoinHandle<()>);
    impl Worker {
        pub fn spawn(shared: Arc<Shared>) -> Result<Self, ()> {
            thread::Builder::new()
                .name("sunui-media".into())
                .spawn(move || run(shared))
                .map(Self)
                .map_err(|_| ())
        }
        pub fn wake(&self) {
            self.0.thread().unpark()
        }
        pub fn join(self) {
            let _ = self.0.join();
        }
    }
    pub fn wait(ns: u64) {
        thread::park_timeout(Duration::from_nanos(ns))
    }
    pub fn now() -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }
}
#[cfg(target_os = "none")]
mod imp {
    use super::*;
    use sunlight_libc::{mman, thread};
    pub struct Worker(thread::JoinHandle);
    extern "C" fn entry(p: *mut u8) -> *mut u8 {
        // SAFETY: successful spawn transfers exactly one strong reference.
        run(unsafe { Arc::from_raw(p.cast::<Shared>()) });
        core::ptr::null_mut()
    }
    impl Worker {
        pub fn spawn(shared: Arc<Shared>) -> Result<Self, ()> {
            let p = Arc::into_raw(shared);
            // SAFETY: the raw Arc outlives startup and is consumed only by entry
            // or reclaimed here if no thread was created.
            unsafe {
                thread::spawn_with_stack(entry, p.cast_mut().cast(), 512 * 1024, true)
                    .map(Self)
                    .map_err(|_| {
                        drop(Arc::from_raw(p));
                    })
            }
        }
        pub fn wake(&self) {}
        pub fn join(self) {
            let h = self.0;
            // Same quiescence contract as libc pthread_join. Never unmap a live
            // worker on timeout or if this kernel cannot confirm its identity.
            const NATIVE_THREAD_REAPED: u64 = 156;
            let end = now().saturating_add(3_000_000_000);
            while now() < end {
                // SAFETY: query only our owned thread id, no pointer arguments.
                match unsafe { sunlight_libc::sys::syscall1(NATIVE_THREAD_REAPED, h.tid as u64) } {
                    1 => {
                        let _ = mman::munmap(h.stack_base, h.stack_size);
                        let _ = mman::munmap(h.tls_base, h.tls_size);
                        break;
                    }
                    0 => wait(1_000_000),
                    _ => break,
                }
            }
        }
    }
    pub fn wait(ns: u64) {
        let _ = sunlight_ipc::monotonic::sleep_for_ns(ns.min(20_000_000));
    }
    pub fn now() -> u64 {
        sunlight_ipc::monotonic_millis().saturating_mul(1_000_000)
    }
}
pub use imp::*;
