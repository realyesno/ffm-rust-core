use crate::model::{AppSettings, Flag, HistoryEntry, Preset};
use crate::parser;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Store {
    pub dir: PathBuf,
    pub flags: Vec<Flag>,
    pub presets: Vec<Preset>,
    pub history: Vec<HistoryEntry>,
    pub settings: AppSettings,
    pub logs: Vec<String>,
}

impl Store {
    pub fn load() -> Self {
        let dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".FFlagManager");
        let _ = fs::create_dir_all(&dir);

        let flags = read_flags(&dir.join("flags.json"));
        let presets = read_presets(&dir.join("presets.json"));
        let history = read_json::<Vec<HistoryEntry>>(&dir.join("history.json")).unwrap_or_default();
        let settings = read_json::<AppSettings>(&dir.join("settings.json")).unwrap_or_default();

        let mut store = Self {
            dir,
            flags,
            presets,
            history,
            settings,
            logs: Vec::new(),
        };
        let init_msg = format!(
            "Loaded {} flags, {} presets, {} history snapshots",
            store.flags.len(),
            store.presets.len(),
            store.history.len()
        );
        store.log(init_msg);
        store
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        let line = format!("[{ts}] {}", msg.into());
        self.logs.push(line);
        if self.logs.len() > 200 {
            let drop_n = self.logs.len() - 200;
            self.logs.drain(0..drop_n);
        }
    }

    pub fn save_flags(&mut self) {
        if let Err(e) = atomic_json(&self.dir.join("flags.json"), &self.flags) {
            self.log(format!("Failed to save flags.json: {e}"));
        }
    }

    pub fn save_presets(&mut self) {
        if let Err(e) = atomic_json(&self.dir.join("presets.json"), &self.presets) {
            self.log(format!("Failed to save presets.json: {e}"));
        }
    }

    pub fn save_history(&mut self) {
        if let Err(e) = atomic_json(&self.dir.join("history.json"), &self.history) {
            self.log(format!("Failed to save history.json: {e}"));
        }
    }

    pub fn save_settings(&mut self) {
        if let Err(e) = atomic_json(&self.dir.join("settings.json"), &self.settings) {
            self.log(format!("Failed to save settings.json: {e}"));
        }
    }

    pub fn push_history(&mut self, label: impl Into<String>) {
        let entry = HistoryEntry::new(label, self.flags.clone());
        self.history.insert(0, entry);
        let limit = self.settings.history_limit.clamp(5, 200);
        if self.history.len() > limit {
            self.history.truncate(limit);
        }
        self.save_history();
    }

    pub fn merge_flags(&mut self, incoming: Vec<Flag>, overwrite: bool) -> (usize, usize) {
        let mut added = 0;
        let mut updated = 0;
        for item in incoming {
            if let Some(existing) = self
                .flags
                .iter_mut()
                .find(|f| f.name.eq_ignore_ascii_case(&item.name))
            {
                if overwrite {
                    existing.name = item.name;
                    existing.value = item.value;
                    existing.enabled = item.enabled;
                    updated += 1;
                }
            } else {
                self.flags.push(item);
                added += 1;
            }
        }
        (added, updated)
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn read_flags(path: &Path) -> Vec<Flag> {
    if let Some(flags) = read_json::<Vec<Flag>>(path) {
        return flags;
    }
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(payload) = parser::parse_any(&raw, "Imported") {
            return payload.into_flags();
        }
    }
    Vec::new()
}

fn read_presets(path: &Path) -> Vec<Preset> {
    if let Some(presets) = read_json::<Vec<Preset>>(path) {
        return presets;
    }
    // Compatibility fallback for 4.3.3 presets where "flags" is a JSON object map
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let flags = item
            .get("flags")
            .and_then(|v| parser::parse_json_value(v, name).ok())
            .map(|p| p.into_flags())
            .unwrap_or_default();
        let mut p = Preset::new(name, flags);
        if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
            p.id = id.to_string();
        }
        if let Some(color) = item.get("color").and_then(|v| v.as_str()) {
            p.color = color.to_string();
        }
        if let Some(ts) = item.get("added_at").and_then(|v| v.as_i64()) {
            p.added_at = ts;
        }
        out.push(p);
    }
    out
}

fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(value)?;
    fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)?;
    Ok(())
}
