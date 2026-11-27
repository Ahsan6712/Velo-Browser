// Native Rust CRX2 / CRX3 Binary Package Parser & MV3-to-Gecko Manifest Adapter.
// Accelerates Velo's Chrome Extension Bridge (`CRX3 -> XPI`) with safe binary parsing
// and zero external dependencies.

use std::fmt::Write as _;

use crate::json::{parse_json, write_escaped_json_string, JsonValue};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrxHeaderInfo {
    pub format_version: u32,
    pub header_size: usize,
    pub zip_offset: usize,
    pub zip_size: usize,
}

/// Validates a `.crx` byte slice (`Cr24` magic) and locates the embedded ZIP archive in O(1).
pub fn parse_crx_header(bytes: &[u8]) -> Result<CrxHeaderInfo, &'static str> {
    if bytes.len() < 16 {
        return Err("buffer too short for CRX header");
    }
    if &bytes[0..4] != b"Cr24" {
        // Also accept raw `.zip` (`PK\x03\x04`) directly
        if &bytes[0..4] == b"PK\x03\x04" {
            return Ok(CrxHeaderInfo {
                format_version: 0,
                header_size: 0,
                zip_offset: 0,
                zip_size: bytes.len(),
            });
        }
        return Err("invalid CRX magic (expected Cr24)");
    }

    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    match version {
        3 => {
            let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let zip_offset = 12usize.checked_add(header_size).ok_or("CRX3 header overflow")?;
            if zip_offset + 4 > bytes.len() {
                return Err("CRX3 header exceeds buffer length");
            }
            if &bytes[zip_offset..zip_offset + 4] != b"PK\x03\x04" {
                return Err("CRX3 payload is not a valid ZIP archive");
            }
            Ok(CrxHeaderInfo {
                format_version: 3,
                header_size,
                zip_offset,
                zip_size: bytes.len() - zip_offset,
            })
        }
        2 => {
            let pubkey_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let sig_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            let header_size = pubkey_len
                .checked_add(sig_len)
                .ok_or("CRX2 header overflow")?;
            let zip_offset = 16usize.checked_add(header_size).ok_or("CRX2 offset overflow")?;
            if zip_offset + 4 > bytes.len() {
                return Err("CRX2 header exceeds buffer length");
            }
            if &bytes[zip_offset..zip_offset + 4] != b"PK\x03\x04" {
                return Err("CRX2 payload is not a valid ZIP archive");
            }
            Ok(CrxHeaderInfo {
                format_version: 2,
                header_size,
                zip_offset,
                zip_size: bytes.len() - zip_offset,
            })
        }
        _ => Err("unsupported CRX version"),
    }
}

/// Deterministic FNV-1a 128-bit fingerprint formatted as a valid Gecko add-on ID
/// (`<32-char-a-to-p>@velo-extension-bridge.local`) when no explicit `gecko.id` is present.
pub fn derive_gecko_extension_id(seed: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for &b in seed.as_bytes() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= (b.rotate_left(3)) as u64;
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    let mut raw = [0u8; 16];
    raw[..8].copy_from_slice(&h1.to_le_bytes());
    raw[8..].copy_from_slice(&h2.to_le_bytes());

    let mut id = String::with_capacity(64);
    for &byte in &raw {
        id.push((b'a' + (byte >> 4)) as char);
        id.push((b'a' + (byte & 0x0f)) as char);
    }
    id.push_str("@velo-bridge.addon");
    id
}

fn serialize_json_value(out: &mut String, val: &JsonValue) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => {
            if !n.is_finite() {
                out.push_str("null");
            } else if n.fract() == 0.0 && n.abs() < 1e15 {
                let _ = write!(out, "{}", *n as i64);
            } else {
                let _ = write!(out, "{}", n);
            }
        }
        JsonValue::String(s) => write_escaped_json_string(out, s),
        JsonValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                serialize_json_value(out, item);
            }
            out.push(']');
        }
        JsonValue::Object(entries) => {
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_escaped_json_string(out, k);
                out.push(':');
                serialize_json_value(out, v);
            }
            out.push('}');
        }
    }
}

const UNSUPPORTED_CHROME_ROOT_KEYS: &[&str] = &[
    "key",
    "update_url",
    "minimum_chrome_version",
    "differential_fingerprint",
    "oauth2",
    "platforms",
];

const UNSUPPORTED_CHROME_PERMISSIONS: &[&str] = &[
    "offscreen",
    "tabGroups",
    "sidePanel",
    "favicon",
    "system.display",
    "system.cpu",
    "system.memory",
    "background",
];

/// Adapts a Chrome Web Store `manifest.json` (MV2 or MV3) into a Gecko/Velo-installable manifest:
/// - Converts `background.service_worker` into `background.scripts` (`["velo_sw_shim.js"]` / worker path) while preserving `"type": "module"` if present.
/// - Strips Chrome-only root keys (`key`, `update_url`, `minimum_chrome_version`) and unsupported permissions that block XPI installation.
/// - Injects `browser_specific_settings.gecko.id` if missing so Gecko can sign/install the unpacked or packaged XPI cleanly.
pub fn adapt_chrome_manifest_to_gecko(manifest_json: &str, fallback_seed: &str) -> Result<String, &'static str> {
    let parsed = parse_json(manifest_json)?;
    let entries = match parsed {
        JsonValue::Object(e) => e,
        _ => return Err("manifest root must be a JSON object"),
    };

    let mut ext_name = String::from("velo-ext");
    let mut ext_version = String::from("1.0.0");
    let mut has_bss = false;
    let mut adapted: Vec<(String, JsonValue)> = Vec::with_capacity(entries.len() + 2);

    for (key, val) in entries {
        if UNSUPPORTED_CHROME_ROOT_KEYS.contains(&key.as_str()) {
            continue;
        }
        if key == "name" {
            if let Some(s) = val.as_str() {
                ext_name = s.to_owned();
            }
        } else if key == "version" {
            if let Some(s) = val.as_str() {
                ext_version = s.to_owned();
            }
        } else if key == "browser_specific_settings" || key == "applications" {
            has_bss = true;
        }

        if key == "background" {
            if let JsonValue::Object(bg_entries) = val {
                let mut sw_script: Option<String> = None;
                let mut has_scripts = false;
                let mut next_bg: Vec<(String, JsonValue)> = Vec::with_capacity(bg_entries.len() + 1);

                for (bk, bv) in bg_entries {
                    if bk == "service_worker" {
                        sw_script = bv.as_str().map(|s| s.to_owned());
                    } else {
                        if bk == "scripts" {
                            has_scripts = true;
                        }
                        next_bg.push((bk, bv));
                    }
                }
                if !has_scripts {
                    if let Some(sw) = sw_script {
                        next_bg.push((
                            "scripts".to_owned(),
                            JsonValue::Array(vec![JsonValue::String(sw)]),
                        ));
                    }
                }
                adapted.push((key, JsonValue::Object(next_bg)));
                continue;
            }
        }

        if key == "permissions" || key == "optional_permissions" {
            if let JsonValue::Array(perms) = val {
                let filtered: Vec<JsonValue> = perms
                    .into_iter()
                    .filter(|p| match p.as_str() {
                        Some(s) => !UNSUPPORTED_CHROME_PERMISSIONS.contains(&s),
                        None => true,
                    })
                    .collect();
                adapted.push((key, JsonValue::Array(filtered)));
                continue;
            }
        }

        adapted.push((key, val));
    }

    if !has_bss {
        let seed = if fallback_seed.trim().is_empty() {
            format!("{}:{}", ext_name, ext_version)
        } else {
            fallback_seed.to_owned()
        };
        let addon_id = derive_gecko_extension_id(&seed);
        let gecko_obj = JsonValue::Object(vec![
            ("id".to_owned(), JsonValue::String(addon_id)),
            ("strict_min_version".to_owned(), JsonValue::String("128.0".to_owned())),
        ]);
        let bss_obj = JsonValue::Object(vec![("gecko".to_owned(), gecko_obj)]);
        adapted.push(("browser_specific_settings".to_owned(), bss_obj));
    }

    let mut out = String::with_capacity(manifest_json.len() + 160);
    serialize_json_value(&mut out, &JsonValue::Object(adapted));
    Ok(out)
}
