use crate::{shm_alloc, shm_free, CapabilityToken, IpcMsg, PtyMsg, ShmError};

pub mod relay {
    use crate::{raw_syscall, SunlightSyscall};

    pub const WAIT: u64 = 10;
    pub const PUBLISH: u64 = 11;
    // A bit is only a hint to recheck a generation-qualified master.
    pub const MASTER_NOTIFY: u64 = 12;
    pub const MASTER_WAIT: u64 = 13;
    pub const MASTER_TAKE: u64 = 14;

    pub fn notify_master(id: u64, incarnation: u64) {
        unsafe {
            raw_syscall(
                SunlightSyscall::Foreground,
                MASTER_NOTIFY,
                id,
                incarnation,
                0,
                0,
                0,
                0,
            );
        }
    }

    pub fn wait_masters(ms: u64) -> bool {
        crate::foreground(MASTER_WAIT, ms) != u64::MAX
    }

    pub fn take_masters() -> u64 {
        crate::foreground(MASTER_TAKE, 0)
    }

    pub const INPUT: u64 = 1 << 0;
    pub const OUTPUT_SPACE: u64 = 1 << 1;
    pub const CLOSED: u64 = 1 << 2;
    pub const CONTROL: u64 = 1 << 3;
    pub const CHILD_OUTPUT: u64 = 1 << 4;
    pub const CHILD_INPUT_SPACE: u64 = 1 << 5;
    pub const CHILD_EXIT: u64 = 1 << 6;
    pub const CANCEL: u64 = 1 << 7;
    pub const BROKER_LEVELS: u64 = INPUT | OUTPUT_SPACE | CLOSED;
    pub const INTERESTS: u64 =
        BROKER_LEVELS | CONTROL | CHILD_OUTPUT | CHILD_INPUT_SPACE | CHILD_EXIT | CANCEL;

    pub fn wait(interest: u64) -> Option<u64> {
        let ready = crate::foreground(WAIT, interest);
        (ready != u64::MAX).then_some(ready)
    }

    pub fn publish(session: u64, generation: u64, owner: u64, state: u64) {
        unsafe {
            raw_syscall(
                SunlightSyscall::Foreground,
                PUBLISH,
                session,
                generation,
                state,
                owner,
                0,
                0,
            );
        }
    }
}

pub struct PtyBuffer {
    pointer: *mut u8,
    token: CapabilityToken,
}

impl PtyBuffer {
    pub fn new() -> Result<Self, ShmError> {
        let (pointer, token) = shm_alloc()?;
        Ok(Self { pointer, token })
    }

    pub fn request(
        &self,
        label: u64,
        id: u64,
        generation: u64,
        authority: CapabilityToken,
        length: usize,
    ) -> IpcMsg {
        IpcMsg::with_label(label)
            .word(0, id)
            .word(1, generation)
            .word(2, length.min(PtyMsg::BULK_BYTES) as u64)
            .with_cap(0, authority)
            .with_cap(1, self.token)
    }

    pub fn copy_from(&mut self, bytes: &[u8]) -> usize {
        let length = bytes.len().min(PtyMsg::BULK_BYTES);
        for (index, byte) in bytes[..length].iter().enumerate() {
            unsafe { self.pointer.add(index).write_volatile(*byte) };
        }
        length
    }

    pub fn copy_to(&self, bytes: &mut [u8], length: usize) -> usize {
        let length = length.min(bytes.len()).min(PtyMsg::BULK_BYTES);
        for (index, byte) in bytes[..length].iter_mut().enumerate() {
            *byte = unsafe { self.pointer.add(index).read_volatile() };
        }
        length
    }
}

impl Drop for PtyBuffer {
    fn drop(&mut self) {
        let _ = shm_free(self.token);
    }
}
