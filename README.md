# FFM Rust Edition (`ffm-rust-core`)

Lightweight native **Rust + egui** FastFlag Manager inspired by Roblox FastFlag Manager 4.3.3 — single portable Windows EXE, zero WebView2/Python overhead, crisp vector icons (no missing emoji boxes).

## Features
- **FastFlags Editor**: Search, filter by type (`bool`/`int`/`float`/`string`) & state (`Enabled`/`Disabled`), sort, add single flag, inline edit, toggle switches, batch enable/disable/delete, deduplicate, remove invalid names.
- **Embedded Flag Catalog (15,258 flags)**: Instant search over the `version-a6be0dc9d0dd480e` FFlags list extracted from `data/FFlags.hpp`, prefix selector (`FFlag`, `DFFlag`, `FInt`, `DFInt`, `FFloat`, `DFFloat`, `FString`, `DFString`, `DFLog`, `SFFlag`, or None), smart default value suggestions, 1-click add.
- **Paste / Import Hub**: Paste raw JSON object (`ClientAppSettings.json`), preset JSON, preset bundles, `KEY=VALUE` TXT, or Base64 preset strings directly into the app with live parse preview before applying (Merge or Replace). Also supports file import/export.
- **Presets Manager**: Save current flags, Load, Merge (keep existing or overwrite conflicts), Rename, Duplicate, Delete, Import/Export JSON file, Copy Base64 / Copy JSON to clipboard.
- **History & Restore**: Automatic snapshots before destructive/apply/load/import operations with configurable history limit, one-click Restore, delete, and clear.
- **Apply & Launch (Standard Config Pipeline)**:
  - Auto-detects **Roblox** (`Versions/*/ClientSettings`), **Bloxstrap**, **Fishstrap**, **Voidstrap**, plus custom EXE / `ClientSettings` folder override.
  - Writes `ClientAppSettings.json` (Replace or Merge mode) and clears it safely.
  - One-click **Apply**, **Apply & Launch**, or **Launch Only** (`roblox-player://` or bootstrapper `.exe`).
- **5 Built-in Themes**: Emerald Dark, Midnight Blue, Obsidian Mono, White Matrix, Rose Pine.
- **Persistent Storage**: `~/.FFlagManager/` (`flags.json`, `presets.json`, `history.json`, `settings.json`). Compatible with existing `flags.json` and `presets.json` schemas.
- **Activity Log**: Built-in log viewer inside Settings.

## Deliberately Not Included
- Process-memory scanning/writing, syscalls, offset discovery, and version-downgrader patching against running Roblox processes.

## Build via GitHub Actions (Recommended)
1. Upload `Cargo.toml`, `README.md`, `build-windows.ps1`, and the `src/` folder (including `fflags_db.txt`) to your GitHub repository root.
2. Keep `.github/workflows/windows-exe.yml` in the repository (already working if present).
3. Open **Actions → Build Windows EXE → Run workflow**.
4. Download the **`FFM-Rust-Windows-x64`** artifact and extract `ffm-rust-core.exe`.

## Build Locally on Windows 10/11
```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\build-windows.ps1
```
Output: `target\x86_64-pc-windows-msvc\release\ffm-rust-core.exe`
