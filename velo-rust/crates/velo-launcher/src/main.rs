// Velo Unified Launcher (`velo-launcher`)
// Single-app macOS entrypoint for Velo.app:
//   - On first launch (or `--setup`), opens a native macOS setup screen to choose
//     Velo Pro (Gecko), Velo Fast (Chromium), or Velo Light (WebKit).
//   - On subsequent launches (or `--mode=<pro|fast|light>`), immediately execs into
//     the chosen embedded engine with low-RAM tuning.

mod objc_rt;
mod setup_html;

use std::cell::RefCell;
use std::env;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use objc_rt::*;
use setup_html::SETUP_HTML;
use velo_core::arc_import::auto_import_from_disk;
use velo_core::json::parse_json;
use velo_core::mode::{load_mode, save_mode, VeloMode};

const VERSION_STR: &str = "Velo 1.1.0-Beta 1 (Unified Launcher)";

thread_local! {
    static BUNDLE_PATH: RefCell<PathBuf> = RefCell::new(PathBuf::from("/Applications/Velo.app"));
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

fn exec_mode(bundle: &Path, mode: VeloMode, extra_args: &[String]) -> ! {
    match mode {
        VeloMode::Pro => {
            let bin = bundle.join("Contents/MacOS/zen");
            let mut cmd = Command::new(&bin);
            cmd.args(extra_args);
            let err = cmd.exec();
            eprintln!("Failed to launch Velo Pro ({}): {}", bin.display(), err);
            std::process::exit(1);
        }
        VeloMode::Light => {
            let bin = bundle.join("Contents/MacOS/velo-light");
            let mut cmd = Command::new(&bin);
            cmd.args(extra_args);
            let err = cmd.exec();
            eprintln!("Failed to launch Velo Light ({}): {}", bin.display(), err);
            std::process::exit(1);
        }
        VeloMode::Fast => {
            let fast_root = bundle.join("Contents/Helpers/VeloFastRuntime.app/Contents");
            let bin = fast_root.join("MacOS/Helium.real");
            let ext = fast_root.join("Resources/velo-productivity");
            let mut cmd = Command::new(&bin);
            if ext.exists() {
                cmd.arg(format!("--load-extension={}", ext.display()));
            }
            cmd.args([
                "--renderer-process-limit=4",
                "--disk-cache-size=67108864",
                "--media-cache-size=33554432",
                "--disable-features=OptimizationHints,OptimizationTargetPrediction,AutofillServerCommunication",
            ]);
            cmd.args(extra_args);
            let err = cmd.exec();
            eprintln!("Failed to launch Velo Fast ({}): {}", bin.display(), err);
            std::process::exit(1);
        }
    }
}

unsafe extern "C" fn handle_setup_msg(
    _self: Id,
    _cmd: Sel,
    _ucc: Id,
    message: Id,
) {
    let body = nsstring_to_rust(msg0(message, sel("body")));
    let Ok(parsed) = parse_json(&body) else {
        return;
    };
    if parsed.get("cmd").and_then(|v| v.as_str()) != Some("complete") {
        return;
    }

    let mode_str = parsed.get("mode").and_then(|v| v.as_str()).unwrap_or("pro");
    let mode = VeloMode::from_str_opt(mode_str).unwrap_or(VeloMode::Pro);
    let import_arc = parsed
        .get("importArc")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if import_arc {
        let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned()));
        let _ = auto_import_from_disk(&home);
    }

    let _ = save_mode(mode);

    let bundle = BUNDLE_PATH.with(|c| c.borrow().clone());
    let quoted = format!("'{}'", bundle.to_string_lossy().replace('\'', "'\\''"));
    let _ = Command::new("/bin/sh")
        .args(["-c", &format!("sleep 0.25; open -n {}", quoted)])
        .spawn();

    let app = msg0(cls("NSApplication"), sel("sharedApplication"));
    msg1_void(app, sel("terminate:"), NIL);
}

unsafe fn register_delegate_class() -> Class {
    let name = std::ffi::CString::new("VeloSetupController").unwrap();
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
        handle_setup_msg as *const std::ffi::c_void,
        msg_types.as_ptr(),
    );
    objc_registerClassPair(pair);
    pair
}

fn main() {
    let args: Vec<String> = env::args().collect();

    let force_setup = args.iter().any(|a| a == "--setup");
    let mut override_mode: Option<VeloMode> = None;
    let mut passthrough: Vec<String> = Vec::new();

    for arg in args.iter().skip(1) {
        if let Some(m) = arg.strip_prefix("--mode=") {
            override_mode = VeloMode::from_str_opt(m);
        } else if arg == "--setup" {
            // handled via force_setup
        } else {
            passthrough.push(arg.clone());
        }
    }

    if override_mode.is_none() {
        if args.iter().any(|a| a == "--version" || a == "-v") {
            println!("{}", VERSION_STR);
            return;
        }
        if args.iter().any(|a| a == "--self-test") {
            assert!(!cls("NSApplication").is_null());
            assert!(!cls("WKWebView").is_null());
            println!("LAUNCHER_SELF_TEST_OK");
            return;
        }
    }

    let bundle = enclosing_app_bundle();
    BUNDLE_PATH.with(|c| *c.borrow_mut() = bundle.clone());

    if !force_setup {
        if let Some(mode) = override_mode.or_else(load_mode) {
            exec_mode(&bundle, mode, &passthrough);
        }
    }

    // Show one-time native macOS setup screen
    unsafe {
        let app = msg0(cls("NSApplication"), sel("sharedApplication"));
        let _ = msg1_isize(app, sel("setActivationPolicy:"), 0);

        let ctrl_cls = register_delegate_class();
        let ctrl = msg0(msg0(ctrl_cls, sel("alloc")), sel("init"));

        let style_mask: usize = 1 | 2 | 4 | (1 << 15);
        let window = msg4_window(
            msg0(cls("NSWindow"), sel("alloc")),
            sel("initWithContentRect:styleMask:backing:defer:"),
            NSRect::new(260.0, 180.0, 560.0, 500.0),
            style_mask,
            2,
            false,
        );
        msg1_void(window, sel("setTitle:"), nsstring("Welcome to Velo"));
        msg1_usize(window, sel("setTitleVisibility:"), 1);
        msg1_bool(window, sel("setTitlebarAppearsTransparent:"), true);

        let cfg = msg0(msg0(cls("WKWebViewConfiguration"), sel("alloc")), sel("init"));
        let ucc = msg0(cfg, sel("userContentController"));
        msg2_void(
            ucc,
            sel("addScriptMessageHandler:name:"),
            ctrl,
            nsstring("veloSetup"),
        );

        let wv = msg2_rect_id(
            msg0(cls("WKWebView"), sel("alloc")),
            sel("initWithFrame:configuration:"),
            NSRect::new(0.0, 0.0, 560.0, 500.0),
            cfg,
        );
        let _ = msg2_id(wv, sel("loadHTMLString:baseURL:"), nsstring(SETUP_HTML), NIL);
        msg1_void(window, sel("setContentView:"), wv);

        msg0_void(window, sel("center"));
        msg1_void(window, sel("makeKeyAndOrderFront:"), NIL);
        msg1_bool(app, sel("activateIgnoringOtherApps:"), true);
        msg0_void(app, sel("run"));
    }
}
