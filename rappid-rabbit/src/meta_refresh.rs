use golden_fish::Document;
use rappid_rabbit::resources::discovery::resolve_url;
use sunlight_http::ParsedUrl;

pub(super) fn same_origin(base: &ParsedUrl, target: &ParsedUrl) -> bool {
    base.scheme == target.scheme
        && base.port == target.port
        && base.host.eq_ignore_ascii_case(&target.host)
}

pub(super) fn target(document: &Document, base: &ParsedUrl) -> Option<String> {
    let mut directive = None;
    for node in 0..document.node_count() {
        let Some(tag) = document.tag_name(node) else {
            continue;
        };
        if tag.eq_ignore_ascii_case("base") && document.get_attribute(node, "href").is_some() {
            return None;
        }
        if directive.is_some()
            || !tag.eq_ignore_ascii_case("meta")
            || !document
                .get_attribute(node, "http-equiv")
                .is_some_and(|value| value.eq_ignore_ascii_case("refresh"))
        {
            continue;
        }
        let mut ancestor = document.parent(node);
        while let Some(parent) = ancestor {
            if parent == document.root() {
                directive = document.get_attribute(node, "content");
                break;
            }
            let tag = document.tag_name(parent)?;
            if !["html", "head", "body", "noscript"]
                .iter()
                .any(|allowed| tag.eq_ignore_ascii_case(allowed))
            {
                break;
            }
            ancestor = document.parent(parent);
        }
    }
    let (delay, destination) = directive?.split_once(';')?;
    let (name, value) = destination.split_once('=')?;
    if delay.trim() != "0" || !name.trim().eq_ignore_ascii_case("url") {
        return None;
    }
    let value = value.trim();
    let value = match value.chars().next()? {
        quote @ ('\'' | '"') => value[1..].strip_suffix(quote)?,
        _ => value,
    };
    if value.len() > super::URL_INPUT_CAP
        || value.contains(['\\', '#', '\'', '"'])
        || value
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return None;
    }
    let url = resolve_url(base, value).ok()?;
    let parsed = ParsedUrl::parse(&url).ok()?;
    (url.len() <= super::URL_INPUT_CAP && same_origin(base, &parsed) && parsed.path != base.path)
        .then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refresh(html: &str) -> Option<String> {
        let base = ParsedUrl::parse("https://example.test:8443/docs/start").unwrap();
        target(&golden_fish::parse_html(html).unwrap(), &base)
    }

    #[test]
    fn immediate_refresh_resolves_relative_to_the_response_url() {
        assert_eq!(
            refresh(r#"<head><meta http-equiv="Refresh" content="0; URL = 'next'"></head>"#)
                .as_deref(),
            Some("https://example.test:8443/docs/next")
        );
    }

    #[test]
    fn refresh_rejects_inert_ambiguous_and_unsafe_destinations() {
        for content in [
            "5;url=/next",
            "0",
            "0;url=/docs/start",
            "0;url=#top",
            "0;url=javascript:void(0)",
            "0;url=rappid:startpage",
            "0;url=//other.test/path",
            "0;url=https://example.test/path",
            "0;url=http://example.test:8443/path",
            "0;url=/path&#13;&#10;header",
            &format!("0;url=/{}", "a".repeat(super::super::URL_INPUT_CAP)),
        ] {
            let html = format!(r#"<meta http-equiv="refresh" content="{content}">"#);
            assert_eq!(refresh(&html), None, "{content}");
        }
        let meta = r#"<meta http-equiv="refresh" content="0;url=/next">"#;
        assert_eq!(refresh(&format!("<template>{meta}</template>")), None);
        assert_eq!(refresh(&format!("<base href='/else/'>{meta}")), None);
        assert_eq!(refresh(&format!("<script>{meta}</script>")), None);
    }
}
