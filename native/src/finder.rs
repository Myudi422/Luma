//! Local file tools. Results contain only files inspected during this scan.
use super::*;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hasher},
    io::Read,
    time::Instant,
};

#[derive(Default)]
pub struct Results {
    pub rows: Vec<Hit>,
    pub skipped: usize,
}
pub struct Hit {
    pub path: PathBuf,
    pub label: String,
    pub bytes: u64,
    pub age: u64,
    pub ratio: f32,
    pub locked: bool,
    files: Vec<Candidate>,
    keep: Option<PathBuf>,
}

fn key(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}
pub fn excluded(path: &Path, list: &[PathBuf], overlap: bool) -> bool {
    if list.is_empty() {
        return false;
    }
    let p = key(path);
    list.iter()
        .any(|x| p.starts_with(key(x)) || (overlap && key(x).starts_with(&p)))
}
pub fn local(raw: &str) -> Result<PathBuf, String> {
    let raw = raw.trim().trim_matches('"').trim();
    let p = PathBuf::from(raw);
    if !p.is_absolute() || raw.starts_with(['\\', '/']) || !plain(&p) || !p.is_dir() {
        return Err("Pilih folder lokal yang valid.".into());
    }
    let canonical = fs::canonicalize(&p).map_err(|e| e.to_string())?;
    let path = canonical
        .to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .ok_or("Pilih folder lokal yang valid.")?;
    Ok(PathBuf::from(path))
}
fn kind(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "svg" | "bmp" => "Gambar",
        "mp4" | "mov" | "webm" | "avi" | "mkv" => "Video",
        "wav" | "mp3" | "flac" | "m4a" | "aac" => "Audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "iso" => "Arsip",
        "pdf" | "doc" | "docx" | "txt" | "md" | "pptx" | "xlsx" | "csv" => "Dokumen",
        "exe" | "msi" | "dll" | "msix" => "Aplikasi",
        _ => "Lainnya",
    }
}
fn project(p: &Path) -> Option<&'static str> {
    let base = p.parent()?;
    match p.file_name()?.to_str()? {
        "node_modules" if base.join("package.json").is_file() => Some("Node.js"),
        "target" if base.join("Cargo.toml").is_file() && p.join(".rustc_info.json").is_file() => {
            Some("Cargo")
        }
        ".venv" if p.join("pyvenv.cfg").is_file() => Some("Python"),
        ".next" if base.join("package.json").is_file() => Some("Next.js"),
        "build"
            if base.join("build.gradle").is_file() || base.join("build.gradle.kts").is_file() =>
        {
            Some("Gradle")
        }
        _ => None,
    }
}
fn checked(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Pemindaian dibatalkan".into())
    } else {
        Ok(())
    }
}
fn read_locked(path: &Path) -> Option<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()
}
fn hash(path: &Path, cancel: &AtomicBool) -> Option<u64> {
    let mut f = read_locked(path)?;
    let mut h = DefaultHasher::new();
    let mut buf = [0; 65536];
    loop {
        checked(cancel).ok()?;
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            return Some(h.finish());
        }
        h.write(&buf[..n]);
    }
}
fn identical(a: &mut File, b: &mut File, mut size: u64, cancel: &AtomicBool) -> bool {
    if [a.metadata(), b.metadata()]
        .iter()
        .any(|m| m.as_ref().map(|m| m.len()).ok() != Some(size))
    {
        return false;
    }
    let mut x = [0; 65536];
    let mut y = [0; 65536];
    while size > 0 {
        let n = size.min(65536) as usize;
        if cancel.load(Ordering::Relaxed)
            || a.read_exact(&mut x[..n]).is_err()
            || b.read_exact(&mut y[..n]).is_err()
            || x[..n] != y[..n]
        {
            return false;
        }
        size -= n as u64;
    }
    true
}
pub fn scan(
    folder: &str,
    mode: usize,
    ignore: &[PathBuf],
    cancel: &AtomicBool,
    progress: &dyn Fn(String),
) -> Result<Results, String> {
    let root = local(folder)?;
    let mut blocked = ignore.to_vec();
    blocked.extend(
        [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
            "LOCALAPPDATA",
            "APPDATA",
        ]
        .iter()
        .filter_map(env::var_os)
        .map(PathBuf::from),
    );
    if excluded(&root, &blocked, false) {
        return Err("Lokasi dilindungi".into());
    }
    let mut out = Results::default();
    let mut stack = vec![root];
    let mut totals = HashMap::<&str, u64>::new();
    let mut sizes = HashMap::<u64, Vec<PathBuf>>::new();
    let mut tick = Instant::now();
    while let Some(dir) = stack.pop() {
        checked(cancel)?;
        if excluded(&dir, &blocked, false) || !plain(&dir) {
            out.skipped += 1;
            continue;
        }
        if tick.elapsed().as_millis() > 200 {
            progress(dir.display().to_string());
            tick = Instant::now()
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            out.skipped += 1;
            continue;
        };
        for entry in entries {
            checked(cancel)?;
            let Ok(e) = entry else {
                out.skipped += 1;
                continue;
            };
            let p = e.path();
            let Ok(m) = e.metadata() else {
                out.skipped += 1;
                continue;
            };
            if m.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_SYSTEM
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
                != 0
                || excluded(&p, ignore, false)
            {
                out.skipped += 1;
                continue;
            }
            let age = m
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map_or(0, |t| t.as_secs() / 86400);
            let (label, files) = if m.is_dir() {
                if matches!(
                    e.file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .as_str(),
                    ".git"
                        | "windows"
                        | "program files"
                        | "program files (x86)"
                        | "programdata"
                        | "appdata"
                        | "$recycle.bin"
                        | "system volume information"
                        | "windowsapps"
                ) {
                    continue;
                }
                if mode != 2 {
                    stack.push(p);
                    continue;
                }
                let Some(name) = project(&p) else {
                    stack.push(p);
                    continue;
                };
                if excluded(&p, &blocked, true) || !crate::remove::is_safe_delete_path(&p) {
                    continue;
                }
                (name, collect(&p, cancel, &mut out.skipped)?)
            } else if m.is_file() {
                match mode {
                    0 => {
                        *totals.entry(kind(&p)).or_default() += m.len();
                        continue;
                    }
                    1 if m.len() >= 10 * 1048576 => {
                        let Some((_, stamp)) = inspect(&p, false) else {
                            out.skipped += 1;
                            continue;
                        };
                        (
                            kind(&p),
                            vec![Candidate {
                                path: p.clone(),
                                stamp,
                            }],
                        )
                    }
                    3 if m.len() > 0 => {
                        sizes.entry(m.len()).or_default().push(p);
                        continue;
                    }
                    _ => continue,
                }
            } else {
                continue;
            };
            if !files.is_empty() {
                out.rows.push(Hit {
                    bytes: files.iter().map(|c| c.stamp.size).sum(),
                    age,
                    path: p,
                    label: label.into(),
                    files,
                    locked: false,
                    ratio: 0.,
                    keep: None,
                })
            }
        }
    }
    let total = totals.values().sum::<u64>().max(1);
    for (label, bytes) in totals {
        out.rows.push(Hit {
            path: PathBuf::new(),
            label: label.into(),
            bytes,
            ratio: bytes as f32 / total as f32,
            locked: true,
            age: 0,
            files: vec![],
            keep: None,
        })
    }
    out.rows.sort_by_key(|r| std::cmp::Reverse(r.bytes));
    let mut group = 0;
    let mut buckets: Vec<_> = sizes.into_iter().filter(|(_, v)| v.len() > 1).collect();
    buckets.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    for (bytes, mut paths) in buckets {
        paths.sort();
        let mut hashes = HashMap::<u64, Vec<PathBuf>>::new();
        for p in paths {
            checked(cancel)?;
            if tick.elapsed().as_millis() > 200 {
                progress(p.display().to_string());
                tick = Instant::now()
            }
            if let Some(h) = hash(&p, cancel) {
                hashes.entry(h).or_default().push(p)
            } else {
                out.skipped += 1
            }
        }
        for paths in hashes.values().filter(|v| v.len() > 1) {
            let keep = &paths[0];
            let mut first = true;
            for p in &paths[1..] {
                checked(cancel)?;
                let (Some(mut a), Some(mut b), Some((_, stamp))) =
                    (read_locked(keep), read_locked(p), inspect(p, false))
                else {
                    out.skipped += 1;
                    continue;
                };
                if !identical(&mut a, &mut b, bytes, cancel) {
                    continue;
                }
                if first {
                    group += 1;
                    first = false;
                    out.rows.push(Hit {
                        path: keep.clone(),
                        label: format!("#{group} · Simpan"),
                        bytes,
                        age: 0,
                        ratio: 0.,
                        locked: true,
                        files: vec![],
                        keep: None,
                    })
                }
                out.rows.push(Hit {
                    path: p.clone(),
                    label: format!("#{group} · Salinan"),
                    bytes,
                    age: 0,
                    ratio: 0.,
                    locked: false,
                    files: vec![Candidate {
                        path: p.clone(),
                        stamp,
                    }],
                    keep: Some(keep.clone()),
                })
            }
        }
    }
    checked(cancel)?;
    Ok(out)
}
pub fn clean(hits: Vec<Hit>) -> Outcome {
    let mut result = Outcome::default();
    for hit in hits {
        if hit.locked {
            continue;
        }
        let folder = hit.keep.is_none() && hit.files.first().is_some_and(|c| c.path.is_relative());
        if folder && project(&hit.path) != Some(hit.label.as_str()) {
            result.skipped += hit.files.len();
            continue;
        }
        for c in hit.files {
            let ok = if let Some(keep) = &hit.keep {
                // Hold both handles through comparison and disposition to prevent a swap.
                match (
                    read_locked(keep),
                    inspect_access(&c.path, true, FILE_READ_DATA),
                ) {
                    (Some(mut a), Some((mut b, stamp))) if stamp == c.stamp => {
                        identical(&mut a, &mut b, stamp.size, &AtomicBool::new(false))
                            && dispose(&b)
                    }
                    _ => false,
                }
            } else if folder {
                erase(&c, &hit.path)
            } else {
                hit.path.parent().is_some_and(|base| erase(&c, base))
            };
            if ok {
                result.deleted += 1;
                result.bytes += c.stamp.size
            } else {
                result.skipped += 1
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_tools_preserve_originals_and_exclusions() {
        let root = std::env::current_dir()
            .unwrap()
            .join(format!("finder-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let folder = root.to_str().unwrap();
        let run = |mode, ignore: &[PathBuf]| {
            scan(folder, mode, ignore, &AtomicBool::new(false), &|_| {})
                .unwrap()
                .rows
        };
        let a = root.join("a.txt");
        let b = root.join("b.txt");
        let c = root.join("c.txt");
        fs::write(&a, b"one").unwrap();
        fs::write(&b, b"one").unwrap();
        fs::write(&c, b"two").unwrap();
        let hits = run(3, &[]);
        assert_eq!(hits.len(), 2);
        assert!(hits[0].locked);
        fs::write(&a, b"two").unwrap();
        assert_eq!(clean(hits).deleted, 0);
        assert!(b.exists());
        assert_eq!(clean(run(3, &[])).deleted, 1);
        assert!(a.exists() && !c.exists());
        let modules = root.join("node_modules");
        fs::create_dir(&modules).unwrap();
        let data = modules.join("build.js");
        fs::write(&data, b"module").unwrap();
        assert!(run(2, &[]).is_empty());
        fs::write(root.join("package.json"), b"{}").unwrap();
        let ignore = [modules.clone()];
        assert!(run(2, &ignore).is_empty());
        assert_eq!(run(0, &ignore).iter().map(|h| h.bytes).sum::<u64>(), 8);
        let project = run(2, &[]);
        fs::write(&data, b"new local changes").unwrap();
        assert_eq!(clean(project).deleted, 0);
        let big = root.join("movie.mp4");
        File::create(&big).unwrap().set_len(12 << 20).unwrap();
        let large = run(1, &[]);
        assert_eq!(large.len(), 1);
        assert_eq!(large[0].label, "Video");
        assert_eq!(clean(large).bytes, 12 << 20);
        assert!(scan(folder, 0, &[], &AtomicBool::new(true), &|_| {}).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
