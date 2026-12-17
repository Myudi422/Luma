use super::*;
pub const CATEGORIES: [&str; 5] = ["Semua", "Harian", "Developer", "AI", "Deep Scan"];
pub const SOURCES: [&str; 4] = ["Semua", "Desktop", "Menu Start", "Paket Windows"];
pub const HISTORY_FILTERS: [&str; 5] = ["Semua", "Pembersihan", "Aplikasi", "Registry", "Sistem"];
pub const SIZES: [u64; 5] = [0, 10, 100, 500, 1024];

pub enum Prompt {
    Files(Vec<usize>, String),
    AppAction(catalog::App, Option<remove::UninstallTarget>),
    FolderAction {
        node_id: usize,
        name: String,
        path: String,
        bytes: u64,
        detected_app: Option<catalog::App>,
        has_uninstaller: bool,
    },
    DeleteFolders(Vec<(usize, remove::Leftover)>),
    CleanLeftovers(String, Vec<remove::Leftover>),
    CleanRegistry(Vec<remove::Leftover>),
    ClearHistory,
    Archive(String, bool, String),
    Restore(orphan::BackupEntry),
    Startup(String, String, bool),
}

impl Prompt {
    pub fn english_body(&self) -> String {
        match self {
            Self::Files(_,body)=>body.clone(),
            Self::AppAction(app,target)=>{
                let action=match target {
                    Some(remove::UninstallTarget::Desktop(exe,args))=>format!("Run the official uninstaller and scan for leftover files, shortcuts, registry entries and tasks.\n\n{} {args}",exe.display()),
                    Some(remove::UninstallTarget::Appx(pkg))=>format!("Remove Windows package {pkg} and scan for leftovers."),
                    None=>"No standard uninstaller was found. Force removal scans installation folders, shortcuts, AppData and the registry for removal.".into()
                };
                format!("{} · {} {}\n{}\n\n{action}\n\nData & cache only clears app data without uninstalling the app.",language::translate(&app.source),app.publisher,app.version,app.install_location)
            }
            Self::FolderAction{path,bytes,detected_app,has_uninstaller,..}=>format!("{} · {}\n{}\n\nDeleting this folder permanently bypasses the Recycle Bin. Luma may close locking processes and request administrator permission. Deep Scan checks related files, shortcuts and registry entries. Deep Clean may also run the uninstaller.",path,fmt(*bytes),if *has_uninstaller || detected_app.is_some(){"Application folder detected."}else{""}),
            Self::DeleteFolders(items)=>format!("Permanently delete {} folders ({})? This bypasses the Recycle Bin. Luma may close locking processes and request administrator permission.",items.len(),fmt(items.iter().map(|(_,l)|l.bytes).sum())),
            Self::CleanLeftovers(name,items)=>format!("Permanently remove {} selected items for {} ({})? This may include files, registry entries and scheduled tasks. Deletion bypasses the Recycle Bin. Luma may close locking processes and request administrator permission. Registry keys are backed up.",items.len(),if name=="Sisa Aplikasi Lama"{"Old app leftovers"}else{name.as_str()},fmt(items.iter().map(|i|i.bytes).sum())),
            Self::CleanRegistry(items)=>format!("Remove {} registry entries? Each key will be backed up and can be restored under Registry. Machine entries may require administrator permission.",items.len()),
            Self::ClearHistory=>"Clear all local activity records? Your files and settings will remain unchanged.".into(),
            Self::Archive(_,machine,path)=>format!("No uninstaller at {path}. Back up the entry under Software\\Luma\\ArchivedUninstall and remove it from the app list. Application files are kept. {}",if *machine{"Administrator permission required."}else{""}),
            Self::Restore(b)=>format!("Restore the registry entry to {}\\{}?",if b.machine{"HKLM (UAC)"}else{"HKCU"},b.original_key),
            Self::Startup(..)=>"This change applies to the entire computer. Windows will request administrator permission.".into()
        }
    }
    pub fn content(&self) -> (String, String, String, String) {
        match self {
            Self::Files(_,list)=>("Hapus permanen?".into(),list.clone(),"Hapus Permanen".into(),String::new()),
            Self::AppAction(app, target) => {
                let mut info = format!("Sumber: {}", app.source);
                if !app.publisher.is_empty() {
                    info.push_str(&format!("  ·  {}", app.publisher));
                }
                if !app.version.is_empty() {
                    info.push_str(&format!("  ·  v{}", app.version));
                }
                if !app.install_location.is_empty() {
                    info.push_str(&format!("\nLokasi: {}", app.install_location));
                }
                match target {
                    Some(remove::UninstallTarget::Desktop(exe, args)) => (
                        format!("Kelola {}", app.name),
                        format!(
                            "{info}\n\n• Uninstall + Hapus Total: Menjalankan uninstaller resmi lalu memindai & menghapus sisa folder, shortcut, registry, dan task agar hilang total.\n• Data & Cache Saja: Hanya membersihkan data/cache di AppData (aplikasi tetap terinstal).\n\nUninstaller: {} {args}",
                            exe.display()
                        ),
                        "Uninstall + Hapus Total".into(),
                        "Data & Cache Saja".into(),
                    ),
                    Some(remove::UninstallTarget::Appx(pkg)) => (
                        format!("Kelola {}", app.name),
                        format!(
                            "{info}\n\n• Uninstall + Hapus Total: Menghapus Paket Windows ({pkg}) lalu memindai & menghapus sisa cache, folder data, dan registry.\n• Data & Cache Saja: Hanya membersihkan cache/data paket (aplikasi tetap terinstal)."
                        ),
                        "Uninstall + Hapus Total".into(),
                        "Data & Cache Saja".into(),
                    ),
                    None => (
                        format!("Kelola {}", app.name),
                        format!(
                            "{info}\n\nAplikasi ini tidak punya uninstaller standar Windows (portable / Menu Start).\n\n• Force Hapus Total: Memindai & menghapus folder instalasi, shortcut Menu Start, data AppData, dan registry agar hilang dari daftar aplikasi.\n• Data & Cache Saja: Hanya membersihkan data/cache di AppData (aplikasi tetap terinstal)."
                        ),
                        "Force Hapus Total".into(),
                        "Data & Cache Saja".into(),
                    ),
                }
            }
            Self::FolderAction {
                name,
                path,
                bytes,
                detected_app,
                has_uninstaller,
                ..
            } => {
                if let Some(app) = detected_app {
                    let has_t = remove::target(app).is_some();
                    (
                        format!("Folder Aplikasi: {}", app.name),
                        format!(
                            "Lokasi: {path}\nUkuran: {}\n\nTerdeteksi sebagai folder aplikasi{}.\n\n• {}: {}\n• Hapus Folder Saja: Menghapus folder ini secara permanen tanpa menyentuh registry/AppData lain.",
                            fmt(*bytes),
                            if *has_uninstaller { " (ada uninstaller)" } else { "" },
                            if has_t { "Uninstall + Deep Clean" } else { "Deep Clean App & Registry" },
                            if has_t {
                                "Menjalankan uninstaller lalu memindai & menghapus sisa folder, cache AppData, shortcut, dan registry."
                            } else {
                                "Memindai folder ini, cache/data di AppData, shortcut, dan sisa registry agar bersih total."
                            }
                        ),
                        if has_t {
                            "Uninstall + Deep Clean".into()
                        } else {
                            "Deep Clean App & Registry".into()
                        },
                        "Hapus Folder Saja".into(),
                    )
                } else {
                    (
                        format!("Kelola Folder {name}"),
                        format!(
                            "Lokasi: {path}\nUkuran: {}{}\n\n• Hapus Folder Permanen: Menghapus folder dan seluruh isinya (melewati Recycle Bin, otomatis lepas proses pengunci & UAC bila perlu).\n• Deep Scan Sisa & Registry: Pindai folder ini beserta kemungkinan data cache di AppData, shortcut, dan registry terkait.",
                            fmt(*bytes),
                            if *has_uninstaller { "\nTerdeteksi file uninstaller di dalam folder ini." } else { "" }
                        ),
                        if *has_uninstaller {
                            "Deep Scan Sisa & Registry".into()
                        } else {
                            "Hapus Folder Permanen".into()
                        },
                        if *has_uninstaller {
                            "Hapus Folder Permanen".into()
                        } else {
                            "Deep Scan Sisa & Registry".into()
                        },
                    )
                }
            }
            Self::DeleteFolders(items) => {
                let bytes: u64 = items.iter().map(|(_, l)| l.bytes).sum();
                let needs_uac = items.iter().any(|(_, l)| l.machine);
                let mut body = format!(
                    "Hapus permanen {} folder terpilih dengan total ukuran {}?\n\nPenghapusan melewati Recycle Bin. Jika file di dalam folder sedang terkunci, Luma akan otomatis menutup proses penguncinya.",
                    items.len(),
                    fmt(bytes)
                );
                if needs_uac {
                    body.push_str("\n\nSebagian folder memerlukan hak administrator (UAC).");
                }
                (
                    format!("Hapus {} folder terpilih?", items.len()),
                    body,
                    "Hapus Permanen".into(),
                    String::new(),
                )
            }
            Self::ClearHistory => (
                "Bersihkan semua riwayat?".into(),
                "Seluruh catatan aktivitas lokal di halaman Riwayat akan dikosongkan. Tindakan ini tidak menghapus berkas atau pengaturan aplikasi.".into(),
                "Bersihkan Riwayat".into(),
                String::new(),
            ),
            Self::CleanLeftovers(name, items) => {
                let files = items
                    .iter()
                    .filter(|i| matches!(i.kind, remove::LeftoverKind::Folder | remove::LeftoverKind::File))
                    .count();
                let tasks = items
                    .iter()
                    .filter(|i| matches!(i.kind, remove::LeftoverKind::ScheduledTask))
                    .count();
                let regs = items.len() - files - tasks;
                let bytes: u64 = items.iter().map(|i| i.bytes).sum();
                let needs_uac = items.iter().any(|i| i.machine);
                let mut body = format!(
                    "Hapus permanen {files} folder/berkas ({}), {regs} entri registry, dan {tasks} scheduled task untuk {name}?\n\nPenghapusan melewati Recycle Bin. Jika file sedang dikunci proses aplikasi, Luma akan otomatis menutup proses penguncinya. Kunci registry yang dihapus dicadangkan otomatis dan bisa dipulihkan di tab Registry.",
                    fmt(bytes)
                );
                if needs_uac {
                    body.push_str("\n\nSebagian item berada di HKLM/Program Files/Task Scheduler, Windows akan meminta izin administrator (UAC) satu kali.");
                }
                (
                    format!("Deep Clean {name}?"),
                    body,
                    "Hapus Permanen".into(),
                    String::new(),
                )
            }
            Self::CleanRegistry(items) => {
                let needs_uac = items.iter().any(|i| i.machine);
                let mut body = format!(
                    "Hapus {} entri Registry Error yang dipilih?\n\nSetiap kunci registry yang dihapus akan dicadangkan otomatis dan bisa dipulihkan kapan saja di tab Registry → Cadangan & Pulihkan.",
                    items.len()
                );
                if needs_uac {
                    body.push_str("\n\nSebagian entri berada di HKLM (Komputer), Windows akan meminta izin administrator (UAC) satu kali.");
                }
                (
                    "Bersihkan Registry Error?".into(),
                    body,
                    "Hapus Permanen".into(),
                    String::new(),
                )
            }
            Self::Archive(n, m, p) => (
                format!("Arsipkan {n}?"),
                format!(
                    "Uninstaller tidak ditemukan di {p}.\n\nEntri {} akan disalin ke Software\\Luma\\ArchivedUninstall lalu dihapus dari daftar aplikasi. Kamu bisa memulihkannya kapan saja lewat tab Registry → Cadangan & Pulihkan. Berkas aplikasi tetap ada.",
                    if *m { "komputer (UAC)" } else { "pengguna" }
                ),
                "Cadangkan & arsipkan".into(),
                String::new(),
            ),
            Self::Restore(b) => (
                format!("Pulihkan {}?", b.display_name),
                format!(
                    "Entri registry akan dikembalikan ke:\n{}\n\nCakupan: {} ({}).",
                    b.original_key,
                    if b.machine { "HKLM / Komputer (UAC)" } else { "HKCU / Pengguna" },
                    b.bucket
                ),
                "Pulihkan Registry".into(),
                String::new(),
            ),
            Self::Startup(n, _, on) => (
                format!("{} {n}?", if *on { "Aktifkan" } else { "Nonaktifkan" }),
                "Perubahan startup ini berlaku untuk komputer. Windows akan meminta izin administrator."
                    .into(),
                "Lanjutkan".into(),
                String::new(),
            ),
        }
    }
}

impl State {
    pub fn record(&mut self, msg: String) {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        self.prefs.history.insert(
            0,
            (
                msg,
                format!(
                    "{:02}/{:02}/{}  ·  {:02}.{:02}",
                    t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute
                ),
            ),
        );
        self.prefs.history.truncate(100);
        self.save()
    }
    pub fn load_apps(&mut self) {
        self.deleting = true;
        self.status = "Membaca aplikasi dan ikon Windows…".into();
        self.job(|_, _| Ok(Work::Catalog(catalog::load()?, orphan::stale_entries())));
    }
    pub fn reset_filters(&mut self) {
        self.query.clear();
        self.category = 0;
        self.minimum = 0;
    }
    pub fn allow_force(&self) -> bool {
        self.review
            && self
                .scan
                .as_ref()
                .is_some_and(|s| self.chosen().iter().any(|&id| s.report.groups[id].busy))
    }
    pub fn check_left(&mut self) {
        let name = self.prefs.pending.clone();
        if name.is_empty() {
            return;
        }
        let app = catalog::App {
            name: name.clone(),
            ..Default::default()
        };
        self.deleting = true;
        self.status = format!("Memindai sisa berkas & registry untuk {name}…");
        self.job(move |_, _| Ok(Work::Left(name, remove::scan_leftovers(&app), true)));
    }
    pub fn confirm(&mut self, p: Prompt, alt: bool) {
        self.deleting = true;
        self.status = "Menunggu Windows…".into();
        match p {
            Prompt::Files(ids, _) => {
                let hits = std::mem::take(&mut self.files.rows)
                    .into_iter()
                    .enumerate()
                    .filter(|(i, r)| ids.contains(i) && !r.locked)
                    .map(|(_, r)| r)
                    .collect();
                self.marked.clear();
                self.job(move |_, _| Ok(Work::Cleaned(finder::clean(hits))));
            }
            Prompt::AppAction(app, target) => {
                let name = app.name.clone();
                if alt {
                    // Tombol "Data & Cache Saja" -> pindai data/cache aplikasi saja
                    self.leftover_is_data_only = true;
                    self.status = format!("Memindai data & cache {name}…");
                    self.job(move |_, _| {
                        let items = remove::scan_app_data(&app);
                        Ok(Work::Left(name, items, false))
                    });
                } else if let Some(t) = target {
                    // Tombol "Uninstall + Hapus Total"
                    self.leftover_is_data_only = false;
                    self.prefs.pending = name.clone();
                    self.save();
                    self.remains.clear();
                    self.leftover_chosen.clear();
                    self.status = format!("Menjalankan uninstaller {name}…");
                    self.job(move |_, progress| {
                        let unins_res = remove::uninstall(&app, t);
                        progress(format!("Memindai sisa berkas & registry {name}…"));
                        let leftovers = remove::scan_leftovers(&app);
                        match unins_res {
                            Ok(()) => Ok(Work::Removed(name, leftovers, None)),
                            Err(e) => Ok(Work::Removed(name, leftovers, Some(e))),
                        }
                    });
                } else {
                    // Tombol "Force Hapus Total" (Deep Clean penuh termasuk folder instalasi & shortcut)
                    self.leftover_is_data_only = false;
                    self.status = format!("Memindai folder, shortcut & registry {name}…");
                    self.job(move |_, _| {
                        let items = remove::scan_leftovers(&app);
                        Ok(Work::Left(name, items, true))
                    });
                }
            }
            Prompt::FolderAction {
                node_id,
                name,
                path,
                bytes,
                detected_app,
                has_uninstaller,
            } => {
                let delete_only = if detected_app.is_some() {
                    alt
                } else if has_uninstaller {
                    alt
                } else {
                    !alt
                };
                if delete_only {
                    let item = remove::Leftover {
                        kind: remove::LeftoverKind::Folder,
                        machine: path.to_ascii_lowercase().contains("program files")
                            || path.to_ascii_lowercase().contains("programdata"),
                        path: path.clone(),
                        value_name: String::new(),
                        bytes,
                        detail: format!("Folder {name}"),
                    };
                    self.status = format!("Menghapus folder {name}…");
                    self.job(move |_, _| {
                        let report = remove::clean_leftovers(&[item])?;
                        Ok(Work::FolderDeleted(node_id, name, report))
                    });
                } else if let Some(app) = detected_app {
                    self.page = 5;
                    self.leftover_is_data_only = false;
                    let app_name = app.name.clone();
                    if let Some(t) = remove::target(&app) {
                        self.prefs.pending = app_name.clone();
                        self.save();
                        self.remains.clear();
                        self.leftover_chosen.clear();
                        self.status = format!("Menjalankan uninstaller {app_name}…");
                        self.job(move |_, progress| {
                            let unins_res = remove::uninstall(&app, t);
                            progress(format!("Memindai sisa berkas & registry {app_name}…"));
                            let leftovers = remove::scan_leftovers(&app);
                            match unins_res {
                                Ok(()) => Ok(Work::Removed(app_name, leftovers, None)),
                                Err(e) => Ok(Work::Removed(app_name, leftovers, Some(e))),
                            }
                        });
                    } else {
                        self.status = format!("Memindai folder, cache & registry {app_name}…");
                        self.job(move |_, _| {
                            let leftovers = remove::scan_leftovers(&app);
                            Ok(Work::Left(app_name, leftovers, true))
                        });
                    }
                } else {
                    // Folder biasa tapi user pilih Deep Scan Sisa & Registry
                    self.page = 5;
                    self.leftover_is_data_only = false;
                    let synth = catalog::App {
                        name: name.clone(),
                        install_location: path,
                        ..Default::default()
                    };
                    self.status = format!("Memindai folder, cache & registry {name}…");
                    self.job(move |_, _| {
                        let leftovers = remove::scan_leftovers(&synth);
                        Ok(Work::Left(name, leftovers, true))
                    });
                }
            }
            Prompt::DeleteFolders(items) => {
                let node_ids: Vec<usize> = items.iter().map(|(id, _)| *id).collect();
                let leftovers: Vec<remove::Leftover> = items.into_iter().map(|(_, l)| l).collect();
                let count = leftovers.len();
                self.status = format!("Menghapus {count} folder terpilih…");
                self.job(move |_, _| {
                    let report = remove::clean_leftovers(&leftovers)?;
                    Ok(Work::FoldersDeleted(node_ids, report))
                });
            }
            Prompt::ClearHistory => {
                self.deleting = false;
                self.prefs.history.clear();
                self.save();
                self.status = "Riwayat aktivitas dikosongkan.".into();
            }
            Prompt::CleanLeftovers(name, items) => {
                self.status = format!("Membersihkan sisa {name}…");
                self.job(move |_, _| {
                    let report = remove::clean_leftovers(&items)?;
                    Ok(Work::DeepCleaned(name, report))
                });
            }
            Prompt::CleanRegistry(items) => {
                self.status = format!("Menghapus {} registry error…", items.len());
                self.job(move |_, _| {
                    let report = remove::clean_leftovers(&items)?;
                    let remaining = orphan::scan_registry_errors();
                    let backups = orphan::list_backups();
                    Ok(Work::RegCleaned(report, remaining, backups))
                });
            }
            Prompt::Archive(name, machine, path) => self.job(move |_, _| {
                if machine {
                    admin::request(admin::Action::Orphan(name.clone(), path))?
                } else {
                    orphan::archive(&name, false, &path)?
                }
                Ok(Work::Archived(
                    name,
                    orphan::stale_entries(),
                    orphan::list_backups(),
                ))
            }),
            Prompt::Restore(b) => self.job(move |_, _| {
                if b.machine {
                    admin::request(admin::Action::RestoreRegistry(
                        b.tag.clone(),
                        b.bucket.clone(),
                    ))?
                } else {
                    orphan::restore_backup(&b.tag, false, &b.bucket)?
                }
                Ok(Work::Restored(
                    b.display_name,
                    orphan::stale_entries(),
                    orphan::list_backups(),
                ))
            }),
            Prompt::Startup(name, source, on) => self.job(move |_, _| {
                admin::request(admin::Action::Startup(name.clone(), source, on))?;
                Ok(Work::Done(format!("Startup {name} diperbarui.")))
            }),
        }
    }
    pub fn manage_cmd(&mut self, cmd: i32) {
        match cmd {
            12 => self.force = !self.force,
            13 => self.minimum = (self.minimum + 1) % SIZES.len(),
            14 => {
                self.category = (self.category + 1)
                    % if self.page == 5 {
                        SOURCES.len()
                    } else {
                        CATEGORIES.len()
                    }
            }
            15 => {
                if let Some(s) = &mut self.scan {
                    for k in &self.keys {
                        if let Item::Cache(id) = k {
                            if !s.report.groups[*id].busy && s.report.groups[*id].category != "Deep"
                            {
                                s.chosen.insert(*id);
                            }
                        }
                    }
                }
            }
            16 => {
                if let Some(s) = &mut self.scan {
                    s.chosen.clear()
                }
            }
            17 => {
                if let Err(e) = catalog::settings(self.page == 3) {
                    self.status = e
                }
            }
            18 => self.check_left(),
            19 => {
                self.prefs.pending.clear();
                self.leftover_mode = false;
                self.leftover_app.clear();
                self.remains.clear();
                self.leftover_chosen.clear();
                self.save();
                if self.page == 5 && self.apps.is_empty() {
                    self.load_apps();
                }
            }
            20 => {
                self.page = 5;
                self.leftover_mode = false;
                self.reset_filters();
                self.query = self.context_app.clone();
                if self.apps.is_empty() {
                    self.load_apps()
                }
            }
            21 => {
                self.reset_filters();
                self.filter.clear()
            }
            22 => {
                // Toggle pilih semua sisa di leftover_mode
                if self.leftover_mode {
                    if self.leftover_chosen.len() == self.remains.len() {
                        self.leftover_chosen.clear();
                    } else {
                        self.leftover_chosen = (0..self.remains.len()).collect();
                    }
                }
            }
            23 => {
                // Konfirmasi hapus sisa terpilih
                if self.leftover_mode && !self.leftover_chosen.is_empty() {
                    let selected: Vec<_> = self
                        .remains
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| self.leftover_chosen.contains(i))
                        .map(|(_, item)| item.clone())
                        .collect();
                    if !selected.is_empty() {
                        self.prompt =
                            Some(Prompt::CleanLeftovers(self.leftover_app.clone(), selected));
                    }
                }
            }
            24 => {}
            25 => {
                // Pindai Sisa Lama (Orphan AppData / ProgramData)
                let installed = self.apps.clone();
                self.leftover_is_data_only = false;
                self.deleting = true;
                self.status = "Memindai folder sisa lama di AppData & ProgramData…".into();
                self.job(move |_, _| {
                    let list = if installed.is_empty() {
                        catalog::load().unwrap_or_default()
                    } else {
                        installed
                    };
                    let items = remove::scan_orphan_folders(&list);
                    Ok(Work::Left("Sisa Aplikasi Lama".into(), items, false))
                });
            }
            27 => {
                if self.page == 6 && self.reg_tab == 0 {
                    if self.reg_chosen.len() == self.reg_errors.len() {
                        self.reg_chosen.clear();
                    } else {
                        self.reg_chosen = (0..self.reg_errors.len()).collect();
                    }
                }
            }
            28 => {
                if self.page == 6 && self.reg_tab == 0 && !self.reg_chosen.is_empty() {
                    let selected: Vec<_> = self
                        .reg_errors
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| self.reg_chosen.contains(i))
                        .map(|(_, item)| item.clone())
                        .collect();
                    if !selected.is_empty() {
                        self.prompt = Some(Prompt::CleanRegistry(selected));
                    }
                }
            }
            29 => {
                self.reg_tab = 0;
                self.deleting = false;
                self.status = "Memindai Registry Error Windows…".into();
                self.job(|_, _| {
                    Ok(Work::RegErrors(
                        orphan::scan_registry_errors(),
                        orphan::list_backups(),
                    ))
                });
            }
            30 => {
                if !self.prefs.history.is_empty() {
                    self.prompt = Some(Prompt::ClearHistory);
                }
            }
            31 => {
                // Toggle pilih semua folder aman di direktori saat ini (Analisis Disk)
                if self.page == 2 && !self.trail.is_empty() {
                    let mut eligible = vec![];
                    for (idx, k) in self.keys.iter().enumerate() {
                        if let Item::Folder(node_id) = k {
                            if let Some(p) = self.row_paths.get(idx) {
                                if remove::is_safe_delete_path(std::path::Path::new(p)) {
                                    eligible.push(*node_id);
                                }
                            }
                        }
                    }
                    let all_selected = !eligible.is_empty()
                        && eligible.iter().all(|id| self.tree_chosen.contains(id));
                    if all_selected {
                        self.tree_chosen.clear();
                    } else {
                        for id in eligible {
                            self.tree_chosen.insert(id);
                        }
                    }
                }
            }
            32 => {
                // Konfirmasi hapus banyak folder terpilih di Analisis Disk
                if self.page == 2 && !self.tree_chosen.is_empty() {
                    let mut selected = vec![];
                    for (idx, k) in self.keys.iter().enumerate() {
                        if let Item::Folder(node_id) = k {
                            if self.tree_chosen.contains(node_id) {
                                if let Some(path) = self.row_paths.get(idx) {
                                    if remove::is_safe_delete_path(std::path::Path::new(path)) {
                                        let (name, bytes) = self
                                            .tree
                                            .get(*node_id)
                                            .map(|n| (n.name.clone(), n.bytes))
                                            .unwrap_or_default();
                                        selected.push((
                                            *node_id,
                                            remove::Leftover {
                                                kind: remove::LeftoverKind::Folder,
                                                machine: path
                                                    .to_ascii_lowercase()
                                                    .contains("program files")
                                                    || path
                                                        .to_ascii_lowercase()
                                                        .contains("programdata"),
                                                path: path.clone(),
                                                value_name: String::new(),
                                                bytes,
                                                detail: format!("Folder {name}"),
                                            },
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    if !selected.is_empty() {
                        self.prompt = Some(Prompt::DeleteFolders(selected));
                    }
                }
            }
            33 => {
                self.update_modal = true;
                if !self.update_busy && self.update_status.is_empty() {
                    self.update_status = match &self.update_info {
                        Some(r) if r.has_update => {
                            format!("Versi baru {} tersedia untuk dipasang!", r.tag)
                        }
                        Some(r) if !r.version.is_empty() => format!(
                            "Luma v{} sudah merupakan versi terbaru.",
                            updater::CURRENT_VERSION
                        ),
                        _ => "Klik Cek Pembaruan untuk memeriksa rilis terbaru di GitHub.".into(),
                    };
                }
            }
            36 => {
                if let Some(ev) = updater::take_event() {
                    self.update_busy = false;
                    match ev {
                        updater::UpdateEvent::Silent(info) => {
                            if info.has_update {
                                self.update_status =
                                    format!("Versi baru {} tersedia untuk dipasang!", info.tag);
                            }
                            self.update_info = Some(info);
                        }
                        updater::UpdateEvent::Checked(Ok(info)) => {
                            self.update_status = if info.has_update {
                                format!("Versi baru {} tersedia! Klik Update Otomatis.", info.tag)
                            } else if !info.version.is_empty() {
                                format!(
                                    "Luma v{} sudah merupakan versi terbaru.",
                                    updater::CURRENT_VERSION
                                )
                            } else {
                                "Belum ada rilis publik di GitHub Releases.".into()
                            };
                            self.update_info = Some(info);
                        }
                        updater::UpdateEvent::Checked(Err(e)) => {
                            self.update_status = e;
                        }
                        updater::UpdateEvent::Applied(Ok(tag)) => {
                            self.record(format!("Memperbarui Luma ke {tag}"));
                            let _ = slint::quit_event_loop();
                        }
                        updater::UpdateEvent::Applied(Err(e)) => {
                            self.update_status = e;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mock() -> State {
        let groups = ["C:", "D:", "C:"]
            .into_iter()
            .enumerate()
            .map(|(id, drive)| cleaner::Group {
                id,
                app: "Fixture".into(),
                path: format!("{drive}\\cache"),
                bytes: 100,
                busy: id != 1,
                closable: id == 0,
                category: "Browser".into(),
                count: 1,
            })
            .collect();
        State {
            page: 1,
            prefs: Prefs {
                drives: vec!["C:".into(), "D:".into()],
                ..Default::default()
            },
            keys: vec![Item::Cache(0), Item::Cache(1), Item::Cache(2)],
            scan: Some(Scan {
                plan: Default::default(),
                report: cleaner::Report {
                    discovery: Default::default(),
                    groups,
                    skipped: 0,
                    token: 0,
                },
                chosen: Default::default(),
                prepared: Default::default(),
            }),
            ..Default::default()
        }
    }
    #[test]
    fn smart_cleanup_only_selects_inactive_daily_cache() {
        let mut s = mock();
        s.scan.as_mut().unwrap().chosen.insert(0);
        s.cmd(44, 0);
        assert_eq!(s.chosen(), vec![1]);
        s.scan.as_mut().unwrap().report.groups[1].category = "Developer".into();
        s.cmd(44, 0);
        assert!(s.chosen().is_empty());
        assert!(s.job.is_none());
    }

    #[test]
    fn old_preferences_keep_history_and_default_to_system() {
        let p: Prefs =
            serde_json::from_str(r#"{"history":[["scan","today"]],"dev":true}"#).unwrap();
        assert_eq!(p.history.len(), 1);
        assert!(p.dev && !p.english && p.ignore.is_empty());
        assert_eq!((p.theme, p.freed), (0, 0));
    }

    #[test]
    fn force_requires_separate_opt_in() {
        let mut s = mock();
        s.cmd(4, 2);
        assert!(s.chosen().is_empty());
        s.cmd(4, 0);
        s.cmd(9, 0);
        assert!(s.allow_force());
        assert!(!s.force);
        s.cmd(11, 1);
        assert!(s.review && s.job.is_none());
        s.cmd(12, 0);
        assert!(s.force);
        s.cmd(11, 0);
        assert!(!s.force && !s.review && s.job.is_none());
    }
    #[test]
    fn bulk_skips_busy_and_respects_drive() {
        let mut s = mock();
        s.cmd(15, 0);
        assert_eq!(s.chosen(), vec![1]);
        s.filter = "C:".into();
        assert!(s.chosen().is_empty());
        s.cmd(9, 0);
        assert!(!s.review);
        s.filter = "D:".into();
        assert_eq!(s.chosen(), vec![1]);
        s.cmd(16, 0);
        assert!(s.chosen().is_empty());
    }
    #[test]
    fn cancelled_prompts_never_start_a_job() {
        for p in [
            Prompt::Startup("Fixture".into(), "Run".into(), false),
            Prompt::Archive("Fixture".into(), true, "missing".into()),
            Prompt::AppAction(
                catalog::App {
                    name: "Fixture".into(),
                    ..Default::default()
                },
                None,
            ),
            Prompt::CleanLeftovers("Fixture".into(), vec![]),
        ] {
            let mut s = State {
                prompt: Some(p),
                ..Default::default()
            };
            s.cmd(11, 0);
            assert!(s.prompt.is_none() && s.job.is_none() && s.prefs.pending.is_empty());
        }
    }
}
