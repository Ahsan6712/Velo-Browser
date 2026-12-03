// Velo Update Wizard (`velo-updater`)
// Native macOS 3-step Update & Rollback Wizard shared across Velo Pro, Velo Fast, and Velo Light.

mod objc_rt;
mod wizard_html;

use std::cell::RefCell;
use std::env;
use std::path::PathBuf;
use std::process::Command;

use objc_rt::*;
use velo_core::json::{parse_json, write_escaped_string};
use velo_core::patch_updater::{
    apply_previewed_patch, inspect_and_verify_patch_zip, rollback_latest_backup, spawn_app_restart,
    PatchPreview,
};
use wizard_html::WIZARD_HTML;

struct WizardState {
    edition: String,
    webview: Id,
    preview: Option<PatchPreview>,
    local_zip: Option<PathBuf>,
}

thread_local! {
    static WIZ: RefCell<Option<WizardState>> = const { RefCell::new(None) };
}

fn target_for_edition(edition: &str) -> (PathBuf, &'static str, &'static str) {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
    let support = PathBuf::from(home).join("Library/Application Support");
    match edition {
        "fast" => (
            PathBuf::from("/Applications/Velo Fast.app"),
            "Helium",
            Box::leak(
                support
                    .join("Velo Fast/velo-patch-backups")
                    .to_string_lossy()
                    .into_owned()
                    .into_boxed_str(),
            ),
        ),
        "light" => (
            PathBuf::from("/Applications/Velo Light.app"),
            "velo-light",
            Box::leak(
                support
                    .join("Velo Light/velo-patch-backups")
                    .to_string_lossy()
                    .into_owned()
                    .into_boxed_str(),
            ),
        ),
        _ => (
            PathBuf::from("/Applications/Velo.app"),
            "zen",
            Box::leak(
                support
                    .join("zen/velo-patch-backups")
                    .to_string_lossy()
                    .into_owned()
                    .into_boxed_str(),
            ),
        ),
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

fn fetch_latest_patch_url_curl() -> Result<(String, String), String> {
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
        return Err("GitHub release check failed".to_owned());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    let root = parse_json(&body).map_err(|_| "Malformed GitHub API response")?;
    let releases = root.as_array().ok_or("Expected release array")?;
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
                        return Ok((url.to_owned(), format!("{} ({})", name, tag)));
                    }
                }
            }
        }
    }
    Err("No v1.1.* -patch.zip found in recent releases".to_owned())
}

fn download_patch_curl(url: &str, dest: &PathBuf) -> Result<u64, String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS patch URLs are allowed".to_owned());
    }
    let st = Command::new("/usr/bin/curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(dest)
        .arg(url)
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() {
        return Err("Failed to download .zip patch".to_owned());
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
                        js.push_str(", \"Local .zip selected (offline-ready). Click Next to inspect.\");");
                        eval_js(wv, &js);
                    }
                }
            }
            "fetchLatest" => match fetch_latest_patch_url_curl() {
                Ok((url, label)) => {
                    st.local_zip = None;
                    let mut js = String::from("window.__setSource(");
                    write_escaped_string(&mut js, &url);
                    js.push(',');
                    write_escaped_string(&mut js, &format!("Found {} — Click Next to inspect & verify.", label));
                    js.push_str(");");
                    eval_js(wv, &js);
                }
                Err(e) => {
                    let mut js = String::from("window.__setSource(null, ");
                    write_escaped_string(&mut js, &e);
                    js.push_str(");");
                    eval_js(wv, &js);
                }
            },
            "prepare" => {
                let src_str = parsed.get("source").and_then(|v| v.as_str()).unwrap_or("").trim();
                if src_str.is_empty() {
                    eval_js(wv, "window.__setSource(null, \"Select a local .zip or enter an HTTPS patch URL.\");");
                    return;
                }
                let zip_path = if src_str.starts_with("https://") {
                    eval_js(wv, "window.__setProgress(20, \"Downloading update patch…\", \"Connecting…\", \"Downloading patch archive...\");");
                    let tmp_zip = env::temp_dir().join("velo_wizard_dl.zip");
                    match download_patch_curl(src_str, &tmp_zip) {
                        Ok(bytes) => {
                            eval_js(
                                wv,
                                &format!(
                                    "window.__setProgress(50, \"Verifying offline checksums…\", \"{} bytes downloaded\", \"Downloaded {} bytes.\");",
                                    bytes, bytes
                                ),
                            );
                            tmp_zip
                        }
                        Err(e) => {
                            let mut js = String::from("window.__setStep(1); window.__setSource(null, ");
                            write_escaped_string(&mut js, &e);
                            js.push_str(");");
                            eval_js(wv, &js);
                            return;
                        }
                    }
                } else {
                    PathBuf::from(src_str)
                };

                match inspect_and_verify_patch_zip(&zip_path) {
                    Ok(prev) => {
                        let meta = format!(
                            "{} ({}) · {} verified file operation(s) · Target: Velo {}",
                            prev.patch_id,
                            prev.version,
                            prev.operations.len(),
                            st.edition.to_ascii_uppercase()
                        );
                        let cl = format!("{}\n\n---\n\n{}", prev.changelog_md, prev.instructions_md);
                        st.preview = Some(prev);
                        let mut js = String::from("window.__showPreview(");
                        write_escaped_string(&mut js, &meta);
                        js.push(',');
                        write_escaped_string(&mut js, &cl);
                        js.push_str(");");
                        eval_js(wv, &js);
                    }
                    Err(e) => {
                        let mut js = String::from("window.__setStep(1); window.__setSource(null, ");
                        write_escaped_string(&mut js, &e);
                        js.push_str(");");
                        eval_js(wv, &js);
                    }
                }
            }
            "install" => {
                let Some(prev) = st.preview.take() else {
                    return;
                };
                let (app_bundle, proc_name, backup_root) = target_for_edition(&st.edition);
                eval_js(wv, "window.__setProgress(70, \"Backing up & applying patch…\", \"Target locked\", \"Creating backup & patching files...\");");
                let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
                let profile_dir = PathBuf::from(home).join("Library/Application Support/zen");
                match apply_previewed_patch(&prev, &app_bundle, &profile_dir, &PathBuf::from(backup_root)) {
                    Ok(()) => {
                        eval_js(wv, "window.__setProgress(100, \"Patch installed! Restarting browser…\", \"100% Complete\", \"Signed OK. Restarting target browser...\");");
                        spawn_app_restart(&app_bundle, Some(proc_name));
                        std::thread::spawn(|| {
                            std::thread::sleep(std::time::Duration::from_millis(700));
                            std::process::exit(0);
                        });
                    }
                    Err(e) => {
                        let mut js = String::from("window.__setProgress(0, \"Patch failed\", \"Error\", ");
                        write_escaped_string(&mut js, &e);
                        js.push_str(");");
                        eval_js(wv, &js);
                    }
                }
            }
            "rollback" => {
                let (app_bundle, proc_name, backup_root) = target_for_edition(&st.edition);
                match rollback_latest_backup(&app_bundle, &PathBuf::from(backup_root)) {
                    Ok(()) => {
                        eval_js(wv, "window.__setProgress(100, \"Rollback complete! Restarting browser…\", \"100% Restored\", \"Backup restored & re-signed.\");");
                        spawn_app_restart(&app_bundle, Some(proc_name));
                    }
                    Err(e) => {
                        let mut js = String::from("window.__setSource(null, ");
                        write_escaped_string(&mut js, &format!("Rollback error: {}", e));
                        js.push_str(");");
                        eval_js(wv, &js);
                    }
                }
            }
            _ => {}
        }
    });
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
        unsafe {
            assert!(!cls("NSApplication").is_null());
            assert!(!cls("WKWebView").is_null());
        }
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

        let ctrl_cls = register_delegate_class();
        let ctrl = msg0(msg0(ctrl_cls, sel("alloc")), sel("init"));

        let style_mask: usize = 1 | 2 | 4 | 8 | (1 << 15);
        let window = msg4_window(
            msg0(cls("NSWindow"), sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            NSRect::new(260.0, 180.0, 540.0, 500.0),
            style_mask,
            2,
            false,
        );
        msg1_void(window, sel("setTitle:"), nsstring("Velo Update Wizard"));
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
            NSRect::new(0.0, 0.0, 540.0, 500.0),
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
