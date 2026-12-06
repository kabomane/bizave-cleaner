//! Garde-fous sur les chemins : liens symboliques, jonctions, périmètre, dossiers protégés.
use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::platforms;

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Vrai pour un lien symbolique, une jonction Windows ou tout point d'analyse.
pub fn is_reparse(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_type().is_symlink() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        let _ = FILE_ATTRIBUTE_REPARSE_POINT;
        meta.file_type().is_symlink()
    }
}

pub fn modified_secs(meta: &Metadata) -> Option<u64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/// Forme normalisée pour comparer des chemins (insensible à la casse sous Windows).
pub fn norm(p: &Path) -> String {
    let mut s = p.to_string_lossy().replace('/', "\\");
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        s = format!(r"\\{}", rest);
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_string();
    }
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.replace('\\', "/")
    }
}

fn sep() -> char {
    if cfg!(windows) {
        '\\'
    } else {
        '/'
    }
}

/// `child` est-il strictement à l'intérieur de `root` (comparaison lexicale normalisée) ?
pub fn is_strictly_within(child: &Path, root: &Path) -> bool {
    let c = norm(child);
    let mut r = norm(root);
    if !r.ends_with(sep()) {
        r.push(sep());
    }
    c.len() > r.len() && c.starts_with(&r)
}

pub fn is_same_or_within(child: &Path, root: &Path) -> bool {
    norm(child) == norm(root) || is_strictly_within(child, root)
}

/// Le chemin est-il couvert par une exclusion utilisateur ?
pub fn is_excluded(p: &Path, exclusions: &[PathBuf]) -> bool {
    exclusions.iter().any(|e| is_same_or_within(p, e))
}

fn is_drive_root(p: &Path) -> bool {
    let s = norm(p);
    if cfg!(windows) {
        (s.len() == 2 || s.len() == 3) && s.as_bytes()[1] == b':'
    } else {
        s == "/"
    }
}

/// Un chemin protégé ne peut jamais être supprimé lui-même, ni aucun de ses ancêtres.
pub fn is_protected(p: &Path) -> bool {
    if is_drive_root(p) || p.parent().is_none() {
        return true;
    }
    platforms::protected_dirs()
        .iter()
        .any(|prot| is_same_or_within(prot, p))
}

/// Vérifie, au moment d'exécuter, que le parent réel (résolu) est toujours sous la racine réelle.
/// Protège contre le remplacement d'un dossier par une jonction entre analyse et suppression.
pub struct ContainmentChecker {
    canonical_roots: HashMap<PathBuf, Option<PathBuf>>,
    parents: HashMap<PathBuf, bool>,
}

impl ContainmentChecker {
    pub fn new() -> Self {
        Self {
            canonical_roots: HashMap::new(),
            parents: HashMap::new(),
        }
    }

    pub fn contains(&mut self, item: &Path, root: &Path) -> bool {
        if !is_strictly_within(item, root) {
            return false;
        }
        let Some(parent) = item.parent() else {
            return false;
        };
        let croot = self
            .canonical_roots
            .entry(root.to_path_buf())
            .or_insert_with(|| fs::canonicalize(root).ok())
            .clone();
        let Some(croot) = croot else {
            return false;
        };
        if let Some(ok) = self.parents.get(parent) {
            return *ok;
        }
        let ok = match fs::canonicalize(parent) {
            Ok(cp) => is_same_or_within(&cp, &croot),
            Err(_) => false,
        };
        self.parents.insert(parent.to_path_buf(), ok);
        ok
    }
}

/// Suppression récursive qui ne suit jamais les liens ni les jonctions :
/// un point d'analyse est retiré lui-même, sa cible reste intacte.
pub fn safe_remove_dir_all(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if is_reparse(&meta) {
        return remove_link(path, &meta);
    }
    if !meta.is_dir() {
        return remove_file_force(path);
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let p = entry.path();
        let m = fs::symlink_metadata(&p)?;
        if is_reparse(&m) {
            remove_link(&p, &m)?;
        } else if m.is_dir() {
            safe_remove_dir_all(&p)?;
        } else {
            remove_file_force(&p)?;
        }
    }
    fs::remove_dir(path)
}

fn remove_link(p: &Path, meta: &Metadata) -> io::Result<()> {
    if meta.is_dir() {
        fs::remove_dir(p)
    } else {
        // Sous Windows un lien de répertoire peut être vu comme fichier : on tente les deux.
        fs::remove_file(p).or_else(|_| fs::remove_dir(p))
    }
}

/// Supprime un fichier, en retirant l'attribut lecture seule si nécessaire.
pub fn remove_file_force(p: &Path) -> io::Result<()> {
    match fs::remove_file(p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let meta = fs::symlink_metadata(p)?;
            let mut perms = meta.permissions();
            if perms.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                fs::set_permissions(p, perms)?;
                fs::remove_file(p)
            } else {
                Err(e)
            }
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_is_strict_and_case_insensitive_on_windows() {
        let root = Path::new(r"C:\Users\a\AppData\Local\Temp");
        assert!(is_strictly_within(Path::new(r"C:\Users\a\AppData\Local\Temp\x.tmp"), root));
        assert!(!is_strictly_within(root, root));
        assert!(!is_strictly_within(Path::new(r"C:\Users\a\AppData\Local\Temp2\x"), root));
        if cfg!(windows) {
            assert!(is_strictly_within(Path::new(r"c:\users\A\appdata\local\temp\Y"), root));
        }
    }

    #[test]
    fn drive_root_is_protected() {
        if cfg!(windows) {
            assert!(is_protected(Path::new(r"C:\")));
            assert!(is_protected(Path::new(r"D:")));
        } else {
            assert!(is_protected(Path::new("/")));
        }
    }

    #[test]
    fn safe_remove_handles_nested_tree() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("t");
        fs::create_dir_all(target.join("a/b")).unwrap();
        fs::write(target.join("a/b/f.txt"), b"x").unwrap();
        safe_remove_dir_all(&target).unwrap();
        assert!(!target.exists());
    }
}
