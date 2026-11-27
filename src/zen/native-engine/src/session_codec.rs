// Fast SessionStore Tab-State Extractor & Human Relative-Time Formatter in Rust.
// Avoids allocating 50-500 KB SpiderMonkey JS objects when inspecting unloaded tab state JSON
// in `ZenFolders.mjs`, and replaces JS `formatRelativeTime`.

use crate::json::{parse_json, write_escaped_json_string, JsonValue};

/// Extracts the active history entry's `(url, title)` from a Firefox `SessionStore.getTabState(tab)` JSON string.
/// Returns `{"url":"...","title":"..."}` or `null`.
pub fn extract_session_tab_entry_json_str(state_json: &str) -> String {
    let parsed = match parse_json(state_json) {
        Ok(v) => v,
        Err(_) => return "null".to_owned(),
    };

    let entries = match parsed.get("entries").and_then(JsonValue::as_array) {
        Some(a) if !a.is_empty() => a,
        _ => {
            // Check userTypedValue fallback for unloaded pending tabs
            if let Some(typed) = parsed.get("userTypedValue").and_then(JsonValue::as_str) {
                if !typed.trim().is_empty() {
                    let mut out = String::with_capacity(typed.len() + 32);
                    out.push_str("{\"url\":");
                    write_escaped_json_string(&mut out, typed.trim());
                    out.push_str(",\"title\":\"\"}");
                    return out;
                }
            }
            return "null".to_owned();
        }
    };

    // SessionStore `index` is 1-based; clamp safely into bounds.
    let one_based = parsed
        .get("index")
        .and_then(JsonValue::as_i64)
        .unwrap_or(entries.len() as i64);
    let target_idx = (one_based.saturating_sub(1).max(0) as usize).min(entries.len() - 1);
    let chosen = &entries[target_idx];

    let url = chosen
        .get("url")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .trim();
    if url.is_empty() {
        return "null".to_owned();
    }
    let title = chosen
        .get("title")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .trim();

    let mut out = String::with_capacity(url.len() + title.len() + 32);
    out.push_str("{\"url\":");
    write_escaped_json_string(&mut out, url);
    out.push_str(",\"title\":");
    write_escaped_json_string(&mut out, title);
    out.push('}');
    out
}

/// Exact drop-in Rust implementation of `formatRelativeTime(timestamp)` in `ZenFolders.mjs`.
pub fn format_relative_time_str(timestamp_ms: i64, now_ms: i64) -> String {
    let diff_ms = now_ms.saturating_sub(timestamp_ms).max(0);
    let sec = diff_ms / 1000;
    if sec < 60 {
        return "Just now".to_owned();
    }

    let min = sec / 60;
    if min < 60 {
        return format!("{} minute{} ago", min, if min == 1 { "" } else { "s" });
    }

    let hour = min / 60;
    if hour < 24 {
        return format!("{} hour{} ago", hour, if hour == 1 { "" } else { "s" });
    }

    let day = hour / 24;
    if day < 30 {
        return format!("{} day{} ago", day, if day == 1 { "" } else { "s" });
    }

    let month = day / 30;
    format!("{} month{} ago", month, if month == 1 { "" } else { "s" })
}

/// Collapses consecutive ASCII/Unicode whitespace into single spaces and trims ends
/// (used by inline tab/group label renaming in `ZenTabRenamer.mjs`).
pub fn normalize_label_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = true;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}
