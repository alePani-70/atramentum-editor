@echo off
REM Package NotepadRust for distribution
REM Creates a zip file with the executable and Doc folder

echo Packaging NotepadRust...

set RELEASE_DIR=target\release
set DIST_DIR=notepad-rust-dist
set EXE=%RELEASE_DIR%\notepad-rust.exe

if not exist "%EXE%" (
    echo ERROR: Release executable not found.
    echo Please build first with: cargo build --release
    exit /b 1
)

REM Create distribution folder
if exist "%DIST_DIR%" rmdir /s /q "%DIST_DIR%"
mkdir "%DIST_DIR%"

REM Copy the self-contained executable
copy "%EXE%" "%DIST_DIR%\notepad-rust.exe"

REM Copy documentation
xcopy /e /i /q Doc "%DIST_DIR%\Doc"

REM Create zip file using PowerShell
powershell -Command "Compress-Archive -Path '%DIST_DIR%\*' -DestinationPath 'notepad-rust-windows.zip' -Force"

REM SHA-256 checksum, required by the in-app updater (see UPDATE_SPEC.md)
powershell -Command "(Get-FileHash 'notepad-rust-windows.zip' -Algorithm SHA256).Hash.ToLower() | Set-Content -NoNewline 'notepad-rust-windows.zip.sha256'"

echo.
echo Done! Distribution package created:
echo   - notepad-rust-windows.zip
echo   - notepad-rust-windows.zip.sha256
echo.
echo Contents:
dir /b "%DIST_DIR%"

REM Clean up temp folder
rmdir /s /q "%DIST_DIR%"
