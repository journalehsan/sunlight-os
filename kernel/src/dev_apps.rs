use alloc::{borrow::Cow, vec::Vec};
use sha2::{digest::Output, Digest, Sha256};
use spin::Once;

pub static KERNEL: Once<[u8; 32]> = Once::new();
static WINDOW: Once<usize> = Once::new();
const BANK: usize = 4 << 20;
const HEADER: usize = 128;
const WINDOW_BYTES: u64 = 64 << 20;
const APPS: &[(&str, &[u8])] = &[
    ("sunlight-tasks", crate::SUNLIGHT_TASKS_ELF_BYTES),
    ("sunlight-files", crate::SUNLIGHT_FILES_ELF_BYTES),
    ("calculator", crate::SUNLIGHT_CALCULATOR_ELF_BYTES),
    ("sunlight-edit", crate::SUNLIGHT_EDIT_ELF_BYTES),
    ("sunlight-calendar", crate::SUNLIGHT_CALENDAR_ELF_BYTES),
    ("sunlight-terminal", crate::SUNLIGHT_TERMINAL_ELF_BYTES),
    ("voice-recorder", crate::VOICE_RECORDER_ELF_BYTES),
];

pub fn init(vmm: &mut crate::VirtualMemoryManager, hhdm: u64) {
    use sunlight_virtio::pci::{pci_read32, pci_write32};
    unsafe {
        if pci_read32(0, 30, 0, 0) != 0x1110_1af4 {
            return;
        }
        let low = pci_read32(0, 30, 0, 0x18);
        let high = pci_read32(0, 30, 0, 0x1c);
        let phys = (u64::from(high) << 32) | u64::from(low & !15);
        if low & 7 != 4 || phys == 0 || phys % WINDOW_BYTES != 0 {
            return;
        }
        let command = pci_read32(0, 30, 0, 4) & 0xffff;
        pci_write32(0, 30, 0, 4, command | 2);
        let Some(addr) = hhdm.checked_add(phys) else {
            return;
        };
        if crate::try_map_kernel_mmio_range(
            vmm,
            &mut crate::PMM.lock(),
            addr,
            phys,
            WINDOW_BYTES,
        )
        .is_err()
        {
            return;
        }
        WINDOW.call_once(|| addr as usize);
    }
    for (name, bytes) in APPS {
        crate::serial_println!("[DEV-BASE] {} {:x}", name, Sha256::digest(bytes));
    }
}

pub fn slot(path: &str) -> Option<usize> {
    let name = path.strip_prefix("/bin/").or_else(|| path.strip_prefix("/usr/bin/"))?;
    let name = if name == "sunlight-text" { "sunlight-edit" } else { name };
    APPS.iter().position(|entry| entry.0 == name)
}

fn read(addr: usize, buffer: &mut [u8]) {
    for (index, byte) in buffer.iter_mut().enumerate() {
        *byte = unsafe { core::ptr::read_volatile((addr + index) as *const u8) };
    }
}

type Image = Cow<'static, [u8]>;
pub fn select(slot: usize, base: Image) -> Option<(Image, Option<Output<Sha256>>)> {
    let Some(&addr) = WINDOW.get() else {
        return Some((base, None));
    };
    let addr = addr + slot * 2 * BANK;
    let mut id = [0; 16];
    let name = APPS[slot].0.trim_start_matches("sunlight-").as_bytes();
    id[..name.len()].copy_from_slice(name);
    let active = unsafe { core::ptr::read_volatile(addr as *const u8) };
    if active == 0 {
        let digest = Sha256::digest(&base);
        return Some((base, Some(digest)));
    }
    if active > 2 {
        return None;
    }
    let start = addr + (active as usize - 1) * BANK;
    let mut header = [0; 96];
    read(start + 32, &mut header);
    let len = u64::from_le_bytes(header[24..32].try_into().ok()?) as usize;
    if &header[..8] != b"DEVAPP01"
        || header[8..24] != id
        || &header[32..64] != KERNEL.get()?
        || !(64..=BANK - HEADER).contains(&len)
    {
        return None;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len).ok()?;
    bytes.resize(len, 0);
    read(start + HEADER, &mut bytes);
    let digest = Sha256::digest(&bytes);
    if digest[..] != header[64..]
        || !bytes.starts_with(b"\x7fELF\x02\x01\x01")
        || bytes[16..20] != [2, 0, 62, 0]
    {
        return None;
    }
    Some((Cow::Owned(bytes), Some(digest)))
}
