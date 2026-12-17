use serde::Serialize;
use std::{
    os::windows::fs::MetadataExt,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use windows_sys::Win32::Storage::FileSystem::*;

#[derive(Serialize, Clone, Default)]
pub struct Node {
    pub id: usize,
    pub name: String,
    pub bytes: u64,
    pub files: u64,
    pub direct: u64,
    #[serde(skip)]
    pub children: Vec<usize>,
}
pub fn walk(
    tree: &mut Vec<Node>,
    root: PathBuf,
    cancel: &AtomicBool,
    progress: impl Fn(usize),
) -> Result<usize, String> {
    let mut skipped = 0;
    let mut stack = vec![(0, root)];
    let mut last = std::time::Instant::now();
    while let Some((parent, dir)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Analisis dibatalkan".into());
        }
        if last.elapsed().as_millis() > 250 {
            progress(tree.len());
            last = std::time::Instant::now()
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            skipped += 1;
            continue;
        };
        for item in entries {
            if cancel.load(Ordering::Relaxed) {
                return Err("Analisis dibatalkan".into());
            }
            let Ok(item) = item else {
                skipped += 1;
                continue;
            };
            let Ok(m) = item.metadata() else {
                skipped += 1;
                continue;
            };
            if m.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN)
                != 0
            {
                skipped += 1;
                continue;
            }
            if m.is_dir() {
                let id = tree.len();
                tree.push(Node {
                    id,
                    name: item.file_name().to_string_lossy().into_owned(),
                    ..Default::default()
                });
                tree[parent].children.push(id);
                stack.push((id, item.path()));
            } else if m.is_file() {
                tree[parent].files += 1;
                tree[parent].bytes += m.len();
                tree[parent].direct += m.len()
            }
        }
    }
    for i in (0..tree.len()).rev() {
        let (bytes, files) = tree[i]
            .children
            .iter()
            .fold((0, 0), |(b, f), &j| (b + tree[j].bytes, f + tree[j].files));
        tree[i].bytes += bytes;
        tree[i].files += files;
    }
    Ok(skipped)
}
pub fn measure(p: PathBuf) -> u64 {
    let mut t = vec![Node::default()];
    let _ = walk(&mut t, p, &AtomicBool::new(false), |_| {});
    t[0].bytes
}
