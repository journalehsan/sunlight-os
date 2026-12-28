//! Home directory lookup using the native caller identity and protected passwd.

use crate::{self as libc, Errno, MAX_PATH};

/// Read the home field for the calling process UID from `/etc/passwd`.
/// The returned length excludes a terminator. Callers apply their own path
/// and filesystem policy before using the field.
pub fn home_path(out: &mut [u8; MAX_PATH]) -> Result<usize, Errno> {
    home_path_for_uid(libc::getuid(), out)
}

pub(crate) fn home_path_for_uid(uid: u64, out: &mut [u8; MAX_PATH]) -> Result<usize, Errno> {
    let fd = libc::open_with_flags(b"/etc/passwd", libc::O_RDONLY | libc::O_NOFOLLOW)?;
    let result = (|| {
        let mut accounts = [0; 4096];
        let mut used = 0;
        loop {
            if used == accounts.len() {
                return Err(Errno::TooBig);
            }
            let count = libc::read(fd, &mut accounts[used..])?;
            if count == 0 {
                break;
            }
            used += count;
        }
        let home = passwd_home(&accounts[..used], uid)?;
        if home.len() >= out.len() {
            return Err(Errno::TooBig);
        }
        out[..home.len()].copy_from_slice(home.as_bytes());
        Ok(home.len())
    })();
    let close = libc::close(fd);
    result.and_then(|length| close.map(|()| length))
}

fn passwd_home(accounts: &[u8], uid: u64) -> Result<&str, Errno> {
    let accounts = core::str::from_utf8(accounts).map_err(|_| Errno::Inval)?;
    let mut matching_homes = passwd_homes(accounts, uid);
    let home = matching_homes.next().ok_or(Errno::NoEntry)?;
    if home.is_empty() || home.contains('\0') || matching_homes.next().is_some() {
        return Err(Errno::Inval);
    }
    Ok(home)
}

pub(crate) fn passwd_homes(accounts: &str, uid: u64) -> impl Iterator<Item = &str> {
    accounts.lines().filter_map(move |line| {
        let mut fields = line.split(':');
        let owner = fields.nth(2)?.parse::<u64>().ok()?;
        let home = fields.nth(2)?;
        fields.next()?;
        (owner == uid).then_some(home)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_only_the_authenticated_uid() {
        let passwd = include_bytes!("../../sunlight-fs/etc/passwd");
        assert_eq!(passwd_home(passwd, 0), Ok("/root"));
        assert_eq!(passwd_home(passwd, 1000), Ok("/home/user"));
        assert_eq!(passwd_home(passwd, 1001), Err(Errno::NoEntry));
        assert_eq!(
            passwd_home(
                b"one:x:42:42::/home/one:/bin/sh\ntwo:x:42:42::/home/two:/bin/sh",
                42
            ),
            Err(Errno::Inval),
        );
    }
}
