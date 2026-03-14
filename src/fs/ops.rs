use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub relative: String,
}

pub fn search_files(base: &Path, query: &str, max: usize) -> Vec<SearchResult> {
    let mut results = Vec::new();
    let query_lower = query.to_lowercase();
    search_recursive(base, base, &query_lower, &mut results, max);
    results
}

fn search_recursive(base: &Path, dir: &Path, query: &str, results: &mut Vec<SearchResult>, max: usize) {
    if results.len() >= max {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if results.len() >= max {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.to_lowercase().contains(query) {
            let relative = path
                .strip_prefix(base)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            results.push(SearchResult { is_dir: path.is_dir(), name, path: path.clone(), relative });
        }
        if path.is_dir() {
            search_recursive(base, &path, query, results, max);
        }
    }
}

pub fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
    } else {
        std::fs::copy(src, dst)?;
    }
    Ok(())
}

pub fn check_conflicts(srcs: &[PathBuf], dst_dir: &Path) -> Vec<String> {
    srcs.iter()
        .filter_map(|src| {
            let name = src.file_name()?;
            if dst_dir.join(name).exists() {
                Some(name.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect()
}

pub fn execute_copy_files(srcs: &[PathBuf], dst_dir: &Path) -> Option<String> {
    let mut first_err: Option<String> = None;
    for src in srcs {
        if let Some(name) = src.file_name() {
            let dst = dst_dir.join(name);
            let result = if src.is_dir() {
                copy_recursive(src, &dst)
            } else {
                std::fs::copy(src, &dst).map(|_| ())
            };
            if let Err(e) = result {
                if first_err.is_none() {
                    first_err = Some(format!("コピーに失敗: {}", e));
                }
            }
        }
    }
    first_err
}

pub fn execute_move_files(srcs: &[PathBuf], dst_dir: &Path) -> Option<String> {
    let mut first_err: Option<String> = None;
    for src in srcs {
        if let Some(name) = src.file_name() {
            let dst = dst_dir.join(name);
            let result = if std::fs::rename(src, &dst).is_ok() {
                Ok(())
            } else if src.is_dir() {
                copy_recursive(src, &dst).and_then(|_| std::fs::remove_dir_all(src))
            } else {
                std::fs::copy(src, &dst).map(|_| ()).and_then(|_| std::fs::remove_file(src))
            };
            if let Err(e) = result {
                if first_err.is_none() {
                    first_err = Some(format!("移動に失敗: {}", e));
                }
            }
        }
    }
    first_err
}

pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size(&p);
            } else if let Ok(meta) = std::fs::metadata(&p) {
                total += meta.len();
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir() -> PathBuf {
        let base = std::env::temp_dir().join(format!("nami_test_{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        base
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn check_conflicts_none() {
        let dir = temp_dir().join("conflicts_none");
        fs::create_dir_all(&dir).unwrap();
        let srcs = vec![PathBuf::from("nonexistent_file_xyz.txt")];
        let result = check_conflicts(&srcs, &dir);
        assert!(result.is_empty());
        cleanup(&dir);
    }

    #[test]
    fn check_conflicts_found() {
        let dir = temp_dir().join("conflicts_found");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("existing.txt");
        fs::write(&file, b"data").unwrap();
        let srcs = vec![PathBuf::from("some/path/existing.txt")];
        let result = check_conflicts(&srcs, &dir);
        assert_eq!(result, vec!["existing.txt"]);
        cleanup(&dir);
    }

    #[test]
    fn copy_recursive_file() {
        let base = temp_dir().join("copy_file");
        fs::create_dir_all(&base).unwrap();
        let src = base.join("src.txt");
        let dst = base.join("dst.txt");
        fs::write(&src, b"hello").unwrap();
        copy_recursive(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"hello");
        cleanup(&base);
    }

    #[test]
    fn copy_recursive_dir() {
        let base = temp_dir().join("copy_dir");
        fs::create_dir_all(&base).unwrap();
        let src = base.join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("a.txt"), b"aaa").unwrap();
        fs::write(src.join("sub").join("b.txt"), b"bbb").unwrap();
        let dst = base.join("dst");
        copy_recursive(&src, &dst).unwrap();
        assert_eq!(fs::read(dst.join("a.txt")).unwrap(), b"aaa");
        assert_eq!(fs::read(dst.join("sub").join("b.txt")).unwrap(), b"bbb");
        cleanup(&base);
    }

    #[test]
    fn dir_size_empty() {
        let dir = temp_dir().join("dir_size_empty");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(dir_size(&dir), 0);
        cleanup(&dir);
    }

    #[test]
    fn dir_size_with_files() {
        let dir = temp_dir().join("dir_size_files");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.txt"), b"hello").unwrap(); // 5 bytes
        fs::write(dir.join("b.txt"), b"world!").unwrap(); // 6 bytes
        assert_eq!(dir_size(&dir), 11);
        cleanup(&dir);
    }

    #[test]
    fn search_files_finds_match() {
        let dir = temp_dir().join("search_match");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("foo_bar.txt"), b"").unwrap();
        fs::write(dir.join("other.txt"), b"").unwrap();
        let results = search_files(&dir, "foo", 10);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "foo_bar.txt");
        cleanup(&dir);
    }

    #[test]
    fn search_files_case_insensitive() {
        let dir = temp_dir().join("search_case");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("FooFile.txt"), b"").unwrap();
        let results = search_files(&dir, "foo", 10);
        assert_eq!(results.len(), 1);
        cleanup(&dir);
    }

    #[test]
    fn search_files_respects_max() {
        let dir = temp_dir().join("search_max");
        fs::create_dir_all(&dir).unwrap();
        for i in 0..5 {
            fs::write(dir.join(format!("file_{}.txt", i)), b"").unwrap();
        }
        let results = search_files(&dir, "file", 3);
        assert_eq!(results.len(), 3);
        cleanup(&dir);
    }
}
