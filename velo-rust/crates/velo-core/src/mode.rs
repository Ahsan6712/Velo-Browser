// Unified Velo Mode Configuration (`velo_core::mode`)
// Stores the user's one-time setup choice across Velo Pro (Gecko),
// Velo Fast (Chromium), and Velo Light (WebKit) in a single app bundle.

use std::env;
use std::fs;
use std::path::PathBuf;

use crate::json::{parse_json, write_escaped_string};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VeloMode {
    Pro,
    Fast,
    Light,
}

impl VeloMode {
    pub fn as_str(self) -> &'static str {
        match self {
            VeloMode::Pro => "pro",
            VeloMode::Fast => "fast",
            VeloMode::Light => "light",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pro" | "gecko" => Some(VeloMode::Pro),
            "fast" | "chromium" => Some(VeloMode::Fast),
            "light" | "webkit" => Some(VeloMode::Light),
            _ => None,
        }
    }
}

pub fn mode_config_path() -> PathBuf {
    if let Ok(override_path) = env::var("VELO_MODE_CONFIG") {
        if !override_path.trim().is_empty() {
            return PathBuf::from(override_path);
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
    PathBuf::from(home).join("Library/Application Support/Velo/mode.json")
}

pub fn load_mode() -> Option<VeloMode> {
    let path = mode_config_path();
    let raw = fs::read_to_string(&path).ok()?;
    let val = parse_json(&raw).ok()?;
    let m = val.get("mode").and_then(|v| v.as_str())?;
    VeloMode::from_str_opt(m)
}

pub fn save_mode(mode: VeloMode) -> Result<(), String> {
    let path = mode_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut json = String::from("{\"mode\":");
    write_escaped_string(&mut json, mode.as_str());
    json.push_str(",\"version\":1}\n");
    fs::write(&path, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_config_roundtrip() {
        let tmp = std::env::temp_dir().join(format!(
            "velo_mode_test_{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        env::set_var("VELO_MODE_CONFIG", &tmp);
        assert_eq!(load_mode(), None);
        save_mode(VeloMode::Fast).unwrap();
        assert_eq!(load_mode(), Some(VeloMode::Fast));
        save_mode(VeloMode::Light).unwrap();
        assert_eq!(load_mode(), Some(VeloMode::Light));
        let _ = fs::remove_file(&tmp);
        env::remove_var("VELO_MODE_CONFIG");
    }
}
