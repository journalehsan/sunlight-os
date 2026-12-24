pub const SUN: [u64; 36] = [
    0x0000080000,
    0x00001c0000,
    0x00001c0000,
    0x00381c0e00,
    0x00381c0e00,
    0x001c1c1c00,
    0x001c001c00,
    0x0004001000,
    0x00007f0000,
    0x0e03ffe038,
    0x0707fff070,
    0x0f8ffff8f8,
    0x039ffffce0,
    0x003ffffe00,
    0x003ffffe00,
    0x003ffffe00,
    0x007fffff00,
    0x007fffff00,
    0x3e7fffff3e,
    0x7e7fffff3f,
    0x3e7fffff3e,
    0x007fffff00,
    0x007fffff00,
    0x003ffffe00,
    0x3ffffffffe,
    0x003ffffe00,
    0x0000000000,
    0x007ffffff0,
    0x0000000000,
    0x007ffff0f0,
    0x0000000000,
    0x00e7fff000,
    0x0000000000,
    0x0000ff8000,
    0x0000000000,
    0x00003e0000,
];

pub fn cpu_brand(buf: &mut [u8; 48]) -> usize {
    if core::arch::x86_64::__cpuid(0x8000_0000).eax < 0x8000_0004 {
        return 0;
    }
    for (i, leaf) in (0x8000_0002u32..=0x8000_0004).enumerate() {
        let r = core::arch::x86_64::__cpuid(leaf);
        for (j, reg) in [r.eax, r.ebx, r.ecx, r.edx].into_iter().enumerate() {
            buf[i * 16 + j * 4..i * 16 + j * 4 + 4].copy_from_slice(&reg.to_le_bytes());
        }
    }
    let start = buf.iter().position(|&b| b != b' ' && b != 0).unwrap_or(0);
    let end = buf.iter().rposition(|&b| b != 0).map_or(0, |p| p + 1);
    if start < end {
        buf.copy_within(start..end, 0);
        end - start
    } else {
        0
    }
}
