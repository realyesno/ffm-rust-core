use crate::model::{clean_name, normalize_name, Flag, Preset};
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug)]
pub enum ParsedPayload {
    Flags(Vec<Flag>),
    Presets(Vec<(String, Vec<Flag>)>),
}

impl ParsedPayload {
    pub fn total_flags(&self) -> usize {
        match self {
            ParsedPayload::Flags(f) => f.len(),
            ParsedPayload::Presets(ps) => ps.iter().map(|(_, f)| f.len()).sum(),
        }
    }

    pub fn summary(&self) -> String {
        match self {
            ParsedPayload::Flags(f) => format!("{} flag(s)", f.len()),
            ParsedPayload::Presets(ps) => {
                if ps.len() == 1 {
                    format!("1 preset '{}' ({} flags)", ps[0].0, ps[0].1.len())
                } else {
                    format!("{} presets ({} flags total)", ps.len(), self.total_flags())
                }
            }
        }
    }

    pub fn into_flags(self) -> Vec<Flag> {
        match self {
            ParsedPayload::Flags(f) => f,
            ParsedPayload::Presets(ps) => {
                let mut merged = Vec::new();
                for (_, flags) in ps {
                    merged.extend(flags);
                }
                dedupe_flags(&mut merged);
                merged
            }
        }
    }
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        _ => v.to_string(),
    }
}

fn extract_flags_from_value(val: &Value) -> Vec<Flag> {
    let mut out = Vec::new();
    match val {
        Value::Array(arr) => {
            for item in arr {
                if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                    let norm = normalize_name(name);
                    if norm.is_empty() {
                        continue;
                    }
                    let val_str = item
                        .get("value")
                        .map(value_to_string)
                        .unwrap_or_default();
                    let enabled = item
                        .get("enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    out.push(Flag {
                        name: norm,
                        value: val_str,
                        enabled,
                    });
                }
            }
        }
        Value::Object(obj) => {
            for (k, v) in obj {
                let norm = normalize_name(k);
                if norm.is_empty() {
                    continue;
                }
                out.push(Flag {
                    name: norm,
                    value: value_to_string(v),
                    enabled: true,
                });
            }
        }
        _ => {}
    }
    dedupe_flags(&mut out);
    out
}

pub fn parse_json_value(value: &Value, default_name: &str) -> Result<ParsedPayload> {
    if let Some(arr) = value.as_array() {
        // Check if array is a preset bundle
        let is_preset_bundle = !arr.is_empty()
            && arr
                .iter()
                .all(|item| item.is_object() && item.get("flags").is_some());
        if is_preset_bundle {
            let mut presets = Vec::new();
            for (idx, item) in arr.iter().enumerate() {
                let name = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| format!("{} {}", default_name, idx + 1));
                if let Some(flags_val) = item.get("flags") {
                    let flags = extract_flags_from_value(flags_val);
                    if !flags.is_empty() {
                        presets.push((name, flags));
                    }
                }
            }
            if presets.is_empty() {
                return Err(anyhow!("Preset bundle contained no valid flags"));
            }
            return Ok(ParsedPayload::Presets(presets));
        }

        let flags = extract_flags_from_value(value);
        if flags.is_empty() {
            return Err(anyhow!("JSON array contained no usable flags"));
        }
        return Ok(ParsedPayload::Flags(flags));
    }

    if let Some(obj) = value.as_object() {
        // Single preset object with "flags" field
        if let Some(flags_val) = obj.get("flags") {
            if flags_val.is_object() || flags_val.is_array() {
                let flags = extract_flags_from_value(flags_val);
                if flags.is_empty() {
                    return Err(anyhow!("Preset JSON contained no usable flags"));
                }
                let name = obj
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| default_name.to_string());
                return Ok(ParsedPayload::Presets(vec![(name, flags)]));
            }
        }

        // Plain ClientAppSettings.json map
        let flags = extract_flags_from_value(value);
        if flags.is_empty() {
            return Err(anyhow!("JSON object contained no usable flags"));
        }
        return Ok(ParsedPayload::Flags(flags));
    }

    Err(anyhow!("Unsupported JSON structure"))
}

pub fn parse_any(raw: &str, default_name: &str) -> Result<ParsedPayload> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(anyhow!("Input is empty"));
    }

    // 1. Direct JSON
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        return parse_json_value(&value, default_name);
    }

    // 2. Relaxed JSON (strip trailing commas before } or ])
    let cleaned = strip_trailing_commas(text);
    if cleaned != text {
        if let Ok(value) = serde_json::from_str::<Value>(&cleaned) {
            return parse_json_value(&value, default_name);
        }
    }

    // 3. Base64-encoded JSON / preset payload
    if looks_like_base64(text) {
        if let Ok(bytes) = base64_decode(text) {
            if let Ok(decoded) = String::from_utf8(bytes) {
                let dec_trim = decoded.trim();
                if let Ok(value) = serde_json::from_str::<Value>(dec_trim) {
                    return parse_json_value(&value, default_name);
                }
            }
        }
    }

    // 4. KEY=VALUE TXT
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| anyhow!("Line {}: expected valid JSON, Base64, or KEY=VALUE", idx + 1))?;
        let name = normalize_name(k);
        if name.is_empty() {
            return Err(anyhow!("Line {}: empty flag name", idx + 1));
        }
        out.push(Flag {
            name,
            value: v.trim().to_string(),
            enabled: true,
        });
    }
    if out.is_empty() {
        return Err(anyhow!("No flags found"));
    }
    dedupe_flags(&mut out);
    Ok(ParsedPayload::Flags(out))
}

fn strip_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut in_str = false;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn dedupe_flags(flags: &mut Vec<Flag>) -> usize {
    let before = flags.len();
    let mut seen = HashSet::new();
    let mut kept = Vec::with_capacity(flags.len());
    for flag in flags.drain(..).rev() {
        let key = clean_name(&flag.name).to_ascii_lowercase();
        if seen.insert(key) {
            kept.push(flag);
        }
    }
    kept.reverse();
    *flags = kept;
    before.saturating_sub(flags.len())
}

pub fn export_roblox_json(flags: &[Flag]) -> String {
    let map: BTreeMap<String, String> = flags
        .iter()
        .filter(|f| f.enabled && !f.name.trim().is_empty())
        .map(|f| (f.name.trim().to_string(), f.value.trim().to_string()))
        .collect();
    serde_json::to_string_pretty(&map).unwrap_or_else(|_| "{}".to_string())
}

pub fn export_roblox_map(flags: &[Flag]) -> BTreeMap<String, String> {
    flags
        .iter()
        .filter(|f| f.enabled && !f.name.trim().is_empty())
        .map(|f| (f.name.trim().to_string(), f.value.trim().to_string()))
        .collect()
}

pub fn export_preset_json(preset: &Preset) -> String {
    let map = export_roblox_map(&preset.flags);
    let obj = serde_json::json!({
        "name": preset.name,
        "flags": map,
    });
    serde_json::to_string_pretty(&obj).unwrap_or_else(|_| "{}".to_string())
}

pub fn export_preset_base64(preset: &Preset) -> String {
    let json = export_preset_json(preset);
    base64_encode(json.as_bytes())
}

fn looks_like_base64(text: &str) -> bool {
    let stripped: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    stripped.len() >= 12
        && stripped
            .trim_end_matches('=')
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '-' || c == '_')
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>> {
    let mut vals = Vec::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => return Err(anyhow!("Invalid base64 character")),
        };
        vals.push(v as u32);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 {
            return Err(anyhow!("Truncated base64 input"));
        }
        let triple = (chunk[0] << 18)
            | (chunk[1] << 12)
            | (chunk.get(2).copied().unwrap_or(0) << 6)
            | chunk.get(3).copied().unwrap_or(0);
        out.push(((triple >> 16) & 0xFF) as u8);
        if chunk.len() > 2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if chunk.len() > 3 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}
