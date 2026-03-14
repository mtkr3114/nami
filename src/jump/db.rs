use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

const APP_NAME: &str = "shizen";
const JUMP_FILE: &str = "jump.json";
const MAX_ENTRIES: usize = 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JumpEntry {
    pub path: PathBuf,
    pub visits: u32,
    pub last_visit: u64, // UNIX timestamp (秒)
}

impl JumpEntry {
    /// UIで表示するスコア（現在時刻を使う）
    pub fn score_display(&self) -> f64 {
        self.score(now_secs())
    }

    /// frecencyスコア: 訪問回数に時間減衰を掛けたもの
    /// zoxide と同じ考え方: 最近 = 高スコア、過去 = 低スコア
    pub fn score(&self, now: u64) -> f64 {
        let elapsed = now.saturating_sub(self.last_visit);
        let decay = match elapsed {
            0..=3600 => 4.0,         // 1時間以内
            3601..=86400 => 2.0,     // 1日以内
            86401..=604800 => 0.5,   // 1週間以内
            _ => 0.25,               // それ以降
        };
        self.visits as f64 * decay
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct JumpDb {
    entries: Vec<JumpEntry>,
}

impl JumpDb {
    fn db_path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|d| d.join(APP_NAME).join(JUMP_FILE))
    }

    pub fn load() -> Self {
        let path = match Self::db_path() {
            Some(p) => p,
            None => return Self::default(),
        };
        let data = match std::fs::read_to_string(path) {
            Ok(d) => d,
            Err(_) => return Self::default(),
        };
        serde_json::from_str(&data).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::db_path() else { return };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    /// ディレクトリ訪問を記録
    pub fn record(&mut self, path: &PathBuf) {
        let now = now_secs();

        if let Some(entry) = self.entries.iter_mut().find(|e| &e.path == path) {
            entry.visits += 1;
            entry.last_visit = now;
        } else {
            self.entries.push(JumpEntry {
                path: path.clone(),
                visits: 1,
                last_visit: now,
            });
        }

        // 上限を超えたら低スコアのエントリを削除
        if self.entries.len() > MAX_ENTRIES {
            let now = now;
            self.entries.sort_by(|a, b| {
                b.score(now).partial_cmp(&a.score(now)).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.entries.truncate(MAX_ENTRIES);
        }
    }

    /// クエリに部分一致するエントリをスコア降順で返す
    pub fn query(&self, query: &str) -> Vec<&JumpEntry> {
        let now = now_secs();
        let q = query.to_lowercase();

        let mut matched: Vec<&JumpEntry> = self
            .entries
            .iter()
            .filter(|e| {
                e.path.exists()
                    && e.path
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(q.as_str())
            })
            .collect();

        matched.sort_by(|a, b| {
            b.score(now).partial_cmp(&a.score(now)).unwrap_or(std::cmp::Ordering::Equal)
        });

        matched.truncate(10);
        matched
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
