use ring::rand::{SecureRandom, SystemRandom};
use std::sync::{Arc, Barrier};
use std::time::Duration;

#[cfg(target_os = "sunlightos")]
use ssh_russh::{init_provider_guard, rng02_unavailable};

fn concurrent_entropy(rng: &SystemRandom) {
    const WORKERS: usize = 4;
    const REQUESTS: usize = 16;
    let barrier = Barrier::new(WORKERS);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                barrier.wait();
                for _ in 0..REQUESTS {
                    let mut sample = [0u8; 33];
                    rng.fill(&mut sample).unwrap();
                    getrandom02::getrandom(&mut sample).unwrap();
                    getrandom04::fill(&mut sample).unwrap();
                    #[cfg(target_os = "sunlightos")]
                    sunlight_libc::secret_store::wipe(&mut sample);
                }
            });
        }
    });
    println!(
        "[SSH1F] entropy workers={WORKERS} requests_per_path={} joined={WORKERS}",
        WORKERS * REQUESTS
    );
}

#[cfg(target_os = "sunlightos")]
fn unavailable(rng: &SystemRandom) {
    assert_eq!(init_provider_guard(), Err(rng02_unavailable()));
    let mut sample = [0xa5; 33];
    assert_eq!(
        getrandom02::getrandom(&mut sample),
        Err(rng02_unavailable())
    );
    assert_eq!(sample, [0; 33]);
    sample.fill(0xa5);
    assert_eq!(
        getrandom04::fill(&mut sample),
        Err(getrandom04::Error::new_custom(0))
    );
    assert_eq!(sample, [0; 33]);
    sample.fill(0xa5);
    assert!(rng.fill(&mut sample).is_err());
    assert_eq!(sample, [0; 33]);
    rng.fill(&mut []).unwrap();
    getrandom04::fill(&mut []).unwrap();
    println!("[SSH1F] entropy unavailable: both backends and ring fail closed PASS");
}

fn provider_roundtrip(rng: &SystemRandom) {
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};

    let mut key_bytes = [0; 32];
    rng.fill(&mut key_bytes).unwrap();
    let key = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key_bytes).unwrap());
    #[cfg(target_os = "sunlightos")]
    sunlight_libc::secret_store::wipe(&mut key_bytes);
    let mut nonce = [0; 12];
    rng.fill(&mut nonce).unwrap();
    let mut packet = b"disposable".to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::empty(),
        &mut packet,
    )
    .unwrap();
    let mut corrupt = packet.clone();
    corrupt[0] ^= 1;
    assert!(key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut corrupt
        )
        .is_err());
    assert_eq!(
        key.open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut packet
        )
        .unwrap(),
        b"disposable"
    );
    println!("[SSH1F] ring AEAD roundtrip and invalid tag rejection PASS");
}

#[cfg(target_os = "sunlightos")]
fn allocation_contract() {
    use sunlight_libc::mman::*;
    const QUOTA: usize = 1024 * 1024;
    assert!(sl_secure_alloc(0).is_null());
    assert!(sl_secure_alloc(QUOTA + 1).is_null());
    let base = sl_secure_alloc(QUOTA);
    assert!(!base.is_null());
    assert!(unsafe { std::slice::from_raw_parts(base, QUOTA) }
        .iter()
        .all(|byte| *byte == 0));
    assert!(sl_secure_alloc(1).is_null());
    assert!(munmap(base, 4096).is_err());
    assert_eq!(
        unsafe { c_mprotect(base, QUOTA, (PROT_READ | PROT_EXEC) as i32) },
        -1
    );
    assert!(mmap(
        base,
        4096,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED,
        -1,
        0
    )
    .is_err());
    assert_eq!(sl_secure_unmap(base, QUOTA), 0);
    let again = sl_secure_alloc(QUOTA);
    assert!(!again.is_null());
    assert_eq!(sl_secure_unmap(again, QUOTA), 0);
    println!("[SSH1F] locked allocation: quota, protection and release PASS");
}

struct RejectKeys;

impl russh::client::Handler for RejectKeys {
    type Error = russh::Error;
}

fn main() {
    let rng = SystemRandom::new();
    #[cfg(target_os = "sunlightos")]
    if std::env::args().any(|arg| arg == "--rand-unavailable") {
        unavailable(&rng);
        return;
    }
    #[cfg(target_os = "sunlightos")]
    init_provider_guard().expect("secure entropy required before provider C code");
    concurrent_entropy(&rng);
    provider_roundtrip(&rng);

    let mut data = russh::CryptoVec::from_slice(b"disposable");
    data.resize(8193);
    assert_eq!(&data[..10], b"disposable");
    assert!(data[10..].iter().all(|byte| *byte == 0));
    data.clear();
    data.resize(10);
    assert!(data.iter().all(|byte| *byte == 0));
    drop(data);
    #[cfg(target_os = "sunlightos")]
    allocation_contract();

    let config = russh::client::Config {
        inactivity_timeout: Some(Duration::from_secs(1)),
        ..Default::default()
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let eof = tokio::io::join(tokio::io::empty(), tokio::io::sink());
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            russh::client::connect_stream(Arc::new(config), eof, RejectKeys),
        )
        .await;
        assert!(matches!(result, Ok(Err(russh::Error::Disconnect))));
    });
    drop(runtime);
    #[cfg(target_os = "sunlightos")]
    allocation_contract();
    println!("[SSH1F] configuration, stream EOF, current-thread shutdown PASS");
}
