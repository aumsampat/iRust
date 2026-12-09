#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, Pos2, RichText, Rounding, Stroke};
use irust_shell::win_utils::{open_with_default, screen_size};
use std::fs;
use std::path::{Path, PathBuf};

fn main() -> eframe::Result {
    let (sw, sh) = screen_size();
    let w = 620.0;
    let h = 420.0;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("iRust Search")
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true)
            .with_inner_size([w, h])
            .with_position(Pos2::new((sw - w) * 0.5, sh * 0.22)),
        ..Default::default()
    };

    eframe::run_native(
        "iRust Search",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(SearchApp::new()))
        }),
    )
}

#[derive(Clone)]
struct IndexItem {
    name: String,
    kind: &'static str,
    path: String,
}

struct SearchApp {
    query: String,
    index: Vec<IndexItem>,
    selected: usize,
    first_frame: bool,
}

impl SearchApp {
    fn new() -> Self {
        let mut index = Vec::new();

        // Index Start Menu apps
        let mut roots: Vec<(&'static str, PathBuf)> = vec![
            ("App", PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs")),
        ];
        if let Some(appdata) = std::env::var_os("APPDATA") {
            roots.push(("App", PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs")));
        }
        if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            roots.push(("File", home.join("Desktop")));
            roots.push(("File", home.join("Downloads")));
            roots.push(("File", home.join("Documents")));
        }

        for (kind, root) in roots {
            if root.exists() {
                walk_limit(&root, kind, 3, &mut index, 1500);
            }
        }

        // Built-in Windows tools
        for (name, cmd) in [
            ("Task Manager (Windows)", "taskmgr.exe"),
            ("Control Panel", "control.exe"),
            ("Windows Terminal", "wt.exe"),
            ("Command Prompt", "cmd.exe"),
            ("Device Manager", "devmgmt.msc"),
            ("Registry Editor", "regedit.exe"),
        ] {
            index.push(IndexItem {
                name: name.to_string(),
                kind: "System",
                path: cmd.to_string(),
            });
        }

        Self {
            query: String::new(),
            index,
            selected: 0,
            first_frame: true,
        }
    }
}

fn walk_limit(dir: &Path, kind: &'static str, depth: usize, out: &mut Vec<IndexItem>, max_items: usize) {
    if depth == 0 || out.len() >= max_items {
        return;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            if out.len() >= max_items {
                break;
            }
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                walk_limit(&p, kind, depth - 1, out, max_items);
            } else {
                let clean_name = name.trim_end_matches(".lnk").to_string();
                out.push(IndexItem {
                    name: clean_name,
                    kind,
                    path: p.display().to_string(),
                });
            }
        }
    }
}

fn eval_simple_math(expr: &str) -> Option<f64> {
    let s = expr.trim().trim_start_matches('=').trim();
    if s.is_empty() {
        return None;
    }
    for (op, func) in [
        ('+', (|a: f64, b: f64| a + b) as fn(f64, f64) -> f64),
        ('-', |a, b| a - b),
        ('*', |a, b| a * b),
        ('/', |a, b| if b == 0.0 { f64::NAN } else { a / b }),
    ] {
        if let Some(pos) = s.rfind(op) {
            if pos > 0 {
                if let (Ok(a), Ok(b)) = (s[..pos].trim().parse::<f64>(), s[pos + 1..].trim().parse::<f64>()) {
                    let res = func(a, b);
                    if !res.is_nan() {
                        return Some(res);
                    }
                }
            }
        }
    }
    None
}

impl eframe::App for SearchApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let frame = egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(20, 22, 28, 244))
            .rounding(Rounding::same(20.0))
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 42)))
            .inner_margin(egui::Margin::same(16.0));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let input_resp = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .font(egui::FontId::proportional(20.0))
                    .hint_text("Spotlight Search: apps, files, or math (e.g. 1250*0.18)...")
                    .desired_width(f32::INFINITY),
            );
            if self.first_frame {
                input_resp.request_focus();
                self.first_frame = false;
            }

            if let Some(val) = eval_simple_math(&self.query) {
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(Color32::from_rgb(30, 44, 62))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(format!("= {:.4}", val).trim_end_matches('0').trim_end_matches('.')).size(22.0).strong().color(Color32::WHITE));
                    });
            }

            ui.add_space(10.0);

            let q = self.query.to_lowercase();
            let matches: Vec<&IndexItem> = self
                .index
                .iter()
                .filter(|item| q.is_empty() || item.name.to_lowercase().contains(&q))
                .take(12)
                .collect();

            if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !matches.is_empty() {
                self.selected = (self.selected + 1).min(matches.len() - 1);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                self.selected = self.selected.saturating_sub(1);
            }
            if self.selected >= matches.len() {
                self.selected = 0;
            }

            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(item) = matches.get(self.selected) {
                    open_with_default(&item.path);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, item) in matches.iter().enumerate() {
                    let is_sel = i == self.selected;
                    let fill = if is_sel {
                        Color32::from_rgb(10, 132, 255)
                    } else {
                        Color32::TRANSPARENT
                    };
                    egui::Frame::none()
                        .fill(fill)
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(false, RichText::new(&item.name).size(15.0).color(Color32::WHITE))
                                    .clicked()
                                {
                                    open_with_default(&item.path);
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(item.kind).size(11.5).color(Color32::from_rgb(185, 190, 200)));
                                });
                            });
                        });
                }
            });
        });
    }
}
