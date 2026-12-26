use rustls::{
    client::{danger::ServerCertVerifier, WebPkiServerVerifier},
    pki_types::{pem::PemObject, CertificateDer, UnixTime},
    RootCertStore,
};
use std::{sync::Arc, time::Duration};

#[test]
fn distribution_identity() {
    let anchors = webpki_roots::TLS_SERVER_ROOTS;
    let certs = webpki_root_certs::TLS_SERVER_ROOT_CERTS;
    assert_eq!(anchors.len(), certs.len());
    for (anchor, der) in anchors.iter().zip(certs) {
        let parsed = webpki::anchor_from_trusted_cert(der).unwrap();
        assert_eq!(anchor.subject, parsed.subject);
        assert_eq!(
            anchor.subject_public_key_info,
            parsed.subject_public_key_info
        );
        if parsed.name_constraints.is_some() {
            assert_eq!(anchor.name_constraints, parsed.name_constraints);
        }
    }
}

#[test]
fn server_policy() {
    let chain: Vec<_> = CertificateDer::pem_slice_iter(include_bytes!("chain.pem"))
        .collect::<Result<_, _>>()
        .unwrap();
    let verify = |root: usize, host: &'static str, intermediates: &[CertificateDer], time| {
        let mut roots = RootCertStore::empty();
        roots.add(chain[root].clone()).unwrap();
        let verifier = WebPkiServerVerifier::builder_with_provider(
            Arc::new(roots),
            Arc::new(rustls_rustcrypto::provider()),
        )
        .build()
        .unwrap();
        verifier.verify_server_cert(
            &chain[2],
            intermediates,
            &host.try_into().unwrap(),
            &[],
            UnixTime::since_unix_epoch(Duration::from_secs(time)),
        )
    };
    let valid = 1_800_000_000;
    let path = &chain[1..2];
    verify(0, "service.test", path, valid).unwrap();
    for (root, host, issuer, time, reason) in [
        (0, "wrong.test", path, valid, "NotValidForName"),
        (0, "service.test", path, 2_000_000_000, "Expired"),
        (3, "service.test", path, valid, "UnknownIssuer"),
        (0, "service.test", &[][..], valid, "UnknownIssuer"),
    ] {
        let error = verify(root, host, issuer, time).unwrap_err();
        assert!(format!("{error:?}").contains(reason), "{error:?}");
    }
}
