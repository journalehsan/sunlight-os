use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use sha2::{Digest, Sha256};
use webpki_root_certs::TLS_SERVER_ROOT_CERTS as ROOTS;
use x509_cert::{
    der::{Decode, DecodePem, Encode},
    ext::pkix::{BasicConstraints, KeyUsage, SubjectAltName},
    Certificate,
};

pub const LIMIT: usize = 256 * 1024;
pub struct Entry {
    pub fields: [String; 5],
    pub details: Vec<String>,
    pub installed: bool,
}
impl Entry {
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        let cert = Certificate::from_der(bytes)
            .map_err(|_| "Malformed or unsupported X.509 certificate")?;
        let installed = ROOTS.iter().any(|root| root.as_ref() == bytes);
        let body = cert.tbs_certificate;
        let mut details = vec![
            format!("Serial: {}", body.serial_number),
            format!("Valid from: {}", body.validity.not_before),
            format!("SHA-256: {:X}", Sha256::digest(bytes)),
        ];
        let invalid = "Malformed certificate extensions";
        let ca = body
            .get::<BasicConstraints>()
            .map_err(|_| invalid)?
            .is_some_and(|(_, constraints)| constraints.ca);
        details.push(format!("CA: {ca}"));
        if let Some((_, usage)) = body.get::<KeyUsage>().map_err(|_| invalid)? {
            details.push(format!("Key usage: {:?}", usage.0));
        }
        if let Some((_, names)) = body.get::<SubjectAltName>().map_err(|_| invalid)? {
            for name in names.0 {
                details.push(format!("SAN: {name:?}"));
            }
        }
        Ok(Self {
            fields: [
                body.subject.to_string(),
                body.issuer.to_string(),
                body.validity.not_after.to_string(),
                if installed { "Mozilla" } else { "File" }.into(),
                if installed {
                    "System anchor"
                } else {
                    "Unverified"
                }
                .into(),
            ],
            details,
            installed,
        })
    }
}
pub fn roots() -> Result<Vec<Entry>, &'static str> {
    ROOTS
        .iter()
        .map(|root| Entry::parse(root.as_ref()))
        .collect()
}
pub fn file(input: &[u8]) -> Result<Vec<Entry>, &'static str> {
    if input.is_empty() || input.len() > LIMIT {
        return Err("Empty file or larger than 256 KiB");
    }
    if input[0] == 0x30 {
        return Ok(vec![Entry::parse(input)?]);
    }
    let invalid = "Expected only PEM CERTIFICATE blocks or one DER certificate";
    let mut remaining = core::str::from_utf8(input)
        .map_err(|_| invalid)?
        .trim_ascii();
    let mut result = Vec::new();
    let mut seen = Vec::new();
    const END: &str = "-----END CERTIFICATE-----";
    while !remaining.is_empty() {
        if !remaining.starts_with("-----BEGIN CERTIFICATE-----") {
            return Err(invalid);
        }
        if result.len() >= 128 {
            return Err("More than 128 certificates");
        }
        let end = remaining.find(END).ok_or(invalid)? + END.len();
        let certificate = Certificate::from_pem(&remaining[..end]).map_err(|_| invalid)?;
        let der = certificate.to_der().map_err(|_| invalid)?;
        let mut entry = Entry::parse(&der)?;
        if let Some(index) = seen.iter().position(|prior| prior == &der) {
            entry.details.push(format!(
                "Duplicate of certificate {} in this file",
                index + 1
            ));
        }
        seen.push(der);
        result.push(entry);
        remaining = remaining[end..].trim_ascii();
    }
    if result.is_empty() {
        return Err(invalid);
    }
    Ok(result)
}
pub const HEADERS: [&str; 5] = ["Subject", "Issuer", "Expires", "Source", "Trust"];
pub fn details(entry: &Entry, tab: usize) -> Vec<String> {
    match tab {
        0 => HEADERS
            .iter()
            .zip(&entry.fields)
            .map(|(label, value)| format!("{label}: {value}"))
            .chain(
                entry
                    .details
                    .iter()
                    .filter(|line| line.starts_with("Valid from"))
                    .cloned(),
            )
            .collect(),
        1 => entry.details.clone(),
        _ if entry.installed => vec![
            entry.fields[0].clone(),
            "Exact match: system HTTPS trust anchor (Mozilla 1.0.12).".into(),
            "Website identity and validity are checked at connection time.".into(),
        ],
        _ => vec![
            entry.fields[0].clone(),
            format!("Issuer: {}", entry.fields[1]),
            "Unverified: no validated path. File order does not prove a chain.".into(),
        ],
    }
}
pub fn rows(entries: &[Entry], query: &str, sort: Option<usize>, reverse: bool) -> Vec<usize> {
    let query = query.to_lowercase();
    let mut rows: Vec<usize> = (0..entries.len())
        .filter(|index| {
            entries[*index]
                .fields
                .iter()
                .any(|field| field.to_lowercase().contains(&query))
        })
        .collect();
    if let Some(column) = sort {
        rows.sort_by_key(|index| &entries[*index].fields[column]);
        if reverse {
            rows.reverse()
        }
    }

    rows
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distribution() {
        let all = roots().unwrap();
        assert!(all.len() > 100);
        assert!(all.iter().all(|entry| entry.installed));
    }
    #[test]
    fn read_only_bundle() {
        let pem = include_bytes!("../../sunlight-tls/tests/chain.pem");
        let entries = file(pem).unwrap();
        assert_eq!(entries.len(), 4);
        let repeated = file(&[&pem[..], &pem[..]].concat()).unwrap();
        assert!(repeated[4]
            .details
            .last()
            .unwrap()
            .contains("Duplicate of certificate 1 "));
        assert!(entries.iter().all(|entry| !entry.installed));
        assert!(entries[2]
            .details
            .iter()
            .any(|line| line.contains("service.test")));
        assert!(file(ROOTS[0].as_ref()).unwrap()[0].installed);
        assert!(file(&[&pem[..], b"-----BEGIN PRIVATE KEY-----"].concat()).is_err());
        assert!(file(&pem[..100]).is_err());
        assert!(file(&ROOTS[0].as_ref()[..100]).is_err());
        assert!(file(&[ROOTS[0].as_ref(), b"x"].concat()).is_err());
    }
}
