// Resident Rust Emoji & Workspace SVG Icon Search Engine.
// Eliminates the O(N^2) per-keystroke JS filter+sort+find bottleneck in `ZenEmojiPicker.mjs`.

use std::fmt::Write as _;
use std::sync::Mutex;

use crate::json::{parse_json, write_escaped_json_string, JsonValue};

struct IndexedEmoji {
    idx: u32,
    order: i32,
    tags_lower: Vec<Vec<u8>>,
}

static EMOJI_INDEX: Mutex<Vec<IndexedEmoji>> = Mutex::new(Vec::new());

struct SvgIconMeta {
    file: &'static str,
    keywords: &'static [&'static str],
}

const SVG_ICON_CATALOG: &[SvgIconMeta] = &[
    SvgIconMeta { file: "airplane.svg", keywords: &["airplane", "flight", "travel", "plane", "trip", "airport"] },
    SvgIconMeta { file: "american-football.svg", keywords: &["football", "sports", "nfl", "game"] },
    SvgIconMeta { file: "baseball.svg", keywords: &["baseball", "sports", "ball", "mlb"] },
    SvgIconMeta { file: "basket.svg", keywords: &["basket", "shopping", "cart", "store", "buy", "groceries"] },
    SvgIconMeta { file: "bed.svg", keywords: &["bed", "sleep", "hotel", "rest", "night"] },
    SvgIconMeta { file: "bell.svg", keywords: &["bell", "notification", "alert", "alarm", "reminder"] },
    SvgIconMeta { file: "bookmark.svg", keywords: &["bookmark", "saved", "read", "later", "favorite"] },
    SvgIconMeta { file: "book.svg", keywords: &["book", "reading", "library", "study", "docs", "wiki", "novel"] },
    SvgIconMeta { file: "briefcase.svg", keywords: &["briefcase", "work", "job", "business", "office", "career"] },
    SvgIconMeta { file: "brush.svg", keywords: &["brush", "paint", "art", "design", "creative", "draw"] },
    SvgIconMeta { file: "bug.svg", keywords: &["bug", "debug", "issue", "qa", "test", "error"] },
    SvgIconMeta { file: "build.svg", keywords: &["build", "tools", "wrench", "settings", "fix", "engineering"] },
    SvgIconMeta { file: "cafe.svg", keywords: &["cafe", "coffee", "tea", "drink", "break", "chill"] },
    SvgIconMeta { file: "call.svg", keywords: &["call", "phone", "voice", "contact", "support"] },
    SvgIconMeta { file: "card.svg", keywords: &["card", "credit", "payment", "bank", "billing", "finance"] },
    SvgIconMeta { file: "chat.svg", keywords: &["chat", "message", "social", "talk", "discord", "slack", "dm"] },
    SvgIconMeta { file: "checkbox.svg", keywords: &["checkbox", "todo", "task", "done", "check", "list"] },
    SvgIconMeta { file: "circle.svg", keywords: &["circle", "dot", "minimal", "round", "shape"] },
    SvgIconMeta { file: "cloud.svg", keywords: &["cloud", "weather", "server", "hosting", "drive", "storage"] },
    SvgIconMeta { file: "code.svg", keywords: &["code", "dev", "programming", "software", "github", "git", "rust"] },
    SvgIconMeta { file: "coins.svg", keywords: &["coins", "money", "crypto", "finance", "wealth", "budget"] },
    SvgIconMeta { file: "construct.svg", keywords: &["construct", "hammer", "build", "maker", "project"] },
    SvgIconMeta { file: "cutlery.svg", keywords: &["cutlery", "food", "restaurant", "recipe", "cooking", "dinner"] },
    SvgIconMeta { file: "egg.svg", keywords: &["egg", "breakfast", "food", "easter"] },
    SvgIconMeta { file: "extension-puzzle.svg", keywords: &["extension", "puzzle", "plugin", "addon", "mod"] },
    SvgIconMeta { file: "eye.svg", keywords: &["eye", "view", "watch", "vision", "privacy", "preview"] },
    SvgIconMeta { file: "fast-food.svg", keywords: &["fast-food", "burger", "lunch", "snacks", "delivery"] },
    SvgIconMeta { file: "fish.svg", keywords: &["fish", "ocean", "aquarium", "nature", "sea"] },
    SvgIconMeta { file: "flag.svg", keywords: &["flag", "milestone", "goal", "country", "mark"] },
    SvgIconMeta { file: "flame.svg", keywords: &["flame", "fire", "hot", "trending", "popular", "streak"] },
    SvgIconMeta { file: "flask.svg", keywords: &["flask", "science", "lab", "research", "ai", "chemistry", "experiment"] },
    SvgIconMeta { file: "folder.svg", keywords: &["folder", "files", "archive", "directory", "group"] },
    SvgIconMeta { file: "game-controller.svg", keywords: &["game", "gaming", "controller", "play", "steam", "console"] },
    SvgIconMeta { file: "globe-1.svg", keywords: &["globe", "world", "web", "internet", "earth"] },
    SvgIconMeta { file: "globe.svg", keywords: &["globe", "browser", "network", "international", "translate"] },
    SvgIconMeta { file: "grid-2x2.svg", keywords: &["grid", "dashboard", "apps", "tiles", "layout"] },
    SvgIconMeta { file: "grid-3x3.svg", keywords: &["grid", "matrix", "gallery", "overview"] },
    SvgIconMeta { file: "heart.svg", keywords: &["heart", "love", "health", "like", "wellness"] },
    SvgIconMeta { file: "ice-cream.svg", keywords: &["ice-cream", "dessert", "sweet", "summer"] },
    SvgIconMeta { file: "image.svg", keywords: &["image", "photo", "gallery", "photography", "camera", "wallpaper"] },
    SvgIconMeta { file: "inbox.svg", keywords: &["inbox", "tray", "triage", "capture", "mail"] },
    SvgIconMeta { file: "key.svg", keywords: &["key", "security", "password", "auth", "login", "vault"] },
    SvgIconMeta { file: "layers.svg", keywords: &["layers", "stack", "architecture", "design", "ui"] },
    SvgIconMeta { file: "leaf.svg", keywords: &["leaf", "nature", "eco", "green", "plant", "garden"] },
    SvgIconMeta { file: "lightning.svg", keywords: &["lightning", "bolt", "fast", "speed", "velo", "energy", "power"] },
    SvgIconMeta { file: "location.svg", keywords: &["location", "pin", "maps", "place", "gps", "navigation"] },
    SvgIconMeta { file: "lock-closed.svg", keywords: &["lock", "private", "secure", "encrypted", "vault"] },
    SvgIconMeta { file: "logo-rss.svg", keywords: &["rss", "feed", "news", "blog", "subscribe"] },
    SvgIconMeta { file: "logo-usd.svg", keywords: &["usd", "dollar", "money", "stocks", "trading", "price"] },
    SvgIconMeta { file: "mail.svg", keywords: &["mail", "email", "gmail", "newsletter", "letter"] },
    SvgIconMeta { file: "map.svg", keywords: &["map", "directions", "atlas", "route", "explore"] },
    SvgIconMeta { file: "megaphone.svg", keywords: &["megaphone", "marketing", "announce", "pr", "launch"] },
    SvgIconMeta { file: "moon.svg", keywords: &["moon", "night", "dark", "focus", "sleep"] },
    SvgIconMeta { file: "music.svg", keywords: &["music", "audio", "spotify", "song", "podcast", "playlist"] },
    SvgIconMeta { file: "navigate.svg", keywords: &["navigate", "compass", "arrow", "direction", "safari"] },
    SvgIconMeta { file: "nuclear.svg", keywords: &["nuclear", "atomic", "physics", "energy", "hazard"] },
    SvgIconMeta { file: "page.svg", keywords: &["page", "document", "notes", "article", "paper", "text"] },
    SvgIconMeta { file: "palette.svg", keywords: &["palette", "color", "figma", "theme", "ui", "ux"] },
    SvgIconMeta { file: "paw.svg", keywords: &["paw", "pet", "dog", "cat", "animal"] },
    SvgIconMeta { file: "people.svg", keywords: &["people", "team", "community", "family", "friends", "hr"] },
    SvgIconMeta { file: "pizza.svg", keywords: &["pizza", "food", "slice", "party"] },
    SvgIconMeta { file: "planet.svg", keywords: &["planet", "space", "astronomy", "cosmos", "orbit"] },
    SvgIconMeta { file: "present.svg", keywords: &["present", "gift", "wishlist", "birthday", "holiday"] },
    SvgIconMeta { file: "rocket.svg", keywords: &["rocket", "startup", "launch", "ship", "space", "boost"] },
    SvgIconMeta { file: "school.svg", keywords: &["school", "university", "college", "class", "course", "education", "learn"] },
    SvgIconMeta { file: "shapes.svg", keywords: &["shapes", "geometry", "blocks", "components"] },
    SvgIconMeta { file: "shirt.svg", keywords: &["shirt", "fashion", "clothes", "apparel", "style"] },
    SvgIconMeta { file: "skull.svg", keywords: &["skull", "danger", "pirate", "halloween"] },
    SvgIconMeta { file: "squares.svg", keywords: &["squares", "windows", "spaces", "multitask"] },
    SvgIconMeta { file: "square.svg", keywords: &["square", "box", "frame", "clean"] },
    SvgIconMeta { file: "star-1.svg", keywords: &["star", "sparkle", "featured", "highlight"] },
    SvgIconMeta { file: "star.svg", keywords: &["star", "favorite", "top", "rating", "important"] },
    SvgIconMeta { file: "stats-chart.svg", keywords: &["stats", "chart", "analytics", "metrics", "data", "stocks"] },
    SvgIconMeta { file: "sun.svg", keywords: &["sun", "day", "light", "morning", "weather"] },
    SvgIconMeta { file: "tada.svg", keywords: &["tada", "party", "celebrate", "congrats", "event"] },
    SvgIconMeta { file: "terminal.svg", keywords: &["terminal", "cli", "shell", "bash", "console", "server", "ssh"] },
    SvgIconMeta { file: "ticket.svg", keywords: &["ticket", "cinema", "movie", "concert", "event", "pass"] },
    SvgIconMeta { file: "time.svg", keywords: &["time", "clock", "schedule", "calendar", "history", "pomodoro"] },
    SvgIconMeta { file: "trash.svg", keywords: &["trash", "delete", "archive", "cleanup"] },
    SvgIconMeta { file: "triangle.svg", keywords: &["triangle", "delta", "vercel", "prism"] },
    SvgIconMeta { file: "video.svg", keywords: &["video", "youtube", "movie", "stream", "cinema", "tv"] },
    SvgIconMeta { file: "volume-high.svg", keywords: &["volume", "sound", "speaker", "audio"] },
    SvgIconMeta { file: "wallet.svg", keywords: &["wallet", "bank", "budget", "pay", "expenses"] },
    SvgIconMeta { file: "warning.svg", keywords: &["warning", "alert", "caution", "important"] },
    SvgIconMeta { file: "water.svg", keywords: &["water", "drop", "liquid", "zen", "hydration"] },
    SvgIconMeta { file: "weight.svg", keywords: &["weight", "gym", "fitness", "workout", "training"] },
];

#[inline]
fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.len() < needle.len() {
        return false;
    }
    let first = needle[0];
    let limit = haystack.len() - needle.len();
    let mut i = 0;
    while i <= limit {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            return true;
        }
        i += 1;
    }
    false
}

/// Loads `ZenEmojisData` (`[{"emoji":"😀","tags":["smile",...],"order":1}, ...]`) once into Rust memory.
pub fn load_emoji_index_json_str(input: &str) -> usize {
    let parsed = match parse_json(input) {
        Ok(v) => v,
        Err(_) => return 0,
    };
    let arr = match parsed.as_array() {
        Some(a) => a,
        None => return 0,
    };

    let mut entries = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let order = item
            .get("order")
            .and_then(JsonValue::as_i64)
            .unwrap_or(idx as i64) as i32;
        let mut tags_lower = Vec::new();
        if let Some(tags) = item.get("tags").and_then(JsonValue::as_array) {
            tags_lower.reserve(tags.len());
            for t in tags {
                if let Some(s) = t.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        tags_lower.push(trimmed.to_ascii_lowercase().into_bytes());
                    }
                }
            }
        }
        entries.push(IndexedEmoji {
            idx: idx as u32,
            order,
            tags_lower,
        });
    }

    let count = entries.len();
    if let Ok(mut guard) = EMOJI_INDEX.lock() {
        *guard = entries;
    }
    count
}

/// Searches both the resident emoji index and the built-in SVG icon catalog in a single FFI call.
/// Returns `{"emojis":[[idx,order],...],"icons":["code.svg",...]}` ordered by relevance + canonical order.
pub fn query_emoji_and_icons_json_str(raw_query: &str) -> String {
    let q = raw_query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return "{\"emojis\":null,\"icons\":null}".to_owned();
    }
    let tokens: Vec<&[u8]> = q
        .split_whitespace()
        .map(|s| s.as_bytes())
        .filter(|b| !b.is_empty())
        .collect();
    if tokens.is_empty() {
        return "{\"emojis\":null,\"icons\":null}".to_owned();
    }

    let mut matched_emojis: Vec<(i32, i32, u32)> = Vec::new();
    if let Ok(guard) = EMOJI_INDEX.lock() {
        matched_emojis.reserve(guard.len().min(128));
        for item in guard.iter() {
            // Every query token must match at least one tag on this emoji.
            let mut all_ok = true;
            let mut prefix_bonus = 0i32;
            for &tok in &tokens {
                let mut tok_hit = false;
                for tag in &item.tags_lower {
                    if tag == tok {
                        tok_hit = true;
                        prefix_bonus += 4;
                        break;
                    } else if tag.starts_with(tok) {
                        tok_hit = true;
                        prefix_bonus += 2;
                        break;
                    } else if contains_subslice(tag, tok) {
                        tok_hit = true;
                        break;
                    }
                }
                if !tok_hit {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                matched_emojis.push((-prefix_bonus, item.order, item.idx));
            }
        }
    }
    matched_emojis.sort_unstable();

    let mut matched_icons: Vec<(i32, &'static str)> = Vec::new();
    for meta in SVG_ICON_CATALOG {
        let mut all_ok = true;
        let mut bonus = 0i32;
        for &tok in &tokens {
            let mut hit = false;
            for &kw in meta.keywords {
                let kw_b = kw.as_bytes();
                if kw_b == tok {
                    hit = true;
                    bonus += 4;
                    break;
                } else if kw_b.starts_with(tok) {
                    hit = true;
                    bonus += 2;
                    break;
                } else if contains_subslice(kw_b, tok) {
                    hit = true;
                    break;
                }
            }
            if !hit {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            matched_icons.push((-bonus, meta.file));
        }
    }
    matched_icons.sort_unstable();

    let mut out = String::with_capacity(matched_emojis.len() * 12 + matched_icons.len() * 18 + 32);
    out.push_str("{\"emojis\":[");
    for (rank, &(_, order, idx)) in matched_emojis.iter().enumerate() {
        if rank > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{},{}]", idx, rank as i32 * 10 + (order.min(9)));
    }
    out.push_str("],\"icons\":[");
    for (i, &(_, file)) in matched_icons.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_escaped_json_string(&mut out, file);
    }
    out.push_str("]}");
    out
}
