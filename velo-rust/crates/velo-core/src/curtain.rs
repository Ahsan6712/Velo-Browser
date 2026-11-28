// Element Zapper ("Hide Anything, For Good" — `⇧⌘H` / `⇧⌘U`) (`velo_core::curtain`)
// Stores per-domain CSS selectors and compiles pre-paint `document_start` stylesheets.

use std::collections::BTreeMap;

use crate::json::{parse_json, write_escaped_string, JsonValue};
use crate::shield::normalize_host;

#[derive(Debug, Clone, Default)]
pub struct CurtainStore {
    pub rules_by_host: BTreeMap<String, Vec<String>>,
}

impl CurtainStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_selector(&mut self, host_or_url: &str, selector: &str) -> bool {
        let host = normalize_host(host_or_url);
        let sel = sanitize_css_selector(selector);
        if host.is_empty() || sel.is_empty() {
            return false;
        }
        let entry = self.rules_by_host.entry(host).or_default();
        if !entry.contains(&sel) {
            entry.push(sel);
            true
        } else {
            false
        }
    }

    pub fn remove_selector(&mut self, host_or_url: &str, selector: &str) -> bool {
        let host = normalize_host(host_or_url);
        if let Some(list) = self.rules_by_host.get_mut(&host) {
            let before = list.len();
            list.retain(|s| s != selector);
            let removed = list.len() < before;
            if list.is_empty() {
                self.rules_by_host.remove(&host);
            }
            removed
        } else {
            false
        }
    }

    pub fn clear_host(&mut self, host_or_url: &str) -> usize {
        let host = normalize_host(host_or_url);
        self.rules_by_host.remove(&host).map(|v| v.len()).unwrap_or(0)
    }

    pub fn selectors_for_host(&self, host_or_url: &str) -> &[String] {
        let host = normalize_host(host_or_url);
        self.rules_by_host
            .get(&host)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Generates a zero-flicker `document_start` CSS stylesheet for `host_or_url`.
    pub fn stylesheet_for_host(&self, host_or_url: &str) -> String {
        let sels = self.selectors_for_host(host_or_url);
        if sels.is_empty() {
            return String::new();
        }
        let mut css = sels.join(",\n");
        css.push_str(" {\n  display: none !important;\n  visibility: hidden !important;\n  pointer-events: none !important;\n}\n");
        css
    }

    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        for (i, (host, sels)) in self.rules_by_host.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_escaped_string(&mut out, host);
            out.push_str(":[");
            for (j, sel) in sels.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                write_escaped_string(&mut out, sel);
            }
            out.push(']');
        }
        out.push('}');
        out
    }

    pub fn from_json(raw: &str) -> Self {
        let mut store = Self::new();
        if let Ok(JsonValue::Object(entries)) = parse_json(raw) {
            for (host, val) in entries {
                if let Some(arr) = val.as_array() {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            store.add_selector(&host, s);
                        }
                    }
                }
            }
        }
        store
    }
}

fn sanitize_css_selector(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return String::new();
    }
    // Reject `{`, `}`, `<`, `>`, `;`, `@` to prevent CSS injection outside selector list
    if trimmed
        .chars()
        .any(|c| matches!(c, '{' | '}' | '<' | '>' | ';' | '@'))
    {
        return String::new();
    }
    trimmed.to_owned()
}
