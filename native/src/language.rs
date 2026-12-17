use super::*;
pub fn system_dark() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .unwrap_or(1)
        == 0
}
pub fn render(w: &MainWindow) {
    macro_rules! localize {
        ($get:ident,$set:ident) => {
            w.$set(translate(&w.$get()).into())
        };
    }
    localize!(get_headline, set_headline);
    localize!(get_subtitle, set_subtitle);
    localize!(get_status, set_status);
    localize!(get_selection, set_selection);
    localize!(get_filter, set_filter);
    localize!(get_sort, set_sort);
    localize!(get_minimum, set_minimum);
    localize!(get_total_free, set_total_free);
    localize!(get_pending, set_pending);
    localize!(get_update_title, set_update_title);
    localize!(get_update_status, set_update_status);
    localize!(get_update_notes, set_update_notes);
    if w.get_prompt() {
        localize!(get_prompt_title, set_prompt_title);
        localize!(get_prompt_action, set_prompt_action);
        localize!(get_prompt_alt, set_prompt_alt);
    }
}
pub fn translate(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    match s {
        "Ringkasan"=>"Overview",
        "Pembersih"=>"Cleaner",
        "Penyimpanan"=>"Storage",
        "Pengaturan"=>"Settings",
        "Aplikasi"=>"Apps",
        "Riwayat"=>"History",
        "Alat berkas"=>"File tools",
        "Ruang penyimpanan dan aktivitas lokal"=>"Storage and recent activity",
        "Pilih lokasi yang ingin dibersihkan."=>"Choose what to clean.",
        "Pilih drive atau telusuri ukuran folder."=>"Select a drive or browse folders.",
        "Perubahan berlaku saat masuk berikutnya."=>"Changes apply at the next sign-in.",
        "Atur cakupan pemindaian lokal."=>"Manage appearance and local scans.",
        "Klik aplikasi untuk Uninstall + Deep Clean atau bersihkan data app."=>"Select an app to uninstall or clear its data.",
        "Pindai & hapus registry error secara aman dengan cadangan otomatis."=>"Review registry errors with automatic backups.",
        "Menyimpan maks. 100 aktivitas terbaru secara otomatis."=>"Your last 100 activities are saved locally.",
        "Pilih folder lokal untuk dianalisis."=>"Enter a local folder path to analyze.",
        "Semua ukuran"=>"All sizes",
        "Terbesar"=>"Largest",
        "Terkecil"=>"Smallest",
        "Nama A–Z"=>"Name A–Z",
        "Semua drive"=>"All drives",
        "Daftar drive"=>"Drives",
        "Pilih drive"=>"Select drive",
        "Centang drive untuk menambahkannya ke sidebar."=>"Check drives to include them in scans.",
        "Pilih Pindai cache atau Deep Scan untuk memulai."=>"Select Scan cache or Deep Scan to begin.",
        "Lihat penggunaan ruang per jenis berkas."=>"See how much space each file type uses.",
        "Mulai 10 MB. Cari ekstensi seperti .mp4 untuk menyaring jenis."=>"Starts at 10 MB. Search for an extension like .mp4 to filter by type.",
        "Cari node_modules, target, .venv, .next dan build Gradle."=>"Find node_modules, target, .venv, .next and Gradle builds.",
        "Berkas identik dikelompokkan. Satu salinan dilindungi."=>"Identical files are grouped. One copy is protected.",
        "Cache pip, editor dan hasil build"=>"Package, editor and build caches",
        "Alat AI"=>"AI tools",
        "Cache tampilan aplikasi AI"=>"AI application caches",
        "Tampilkan layar pembuka"=>"Show welcome screen",
        "Pilih profil dan drive kembali"=>"Choose profiles and drives again",
        "Lepas hasil pemindaian"=>"Release scan results",
        "Kosongkan indeks dari RAM tanpa menghapus berkas"=>"Free memory without deleting files",
        "Buka Luma saat masuk Windows"=>"Start Luma at sign-in",
        "Startup pengguna saat ini"=>"Current user startup",
        "Belum ada aktivitas yang cocok."=>"No matching activity.",
        "←   Kembali ke folder induk"=>"←   Parent folder",
        "Risiko rendah dipilih. Tinjau cache developer dan AI secara terpisah."=>"Low-risk caches selected. Review developer and AI caches separately.",
        "Pembersihan"=>"Cleanup",
        "Sistem"=>"System",
        "Aktif"=>"Active",
        "Nonaktif"=>"Off",
        "Harian"=>"Daily",
        "Dilindungi"=>"Protected",
        "Rendah"=>"Low risk",
        "Tinjau"=>"Review",
        "Dipantau"=>"Selected",
        "Hanya baca"=>"Read only",
        "Gambar"=>"Images",
        "Arsip"=>"Archives",
        "Dokumen"=>"Documents",
        "Lainnya"=>"Other",
        "Keluarkan"=>"Remove",
        "Abaikan"=>"Ignore",
        "Entri komputer dapat meminta izin administrator."=>"Machine entries may require administrator privileges.",
        "Ukuran estimasi dari Windows"=>"Sizes estimated by Windows",
        "Belum ada pemindaian pada sesi ini."=>"No scans this session.",
        "Deep Scan sedang berjalan…"=>"Deep scan in progress…",
        "Memeriksa cache…"=>"Scanning caches…",
        "Memeriksa lokasi…"=>"Checking location…",
        "Menghitung ukuran folder…"=>"Calculating sizes…",
        "Menghapus berkas terpilih…"=>"Deleting selected files…",
        "Memeriksa berkas…"=>"Scanning files…",
        "Pilih folder lokal yang valid."=>"Enter a valid local folder.",
        "Pemindaian dibatalkan"=>"Scan canceled",
        "Hapus Permanen"=>"Delete permanently",
        "Hapus permanen?"=>"Delete permanently?",
        "Hapus Folder Permanen"=>"Delete folder",
        "Hapus Folder Saja"=>"Folder only",
        "Deep Scan Sisa & Registry"=>"Scan leftovers",
        "Uninstall + Hapus Total"=>"Uninstall + Deep Clean",
        "Force Hapus Total"=>"Force removal",
        "Data & Cache Saja"=>"Data & cache only",
        "Bersihkan Riwayat"=>"Clear history",
        "Bersihkan semua riwayat?"=>"Clear history?",
        "Bersihkan Registry Error?"=>"Clean registry errors?",
        "Cadangkan & arsipkan"=>"Back up and archive",
        "Pulihkan Registry"=>"Restore registry",
        "Lanjutkan"=>"Continue",
        "Klik Pindai Registry Error untuk memeriksa masalah registry."=>"Scan for registry errors to begin.",
        "Belum ada cadangan registry yang tersimpan."=>"No registry backups yet.",
        "Tidak ada aplikasi yang cocok."=>"No matching apps.",
        "Registry bersih · Tidak ditemukan error."=>"No registry errors found.",
        "Pembersih cache harian/developer/AI, uninstaller + Deep Clean, analisis disk, dan Registry Error Cleaner native untuk Windows."=>"Native Windows cache cleaner, deep uninstaller, storage analyzer and registry manager.",
        "Memeriksa pembaruan di GitHub…"=>"Checking GitHub for updates…",
        "Klik Cek Pembaruan untuk memeriksa rilis terbaru di GitHub."=>"Click Check updates to check GitHub Releases.",
        "Belum ada rilis publik di GitHub Releases."=>"No public releases yet.",
        "Hasil pemindaian dilepas."=>"Scan results released.",
        "Tutup aplikasi terkait lalu pindai ulang."=>"Close the related app and scan again.",
        "Tidak ada cache yang cocok dengan drive ini."=>"No matching cache on this drive.",
        "Pekerjaan terhenti."=>"Task stopped.",
        "Menunggu Windows…"=>"Waiting for Windows…",
        "Analisis dibatalkan"=>"Analysis canceled",
        "Startup diperbarui."=>"Startup updated.",
        "Lokasi tidak lagi ditemukan di disk."=>"Location no longer found.",
        "Folder sistem Windows dilindungi dan tidak dapat dihapus."=>"Windows system folders are protected.",
        "App Paths Rusak"=>"Invalid app paths",
        "Startup Rusak"=>"Invalid startup",
        "Uninstaller Usang"=>"Stale uninstaller",
        "Riwayat EXE Usang"=>"Stale EXE history",
        "MUI Cache Usang"=>"Stale MUI cache",
        "Berkas"=>"File",
        _=>{
            let mut msg=s.to_owned();
            for (from,to) in [
                (" sudah merupakan versi terbaru.", " is up to date."),
                ("Versi baru ", "Version "),
                (" tersedia untuk dipasang!", " is ready to install."),
                (" tersedia! Klik Update Otomatis.", " available. Click Update now."),
                ("Mengunduh Luma ", "Downloading Luma "),
                (" dari GitHub…", " from GitHub…"),
                ("Pindai Sisa & Data", "Scan leftovers and data"),
                ("Folder Aplikasi", "App folder"),
                ("Pindai ulang", "Scan again"),
                ("Lokasi dilindungi", "Protected location"),
                ("Lokasi berubah", "Location changed"),
                ("Tidak ada berkas yang dapat dihapus", "No files can be removed"),
                ("Paket Windows", "Windows apps"),
                ("Menu Start", "Start Menu"),
                (" entri dihapus", " entries deleted"),
                (" proses dilepas", " processes unlocked"),
                (" folder dihapus", " folders deleted"),
                (" gagal", " failed"),
                (" berkas/folder", " files/folders"),
                (" dihapus", " deleted"),
                (" kosong dari ", " free of "),
                (" kosong", " free"),
                (" tersedia", " available"),
                (" lokasi cache", " cache locations"),
                (" lokasi ·", " locations ·"),
                (" dilewati", " skipped"),
                (" berkas dihapus", " files deleted"),
                (" ditutup paksa", " forced closed"),
                (" hasil", " results"),
                (" hari · ", " days · "),
                (" · Salinan", " · Copy"),
                (" · Simpan", " · Keep"),
                (" folder diperiksa", " folders checked"),
                (" folder ditelusuri", " folders scanned"),
                (" terpilih", " selected"),
                (" berkas", " files"),
                (" terpasang.", " installed."),
                ("Pembaruan Tersedia", "Update available"),
                ("Maks. 100 entri", "Last 100 entries"),
                (" tersimpan", " saved"),
                ("Siap memindai", "Ready to scan"),
                (" cadangan", " backups"),
                ("Pengguna ·", "User ·"),
                ("Komputer ·", "Machine ·"),
                (" diperbarui", " updated"),
                ("Analisis ", "Analysis "),
                ("Kelola ", "Manage "),
                ("Pulihkan ", "Restore "),
                ("Aktifkan ", "Enable "),
                ("Nonaktifkan ", "Disable "),
                ("Arsipkan ", "Archive "),
                ("Hapus ", "Delete "),
                (" folder terpilih", " selected folders"),
                (" registry error ditemukan · Centang lalu klik Hapus terpilih", " errors found · Select and delete"),
                (" temuan lain", " other findings"),
                (" entri usang · Ukuran estimasi Windows", " stale entries · Windows estimates")
            ] {
                if let Some(pos)=msg.find(from){if !msg[..pos].contains('\\'){msg.replace_range(pos..pos+from.len(),to);}}
            }
            return msg
        }
    }.into()
}
