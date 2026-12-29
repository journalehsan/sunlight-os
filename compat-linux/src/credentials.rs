//! Linux x86-64 SOL_SOCKET / SCM_CREDENTIALS. Only self-assertions are accepted.
pub fn matches_sender(control: &[u8], pid: usize, uid: u32, gid: u32) -> bool {
    matches!(control.len(), 28 | 32)
        && pid != 0
        && pid <= i32::MAX as usize
        && control[..8] == 28u64.to_le_bytes()
        && control[8..12] == 1u32.to_le_bytes()
        && control[12..16] == 2u32.to_le_bytes()
        && control[16..20] == (pid as u32).to_le_bytes()
        && control[20..24] == uid.to_le_bytes()
        && control[24..28] == gid.to_le_bytes()
}

#[test]
fn rejects_forgery_truncation_and_extra_records() {
    let mut bytes = [0; 64];
    for (i, word) in [28u32, 0, 1, 2, 39, 1000, 7].iter().enumerate() {
        bytes[4 * i..4 * i + 4].copy_from_slice(&word.to_le_bytes());
    }
    for len in 0..=64 {
        assert_eq!(
            matches_sender(&bytes[..len], 39, 1000, 7),
            matches!(len, 28 | 32)
        );
    }
    for i in 0..28 {
        bytes[i] ^= 1;
        assert!(!matches_sender(&bytes[..32], 39, 1000, 7));
        bytes[i] ^= 1;
    }
}
