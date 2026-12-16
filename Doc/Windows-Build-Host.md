# Building the Windows exe on a Windows PC (driven over SSH)

Status: **not set up yet**. Today the Windows exe is cross-compiled on the Mac
(`cargo build --release --target x86_64-pc-windows-gnu`, mingw from Homebrew).
That works and since `dbc4352` embeds the icon and version resource, but it
cannot run the Windows code or the Windows test suite. This document is the
checklist for wiring a Windows PC so Hermes can build there natively over SSH.

## What changes vs. the Mac cross-build

| | Mac cross-build (today) | Windows MSVC |
|---|---|---|
| Toolchain | `x86_64-pc-windows-gnu` + mingw | `stable-x86_64-pc-windows-msvc` (rustup default) |
| Runtime deps | UCRT only (in Windows 10/11) | UCRT + **VCRUNTIME140.dll** (needs the VC++ Redistributable, or `+crt-static`) |
| `cargo test` | host tests only | the whole suite, including Windows-only paths |
| App can be run | no | yes (window opens on the PC's screen) |
| Crash info | none | PDBs |
| Icon / version | fixed in `build.rs`, verified by parsing the PE | handled by `rc.exe` natively |

The 0.6.1 release (ready builds were done on Windows) imported
`vcruntime140.dll`; 0.7.1+ built on the Mac do not. If the Windows build
becomes the release build again, decide whether requiring the VC++
Redistributable is acceptable or build with static CRT
(`RUSTFLAGS=-C target-feature=+crt-static` — needs a test run).

## 1. Network

- Either the same LAN as the Mac (this Mac is in `192.168.68.0/24`) or both
  machines on Tailscale. LAN is enough for a build box that is on when needed.
- SSH is the whole interface: Hermes runs `ssh user@host "command"` from the
  Mac's terminal. No GUI control is needed (and Hermes cannot click on a
  Windows desktop; if that is ever needed use RDP from the Mac).
- Do not expose port 22 to the internet; LAN or tailnet only.

## 2. On the Windows PC, once (PowerShell as Administrator)

Enable the OpenSSH server that ships with Windows:

```powershell
Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0
Start-Service sshd
Set-Service -Name sshd -StartupType Automatic
New-NetFirewallRule -Name sshd -DisplayName "OpenSSH Server (sshd)" `
  -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22
Get-NetTCPConnection -LocalPort 22 -State Listen   # should print 0.0.0.0:22
```

Make PowerShell the default SSH shell (saves quoting pain from the Mac):

```powershell
New-ItemProperty -Path "HKLM:\SOFTWARE\OpenSSH" -Name DefaultShell `
  -Value "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" `
  -PropertyType String -Force
```

Install the toolchain (winget; the VS Build Tools download is several GB):

```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override `
  "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Then in a new shell: `rustup default stable-msvc` and check `cargo -V`,
`rustc -V`, `git --version`.

Clone the repo (it is public):

```powershell
git clone https://github.com/alePani-70/atramentum-editor.git C:\dev\atramentum-editor
```

## 3. SSH key (no passwords in chat)

On the Mac:

```sh
ssh-keygen -t ed25519 -f ~/.ssh/atr_win_ed25519 -N "" -C "hermes-mac"
cat ~/.ssh/atr_win_ed25519.pub
```

On the Windows PC, as the build user, append that line:

```powershell
$dir = "$env:USERPROFILE\.ssh"
New-Item -ItemType Directory -Force $dir | Out-Null
Add-Content -Path "$dir\authorized_keys" -Value "ssh-ed25519 AAAA... hermes-mac" -Encoding ascii
```

Windows' OpenSSH wants `authorized_keys` owned by the user and not writable by
others; the default ACLs of `%USERPROFILE%\.ssh` are usually fine. If login
fails with "Permission denied", check with
`icacls $env:USERPROFILE\.ssh\authorized_keys`.

From the Mac:

```sh
ssh -i ~/.ssh/atr_win_ed25519 -o IdentitiesOnly=yes <user>@192.168.68.XX "cargo -V"
```

Optional: `Host atr-win` entry in `~/.ssh/config` with `HostName`, `User`,
`IdentityFile`.

## 4. The build, from the Mac

```sh
ssh -i ~/.ssh/atr_win_ed25519 <user>@<ip> "cd C:\dev\atramentum-editor; git pull; cargo test --workspace; cargo build --release"
```

First build downloads the crate cache; later ones are incremental. Artifacts:

- `C:\dev\atramentum-editor\target\release\atramentum.exe`
- tests run natively (the Windows-only code paths get exercised: updater
  elevation, single instance, clipboard, file dialogs).

Package + checksum (same shape as `package.bat`):

```powershell
Copy-Item target\release\atramentum.exe atramentum-dist\atramentum.exe -Force
Compress-Archive -Path atramentum-dist\* -DestinationPath atramentum-windows.zip -Force
certutil -hashfile atramentum-windows.zip SHA256
```

Bring it back to the Mac: `scp -i ~/.ssh/atr_win_ed25519 <user>@<ip>:C:/dev/atramentum-editor/atramentum-windows.zip .`

## 5. Seeing the window without RDP

Run the app over SSH and grab the screen from the PC with PowerShell:

```powershell
Start-Process "C:\dev\atramentum-editor\target\release\atramentum.exe"
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
[System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
$bmp.Save("C:\dev\shot.png")
```

then `scp` the PNG over. Good enough for an icon or layout check; the PC
screen shows whatever else is on it, so do it when the desktop is clean.

## 6. What still stays on the Mac

- The macOS `.app` (bundle, `package-macos.sh`).
- Version bumps, tags, GitHub releases and the updater assets (the zip +
  `.sha256` must be uploaded together; `atramentum-windows.zip.sha256` is the
  one the in-app updater verifies).
