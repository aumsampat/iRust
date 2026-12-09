#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Local;
use eframe::egui::{self, Color32, Pos2, RichText, Rounding, Stroke, Vec2};
use irust_shell::win_utils::{
    focus_window, launch_sibling_exe, list_open_windows, open_with_default, screen_size,
    set_taskbar_visible, WindowEntry,
};
use std::time::{Duration, Instant};
use sysinfo::System;

fn main() -> eframe::Result {
    let (sw, sh) = screen_size();
    let dock_w = 940.0_f32.min(sw - 40.0);
    let dock_h = 62.0;
    let x = (sw - dock_w) * 0.5;
    let y = sh - dock_h - 14.0;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("iRustDock")
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true)
            .with_inner_size([dock_w, dock_h])
            .with_position(Pos2::new(x, y))
            .with_resizable(false),
        ..Default::default()
    };

    eframe::run_native(
        "iRustDock",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(DockApp::new()))
        }),
    )
}

struct DockApp {
    hide_stock_taskbar: bool,
    sys: System,
    last_refresh: Instant,
    windows: Vec<WindowEntry>,
}

impl DockApp {
    fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        Self {
            hide_stock_taskbar: false,
            sys,
            last_refresh: Instant::now(),
            windows: list_open_windows(),
        }
    }
}

impl Drop for DockApp {
    fn drop(&mut self) {
        if self.hide_stock_taskbar {
            set_taskbar_visible(true);
        }
    }
}

impl eframe::App for DockApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(800));
        if self.last_refresh.elapsed() >= Duration::from_secs(2) {
            self.sys.refresh_cpu_all();
            self.sys.refresh_memory();
            self.windows = list_open_windows();
            self.last_refresh = Instant::now();
        }

        let frame = egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(18, 20, 26, 232))
            .rounding(Rounding::same(22.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)))
            .inner_margin(egui::Margin::symmetric(14.0, 8.0));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let pins = [
                    ("Search", "irust-search", Color32::from_rgb(10, 132, 255)),
                    ("Files", "irust-files", Color32::from_rgb(48, 209, 88)),
                    ("Rocky", "irust-buddy", Color32::from_rgb(255, 214, 10)),
                    ("Tasks", "irust-taskmgr", Color32::from_rgb(255, 159, 10)),
                    ("Control", "irust-control", Color32::from_rgb(175, 82, 222)),
                ];

                for (label, bin, col) in pins {
                    let fg = if bin == "irust-buddy" { Color32::BLACK } else { Color32::WHITE };
                    let btn = egui::Button::new(RichText::new(label).size(13.0).strong().color(fg))
                        .fill(col)
                        .rounding(Rounding::same(14.0))
                        .min_size(Vec2::new(62.0, 36.0));
                    if ui.add(btn).clicked() {
                        launch_sibling_exe(bin);
                    }
                }

                if ui
                    .add(
                        egui::Button::new(RichText::new("Term").size(13.0).color(Color32::WHITE))
                            .fill(Color32::from_rgb(44, 44, 52))
                            .rounding(Rounding::same(14.0))
                            .min_size(Vec2::new(52.0, 36.0)),
                    )
                    .clicked()
                {
                    open_with_default("wt.exe");
                }

                ui.separator();

                for win in self.windows.iter().take(4) {
                    let short: String = win.title.chars().take(13).collect();
                    let pill = egui::Button::new(RichText::new(short).size(12.0).color(Color32::from_rgb(230, 234, 240)))
                        .fill(Color32::from_rgb(36, 38, 46))
                        .rounding(Rounding::same(12.0))
                        .min_size(Vec2::new(60.0, 32.0));
                    if ui.add(pill).on_hover_text(&win.title).clicked() {
                        focus_window(win.hwnd);
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("×").size(14.0).color(Color32::from_rgb(255, 69, 58)))
                                .fill(Color32::from_rgb(42, 32, 34))
                                .rounding(Rounding::same(12.0))
                                .min_size(Vec2::new(30.0, 30.0)),
                        )
                        .on_hover_text("Quit Dock (restores Windows taskbar)")
                        .clicked()
                    {
                        set_taskbar_visible(true);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }

                    let tb_lbl = if self.hide_stock_taskbar { "Show Bar" } else { "Hide Bar" };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tb_lbl).size(11.5).color(Color32::WHITE))
                                .fill(if self.hide_stock_taskbar {
                                    Color32::from_rgb(48, 209, 88)
                                } else {
                                    Color32::from_rgb(52, 54, 62)
                                })
                                .rounding(Rounding::same(12.0))
                                .min_size(Vec2::new(64.0, 30.0)),
                        )
                        .clicked()
                    {
                        self.hide_stock_taskbar = !self.hide_stock_taskbar;
                        set_taskbar_visible(!self.hide_stock_taskbar);
                    }

                    let cpu = self.sys.global_cpu_usage();
                    let ram = if self.sys.total_memory() > 0 {
                        (self.sys.used_memory() as f64 / self.sys.total_memory() as f64 * 100.0) as u32
                    } else {
                        0
                    };
                    let now = Local::now().format("%H:%M").to_string();
                    ui.label(
                        RichText::new(format!("{} | {:.0}% {}", now, cpu, ram))
                            .size(12.0)
                            .color(Color32::from_rgb(195, 200, 212)),
                    );
                });
            });
        });
    }
}
