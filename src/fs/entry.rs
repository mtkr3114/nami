use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub symlink_target: Option<PathBuf>,
}

pub fn read_dir(path: &Path, show_hidden: bool) -> Vec<FileEntry> {
    let mut entries = match std::fs::read_dir(path) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let meta = e.metadata().ok();
                if !show_hidden && is_hidden(&name, meta.as_ref()) {
                    return None;
                }
                let path = e.path();
                let sym_meta = e.metadata().ok(); // follows symlinks
                let raw_meta = path.symlink_metadata().ok(); // does not follow
                let is_symlink = raw_meta.as_ref().map(|m| m.file_type().is_symlink()).unwrap_or(false);
                let symlink_target = if is_symlink { std::fs::read_link(&path).ok() } else { None };
                let is_dir = sym_meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let size = sym_meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified = sym_meta.as_ref().and_then(|m| m.modified().ok());
                Some(FileEntry { name, path, is_dir, size, modified, symlink_target })
            })
            .collect::<Vec<_>>(),
        Err(_) => vec![],
    };

    // ディレクトリを先頭に、それぞれ名前順
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    entries
}

fn is_hidden(name: &str, meta: Option<&std::fs::Metadata>) -> bool {
    // ドット始まりは隠しファイル扱い
    if name.starts_with('.') {
        return true;
    }
    // Windows FILE_ATTRIBUTE_HIDDEN (0x02) チェック
    #[cfg(target_os = "windows")]
    if let Some(m) = meta {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x02 != 0 {
            return true;
        }
    }
    false
}
