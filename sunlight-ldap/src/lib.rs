use ldap3::{LdapConn, LdapConnSettings, Scope, SearchEntry};
use rustls::{ClientConfig, RootCertStore};
use serde::Deserialize;
use std::{
    fs, io,
    net::ToSocketAddrs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use thiserror::Error;
use zeroize::Zeroizing;

pub const DEFAULT_CONFIG: &str = "/etc/sunlight/identity/ldap.conf";
pub const DEFAULT_SECRET_SOCKET: &str = "/tmp/sunlight/kv.sock";
pub const SECRET_REF: &str = "secret://ldap/service-account";

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub ldap: LdapSection,
    pub server: ServerSection,
    pub bind: BindSection,
    pub user: UserSection,
    pub tls: TlsSection,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LdapSection {
    pub enabled: bool,
    pub provider: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct ServerSection {
    pub host: String,
    pub port: u16,
    pub timeout: u64,
    pub base_dn: String,
    pub domain: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct BindSection {
    pub username: String,
    pub credential_ref: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct UserSection {
    pub search_base: String,
    pub username_attribute: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct TlsSection {
    pub mode: String,
    pub verify_server: bool,
    pub ca_certificates: Vec<PathBuf>,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("configuration: {0}")]
    Configuration(String),
    #[error("certificate: {0}")]
    Certificate(String),
    #[error("secret manager: {0}")]
    Secret(String),
    #[error("dns: {0}")]
    Dns(String),
    #[error("ldap: {0}")]
    Ldap(String),
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("user not found")]
    UserNotFound,
    #[error("io: {0}")]
    Io(#[from] io::Error),
}

pub trait SecretStore {
    fn get(&self, reference: &str) -> Result<Zeroizing<String>, Error>;
    fn put(&self, reference: &str, value: &str) -> Result<(), Error>;
}

pub fn load_config(path: &Path) -> Result<Config, Error> {
    let text = fs::read_to_string(path)?;
    let config: Config =
        toml::from_str(&text).map_err(|e| Error::Configuration(format!("invalid TOML: {e}")))?;
    validate_config(&config)?;
    Ok(config)
}

pub fn validate_config(config: &Config) -> Result<(), Error> {
    if !config.ldap.enabled || config.ldap.provider != "active_directory" {
        return Err(Error::Configuration(
            "LDAP provider must be enabled as active_directory".into(),
        ));
    }
    if config.server.host.is_empty() || config.server.port != 636 || config.server.timeout == 0 {
        return Err(Error::Configuration(
            "server host, LDAPS port 636, and timeout are required".into(),
        ));
    }
    if config.server.base_dn.is_empty() || config.server.domain.is_empty() {
        return Err(Error::Configuration(
            "base_dn and domain are required".into(),
        ));
    }
    if config.bind.username.is_empty() || config.bind.credential_ref != SECRET_REF {
        return Err(Error::Configuration(
            "bind username and the fixed service credential reference are required".into(),
        ));
    }
    if config.user.search_base.is_empty() || config.user.username_attribute != "sAMAccountName" {
        return Err(Error::Configuration(
            "user search base and sAMAccountName are required".into(),
        ));
    }
    if config.tls.mode != "ldaps"
        || !config.tls.verify_server
        || config.tls.ca_certificates.is_empty()
    {
        return Err(Error::Configuration(
            "LDAPS with certificate verification and at least one CA file is required".into(),
        ));
    }
    for path in &config.tls.ca_certificates {
        if !path.is_file() {
            return Err(Error::Configuration(format!(
                "CA file does not exist: {}",
                path.display()
            )));
        }
        let metadata = fs::metadata(path)?;
        if metadata.len() > 1024 * 1024 {
            return Err(Error::Configuration(format!(
                "CA file is too large: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

pub fn config_permissions(path: &Path) -> Result<(), Error> {
    let metadata = fs::metadata(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let current_uid = unsafe { libc::geteuid() } as u32;
        if (metadata.uid() != 0 && metadata.uid() != current_uid) || metadata.mode() & 0o077 != 0 {
            return Err(Error::Configuration(
                "configuration must be owned by root or the invoking user and mode 0600".into(),
            ));
        }
    }
    Ok(())
}

fn tls_config(config: &Config) -> Result<Arc<ClientConfig>, Error> {
    let mut roots = RootCertStore::empty();
    for path in &config.tls.ca_certificates {
        let bytes = fs::read(path)?;
        let mut reader = io::BufReader::new(bytes.as_slice());
        let certs = rustls_pemfile::certs(&mut reader)
            .map_err(|e| Error::Certificate(format!("{}: {e}", path.display())))?;
        if certs.is_empty() {
            return Err(Error::Certificate(format!(
                "no PEM certificates in {}",
                path.display()
            )));
        }
        for cert in certs {
            roots
                .add(&rustls::Certificate(cert))
                .map_err(|e| Error::Certificate(format!("{}: {e}", path.display())))?;
        }
    }
    Ok(Arc::new(
        ClientConfig::builder()
            .with_safe_defaults()
            .with_root_certificates(roots)
            .with_no_client_auth(),
    ))
}

pub fn escape_filter_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'*' => out.push_str("\\2a"),
            b'(' => out.push_str("\\28"),
            b')' => out.push_str("\\29"),
            b'\\' => out.push_str("\\5c"),
            0 => out.push_str("\\00"),
            _ => out.push(byte as char),
        }
    }
    out
}

pub struct LdapProvider<S> {
    config: Config,
    secrets: S,
}
impl<S: SecretStore> LdapProvider<S> {
    pub fn new(config: Config, secrets: S) -> Result<Self, Error> {
        validate_config(&config)?;
        Ok(Self { config, secrets })
    }

    fn connect(&self) -> Result<LdapConn, Error> {
        let address = format!("{}:{}", self.config.server.host, self.config.server.port);
        address
            .to_socket_addrs()
            .map_err(|e| Error::Dns(e.to_string()))?
            .next()
            .ok_or_else(|| Error::Dns("no addresses returned".into()))?;
        let settings = LdapConnSettings::new()
            .set_conn_timeout(Duration::from_secs(self.config.server.timeout))
            .set_config(tls_config(&self.config)?);
        LdapConn::with_settings(
            settings,
            &format!(
                "ldaps://{}:{}",
                self.config.server.host, self.config.server.port
            ),
        )
        .map_err(|e| Error::Ldap(e.to_string()))
    }

    pub fn test_connection(&self) -> Result<(), Error> {
        let mut ldap = self.connect()?;
        let password = self.secrets.get(&self.config.bind.credential_ref)?;
        ldap.simple_bind(&self.config.bind.username, &password)
            .map_err(|e| Error::Ldap(e.to_string()))?
            .success()
            .map_err(|e| Error::Ldap(e.to_string()))?;
        ldap.search(
            &self.config.user.search_base,
            Scope::Base,
            "(objectClass=*)",
            vec!["distinguishedName"],
        )
        .map_err(|e| Error::Ldap(e.to_string()))?
        .success()
        .map_err(|e| Error::Ldap(e.to_string()))?;
        Ok(())
    }

    pub fn authenticate(&self, username: &str, password: &str) -> Result<String, Error> {
        if username.is_empty() || username.len() > 256 || password.is_empty() {
            return Err(Error::InvalidCredentials);
        }
        let service_password = self.secrets.get(&self.config.bind.credential_ref)?;
        let mut ldap = self.connect()?;
        ldap.simple_bind(&self.config.bind.username, &service_password)
            .map_err(|e| Error::Ldap(e.to_string()))?
            .success()
            .map_err(|e| Error::Ldap(e.to_string()))?;
        let filter = format!(
            "({}={})",
            self.config.user.username_attribute,
            escape_filter_value(username)
        );
        let (entries, _) = ldap
            .search(
                &self.config.user.search_base,
                Scope::Subtree,
                &filter,
                vec!["distinguishedName", "sAMAccountName"],
            )
            .map_err(|e| Error::Ldap(e.to_string()))?
            .success()
            .map_err(|e| Error::Ldap(e.to_string()))?;
        let entry = entries.into_iter().next().ok_or(Error::UserNotFound)?;
        let user = SearchEntry::construct(entry);
        let dn = user.dn;
        let mut user_ldap = self.connect()?;
        match user_ldap
            .simple_bind(&dn, password)
            .map_err(|e| Error::Ldap(e.to_string()))?
            .success()
        {
            Ok(_) => Ok(dn),
            Err(ldap3::result::LdapError::LdapResult { result }) if result.rc == 49 => {
                Err(Error::InvalidCredentials)
            }
            Err(e) => Err(Error::Ldap(e.to_string())),
        }
    }
}

pub struct KvSecretStore {
    socket: PathBuf,
}
impl KvSecretStore {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }
}
impl Default for KvSecretStore {
    fn default() -> Self {
        Self::new(
            std::env::var("SUNLIGHT_KV_SOCKET").unwrap_or_else(|_| DEFAULT_SECRET_SOCKET.into()),
        )
    }
}
impl SecretStore for KvSecretStore {
    fn get(&self, reference: &str) -> Result<Zeroizing<String>, Error> {
        kv_call(
            &self.socket,
            sunlight_kv::ipc::Request::KV_GET {
                key: vault_key(reference)?,
            },
        )
        .and_then(|r| match r {
            sunlight_kv::ipc::Response::VALUE(v) => String::from_utf8(v)
                .map(Zeroizing::new)
                .map_err(|_| Error::Secret("stored secret is not UTF-8".into())),
            sunlight_kv::ipc::Response::NOT_FOUND => {
                Err(Error::Secret("credential is not provisioned".into()))
            }
            sunlight_kv::ipc::Response::PERMISSION_DENIED => {
                Err(Error::Secret("secret manager denied access".into()))
            }
            sunlight_kv::ipc::Response::ERROR(e) => Err(Error::Secret(e)),
            _ => Err(Error::Secret("unexpected secret manager response".into())),
        })
    }
    fn put(&self, reference: &str, value: &str) -> Result<(), Error> {
        match kv_call(
            &self.socket,
            sunlight_kv::ipc::Request::KV_PUT {
                key: vault_key(reference)?,
                value: value.as_bytes().to_vec(),
            },
        )? {
            sunlight_kv::ipc::Response::OK => Ok(()),
            sunlight_kv::ipc::Response::PERMISSION_DENIED => {
                Err(Error::Secret("secret manager denied access".into()))
            }
            sunlight_kv::ipc::Response::ERROR(e) => Err(Error::Secret(e)),
            _ => Err(Error::Secret("unexpected secret manager response".into())),
        }
    }
}

fn vault_key(reference: &str) -> Result<String, Error> {
    reference
        .strip_prefix("secret://")
        .filter(|s| !s.is_empty() && !s.contains("..") && !s.contains('\0'))
        .map(|s| format!("vault:{s}"))
        .ok_or_else(|| Error::Secret("invalid credential reference".into()))
}
fn kv_call(
    socket: &Path,
    request: sunlight_kv::ipc::Request,
) -> Result<sunlight_kv::ipc::Response, Error> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(socket)
        .map_err(|e| Error::Secret(format!("cannot connect to secret manager: {e}")))?;
    let bytes = bincode::serialize(&request).map_err(|e| Error::Secret(e.to_string()))?;
    stream
        .write_all(&(bytes.len() as u32).to_le_bytes())
        .map_err(|e| Error::Secret(e.to_string()))?;
    stream
        .write_all(&bytes)
        .map_err(|e| Error::Secret(e.to_string()))?;
    let mut len = [0; 4];
    stream
        .read_exact(&mut len)
        .map_err(|e| Error::Secret(e.to_string()))?;
    let mut body = vec![0; u32::from_le_bytes(len) as usize];
    stream
        .read_exact(&mut body)
        .map_err(|e| Error::Secret(e.to_string()))?;
    bincode::deserialize(&body).map_err(|e| Error::Secret(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escapes_filters() {
        assert_eq!(escape_filter_value("a*(b)\\"), "a\\2a\\28b\\29\\5c");
    }
}
