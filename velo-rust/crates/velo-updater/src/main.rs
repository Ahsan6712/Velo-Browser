// Velo Software Update (`velo-updater`)
// Native macOS Software Update & Rollback dialog shared across Velo Pro, Velo Fast, and Velo Light.

mod objc_rt;
mod wizard_html;

use std::cell::RefCell;
use std::env;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;

use objc_rt::*;
use velo_core::json::{parse_json, write_escaped_string};
use velo_core::patch_updater::{
    apply_previewed_patch, inspect_and_verify_patch_zip, rollback_latest_backup, spawn_app_restart,
    PatchPreview,
};
use wizard_html::WIZARD_HTML;

extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

fn run_on_main<F: FnOnce() + Send + 'static>(f: F) {
    extern "C" fn trampoline<F: FnOnce() + Send + 'static>(ctx: *mut c_void) {
        let boxed: Box<F> = unsafe { Box::from_raw(ctx as *mut F) };
        boxed();
    }
    let ptr = Box::into_raw(Box::new(f)) as *mut c_void;
    unsafe {
        dispatch_async_f(&_dispatch_main_q as *const c_void, ptr, trampoline::<F>);
    }
}

struct WizardState {
    edition: String,
    webview: Id,
    preview: Option<PatchPreview>,
    local_zip: Option<PathBuf>,
}

thread_local! {
    static WIZ: RefCell<Option<WizardState>> = const { RefCell::new(None) };
}

fn enclosing_app_bundle() -> PathBuf {
    // Expected: <App>.app/Contents/Helpers/Velo Updater.app/Contents/MacOS/velo-updater
    if let Ok(exe) = env::current_exe() {
        let mut cur = exe.parent();
        while let Some(dir) = cur {
            if dir.extension().and_then(|e| e.to_str()) == Some("app")
                && dir.file_name().and_then(|n| n.to_str()) != Some("Velo Updater.app")
            {
                return dir.to_path_buf();
            }
            cur = dir.parent();
        }
    }
    PathBuf::from("/Applications/Velo.app")
}

fn target_for_edition(edition: &str) -> (PathBuf, &'static str, PathBuf) {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
    let support = PathBuf::from(home).join("Library/Application Support");
    let bundle = enclosing_app_bundle();
    match edition {
        "fast" => (
            bundle.clone(),
            "Helium.real",
            support.join("Velo Fast/velo-patch-backups"),
        ),
        "light" => (
            bundle.clone(),
            "velo-light",
            support.join("Velo Light/velo-patch-backups"),
        ),
        _ => (bundle, "zen", support.join("zen/velo-patch-backups")),
    }
}

unsafe fn eval_js(wv: Id, js: &str) {
    if !wv.is_null() {
        msg2_void(
            wv,
            sel("evaluateJavaScript:completionHandler:"),
            nsstring(js),
            NIL,
        );
    }
}

fn eval_js_main(js: String) {
    run_on_main(move || {
        WIZ.with(|cell| {
            if let Some(st) = cell.borrow().as_ref() {
                unsafe {
                    eval_js(st.webview, &js);
                }
            }
        });
    });
}

fn fetch_latest_patch_url_curl() -> Result<(String, String, String), String> {
    let out = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "https://api.github.com/repos/Ahsan6712/Velo-Browser/releases?per_page=20",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Unable to reach GitHub release server.".to_owned());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    let root = parse_json(&body).map_err(|_| "Malformed GitHub API response.".to_owned())?;
    let releases = root.as_array().ok_or("Expected release array.")?;
    for rel in releases {
        let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
        if !tag.starts_with("v1.1.") {
            continue;
        }
        if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
            for a in assets {
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if name.ends_with("-patch.zip") {
                    if let Some(url) = a.get("browser_download_url").and_then(|v| v.as_str()) {
                        return Ok((url.to_owned(), name.to_owned(), tag.to_owned()));
                    }
                }
            }
        }
    }
    Err("Your Velo 1.1.0-Beta 1 installation is up to date.".to_owned())
}

fn download_patch_curl(url: &str, dest: &PathBuf) -> Result<u64, String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS patch URLs are allowed.".to_owned());
    }
    let st = Command::new("/usr/bin/curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(dest)
        .arg(url)
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() {
        return Err("Failed to download update package.".to_owned());
    }
    let sz = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    Ok(sz)
}

unsafe extern "C" fn handle_wizard_msg(
    _self: Id,
    _cmd: Sel,
    _ucc: Id,
    message: Id,
) {
    let body = nsstring_to_rust(msg0(message, sel("body")));
    let Ok(parsed) = parse_json(&body) else {
        return;
    };
    let cmd = parsed.get("cmd").and_then(|v| v.as_str()).unwrap_or("");

    WIZ.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else {
            return;
        };
        let wv = st.webview;

        match cmd {
            "close" => {
                let app = msg0(cls("NSApplication"), sel("sharedApplication"));
                msg1_void(app, sel("terminate:"), NIL);
            }
            "setEdition" => {
                if let Some(ed) = parsed.get("edition").and_then(|v| v.as_str()) {
                    st.edition = ed.to_owned();
                }
            }
            "pickLocal" => {
                let panel = msg0(cls("NSOpenPanel"), sel("openPanel"));
                msg1_bool(panel, sel("setCanChooseFiles:"), true);
                msg1_bool(panel, sel("setCanChooseDirectories:"), false);
                msg1_bool(panel, sel("setAllowsMultipleSelection:"), false);
                let resp = msg0_isize(panel, sel("runModal"));
                if resp == 1 {
                    let url_obj = msg0(panel, sel("URL"));
                    let path_ns = msg0(url_obj, sel("path"));
                    let p_str = nsstring_to_rust(path_ns);
                    if !p_str.is_empty() {
                        st.local_zip = Some(PathBuf::from(&p_str));
                        let mut js = String::from("window.__setSource(");
                        write_escaped_string(&mut js, &p_str);
                        js.push_str(", \"Local update package selected. Click Update Now to review.\");");
                        eval_js(wv, &js);
                    }
                }
            }
            "fetchLatest" => {
                std::thread::spawn(|| match fetch_latest_patch_url_curl() {
                    Ok((url, name, tag)) => {
                        let mut js = String::from("window.__setReady(");
                        write_escaped_string(&mut js, &url);
                        js.push(',');
                        write_escaped_string(&mut js, &format!("Velo {} Update Available", tag));
                        js.push(',');
                        write_escaped_string(
                            &mut js,
                            &format!("{} is ready to inspect and install.", name),
                        );
                        js.push_str(", \"Update Now\");");
                        eval_js_main(js);
                    }
                    Err(msg) => {
                        let mut js = String::from("window.__setReady(\"\", \"Software Update\", ");
                        write_escaped_string(&mut js, &msg);
                        js.push_str(", \"Check Again\");");
                        eval_js_main(js);
                    }
                });
            }
            "prepare" => {
                let src_str = parsed
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                if src_str.is_empty() {
                    eval_js(
                        wv,
                        "window.__setError(\"Select a local .zip or enter an HTTPS patch URL.\");",
                    );
                    return;
                }
                let edition = st.edition.clone();
                eval_js(
                    wv,
                    "window.__setProgress(22, \"Preparing update…\", \"Connecting…\");",
                );
                std::thread::spawn(move || {
                    let mut temp_dl: Option<PathBuf> = None;
                    let zip_path = if src_str.starts_with("https://") {
                        let tmp_zip = env::temp_dir().join("velo_wizard_dl.zip");
                        match download_patch_curl(&src_str, &tmp_zip) {
                            Ok(bytes) => {
                                eval_js_main(format!(
                                    "window.__setProgress(55, \"Verifying update package…\", \"{} bytes\");",
                                    bytes
                                ));
                                temp_dl = Some(tmp_zip.clone());
                                tmp_zip
                            }
                            Err(e) => {
                                let mut js = String::from("window.__setError(");
                                write_escaped_string(&mut js, &e);
                                js.push_str(");");
                                eval_js_main(js);
                                return;
                            }
                        }
                    } else {
                        PathBuf::from(&src_str)
                    };

                    let res = inspect_and_verify_patch_zip(&zip_path);
                    if let Some(p) = temp_dl {
                        let _ = std::fs::remove_file(p);
                    }
                    match res {
                        Ok(prev) => {
                            let meta = format!(
                                "{} · {} · {} verified files · Velo {}",
                                prev.version,
                                prev.patch_id,
                                prev.operations.len(),
                                edition.to_ascii_uppercase()
                            );
                            let cl = format!("{}\n\n---\n\n{}", prev.changelog_md, prev.instructions_md);
                            run_on_main(move || {
                                WIZ.with(|cell| {
                                    if let Some(st2) = cell.borrow_mut().as_mut() {
                                        let mut js = String::from("window.__showPreview(");
                                        write_escaped_string(&mut js, &meta);
                                        js.push(',');
                                        write_escaped_string(&mut js, &cl);
                                        js.push_str(");");
                                        unsafe {
                                            eval_js(st2.webview, &js);
                                        }
                                        st2.preview = Some(prev);
                                    }
                                });
                            });
                        }
                        Err(e) => {
                            let mut js = String::from("window.__setError(");
                            write_escaped_string(&mut js, &e);
                            js.push_str(");");
                            eval_js_main(js);
                        }
                    }
                });
            }
            "install" => {
                let Some(prev) = st.preview.take() else {
                    return;
                };
                let (app_bundle, proc_name, backup_root) = target_for_edition(&st.edition);
                eval_js(
                    wv,
                    "window.__setProgress(70, \"Installing update…\", \"Backing up & applying\");",
                );
                std::thread::spawn(move || {
                    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
                    let profile_dir = PathBuf::from(home).join("Library/Application Support/zen");
                    match apply_previewed_patch(&prev, &app_bundle, &profile_dir, &backup_root) {
                        Ok(()) => {
                            eval_js_main(
                                "window.__setProgress(100, \"Restarting Velo…\", \"Complete\");"
                                    .to_owned(),
                            );
                            spawn_app_restart(&app_bundle, Some(proc_name));
                            std::thread::sleep(std::time::Duration::from_millis(700));
                            std::process::exit(0);
                        }
                        Err(e) => {
                            let mut js = String::from("window.__setError(");
                            write_escaped_string(&mut js, &e);
                            js.push_str(");");
                            eval_js_main(js);
                        }
                    }
                });
            }
            "rollback" => {
                let (app_bundle, proc_name, backup_root) = target_for_edition(&st.edition);
                eval_js(
                    wv,
                    "window.__setProgress(65, \"Restoring previous version…\", \"Rolling back\");",
                );
                std::thread::spawn(move || {
                    match rollback_latest_backup(&app_bundle, &backup_root) {
                        Ok(()) => {
                            eval_js_main(
                                "window.__setProgress(100, \"Restarting Velo…\", \"Restored\");"
                                    .to_owned(),
                            );
                            spawn_app_restart(&app_bundle, Some(proc_name));
                            std::thread::sleep(std::time::Duration::from_millis(700));
                            std::process::exit(0);
                        }
                        Err(e) => {
                            let mut js = String::from("window.__setError(");
                            write_escaped_string(&mut js, &format!("Restore failed: {}", e));
                            js.push_str(");");
                            eval_js_main(js);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}

unsafe fn build_edit_menu(app: Id) {
    let menubar = msg0(msg0(cls("NSMenu"), sel("alloc")), sel("init"));
    let app_item = msg0(msg0(cls("NSMenuItem"), sel("alloc")), sel("init"));
    msg1_void(menubar, sel("addItem:"), app_item);
    let app_menu = msg1_id(
        msg0(cls("NSMenu"), sel("alloc")),
        sel("initWithTitle:"),
        nsstring("Software Update"),
    );
    let quit_item = msg3_menu_item(
        msg0(cls("NSMenuItem"), sel("alloc")),
        sel("initWithTitle:action:keyEquivalent:"),
        nsstring("Quit Software Update"),
        sel("terminate:"),
        nsstring("q"),
    );
    msg1_void(app_menu, sel("addItem:"), quit_item);
    msg1_void(app_item, sel("setSubmenu:"), app_menu);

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
    msg1_void(app, sel("setMainMenu:"), menubar);
}

unsafe fn register_delegate_class() -> Class {
    let name = std::ffi::CString::new("VeloWizardController").unwrap();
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
    let msg_types = std::ffi::CString::new("v@:@@").unwrap();
    class_addMethod(
        pair,
        sel("userContentController:didReceiveScriptMessage:"),
        handle_wizard_msg as *const std::ffi::c_void,
        msg_types.as_ptr(),
    );
    objc_registerClassPair(pair);
    pair
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        assert!(!cls("NSApplication").is_null());
        assert!(!cls("WKWebView").is_null());
        println!("WIZARD_SELF_TEST_OK");
        return;
    }

    let mut edition = "pro".to_owned();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--edition" && i + 1 < args.len() {
            edition = args[i + 1].to_ascii_lowercase();
            i += 1;
        }
        i += 1;
    }

    unsafe {
        let app = msg0(cls("NSApplication"), sel("sharedApplication"));
        let _ = msg1_isize(app, sel("setActivationPolicy:"), 0);
        build_edit_menu(app);

        let ctrl_cls = register_delegate_class();
        let ctrl = msg0(msg0(ctrl_cls, sel("alloc")), sel("init"));

        let style_mask: usize = 1 | 2 | 4 | 8 | (1 << 15);
        let window = msg4_window(
            msg0(cls("NSWindow"), sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            NSRect::new(260.0, 180.0, 520.0, 440.0),
            style_mask,
            2,
            false,
        );
        msg1_void(window, sel("setTitle:"), nsstring("Software Update"));
        msg1_usize(window, sel("setTitleVisibility:"), 1);
        msg1_bool(window, sel("setTitlebarAppearsTransparent:"), true);

        let cfg = msg0(msg0(cls("WKWebViewConfiguration"), sel("alloc")), sel("init"));
        let ucc = msg0(cfg, sel("userContentController"));
        msg2_void(
            ucc,
            sel("addScriptMessageHandler:name:"),
            ctrl,
            nsstring("veloWizard"),
        );

        let wv = msg2_rect_id(
            msg0(cls("WKWebView"), sel("alloc")),
            sel("initWithFrame:configuration:"),
            NSRect::new(0.0, 0.0, 520.0, 440.0),
            cfg,
        );
        let _ = msg2_id(wv, sel("loadHTMLString:baseURL:"), nsstring(WIZARD_HTML), NIL);
        msg1_void(window, sel("setContentView:"), wv);

        WIZ.with(|cell| {
            *cell.borrow_mut() = Some(WizardState {
                edition: edition.clone(),
                webview: wv,
                preview: None,
                local_zip: None,
            });
        });

        let mut init_js = String::from("window.__setEdition && window.__setEdition(");
        write_escaped_string(&mut init_js, &edition);
        init_js.push_str(");");
        eval_js(wv, &init_js);

        msg0_void(window, sel("center"));
        msg1_void(window, sel("makeKeyAndOrderFront:"), NIL);
        msg1_bool(app, sel("activateIgnoringOtherApps:"), true);
        msg0_void(app, sel("run"));
    }
}
