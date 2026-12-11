@echo off
rem Launch the Catalysta desktop app in development mode (Tauri dev).
rem Double-click this file, or run it from any folder.
rem
rem Uses the pinned msvc toolchain (the gnu toolchain breaks Windows builds,
rem K-011) and turns off incremental builds, which avoids the "Access is
rem denied" incremental-cache error on Windows.
rem
rem This file is LF-ended per .gitattributes, so it avoids labels and goto.

setlocal
set "TOOLCHAIN=%USERPROFILE%\.rustup\toolchains\1.100.1-x86_64-pc-windows-msvc\bin"
set "DESKTOP=%~dp0apps\desktop"

if not exist "%TOOLCHAIN%\cargo.exe" (
    echo The pinned Rust toolchain was not found at:
    echo   %TOOLCHAIN%
    echo Install it with:  rustup toolchain install 1.100.1-x86_64-pc-windows-msvc
    pause
    exit /b 1
)

where node >nul 2>nul
if errorlevel 1 (
    echo Node.js was not found on PATH. Install Node.js and try again.
    pause
    exit /b 1
)

set "PATH=%TOOLCHAIN%;%PATH%"
set "RUSTUP_TOOLCHAIN=1.100.1-x86_64-pc-windows-msvc"
set "CARGO_INCREMENTAL=0"

if not exist "%DESKTOP%\frontend\node_modules\@tauri-apps\cli\tauri.js" (
    echo Installing frontend dependencies...
    pushd "%DESKTOP%\frontend"
    call npm ci
    if errorlevel 1 (
        popd
        echo npm ci failed.
        pause
        exit /b 1
    )
    popd
)

echo Starting Catalysta. The first build can take a few minutes; close the app window to stop.
rem Run from src-tauri: from there the Tauri CLI runs the config's
rem "npm --prefix ./frontend" commands in apps\desktop, where that path is right.
rem From apps\desktop it would run them inside frontend\ and fail.
pushd "%DESKTOP%\src-tauri"
node ..\frontend\node_modules\@tauri-apps\cli\tauri.js dev
set "EXIT_CODE=%ERRORLEVEL%"
popd

if not "%EXIT_CODE%"=="0" (
    echo.
    echo Catalysta exited with code %EXIT_CODE%.
    pause
)
endlocal
