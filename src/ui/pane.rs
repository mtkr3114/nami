use std::{
    collections::HashSet,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::fs::entry::{read_dir, FileEntry};

// ── TabPane: 各ペインのタブ管理 ────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct TabPane {
    pub tabs: Vec<PaneState>,
    pub active_tab: usize,
}

impl TabPane {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            tabs: vec![PaneState::new(dir)],
            active_tab: 0,
        }
    }

    pub fn active(&self) -> &PaneState {
        &self.tabs[self.active_tab]
    }

    pub fn active_mut(&mut self) -> &mut PaneState {
        &mut self.tabs[self.active_tab]
    }

    pub fn new_tab(&mut self, dir: PathBuf) {
        self.tabs.push(PaneState::new(dir));
        self.active_tab = self.tabs.len() - 1;
    }

    pub fn close_tab(&mut self) {
        if self.tabs.len() <= 1 { return; }
        self.tabs.remove(self.active_tab);
        self.active_tab = self.active_tab.min(self.tabs.len() - 1);
    }

    pub fn switch_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.active_tab = idx;
        }
    }

    pub fn next_tab(&mut self) {
        self.active_tab = (self.active_tab + 1) % self.tabs.len();
    }

    pub fn prev_tab(&mut self) {
        self.active_tab = if self.active_tab == 0 {
            self.tabs.len() - 1
        } else {
            self.active_tab - 1
        };
    }
}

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


    /// 選択エントリのパスと種別を返す（エントリは変更しない）
    pub fn selected_entry_path(&self) -> Option<(PathBuf, bool)> {
        self.entries.get(self.selected).map(|e| (e.path.clone(), e.is_dir))
    }

    // ── 非同期ロード用メソッド ───────────────────────────────────────────

    /// 履歴・current_dir・selected だけ更新し entries は空にする（非同期ロード前に呼ぶ）
    pub fn begin_navigate(&mut self, path: PathBuf) {
        self.history.truncate(self.history_pos + 1);
        self.history.push(path.clone());
        self.history_pos = self.history.len() - 1;
        self.current_dir = path;
        self.selected = 0;
        self.clear_selection();
        self.entries.clear();
    }

    /// 戻るナビゲーション（entries は空にする）
    pub fn begin_go_back(&mut self) -> bool {
        if self.history_pos == 0 { return false; }
        self.history_pos -= 1;
        self.current_dir = self.history[self.history_pos].clone();
        self.selected = 0;
        self.clear_selection();
        self.entries.clear();
        true
    }

    /// 進むナビゲーション（entries は空にする）
    pub fn begin_go_forward(&mut self) -> bool {
        if self.history_pos + 1 >= self.history.len() { return false; }
        self.history_pos += 1;
        self.current_dir = self.history[self.history_pos].clone();
        self.selected = 0;
        self.clear_selection();
        self.entries.clear();
        true
    }

    /// 非同期でロードしたエントリを適用してソートする
    pub fn set_entries(&mut self, entries: Vec<FileEntry>) {
        self.entries = entries;
        self.selected = self.selected.min(self.entries.len().saturating_sub(1));
        self.apply_sort();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::entry::FileEntry;

    fn make_entry(name: &str, is_dir: bool) -> FileEntry {
        FileEntry {
            name: name.to_string(),
            path: PathBuf::from(format!("/fake/{}", name)),
            is_dir,
            size: 0,
            modified: None,
        }
    }

    fn pane_with_entries(entries: Vec<FileEntry>) -> PaneState {
        let mut p = PaneState {
            current_dir: PathBuf::from("/fake"),
            entries,
            selected: 0,
            scroll_key: "test".to_string(),
            sort_key: SortKey::Name,
            sort_asc: true,
            show_hidden: false,
            history: vec![PathBuf::from("/fake")],
            history_pos: 0,
            selected_indices: HashSet::new(),
            anchor: None,
        };
        p.apply_sort();
        p
    }

    #[test]
    fn sort_key_next_cycles() {
        assert_eq!(SortKey::Name.next(), SortKey::Size);
        assert_eq!(SortKey::Size.next(), SortKey::Date);
        assert_eq!(SortKey::Date.next(), SortKey::Ext);
        assert_eq!(SortKey::Ext.next(), SortKey::Name);
    }

    #[test]
    fn scroll_ratio_empty() {
        let p = pane_with_entries(vec![]);
        assert_eq!(p.scroll_ratio(), 0.0);
    }

    #[test]
    fn scroll_ratio_single() {
        let p = pane_with_entries(vec![make_entry("a.txt", false)]);
        assert_eq!(p.scroll_ratio(), 0.0);
    }

    #[test]
    fn scroll_ratio_middle() {
        let mut p = pane_with_entries(vec![
            make_entry("a.txt", false),
            make_entry("b.txt", false),
            make_entry("c.txt", false),
        ]);
        p.selected = 1;
        assert!((p.scroll_ratio() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn range_select_down() {
        let mut p = pane_with_entries(vec![
            make_entry("a.txt", false),
            make_entry("b.txt", false),
            make_entry("c.txt", false),
        ]);
        p.anchor = Some(0);
        p.range_select(true);
        assert!(p.selected_indices.contains(&0));
        assert!(p.selected_indices.contains(&1));
        assert_eq!(p.selected, 1);
    }

    #[test]
    fn range_select_up() {
        let mut p = pane_with_entries(vec![
            make_entry("a.txt", false),
            make_entry("b.txt", false),
            make_entry("c.txt", false),
        ]);
        p.selected = 2;
        p.anchor = Some(2);
        p.range_select(false);
        assert!(p.selected_indices.contains(&1));
        assert!(p.selected_indices.contains(&2));
        assert_eq!(p.selected, 1);
    }

    #[test]
    fn effective_paths_cursor_only() {
        let entries = vec![make_entry("a.txt", false), make_entry("b.txt", false)];
        let p = pane_with_entries(entries);
        let paths = p.effective_paths();
        assert_eq!(paths.len(), 1);
        assert!(paths[0].to_string_lossy().contains("a.txt"));
    }

    #[test]
    fn effective_paths_multi_selected() {
        let entries = vec![
            make_entry("a.txt", false),
            make_entry("b.txt", false),
            make_entry("c.txt", false),
        ];
        let mut p = pane_with_entries(entries);
        p.selected_indices.insert(0);
        p.selected_indices.insert(2);
        let paths = p.effective_paths();
        assert_eq!(paths.len(), 2);
    }

    #[test]
    fn begin_navigate_clears_entries() {
        let entries = vec![make_entry("a.txt", false)];
        let mut p = pane_with_entries(entries);
        p.begin_navigate(PathBuf::from("/other"));
        assert!(p.entries.is_empty());
        assert_eq!(p.current_dir, PathBuf::from("/other"));
    }

    #[test]
    fn dirs_sorted_before_files() {
        let entries = vec![
            make_entry("z_file.txt", false),
            make_entry("a_dir", true),
        ];
        let p = pane_with_entries(entries);
        assert!(p.entries[0].is_dir);
    }
}
