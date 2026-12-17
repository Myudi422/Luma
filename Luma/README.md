# Luma 0.4.0 untuk Windows x64

Ekstrak paket lengkap lalu jalankan Luma.exe di samping WebView2Loader.dll. Paket portable memerlukan WebView2 dan belum ditandatangani. Matikan startup Luma sebelum memindahkan folder.

## Drive dan pembersihan

1. Pilih drive di Penyimpanan. Sidebar menunjukkan semua drive pilihan dan ruang kosong. Klik salah satu untuk membuka filter Pembersih.
2. Pindai cache memeriksa lokasi AppData yang didukung. Deep Scan menelusuri drive pilihan termasuk lokasi build dan dependensi. Beberapa direktori sistem, tautan dan file offline dilewati. Filter drive membatasi hasil dan tindakan hapus. Pilihan di drive lain tetap tersimpan sampai hasil diproses, dikosongkan atau dipindai ulang.
3. Deep Scan mulai tanpa pilihan. Centang temuan yang diizinkan untuk memeriksa file yang dapat dihapus. Luma memeriksa folder cache Chromium tertentu di AppData melalui file index, cache shader, folder target Rust dengan metadata dan manifest, serta node_modules dengan manifest dan lockfile yang dikenal. Folder lain, termasuk model AI, dapat dilihat tanpa tindakan hapus. Tombol kotak membantu menemukan aplikasi dan membuka konfirmasi uninstall jika nama cocok.
4. Periksa dialog terakhir. Filter nama, ukuran dan kategori mempertahankan pilihan sebelumnya dalam drive yang sama. Penghapusan permanen melewati Recycle Bin. Dependensi proyek mungkin harus diinstal ulang. Perubahan lokal dan binary hasil build dapat hilang. Luma menghapus berkas terverifikasi dan membiarkan struktur folder.
5. Untuk aplikasi aktif yang didukung, izinkan penutupan pada dialog hanya setelah menyimpan pekerjaan. Luma memeriksa hingga 128 file terkunci per lokasi dengan Restart Manager. Luma meminta jendela ditutup lalu menunggu hingga lima detik. Jika masih mengunci berkas, proses yang cocok dapat dihentikan paksa. Aplikasi yang tetap aktif, proses yang tidak dikenali, layanan, berkas yang berubah atau tidak dapat dibuka akan dilewati. Tutup manual lalu pindai ulang bila perlu.

## Startup dan hak administrator

Luma dapat dijalankan saat masuk Windows melalui Pengaturan atau Startup. Entri lainnya berasal dari Run, Run32 dan folder Startup. Status StartupApproved bergantung versi Windows. Entri komputer yang memerlukan administrator memicu UAC untuk tindakan tersebut. Luma tidak menaikkan izin WebView, eksekusi uninstaller atau pembersihan secara keseluruhan. Layanan dan scheduled tasks tidak dikelola.

## Aplikasi

Katalog membaca pendaftaran desktop dan menu Start secara lokal. Ikon dan pencocokan nama merupakan perkiraan. Ukuran aplikasi berasal dari EstimatedSize. Pintasan dengan target EXE yang hilang di drive sistem disaring jika tidak ada entri desktop. Uninstall memakai program terdaftar yang didukung. Gunakan Aplikasi Windows jika uninstaller memerlukan hak tambahan atau tidak dapat dipastikan. Cek sisa hanya mengukur folder bernama sama di AppData dan Program Files setelah entri uninstall hilang.

Arsipkan entri tersedia untuk kandidat registry tanpa subkey dengan executable uninstaller yang hilang di drive sistem, tanpa instalasi yang masih terdeteksi melalui InstallLocation. Entri MSI, sistem, NoRemove, dan lokasi meragukan dilewati. Pastikan aplikasi memang sudah dihapus. Arsip disimpan di HKCU atau HKLM pada Software\Luma\ArchivedUninstall. OriginalKey mencatat lokasi asli dan Values berisi salinan nilai. Pemulihan manual perlu pengetahuan registry. Tidak ada file program yang dihapus oleh pengarsipan.

## Ukuran dan memori

Analisis drive mengukur ukuran logis file yang terbaca. Ruang fisik dapat berbeda karena izin, kompresi, hard link dan cloud. Indeks dilepas ketika keluar dari Penyimpanan. Pengaturan → Lepas hasil membuang hasil pemindaian serta katalog. Preferensi dan riwayat ringkas disimpan secara lokal.

## Pengembangan

Gunakan Node 24 dan Rust stable Windows x64. Jalankan npm ci, npm run tauri dev, npm run check dan cargo test --manifest-path src-tauri/Cargo.toml. Build dengan npm run tauri build -- --no-bundle. Untuk uji antarmuka dengan backend simulasi, jalankan npm run build lalu node tests/render-smoke.cjs dan buka tests/smoke.html dalam profil browser uji terpisah. Judul PASS menandakan pengujian berhasil.
