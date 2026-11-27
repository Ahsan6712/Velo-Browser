// Multi-Factor Idle-Tab Eviction & Working-Set Memory Scheduler in Rust.
// Replaces JS `#collectIdleCandidateTabs()` in `ZenStartup.mjs` with deterministic,
// zero-GC working-set scoring.

use std::fmt::Write as _;

use crate::json::{parse_json, JsonValue};

#[derive(Debug, Clone)]
pub struct IdleTabCandidate {
    pub id: i64,
    pub last_accessed_ms: i64,
    pub is_active_workspace: bool,
    pub in_active_group: bool,
    pub retention_score: i64,
}

/// Evaluates open tabs and returns the ordered list of tab IDs that should be unloaded
/// to reclaim memory while keeping the user's active working set warm.
///
/// Expected input JSON:
/// `{ "nowMs": 1700000000000, "minInactiveMs": 900000, "keepWarmCount": 3, "tabs": [ ... ] }`
pub fn select_idle_tabs_to_unload_json_str(input: &str) -> String {
    let parsed = match parse_json(input) {
        Ok(v) => v,
        Err(_) => return "[]".to_owned(),
    };

    let now_ms = parsed
        .get("nowMs")
        .and_then(JsonValue::as_i64)
        .unwrap_or(0);
    let min_inactive_ms = parsed
        .get("minInactiveMs")
        .and_then(JsonValue::as_i64)
        .unwrap_or(900_000)
        .max(10_000);
    let keep_warm_count = parsed
        .get("keepWarmCount")
        .and_then(JsonValue::as_i64)
        .unwrap_or(3)
        .max(0) as usize;

    let tabs_arr = match parsed.get("tabs").and_then(JsonValue::as_array) {
        Some(a) if !a.is_empty() => a,
        _ => return "[]".to_owned(),
    };

    let mut eligible: Vec<IdleTabCandidate> = Vec::with_capacity(tabs_arr.len());

    for (pos, item) in tabs_arr.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(JsonValue::as_i64)
            .unwrap_or(pos as i64);

        // Hard protection flags — never unload active, pinned, favorite, essential, audio, PiP, or already-pending tabs.
        let protected = item.get("selected").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("closing").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("pinned").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("favorite").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("essential").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("pending").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("empty").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("soundPlaying").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("pip").and_then(JsonValue::as_bool).unwrap_or(false)
            || item.get("busy").and_then(JsonValue::as_bool).unwrap_or(false);

        if protected {
            continue;
        }

        let last_accessed = item
            .get("lastAccessed")
            .and_then(JsonValue::as_i64)
            .unwrap_or(0);
        if last_accessed <= 0 {
            continue;
        }

        let idle_ms = now_ms.saturating_sub(last_accessed);
        if idle_ms <= min_inactive_ms {
            continue;
        }

        let is_active_ws = item
            .get("activeWs")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let in_active_group = item
            .get("inActiveGroup")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);

        // Higher retention_score = keep warm first.
        // Active-workspace and active-group tabs get synthetic recency boosts (2 min and 90 sec respectively)
        // so background workspace clutter unloads before the current workspace's working set.
        let bonus_ms = (if is_active_ws { 120_000 } else { 0 })
            + (if in_active_group { 90_000 } else { 0 });
        let retention_score = last_accessed.saturating_add(bonus_ms);

        eligible.push(IdleTabCandidate {
            id,
            last_accessed_ms: last_accessed,
            is_active_workspace: is_active_ws,
            in_active_group,
            retention_score,
        });
    }

    if eligible.len() <= keep_warm_count {
        return "[]".to_owned();
    }

    // Sort descending by retention_score (warmest tabs first), then slice past keep_warm_count.
    eligible.sort_unstable_by(|a, b| {
        b.retention_score
            .cmp(&a.retention_score)
            .then_with(|| b.last_accessed_ms.cmp(&a.last_accessed_ms))
    });

    let to_unload = &eligible[keep_warm_count..];
    let mut out = String::with_capacity(to_unload.len() * 6 + 2);
    out.push('[');
    for (i, cand) in to_unload.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", cand.id);
    }
    out.push(']');
    out
}
