//! A single seekable window, not a file cache. Each refill must be part
//! of the same strong entity and pass browser policy before DNS.
use super::*;
use sunlight_fetch::backend::fetch_range_filtered;
use sunlight_media::{
    generation::Generation,
    source::{MediaSource, SourceError},
};

const WINDOW: usize = 128 * 1024;
const MAX_LENGTH: u64 = 8 * 1024 * 1024;
const INVALID: SourceError = SourceError::InvalidRead;

#[derive(Clone)]
pub(super) struct Request {
    pub document: String,
    pub url: ParsedUrl,
    pub shield: Arc<FilterListManager>,
    pub stats: Arc<ShieldStats>,
}

pub(super) struct Cursor {
    request: Request,
    token: Generation,
    length: Option<u64>,
    validator: String,
    offset: u64,
    start: u64,
    bytes: Vec<u8>,
    remaining: u32,
}

impl Cursor {
    pub(super) fn open(request: Request, token: &Generation) -> Result<Self, SourceError> {
        let mut cursor = Self {
            request,
            token: token.clone(),
            length: None,
            validator: String::new(),
            offset: 0,
            start: 0,
            bytes: Vec::new(),
            remaining: 128,
        };
        cursor.refill()?;
        Ok(cursor)
    }

    fn refill(&mut self) -> Result<(), SourceError> {
        self.remaining = self.remaining.checked_sub(1).ok_or(INVALID)?;
        let r = &self.request;
        let mut get = rappid_rabbit::build_get_request(&r.url);
        let last = (self.offset + WINDOW as u64 - 1).min(self.length.unwrap_or(MAX_LENGTH) - 1);
        get.headers
            .push(("Range".into(), format!("bytes={}-{}", self.offset, last)));
        get.headers
            .push(("Accept-Encoding".into(), "identity".into()));
        if !self.validator.is_empty() {
            get.headers
                .push(("If-Range".into(), self.validator.clone()));
        }
        let base = ParsedUrl::parse(&r.document).map_err(|_| INVALID)?;
        let (response, body) = fetch_range_filtered(
            &r.url,
            &get,
            WINDOW,
            |url| {
                if self.token.is_cancelled() || !super::super::meta_refresh::same_origin(&base, url)
                {
                    return Err(sunlight_fetch::FetchError::BlockedByPolicy);
                }
                rappid_rabbit::content_shield::check_request(
                    &r.shield,
                    &r.stats,
                    url,
                    &r.document,
                    golden_fish::shield::ResourceType::Media,
                )
            },
            || self.token.is_cancelled(),
        )
        .map_err(|_| INVALID)?;
        if self.token.is_cancelled() {
            return Err(SourceError::Cancelled);
        }
        for name in ["content-type", "content-length", "content-range", "etag"] {
            if response
                .headers
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                .count()
                != 1
            {
                return Err(INVALID);
            }
        }
        let tag = response.header("etag").ok_or(INVALID)?;
        let range = response.header("content-range").ok_or(INVALID)?;
        let total = range
            .rsplit_once('/')
            .and_then(|(_, n)| n.parse::<u64>().ok())
            .ok_or(INVALID)?;
        if total <= self.offset
            || total > MAX_LENGTH
            || self.length.is_some_and(|n| n != total)
            || response.header("content-encoding").is_some()
            || !supported(response.header("content-type").ok_or(INVALID)?)
            || !(3..=128).contains(&tag.len())
            || !tag.starts_with('"')
            || !tag.ends_with('"')
            || !tag[1..tag.len() - 1]
                .bytes()
                .all(|b| b.is_ascii_graphic() && b != b'"')
            || (self.length.is_some() && self.validator != tag)
        {
            return Err(INVALID);
        }
        let end = last.min(total - 1);
        if range != format!("bytes {}-{end}/{total}", self.offset)
            || body.len() as u64 != end + 1 - self.offset
        {
            return Err(INVALID);
        }
        self.length = Some(total);
        self.validator = tag.into();
        self.start = self.offset;
        self.bytes = body;
        Ok(())
    }
}

impl MediaSource for Cursor {
    fn length(&self) -> Option<u64> {
        self.length
    }
    fn position(&self) -> u64 {
        self.offset
    }
    fn is_seekable(&self) -> bool {
        true
    }
    fn seek_absolute(&mut self, position: u64) -> Result<(), SourceError> {
        if position > self.length.unwrap_or(0) {
            return Err(SourceError::InvalidOffset);
        }
        self.offset = position;
        Ok(())
    }
    fn read(&mut self, out: &mut [u8]) -> Result<usize, SourceError> {
        if self.token.is_cancelled() {
            return Err(SourceError::Cancelled);
        }
        if out.is_empty() || Some(self.offset) == self.length {
            return Ok(0);
        }
        if self.offset < self.start || self.offset - self.start >= self.bytes.len() as u64 {
            self.refill()?
        }
        let data = &self.bytes[(self.offset - self.start) as usize..];
        let n = data.len().min(out.len());
        out[..n].copy_from_slice(&data[..n]);
        self.offset += n as u64;
        Ok(n)
    }
}
