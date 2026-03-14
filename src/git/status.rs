use std::{collections::HashMap, path::Path};

use git2::{Repository, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFileStatus {
    Modified,  // M
    Added,     // A
    Deleted,   // D
    Untracked, // ?
    Renamed,   // R
    Conflict,  // !
}

impl GitFileStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Modified => "M",
            Self::Added => "A",
            Self::Deleted => "D",
            Self::Untracked => "?",
            Self::Renamed => "R",
            Self::Conflict => "!",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GitInfo {
    /// ファイル名 → ステータスのマップ（相対パス）
    pub file_statuses: HashMap<String, GitFileStatus>,
    pub branch: String,
}

pub fn get_git_info(dir: &Path) -> Option<GitInfo> {
    let repo = Repository::discover(dir).ok()?;
    let branch = current_branch(&repo);

    let statuses = repo.statuses(None).ok()?;
    let mut file_statuses = HashMap::new();

    for entry in statuses.iter() {
        let path = entry.path()?.to_string();
        let status = entry.status();
        let git_status = classify(status)?;
        file_statuses.insert(path, git_status);
    }

    Some(GitInfo { file_statuses, branch })
}

fn current_branch(repo: &Repository) -> String {
    repo.head()
        .ok()
        .and_then(|h| h.shorthand().map(|s| s.to_string()))
        .unwrap_or_else(|| "HEAD".to_string())
}

fn classify(status: Status) -> Option<GitFileStatus> {
    if status.is_conflicted() {
        Some(GitFileStatus::Conflict)
    } else if status.is_wt_new() || status.is_index_new() {
        Some(GitFileStatus::Added)
    } else if status.is_wt_deleted() || status.is_index_deleted() {
        Some(GitFileStatus::Deleted)
    } else if status.is_wt_renamed() || status.is_index_renamed() {
        Some(GitFileStatus::Renamed)
    } else if status.is_wt_modified() || status.is_index_modified() {
        Some(GitFileStatus::Modified)
    } else if status.is_ignored() {
        None
    } else {
        Some(GitFileStatus::Untracked)
    }
}
