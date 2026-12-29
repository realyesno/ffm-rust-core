# FFM Rust Core (initial port)

Initial Rust + egui port of the core FastFlag editing and preset workflow from Roblox FastFlag Manager 4.3.3.

## Included
- Native egui desktop UI
- FastFlag list editing, enable/disable, search, add/delete
- JSON and KEY=VALUE TXT import
- Roblox-compatible JSON export (enabled flags only)
- Preset create/load/delete and persistent storage in `~/.FFlagManager`

## Deliberately not ported in this initial core
- Roblox process-memory scanning/writing, offsets and watchdog
- Bootstrapper/version switching and FPS file patching
These require a separate, carefully tested Windows-specific port. This build does not modify Roblox process memory.

## Build
Install stable Rust, then:
```sh
cargo build --release
```


## Build a Windows portable EXE (no Rust installation on the target PC)

The GitHub Actions workflow at `.github/workflows/windows-exe.yml` builds the Windows x64 release with the MSVC C runtime statically linked where supported. To use it, upload this project to a GitHub repository, open **Actions → Build Windows EXE → Run workflow**, then download the `FFM-Rust-Windows-x64` artifact. The resulting EXE is intended to run without installing Rust. Windows itself may still require standard OS components, and this is not an installer.


## Build directly on Windows 10 (64-bit)

1. Install **Rust stable** with the official installer: https://rustup.rs/
2. Install **Visual Studio Build Tools 2022** and select **Desktop development with C++** (MSVC + Windows 10/11 SDK).
3. Open PowerShell in this project folder.
4. Run:

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\build-windows.ps1
```

The executable will be created at:

```text
target\\x86_64-pc-windows-msvc\\release\\ffm-rust-core.exe
```

You can also build it automatically: push this folder to GitHub, open **Actions → Build Windows EXE → Run workflow**, then download the `FFM-Rust-Windows-x64` artifact.

**Windows compatibility:** the project is configured for the Windows MSVC target and statically links the MSVC C runtime where supported. Build on Windows 10/11 or use the GitHub Actions Windows runner. This source package has not been executed on a Windows 10 machine here, so test the generated EXE on the target PC. The app is a JSON/preset manager; it does not patch Roblox memory or modify Roblox processes.
