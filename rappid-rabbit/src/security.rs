//! Browser-owned security contracts for Rapid Rabbit.
//!
//! This module is deliberately policy-only.  It does not grant network,
//! filesystem, IPC, or operating-system authority.  Callers must enforce the
//! returned decisions at the existing browser/fetch/service boundaries.

use alloc::{format, string::String};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Http {
        scheme: Scheme,
        host: String,
        port: u16,
    },
    Opaque(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Https,
}

impl Scheme {
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }

    pub const fn is_secure(self) -> bool {
        matches!(self, Self::Https)
    }
}

impl Origin {
    pub fn parse(url: &str, opaque_id: u64) -> Result<Self, SecurityError> {
        let (scheme, rest) = if let Some(rest) = strip_scheme(url, "http") {
            (Scheme::Http, rest)
        } else if let Some(rest) = strip_scheme(url, "https") {
            (Scheme::Https, rest)
        } else {
            if let Some(colon) = url.find(':') {
                let scheme = &url[..colon].to_ascii_lowercase();
                if !matches!(
                    scheme.as_str(),
                    "file" | "data" | "blob" | "about" | "sunlight"
                ) {
                    return Err(SecurityError::UnsupportedScheme);
                }
            }
            return Ok(Self::Opaque(opaque_id));
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.is_empty() || authority.contains('@') {
            return Err(SecurityError::InvalidUrl);
        }
        let (host, explicit_port) = parse_authority(authority)?;
        let port = explicit_port.unwrap_or_else(|| scheme.default_port());
        Ok(Self::Http { scheme, host, port })
    }

    pub fn from_special(
        url: &str,
        creator: Option<&Origin>,
        opaque_id: u64,
    ) -> Result<Self, SecurityError> {
        let lower = url.to_ascii_lowercase();
        if lower.starts_with("blob:") {
            let inner = &url[5..];
            if let Ok(origin) = Self::parse(inner, opaque_id) {
                return Ok(origin);
            }
        }
        if lower == "about:blank" || lower == "about:srcdoc" {
            return Ok(creator.cloned().unwrap_or(Self::Opaque(opaque_id)));
        }
        Self::parse(url, opaque_id)
    }

    pub fn is_secure(&self) -> bool {
        matches!(self, Self::Http { scheme, .. } if scheme.is_secure())
    }

    pub fn serialize(&self) -> String {
        match self {
            Self::Opaque(id) => format!("opaque-{id}"),
            Self::Http { scheme, host, port } => {
                let name = if *scheme == Scheme::Http {
                    "http"
                } else {
                    "https"
                };
                if host.contains(':') {
                    format!("{name}://[{host}]:{port}")
                } else {
                    format!("{name}://{host}:{port}")
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecurityError {
    InvalidUrl,
    UnsupportedScheme,
    InvalidHost,
    InvalidPort,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSecurityContext {
    pub document_id: u64,
    pub navigation_id: u64,
    pub profile_id: u64,
    pub origin: Origin,
    pub secure_context: bool,
    pub storage: StorageKey,
    pub permissions: PermissionState,
    pub request_authority: RequestAuthority,
    pub budgets: ResourceBudget,
}

impl DocumentSecurityContext {
    pub fn new(document_id: u64, navigation_id: u64, profile_id: u64, origin: Origin) -> Self {
        let secure_context = origin.is_secure();
        Self {
            document_id,
            navigation_id,
            profile_id,
            storage: StorageKey {
                profile_id,
                origin: origin.clone(),
            },
            origin,
            secure_context,
            permissions: PermissionState::default(),
            request_authority: RequestAuthority::SameOriginOnly,
            budgets: ResourceBudget::default(),
        }
    }

    pub fn is_current(&self, document_id: u64, navigation_id: u64) -> bool {
        self.document_id == document_id && self.navigation_id == navigation_id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageKey {
    pub profile_id: u64,
    pub origin: Origin,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PermissionState {
    pub clipboard: bool,
    pub downloads: bool,
    pub external_protocols: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestAuthority {
    SameOriginOnly,
    BrowserNavigation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceBudget {
    pub max_document_bytes: usize,
    pub max_redirects: u8,
    pub max_concurrent_requests: u8,
    pub max_dom_nodes: usize,
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            max_document_bytes: 8 * 1024 * 1024,
            max_redirects: 10,
            max_concurrent_requests: 8,
            max_dom_nodes: 100_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestMode {
    Navigate,
    SameOrigin,
    Cors,
    NoCors,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkDecision {
    AllowRequest,
    AllowResponse,
    OpaqueResponse,
    Deny,
}

pub fn authorize_request(
    context: &DocumentSecurityContext,
    target: &Origin,
    mode: RequestMode,
    allow_origin: Option<&str>,
    credentials: bool,
) -> NetworkDecision {
    let same_origin = context.origin == *target;
    if matches!(mode, RequestMode::Navigate) {
        return NetworkDecision::AllowRequest;
    }
    if same_origin {
        return NetworkDecision::AllowResponse;
    }
    match mode {
        RequestMode::NoCors => NetworkDecision::OpaqueResponse,
        RequestMode::Cors => {
            let Some(value) = allow_origin.map(str::trim) else {
                return NetworkDecision::Deny;
            };
            if credentials && value == "*" {
                return NetworkDecision::Deny;
            }
            if value == "*" || value == context.origin.serialize() {
                NetworkDecision::AllowResponse
            } else {
                NetworkDecision::Deny
            }
        }
        RequestMode::SameOrigin => NetworkDecision::Deny,
        RequestMode::Navigate => NetworkDecision::AllowRequest,
    }
}

pub fn redirect_allowed(
    context: &DocumentSecurityContext,
    target: &Origin,
    mode: RequestMode,
) -> bool {
    matches!(mode, RequestMode::Navigate) || context.origin == *target
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebCapability {
    Clipboard,
    FilePicker,
    Downloads,
    Camera,
    Microphone,
    Location,
    Notifications,
    Fullscreen,
    ExternalProtocol,
    NativeFilesystem,
    ProcessExecution,
    RawIpc,
    Uac,
}

pub fn capability_allowed(context: &DocumentSecurityContext, capability: WebCapability) -> bool {
    match capability {
        WebCapability::Clipboard => context.permissions.clipboard && context.secure_context,
        WebCapability::Downloads => context.permissions.downloads,
        WebCapability::ExternalProtocol => context.permissions.external_protocols,
        WebCapability::FilePicker
        | WebCapability::Camera
        | WebCapability::Microphone
        | WebCapability::Location
        | WebCapability::Notifications
        | WebCapability::Fullscreen
        | WebCapability::NativeFilesystem
        | WebCapability::ProcessExecution
        | WebCapability::RawIpc
        | WebCapability::Uac => false,
    }
}

fn strip_scheme<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    let prefix = format!("{scheme}://");
    url.get(..prefix.len())
        .filter(|value| value.eq_ignore_ascii_case(&prefix))
        .map(|_| &url[prefix.len()..])
}

fn parse_authority(authority: &str) -> Result<(String, Option<u16>), SecurityError> {
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']').ok_or(SecurityError::InvalidHost)?;
        let host = &authority[1..end];
        let rest = &authority[end + 1..];
        let port = if rest.is_empty() {
            None
        } else {
            Some(
                rest.strip_prefix(':')
                    .ok_or(SecurityError::InvalidPort)?
                    .parse::<u16>()
                    .map_err(|_| SecurityError::InvalidPort)?,
            )
        };
        (host, port)
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if port.is_empty() {
            return Err(SecurityError::InvalidPort);
        }
        (
            host,
            Some(port.parse().map_err(|_| SecurityError::InvalidPort)?),
        )
    } else {
        (authority, None)
    };
    if host.is_empty()
        || !host.is_ascii()
        || host.bytes().any(|b| b.is_ascii_whitespace() || b == b'\\')
    {
        return Err(SecurityError::InvalidHost);
    }
    Ok((host.to_ascii_lowercase(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_origin_normalizes_scheme_host_and_default_port() {
        let a = Origin::parse("HTTP://Example.COM", 1).unwrap();
        let b = Origin::parse("http://example.com:80/path", 2).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.serialize(), "http://example.com:80");
    }

    #[test]
    fn bracketed_ipv6_authorities_are_canonicalized() {
        let origin = Origin::parse("HTTPS://[::1]:443/path", 1).unwrap();
        assert_eq!(origin.serialize(), "https://[::1]:443");
    }

    #[test]
    fn opaque_origins_are_unique_even_when_serialized_differently() {
        let a = Origin::parse("data:text/html,one", 7).unwrap();
        let b = Origin::parse("data:text/html,two", 8).unwrap();
        assert_ne!(a, b);
        assert_ne!(a.serialize(), b.serialize());
    }

    #[test]
    fn unsupported_external_schemes_fail_closed() {
        assert_eq!(
            Origin::parse("sunlight-service://secret", 1),
            Err(SecurityError::UnsupportedScheme)
        );
    }

    #[test]
    fn same_origin_and_cors_response_rules_fail_closed() {
        let context =
            DocumentSecurityContext::new(1, 2, 3, Origin::parse("https://a.test/", 1).unwrap());
        let same = Origin::parse("https://a.test:443/x", 2).unwrap();
        let other = Origin::parse("https://b.test/", 3).unwrap();
        assert_eq!(
            authorize_request(&context, &same, RequestMode::Cors, None, false),
            NetworkDecision::AllowResponse
        );
        assert_eq!(
            authorize_request(&context, &other, RequestMode::Cors, None, false),
            NetworkDecision::Deny
        );
        assert_eq!(
            authorize_request(&context, &other, RequestMode::Cors, Some("*"), true),
            NetworkDecision::Deny
        );
        assert_eq!(
            authorize_request(&context, &other, RequestMode::NoCors, None, false),
            NetworkDecision::OpaqueResponse
        );
    }

    #[test]
    fn redirects_recheck_origin_and_stale_context_is_rejected() {
        let context =
            DocumentSecurityContext::new(4, 9, 1, Origin::parse("http://a.test", 1).unwrap());
        let other = Origin::parse("http://b.test", 2).unwrap();
        assert!(redirect_allowed(
            &context,
            &context.origin,
            RequestMode::Cors
        ));
        assert!(!redirect_allowed(&context, &other, RequestMode::Cors));
        assert!(!context.is_current(4, 8));
    }

    #[test]
    fn native_authority_is_never_document_authority() {
        let context =
            DocumentSecurityContext::new(1, 1, 1, Origin::parse("https://safe.test", 1).unwrap());
        for capability in [
            WebCapability::NativeFilesystem,
            WebCapability::ProcessExecution,
            WebCapability::RawIpc,
            WebCapability::Uac,
        ] {
            assert!(!capability_allowed(&context, capability));
        }
    }
}
