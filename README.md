<div align="center">

<img src="assets/banner.svg" alt="Sift ? A calm, smart file sorter for Windows" width="100%" />

<br />
<br />

**A calm, smart file sorter for Windows.**  
Point it at Downloads. Let it keep the mess under control.

</div>

---

## Why

Downloads turns into a pile fast. Sift keeps it tidy without getting in the way:

- **Preview before moving** — scan first, see exactly where each file goes.
- **Rules you control** — match by extension, name, or size. Enable, disable, reorder.
- **Undo when needed** — roll back the last batch or a specific move from the log.
- **Quiet background mode** — lives in the system tray and sorts new files automatically.
- **Simple and local** — no accounts, no cloud, no nonsense. Just a small desktop app.

## What it sorts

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

## Features

- **Scan → Preview → Move** flow (nothing moves until you confirm)
- **Watch folder** mode for automatic sorting of new files
- **Custom rules** by extension, file name contains, min/max size (KB)
- **Undo last batch** / undo selected log entries
- **Activity log** with time, rule, source, destination, status
- **System tray** (close window = keep running in tray)
- **Safe moves** — name conflicts get a numeric suffix; Sift never moves its own executable
- Dark, clean Anclav-inspired UI

## How it works

1. Run `Sift.exe`.
2. Pick a folder (Downloads by default).
3. Click **Scan (preview)** to review matches.
4. Click **Move selected** or **Move all**.
5. Turn on **Watch folder** to auto-sort new files in the background.

## Build

### Prerequisites

- [Rust](https://rustup.rs/) (stable)
- Windows 10/11

### Build a release exe

```powershell
cargo build --release
```

The binary will be at `target/release/smart_file_sorter_rs.exe`.

## Project structure

```text
sift/
  src/
    main.rs        # app UI + rules engine + watcher + tray
  Cargo.toml
  README.md
  LICENSE
```

## Data

Sift stores its config and log locally:

- `%APPDATA%\SmartFileSorterRs\config.json`
- `%APPDATA%\SmartFileSorterRs\operations.jsonl`

## License

[MIT](LICENSE)
