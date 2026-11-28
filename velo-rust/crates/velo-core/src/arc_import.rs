// 1-Click Arc, Chrome, and Zen Migrator (`velo_core::arc_import`)
// Reads Arc's local `StorableSidebar.json` and Chromium/Brave/Dia `Bookmarks` on macOS
// to import Spaces, Favorites -> Pins, Folders -> Tab Groups, and Bookmarks locally.

use std::fs;
use std::path::{Path, PathBuf};

use crate::json::{parse_json, write_escaped_string, JsonValue};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPin {
    pub title: String,
    pub url: String,
    pub is_global_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedFolder {
    pub name: String,
    pub tabs: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSpace {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color_hex: String,
    pub pins: Vec<ImportedPin>,
    pub folders: Vec<ImportedFolder>,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationReport {
    pub source_browser: String,
    pub spaces: Vec<ImportedSpace>,
    pub bookmarks: Vec<(String, String)>,
}

impl MigrationReport {
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"sourceBrowser\":");
        write_escaped_string(&mut out, &self.source_browser);
        out.push_str(",\"spaces\":[");
        for (i, sp) in self.spaces.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":");
            write_escaped_string(&mut out, &sp.id);
            out.push_str(",\"name\":");
            write_escaped_string(&mut out, &sp.name);
            out.push_str(",\"icon\":");
            write_escaped_string(&mut out, &sp.icon);
            out.push_str(",\"colorHex\":");
            write_escaped_string(&mut out, &sp.color_hex);
            out.push_str(",\"pins\":[");
            for (j, p) in sp.pins.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                out.push_str("{\"title\":");
                write_escaped_string(&mut out, &p.title);
                out.push_str(",\"url\":");
                write_escaped_string(&mut out, &p.url);
                out.push_str(",\"favorite\":");
                out.push_str(if p.is_global_favorite { "true" } else { "false" });
                out.push('}');
            }
            out.push_str("],\"folders\":[");
            for (j, f) in sp.folders.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                out.push_str("{\"name\":");
                write_escaped_string(&mut out, &f.name);
                out.push_str(",\"tabs\":[");
                for (k, (t, u)) in f.tabs.iter().enumerate() {
                    if k > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"title\":");
                    write_escaped_string(&mut out, t);
                    out.push_str(",\"url\":");
                    write_escaped_string(&mut out, u);
                    out.push('}');
                }
                out.push_str("]}");
            }
            out.push_str("]}");
        }
        out.push_str("],\"bookmarks\":[");
        for (i, (title, url)) in self.bookmarks.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"title\":");
            write_escaped_string(&mut out, title);
            out.push_str(",\"url\":");
            write_escaped_string(&mut out, url);
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

pub fn default_arc_sidebar_path(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Arc/StorableSidebar.json")
}

pub fn parse_arc_sidebar_json(raw: &str) -> Result<MigrationReport, &'static str> {
    let root = parse_json(raw)?;
    let mut report = MigrationReport {
        source_browser: "Arc".to_owned(),
        spaces: Vec::new(),
        bookmarks: Vec::new(),
    };

    // Arc stores items & spaces inside `sidebar.containers` (alternating key/object pairs or objects)
    let containers = root
        .get("sidebar")
        .and_then(|s| s.get("containers"))
        .and_then(|c| c.as_array())
        .unwrap_or(&[]);

    // Collect all tab/folder items by ID across containers
    let mut items_by_id: std::collections::BTreeMap<String, &JsonValue> =
        std::collections::BTreeMap::new();
    let mut raw_spaces: Vec<&JsonValue> = Vec::new();

    for container in containers {
        if let Some(items) = container.get("items").and_then(|i| i.as_array()) {
            // Alternating `[id, itemObj, id, itemObj]` or `[itemObj]`
            let mut idx = 0;
            while idx < items.len() {
                if let Some(id_str) = items[idx].as_str() {
                    if idx + 1 < items.len() {
                        items_by_id.insert(id_str.to_owned(), &items[idx + 1]);
                        idx += 2;
                        continue;
                    }
                } else if let Some(id_str) = items[idx].get("id").and_then(|v| v.as_str()) {
                    items_by_id.insert(id_str.to_owned(), &items[idx]);
                }
                idx += 1;
            }
        }
        if let Some(spaces) = container.get("spaces").and_then(|s| s.as_array()) {
            let mut idx = 0;
            while idx < spaces.len() {
                if spaces[idx].as_str().is_some() && idx + 1 < spaces.len() {
                    raw_spaces.push(&spaces[idx + 1]);
                    idx += 2;
                } else {
                    raw_spaces.push(&spaces[idx]);
                    idx += 1;
                }
            }
        }
    }

    // Extract global favorites ("topApps") if present
    let mut global_favs = Vec::new();
    for item in items_by_id.values() {
        if let Some(tab) = item.get("data").and_then(|d| d.get("tab")) {
            let url = tab
                .get("savedURL")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_owned();
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .or_else(|| tab.get("savedTitle").and_then(|v| v.as_str()))
                .unwrap_or(&url)
                .to_owned();
            let parent_is_top = item
                .get("parentID")
                .and_then(|v| v.as_str())
                .map(|p| p.contains("topApps"))
                .unwrap_or(false);
            if !url.is_empty() && parent_is_top {
                global_favs.push(ImportedPin {
                    title,
                    url,
                    is_global_favorite: true,
                });
            }
        }
    }

    for (sp_idx, sp_val) in raw_spaces.iter().enumerate() {
        let id = sp_val
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("arc-space-{}", sp_idx + 1));
        let name = sp_val
            .get("title")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Space")
            .to_owned();

        let mut pins = if sp_idx == 0 {
            global_favs.clone()
        } else {
            Vec::new()
        };
        let mut folders = Vec::new();

        // Find pinned container IDs for this space
        if let Some(cids) = sp_val.get("containerIDs").and_then(|v| v.as_array()) {
            let mut container_ids = Vec::new();
            for c in cids {
                if let Some(s) = c.as_str() {
                    if s != "pinned" && s != "unpinned" {
                        container_ids.push(s);
                    }
                }
            }
            for item in items_by_id.values() {
                let parent = item.get("parentID").and_then(|v| v.as_str()).unwrap_or("");
                if !container_ids.contains(&parent) {
                    continue;
                }
                if let Some(tab) = item.get("data").and_then(|d| d.get("tab")) {
                    let url = tab.get("savedURL").and_then(|v| v.as_str()).unwrap_or("");
                    if !url.is_empty() {
                        let title = item
                            .get("title")
                            .and_then(|v| v.as_str())
                            .or_else(|| tab.get("savedTitle").and_then(|v| v.as_str()))
                            .unwrap_or(url);
                        pins.push(ImportedPin {
                            title: title.to_owned(),
                            url: url.to_owned(),
                            is_global_favorite: false,
                        });
                    }
                } else if let Some(folder_title) = item.get("title").and_then(|v| v.as_str()) {
                    let folder_id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let mut folder_tabs = Vec::new();
                    if !folder_id.is_empty() {
                        for child in items_by_id.values() {
                            if child.get("parentID").and_then(|v| v.as_str()) == Some(folder_id) {
                                if let Some(tab) = child.get("data").and_then(|d| d.get("tab")) {
                                    let url =
                                        tab.get("savedURL").and_then(|v| v.as_str()).unwrap_or("");
                                    if !url.is_empty() {
                                        let title = child
                                            .get("title")
                                            .and_then(|v| v.as_str())
                                            .or_else(|| {
                                                tab.get("savedTitle").and_then(|v| v.as_str())
                                            })
                                            .unwrap_or(url);
                                        folder_tabs.push((title.to_owned(), url.to_owned()));
                                    }
                                }
                            }
                        }
                    }
                    folders.push(ImportedFolder {
                        name: folder_title.to_owned(),
                        tabs: folder_tabs,
                    });
                }
            }
        }

        report.spaces.push(ImportedSpace {
            id,
            name,
            icon: "✦".to_owned(),
            color_hex: "#38bdf8".to_owned(),
            pins,
            folders,
        });
    }

    Ok(report)
}

pub fn parse_chromium_bookmarks_json(
    raw: &str,
    source_name: &str,
) -> Result<MigrationReport, &'static str> {
    let root = parse_json(raw)?;
    let mut bookmarks = Vec::new();
    if let Some(roots) = root.get("roots") {
        for key in ["bookmark_bar", "other", "synced"] {
            if let Some(node) = roots.get(key) {
                collect_bookmarks_recursive(node, &mut bookmarks);
            }
        }
    }
    Ok(MigrationReport {
        source_browser: source_name.to_owned(),
        spaces: Vec::new(),
        bookmarks,
    })
}

fn collect_bookmarks_recursive(node: &JsonValue, out: &mut Vec<(String, String)>) {
    if node.get("type").and_then(|v| v.as_str()) == Some("url") {
        if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
            let name = node.get("name").and_then(|v| v.as_str()).unwrap_or(url);
            out.push((name.to_owned(), url.to_owned()));
        }
    }
    if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        for child in children {
            collect_bookmarks_recursive(child, out);
        }
    }
}

pub fn auto_import_from_disk(home: &Path) -> MigrationReport {
    let arc_path = default_arc_sidebar_path(home);
    if let Ok(raw) = fs::read_to_string(&arc_path) {
        if let Ok(mut report) = parse_arc_sidebar_json(&raw) {
            let arc_bm = home.join("Library/Application Support/Arc/User Data/Default/Bookmarks");
            if let Ok(bm_raw) = fs::read_to_string(arc_bm) {
                if let Ok(bm_rep) = parse_chromium_bookmarks_json(&bm_raw, "Arc") {
                    report.bookmarks = bm_rep.bookmarks;
                }
            }
            return report;
        }
    }

    for (name, rel) in [
        ("Chrome", "Library/Application Support/Google/Chrome/Default/Bookmarks"),
        ("Brave", "Library/Application Support/BraveSoftware/Brave-Browser/Default/Bookmarks"),
        ("Dia", "Library/Application Support/Dia/User Data/Default/Bookmarks"),
    ] {
        let p = home.join(rel);
        if let Ok(raw) = fs::read_to_string(p) {
            if let Ok(rep) = parse_chromium_bookmarks_json(&raw, name) {
                return rep;
            }
        }
    }

    MigrationReport {
        source_browser: "None".to_owned(),
        spaces: Vec::new(),
        bookmarks: Vec::new(),
    }
}
