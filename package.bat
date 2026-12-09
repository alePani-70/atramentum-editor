@echo off
REM Package Atramentum for distribution
REM Creates a zip file with the executable and Doc folder

echo Packaging Atramentum...

set RELEASE_DIR=target\release
set DIST_DIR=atramentum-dist
set EXE=%RELEASE_DIR%\atramentum.exe

if not exist "%EXE%" (
    echo ERROR: Release executable not found.
    echo Please build first with: cargo build --release
    exit /b 1
)

REM Create distribution folder
if exist "%DIST_DIR%" rmdir /s /q "%DIST_DIR%"
mkdir "%DIST_DIR%"

REM Copy the self-contained executable
copy "%EXE%" "%DIST_DIR%\atramentum.exe"

REM Copy documentation
xcopy /e /i /q Doc "%DIST_DIR%\Doc"

REM Create zip file using PowerShell
powershell -Command "Compress-Archive -Path '%DIST_DIR%\*' -DestinationPath 'atramentum-windows.zip' -Force"

REM SHA-256 checksum, required by the in-app updater (see UPDATE_SPEC.md)
REM (certutil, not Get-FileHash: when cmd is started from PowerShell 7 the
REM inherited PSModulePath hides Get-FileHash from Windows PowerShell 5.)
set HASH=
for /f "skip=1 delims=" %%H in ('certutil -hashfile atramentum-windows.zip SHA256 ^| findstr /v /c:"CertUtil"') do if not defined HASH set "HASH=%%H"
set "HASH=%HASH: =%"
if not defined HASH (
    echo ERROR: could not compute the SHA-256 checksum.
    exit /b 1
)
<nul set /p "=%HASH%" > atramentum-windows.zip.sha256

echo.
echo Done! Distribution package created:
echo   - atramentum-windows.zip
echo   - atramentum-windows.zip.sha256
echo.
echo Contents:
dir /b "%DIST_DIR%"

REM Clean up temp folder
rmdir /s /q "%DIST_DIR%"
