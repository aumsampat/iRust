@echo off
setlocal
title iRustShell - Emergency Revert to Stock Windows

echo Reverting iRustShell changes and restoring stock Windows 11...

taskkill /F /IM irust-dock.exe >nul 2>nul

reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "iRustDock" /f >nul 2>nul
reg delete "HKCU\Software\Policies\Microsoft\Windows\WindowsCopilot" /v "TurnOffWindowsCopilot" /f >nul 2>nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" /v "ShowCopilotButton" /t REG_DWORD /d 1 /f >nul 2>nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" /v "TaskbarDa" /t REG_DWORD /d 1 /f >nul 2>nul
reg delete "HKCU\Software\Policies\Microsoft\Windows\Explorer" /v "DisableSearchBoxSuggestions" /f >nul 2>nul
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Search" /v "BingSearchEnabled" /t REG_DWORD /d 1 /f >nul 2>nul
reg delete "HKCU\Software\Policies\Microsoft\Windows\WindowsAI" /v "DisableAIDataAnalysis" /f >nul 2>nul

if exist "%APPDATA%\iRustShell\backup_state.json" del /F /Q "%APPDATA%\iRustShell\backup_state.json"

echo Restarting Windows Explorer taskbar...
taskkill /F /IM explorer.exe >nul 2>nul
start explorer.exe

echo.
echo Stock Windows 11 shell and defaults restored!
pause
endlocal
