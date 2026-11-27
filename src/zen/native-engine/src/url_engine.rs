// Zero-regex RFC-3986 URL parser, canonicalizer, favorite/pin URL comparator,
// registrable-domain extractor, and duplicate-tab detector in safe Rust.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::json::{parse_json, JsonValue};
use crate::matcher::fold_ascii;

const MULTI_PART_TLDS: &[&str] = &[
    "co.uk", "org.uk", "ac.uk", "gov.uk", "me.uk", "net.uk",
    "com.au", "net.au", "org.au", "edu.au", "gov.au",
    "co.jp", "ne.jp", "or.jp", "ac.jp", "go.jp",
    "co.nz", "org.nz", "govt.nz", "ac.nz",
    "com.br", "org.br", "net.br", "gov.br",
    "co.in", "net.in", "org.in", "ac.in", "gov.in",
    "com.sg", "edu.sg", "gov.sg",
    "com.hk", "edu.hk", "org.hk",
    "co.kr", "or.kr", "ac.kr",
    "co.za", "org.za", "gov.za",
    "com.mx", "org.mx", "gob.mx",
    "com.tr", "org.tr", "edu.tr",
    "com.cn", "org.cn", "net.cn", "edu.cn",
    "com.tw", "org.tw", "edu.tw",
];

const TRACKING_QUERY_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "fbclid",
    "gclid",
    "dclid",
    "msclkid",
    "twclid",
    "igshid",
    "mc_cid",
    "mc_eid",
    "oly_enc_id",
    "oly_anon_id",
    "_hsenc",
    "_hsmi",
    "vero_id",
    "mkt_tok",
    "ref_src",
    "ref_url",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

#[inline]
fn default_port_for_scheme(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

#[inline]
fn is_tracking_param(key_lower: &str) -> bool {
    if key_lower.starts_with("utm_") {
        return true;
    }
    TRACKING_QUERY_PARAMS.iter().any(|&p| p == key_lower)
}

/// Collapses `/./` and `/../` segments in a URL path deterministically.
pub fn normalize_path(raw_path: &str) -> String {
    if raw_path.is_empty() {
        return "/".to_owned();
    }
    let trailing_slash = raw_path.len() > 1 && raw_path.ends_with('/');
    let mut stack: Vec<&str> = Vec::with_capacity(8);
    for seg in raw_path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    if stack.is_empty() {
        return "/".to_owned();
    }
    let mut out = String::with_capacity(raw_path.len() + 2);
    for seg in &stack {
        out.push('/');
        out.push_str(seg);
    }
    if trailing_slash {
        out.push('/');
    }
    out
}

/// Parses an HTTP(S) or internal browser URL without regex allocations.
pub fn parse_url(spec: &str) -> Option<ParsedUrl> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Split fragment first
    let (before_frag, fragment) = match trimmed.find('#') {
        Some(idx) => (&trimmed[..idx], &trimmed[idx + 1..]),
        None => (trimmed, ""),
    };

    // Split query
    let (before_query, query) = match before_frag.find('?') {
        Some(idx) => (&before_frag[..idx], &before_frag[idx + 1..]),
        None => (before_frag, ""),
    };

    // Detect scheme:// vs scheme:opaque (like about:preferences, data:...)
    if let Some(scheme_sep) = before_query.find("://") {
        let scheme = before_query[..scheme_sep].to_ascii_lowercase();
        let rest = &before_query[scheme_sep + 3..];
        let (authority, raw_path) = match rest.find('/') {
            Some(slash) => (&rest[..slash], &rest[slash..]),
            None => (rest, "/"),
        };

        // Strip optional userinfo@
        let host_port = match authority.rfind('@') {
            Some(at) => &authority[at + 1..],
            None => authority,
        };

        // Handle IPv6 literal `[::1]:8080` vs `example.com:8080`
        let (raw_host, raw_port) = if host_port.starts_with('[') {
            match host_port.find(']') {
                Some(close) => {
                    let h = &host_port[..=close];
                    let after = &host_port[close + 1..];
                    let p = after.strip_prefix(':').and_then(|s| s.parse::<u16>().ok());
                    (h, p)
                }
                None => (host_port, None),
            }
        } else {
            match host_port.rfind(':') {
                Some(colon) => {
                    let h = &host_port[..colon];
                    let p = host_port[colon + 1..].parse::<u16>().ok();
                    (h, p)
                }
                None => (host_port, None),
            }
        };

        let host = raw_host.trim_end_matches('.').to_ascii_lowercase();
        let port = match (raw_port, default_port_for_scheme(&scheme)) {
            (Some(p), Some(def)) if p == def => None,
            (p, _) => p,
        };

        let path = if scheme == "http" || scheme == "https" {
            normalize_path(raw_path)
        } else if raw_path.is_empty() {
            "/".to_owned()
        } else {
            raw_path.to_owned()
        };

        Some(ParsedUrl {
            scheme,
            host,
            port,
            path,
            query: query.to_owned(),
            fragment: fragment.to_owned(),
        })
    } else if let Some(colon) = before_query.find(':') {
        let scheme = before_query[..colon].to_ascii_lowercase();
        let opaque = &before_query[colon + 1..];
        Some(ParsedUrl {
            scheme,
            host: String::new(),
            port: None,
            path: opaque.to_owned(),
            query: query.to_owned(),
            fragment: fragment.to_owned(),
        })
    } else {
        None
    }
}

impl ParsedUrl {
    /// Formats a canonical URL string.
    /// When `strip_tracking` is true, strips marketing parameters and trailing slashes (except root)
    /// for accurate duplicate-tab detection.
    pub fn to_canonical_string(&self, include_fragment: bool, strip_tracking: bool) -> String {
        let mut out = String::with_capacity(
            self.scheme.len() + self.host.len() + self.path.len() + self.query.len() + 16,
        );
        out.push_str(&self.scheme);
        if !self.host.is_empty() || self.scheme == "file" {
            out.push_str("://");
            let host_norm = if strip_tracking {
                self.host.strip_prefix("www.").unwrap_or(&self.host)
            } else {
                &self.host
            };
            out.push_str(host_norm);
            if let Some(p) = self.port {
                let _ = write!(out, ":{}", p);
            }
        } else {
            out.push(':');
        }

        if strip_tracking && self.path.len() > 1 && self.path.ends_with('/') {
            out.push_str(self.path.trim_end_matches('/'));
        } else {
            out.push_str(&self.path);
        }

        if !self.query.is_empty() {
            if strip_tracking {
                let mut kept: Vec<(&str, &str)> = Vec::new();
                for pair in self.query.split('&') {
                    if pair.is_empty() {
                        continue;
                    }
                    let (k, v) = match pair.find('=') {
                        Some(eq) => (&pair[..eq], &pair[eq + 1..]),
                        None => (pair, ""),
                    };
                    let k_lower = k.to_ascii_lowercase();
                    if !is_tracking_param(&k_lower) {
                        kept.push((k, v));
                    }
                }
                kept.sort_unstable_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.cmp(b.1)));
                if !kept.is_empty() {
                    out.push('?');
                    for (i, (k, v)) in kept.iter().enumerate() {
                        if i > 0 {
                            out.push('&');
                        }
                        out.push_str(k);
                        if !v.is_empty() || self.query.contains(&format!("{}=", k)) {
                            out.push('=');
                            out.push_str(v);
                        }
                    }
                }
            } else {
                out.push('?');
                out.push_str(&self.query);
            }
        }

        if include_fragment && !self.fragment.is_empty() {
            out.push('#');
            out.push_str(&self.fragment);
        }
        out
    }
}

/// Fast canonical comparison for Favorite / Pinned tab return-button state (`ZenPinnedTabManager`).
/// Matches Firefox `nsIURI.spec` semantics while ignoring `#fragment` differences.
pub fn urls_equivalent_ignoring_fragment(a: &str, b: &str) -> bool {
    let a_pre = a.split('#').next().unwrap_or("").trim();
    let b_pre = b.split('#').next().unwrap_or("").trim();
    if a_pre == b_pre {
        return true;
    }
    // Fast ASCII case-insensitive check if lengths match and no path normalization needed
    if a_pre.len() == b_pre.len()
        && a_pre
            .as_bytes()
            .iter()
            .zip(b_pre.as_bytes().iter())
            .all(|(&x, &y)| fold_ascii(x) == fold_ascii(y))
    {
        return true;
    }
    match (parse_url(a_pre), parse_url(b_pre)) {
        (Some(pa), Some(pb)) => {
            pa.to_canonical_string(false, false) == pb.to_canonical_string(false, false)
        }
        _ => false,
    }
}

/// Extracts the registrable domain label (e.g. `sub.docs.bbc.co.uk` -> `bbc`, `www.github.com` -> `github`).
pub fn extract_registrable_brand(domain_or_url: &str) -> String {
    let host_owned: String;
    let host: &str = if domain_or_url.contains("://") {
        match parse_url(domain_or_url) {
            Some(p) => {
                host_owned = p.host;
                &host_owned
            }
            None => return String::new(),
        }
    } else {
        domain_or_url.trim().trim_end_matches('.')
    };

    let lower = host.to_ascii_lowercase();
    let stripped = lower.strip_prefix("www.").unwrap_or(&lower);
    if stripped.is_empty() || stripped.starts_with('[') {
        return stripped.to_owned();
    }
    // Check IPv4 address
    if stripped.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return stripped.to_owned();
    }

    let parts: Vec<&str> = stripped.split('.').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 1 {
        return stripped.to_owned();
    }

    let last_two = format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1]);
    if MULTI_PART_TLDS.iter().any(|&tld| tld == last_two) {
        if parts.len() >= 3 {
            return parts[parts.len() - 3].to_owned();
        }
        return parts[0].to_owned();
    }
    parts[parts.len() - 2].to_owned()
}

/// Scans an array of tab descriptors and returns the IDs of duplicate tabs to close.
/// Input JSON: `[{"id": 0, "url": "...", "workspace": "...", "selected": false, "pinned": false, "favorite": false}]`
/// Keeps the highest-priority instance (selected > favorite > pinned > earliest tab) per `(workspace, canonical_url)`.
pub fn find_duplicate_tabs_json_str(input: &str) -> String {
    let parsed = match parse_json(input) {
        Ok(v) => v,
        Err(_) => return "[]".to_owned(),
    };
    let arr = match parsed.as_array().or_else(|| parsed.get("tabs").and_then(JsonValue::as_array)) {
        Some(a) if a.len() >= 2 => a,
        _ => return "[]".to_owned(),
    };

    // Map `(workspace, canonical_url)` -> `(best_priority, best_tab_id)`
    let mut keepers: HashMap<(String, String), (i32, i64)> = HashMap::with_capacity(arr.len());
    let mut duplicates: Vec<i64> = Vec::new();

    for (pos, item) in arr.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(JsonValue::as_i64)
            .unwrap_or(pos as i64);
        let raw_url = item.get("url").and_then(JsonValue::as_str).unwrap_or("").trim();
        if raw_url.is_empty()
            || raw_url == "about:blank"
            || raw_url == "about:newtab"
            || raw_url == "about:home"
        {
            continue;
        }
        let ws = item
            .get("workspace")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let selected = item.get("selected").and_then(JsonValue::as_bool).unwrap_or(false);
        let favorite = item.get("favorite").and_then(JsonValue::as_bool).unwrap_or(false);
        let pinned = item.get("pinned").and_then(JsonValue::as_bool).unwrap_or(false);

        // Never auto-close pinned or favorite tabs as duplicates; they can still serve as the canonical keeper.
        let can_remove = !pinned && !favorite && !selected;
        let priority = (if selected { 100 } else { 0 })
            + (if favorite { 50 } else { 0 })
            + (if pinned { 25 } else { 0 });

        let canonical = match parse_url(raw_url) {
            Some(p) => p.to_canonical_string(false, true),
            None => raw_url.to_ascii_lowercase(),
        };
        let key = (ws, canonical);

        if let Some(existing) = keepers.get_mut(&key) {
            if priority > existing.0 {
                // Current tab is higher priority (e.g., selected/pinned); demote previous keeper if removable
                if existing.0 == 0 {
                    duplicates.push(existing.1);
                }
                *existing = (priority, id);
            } else if can_remove {
                duplicates.push(id);
            }
        } else {
            keepers.insert(key, (priority, id));
        }
    }

    let mut out = String::with_capacity(duplicates.len() * 5 + 2);
    out.push('[');
    for (i, dup_id) in duplicates.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", dup_id);
    }
    out.push(']');
    out
}
