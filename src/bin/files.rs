#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText, Rounding, Vec2};
use irust_shell::win_utils::open_with_default;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("iRust Files")
            .with_inner_size([960.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "iRust Files",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(FilesApp::new()))
        }),
    )
}

#[derive(Clone)]
struct FileEntry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    modified_secs: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Name,
    Size,
    Modified,
}

struct TabState {
    cwd: PathBuf,
    entries: Vec<FileEntry>,
    selected: Option<PathBuf>,
    error: Option<String>,
}

impl TabState {
    fn new(path: PathBuf) -> Self {
        let mut t = Self {
            cwd: path,
            entries: Vec::new(),
            selected: None,
            error: None,
        };
        t.refresh(SortBy::Name);
        t
    }

    fn refresh(&mut self, sort: SortBy) {
        self.entries.clear();
        self.error = None;
        match fs::read_dir(&self.cwd) {
            Ok(rd) => {
                for item in rd.flatten() {
                    let path = item.path();
                    let name = item.file_name().to_string_lossy().to_string();
                    let meta = item.metadata().ok();
                    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                    let size = if is_dir {
                        0
                    } else {
                        meta.as_ref().map(|m| m.len()).unwrap_or(0)
                    };
                    let modified_secs = meta
                        .as_ref()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    self.entries.push(FileEntry {
                        name,
                        path,
                        is_dir,
                        size,
                        modified_secs,
                    });
                }
                self.entries.sort_by(|a, b| {
                    b.is_dir.cmp(&a.is_dir).then_with(|| match sort {
                        SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                        SortBy::Size => b.size.cmp(&a.size),
                        SortBy::Modified => b.modified_secs.cmp(&a.modified_secs),
                    })
                });
            }
            Err(e) => {
                self.error = Some(format!("Cannot open folder: {}", e));
            }
        }
    }
}

struct FilesApp {
    tabs: Vec<TabState>,
    active_tab: usize,
    filter: String,
    sort_by: SortBy,
    new_folder_name: String,
    show_new_folder: bool,
    status_msg: String,
}

impl FilesApp {
    fn new() -> Self {
        let start = user_home().unwrap_or_else(|| PathBuf::from("C:\\"));
        Self {
            tabs: vec![TabState::new(start)],
            active_tab: 0,
            filter: String::new(),
            sort_by: SortBy::Name,
            new_folder_name: String::new(),
            show_new_folder: false,
            status_msg: String::new(),
        }
    }
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

fn calc_dir_size(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(rd) = fs::read_dir(path) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += calc_dir_size(&p);
            } else if let Ok(m) = entry.metadata() {
                total += m.len();
            }
        }
    }
    total
}

impl eframe::App for FilesApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let sort = self.sort_by;

        // Sidebar
        egui::SidePanel::left("sidebar")
            .default_width(185.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Locations").size(13.0).strong().color(Color32::from_rgb(160, 165, 175)));
                ui.add_space(6.0);

                let mut places: Vec<(&str, PathBuf)> = Vec::new();
                if let Some(home) = user_home() {
                    places.push(("Home", home.clone()));
                    places.push(("Desktop", home.join("Desktop")));
                    places.push(("Downloads", home.join("Downloads")));
                    places.push(("Documents", home.join("Documents")));
                    places.push(("Pictures", home.join("Pictures")));
                }
                for drive in ["C:\\", "D:\\", "E:\\"] {
                    let p = PathBuf::from(drive);
                    if p.exists() {
                        places.push((drive, p));
                    }
                }

                for (label, p) in places {
                    if p.exists() {
                        let active = self.tabs.get(self.active_tab).map(|t| t.cwd == p).unwrap_or(false);
                        if ui
                            .selectable_label(active, RichText::new(label).size(14.0))
                            .clicked()
                        {
                            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                tab.cwd = p;
                                tab.refresh(sort);
                            }
                        }
                    }
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            // Tab Bar
            ui.horizontal(|ui| {
                let mut close_idx = None;
                for (i, tab) in self.tabs.iter().enumerate() {
                    let title = tab
                        .cwd
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| tab.cwd.display().to_string());
                    let active = i == self.active_tab;
                    let fill = if active {
                        Color32::from_rgb(10, 132, 255)
                    } else {
                        Color32::from_rgb(38, 40, 48)
                    };
                    if ui
                        .add(egui::Button::new(RichText::new(title).color(Color32::WHITE)).fill(fill).rounding(Rounding::same(10.0)))
                        .clicked()
                    {
                        self.active_tab = i;
                    }
                    if self.tabs.len() > 1 && ui.small_button("×").clicked() {
                        close_idx = Some(i);
                    }
                }
                if let Some(idx) = close_idx {
                    self.tabs.remove(idx);
                    if self.active_tab >= self.tabs.len() {
                        self.active_tab = self.tabs.len().saturating_sub(1);
                    }
                }
                if ui.button("+ Tab").clicked() {
                    let cur = self.tabs[self.active_tab].cwd.clone();
                    self.tabs.push(TabState::new(cur));
                    self.active_tab = self.tabs.len() - 1;
                }
            });

            ui.add_space(6.0);

            // Navigation & Action Toolbar
            let mut nav_target: Option<PathBuf> = None;
            let mut do_refresh = false;
            let cwd_str = self.tabs[self.active_tab].cwd.display().to_string();

            ui.horizontal(|ui| {
                if ui.button("Up").clicked() {
                    if let Some(parent) = self.tabs[self.active_tab].cwd.parent() {
                        nav_target = Some(parent.to_path_buf());
                    }
                }
                if ui.button("Refresh").clicked() {
                    do_refresh = true;
                }
                ui.label(RichText::new(&cwd_str).monospace().size(13.0).color(Color32::from_rgb(190, 200, 215)));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Terminal").clicked() {
                        #[cfg(windows)]
                        let _ = std::process::Command::new("cmd")
                            .args(["/C", "start", "cmd", "/K", &format!("cd /d \"{}\"", cwd_str)])
                            .spawn();
                    }
                    if ui.button("+ Folder").clicked() {
                        self.show_new_folder = !self.show_new_folder;
                    }
                });
            });

            if self.show_new_folder {
                ui.horizontal(|ui| {
                    ui.label("Folder name:");
                    ui.text_edit_singleline(&mut self.new_folder_name);
                    if ui.button("Create").clicked() && !self.new_folder_name.trim().is_empty() {
                        let new_dir = self.tabs[self.active_tab].cwd.join(self.new_folder_name.trim());
                        let _ = fs::create_dir_all(new_dir);
                        self.new_folder_name.clear();
                        self.show_new_folder = false;
                        do_refresh = true;
                    }
                });
            }

            // Filter & Sort row
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("Filter current folder...")
                        .desired_width(240.0),
                );
                ui.label("Sort:");
                for (s, lbl) in [(SortBy::Name, "Name"), (SortBy::Size, "Size"), (SortBy::Modified, "Date")] {
                    if ui.selectable_label(self.sort_by == s, lbl).clicked() {
                        self.sort_by = s;
                        do_refresh = true;
                    }
                }
                if !self.status_msg.is_empty() {
                    ui.label(RichText::new(&self.status_msg).color(Color32::from_rgb(48, 209, 88)));
                }
            });

            ui.separator();

            if let Some(err) = &self.tabs[self.active_tab].error {
                ui.label(RichText::new(err).color(Color32::from_rgb(255, 69, 58)));
            }

            let filter_low = self.filter.to_lowercase();
            let mut open_file: Option<String> = None;
            let mut delete_target: Option<PathBuf> = None;
            let mut size_target: Option<PathBuf> = None;

            let entries = self.tabs[self.active_tab].entries.clone();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for entry in entries {
                    if !filter_low.is_empty() && !entry.name.to_lowercase().contains(&filter_low) {
                        continue;
                    }
                    let is_sel = self.tabs[self.active_tab].selected.as_ref() == Some(&entry.path);
                    let badge = if entry.is_dir { "[DIR]" } else { "     " };
                    let size_str = if entry.is_dir { "--".to_string() } else { format_size(entry.size) };

                    ui.horizontal(|ui| {
                        let resp = ui.selectable_label(
                            is_sel,
                            RichText::new(format!("{}  {}", badge, entry.name))
                                .color(if entry.is_dir { Color32::from_rgb(100, 210, 255) } else { Color32::WHITE }),
                        );
                        if resp.clicked() {
                            self.tabs[self.active_tab].selected = Some(entry.path.clone());
                        }
                        if resp.double_clicked() {
                            if entry.is_dir {
                                nav_target = Some(entry.path.clone());
                            } else {
                                open_file = Some(entry.path.display().to_string());
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Del").clicked() {
                                delete_target = Some(entry.path.clone());
                            }
                            if entry.is_dir && ui.small_button("Size").clicked() {
                                size_target = Some(entry.path.clone());
                            }
                            ui.add_space(10.0);
                            ui.label(RichText::new(size_str).monospace().size(12.0).color(Color32::from_rgb(150, 155, 165)));
                        });
                    });
                }
            });

            if let Some(p) = nav_target {
                self.tabs[self.active_tab].cwd = p;
                self.tabs[self.active_tab].refresh(self.sort_by);
            } else if do_refresh {
                self.tabs[self.active_tab].refresh(self.sort_by);
            }
            if let Some(f) = open_file {
                open_with_default(&f);
            }
            if let Some(d) = delete_target {
                let res = if d.is_dir() { fs::remove_dir_all(&d) } else { fs::remove_file(&d) };
                self.status_msg = match res {
                    Ok(_) => format!("Deleted {}", d.file_name().unwrap_or_default().to_string_lossy()),
                    Err(e) => format!("Delete failed: {}", e),
                };
                self.tabs[self.active_tab].refresh(self.sort_by);
            }
            if let Some(s) = size_target {
                let bytes = calc_dir_size(&s);
                self.status_msg = format!(
                    "{}: {}",
                    s.file_name().unwrap_or_default().to_string_lossy(),
                    format_size(bytes)
                );
            }
        });
    }
}
