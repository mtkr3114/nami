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
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified = meta.as_ref().and_then(|m| m.modified().ok());
                Some(FileEntry { name, path, is_dir, size, modified })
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
