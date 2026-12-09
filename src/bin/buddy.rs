#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, Pos2, RichText, Rounding, Stroke, Vec2};
use irust_shell::win_utils::{launch_sibling_exe, open_with_default, screen_size, set_taskbar_visible};
use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use sysinfo::System;

fn main() -> eframe::Result {
    let (sw, sh) = screen_size();
    let w = 400.0;
    let h = 520.0;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rocky — Offline iRust Assistant")
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true)
            .with_inner_size([w, h])
            .with_position(Pos2::new(sw - w - 24.0, sh - h - 92.0)),
        ..Default::default()
    };

    eframe::run_native(
        "iRust Buddy",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(BuddyApp::new()))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AvatarMode {
    RockyDog,
    HermesOrb,
    Minimal,
}

enum BgMsg {
    Reply(String, Vec<(String, String)>),
    VoiceText(String),
    VoiceError(String),
}

struct BuddyApp {
    avatar: AvatarMode,
    input: String,
    model_name: String,
    speech_bubble: String,
    found_files: Vec<(String, String)>,
    busy_thinking: bool,
    busy_listening: bool,
    start_time: Instant,
    rx: Option<Receiver<BgMsg>>,
    first_focus: bool,
}

impl BuddyApp {
    fn new() -> Self {
        let detected = detect_ollama_model().unwrap_or_else(|| "qwen2.5:7b".to_string());
        Self {
            avatar: AvatarMode::RockyDog,
            input: String::new(),
            model_name: detected,
            speech_bubble: "Woof! I'm Rocky (offline Hermes/Siri). Ask me to find files, open apps, check CPU/RAM, or chat via local Ollama.".to_string(),
            found_files: Vec::new(),
            busy_thinking: false,
            busy_listening: false,
            start_time: Instant::now(),
            rx: None,
            first_focus: true,
        }
    }

    fn handle_query(&mut self, raw: &str) {
        let q = raw.trim();
        if q.is_empty() {
            return;
        }
        let low = q.to_lowercase();
        self.found_files.clear();

        // 1. Fast deterministic local OS & file commands (zero latency, works even if Ollama is off)
        if low == "cpu" || low == "ram" || low == "status" || low.contains("system stats") {
            let mut sys = System::new_all();
            sys.refresh_all();
            let cpu = sys.global_cpu_usage();
            let used = sys.used_memory() as f64 / 1_073_741_824.0;
            let total = sys.total_memory() as f64 / 1_073_741_824.0;
            self.speech_bubble = format!(
                "System Status:\n• CPU: {:.1}%\n• RAM: {:.1} / {:.1} GB",
                cpu, used, total
            );
            return;
        }

        if low.contains("hide taskbar") {
            set_taskbar_visible(false);
            self.speech_bubble = "Hid the stock Windows taskbar.".to_string();
            return;
        }
        if low.contains("show taskbar") {
            set_taskbar_visible(true);
            self.speech_bubble = "Restored the Windows taskbar.".to_string();
            return;
        }

        if low.starts_with("open ") || low.starts_with("launch ") {
            let target = low
                .trim_start_matches("open ")
                .trim_start_matches("launch ")
                .trim();
            if target.contains("file") {
                launch_sibling_exe("irust-files");
                self.speech_bubble = "Opened iRust Files!".to_string();
                return;
            } else if target.contains("task") {
                launch_sibling_exe("irust-taskmgr");
                self.speech_bubble = "Opened iRust Task Manager!".to_string();
                return;
            } else if target.contains("search") || target.contains("spotlight") {
                launch_sibling_exe("irust-search");
                self.speech_bubble = "Opened Spotlight Search!".to_string();
                return;
            } else if target.contains("control") || target.contains("debloat") || target.contains("revert") {
                launch_sibling_exe("irust-control");
                self.speech_bubble = "Opened iRustShell Control Hub!".to_string();
                return;
            } else if target.contains("terminal") || target == "cmd" || target == "wt" {
                open_with_default("wt.exe");
                self.speech_bubble = "Launched Terminal!".to_string();
                return;
            } else if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
                let folder = match target {
                    "downloads" => Some(home.join("Downloads")),
                    "desktop" => Some(home.join("Desktop")),
                    "documents" => Some(home.join("Documents")),
                    "pictures" => Some(home.join("Pictures")),
                    _ => {
                        let p = PathBuf::from(target);
                        if p.exists() { Some(p) } else { None }
                    }
                };
                if let Some(dir) = folder {
                    open_with_default(&dir.display().to_string());
                    self.speech_bubble = format!("Opened {}!", dir.display());
                    return;
                }
            }
            open_with_default(target);
            self.speech_bubble = format!("Asked Windows to open '{}'.", target);
            return;
        }

        if low.starts_with("find ") || low.starts_with("search ") {
            let term = low
                .trim_start_matches("find ")
                .trim_start_matches("search ")
                .trim()
                .to_string();
            let results = find_local_files(&term, 10);
            if results.is_empty() {
                self.speech_bubble = format!("I sniffed Desktop, Downloads, and Documents for '{}' but found nothing.", term);
            } else {
                self.speech_bubble = format!("Found {} matching files for '{}':", results.len(), term);
                self.found_files = results;
            }
            return;
        }

        if low.starts_with("create folder ") || low.starts_with("mkdir ") {
            let name = q
                .split_once(' ')
                .map(|(_, r)| r)
                .unwrap_or("NewFolder")
                .trim_start_matches("folder ")
                .trim();
            if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
                let target = home.join("Desktop").join(name);
                match fs::create_dir_all(&target) {
                    Ok(_) => {
                        self.speech_bubble = format!("Created folder on Desktop: {}", name);
                        self.found_files.push((name.to_string(), target.display().to_string()));
                    }
                    Err(e) => self.speech_bubble = format!("Couldn't create folder: {}", e),
                }
                return;
            }
        }

        // 2. Otherwise query local Ollama (127.0.0.1:11434) in background thread
        self.busy_thinking = true;
        self.speech_bubble = format!("Thinking locally via Ollama ({})...", self.model_name);
        let prompt = q.to_string();
        let model = self.model_name.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let sys_prompt = "You are Rocky, a fast, helpful offline Windows desktop assistant (like Hermes/Siri). Keep answers concise (2-3 sentences). If the user wants to find files, include [FIND: keyword]. If they want to open a Windows app or folder, include [OPEN: target].";
            let full_prompt = format!("{}\n\nUser: {}\nRocky:", sys_prompt, prompt);
            match query_ollama(&model, &full_prompt) {
                Ok(ans) => {
                    let mut extra_files = Vec::new();
                    if let Some(start) = ans.find("[FIND:") {
                        if let Some(end) = ans[start..].find(']') {
                            let kw = ans[start + 6..start + end].trim();
                            extra_files = find_local_files(kw, 8);
                        }
                    }
                    if let Some(start) = ans.find("[OPEN:") {
                        if let Some(end) = ans[start..].find(']') {
                            let tgt = ans[start + 6..start + end].trim();
                            open_with_default(tgt);
                        }
                    }
                    let _ = tx.send(BgMsg::Reply(ans, extra_files));
                }
                Err(err) => {
                    let _ = tx.send(BgMsg::Reply(
                        format!(
                            "Offline command tip: try 'find <name>', 'open downloads', 'open files', 'cpu', or 'hide taskbar'.\n\n(Ollama at 127.0.0.1:11434 wasn't reachable: {})",
                            err
                        ),
                        Vec::new(),
                    ));
                }
            }
        });
    }

    fn start_voice_listen(&mut self) {
        if self.busy_listening {
            return;
        }
        self.busy_listening = true;
        self.speech_bubble = "Listening offline via Windows Speech Recognition... Speak now.".to_string();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            #[cfg(windows)]
            {
                let ps = r#"
Add-Type -AssemblyName System.Speech
$rec = New-Object System.Speech.Recognition.SpeechRecognitionEngine
$rec.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
$rec.SetInputToDefaultAudioDevice()
$res = $rec.Recognize([TimeSpan]::FromSeconds(6))
if ($res -ne $null) { Write-Output $res.Text }
"#;
                match std::process::Command::new("powershell")
                    .args(["-NoProfile", "-Command", ps])
                    .output()
                {
                    Ok(out) => {
                        let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if txt.is_empty() {
                            let _ = tx.send(BgMsg::VoiceError("Didn't catch any speech. Check your mic or type below.".to_string()));
                        } else {
                            let _ = tx.send(BgMsg::VoiceText(txt));
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(BgMsg::VoiceError(format!("Voice engine error: {}", e)));
                    }
                }
            }
            #[cfg(not(windows))]
            {
                let _ = tx.send(BgMsg::VoiceError("Offline Windows Speech Recognition requires Windows 10/11.".to_string()));
            }
        });
    }
}

fn find_local_files(term: &str, max_hits: usize) -> Vec<(String, String)> {
    let mut hits = Vec::new();
    let q = term.to_lowercase();
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for sub in ["Desktop", "Downloads", "Documents"] {
            walk_search(&home.join(sub), &q, 3, &mut hits, max_hits);
        }
    }
    hits
}

fn walk_search(dir: &Path, q: &str, depth: usize, out: &mut Vec<(String, String)>, max_hits: usize) {
    if depth == 0 || out.len() >= max_hits || !dir.exists() {
        return;
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            if out.len() >= max_hits {
                break;
            }
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.to_lowercase().contains(q) {
                out.push((name.clone(), p.display().to_string()));
            }
            if p.is_dir() {
                walk_search(&p, q, depth - 1, out, max_hits);
            }
        }
    }
}

fn detect_ollama_model() -> Option<String> {
    let mut stream = TcpStream::connect("127.0.0.1:11434").ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
    let req = "GET /api/tags HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nConnection: close\r\n\r\n";
    stream.write_all(req.as_bytes()).ok()?;
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    let body = resp.split("\r\n\r\n").nth(1)?;
    let v: Value = serde_json::from_str(body).ok()?;
    v["models"][0]["name"].as_str().map(|s| s.to_string())
}

fn query_ollama(model: &str, prompt: &str) -> Result<String, String> {
    let mut stream = TcpStream::connect("127.0.0.1:11434").map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let payload = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false
    })
    .to_string();
    let req = format!(
        "POST /api/generate HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        payload.len(),
        payload
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp).map_err(|e| e.to_string())?;
    let body = resp.split("\r\n\r\n").nth(1).unwrap_or("");
    let v: Value = serde_json::from_str(body).map_err(|e| format!("Invalid Ollama response: {}", e))?;
    v["response"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "Empty response from Ollama".to_string())
}

fn draw_rocky_dog(painter: &egui::Painter, center: Pos2, t: f32, happy: bool) {
    let tan = Color32::from_rgb(214, 158, 92);
    let dark_brown = Color32::from_rgb(122, 74, 38);
    let snout = Color32::from_rgb(242, 206, 158);

    // Wagging tail
    let wag = (t * if happy { 10.0 } else { 4.5 }).sin() * 12.0;
    painter.line_segment(
        [
            Pos2::new(center.x + 28.0, center.y + 22.0),
            Pos2::new(center.x + 48.0, center.y + 4.0 + wag),
        ],
        Stroke::new(6.0_f32, tan),
    );

    // Body
    painter.circle_filled(Pos2::new(center.x + 8.0, center.y + 24.0), 22.0, tan);

    // Floppy ears
    painter.circle_filled(Pos2::new(center.x - 24.0, center.y - 4.0), 11.0, dark_brown);
    painter.circle_filled(Pos2::new(center.x + 22.0, center.y - 4.0), 11.0, dark_brown);

    // Head
    painter.circle_filled(Pos2::new(center.x - 1.0, center.y - 6.0), 23.0, tan);

    // Snout
    painter.circle_filled(Pos2::new(center.x - 1.0, center.y + 4.0), 11.5, snout);

    // Eyes (blink every ~4s)
    let blinking = (t % 4.0) > 3.85;
    if blinking {
        painter.line_segment(
            [Pos2::new(center.x - 12.0, center.y - 11.0), Pos2::new(center.x - 6.0, center.y - 11.0)],
            Stroke::new(2.0_f32, Color32::BLACK),
        );
        painter.line_segment(
            [Pos2::new(center.x + 4.0, center.y - 11.0), Pos2::new(center.x + 10.0, center.y - 11.0)],
            Stroke::new(2.0_f32, Color32::BLACK),
        );
    } else {
        painter.circle_filled(Pos2::new(center.x - 9.0, center.y - 11.0), 3.3, Color32::BLACK);
        painter.circle_filled(Pos2::new(center.x + 7.0, center.y - 11.0), 3.3, Color32::BLACK);
        painter.circle_filled(Pos2::new(center.x - 10.0, center.y - 12.2), 1.1, Color32::WHITE);
        painter.circle_filled(Pos2::new(center.x + 6.0, center.y - 12.2), 1.1, Color32::WHITE);
    }

    // Nose & tongue
    painter.circle_filled(Pos2::new(center.x - 1.0, center.y + 1.0), 4.2, Color32::from_rgb(35, 25, 25));
    if happy {
        painter.circle_filled(Pos2::new(center.x - 1.0, center.y + 12.0), 4.0, Color32::from_rgb(255, 110, 125));
    }
}

fn draw_hermes_orb(painter: &egui::Painter, center: Pos2, t: f32, active: bool) {
    let pulse = 1.0 + (t * if active { 6.0 } else { 2.5 }).sin() * 0.10;
    painter.circle_filled(center, 34.0 * pulse, Color32::from_rgba_unmultiplied(10, 132, 255, 55));
    painter.circle_filled(center, 24.0 * pulse, Color32::from_rgba_unmultiplied(175, 82, 222, 140));
    painter.circle_stroke(center, 25.0 * pulse, Stroke::new(2.0_f32, Color32::from_rgb(100, 210, 255)));
}

impl eframe::App for BuddyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(60));

        if let Some(rx) = &self.rx {
            if let Ok(msg) = rx.try_recv() {
                match msg {
                    BgMsg::Reply(text, files) => {
                        self.speech_bubble = text;
                        self.found_files = files;
                        self.busy_thinking = false;
                    }
                    BgMsg::VoiceText(spoken) => {
                        self.busy_listening = false;
                        self.input = spoken.clone();
                        self.handle_query(&spoken);
                    }
                    BgMsg::VoiceError(err) => {
                        self.busy_listening = false;
                        self.speech_bubble = err;
                    }
                }
            }
        }

        let t = self.start_time.elapsed().as_secs_f32();
        let frame = egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(20, 22, 28, 242))
            .rounding(Rounding::same(22.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)))
            .inner_margin(egui::Margin::same(14.0));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            // Top bar: Character switcher + Close
            ui.horizontal(|ui| {
                for (mode, lbl) in [
                    (AvatarMode::RockyDog, "Rocky"),
                    (AvatarMode::HermesOrb, "Hermes"),
                    (AvatarMode::Minimal, "Mini"),
                ] {
                    if ui.selectable_label(self.avatar == mode, lbl).clicked() {
                        self.avatar = mode;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });

            // Character stage
            if self.avatar != AvatarMode::Minimal {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 94.0), egui::Sense::click());
                let center = rect.center();
                match self.avatar {
                    AvatarMode::RockyDog => draw_rocky_dog(ui.painter(), center, t, self.busy_thinking || self.busy_listening || resp.hovered()),
                    AvatarMode::HermesOrb => draw_hermes_orb(ui.painter(), center, t, self.busy_thinking || self.busy_listening),
                    AvatarMode::Minimal => {}
                }
            }

            // Speech bubble
            egui::Frame::none()
                .fill(Color32::from_rgb(30, 32, 40))
                .rounding(Rounding::same(14.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                        ui.label(RichText::new(&self.speech_bubble).size(13.5).color(Color32::WHITE));
                        if !self.found_files.is_empty() {
                            ui.add_space(6.0);
                            for (name, path) in &self.found_files {
                                if ui.button(RichText::new(format!("Open: {}", name)).color(Color32::from_rgb(100, 210, 255))).clicked() {
                                    open_with_default(path);
                                }
                            }
                        }
                    });
                });

            ui.add_space(8.0);

            // Ollama local model selector
            ui.horizontal(|ui| {
                ui.label(RichText::new("Local Ollama:").size(11.5).color(Color32::from_rgb(155, 160, 170)));
                ui.add(egui::TextEdit::singleline(&mut self.model_name).desired_width(130.0));
            });

            ui.add_space(6.0);

            // Command / Chat input + Mic + Send
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.input)
                        .hint_text("Ask Rocky (e.g. find pdf, open files, cpu)...")
                        .desired_width(ui.available_width() - 108.0),
                );
                if self.first_focus {
                    edit.request_focus();
                    self.first_focus = false;
                }
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                if ui
                    .add(
                        egui::Button::new(if self.busy_listening { "..." } else { "Mic" })
                            .fill(Color32::from_rgb(48, 209, 88))
                            .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    self.start_voice_listen();
                }

                if enter
                    || ui
                        .add(
                            egui::Button::new("Go")
                                .fill(Color32::from_rgb(10, 132, 255))
                                .rounding(Rounding::same(10.0)),
                        )
                        .clicked()
                {
                    let q = self.input.clone();
                    self.input.clear();
                    self.handle_query(&q);
                    edit.request_focus();
                }
            });
        });
    }
}
