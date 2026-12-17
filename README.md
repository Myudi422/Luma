# Luma

**Luma** adalah aplikasi pembersih sistem, uninstaller mendalam (*Deep Clean*), analisis penyimpanan, dan pembersih Registry **native untuk Windows x64** yang dibangun dengan **Rust** dan **Slint** — ringan, portable (single `.exe` tanpa WebView2), dan aman.

[![License: MIT](https://img.shields.io/badge/License-MIT-purple.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-blue.svg)](#unduh--jalankan)
[![Releases](https://img.shields.io/github/v/release/Myudi422/Luma)](https://github.com/Myudi422/Luma/releases)

---

## Fitur Utama

### 1. Pembersih Cache Cerdas & Deep Scan
- **Filter 1-Klik (`Semua · Harian · Developer · AI · Deep Scan`)**:
  - **Harian & Browser**: Chrome (Stable/Beta/Canary), Edge (Stable/Beta/Dev), Brave, Vivaldi, Chromium, Thorium, Yandex, Arc, CentBrowser, Firefox, Zen Browser, Floorp, LibreWolf, Waterfox, Opera / GX / Air, WhatsApp, Telegram, Discord, Slack, Teams, Notion, Figma, Obsidian, Spotify, Steam, Epic Games, CapCut, Adobe Media Cache, Windows Temp, CrashDumps, serta Shader Cache (DirectX, NVIDIA, AMD).
  - **Developer**: VS Code, VS Code Insiders, VSCodium, semua IDE **JetBrains**, Android Studio, Sublime Text, Postman, Insomnia, Bruno, GitHub Desktop, GitKraken, Docker Logs, serta cache `npm`, `pnpm`, `Yarn`, `Bun`, `node-gyp`, `TypeScript`, `Electron`, `pip`, `uv`, `Poetry`, `Ruff`, `Cargo`, `Go`, `NuGet`, `Gradle`, `Composer`, `Pub`, dan `pre-commit`.
  - **Alat AI**: Antigravity / Gemini, Claude Desktop & Claude Code, Codex, ChatGPT, Cursor, Windsurf, Trae, Kiro, Void, Zed, Ollama (log saja, model tetap aman), LM Studio, Jan, Cherry Studio, Msty, Perplexity, AnythingLLM, dan GPT4All.
- **Tinjau Sebelum Hapus & Lepas Kunci Proses**: Menggunakan Windows Restart Manager untuk menutup aplikasi pengunci secara aman hanya setelah persetujuan pengguna.

### 2. Uninstaller + Deep Clean (ala Revo Uninstaller) & Pembersih Data App
- Mendukung uninstaller **Desktop (EXE/MSI)** dengan eskalasi **UAC otomatis** jika dibutuhkan, serta uninstall langsung **Paket Windows (Appx)**.
- **Deep Clean Sisa Otomatis**: Setelah uninstall (atau melalui *Force Hapus Total* untuk aplikasi portable / Menu Start), Luma memindai dan memungkinkan penghapusan:
  - Folder instalasi, `AppData` (`Local`, `Roaming`, `LocalLow`), `ProgramData`, dan `Program Files`
  - Shortcut `.lnk` di Desktop & Menu Start (rekursif)
  - Sisa Registry (`Uninstall`, `Software\<App>`, `Software\<Publisher>\<App>`, `WOW6432Node`, Startup `Run`)
  - Sisa **Scheduled Tasks** (di luar `\Microsoft\Windows`)
- **Bersihkan Data & Cache App**: Hapus data/cache aplikasi di `AppData` tanpa meng-uninstall aplikasinya.
- **Pindai Sisa Lama (Orphan AppData)**: Mendeteksi folder sisa (≥ 1 MB) dari aplikasi yang pernah dihapus sebelum memakai Luma.

### 3. Analisis Penyimpanan (Disk Analyzer)
- Menelusuri ukuran folder per drive secara cepat dengan visualisasi rasio.
- **Multi-Select & Hapus Folder**: Centang banyak folder sekaligus atau klik ikon sapu pada folder non-sistem (termasuk folder tingkat awal drive).
- **Deteksi Aplikasi & Uninstaller Otomatis**: Jika folder terdeteksi sebagai aplikasi atau berisi uninstaller, Luma menawarkan opsi **Uninstall + Deep Clean** langsung dari tampilan Analisis Disk.

### 4. Registry Error Cleaner + Cadangan & Pulihkan
- Memindai 5 jenis error Registry secara aman: **Uninstaller Usang**, **Startup Rusak**, **App Paths Rusak**, **MUI Cache Usang**, dan **Riwayat EXE Usang**.
- Setiap kunci registry yang dihapus **otomatis dicadangkan** ke `Software\Luma\ArchivedLeftovers` / `ArchivedUninstall` dan dapat dipulihkan 1-klik lewat tab **Registry → Cadangan & Pulihkan**.

### 5. Startup Manager, System Tray, Single Instance & Auto-Update
- Kelola program Startup pengguna & komputer (dengan UAC bila diperlukan).
- **System Tray & Single Instance**: Menutup jendela menyembunyikan Luma ke System Tray (klik kanan tray → **Keluar (Force Close)**). Membuka `Luma.exe` ulang otomatis membangunkan jendela yang sudah berjalan.
- **Auto-Size Responsif**: Ukuran jendela non-fullscreen otomatis menyesuaikan resolusi & scaling layar laptop (termasuk layar kecil) dan memaksimalkan tanpa menutupi taskbar Windows.
- **Auto-Update GitHub Releases (In-Popup)**: Pengecekan versi terbaru otomatis di background dengan indikator **dot notifikasi** pada ikon informasi (`ⓘ`) di sidebar bawah. Pengecekan, progress unduhan, catatan rilis (*release notes*), dan **Update Otomatis** berjalan langsung di dalam popup tanpa mengganggu halaman utama.

---

## Unduh & Jalankan

1. Unduh `Luma.exe` terbaru dari halaman [GitHub Releases](https://github.com/Myudi422/Luma/releases).
2. Jalankan langsung `Luma.exe` (portable, tidak perlu instalasi).

---

## Pengembangan & Build dari Kode Sumber

Prasyarat: **Rust stable** (Windows x64 MSVC toolchain).

```powershell
# Jalankan unit test
cargo test --manifest-path native/Cargo.toml

# Build versi release
cargo build --manifest-path native/Cargo.toml --release
```

Hasil executable berada di `native/target/release/Luma.exe`.

### Merilis Versi Baru (Otomatis via GitHub Actions)

1. Perbarui versi di `native/Cargo.toml` dan `native/ui/main.slint`.
2. Push tag semver (misalnya `v1.3.0`):
   ```powershell
   git tag v1.3.0
   git push origin v1.3.0
   ```
3. GitHub Actions (`.github/workflows/release.yml`) akan otomatis menjalankan test, mem-build `Luma.exe`, dan menerbitkan GitHub Release baru. Pengguna Luma yang sudah terpasang akan otomatis melihat dot notifikasi pembaruan.

---

## Keamanan & Batasan
- Luma tidak pernah menyentuh direktori sistem kritis (`Windows`, `System32`, `Users`, `Program Files`, root drive, symlink/junction, atau berkas offline cloud).
- Kunci registry yang dihapus selalu dicadangkan terlebih dahulu dan dapat dipulihkan langsung dari menu **Registry**.
- Unduhan pembaruan otomatis dibatasi ketat hanya dari repositori resmi `https://github.com/Myudi422/Luma`.

## Lisensi
Didistribusikan di bawah lisensi [MIT](LICENSE). Ikon antarmuka menggunakan [Lucide Icons](native/LICENSE-lucide.txt).
