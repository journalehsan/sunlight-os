//! Reproducible PE32+ console executable. No assembler or Windows SDK required.
pub const CODE: [u8; 6] = [0xb8, 42, 0, 0, 0, 0xc3];
pub const SIZE: usize = 1024;

pub fn build() -> [u8; SIZE] {
    let mut file = [0; SIZE];
    file[..2].copy_from_slice(b"MZ");
    file[0x3c] = 0x80;
    file[0x80..0x84].copy_from_slice(b"PE\0\0");
    let coff = &mut file[0x84..];
    coff[..2].copy_from_slice(&0x8664u16.to_le_bytes());
    coff[2] = 1;
    coff[16] = 240;
    coff[18] = 0x23; // relocations stripped, executable, large address aware
    let opt = &mut coff[20..];
    opt[..2].copy_from_slice(&0x20bu16.to_le_bytes());
    opt[24..32].copy_from_slice(&0x140000000u64.to_le_bytes());
    for (offset, value) in [
        (4, 512u32),
        (16, 4096),
        (20, 4096),
        (32, 4096),
        (36, 512),
        (40, 6),
        (48, 6),
        (56, 8192),
        (60, 512),
        (68, 3),
        (72, 65536),
        (80, 4096),
        (88, 65536),
        (96, 4096),
        (108, 16),
    ] {
        opt[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    let text = &mut opt[240..];
    text[..5].copy_from_slice(b".text");
    text[8] = CODE.len() as u8;
    text[12..16].copy_from_slice(&4096u32.to_le_bytes());
    text[16..20].copy_from_slice(&512u32.to_le_bytes());
    text[20..24].copy_from_slice(&512u32.to_le_bytes());
    text[36..40].copy_from_slice(&0x60000020u32.to_le_bytes());
    file[512..512 + CODE.len()].copy_from_slice(&CODE);
    file
}
