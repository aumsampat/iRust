# iRustShell

A fast, lightweight, iOS-inspired Windows 11 shell replacement, integrated file manager, and offline desktop assistant written in pure Rust (`eframe` / `egui` + `windows-sys`)—with **zero Electron, zero `.NET`, zero WebView2 bloat, and 100% reversible Windows debloating**.

Repo: `https://github.com/aumsampat/iRust`

## Included Tools (`dist/`)

1. **`irust-control.exe`** — Control & Revert Hub: portable launcher, reversible Windows 11 debloats (Copilot, Widgets, Bing Start Search, Recall, Start/Lock Ads), System Restore Point trigger, and **1-click Revert Everything to Stock Windows**.
2. **`irust-dock.exe`** — Floating iOS-style Dock with live running-window switcher, CPU/RAM/clock pill, quick-launch pins, and 1-click **Hide/Show Windows Taskbar** (auto-restores on exit).
3. **`irust-files.exe`** — Integrated multi-tab Rust File Manager with quick sidebar (`Home`, `Desktop`, `Downloads`, `Documents`, `C:\`, `D:\`), **Quick Preview & Inspector** pane, inline **Rename**, **Copy Path**, **Open in VS Code**, folder size calculation, and `Open in Terminal`.
4. **`irust-search.exe`** — Spotlight launcher for Start Menu apps, user folders, Windows admin tools, and inline math (`= 1250*0.18`).
5. **`irust-taskmgr.exe`** — Lightweight Rust Task Manager to filter and kill bloated processes fast.
6. **`irust-buddy.exe`** — **Rocky / Hermes** offline local assistant: switchable between **Rocky the Dog** (animated Windows Clippy/Search-style dog), **Hermes Orb**, or **Mini** bar; supports offline file search/launch/system commands, native Windows offline voice dictation (`System.Speech`), and local **Ollama** (`127.0.0.1:11434`) chat.
7. **`revert_to_stock_windows.bat`** — Standalone emergency revert script that restores stock Windows Registry defaults and restarts `explorer.exe`.

## Build `.exe`s on Windows 11 (1-Click)
1. Extract the ZIP (e.g. `D:\iRustShell`) or clone `https://github.com/aumsampat/iRust`.
2. Double-click **`build_exe.bat`** — compiles all 6 `.exe` binaries into `dist\` and launches `irust-control.exe`.
*(Or download the pre-built `iRustShell-Windows-x64` artifact from the **Actions** tab.)*
