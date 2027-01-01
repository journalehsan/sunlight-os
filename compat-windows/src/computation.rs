//! Closed qualification set. The runtime never interprets a caller's ID as a grant.
use crate::fixture;
use sha2::{Digest, Sha256};

pub struct Package {
    pub folder: &'static str,
    pub manifest: &'static [u8],
    pub entry: &'static str,
    pub status: u8,
}

pub const PACKAGES: [Package; 4] = [
    Package {
        folder: "Compute41.sunapp",
        manifest: include_bytes!("../../fixtures/windows/Compute41.sunapp/Manifest.toml"),
        entry: "compute41.exe",
        status: 41,
    },
    Package {
        folder: "Compute43.sunapp",
        manifest: include_bytes!("../../fixtures/windows/Compute43.sunapp/Manifest.toml"),
        entry: "compute43.exe",
        status: 43,
    },
    Package {
        folder: "Managed51.sunapp",
        manifest: include_bytes!("../../fixtures/windows/Managed51.sunapp/Manifest.toml"),
        entry: "managed51.exe",
        status: 51,
    },
    Package {
        folder: "Managed53.sunapp",
        manifest: include_bytes!("../../fixtures/windows/Managed53.sunapp/Manifest.toml"),
        entry: "managed53.exe",
        status: 53,
    },
];

// Win64 entry(callback, context). Reserve shadow space, pass context and
// the package-specific marker, call the runtime and return its status.
const CALLBACK: [u8; 20] = [
    0x53, 0x48, 0x89, 0xcb, 0x48, 0x89, 0xd1, 0xb2, 0, 0x48, 0x83, 0xec, 0x20, 0xff, 0xd3, 0x48,
    0x83, 0xc4, 0x20, 0x5b,
];

impl Package {
    pub fn managed(&self) -> bool {
        matches!(self.status, 51 | 53)
    }

    pub fn image(&self) -> [u8; fixture::SIZE] {
        let mut bytes = fixture::build();
        if self.managed() {
            bytes[512..532].copy_from_slice(&CALLBACK);
            bytes[520] = self.status;
            bytes[532] = 0xc3;
            bytes[0x190] = 21; // .text VirtualSize
        } else {
            bytes[513] = self.status;
        }
        bytes
    }

    pub fn verify(&self, manifest: &[u8], image: &[u8]) -> Option<[u64; 4]> {
        if manifest != self.manifest || image != self.image() {
            return None;
        }
        let digest = Sha256::new()
            .chain_update(b"sunapp-compute-v1\0")
            .chain_update(Sha256::digest(manifest))
            .chain_update(Sha256::digest(image))
            .finalize();
        Some(core::array::from_fn(|i| {
            u64::from_le_bytes(digest[i * 8..][..8].try_into().unwrap())
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_package_only() {
        let [a, b, _, _] = PACKAGES;
        assert_ne!(
            a.verify(a.manifest, &a.image()).unwrap(),
            b.verify(b.manifest, &b.image()).unwrap()
        );
        for p in PACKAGES {
            let image = p.image();
            assert_eq!(
                crate::preflight::Image::parse(&image)
                    .unwrap()
                    .imports(|_, _, _| ())
                    .unwrap(),
                0
            );
            assert!(crate::pe::parse(&image).is_err());
            assert!(p.verify(&p.manifest[1..], &image).is_none());
            for i in 0..image.len() {
                let mut changed = image;
                changed[i] ^= 1;
                assert!(p.verify(p.manifest, &changed).is_none());
            }
        }
    }
}
