use super::*;

// Exploratory matches never become deletion targets. Each subtree belongs
// to its outermost match, keeping large dependency trees out of memory.
#[derive(Serialize, Default)]
pub struct Discovery {
    pub folders: u64,
    pub items: Vec<Finding>,
}
#[derive(Serialize)]
pub struct Finding {
    pub id: usize,
    pub warning: String,
    pub app: String,
    pub path: String,
    pub bytes: u64,
    pub count: u64,
}
fn classify(p: &Path, dev: bool, ai: bool) -> Option<String> {
    let name = p.file_name()?.to_str()?.to_ascii_lowercase();
    let parent = p
        .parent()?
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let kind = match name.as_str() {
        "node_modules" if dev => "Node.js",
        "target" if dev && p.join(".rustc_info.json").is_file() => "Rust · Cargo",
        ".venv" if dev => "Python",
        ".gradle" if dev => "Gradle",
        "_cacache" if dev => "npm",
        "models" if ai && parent.eq_ignore_ascii_case(".ollama") => "Ollama",
        "models" if ai && parent.eq_ignore_ascii_case(".lmstudio") => "LM Studio",
        "hub" if ai && parent.eq_ignore_ascii_case("huggingface") => "Hugging Face",
        "cache" | "gpucache" | "code cache" | "cache_data" | "shadercache" | "cache2"
        | "dawncache" | "d3dscache" | "cacheddata" | "webcache" | ".cache" => {
            if name == ".cache" && p.join("huggingface").is_dir() {
                return None;
            }
            let owner = if parent == "Default" || parent.starts_with("Profile ") {
                p.ancestors()
                    .nth(3)
                    .and_then(Path::file_name)
                    .unwrap_or_default()
                    .to_string_lossy()
            } else {
                parent
            };
            return Some(format!("{owner} · {}", p.file_name()?.to_string_lossy()));
        }
        _ => return None,
    };
    Some(kind.to_owned())
}
impl Discovery {
    pub(super) fn walk(
        &mut self,
        root: PathBuf,
        profiles: &[String],
        known: &HashSet<String>,
        ignore: &[PathBuf],
        cancel: &AtomicBool,
        progress: &impl Fn(String),
        skipped: &mut usize,
    ) -> Result<Vec<Rule>, String> {
        let dev = profiles.iter().any(|p| p == "dev");
        let ai = profiles.iter().any(|p| p == "ai");
        let mut stack: Vec<(PathBuf, Option<usize>)> = vec![(root.clone(), None)];
        let mut extra = vec![];
        let mut tick = std::time::Instant::now();
        while let Some((dir, owner)) = stack.pop() {
            if cancel.load(Ordering::Relaxed) {
                return Err("Pemindaian dibatalkan".into());
            }
            if tick.elapsed().as_millis() > 240 {
                progress(format!(
                    "{} · {} folder diperiksa",
                    root.display(),
                    self.folders
                ));
                tick = std::time::Instant::now();
            }
            self.folders += 1;
            let Ok(entries) = fs::read_dir(&dir) else {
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
                {
                    *skipped += 1;
                    continue;
                }
                if m.is_file() {
                    if let Some(id) = owner {
                        self.items[id].bytes += m.len();
                        self.items[id].count += 1
                    }
                    continue;
                }
                if !m.is_dir() {
                    continue;
                }
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    ".git" | "$recycle.bin" | "system volume information" | "windowsapps"
                ) || dir == root
                    && matches!(name.as_str(), "windows" | "recovery" | "$windows.~bt")
                {
                    continue;
                }
                if finder::excluded(&path, ignore, false)
                    || known.contains(&path.to_string_lossy().to_lowercase())
                {
                    continue;
                }
                if dev
                    && name == "cache"
                    && dir.ends_with(".next")
                    && dir
                        .parent()
                        .is_some_and(|p| p.join("package.json").is_file())
                    && plain(&path)
                {
                    extra.push(Rule {
                        app: "Next.js · Build".into(),
                        process: "node.exe".into(),
                        category: "Developer".into(),
                        root: path,
                    });
                    continue;
                }
                let id = owner.or_else(|| {
                    classify(&path, dev, ai).map(|app| {
                        let index = self.items.len();
                        self.items.push(Finding {
                            id: 0,
                            warning: String::new(),
                            app,
                            path: path.display().to_string(),
                            bytes: 0,
                            count: 0,
                        });
                        index
                    })
                });
                stack.push((path, id))
            }
        }
        self.items.retain(|i| i.bytes > 0);
        self.items.sort_by_key(|i| std::cmp::Reverse(i.bytes));
        Ok(extra)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_separates_build_cache() {
        let root = std::env::current_dir()
            .unwrap()
            .join(format!("deep-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let paths = [
            "package.json",
            "node_modules/cache/test",
            ".next/cache/test",
            "source.rs",
        ];
        for name in paths {
            let p = root.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b"abc").unwrap()
        }
        let mut d = Discovery::default();
        let result = d
            .walk(
                root.clone(),
                &["dev".into()],
                &HashSet::new(),
                &[],
                &AtomicBool::new(false),
                &|_| {},
                &mut 0,
            )
            .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].root, root.join(".next/cache"));
        assert_eq!(d.items.len(), 1);
        assert_eq!(d.items[0].bytes, 3);
        for name in paths {
            fs::remove_file(root.join(name)).unwrap()
        }
        for name in ["node_modules/cache", "node_modules", ".next/cache", ".next"] {
            fs::remove_dir(root.join(name)).unwrap()
        }
        fs::remove_dir(root).unwrap();
    }
}
pub(super) fn eligible(p: &Path) -> Option<(&'static str, &'static str)> {
    let leaf = p.file_name()?.to_str()?.to_ascii_lowercase();
    let parent = p.parent()?;
    let in_data = ["LOCALAPPDATA", "APPDATA"]
        .iter()
        .filter_map(env::var_os)
        .any(|base| p.starts_with(PathBuf::from(base)));
    match leaf.as_str() {
        "node_modules"
            if parent.join("package.json").is_file()
                && ["package-lock.json", "pnpm-lock.yaml", "yarn.lock"]
                    .iter()
                    .any(|name| parent.join(name).is_file()) =>
        {
            Some((
                "node.exe",
                "Dependensi akan diinstal ulang secara manual. Perubahan lokal bisa hilang.",
            ))
        }
        "target" if parent.join("Cargo.toml").is_file() && p.join(".rustc_info.json").is_file() => {
            Some((
                "cargo.exe",
                "Output kompilasi termasuk binary akan dihapus.",
            ))
        }
        "gpucache" | "cache_data" if in_data && p.join("index").is_file() => Some((
            "",
            "Cache grafis/web. Tutup aplikasi terkait terlebih dahulu.",
        )),
        "code cache"
            if in_data && (p.join("js/index").is_file() || p.join("wasm/index").is_file()) =>
        {
            Some((
                "",
                "Cache kode browser. Tutup aplikasi terkait terlebih dahulu.",
            ))
        }
        "cache" if in_data && p.join("Cache_Data/index").is_file() => Some((
            "",
            "Hanya isi Cache_Data. Tutup aplikasi terkait terlebih dahulu.",
        )),
        "d3dscache" if in_data => Some(("", "Cache shader akan dibangun ulang.")),
        _ => None,
    }
}
