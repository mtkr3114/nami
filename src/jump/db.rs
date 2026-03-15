use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::config;

const APP_NAME: &str = "nami";
const JUMP_FILE: &str = "jump.json";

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
        if self.entries.len() > config::JUMP_MAX_ENTRIES {
            let now = now;
            self.entries.sort_by(|a, b| {
                b.score(now).partial_cmp(&a.score(now)).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.entries.truncate(config::JUMP_MAX_ENTRIES);
        }
    }

    /// 最近訪問したエントリを last_visit 降順で返す
    pub fn recent(&self, limit: usize) -> Vec<JumpEntry> {
        let mut entries: Vec<JumpEntry> = self.entries.iter()
            .filter(|e| e.path.exists())
            .cloned()
            .collect();
        entries.sort_by(|a, b| b.last_visit.cmp(&a.last_visit));
        entries.truncate(limit);
        entries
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

        matched.truncate(config::JUMP_QUERY_LIMIT);
        matched
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(visits: u32, last_visit: u64) -> JumpEntry {
        JumpEntry { path: PathBuf::from("/"), visits, last_visit }
    }

    #[test]
    fn score_boundary_within_hour() {
        // elapsed 0 と 3600 は両方 decay=4.0
        assert_eq!(entry(1, 0).score(0), 4.0);
        assert_eq!(entry(1, 0).score(3600), 4.0);
    }

    #[test]
    fn score_boundary_within_day() {
        // elapsed 3601 から decay=2.0
        assert_eq!(entry(1, 0).score(3601), 2.0);
        assert_eq!(entry(1, 0).score(86400), 2.0);
    }

    #[test]
    fn score_boundary_within_week() {
        assert_eq!(entry(1, 0).score(86401), 0.5);
        assert_eq!(entry(1, 0).score(604800), 0.5);
    }

    #[test]
    fn score_old() {
        assert_eq!(entry(1, 0).score(604801), 0.25);
        assert_eq!(entry(4, 0).score(604801), 1.0);
    }

    #[test]
    fn score_multiple_visits() {
        assert_eq!(entry(10, 0).score(0), 40.0);
    }

    #[test]
    fn score_saturating_sub() {
        // now < last_visit はアンダーフロー → elapsed=0 → decay=4.0
        assert_eq!(entry(1, 9999).score(0), 4.0);
    }

    #[test]
    fn record_increments_visits() {
        let mut db = JumpDb::default();
        let p = PathBuf::from("/test/record");
        db.record(&p);
        db.record(&p);
        let e = db.entries.iter().find(|e| e.path == p).unwrap();
        assert_eq!(e.visits, 2);
    }

    #[test]
    fn record_new_entry() {
        let mut db = JumpDb::default();
        let p = PathBuf::from("/test/new");
        db.record(&p);
        assert_eq!(db.entries.len(), 1);
        assert_eq!(db.entries[0].visits, 1);
    }
}
