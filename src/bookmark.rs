use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const APP_NAME: &str = "nami";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BookmarkDb {
    pub entries: Vec<PathBuf>,
}

impl BookmarkDb {
    pub fn load() -> Self {
        let path = data_path();
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = data_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string(self) {
            let _ = std::fs::write(path, s);
        }
    }

    /// 現在ディレクトリをトグル（追加 or 削除）
    pub fn toggle(&mut self, path: &PathBuf) {
        if let Some(pos) = self.entries.iter().position(|p| p == path) {
            self.entries.remove(pos);
        } else {
            self.entries.push(path.clone());
        }
    }

    pub fn contains(&self, path: &PathBuf) -> bool {
        self.entries.contains(path)
    }
}

fn data_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_NAME)
        .join("bookmarks.json")
}
