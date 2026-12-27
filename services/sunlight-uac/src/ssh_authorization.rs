use sunlight_ipc::accounts::{ssh_login_valid, SSH_LOGIN_BYTES};

pub const SLOT_BYTES: usize = 512;
const ROW_BYTES: usize = 8 + SSH_LOGIN_BYTES + 32;
const ROWS: usize = 8;
const MAGIC: &[u8; 8] = b"SSH2B001";

pub fn login_field(field: &[u8]) -> Option<&[u8]> {
    let len = field.iter().position(|&byte| byte == 0)?;
    (ssh_login_valid(&field[..len]) && field[len..].iter().all(|&byte| byte == 0))
        .then_some(&field[..len])
}

pub fn authorize(
    passwd: &[u8],
    shadow: &[u8],
    slot: &[u8; SLOT_BYTES],
    login: &[u8],
    key: &[u8],
) -> Option<(u32, u32)> {
    if !ssh_login_valid(login)
        || login == b"root"
        || key.len() != 32
        || &slot[..8] != MAGIC
        || slot[8 + ROWS * ROW_BYTES..].iter().any(|&byte| byte != 0)
    {
        return None;
    }
    let accounts = crate::accounts::parse_snapshot(passwd, b"").ok()?;
    let account = accounts
        .users()
        .iter()
        .find(|account| account.login().as_bytes() == login)?;
    if account.uid == 0 || account.gid == 0 {
        return None;
    }
    let mut records = shadow.split(|&byte| byte == b'\n').filter_map(|line| {
        let mut fields = line.split(|&byte| byte == b':');
        (fields.next()? == login).then(|| fields.next().unwrap_or_default())
    });
    let password = records.next()?;
    if records.next().is_some()
        || core::str::from_utf8(password)
            .ok()
            .and_then(|hash| password_hash::PasswordHash::new(hash).ok())
            .is_none_or(|hash| hash.algorithm.as_str() != "argon2id" || hash.hash.is_none())
    {
        return None;
    }
    let mut authorized = false;
    for row in slot[8..8 + ROWS * ROW_BYTES].chunks_exact(ROW_BYTES) {
        if row.iter().all(|&byte| byte == 0) {
            continue;
        }
        let uid = u32::from_le_bytes(row[..4].try_into().ok()?);
        let gid = u32::from_le_bytes(row[4..8].try_into().ok()?);
        let name = login_field(&row[8..8 + SSH_LOGIN_BYTES])?;
        let public = &row[8 + SSH_LOGIN_BYTES..];
        if uid == 0 || gid == 0 || name == b"root" || public.iter().all(|&byte| byte == 0) {
            return None;
        }
        authorized |= (uid, gid) == (account.uid, account.gid) && name == login && public == key;
    }
    authorized.then_some((account.uid, account.gid))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &[u8] = b"iris:x:2101:2101:Iris:/nowhere:/bin/none\n";
    const SHADOW: &[u8] = b"iris:$argon2id$v=19$m=64,t=3,p=1$AAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA:0:0:99999:7:::\n";

    fn slot(public_keys: &[[u8; 32]]) -> [u8; SLOT_BYTES] {
        let mut bytes = [0; SLOT_BYTES];
        bytes[..8].copy_from_slice(MAGIC);
        for (row, key) in bytes[8..].chunks_exact_mut(ROW_BYTES).zip(public_keys) {
            row[..4].copy_from_slice(&2101u32.to_le_bytes());
            row[4..8].copy_from_slice(&2101u32.to_le_bytes());
            row[8..12].copy_from_slice(b"iris");
            row[8 + SSH_LOGIN_BYTES..].copy_from_slice(key);
        }
        bytes
    }

    #[test]
    fn live_account_authority_and_replacement() {
        let original = slot(&[[1; 32], [2; 32]]);
        let replacement = slot(&[[3; 32]]);
        let check = |slot, key| authorize(PASSWD, SHADOW, slot, b"iris", key);
        assert_eq!(check(&original, &[1; 32]), Some((2101, 2101)));
        assert_eq!(check(&original, &[2; 32]), Some((2101, 2101)));
        assert_eq!(check(&replacement, &[1; 32]), None);
        assert_eq!(check(&replacement, &[3; 32]), Some((2101, 2101)));
        assert_eq!(authorize(b"", SHADOW, &original, b"iris", &[1; 32]), None);
        let recycled = b"iris:x:2104:2101:Iris:/nowhere:/bin/none\n";
        assert_eq!(
            authorize(recycled, SHADOW, &original, b"iris", &[1; 32]),
            None
        );
        assert_eq!(
            authorize(PASSWD, b"iris:!:\n", &original, b"iris", &[1; 32]),
            None
        );
        assert_eq!(
            authorize(PASSWD, SHADOW, &original, b"ghost", &[1; 32]),
            None
        );
        let mut corrupt = original;
        corrupt[511] = 1;
        assert_eq!(check(&corrupt, &[1; 32]), None);
    }
}
