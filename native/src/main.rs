#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod admin;
mod catalog;
mod manage;
mod orphan;
mod remove;
mod tray;
#[cfg(feature = "ui-check")]
mod ui_check;
mod updater;
use manage::*;
mod cleaner;
use cleaner::finder;
mod language;
mod startup;
mod storage;
mod windows;
use serde::{Deserialize, Serialize};
use slint::{winit_030::WinitWindowAccessor, ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};
slint::include_modules!();

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    theme: usize,
    english: bool,
    freed: u64,
    ignore: Vec<PathBuf>,
    history: Vec<(String, String)>,
    pending: String,
    drives: Vec<String>,
    dev: bool,
    ai: bool,
    welcome: bool,
}
fn config() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Luma")
        .join("settings.json")
}
fn legacy_config() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("LumaNative")
        .join("settings.json")
}
fn fmt(n: u64) -> String {
    let mut v = n as f64;
    let mut unit = "B";
    for label in ["KB", "MB", "GB", "TB"] {
        if v < 1024.0 {
            break;
        }
        v /= 1024.;
        unit = label
    }
    format!("{v:.1} {unit}").replace('.', ",")
}
fn model<T: 'static + Clone>(rows: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(rows)).into()
}
#[derive(Clone, Copy)]
enum Item {
    Hit(usize),
    Unignore(usize),
    Cache(usize),
    Deep(usize),
    Disk(usize),
    Folder(usize),
    Up,
    Startup(usize),
    Profile(usize),
    App(usize),
    Leftover(usize),
    RegError(usize),
    #[allow(dead_code)]
    Archive(usize),
    Restore(usize),
    Info,
}
struct Scan {
    plan: cleaner::Plan,
    report: cleaner::Report,
    chosen: HashSet<usize>,
    prepared: HashMap<usize, usize>,
}
enum Work {
    Files(finder::Results),
    Cleaned(cleaner::Outcome),
    Scan(Scan),
    Prepared(Scan, Result<(), String>),
    Tree(Vec<storage::Node>, usize),
    Done(String),
    Catalog(Vec<catalog::App>, Vec<orphan::Entry>),
    Archived(String, Vec<orphan::Entry>, Vec<orphan::BackupEntry>),
    Restored(String, Vec<orphan::Entry>, Vec<orphan::BackupEntry>),
    RegErrors(Vec<remove::Leftover>, Vec<orphan::BackupEntry>),
    RegCleaned(
        remove::CleanReport,
        Vec<remove::Leftover>,
        Vec<orphan::BackupEntry>,
    ),
    FolderDeleted(usize, String, remove::CleanReport),
    FoldersDeleted(Vec<usize>, remove::CleanReport),
    Removed(String, Vec<remove::Leftover>, Option<String>),
    Left(String, Vec<remove::Leftover>, bool),
    DeepCleaned(String, remove::CleanReport),
}
enum Event {
    Step(String),
    End(Result<Work, String>),
}
fn classify_history(msg: &str) -> (&'static str, i32, usize) {
    let low = msg.to_ascii_lowercase();
    if low.contains("uninstall") || low.contains("deep clean") {
        ("Aplikasi", 1, 2)
    } else if low.contains("registry") || low.contains("cadangan") || low.contains("diarsipkan") {
        ("Registry", 3, 3)
    } else if low.contains("startup") || low.contains("analisis") || low.contains("folder ") {
        ("Sistem", 2, 4)
    } else {
        ("Pembersihan", 4, 1)
    }
}

#[derive(Default)]
struct State {
    files: finder::Results,
    marked: HashSet<usize>,
    tool: usize,
    age: usize,
    benchmark: bool,
    apps: Vec<catalog::App>,
    icons: HashMap<String, slint::Image>,
    stale: Vec<orphan::Entry>,
    backups: Vec<orphan::BackupEntry>,
    reg_errors: Vec<remove::Leftover>,
    reg_chosen: HashSet<usize>,
    reg_tab: i32,
    remains: Vec<remove::Leftover>,
    leftover_mode: bool,
    leftover_is_data_only: bool,
    leftover_app: String,
    leftover_chosen: HashSet<usize>,
    row_paths: Vec<String>,
    update_info: Option<updater::ReleaseInfo>,
    update_modal: bool,
    update_busy: bool,
    update_status: String,
    prompt: Option<Prompt>,
    query: String,
    context_app: String,
    category: usize,
    minimum: usize,
    force: bool,
    prefs: Prefs,
    disks: Vec<windows::Disk>,
    startup: Vec<startup::Startup>,
    page: i32,
    filter: String,
    sort: usize,
    review: bool,
    scan: Option<Scan>,
    tree: Vec<storage::Node>,
    trail: Vec<usize>,
    tree_chosen: HashSet<usize>,
    keys: Vec<Item>,
    status: String,
    cancel: Arc<AtomicBool>,
    job: Option<mpsc::Receiver<Event>>,
    deleting: bool,
}
impl State {
    fn save(&self) {
        if self.benchmark || cfg!(feature = "ui-check") {
            return;
        }
        let path = config();
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        if let Ok(data) = serde_json::to_vec(&self.prefs) {
            let _ = std::fs::write(path, data);
        }
    }
    fn refresh(&mut self) {
        self.disks = windows::disks();
        self.startup = startup::list();
        self.prefs
            .drives
            .retain(|s| self.disks.iter().any(|d| d.id == *s));
        if self.prefs.drives.is_empty() {
            if let Some(d) = self.disks.first() {
                self.prefs.drives.push(d.id.clone())
            }
        }
        if !self.prefs.drives.contains(&self.filter) {
            self.filter.clear()
        }
    }
    fn main_drive(&self) -> String {
        if self.filter.is_empty() {
            self.prefs.drives.first().cloned().unwrap_or_default()
        } else {
            self.filter.clone()
        }
    }
    fn fits(&self, path: &str) -> bool {
        self.prefs.drives.iter().any(|d| path.starts_with(d))
            && (self.filter.is_empty() || path.starts_with(&self.filter))
    }
    fn chosen(&self) -> Vec<usize> {
        self.scan
            .as_ref()
            .map(|s| {
                s.report
                    .groups
                    .iter()
                    .filter(|g| s.chosen.contains(&g.id) && self.fits(&g.path))
                    .map(|g| g.id)
                    .collect()
            })
            .unwrap_or_default()
    }
    fn render(&mut self, w: &MainWindow) {
        let en = self.prefs.english;
        tray::ENGLISH.store(en, Ordering::Relaxed);
        let dark = match self.prefs.theme {
            1 => false,
            2 => true,
            _ => language::system_dark(),
        };
        w.global::<Style>().set_dark(dark);
        w.global::<Style>().set_english(en);
        w.set_tool(self.tool as i32);
        w.set_age([0, 7, 30, 90][self.age]);
        w.set_freed(fmt(self.prefs.freed).into());
        w.set_theme(self.prefs.theme as i32);
        w.set_page(self.page);
        w.set_reg_tab(self.reg_tab);
        w.set_cat_index(self.category as i32);
        w.set_force(self.force);
        w.set_needs_force(self.allow_force());
        w.set_prompt(self.prompt.is_some());
        w.set_leftover_mode(self.leftover_mode);
        w.set_app_version(updater::CURRENT_VERSION.into());
        let has_upd = self.update_info.as_ref().is_some_and(|u| u.has_update);
        w.set_update_available(has_upd);
        w.set_update_modal(self.update_modal);
        w.set_update_busy(self.update_busy);
        w.set_update_title(
            if let Some(u) = &self.update_info {
                if u.has_update {
                    format!("Pembaruan Tersedia ({})", u.tag)
                } else {
                    format!("Luma v{}", updater::CURRENT_VERSION)
                }
            } else {
                format!("Luma v{}", updater::CURRENT_VERSION)
            }
            .into(),
        );
        w.set_update_status(
            if self.update_status.is_empty() {
                format!("Luma v{} terpasang.", updater::CURRENT_VERSION)
            } else {
                self.update_status.clone()
            }
            .into(),
        );
        w.set_update_notes(
            if let Some(u) = &self.update_info {
                if !u.notes.is_empty() {
                    u.notes.clone()
                } else if u.has_update {
                    format!(
                        "Versi terbaru {} siap diunduh dari GitHub Releases. Klik Update Otomatis untuk mengganti aplikasi secara langsung.",
                        u.tag
                    )
                } else {
                    "Pembersih cache harian/developer/AI, uninstaller + Deep Clean, analisis disk, dan Registry Error Cleaner native untuk Windows.".into()
                }
            } else {
                "Pembersih cache harian/developer/AI, uninstaller + Deep Clean, analisis disk, dan Registry Error Cleaner native untuk Windows.".into()
            }
            .into(),
        );
        if en && self.update_info.as_ref().is_none_or(|u| u.notes.is_empty()) {
            w.set_update_notes(language::translate(&w.get_update_notes()).into());
        }
        w.set_update_can_install(
            self.update_info
                .as_ref()
                .is_some_and(|u| u.has_update && !u.download.is_empty()),
        );
        if let Some(p) = &self.prompt {
            let (title, body, act, alt) = p.content();
            w.set_prompt_title(title.into());
            w.set_prompt_body(if en {
                p.english_body().into()
            } else {
                body.into()
            });
            w.set_prompt_action(act.into());
            w.set_prompt_alt(alt.into());
        }
        w.set_pending(
            if self.leftover_mode {
                if self.leftover_is_data_only {
                    format!(
                        "Data & Cache: {}  ·  {} folder (aplikasi tetap terinstal)",
                        self.leftover_app,
                        self.remains.len()
                    )
                } else {
                    format!(
                        "Langkah 2/2 · Deep Clean: {}  ·  {} sisa siap dihapus",
                        self.leftover_app,
                        self.remains.len()
                    )
                }
            } else {
                self.prefs.pending.clone()
            }
            .into(),
        );
        if w.get_query().as_str() != self.query {
            w.set_query(self.query.clone().into());
        }
        w.set_category(
            if self.page == 5 {
                SOURCES[self.category.min(SOURCES.len() - 1)]
            } else {
                CATEGORIES[self.category.min(CATEGORIES.len() - 1)]
            }
            .into(),
        );
        w.set_minimum(if self.minimum == 0 {
            "Semua ukuran".into()
        } else {
            format!("≥ {} MB", SIZES[self.minimum]).into()
        });
        w.set_busy(self.job.is_some());
        w.set_reviewing(self.review);
        w.set_welcome(!self.prefs.welcome);
        w.set_dev(self.prefs.dev);
        w.set_ai(self.prefs.ai);
        w.set_deleting(self.deleting);
        let drive = self.main_drive();
        w.set_drive_name(drive.clone().into());
        let selected: Vec<Drive> = self
            .prefs
            .drives
            .iter()
            .filter_map(|id| self.disks.iter().find(|d| d.id == *id))
            .map(|d| Drive {
                name: d.id.clone().into(),
                free: format!("{} {}", fmt(d.free), if en { "free" } else { "kosong" }).into(),
                ratio: 1. - d.free as f32 / d.total as f32,
                picked: true,
            })
            .collect();
        let total_free_bytes: u64 = self
            .prefs
            .drives
            .iter()
            .filter_map(|id| self.disks.iter().find(|d| d.id == *id))
            .map(|d| d.free)
            .sum();
        w.set_total_free(format!("{} tersedia", fmt(total_free_bytes)).into());
        let mut profs = vec!["Harian"];
        if self.prefs.dev {
            profs.push("Developer");
        }
        if self.prefs.ai {
            profs.push("AI");
        }
        w.set_active_profiles(profs.join(" · ").into());
        let recent: Vec<Row> = self
            .prefs
            .history
            .iter()
            .take(4)
            .map(|(title, date)| {
                let (badge, bkind, _) = classify_history(title);
                Row {
                    title: if en {
                        language::translate(title).into()
                    } else {
                        title.clone().into()
                    },
                    size: date.clone().into(),
                    badge: if en {
                        language::translate(badge).into()
                    } else {
                        badge.into()
                    },
                    badge_kind: bkind,
                    ..Default::default()
                }
            })
            .collect();
        w.set_recent_activities(model(recent));
        w.set_drives(model(selected));
        w.set_disk_percent(
            self.disks
                .iter()
                .find(|d| d.id == drive)
                .map(|d| {
                    format!("{:.1}%", 100. * (1. - d.free as f64 / d.total as f64))
                        .replace('.', ",")
                })
                .unwrap_or("—".into())
                .into(),
        );
        w.set_cache_total(
            self.scan
                .as_ref()
                .map(|s| {
                    fmt(s
                        .report
                        .groups
                        .iter()
                        .filter(|g| self.fits(&g.path))
                        .map(|g| g.bytes)
                        .sum())
                })
                .unwrap_or("—".into())
                .into(),
        );
        w.set_startup_count(
            self.startup
                .iter()
                .filter(|s| s.enabled == Some(true))
                .count()
                .to_string()
                .into(),
        );
        w.set_headline(
            [
                "Ringkasan",
                "Pembersih",
                "Penyimpanan",
                "Startup",
                "Pengaturan",
                "Aplikasi",
                "Registry",
                "Riwayat",
                "Alat berkas",
            ][self.page as usize]
                .into(),
        );
        w.set_subtitle(
            [
                "Ruang penyimpanan dan aktivitas lokal",
                "Pilih lokasi yang ingin dibersihkan.",
                "Pilih drive atau telusuri ukuran folder.",
                "Perubahan berlaku saat masuk berikutnya.",
                "Atur cakupan pemindaian lokal.",
                "Klik aplikasi untuk Uninstall + Deep Clean atau bersihkan data app.",
                "Pindai & hapus registry error secara aman dengan cadangan otomatis.",
                "Menyimpan maks. 100 aktivitas terbaru secara otomatis.",
                "Pilih folder lokal untuk dianalisis.",
            ][self.page as usize]
                .into(),
        );
        w.set_sort(["Terbesar", "Terkecil", "Nama A–Z"][self.sort].into());
        w.set_filter(
            if self.page == 2 {
                if self.tree.is_empty() {
                    "Pilih drive"
                } else {
                    "Daftar drive"
                }
            } else if self.filter.is_empty() {
                "Semua drive"
            } else {
                &self.filter
            }
            .into(),
        );
        let mut rows: Vec<(Item, u64, String, Row)> = vec![];
        let mut push = |item,
                        title: String,
                        detail: String,
                        size: String,
                        badge: &str,
                        badge_kind: i32,
                        open_path: String,
                        n,
                        checked,
                        disabled,
                        ratio| {
            let can_open = !open_path.is_empty();
            let can_clean = matches!(item, Item::Folder(_))
                && !open_path.is_empty()
                && remove::is_safe_delete_path(std::path::Path::new(&open_path));
            rows.push((
                item,
                n,
                open_path,
                Row {
                    title: title.into(),
                    detail: detail.into(),
                    size: size.into(),
                    badge: badge.into(),
                    badge_kind,
                    can_open,
                    can_clean,
                    checked,
                    disabled,
                    ratio,
                    icon: Default::default(),
                },
            ))
        };
        let mut selection = String::new();
        let mut status = self.status.clone();
        if self.page == 0 {
            if let Some((msg, _)) = self.prefs.history.first() {
                status = msg.clone()
            }
        }
        if self.job.is_none() {
            match self.page {
                1 => {
                    if let Some(s) = &self.scan {
                        let ids = self.chosen();
                        if !ids.is_empty() {
                            selection = format!(
                                "{} lokasi · {}",
                                ids.len(),
                                fmt(ids.iter().map(|&id| s.report.groups[id].bytes).sum())
                            )
                        }
                        for g in &s.report.groups {
                            if !self.review
                                && match self.category {
                                    0 => false,
                                    1 => !matches!(g.category.as_str(), "Browser" | "Aplikasi"),
                                    2 => g.category != "Developer",
                                    3 => g.category != "AI",
                                    4 => g.category != "Deep",
                                    5 => g.busy || g.category == "Deep",
                                    _ => false,
                                }
                            {
                                continue;
                            }
                            if !self.fits(&g.path) || self.review && !s.chosen.contains(&g.id) {
                                continue;
                            }
                            let cat_badge = match g.category.as_str() {
                                "Browser" | "Aplikasi" => "Harian",
                                other => other,
                            };
                            push(
                                Item::Cache(g.id),
                                g.app.clone(),
                                g.path.clone(),
                                fmt(g.bytes),
                                if g.busy {
                                    "Aktif"
                                } else if self.category == 5 {
                                    if matches!(g.category.as_str(), "Browser" | "Aplikasi") {
                                        "Rendah"
                                    } else {
                                        "Tinjau"
                                    }
                                } else {
                                    cat_badge
                                },
                                if g.busy { 2 } else { 1 },
                                g.path.clone(),
                                g.bytes,
                                s.chosen.contains(&g.id),
                                g.busy && !g.closable,
                                0.,
                            );
                        }
                        if !self.review {
                            for f in &s.report.discovery.items {
                                if !self.fits(&f.path) || s.prepared.contains_key(&f.id) {
                                    continue;
                                }
                                let locked = f.warning.is_empty();
                                if !matches!(self.category, 0 | 4) {
                                    continue;
                                }
                                push(
                                    Item::Deep(f.id),
                                    f.app.clone(),
                                    f.path.clone(),
                                    fmt(f.bytes),
                                    if locked { "Dilindungi" } else { "Deep Scan" },
                                    if locked { 2 } else { 1 },
                                    f.path.clone(),
                                    f.bytes,
                                    false,
                                    locked,
                                    0.,
                                );
                            }
                        }
                        status = "Tidak ada cache yang cocok dengan drive ini.".into();
                    } else if self.status.is_empty() || self.status.contains("Belum ada") {
                        status = "Pilih Pindai cache atau Deep Scan untuk memulai.".into()
                    }
                }
                2 => {
                    if let Some(&id) = self.trail.last() {
                        let node = &self.tree[id];
                        let base_path = self
                            .trail
                            .iter()
                            .enumerate()
                            .map(|(idx, &tid)| {
                                if idx == 0 {
                                    format!("{}\\", self.tree[tid].name)
                                } else {
                                    self.tree[tid].name.clone()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("\\")
                            .replace("\\\\", "\\");
                        let chosen_bytes: u64 = node
                            .children
                            .iter()
                            .filter(|c| self.tree_chosen.contains(c))
                            .map(|&c| self.tree[c].bytes)
                            .sum();
                        let chosen_count = node
                            .children
                            .iter()
                            .filter(|c| self.tree_chosen.contains(c))
                            .count();
                        selection = if chosen_count > 0 {
                            format!("{chosen_count} folder terpilih · {}", fmt(chosen_bytes))
                        } else {
                            String::new()
                        };
                        for &i in &node.children {
                            let d = &self.tree[i];
                            let full_dir =
                                format!("{}\\{}", base_path.trim_end_matches('\\'), d.name);
                            let safe_del =
                                remove::is_safe_delete_path(std::path::Path::new(&full_dir));
                            let is_app = safe_del
                                && self.apps.iter().any(|a| {
                                    (!a.install_location.is_empty()
                                        && a.install_location
                                            .trim_end_matches('\\')
                                            .eq_ignore_ascii_case(&full_dir))
                                        || (d.name.len() >= 3
                                            && a.name.eq_ignore_ascii_case(&d.name))
                                });
                            push(
                                Item::Folder(i),
                                d.name.clone(),
                                format!("{} berkas", d.files),
                                fmt(d.bytes),
                                if is_app { "Aplikasi" } else { "" },
                                1,
                                full_dir,
                                d.bytes,
                                self.tree_chosen.contains(&i),
                                false,
                                d.bytes as f32 / node.bytes.max(1) as f32,
                            );
                        }
                    } else {
                        for (i, d) in self.disks.iter().enumerate() {
                            push(
                                Item::Disk(i),
                                format!("Drive {}", d.id),
                                format!("{} kosong dari {}", fmt(d.free), fmt(d.total)),
                                fmt(d.total - d.free),
                                if self.prefs.drives.contains(&d.id) {
                                    "Dipantau"
                                } else {
                                    ""
                                },
                                4,
                                format!("{}\\", d.id),
                                d.total - d.free,
                                self.prefs.drives.contains(&d.id),
                                false,
                                1. - d.free as f32 / d.total as f32,
                            )
                        }
                        selection = "Centang drive untuk menambahkannya ke sidebar.".into()
                    }
                }
                3 => {
                    for (i, s) in self.startup.iter().enumerate() {
                        let is_admin = !s.editable && s.scope == "Komputer" && s.enabled.is_some();
                        push(
                            Item::Startup(i),
                            if s.own { "Luma".into() } else { s.name.clone() },
                            format!("{} · {}", s.scope, s.source),
                            match s.enabled {
                                Some(true) => "Aktif",
                                Some(false) => "Nonaktif",
                                None => "",
                            }
                            .into(),
                            if is_admin {
                                "UAC"
                            } else if !s.editable {
                                "Hanya baca"
                            } else if s.enabled == Some(true) {
                                "Aktif"
                            } else {
                                ""
                            },
                            if is_admin {
                                2
                            } else if s.enabled == Some(true) {
                                4
                            } else {
                                1
                            },
                            String::new(),
                            0,
                            s.enabled == Some(true),
                            !s.editable && !(s.scope == "Komputer" && s.enabled.is_some()),
                            0.,
                        )
                    }
                    selection = self.status.clone()
                }
                8 => {
                    status = if self.status.is_empty() {
                        [
                            "Lihat penggunaan ruang per jenis berkas.",
                            "Mulai 10 MB. Cari ekstensi seperti .mp4 untuk menyaring jenis.",
                            "Cari node_modules, target, .venv, .next dan build Gradle.",
                            "Berkas identik dikelompokkan. Satu salinan dilindungi.",
                        ][self.tool]
                            .into()
                    } else {
                        self.status.clone()
                    };
                    if !self.marked.is_empty() {
                        selection = format!(
                            "{} · {}",
                            self.marked.len(),
                            fmt(self
                                .marked
                                .iter()
                                .filter_map(|i| self.files.rows.get(*i))
                                .map(|r| r.bytes)
                                .sum())
                        )
                    }
                    for (i, r) in self.files.rows.iter().enumerate() {
                        if r.age < [0, 7, 30, 90][self.age] {
                            continue;
                        }
                        let path = r.path.display().to_string();
                        let title = if self.tool == 0 {
                            r.label.clone()
                        } else {
                            r.path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        };
                        let detail = if self.tool == 0 {
                            format!("{:.1}%", 100. * r.ratio)
                        } else if self.tool == 3 {
                            path.clone()
                        } else {
                            format!("{} hari · {}", r.age, path)
                        };
                        push(
                            Item::Hit(i),
                            title,
                            detail,
                            fmt(r.bytes),
                            if self.tool == 0 { "" } else { &r.label },
                            if r.locked { 4 } else { 1 },
                            path,
                            r.bytes,
                            self.marked.contains(&i),
                            r.locked,
                            r.ratio,
                        );
                    }
                }
                4 => {
                    for (idx, path) in self.prefs.ignore.iter().enumerate() {
                        push(
                            Item::Unignore(idx),
                            "Abaikan".into(),
                            path.display().to_string(),
                            String::new(),
                            "Keluarkan",
                            2,
                            String::new(),
                            0,
                            false,
                            false,
                            0.,
                        );
                    }
                    for (i, (title, desc, on)) in [
                        (
                            "Developer",
                            "Cache pip, editor dan hasil build",
                            self.prefs.dev,
                        ),
                        ("Alat AI", "Cache tampilan aplikasi AI", self.prefs.ai),
                        (
                            "Tampilkan layar pembuka",
                            "Pilih profil dan drive kembali",
                            false,
                        ),
                        (
                            "Lepas hasil pemindaian",
                            "Kosongkan indeks dari RAM tanpa menghapus berkas",
                            false,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        push(
                            Item::Profile(i),
                            title.into(),
                            desc.into(),
                            String::new(),
                            if on { "Aktif" } else { "" },
                            4,
                            String::new(),
                            0,
                            on,
                            false,
                            0.,
                        )
                    }
                    if let Some((i, item)) = self.startup.iter().enumerate().find(|(_, s)| s.own) {
                        push(
                            Item::Startup(i),
                            "Buka Luma saat masuk Windows".into(),
                            "Startup pengguna saat ini".into(),
                            String::new(),
                            if item.enabled == Some(true) {
                                "Aktif"
                            } else {
                                "Nonaktif"
                            },
                            if item.enabled == Some(true) { 4 } else { 1 },
                            String::new(),
                            0,
                            item.enabled == Some(true),
                            !item.editable,
                            0.,
                        );
                        let n = rows.len();
                        rows.swap(n - 3, n - 1);
                    }
                    selection = if !self.status.is_empty() {
                        self.status.clone()
                    } else {
                        format!("Luma {}   ·   Made with Slint", updater::CURRENT_VERSION)
                    }
                }
                5 => {
                    if self.leftover_mode {
                        for (i, r) in self.remains.iter().enumerate() {
                            let (badge, badge_kind, open_p, size_label) = match r.kind {
                                remove::LeftoverKind::Folder => {
                                    ("Folder", 1, r.path.clone(), fmt(r.bytes))
                                }
                                remove::LeftoverKind::File => {
                                    ("Berkas", 1, r.path.clone(), fmt(r.bytes))
                                }
                                remove::LeftoverKind::RegistryKey
                                | remove::LeftoverKind::RegistryValue => {
                                    ("Registry", 3, String::new(), "Registry".into())
                                }
                                remove::LeftoverKind::ScheduledTask => {
                                    ("Task", 3, String::new(), "Task".into())
                                }
                            };
                            let label = if en {
                                language::translate(&r.detail)
                            } else {
                                r.detail.clone()
                            };
                            let title = if !r.value_name.is_empty() {
                                format!("{}  ·  {}", label, r.value_name)
                            } else {
                                label
                            };
                            push(
                                Item::Leftover(i),
                                title,
                                r.path.clone(),
                                size_label,
                                badge,
                                badge_kind,
                                open_p,
                                r.bytes,
                                self.leftover_chosen.contains(&i),
                                false,
                                0.,
                            );
                        }
                        if !self.leftover_chosen.is_empty() {
                            let bytes: u64 = self
                                .leftover_chosen
                                .iter()
                                .filter_map(|&idx| self.remains.get(idx))
                                .map(|r| r.bytes)
                                .sum();
                            selection = if bytes > 0 {
                                format!(
                                    "{} item terpilih · {}",
                                    self.leftover_chosen.len(),
                                    fmt(bytes)
                                )
                            } else {
                                format!("{} item terpilih", self.leftover_chosen.len())
                            };
                        }
                        status = if self.remains.is_empty() {
                            format!(
                                "Tidak ada sisa berkas atau registry untuk {}.",
                                self.leftover_app
                            )
                        } else {
                            self.status.clone()
                        };
                    } else {
                        for (i, a) in self.apps.iter().enumerate() {
                            if self.category != 0 && a.source != SOURCES[self.category] {
                                continue;
                            }
                            let badge_kind = match a.source.as_str() {
                                "Paket Windows" => 4,
                                "Menu Start" => 2,
                                _ => 1,
                            };
                            let mut sub = String::new();
                            if !a.publisher.is_empty() {
                                sub.push_str(&a.publisher);
                            }
                            if !a.version.is_empty() {
                                if !sub.is_empty() {
                                    sub.push_str("  ·  ");
                                }
                                sub.push_str(&format!("v{}", a.version));
                            }
                            if !sub.is_empty() {
                                sub.push_str("  ·  ");
                            }
                            sub.push_str(if a.removable {
                                "Uninstall + Deep Clean"
                            } else {
                                "Pindai Sisa & Data"
                            });
                            push(
                                Item::App(i),
                                a.name.clone(),
                                sub,
                                if a.bytes > 0 {
                                    fmt(a.bytes as u64)
                                } else {
                                    String::new()
                                },
                                &a.source,
                                badge_kind,
                                if !a.install_location.is_empty() {
                                    a.install_location.clone()
                                } else {
                                    String::new()
                                },
                                a.bytes.max(0) as u64,
                                false,
                                false,
                                0.,
                            );
                        }
                        status = if self.apps.is_empty() {
                            self.status.clone()
                        } else {
                            "Tidak ada aplikasi yang cocok.".into()
                        };
                        selection = self.status.clone();
                    }
                }
                6 => {
                    if self.reg_tab == 1 {
                        for (i, b) in self.backups.iter().enumerate() {
                            push(
                                Item::Restore(i),
                                b.display_name.clone(),
                                b.original_key.clone(),
                                "Pulihkan".into(),
                                if b.machine { "HKLM · UAC" } else { "Cadangan" },
                                if b.machine { 2 } else { 4 },
                                String::new(),
                                0,
                                false,
                                false,
                                0.,
                            );
                        }
                        status = "Belum ada cadangan registry yang tersimpan.".into();
                        selection =
                            format!("{} cadangan tersedia untuk dipulihkan", self.backups.len());
                    } else {
                        for (i, r) in self.reg_errors.iter().enumerate() {
                            let (cat_label, item_name) = r
                                .detail
                                .split_once(" · ")
                                .unwrap_or(("Registry Error", r.detail.as_str()));
                            let title = if !r.value_name.is_empty() && item_name == r.detail {
                                r.value_name.clone()
                            } else {
                                item_name.to_string()
                            };
                            let detail = if r.value_name.is_empty() {
                                r.path.clone()
                            } else {
                                format!("{}  →  {}", r.path, r.value_name)
                            };
                            push(
                                Item::RegError(i),
                                title,
                                detail,
                                if r.machine { "HKLM" } else { "HKCU" }.into(),
                                if r.machine { "UAC" } else { cat_label },
                                if r.machine { 2 } else { 3 },
                                String::new(),
                                0,
                                self.reg_chosen.contains(&i),
                                false,
                                0.,
                            );
                        }
                        if !self.reg_chosen.is_empty() {
                            selection = format!("{} registry terpilih", self.reg_chosen.len());
                        }
                        status =
                            "Klik Pindai Registry Error untuk memeriksa masalah registry.".into();
                    }
                }
                7 => {
                    for (title, date) in &self.prefs.history {
                        let (badge, bkind, cat_id) = classify_history(title);
                        if self.category != 0 && self.category != cat_id {
                            continue;
                        }
                        push(
                            Item::Info,
                            title.clone(),
                            date.clone(),
                            String::new(),
                            badge,
                            bkind,
                            String::new(),
                            0,
                            false,
                            true,
                            0.,
                        )
                    }
                    status = "Belum ada aktivitas yang cocok.".into();
                    selection = format!("Maks. 100 entri · {} tersimpan", self.prefs.history.len());
                }
                _ => {}
            }
        }
        if en {
            for (key, _, _, r) in &mut rows {
                if self.page == 4
                    || matches!(key, Item::Info | Item::Up | Item::Disk(_))
                    || self.tool == 0 && self.page == 8
                {
                    r.title = language::translate(&r.title).into()
                }
                if !matches!(
                    key,
                    Item::Cache(_)
                        | Item::Deep(_)
                        | Item::Unignore(_)
                        | Item::Leftover(_)
                        | Item::RegError(_)
                        | Item::Restore(_)
                ) {
                    r.detail = language::translate(&r.detail).into()
                }
                r.badge = language::translate(&r.badge).into();
                r.size = language::translate(&r.size).into();
            }
        }
        if !self.review {
            let q = self.query.trim().to_lowercase();
            rows.retain(|(_, bytes, _, r)| {
                *bytes >= SIZES[self.minimum] * 1048576
                    && (q.is_empty()
                        || r.title.to_lowercase().contains(&q)
                        || r.detail.to_lowercase().contains(&q)
                        || r.badge.to_lowercase().contains(&q))
            });
        }
        if self.page <= 2 || (self.page == 5 && !self.leftover_mode) {
            rows.sort_by(|a, b| match self.sort {
                0 => b.1.cmp(&a.1),
                1 => (a.1 == 0, a.1).cmp(&(b.1 == 0, b.1)),
                _ => a.3.title.as_str().cmp(b.3.title.as_str()),
            });
        }
        if self.page == 2 && self.trail.len() > 1 {
            rows.insert(
                0,
                (
                    Item::Up,
                    0,
                    String::new(),
                    Row {
                        title: if en {
                            "←   Parent folder"
                        } else {
                            "←   Kembali ke folder induk"
                        }
                        .into(),
                        ..Default::default()
                    },
                ),
            )
        }
        if self.page == 1
            && self.scan.is_none()
            && self.status.is_empty()
            && self.job.is_none()
            && !self.status.contains("dihapus")
            && !self.status.contains("dibatalkan")
        {
            status = "Pilih Pindai cache atau Deep Scan untuk memulai.".into()
        }
        if self.page == 1 && !self.review && self.job.is_none() && !self.status.is_empty() {
            w.set_subtitle(self.status.clone().into())
        }
        for (key, _, _, row) in &mut rows {
            let name = match key {
                Item::App(i) => self.apps[*i].name.as_str(),
                Item::Cache(_) | Item::Deep(_) | Item::Startup(_) => row
                    .title
                    .split("  ·")
                    .next()
                    .unwrap_or("")
                    .split(" ·")
                    .next()
                    .unwrap_or(""),
                _ => continue,
            };
            if let Some(icon) = self.icons.get(&name.to_lowercase()) {
                row.icon = icon.clone()
            }
        }
        if matches!(self.page, 4 | 8) && !self.status.is_empty() {
            w.set_subtitle(self.status.clone().into())
        }
        if self.category == 5 && self.page == 1 && self.scan.is_some() {
            w.set_subtitle(
                "Risiko rendah dipilih. Tinjau cache developer dan AI secara terpisah.".into(),
            )
        }
        w.set_count(rows.len() as i32);
        self.keys = rows.iter().map(|v| v.0).collect();
        self.row_paths = rows.iter().map(|v| v.2.clone()).collect();
        w.set_rows(model(rows.into_iter().map(|v| v.3).collect()));
        w.set_status(status.into());
        w.set_selection(selection.into());
        if en {
            language::render(w);
        }
    }
    fn job(
        &mut self,
        f: impl FnOnce(&AtomicBool, &dyn Fn(String)) -> Result<Work, String> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.cancel = Default::default();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let result = f(&cancel, &|s| {
                let _ = tx.send(Event::Step(s));
            });
            let _ = tx.send(Event::End(result));
        });
    }
    fn poll(&mut self, w: &MainWindow) {
        while let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(Event::Step(s)) => w.set_status(if self.prefs.english {
                    language::translate(&s).into()
                } else {
                    s.into()
                }),
                Err(mpsc::TryRecvError::Empty) => return,
                result => {
                    self.job = None;
                    self.deleting = false;
                    match result {
                        Ok(Event::End(Ok(Work::Files(results)))) => {
                            self.status = format!(
                                "{} hasil · {} dilewati",
                                results.rows.len(),
                                results.skipped
                            );
                            self.files = results;
                        }
                        Ok(Event::End(Ok(Work::Cleaned(o)))) => {
                            self.prefs.freed = self.prefs.freed.saturating_add(o.bytes);
                            self.status = format!(
                                "{} berkas dihapus · {} · {} dilewati · {} ditutup paksa",
                                o.deleted,
                                fmt(o.bytes),
                                o.skipped,
                                o.forced
                            );
                            self.record(self.status.clone());
                            self.refresh();
                        }
                        Ok(Event::End(Ok(Work::Scan(s)))) => {
                            self.status = if s.report.discovery.folders == 0 {
                                format!(
                                    "{} lokasi cache · {} dilewati",
                                    s.report.groups.len(),
                                    s.report.skipped
                                )
                            } else {
                                format!(
                                    "{} lokasi cache · {} folder ditelusuri · {} dilewati",
                                    s.report.groups.len(),
                                    s.report.discovery.folders,
                                    s.report.skipped
                                )
                            };
                            self.record(self.status.clone());
                            self.scan = Some(s)
                        }
                        Ok(Event::End(Ok(Work::Prepared(s, r)))) => {
                            self.status = r.err().unwrap_or_else(|| {
                                s.report
                                    .groups
                                    .last()
                                    .map(|g| {
                                        if g.busy {
                                            "Tutup aplikasi terkait lalu pindai ulang.".into()
                                        } else {
                                            format!("{} berkas siap ditinjau.", g.count)
                                        }
                                    })
                                    .unwrap_or_default()
                            });
                            self.scan = Some(s)
                        }
                        Ok(Event::End(Ok(Work::Tree(t, n)))) => {
                            self.tree = t;
                            self.trail = vec![0];
                            self.tree_chosen.clear();
                            self.status = format!("{n} entri dilewati");
                            self.record(format!(
                                "Analisis {} · {}",
                                self.main_drive(),
                                fmt(self.tree[0].bytes)
                            ))
                        }
                        Ok(Event::End(Ok(Work::Done(message)))) => {
                            self.record(message.clone());
                            self.status = message;
                            self.refresh()
                        }

                        Ok(Event::End(Ok(Work::Catalog(mut apps, stale)))) => {
                            apps.retain(|a| {
                                a.source != "Desktop" || !stale.iter().any(|s| s.name == a.name)
                            });
                            self.icons.clear();
                            for a in &mut apps {
                                if let Some(icon) = a.icon.take().as_deref().and_then(catalog::icon)
                                {
                                    self.icons.insert(a.name.to_lowercase(), icon);
                                }
                            }
                            self.status =
                                format!("{} entri usang · Ukuran estimasi Windows", stale.len());
                            self.apps = apps;
                            self.stale = stale;
                        }
                        Ok(Event::End(Ok(Work::Archived(name, stale, backups)))) => {
                            self.status = format!("Entri {name} dicadangkan dan diarsipkan.");
                            self.record(self.status.clone());
                            self.stale = stale;
                            self.backups = backups;
                        }
                        Ok(Event::End(Ok(Work::Restored(name, stale, backups)))) => {
                            self.status = format!("Cadangan registry {name} berhasil dipulihkan.");
                            self.record(self.status.clone());
                            self.stale = stale;
                            self.backups = backups;
                        }
                        Ok(Event::End(Ok(Work::RegErrors(errors, backups)))) => {
                            self.reg_errors = errors;
                            self.reg_chosen = (0..self.reg_errors.len()).collect();
                            self.backups = backups;
                            self.status = if self.reg_errors.is_empty() {
                                "Registry bersih · Tidak ditemukan error.".into()
                            } else {
                                format!(
                                    "{} registry error ditemukan · Centang lalu klik Hapus terpilih",
                                    self.reg_errors.len()
                                )
                            };
                            self.record(self.status.clone());
                        }
                        Ok(Event::End(Ok(Work::RegCleaned(report, remaining, backups)))) => {
                            self.reg_errors = remaining;
                            self.reg_chosen.clear();
                            self.backups = backups;
                            let mut msg = format!(
                                "Registry Cleaner: {} entri dihapus",
                                report.removed_registry
                            );
                            if report.failed > 0 {
                                msg.push_str(&format!(" · {} gagal", report.failed));
                            }
                            self.status = msg.clone();
                            self.record(msg);
                        }
                        Ok(Event::End(Ok(Work::FolderDeleted(node_id, name, report)))) => {
                            self.prefs.freed = self.prefs.freed.saturating_add(report.bytes_freed);
                            self.tree_chosen.remove(&node_id);
                            if report.removed_files > 0 {
                                if let Some(bytes) = self.tree.get(node_id).map(|n| n.bytes) {
                                    if let Some(&parent_id) = self.trail.last() {
                                        if let Some(parent) = self.tree.get_mut(parent_id) {
                                            parent.children.retain(|&c| c != node_id);
                                        }
                                    }
                                    for &anc in &self.trail {
                                        if let Some(node) = self.tree.get_mut(anc) {
                                            node.bytes = node.bytes.saturating_sub(bytes);
                                        }
                                    }
                                }
                                let mut msg =
                                    format!("Folder {name} dihapus ({})", fmt(report.bytes_freed));
                                if report.closed_locks > 0 {
                                    msg.push_str(&format!(
                                        " · {} proses dilepas",
                                        report.closed_locks
                                    ));
                                }
                                self.status = msg.clone();
                                self.record(msg);
                                self.refresh();
                            } else {
                                self.status = format!("Folder {name} tidak dapat dihapus (masih terkunci/dilindungi).");
                            }
                        }
                        Ok(Event::End(Ok(Work::FoldersDeleted(node_ids, report)))) => {
                            self.prefs.freed = self.prefs.freed.saturating_add(report.bytes_freed);
                            self.tree_chosen.clear();
                            if report.removed_files > 0 {
                                let mut removed_bytes = 0u64;
                                for &nid in &node_ids {
                                    if let Some(bytes) = self.tree.get(nid).map(|n| n.bytes) {
                                        removed_bytes += bytes;
                                    }
                                }
                                if let Some(&parent_id) = self.trail.last() {
                                    if let Some(parent) = self.tree.get_mut(parent_id) {
                                        parent.children.retain(|c| !node_ids.contains(c));
                                    }
                                }
                                for &anc in &self.trail {
                                    if let Some(node) = self.tree.get_mut(anc) {
                                        node.bytes = node.bytes.saturating_sub(removed_bytes);
                                    }
                                }
                                let mut msg = format!(
                                    "{} folder dihapus ({})",
                                    report.removed_files,
                                    fmt(report.bytes_freed)
                                );
                                if report.closed_locks > 0 {
                                    msg.push_str(&format!(
                                        " · {} proses dilepas",
                                        report.closed_locks
                                    ));
                                }
                                if report.failed > 0 {
                                    msg.push_str(&format!(" · {} gagal", report.failed));
                                }
                                self.status = msg.clone();
                                self.record(msg);
                                self.refresh();
                            } else {
                                self.status =
                                    "Folder terpilih tidak dapat dihapus (terkunci/dilindungi)."
                                        .into();
                            }
                        }
                        Ok(Event::End(Ok(Work::Removed(n, leftovers, err)))) => {
                            self.apps.clear();
                            self.icons.clear();
                            self.leftover_app = n.clone();
                            self.remains = leftovers;
                            if self.remains.is_empty() {
                                self.leftover_mode = false;
                                self.leftover_chosen.clear();
                                self.prefs.pending.clear();
                                self.save();
                                self.status = if let Some(e) = err {
                                    format!("{n}: {e}")
                                } else {
                                    format!("{n} berhasil dihapus tanpa sisa berkas/registry.")
                                };
                                if self.page == 5 {
                                    self.load_apps();
                                }
                            } else {
                                self.leftover_mode = true;
                                self.leftover_chosen = (0..self.remains.len()).collect();
                                self.status = if let Some(e) = err {
                                    format!(
                                        "{e} · {} item sisa ditemukan untuk ditinjau",
                                        self.remains.len()
                                    )
                                } else {
                                    format!(
                                        "{n} · {} sisa berkas & registry ditemukan · Klik Hapus sisa",
                                        self.remains.len()
                                    )
                                };
                            }
                            self.record(format!("Uninstall {n} · {}", self.status));
                        }
                        Ok(Event::End(Ok(Work::Left(n, items, auto_select)))) => {
                            self.leftover_app = n.clone();
                            self.remains = items;
                            self.leftover_mode = true;
                            self.leftover_chosen = if auto_select {
                                (0..self.remains.len()).collect()
                            } else {
                                HashSet::new()
                            };
                            self.status = if self.remains.is_empty() {
                                format!("Tidak ditemukan sisa berkas/registry untuk {n}.")
                            } else {
                                format!("{} item ditemukan untuk {n}.", self.remains.len())
                            };
                        }
                        Ok(Event::End(Ok(Work::DeepCleaned(n, report)))) => {
                            self.prefs.freed = self.prefs.freed.saturating_add(report.bytes_freed);
                            self.leftover_mode = false;
                            self.leftover_app.clear();
                            self.remains.clear();
                            self.leftover_chosen.clear();
                            self.prefs.pending.clear();
                            self.apps.clear();
                            self.icons.clear();
                            self.stale = orphan::stale_entries();
                            self.backups = orphan::list_backups();
                            self.save();
                            let mut msg = format!(
                                "Deep Clean {n}: {} berkas/folder ({}) · {} registry",
                                report.removed_files,
                                fmt(report.bytes_freed),
                                report.removed_registry
                            );
                            if report.removed_tasks > 0 {
                                msg.push_str(&format!(" · {} task", report.removed_tasks));
                            }
                            if report.closed_locks > 0 {
                                msg.push_str(&format!(" · {} proses dilepas", report.closed_locks));
                            }
                            msg.push_str(" dihapus");
                            if report.failed > 0 {
                                msg.push_str(&format!(" · {} gagal", report.failed));
                            }
                            self.record(msg.clone());
                            self.status = msg;
                            self.refresh();
                            if self.page == 5 {
                                self.load_apps();
                            }
                        }
                        Ok(Event::End(Err(e))) => self.status = e,
                        _ => self.status = "Pekerjaan terhenti.".into(),
                    }
                    self.render(w);
                    return;
                }
            }
        }
    }
    fn cmd(&mut self, cmd: i32, i: usize) {
        if self.job.is_some() {
            if cmd == 5 && !self.deleting {
                self.cancel.store(true, Ordering::Relaxed)
            }
            return;
        }
        if self.prompt.is_some() {
            if cmd == 11 {
                let p = self.prompt.take().unwrap();
                if i == 1 {
                    self.confirm(p, false)
                } else if i == 2 {
                    self.confirm(p, true)
                }
            }
            return;
        }
        if self.review && cmd != 11 && cmd != 12 {
            return;
        }
        match cmd {
            0 => {
                if i > 8 {
                    return;
                }
                self.page = i as i32;
                if self.page != 5 {
                    self.leftover_mode = false;
                }
                self.status = match self.page {
                    1 => self
                        .scan
                        .as_ref()
                        .map(|s| {
                            format!(
                                "{} lokasi cache · {} temuan lain",
                                s.report.groups.len(),
                                s.report.discovery.items.len()
                            )
                        })
                        .unwrap_or_default(),
                    3 => "Entri komputer dapat meminta izin administrator.".into(),
                    5 => "Ukuran estimasi dari Windows".into(),
                    0 => "Belum ada pemindaian pada sesi ini.".into(),
                    _ => String::new(),
                };
                self.reset_filters();
                if self.page == 5 && self.apps.is_empty() {
                    self.load_apps()
                }
                if self.page == 6 && !cfg!(feature = "ui-check") {
                    self.backups = orphan::list_backups();
                    if self.reg_errors.is_empty() {
                        self.status =
                            format!("Siap memindai · {} cadangan tersedia", self.backups.len());
                    }
                }
                self.tree = vec![];
                self.trail.clear();
            }
            1 => {
                self.refresh();
                if self.page == 5 {
                    self.load_apps()
                } else if self.page == 6 {
                    self.cmd(29, 0)
                }
            }
            2 => {
                self.reset_filters();
                self.tree = vec![];
                self.trail.clear();
                let drives = self.prefs.drives.clone();
                let mut profiles = vec![];
                if self.prefs.ai {
                    profiles.push("ai".into())
                }
                if self.prefs.dev {
                    profiles.push("dev".into())
                }
                if i == 1 {
                    profiles.push("deep".into())
                }
                self.scan = None;
                self.page = 1;
                self.status = if i == 1 {
                    "Deep Scan sedang berjalan…".into()
                } else {
                    "Memeriksa cache…".into()
                };
                let ignore = self.prefs.ignore.clone();
                self.job(move |cancel, progress| {
                    let mut plan = cleaner::Plan::default();
                    plan.ignore = ignore;
                    let report = plan.scan(&drives, &profiles, cancel, progress)?;
                    let chosen = report
                        .groups
                        .iter()
                        .filter(|g| {
                            i == 0
                                && !g.busy
                                && matches!(g.category.as_str(), "Browser" | "Aplikasi")
                        })
                        .map(|g| g.id)
                        .collect();
                    Ok(Work::Scan(Scan {
                        report,
                        plan,
                        chosen,
                        prepared: HashMap::new(),
                    }))
                });
            }
            3 => {
                self.reset_filters();
                if let Some(id) = self.prefs.drives.get(i) {
                    self.filter = id.clone();
                    self.page = 1;
                    self.status = if self.scan.is_some() {
                        format!("Hasil untuk drive {}", self.filter)
                    } else {
                        String::new()
                    };
                    self.tree = vec![];
                    self.trail.clear()
                }
            }
            4 => {
                if let Some(&item) = self.keys.get(i) {
                    match item {
                        Item::Cache(id) => {
                            let s = self.scan.as_mut().unwrap();
                            if (!s.report.groups[id].busy || s.report.groups[id].closable)
                                && !s.chosen.remove(&id)
                            {
                                s.chosen.insert(id);
                            }
                        }
                        Item::Deep(id) => {
                            let mut s = self.scan.take().unwrap();
                            self.status = "Memeriksa lokasi…".into();
                            self.job(move |cancel, _| {
                                let r = s.plan.prepare(s.report.token, id, cancel).map(|g| {
                                    s.prepared.insert(id, g.id);
                                    if !g.busy {
                                        s.chosen.insert(g.id);
                                    }
                                    s.report.groups.push(g);
                                });
                                Ok(Work::Prepared(s, r))
                            });
                        }
                        Item::Disk(index) => {
                            let id = self.disks[index].id.clone();
                            if self.prefs.drives.contains(&id) {
                                if self.prefs.drives.len() > 1 {
                                    self.prefs.drives.retain(|d| d != &id);
                                    self.filter.clear()
                                }
                            } else {
                                self.prefs.drives.push(id.clone());
                                self.filter = id
                            }
                            self.scan = None;
                            self.save()
                        }
                        Item::Folder(id) => {
                            self.query.clear();
                            self.tree_chosen.clear();
                            self.trail.push(id)
                        }
                        Item::Up => {
                            self.query.clear();
                            self.tree_chosen.clear();
                            self.trail.pop();
                        }
                        Item::Startup(id) => {
                            let s = &self.startup[id];
                            let label = s.name.clone();
                            if !s.editable && s.scope == "Komputer" && s.enabled.is_some() {
                                self.prompt = Some(Prompt::Startup(
                                    s.name.clone(),
                                    s.source.clone(),
                                    s.enabled != Some(true),
                                ))
                            } else if s.editable {
                                match startup::set_startup(
                                    s.name.clone(),
                                    s.scope.clone(),
                                    s.source.clone(),
                                    s.own,
                                    s.enabled != Some(true),
                                ) {
                                    Ok(rows) => {
                                        self.startup = rows;
                                        self.status = "Startup diperbarui.".into();
                                        self.record(format!("Startup {} diperbarui", label))
                                    }
                                    Err(e) => self.status = e,
                                }
                            }
                        }
                        Item::Profile(id) => self.cmd(10, id),
                        Item::Unignore(id) => {
                            self.prefs.ignore.remove(id);
                            self.scan = None;
                            self.files = Default::default();
                            self.marked.clear();
                            self.save();
                        }
                        Item::Hit(id) => {
                            if !self.files.rows[id].locked && !self.marked.remove(&id) {
                                self.marked.insert(id);
                            }
                        }
                        Item::Info => {}
                        Item::App(id) => {
                            let a = self.apps[id].clone();
                            let target = remove::target(&a);
                            self.prompt = Some(Prompt::AppAction(a, target));
                        }
                        Item::Leftover(id) => {
                            if !self.leftover_chosen.remove(&id) {
                                self.leftover_chosen.insert(id);
                            }
                        }
                        Item::RegError(id) => {
                            if !self.reg_chosen.remove(&id) {
                                self.reg_chosen.insert(id);
                            }
                        }
                        Item::Archive(id) => {
                            let a = &self.stale[id];
                            self.prompt =
                                Some(Prompt::Archive(a.name.clone(), a.machine, a.path.clone()))
                        }
                        Item::Restore(id) => {
                            let b = self.backups[id].clone();
                            self.prompt = Some(Prompt::Restore(b));
                        }
                    }
                }
            }
            6 => {
                if self.page == 2 {
                    self.tree = vec![];
                    self.trail.clear();
                } else {
                    self.filter = if self.filter.is_empty() {
                        self.prefs.drives.first().cloned()
                    } else {
                        self.prefs
                            .drives
                            .iter()
                            .position(|s| s == &self.filter)
                            .and_then(|i| self.prefs.drives.get(i + 1).cloned())
                    }
                    .unwrap_or_default()
                }
            }
            7 => self.sort = (self.sort + 1) % 3,
            8 => {
                let drive = self.main_drive();
                if drive.is_empty() {
                    return;
                }
                self.tree = vec![];
                self.trail.clear();
                self.status = "Menghitung ukuran folder…".into();
                self.job(move |cancel, progress| {
                    let mut t = vec![storage::Node {
                        name: drive.clone(),
                        ..Default::default()
                    }];
                    let n =
                        storage::walk(&mut t, PathBuf::from(format!("{drive}\\")), cancel, |n| {
                            progress(format!("{n} folder diperiksa"))
                        })?;
                    Ok(Work::Tree(t, n))
                });
            }
            9 => {
                self.force = false;
                self.review = !self.chosen().is_empty()
            }
            10 => {
                match i {
                    0 => self.prefs.dev = !self.prefs.dev,
                    1 => self.prefs.ai = !self.prefs.ai,
                    2 => self.prefs.welcome = false,
                    3 => {
                        self.files = Default::default();
                        self.marked.clear();
                        self.apps = vec![];
                        self.stale = vec![];
                        self.icons = Default::default();
                        self.remains.clear();
                        self.leftover_mode = false;
                        self.leftover_chosen.clear();
                        self.status = "Hasil pemindaian dilepas.".into()
                    }
                    _ => {}
                }
                self.scan = None;
                self.save()
            }
            11 => {
                if self.review {
                    if i == 1 && self.allow_force() && !self.force {
                        return;
                    }
                    let force = self.force && self.allow_force();
                    self.review = false;
                    self.force = false;
                    if i == 1 {
                        let ids = self.chosen();
                        let mut s = self.scan.take().unwrap();
                        self.deleting = true;
                        self.status = "Menghapus berkas terpilih…".into();
                        self.job(move |_, _| {
                            let o = s.plan.clean(s.report.token, &ids, force)?;
                            Ok(Work::Cleaned(o))
                        });
                    }
                } else {
                    self.prefs.welcome = true;
                    self.page = if i == 0 { 2 } else { 0 };
                    self.save()
                }
            }
            37 => {
                self.prefs.theme = (self.prefs.theme + 1) % 3;
                self.save();
            }
            38 => {
                self.prefs.english = !self.prefs.english;
                self.save();
            }
            39 if i < 4 => {
                self.tool = i;
                self.reset_filters();
                self.marked.clear();
                self.age = 0;
                self.files = Default::default();
                self.status.clear();
            }
            41 if self.page == 8 && !self.marked.is_empty() => {
                let mut ids: Vec<_> = self.marked.iter().copied().collect();
                ids.sort_unstable();
                let mut body = if self.prefs.english {
                    "Permanent deletion bypasses the Recycle Bin. Project files may contain local changes. Review all selected paths, including hidden results.\n".to_owned()
                } else {
                    "Penghapusan melewati Recycle Bin. Berkas proyek mungkin berisi perubahan lokal. Tinjau semua pilihan termasuk hasil tersembunyi.\n".to_owned()
                };
                for &id in &ids {
                    let r = &self.files.rows[id];
                    body.push_str(&format!("\n{} · {}", fmt(r.bytes), r.path.display()));
                }
                self.prompt = Some(Prompt::Files(ids, body));
            }
            21 if self.page == 8 => {
                self.minimum = 0;
                self.age = 0;
                self.query.clear();
            }
            46 if self.page == 8 => {
                self.marked.clear();
                self.files = Default::default();
                self.status.clear();
            }
            42 => self.age = (self.age + 1) % 4,
            43 => self.marked.clear(),
            44 if self.page == 1 => {
                if self.scan.is_none() {
                    self.cmd(2, 0)
                }
                self.category = 5;
                self.query.clear();
                self.minimum = 0;
                if let Some(s) = &mut self.scan {
                    s.chosen = s
                        .report
                        .groups
                        .iter()
                        .filter(|g| {
                            !g.busy && matches!(g.category.as_str(), "Browser" | "Aplikasi")
                        })
                        .map(|g| g.id)
                        .collect();
                }
            }
            24 => {
                self.reg_tab = i as i32;
                self.stale = orphan::stale_entries();
                self.backups = orphan::list_backups();
            }
            26 => {
                let max = if self.page == 5 {
                    SOURCES.len()
                } else if self.page == 7 {
                    HISTORY_FILTERS.len()
                } else {
                    CATEGORIES.len()
                };
                if i < max {
                    self.category = i;
                }
            }
            _ => self.manage_cmd(cmd),
        }
    }
}
fn main() -> Result<(), slint::PlatformError> {
    admin::dispatch();
    if !cfg!(feature = "ui-check")
        && std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--benchmark-deep"))
        && !tray::ensure_single_instance()
    {
        return Ok(());
    }
    let ui = MainWindow::new()?;
    let mut state = State {
        prefs: if cfg!(feature = "ui-check") {
            Prefs::default()
        } else {
            std::fs::read(config())
                .or_else(|_| std::fs::read(legacy_config()))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Prefs {
                    dev: true,
                    ai: true,
                    ..Default::default()
                })
        },
        status: "Belum ada pemindaian pada sesi ini.".into(),
        ..Default::default()
    };
    if !cfg!(feature = "ui-check") {
        state.refresh();
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--benchmark-deep")) {
        state.benchmark = true;
        state.prefs.welcome = true;
        state.prefs.dev = true;
        state.prefs.ai = true;
        state.prefs.drives = state
            .disks
            .iter()
            .filter(|d| d.id == "C:")
            .map(|d| d.id.clone())
            .collect();
        if state.prefs.drives.is_empty() {
            return Ok(());
        }
        let weak = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_secs(3), move || {
            if let Some(w) = weak.upgrade() {
                w.invoke_cmd(2, 1)
            }
        });
    }
    #[cfg(feature = "ui-check")]
    {
        state = ui_check::example();
    }
    ui.set_folder(
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Downloads")
            .display()
            .to_string()
            .into(),
    );
    #[cfg(feature = "ui-check")]
    ui.set_folder(r"D:\Projects".into());
    state.render(&ui);
    let is_benchmark = state.benchmark;
    let state = Rc::new(RefCell::new(state));
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if weak.upgrade().is_some_and(|w| w.get_deleting()) {
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
    let weak = ui.as_weak();
    let saved_bounds: Rc<RefCell<Option<(slint::PhysicalPosition, slint::PhysicalSize)>>> =
        Rc::new(RefCell::new(None));
    ui.on_frame(move |id| {
        if let Some(w) = weak.upgrade() {
            let win = w.window();
            match id {
                0 => {
                    *saved_bounds.borrow_mut() = None;
                    win.with_winit_window(|v| {
                        let _ = v.drag_window();
                    });
                }
                1 => win.set_minimized(true),
                2 => {
                    let mut saved = saved_bounds.borrow_mut();
                    if let Some((pos, size)) = saved.take() {
                        win.set_position(pos);
                        win.set_size(size);
                    } else {
                        let pos = win.position();
                        let size = win.size();
                        let cx = pos.x + (size.width as i32) / 2;
                        let cy = pos.y + (size.height as i32) / 2;
                        if let Some((wx, wy, ww, wh)) = windows::work_area(cx, cy) {
                            *saved = Some((pos, size));
                            win.set_position(slint::PhysicalPosition::new(wx, wy));
                            win.set_size(slint::PhysicalSize::new(ww, wh));
                        } else {
                            win.set_maximized(!win.is_maximized());
                        }
                    }
                }
                3 => {
                    if !w.get_deleting() {
                        let _ = w.hide();
                    }
                }
                _ => {}
            }
        }
    });
    let weak = ui.as_weak();
    let timer = Rc::new(slint::Timer::default());
    let s = state.clone();
    let qwin = ui.as_weak();
    ui.on_search(move |q| {
        if let Some(w) = qwin.upgrade() {
            let mut s = s.borrow_mut();
            if !s.review && s.prompt.is_none() {
                s.query = q.to_string();
                s.render(&w)
            }
        }
    });
    let s = state.clone();
    let qwin = ui.as_weak();
    ui.on_open_path(move |idx| {
        if let Some(w) = qwin.upgrade() {
            let mut st = s.borrow_mut();
            if let Some(path) = st.row_paths.get(idx as usize).cloned() {
                if let Err(e) = catalog::open_location(&path) {
                    st.status = e;
                    st.render(&w);
                }
            }
        }
    });
    let s = state.clone();
    let qwin = ui.as_weak();
    ui.on_folder_action(move |idx| {
        if let Some(w) = qwin.upgrade() {
            let mut st = s.borrow_mut();
            let i = idx as usize;
            if let (Some(&Item::Folder(node_id)), Some(path)) =
                (st.keys.get(i), st.row_paths.get(i).cloned())
            {
                if !remove::is_safe_delete_path(std::path::Path::new(&path)) {
                    st.status = "Folder sistem Windows dilindungi dan tidak dapat dihapus.".into();
                    st.render(&w);
                    return;
                }
                let (name, bytes) = st
                    .tree
                    .get(node_id)
                    .map(|n| (n.name.clone(), n.bytes))
                    .unwrap_or_default();
                let (detected_app, has_uninstaller) =
                    remove::inspect_folder_for_app(std::path::Path::new(&path), &st.apps);
                st.prompt = Some(Prompt::FolderAction {
                    node_id,
                    name,
                    path,
                    bytes,
                    detected_app,
                    has_uninstaller,
                });
                st.render(&w);
            }
        }
    });
    let s = state.clone();
    let qwin = ui.as_weak();
    ui.on_toggle_folder(move |idx| {
        if let Some(w) = qwin.upgrade() {
            let mut st = s.borrow_mut();
            let i = idx as usize;
            if let Some(&Item::Folder(node_id)) = st.keys.get(i) {
                if !st.tree_chosen.remove(&node_id) {
                    st.tree_chosen.insert(node_id);
                }
                st.render(&w);
            }
        }
    });
    let s = state.clone();
    let qwin = ui.as_weak();
    ui.on_related(move |title| {
        if let Some(w) = qwin.upgrade() {
            s.borrow_mut().context_app = title.split('·').next().unwrap_or("").trim().to_owned();
            w.invoke_cmd(20, 0);
        }
    });
    ui.on_cmd(move |id, i| {
        if let Some(w) = weak.upgrade() {
            if cfg!(feature = "ui-check") && !matches!(id, 0 | 38 | 44) {
                return;
            }
            if id == 35 {
                let mut s = state.borrow_mut();
                match i {
                    0 => {
                        if !s.update_busy {
                            s.update_modal = false;
                        }
                    }
                    1 => {
                        let url = s
                            .update_info
                            .as_ref()
                            .map(|u| u.url.as_str())
                            .unwrap_or(updater::REPO_URL);
                        let _ = updater::open_url(url);
                    }
                    2 => {
                        if !s.update_busy {
                            s.update_busy = true;
                            s.update_status = "Memeriksa pembaruan di GitHub…".into();
                            let uw = w.as_weak();
                            std::thread::spawn(move || {
                                let res = updater::check_latest();
                                updater::store_event(updater::UpdateEvent::Checked(res));
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(w) = uw.upgrade() {
                                        w.invoke_cmd(36, 0);
                                    }
                                });
                            });
                        }
                    }
                    3 => {
                        if !s.update_busy {
                            if let Some(info) = s.update_info.clone() {
                                if !info.download.is_empty() {
                                    s.update_busy = true;
                                    s.update_status =
                                        format!("Mengunduh Luma {} dari GitHub…", info.tag);
                                    let uw = w.as_weak();
                                    std::thread::spawn(move || {
                                        let res = updater::download_and_apply(&info.download)
                                            .map(|_| info.tag);
                                        updater::store_event(updater::UpdateEvent::Applied(res));
                                        let _ = slint::invoke_from_event_loop(move || {
                                            if let Some(w) = uw.upgrade() {
                                                w.invoke_cmd(36, 0);
                                            }
                                        });
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
                s.render(&w);
                return;
            }
            let mut s = state.borrow_mut();
            if s.benchmark && !(id == 2 && i == 1 || id == 5) {
                return;
            }
            if s.job.is_none() && s.prompt.is_none() && !s.review && id == 45 {
                match finder::local(&w.get_exclusion()) {
                    Ok(p) => {
                        if !s.prefs.ignore.contains(&p) {
                            s.prefs.ignore.push(p);
                        }
                        s.scan = None;
                        s.files = Default::default();
                        s.marked.clear();
                        s.status.clear();
                        s.save();
                        w.set_exclusion("".into());
                    }
                    Err(e) => s.status = e,
                }
            } else if s.page == 8
                && (id == 40 || id == 1)
                && s.job.is_none()
                && s.prompt.is_none()
                && !s.review
            {
                let mode = s.tool;
                let folder = w.get_folder().to_string();
                let ignored = s.prefs.ignore.clone();
                s.files = Default::default();
                s.marked.clear();
                s.status = "Memeriksa berkas…".into();
                s.job(move |cancel, progress| {
                    finder::scan(&folder, mode, &ignored, cancel, progress).map(Work::Files)
                });
            } else {
                s.cmd(id, i as usize);
            }
            s.render(&w);
            if s.job.is_some() && !timer.running() {
                let weak = weak.clone();
                let st = state.clone();
                let stop = Rc::downgrade(&timer);
                timer.start(
                    slint::TimerMode::Repeated,
                    std::time::Duration::from_millis(120),
                    move || {
                        if let Some(w) = weak.upgrade() {
                            let mut s = st.borrow_mut();
                            s.poll(&w);
                            if s.job.is_none() {
                                if s.benchmark {
                                    let report = serde_json::json!({
                                        "status": s.status,
                                        "items": w.get_count(),
                                        "completed": s.scan.is_some()
                                    });
                                    let path = std::env::temp_dir()
                                        .join(format!("luma-bench-{}.json", std::process::id()));
                                    let _ = std::fs::write(path, report.to_string());
                                    let weak = w.as_weak();
                                    slint::Timer::single_shot(
                                        std::time::Duration::from_secs(3),
                                        move || {
                                            if let Some(w) = weak.upgrade() {
                                                let _ = w.hide();
                                            }
                                        },
                                    );
                                }
                                if let Some(t) = stop.upgrade() {
                                    t.stop()
                                }
                            }
                        }
                    },
                );
            }
        }
    });
    #[cfg(feature = "ui-check")]
    let _check = ui_check::run(&ui);
    if cfg!(feature = "ui-check") || is_benchmark {
        ui.run()
    } else {
        let tray_weak = ui.as_weak();
        tray::spawn(move |ev| {
            let weak = tray_weak.clone();
            let _ = slint::invoke_from_event_loop(move || match ev {
                tray::TrayEvent::Show => {
                    if let Some(w) = weak.upgrade() {
                        let _ = w.show();
                        w.window().set_minimized(false);
                        w.window().with_winit_window(|v| {
                            v.set_visible(true);
                            v.focus_window();
                        });
                    }
                }
                tray::TrayEvent::Scan => {
                    if let Some(w) = weak.upgrade() {
                        let _ = w.show();
                        w.window().set_minimized(false);
                        w.window().with_winit_window(|v| {
                            v.set_visible(true);
                            v.focus_window();
                        });
                        w.invoke_cmd(2, 0);
                    }
                }
                tray::TrayEvent::Quit => {
                    let _ = slint::quit_event_loop();
                }
            });
        });
        // Cek pembaruan otomatis secara senyap di background saat aplikasi mulai (untuk menampilkan dot notifikasi)
        let upd_weak = ui.as_weak();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Ok(info) = updater::check_latest() {
                updater::store_event(updater::UpdateEvent::Silent(info));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = upd_weak.upgrade() {
                        w.invoke_cmd(36, 0);
                    }
                });
            }
        });
        // Auto-size & center jendela agar selalu pas dan tidak pernah over di laptop layar kecil
        if let Some((wx, wy, ww, wh)) = windows::work_area(0, 0) {
            let scale = ui.window().scale_factor().max(1.0);
            let target_w = (1080.0 * scale)
                .min((ww as f32) * 0.88)
                .max((640.0 * scale).min(ww as f32)) as u32;
            let target_h = (690.0 * scale)
                .min((wh as f32) * 0.88)
                .max((380.0 * scale).min(wh as f32)) as u32;
            let px = wx + ((ww as i32 - target_w as i32) / 2).max(0);
            let py = wy + ((wh as i32 - target_h as i32) / 2).max(0);
            ui.window()
                .set_size(slint::PhysicalSize::new(target_w, target_h));
            ui.window()
                .set_position(slint::PhysicalPosition::new(px, py));
        }
        ui.show()?;
        slint::run_event_loop_until_quit()
    }
}
