use serde::{Deserialize, Serialize};

pub fn default_true() -> bool {
    true
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn default_color() -> String {
    "#00d4aa".to_string()
}

pub fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

pub const KNOWN_PREFIXES: &[&str] = &[
    "DFString", "SFString", "DFFloat", "SFFloat", "DFInt", "SFInt", "DFFlag", "SFFlag", "DFLog",
    "FString", "FFloat", "FInt", "FFlag", "FLog", "GFFlag",
];

pub const ADD_PREFIX_OPTIONS: &[&str] = &[
    "FFlag", "DFFlag", "FInt", "DFInt", "FFloat", "DFFloat", "FString", "DFString", "DFLog",
    "SFFlag", "None",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Flag {
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Flag {
    pub fn new(name: impl Into<String>, value: impl Into<String>, enabled: bool) -> Self {
        Self {
            name: normalize_name(name.into().trim()),
            value: value.into().trim().to_string(),
            enabled,
        }
    }

    pub fn kind(&self) -> FlagKind {
        infer_kind(&self.name, &self.value)
    }

    pub fn bare_name(&self) -> &str {
        clean_name(&self.name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagKind {
    Bool,
    Int,
    Float,
    String,
}

impl FlagKind {
    pub fn label(self) -> &'static str {
        match self {
            FlagKind::Bool => "BOOL",
            FlagKind::Int => "INT",
            FlagKind::Float => "FLOAT",
            FlagKind::String => "STR",
        }
    }

    pub fn filter_label(self) -> &'static str {
        match self {
            FlagKind::Bool => "Bool",
            FlagKind::Int => "Int",
            FlagKind::Float => "Float",
            FlagKind::String => "String",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    #[serde(default = "new_id")]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub flags: Vec<Flag>,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "now_ts")]
    pub added_at: i64,
}

impl Preset {
    pub fn new(name: impl Into<String>, flags: Vec<Flag>) -> Self {
        Self {
            id: new_id(),
            name: name.into(),
            flags,
            color: default_color(),
            added_at: now_ts(),
        }
    }

    pub fn enabled_count(&self) -> usize {
        self.flags.iter().filter(|f| f.enabled).count()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    #[serde(default = "new_id")]
    pub id: String,
    pub label: String,
    #[serde(default = "now_ts")]
    pub timestamp: i64,
    #[serde(default)]
    pub flags: Vec<Flag>,
}

impl HistoryEntry {
    pub fn new(label: impl Into<String>, flags: Vec<Flag>) -> Self {
        Self {
            id: new_id(),
            label: label.into(),
            timestamp: now_ts(),
            flags,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeId {
    Emerald,
    Midnight,
    Obsidian,
    WhiteMatrix,
    RosePine,
}

impl Default for ThemeId {
    fn default() -> Self {
        ThemeId::Emerald
    }
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::Emerald,
        ThemeId::Midnight,
        ThemeId::Obsidian,
        ThemeId::WhiteMatrix,
        ThemeId::RosePine,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::Emerald => "Emerald Dark",
            ThemeId::Midnight => "Midnight Blue",
            ThemeId::Obsidian => "Obsidian Mono",
            ThemeId::WhiteMatrix => "White Matrix",
            ThemeId::RosePine => "Rose Pine",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum LauncherKind {
    Auto,
    Roblox,
    Bloxstrap,
    Fishstrap,
    Voidstrap,
    Custom,
}

impl Default for LauncherKind {
    fn default() -> Self {
        LauncherKind::Auto
    }
}

impl LauncherKind {
    pub const ALL: &'static [LauncherKind] = &[
        LauncherKind::Auto,
        LauncherKind::Roblox,
        LauncherKind::Bloxstrap,
        LauncherKind::Fishstrap,
        LauncherKind::Voidstrap,
        LauncherKind::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LauncherKind::Auto => "Auto Detect",
            LauncherKind::Roblox => "Roblox",
            LauncherKind::Bloxstrap => "Bloxstrap",
            LauncherKind::Fishstrap => "Fishstrap",
            LauncherKind::Voidstrap => "Voidstrap",
            LauncherKind::Custom => "Custom",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub theme: ThemeId,
    #[serde(default)]
    pub launcher: LauncherKind,
    #[serde(default)]
    pub custom_exe_path: String,
    #[serde(default)]
    pub custom_settings_dir: String,
    #[serde(default)]
    pub merge_on_apply: bool,
    #[serde(default = "default_true")]
    pub auto_save: bool,
    #[serde(default = "default_history_limit")]
    pub history_limit: usize,
    #[serde(default = "default_prefix")]
    pub default_prefix: String,
    #[serde(default)]
    pub overwrite_on_merge: bool,
}

fn default_history_limit() -> usize {
    40
}

fn default_prefix() -> String {
    "FFlag".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeId::default(),
            launcher: LauncherKind::default(),
            custom_exe_path: String::new(),
            custom_settings_dir: String::new(),
            merge_on_apply: false,
            auto_save: true,
            history_limit: default_history_limit(),
            default_prefix: default_prefix(),
            overwrite_on_merge: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMode {
    Manual,
    NameAsc,
    NameDesc,
    EnabledFirst,
    Kind,
}

impl SortMode {
    pub const ALL: &'static [SortMode] = &[
        SortMode::Manual,
        SortMode::NameAsc,
        SortMode::NameDesc,
        SortMode::EnabledFirst,
        SortMode::Kind,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::Manual => "Order",
            SortMode::NameAsc => "Name A-Z",
            SortMode::NameDesc => "Name Z-A",
            SortMode::EnabledFirst => "Enabled First",
            SortMode::Kind => "Type",
        }
    }
}

pub fn infer_kind(name: &str, value: &str) -> FlagKind {
    for prefix in KNOWN_PREFIXES {
        if name.starts_with(prefix) {
            if prefix.ends_with("Flag") {
                return FlagKind::Bool;
            }
            if prefix.ends_with("Int") || prefix.ends_with("Log") {
                return FlagKind::Int;
            }
            if prefix.ends_with("Float") {
                return FlagKind::Float;
            }
            if prefix.ends_with("String") {
                return FlagKind::String;
            }
        }
    }
    let v = value.trim().to_ascii_lowercase();
    if v == "true" || v == "false" || v == "yes" || v == "no" {
        FlagKind::Bool
    } else if v.parse::<i64>().is_ok() {
        FlagKind::Int
    } else if v.parse::<f64>().is_ok() {
        FlagKind::Float
    } else {
        FlagKind::String
    }
}

pub fn clean_name(name: &str) -> &str {
    for prefix in KNOWN_PREFIXES {
        if let Some(rest) = name.strip_prefix(prefix) {
            return rest;
        }
    }
    name
}

pub fn normalize_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.starts_with("DFlag")
        && !["DFFlag", "DFInt", "DFString", "DFFloat", "DFLog"]
            .iter()
            .any(|p| trimmed.starts_with(p))
    {
        trimmed[5..].to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn validate_flag_value(kind: FlagKind, value: &str) -> Result<(), &'static str> {
    let v = value.trim();
    match kind {
        FlagKind::Bool => {
            let l = v.to_ascii_lowercase();
            if matches!(l.as_str(), "true" | "false" | "1" | "0" | "yes" | "no") {
                Ok(())
            } else {
                Err("Expected True / False")
            }
        }
        FlagKind::Int => {
            if v.parse::<i64>().is_ok() {
                Ok(())
            } else {
                Err("Expected integer")
            }
        }
        FlagKind::Float => {
            if v.parse::<f64>().is_ok() {
                Ok(())
            } else {
                Err("Expected number")
            }
        }
        FlagKind::String => Ok(()),
    }
}

pub fn is_valid_flag_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn format_timestamp(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| ts.to_string())
}

pub fn suggest_prefix_and_value(bare_name: &str) -> (&'static str, &'static str) {
    let lower = bare_name.to_ascii_lowercase();
    if lower.contains("ms")
        || lower.contains("size")
        || lower.contains("count")
        || lower.contains("limit")
        || lower.contains("max")
        || lower.contains("min")
        || lower.contains("fps")
        || lower.contains("timeout")
        || lower.contains("threshold")
        || lower.contains("port")
        || lower.contains("rate")
        || lower.contains("percent")
    {
        ("FInt", "1")
    } else if lower.contains("scale")
        || lower.contains("ratio")
        || lower.contains("factor")
        || lower.contains("multiplier")
    {
        ("FFloat", "1.0")
    } else if lower.contains("url")
        || lower.contains("host")
        || lower.contains("path")
        || lower.contains("token")
        || lower.contains("string")
        || lower.contains("text")
    {
        ("FString", "")
    } else {
        ("FFlag", "True")
    }
}
