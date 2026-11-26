// O(N) Rust Tab Organizer Engine preserving exact semantic prototypes, icons,
// existing-folder loyalty, domain clustering, topic extraction, and lossless indexing.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

use crate::json::{parse_json, write_escaped_json_string, JsonValue};
use crate::matcher::{contains_ascii_ci, AhoCorasick};

pub struct Prototype {
    pub name: &'static str,
    pub icon: &'static str,
    pub keywords: &'static [&'static str],
}

pub const PROTOTYPES: &[Prototype] = &[
    Prototype {
        name: "Development",
        icon: "code.svg",
        keywords: &[
            "github",
            "gitlab",
            "stackoverflow",
            "localhost",
            "127.0.0.1",
            "vercel",
            "netlify",
            "cloudflare",
            "npm",
            "crates.io",
            "pypi",
            "docker",
            "kubernetes",
            "pull request",
            "commit",
            "compiler",
            "rust",
            "swift",
            "python",
            "typescript",
            "javascript",
            "react",
            "nextjs",
            "xcode",
        ],
    },
    Prototype {
        name: "AI & Research",
        icon: "flask.svg",
        keywords: &[
            "chatgpt",
            "openai",
            "claude.ai",
            "anthropic",
            "gemini.google",
            "perplexity",
            "huggingface",
            "arxiv",
            "kaggle",
            "pytorch",
            "tensorflow",
            "machine learning",
            "llm",
            "neural",
            "ollama",
            "deepmind",
        ],
    },
    Prototype {
        name: "Design & UI",
        icon: "palette.svg",
        keywords: &[
            "figma",
            "dribbble",
            "behance",
            "canva",
            "framer",
            "spline",
            "unsplash",
            "pinterest",
            "font",
            "typography",
            "tailwind",
            "css",
            "color",
            "icon",
            "shader",
        ],
    },
    Prototype {
        name: "Work & Docs",
        icon: "briefcase.svg",
        keywords: &[
            "notion.so",
            "docs.google",
            "sheets.google",
            "slides.google",
            "drive.google",
            "linear.app",
            "jira",
            "atlassian",
            "trello",
            "asana",
            "monday.com",
            "airtable",
            "dropbox",
            "calendar.google",
            "zoom.us",
            "meet.google",
        ],
    },
    Prototype {
        name: "Mail & Inbox",
        icon: "mail.svg",
        keywords: &[
            "mail.google",
            "gmail",
            "outlook.",
            "proton.me",
            "fastmail",
            "icloud.com/mail",
            "hey.com",
            "inbox",
        ],
    },
    Prototype {
        name: "Video & Media",
        icon: "video.svg",
        keywords: &[
            "youtube.com",
            "youtu.be",
            "netflix.com",
            "twitch.tv",
            "vimeo.com",
            "disneyplus",
            "hulu",
            "max.com",
            "primevideo",
            "plex",
            "letterboxd",
        ],
    },
    Prototype {
        name: "Music & Audio",
        icon: "music.svg",
        keywords: &[
            "spotify.com",
            "music.apple",
            "soundcloud.com",
            "bandcamp",
            "tidal.com",
            "last.fm",
            "podcast",
            "lofi",
            "lo-fi",
            "playlist",
            "radio",
        ],
    },
    Prototype {
        name: "Social & Chat",
        icon: "chat.svg",
        keywords: &[
            "reddit.com",
            "x.com",
            "twitter.com",
            "discord.com",
            "slack.com",
            "threads.net",
            "bsky.app",
            "mastodon",
            "instagram.com",
            "facebook.com",
            "linkedin.com",
            "whatsapp",
            "telegram",
            "messenger",
        ],
    },
    Prototype {
        name: "Reading & News",
        icon: "book.svg",
        keywords: &[
            "wikipedia.org",
            "news.ycombinator",
            "substack.com",
            "medium.com",
            "nytimes.com",
            "bbc.",
            "theverge.com",
            "arstechnica.com",
            "wired.com",
            "techcrunch",
            "bloomberg",
            "reuters",
            "goodreads",
        ],
    },
    Prototype {
        name: "Shopping",
        icon: "basket.svg",
        keywords: &[
            "amazon.",
            "ebay.",
            "walmart.",
            "target.com",
            "aliexpress",
            "etsy.com",
            "shopify",
            "bestbuy",
            "newegg",
            "cart",
            "checkout",
        ],
    },
    Prototype {
        name: "Finance",
        icon: "stats-chart.svg",
        keywords: &[
            "stripe.com",
            "paypal.com",
            "coinbase",
            "binance",
            "tradingview",
            "robinhood",
            "fidelity",
            "chase.com",
            "wise.com",
            "revolut",
            "yahoo.com/finance",
        ],
    },
    Prototype {
        name: "Gaming",
        icon: "game-controller.svg",
        keywords: &[
            "steampowered",
            "steamcommunity",
            "epicgames",
            "itch.io",
            "ign.com",
            "gamespot",
            "kotaku",
            "chess.com",
            "nexusmods",
            "roblox",
            "minecraft",
        ],
    },
    Prototype {
        name: "Travel & Maps",
        icon: "airplane.svg",
        keywords: &[
            "maps.google",
            "airbnb.",
            "booking.com",
            "expedia",
            "skyscanner",
            "kayak",
            "tripadvisor",
            "flight",
            "airline",
            "hotel",
        ],
    },
    Prototype {
        name: "Learning",
        icon: "school.svg",
        keywords: &[
            "coursera",
            "edx.org",
            "udemy",
            "khanacademy",
            "canvas",
            "blackboard",
            "duolingo",
            "leetcode",
            "tutorial",
            "course",
            ".edu",
        ],
    },
];

const STOP_WORDS: &[&str] = &[
    "tab", "page", "home", "index", "new", "site", "web", "app", "online", "free", "official",
    "best", "top", "login", "sign", "dashboard", "untitled", "google", "search", "http", "https",
    "www", "com", "org", "net", "io", "the", "and", "for", "with", "from", "that", "this", "into",
    "about", "your", "part", "more", "view", "all",
];

fn prototype_matcher() -> &'static AhoCorasick {
    static MATCHER: OnceLock<AhoCorasick> = OnceLock::new();
    MATCHER.get_or_init(|| {
        let mut pairs = Vec::with_capacity(200);
        for (idx, proto) in PROTOTYPES.iter().enumerate() {
            for &kw in proto.keywords {
                pairs.push((kw, idx as u16));
            }
        }
        AhoCorasick::build(pairs)
    })
}

#[derive(Debug, Clone)]
pub struct TabInput {
    pub index: i64,
    pub title: String,
    pub domain: String,
}

#[derive(Debug, Clone)]
pub struct ExistingFolder {
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabGroupOutput {
    pub name: String,
    pub icon: String,
    pub indices: Vec<i64>,
}

#[inline]
fn is_stopword(lower: &str) -> bool {
    STOP_WORDS.iter().any(|&w| w == lower)
}

fn infer_icon(name: &str, tabs: &[&TabInput], matcher: &AhoCorasick) -> &'static str {
    for proto in PROTOTYPES {
        if proto.name.eq_ignore_ascii_case(name) {
            return proto.icon;
        }
    }
    if let Some(pid) = matcher.find_best_two(name, "") {
        return PROTOTYPES[pid as usize].icon;
    }
    for tab in tabs {
        if let Some(pid) = matcher.find_best_two(&tab.title, &tab.domain) {
            return PROTOTYPES[pid as usize].icon;
        }
    }
    "folder.svg"
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out = String::with_capacity(s.len());
            for ch in first.to_uppercase() {
                out.push(ch);
            }
            out.push_str(chars.as_str());
            out
        }
    }
}

fn root_domain_label(domain: &str) -> &str {
    let trimmed = domain.trim();
    let stripped = if trimmed.len() >= 4 && trimmed[..4].eq_ignore_ascii_case("www.") {
        &trimmed[4..]
    } else {
        trimmed
    };
    stripped.split('.').next().unwrap_or("")
}

fn extract_dominant_topic(tabs: &[&TabInput]) -> Option<String> {
    if tabs.len() < 2 {
        return None;
    }
    let mut counts: HashMap<String, (usize, String)> = HashMap::with_capacity(16);
    for tab in tabs {
        // Count each normalized token at most once per tab title to avoid repetitive titles skewing topic.
        let bytes = tab.title.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        while i < len {
            while i < len && !bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                i += 1;
            }
            let word = &tab.title[start..i];
            let trimmed = word.trim_matches('-');
            if trimmed.len() >= 3 && trimmed.as_bytes().iter().any(|b| b.is_ascii_alphabetic()) {
                let lower = trimmed.to_ascii_lowercase();
                if !is_stopword(&lower) {
                    let entry = counts
                        .entry(lower)
                        .or_insert_with(|| (0, capitalize_first(trimmed)));
                    entry.0 += 1;
                }
            }
        }
    }

    let mut best_count = 1usize;
    let mut best_label: Option<String> = None;
    for (_, (cnt, label)) in counts {
        if cnt > best_count {
            best_count = cnt;
            best_label = Some(label);
        }
    }
    best_label
}

pub fn organize_tabs(existing: &[ExistingFolder], tabs: &[TabInput]) -> Vec<TabGroupOutput> {
    if tabs.is_empty() {
        return Vec::new();
    }

    let proto_matcher = prototype_matcher();

    // Pre-compile existing folder matcher once (supports both small and large existing-folder lists).
    let existing_lower: Vec<String> = existing
        .iter()
        .map(|f| f.name.trim().to_ascii_lowercase())
        .collect();
    let existing_ac: Option<AhoCorasick> = if existing.len() >= 3 {
        let pairs = existing_lower
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.is_empty())
            .map(|(i, s)| (s.as_str(), i as u16));
        Some(AhoCorasick::build(pairs))
    } else {
        None
    };

    // Bucket storage preserving compact Vec + HashMap lookup by bucket name.
    let mut bucket_index: HashMap<String, usize> = HashMap::with_capacity(16);
    let mut buckets: Vec<TabGroupOutput> = Vec::with_capacity(16);
    let mut unassigned: Vec<usize> = Vec::new();

    let mut push_to_bucket = |name: &str, icon: &str, tab_idx: i64| {
        if let Some(&b_idx) = bucket_index.get(name) {
            buckets[b_idx].indices.push(tab_idx);
        } else {
            let b_idx = buckets.len();
            bucket_index.insert(name.to_owned(), b_idx);
            buckets.push(TabGroupOutput {
                name: name.to_owned(),
                icon: icon.to_owned(),
                indices: vec![tab_idx],
            });
        }
    };

    for (pos, tab) in tabs.iter().enumerate() {
        // 1. Existing folders loyalty check (case-insensitive substring without concatenating).
        let matched_existing: Option<usize> = if let Some(ref ac) = existing_ac {
            ac.find_best_two(&tab.title, &tab.domain).map(|id| id as usize)
        } else {
            let mut hit = None;
            let title_b = tab.title.as_bytes();
            let domain_b = tab.domain.as_bytes();
            for (ei, pat) in existing_lower.iter().enumerate() {
                if pat.is_empty() {
                    continue;
                }
                let pat_b = pat.as_bytes();
                if contains_ascii_ci(title_b, pat_b) || contains_ascii_ci(domain_b, pat_b) {
                    hit = Some(ei);
                    break;
                }
            }
            hit
        };

        if let Some(ei) = matched_existing {
            let folder = &existing[ei];
            let icon = folder
                .icon
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| infer_icon(&folder.name, &[tab], proto_matcher));
            push_to_bucket(&folder.name, icon, tab.index);
            continue;
        }

        // 2. Single-pass Aho-Corasick semantic prototype classification.
        if let Some(pid) = proto_matcher.find_best_two(&tab.title, &tab.domain) {
            let proto = &PROTOTYPES[pid as usize];
            push_to_bucket(proto.name, proto.icon, tab.index);
        } else {
            unassigned.push(pos);
        }
    }

    // 3. O(U) domain-bucketed clustering (eliminates O(U^2) pairwise scan).
    if !unassigned.is_empty() {
        let mut domain_map: HashMap<String, usize> = HashMap::with_capacity(unassigned.len());
        let mut clusters: Vec<Vec<usize>> = Vec::new();
        let mut empty_domain_cluster: Vec<usize> = Vec::new();

        for pos in unassigned {
            let dom = tabs[pos].domain.trim();
            if dom.is_empty() {
                empty_domain_cluster.push(pos);
            } else {
                let key = dom.to_ascii_lowercase();
                if let Some(&cidx) = domain_map.get(&key) {
                    clusters[cidx].push(pos);
                } else {
                    let cidx = clusters.len();
                    domain_map.insert(key, cidx);
                    clusters.push(vec![pos]);
                }
            }
        }
        if !empty_domain_cluster.is_empty() {
            clusters.push(empty_domain_cluster);
        }

        for cluster in clusters {
            let cluster_tabs: Vec<&TabInput> = cluster.iter().map(|&p| &tabs[p]).collect();
            let first_tab = cluster_tabs[0];
            let host = root_domain_label(&first_tab.domain);

            let folder_name = if let Some(topic) = extract_dominant_topic(&cluster_tabs) {
                topic
            } else if !host.is_empty()
                && !host.eq_ignore_ascii_case("about")
                && !host.eq_ignore_ascii_case("chrome")
            {
                capitalize_first(host)
            } else {
                "General".to_owned()
            };

            let icon = infer_icon(&folder_name, &cluster_tabs, proto_matcher);
            for t in cluster_tabs {
                push_to_bucket(&folder_name, icon, t.index);
            }
        }
    }

    // Deterministic order matching original Swift implementation: sort by first tab index.
    buckets.sort_unstable_by_key(|g| g.indices.first().copied().unwrap_or(0));
    buckets
}

pub fn serialize_groups_json(groups: &[TabGroupOutput]) -> String {
    let mut out = String::with_capacity(groups.len() * 64 + 2);
    out.push('[');
    for (gi, g) in groups.iter().enumerate() {
        if gi > 0 {
            out.push(',');
        }
        out.push_str("{\"name\":");
        write_escaped_json_string(&mut out, &g.name);
        out.push_str(",\"icon\":");
        write_escaped_json_string(&mut out, &g.icon);
        out.push_str(",\"indices\":[");
        for (ii, &idx) in g.indices.iter().enumerate() {
            if ii > 0 {
                out.push(',');
            }
            let _ = write!(out, "{}", idx);
        }
        out.push_str("]}");
    }
    out.push(']');
    out
}

pub fn organize_json_str(input: &str) -> String {
    let parsed = match parse_json(input) {
        Ok(v) => v,
        Err(_) => return "[]".to_owned(),
    };

    let mut existing = Vec::new();
    if let Some(arr) = parsed.get("existingFolders").and_then(JsonValue::as_array) {
        for item in arr {
            match item {
                JsonValue::String(s) if !s.trim().is_empty() => {
                    existing.push(ExistingFolder {
                        name: s.trim().to_owned(),
                        icon: None,
                    });
                }
                JsonValue::Object(_) => {
                    if let Some(name) = item.get("name").and_then(JsonValue::as_str) {
                        let trimmed = name.trim();
                        if !trimmed.is_empty() {
                            let icon = item
                                .get("icon")
                                .and_then(JsonValue::as_str)
                                .map(|s| s.to_owned());
                            existing.push(ExistingFolder {
                                name: trimmed.to_owned(),
                                icon,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let tabs_arr = match parsed.get("tabs").and_then(JsonValue::as_array) {
        Some(a) if !a.is_empty() => a,
        _ => return "[]".to_owned(),
    };

    let mut tabs = Vec::with_capacity(tabs_arr.len());
    for (fallback_idx, item) in tabs_arr.iter().enumerate() {
        let index = item
            .get("index")
            .and_then(JsonValue::as_i64)
            .unwrap_or(fallback_idx as i64);
        let title = item
            .get("title")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let domain = item
            .get("domain")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        tabs.push(TabInput {
            index,
            title,
            domain,
        });
    }

    let groups = organize_tabs(&existing, &tabs);
    serialize_groups_json(&groups)
}
