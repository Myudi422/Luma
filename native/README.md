# Luma Native 0.6.0 untuk Windows x64

Ekstrak ZIP dan jalankan LumaNative.exe. Aplikasi memakai Rust dan Slint tanpa WebView2. EXE portable belum ditandatangani. Simpan EXE di lokasi tetap sebelum mengaktifkan startup.

Preferensi dan 40 catatan aktivitas terbaru berada di %LOCALAPPDATA%\LumaNative\settings.json. Preferensi Slint 0.5 tetap digunakan. Versi Tauri 0.4 dan riwayatnya terpisah. Jika versi lama aktif saat login, periksa menu Startup agar kedua versi tidak terbuka bersamaan.

## Memeriksa ruang

1. Buka Penyimpanan dan centang drive yang ingin diperiksa. Klik drive di sidebar untuk memfilter Pembersih. Tombol Analisis menampilkan drive yang akan diukur. Untuk menganalisis salah satu drive yang sudah dipilih, klik di sidebar lalu buka Penyimpanan.
2. Atur profil Developer dan Alat AI di Pengaturan. Pindai cache memilih cache browser dan aplikasi harian yang tidak aktif. Deep Scan dimulai tanpa pilihan dan mencakup semua drive yang dicentang. Tombol filter berganti pilihan setiap diklik.
3. Telusuri temuan berdasarkan nama, jalur, kategori, ukuran dan drive. Filter nama, kategori dan ukuran mempertahankan pilihan sebelumnya. Filter drive membatasi tindakan akhir. Pilih cache pasif melewati aplikasi aktif dan kandidat Deep yang membutuhkan tinjauan individual.
4. Klik temuan Deep yang didukung untuk memverifikasi berkas. Luma mengenali beberapa cache Chromium, shader, hasil build Rust dengan manifest dan metadata, serta node_modules dengan manifest dan lockfile. Folder yang belum dapat diverifikasi dan model AI tetap dilindungi. Sebagian direktori sistem, tautan dan berkas offline dilewati. Ukuran logis dapat berbeda dari ruang fisik yang kembali.
5. Tinjau pilihan sebelum menghapus. Penghapusan permanen melewati Recycle Bin. Perubahan lokal dan hasil kompilasi dapat hilang. Dependensi mungkin perlu diinstal ulang. Berkas baru atau berubah dilewati.
6. Simpan pekerjaan sebelum mengizinkan tutup paksa. Luma memakai Restart Manager untuk memeriksa hingga 128 berkas terkunci per lokasi. Aplikasi yang didukung diminta menutup secara normal. Setelah lima detik, proses yang masih mengunci dan lolos verifikasi dapat dihentikan paksa. Jika aplikasi masih aktif atau tidak didukung, tutup manual lalu pindai ulang.
7. Pilih Lepas hasil pemindaian di Pengaturan untuk membuang indeks dan katalog dari memori.

## Aplikasi, startup dan registry

Katalog membaca entri desktop, pintasan Start dan paket Windows melalui Windows PowerShell lokal saat halaman Aplikasi dimuat. Proses sementara ini memerlukan memori tambahan. Ikon yang tersedia digunakan kembali di Startup dan Pembersih. Estimasi ukuran bergantung pada data Windows. Klik ikon kotak pada hasil pembersihan untuk mencari aplikasi terkait.

Klik entri yang mendukung uninstall untuk meninjau program dan argumen yang akan dijalankan. Gunakan Pengaturan Windows untuk paket atau perintah yang tidak didukung, ambigu, atau memerlukan izin tambahan. Cek sisa melaporkan folder dengan nama yang sama di AppData dan Program Files setelah pendaftaran aplikasi hilang. Periksa isinya sendiri sebelum memutuskan apakah masih diperlukan.

Startup mengelola Run, Run32 dan folder Startup yang didukung. Pengaturan startup komputer dan pengarsipan HKLM dapat meminta izin administrator melalui UAC per tindakan. Luma tidak menjalankan seluruh antarmuka dengan hak admin.

Halaman Registry menampilkan kandidat entri uninstall yang kehilangan program penghapus di drive sistem. Pastikan aplikasi belum dipindahkan. Entri MSI, sistem dan NoRemove dilewati. Cadangan disalin dan diverifikasi di HKCU atau HKLM pada Software\Luma\ArchivedUninstall sebelum entri asli dihapus. OriginalKey menyimpan lokasi awal dan Values menyimpan nilai. Pemulihan dilakukan manual melalui Registry Editor. Berkas aplikasi tetap di tempatnya.

## Pengujian

Semua 12 tes Rust lulus. Pengujian memakai berkas dan entri registry sementara untuk tindakan yang mengubah data. UAC, penghentian paksa dan uninstall aplikasi pengguna belum diuji sampai eksekusi akhir.

Deep Scan lokal pada drive C memakai profil Developer dan AI. Angka berikut menunjukkan working set proses Luma dengan jendela terbuka.

| Build | Idle | Puncak | Hasil tampil | Durasi | Folder ditelusuri |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pengujian awal | 28,7 MiB | 31,1 MiB | 30,7 MiB | 12,9 detik | 230.545 |
| Rilis 0.6.0 | 25,4 MiB | 27,9 MiB | 27,5 MiB | 20,4 detik | 230.884 |

Pada build rilis, 477 hasil ditampilkan termasuk lokasi dilindungi, 7 lokasi cache terverifikasi dan 3.391 entri dilewati. Sampel alokasi privat tertinggi 9,8 MiB. Skrip membaca penghitung PeakWorkingSet64 Windows dan mengambil sampel sekitar setiap 150 ms. Pengujian ini tidak mencakup pemuatan katalog PowerShell, analisis seluruh drive sekaligus, atau penghapusan. Hasil dapat berbeda tergantung isi drive, beban sistem dan ukuran jendela.

## Pengembangan

Dari root proyek dengan Rust MSVC dan Windows SDK jalankan perintah berikut.

~~~powershell
cargo test --manifest-path native/Cargo.toml --release --locked
cargo build --manifest-path native/Cargo.toml --release --locked
.\native\benchmark.ps1
~~~

Hasil build berada di native/target/release/luma-native.exe. Mode --benchmark-deep menjalankan pemindaian drive C dengan Developer dan AI aktif, tanpa menyimpan preferensi. Mode ui-check khusus pengembangan menghasilkan gambar jendela lokal di native/target/ui-check yang dapat berisi nama aplikasi dan lokasi pribadi. Jangan sertakan gambar uji dalam distribusi.

[Made with Slint](https://slint.dev/) · Ikon [Lucide](https://lucide.dev/) sesuai LICENSE-lucide.txt.