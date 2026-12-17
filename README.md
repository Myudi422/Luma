<p align="center"><img src="logo.png" width="86" alt="Luma logo"></p>

<h1 align="center">Luma for Windows</h1>
<p align="center">Find large files, clean caches and uninstall apps from one portable Windows utility.</p>
<p align="center">
  <a href="https://github.com/Myudi422/Luma/releases/latest"><strong>Download the latest stable release</strong></a> ·
  <a href="README.id.md">Bahasa Indonesia</a> ·
  <a href="#build-from-source">Build from source</a>
</p>
<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-2764af">
  <img alt="Latest release" src="https://img.shields.io/github/v/release/Myudi422/Luma?color=7f3ec6">
  <img alt="Release downloads" src="https://img.shields.io/github/downloads/Myudi422/Luma/total">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-7441b0"></a>
</p>

![Luma overview showing disk usage, cache size, startup apps and recent activity](docs/screenshots/overview.png)

Luma runs as a single native Windows x64 executable built with Rust and Slint. Download `Luma.exe` from Releases and open it directly. Closing the window keeps Luma in the system tray. Right-click the tray icon to quit.

The screenshots show [Luma v1.4.0](https://github.com/Myudi422/Luma/releases/tag/v1.4.0) with example data. In v1.3.0, open the information icon in the sidebar, check for updates and choose **Update Otomatis**.

## Find out where your space went

Open **File tools**, enter a local folder path and choose a scan. The initial path points to Downloads.

| Tool | What to look for |
| --- | --- |
| Insights | Compare storage use across video, images, archives, documents and other file types. |
| Large files | Start at 10 MB. Filter by minimum size, age since modification or an extension such as `.mp4`. |
| Duplicates | Luma groups nonempty files by size and hash, then compares bytes. One copy stays protected in each group. Use the folder button to inspect a location. |
| Projects | Review `node_modules`, Cargo `target`, Python `.venv`, Next.js `.next` and Gradle `build` directories with matching project markers. Age reflects the folder timestamp. |

![Dark theme showing a file size breakdown by category](docs/screenshots/insights.png)

## Review before removing

**Smart Cleanup** preselects inactive browser and everyday app caches. Review developer and AI caches separately. Deep Scan expands discovery across selected drives. Check the final list carefully, as changing a filter can hide earlier selections.

![Smart Cleanup with low-risk caches selected for review](docs/screenshots/cleaner.png)

> [!WARNING]
> File deletion bypasses the Recycle Bin. Back up important files and local edits before cleaning. Dependencies might need to be downloaded again. Project cleanup can leave empty directories. Save work before allowing apps to close.

## More tools

- **Storage** measures folder sizes and lets you browse drive contents.
- **Apps** runs available uninstallers and scans for leftover files, registry entries, shortcuts and scheduled tasks.
- **Registry** reviews stale entries and lets you restore archived keys.
- **Startup** manages sign-in entries. Some system-wide changes require administrator privileges.
- **Overview and history** show recent activity and the cumulative file size reported by cleanups since v1.4.0. Physical disk space recovered can differ.
- **Settings** includes light, dark and Windows themes, English and Indonesian, and folder exclusions for cache scans and File tools. Exclusions do not cover manual Storage deletions or uninstallers.

Preferences, statistics and up to 100 activity records are stored in `%LOCALAPPDATA%\Luma\settings.json`. Luma checks GitHub Releases for updates.

<details>
<summary>More screenshots · Storage, Settings and compact layout</summary>

![Storage drive selection](docs/screenshots/storage.png)
![Settings and folder exclusions](docs/screenshots/settings.png)
![Compact Indonesian overview](docs/screenshots/ringkasan.png)

</details>

## Build from source

Use stable Rust with the Windows x64 MSVC toolchain.

```powershell
cargo test --manifest-path native/Cargo.toml --release --locked
cargo build --manifest-path native/Cargo.toml --release --locked
```

The portable build is at `native/target/release/Luma.exe`. The optional `ui-check` feature is for screenshots with demo data only.

## License

[MIT](LICENSE) · [Lucide icon license](native/LICENSE-lucide.txt)
