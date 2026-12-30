mod manager;

use eframe::egui;
use manager::{Flag, Preset, Store};
use std::collections::BTreeMap;

const BG: egui::Color32 = egui::Color32::from_rgb(13, 17, 23);
const PANEL: egui::Color32 = egui::Color32::from_rgb(21, 27, 35);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 212, 170);

#[derive(PartialEq)]
enum Page { Flags, Presets }

struct FfmApp {
    store: Store,
    page: Page,
    search: String,
    new_name: String,
    new_value: String,
    status: String,
    selected_preset: Option<String>,
}
impl FfmApp {
    fn new() -> Self {
        Self {
            store: Store::load(),
            page: Page::Flags,
            search: String::new(),
            new_name: String::new(),
            new_value: String::new(),
            status: "Ready • JSON-only mode".into(),
            selected_preset: None,
        }
    }
    fn add_flag(&mut self) {
        let name = self.new_name.trim().to_string();
        if name.is_empty() { self.status = "Flag name cannot be empty".into(); return; }
        if self.store.flags.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) {
            self.status = "Flag already exists".into(); return;
        }
        self.store.flags.push(Flag { name, value: self.new_value.trim().to_string(), enabled: true });
        self.new_name.clear(); self.new_value.clear();
        self.store.save_flags();
        self.status = "Flag added".into();
    }
    fn export_flags(&mut self) {
        let map: BTreeMap<String, String> = self.store.flags.iter()
            .filter(|f| f.enabled)
            .map(|f| (f.name.clone(), f.value.clone())).collect();
        if let Some(path) = rfd::FileDialog::new().set_file_name("ClientAppSettings.json")
            .add_filter("JSON", &["json"]).save_file() {
            match std::fs::write(&path, serde_json::to_string_pretty(&map).unwrap_or_default()) {
                Ok(_) => self.status = format!("Exported to {}", path.display()),
                Err(e) => self.status = format!("Export failed: {e}"),
            }
        }
    }
    fn import_flags(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Preset / JSON / TXT", &["json","txt"]).pick_file() {
            match std::fs::read_to_string(&path).map_err(anyhow::Error::from)
                .and_then(|s| manager::parse_flags(&s).map_err(anyhow::Error::from)) {
                Ok(imported) => {
                    for item in imported {
                        if let Some(old) = self.store.flags.iter_mut().find(|f| f.name == item.name) { *old = item; }
                        else { self.store.flags.push(item); }
                    }
                    self.store.save_flags();
                    self.status = "Flags imported".into();
                }
                Err(e) => self.status = format!("Import failed: {e}"),
            }
        }
    }
}
impl eframe::App for FfmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        let mut style = (*ctx.style()).clone();
        style.visuals.window_fill = BG;
        style.visuals.panel_fill = BG;
        style.visuals.widgets.active.bg_fill = ACCENT;
        style.visuals.selection.bg_fill = ACCENT;
        ctx.set_style(style);

        egui::TopBottomPanel::top("top").frame(egui::Frame::none().fill(PANEL).inner_margin(egui::Margin::same(16.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("FFM").color(ACCENT).strong().size(24.0));
                ui.label(egui::RichText::new("ROBLOX FASTFLAG MANAGER").weak().strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("RUST EDITION  •  CORE").color(ACCENT).small());
                });
            });
        });
        egui::SidePanel::left("nav").exact_width(176.0).frame(egui::Frame::none().fill(PANEL).inner_margin(14.0)).show(ctx, |ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new("WORKSPACE").small().weak());
            ui.add_space(8.0);
            if ui.selectable_label(self.page == Page::Flags, "⚑  FastFlags").clicked() { self.page = Page::Flags; }
            if ui.selectable_label(self.page == Page::Presets, "▤  Presets").clicked() { self.page = Page::Presets; }
            ui.add_space(24.0);
            ui.label(egui::RichText::new("STORAGE").small().weak());
            ui.label(egui::RichText::new("~/.FFlagManager").small().color(ACCENT));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Live memory editing is intentionally not included in this first Rust core port.").small().weak());
        });
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::none().fill(PANEL).inner_margin(10.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("●").color(ACCENT));
                ui.label(egui::RichText::new(&self.status).small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{} flags  •  {} presets", self.store.flags.len(), self.store.presets.len())).small().weak());
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::none().inner_margin(22.0)).show(ctx, |ui| {
            match self.page {
                Page::Flags => {
                    ui.heading("FastFlag Manager");
                    ui.label(egui::RichText::new("Manage local flag values and export a Roblox-compatible JSON file.").weak());
                    ui.add_space(16.0);
                    egui::Frame::group(ui.style()).fill(PANEL).rounding(10.0).inner_margin(14.0).show(ui, |ui| {
                        ui.label(egui::RichText::new("ADD FLAG").color(ACCENT).strong().small());
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("Flag name (e.g. DFIntTaskSchedulerTargetFps)").desired_width(330.0));
                            ui.add(egui::TextEdit::singleline(&mut self.new_value).hint_text("Value").desired_width(140.0));
                            if ui.button("＋ Add").clicked() { self.add_flag(); }
                        });
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search flags...").desired_width(260.0));
                        if ui.button("Import").clicked() { self.import_flags(); }
                        if ui.button("Export JSON").clicked() { self.export_flags(); }
                        if ui.button("Save").clicked() { self.store.save_flags(); self.status = "Saved".into(); }
                    });
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let query = self.search.to_lowercase();
                        let mut changed = false;
                        let mut remove: Option<usize> = None;
                        for (i, flag) in self.store.flags.iter_mut().enumerate() {
                            if !flag.name.to_lowercase().contains(&query) { continue; }
                            egui::Frame::group(ui.style()).fill(PANEL).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    changed |= ui.checkbox(&mut flag.enabled, "").changed();
                                    ui.add(egui::TextEdit::singleline(&mut flag.name).desired_width(370.0));
                                    ui.add(egui::TextEdit::singleline(&mut flag.value).desired_width(180.0));
                                    if ui.small_button("✕").clicked() { remove = Some(i); }
                                });
                            });
                            ui.add_space(4.0);
                        }
                        if let Some(i) = remove { self.store.flags.remove(i); changed = true; }
                        if changed { self.store.save_flags(); }
                    });
                }
                Page::Presets => {
                    ui.heading("Preset Library");
                    ui.label(egui::RichText::new("Save, load, import and export collections of FastFlags.").weak());
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui.button("＋ Save current flags as preset").clicked() {
                            let name = format!("Preset {}", self.store.presets.len()+1);
                            self.store.presets.push(Preset::new(name, self.store.flags.clone()));
                            self.store.save_presets(); self.status = "Preset saved".into();
                        }
                        if ui.button("Import preset").clicked() {
                            if let Some(path) = rfd::FileDialog::new().add_filter("JSON / TXT", &["json","txt"]).pick_file() {
                                match std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|s| manager::parse_flags(&s).map_err(anyhow::Error::from)) {
                                    Ok(flags) => { self.store.presets.push(Preset::new(path.file_stem().unwrap_or_default().to_string_lossy().to_string(), flags)); self.store.save_presets(); self.status = "Preset imported".into(); }
                                    Err(e) => self.status = format!("Import failed: {e}"),
                                }
                            }
                        }
                    });
                    ui.add_space(10.0);
                    let mut delete: Option<usize> = None;
                    let mut load: Option<usize> = None;
                    for (i, preset) in self.store.presets.iter().enumerate() {
                        egui::Frame::group(ui.style()).fill(PANEL).rounding(9.0).inner_margin(12.0).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("●").color(ACCENT));
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(&preset.name).strong());
                                    ui.label(egui::RichText::new(format!("{} flags", preset.flags.len())).small().weak());
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Delete").clicked() { delete = Some(i); }
                                    if ui.button("Load").clicked() { load = Some(i); }
                                });
                            });
                        });
                        ui.add_space(5.0);
                    }
                    if let Some(i) = load {
                        let flags = self.store.presets[i].flags.clone();
                        let name = self.store.presets[i].name.clone();
                        self.store.flags = flags;
                        self.store.save_flags();
                        self.status = format!("Loaded preset: {}", name);
                    }
                    if let Some(i) = delete { self.store.presets.remove(i); self.store.save_presets(); self.status = "Preset deleted".into(); }
                }
            }
        });
    }
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([980.0, 680.0]).with_min_inner_size([760.0, 520.0]).with_title("FFM Rust Core"),
        ..Default::default()
    };
    eframe::run_native("FFM Rust Core", options, Box::new(|_cc| Ok(Box::new(FfmApp::new()))))
}
