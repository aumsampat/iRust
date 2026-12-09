@echo off
setlocal
title iRustShell - Windows EXE Suite Builder

echo ==================================================
echo   iRustShell - Lightweight Rust Shell for Win 11
echo ==================================================
echo.

where cargo >nul 2>nul
if %errorlevel% neq 0 (
    echo [1/3] Rust / Cargo not found. Installing Rustup via winget...
    winget install -e --id Rustlang.Rustup --accept-package-agreements --accept-source-agreements
    if %errorlevel% neq 0 (
        echo Could not auto-install Rust. Install from https://rustup.rs and re-run.
        pause
        exit /b 1
    )
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
) else (
    echo [1/3] Rust / Cargo detected.
)

echo [2/3] Building all 6 native .exe binaries in release mode...
cargo build --release
if %errorlevel% neq 0 (
    echo.
    echo Build failed! Make sure Visual Studio Build Tools C++ workload is installed.
    pause
    exit /b 1
)

echo [3/3] Packaging executables into .\dist\ ...
if not exist "dist" mkdir "dist"
copy /Y "target\release\irust-control.exe" "dist\" >nul
copy /Y "target\release\irust-dock.exe"    "dist\" >nul
copy /Y "target\release\irust-files.exe"   "dist\" >nul
copy /Y "target\release\irust-search.exe"  "dist\" >nul
copy /Y "target\release\irust-taskmgr.exe" "dist\" >nul
copy /Y "target\release\irust-buddy.exe"   "dist\" >nul
copy /Y "revert_to_stock_windows.bat"      "dist\" >nul

echo.
echo Done! Built binaries in .\dist\:
dir /b "dist\*.exe"
echo.
echo Launching irust-control.exe...
start "" "dist\irust-control.exe"
endlocal
