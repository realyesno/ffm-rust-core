const RAW_DB: &str = include_str!("fflags_db.txt");

pub const DB_VERSION: &str = "version-a6be0dc9d0dd480e";

pub struct FlagCatalog {
    entries: Vec<(&'static str, String)>,
}

impl FlagCatalog {
    pub fn load() -> Self {
        let entries = RAW_DB
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|name| (name, name.to_ascii_lowercase()))
            .collect();
        Self { entries }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn search(&self, query: &str, category: CatalogCategory, limit: usize) -> Vec<&'static str> {
        let tokens: Vec<String> = query
            .trim()
            .to_ascii_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let mut results = Vec::with_capacity(limit.min(self.entries.len()));
        for (name, lower) in &self.entries {
            if !category.matches(lower) {
                continue;
            }
            if !tokens.iter().all(|t| lower.contains(t.as_str())) {
                continue;
            }
            results.push(*name);
            if results.len() >= limit {
                break;
            }
        }
        results
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogCategory {
    All,
    Graphics,
    Physics,
    Network,
    Audio,
    Ui,
    Debug,
}

impl CatalogCategory {
    pub const ALL: &'static [CatalogCategory] = &[
        CatalogCategory::All,
        CatalogCategory::Graphics,
        CatalogCategory::Physics,
        CatalogCategory::Network,
        CatalogCategory::Audio,
        CatalogCategory::Ui,
        CatalogCategory::Debug,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CatalogCategory::All => "All",
            CatalogCategory::Graphics => "Graphics",
            CatalogCategory::Physics => "Physics",
            CatalogCategory::Network => "Network",
            CatalogCategory::Audio => "Audio",
            CatalogCategory::Ui => "UI",
            CatalogCategory::Debug => "Debug",
        }
    }

    pub fn matches(self, lower: &str) -> bool {
        match self {
            CatalogCategory::All => true,
            CatalogCategory::Graphics => {
                lower.contains("render")
                    || lower.contains("graphics")
                    || lower.contains("shadow")
                    || lower.contains("light")
                    || lower.contains("texture")
                    || lower.contains("shader")
                    || lower.contains("vulkan")
                    || lower.contains("d3d")
                    || lower.contains("dx")
                    || lower.contains("msaa")
                    || lower.contains("fps")
            }
            CatalogCategory::Physics => {
                lower.contains("physics")
                    || lower.contains("collision")
                    || lower.contains("sim")
                    || lower.contains("solver")
                    || lower.contains("step")
            }
            CatalogCategory::Network => {
                lower.contains("net")
                    || lower.contains("http")
                    || lower.contains("raknet")
                    || lower.contains("packet")
                    || lower.contains("bandwidth")
                    || lower.contains("ping")
                    || lower.contains("socket")
                    || lower.contains("replication")
            }
            CatalogCategory::Audio => {
                lower.contains("audio")
                    || lower.contains("sound")
                    || lower.contains("voice")
                    || lower.contains("mic")
                    || lower.contains("fmod")
            }
            CatalogCategory::Ui => {
                lower.contains("ui")
                    || lower.contains("gui")
                    || lower.contains("menu")
                    || lower.contains("chat")
                    || lower.contains("font")
                    || lower.contains("topbar")
                    || lower.contains("cursor")
            }
            CatalogCategory::Debug => {
                lower.contains("debug")
                    || lower.contains("telemetry")
                    || lower.contains("log")
                    || lower.contains("stats")
                    || lower.contains("profiler")
            }
        }
    }
}
