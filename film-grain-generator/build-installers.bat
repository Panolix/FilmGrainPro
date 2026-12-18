@echo off
setlocal
cd /d "%~dp0"
echo FilmGrainPro - Building Windows NSIS Installer
echo ===================================================
echo.

echo Cleaning previous builds...
if exist "src-tauri\target\release\bundle" rmdir /s /q "src-tauri\target\release\bundle"
if exist "release-assets" rmdir /s /q "release-assets"

echo Installing dependencies...
call npm ci
if errorlevel 1 (
    call npm install
    if errorlevel 1 (
        echo Failed to install dependencies.
        pause
        exit /b 1
    )
)

echo Building per-user NSIS installer and packaging release assets...
call npm run release:windows
if errorlevel 1 (
    echo.
    echo Build failed.
    pause
    exit /b 1
)

echo.
echo Build complete!
echo.
echo Standardized release assets created in:
echo    release-assets\
echo Raw NSIS installer created in:
echo    src-tauri\target\release\bundle\nsis\
echo.
pause
