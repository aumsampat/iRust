#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText, Rounding};
use std::time::{Duration, Instant};
use sysinfo::System;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("iRust Task Manager")
            .with_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "iRust Task Manager",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(TaskMgrApp::new()))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortCol {
    Cpu,
    Memory,
    Name,
}

struct TaskMgrApp {
    sys: System,
    last_refresh: Instant,
    filter: String,
    sort_col: SortCol,
    status: String,
}

impl TaskMgrApp {
    fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        Self {
            sys,
            last_refresh: Instant::now(),
            filter: String::new(),
            sort_col: SortCol::Memory,
            status: String::new(),
        }
    }
}

impl eframe::App for TaskMgrApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(1200));
        if self.last_refresh.elapsed() >= Duration::from_millis(1200) {
            self.sys.refresh_all();
            self.last_refresh = Instant::now();
        }

        let cpu = self.sys.global_cpu_usage();
        let used_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
        let total_gb = self.sys.total_memory() as f64 / 1_073_741_824.0;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("iRust Task Manager").size(22.0).strong().color(Color32::WHITE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("CPU: {:.1}%   |   RAM: {:.1} / {:.1} GB", cpu, used_gb, total_gb))
                            .size(14.0)
                            .strong()
                            .color(Color32::from_rgb(48, 209, 88)),
                    );
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("Filter processes (e.g. copilot, edge, widget, chrome)...")
                        .desired_width(320.0),
                );
                ui.label("Sort:");
                for (col, lbl) in [
                    (SortCol::Memory, "Memory"),
                    (SortCol::Cpu, "CPU"),
                    (SortCol::Name, "Name"),
                ] {
                    if ui.selectable_label(self.sort_col == col, lbl).clicked() {
                        self.sort_col = col;
                    }
                }
                if !self.status.is_empty() {
                    ui.label(RichText::new(&self.status).color(Color32::from_rgb(255, 159, 10)));
                }
            });

            ui.separator();

            let q = self.filter.to_lowercase();
            let mut procs: Vec<_> = self
                .sys
                .processes()
                .iter()
                .map(|(pid, p)| {
                    (
                        *pid,
                        p.name().to_string_lossy().to_string(),
                        p.cpu_usage(),
                        p.memory(),
                    )
                })
                .filter(|(_, name, _, _)| q.is_empty() || name.to_lowercase().contains(&q))
                .collect();

            match self.sort_col {
                SortCol::Memory => procs.sort_by(|a, b| b.3.cmp(&a.3)),
                SortCol::Cpu => procs.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)),
                SortCol::Name => procs.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase())),
            }

            let mut kill_pid: Option<(sysinfo::Pid, String)> = None;

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (pid, name, pcpu, pmem) in procs.into_iter().take(120) {
                    let mb = pmem as f64 / (1024.0 * 1024.0);
                    egui::Frame::none()
                        .fill(Color32::from_rgb(26, 28, 34))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&name).strong().color(Color32::WHITE));
                                ui.label(RichText::new(format!("PID {}", pid)).size(11.5).color(Color32::from_rgb(140, 145, 155)));

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("End Task").size(11.5).color(Color32::WHITE))
                                                .fill(Color32::from_rgb(210, 55, 50))
                                                .rounding(Rounding::same(6.0)),
                                        )
                                        .clicked()
                                    {
                                        kill_pid = Some((pid, name.clone()));
                                    }
                                    ui.add_space(10.0);
                                    ui.label(RichText::new(format!("{:.1} MB", mb)).monospace().size(12.5).color(Color32::from_rgb(100, 210, 255)));
                                    ui.add_space(12.0);
                                    ui.label(RichText::new(format!("{:.1}%", pcpu)).monospace().size(12.5).color(Color32::from_rgb(255, 159, 10)));
                                });
                            });
                        });
                    ui.add_space(3.0);
                }
            });

            if let Some((pid, name)) = kill_pid {
                if let Some(proc_obj) = self.sys.process(pid) {
                    if proc_obj.kill() {
                        self.status = format!("Ended {} ({})", name, pid);
                    } else {
                        self.status = format!("Access denied for {} (run as Admin)", name);
                    }
                }
            }
        });
    }
}
