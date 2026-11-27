pub mod color_engine;
pub mod crx_bridge;
pub mod emoji_index;
pub mod json;
pub mod matcher;
pub mod memory_guard;
pub mod organizer;
pub mod search;
pub mod session_codec;
pub mod url_engine;

#[cfg(not(target_arch = "wasm32"))]
pub mod ffi {
    use std::ffi::{CStr, CString};
    use std::fmt::Write as _;
    use std::os::raw::c_char;
    use std::slice;

    use crate::color_engine::compute_theme_tokens_json_str;
    use crate::crx_bridge::{adapt_chrome_manifest_to_gecko, parse_crx_header};
    use crate::emoji_index::{load_emoji_index_json_str, query_emoji_and_icons_json_str};
    use crate::memory_guard::select_idle_tabs_to_unload_json_str;
    use crate::organizer::organize_json_str;
    use crate::search::{load_search_index_json_str, query_resident_index_json_str};
    use crate::session_codec::{
        extract_session_tab_entry_json_str, format_relative_time_str, normalize_label_whitespace,
    };
    use crate::url_engine::{
        find_duplicate_tabs_json_str, parse_url, urls_equivalent_ignoring_fragment,
    };

    #[inline]
    fn to_c_string_ptr(s: String) -> *mut c_char {
        match CString::new(s) {
            Ok(cs) => cs.into_raw(),
            Err(e) => {
                let mut cleaned = e.into_vec();
                cleaned.retain(|&b| b != 0);
                CString::new(cleaned)
                    .unwrap_or_else(|_| CString::new("null").unwrap())
                    .into_raw()
            }
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_organize_json(input: *const c_char) -> *mut c_char {
        if input.is_null() {
            return to_c_string_ptr("[]".to_owned());
        }
        let res = match CStr::from_ptr(input).to_str() {
            Ok(s) => organize_json_str(s),
            Err(_) => "[]".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_load_search_index(input: *const c_char) -> usize {
        if input.is_null() {
            return 0;
        }
        match CStr::from_ptr(input).to_str() {
            Ok(s) => load_search_index_json_str(s),
            Err(_) => 0,
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_query_search_index(
        query: *const c_char,
        limit: usize,
    ) -> *mut c_char {
        if query.is_null() {
            return to_c_string_ptr("[]".to_owned());
        }
        let res = match CStr::from_ptr(query).to_str() {
            Ok(q) => query_resident_index_json_str(q, limit),
            Err(_) => "[]".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_urls_equivalent(
        a: *const c_char,
        b: *const c_char,
    ) -> i32 {
        if a.is_null() || b.is_null() {
            return 0;
        }
        match (CStr::from_ptr(a).to_str(), CStr::from_ptr(b).to_str()) {
            (Ok(sa), Ok(sb)) => i32::from(urls_equivalent_ignoring_fragment(sa, sb)),
            _ => 0,
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_extract_host(spec: *const c_char) -> *mut c_char {
        if spec.is_null() {
            return to_c_string_ptr(String::new());
        }
        let res = match CStr::from_ptr(spec).to_str() {
            Ok(s) => parse_url(s).map(|u| u.host).unwrap_or_default(),
            Err(_) => String::new(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_find_duplicate_tabs(input: *const c_char) -> *mut c_char {
        if input.is_null() {
            return to_c_string_ptr("[]".to_owned());
        }
        let res = match CStr::from_ptr(input).to_str() {
            Ok(s) => find_duplicate_tabs_json_str(s),
            Err(_) => "[]".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_select_idle_tabs(input: *const c_char) -> *mut c_char {
        if input.is_null() {
            return to_c_string_ptr("[]".to_owned());
        }
        let res = match CStr::from_ptr(input).to_str() {
            Ok(s) => select_idle_tabs_to_unload_json_str(s),
            Err(_) => "[]".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_load_emoji_index(input: *const c_char) -> usize {
        if input.is_null() {
            return 0;
        }
        match CStr::from_ptr(input).to_str() {
            Ok(s) => load_emoji_index_json_str(s),
            Err(_) => 0,
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_query_emojis_and_icons(
        query: *const c_char,
    ) -> *mut c_char {
        if query.is_null() {
            return to_c_string_ptr("{\"emojis\":null,\"icons\":null}".to_owned());
        }
        let res = match CStr::from_ptr(query).to_str() {
            Ok(q) => query_emoji_and_icons_json_str(q),
            Err(_) => "{\"emojis\":null,\"icons\":null}".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_extract_session_entry(
        state_json: *const c_char,
    ) -> *mut c_char {
        if state_json.is_null() {
            return to_c_string_ptr("null".to_owned());
        }
        let res = match CStr::from_ptr(state_json).to_str() {
            Ok(s) => extract_session_tab_entry_json_str(s),
            Err(_) => "null".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_format_relative_time(
        ts_ms: i64,
        now_ms: i64,
    ) -> *mut c_char {
        to_c_string_ptr(format_relative_time_str(ts_ms, now_ms))
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_normalize_whitespace(raw: *const c_char) -> *mut c_char {
        if raw.is_null() {
            return to_c_string_ptr(String::new());
        }
        let res = match CStr::from_ptr(raw).to_str() {
            Ok(s) => normalize_label_whitespace(s),
            Err(_) => String::new(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_compute_theme_tokens(
        accent: *const c_char,
        is_dark: i32,
    ) -> *mut c_char {
        let accent_str = if accent.is_null() {
            ""
        } else {
            CStr::from_ptr(accent).to_str().unwrap_or("")
        };
        to_c_string_ptr(compute_theme_tokens_json_str(accent_str, is_dark != 0))
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_adapt_chrome_manifest(
        manifest_json: *const c_char,
        seed: *const c_char,
    ) -> *mut c_char {
        if manifest_json.is_null() {
            return to_c_string_ptr("null".to_owned());
        }
        let m_str = match CStr::from_ptr(manifest_json).to_str() {
            Ok(s) => s,
            Err(_) => return to_c_string_ptr("null".to_owned()),
        };
        let seed_str = if seed.is_null() {
            ""
        } else {
            CStr::from_ptr(seed).to_str().unwrap_or("")
        };
        let res = adapt_chrome_manifest_to_gecko(m_str, seed_str)
            .unwrap_or_else(|_| "null".to_owned());
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_parse_crx_header(
        bytes: *const u8,
        len: usize,
    ) -> *mut c_char {
        if bytes.is_null() || len == 0 {
            return to_c_string_ptr("null".to_owned());
        }
        let buf = slice::from_raw_parts(bytes, len);
        let res = match parse_crx_header(buf) {
            Ok(info) => {
                let mut out = String::with_capacity(96);
                let _ = write!(
                    out,
                    "{{\"version\":{},\"headerSize\":{},\"zipOffset\":{},\"zipSize\":{}}}",
                    info.format_version, info.header_size, info.zip_offset, info.zip_size
                );
                out
            }
            Err(_) => "null".to_owned(),
        };
        to_c_string_ptr(res)
    }

    #[no_mangle]
    pub unsafe extern "C" fn zen_fast_free_cstring(ptr: *mut c_char) {
        if !ptr.is_null() {
            let _ = CString::from_raw(ptr);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub mod wasm {
    use std::slice;

    use crate::color_engine::compute_theme_tokens_json_str;
    use crate::crx_bridge::adapt_chrome_manifest_to_gecko;
    use crate::emoji_index::{load_emoji_index_json_str, query_emoji_and_icons_json_str};
    use crate::memory_guard::select_idle_tabs_to_unload_json_str;
    use crate::organizer::organize_json_str;
    use crate::search::{
        load_search_index_json_str, query_resident_index_json_str, search_tabs_json_str,
    };
    use crate::session_codec::{
        extract_session_tab_entry_json_str, format_relative_time_str, normalize_label_whitespace,
    };
    use crate::url_engine::{find_duplicate_tabs_json_str, urls_equivalent_ignoring_fragment};

    #[no_mangle]
    pub extern "C" fn alloc(len: usize) -> *mut u8 {
        let mut buf = Vec::<u8>::with_capacity(len.max(1));
        let ptr = buf.as_mut_ptr();
        std::mem::forget(buf);
        ptr
    }

    #[no_mangle]
    pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
        if !ptr.is_null() {
            let _ = Vec::from_raw_parts(ptr, 0, len.max(1));
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn free_result(ptr: *mut u8, len: usize) {
        if !ptr.is_null() {
            let _ = Vec::from_raw_parts(ptr, len, len);
        }
    }

    #[inline]
    fn pack_string_result(s: String) -> u64 {
        let mut bytes = s.into_bytes();
        bytes.shrink_to_fit();
        let len = bytes.len() as u64;
        let ptr = bytes.as_mut_ptr() as u64;
        std::mem::forget(bytes);
        (ptr << 32) | (len & 0xFFFF_FFFF)
    }

    #[inline]
    unsafe fn str_from_ptr<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
        if ptr.is_null() || len == 0 {
            return None;
        }
        std::str::from_utf8(slice::from_raw_parts(ptr, len)).ok()
    }

    #[no_mangle]
    pub unsafe extern "C" fn organize_tabs_json(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(organize_json_str)
            .unwrap_or_else(|| "[]".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn search_tabs_json(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(search_tabs_json_str)
            .unwrap_or_else(|| "[]".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn load_search_index_json(ptr: *const u8, len: usize) -> usize {
        str_from_ptr(ptr, len)
            .map(load_search_index_json_str)
            .unwrap_or(0)
    }

    #[no_mangle]
    pub unsafe extern "C" fn query_search_index(ptr: *const u8, len: usize, limit: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(|q| query_resident_index_json_str(q, limit))
            .unwrap_or_else(|| "[]".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn urls_equivalent(
        ap: *const u8,
        al: usize,
        bp: *const u8,
        bl: usize,
    ) -> i32 {
        match (str_from_ptr(ap, al), str_from_ptr(bp, bl)) {
            (Some(a), Some(b)) => i32::from(urls_equivalent_ignoring_fragment(a, b)),
            _ => 0,
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn find_duplicate_tabs(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(find_duplicate_tabs_json_str)
            .unwrap_or_else(|| "[]".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn select_idle_tabs(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(select_idle_tabs_to_unload_json_str)
            .unwrap_or_else(|| "[]".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn load_emoji_index_json(ptr: *const u8, len: usize) -> usize {
        str_from_ptr(ptr, len)
            .map(load_emoji_index_json_str)
            .unwrap_or(0)
    }

    #[no_mangle]
    pub unsafe extern "C" fn query_emojis_and_icons(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(query_emoji_and_icons_json_str)
            .unwrap_or_else(|| "{\"emojis\":null,\"icons\":null}".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn extract_session_entry(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(extract_session_tab_entry_json_str)
            .unwrap_or_else(|| "null".to_owned());
        pack_string_result(result)
    }

    #[no_mangle]
    pub extern "C" fn format_relative_time(ts_ms: i64, now_ms: i64) -> u64 {
        pack_string_result(format_relative_time_str(ts_ms, now_ms))
    }

    #[no_mangle]
    pub unsafe extern "C" fn normalize_whitespace(ptr: *const u8, len: usize) -> u64 {
        let result = str_from_ptr(ptr, len)
            .map(normalize_label_whitespace)
            .unwrap_or_default();
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn compute_theme_tokens(
        ptr: *const u8,
        len: usize,
        is_dark: i32,
    ) -> u64 {
        let accent = str_from_ptr(ptr, len).unwrap_or("");
        pack_string_result(compute_theme_tokens_json_str(accent, is_dark != 0))
    }

    #[no_mangle]
    pub unsafe extern "C" fn adapt_chrome_manifest(
        mp: *const u8,
        ml: usize,
        sp: *const u8,
        sl: usize,
    ) -> u64 {
        let res = match str_from_ptr(mp, ml) {
            Some(m) => adapt_chrome_manifest_to_gecko(m, str_from_ptr(sp, sl).unwrap_or(""))
                .unwrap_or_else(|_| "null".to_owned()),
            None => "null".to_owned(),
        };
        pack_string_result(res)
    }
}

#[cfg(test)]
mod tests {
    use super::color_engine::{compute_theme_tokens_json_str, parse_css_color};
    use super::crx_bridge::{adapt_chrome_manifest_to_gecko, parse_crx_header};
    use super::emoji_index::{load_emoji_index_json_str, query_emoji_and_icons_json_str};
    use super::memory_guard::select_idle_tabs_to_unload_json_str;
    use super::organizer::{organize_json_str, organize_tabs, TabInput};
    use super::search::search_tabs_json_str;
    use super::session_codec::{
        extract_session_tab_entry_json_str, format_relative_time_str, normalize_label_whitespace,
    };
    use super::url_engine::{
        extract_registrable_brand, find_duplicate_tabs_json_str, urls_equivalent_ignoring_fragment,
    };

    #[test]
    fn preserves_every_tab_without_loss() {
        let tabs: Vec<TabInput> = (0..120)
            .map(|i| TabInput {
                index: i,
                title: match i % 4 {
                    0 => format!("PR #{} rust compiler", i),
                    1 => format!("YouTube stream {}", i),
                    2 => format!("Deep Quantum Analysis {}", i),
                    _ => format!("Random Note {}", i),
                },
                domain: match i % 4 {
                    0 => "github.com".into(),
                    1 => "youtube.com".into(),
                    2 => format!("quantum{}.example.co.uk", i % 5),
                    _ => "".into(),
                },
            })
            .collect();

        let groups = organize_tabs(&[], &tabs);
        let mut seen = Vec::new();
        for g in &groups {
            seen.extend_from_slice(&g.indices);
        }
        seen.sort_unstable();
        let expected: Vec<i64> = (0..120).collect();
        assert_eq!(seen, expected);
    }

    #[test]
    fn honors_existing_folders_both_string_and_object_schemas() {
        let input_obj = r#"{
            "existingFolders": [{"name": "Client Alpha", "icon": "briefcase.svg"}],
            "tabs": [
                {"index": 0, "title": "Client Alpha Spec", "domain": "example.com"},
                {"index": 1, "title": "Rust RFC", "domain": "github.com"}
            ]
        }"#;
        let out = organize_json_str(input_obj);
        assert!(out.contains(r#""name":"Client Alpha""#));
        assert!(out.contains(r#""indices":[0]"#));
        assert!(out.contains(r#""name":"Development""#));

        let input_str = r#"{
            "existingFolders": ["Client Alpha"],
            "tabs": [
                {"index": 0, "title": "Client Alpha Spec", "domain": "example.com"}
            ]
        }"#;
        let out2 = organize_json_str(input_str);
        assert!(out2.contains(r#""name":"Client Alpha""#));
    }

    #[test]
    fn search_ranks_prefix_and_active_workspace_first() {
        let input = r#"{
            "query": "chrome",
            "limit": 5,
            "tabs": [
                {"id": 10, "title": "Wikipedia: Google Chrome", "domain": "en.wikipedia.org", "url": "https://en.wikipedia.org/wiki/Google_Chrome", "group": "Docs", "space": "Work", "activeWs": false, "selected": false},
                {"id": 11, "title": "Chrome Release Notes", "domain": "developer.chrome.com", "url": "https://developer.chrome.com", "group": "Dev", "space": "Personal", "activeWs": true, "selected": false},
                {"id": 12, "title": "YouTube Music", "domain": "music.youtube.com", "url": "https://music.youtube.com", "group": "Media", "space": "Personal", "activeWs": true, "selected": false}
            ]
        }"#;
        let out = search_tabs_json_str(input);
        assert_eq!(out, "[11,10]");
    }

    #[test]
    fn url_equivalence_and_brand_and_dedupe_work() {
        assert!(urls_equivalent_ignoring_fragment(
            "https://DOCS.Example.com:443/a/b/../c#sec-1",
            "https://docs.example.com/a/c#sec-2"
        ));
        assert!(!urls_equivalent_ignoring_fragment(
            "https://docs.example.com/a/c",
            "https://docs.example.com/a/d"
        ));
        assert_eq!(extract_registrable_brand("sub.news.bbc.co.uk"), "bbc");
        assert_eq!(extract_registrable_brand("www.shop.acme.com.au"), "acme");
        assert_eq!(extract_registrable_brand("https://api.stripe.com/v1"), "stripe");

        let dup_input = r#"[
            {"id": 1, "url": "https://example.com/article?utm_source=x&id=7", "workspace": "w1", "selected": false, "pinned": false, "favorite": false},
            {"id": 2, "url": "https://EXAMPLE.com:443/article?id=7&fbclid=123#top", "workspace": "w1", "selected": true, "pinned": false, "favorite": false},
            {"id": 3, "url": "https://example.com/article?id=7", "workspace": "w1", "selected": false, "pinned": false, "favorite": false},
            {"id": 4, "url": "https://example.com/article?id=7", "workspace": "w2", "selected": false, "pinned": false, "favorite": false}
        ]"#;
        assert_eq!(find_duplicate_tabs_json_str(dup_input), "[1,3]");
    }

    #[test]
    fn memory_guard_protects_pinned_and_prioritizes_background_workspaces() {
        let input = r#"{
            "nowMs": 2000000,
            "minInactiveMs": 500000,
            "keepWarmCount": 1,
            "tabs": [
                {"id": 1, "lastAccessed": 100000, "pinned": true, "activeWs": false},
                {"id": 2, "lastAccessed": 1000000, "activeWs": true, "inActiveGroup": true},
                {"id": 3, "lastAccessed": 1050000, "activeWs": false, "inActiveGroup": false},
                {"id": 4, "lastAccessed": 900000, "activeWs": false, "inActiveGroup": false}
            ]
        }"#;
        assert_eq!(select_idle_tabs_to_unload_json_str(input), "[3,4]");
    }

    #[test]
    fn emoji_and_svg_icon_search_matches_both() {
        let emojis = r#"[
            {"emoji": "🚀", "tags": ["rocket", "launch", "space"], "order": 5},
            {"emoji": "💻", "tags": ["laptop", "code", "rust"], "order": 2}
        ]"#;
        assert_eq!(load_emoji_index_json_str(emojis), 2);
        let res = query_emoji_and_icons_json_str("rust");
        assert!(res.contains("[1,"));
        assert!(res.contains("\"code.svg\""));
    }

    #[test]
    fn session_codec_and_relative_time_and_whitespace() {
        let state = r#"{"index":2,"entries":[{"url":"https://a.example","title":"A"},{"url":"https://velo.nos.creative/docs","title":"Velo Docs"}]}"#;
        assert_eq!(
            extract_session_tab_entry_json_str(state),
            r#"{"url":"https://velo.nos.creative/docs","title":"Velo Docs"}"#
        );
        assert_eq!(format_relative_time_str(1_000_000, 1_020_000), "Just now");
        assert_eq!(format_relative_time_str(1_000_000, 1_180_000), "3 minutes ago");
        assert_eq!(
            normalize_label_whitespace("   Velo   Rust\t\nEngine  "),
            "Velo Rust Engine"
        );
    }

    #[test]
    fn color_engine_and_crx_bridge_work() {
        let c = parse_css_color("#1a73e8").unwrap();
        assert_eq!((c.r, c.g, c.b), (26, 115, 232));
        let tokens = compute_theme_tokens_json_str("#1a73e8", true);
        assert!(tokens.contains("\"primary\":\"#"));
        assert!(tokens.contains("\"contrastRatio\":"));

        let mut crx = Vec::new();
        crx.extend_from_slice(b"Cr24");
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&4u32.to_le_bytes());
        crx.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        crx.extend_from_slice(b"PK\x03\x04payload");
        let hdr = parse_crx_header(&crx).unwrap();
        assert_eq!(hdr.format_version, 3);
        assert_eq!(hdr.zip_offset, 16);

        let mv3 = r#"{
            "manifest_version": 3,
            "name": "Sample Chrome Ext",
            "version": "2.1.0",
            "key": "MIIBIjANBgkqh",
            "update_url": "https://clients2.google.com/service/update2/crx",
            "background": {"service_worker": "sw.js", "type": "module"},
            "permissions": ["storage", "offscreen", "tabs", "sidePanel"]
        }"#;
        let adapted = adapt_chrome_manifest_to_gecko(mv3, "sample-ext").unwrap();
        assert!(!adapted.contains("\"update_url\""));
        assert!(!adapted.contains("\"offscreen\""));
        assert!(adapted.contains("\"scripts\":[\"sw.js\"]"));
        assert!(adapted.contains("\"browser_specific_settings\""));
    }
}
