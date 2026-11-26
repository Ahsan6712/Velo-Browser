// High-speed native Rust CLI for zen-ai-organizer.
// Preserves exact JSON stdin/stdout contract and delegates to zen-ai-organizer-apple
// only if ZEN_USE_SLOW_LLM=1 or ZEN_USE_NL_EMBEDDING=1 is explicitly set.

use std::env;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

use zen_fast_engine::organizer::organize_json_str;

fn try_delegate_apple_binary(input: &[u8]) -> Option<Vec<u8>> {
    let exe = env::current_exe().ok()?;
    let apple_bin = exe.with_file_name("zen-ai-organizer-apple");
    if !apple_bin.exists() {
        return None;
    }
    let mut child = Command::new(apple_bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let output = child.wait_with_output().ok()?;
    if output.status.success() && !output.stdout.is_empty() {
        Some(output.stdout)
    } else {
        None
    }
}

fn main() {
    let mut input = Vec::with_capacity(4096);
    if io::stdin().read_to_end(&mut input).is_err() || input.is_empty() {
        let _ = io::stdout().write_all(b"[]\n");
        return;
    }

    let use_apple = env::var("ZEN_USE_SLOW_LLM").as_deref() == Ok("1")
        || env::var("ZEN_USE_NL_EMBEDDING").as_deref() == Ok("1");
    if use_apple {
        if let Some(delegated) = try_delegate_apple_binary(&input) {
            let mut stdout = io::stdout().lock();
            let _ = stdout.write_all(&delegated);
            return;
        }
    }

    let out = match std::str::from_utf8(&input) {
        Ok(text) => organize_json_str(text),
        Err(_) => "[]".to_owned(),
    };

    let mut stdout = io::stdout().lock();
    let _ = stdout.write_all(out.as_bytes());
    let _ = stdout.write_all(b"\n");
}
