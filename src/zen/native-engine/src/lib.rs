pub mod json;
pub mod matcher;
pub mod organizer;
pub mod search;

#[cfg(not(target_arch = "wasm32"))]
pub mod ffi {
    use std::ffi::{CStr, CString};
    use std::os::raw::c_char;

    use crate::organizer::organize_json_str;
    use crate::search::{load_search_index_json_str, query_resident_index_json_str};

    #[inline]
    fn to_c_string_ptr(s: String) -> *mut c_char {
        // Strip any interior NUL bytes safely before converting to CString.
        match CString::new(s) {
            Ok(cs) => cs.into_raw(),
            Err(_) => CString::new("[]").unwrap().into_raw(),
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
    pub unsafe extern "C" fn zen_fast_free_cstring(ptr: *mut c_char) {
        if !ptr.is_null() {
            let _ = CString::from_raw(ptr);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub mod wasm {
    use std::slice;

    use crate::organizer::organize_json_str;
    use crate::search::{
        load_search_index_json_str, query_resident_index_json_str, search_tabs_json_str,
    };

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

    #[no_mangle]
    pub unsafe extern "C" fn organize_tabs_json(ptr: *const u8, len: usize) -> u64 {
        if ptr.is_null() || len == 0 {
            return pack_string_result("[]".to_owned());
        }
        let slice = slice::from_raw_parts(ptr, len);
        let result = match std::str::from_utf8(slice) {
            Ok(s) => organize_json_str(s),
            Err(_) => "[]".to_owned(),
        };
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn search_tabs_json(ptr: *const u8, len: usize) -> u64 {
        if ptr.is_null() || len == 0 {
            return pack_string_result("[]".to_owned());
        }
        let slice = slice::from_raw_parts(ptr, len);
        let result = match std::str::from_utf8(slice) {
            Ok(s) => search_tabs_json_str(s),
            Err(_) => "[]".to_owned(),
        };
        pack_string_result(result)
    }

    #[no_mangle]
    pub unsafe extern "C" fn load_search_index_json(ptr: *const u8, len: usize) -> usize {
        if ptr.is_null() || len == 0 {
            return 0;
        }
        let slice = slice::from_raw_parts(ptr, len);
        match std::str::from_utf8(slice) {
            Ok(s) => load_search_index_json_str(s),
            Err(_) => 0,
        }
    }

    #[no_mangle]
    pub unsafe extern "C" fn query_search_index(ptr: *const u8, len: usize, limit: usize) -> u64 {
        if ptr.is_null() || len == 0 {
            return pack_string_result("[]".to_owned());
        }
        let slice = slice::from_raw_parts(ptr, len);
        let result = match std::str::from_utf8(slice) {
            Ok(q) => query_resident_index_json_str(q, limit),
            Err(_) => "[]".to_owned(),
        };
        pack_string_result(result)
    }
}

#[cfg(test)]
mod tests {
    use super::organizer::{organize_json_str, organize_tabs, TabInput};
    use super::search::search_tabs_json_str;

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
                    2 => format!("quantum{}.example.org", i % 5),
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
}
