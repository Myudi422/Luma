# Luma — riset produk Windows dan rancangan v1

Nama kerja dan target awal Windows 11 x64 masih usulan. Buka [demo lokal](prototype.html) dengan browser. Semua angka dan perangkat di demo fiktif. Reset demo mengembalikan data awal. Belum ada akses sistem.

## Keputusan produk

Satukan tiga pekerjaan dalam satu jendela. Pisahkan izin dan konfirmasinya. Pemindaian lokal bisa berjalan tanpa internet. Pemeriksaan penawaran driver dilakukan atas permintaan. Tidak perlu akun, iklan, skor kesehatan, atau layanan latar untuk rilis pertama.

| Referensi | Temuan | Keputusan |
|---|---|---|
| [CCleaner 7 Custom Clean](https://support.ccleaner.com/articles/en_US/Master_Article/using-custom-clean-in-ccleaner-7) | Pengguna memilih kategori Junk, Browser, Registry. Kategori AI juga dapat menyasar riwayat dan model lokal. | Pisahkan cache dari data bernilai. Jangan hapus model, percakapan, kredensial, atau registry secara massal. |
| [Revo Uninstaller Pro](https://www.revouninstaller.com/how-to/uninstall-a-program-with-revo-uninstaller-pro/) | Uninstaller bawaan diikuti pemindaian sisa dengan pilihan kedalaman. | Simpan identitas aplikasi sebelum uninstall. Sisa berkas punya layar konfirmasi tersendiri. |
| [CCleaner 6 Driver Updater](https://support.ccleaner.com/s/article/i-m-having-a-problem-with-driver-updater-what-are-my-options?change=true&language=en_US) | Dokumentasi versi 6 menjelaskan pencadangan dan pemulihan driver. | Instalasi sendiri menambah tanggung jawab pemulihan. Untuk v1 gunakan Windows Update dan tautan produsen resmi. |

## Alur yang diusulkan

1. **Ringkasan** menampilkan ruang kosong dan waktu pemindaian terakhir. Saat pertama dibuka, tampilkan “Belum dipindai”. Demo dimulai setelah pemindaian contoh. Kartu tengah membuka semua kategori, tombol Pindai cache membuka hasil cepat.
2. **Pembersih** menampilkan progres, tombol batal, lalu aplikasi → profil → kategori → contoh lokasi, jumlah, ukuran, dampak. Mode cepat hanya memilih cache teruji untuk aplikasi tertutup. Lanjutan menambah unduhan paket dan log dengan pilihan awal kosong. Pengguna dapat mengecualikan lokasi. Tinjau pilihan → konfirmasi → laporkan berhasil, dilewati, gagal, dan perubahan ruang kosong aktual. Di demo, 5,6 GB ditemukan dan hanya 4,2 GB dipilih.
3. **Aplikasi** menyediakan pencarian dan filter penerbit. Pilih aplikasi → baca identitas dan lokasi → buka uninstaller resminya → verifikasi hasil → cari sisa khusus aplikasi → periksa bukti → pilih atau abaikan. Jika batal, gagal, atau perlu restart, tunda pembersihan. Tampilkan folder bersama dan kecocokan nama yang meragukan sebagai informasi saja. Simpan preferensi dan data pengguna.
4. **Driver** menampilkan perangkat, penyedia, versi terpasang, sumber, dan waktu cek. Periksa penawaran → lihat rincian → buka Windows Update. Bedakan belum diperiksa, offline, dibatasi kebijakan, tidak ada penawaran, dan pembaruan tersedia. Hindari label “pasti terbaru”.
5. **Riwayat** mencatat hasil per operasi. Jangan tampilkan tombol Pulihkan untuk data yang sudah dihapus permanen. Jika kelak ada karantina, hitung ruang bebas setelah karantina dikosongkan.

## Mesin deteksi

Simpan aturan berversi per aplikasi. Setiap aturan mencantumkan bukti instalasi, direktori dasar yang diizinkan, pola profil, kategori, pengecualian, kondisi aplikasi aktif, ambang usia bila relevan, dan contoh uji positif serta negatif. Pisahkan pembaruan aturan dari perubahan UI.

| Prioritas | Target pengujian | Batas |
|---|---|---|
| Pertama | Chrome, Edge, Firefox, VS Code, Discord | Cache web atau tampilan yang bisa dibuat ulang. Lewati profil aktif, cookie, sesi, ekstensi, penyimpanan situs dan proyek. |
| Berikutnya | Temp pengguna, crash dump, log lama, npm, Cargo, pip | Usia saja tidak cukup. Tampilkan dampak hilangnya diagnostik dan biaya unduh ulang. Utamakan perintah pengelola paket yang didukung. |
| Penemuan | Aplikasi portable dan folder besar tanpa aturan | Hanya tampilkan lokasi dan ukuran. Nama folder cache saja belum membuktikan aman dihapus. |

Tampilkan cakupan sebagai jumlah aplikasi dikenali, memiliki aturan, dilewati, dan belum didukung. Ukur kualitas melalui pengujian data yang wajib tetap utuh. Jangan menjanjikan cakupan 100%.

## Arsitektur Rust

- **Antarmuka** menggunakan Tauri 2, Svelte dan TypeScript. [Tauri di Windows](https://v2.tauri.app/start/prerequisites/) memakai WebView2. Cocok untuk gradasi, SVG, dan tabel padat. Jika seluruh UI wajib Rust, evaluasi Slint dengan contoh layar yang sama.
- **Core Rust** memisahkan inventory, rules, scanner, planner, executor, drivers dan history. Kirim progres yang dapat dibatalkan. Antarmuka hanya mengirim ID hasil pemindaian. Core memegang daftar berkas, memvalidasi identitas dan lokasi lagi sebelum tindakan, menolak tautan pengalihan, menghindari hitung ganda hard link, serta melewati berkas terkunci atau berubah. Jalankan sebagai pengguna biasa.
- **Inventaris** membaca entri uninstall per pengguna dan mesin, dengan tampilan 32/64 bit. [Dokumentasi Windows Installer](https://learn.microsoft.com/windows/win32/msi/uninstall-registry-key) menjelaskan metadata MSI. Aplikasi Store dan portable perlu jalur terpisah. Hindari menjalankan perintah dari registry dengan hak admin secara otomatis.
- **Driver** gunakan binding windows-rs untuk inventaris perangkat dan Windows Update Agent untuk kandidat. [Metadata WUA](https://learn.microsoft.com/en-us/windows/win32/wua_sdk/iwindowsdriverupdate-properties) mencakup ID perangkat, penyedia dan tanggal. [Pemilihan paket Windows](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/overview-of-the-driver-selection-process) mempertimbangkan peringkat kecocokan sebelum tanggal dan versi. [Panduan Microsoft](https://support.microsoft.com/en-us/windows/hardware/drivers/update-drivers-through-device-manager-in-windows) membahas pembaruan dari produsen.
- **Penyimpanan** gunakan SQLite lokal untuk pengecualian, versi aturan dan ringkasan operasi. Hindari menyimpan daftar lengkap jalur pribadi dalam log permanen.

## Urutan implementasi dan syarat lulus

1. Scanner baca-saja untuk Chrome, Edge dan VS Code. Bandingkan daftar hasil dengan profil uji multiakun. Pastikan file login, sesi, bookmark, dan proyek tidak masuk rencana.
2. Eksekutor terbatas di mesin virtual. Uji aplikasi aktif, izin ditolak, junction, hard link, berkas berubah sesudah scan, pembatalan tengah proses, dan pemindaian ulang. Seluruh berkas pelindung di luar cakupan harus tetap utuh.
3. Uninstall Win32 dengan pemindaian sisa. Uji dua aplikasi dengan penerbit sama, pembatalan, serta restart tertunda. Tidak boleh menghapus folder induk bersama.
4. Inventaris driver dan pencarian Windows Update tanpa instalasi. Uji offline dan kebijakan organisasi. Pastikan kegagalan cek tidak ditampilkan sebagai hasil bersih.

Demo memvalidasi konsep interaksi. Pencarian, rincian per berkas, pengecualian, kondisi gagal, dan integrasi Windows masih berupa rancangan.

