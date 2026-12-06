//! Analyse de l'occupation disque : lecture seule, aucune suppression.
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::app_core::{AppError, AppResult, JobContext};
use crate::security::{is_reparse, is_same_or_within, is_strictly_within};

const TOP_FILES: usize = 12;
const MAX_ENTRIES: usize = 80;

pub struct DirNode {
    pub name: String,
    pub size: u64,
    pub files: u64,
    pub children: Vec<DirNode>,
    pub top_files: Vec<(String, u64)>,
    pub other_files_bytes: u64,
    pub other_files_count: u64,
}

pub struct Analysis {
    pub id: String,
    pub root: PathBuf,
    pub node: DirNode,
    pub inaccessible: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub file_count: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeView {
    pub analysis_id: String,
    pub root: String,
    pub path: String,
    pub name: String,
    pub parent: Option<String>,
    pub size: u64,
    pub file_count: u64,
    pub inaccessible: u64,
    pub entries: Vec<EntryView>,
    pub other_files_bytes: u64,
    pub other_files_count: u64,
}

struct Walk<'a> {
    ctx: &'a JobContext,
    files: u64,
    bytes: u64,
    inaccessible: u64,
}

fn walk(w: &mut Walk, path: &Path, name: String) -> AppResult<DirNode> {
    w.ctx.check()?;
    let mut node = DirNode {
        name,
        size: 0,
        files: 0,
        children: Vec::new(),
        top_files: Vec::new(),
        other_files_bytes: 0,
        other_files_count: 0,
    };
    let rd = match fs::read_dir(path) {
        Ok(rd) => rd,
        Err(_) => {
            w.inaccessible += 1;
            return Ok(node);
        }
    };
    let mut files: Vec<(String, u64)> = Vec::new();
    for e in rd.flatten() {
        let Ok(m) = fs::symlink_metadata(e.path()) else {
            w.inaccessible += 1;
            continue;
        };
        if is_reparse(&m) {
            continue;
        }
        let n = e.file_name().to_string_lossy().to_string();
        if m.is_dir() {
            let child = walk(w, &e.path(), n)?;
            node.size += child.size;
            node.files += child.files;
            node.children.push(child);
        } else {
            let len = m.len();
            node.size += len;
            node.files += 1;
            w.files += 1;
            w.bytes += len;
            files.push((n, len));
        }
    }
    w.ctx
        .progress("analyze", w.files, 0, w.bytes, Some(path.display().to_string()));
    files.sort_by(|a, b| b.1.cmp(&a.1));
    for (i, f) in files.into_iter().enumerate() {
        if i < TOP_FILES {
            node.top_files.push(f);
        } else {
            node.other_files_bytes += f.1;
            node.other_files_count += 1;
        }
    }
    node.children.sort_by(|a, b| b.size.cmp(&a.size));
    Ok(node)
}

pub fn analyze(root: &Path, ctx: &JobContext) -> AppResult<Analysis> {
    let meta = fs::symlink_metadata(root).map_err(|_| AppError::NotFound(root.display().to_string()))?;
    if !meta.is_dir() || !root.is_absolute() {
        return Err(AppError::PathRejected(root.display().to_string()));
    }
    let mut w = Walk { ctx, files: 0, bytes: 0, inaccessible: 0 };
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string());
    let node = walk(&mut w, root, name)?;
    ctx.progress_now("analyze", w.files, w.files, w.bytes, None);
    Ok(Analysis {
        id: uuid::Uuid::new_v4().to_string(),
        root: root.to_path_buf(),
        node,
        inaccessible: w.inaccessible,
    })
}

impl Analysis {
    pub fn view(&self, path: Option<&Path>) -> AppResult<NodeView> {
        let target = path.unwrap_or(&self.root);
        if !is_same_or_within(target, &self.root) {
            return Err(AppError::PathRejected(target.display().to_string()));
        }
        let mut node = &self.node;
        let mut cur = self.root.clone();
        if is_strictly_within(target, &self.root) {
            let rel = target
                .strip_prefix(&self.root)
                .map(|r| r.to_path_buf())
                .unwrap_or_else(|_| {
                    // Casse différente sous Windows : on reconstruit depuis les composants.
                    let skip = self.root.components().count();
                    target.components().skip(skip).collect()
                });
            for comp in rel.components() {
                let n = comp.as_os_str().to_string_lossy();
                node = node
                    .children
                    .iter()
                    .find(|c| c.name.eq_ignore_ascii_case(&n))
                    .ok_or_else(|| AppError::NotFound(target.display().to_string()))?;
                cur.push(&node.name);
            }
        }
        let mut entries: Vec<EntryView> = node
            .children
            .iter()
            .map(|c| EntryView {
                name: c.name.clone(),
                path: cur.join(&c.name).display().to_string(),
                size: c.size,
                is_dir: true,
                file_count: c.files,
            })
            .chain(node.top_files.iter().map(|(n, s)| EntryView {
                name: n.clone(),
                path: cur.join(n).display().to_string(),
                size: *s,
                is_dir: false,
                file_count: 1,
            }))
            .collect();
        entries.sort_by(|a, b| b.size.cmp(&a.size));
        entries.truncate(MAX_ENTRIES);
        let parent = if cur == self.root {
            None
        } else {
            cur.parent().map(|p| p.display().to_string())
        };
        Ok(NodeView {
            analysis_id: self.id.clone(),
            root: self.root.display().to_string(),
            path: cur.display().to_string(),
            name: node.name.clone(),
            parent,
            size: node.size,
            file_count: node.files,
            inaccessible: self.inaccessible,
            entries,
            other_files_bytes: node.other_files_bytes,
            other_files_count: node.other_files_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_and_navigates() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("big/inner")).unwrap();
        fs::write(d.path().join("big/inner/f"), vec![0u8; 500]).unwrap();
        fs::write(d.path().join("small.txt"), vec![0u8; 5]).unwrap();
        let a = analyze(d.path(), &JobContext::detached()).unwrap();
        assert_eq!(a.node.size, 505);
        let v = a.view(None).unwrap();
        assert_eq!(v.entries[0].name, "big");
        let v2 = a.view(Some(&d.path().join("big"))).unwrap();
        assert_eq!(v2.entries[0].name, "inner");
        assert!(v2.parent.is_some());
        assert!(a.view(Some(Path::new("/elsewhere"))).is_err());
    }
}
