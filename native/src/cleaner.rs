#[path = "deep.rs"]
pub mod deep;
#[path = "finder.rs"]
pub mod finder;
#[path = "locks.rs"]
pub mod locks;
use crate::windows::processes;
use serde::Serialize;
use std::{
    collections::HashSet,
    env,
    fs::{self, File, OpenOptions},
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::*;

#[derive(PartialEq, Debug)]
struct Stamp {
    volume: u32,
    id: u64,
    written: u64,
    created: u64,
    size: u64,
}
struct Candidate {
    path: PathBuf,
    stamp: Stamp,
}
struct Rule {
    app: String,
    process: String,
    category: String,
    root: PathBuf,
}
struct Batch {
    allow_close: bool,
    rule: Rule,
    files: Vec<Candidate>,
}
#[derive(Default)]
pub struct Plan {
    pub ignore: Vec<PathBuf>,
    options: std::collections::HashMap<usize, Rule>,
    token: u32,
    batches: Vec<Batch>,
}
#[derive(Serialize)]
pub struct Report {
    pub discovery: deep::Discovery,
    pub token: u32,
    pub groups: Vec<Group>,
    pub skipped: usize,
}
#[derive(Serialize)]
pub struct Group {
    pub closable: bool,
    pub id: usize,
    pub app: String,
    pub category: String,
    pub path: String,
    pub count: usize,
    pub bytes: u64,
    pub busy: bool,
}
#[derive(Serialize, Default)]
pub struct Outcome {
    pub forced: usize,
    pub deleted: usize,
    pub skipped: usize,
    pub bytes: u64,
}

// Never traverse directory junctions, cloud placeholders or symbolic links.
pub fn plain(path: &Path) -> bool {
    path.ancestors().all(|p| {
        fs::symlink_metadata(p).is_ok_and(|m| {
            m.file_attributes() & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE) == 0
        })
    })
}
fn inspect(path: &Path, delete: bool) -> Option<(File, Stamp)> {
    inspect_access(path, delete, 0)
}
fn inspect_access(path: &Path, delete: bool, extra: u32) -> Option<(File, Stamp)> {
    let f = OpenOptions::new()
        .access_mode(extra | FILE_READ_ATTRIBUTES | if delete { DELETE } else { 0 })
        .share_mode(if delete {
            0
        } else {
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    unsafe {
        let h = f.as_raw_handle();
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(h, &mut info) == 0
            || info.nNumberOfLinks != 1
            || info.dwFileAttributes
                & (FILE_ATTRIBUTE_DIRECTORY
                    | FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_SYSTEM
                    | FILE_ATTRIBUTE_READONLY
                    | FILE_ATTRIBUTE_OFFLINE)
                != 0
        {
            return None;
        }
        // Compare the resolved path on the same handle that will receive the delete request.
        let mut buf = [0u16; 1024];
        let n = GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as _, 0) as usize;
        if n == 0 || n >= buf.len() {
            return None;
        }
        let actual = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
        let expected = PathBuf::from(format!(r"\\?\{}", path.to_str()?));
        if !actual.to_str()?.eq_ignore_ascii_case(expected.to_str()?) {
            return None;
        }
        let pair = |h: u32, l: u32| (h as u64) << 32 | l as u64;
        Some((
            f,
            Stamp {
                volume: info.dwVolumeSerialNumber,
                id: pair(info.nFileIndexHigh, info.nFileIndexLow),
                written: pair(
                    info.ftLastWriteTime.dwHighDateTime,
                    info.ftLastWriteTime.dwLowDateTime,
                ),
                created: pair(
                    info.ftCreationTime.dwHighDateTime,
                    info.ftCreationTime.dwLowDateTime,
                ),
                size: pair(info.nFileSizeHigh, info.nFileSizeLow),
            },
        ))
    }
}
fn erase(c: &Candidate, root: &Path) -> bool {
    let path = root.join(&c.path);
    if !path.starts_with(root) || !plain(&path) {
        return false;
    }
    let Some((f, now)) = inspect(&path, true) else {
        return false;
    };
    if now != c.stamp {
        return false;
    }
    dispose(&f)
}
fn dispose(f: &File) -> bool {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            f.as_raw_handle(),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            std::mem::size_of_val(&disposition) as u32,
        ) != 0
    }
}
fn rules(drives: &[String], profiles: &[String]) -> Vec<Rule> {
    let mut rules = vec![];
    let mut seen = HashSet::new();
    let base = |key: &str| {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && drives.iter().any(|d| p.starts_with(format!("{d}\\"))))
    };
    let mut add = |app: &str, process: &str, category: &str, root: PathBuf| {
        if root.is_dir() && plain(&root) {
            let key = root.to_string_lossy().to_ascii_lowercase();
            if seen.insert(key) {
                rules.push(Rule {
                    app: app.into(),
                    process: process.into(),
                    category: category.into(),
                    root,
                });
            }
        }
    };
    let has_dev = profiles.iter().any(|p| p == "dev");
    let has_ai = profiles.iter().any(|p| p == "ai");

    if let Some(local) = base("LOCALAPPDATA") {
        // 1. Semua Browser Chromium (multi-profile + Cache_Data, Code Cache, GPUCache)
        for (app, process, sub) in [
            ("Google Chrome", "chrome.exe", r"Google\Chrome"),
            ("Chrome Beta", "chrome.exe", r"Google\Chrome Beta"),
            ("Chrome Canary", "chrome.exe", r"Google\Chrome SxS"),
            ("Microsoft Edge", "msedge.exe", r"Microsoft\Edge"),
            ("Edge Beta", "msedge.exe", r"Microsoft\Edge Beta"),
            ("Edge Dev", "msedge.exe", r"Microsoft\Edge Dev"),
            ("Brave", "brave.exe", r"BraveSoftware\Brave-Browser"),
            ("Vivaldi", "vivaldi.exe", r"Vivaldi"),
            ("Chromium", "chromium.exe", r"Chromium"),
            ("Thorium", "thorium.exe", r"Thorium"),
            ("Yandex Browser", "browser.exe", r"Yandex\YandexBrowser"),
            ("Arc", "arc.exe", r"Arc"),
            ("CentBrowser", "chrome.exe", r"CentBrowser"),
        ] {
            let parent = local.join(sub).join("User Data");
            if !plain(&parent) {
                continue;
            }
            if let Ok(entries) = fs::read_dir(parent) {
                for profile in entries.flatten() {
                    let name = profile.file_name().to_string_lossy().into_owned();
                    if name == "Default"
                        || name
                            .strip_prefix("Profile ")
                            .is_some_and(|s| s.parse::<u32>().is_ok())
                    {
                        for (suffix, sub_dir) in [
                            ("", r"Cache\Cache_Data"),
                            (" · Code Cache", "Code Cache"),
                            (" · GPUCache", "GPUCache"),
                        ] {
                            add(
                                &format!("{app} · {name}{suffix}"),
                                process,
                                "Browser",
                                profile.path().join(sub_dir),
                            );
                        }
                    }
                }
            }
        }

        // 2. Semua Browser Gecko / Firefox-based
        for (app, process, sub) in [
            ("Firefox", "firefox.exe", r"Mozilla\Firefox\Profiles"),
            ("Zen Browser", "zen.exe", r"zen\Profiles"),
            ("Floorp", "floorp.exe", r"Floorp\Profiles"),
            ("LibreWolf", "librewolf.exe", r"LibreWolf\Profiles"),
            ("Waterfox", "waterfox.exe", r"Waterfox\Profiles"),
        ] {
            if let Ok(entries) = fs::read_dir(local.join(sub)) {
                for p in entries.flatten() {
                    add(app, process, "Browser", p.path().join(r"cache2\entries"));
                }
            }
        }

        // 3. Browser Opera & Aplikasi Harian / Game / Shader / Temp
        for (app, exe, cat, sub) in [
            ("Opera", "opera.exe", "Browser", r"Opera Software\Opera Stable\Cache\Cache_Data"),
            ("Opera GX", "opera.exe", "Browser", r"Opera Software\Opera GX Stable\Cache\Cache_Data"),
            ("Opera Air", "opera.exe", "Browser", r"Opera Software\Opera Air Stable\Cache\Cache_Data"),
            ("Microsoft Teams", "ms-teams.exe", "Aplikasi", r"Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\EBWebView\Default\Cache\Cache_Data"),
            ("Spotify · Data", "spotify.exe", "Aplikasi", r"Spotify\Data"),
            ("Steam", "steam.exe", "Aplikasi", r"Steam\htmlcache\Cache\Cache_Data"),
            ("Epic Games", "epicgameslauncher.exe", "Aplikasi", r"EpicGamesLauncher\Saved\webcache\Cache\Cache_Data"),
            ("Epic Games (v2)", "epicgameslauncher.exe", "Aplikasi", r"EpicGamesLauncher\Saved\webcache_4430\Cache\Cache_Data"),
            ("CapCut", "capcut.exe", "Aplikasi", r"CapCut\User Data\Cache"),
            ("Windows Temp", "", "Aplikasi", "Temp"),
            ("Crash Dumps", "", "Aplikasi", "CrashDumps"),
            ("DirectX Shader Cache", "", "Aplikasi", "D3DSCache"),
            ("NVIDIA DXCache", "", "Aplikasi", r"NVIDIA\DXCache"),
            ("NVIDIA GLCache", "", "Aplikasi", r"NVIDIA\GLCache"),
            ("AMD DxCache", "", "Aplikasi", r"AMD\DxCache"),
        ] {
            add(app, exe, cat, local.join(sub));
        }

        // 4. Store Packages (AI: ChatGPT, Codex, Claude; Browser Arc; WhatsApp)
        if let Ok(packages) = fs::read_dir(local.join("Packages")) {
            for pkg in packages.flatten() {
                let n = pkg.file_name().to_string_lossy().to_lowercase();
                if n.starts_with("5319275a.whatsappdesktop_") {
                    add("WhatsApp", "whatsapp.exe", "Aplikasi", pkg.path().join("TempState"));
                }
                if n.starts_with("thebrowsercompany.arc_") {
                    add(
                        "Arc Browser",
                        "arc.exe",
                        "Browser",
                        pkg.path().join(r"LocalCache\Local\Arc\User Data\Default\Cache\Cache_Data"),
                    );
                }
                if has_ai {
                    let ai_match = if n.contains("chatgpt") {
                        Some(("ChatGPT", "chatgpt.exe"))
                    } else if n.starts_with("openai.codex_") {
                        Some(("Codex", "codex.exe"))
                    } else if n.starts_with("claude_") || n.contains("anthropic") {
                        Some(("Claude", "claude.exe"))
                    } else {
                        None
                    };
                    if let Some((dir, exe)) = ai_match {
                        // Electron-style Roaming cache di dalam Store Package
                        for sub in [
                            r"Cache\Cache_Data",
                            "GPUCache",
                            "Code Cache",
                            "DawnGraphiteCache",
                            "DawnWebGPUCache",
                        ] {
                            add(
                                dir,
                                exe,
                                "AI",
                                pkg.path().join(r"LocalCache\Roaming").join(dir).join(sub),
                            );
                        }
                        // WebView2 / LocalState / INetCache (dipakai ChatGPT Windows Store modern)
                        for sub in [
                            r"LocalState\EBWebView\Default\Cache\Cache_Data",
                            r"LocalState\EBWebView\Default\Code Cache",
                            r"LocalState\EBWebView\Default\GPUCache",
                            r"LocalCache\Local\OpenAI\ChatGPT\EBWebView\Default\Cache\Cache_Data",
                            r"LocalCache\Local\EBWebView\Default\Cache\Cache_Data",
                            r"AC\INetCache",
                            "TempState",
                        ] {
                            add(dir, exe, "AI", pkg.path().join(sub));
                        }
                    }
                }
            }
        }

        // 5. Developer Caches di LocalAppData (semua ekosistem: JS/Node, Python, Go, .NET, PHP, JetBrains, Android, VS)
        if has_dev {
            for (app, exe, sub) in [
                ("pip · HTTP", "python.exe", r"pip\Cache\http-v2"),
                ("pip · Cache", "python.exe", r"pip\cache"),
                ("uv · Cache", "uv.exe", r"uv\cache"),
                ("Poetry · Cache", "python.exe", r"pypoetry\Cache"),
                ("Ruff · Cache", "ruff.exe", r"ruff\cache"),
                ("npm · Cache", "node.exe", "npm-cache"),
                ("pnpm · Cache", "node.exe", "pnpm-cache"),
                ("Yarn · Cache", "node.exe", r"Yarn\Cache"),
                ("node-gyp · Cache", "node.exe", r"node-gyp\Cache"),
                ("TypeScript · Cache", "node.exe", r"Microsoft\TypeScript"),
                ("Electron · Cache", "node.exe", r"electron\Cache"),
                ("Go · Build Cache", "go.exe", "go-build"),
                ("NuGet · v3 Cache", "dotnet.exe", r"NuGet\v3-cache"),
                ("NuGet · Plugins Cache", "dotnet.exe", r"NuGet\plugins-cache"),
                ("Composer · Cache", "php.exe", r"Composer\files"),
                ("Pub · Temp", "dart.exe", r"Pub\Cache\_temp"),
                ("Sublime Text", "sublime_text.exe", r"Sublime Text\Cache"),
                ("GitHub Desktop", "githubdesktop.exe", r"GitHubDesktop\Cache"),
                ("Docker · Logs", "docker desktop.exe", r"Docker\log"),
            ] {
                add(app, exe, "Developer", local.join(sub));
            }
            // JetBrains semua IDE (IntelliJ, PyCharm, WebStorm, RustRover, Rider, GoLand, CLion, PhpStorm)
            if let Ok(jb) = fs::read_dir(local.join("JetBrains")) {
                for ide in jb.flatten() {
                    let name = ide.file_name().to_string_lossy().to_string();
                    add(
                        &format!("JetBrains · {name}"),
                        "idea64.exe",
                        "Developer",
                        ide.path().join("caches"),
                    );
                }
            }
            // Android Studio
            if let Ok(goog) = fs::read_dir(local.join("Google")) {
                for ide in goog.flatten() {
                    let name = ide.file_name().to_string_lossy().to_string();
                    if name.starts_with("AndroidStudio") {
                        add(
                            &format!("{name} · Caches"),
                            "studio64.exe",
                            "Developer",
                            ide.path().join("caches"),
                        );
                    }
                }
            }
        }

        // 6. AI Caches di LocalAppData
        if has_ai {
            for (app, exe, sub) in [
                ("Perplexity", "perplexity.exe", r"Perplexity\Cache\Cache_Data"),
                ("Zed · Logs", "zed.exe", r"Zed\logs"),
                ("Ollama · Logs", "ollama app.exe", r"Ollama\logs"),
                ("GPT4All · Cache", "chat.exe", r"nomic.ai\GPT4All\cache"),
            ] {
                add(app, exe, "AI", local.join(sub));
            }
        }
    }

    if let Some(roam) = base("APPDATA") {
        // Electron / Desktop Apps di Roaming (Harian, Developer, AI)
        for (app, dir, exe, profile, cat) in [
            ("Slack", "Slack", "slack.exe", "basic", "Aplikasi"),
            ("Notion", "Notion", "notion.exe", "basic", "Aplikasi"),
            ("Figma", "Figma", "figma.exe", "basic", "Aplikasi"),
            ("Obsidian", "obsidian", "obsidian.exe", "basic", "Aplikasi"),
            ("Discord", "discord", "discord.exe", "basic", "Aplikasi"),
            ("Spotify", "Spotify", "spotify.exe", "basic", "Aplikasi"),
            ("VS Code", "Code", "code.exe", "dev", "Developer"),
            ("VS Code Insiders", "Code - Insiders", "code - insiders.exe", "dev", "Developer"),
            ("VSCodium", "VSCodium", "vscodium.exe", "dev", "Developer"),
            ("Postman", "Postman", "postman.exe", "dev", "Developer"),
            ("Insomnia", "Insomnia", "insomnia.exe", "dev", "Developer"),
            ("Bruno", "bruno", "bruno.exe", "dev", "Developer"),
            ("GitKraken", "GitKraken", "gitkraken.exe", "dev", "Developer"),
            ("Antigravity / Gemini", "Antigravity", "antigravity.exe", "ai", "AI"),
            ("Antigravity IDE", "Antigravity IDE", "antigravity.exe", "ai", "AI"),
            ("Cursor", "Cursor", "cursor.exe", "ai", "AI"),
            ("Windsurf", "Windsurf", "windsurf.exe", "ai", "AI"),
            ("Trae", "Trae", "trae.exe", "ai", "AI"),
            ("Kiro", "Kiro", "kiro.exe", "ai", "AI"),
            ("Void", "Void", "void.exe", "ai", "AI"),
            ("Claude", "Claude", "claude.exe", "ai", "AI"),
            ("Codex", "Codex", "codex.exe", "ai", "AI"),
            ("ChatGPT", "ChatGPT", "chatgpt.exe", "ai", "AI"),
            ("Ollama", "Ollama", "ollama app.exe", "ai", "AI"),
            ("LM Studio", "LM Studio", "lm studio.exe", "ai", "AI"),
            ("Jan", "Jan", "jan.exe", "ai", "AI"),
            ("Cherry Studio", "CherryStudio", "cherry studio.exe", "ai", "AI"),
            ("Msty", "Msty", "msty.exe", "ai", "AI"),
            ("Perplexity", "Perplexity", "perplexity.exe", "ai", "AI"),
            ("AnythingLLM", "anythingllm-desktop", "anythingllm desktop.exe", "ai", "AI"),
        ] {
            if profile != "basic" && !profiles.iter().any(|p| p == profile) {
                continue;
            }
            for sub in [
                r"Cache\Cache_Data",
                "GPUCache",
                "Code Cache",
                "CachedData",
                "CachedExtensionVSIXs",
                "DawnGraphiteCache",
                "DawnWebGPUCache",
                "GrShaderCache",
            ] {
                add(app, exe, cat, roam.join(dir).join(sub));
            }
        }
        // Aplikasi Harian & Dev lain di Roaming
        add(
            "Telegram Desktop",
            "telegram.exe",
            "Aplikasi",
            roam.join(r"Telegram Desktop\tdata\user_data\cache"),
        );
        add(
            "Adobe Media Cache",
            "afterfx.exe",
            "Aplikasi",
            roam.join(r"Adobe\Common\Media Cache Files"),
        );
        if has_dev {
            add("npm · Roaming Cache", "node.exe", "Developer", roam.join("npm-cache"));
        }
    }

    // 7. UserProfile Developer & AI CLI Caches (.cargo, .gradle, .bun, .gemini, .claude)
    if let Some(home) = base("USERPROFILE") {
        if has_dev {
            add("Cargo · Registry Cache", "cargo.exe", "Developer", home.join(r".cargo\registry\cache"));
            add("Cargo · Registry Src", "cargo.exe", "Developer", home.join(r".cargo\registry\src"));
            add("Gradle · Caches", "java.exe", "Developer", home.join(r".gradle\caches"));
            add("Bun · Install Cache", "bun.exe", "Developer", home.join(r".bun\install\cache"));
            add("Go · Mod Cache", "go.exe", "Developer", home.join(r"go\pkg\mod\cache"));
            add("Pre-commit · Cache", "python.exe", "Developer", home.join(r".cache\pre-commit"));
        }
        if has_ai {
            add("Gemini · Temp", "gemini.exe", "AI", home.join(r".gemini\tmp"));
            add("Claude Code · Debug", "claude.exe", "AI", home.join(r".claude\debug"));
        }
    }

    rules
}
fn running(exe: &str, set: &Option<HashSet<String>>) -> bool {
    if exe.is_empty() {
        return false;
    }
    set.as_ref().is_none_or(|s| {
        s.contains(exe)
            || (exe == "cargo.exe" && s.contains("rustc.exe"))
            || (exe == "python.exe"
                && s.iter()
                    .any(|x| x.starts_with("pip") || x.starts_with("python")))
    })
}
fn collect(
    root: &Path,
    cancel: &AtomicBool,
    skipped: &mut usize,
) -> Result<Vec<Candidate>, String> {
    let mut files = vec![];
    let mut stack = vec![(root.to_owned(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if !plain(&dir) || depth > 80 {
            *skipped += 1;
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            *skipped += 1;
            continue;
        };
        for entry in entries {
            if cancel.load(Ordering::Relaxed) {
                return Err("Pemindaian dibatalkan".into());
            }
            let Ok(entry) = entry else {
                *skipped += 1;
                continue;
            };
            let path = entry.path();
            let Ok(m) = entry.metadata() else {
                *skipped += 1;
                continue;
            };
            if m.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN)
                != 0
                || path.ends_with(".git")
            {
                *skipped += 1;
                continue;
            }
            if m.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if !m.is_file() {
                continue;
            }
            if let Some((_, stamp)) = inspect(&path, false) {
                files.push(Candidate {
                    path: path.strip_prefix(root).unwrap().to_owned(),
                    stamp,
                })
            } else {
                *skipped += 1
            }
        }
    }
    Ok(files)
}
impl Plan {
    pub fn scan(
        &mut self,
        drives: &[String],
        profiles: &[String],
        cancel: &AtomicBool,
        progress: impl Fn(String),
    ) -> Result<Report, String> {
        self.options.clear();
        self.batches.clear();
        self.token = self.token.wrapping_add(1);
        let mut report = Report {
            discovery: deep::Discovery::default(),
            token: self.token,
            groups: vec![],
            skipped: 0,
        };
        let mut batches = vec![];
        let processes = processes();
        let deep = profiles.iter().any(|p| p == "deep");
        let mut rules = rules(drives, profiles);
        if deep {
            let known = rules
                .iter()
                .map(|r| r.root.to_string_lossy().to_lowercase())
                .collect();
            for drive in crate::windows::disks()
                .into_iter()
                .filter(|d| drives.contains(&d.id))
            {
                let root = PathBuf::from(format!("{}\\", drive.id));
                rules.extend(report.discovery.walk(
                    root,
                    profiles,
                    &known,
                    &self.ignore,
                    cancel,
                    &progress,
                    &mut report.skipped,
                )?);
            }
        }
        for rule in rules {
            if finder::excluded(&rule.root, &self.ignore, true) {
                continue;
            }
            progress(rule.app.clone());
            let files = collect(&rule.root, cancel, &mut report.skipped)?;
            if files.is_empty() {
                continue;
            }
            report.groups.push(Group {
                id: batches.len(),
                app: rule.app.clone(),
                category: rule.category.clone(),
                path: rule.root.display().to_string(),
                count: files.len(),
                bytes: files.iter().map(|f| f.stamp.size).sum(),
                busy: running(&rule.process, &processes),
                closable: locks::supported(&rule.process),
            });
            batches.push(Batch {
                allow_close: running(&rule.process, &processes) && locks::supported(&rule.process),
                rule,
                files,
            });
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Pemindaian dibatalkan".into());
        }
        self.options.clear();
        for (id, item) in report.discovery.items.iter_mut().enumerate() {
            item.id = id;
            let p = PathBuf::from(&item.path);
            if let Some((exe, warning)) = deep::eligible(&p) {
                let root = if p
                    .file_name()
                    .is_some_and(|x| x.eq_ignore_ascii_case("cache"))
                {
                    p.join("Cache_Data")
                } else {
                    p
                };
                if plain(&root)
                    && !finder::excluded(&root, &self.ignore, true)
                    && !batches
                        .iter()
                        .any(|b| b.rule.root.starts_with(&root) || root.starts_with(&b.rule.root))
                {
                    item.warning = warning.into();
                    self.options.insert(
                        id,
                        Rule {
                            app: item.app.clone(),
                            process: exe.into(),
                            root,
                            category: "Deep".into(),
                        },
                    );
                }
            }
        }
        self.batches = batches;
        Ok(report)
    }
    pub fn prepare(&mut self, token: u32, id: usize, cancel: &AtomicBool) -> Result<Group, String> {
        if token != self.token {
            return Err("Pindai ulang".into());
        }
        let rule = self.options.get(&id).ok_or("Lokasi dilindungi")?;
        if !plain(&rule.root) {
            return Err("Lokasi berubah".into());
        }
        let files = collect(&rule.root, cancel, &mut 0)?;
        if files.is_empty() {
            return Err("Tidak ada berkas yang dapat dihapus".into());
        }
        let group = Group {
            id: self.batches.len(),
            app: rule.app.clone(),
            category: rule.category.clone(),
            path: rule.root.display().to_string(),
            count: files.len(),
            bytes: files.iter().map(|c| c.stamp.size).sum(),
            busy: running(&rule.process, &processes()),
            closable: false,
        };
        let rule = self.options.remove(&id).unwrap();
        self.batches.push(Batch {
            allow_close: false,
            rule,
            files,
        });
        Ok(group)
    }
    pub fn clean(&mut self, token: u32, ids: &[usize], force: bool) -> Result<Outcome, String> {
        if self.token != token || ids.is_empty() || ids.iter().any(|&i| i >= self.batches.len()) {
            return Err("Hasil kedaluwarsa. Pindai ulang.".into());
        }
        self.options.clear();
        let mut result = Outcome::default();
        for (id, batch) in std::mem::take(&mut self.batches).into_iter().enumerate() {
            if !ids.contains(&id) {
                continue;
            }
            if force && batch.allow_close && running(&batch.rule.process, &processes()) {
                result.forced += locks::release(&batch);
            }
            for chunk in batch.files.chunks(1024) {
                if running(&batch.rule.process, &processes()) {
                    result.skipped += chunk.len();
                    continue;
                }
                for c in chunk {
                    if erase(c, &batch.rule.root) {
                        result.deleted += 1;
                        result.bytes += c.stamp.size
                    } else {
                        result.skipped += 1
                    }
                }
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_scan_and_single_use() {
        let root = std::env::current_dir()
            .unwrap()
            .join(format!("fixture-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let cache = root.join("cache");
        fs::create_dir(&cache).unwrap();
        let keep = root.join("keep");
        fs::write(&keep, b"private").unwrap();
        fs::hard_link(&keep, cache.join("linked")).unwrap();
        let changed = cache.join("changed");
        fs::write(&changed, b"a").unwrap();
        let ok = cache.join("ok");
        fs::write(&ok, b"abc").unwrap();
        let mut skipped = 0;
        let files = collect(&cache, &AtomicBool::new(false), &mut skipped).unwrap();
        assert_eq!((files.len(), skipped), (2, 1));
        fs::write(&changed, b"updated").unwrap();
        let rule = Rule {
            app: "Test".into(),
            process: "luma-none-test.exe".into(),
            category: "test".into(),
            root: cache.clone(),
        };
        let mut plan = Plan {
            ignore: vec![],
            options: Default::default(),
            token: 7,
            batches: vec![Batch {
                allow_close: false,
                rule,
                files,
            }],
        };
        assert!(plan.clean(6, &[0], false).is_err());
        assert!(plan.clean(7, &[1], false).is_err());
        let outcome = plan.clean(7, &[0], false).unwrap();
        assert_eq!((outcome.deleted, outcome.skipped, outcome.bytes), (1, 1, 3));
        assert!(plan.clean(7, &[0], false).is_err());
        assert!(!ok.exists() && keep.exists() && changed.exists());
        assert!(collect(&cache, &AtomicBool::new(true), &mut 0).is_err());
        for file in [cache.join("linked"), changed, keep] {
            fs::remove_file(file).unwrap()
        }
        fs::remove_dir(cache).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn windows_read_only() {
        let drives = crate::windows::disks()
            .into_iter()
            .map(|d| d.id)
            .collect::<Vec<_>>();
        assert!(!drives.is_empty());
        let r = Plan::default()
            .scan(
                &drives,
                &["dev".into(), "ai".into()],
                &AtomicBool::new(false),
                |_| {},
            )
            .unwrap();
        println!(
            "drives {} groups {} skipped {} busy {}",
            drives.len(),
            r.groups.len(),
            r.skipped,
            r.groups.iter().filter(|g| g.busy).count()
        );
        assert!(processes().is_some())
    }
}

#[test]
fn verify_deep_selection() {
    let path = std::env::current_dir()
        .unwrap()
        .join(format!("verify-{}", std::process::id()));
    let build = path.join("target");
    fs::create_dir(&path).unwrap();
    fs::create_dir(&build).unwrap();
    let manifest = path.join("Cargo.toml");
    let marker = build.join(".rustc_info.json");
    assert!(deep::eligible(&build).is_none());
    fs::write(&manifest, b"keep").unwrap();
    fs::write(&marker, b"abc").unwrap();
    assert!(deep::eligible(&build).is_some());
    let mut plan = Plan::default();
    plan.options.insert(
        1,
        Rule {
            app: "Test".into(),
            process: "not_running_luma_test.exe".into(),
            root: build.clone(),
            category: "Deep".into(),
        },
    );
    let cancel = AtomicBool::new(false);
    assert!(plan.prepare(1, 1, &cancel).is_err());
    assert!(plan.prepare(0, 2, &cancel).is_err());
    let g = plan.prepare(0, 1, &cancel).unwrap();
    assert_eq!(g.bytes, 3);
    let new = build.join("after");
    fs::write(&new, b"keep").unwrap();
    let result = plan.clean(0, &[g.id], false).unwrap();
    assert_eq!(result.deleted, 1);
    assert!(manifest.is_file() && new.is_file() && !marker.exists());
    fs::remove_file(new).unwrap();
    fs::remove_file(manifest).unwrap();
    fs::remove_dir(build).unwrap();
    fs::remove_dir(path).unwrap();
}
#[test]
fn no_system_or_unrelated_force_close() {
    for name in [
        "explorer.exe",
        "svchost.exe",
        "System",
        "luma.exe",
        "node.exe",
        "powershell.exe",
        "",
    ] {
        assert!(!locks::supported(name))
    }
}
