// High-speed multi-token Tab Search & Relevance Ranking Engine in Rust.
// Supports both one-shot JSON queries and a resident pre-folded in-memory index
// (`load_search_index` + `query_search_index`) for zero-serialization per-keystroke search.

use std::fmt::Write as _;
use std::sync::Mutex;

use crate::json::{parse_json, JsonValue};
use crate::matcher::{contains_ascii_ci, fold_ascii};

#[inline]
fn starts_with_ascii_ci(haystack: &[u8], prefix_lower: &[u8]) -> bool {
    if haystack.len() < prefix_lower.len() {
        return false;
    }
    for i in 0..prefix_lower.len() {
        if fold_ascii(haystack[i]) != prefix_lower[i] {
            return false;
        }
    }
    true
}

#[inline]
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    let nlen = needle.len();
    if nlen == 0 {
        return true;
    }
    if haystack.len() < nlen {
        return false;
    }
    let first = needle[0];
    let limit = haystack.len() - nlen;
    let mut i = 0;
    while i <= limit {
        if haystack[i] == first && &haystack[i..i + nlen] == needle {
            return true;
        }
        i += 1;
    }
    false
}

struct IndexedTab {
    id: i32,
    title_len: u32,
    flags: u8, // bit 0: activeWs, bit 1: selected
    title_lower: Vec<u8>,
    domain_lower: Vec<u8>,
    url_lower: Vec<u8>,
    group_lower: Vec<u8>,
    space_lower: Vec<u8>,
}

static RESIDENT_INDEX: Mutex<Vec<IndexedTab>> = Mutex::new(Vec::new());

/// Loads the tab snapshot once into resident WASM/native memory with pre-lowercased byte slices.
pub fn load_search_index_json_str(input: &str) -> usize {
    let parsed = match parse_json(input) {
        Ok(v) => v,
        Err(_) => return 0,
    };
    let tabs_arr = match parsed.as_array().or_else(|| parsed.get("tabs").and_then(JsonValue::as_array)) {
        Some(a) => a,
        None => return 0,
    };

    let mut next = Vec::with_capacity(tabs_arr.len());
    for (pos, item) in tabs_arr.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(JsonValue::as_i64)
            .unwrap_or(pos as i64) as i32;
        let title = item.get("title").and_then(JsonValue::as_str).unwrap_or("");
        let domain = item.get("domain").and_then(JsonValue::as_str).unwrap_or("");
        let url = item.get("url").and_then(JsonValue::as_str).unwrap_or("");
        let group = item.get("group").and_then(JsonValue::as_str).unwrap_or("");
        let space = item.get("space").and_then(JsonValue::as_str).unwrap_or("");
        let active_ws = item
            .get("activeWs")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let selected = item
            .get("selected")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);

        let flags = (if active_ws { 1 } else { 0 }) | (if selected { 2 } else { 0 });
        next.push(IndexedTab {
            id,
            title_len: title.len() as u32,
            flags,
            title_lower: title.to_ascii_lowercase().into_bytes(),
            domain_lower: domain.to_ascii_lowercase().into_bytes(),
            url_lower: url.to_ascii_lowercase().into_bytes(),
            group_lower: group.to_ascii_lowercase().into_bytes(),
            space_lower: space.to_ascii_lowercase().into_bytes(),
        });
    }

    let count = next.len();
    if let Ok(mut guard) = RESIDENT_INDEX.lock() {
        *guard = next;
    }
    count
}

/// Queries the resident index using ONLY the raw query bytes (zero JSON parsing per keystroke!).
/// Returns ranked matching tab IDs as a Vec<i32>.
pub fn query_resident_index(raw_query: &str, limit: usize) -> Vec<i32> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() || limit == 0 {
        return Vec::new();
    }

    let lower_query = trimmed.to_ascii_lowercase();
    let full_q = lower_query.as_bytes();
    let tokens: Vec<&[u8]> = lower_query
        .split_whitespace()
        .map(|t| t.as_bytes())
        .filter(|b| !b.is_empty())
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }

    let guard = match RESIDENT_INDEX.lock() {
        Ok(g) => g,
        Err(_) => return Vec::new(),
    };
    if guard.is_empty() {
        return Vec::new();
    }

    let cap = limit.clamp(1, 200);
    let mut scored: Vec<(i32, u32, i32)> = Vec::with_capacity(guard.len().min(64));

    for tab in guard.iter() {
        let mut all_matched = true;
        let mut token_bonus: i32 = 0;

        for &tok in &tokens {
            let in_title = contains_bytes(&tab.title_lower, tok);
            let in_domain = !in_title && contains_bytes(&tab.domain_lower, tok);
            let in_group = !in_title && !in_domain && contains_bytes(&tab.group_lower, tok);
            let in_url =
                !in_title && !in_domain && !in_group && contains_bytes(&tab.url_lower, tok);
            let in_space = !in_title
                && !in_domain
                && !in_group
                && !in_url
                && contains_bytes(&tab.space_lower, tok);

            if !(in_title || in_domain || in_group || in_url || in_space) {
                all_matched = false;
                break;
            }
            if in_title {
                token_bonus += 4;
            } else if in_domain {
                token_bonus += 3;
            } else if in_group {
                token_bonus += 2;
            } else {
                token_bonus += 1;
            }
        }

        if !all_matched {
            continue;
        }

        let mut score = token_bonus;
        if tab.title_lower.starts_with(full_q) {
            score += 8;
        } else if tab.domain_lower.starts_with(full_q) {
            score += 6;
        } else if tab.group_lower.starts_with(full_q) {
            score += 5;
        }
        if (tab.flags & 1) != 0 {
            score += 3;
        }
        if (tab.flags & 2) != 0 {
            score += 1;
        }

        scored.push((-score, tab.title_len, tab.id));
    }

    if scored.len() > cap {
        scored.select_nth_unstable(cap);
        scored.truncate(cap);
    }
    scored.sort_unstable();

    scored.into_iter().map(|(_, _, id)| id).collect()
}

pub fn query_resident_index_json_str(raw_query: &str, limit: usize) -> String {
    let ids = query_resident_index(raw_query, limit);
    let mut out = String::with_capacity(ids.len() * 6 + 2);
    out.push('[');
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", id);
    }
    out.push(']');
    out
}

pub fn search_tabs_json_str(input: &str) -> String {
    let parsed = match parse_json(input) {
        Ok(v) => v,
        Err(_) => return "[]".to_owned(),
    };

    let raw_query = parsed
        .get("query")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .trim();
    if raw_query.is_empty() {
        return "[]".to_owned();
    }

    let limit = parsed
        .get("limit")
        .and_then(JsonValue::as_i64)
        .unwrap_or(18)
        .clamp(1, 200) as usize;

    let tabs = match parsed.get("tabs").and_then(JsonValue::as_array) {
        Some(a) if !a.is_empty() => a,
        _ => return "[]".to_owned(),
    };

    let lower_query = raw_query.to_ascii_lowercase();
    let tokens: Vec<&[u8]> = lower_query
        .split_whitespace()
        .map(|t| t.as_bytes())
        .filter(|b| !b.is_empty())
        .collect();
    if tokens.is_empty() {
        return "[]".to_owned();
    }
    let full_query_bytes = lower_query.as_bytes();

    let mut scored: Vec<(i32, usize, i64)> = Vec::with_capacity(tabs.len().min(64));

    for (pos, item) in tabs.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(JsonValue::as_i64)
            .unwrap_or(pos as i64);
        let title = item.get("title").and_then(JsonValue::as_str).unwrap_or("");
        let domain = item.get("domain").and_then(JsonValue::as_str).unwrap_or("");
        let url = item.get("url").and_then(JsonValue::as_str).unwrap_or("");
        let group = item.get("group").and_then(JsonValue::as_str).unwrap_or("");
        let space = item.get("space").and_then(JsonValue::as_str).unwrap_or("");

        let title_b = title.as_bytes();
        let domain_b = domain.as_bytes();
        let url_b = url.as_bytes();
        let group_b = group.as_bytes();
        let space_b = space.as_bytes();

        let mut all_matched = true;
        let mut token_bonus: i32 = 0;

        for &tok in &tokens {
            let in_title = contains_ascii_ci(title_b, tok);
            let in_domain = !in_title && contains_ascii_ci(domain_b, tok);
            let in_group = !in_title && !in_domain && contains_ascii_ci(group_b, tok);
            let in_url = !in_title && !in_domain && !in_group && contains_ascii_ci(url_b, tok);
            let in_space =
                !in_title && !in_domain && !in_group && !in_url && contains_ascii_ci(space_b, tok);

            if !(in_title || in_domain || in_group || in_url || in_space) {
                all_matched = false;
                break;
            }
            if in_title {
                token_bonus += 4;
            } else if in_domain {
                token_bonus += 3;
            } else if in_group {
                token_bonus += 2;
            } else {
                token_bonus += 1;
            }
        }

        if !all_matched {
            continue;
        }

        let mut score = token_bonus;
        if starts_with_ascii_ci(title_b, full_query_bytes) {
            score += 8;
        } else if starts_with_ascii_ci(domain_b, full_query_bytes) {
            score += 6;
        } else if starts_with_ascii_ci(group_b, full_query_bytes) {
            score += 5;
        }

        if item
            .get("activeWs")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false)
        {
            score += 3;
        }
        if item
            .get("selected")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false)
        {
            score += 1;
        }

        scored.push((-score, title.len(), id));
    }

    if scored.len() > limit {
        scored.select_nth_unstable(limit);
        scored.truncate(limit);
    }
    scored.sort_unstable();

    let mut out = String::with_capacity(scored.len() * 6 + 2);
    out.push('[');
    for (i, &(_, _, id)) in scored.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", id);
    }
    out.push(']');
    out
}
