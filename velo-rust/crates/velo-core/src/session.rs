// Sleeping Tabs, Keep-Site-Awake Lock & Session Store (`velo_core::session`)
// Powers Velo Light's zero-process lazy tabs and cross-edition folder sync.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::json::{parse_json, write_escaped_string, JsonValue};
use crate::shield::normalize_host;

#[derive(Debug, Clone)]
pub struct TabEntry {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub pinned: bool,
    pub asleep: bool,
    pub space_id: String,
    pub last_active_sec: u64,
}

#[derive(Debug, Clone)]
pub struct SpaceEntry {
    pub id: String,
    pub name: String,
    pub color_hex: String,
}

#[derive(Debug, Clone)]
pub struct SessionState {
    pub spaces: Vec<SpaceEntry>,
    pub active_space_id: String,
    pub tabs: Vec<TabEntry>,
    pub active_tab_id: u64,
    pub awake_locked_hosts: BTreeSet<String>,
    pub vertical_tabs: bool,
    pub sidebar_visible: bool,
    pub split_tab_id: Option<u64>,
    next_id: u64,
}

impl Default for SessionState {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionState {
    pub fn new() -> Self {
        let spaces = vec![
            SpaceEntry {
                id: "personal".to_owned(),
                name: "Personal".to_owned(),
                color_hex: "#38bdf8".to_owned(),
            },
            SpaceEntry {
                id: "work".to_owned(),
                name: "Work".to_owned(),
                color_hex: "#818cf8".to_owned(),
            },
            SpaceEntry {
                id: "research".to_owned(),
                name: "Research".to_owned(),
                color_hex: "#34d399".to_owned(),
            },
        ];
        let mut s = Self {
            spaces,
            active_space_id: "personal".to_owned(),
            tabs: Vec::new(),
            active_tab_id: 0,
            awake_locked_hosts: BTreeSet::new(),
            vertical_tabs: true,
            sidebar_visible: true,
            split_tab_id: None,
            next_id: 1,
        };
        // Seed default pins & welcome tab
        s.add_tab("GitHub", "https://github.com", true, true);
        s.add_tab("Wikipedia", "https://www.wikipedia.org", true, true);
        let active = s.add_tab("DuckDuckGo", "https://duckduckgo.com", false, false);
        s.active_tab_id = active;
        s
    }

    pub fn add_tab(&mut self, title: &str, url: &str, pinned: bool, asleep: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(TabEntry {
            id,
            title: if title.is_empty() {
                url.to_owned()
            } else {
                title.to_owned()
            },
            url: url.to_owned(),
            pinned,
            asleep,
            space_id: self.active_space_id.clone(),
            last_active_sec: now_secs(),
        });
        id
    }

    pub fn select_tab(&mut self, id: u64) -> Option<&TabEntry> {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs[pos].asleep = false;
            self.tabs[pos].last_active_sec = now_secs();
            self.active_tab_id = id;
            let sp = self.tabs[pos].space_id.clone();
            self.active_space_id = sp;
            Some(&self.tabs[pos])
        } else {
            None
        }
    }

    /// Closes an unpinned tab, or puts a pinned tab back to sleep (just like Search `⌘W`).
    pub fn close_or_sleep_active(&mut self) -> Option<u64> {
        let cur_id = self.active_tab_id;
        if let Some(pos) = self.tabs.iter().position(|t| t.id == cur_id) {
            if self.tabs[pos].pinned {
                self.tabs[pos].asleep = true;
            } else {
                self.tabs.remove(pos);
            }
        }
        // Pick next visible tab in active space
        if let Some(next) = self
            .tabs
            .iter()
            .find(|t| t.space_id == self.active_space_id && t.id != cur_id)
            .map(|t| t.id)
        {
            self.select_tab(next);
            return Some(next);
        }
        let fresh = self.add_tab("New Tab", "https://duckduckgo.com", false, false);
        self.active_tab_id = fresh;
        Some(fresh)
    }

    pub fn toggle_keep_site_awake(&mut self, url_or_host: &str) -> bool {
        let host = normalize_host(url_or_host);
        if host.is_empty() {
            return false;
        }
        if self.awake_locked_hosts.contains(&host) {
            self.awake_locked_hosts.remove(&host);
            false
        } else {
            self.awake_locked_hosts.insert(host);
            true
        }
    }

    pub fn is_site_awake_locked(&self, url_or_host: &str) -> bool {
        let host = normalize_host(url_or_host);
        !host.is_empty() && self.awake_locked_hosts.contains(&host)
    }

    /// Puts background tabs idle longer than `max_idle_secs` to sleep, skipping
    /// the active tab, split tab, and any domain with `Keep This Site Awake`.
    pub fn sleep_idle_tabs(&mut self, max_idle_secs: u64) -> Vec<u64> {
        let now = now_secs();
        let mut slept = Vec::new();
        for tab in &mut self.tabs {
            if tab.asleep
                || tab.id == self.active_tab_id
                || self.split_tab_id == Some(tab.id)
            {
                continue;
            }
            let host = normalize_host(&tab.url);
            if !host.is_empty() && self.awake_locked_hosts.contains(&host) {
                continue;
            }
            if now.saturating_sub(tab.last_active_sec) >= max_idle_secs {
                tab.asleep = true;
                slept.push(tab.id);
            }
        }
        slept
    }

    /// Instant fuzzy query across open tabs (`⌘K` switcher).
    pub fn search_tabs(&self, query: &str) -> Vec<&TabEntry> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.tabs.iter().collect();
        }
        let tokens: Vec<&str> = q.split_whitespace().collect();
        self.tabs
            .iter()
            .filter(|t| {
                let hay_t = t.title.to_ascii_lowercase();
                let hay_u = t.url.to_ascii_lowercase();
                tokens
                    .iter()
                    .all(|tok| hay_t.contains(tok) || hay_u.contains(tok))
            })
            .collect()
    }

    pub fn to_sync_json(&self) -> String {
        let mut out = String::from("{\"activeSpaceId\":");
        write_escaped_string(&mut out, &self.active_space_id);
        out.push_str(",\"verticalTabs\":");
        out.push_str(if self.vertical_tabs { "true" } else { "false" });
        out.push_str(",\"awakeHosts\":[");
        for (i, h) in self.awake_locked_hosts.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_escaped_string(&mut out, h);
        }
        out.push_str("],\"spaces\":[");
        for (i, sp) in self.spaces.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":");
            write_escaped_string(&mut out, &sp.id);
            out.push_str(",\"name\":");
            write_escaped_string(&mut out, &sp.name);
            out.push_str(",\"colorHex\":");
            write_escaped_string(&mut out, &sp.color_hex);
            out.push('}');
        }
        out.push_str("],\"tabs\":[");
        for (i, t) in self.tabs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":");
            out.push_str(&t.id.to_string());
            out.push_str(",\"title\":");
            write_escaped_string(&mut out, &t.title);
            out.push_str(",\"url\":");
            write_escaped_string(&mut out, &t.url);
            out.push_str(",\"pinned\":");
            out.push_str(if t.pinned { "true" } else { "false" });
            out.push_str(",\"spaceId\":");
            write_escaped_string(&mut out, &t.space_id);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn save_to_file(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, self.to_sync_json())?;
        fs::rename(&tmp, path)
    }

    pub fn load_from_file(path: &Path) -> Option<Self> {
        let raw = fs::read_to_string(path).ok()?;
        let root = parse_json(&raw).ok()?;
        let mut s = Self {
            spaces: Vec::new(),
            active_space_id: root
                .get("activeSpaceId")
                .and_then(|v| v.as_str())
                .unwrap_or("personal")
                .to_owned(),
            tabs: Vec::new(),
            active_tab_id: 0,
            awake_locked_hosts: BTreeSet::new(),
            vertical_tabs: root
                .get("verticalTabs")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            sidebar_visible: true,
            split_tab_id: None,
            next_id: 1,
        };
        if let Some(hosts) = root.get("awakeHosts").and_then(|v| v.as_array()) {
            for h in hosts {
                if let Some(hs) = h.as_str() {
                    s.awake_locked_hosts.insert(hs.to_owned());
                }
            }
        }
        if let Some(spaces) = root.get("spaces").and_then(|v| v.as_array()) {
            for sp in spaces {
                if let (Some(id), Some(name)) = (
                    sp.get("id").and_then(|v| v.as_str()),
                    sp.get("name").and_then(|v| v.as_str()),
                ) {
                    s.spaces.push(SpaceEntry {
                        id: id.to_owned(),
                        name: name.to_owned(),
                        color_hex: sp
                            .get("colorHex")
                            .and_then(|v| v.as_str())
                            .unwrap_or("#38bdf8")
                            .to_owned(),
                    });
                }
            }
        }
        if s.spaces.is_empty() {
            return None;
        }
        if let Some(tabs) = root.get("tabs").and_then(|v| v.as_array()) {
            for t in tabs {
                if let Some(url) = t.get("url").and_then(|v| v.as_str()) {
                    let title = t.get("title").and_then(|v| v.as_str()).unwrap_or(url);
                    let pinned = t.get("pinned").and_then(|v| v.as_bool()).unwrap_or(false);
                    let space_id = t
                        .get("spaceId")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&s.active_space_id)
                        .to_owned();
                    let id = s.next_id;
                    s.next_id += 1;
                    // All restored tabs start asleep (0 WebKit processes!) until selected
                    s.tabs.push(TabEntry {
                        id,
                        title: title.to_owned(),
                        url: url.to_owned(),
                        pinned,
                        asleep: true,
                        space_id,
                        last_active_sec: now_secs(),
                    });
                }
            }
        }
        if let Some(first) = s.tabs.first_mut() {
            first.asleep = false;
            s.active_tab_id = first.id;
        } else {
            return None;
        }
        Some(s)
    }
}

/// Resolves user omnibox input into a full URL (address or search query) locally.
pub fn resolve_omnibox_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "https://duckduckgo.com".to_owned();
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
        || trimmed.starts_with("about:")
    {
        return trimmed.to_owned();
    }
    // Single-token domain or localhost
    if !trimmed.contains(' ')
        && (trimmed.contains('.') || trimmed.starts_with("localhost:"))
    {
        if trimmed.starts_with("localhost") {
            return format!("http://{}", trimmed);
        }
        return format!("https://{}", trimmed);
    }
    // Percent-encode query for search
    let mut encoded = String::with_capacity(trimmed.len() * 2);
    for b in trimmed.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(b as char);
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{:02X}", b));
            }
        }
    }
    format!("https://duckduckgo.com/?q={}", encoded)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[allow(dead_code)]
fn _keep(v: &JsonValue) -> Option<f64> {
    v.as_f64()
}
