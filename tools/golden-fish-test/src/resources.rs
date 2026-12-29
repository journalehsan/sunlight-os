use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::CString,
    fs::File,
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd},
    path::Path,
    time::{Duration, Instant},
};

use golden_fish::Document;
use rappid_rabbit::{
    css::{self, StyleContext, Stylesheet, StylesheetSource},
    images::{self, ImageCache},
    resources::discovery::{resolve_url, visit_background_image_urls},
};
use sunlight_fetch::{backend::perform_request_filtered, FetchError};
use sunlight_http::ParsedUrl;

use crate::model::{Budget, Problem, Resource, ResourceStatus};

const ORIGIN: &str = "http://gf-fixture.invalid";

pub struct Local {
    root: File,
    budget: Budget,
    loopback_port: Option<u16>,
    pub resources: Vec<Resource>,
    pub read_time: Duration,
    pub http_time: Duration,
    pub css_time: Duration,
    pub decode_time: Duration,
    pub diagnostics: Vec<String>,
    pub authored_sheets: BTreeMap<String, String>,
    bytes: usize,
    count: usize,
}

impl Local {
    pub fn new(root: &Path, budget: Budget, loopback_port: Option<u16>) -> Result<Self, Problem> {
        let root = File::open(root).map_err(|error| {
            Problem::blocked(format!(
                "cannot open the operator-selected resource root: {error}"
            ))
        })?;
        if !root.metadata().is_ok_and(|stat| stat.is_dir()) {
            return Err(Problem::blocked("resource root must be a directory"));
        }
        Ok(Self {
            root,
            budget,
            loopback_port,
            resources: Vec::new(),
            read_time: Duration::ZERO,
            http_time: Duration::ZERO,
            css_time: Duration::ZERO,
            decode_time: Duration::ZERO,
            diagnostics: Vec::new(),
            authored_sheets: BTreeMap::new(),
            bytes: 0,
            count: 0,
        })
    }

    pub fn document(&self, path: &str) -> Result<Vec<u8>, Problem> {
        self.read(path, self.budget.document_bytes)
            .map_err(|(status, detail)| {
                Problem::blocked(format!("document {path:?}: {status:?}: {detail}"))
            })
    }

    pub fn http_document(&mut self, path: &str) -> Result<(ParsedUrl, Vec<u8>), Problem> {
        let port = self.loopback_port.ok_or_else(|| {
            Problem::blocked("loopback documents require an operator-selected --loopback-port")
        })?;
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(Problem::fail(
                "loopback document needs an origin-relative path",
            ));
        }
        let origin = ParsedUrl::parse(&format!("http://127.0.0.1:{port}/"))
            .map_err(|error| Problem::fail(error.to_string()))?;
        let url = Self::resolve(&origin, path, false)
            .map_err(|(_, message)| Problem::blocked(message))?;
        let url = ParsedUrl::parse(&url).map_err(|error| Problem::fail(error.to_string()))?;
        self.fetch(url, self.budget.document_bytes)
            .map_err(|(status, detail)| {
                Problem::blocked(format!("loopback document {path:?}: {status:?}: {detail}"))
            })
    }

    fn fetch(
        &mut self,
        url: ParsedUrl,
        max: usize,
    ) -> Result<(ParsedUrl, Vec<u8>), (ResourceStatus, String)> {
        let mut policy = |target: &ParsedUrl| {
            if Some(target.port) == self.loopback_port
                && is_loopback(target)
                && target.path.starts_with('/')
                && !target
                    .path
                    .bytes()
                    .any(|byte| byte.is_ascii_control() || byte == b' ')
                && target.path.split('?').next() != Some("/oauth/callback")
            {
                Ok(())
            } else {
                Err(FetchError::BlockedByPolicy)
            }
        };
        let request = rappid_rabbit::build_get_request(&url);
        let started = Instant::now();
        let response = perform_request_filtered(url.clone(), request, max, &mut policy);
        self.http_time += started.elapsed();
        let response = response.map_err(|error| {
            let status = match &error {
                FetchError::BlockedByPolicy => ResourceStatus::Denied,
                FetchError::IoError(message) if message == "response exceeds byte limit" => {
                    ResourceStatus::Limit
                }
                FetchError::ConnectionFailed { .. } => ResourceStatus::Missing,
                _ => ResourceStatus::Invalid,
            };
            (status, error.to_string())
        })?;
        match response.response.status_code {
            200..=299 => Ok((response.final_url.unwrap_or(url), response.body)),
            404 | 410 => Err((
                ResourceStatus::Missing,
                format!("HTTP {}", response.response.status_code),
            )),
            status => Err((ResourceStatus::Invalid, format!("HTTP {status}"))),
        }
    }

    pub fn reference(&self, path: &str) -> Result<Vec<u8>, Problem> {
        self.read(path, 20 * 1024 * 1024)
            .map_err(|(status, detail)| {
                Problem::blocked(format!("expected PNG {path:?}: {status:?}: {detail}"))
            })
    }

    pub fn base(path: &str) -> Result<ParsedUrl, Problem> {
        ParsedUrl::parse(&format!("{ORIGIN}/{path}"))
            .map_err(|error| Problem::fail(format!("invalid document identity: {error}")))
    }

    fn read(&self, path: &str, max: usize) -> Result<Vec<u8>, (ResourceStatus, String)> {
        if path.is_empty()
            || path.starts_with('/')
            || path.contains(['\\', '\0', '?', '#', '%'])
            || path.split('/').any(|part| matches!(part, ".." | ""))
        {
            return Err((
                ResourceStatus::Denied,
                "path must stay beneath the fixture root".into(),
            ));
        }
        let name =
            CString::new(path).map_err(|error| (ResourceStatus::Denied, error.to_string()))?;
        #[repr(C)]
        struct OpenHow {
            flags: u64,
            mode: u64,
            resolve: u64,
        }
        const RESOLVE_NO_XDEV: u64 = 0x01;
        const RESOLVE_NO_SYMLINKS: u64 = 0x04;
        const RESOLVE_BENEATH: u64 = 0x08;
        let how = OpenHow {
            flags: (libc::O_PATH | libc::O_CLOEXEC) as u64,
            mode: 0,
            resolve: RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV,
        };
        // Open a path-only descriptor first, so resolving a device or FIFO
        // never opens it for I/O. The opened descriptor is the identity checked.
        let descriptor = unsafe {
            libc::syscall(
                libc::SYS_openat2,
                self.root.as_raw_fd(),
                name.as_ptr(),
                &how,
                std::mem::size_of::<OpenHow>(),
            )
        };
        if descriptor < 0 {
            let error = io::Error::last_os_error();
            let status = match error.raw_os_error() {
                Some(libc::ENOENT | libc::ENOTDIR) => ResourceStatus::Missing,
                Some(libc::ENOSYS) => {
                    return Err((
                        ResourceStatus::Denied,
                        "Linux openat2 is unavailable".into(),
                    ));
                }
                _ => ResourceStatus::Denied,
            };
            return Err((status, error.to_string()));
        }
        // SAFETY: openat2 returned a new descriptor owned by this process.
        let checked = unsafe { File::from_raw_fd(descriptor as i32) };
        let stat = checked.metadata().map_err(invalid_io)?;
        if !stat.is_file() {
            return Err((
                ResourceStatus::Denied,
                "resource is not a regular file".into(),
            ));
        }
        if stat.len() > max as u64 {
            return Err((ResourceStatus::Limit, format!("byte limit {max}")));
        }
        // Reopen the checked inode through procfs without resolving the fixture name again.
        let file =
            File::open(format!("/proc/self/fd/{}", checked.as_raw_fd())).map_err(invalid_io)?;
        let mut bytes = Vec::new();
        file.take(max as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(invalid_io)?;
        if bytes.len() > max {
            return Err((ResourceStatus::Limit, format!("byte limit {max}")));
        }
        Ok(bytes)
    }

    pub fn resolve(
        base: &ParsedUrl,
        raw: &str,
        allow_rebased: bool,
    ) -> Result<String, (ResourceStatus, String)> {
        let trimmed = raw.trim();
        if is_loopback(base) {
            let url = resolve_url(base, raw)
                .map_err(|error| (ResourceStatus::Denied, error.message()))?;
            let parsed = ParsedUrl::parse(&url)
                .map_err(|error| (ResourceStatus::Invalid, error.to_string()))?;
            if !is_loopback(&parsed) || parsed.port != base.port {
                return Err((
                    ResourceStatus::Denied,
                    "resource URL leaves the selected loopback origin".into(),
                ));
            }
            return Ok(url);
        }
        let locally_rebased = allow_rebased && trimmed.starts_with(&format!("{ORIGIN}/"));
        if !locally_rebased {
            let path = trimmed.split(['?', '#']).next().unwrap_or_default();
            if path.starts_with("//")
                || path.contains([':', '\\', '%'])
                || trimmed.chars().any(char::is_control)
            {
                return Err((
                    ResourceStatus::Denied,
                    "external or unsupported resource URL".into(),
                ));
            }
            // Rabbit's URL resolver clamps excess ".." for web origins.
            // A local reference trying to leave the fixture tree is denied.
            let mut depth = if path.starts_with('/') {
                0
            } else {
                base.path
                    .split(['?', '#'])
                    .next()
                    .unwrap_or_default()
                    .rsplit_once('/')
                    .map_or(0, |(dir, _)| {
                        dir.split('/').filter(|part| !part.is_empty()).count()
                    })
            };
            for part in path.split('/') {
                match part {
                    "" | "." => {}
                    ".." if depth == 0 => {
                        return Err((
                            ResourceStatus::Denied,
                            "relative reference leaves fixture root".into(),
                        ));
                    }
                    ".." => depth -= 1,
                    _ => depth += 1,
                }
            }
        }
        let url =
            resolve_url(base, raw).map_err(|error| (ResourceStatus::Invalid, error.message()))?;
        if !url.starts_with(&format!("{ORIGIN}/")) {
            return Err((
                ResourceStatus::Denied,
                "resource origin is outside the fixture".into(),
            ));
        }
        Ok(url)
    }

    pub fn load(
        &mut self,
        raw: &str,
        resolved: Result<String, (ResourceStatus, String)>,
        kind: &'static str,
        max: usize,
    ) -> Option<(String, Vec<u8>)> {
        let result = resolved.and_then(|url| {
            if self.count >= self.budget.resource_count {
                return Err((ResourceStatus::Limit, "resource count budget".into()));
            }
            self.count += 1;
            let max = max.min(self.budget.resource_bytes.saturating_sub(self.bytes));
            if let Some(path) = url
                .strip_prefix(ORIGIN)
                .and_then(|path| path.strip_prefix('/'))
            {
                let path = path.split('?').next().unwrap_or_default();
                let started = Instant::now();
                let result = self.read(path, max);
                self.read_time += started.elapsed();
                result.map(|bytes| (url, bytes))
            } else {
                let url = ParsedUrl::parse(&url)
                    .map_err(|error| (ResourceStatus::Invalid, error.to_string()))?;
                self.fetch(url, max)
                    .map(|(final_url, bytes)| (rappid_rabbit::format_url(&final_url), bytes))
            }
        });
        match result {
            Ok((url, bytes)) => {
                self.bytes += bytes.len();
                self.resources.push(Resource {
                    url: raw.into(),
                    kind,
                    status: ResourceStatus::Loaded,
                    bytes: bytes.len(),
                    detail: None,
                });
                Some((url, bytes))
            }
            Err((status, detail)) => {
                self.resources.push(Resource {
                    url: raw.into(),
                    kind,
                    status,
                    bytes: 0,
                    detail: Some(detail),
                });
                None
            }
        }
    }

    pub fn invalidate_last(&mut self, detail: impl Into<String>) {
        if let Some(record) = self.resources.last_mut() {
            record.status = ResourceStatus::Invalid;
            record.detail = Some(detail.into());
        }
    }

    pub fn stylesheets(
        &mut self,
        document: &Document,
        base: &ParsedUrl,
        width: u32,
    ) -> Vec<Stylesheet> {
        let started = Instant::now();
        let embedded = css::collect_embedded_stylesheets(document);
        self.css_time += started.elapsed();
        let mut linked = Vec::new();
        let mut limit = SheetBudget::default();
        for node in crate::inspect::walk(document, [document.root()]) {
            if document.tag_name(node) == Some("link")
                && document.get_attribute(node, "rel").is_some_and(|rel| {
                    rel.split_ascii_whitespace()
                        .any(|word| word.eq_ignore_ascii_case("stylesheet"))
                })
            {
                if let Some(href) = document.get_attribute(node, "href") {
                    let mut group = Vec::new();
                    self.stylesheet(base, href, width, &mut Vec::new(), &mut limit, &mut group);
                    // Preserve empty slots so later sheets retain their actual cascade order.
                    linked.push(Some(group));
                }
            }
        }
        css::order_document_stylesheets(document, embedded, linked)
    }

    fn stylesheet(
        &mut self,
        base: &ParsedUrl,
        raw: &str,
        width: u32,
        stack: &mut Vec<String>,
        limit: &mut SheetBudget,
        sheets: &mut Vec<Stylesheet>,
    ) {
        let resolved = Self::resolve(base, raw, false).and_then(|url| {
            if stack.contains(&url) {
                Err((ResourceStatus::Invalid, "stylesheet import cycle".into()))
            } else if stack.len() > css::MAX_IMPORT_DEPTH
                || limit.count >= css::MAX_IMPORTED_STYLESHEETS
                || limit.bytes >= css::MAX_TOTAL_STYLESHEET_BYTES
                || limit.rules >= css::MAX_TOTAL_CSS_RULES
            {
                Err((ResourceStatus::Limit, "Rabbit stylesheet budget".into()))
            } else {
                Ok(url)
            }
        });
        let max = css::MAX_STYLESHEET_BYTES.min(css::MAX_TOTAL_STYLESHEET_BYTES - limit.bytes);
        let Some((url, bytes)) = self.load(raw, resolved, "stylesheet", max) else {
            return;
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            self.invalidate_last("stylesheet is not UTF-8");
            return;
        };
        let Ok(base) = ParsedUrl::parse(&url) else {
            self.invalidate_last("resolved stylesheet URL is invalid");
            return;
        };
        self.authored_sheets
            .entry(url.clone())
            .or_insert_with(|| text.to_owned());
        limit.count += 1;
        limit.bytes += bytes.len();
        let started = Instant::now();
        let imports = css::parse_leading_imports(text);
        self.css_time += started.elapsed();
        stack.push(url.clone());
        for import in imports {
            let (active, unsupported) = css::import_media_active(&import.media, width);
            if let Some(reason) = unsupported {
                self.diagnostics.push(format!("stylesheet {url}: {reason}"));
            }
            if active {
                self.stylesheet(&base, &import.raw_url, width, stack, limit, sheets);
            }
        }
        stack.pop();
        let started = Instant::now();
        let sheet = css::parse_stylesheet(text, StylesheetSource::External(url));
        self.css_time += started.elapsed();
        if limit.rules + sheet.rules.len() > css::MAX_TOTAL_CSS_RULES {
            self.resources.push(Resource {
                url: raw.into(),
                kind: "stylesheet",
                status: ResourceStatus::Limit,
                bytes: 0,
                detail: Some("combined CSS rule limit".into()),
            });
            return;
        }
        limit.rules += sheet.rules.len();
        sheets.push(sheet);
    }

    pub fn images(
        &mut self,
        document: &Document,
        styles: &StyleContext,
        sheets: &[Stylesheet],
        base: &ParsedUrl,
    ) -> ImageCache {
        let mut images = ImageCache::default();
        let mut seen = BTreeSet::new();
        let mut load = |raw: &str, rebased| {
            let resolved = Self::resolve(base, raw, rebased);
            let key = resolved.as_ref().map(String::as_str).unwrap_or(raw);
            if !seen.insert(key.to_owned()) {
                return;
            }
            let resolved = if seen.len() > images::MAX_IMAGE_CACHE_ENTRIES {
                Err((
                    ResourceStatus::Limit,
                    "Rabbit image cache entry limit".into(),
                ))
            } else {
                resolved
            };
            let requested = resolved.as_ref().ok().cloned();
            let Some((url, bytes)) =
                self.load(raw, resolved, "image", images::MAX_IMAGE_RESPONSE_BYTES)
            else {
                return;
            };
            let started = Instant::now();
            let image = images::decode_image(&bytes, None, &url);
            self.decode_time += started.elapsed();
            let cache_url = requested.unwrap_or(url);
            match image {
                Ok(image) => images.insert_decoded(cache_url, image),
                Err(error) => {
                    self.invalidate_last(error.clone());
                    images.insert_failed(cache_url, error);
                }
            }
        };
        for node in crate::inspect::walk(document, [document.root()]) {
            let attribute = match document.tag_name(node) {
                Some("img") => "src",
                Some("video") => "poster",
                _ => continue,
            };
            if let Some(raw) = document.get_attribute(node, attribute) {
                load(raw, false);
            }
        }
        visit_background_image_urls(document, styles, sheets, |raw| load(raw, true));
        images
    }
}

fn is_loopback(url: &ParsedUrl) -> bool {
    !url.uses_tls() && url.host == "127.0.0.1"
}

fn invalid_io(error: io::Error) -> (ResourceStatus, String) {
    (ResourceStatus::Denied, error.to_string())
}

#[derive(Default)]
struct SheetBudget {
    count: usize,
    bytes: usize,
    rules: usize,
}
