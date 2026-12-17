# Luma untuk Windows

[English](README.md) · [Unduh rilis stabil](https://github.com/Myudi422/Luma/releases/latest)

![Ringkasan Luma dalam Bahasa Indonesia](docs/screenshots/ringkasan.png)

*Tangkapan layar menggunakan data contoh.*

**Luma** adalah aplikasi pembersih sistem, uninstaller mendalam (*Deep Clean*), analisis penyimpanan, dan pembersih Registry **native untuk Windows x64** yang dibangun dengan **Rust** dan **Slint** — ringan, portable (single `.exe` tanpa WebView2), dan menggunakan pemrosesan lokal.

[![License: MIT](https://img.shields.io/badge/License-MIT-purple.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-blue.svg)](#unduh--jalankan)
[![Releases](https://img.shields.io/github/v/release/Myudi422/Luma)](https://github.com/Myudi422/Luma/releases)

---

## Yang baru di [v1.4.0](https://github.com/Myudi422/Luma/releases/tag/v1.4.0)

Pengguna v1.3.0 bisa membuka ikon informasi di sidebar, memilih **Cek Pembaruan**, lalu **Update Otomatis**.

- **Alat berkas** menerima jalur folder lokal. Statistik menampilkan grafik per kategori. File besar dimulai dari 10 MB. Gunakan pencarian ekstensi, batas ukuran, dan usia sejak perubahan terakhir untuk menyaring hasil.
- **Duplikat** mengelompokkan file berdasarkan ukuran dan hash, lalu membandingkan isinya. Satu salinan per kelompok dilindungi. Buka lokasi file lewat ikon folder sebelum memilih.
- **Proyek** mendeteksi folder `node_modules`, `target`, `.venv`, `.next`, dan `build` Gradle dengan penanda proyek. Usia merujuk ke waktu perubahan folder. Pastikan tidak ada perubahan lokal yang perlu disimpan. Setelah pembersihan, direktori kosong bisa tertinggal.
- **Smart Cleanup** memilih cache harian dan browser yang tidak aktif untuk ditinjau. Cache developer dan AI perlu dipilih manual. Penghapusan permanen melewati Recycle Bin.
- **Pengaturan** menyediakan tema sistem, terang, gelap, pilihan bahasa Indonesia atau Inggris, dan daftar folder yang diabaikan oleh pemindai cache dan Alat berkas. Daftar ini tidak berlaku untuk uninstaller atau penghapusan manual dari Penyimpanan.
- **Ringkasan** menampilkan total ukuran logis yang dilaporkan oleh pembersihan sejak v1.4.0. Ruang fisik yang kembali bisa berbeda. Ukuran teks dan susunan panel mengikuti ruang tersedia.

![Statistik berkas dalam mode gelap](docs/screenshots/insights.png)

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

1. Perbarui versi di `native/Cargo.toml`.
2. Push tag semver (misalnya `v1.4.0`):
   ```powershell
   git tag v1.4.0
   git push origin v1.4.0
   ```
3. GitHub Actions (`.github/workflows/release.yml`) akan otomatis menjalankan test, mem-build `Luma.exe`, dan menerbitkan GitHub Release baru. Pengguna Luma yang sudah terpasang akan otomatis melihat dot notifikasi pembaruan.

---

## Keamanan & Batasan
- Periksa jalur dan daftar pilihan sebelum menghapus. Pembersihan dapat menghapus berkas secara permanen, termasuk perubahan lokal pada dependensi proyek.
- Kunci registry yang dihapus selalu dicadangkan terlebih dahulu dan dapat dipulihkan langsung dari menu **Registry**.
- Unduhan pembaruan otomatis dibatasi ketat hanya dari repositori resmi `https://github.com/Myudi422/Luma`.

## Lisensi
Didistribusikan di bawah lisensi [MIT](LICENSE). Ikon antarmuka menggunakan [Lucide Icons](native/LICENSE-lucide.txt).
