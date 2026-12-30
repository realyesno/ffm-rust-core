use crate::catalog::{CatalogCategory, FlagCatalog, DB_VERSION};
use crate::launcher::{self, DetectedInstall};
use crate::model::{
    format_timestamp, is_valid_flag_name, normalize_name, suggest_prefix_and_value,
    validate_flag_value, Flag, FlagKind, LauncherKind, Preset, SortMode, ThemeId,
    ADD_PREFIX_OPTIONS,
};
use crate::parser::{self, ParsedPayload};
use crate::storage::Store;
use crate::theme::{self, NavIcon, Palette};
use eframe::egui::{self, Margin, RichText, Rounding, Stroke, Vec2};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Flags,
    Catalog,
    Presets,
    Paste,
    History,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Normal,
    Ok,
    Warn,
    Err,
}

enum PresetAction {
    Load(usize),
    Merge(usize),
    CopyJson(usize),
    CopyBase64(usize),
    ExportFile(usize),
    StartRename(usize),
    ConfirmRename(usize, String),
    CancelRename,
    Duplicate(usize),
    Delete(usize),
}

enum HistoryAction {
    Restore(usize),
    SaveAsPreset(usize),
    Delete(usize),
}

const SAMPLE_JSON: &str = r#"{
  "FFlagDebugGraphicsDisableDirect3D11": "False",
  "DFIntTaskSchedulerTargetFps": "144",
  "FIntRenderShadowIntensity": "0"
}"#;

pub struct FfmApp {
    store: Store,
    catalog: FlagCatalog,
    installs: Vec<DetectedInstall>,
    page: Page,
    applied_theme: Option<ThemeId>,
    status: String,
    status_kind: StatusKind,

    // FastFlags page
    search: String,
    kind_filter: Option<FlagKind>,
    only_enabled: bool,
    sort_mode: SortMode,
    new_name: String,
    new_value: String,
    selected: HashSet<String>,

    // Browse DB page
    catalog_query: String,
    catalog_category: CatalogCategory,
    catalog_prefix: String,
    catalog_custom_value: String,
    catalog_results: Vec<&'static str>,
    catalog_dirty: bool,

    // Presets page
    preset_name_input: String,
    preset_search: String,
    renaming_preset: Option<(usize, String)>,

    // Paste / Import page
    paste_text: String,
    paste_preset_name: String,
    paste_overwrite: bool,
    paste_preview: Option<Result<ParsedPayload, String>>,
    paste_preview_dirty: bool,
}

impl FfmApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let store = Store::load();
        let catalog = FlagCatalog::load();
        let installs = launcher::detect_all();
        let theme_id = store.settings.theme;
        let palette = Palette::for_theme(theme_id);
        theme::apply_style(&cc.egui_ctx, palette);

        let overwrite = store.settings.overwrite_on_merge;
        let found_count = installs.iter().filter(|i| i.is_found()).count();
        let status = format!(
            "Ready · {} flags · {} catalog entries · {} install(s) found",
            store.flags.len(),
            catalog.len(),
            found_count
        );

        Self {
            store,
            catalog,
            installs,
            page: Page::Flags,
            applied_theme: Some(theme_id),
            status,
            status_kind: StatusKind::Normal,

            search: String::new(),
            kind_filter: None,
            only_enabled: false,
            sort_mode: SortMode::Manual,
            new_name: String::new(),
            new_value: String::new(),
            selected: HashSet::new(),

            catalog_query: String::new(),
            catalog_category: CatalogCategory::All,
            catalog_prefix: "Auto".to_string(),
            catalog_custom_value: String::new(),
            catalog_results: Vec::new(),
            catalog_dirty: true,

            preset_name_input: String::new(),
            preset_search: String::new(),
            renaming_preset: None,

            paste_text: String::new(),
            paste_preset_name: "Imported Preset".to_string(),
            paste_overwrite: overwrite,
            paste_preview: None,
            paste_preview_dirty: false,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, kind: StatusKind) {
        let s = msg.into();
        self.store.log(s.clone());
        self.status = s;
        self.status_kind = kind;
    }

    fn maybe_save_flags(&mut self) {
        if self.store.settings.auto_save {
            self.store.save_flags();
        }
    }

    fn apply_now(&mut self) {
        self.store.save_flags();
        match launcher::apply_flags(&self.installs, &self.store.settings, &self.store.flags) {
            Ok(msg) => {
                self.set_status(msg, StatusKind::Ok);
            }
            Err(e) => {
                self.set_status(format!("Apply failed: {e}"), StatusKind::Err);
            }
        }
    }

    fn apply_and_launch(&mut self) {
        self.store.save_flags();
        match launcher::apply_flags(&self.installs, &self.store.settings, &self.store.flags) {
            Ok(apply_msg) => match launcher::launch_target(&self.installs, &self.store.settings) {
                Ok(launch_msg) => {
                    self.set_status(format!("{apply_msg} · {launch_msg}"), StatusKind::Ok);
                }
                Err(e) => {
                    self.set_status(
                        format!("{apply_msg} · Launch failed: {e}"),
                        StatusKind::Warn,
                    );
                }
            },
            Err(e) => {
                self.set_status(format!("Apply failed: {e}"), StatusKind::Err);
            }
        }
    }

    fn launch_only(&mut self) {
        match launcher::launch_target(&self.installs, &self.store.settings) {
            Ok(msg) => self.set_status(msg, StatusKind::Ok),
            Err(e) => self.set_status(format!("Launch failed: {e}"), StatusKind::Err),
        }
    }

    fn clear_client_json(&mut self) {
        match launcher::clear_client_settings(&self.installs, &self.store.settings) {
            Ok(msg) => self.set_status(msg, StatusKind::Ok),
            Err(e) => self.set_status(format!("Clear failed: {e}"), StatusKind::Err),
        }
    }

    fn add_single_flag(&mut self) {
        let raw_name = self.new_name.trim().to_string();
        if raw_name.is_empty() {
            self.set_status("Enter a flag name first", StatusKind::Warn);
            return;
        }
        // Smart UX: if user pastes JSON or KEY=VALUE directly into Flag name box, auto-parse it!
        if raw_name.starts_with('{') || raw_name.starts_with('[') || raw_name.contains('\n') {
            self.paste_text = raw_name;
            self.paste_preview_dirty = true;
            self.new_name.clear();
            self.page = Page::Paste;
            self.set_status(
                "Detected JSON/multi-line input — opened Paste / Import tab",
                StatusKind::Warn,
            );
            return;
        }
        let name = normalize_name(&raw_name);
        if let Some(existing) = self
            .store
            .flags
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(&name))
        {
            existing.value = self.new_value.trim().to_string();
            existing.enabled = true;
            self.new_name.clear();
            self.new_value.clear();
            self.maybe_save_flags();
            self.set_status(format!("Updated existing flag: {name}"), StatusKind::Ok);
            return;
        }
        let value = self.new_value.trim().to_string();
        self.store.flags.push(Flag::new(name.clone(), value, true));
        self.new_name.clear();
        self.new_value.clear();
        self.maybe_save_flags();
        self.set_status(format!("Added flag: {name}"), StatusKind::Ok);
    }

    fn import_flags_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON / TXT", &["json", "txt"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(raw) => {
                    let default_name = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    match parser::parse_any(&raw, &default_name) {
                        Ok(payload) => {
                            self.store.push_history(format!("Before import ({default_name})"));
                            let incoming = payload.into_flags();
                            let overwrite = self.store.settings.overwrite_on_merge;
                            let (added, updated) = self.store.merge_flags(incoming, overwrite);
                            self.store.save_flags();
                            self.set_status(
                                format!(
                                    "Imported {added} new, {updated} updated from {}",
                                    path.file_name().unwrap_or_default().to_string_lossy()
                                ),
                                StatusKind::Ok,
                            );
                        }
                        Err(e) => self.set_status(format!("Import failed: {e}"), StatusKind::Err),
                    }
                }
                Err(e) => self.set_status(format!("Could not read file: {e}"), StatusKind::Err),
            }
        }
    }

    fn export_flags_file(&mut self) {
        let json = parser::export_roblox_json(&self.store.flags);
        let enabled = self.store.flags.iter().filter(|f| f.enabled).count();
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("ClientAppSettings.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            match std::fs::write(&path, json) {
                Ok(_) => self.set_status(
                    format!("Exported {enabled} enabled flag(s) to {}", path.display()),
                    StatusKind::Ok,
                ),
                Err(e) => self.set_status(format!("Export failed: {e}"), StatusKind::Err),
            }
        }
    }

    fn import_preset_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Preset JSON / TXT", &["json", "txt"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(raw) => {
                    let stem = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    match parser::parse_any(&raw, &stem) {
                        Ok(ParsedPayload::Presets(list)) => {
                            let count = list.len();
                            for (name, flags) in list {
                                self.store.presets.push(Preset::new(name, flags));
                            }
                            self.store.save_presets();
                            self.set_status(
                                format!("Imported {count} preset(s)"),
                                StatusKind::Ok,
                            );
                        }
                        Ok(ParsedPayload::Flags(flags)) => {
                            let n = flags.len();
                            self.store.presets.push(Preset::new(stem.clone(), flags));
                            self.store.save_presets();
                            self.set_status(
                                format!("Imported preset '{stem}' ({n} flags)"),
                                StatusKind::Ok,
                            );
                        }
                        Err(e) => {
                            self.set_status(format!("Preset import failed: {e}"), StatusKind::Err)
                        }
                    }
                }
                Err(e) => self.set_status(format!("Read error: {e}"), StatusKind::Err),
            }
        }
    }

    fn save_current_as_preset(&mut self) {
        if self.store.flags.is_empty() {
            self.set_status("Add or import flags before saving a preset", StatusKind::Warn);
            return;
        }
        let name = if self.preset_name_input.trim().is_empty() {
            format!("Preset {}", self.store.presets.len() + 1)
        } else {
            self.preset_name_input.trim().to_string()
        };
        let count = self.store.flags.len();
        self.store
            .presets
            .push(Preset::new(name.clone(), self.store.flags.clone()));
        self.store.save_presets();
        self.preset_name_input.clear();
        self.set_status(
            format!("Saved preset '{name}' ({count} flags)"),
            StatusKind::Ok,
        );
    }

    fn add_catalog_flag(&mut self, bare: &str) {
        let (suggested_prefix, suggested_val) = suggest_prefix_and_value(bare);
        let prefix = if self.catalog_prefix == "Auto" {
            suggested_prefix
        } else if self.catalog_prefix == "None" {
            ""
        } else {
            self.catalog_prefix.as_str()
        };
        let full_name = if prefix.is_empty() {
            bare.to_string()
        } else {
            format!("{prefix}{bare}")
        };
        let value = if !self.catalog_custom_value.trim().is_empty() {
            self.catalog_custom_value.trim().to_string()
        } else {
            suggested_val.to_string()
        };

        if self
            .store
            .flags
            .iter()
            .any(|f| f.name.eq_ignore_ascii_case(&full_name))
        {
            self.set_status(format!("Already in list: {full_name}"), StatusKind::Warn);
            return;
        }
        self.store.flags.push(Flag::new(full_name.clone(), value, true));
        self.maybe_save_flags();
        self.set_status(format!("Added from catalog: {full_name}"), StatusKind::Ok);
    }

    fn refresh_catalog_if_needed(&mut self) {
        if self.catalog_dirty {
            self.catalog_results =
                self.catalog
                    .search(&self.catalog_query, self.catalog_category, 300);
            self.catalog_dirty = false;
        }
    }

    fn refresh_paste_preview_if_needed(&mut self) {
        if self.paste_preview_dirty {
            self.paste_preview_dirty = false;
            if self.paste_text.trim().is_empty() {
                self.paste_preview = None;
            } else {
                let fallback = if self.paste_preset_name.trim().is_empty() {
                    "Imported Preset"
                } else {
                    self.paste_preset_name.trim()
                };
                self.paste_preview =
                    Some(parser::parse_any(&self.paste_text, fallback).map_err(|e| e.to_string()));
            }
        }
    }

    fn copy_text(&self, ctx: &egui::Context, text: String) {
        ctx.output_mut(|o| o.copied_text = text);
    }

    fn visible_flag_indices(&self) -> Vec<usize> {
        let query = self.search.trim().to_ascii_lowercase();
        let mut indices: Vec<usize> = self
            .store
            .flags
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                if self.only_enabled && !f.enabled {
                    return false;
                }
                if let Some(kind) = self.kind_filter {
                    if f.kind() != kind {
                        return false;
                    }
                }
                if !query.is_empty() {
                    let match_name = f.name.to_ascii_lowercase().contains(&query);
                    let match_val = f.value.to_ascii_lowercase().contains(&query);
                    if !match_name && !match_val {
                        return false;
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        match self.sort_mode {
            SortMode::Manual => {}
            SortMode::NameAsc => {
                indices.sort_by(|&a, &b| {
                    self.store.flags[a]
                        .name
                        .to_ascii_lowercase()
                        .cmp(&self.store.flags[b].name.to_ascii_lowercase())
                });
            }
            SortMode::NameDesc => {
                indices.sort_by(|&a, &b| {
                    self.store.flags[b]
                        .name
                        .to_ascii_lowercase()
                        .cmp(&self.store.flags[a].name.to_ascii_lowercase())
                });
            }
            SortMode::EnabledFirst => {
                indices.sort_by(|&a, &b| {
                    self.store.flags[b]
                        .enabled
                        .cmp(&self.store.flags[a].enabled)
                        .then_with(|| {
                            self.store.flags[a]
                                .name
                                .to_ascii_lowercase()
                                .cmp(&self.store.flags[b].name.to_ascii_lowercase())
                        })
                });
            }
            SortMode::Kind => {
                indices.sort_by(|&a, &b| {
                    self.store.flags[a]
                        .kind()
                        .label()
                        .cmp(self.store.flags[b].kind().label())
                        .then_with(|| {
                            self.store.flags[a]
                                .name
                                .to_ascii_lowercase()
                                .cmp(&self.store.flags[b].name.to_ascii_lowercase())
                        })
                });
            }
        }
        indices
    }
}

impl eframe::App for FfmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let theme_id = self.store.settings.theme;
        let p = Palette::for_theme(theme_id);
        if self.applied_theme != Some(theme_id) {
            theme::apply_style(ctx, p);
            self.applied_theme = Some(theme_id);
        }

        // Top Bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Brand logo pill
                    egui::Frame::none()
                        .fill(p.accent_soft)
                        .stroke(Stroke::new(1.0, p.accent))
                        .rounding(Rounding::same(7.0))
                        .inner_margin(Margin::symmetric(9.0, 3.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("FFM")
                                    .size(15.0)
                                    .strong()
                                    .color(p.accent),
                            );
                        });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("FastFlag Manager")
                            .size(14.5)
                            .strong()
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new("RUST · 4.3.3")
                            .size(10.0)
                            .color(p.muted),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(theme::accent_button("Apply & Launch", p).min_size(Vec2::new(118.0, 28.0)))
                            .clicked()
                        {
                            self.apply_and_launch();
                        }
                        if ui
                            .add(theme::ghost_button("Apply JSON", p).min_size(Vec2::new(88.0, 28.0)))
                            .clicked()
                        {
                            self.apply_now();
                        }
                        if ui
                            .add(theme::ghost_button("Launch", p).min_size(Vec2::new(66.0, 28.0)))
                            .clicked()
                        {
                            self.launch_only();
                        }

                        ui.add_space(6.0);
                        let (_, _, target_label) =
                            launcher::resolve_target(&self.installs, &self.store.settings);
                        ui.label(
                            RichText::new(format!("Target: {target_label}"))
                                .size(11.0)
                                .color(p.muted),
                        );
                    });
                });
            });

        // Left Sidebar
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(210.0)
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(12.0, 14.0)),
            )
            .show(ctx, |ui| {
                let enabled_count = self.store.flags.iter().filter(|f| f.enabled).count();
                let total_flags = self.store.flags.len();

                ui.label(RichText::new("WORKSPACE").size(9.5).strong().color(p.muted));
                ui.add_space(4.0);

                if theme::nav_button(
                    ui,
                    NavIcon::Flags,
                    "FastFlags",
                    Some(format!("{enabled_count}/{total_flags}")),
                    self.page == Page::Flags,
                    p,
                )
                .clicked()
                {
                    self.page = Page::Flags;
                }
                if theme::nav_button(
                    ui,
                    NavIcon::Search,
                    "Browse DB",
                    Some(format!("{}k", self.catalog.len() / 1000)),
                    self.page == Page::Catalog,
                    p,
                )
                .clicked()
                {
                    self.page = Page::Catalog;
                }
                if theme::nav_button(
                    ui,
                    NavIcon::Presets,
                    "Presets",
                    Some(self.store.presets.len().to_string()),
                    self.page == Page::Presets,
                    p,
                )
                .clicked()
                {
                    self.page = Page::Presets;
                }
                if theme::nav_button(
                    ui,
                    NavIcon::Paste,
                    "Paste / Import",
                    None,
                    self.page == Page::Paste,
                    p,
                )
                .clicked()
                {
                    self.page = Page::Paste;
                }
                if theme::nav_button(
                    ui,
                    NavIcon::History,
                    "History",
                    Some(self.store.history.len().to_string()),
                    self.page == Page::History,
                    p,
                )
                .clicked()
                {
                    self.page = Page::History;
                }

                ui.add_space(14.0);
                ui.label(RichText::new("SYSTEM").size(9.5).strong().color(p.muted));
                ui.add_space(4.0);

                if theme::nav_button(
                    ui,
                    NavIcon::Settings,
                    "Launch & Settings",
                    None,
                    self.page == Page::Settings,
                    p,
                )
                .clicked()
                {
                    self.page = Page::Settings;
                }

                // Bottom info card
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::none()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("LOCAL STORAGE").size(9.0).strong().color(p.muted));
                            ui.label(
                                RichText::new("~/.FFlagManager")
                                    .size(11.0)
                                    .monospace()
                                    .color(p.accent),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(format!("DB: {DB_VERSION}"))
                                    .size(9.5)
                                    .color(p.muted),
                            );
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    theme::danger_button("Clear Client JSON", p)
                                        .min_size(Vec2::new(ui.available_width(), 24.0)),
                                )
                                .clicked()
                            {
                                self.clear_client_json();
                            }
                        });
                });
            });

        // Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(14.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let dot_color = match self.status_kind {
                        StatusKind::Normal => p.accent,
                        StatusKind::Ok => p.accent,
                        StatusKind::Warn => p.warn,
                        StatusKind::Err => p.danger,
                    };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot_color);
                    ui.label(RichText::new(&self.status).size(11.0).color(p.text));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let enabled = self.store.flags.iter().filter(|f| f.enabled).count();
                        ui.label(
                            RichText::new(format!(
                                "{enabled}/{} enabled · {} presets · {} history",
                                self.store.flags.len(),
                                self.store.presets.len(),
                                self.store.history.len()
                            ))
                            .size(10.5)
                            .color(p.muted),
                        );
                    });
                });
            });

        // Main Content
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(20.0, 16.0)),
            )
            .show(ctx, |ui| match self.page {
                Page::Flags => self.draw_flags_page(ui, ctx, p),
                Page::Catalog => self.draw_catalog_page(ui, p),
                Page::Presets => self.draw_presets_page(ui, ctx, p),
                Page::Paste => self.draw_paste_page(ui, ctx, p),
                Page::History => self.draw_history_page(ui, p),
                Page::Settings => self.draw_settings_page(ui, ctx, p),
            });
    }
}

impl FfmApp {
    fn draw_flags_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        theme::page_header(
            ui,
            "FastFlags",
            "Add, toggle, edit, filter, and export flags. You can also paste raw JSON directly into the Paste / Import tab.",
            p,
        );

        // Quick Add Card
        theme::card_frame(p).show(ui, |ui| {
            ui.label(RichText::new("ADD A FLAG").size(9.5).strong().color(p.muted));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                let name_w = (avail * 0.50).max(160.0);
                let val_w = (avail - name_w - 102.0).max(100.0);
                let name_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_name)
                        .hint_text("e.g. DFIntTaskSchedulerTargetFps (or paste JSON)")
                        .desired_width(name_w),
                );
                let val_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_value)
                        .hint_text("Value (e.g. True, 144)")
                        .desired_width(val_w),
                );
                let enter_pressed = (name_resp.lost_focus() || val_resp.lost_focus())
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .add(theme::accent_button("+ Add", p).min_size(Vec2::new(76.0, 28.0)))
                    .clicked()
                    || enter_pressed
                {
                    self.add_single_flag();
                }
            });
        });

        ui.add_space(10.0);

        // Search & Filter Toolbar
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search name or value...")
                    .desired_width(210.0),
            );
            egui::ComboBox::from_id_salt("kind_filter")
                .width(86.0)
                .selected_text(
                    self.kind_filter
                        .map(|k| k.filter_label())
                        .unwrap_or("All Types"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.kind_filter, None, "All Types");
                    for k in [
                        FlagKind::Bool,
                        FlagKind::Int,
                        FlagKind::Float,
                        FlagKind::String,
                    ] {
                        ui.selectable_value(&mut self.kind_filter, Some(k), k.filter_label());
                    }
                });
            egui::ComboBox::from_id_salt("sort_mode")
                .width(108.0)
                .selected_text(self.sort_mode.label())
                .show_ui(ui, |ui| {
                    for m in SortMode::ALL {
                        ui.selectable_value(&mut self.sort_mode, *m, m.label());
                    }
                });
            ui.checkbox(&mut self.only_enabled, "Enabled only");

            ui.separator();
            if ui.add(theme::ghost_button("Import File", p)).clicked() {
                self.import_flags_file();
            }
            if ui.add(theme::ghost_button("Paste JSON", p)).clicked() {
                self.page = Page::Paste;
            }
            if ui.add(theme::ghost_button("Export JSON", p)).clicked() {
                self.export_flags_file();
            }
            if ui.add(theme::ghost_button("Copy JSON", p)).clicked() {
                let json = parser::export_roblox_json(&self.store.flags);
                self.copy_text(ctx, json);
                self.set_status("Copied enabled flags JSON to clipboard", StatusKind::Ok);
            }
        });

        ui.add_space(6.0);

        // Bulk Actions Row
        ui.horizontal_wrapped(|ui| {
            if ui.add(theme::ghost_button("Enable All", p)).clicked() {
                for f in &mut self.store.flags {
                    f.enabled = true;
                }
                self.maybe_save_flags();
                self.set_status("Enabled all flags", StatusKind::Ok);
            }
            if ui.add(theme::ghost_button("Disable All", p)).clicked() {
                for f in &mut self.store.flags {
                    f.enabled = false;
                }
                self.maybe_save_flags();
                self.set_status("Disabled all flags", StatusKind::Ok);
            }
            if ui.add(theme::ghost_button("Dedupe", p)).clicked() {
                self.store.push_history("Before dedupe");
                let removed = parser::dedupe_flags(&mut self.store.flags);
                self.store.save_flags();
                self.set_status(format!("Removed {removed} duplicate flag(s)"), StatusKind::Ok);
            }
            if ui.add(theme::ghost_button("Clean Invalid", p)).clicked() {
                let before = self.store.flags.len();
                let has_invalid = self.store.flags.iter().any(|f| !is_valid_flag_name(&f.name));
                if has_invalid {
                    self.store.push_history("Before cleaning invalid flags");
                    self.store.flags.retain(|f| is_valid_flag_name(&f.name));
                    let removed = before - self.store.flags.len();
                    self.store.save_flags();
                    self.set_status(
                        format!("Removed {removed} invalid flag name(s)"),
                        StatusKind::Ok,
                    );
                } else {
                    self.set_status("All flag names are valid", StatusKind::Ok);
                }
            }
            if !self.selected.is_empty() {
                let count = self.selected.len();
                if ui
                    .add(theme::danger_button(&format!("Delete Selected ({count})"), p))
                    .clicked()
                {
                    self.store.push_history("Before deleting selected flags");
                    let sel = std::mem::take(&mut self.selected);
                    self.store
                        .flags
                        .retain(|f| !sel.contains(&f.name.to_ascii_lowercase()));
                    self.store.save_flags();
                    self.set_status(format!("Deleted {count} selected flag(s)"), StatusKind::Ok);
                }
            }
            if ui.add(theme::ghost_button("Save", p)).clicked() {
                self.store.save_flags();
                self.set_status("Saved flags.json", StatusKind::Ok);
            }
            if ui.add(theme::danger_button("Clear All", p)).clicked() && !self.store.flags.is_empty()
            {
                self.store.push_history("Before Clear All");
                self.store.flags.clear();
                self.selected.clear();
                self.store.save_flags();
                self.set_status("Cleared all flags (snapshot saved in History)", StatusKind::Warn);
            }
        });

        ui.add_space(8.0);

        // Table Header
        egui::Frame::none()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(12.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("ON").size(9.5).strong().color(p.muted));
                    ui.add_space(28.0);
                    ui.label(RichText::new("TYPE").size(9.5).strong().color(p.muted));
                    ui.add_space(20.0);
                    ui.label(RichText::new("FLAG NAME").size(9.5).strong().color(p.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("VALUE / ACTION").size(9.5).strong().color(p.muted));
                    });
                });
            });

        ui.add_space(4.0);

        let visible = self.visible_flag_indices();
        if visible.is_empty() {
            ui.add_space(28.0);
            theme::card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if self.store.flags.is_empty() {
                            "No flags yet"
                        } else {
                            "No flags match the current filter"
                        })
                        .size(15.0)
                        .strong()
                        .color(p.text),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Add a flag above, browse the 15k flag catalog, or paste JSON in the Paste / Import tab.",
                        )
                        .size(12.0)
                        .color(p.muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add(theme::accent_button("Browse 15k Catalog", p)).clicked() {
                            self.page = Page::Catalog;
                        }
                        if ui.add(theme::ghost_button("Paste JSON", p)).clicked() {
                            self.page = Page::Paste;
                        }
                    });
                });
            });
            return;
        }

        let mut changed = false;
        let mut remove_idx: Option<usize> = None;
        let row_height = 42.0;

        egui::ScrollArea::vertical()
            .id_salt("flags_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, row_height, visible.len(), |ui, row_range| {
                for row in row_range {
                    let real_idx = visible[row];
                    let flag = &mut self.store.flags[real_idx];
                    let kind = flag.kind();
                    let val_check = validate_flag_value(kind, &flag.value);
                    let sel_key = flag.name.to_ascii_lowercase();
                    let mut is_sel = self.selected.contains(&sel_key);

                    let border_col = if val_check.is_err() && flag.enabled {
                        p.warn
                    } else {
                        p.border
                    };

                    egui::Frame::none()
                        .fill(if flag.enabled { p.surface } else { p.sidebar })
                        .stroke(Stroke::new(1.0, border_col))
                        .rounding(Rounding::same(7.0))
                        .inner_margin(Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut is_sel, "").changed() {
                                    if is_sel {
                                        self.selected.insert(sel_key);
                                    } else {
                                        self.selected.remove(&sel_key);
                                    }
                                }
                                if theme::toggle_switch(ui, &mut flag.enabled, p).changed() {
                                    changed = true;
                                }
                                theme::kind_badge(ui, kind, p);

                                let avail = ui.available_width();
                                let name_w = (avail * 0.56).max(150.0);
                                let val_w = (avail - name_w - 74.0).max(80.0);

                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut flag.name)
                                            .font(egui::TextStyle::Monospace)
                                            .desired_width(name_w),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }

                                let val_resp = ui.add(
                                    egui::TextEdit::singleline(&mut flag.value)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(val_w),
                                );
                                if val_resp.changed() {
                                    changed = true;
                                }
                                if let Err(msg) = val_check {
                                    val_resp.on_hover_text(msg);
                                }

                                if ui
                                    .add(theme::danger_button("x", p).min_size(Vec2::new(26.0, 24.0)))
                                    .on_hover_text("Remove flag")
                                    .clicked()
                                {
                                    remove_idx = Some(real_idx);
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(i) = remove_idx {
            let name = self.store.flags.remove(i).name;
            self.selected.remove(&name.to_ascii_lowercase());
            changed = true;
            self.set_status(format!("Removed flag: {name}"), StatusKind::Normal);
        }
        if changed {
            self.maybe_save_flags();
        }
    }

    fn draw_catalog_page(&mut self, ui: &mut egui::Ui, p: Palette) {
        theme::page_header(
            ui,
            "Browse Flag Database",
            &format!(
                "Instant search across {} FastFlags from FFlags.hpp ({DB_VERSION}).",
                self.catalog.len()
            ),
            p,
        );

        theme::card_frame(p).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let q_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.catalog_query)
                        .hint_text("Search e.g. fps, shadow, vulkan, debug...")
                        .desired_width(280.0),
                );
                if q_resp.changed() {
                    self.catalog_dirty = true;
                }

                ui.label(RichText::new("Prefix:").size(12.0).color(p.muted));
                egui::ComboBox::from_id_salt("catalog_prefix")
                    .width(84.0)
                    .selected_text(&self.catalog_prefix)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.catalog_prefix, "Auto".to_string(), "Auto");
                        for pref in ADD_PREFIX_OPTIONS {
                            ui.selectable_value(
                                &mut self.catalog_prefix,
                                (*pref).to_string(),
                                *pref,
                            );
                        }
                    });

                ui.add(
                    egui::TextEdit::singleline(&mut self.catalog_custom_value)
                        .hint_text("Default value (optional)")
                        .desired_width(145.0),
                );
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for cat in CatalogCategory::ALL {
                    let active = self.catalog_category == *cat;
                    let btn = if active {
                        theme::accent_button(cat.label(), p)
                    } else {
                        theme::ghost_button(cat.label(), p)
                    };
                    if ui.add(btn).clicked() && !active {
                        self.catalog_category = *cat;
                        self.catalog_dirty = true;
                    }
                }
            });
        });

        self.refresh_catalog_if_needed();

        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "Showing {} match(es) (max 300 displayed at once for speed)",
                self.catalog_results.len()
            ))
            .size(11.0)
            .color(p.muted),
        );
        ui.add_space(4.0);

        let existing_bare: HashSet<String> = self
            .store
            .flags
            .iter()
            .map(|f| f.bare_name().to_ascii_lowercase())
            .collect();

        let mut add_name: Option<&'static str> = None;
        let row_height = 40.0;
        let total = self.catalog_results.len();

        egui::ScrollArea::vertical()
            .id_salt("catalog_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, row_height, total, |ui, range| {
                for idx in range {
                    let name = self.catalog_results[idx];
                    let (sug_pref, sug_val) = suggest_prefix_and_value(name);
                    let already = existing_bare.contains(&name.to_ascii_lowercase());

                    egui::Frame::none()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .rounding(Rounding::same(7.0))
                        .inner_margin(Margin::symmetric(12.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(name)
                                        .size(12.0)
                                        .monospace()
                                        .color(p.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if already {
                                            ui.label(
                                                RichText::new("In list")
                                                    .size(10.5)
                                                    .strong()
                                                    .color(p.accent),
                                            );
                                        }
                                        if ui
                                            .add(
                                                theme::accent_button("+ Add", p)
                                                    .min_size(Vec2::new(62.0, 24.0)),
                                            )
                                            .clicked()
                                        {
                                            add_name = Some(name);
                                        }
                                        ui.label(
                                            RichText::new(format!("{sug_pref}={sug_val}"))
                                                .size(10.0)
                                                .monospace()
                                                .color(p.muted),
                                        );
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(name) = add_name {
            self.add_catalog_flag(name);
        }
    }

    fn draw_presets_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        theme::page_header(
            ui,
            "Presets",
            "Save, load, merge, rename, duplicate, and share presets as JSON or Base64.",
            p,
        );

        theme::card_frame(p).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.preset_name_input)
                        .hint_text("New preset name...")
                        .desired_width(220.0),
                );
                if ui.add(theme::accent_button("Save Current Flags", p)).clicked() {
                    self.save_current_as_preset();
                }
                if ui.add(theme::ghost_button("Import Preset File", p)).clicked() {
                    self.import_preset_file();
                }
                if ui.add(theme::ghost_button("Paste Base64 / JSON", p)).clicked() {
                    self.page = Page::Paste;
                }
                ui.separator();
                ui.add(
                    egui::TextEdit::singleline(&mut self.preset_search)
                        .hint_text("Filter presets...")
                        .desired_width(150.0),
                );
            });
        });

        ui.add_space(10.0);

        if self.store.presets.is_empty() {
            theme::card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No presets saved yet")
                            .size(14.5)
                            .strong()
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(
                            "Save your current FastFlags list above or import a preset file.",
                        )
                        .size(12.0)
                        .color(p.muted),
                    );
                });
            });
            return;
        }

        let pq = self.preset_search.trim().to_ascii_lowercase();
        let mut action: Option<PresetAction> = None;

        egui::ScrollArea::vertical()
            .id_salt("presets_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, preset) in self.store.presets.iter().enumerate() {
                    if !pq.is_empty() && !preset.name.to_ascii_lowercase().contains(&pq) {
                        continue;
                    }
                    let is_renaming = matches!(&self.renaming_preset, Some((idx, _)) if *idx == i);

                    theme::card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.5, p.accent);

                            if is_renaming {
                                if let Some((_, ref mut buf)) = self.renaming_preset {
                                    ui.add(
                                        egui::TextEdit::singleline(buf).desired_width(200.0),
                                    );
                                    let buf_copy = buf.clone();
                                    if ui.add(theme::accent_button("Save", p)).clicked() {
                                        action = Some(PresetAction::ConfirmRename(i, buf_copy));
                                    }
                                    if ui.add(theme::ghost_button("Cancel", p)).clicked() {
                                        action = Some(PresetAction::CancelRename);
                                    }
                                }
                            } else {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&preset.name)
                                            .size(14.5)
                                            .strong()
                                            .color(p.text),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}/{} enabled · {}",
                                            preset.enabled_count(),
                                            preset.flags.len(),
                                            format_timestamp(preset.added_at)
                                        ))
                                        .size(10.5)
                                        .color(p.muted),
                                    );
                                });
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(theme::accent_button("Load", p)).clicked() {
                                action = Some(PresetAction::Load(i));
                            }
                            if ui.add(theme::ghost_button("Merge", p)).clicked() {
                                action = Some(PresetAction::Merge(i));
                            }
                            if ui.add(theme::ghost_button("Copy JSON", p)).clicked() {
                                action = Some(PresetAction::CopyJson(i));
                            }
                            if ui.add(theme::ghost_button("Copy Base64", p)).clicked() {
                                action = Some(PresetAction::CopyBase64(i));
                            }
                            if ui.add(theme::ghost_button("Export", p)).clicked() {
                                action = Some(PresetAction::ExportFile(i));
                            }
                            if ui.add(theme::ghost_button("Rename", p)).clicked() {
                                action = Some(PresetAction::StartRename(i));
                            }
                            if ui.add(theme::ghost_button("Duplicate", p)).clicked() {
                                action = Some(PresetAction::Duplicate(i));
                            }
                            if ui.add(theme::danger_button("Delete", p)).clicked() {
                                action = Some(PresetAction::Delete(i));
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
            });

        if let Some(act) = action {
            match act {
                PresetAction::Load(i) => {
                    let flags = self.store.presets[i].flags.clone();
                    let name = self.store.presets[i].name.clone();
                    self.store.push_history(format!("Before loading preset '{name}'"));
                    self.store.flags = flags;
                    self.store.save_flags();
                    self.set_status(format!("Loaded preset: {name}"), StatusKind::Ok);
                }
                PresetAction::Merge(i) => {
                    let flags = self.store.presets[i].flags.clone();
                    let name = self.store.presets[i].name.clone();
                    self.store.push_history(format!("Before merging preset '{name}'"));
                    let overwrite = self.store.settings.overwrite_on_merge;
                    let (added, updated) = self.store.merge_flags(flags, overwrite);
                    self.store.save_flags();
                    self.set_status(
                        format!("Merged '{name}': {added} added, {updated} updated"),
                        StatusKind::Ok,
                    );
                }
                PresetAction::CopyJson(i) => {
                    let name = self.store.presets[i].name.clone();
                    let json = parser::export_preset_json(&self.store.presets[i]);
                    self.copy_text(ctx, json);
                    self.set_status(format!("Copied JSON for '{name}'"), StatusKind::Ok);
                }
                PresetAction::CopyBase64(i) => {
                    let name = self.store.presets[i].name.clone();
                    let b64 = parser::export_preset_base64(&self.store.presets[i]);
                    self.copy_text(ctx, b64);
                    self.set_status(format!("Copied Base64 for '{name}'"), StatusKind::Ok);
                }
                PresetAction::ExportFile(i) => {
                    let preset = self.store.presets[i].clone();
                    let default_fn = format!(
                        "{}.json",
                        preset
                            .name
                            .chars()
                            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' {
                                c
                            } else {
                                '_'
                            })
                            .collect::<String>()
                    );
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_fn)
                        .add_filter("JSON", &["json"])
                        .save_file()
                    {
                        let json = parser::export_preset_json(&preset);
                        match std::fs::write(&path, json) {
                            Ok(_) => self.set_status(
                                format!("Exported preset to {}", path.display()),
                                StatusKind::Ok,
                            ),
                            Err(e) => {
                                self.set_status(format!("Export failed: {e}"), StatusKind::Err)
                            }
                        }
                    }
                }
                PresetAction::StartRename(i) => {
                    let cur = self.store.presets[i].name.clone();
                    self.renaming_preset = Some((i, cur));
                }
                PresetAction::ConfirmRename(i, new_name) => {
                    let trimmed = new_name.trim().to_string();
                    if !trimmed.is_empty() {
                        self.store.presets[i].name = trimmed.clone();
                        self.store.save_presets();
                        self.set_status(format!("Renamed preset to '{trimmed}'"), StatusKind::Ok);
                    }
                    self.renaming_preset = None;
                }
                PresetAction::CancelRename => {
                    self.renaming_preset = None;
                }
                PresetAction::Duplicate(i) => {
                    let mut dup = self.store.presets[i].clone();
                    dup.id = crate::model::new_id();
                    dup.name = format!("{} (Copy)", dup.name);
                    dup.added_at = crate::model::now_ts();
                    self.store.presets.push(dup);
                    self.store.save_presets();
                    self.set_status("Duplicated preset", StatusKind::Ok);
                }
                PresetAction::Delete(i) => {
                    let removed = self.store.presets.remove(i);
                    self.store.save_presets();
                    self.renaming_preset = None;
                    self.set_status(format!("Deleted preset '{}'", removed.name), StatusKind::Warn);
                }
            }
        }
    }

    fn draw_paste_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        theme::page_header(
            ui,
            "Paste / Import Hub",
            "Paste raw ClientAppSettings.json, preset JSON, preset bundles, Base64 strings, or KEY=VALUE TXT lines.",
            p,
        );

        theme::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if ui.add(theme::ghost_button("Load Sample JSON", p)).clicked() {
                    self.paste_text = SAMPLE_JSON.to_string();
                    self.paste_preview_dirty = true;
                }
                if ui.add(theme::ghost_button("Open File...", p)).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("JSON / TXT", &["json", "txt"])
                        .pick_file()
                    {
                        match std::fs::read_to_string(&path) {
                            Ok(s) => {
                                self.paste_text = s;
                                self.paste_preset_name = path
                                    .file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string();
                                self.paste_preview_dirty = true;
                            }
                            Err(e) => self.set_status(format!("Read error: {e}"), StatusKind::Err),
                        }
                    }
                }
                if ui.add(theme::ghost_button("Clear", p)).clicked() {
                    self.paste_text.clear();
                    self.paste_preview = None;
                    self.paste_preview_dirty = false;
                }
                ui.separator();
                ui.checkbox(&mut self.paste_overwrite, "Overwrite duplicates on merge");
                ui.add(
                    egui::TextEdit::singleline(&mut self.paste_preset_name)
                        .hint_text("Preset name")
                        .desired_width(150.0),
                );
            });

            ui.add_space(6.0);

            let te = egui::ScrollArea::vertical()
                .id_salt("paste_box_scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.paste_text)
                            .code_editor()
                            .desired_rows(12)
                            .desired_width(f32::INFINITY)
                            .hint_text(
                                "Paste JSON here, e.g.\n{\n  \"FIntRuntimeMaxNumOfMutexes\": \"1000000\"\n}\n\nor KEY=VALUE lines, or Base64 preset string...",
                            ),
                    )
                });
            if te.inner.changed() {
                self.paste_preview_dirty = true;
            }

            self.refresh_paste_preview_if_needed();

            ui.add_space(8.0);
            if let Some(ref preview) = self.paste_preview {
                match preview {
                    Ok(payload) => {
                        ui.label(
                            RichText::new(format!("Valid input detected: {}", payload.summary()))
                                .size(12.0)
                                .strong()
                                .color(p.accent),
                        );
                    }
                    Err(err) => {
                        ui.label(
                            RichText::new(format!("Parse error: {err}"))
                                .size(12.0)
                                .color(p.danger),
                        );
                    }
                }
            } else {
                ui.label(
                    RichText::new("Paste something above to see live preview.")
                        .size(11.5)
                        .color(p.muted),
                );
            }

            ui.add_space(8.0);
            let valid_ok = matches!(&self.paste_preview, Some(Ok(_)));
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(valid_ok, |ui| {
                    if ui.add(theme::accent_button("Merge into Flags", p)).clicked() {
                        if let Some(Ok(payload)) = self.paste_preview.clone() {
                            self.store.push_history("Before paste merge");
                            let (added, updated) = self
                                .store
                                .merge_flags(payload.into_flags(), self.paste_overwrite);
                            self.store.save_flags();
                            self.set_status(
                                format!("Merged from paste: {added} added, {updated} updated"),
                                StatusKind::Ok,
                            );
                            self.page = Page::Flags;
                        }
                    }
                    if ui.add(theme::ghost_button("Replace Flags", p)).clicked() {
                        if let Some(Ok(payload)) = self.paste_preview.clone() {
                            self.store.push_history("Before paste replace");
                            let flags = payload.into_flags();
                            let count = flags.len();
                            self.store.flags = flags;
                            self.store.save_flags();
                            self.set_status(
                                format!("Replaced flags with {count} pasted flag(s)"),
                                StatusKind::Ok,
                            );
                            self.page = Page::Flags;
                        }
                    }
                    if ui.add(theme::ghost_button("Save as Preset(s)", p)).clicked() {
                        if let Some(Ok(payload)) = self.paste_preview.clone() {
                            match payload {
                                ParsedPayload::Presets(list) => {
                                    let n = list.len();
                                    for (name, flags) in list {
                                        self.store.presets.push(Preset::new(name, flags));
                                    }
                                    self.store.save_presets();
                                    self.set_status(
                                        format!("Saved {n} preset(s) from paste"),
                                        StatusKind::Ok,
                                    );
                                }
                                ParsedPayload::Flags(flags) => {
                                    let name = if self.paste_preset_name.trim().is_empty() {
                                        format!("Preset {}", self.store.presets.len() + 1)
                                    } else {
                                        self.paste_preset_name.trim().to_string()
                                    };
                                    let n = flags.len();
                                    self.store.presets.push(Preset::new(name.clone(), flags));
                                    self.store.save_presets();
                                    self.set_status(
                                        format!("Saved preset '{name}' ({n} flags)"),
                                        StatusKind::Ok,
                                    );
                                }
                            }
                            self.page = Page::Presets;
                        }
                    }
                });
            });
        });

        ui.add_space(12.0);
        theme::card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("EXPORT CURRENT ENABLED FLAGS")
                    .size(9.5)
                    .strong()
                    .color(p.muted),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(theme::accent_button("Copy JSON", p)).clicked() {
                    let json = parser::export_roblox_json(&self.store.flags);
                    self.copy_text(ctx, json);
                    self.set_status("Copied enabled flags JSON to clipboard", StatusKind::Ok);
                }
                if ui
                    .add(theme::ghost_button("Save ClientAppSettings.json...", p))
                    .clicked()
                {
                    self.export_flags_file();
                }
            });
        });
    }

    fn draw_history_page(&mut self, ui: &mut egui::Ui, p: Palette) {
        theme::page_header(
            ui,
            "History & Snapshots",
            "Automatic backups are saved before imports, preset loads, clears, and dedupes.",
            p,
        );

        ui.horizontal(|ui| {
            if ui.add(theme::accent_button("Take Snapshot Now", p)).clicked() {
                self.store.push_history("Manual snapshot");
                self.set_status("Saved manual snapshot", StatusKind::Ok);
            }
            if ui.add(theme::danger_button("Clear History", p)).clicked()
                && !self.store.history.is_empty()
            {
                self.store.history.clear();
                self.store.save_history();
                self.set_status("Cleared history", StatusKind::Warn);
            }
        });
        ui.add_space(10.0);

        if self.store.history.is_empty() {
            theme::card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No snapshots yet")
                            .size(14.5)
                            .strong()
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new("Snapshots appear here automatically when you replace/import/clear flags.")
                            .size(12.0)
                            .color(p.muted),
                    );
                });
            });
            return;
        }

        let mut action: Option<HistoryAction> = None;

        egui::ScrollArea::vertical()
            .id_salt("history_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, entry) in self.store.history.iter().enumerate() {
                    let enabled = entry.flags.iter().filter(|f| f.enabled).count();
                    theme::card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&entry.label)
                                        .size(13.5)
                                        .strong()
                                        .color(p.text),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {enabled}/{} enabled",
                                        format_timestamp(entry.timestamp),
                                        entry.flags.len()
                                    ))
                                    .size(10.5)
                                    .color(p.muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(theme::danger_button("Delete", p)).clicked() {
                                    action = Some(HistoryAction::Delete(i));
                                }
                                if ui.add(theme::ghost_button("Save as Preset", p)).clicked() {
                                    action = Some(HistoryAction::SaveAsPreset(i));
                                }
                                if ui.add(theme::accent_button("Restore", p)).clicked() {
                                    action = Some(HistoryAction::Restore(i));
                                }
                            });
                        });
                    });
                    ui.add_space(5.0);
                }
            });

        if let Some(act) = action {
            match act {
                HistoryAction::Restore(i) => {
                    let flags = self.store.history[i].flags.clone();
                    let label = self.store.history[i].label.clone();
                    self.store.push_history("Before history restore");
                    self.store.flags = flags;
                    self.store.save_flags();
                    self.set_status(format!("Restored snapshot: {label}"), StatusKind::Ok);
                    self.page = Page::Flags;
                }
                HistoryAction::SaveAsPreset(i) => {
                    let flags = self.store.history[i].flags.clone();
                    let name = format!("Snapshot {}", self.store.presets.len() + 1);
                    self.store.presets.push(Preset::new(name.clone(), flags));
                    self.store.save_presets();
                    self.set_status(format!("Saved snapshot as '{name}'"), StatusKind::Ok);
                }
                HistoryAction::Delete(i) => {
                    self.store.history.remove(i);
                    self.store.save_history();
                    self.set_status("Deleted snapshot", StatusKind::Normal);
                }
            }
        }
    }

    fn draw_settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Palette) {
        theme::page_header(
            ui,
            "Launch & Settings",
            "Configure Roblox / Bloxstrap / Fishstrap / Voidstrap paths, apply behavior, themes, and logs.",
            p,
        );

        let mut settings_changed = false;

        egui::ScrollArea::vertical()
            .id_salt("settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Launcher Target & Actions
                theme::card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("LAUNCHER & CLIENT SETTINGS")
                            .size(9.5)
                            .strong()
                            .color(p.muted),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Target:").color(p.text));
                        for kind in LauncherKind::ALL {
                            let active = self.store.settings.launcher == *kind;
                            let btn = if active {
                                theme::accent_button(kind.label(), p)
                            } else {
                                theme::ghost_button(kind.label(), p)
                            };
                            if ui.add(btn).clicked() && !active {
                                self.store.settings.launcher = *kind;
                                settings_changed = true;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(theme::accent_button("Apply & Launch", p)).clicked() {
                            self.apply_and_launch();
                        }
                        if ui.add(theme::ghost_button("Apply JSON Only", p)).clicked() {
                            self.apply_now();
                        }
                        if ui.add(theme::ghost_button("Launch Only", p)).clicked() {
                            self.launch_only();
                        }
                        if ui.add(theme::danger_button("Clear ClientAppSettings.json", p)).clicked()
                        {
                            self.clear_client_json();
                        }
                        if ui.add(theme::ghost_button("Re-scan Installs", p)).clicked() {
                            self.installs = launcher::detect_all();
                            let found = self.installs.iter().filter(|i| i.is_found()).count();
                            self.set_status(
                                format!("Re-scanned: {found} install(s) detected"),
                                StatusKind::Ok,
                            );
                        }
                    });

                    ui.add_space(8.0);
                    // Detected installs table
                    for inst in &self.installs {
                        egui::Frame::none()
                            .fill(p.surface_alt)
                            .stroke(Stroke::new(1.0, p.border))
                            .rounding(Rounding::same(7.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let found = inst.is_found();
                                    let (r, _) = ui.allocate_exact_size(
                                        Vec2::splat(10.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        r.center(),
                                        4.0,
                                        if found { p.accent } else { p.muted },
                                    );
                                    ui.label(
                                        RichText::new(&inst.label)
                                            .strong()
                                            .color(if found { p.text } else { p.muted }),
                                    );
                                    let detail = if found {
                                        let exe_str = inst
                                            .exe_path
                                            .as_ref()
                                            .map(|e| e.display().to_string())
                                            .unwrap_or_else(|| "no exe found".to_string());
                                        format!(
                                            "{} dir(s), {} ver(s) · {}",
                                            inst.settings_dirs.len(),
                                            inst.version_count,
                                            exe_str
                                        )
                                    } else {
                                        "Not detected".to_string()
                                    };
                                    ui.label(RichText::new(detail).size(10.5).color(p.muted));
                                });
                            });
                        ui.add_space(3.0);
                    }

                    // Custom paths
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Custom Executable (used when Target = Custom):")
                            .size(11.0)
                            .color(p.muted),
                    );
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 95.0).max(160.0);
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.store.settings.custom_exe_path)
                                    .hint_text(r"C:\Path\To\Bloxstrap.exe")
                                    .desired_width(w),
                            )
                            .changed()
                        {
                            settings_changed = true;
                        }
                        if ui.add(theme::ghost_button("Browse...", p)).clicked() {
                            if let Some(file) = rfd::FileDialog::new()
                                .add_filter("Executable", &["exe"])
                                .pick_file()
                            {
                                self.store.settings.custom_exe_path =
                                    file.display().to_string();
                                self.store.settings.launcher = LauncherKind::Custom;
                                settings_changed = true;
                            }
                        }
                    });
                    ui.label(
                        RichText::new("Custom ClientSettings Folder:")
                            .size(11.0)
                            .color(p.muted),
                    );
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 95.0).max(160.0);
                        if ui
                            .add(
                                egui::TextEdit::singleline(
                                    &mut self.store.settings.custom_settings_dir,
                                )
                                .hint_text(r"C:\Path\To\ClientSettings")
                                .desired_width(w),
                            )
                            .changed()
                        {
                            settings_changed = true;
                        }
                        if ui.add(theme::ghost_button("Browse...", p)).clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.store.settings.custom_settings_dir =
                                    folder.display().to_string();
                                self.store.settings.launcher = LauncherKind::Custom;
                                settings_changed = true;
                            }
                        }
                    });
                });

                ui.add_space(10.0);

                // Themes Card
                theme::card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("THEMES").size(9.5).strong().color(p.muted));
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for t in ThemeId::ALL {
                            let tp = Palette::for_theme(*t);
                            let selected = self.store.settings.theme == *t;
                            let stroke = if selected {
                                Stroke::new(2.0, p.accent)
                            } else {
                                Stroke::new(1.0, p.border)
                            };
                            let resp = egui::Frame::none()
                                .fill(tp.surface)
                                .stroke(stroke)
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(10.0, 8.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(
                                            Vec2::splat(14.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(r.center(), 6.0, tp.accent);
                                        ui.label(
                                            RichText::new(t.label())
                                                .size(12.0)
                                                .strong()
                                                .color(tp.text),
                                        );
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            if resp.clicked() && !selected {
                                self.store.settings.theme = *t;
                                settings_changed = true;
                            }
                        }
                    });
                });

                ui.add_space(10.0);

                // General Options
                theme::card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("BEHAVIOR & STORAGE").size(9.5).strong().color(p.muted));
                    ui.add_space(6.0);
                    if ui
                        .checkbox(
                            &mut self.store.settings.merge_on_apply,
                            "Merge into existing ClientAppSettings.json (keep keys not in FFM)",
                        )
                        .changed()
                    {
                        settings_changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.store.settings.auto_save,
                            "Auto-save changes to flags.json",
                        )
                        .changed()
                    {
                        settings_changed = true;
                    }
                    if ui
                        .checkbox(
                            &mut self.store.settings.overwrite_on_merge,
                            "Overwrite existing flag values when merging presets/imports",
                        )
                        .changed()
                    {
                        settings_changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label("History snapshot limit:");
                        if ui
                            .add(egui::DragValue::new(&mut self.store.settings.history_limit).range(5..=200))
                            .changed()
                        {
                            settings_changed = true;
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(theme::ghost_button("Open ~/.FFlagManager", p)).clicked() {
                            if let Err(e) = launcher::open_folder(&self.store.dir) {
                                self.set_status(format!("Could not open folder: {e}"), StatusKind::Err);
                            }
                        }
                        if ui
                            .add(theme::ghost_button("Open Target ClientSettings", p))
                            .clicked()
                        {
                            let (_, dirs, _) =
                                launcher::resolve_target(&self.installs, &self.store.settings);
                            if let Some(first) = dirs.first() {
                                if let Err(e) = launcher::open_folder(first) {
                                    self.set_status(
                                        format!("Could not open folder: {e}"),
                                        StatusKind::Err,
                                    );
                                }
                            } else {
                                self.set_status(
                                    "No target ClientSettings folder found",
                                    StatusKind::Warn,
                                );
                            }
                        }
                    });
                });

                ui.add_space(10.0);

                // Activity Log
                theme::card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("ACTIVITY LOG").size(9.5).strong().color(p.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(theme::ghost_button("Clear Logs", p)).clicked() {
                                self.store.logs.clear();
                            }
                            if ui.add(theme::ghost_button("Copy Logs", p)).clicked() {
                                self.copy_text(ctx, self.store.logs.join("\n"));
                                self.set_status("Copied logs to clipboard", StatusKind::Ok);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("logs_scroll")
                        .max_height(150.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.store.logs {
                                ui.label(
                                    RichText::new(line)
                                        .size(10.5)
                                        .monospace()
                                        .color(p.muted),
                                );
                            }
                        });
                });
            });

        if settings_changed {
            self.store.save_settings();
        }
    }
}
