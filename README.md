
# iRust
Fast, lightweight iOS-inspired Windows 11 shell replacement in pure Rust: floating dock, multi-tab file manager, spotlight search, task manager, and 100% reversible debloater (no Copilot/bloat).


[README.md](https://github.com/user-attachments/files/36075882/README.md)
# iRustShell

A fast, lightweight, iOS-inspired Windows 11 shell replacement and file-tool ecosystem written in pure Rust (`eframe` / `egui` + `windows-sys`)—with **zero Electron, zero `.NET`, zero WebView2 bloat, and 100% reversible Windows debloating**.

---

## Features

- **Pure Native Rust Binaries:** Compiled with `opt-level = "z"`, `lto = "thin"`, and `strip = true` for minimal disk and RAM footprint.
- **Try Portable First:** Run the dock, file manager, search, and task manager without modifying any Windows settings or replacing `explorer.exe`.
- **Reversible Windows 11 Debloater:** Disables Copilot, Widgets, Bing Start Search, Windows Recall, and Start/Lock Screen ads while backing up every original registry value to `%APPDATA%\iRustShell\backup_state.json`.
- **1-Click Full Revert:** Roll back all registry changes, remove startup entries, and restore the stock Windows 11 taskbar from the Control Hub or via `revert_to_stock_windows.bat`.

---

## Included Tools (`dist/`)

| Binary | Role | Key Capabilities |
| :--- | :--- | :--- |
| **`irust-control.exe`** | Control & Revert Hub | Portable launcher, reversible Windows 11 debloat toggles, System Restore Point trigger, 1-click stock Windows revert |
| **`irust-dock.exe`** | Floating iOS-Style Dock | Always-on-top glassmorphic dock, live window switcher (`EnumWindows`), CPU/RAM/clock pill, optional `Shell_TrayWnd` taskbar hide/show |
| **`irust-files.exe`** | Multi-Tab File Manager | Tabbed browsing, quick-access sidebar (`Home`, `Desktop`, `Downloads`, `Documents`, `C:\`, `D:\`), instant filter/sort, folder size calculation, `Open in Terminal` |
| **`irust-search.exe`** | Spotlight Launcher | Instant search across Start Menu apps, user folders, and Windows admin tools, plus inline math evaluation (`= 1250*0.18`) |
| **`irust-taskmgr.exe`** | Lightweight Task Manager | Live CPU/RAM telemetry, process filtering (e.g., `copilot`, `edge`, `widget`), and 1-click `End Task` |
| **`revert_to_stock_windows.bat`** | Emergency Revert Script | Standalone batch script that restores stock Windows Registry defaults and restarts `explorer.exe` |

---

## Quick Start (Windows 11)

### Option 1: Build Locally in One Click
1. Clone or extract this repository (e.g., `D:\iRustShell`).
2. Double-click **`build_exe.bat`** (requires [Rust](https://www.google.com/search?q=https%3A%2F%2Frustup.rs) and Visual Studio C++ Build Tools; `build_exe.bat` auto-installs Rust via `winget` if missing).
3. All 5 executables are copied into `dist\` and `irust-control.exe` launches automatically.

### Option 2: Manual Cargo Build
```bat
cargo build --release
mkdir dist
copy target\release\irust-*.exe dist\
copy revert_to_stock_windows.bat dist\
start "" dist\irust-control.exe
```

### Option 3: GitHub Actions Auto-Build
Push this repository to GitHub and open **Actions → Build iRustShell Windows EXEs** to download the compiled `iRustShell-Windows-x64` artifact.

---

## Reverting to Stock Windows 11

You can undo every change at any time in two ways:
1. Open **`irust-control.exe`** and click **Revert Everything to Stock Windows**.
2. Or run **`revert_to_stock_windows.bat`** directly to restore default registry values, remove `iRustDock` from Windows Startup, and restart `explorer.exe`.

---

## Tech Stack

- **UI & Rendering:** `eframe` / `egui` 0.29
- **Win32 & Registry:** `windows-sys` 0.59, `winreg` 0.52
- **Telemetry & Time:** `sysinfo` 0.32, `chrono` 0.4
- **State Backup:** `serde` + `serde_json`
