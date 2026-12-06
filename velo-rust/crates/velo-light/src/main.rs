// Velo Light (`velo-light`) — Search Rewritten in 100% Pure Rust on macOS Native WebKit.
// Zero bundled browser engine (~1.5 MB app on disk), native WKWebView + WKContentRuleList
// ad/tracker shield, lazy 0-process sleeping tabs, Element Zapper (⇧⌘H), Reader Mode (⇧⌘R),
// Floating Video PiP (⇧⌘P), Split View (⌥⌘N), and 1-Click Arc/Chrome Migrator.

mod objc_rt;
mod webview_scripts;

use std::cell::RefCell;
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

use objc_rt::*;
use velo_core::arc_import::auto_import_from_disk;
use velo_core::curtain::CurtainStore;
use velo_core::json::{parse_json, write_escaped_string};
use velo_core::session::{resolve_omnibox_input, SessionState};
use velo_core::shield::ShieldStore;
use webview_scripts::{PAGE_BRIDGE_JS, SHELL_HTML};

pub const VERSION_STR: &str = "Velo 1.1.0-Beta 1 (Light Mode · WebKit)";

struct AppState {
    session: SessionState,
    shield: ShieldStore,
    curtain: CurtainStore,
    data_dir: PathBuf,
    _window: Id,
    root_view: Id,
    shell_webview: Id,
    page_config: Id,
    webviews: HashMap<u64, Id>,
    compiled_rule_list: Id,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

static RULE_BLOCK_DESC: BlockDescriptor = BlockDescriptor {
    reserved: 0,
    size: std::mem::size_of::<GlobalBlock2>(),
};

static COMPILE_RULES_BLOCK: GlobalBlock2 = GlobalBlock2 {
    isa: unsafe { &_NSConcreteGlobalBlock as *const _ as *const std::ffi::c_void },
    flags: 1 << 28,
    reserved: 0,
    invoke: on_rules_compiled,
    descriptor: &RULE_BLOCK_DESC,
};

unsafe extern "C" fn on_rules_compiled(_block: *const GlobalBlock2, rule_list: Id, _error: Id) {
    if rule_list.is_null() {
        return;
    }
    let _ = msg0(rule_list, sel("retain"));
    APP.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            let old = st.compiled_rule_list;
            if !old.is_null() {
                let ucc = msg0(st.page_config, sel("userContentController"));
                msg1_void(ucc, sel("removeContentRuleList:"), old);
                for &wv in st.webviews.values() {
                    let cfg = msg0(wv, sel("configuration"));
                    let wv_ucc = msg0(cfg, sel("userContentController"));
                    msg1_void(wv_ucc, sel("removeContentRuleList:"), old);
                }
                msg0_void(old, sel("release"));
            }
            st.compiled_rule_list = rule_list;
            let ucc = msg0(st.page_config, sel("userContentController"));
            msg1_void(ucc, sel("addContentRuleList:"), rule_list);
            for &wv in st.webviews.values() {
                let cfg = msg0(wv, sel("configuration"));
                let wv_ucc = msg0(cfg, sel("userContentController"));
                msg1_void(wv_ucc, sel("addContentRuleList:"), rule_list);
            }
        }
    });
}

fn enclosing_app_bundle() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        if let Some(bundle) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
            if bundle.extension().and_then(|e| e.to_str()) == Some("app") {
                return bundle.to_path_buf();
            }
        }
    }
    PathBuf::from("/Applications/Velo.app")
}

fn app_support_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
    PathBuf::from(home).join("Library/Application Support/Velo Light")
}

unsafe fn eval_js(webview: Id, js: &str) {
    if webview.is_null() {
        return;
    }
    msg2_void(
        webview,
        sel("evaluateJavaScript:completionHandler:"),
        nsstring(js),
        NIL,
    );
}

unsafe fn load_url_in_webview(webview: Id, url_str: &str) {
    let u = nsurl(url_str);
    if u.is_null() {
        return;
    }
    let req = msg1_id(cls("NSURLRequest"), sel("requestWithURL:"), u);
    let _ = msg1_id(webview, sel("loadRequest:"), req);
}

unsafe fn ensure_active_webview(st: &mut AppState) -> Id {
    let active_id = st.session.active_tab_id;
    let url = st
        .session
        .tabs
        .iter()
        .find(|t| t.id == active_id)
        .map(|t| t.url.clone())
        .unwrap_or_else(|| "https://duckduckgo.com".to_owned());

    if let Some(&existing) = st.webviews.get(&active_id) {
        return existing;
    }

    // Lazily instantiate WKWebView ONLY when tab is selected (0 processes while asleep!)
    let wv_alloc = msg0(cls("WKWebView"), sel("alloc"));
    let wv = msg2_rect_id(
        wv_alloc,
        sel("initWithFrame:configuration:"),
        NSRect::new(220.0, 0.0, 1060.0, 820.0),
        st.page_config,
    );
    msg1_bool(wv, sel("setAllowsBackForwardNavigationGestures:"), true);

    // Inject per-host Curtain CSS (`⇧⌘H` zapped selectors) scoped strictly to that host
    let host = velo_core::shield::normalize_host(&url);
    let css = st.curtain.stylesheet_for_host(&url);
    if !host.is_empty() && !css.is_empty() {
        let mut js = String::from("(() => { const h = ");
        write_escaped_string(&mut js, &host);
        js.push_str("; if (location.hostname !== h && !location.hostname.endsWith('.' + h)) return; if (document.getElementById('__velo_curtain')) return; const s = document.createElement('style'); s.id = '__velo_curtain'; s.textContent = ");
        write_escaped_string(&mut js, &css);
        js.push_str("; (document.head || document.documentElement).appendChild(s); })();");
        let ucc = msg0(msg0(wv, sel("configuration")), sel("userContentController"));
        let script_alloc = msg0(cls("WKUserScript"), sel("alloc"));
        let us = msg3_user_script(
            script_alloc,
            sel("initWithSource:injectionTime:forMainFrameOnly:"),
            nsstring(&js),
            0, // WKUserScriptInjectionTimeAtDocumentStart
            false,
        );
        msg1_void(ucc, sel("addUserScript:"), us);
    }

    load_url_in_webview(wv, &url);
    st.webviews.insert(active_id, wv);
    msg1_void(st.root_view, sel("addSubview:"), wv);
    wv
}

unsafe fn relayout_views(st: &mut AppState) {
    if st.root_view.is_null() {
        return;
    }
    let bounds = msg0_rect(st.root_view, sel("bounds"));
    let w = bounds.size.width.max(320.0);
    let h = bounds.size.height.max(240.0);

    let (shell_rect, content_rect) = if !st.session.sidebar_visible {
        (NSRect::new(0.0, 0.0, 0.0, 0.0), NSRect::new(0.0, 0.0, w, h))
    } else if st.session.vertical_tabs {
        let sw = 224.0;
        (
            NSRect::new(0.0, 0.0, sw, h),
            NSRect::new(sw, 0.0, (w - sw).max(100.0), h),
        )
    } else {
        let th = 42.0;
        (
            NSRect::new(0.0, h - th, w, th),
            NSRect::new(0.0, 0.0, w, (h - th).max(100.0)),
        )
    };

    msg1_bool(st.shell_webview, sel("setHidden:"), !st.session.sidebar_visible);
    msg1_set_rect(st.shell_webview, sel("setFrame:"), shell_rect);

    let active_wv = ensure_active_webview(st);
    let split_id = st.session.split_tab_id.filter(|&sid| sid != st.session.active_tab_id);

    for (&tid, &wv) in &st.webviews {
        let visible = tid == st.session.active_tab_id || Some(tid) == split_id;
        msg1_bool(wv, sel("setHidden:"), !visible);
    }

    if let Some(sid) = split_id {
        if let Some(&split_wv) = st.webviews.get(&sid) {
            let half = (content_rect.size.width / 2.0).floor();
            msg1_set_rect(
                active_wv,
                sel("setFrame:"),
                NSRect::new(
                    content_rect.origin.x,
                    content_rect.origin.y,
                    half,
                    content_rect.size.height,
                ),
            );
            msg1_set_rect(
                split_wv,
                sel("setFrame:"),
                NSRect::new(
                    content_rect.origin.x + half,
                    content_rect.origin.y,
                    content_rect.size.width - half,
                    content_rect.size.height,
                ),
            );
            return;
        }
    }
    msg1_set_rect(active_wv, sel("setFrame:"), content_rect);
}

unsafe fn sync_shell_ui(st: &mut AppState) {
    let active_url = st
        .session
        .tabs
        .iter()
        .find(|t| t.id == st.session.active_tab_id)
        .map(|t| t.url.clone())
        .unwrap_or_default();
    let shield_on = st.shield.is_active_for_host(&active_url);
    let awake_on = st.session.is_site_awake_locked(&active_url);

    let mut json = String::from("{\"activeTabId\":");
    json.push_str(&st.session.active_tab_id.to_string());
    json.push_str(",\"activeSpaceId\":");
    write_escaped_string(&mut json, &st.session.active_space_id);
    json.push_str(",\"activeUrl\":");
    write_escaped_string(&mut json, &active_url);
    json.push_str(",\"verticalTabs\":");
    json.push_str(if st.session.vertical_tabs { "true" } else { "false" });
    json.push_str(",\"shieldActive\":");
    json.push_str(if shield_on { "true" } else { "false" });
    json.push_str(",\"siteAwake\":");
    json.push_str(if awake_on { "true" } else { "false" });
    json.push_str(",\"spaces\":[");
    for (i, sp) in st.session.spaces.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str("{\"id\":");
        write_escaped_string(&mut json, &sp.id);
        json.push_str(",\"name\":");
        write_escaped_string(&mut json, &sp.name);
        json.push('}');
    }
    json.push_str("],\"tabs\":[");
    for (i, t) in st.session.tabs.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str("{\"id\":");
        json.push_str(&t.id.to_string());
        json.push_str(",\"title\":");
        write_escaped_string(&mut json, &t.title);
        json.push_str(",\"url\":");
        write_escaped_string(&mut json, &t.url);
        json.push_str(",\"pinned\":");
        json.push_str(if t.pinned { "true" } else { "false" });
        json.push_str(",\"asleep\":");
        json.push_str(if t.asleep { "true" } else { "false" });
        json.push_str(",\"spaceId\":");
        write_escaped_string(&mut json, &t.space_id);
        json.push('}');
    }
    json.push_str("]}");

    let call = format!("window.__veloRender && window.__veloRender({});", json);
    eval_js(st.shell_webview, &call);
    let _ = st.session.save_to_file(&st.data_dir.join("session.json"));
}

unsafe fn recompile_shield(st: &mut AppState) {
    let rules = st.shield.compile_webkit_content_rules();
    let store = msg0(cls("WKContentRuleListStore"), sel("defaultStore"));
    if !store.is_null() {
        msg3_compile_rules(
            store,
            sel("compileContentRuleListForIdentifier:encodedContentRuleList:completionHandler:"),
            nsstring("velo-light-shield"),
            nsstring(&rules),
            &COMPILE_RULES_BLOCK as *const _ as *const std::ffi::c_void,
        );
    }
}

unsafe extern "C" fn handle_script_message(
    _self: Id,
    _cmd: Sel,
    _controller: Id,
    message: Id,
) {
    let name = nsstring_to_rust(msg0(message, sel("name")));
    let body = nsstring_to_rust(msg0(message, sel("body")));
    let Ok(parsed) = parse_json(&body) else {
        return;
    };

    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else {
            return;
        };
        if name == "veloShell" {
            match parsed.get("cmd").and_then(|v| v.as_str()).unwrap_or("") {
                "navigate" => {
                    let input = parsed.get("input").and_then(|v| v.as_str()).unwrap_or("");
                    let url = resolve_omnibox_input(input);
                    let active_id = st.session.active_tab_id;
                    if let Some(tab) = st.session.tabs.iter_mut().find(|t| t.id == active_id) {
                        tab.url = url.clone();
                        tab.title = url.clone();
                    }
                    let wv = ensure_active_webview(st);
                    load_url_in_webview(wv, &url);
                    sync_shell_ui(st);
                }
                "newTab" => {
                    let id = st.session.add_tab("New Tab", "https://duckduckgo.com", false, false);
                    st.session.select_tab(id);
                    relayout_views(st);
                    sync_shell_ui(st);
                    eval_js(st.shell_webview, "window.__veloFocusOmni('');");
                }
                "selectTab" => {
                    if let Some(id) = parsed.get("id").and_then(|v| v.as_f64()) {
                        st.session.select_tab(id as u64);
                        relayout_views(st);
                        sync_shell_ui(st);
                    }
                }
                "switchSpace" => {
                    if let Some(sp_id) = parsed.get("id").and_then(|v| v.as_str()) {
                        st.session.active_space_id = sp_id.to_owned();
                        if let Some(first) = st
                            .session
                            .tabs
                            .iter()
                            .find(|t| t.space_id == sp_id)
                            .map(|t| t.id)
                        {
                            st.session.select_tab(first);
                        } else {
                            let id = st.session.add_tab(
                                "New Tab",
                                "https://duckduckgo.com",
                                false,
                                false,
                            );
                            st.session.select_tab(id);
                        }
                        relayout_views(st);
                        sync_shell_ui(st);
                    }
                }
                "toggleShield" => {
                    let active_url = st
                        .session
                        .tabs
                        .iter()
                        .find(|t| t.id == st.session.active_tab_id)
                        .map(|t| t.url.clone())
                        .unwrap_or_default();
                    st.shield.toggle_host(&active_url);
                    recompile_shield(st);
                    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
                        let _ = msg0(wv, sel("reload"));
                    }
                    sync_shell_ui(st);
                }
                "toggleAwake" => {
                    let active_url = st
                        .session
                        .tabs
                        .iter()
                        .find(|t| t.id == st.session.active_tab_id)
                        .map(|t| t.url.clone())
                        .unwrap_or_default();
                    st.session.toggle_keep_site_awake(&active_url);
                    sync_shell_ui(st);
                }
                "zap" => {
                    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
                        eval_js(wv, "window.__veloToggleZapper && window.__veloToggleZapper();");
                    }
                }
                "importArc" => {
                    let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
                    let rep = auto_import_from_disk(&home);
                    for sp in &rep.spaces {
                        if !st.session.spaces.iter().any(|s| s.name == sp.name) {
                            st.session.spaces.push(velo_core::session::SpaceEntry {
                                id: sp.id.clone(),
                                name: sp.name.clone(),
                                color_hex: sp.color_hex.clone(),
                            });
                        }
                        let prev_sp = st.session.active_space_id.clone();
                        st.session.active_space_id = sp.id.clone();
                        for pin in &sp.pins {
                            st.session.add_tab(&pin.title, &pin.url, true, true);
                        }
                        st.session.active_space_id = prev_sp;
                    }
                    for (title, url) in rep.bookmarks.iter().take(12) {
                        st.session.add_tab(title, url, false, true);
                    }
                    sync_shell_ui(st);
                }
                _ => {}
            }
        } else if name == "veloBridge" {
            match parsed.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                "title" => {
                    let title = parsed.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let url = parsed.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    let cur = st.session.active_tab_id;
                    if let Some(t) = st.session.tabs.iter_mut().find(|t| t.id == cur) {
                        if !title.is_empty() {
                            t.title = title.to_owned();
                        }
                        if !url.is_empty() && !url.starts_with("about:") {
                            t.url = url.to_owned();
                        }
                    }
                    sync_shell_ui(st);
                }
                "zap" => {
                    let host = parsed.get("host").and_then(|v| v.as_str()).unwrap_or("");
                    let selector = parsed.get("selector").and_then(|v| v.as_str()).unwrap_or("");
                    if st.curtain.add_selector(host, selector) {
                        let _ = std::fs::write(
                            st.data_dir.join("curtain.json"),
                            st.curtain.to_json(),
                        );
                    }
                }
                "peek" => {
                    if let Some(url) = parsed.get("url").and_then(|v| v.as_str()) {
                        let title = parsed.get("title").and_then(|v| v.as_str()).unwrap_or(url);
                        let id = st.session.add_tab(title, url, false, false);
                        st.session.split_tab_id = Some(id);
                        let prev = st.session.active_tab_id;
                        st.session.active_tab_id = id;
                        let _ = ensure_active_webview(st);
                        st.session.active_tab_id = prev;
                        relayout_views(st);
                        sync_shell_ui(st);
                    }
                }
                _ => {}
            }
        }
    });
}

macro_rules! menu_action {
    ($fn_name:ident, $body:expr) => {
        unsafe extern "C" fn $fn_name(_self: Id, _cmd: Sel, _sender: Id) {
            APP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let action: fn(&mut AppState) = $body;
                    action(st);
                }
            });
        }
    };
}

menu_action!(act_new_tab, |st| unsafe {
    let id = st.session.add_tab("New Tab", "https://duckduckgo.com", false, false);
    st.session.select_tab(id);
    relayout_views(st);
    sync_shell_ui(st);
    eval_js(st.shell_webview, "window.__veloFocusOmni('');");
});

menu_action!(act_close_tab, |st| unsafe {
    let closed_id = st.session.active_tab_id;
    let is_pinned = st
        .session
        .tabs
        .iter()
        .find(|t| t.id == closed_id)
        .map(|t| t.pinned)
        .unwrap_or(false);
    if st.session.split_tab_id.is_some() {
        st.session.split_tab_id = None;
        relayout_views(st);
        return;
    }
    // Release WebKit process immediately when closing or putting pin to sleep!
    if let Some(wv) = st.webviews.remove(&closed_id) {
        msg0_void(wv, sel("removeFromSuperview"));
        msg0_void(wv, sel("release"));
    }
    let _ = is_pinned;
    st.session.close_or_sleep_active();
    relayout_views(st);
    sync_shell_ui(st);
});

menu_action!(act_focus_omni, |st| unsafe {
    st.session.sidebar_visible = true;
    relayout_views(st);
    eval_js(st.shell_webview, "window.__veloFocusOmni();");
});

menu_action!(act_toggle_sidebar, |st| unsafe {
    st.session.sidebar_visible = !st.session.sidebar_visible;
    relayout_views(st);
});

menu_action!(act_toggle_orientation, |st| unsafe {
    st.session.vertical_tabs = !st.session.vertical_tabs;
    relayout_views(st);
    sync_shell_ui(st);
});

menu_action!(act_toggle_reader, |st| unsafe {
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        eval_js(wv, "window.__veloToggleReader && window.__veloToggleReader();");
    }
});

menu_action!(act_toggle_pip, |st| unsafe {
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        eval_js(wv, "window.__veloTogglePiP && window.__veloTogglePiP();");
    }
});

menu_action!(act_toggle_zapper, |st| unsafe {
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        eval_js(wv, "window.__veloToggleZapper && window.__veloToggleZapper();");
    }
});

menu_action!(act_clear_zapped, |st| unsafe {
    let active_url = st
        .session
        .tabs
        .iter()
        .find(|t| t.id == st.session.active_tab_id)
        .map(|t| t.url.clone())
        .unwrap_or_default();
    st.curtain.clear_host(&active_url);
    let _ = std::fs::write(st.data_dir.join("curtain.json"), st.curtain.to_json());
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        let _ = msg0(wv, sel("reload"));
    }
});

menu_action!(act_toggle_split, |st| unsafe {
    if st.session.split_tab_id.is_some() {
        st.session.split_tab_id = None;
    } else {
        let id = st.session.add_tab("Split Page", "https://www.wikipedia.org", false, false);
        st.session.split_tab_id = Some(id);
        let prev = st.session.active_tab_id;
        st.session.active_tab_id = id;
        let _ = ensure_active_webview(st);
        st.session.active_tab_id = prev;
    }
    relayout_views(st);
    sync_shell_ui(st);
});

menu_action!(act_back, |st| unsafe {
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        let _ = msg0(wv, sel("goBack"));
    }
});

menu_action!(act_forward, |st| unsafe {
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        let _ = msg0(wv, sel("goForward"));
    }
});

menu_action!(act_reload, |st| unsafe {
    if let Some(&wv) = st.webviews.get(&st.session.active_tab_id) {
        let _ = msg0(wv, sel("reload"));
    }
});

menu_action!(act_open_update_wizard, |_st| {
    let app_bundle = enclosing_app_bundle();
    let helper = app_bundle.join("Contents/Helpers/Velo Updater.app/Contents/MacOS/velo-updater");
    if helper.exists() {
        let _ = std::process::Command::new(helper)
            .args(["--edition", "light"])
            .spawn();
    }
});

menu_action!(act_rollback_patch, |st| {
    let backup_root = st.data_dir.join("velo-patch-backups");
    let app_bundle = enclosing_app_bundle();
    if velo_core::patch_updater::rollback_latest_backup(&app_bundle, &backup_root).is_ok() {
        velo_core::patch_updater::spawn_app_restart(&app_bundle, Some("velo-light"));
        std::process::exit(0);
    }
});

menu_action!(act_switch_mode, |_st| {
    let app_bundle = enclosing_app_bundle();
    let launcher = app_bundle.join("Contents/MacOS/velo-launcher");
    if launcher.exists() {
        let _ = std::process::Command::new(launcher).arg("--setup").spawn();
        std::process::exit(0);
    }
});

unsafe extern "C" fn on_window_did_resize(_self: Id, _cmd: Sel, _notif: Id) {
    APP.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            relayout_views(st);
        }
    });
}

unsafe fn register_controller_class() -> Class {
    let name = std::ffi::CString::new("VeloLightController").unwrap();
    let existing = objc_getClass(name.as_ptr());
    if !existing.is_null() {
        return existing;
    }
    let pair = objc_allocateClassPair(cls("NSObject"), name.as_ptr(), 0);
    let proto_name = std::ffi::CString::new("WKScriptMessageHandler").unwrap();
    let proto = objc_getProtocol(proto_name.as_ptr());
    if !proto.is_null() {
        class_addProtocol(pair, proto);
    }
    let void_id = std::ffi::CString::new("v@:@").unwrap();
    let msg_types = std::ffi::CString::new("v@:@@").unwrap();

    class_addMethod(
        pair,
        sel("userContentController:didReceiveScriptMessage:"),
        handle_script_message as *const std::ffi::c_void,
        msg_types.as_ptr(),
    );
    class_addMethod(
        pair,
        sel("windowDidResize:"),
        on_window_did_resize as *const std::ffi::c_void,
        void_id.as_ptr(),
    );

    for (sel_name, func) in [
        ("actNewTab:", act_new_tab as *const std::ffi::c_void),
        ("actCloseTab:", act_close_tab as *const std::ffi::c_void),
        ("actFocusOmni:", act_focus_omni as *const std::ffi::c_void),
        ("actToggleSidebar:", act_toggle_sidebar as *const std::ffi::c_void),
        ("actToggleOrient:", act_toggle_orientation as *const std::ffi::c_void),
        ("actToggleReader:", act_toggle_reader as *const std::ffi::c_void),
        ("actTogglePiP:", act_toggle_pip as *const std::ffi::c_void),
        ("actToggleZapper:", act_toggle_zapper as *const std::ffi::c_void),
        ("actClearZapped:", act_clear_zapped as *const std::ffi::c_void),
        ("actToggleSplit:", act_toggle_split as *const std::ffi::c_void),
        ("actBack:", act_back as *const std::ffi::c_void),
        ("actForward:", act_forward as *const std::ffi::c_void),
        ("actReload:", act_reload as *const std::ffi::c_void),
        ("actOpenUpdateWizard:", act_open_update_wizard as *const std::ffi::c_void),
        ("actRollbackPatch:", act_rollback_patch as *const std::ffi::c_void),
        ("actSwitchMode:", act_switch_mode as *const std::ffi::c_void),
    ] {
        class_addMethod(pair, sel(sel_name), func, void_id.as_ptr());
    }

    objc_registerClassPair(pair);
    pair
}

unsafe fn build_menubar(app: Id, controller: Id) {
    let menubar = msg0(msg0(cls("NSMenu"), sel("alloc")), sel("init"));

    // App Menu
    let app_item = msg0(msg0(cls("NSMenuItem"), sel("alloc")), sel("init"));
    msg1_void(menubar, sel("addItem:"), app_item);
    let app_menu = msg1_id(
        msg0(cls("NSMenu"), sel("alloc")),
        sel("initWithTitle:"),
        nsstring("Velo"),
    );
    let quit_item = msg3_menu_item(
        msg0(cls("NSMenuItem"), sel("alloc")),
        sel("initWithTitle:action:keyEquivalent:"),
        nsstring("Quit Velo"),
        sel("terminate:"),
        nsstring("q"),
    );
    msg1_void(app_menu, sel("addItem:"), quit_item);
    msg1_void(app_item, sel("setSubmenu:"), app_menu);

    // Standard macOS Edit Menu (Responder chain: Copy/Paste/Cut/Undo/Select All)
    let edit_item = msg0(msg0(cls("NSMenuItem"), sel("alloc")), sel("init"));
    msg1_void(menubar, sel("addItem:"), edit_item);
    let edit_menu = msg1_id(
        msg0(cls("NSMenu"), sel("alloc")),
        sel("initWithTitle:"),
        nsstring("Edit"),
    );
    for (title, action, key, extra_shift) in [
        ("Undo", "undo:", "z", false),
        ("Redo", "redo:", "Z", true),
        ("Cut", "cut:", "x", false),
        ("Copy", "copy:", "c", false),
        ("Paste", "paste:", "v", false),
        ("Select All", "selectAll:", "a", false),
    ] {
        let mi = msg3_menu_item(
            msg0(cls("NSMenuItem"), sel("alloc")),
            sel("initWithTitle:action:keyEquivalent:"),
            nsstring(title),
            sel(action),
            nsstring(key),
        );
        if extra_shift {
            msg1_usize(mi, sel("setKeyEquivalentModifierMask:"), (1 << 20) | (1 << 17));
        }
        msg1_void(edit_menu, sel("addItem:"), mi);
    }
    msg1_void(edit_item, sel("setSubmenu:"), edit_menu);

    // File / Tabs / View Menu (Search keyboard shortcut parity!)
    let tabs_item = msg0(msg0(cls("NSMenuItem"), sel("alloc")), sel("init"));
    msg1_void(menubar, sel("addItem:"), tabs_item);
    let tabs_menu = msg1_id(
        msg0(cls("NSMenu"), sel("alloc")),
        sel("initWithTitle:"),
        nsstring("Browser"),
    );

    let add_entry = |title: &str, action: &str, key: &str, mask: Option<usize>| {
        let item = msg3_menu_item(
            msg0(cls("NSMenuItem"), sel("alloc")),
            sel("initWithTitle:action:keyEquivalent:"),
            nsstring(title),
            sel(action),
            nsstring(key),
        );
        msg1_void(item, sel("setTarget:"), controller);
        if let Some(m) = mask {
            msg1_usize(item, sel("setKeyEquivalentModifierMask:"), m);
        }
        msg1_void(tabs_menu, sel("addItem:"), item);
    };

    const CMD: usize = 1 << 20;
    const SHIFT: usize = 1 << 17;
    const OPT: usize = 1 << 19;

    add_entry("New Tab", "actNewTab:", "t", Some(CMD));
    add_entry("Close / Sleep Tab", "actCloseTab:", "w", Some(CMD));
    add_entry("Address & Search", "actFocusOmni:", "l", Some(CMD));
    add_entry("Quick Tab Switcher", "actFocusOmni:", "k", Some(CMD));
    add_entry("Split Current Page", "actToggleSplit:", "n", Some(CMD | OPT));
    add_entry("Fold Sidebar Away", "actToggleSidebar:", "s", Some(CMD));
    add_entry("Switch Side / Top Tabs", "actToggleOrient:", "S", Some(CMD | SHIFT));
    add_entry("Reading Mode", "actToggleReader:", "R", Some(CMD | SHIFT));
    add_entry("Float Video (PiP)", "actTogglePiP:", "P", Some(CMD | SHIFT));
    add_entry("Hide Anything (Zapper)", "actToggleZapper:", "H", Some(CMD | SHIFT));
    add_entry("Reset Hidden on Site", "actClearZapped:", "U", Some(CMD | SHIFT));
    add_entry("Back", "actBack:", "[", Some(CMD));
    add_entry("Forward", "actForward:", "]", Some(CMD));
    add_entry("Reload", "actReload:", "r", Some(CMD));

    msg1_void(tabs_item, sel("setSubmenu:"), tabs_menu);

    // Update Menu -> Opens Velo Update Wizard / Rollback
    let update_item = msg0(msg0(cls("NSMenuItem"), sel("alloc")), sel("init"));
    msg1_void(menubar, sel("addItem:"), update_item);
    let update_menu = msg1_id(
        msg0(cls("NSMenu"), sel("alloc")),
        sel("initWithTitle:"),
        nsstring("Update"),
    );
    let wiz_item = msg3_menu_item(
        msg0(cls("NSMenuItem"), sel("alloc")),
        sel("initWithTitle:action:keyEquivalent:"),
        nsstring("Software Update…"),
        sel("actOpenUpdateWizard:"),
        nsstring(""),
    );
    msg1_void(wiz_item, sel("setTarget:"), controller);
    let rb_item = msg3_menu_item(
        msg0(cls("NSMenuItem"), sel("alloc")),
        sel("initWithTitle:action:keyEquivalent:"),
        nsstring("Restore Previous Version"),
        sel("actRollbackPatch:"),
        nsstring(""),
    );
    msg1_void(rb_item, sel("setTarget:"), controller);
    let sw_item = msg3_menu_item(
        msg0(cls("NSMenuItem"), sel("alloc")),
        sel("initWithTitle:action:keyEquivalent:"),
        nsstring("Switch Velo Mode…"),
        sel("actSwitchMode:"),
        nsstring(""),
    );
    msg1_void(sw_item, sel("setTarget:"), controller);
    msg1_void(update_menu, sel("addItem:"), wiz_item);
    msg1_void(update_menu, sel("addItem:"), rb_item);
    msg1_void(update_menu, sel("addItem:"), sw_item);
    msg1_void(update_item, sel("setSubmenu:"), update_menu);

    msg1_void(app, sel("setMainMenu:"), menubar);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!("{}", VERSION_STR);
        return;
    }
    if args.iter().any(|a| a == "--self-test") {
        assert!(!cls("NSApplication").is_null());
        assert!(!cls("WKWebView").is_null());
        assert!(!cls("WKContentRuleListStore").is_null());
        let shield = ShieldStore::new();
        assert!(shield.compile_webkit_content_rules().len() > 100);
        println!("SELF_TEST_OK: {}", VERSION_STR);
        return;
    }

    unsafe {
        let app = msg0(cls("NSApplication"), sel("sharedApplication"));
        let _ = msg1_isize(app, sel("setActivationPolicy:"), 0); // NSApplicationActivationPolicyRegular

        let ctrl_cls = register_controller_class();
        let controller = msg0(msg0(ctrl_cls, sel("alloc")), sel("init"));

        let data_dir = app_support_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let session = SessionState::load_from_file(&data_dir.join("session.json"))
            .unwrap_or_else(SessionState::new);
        let curtain = std::fs::read_to_string(data_dir.join("curtain.json"))
            .map(|s| CurtainStore::from_json(&s))
            .unwrap_or_default();
        let shield = ShieldStore::new();

        // Style mask: Titled (1) | Closable (2) | Miniaturizable (4) | Resizable (8) | FullSizeContentView (1<<15)
        let style_mask: usize = 1 | 2 | 4 | 8 | (1 << 15);
        let win_alloc = msg0(cls("NSWindow"), sel("alloc"));
        let window = msg4_window(
            win_alloc,
            sel("initWithContentRect:styleMask:backing:defer:"),
            NSRect::new(140.0, 100.0, 1280.0, 820.0),
            style_mask,
            2, // NSBackingStoreBuffered
            false,
        );
        msg1_void(window, sel("setTitle:"), nsstring("Velo"));
        msg1_usize(window, sel("setTitleVisibility:"), 1); // NSWindowTitleHidden
        msg1_bool(window, sel("setTitlebarAppearsTransparent:"), true);
        msg1_void(window, sel("setDelegate:"), controller);

        let root_view = msg1_rect(
            msg0(cls("NSView"), sel("alloc")),
            sel("initWithFrame:"),
            NSRect::new(0.0, 0.0, 1280.0, 820.0),
        );
        msg1_void(window, sel("setContentView:"), root_view);

        // Shell WKWebView (Sidebar / Top Bar)
        let shell_cfg = msg0(msg0(cls("WKWebViewConfiguration"), sel("alloc")), sel("init"));
        let shell_ucc = msg0(shell_cfg, sel("userContentController"));
        msg2_void(
            shell_ucc,
            sel("addScriptMessageHandler:name:"),
            controller,
            nsstring("veloShell"),
        );
        let shell_wv = msg2_rect_id(
            msg0(cls("WKWebView"), sel("alloc")),
            sel("initWithFrame:configuration:"),
            NSRect::new(0.0, 0.0, 224.0, 820.0),
            shell_cfg,
        );
        let _ = msg2_id(
            shell_wv,
            sel("loadHTMLString:baseURL:"),
            nsstring(SHELL_HTML),
            NIL,
        );
        msg1_void(root_view, sel("addSubview:"), shell_wv);

        // Shared Page WKWebViewConfiguration + Element Zapper / Reader / PiP / Peek user script
        let page_cfg = msg0(msg0(cls("WKWebViewConfiguration"), sel("alloc")), sel("init"));
        let page_ucc = msg0(page_cfg, sel("userContentController"));
        msg2_void(
            page_ucc,
            sel("addScriptMessageHandler:name:"),
            controller,
            nsstring("veloBridge"),
        );
        let bridge_us = msg3_user_script(
            msg0(cls("WKUserScript"), sel("alloc")),
            sel("initWithSource:injectionTime:forMainFrameOnly:"),
            nsstring(PAGE_BRIDGE_JS),
            1, // AtDocumentEnd
            true,
        );
        msg1_void(page_ucc, sel("addUserScript:"), bridge_us);

        APP.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                session,
                shield,
                curtain,
                data_dir,
                _window: window,
                root_view,
                shell_webview: shell_wv,
                page_config: page_cfg,
                webviews: HashMap::new(),
                compiled_rule_list: NIL,
            });
        });

        APP.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                recompile_shield(st);
                relayout_views(st);
                sync_shell_ui(st);
            }
        });

        build_menubar(app, controller);
        msg0_void(window, sel("center"));
        msg1_void(window, sel("makeKeyAndOrderFront:"), NIL);
        msg1_bool(app, sel("activateIgnoringOtherApps:"), true);

        // If a URL was passed on CLI, open it in a tab
        if let Some(cli_url) = args.get(1).filter(|s| s.starts_with("http")) {
            APP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let id = st.session.add_tab(cli_url, cli_url, false, false);
                    st.session.select_tab(id);
                    relayout_views(st);
                    sync_shell_ui(st);
                }
            });
        }

        // Refresh shell once HTML finishes initial parse
        APP.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                sync_shell_ui(st);
            }
        });

        msg0_void(app, sel("run"));
    }
}
