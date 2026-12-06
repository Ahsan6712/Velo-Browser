// Offline-capable Self-Patching Update Engine (`velo_core::patch_updater`)
// Shared by Velo Pro (Gecko), Velo Fast (Chromium), Velo Light (WebKit), and Velo Updater.
// Supports self-contained `.zip` patches containing:
//   - `patch.json`      (schemaVersion=1, patchId, version, operations + sha256)
//   - `instructions.md` (human-readable instructions)
//   - `changelog.md`    (summary of what changed and where)
//   - `code/`           (replacement/new files)

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::json::{parse_json, write_escaped_string};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchAction {
    Replace,
    Add,
    PatchText,
    Delete,
}

#[derive(Debug, Clone)]
pub struct PatchOp {
    pub action: PatchAction,
    pub target: String,
    pub source: String,
    pub sha256: String,
    pub find: String,
    pub replace: String,
}

#[derive(Debug, Clone)]
pub struct PatchPreview {
    pub patch_id: String,
    pub version: String,
    pub engine: String,
    pub instructions_md: String,
    pub changelog_md: String,
    pub operations: Vec<PatchOp>,
    pub extract_dir: PathBuf,
}

/// Pure-Rust SHA-256 (FIPS 180-4) with zero external crate dependencies.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, val) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(val);
        }
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{:08x}", word));
    }
    out
}

pub fn sanitize_rel_path(rel: &str) -> Option<String> {
    let norm = rel.replace('\\', "/");
    let trimmed = norm.trim_start_matches('/');
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    let mut parts = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
        parts.push(seg);
    }
    Some(parts.join("/"))
}

pub fn inspect_and_verify_patch_zip(zip_path: &Path) -> Result<PatchPreview, String> {
    if !zip_path.exists() {
        return Err(format!("Patch archive not found: {}", zip_path.display()));
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let extract_dir = std::env::temp_dir().join(format!("velo_patch_extract_{}", nanos));
    fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;

    let status = Command::new("/usr/bin/unzip")
        .args(["-oq"])
        .arg(zip_path)
        .arg("-d")
        .arg(&extract_dir)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        let _ = fs::remove_dir_all(&extract_dir);
        return Err("Failed to unzip patch archive".to_owned());
    }

    match inspect_extracted_dir(&extract_dir) {
        Ok(preview) => Ok(preview),
        Err(e) => {
            let _ = fs::remove_dir_all(&extract_dir);
            Err(e)
        }
    }
}

fn inspect_extracted_dir(extract_dir: &Path) -> Result<PatchPreview, String> {

    let manifest_raw = fs::read_to_string(extract_dir.join("patch.json"))
        .map_err(|_| "Invalid patch .zip: missing patch.json".to_owned())?;
    let manifest = parse_json(&manifest_raw).map_err(|_| "Malformed patch.json".to_owned())?;

    if manifest.get("schemaVersion").and_then(|v| v.as_f64()) != Some(1.0) {
        return Err("Unsupported patch.json schemaVersion (expected 1)".to_owned());
    }

    let patch_id = manifest
        .get("patchId")
        .and_then(|v| v.as_str())
        .unwrap_or("velo-patch")
        .to_owned();
    let version = manifest
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_owned();
    let engine = manifest
        .get("engine")
        .and_then(|v| v.as_str())
        .unwrap_or("all")
        .to_owned();

    let ops_arr = manifest
        .get("operations")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "patch.json missing operations array".to_owned())?;
    if ops_arr.is_empty() {
        return Err("patch.json contains 0 operations".to_owned());
    }

    let mut operations = Vec::with_capacity(ops_arr.len());
    for item in ops_arr {
        let act_str = item
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Operation missing action".to_owned())?;
        let action = match act_str {
            "replace" => PatchAction::Replace,
            "add" => PatchAction::Add,
            "patch" => PatchAction::PatchText,
            "delete" => PatchAction::Delete,
            other => return Err(format!("Unsupported patch action: {}", other)),
        };
        let target = item
            .get("target")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Operation missing target".to_owned())?
            .to_owned();
        validate_target_uri(&target)?;

        let source = item
            .get("source")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let sha256 = item
            .get("sha256")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let find = item
            .get("find")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let replace = item
            .get("replace")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();

        if matches!(action, PatchAction::Replace | PatchAction::Add) {
            let clean_src = sanitize_rel_path(&source)
                .ok_or_else(|| format!("Unsafe source path: {}", source))?;
            let src_file = extract_dir.join(&clean_src);
            let bytes = fs::read(&src_file)
                .map_err(|_| format!("Missing payload file in archive: {}", clean_src))?;
            if !sha256.is_empty() {
                let actual = sha256_hex(&bytes);
                if actual.to_ascii_lowercase() != sha256.to_ascii_lowercase() {
                    return Err(format!("Offline SHA-256 mismatch on {}", clean_src));
                }
            }
        }

        operations.push(PatchOp {
            action,
            target,
            source,
            sha256,
            find,
            replace,
        });
    }

    let instructions_md = fs::read_to_string(extract_dir.join("instructions.md"))
        .unwrap_or_else(|_| "No instructions.md provided.".to_owned());
    let changelog_md = fs::read_to_string(extract_dir.join("changelog.md"))
        .unwrap_or_else(|_| "No changelog.md provided.".to_owned());

    Ok(PatchPreview {
        patch_id,
        version,
        engine,
        instructions_md,
        changelog_md,
        operations,
        extract_dir: extract_dir.to_path_buf(),
    })
}

fn validate_target_uri(target: &str) -> Result<(&'static str, String), String> {
    for scheme in ["omni://", "app://", "profile://"] {
        if let Some(rest) = target.strip_prefix(scheme) {
            let rel = sanitize_rel_path(rest)
                .ok_or_else(|| format!("Unsafe target path rejected: {}", target))?;
            return Ok((scheme, rel));
        }
    }
    Err(format!("Unsupported target scheme in {}", target))
}

pub fn apply_previewed_patch(
    preview: &PatchPreview,
    app_bundle: &Path,
    profile_dir: &Path,
    backup_root: &Path,
) -> Result<(), String> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let safe_id: String = preview
        .patch_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let backup_dir = backup_root.join(format!("{}_{}", ts, safe_id));
    fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;

    let needs_omni = preview
        .operations
        .iter()
        .any(|op| op.target.starts_with("omni://"));
    let omni_ja_path = app_bundle.join("Contents/Resources/browser/omni.ja");
    let omni_stage = preview.extract_dir.join("__omni_stage");

    let mut backed_up_app_files: Vec<(String, PathBuf)> = Vec::new();

    if needs_omni {
        if !omni_ja_path.exists() {
            return Err(format!("omni.ja not found at {}", omni_ja_path.display()));
        }
        fs::copy(&omni_ja_path, backup_dir.join("omni.ja")).map_err(|e| e.to_string())?;
        fs::create_dir_all(&omni_stage).map_err(|e| e.to_string())?;
        let _ = Command::new("/usr/bin/unzip")
            .args(["-oq"])
            .arg(&omni_ja_path)
            .arg("-d")
            .arg(&omni_stage)
            .status();
    }

    for op in &preview.operations {
        let (scheme, rel) = validate_target_uri(&op.target)?;
        let abs_target = match scheme {
            "omni://" => omni_stage.join(&rel),
            "app://" => app_bundle.join(&rel),
            "profile://" => profile_dir.join(&rel),
            _ => unreachable!(),
        };

        if scheme == "app://" && abs_target.exists() {
            let bk_file = backup_dir.join("app_files").join(&rel);
            if let Some(p) = bk_file.parent() {
                let _ = fs::create_dir_all(p);
            }
            if fs::copy(&abs_target, &bk_file).is_ok() {
                backed_up_app_files.push((rel.clone(), bk_file));
            }
        }

        match op.action {
            PatchAction::Replace | PatchAction::Add => {
                let src_rel = sanitize_rel_path(&op.source).ok_or("Unsafe source path")?;
                let src_abs = preview.extract_dir.join(src_rel);
                if let Some(p) = abs_target.parent() {
                    fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                fs::copy(&src_abs, &abs_target).map_err(|e| e.to_string())?;
            }
            PatchAction::PatchText => {
                let existing = fs::read_to_string(&abs_target).map_err(|e| e.to_string())?;
                if !existing.contains(&op.find) {
                    return Err(format!("Target snippet not found in {}", op.target));
                }
                fs::write(&abs_target, existing.replacen(&op.find, &op.replace, 1))
                    .map_err(|e| e.to_string())?;
            }
            PatchAction::Delete => {
                let _ = fs::remove_file(&abs_target);
            }
        }
    }

    // Write backup metadata for 1-click rollback
    let mut meta = String::from("{\"appFiles\":[");
    for (i, (rel, _)) in backed_up_app_files.iter().enumerate() {
        if i > 0 {
            meta.push(',');
        }
        write_escaped_string(&mut meta, rel);
    }
    meta.push_str("],\"hasOmni\":");
    meta.push_str(if needs_omni { "true" } else { "false" });
    meta.push('}');
    let _ = fs::write(backup_dir.join("backup_meta.json"), meta);

    if needs_omni {
        let new_omni = preview.extract_dir.join("omni.ja.new");
        let zip_st = Command::new("/usr/bin/zip")
            .args(["-qr0X"])
            .arg(&new_omni)
            .arg(".")
            .current_dir(&omni_stage)
            .status()
            .map_err(|e| e.to_string())?;
        if !zip_st.success() {
            return Err("Failed to repack omni.ja".to_owned());
        }
        fs::copy(&new_omni, &omni_ja_path).map_err(|e| e.to_string())?;
    }

    resign_macos_app(app_bundle)?;
    let _ = fs::remove_dir_all(&preview.extract_dir);
    Ok(())
}

pub fn rollback_latest_backup(app_bundle: &Path, backup_root: &Path) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(backup_root)
        .map_err(|_| "No patch backups directory found".to_owned())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    let latest = entries
        .pop()
        .ok_or_else(|| "No patch backups available to restore".to_owned())?;

    let backup_omni = latest.join("omni.ja");
    if backup_omni.exists() {
        let omni_ja_path = app_bundle.join("Contents/Resources/browser/omni.ja");
        fs::copy(&backup_omni, &omni_ja_path).map_err(|e| e.to_string())?;
    }
    let app_files_bk = latest.join("app_files");
    if app_files_bk.exists() {
        restore_dir_recursive(&app_files_bk, app_bundle)?;
    }
    resign_macos_app(app_bundle)
}

fn restore_dir_recursive(src_root: &Path, dst_root: &Path) -> Result<(), String> {
    for entry in fs::read_dir(src_root).map_err(|e| e.to_string())?.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let dst = dst_root.join(name);
        if p.is_dir() {
            fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
            restore_dir_recursive(&p, &dst)?;
        } else {
            fs::copy(&p, &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn resign_macos_app(app_bundle: &Path) -> Result<(), String> {
    let _ = Command::new("xattr").arg("-cr").arg(app_bundle).status();
    let status = Command::new("codesign")
        .args(["--force", "--deep", "--sign", "-"])
        .arg(app_bundle)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("codesign failed on {}", app_bundle.display()));
    }
    // Clear Zen startupCache (both Profiles/*/startupCache and */startupCache) + stale Mozilla updates cache
    if let Ok(home) = std::env::var("HOME") {
        let zen_cache = PathBuf::from(&home).join("Library/Caches/zen");
        for root in [zen_cache.join("Profiles"), zen_cache] {
            if let Ok(rd) = fs::read_dir(&root) {
                for ent in rd.flatten() {
                    let sc = ent.path().join("startupCache");
                    if sc.exists() {
                        let _ = fs::remove_dir_all(sc);
                    }
                }
            }
        }
        let moz_updates = PathBuf::from(&home).join("Library/Caches/Mozilla/updates/Applications/Velo");
        if moz_updates.exists() {
            let _ = fs::remove_dir_all(moz_updates);
        }
    }
    Ok(())
}

pub fn spawn_app_restart(app_bundle: &Path, process_name: Option<&str>) {
    let quoted_app = format!("'{}'", app_bundle.to_string_lossy().replace('\'', "'\\''"));
    let kill_part = if let Some(proc) = process_name {
        format!(
            "pkill -x '{}' >/dev/null 2>&1 || true; sleep 0.6; ",
            proc.replace('\'', "")
        )
    } else {
        "sleep 0.4; ".to_owned()
    };
    let cmd = format!("{}open -n {}", kill_part, quoted_app);
    let _ = Command::new("/bin/sh").args(["-c", &cmd]).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn test_sanitize_blocks_traversal() {
        assert!(sanitize_rel_path("../../etc/passwd").is_none());
        assert!(sanitize_rel_path("Contents/../MacOS/bin").is_none());
        assert_eq!(
            sanitize_rel_path("Contents/Resources/test.txt").as_deref(),
            Some("Contents/Resources/test.txt")
        );
    }
}
