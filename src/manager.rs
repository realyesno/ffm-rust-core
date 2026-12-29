use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Flag {
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}
fn yes() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub flags: Vec<Flag>,
    pub color: String,
    pub added_at: i64,
}
impl Preset {
    pub fn new(name: String, flags: Vec<Flag>) -> Self {
        Self { id: uuid::Uuid::new_v4().to_string(), name, flags, color: "#00d4aa".into(), added_at: chrono::Utc::now().timestamp() }
    }
}

pub struct Store { pub flags: Vec<Flag>, pub presets: Vec<Preset>, dir: PathBuf }
impl Store {
    pub fn load() -> Self {
        let dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".FFlagManager");
        let _ = fs::create_dir_all(&dir);
        let flags = read_json::<Vec<Flag>>(&dir.join("flags.json")).unwrap_or_default();
        let presets = read_json::<Vec<Preset>>(&dir.join("presets.json")).unwrap_or_default();
        Self { flags, presets, dir }
    }
    pub fn save_flags(&self) {
        let _ = atomic_json(&self.dir.join("flags.json"), &self.flags);
    }
    pub fn save_presets(&self) {
        let _ = atomic_json(&self.dir.join("presets.json"), &self.presets);
    }
}
fn read_json<T: for<'de> Deserialize<'de>>(p: &PathBuf) -> Option<T> {
    fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}
fn atomic_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}

pub fn infer_type(name: &str, value: &str) -> &'static str {
    for (prefix, kind) in [
        ("DFFlag","bool"),("SFFlag","bool"),("FFlag","bool"),("GFFlag","bool"),
        ("DFInt","int"),("SFInt","int"),("FInt","int"),("DFLog","int"),("FLog","int"),
        ("DFFloat","float"),("SFFloat","float"),("FFloat","float"),
        ("DFString","string"),("SFString","string"),("FString","string"),
    ] { if name.starts_with(prefix) { return kind; } }
    let v = value.trim().to_lowercase();
    if v == "true" || v == "false" || v == "yes" || v == "no" { "bool" }
    else if v.parse::<i64>().is_ok() { "int" }
    else if v.parse::<f64>().is_ok() { "float" }
    else { "string" }
}
fn clean_name(mut name: &str) -> &str {
    for p in ["DFString","SFString","DFFloat","SFFloat","DFInt","SFInt","DFFlag","SFFlag","DFLog","FString","FFloat","FInt","FFlag","FLog","GFFlag"] {
        if let Some(rest) = name.strip_prefix(p) { name = rest; break; }
    }
    name
}
fn normalize_name(name: &str) -> String {
    if name.starts_with("DFlag") && !["DFFlag","DFInt","DFString","DFFloat","DFLog"].iter().any(|p| name.starts_with(p)) {
        name[5..].to_string()
    } else { name.to_string() }
}
fn parse_value(v: &serde_json::Value) -> String {
    match v { serde_json::Value::String(s) => s.clone(), _ => v.to_string() }
}
pub fn parse_flags(raw: &str) -> Result<Vec<Flag>> {
    let text = raw.trim();
    if text.is_empty() { return Err(anyhow!("empty file")); }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text) {
        let mut out = Vec::new();
        let entries: Vec<(String,String,bool)> = if let Some(arr) = value.as_array() {
            arr.iter().filter_map(|v| {
                let n = v.get("name")?.as_str()?.to_string();
                let val = v.get("value").map(parse_value).unwrap_or_default();
                let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                Some((n,val,enabled))
            }).collect()
        } else if let Some(obj) = value.as_object() {
            if let Some(arr) = obj.get("flags").and_then(|v| v.as_array()) {
                arr.iter().filter_map(|v| {
                    let n = v.get("name")?.as_str()?.to_string();
                    let val = v.get("value").map(parse_value).unwrap_or_default();
                    let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                    Some((n,val,enabled))
                }).collect()
            } else {
                obj.iter().map(|(k,v)| (k.clone(),parse_value(v),true)).collect()
            }
        } else { Vec::new() };
        for (name,value,enabled) in entries {
            let name = normalize_name(&name);
            if name.is_empty() { continue; }
            out.push(Flag { name, value, enabled });
        }
        if out.is_empty() { return Err(anyhow!("JSON contained no usable flags (whole-preset bundles are not supported yet)")); }
        dedupe(&mut out);
        return Ok(out);
    }
    let mut out = Vec::new();
    for (idx,line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let (name,value) = line.split_once('=').ok_or_else(|| anyhow!("line {}: expected KEY=VALUE",idx+1))?;
        let name = normalize_name(name.trim());
        if name.is_empty() { return Err(anyhow!("line {}: empty key",idx+1)); }
        out.push(Flag { name, value: value.trim().into(), enabled: true });
    }
    if out.is_empty() { return Err(anyhow!("no flags found")); }
    dedupe(&mut out);
    Ok(out)
}
fn dedupe(flags: &mut Vec<Flag>) {
    let mut seen = std::collections::HashSet::new();
    flags.retain(|f| seen.insert(clean_name(&f.name).to_lowercase()));
}
pub fn export_flags(flags: &[Flag]) -> String {
    let map: BTreeMap<String,String> = flags.iter().filter(|f| f.enabled).map(|f| (f.name.clone(),f.value.clone())).collect();
    serde_json::to_string_pretty(&map).unwrap_or_else(|_| "{}".into())
}
