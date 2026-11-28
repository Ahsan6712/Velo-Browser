// Zero-JS Pre-Request Ad & Tracker Shield (`velo_core::shield`)
// Compiles core tracker/ad network rules into native WebKit `WKContentRuleList` JSON
// and Chromium DeclarativeNetRequest JSON with per-domain allowlist toggles.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::json::write_escaped_string;

pub const DEFAULT_BLOCKED_DOMAINS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "googletagmanager.com",
    "google-analytics.com",
    "adnxs.com",
    "adsrvr.org",
    "criteo.com",
    "criteo.net",
    "outbrain.com",
    "taboola.com",
    "rubiconproject.com",
    "pubmatic.com",
    "openx.net",
    "casalemedia.com",
    "moatads.com",
    "scorecardresearch.com",
    "quantserve.com",
    "hotjar.com",
    "fullstory.com",
    "mixpanel.com",
    "segment.io",
    "amplitude.com",
    "connect.facebook.net",
    "analytics.tiktok.com",
    "ads-twitter.com",
    "amazon-adsystem.com",
    "adcolony.com",
    "applovin.com",
    "unityads.unity3d.com",
];

#[derive(Debug, Clone, Default)]
pub struct ShieldStore {
    pub enabled: bool,
    pub allowlisted_hosts: BTreeSet<String>,
}

impl ShieldStore {
    pub fn new() -> Self {
        Self {
            enabled: true,
            allowlisted_hosts: BTreeSet::new(),
        }
    }

    pub fn toggle_host(&mut self, host: &str) -> bool {
        let clean = normalize_host(host);
        if clean.is_empty() {
            return self.enabled;
        }
        if self.allowlisted_hosts.contains(&clean) {
            self.allowlisted_hosts.remove(&clean);
            true // shield now active on this host
        } else {
            self.allowlisted_hosts.insert(clean);
            false // shield paused on this host
        }
    }

    pub fn is_active_for_host(&self, host: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let clean = normalize_host(host);
        !self.allowlisted_hosts.contains(&clean)
    }

    /// Generates Apple WebKit `WKContentRuleList` JSON enforced in WebKit's network layer
    /// before any HTTP request is dispatched (zero JavaScript runtime overhead).
    pub fn compile_webkit_content_rules(&self) -> String {
        if !self.enabled {
            return "[]".to_owned();
        }
        let mut out = String::with_capacity(4096);
        out.push('[');
        for (idx, domain) in DEFAULT_BLOCKED_DOMAINS.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let escaped_re = domain.replace('.', "\\.");
            let pattern = format!("^https?://([a-z0-9-]+\\.)*{}/", escaped_re);
            out.push_str("{\"trigger\":{\"url-filter\":");
            write_escaped_string(&mut out, &pattern);
            out.push_str(",\"load-type\":[\"third-party\"]");
            if !self.allowlisted_hosts.is_empty() {
                out.push_str(",\"unless-domain\":[");
                for (i, host) in self.allowlisted_hosts.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_escaped_string(&mut out, &format!("*{}", host));
                }
                out.push(']');
            }
            out.push_str("},\"action\":{\"type\":\"block\"}}");
        }
        out.push(']');
        out
    }

    /// Generates Chromium DeclarativeNetRequest rules JSON for Velo Fast.
    pub fn compile_chromium_dnr_rules(&self) -> String {
        if !self.enabled {
            return "[]".to_owned();
        }
        let mut out = String::with_capacity(4096);
        out.push('[');
        for (idx, domain) in DEFAULT_BLOCKED_DOMAINS.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"priority\":1,\"action\":{{\"type\":\"block\"}},\"condition\":{{\"urlFilter\":\"||{}\",\"domainType\":\"thirdParty\"",
                idx + 1,
                domain
            );
            if !self.allowlisted_hosts.is_empty() {
                out.push_str(",\"excludedInitiatorDomains\":[");
                for (i, host) in self.allowlisted_hosts.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_escaped_string(&mut out, host);
                }
                out.push(']');
            }
            out.push_str("}}");
        }
        out.push(']');
        out
    }
}

pub fn normalize_host(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    let without_scheme = if let Some(idx) = trimmed.find("://") {
        &trimmed[idx + 3..]
    } else {
        trimmed.as_str()
    };
    let host_port = without_scheme.split('/').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}
