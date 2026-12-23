use russh::keys::{ssh_key::private::Ed25519Keypair, HashAlg, PrivateKey};
use zeroize::Zeroizing;

type Slot = Zeroizing<[u8; 512]>;

#[derive(Debug)]
pub enum Failure {
    Storage,
    Invalid,
    Entropy,
    Occupied,
    Binding,
}

pub fn fingerprint(key: &PrivateKey) -> String {
    key.public_key().fingerprint(HashAlg::Sha256).to_string()
}

fn decode(slot: &Slot, binding: &str) -> Result<PrivateKey, Failure> {
    if binding.len() != 64 || !binding.bytes().all(|byte| byte.is_ascii_hexdigit())
        || slot[8..72] != *binding.as_bytes()
    {
        return Err(Failure::Binding);
    }
    if &slot[..8] != b"SSH2A001" || slot[136..].iter().any(|byte| *byte != 0) {
        return Err(Failure::Invalid);
    }
    let pair = Ed25519Keypair::from_seed(slot[72..104].try_into().unwrap());
    if pair.public.as_ref() != &slot[104..136] {
        return Err(Failure::Invalid);
    }
    Ok(pair.into())
}

fn initialize(slot: &mut Slot, binding: &str) -> Result<PrivateKey, Failure> {
    if slot.iter().any(|byte| *byte != 0) {
        return Err(Failure::Occupied);
    }
    if binding.len() != 64 || !binding.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Failure::Binding);
    }
    slot[..8].copy_from_slice(b"SSH2A001");
    slot[8..72].copy_from_slice(binding.as_bytes());
    getrandom04::fill(&mut slot[72..104]).map_err(|_| Failure::Entropy)?;
    let pair = Ed25519Keypair::from_seed(slot[72..104].try_into().unwrap());
    slot[104..136].copy_from_slice(pair.public.as_ref());
    decode(slot, binding)
}

#[cfg(target_os = "sunlightos")]
pub fn manage(request: &str) -> Result<PrivateKey, Failure> {
    use sunlight_libc as fs;
    use sunlight_ipc::vfs_rpc::file_transport::HOST_IDENTITY;
    let (binding, pin) = request.split_once(':').ok_or(Failure::Binding)?;
    let create = pin == "initialize";
    let open = |flags| fs::open_with_flags(HOST_IDENTITY.as_bytes(), flags | fs::O_CLOEXEC)
        .map_err(|_| Failure::Storage);
    let read = |fd| {
        let stat = fs::fstat(fd).map_err(|_| Failure::Storage)?;
        if stat.uid != 0 || stat.gid != 0 || stat.mode & 0o7777 != 0o600
            || stat.file_type != fs::FT_FILE || stat.size != 512 {
            return Err(Failure::Invalid);
        }
        let mut slot = Zeroizing::new([0; 512]);
        if fs::read(fd, slot.as_mut()) != Ok(512) {
            return Err(Failure::Storage);
        }
        Ok(slot)
    };
    let fd = open(if create { fs::O_RDWR } else { 0 })?;
    let result = read(fd).and_then(|mut slot| {
        if !create {
            let key = decode(&slot, binding)?;
            return if fingerprint(&key) == pin { Ok(key) } else { Err(Failure::Binding) };
        }
        let key = initialize(&mut slot, binding)?;
        if fs::lseek(fd, 0, 0) != Ok(0) || fs::write(fd, slot.as_ref()) != Ok(512)
            || fs::file_sync(fd).is_err() {
            return Err(Failure::Storage);
        }
        Ok(key)
    });
    fs::close(fd).map_err(|_| Failure::Storage)?;
    let key = result?;
    if create {
        let fd = open(0)?;
        let verified = read(fd).and_then(|slot| decode(&slot, binding));
        fs::close(fd).map_err(|_| Failure::Storage)?;
        if fingerprint(&verified?) != fingerprint(&key) {
            return Err(Failure::Invalid);
        }
    }
    Ok(key)
}

/// Development-only host identity: read or initialize `/state/SSHKEY.BIN`
/// under a stable binding without an externally supplied pin. The caller logs
/// the public fingerprint so the host runner can pin it. The private key never
/// leaves the guest's protected state volume.
#[cfg(target_os = "sunlightos")]
pub fn manage_dev(binding: &str) -> Result<PrivateKey, Failure> {
    use sunlight_libc as fs;
    use sunlight_ipc::vfs_rpc::file_transport::HOST_IDENTITY;
    if binding.len() != 64 || !binding.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Failure::Binding);
    }
    let open = |flags| fs::open_with_flags(HOST_IDENTITY.as_bytes(), flags | fs::O_CLOEXEC)
        .map_err(|_| Failure::Storage);
    let read = |fd| {
        let stat = fs::fstat(fd).map_err(|_| Failure::Storage)?;
        if stat.uid != 0 || stat.gid != 0 || stat.mode & 0o7777 != 0o600
            || stat.file_type != fs::FT_FILE || stat.size != 512 {
            return Err(Failure::Invalid);
        }
        let mut slot = Zeroizing::new([0; 512]);
        if fs::read(fd, slot.as_mut()) != Ok(512) {
            return Err(Failure::Storage);
        }
        Ok(slot)
    };
    let fd = open(fs::O_RDWR)?;
    let result = read(fd).and_then(|mut slot| {
        if slot.iter().all(|byte| *byte == 0) {
            let key = initialize(&mut slot, binding)?;
            if fs::lseek(fd, 0, 0) != Ok(0) || fs::write(fd, slot.as_ref()) != Ok(512)
                || fs::file_sync(fd).is_err() {
                return Err(Failure::Storage);
            }
            Ok(key)
        } else {
            decode(&slot, binding)
        }
    });
    fs::close(fd).map_err(|_| Failure::Storage)?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_and_fail_closed() {
        let binding = "a".repeat(64);
        let mut slot = Zeroizing::new([0; 512]);
        assert!(decode(&slot, &binding).is_err());
        let first = initialize(&mut slot, &binding).unwrap();
        let second = initialize(&mut Zeroizing::new([0; 512]), &binding).unwrap();
        assert_ne!(fingerprint(&first), fingerprint(&second));
        assert_eq!(fingerprint(&first), fingerprint(&decode(&slot, &binding).unwrap()));
        assert!(decode(&slot, &"b".repeat(64)).is_err());
        assert!(initialize(&mut slot, &binding).is_err());
        for index in [0, 8, 72, 104, 511] {
            slot[index] ^= 1;
            assert!(decode(&slot, &binding).is_err());
            assert!(initialize(&mut slot, &binding).is_err());
            slot[index] ^= 1;
        }
    }
}
