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
    if w.get_leftover_mode() {
        localize!(get_pending, set_pending);
    }
    localize!(get_update_title, set_update_title);
    localize!(get_update_status, set_update_status);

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
        "Ringkasan" => "Overview",
        "Pembersih" => "Cleaner",
        "Penyimpanan" => "Storage",
        "Pengaturan" => "Settings",
        "Aplikasi" => "Apps",
        "Riwayat" => "History",
        "Alat berkas" => "File tools",
        "Ruang penyimpanan dan aktivitas lokal" => "Storage and recent activity",
        "Pilih lokasi yang ingin dibersihkan." => "Choose what to clean.",
        "Pilih drive atau telusuri ukuran folder." => "Select a drive or browse folders.",
        "Perubahan berlaku saat masuk berikutnya." => "Changes apply at the next sign-in.",
        "Atur cakupan pemindaian lokal." => "Manage appearance and local scans.",
        "Klik aplikasi untuk Uninstall + Deep Clean atau bersihkan data app." => "Select an app to uninstall or clear its data.",
        "Pindai & hapus registry error secara aman dengan cadangan otomatis." => "Review registry errors with automatic backups.",
        "Menyimpan maks. 100 aktivitas terbaru secara otomatis." => "Your last 100 activities are saved locally.",
        "Pilih folder lokal untuk dianalisis." => "Enter a local folder path to analyze.",
        "Semua ukuran" => "All sizes",
        "Terbesar" => "Largest",
        "Terkecil" => "Smallest",
        "Nama A–Z" => "Name A–Z",
        "Semua drive" => "All drives",
        "Daftar drive" => "Drives",
        "Pilih drive" => "Select drive",
        "Centang drive untuk menambahkannya ke sidebar." => "Check drives to include them in scans.",
        "Pilih Pindai cache atau Deep Scan untuk memulai." => "Select Scan cache or Deep Scan to begin.",
        "Lihat penggunaan ruang per jenis berkas." => "See how much space each file type uses.",
        "Mulai 10 MB. Cari ekstensi seperti .mp4 untuk menyaring jenis." => "Starts at 10 MB. Search for an extension like .mp4 to filter by type.",
        "Cari node_modules, target, .venv, .next dan build Gradle." => "Find node_modules, target, .venv, .next and Gradle builds.",
        "Berkas identik dikelompokkan. Satu salinan dilindungi." => "Identical files are grouped. One copy is protected.",
        "Cache pip, editor dan hasil build" => "Package, editor and build caches",
        "Alat AI" => "AI tools",
        "Cache tampilan aplikasi AI" => "AI application caches",
        "Tampilkan layar pembuka" => "Show welcome screen",
        "Pilih profil dan drive kembali" => "Choose profiles and drives again",
        "Lepas hasil pemindaian" => "Release scan results",
        "Kosongkan indeks dari RAM tanpa menghapus berkas" => "Free memory without deleting files",
        "Buka Luma saat masuk Windows" => "Start Luma at sign-in",
        "Startup pengguna saat ini" => "Current user startup",
        "Belum ada aktivitas yang cocok." => "No matching activity.",
        "←   Kembali ke folder induk" => "←   Parent folder",
        "Risiko rendah dipilih. Tinjau cache developer dan AI secara terpisah." => "Low-risk caches selected. Review developer and AI caches separately.",
        "Pembersihan" => "Cleanup",
        "Sistem" => "System",
        "Aktif" => "Active",
        "Nonaktif" => "Off",
        "Harian" => "Daily",
        "Dilindungi" => "Protected",
        "Rendah" => "Low risk",
        "Tinjau" => "Review",
        "Dipantau" => "Selected",
        "Hanya baca" => "Read only",
        "Gambar" => "Images",
        "Arsip" => "Archives",
        "Dokumen" => "Documents",
        "Lainnya" => "Other",
        "Keluarkan" => "Remove",
        "Abaikan" => "Ignore",
        "Entri komputer dapat meminta izin administrator." => "Machine entries may require administrator privileges.",
        "Ukuran estimasi dari Windows" => "Sizes estimated by Windows",
        "Belum ada pemindaian pada sesi ini." => "No scans this session.",
        "Deep Scan sedang berjalan…" => "Deep scan in progress…",
        "Memeriksa cache…" => "Scanning caches…",
        "Memeriksa lokasi…" => "Checking location…",
        "Menghitung ukuran folder…" => "Calculating sizes…",
        "Menghapus berkas terpilih…" => "Deleting selected files…",
        "Memeriksa berkas…" => "Scanning files…",
        "Pilih folder lokal yang valid." => "Enter a valid local folder.",
        "Pemindaian dibatalkan" => "Scan canceled",
        "Hapus Permanen" => "Delete permanently",
        "Hapus permanen?" => "Delete permanently?",
        "Hapus Folder Permanen" => "Delete folder",
        "Hapus Folder Saja" => "Folder only",
        "Deep Scan Sisa & Registry" => "Scan leftovers",
        "Uninstall + Hapus Total" => "Uninstall + Deep Clean",
        "Force Hapus Total" => "Force removal",
        "Data & Cache Saja" => "Data & cache only",
        "Bersihkan Riwayat" => "Clear history",
        "Bersihkan semua riwayat?" => "Clear history?",
        "Bersihkan Registry Error?" => "Clean registry errors?",
        "Cadangkan & arsipkan" => "Back up and archive",
        "Pulihkan Registry" => "Restore registry",
        "Lanjutkan" => "Continue",
        "Klik Pindai Registry Error untuk memeriksa masalah registry." => "Scan for registry errors to begin.",
        "Belum ada cadangan registry yang tersimpan." => "No registry backups yet.",
        "Tidak ada aplikasi yang cocok." => "No matching apps.",
        "Registry bersih · Tidak ditemukan error." => "No registry errors found.",
        "Pembersih cache harian/developer/AI, uninstaller + Deep Clean, analisis disk, dan Registry Error Cleaner native untuk Windows." => "Native Windows cache cleaner, deep uninstaller, storage analyzer and registry manager.",
        "Memeriksa pembaruan di GitHub…" => "Checking GitHub for updates…",
        "Klik Cek Pembaruan untuk memeriksa rilis terbaru di GitHub." => "Click Check updates to check GitHub Releases.",
        "Belum ada rilis publik di GitHub Releases." => "No public releases yet.",
        "Hasil pemindaian dilepas." => "Scan results released.",
        "Tutup aplikasi terkait lalu pindai ulang." => "Close the related app and scan again.",
        "Tidak ada cache yang cocok dengan drive ini." => "No matching cache on this drive.",
        "Pekerjaan terhenti." => "Task stopped.",
        "Menunggu Windows…" => "Waiting for Windows…",
        "Analisis dibatalkan" => "Analysis canceled",
        "Startup diperbarui." => "Startup updated.",
        "Lokasi tidak lagi ditemukan di disk." => "Location no longer found.",
        "Folder sistem Windows dilindungi dan tidak dapat dihapus." => "Windows system folders are protected.",
        "App Paths Rusak" => "Invalid app paths",
        "Startup Rusak" => "Invalid startup",
        "Uninstaller Usang" => "Stale uninstaller",
        "Riwayat EXE Usang" => "Stale EXE history",
        "MUI Cache Usang" => "Stale MUI cache",
        "Berkas" => "File",
        "Path tidak valid" => "Invalid path",
        "Permintaan administrator dibatalkan atau ditolak." => "The administrator request was canceled or denied.",
        "Windows menolak perubahan atau entri sudah berubah. Perbarui daftar." => "Windows denied the change or the entry changed. Refresh the list.",
        "Windows tidak ditemukan" => "Windows installation not found",
        "Inventaris aplikasi tidak dapat dibaca." => "Unable to read the list of installed apps.",
        "Hasil kedaluwarsa. Pindai ulang." => "These results have expired. Scan again.",
        "Dependensi akan diinstal ulang secara manual. Perubahan lokal bisa hilang." => "You will need to reinstall dependencies manually. Local changes may be lost.",
        "Output kompilasi termasuk binary akan dihapus." => "Build output including binaries will be deleted.",
        "Cache grafis/web. Tutup aplikasi terkait terlebih dahulu." => "Graphics and web caches. Close the related apps first.",
        "Cache kode browser. Tutup aplikasi terkait terlebih dahulu." => "Browser code cache. Close the browser first.",
        "Hanya isi Cache_Data. Tutup aplikasi terkait terlebih dahulu." => "Only the contents of Cache_Data. Close the related apps first.",
        "Cache shader akan dibangun ulang." => "The shader cache will be rebuilt.",
        "Folder terpilih tidak dapat dihapus (terkunci/dilindungi)." => "The selected folders are locked or protected and could not be deleted.",
        "Membaca aplikasi dan ikon Windows…" => "Loading Windows apps and icons…",
        "Riwayat aktivitas dikosongkan." => "Activity history cleared.",
        "Memindai folder sisa lama di AppData & ProgramData…" => "Scanning AppData and ProgramData for leftovers…",
        "Sisa Aplikasi Lama" => "Old app leftovers",
        "Memindai Registry Error Windows…" => "Scanning the Windows registry for errors…",
        "Entri tidak lagi memenuhi syarat" => "This entry is no longer eligible.",
        "Lokasi entri berubah. Muat ulang." => "The entry has moved. Refresh the list.",
        "Ada beberapa entri dengan nama sama" => "Multiple entries have the same name.",
        "Entri berubah" => "The entry has changed.",
        "Cadangan tidak lengkap" => "The backup is incomplete.",
        "Identitas cadangan registry tidak valid." => "Invalid registry backup ID.",
        "Lokasi pemulihan registry tidak valid." => "Invalid registry restore location.",
        "Path uninstaller tidak valid." => "Invalid uninstaller path.",
        "Permintaan administrator dibatalkan atau uninstaller gagal dijalankan." => "The administrator request was canceled or the uninstaller could not start.",
        "Nama paket Windows tidak valid." => "Invalid Windows package name.",
        "Paket Windows tidak dapat dihapus atau dilindungi sistem." => "The Windows package could not be removed or is protected by the system.",
        "Aplikasi tidak lagi terdaftar." => "The app is no longer registered.",
        "Uninstaller ini tidak dapat dijalankan otomatis." => "This uninstaller must be run manually.",
        "Perintah uninstall berubah. Muat ulang daftar aplikasi." => "The uninstall command has changed. Refresh the app list.",
        "Uninstall dibatalkan atau belum selesai." => "The uninstall was canceled or is still in progress.",
        "Shortcut Desktop" => "Desktop shortcut",
        "Shortcut Desktop (Publik)" => "Public desktop shortcut",
        "Shortcut Menu Start" => "Start menu shortcut",
        "Shortcut Menu Start (Komputer)" => "Start menu shortcut (all users)",
        "Folder instalasi tersisa" => "Leftover installation folder",
        "Folder Programs (Pengguna)" => "Programs folder (current user)",
        "Folder Program Files" => "Program Files folder",
        "Folder Program Files (x86)" => "Program Files (x86) folder",
        "Shortcut Menu Start aplikasi" => "App shortcut in the Start menu",
        "Scheduled Task tersisa (UAC)" => "Leftover scheduled task (UAC)",
        "Windows tidak menyimpan perubahan." => "Windows did not save the change.",
        "Lokasi Luma tidak valid" => "Invalid Luma location",
        "Entri berubah atau dilindungi Windows. Perbarui daftar." => "The entry changed or is protected by Windows. Refresh the list.",
        "Nama startup Luma sudah digunakan." => "The startup name Luma is already in use.",
        "Tidak dapat terhubung ke GitHub. Periksa koneksi internet." => "Could not reach GitHub. Check your internet connection.",
        "Respons pembaruan GitHub tidak valid." => "Invalid update response from GitHub.",
        "URL unduhan pembaruan tidak valid atau tidak berasal dari GitHub resmi." => "The update URL is invalid or is not an official GitHub download.",
        "Unduhan pembaruan gagal. Coba unduh manual dari halaman GitHub Release." => "Update download failed. Download Luma manually from GitHub Releases.",
        "File unduhan tidak ditemukan." => "Downloaded file not found.",
        "File pembaruan tidak valid (bukan executable Windows yang utuh)." => "The update is not a complete Windows executable.",
        "Tautan tidak valid." => "Invalid link.",
        "Cadangan" => "Backup",
        "Pulihkan" => "Restore",
        "Semua" => "All",
        "Pengguna" => "User",
        "Komputer" => "Computer",
        "Ukuran estimasi Windows" => "Windows size estimates",
        "Klik Hapus sisa" => "Click Delete selected",
        "Centang lalu klik Hapus terpilih" => "Select entries and click Delete selected",
        "Pindai Sisa & Data" => "Scan leftovers and data",
        "Pindai ulang" => "Scan again",
        "Lokasi dilindungi" => "Protected location",
        "Lokasi berubah" => "Location changed",
        "Tidak ada berkas yang dapat dihapus" => "No files can be removed",
        "Paket Windows" => "Windows apps",
        "Menu Start" => "Start Menu",
        "Folder Shortcut Desktop" => "Desktop shortcut folder",
        "Folder Shortcut Desktop (Publik)" => "Public desktop shortcut folder",
        "Folder Shortcut Menu Start" => "Start menu shortcut folder",
        "Folder Shortcut Menu Start (Komputer)" => "Start menu shortcut folder (all users)",
        "Folder instalasi" => "Installation folder",
        "Siap memindai" => "Ready to scan",
        "Maks. 100 entri" => "Last 100 entries",
        "Langkah 2/2" => "Step 2/2",
        "Sisa Lama" => "Old leftovers",
        "Simpan" => "Keep",
        "Salinan" => "Copy",
        "Data ProgramData" => "ProgramData files",
        "1 berkas" => "1 file",
        "1 hasil" => "1 result",
        "1 lokasi cache" => "1 cache location",
        "1 lokasi" => "1 location",
        "1 hari" => "1 day",
        "1 folder terpilih" => "1 selected folder",
        "1 item terpilih" => "1 selected item",
        "1 registry terpilih" => "1 registry entry selected",
        "1 berkas dihapus" => "1 file deleted",
        "1 cadangan tersedia" => "1 backup available",
        _ => return dynamic(s),
    }.into()
}

// Match complete messages, keeping the interpolated name or OS error untouched.
const MESSAGES: &[(&str,&str,&str)] = &[
    ("Memindai sisa berkas & registry untuk ", "…", "Scanning for leftover files and registry entries for {}…"),
    ("Memindai data & cache ", "…", "Scanning data and cache for {}…"),
    ("Menjalankan uninstaller ", "…", "Running the uninstaller for {}…"),
    ("Memindai sisa berkas & registry ", "…", "Scanning leftover files and registry entries for {}…"),
    ("Memindai folder, shortcut & registry ", "…", "Scanning folders, shortcuts and registry entries for {}…"),
    ("Menghapus folder ", "…", "Deleting folder {}…"),
    ("Memindai folder, cache & registry ", "…", "Scanning folders, cache and registry entries for {}…"),
    ("Menghapus ", " folder terpilih…", "Deleting {} selected folders…"),
    ("Membersihkan sisa ", "…", "Cleaning up leftovers for {}…"),
    ("Menghapus ", " registry error…", "Removing {} registry errors…"),
    ("Memperbarui Luma ke ", "", "Updating Luma to {}"),
    ("Gagal memeriksa pembaruan: ", "", "Could not check for updates: {}"),
    ("Gagal mengunduh pembaruan: ", "", "Could not download the update: {}"),
    ("Gagal menyiapkan pemasang pembaruan: ", "", "Could not prepare the update installer: {}"),
    ("Gagal menjalankan pemasang pembaruan: ", "", "Could not start the update installer: {}"),
    ("Gagal menjalankan Remove-AppxPackage: ", "", "Could not run Remove-AppxPackage: {}"),
    ("Gagal uninstall paket: ", "", "Package removal failed: {}"),
    ("Gagal menjalankan uninstaller: ", "", "Could not run the uninstaller: {}"),
    ("Uninstaller selesai dengan kode ", " (mungkin dibatalkan).", "Uninstaller exited with code {} (possibly canceled)."),
    ("Versi terbaru ", " siap diunduh dari GitHub Releases. Klik Update Otomatis untuk mengganti aplikasi secara langsung.", "Version {} is ready to download from GitHub Releases. Click Update now to install it."),
    ("Versi baru ", " tersedia untuk dipasang!", "Version {} is ready to install."),
    ("Versi baru ", " tersedia! Klik Update Otomatis.", "Version {} is available. Click Update now."),
    ("Mengunduh Luma ", " dari GitHub…", "Downloading Luma {} from GitHub…"),
    ("Luma v", " sudah merupakan versi terbaru.", "Luma v{} is up to date."),
    ("Luma v", " terpasang.", "Luma v{} is installed."),
    ("Pembaruan Tersedia (", ")", "Update available ({})"),
    ("Hasil untuk drive ", "", "Results for drive {}"),
    ("Tidak ada sisa berkas atau registry untuk ", ".", "No leftover files or registry entries for {}."),
    ("Tidak ditemukan sisa berkas/registry untuk ", ".", "No leftover files or registry entries found for {}."),
    ("Entri ", " dicadangkan dan diarsipkan.", "Backed up and archived {}."),
    ("Cadangan registry ", " berhasil dipulihkan.", "Restored the registry backup for {}."),
    ("Folder ", " tidak dapat dihapus (masih terkunci/dilindungi).", "Could not delete folder {} because it is locked or protected."),
    ("", " berhasil dihapus tanpa sisa berkas/registry.", "{} was uninstalled with no leftover files or registry entries."),
    ("Startup ", " diperbarui.", "Updated startup settings for {}."),
    ("Startup ", " diperbarui", "Updated startup settings for {}"),
    ("Hapus ", " folder terpilih?", "Delete {} selected folders?"),
    ("Kelola Folder ", "", "Manage folder {}"),
    ("Kelola ", "", "Manage {}"),
    ("Folder Aplikasi: ", "", "App folder: {}"),
    ("Pulihkan ", "?", "Restore {}?"),
    ("Aktifkan ", "?", "Enable {}?"),
    ("Nonaktifkan ", "?", "Disable {}?"),
    ("Arsipkan ", "?", "Archive {}?"),
    ("Cache Paket Windows (", ")", "Windows package cache ({})"),
    ("Entri Uninstall tersisa (", ")", "Leftover uninstall entry ({})"),
    ("Kunci Registry Software (", ")", "Software registry key ({})"),
    ("Kunci Registry Penerbit (", ")", "Publisher registry key ({})"),
    ("Entri Startup tersisa (", ")", "Leftover startup entry ({})"),
    ("", " cadangan tersedia untuk dipulihkan", "{} backups available to restore"),
    ("", " cadangan tersedia", "{} backups available"),
    ("", " berkas siap ditinjau.", "{} files ready for review."),
    ("", " entri dilewati", "{} entries skipped"),
    ("", " entri usang", "{} stale entries"),
    ("", " registry error ditemukan", "{} registry errors found"),
    ("", " item sisa ditemukan untuk ditinjau", "{} leftovers ready for review"),
    ("", " sisa berkas & registry ditemukan", "{} leftover files and registry entries found"),
    ("", " folder terpilih", "{} selected folders"),
    ("", " item terpilih", "{} selected items"),
    ("", " registry terpilih", "{} registry entries selected"),
    ("", " folder (aplikasi tetap terinstal)", "{} folders (app stays installed)"),
    ("", " sisa siap dihapus", "{} leftovers ready to remove"),
    ("", " lokasi cache", "{} cache locations"),
    ("", " lokasi", "{} locations"),
    ("", " berkas dihapus", "{} files deleted"),
    ("", " folder diperiksa", "{} folders checked"),
    ("", " folder ditelusuri", "{} folders scanned"),
    ("", " folder dihapus", "{} folders deleted"),
    ("", " entri dihapus", "{} entries deleted"),
    ("", " proses dilepas", "{} processes unlocked"),
    ("", " gagal", "{} failed"),
    ("", " dilewati", "{} skipped"),
    ("", " ditutup paksa", "{} forced closed"),
    ("", " hasil", "{} results"),
    ("", " hari", "{} days"),
    ("", " berkas", "{} files"),
    ("", " kosong", "{} free"),
    ("", " tersedia", "{} available"),
    ("", " tersimpan", "{} saved"),
    ("", " temuan lain", "{} other findings"),
    ("Analisis ", "", "Analysis {}"),
    ("", " registry dihapus", "{} registry entries removed"),
    ("", " task dihapus", "{} tasks removed"),
    ("", " task", "{} tasks"),
    ("", " proses dilepas dihapus", "{} processes unlocked"),
    ("Folder Programs (Pengguna) (", ")", "Programs folder (current user) ({})"),
    ("Folder Program Files (x86) (", ")", "Program Files (x86) folder ({})"),
    ("Folder Program Files (", ")", "Program Files folder ({})"),
    ("Data AppData (", ")", "AppData files ({})"),
    ("Data ProgramData (", ")", "ProgramData files ({})"),
];

fn dynamic(s: &str) -> String {
    if std::path::Path::new(s).is_absolute() && !s.contains(" · ") {
        return s.to_owned();
    }
    // The orphan scanner uses this internal label in place of an app name.
    if s.contains("Sisa Aplikasi Lama") {
        return translate(&s.replace("Sisa Aplikasi Lama", "Old app leftovers"));
    }
    // Activity entries are saved in Indonesian so changing language also
    // updates existing records. Translate independent fields individually.
    for sep in ["  ·  ", " · "] {
        if s.contains(sep) {
            return s.split(sep).map(translate).collect::<Vec<_>>().join(sep);
        }
    }
    if s.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && [" B", " KB", " MB", " GB", " TB"]
            .iter()
            .any(|unit| s.ends_with(unit))
        && !s.contains(" kosong dari ")
    {
        return s.to_owned();
    }
    for &(prefix, suffix, english) in MESSAGES {
        if let Some(value) = s.strip_prefix(prefix).and_then(|v| v.strip_suffix(suffix)) {
            return english.replace("{}", value);
        }
    }
    for (id, en) in [
        (" kosong dari ", " free of "),
        (" folder dihapus (", " folders deleted ("),
        (" dihapus (", " deleted ("),
        (" berkas/folder (", " files/folders ("),
        (" item ditemukan untuk ", " items found for "),
    ] {
        if let Some((a, b)) = s.split_once(id) {
            return format!("{a}{en}{b}");
        }
    }
    // An uninstall result may include a second, app-specific error message.
    if let Some((app, reason)) = s.split_once(": ") {
        if !reason.contains(": ") || reason.starts_with("Gagal ") {
            return format!("{app}: {}", translate(reason));
        }
    }
    s.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localized_activity_and_paths() {
        for (source, expected) in [
            (
                "5 lokasi cache · 12 folder ditelusuri · 3 dilewati",
                "5 cache locations · 12 folders scanned · 3 skipped",
            ),
            (
                "2 registry error ditemukan · Centang lalu klik Hapus terpilih",
                "2 registry errors found · Select entries and click Delete selected",
            ),
            (
                "Langkah 2/2 · Deep Clean: Demo  ·  2 sisa siap dihapus",
                "Step 2/2 · Deep Clean: Demo  ·  2 leftovers ready to remove",
            ),
            (
                "Versi baru v1.4.0 tersedia! Klik Update Otomatis.",
                "Version v1.4.0 is available. Click Update now.",
            ),
            (
                "Gagal mengunduh pembaruan: timeout",
                "Could not download the update: timeout",
            ),
            (
                "Maks. 100 entri · 4 tersimpan",
                "Last 100 entries · 4 saved",
            ),
            (
                "Memindai data & cache Aplikasi Demo…",
                "Scanning data and cache for Aplikasi Demo…",
            ),
            (
                "Entri Startup tersisa (HKCU)",
                "Leftover startup entry (HKCU)",
            ),
            ("1,0 GB kosong dari 2,0 GB", "1,0 GB free of 2,0 GB"),
            (
                "Deep Clean Sisa Aplikasi Lama?",
                "Deep Clean Old app leftovers?",
            ),
            ("#3 · Salinan", "#3 · Copy"),
            (r"C:\Data\Aplikasi\1 berkas", r"C:\Data\Aplikasi\1 berkas"),
        ] {
            assert_eq!(translate(source), expected)
        }
    }
    #[test]
    fn template_catalog_is_valid() {
        for &(prefix, suffix, text) in MESSAGES {
            assert_eq!(text.matches("{}").count(), 1);
            assert_eq!(
                translate(&format!("{prefix}Demo{suffix}")),
                text.replace("{}", "Demo")
            );
        }
    }
}
