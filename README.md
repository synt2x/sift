<div align="center">
  <img src="assets/banner.svg" alt="Sift ? a calm smart file sorter for Windows" width="100%" />
</div>

<p align="center">
  <a href="https://github.com/synt2x/sift/releases/latest"><img src="https://img.shields.io/badge/INSTALL-Sift.exe-DD6A1F?style=for-the-badge&labelColor=141414&logo=windows&logoColor=FFFFFF" alt="Install Sift" /></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v0.1.0-1E1E1E?style=for-the-badge&labelColor=141414&color=DD6A1F" alt="v0.1.0" />
  <img src="https://img.shields.io/badge/platform-Windows-1E1E1E?style=for-the-badge&labelColor=141414&logo=windows&logoColor=DD6A1F" alt="Windows" />
  <img src="https://img.shields.io/badge/Rust-egui-1E1E1E?style=for-the-badge&labelColor=141414&logo=rust&logoColor=DD6A1F" alt="Rust + egui" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-1E1E1E?style=for-the-badge&labelColor=141414&logo=opensourceinitiative&logoColor=DD6A1F" alt="MIT License" /></a>
</p>

<p align="center">
  <b>A calm, smart file sorter for Windows.</b><br/>
  Point it at Downloads. Let it keep the mess under control.
</p>

## { About }

Downloads is usually the messiest folder on a Windows PC. Installers, archives, screenshots, PDFs, torrents, random videos — everything lands in one place and stays there.

Sift is a small desktop app I built to fix that. It watches a folder, matches files against rules, and sorts them into clean subfolders automatically (or only when you confirm).

- **Preview before moving** — scan the folder first and see exactly what will go where before anything changes.
- **Rules you control** — match files by extension, by part of the name, and by size (min/max KB). Rules are applied top to bottom, so you can set priorities. You can add your own rules, disable built-ins, reorder them, or reset to defaults.
- **Undo when needed** — every move is recorded. If something went to the wrong place, undo the last batch or roll back specific entries from the activity log.
- **Quiet background mode** — turn on folder watching and Sift keeps working in the system tray. It waits for files to finish downloading, then sorts them automatically.
- **Safe by default** — Sift never moves its own executable, skips incomplete downloads (`.tmp`, `.crdownload`, `.part`), and adds a numeric suffix if a file with the same name already exists.
- **Simple and local** — no accounts, no cloud, no telemetry, no background services you didn’t ask for. Config and log stay on your machine in `%APPDATA%\SmartFileSorterRs`.

## { What it sorts }

Default rules (all editable):

| Rule | Extensions | Target |
|---|---|---|
| Documents | pdf, doc(x), xls(x), ppt(x), txt, rtf, csv, odt, ods, md | `Documents/` |
| Images | jpg, png, gif, bmp, webp, svg, heic, tiff, ico | `Images/` |
| Archives | zip, rar, 7z, tar, gz, bz2, xz, iso | `Archives/` |
| Installers | exe, msi, msix | `Installers/` |
| Torrents | torrent | `Torrents/` |
| Video | mp4, mkv, avi, mov, wmv, webm | `Video/` |
| Audio | mp3, wav, flac, aac, ogg, m4a | `Audio/` |

Rules are applied top to bottom. First match wins.

## { Features }

- **Scan → Preview → Move** flow (nothing moves until you confirm)
- **Watch folder** mode for automatic sorting of new files
- **Custom rules** by extension, file name contains, min/max size (KB)
- **Undo last batch** / undo selected log entries
- **Activity log** with time, rule, source, destination, status
- **System tray** (close window = keep running in tray)
- **Safe moves** — name conflicts get a numeric suffix; Sift never moves its own executable
- Dark, clean Anclav-inspired UI

## { Install }

### Option 1 — Download (recommended)

1. Open the [latest release](https://github.com/synt2x/sift/releases/latest).
2. Download **`Sift.exe`** from Assets.
3. Run `Sift.exe`.

> Windows SmartScreen may show a warning because the app is not code-signed yet. Click **More info** → **Run anyway**.

### Option 2 — Build from source

```powershell
git clone https://github.com/synt2x/sift.git
cd sift
cargo build --release
```

The binary will be at `target/release/smart_file_sorter_rs.exe`.

## { How it works }

1. Run `Sift.exe`.
2. Pick a folder (Downloads by default).
3. Click **Scan (preview)** to review matches.
4. Click **Move selected** or **Move all**.
5. Turn on **Watch folder** to auto-sort new files in the background.

## { Project structure }

```text
sift/
  assets/          # banner + logo
  src/
    main.rs        # app UI + rules engine + watcher + tray
  Cargo.toml
  README.md
  LICENSE
```

## { Data }

Sift stores its config and log locally:

- `%APPDATA%\SmartFileSorterRs\config.json`
- `%APPDATA%\SmartFileSorterRs\operations.jsonl`

## { License }

[MIT](LICENSE)
