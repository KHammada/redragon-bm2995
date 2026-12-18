//! Last values this app sent. The mouse cannot be read back, so this is what the UI shows at start.
use std::{collections::BTreeMap, fs, path::PathBuf};

fn path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.unwrap_or_default()
        .join("redragon-bm2995")
        .join("state")
}

fn load_from(p: &PathBuf) -> BTreeMap<String, String> {
    let text = fs::read_to_string(p).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn set_in(p: &PathBuf, key: &str, value: String) {
    let mut m = load_from(p);
    m.insert(key.to_string(), value);
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let body: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    let _ = fs::write(p, body);
}

pub fn get<T: std::str::FromStr>(key: &str) -> Option<T> {
    load_from(&path()).get(key)?.parse().ok()
}

pub fn set(key: &str, value: impl ToString) {
    set_in(&path(), key, value.to_string());
}

/// Forget everything: after a factory reset the mouse no longer holds these values.
pub fn clear() {
    let _ = fs::remove_file(path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip_and_overwrite() {
        let p = std::env::temp_dir()
            .join(format!("bm2995-state-{}", std::process::id()))
            .join("state");
        set_in(&p, "light.mode", "5".into());
        set_in(&p, "light.color", "ff0000".into());
        set_in(&p, "light.mode", "2".into());
        let m = load_from(&p);
        assert_eq!(m.get("light.mode").map(String::as_str), Some("2"));
        assert_eq!(m.get("light.color").map(String::as_str), Some("ff0000"));
        let _ = fs::remove_dir_all(p.parent().unwrap());
    }
}
