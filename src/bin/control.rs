#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText, Rounding, Vec2};
use irust_shell::win_utils::{launch_sibling_exe, set_taskbar_visible};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("iRustShell Control & Revert")
            .with_inner_size([660.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "iRustShell Control",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(ControlApp::new()))
        }),
    )
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct RegBackup {
    // Key = "subkey|value_name", Value = Some(previous_u32) or None (did not exist)
    entries: BTreeMap<String, Option<u32>>,
    startup_added: bool,
}

struct ControlApp {
    debloat_copilot: bool,
    debloat_widgets: bool,
    debloat_bing_search: bool,
    debloat_recall: bool,
    debloat_ads: bool,
    add_dock_startup: bool,
    hide_taskbar_now: bool,
    status_log: Vec<String>,
}

impl ControlApp {
    fn new() -> Self {
        Self {
            debloat_copilot: true,
            debloat_widgets: true,
            debloat_bing_search: true,
            debloat_recall: true,
            debloat_ads: true,
            add_dock_startup: false,
            hide_taskbar_now: false,
            status_log: vec![
                "Ready. Try any tool without modifying Windows, or apply reversible debloats below."
                    .to_string(),
            ],
        }
    }

    fn backup_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("iRustShell");
        let _ = std::fs::create_dir_all(&dir);
        dir.join("backup_state.json")
    }

    fn load_backup() -> RegBackup {
        std::fs::read_to_string(Self::backup_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_backup(b: &RegBackup) {
        if let Ok(json) = serde_json::to_string_pretty(b) {
            let _ = std::fs::write(Self::backup_path(), json);
        }
    }

    fn tweaks(&self) -> Vec<(bool, &'static str, &'static str, u32)> {
        vec![
            (
                self.debloat_copilot,
                r"Software\Policies\Microsoft\Windows\WindowsCopilot",
                "TurnOffWindowsCopilot",
                1,
            ),
            (
                self.debloat_copilot,
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                "ShowCopilotButton",
                0,
            ),
            (
                self.debloat_widgets,
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                "TaskbarDa",
                0,
            ),
            (
                self.debloat_bing_search,
                r"Software\Policies\Microsoft\Windows\Explorer",
                "DisableSearchBoxSuggestions",
                1,
            ),
            (
                self.debloat_bing_search,
                r"Software\Microsoft\Windows\CurrentVersion\Search",
                "BingSearchEnabled",
                0,
            ),
            (
                self.debloat_recall,
                r"Software\Policies\Microsoft\Windows\WindowsAI",
                "DisableAIDataAnalysis",
                1,
            ),
            (
                self.debloat_ads,
                r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                "SubscribedContent-338388Enabled",
                0,
            ),
            (
                self.debloat_ads,
                r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                "SubscribedContent-338389Enabled",
                0,
            ),
            (
                self.debloat_ads,
                r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                "SubscribedContent-353698Enabled",
                0,
            ),
        ]
    }

    #[cfg(windows)]
    fn apply_selected(&mut self) {
        use winreg::enums::*;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut backup = Self::load_backup();
        let mut applied = 0;

        for (enabled, subkey, name, target_val) in self.tweaks() {
            if !enabled {
                continue;
            }
            let map_key = format!("{}|{}", subkey, name);
            if !backup.entries.contains_key(&map_key) {
                let prev: Option<u32> = hkcu
                    .open_subkey_with_flags(subkey, KEY_READ)
                    .ok()
                    .and_then(|k| k.get_value(name).ok());
                backup.entries.insert(map_key, prev);
            }
            if let Ok((key, _)) = hkcu.create_subkey(subkey) {
                if key.set_value(name, &target_val).is_ok() {
                    applied += 1;
                }
            }
        }

        if self.add_dock_startup {
            if let Ok(dock_exe) = std::env::current_exe().map(|p| {
                p.parent()
                    .unwrap_or(p.as_path())
                    .join("irust-dock.exe")
                    .display()
                    .to_string()
            }) {
                if let Ok((run_key, _)) =
                    hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
                {
                    if run_key.set_value("iRustDock", &dock_exe).is_ok() {
                        backup.startup_added = true;
                        self.status_log.push("Added iRustDock to Windows Startup.".to_string());
                    }
                }
            }
        }

        Self::save_backup(&backup);
        set_taskbar_visible(!self.hide_taskbar_now);

        self.status_log.push(format!(
            "Applied {} registry tweaks (original values backed up to APPDATA\\iRustShell\\backup_state.json).",
            applied
        ));
    }

    #[cfg(not(windows))]
    fn apply_selected(&mut self) {
        self.status_log
            .push("Registry tweaks only run on Windows 10/11.".to_string());
    }

    #[cfg(windows)]
    fn revert_all(&mut self) {
        use winreg::enums::*;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let backup = Self::load_backup();
        let mut restored = 0;

        for (map_key, prev_val) in &backup.entries {
            if let Some((subkey, name)) = map_key.split_once('|') {
                if let Ok(key) = hkcu.open_subkey_with_flags(subkey, KEY_WRITE) {
                    match prev_val {
                        Some(v) => {
                            if key.set_value(name, v).is_ok() {
                                restored += 1;
                            }
                        }
                        None => {
                            if key.delete_value(name).is_ok() {
                                restored += 1;
                            }
                        }
                    }
                }
            }
        }

        if let Ok(run_key) = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_WRITE,
        ) {
            let _ = run_key.delete_value("iRustDock");
        }

        set_taskbar_visible(true);
        let _ = std::fs::remove_file(Self::backup_path());

        self.hide_taskbar_now = false;
        self.add_dock_startup = false;
        self.status_log.push(format!(
            "Reverted {} registry settings, restored Windows taskbar, and removed startup entry.",
            restored
        ));
    }

    #[cfg(not(windows))]
    fn revert_all(&mut self) {
        set_taskbar_visible(true);
        self.status_log
            .push("Revert only applies on Windows 10/11.".to_string());
    }

    fn create_restore_point(&mut self) {
        #[cfg(windows)]
        {
            let res = std::process::Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    "Checkpoint-Computer -Description 'Before iRustShell' -RestorePointType 'MODIFY_SETTINGS'",
                ])
                .spawn();
            match res {
                Ok(_) => self
                    .status_log
                    .push("Triggered Windows System Restore Point creation (requires Admin).".to_string()),
                Err(e) => self
                    .status_log
                    .push(format!("Restore point trigger failed: {}", e)),
            }
        }
        #[cfg(not(windows))]
        {
            self.status_log
                .push("System Restore Points are Windows-only.".to_string());
        }
    }
}

impl eframe::App for ControlApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(
                RichText::new("iRustShell — Control & Revert Hub")
                    .size(23.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.label(
                RichText::new("Fast, lightweight Rust shell tools for Windows 11 — zero Electron, zero bloat, 100% reversible.")
                    .size(13.0)
                    .color(Color32::from_rgb(165, 170, 180)),
            );
            ui.add_space(12.0);

            // Section 1: Launch Ecosystem Tools
            egui::Frame::none()
                .fill(Color32::from_rgb(26, 28, 34))
                .rounding(Rounding::same(14.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("ECOSYSTEM TOOLS (TRY PORTABLE)").size(11.5).strong().color(Color32::from_rgb(100, 210, 255)));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        for (lbl, bin, col) in [
                            ("Launch Dock", "irust-dock", Color32::from_rgb(10, 132, 255)),
                            ("iRust Files", "irust-files", Color32::from_rgb(48, 209, 88)),
                            ("Spotlight Search", "irust-search", Color32::from_rgb(94, 92, 230)),
                            ("Task Manager", "irust-taskmgr", Color32::from_rgb(255, 159, 10)),
                        ] {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(lbl).color(Color32::WHITE).strong())
                                        .fill(col)
                                        .rounding(Rounding::same(10.0))
                                        .min_size(Vec2::new(130.0, 34.0)),
                                )
                                .clicked()
                            {
                                launch_sibling_exe(bin);
                            }
                        }
                    });
                });

            ui.add_space(10.0);

            // Section 2: Reversible Debloat Options
            egui::Frame::none()
                .fill(Color32::from_rgb(26, 28, 34))
                .rounding(Rounding::same(14.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("WINDOWS 11 DEBLOAT (BACKED UP & REVERSIBLE)").size(11.5).strong().color(Color32::from_rgb(255, 159, 10)));
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.debloat_copilot, "Disable Windows Copilot & Copilot Taskbar Button");
                    ui.checkbox(&mut self.debloat_widgets, "Disable Taskbar Widgets / News & Interests");
                    ui.checkbox(&mut self.debloat_bing_search, "Disable Bing Web Search & Suggestions in Start Menu");
                    ui.checkbox(&mut self.debloat_recall, "Disable Windows Recall / AI Data Snapshots");
                    ui.checkbox(&mut self.debloat_ads, "Disable Start Menu & Lock Screen Suggested Ads");
                    ui.separator();
                    ui.checkbox(&mut self.add_dock_startup, "Launch iRustDock automatically on Windows sign-in");
                    ui.checkbox(&mut self.hide_taskbar_now, "Hide stock Windows taskbar (keep Explorer alive for apps)");
                });

            ui.add_space(12.0);

            // Section 3: Apply & Revert Action Bar
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Apply Selected Tweaks").size(14.0).strong().color(Color32::BLACK))
                            .fill(Color32::from_rgb(48, 209, 88))
                            .rounding(Rounding::same(12.0))
                            .min_size(Vec2::new(190.0, 40.0)),
                    )
                    .clicked()
                {
                    self.apply_selected();
                }

                if ui
                    .add(
                        egui::Button::new(RichText::new("Revert Everything to Stock Windows").size(14.0).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(255, 69, 58))
                            .rounding(Rounding::same(12.0))
                            .min_size(Vec2::new(260.0, 40.0)),
                    )
                    .clicked()
                {
                    self.revert_all();
                }

                if ui
                    .add(
                        egui::Button::new(RichText::new("Restore Point").size(13.0).color(Color32::WHITE))
                            .fill(Color32::from_rgb(58, 58, 66))
                            .rounding(Rounding::same(12.0))
                            .min_size(Vec2::new(120.0, 40.0)),
                    )
                    .clicked()
                {
                    self.create_restore_point();
                }
            });

            ui.add_space(12.0);

            // Log output
            egui::Frame::none()
                .fill(Color32::from_rgb(16, 18, 22))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().stick_to_bottom(true).max_height(130.0).show(ui, |ui| {
                        for line in &self.status_log {
                            ui.label(RichText::new(line).monospace().size(12.0).color(Color32::from_rgb(200, 210, 220)));
                        }
                    });
                });
        });
    }
}
