// Shared Rust Core (`velo-core`) + C-ABI FFI for Velo Pro, Velo Fast, and Velo Light.

pub mod arc_import;
pub mod curtain;
pub mod json;
pub mod mode;
pub mod patch_updater;
pub mod session;
pub mod shield;

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;

fn to_c_ptr(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("{}").unwrap())
        .into_raw()
}

#[no_mangle]
pub unsafe extern "C" fn velo_core_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}

#[no_mangle]
pub unsafe extern "C" fn velo_core_compile_webkit_shield() -> *mut c_char {
    let shield = shield::ShieldStore::new();
    to_c_ptr(shield.compile_webkit_content_rules())
}

#[no_mangle]
pub unsafe extern "C" fn velo_core_auto_import_json(home_path: *const c_char) -> *mut c_char {
    if home_path.is_null() {
        return to_c_ptr("{\"sourceBrowser\":\"None\",\"spaces\":[],\"bookmarks\":[]}".to_owned());
    }
    let path_str = match CStr::from_ptr(home_path).to_str() {
        Ok(s) => s,
        Err(_) => {
            return to_c_ptr(
                "{\"sourceBrowser\":\"None\",\"spaces\":[],\"bookmarks\":[]}".to_owned(),
            )
        }
    };
    let report = arc_import::auto_import_from_disk(Path::new(path_str));
    to_c_ptr(report.to_json())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_webkit_shield_compiles_valid_json() {
        let mut s = shield::ShieldStore::new();
        s.toggle_host("https://www.example.com/page");
        let rules = s.compile_webkit_content_rules();
        let parsed = json::parse_json(&rules).expect("valid WKContentRuleList JSON");
        assert!(parsed.as_array().unwrap().len() >= 30);
    }

    #[test]
    fn test_curtain_zapper_roundtrip_and_sanitization() {
        let mut c = curtain::CurtainStore::new();
        assert!(c.add_selector("https://www.nytimes.com/article", "#cookie-banner"));
        assert!(!c.add_selector("nytimes.com", "body { background: red }")); // rejected
        let css = c.stylesheet_for_host("nytimes.com");
        assert!(css.contains("#cookie-banner"));
        assert!(css.contains("display: none !important;"));
        let restored = curtain::CurtainStore::from_json(&c.to_json());
        assert_eq!(restored.selectors_for_host("nytimes.com"), &["#cookie-banner"]);
    }

    #[test]
    fn test_arc_sidebar_import() {
        let sample = r#"{
          "sidebar": {
            "containers": [
              {
                "spaces": ["sp1", {"id": "sp1", "title": "Design", "containerIDs": ["pinned", "c1"]}],
                "items": [
                  "i1", {"id": "i1", "parentID": "c1", "title": "Figma", "data": {"tab": {"savedURL": "https://figma.com"}}},
                  "f1", {"id": "f1", "parentID": "c1", "title": "Refs"},
                  "i2", {"id": "i2", "parentID": "f1", "title": "Are.na", "data": {"tab": {"savedURL": "https://are.na"}}}
                ]
              }
            ]
          }
        }"#;
        let rep = arc_import::parse_arc_sidebar_json(sample).expect("parse Arc JSON");
        assert_eq!(rep.source_browser, "Arc");
        assert_eq!(rep.spaces.len(), 1);
        assert_eq!(rep.spaces[0].name, "Design");
        assert_eq!(rep.spaces[0].pins[0].title, "Figma");
        assert_eq!(rep.spaces[0].folders[0].name, "Refs");
        assert_eq!(rep.spaces[0].folders[0].tabs[0].0, "Are.na");
    }

    #[test]
    fn test_omnibox_and_sleep_guard() {
        assert_eq!(
            session::resolve_omnibox_input("apple.com"),
            "https://apple.com"
        );
        assert_eq!(
            session::resolve_omnibox_input("rust webkit browser"),
            "https://duckduckgo.com/?q=rust+webkit+browser"
        );
        let mut sess = session::SessionState::new();
        let slack_id = sess.add_tab("Slack", "https://app.slack.com", false, false);
        let idle_id = sess.add_tab("News", "https://bbc.com", false, false);
        sess.toggle_keep_site_awake("https://app.slack.com/client");
        for t in &mut sess.tabs {
            if t.id == slack_id || t.id == idle_id {
                t.last_active_sec = 0;
            }
        }
        let slept = sess.sleep_idle_tabs(60);
        assert!(slept.contains(&idle_id));
        assert!(!slept.contains(&slack_id));
    }
}
