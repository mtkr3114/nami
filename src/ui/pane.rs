use std::{
    collections::HashSet,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::fs::entry::{read_dir, FileEntry};

static PANE_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
pub enum SortKey {
    Name,
    Size,
    Date,
    Ext,
}

impl SortKey {
    pub fn next(self) -> Self {
        match self {
            SortKey::Name => SortKey::Size,
            SortKey::Size => SortKey::Date,
            SortKey::Date => SortKey::Ext,
            SortKey::Ext => SortKey::Name,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "名前",
            SortKey::Size => "サイズ",
            SortKey::Date => "日時",
            SortKey::Ext => "拡張子",
        }
    }
}

fn ext_of(name: &str) -> &str {
    name.rfind('.').map(|i| &name[i + 1..]).unwrap_or("")
}

#[derive(Debug, Clone)]
pub struct PaneState {
    pub current_dir: PathBuf,
    pub entries: Vec<FileEntry>,
    pub selected: usize,
    /// scrollable ウィジェットを一意に識別するキー
    pub scroll_key: String,
    pub sort_key: SortKey,
    pub sort_asc: bool,
    pub show_hidden: bool,
    pub history: Vec<PathBuf>,
    pub history_pos: usize,
    /// 複数選択中のインデックス集合
    pub selected_indices: HashSet<usize>,
    /// Shift 範囲選択の起点
    pub anchor: Option<usize>,
}

impl PaneState {
    pub fn new(dir: PathBuf) -> Self {
        let id = PANE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut s = Self {
            current_dir: dir.clone(),
            entries: read_dir(&dir, false),
            selected: 0,
            scroll_key: format!("pane-scroll-{}", id),
            sort_key: SortKey::Name,
            sort_asc: true,
            show_hidden: false,
            history: vec![dir],
            history_pos: 0,
            selected_indices: HashSet::new(),
            anchor: None,
        };
        s.apply_sort();
        s
    }

    pub fn apply_sort(&mut self) {
        let key = self.sort_key;
        let asc = self.sort_asc;
        self.entries.sort_by(|a, b| {
            // ディレクトリは常に先頭
            let dir_cmp = b.is_dir.cmp(&a.is_dir);
            if dir_cmp != std::cmp::Ordering::Equal {
                return dir_cmp;
            }
            let ord = match key {
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Date => a.modified.cmp(&b.modified),
                SortKey::Ext => ext_of(&a.name)
                    .to_lowercase()
                    .cmp(&ext_of(&b.name).to_lowercase())
                    .then(a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            };
            if asc { ord } else { ord.reverse() }
        });
    }

    pub fn navigate_to(&mut self, path: PathBuf) {
        // 現在位置より後ろの履歴を切り捨ててから push
        self.history.truncate(self.history_pos + 1);
        self.history.push(path.clone());
        self.history_pos = self.history.len() - 1;

        self.entries = read_dir(&path, self.show_hidden);
        self.current_dir = path;
        self.selected = 0;
        self.clear_selection();
        self.apply_sort();
    }

    pub fn go_back(&mut self) -> bool {
        if self.history_pos == 0 { return false; }
        self.history_pos -= 1;
        let path = self.history[self.history_pos].clone();
        self.entries = read_dir(&path, self.show_hidden);
        self.current_dir = path;
        self.selected = 0;
        self.clear_selection();
        self.apply_sort();
        true
    }

    pub fn go_forward(&mut self) -> bool {
        if self.history_pos + 1 >= self.history.len() { return false; }
        self.history_pos += 1;
        let path = self.history[self.history_pos].clone();
        self.entries = read_dir(&path, self.show_hidden);
        self.current_dir = path;
        self.selected = 0;
        self.clear_selection();
        self.apply_sort();
        true
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
        self.clear_selection();
    }

    pub fn move_down(&mut self) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + 1).min(self.entries.len() - 1);
        }
        self.clear_selection();
    }

    /// Space: カーソル位置をトグル選択
    pub fn toggle_selection(&mut self) {
        let i = self.selected;
        if self.selected_indices.contains(&i) {
            self.selected_indices.remove(&i);
        } else {
            self.selected_indices.insert(i);
        }
        self.anchor = Some(i);
    }

    /// Shift+↑/↓: anchor から cursor まで範囲選択
    pub fn range_select(&mut self, down: bool) {
        if down {
            if !self.entries.is_empty() {
                self.selected = (self.selected + 1).min(self.entries.len() - 1);
            }
        } else {
            self.selected = self.selected.saturating_sub(1);
        }
        let anchor = *self.anchor.get_or_insert(self.selected);
        self.selected_indices.clear();
        let (lo, hi) = if anchor <= self.selected { (anchor, self.selected) } else { (self.selected, anchor) };
        for i in lo..=hi {
            self.selected_indices.insert(i);
        }
    }

    /// Ctrl+A: 全選択
    pub fn select_all(&mut self) {
        self.selected_indices = (0..self.entries.len()).collect();
    }

    pub fn clear_selection(&mut self) {
        self.selected_indices.clear();
        self.anchor = None;
    }

    /// 操作対象パス: 複数選択があればそれ、なければカーソル位置
    pub fn effective_paths(&self) -> Vec<PathBuf> {
        if self.selected_indices.is_empty() {
            self.entries.get(self.selected).map(|e| vec![e.path.clone()]).unwrap_or_default()
        } else {
            let mut indices: Vec<usize> = self.selected_indices.iter().copied().collect();
            indices.sort_unstable();
            indices.iter().filter_map(|&i| self.entries.get(i).map(|e| e.path.clone())).collect()
        }
    }

    pub fn go_parent(&mut self) {
        if let Some(parent) = self.current_dir.parent().map(|p| p.to_path_buf()) {
            self.navigate_to(parent);
        }
    }

    /// ディレクトリなら移動、ファイルならそのパスを返す
    pub fn enter_selected(&mut self) -> Option<PathBuf> {
        let entry = self.entries.get(self.selected)?;
        if entry.is_dir {
            let path = entry.path.clone();
            self.navigate_to(path);
            None
        } else {
            Some(entry.path.clone())
        }
    }

    pub fn refresh(&mut self) {
        let sel = self.selected;
        self.entries = read_dir(&self.current_dir, self.show_hidden);
        self.apply_sort();
        self.selected = sel.min(self.entries.len().saturating_sub(1));
        self.clear_selection();
    }

    /// snap_to 用のスクロール比率 (0.0–1.0)
    pub fn scroll_ratio(&self) -> f32 {
        let total = self.entries.len();
        if total <= 1 {
            return 0.0;
        }
        self.selected as f32 / (total - 1) as f32
    }
}
