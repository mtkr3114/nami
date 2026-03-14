use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use iced::{
    event,
    keyboard::{key::Named, Event as KeyEvent, Key, Modifiers},
    widget::{column, pane_grid, row, scrollable, text, text_input},
    Element, Event, Subscription, Task,
};

use arboard;
use crate::fs::{entry::read_dir, ops, ops::SearchResult, watch_sub};
use crate::git::status::{get_git_info, GitInfo};
use crate::jump::db::{JumpDb, JumpEntry};
use crate::message::Message;
use crate::session::store::{self as session, Session};
use crate::ui::{dialog, drive_menu, file_list, filter_bar, help, jump_bar, pane::PaneState, path_input, search_bar, sidebar, status_bar};

fn event_listener(
    ev: Event,
    _status: event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match ev {
        Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, .. }) => {
            Some(Message::RawKeyPress(key, modifiers))
        }
        Event::Window(iced::window::Event::Resized(size)) => {
            Some(Message::WindowResized(size.width, size.height))
        }
        _ => None,
    }
}

const DOUBLE_CLICK_MS: u64 = 400;

#[derive(Debug, Clone)]
pub enum ClipboardOp {
    Copy(Vec<PathBuf>),
    Cut(Vec<PathBuf>),
}

#[derive(Debug, Clone)]
pub enum CopyMoveMode {
    Copy,
    Move,
    PasteCopy,
    PasteCut,
}

#[derive(Debug, Clone)]
pub enum DialogState {
    Rename { original: PathBuf, value: String },
    Delete { targets: Vec<PathBuf> },
    NewFolder { value: String },
    NewFile { value: String },
    OverwriteConfirm {
        srcs: Vec<PathBuf>,
        dst_dir: PathBuf,
        conflict_names: Vec<String>,
        mode: CopyMoveMode,
    },
    Properties {
        name: String,
        path: PathBuf,
        is_dir: bool,
        size: u64,
        modified: Option<SystemTime>,
    },
}

pub struct App {
    pub panes: pane_grid::State<PaneState>,
    pub active_pane: pane_grid::Pane,
    last_click: Option<(pane_grid::Pane, usize, Instant)>,
    pub jump_open: bool,
    pub jump_query: String,
    pub jump_results: Vec<JumpEntry>,
    pub jump_selected: usize,
    pub jump_db: JumpDb,
    pub drive_open: bool,
    pub available_drives: Vec<PathBuf>,
    pub path_input_open: bool,
    pub path_input_value: String,
    pub git_info: Option<GitInfo>,
    pub other_git_info: Option<GitInfo>,
    pub dialog: Option<DialogState>,
    pub filter_open: bool,
    pub filter_value: String,
    pub help_open: bool,
    pub search_open: bool,
    pub search_query: String,
    pub search_results: Vec<SearchResult>,
    pub search_selected: usize,
    pub clipboard: Option<ClipboardOp>,
    pub window_size: (f32, f32),
    pub last_error: Option<String>,
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\"));
        let saved = session::load();
        let (left_dir, right_dir, win_w, win_h) = saved
            .map(|s| (s.left_dir, s.right_dir, s.window_width, s.window_height))
            .unwrap_or_else(|| (home.clone(), home, 1280.0, 800.0));

        let (mut panes, left_pane) = pane_grid::State::new(PaneState::new(left_dir));
        let _right = panes
            .split(pane_grid::Axis::Vertical, left_pane, PaneState::new(right_dir))
            .map(|(p, _)| p);

        let jump_db = JumpDb::load();
        let available_drives = drive_menu::list_drives();

        let app = Self {
            panes,
            active_pane: left_pane,
            last_click: None,
            jump_open: false,
            jump_query: String::new(),
            jump_results: vec![],
            jump_selected: 0,
            jump_db,
            drive_open: false,
            available_drives,
            path_input_open: false,
            path_input_value: String::new(),
            git_info: None,
            other_git_info: None,
            dialog: None,
            filter_open: false,
            filter_value: String::new(),
            help_open: false,
            search_open: false,
            search_query: String::new(),
            search_results: vec![],
            search_selected: 0,
            clipboard: None,
            window_size: (win_w, win_h),
            last_error: None,
        };
        let init_task = app.load_git_task();
        (app, init_task)
    }

    /// 起動時のウィンドウサイズをセッションから取得（main.rs で使用）
    pub fn initial_window_size() -> iced::Size {
        session::load()
            .map(|s| iced::Size { width: s.window_width, height: s.window_height })
            .unwrap_or(iced::Size { width: 1280.0, height: 800.0 })
    }

    /// 非同期で両ペインの git 情報を取得する Task を返す（Pf2）
    fn load_git_task(&self) -> Task<Message> {
        let active = self.active_pane;
        let active_dir = self.panes.get(active).map(|s| s.current_dir.clone());
        let other_dir = self.panes.iter()
            .find(|(p, _)| **p != active)
            .map(|(_, s)| s.current_dir.clone());

        Task::perform(
            async move {
                let g1 = if let Some(d) = active_dir {
                    tokio::task::spawn_blocking(move || get_git_info(&d)).await.ok().flatten()
                } else {
                    None
                };
                let g2 = if let Some(d) = other_dir {
                    tokio::task::spawn_blocking(move || get_git_info(&d)).await.ok().flatten()
                } else {
                    None
                };
                (g1, g2)
            },
            |pair| Message::GitLoaded(pair.0, pair.1),
        )
    }

    /// 指定ペインのディレクトリを非同期で読み込む Task を返す（Pf1）
    fn load_dir_task(&self, pane: pane_grid::Pane) -> Task<Message> {
        if let Some(state) = self.panes.get(pane) {
            let path = state.current_dir.clone();
            let path_msg = path.clone();
            let show_hidden = state.show_hidden;
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || read_dir(&path, show_hidden))
                        .await
                        .unwrap_or_default()
                },
                move |entries| Message::DirLoaded(pane, path_msg.clone(), entries),
            )
        } else {
            Task::none()
        }
    }

    /// 全ペインの再読み込み Task を返す
    fn refresh_task(&self) -> Task<Message> {
        let pane_tasks: Vec<Task<Message>> = self.panes.iter()
            .map(|(pane, _)| self.load_dir_task(*pane))
            .collect();
        Task::batch(pane_tasks)
    }

    pub fn save_session(&self) {
        let dirs: Vec<PathBuf> = self.panes.iter().map(|(_, s)| s.current_dir.clone()).collect();
        let (w, h) = self.window_size;
        let session = if dirs.len() >= 2 {
            Session::new(dirs[0].clone(), dirs[1].clone())
        } else if let Some(d) = dirs.first() {
            Session::new(d.clone(), d.clone())
        } else {
            return;
        };
        session::save(&session.with_size(w, h));
    }

    fn scroll_to_selected(&self) -> Task<Message> {
        let Some(state) = self.panes.get(self.active_pane) else {
            return Task::none();
        };
        scrollable::snap_to(
            scrollable::Id::new(state.scroll_key.clone()),
            scrollable::RelativeOffset { x: 0.0, y: state.scroll_ratio() },
        )
    }

    fn navigate_active(&mut self, path: PathBuf) -> Task<Message> {
        self.jump_db.record(&path);
        self.jump_db.save();
        self.save_session();
        self.clear_error();
        if let Some(state) = self.panes.get_mut(self.active_pane) {
            state.begin_navigate(path);
        }
        let pane = self.active_pane;
        Task::batch([
            self.load_dir_task(pane),
            self.load_git_task(),
            self.scroll_to_selected(),
        ])
    }

    fn close_overlays(&mut self) {
        self.jump_open = false;
        self.jump_query.clear();
        self.jump_results.clear();
        self.drive_open = false;
        self.path_input_open = false;
        self.path_input_value.clear();
        self.dialog = None;
        self.filter_open = false;
        self.filter_value.clear();
        self.help_open = false;
        self.search_open = false;
        self.search_query.clear();
        self.search_results.clear();
        self.search_selected = 0;
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.last_error = Some(msg.into());
    }

    fn clear_error(&mut self) {
        self.last_error = None;
    }

    /// フィルタ中の上下移動: filtered indices の中で selected を動かす
    fn move_filtered(&mut self, up: bool) {
        let filter = self.filter_value.to_lowercase();
        let Some(state) = self.panes.get_mut(self.active_pane) else { return };
        let filtered: Vec<usize> = state
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.name.to_lowercase().contains(&filter))
            .map(|(i, _)| i)
            .collect();
        if filtered.is_empty() { return; }
        let pos = filtered.iter().position(|&i| i == state.selected);
        let new_pos = match pos {
            Some(p) => if up { p.saturating_sub(1) } else { (p + 1).min(filtered.len() - 1) },
            None => if up { filtered.len() - 1 } else { 0 },
        };
        state.selected = filtered[new_pos];
    }

    fn other_pane_dir(&self) -> Option<PathBuf> {
        self.panes
            .iter()
            .find(|(p, _)| **p != self.active_pane)
            .map(|(_, s)| s.current_dir.clone())
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.panes.get(self.active_pane).and_then(|s| {
            s.entries.get(s.selected).map(|e| e.path.clone())
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::MoveUp => {
                if self.filter_open && !self.filter_value.is_empty() {
                    self.move_filtered(true);
                } else if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.move_up();
                }
                return self.scroll_to_selected();
            }
            Message::MoveDown => {
                if self.filter_open && !self.filter_value.is_empty() {
                    self.move_filtered(false);
                } else if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.move_down();
                }
                return self.scroll_to_selected();
            }
            Message::EnterSelected => {
                let action = self.panes.get(self.active_pane)
                    .and_then(|s| s.selected_entry_path());
                if let Some((path, is_dir)) = action {
                    if is_dir {
                        return self.navigate_active(path);
                    } else {
                        let _ = std::process::Command::new("cmd")
                            .args(["/C", "start", "", &path.to_string_lossy()])
                            .spawn();
                    }
                }
            }
            Message::GoParent => {
                let parent = self.panes.get(self.active_pane)
                    .and_then(|s| s.current_dir.parent().map(|p| p.to_path_buf()));
                if let Some(parent) = parent {
                    return self.navigate_active(parent);
                }
            }
            Message::Refresh => {
                return Task::batch([self.refresh_task(), self.load_git_task()]);
            }
            Message::TabSwitch => {
                let others: Vec<_> = self
                    .panes
                    .iter()
                    .map(|(p, _)| *p)
                    .filter(|&p| p != self.active_pane)
                    .collect();
                if let Some(&other) = others.first() {
                    self.active_pane = other;
                    return self.load_git_task();
                }
            }
            Message::PaneClicked(pane) => {
                self.active_pane = pane;
                return self.load_git_task();
            }
            Message::PaneResized(ev) => {
                self.panes.resize(ev.split, ev.ratio);
            }

            // ダブルクリック検出
            Message::FileSelected(pane, index) => {
                let now = Instant::now();
                let is_double = self
                    .last_click
                    .map(|(lp, li, lt)| {
                        lp == pane
                            && li == index
                            && now.duration_since(lt) < Duration::from_millis(DOUBLE_CLICK_MS)
                    })
                    .unwrap_or(false);

                self.active_pane = pane;
                if let Some(s) = self.panes.get_mut(pane) {
                    s.selected = index;
                }

                if is_double {
                    self.last_click = None;
                    return self.update(Message::EnterSelected);
                }
                self.last_click = Some((pane, index, now));
            }

            Message::Tick => {
                return self.refresh_task();
            }

            Message::RawKeyPress(key, modifiers) => {
                let msg = on_key(key, modifiers, self);
                if let Some(m) = msg {
                    return self.update(m);
                }
            }

            // ── Jumpバー ──
            Message::JumpBarOpen => {
                self.close_overlays();
                self.jump_open = true;
                self.jump_results = self.jump_db.query("").into_iter().cloned().collect();
                return text_input::focus("jump-input");
            }
            Message::JumpBarClose => {
                self.jump_open = false;
                self.jump_query.clear();
                self.jump_results.clear();
            }
            Message::JumpQueryChanged(q) => {
                self.jump_results = self.jump_db.query(&q).into_iter().cloned().collect();
                self.jump_selected = 0;
                self.jump_query = q;
            }
            Message::JumpResultSelect(i) => {
                self.jump_selected = i;
            }
            Message::JumpConfirm => {
                if let Some(entry) = self.jump_results.get(self.jump_selected) {
                    let path = entry.path.clone();
                    self.close_overlays();
                    return self.navigate_active(path);
                }
                self.close_overlays();
            }

            // ── サイドバー ──
            Message::SidebarNavigate(path) => {
                return self.navigate_active(path);
            }

            // ── ドライブメニュー ──
            Message::DriveMenuOpen => {
                self.close_overlays();
                self.available_drives = drive_menu::list_drives();
                self.drive_open = true;
            }
            Message::DriveMenuClose => {
                self.drive_open = false;
            }
            Message::DriveSelected(path) => {
                self.drive_open = false;
                return self.navigate_active(path);
            }

            // ── パス直接入力 ──
            Message::PathInputOpen => {
                self.close_overlays();
                self.path_input_value = self
                    .panes
                    .get(self.active_pane)
                    .map(|s| s.current_dir.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.path_input_open = true;
                return text_input::focus("path-input");
            }
            Message::PathInputClose => {
                self.path_input_open = false;
                self.path_input_value.clear();
            }
            Message::PathInputChanged(v) => {
                self.path_input_value = v;
            }
            Message::PathInputConfirm => {
                let path = PathBuf::from(&self.path_input_value);
                self.path_input_open = false;
                self.path_input_value.clear();
                if path.is_dir() {
                    return self.navigate_active(path);
                } else {
                    self.set_error(format!("パスが存在しません: {}", path.display()));
                }
            }

            // ── ファイルフィルタ ──
            Message::FilterOpen => {
                self.close_overlays();
                self.filter_open = true;
                return text_input::focus("filter-input");
            }
            Message::FilterChanged(v) => {
                self.filter_value = v;
                // フィルタ変更時: 先頭マッチへ選択をリセット
                let filter = self.filter_value.to_lowercase();
                if let Some(state) = self.panes.get_mut(self.active_pane) {
                    if let Some(first) = state.entries.iter().position(|e| {
                        e.name.to_lowercase().contains(&filter)
                    }) {
                        state.selected = first;
                    }
                }
                return self.scroll_to_selected();
            }
            Message::FilterClose => {
                self.filter_open = false;
                self.filter_value.clear();
            }

            // ── ファイル操作 ──
            Message::FileOpRenameOpen => {
                if let Some(src) = self.selected_path() {
                    let name = src.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.close_overlays();
                    self.dialog = Some(DialogState::Rename { original: src, value: name });
                    return text_input::focus("dialog-input");
                }
            }
            Message::FileOpRenameChanged(v) => {
                if let Some(DialogState::Rename { value, .. }) = &mut self.dialog {
                    *value = v;
                }
            }
            Message::FileOpRenameConfirm => {
                if let Some(DialogState::Rename { original, value }) = self.dialog.take() {
                    if !value.is_empty() {
                        if let Some(parent) = original.parent() {
                            let dst = parent.join(&value);
                            if let Err(e) = std::fs::rename(&original, &dst) {
                                self.set_error(format!("名前変更に失敗: {}", e));
                            } else {
                                self.clear_error();
                            }
                        }
                    }
                    return self.refresh_task();
                }
            }
            Message::FileOpDeleteOpen => {
                let targets = self.panes.get(self.active_pane)
                    .map(|s| s.effective_paths())
                    .unwrap_or_default();
                if !targets.is_empty() {
                    self.close_overlays();
                    self.dialog = Some(DialogState::Delete { targets });
                }
            }
            Message::FileOpDeleteConfirm => {
                if let Some(DialogState::Delete { targets }) = self.dialog.take() {
                    let mut first_err: Option<String> = None;
                    for target in &targets {
                        let result = if target.is_dir() {
                            std::fs::remove_dir_all(target)
                        } else {
                            std::fs::remove_file(target)
                        };
                        if let Err(e) = result {
                            if first_err.is_none() {
                                first_err = Some(format!("削除に失敗: {}", e));
                            }
                        }
                    }
                    if let Some(e) = first_err {
                        self.set_error(e);
                    } else {
                        self.clear_error();
                    }
                    return self.refresh_task();
                }
            }
            Message::FileOpCopyToOther => {
                if let Some(dst_dir) = self.other_pane_dir() {
                    let srcs = self.panes.get(self.active_pane)
                        .map(|s| s.effective_paths())
                        .unwrap_or_default();
                    let conflicts = ops::check_conflicts(&srcs, &dst_dir);
                    if conflicts.is_empty() {
                        if let Some(e) = ops::execute_copy_files(&srcs, &dst_dir) {
                            self.set_error(e);
                        } else {
                            self.clear_error();
                        }
                        return self.refresh_task();
                    } else {
                        self.close_overlays();
                        self.dialog = Some(DialogState::OverwriteConfirm {
                            srcs, dst_dir, conflict_names: conflicts, mode: CopyMoveMode::Copy,
                        });
                    }
                }
            }
            Message::FileOpMoveToOther => {
                if let Some(dst_dir) = self.other_pane_dir() {
                    let srcs = self.panes.get(self.active_pane)
                        .map(|s| s.effective_paths())
                        .unwrap_or_default();
                    let conflicts = ops::check_conflicts(&srcs, &dst_dir);
                    if conflicts.is_empty() {
                        if let Some(e) = ops::execute_move_files(&srcs, &dst_dir) {
                            self.set_error(e);
                        } else {
                            self.clear_error();
                        }
                        return self.refresh_task();
                    } else {
                        self.close_overlays();
                        self.dialog = Some(DialogState::OverwriteConfirm {
                            srcs, dst_dir, conflict_names: conflicts, mode: CopyMoveMode::Move,
                        });
                    }
                }
            }
            Message::FileOpOverwriteConfirm => {
                if let Some(DialogState::OverwriteConfirm { srcs, dst_dir, mode, .. }) = self.dialog.take() {
                    let err = match mode {
                        CopyMoveMode::Copy | CopyMoveMode::PasteCopy => ops::execute_copy_files(&srcs, &dst_dir),
                        CopyMoveMode::Move => ops::execute_move_files(&srcs, &dst_dir),
                        CopyMoveMode::PasteCut => {
                            self.clipboard = None;
                            ops::execute_move_files(&srcs, &dst_dir)
                        }
                    };
                    if let Some(e) = err { self.set_error(e); } else { self.clear_error(); }
                    return self.refresh_task();
                }
            }
            Message::FileOpNewFolderOpen => {
                self.close_overlays();
                self.dialog = Some(DialogState::NewFolder { value: String::new() });
                return text_input::focus("dialog-input");
            }
            Message::FileOpNewFolderChanged(v) => {
                if let Some(DialogState::NewFolder { value }) = &mut self.dialog {
                    *value = v;
                }
            }
            Message::FileOpNewFolderConfirm => {
                if let Some(DialogState::NewFolder { value }) = self.dialog.take() {
                    if !value.is_empty() {
                        let cur = self.panes.get(self.active_pane)
                            .map(|s| s.current_dir.clone());
                        if let Some(dir) = cur {
                            if let Err(e) = std::fs::create_dir(dir.join(&value)) {
                                self.set_error(format!("フォルダ作成に失敗: {}", e));
                            } else {
                                self.clear_error();
                            }
                        }
                    }
                    return self.refresh_task();
                }
            }
            Message::FileOpDialogClose => {
                self.dialog = None;
            }

            // ── ソート ──
            Message::SortCycle => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.sort_key = s.sort_key.next();
                    s.sort_asc = true;
                    s.apply_sort();
                    s.selected = s.selected.min(s.entries.len().saturating_sub(1));
                }
            }
            Message::SortToggleDir => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.sort_asc = !s.sort_asc;
                    s.apply_sort();
                    s.selected = s.selected.min(s.entries.len().saturating_sub(1));
                }
            }
            Message::SortByColumn(pane, key) => {
                if let Some(s) = self.panes.get_mut(pane) {
                    if s.sort_key == key {
                        s.sort_asc = !s.sort_asc;
                    } else {
                        s.sort_key = key;
                        s.sort_asc = true;
                    }
                    s.apply_sort();
                    s.selected = s.selected.min(s.entries.len().saturating_sub(1));
                }
            }

            // ── 隠しファイル ──
            Message::ToggleHidden => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.show_hidden = !s.show_hidden;
                    s.entries.clear();
                }
                let pane = self.active_pane;
                return self.load_dir_task(pane);
            }

            // ── 履歴ナビゲーション ──
            Message::GoBack => {
                let navigated = if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.begin_go_back()
                } else {
                    false
                };
                if navigated {
                    self.save_session();
                    let pane = self.active_pane;
                    return Task::batch([
                        self.load_dir_task(pane),
                        self.load_git_task(),
                        self.scroll_to_selected(),
                    ]);
                }
            }
            Message::GoForward => {
                let navigated = if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.begin_go_forward()
                } else {
                    false
                };
                if navigated {
                    self.save_session();
                    let pane = self.active_pane;
                    return Task::batch([
                        self.load_dir_task(pane),
                        self.load_git_task(),
                        self.scroll_to_selected(),
                    ]);
                }
            }

            // ── ウィンドウリサイズ ──
            Message::WindowResized(w, h) => {
                self.window_size = (w, h);
                self.save_session();
            }

            // ── 複数選択 ──
            Message::MultiSelectToggle => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.toggle_selection();
                }
            }
            Message::MultiSelectRangeUp => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.range_select(false);
                }
                return self.scroll_to_selected();
            }
            Message::MultiSelectRangeDown => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.range_select(true);
                }
                return self.scroll_to_selected();
            }
            Message::MultiSelectAll => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.select_all();
                }
            }

            // ── クリップボード ──
            Message::ClipboardCopy => {
                if let Some(s) = self.panes.get(self.active_pane) {
                    let paths = s.effective_paths();
                    if !paths.is_empty() {
                        self.clipboard = Some(ClipboardOp::Copy(paths));
                    }
                }
            }
            Message::ClipboardCut => {
                if let Some(s) = self.panes.get(self.active_pane) {
                    let paths = s.effective_paths();
                    if !paths.is_empty() {
                        self.clipboard = Some(ClipboardOp::Cut(paths));
                    }
                }
            }
            Message::ClipboardPaste => {
                if let Some(dst) = self.panes.get(self.active_pane).map(|s| s.current_dir.clone()) {
                    let clipboard_info = match &self.clipboard {
                        Some(ClipboardOp::Copy(paths)) => Some((paths.clone(), false)),
                        Some(ClipboardOp::Cut(paths)) => Some((paths.clone(), true)),
                        None => None,
                    };
                    if let Some((srcs, is_cut)) = clipboard_info {
                        let conflicts = ops::check_conflicts(&srcs, &dst);
                        if conflicts.is_empty() {
                            let err = if is_cut {
                                self.clipboard = None;
                                ops::execute_move_files(&srcs, &dst)
                            } else {
                                ops::execute_copy_files(&srcs, &dst)
                            };
                            if let Some(e) = err { self.set_error(e); } else { self.clear_error(); }
                            return self.refresh_task();
                        } else {
                            let mode = if is_cut { CopyMoveMode::PasteCut } else { CopyMoveMode::PasteCopy };
                            self.close_overlays();
                            self.dialog = Some(DialogState::OverwriteConfirm {
                                srcs, dst_dir: dst, conflict_names: conflicts, mode,
                            });
                        }
                    }
                }
            }
            Message::CopyPathText => {
                if let Some(s) = self.panes.get(self.active_pane) {
                    let text = s.effective_paths()
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(text);
                    }
                }
            }

            // ── ゴミ箱送付 ──
            Message::TrashSelected => {
                let paths = self.panes.get(self.active_pane)
                    .map(|s| s.effective_paths())
                    .unwrap_or_default();
                if !paths.is_empty() {
                    let mut first_err: Option<String> = None;
                    for path in &paths {
                        if let Err(e) = trash::delete(path) {
                            if first_err.is_none() {
                                first_err = Some(format!("ゴミ箱送付に失敗: {}", e));
                            }
                        }
                    }
                    if let Some(e) = first_err { self.set_error(e); } else { self.clear_error(); }
                    return self.refresh_task();
                }
            }

            // ── ターミナルをここで開く ──
            Message::OpenTerminal => {
                let dir = self.panes.get(self.active_pane)
                    .map(|s| s.current_dir.to_string_lossy().into_owned())
                    .unwrap_or_default();
                // Windows Terminal を優先、フォールバックは PowerShell
                if std::process::Command::new("wt")
                    .args(["-d", &dir])
                    .spawn()
                    .is_err()
                {
                    let _ = std::process::Command::new("powershell")
                        .args(["-NoExit", "-Command", &format!("Set-Location '{}'", dir)])
                        .spawn();
                }
            }

            // ── 新規ファイル作成 ──
            Message::FileOpNewFileOpen => {
                self.close_overlays();
                self.dialog = Some(DialogState::NewFile { value: String::new() });
                return text_input::focus("dialog-input");
            }
            Message::FileOpNewFileChanged(v) => {
                if let Some(DialogState::NewFile { value }) = &mut self.dialog {
                    *value = v;
                }
            }
            Message::FileOpNewFileConfirm => {
                if let Some(DialogState::NewFile { value }) = self.dialog.take() {
                    if !value.is_empty() {
                        let cur = self.panes.get(self.active_pane)
                            .map(|s| s.current_dir.clone());
                        if let Some(dir) = cur {
                            if let Err(e) = std::fs::File::create(dir.join(&value)) {
                                self.set_error(format!("ファイル作成に失敗: {}", e));
                            } else {
                                self.clear_error();
                            }
                        }
                    }
                    return self.refresh_task();
                }
            }

            // ── ファイルプロパティ ──
            Message::FilePropertiesOpen => {
                let props = self.panes.get(self.active_pane)
                    .and_then(|s| s.entries.get(s.selected))
                    .map(|entry| {
                        let size = if entry.is_dir {
                            ops::dir_size(&entry.path)
                        } else {
                            entry.size
                        };
                        (entry.name.clone(), entry.path.clone(), entry.is_dir, size, entry.modified)
                    });
                if let Some((name, path, is_dir, size, modified)) = props {
                    self.close_overlays();
                    self.dialog = Some(DialogState::Properties { name, path, is_dir, size, modified });
                }
            }

            // ── ヘルプ ──
            Message::HelpOpen => {
                self.close_overlays();
                self.help_open = true;
            }
            Message::HelpClose => {
                self.help_open = false;
            }

            // ── 再帰ファイル検索 ──
            Message::SearchOpen => {
                self.close_overlays();
                self.search_open = true;
                return text_input::focus("search-input");
            }
            Message::SearchClose => {
                self.close_overlays();
            }
            Message::SearchQueryChanged(v) => {
                self.search_query = v;
                self.search_selected = 0;
                if self.search_query.is_empty() {
                    self.search_results.clear();
                } else {
                    let dir = self.panes.get(self.active_pane)
                        .map(|s| s.current_dir.clone())
                        .unwrap_or_default();
                    self.search_results = ops::search_files(&dir, &self.search_query, 200);
                }
            }
            Message::SearchResultSelect(i) => {
                self.search_selected = i;
            }
            Message::SearchConfirm => {
                if let Some(result) = self.search_results.get(self.search_selected) {
                    let path = result.path.clone();
                    let is_dir = result.is_dir;
                    let file_name = if !is_dir {
                        path.file_name().map(|n| n.to_os_string())
                    } else {
                        None
                    };
                    let target = if is_dir {
                        path.clone()
                    } else {
                        path.parent().map(|p| p.to_path_buf()).unwrap_or(path.clone())
                    };
                    self.close_overlays();
                    let task = self.navigate_active(target);
                    if let Some(name) = file_name {
                        if let Some(state) = self.panes.get_mut(self.active_pane) {
                            if let Some(idx) = state.entries.iter().position(|e| {
                                e.path.file_name() == Some(name.as_os_str())
                            }) {
                                state.selected = idx;
                            }
                        }
                    }
                    return task;
                }
            }

            // ── 非同期ロード完了（Pf1/Pf2）──
            Message::DirLoaded(pane, dir, entries) => {
                if let Some(state) = self.panes.get_mut(pane) {
                    // 別ディレクトリへ再ナビゲート済みなら無視
                    if state.current_dir == dir {
                        state.set_entries(entries);
                    }
                }
                if pane == self.active_pane {
                    return self.scroll_to_selected();
                }
            }
            Message::GitLoaded(active_git, other_git) => {
                self.git_info = active_git;
                self.other_git_info = other_git;
            }

            // ── エラー通知 ──
            Message::ShowError(msg) => {
                self.last_error = Some(msg);
            }
            Message::ErrorClear => {
                self.last_error = None;
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let grid = pane_grid(&self.panes, |pane, state, _maximized| {
            let is_active = pane == self.active_pane;
            let dir_str = state.current_dir.to_string_lossy().into_owned();
            let title_bar = pane_grid::TitleBar::new(text(dir_str).size(12)).padding(6);
            let git = if is_active { self.git_info.as_ref() } else { self.other_git_info.as_ref() };
            let filter = if is_active && self.filter_open { Some(self.filter_value.as_str()) } else { None };
            let cut_paths: &[PathBuf] = match &self.clipboard {
                Some(ClipboardOp::Cut(paths)) => paths.as_slice(),
                _ => &[],
            };
            pane_grid::Content::new(file_list::view(state, is_active, pane, git, filter, cut_paths))
                .title_bar(title_bar)
        })
        .on_click(Message::PaneClicked)
        .on_resize(10, Message::PaneResized);

        let active_dir_path = self.panes.get(self.active_pane).map(|s| s.current_dir.as_path());
        let side = sidebar::view(active_dir_path);
        let main_row = row![side, grid].height(iced::Length::Fill);

        let status = status_bar::view(self);

        let mut col: Vec<Element<Message>> = vec![main_row.into()];
        if self.path_input_open {
            col.push(path_input::view(&self.path_input_value));
        }
        if self.drive_open {
            col.push(drive_menu::view(&self.available_drives));
        }
        if self.jump_open {
            col.push(jump_bar::view(&self.jump_query, &self.jump_results, self.jump_selected));
        }
        if self.filter_open {
            let (hit, total) = self.panes.get(self.active_pane)
                .map(|s| {
                    let total = s.entries.len();
                    let hit = if self.filter_value.is_empty() {
                        total
                    } else {
                        let f = self.filter_value.to_lowercase();
                        s.entries.iter().filter(|e| e.name.to_lowercase().contains(&f)).count()
                    };
                    (hit, total)
                })
                .unwrap_or((0, 0));
            col.push(filter_bar::view(&self.filter_value, hit, total));
        }
        if self.search_open {
            col.push(search_bar::view(&self.search_query, &self.search_results, self.search_selected));
        }
        if self.help_open {
            col.push(help::view());
        }
        if let Some(dlg) = &self.dialog {
            col.push(dialog::view(dlg));
        }
        col.push(status);

        column(col).into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let dirs: Vec<PathBuf> = self.panes.iter()
            .map(|(_, s)| s.current_dir.clone())
            .collect();
        Subscription::batch([
            event::listen_with(event_listener),
            watch_sub::watch(dirs),
        ])
    }
}

fn on_key(key: Key, modifiers: Modifiers, app: &App) -> Option<Message> {
    let any_overlay = app.jump_open || app.path_input_open || app.drive_open || app.filter_open;
    let dialog = app.dialog.as_ref();

    // 検索が開いている場合: ↑↓/Enter/Esc のみ処理
    if app.search_open {
        let len = app.search_results.len();
        return match key {
            Key::Named(Named::Escape) => Some(Message::SearchClose),
            Key::Named(Named::ArrowUp) => {
                Some(Message::SearchResultSelect(app.search_selected.saturating_sub(1)))
            }
            Key::Named(Named::ArrowDown) => Some(Message::SearchResultSelect(
                (app.search_selected + 1).min(len.saturating_sub(1)),
            )),
            _ => None,
        };
    }

    // ヘルプが開いている場合: Esc のみ処理
    if app.help_open {
        return match &key {
            Key::Named(Named::Escape) => Some(Message::HelpClose),
            _ => None,
        };
    }

    // ダイアログが開いている場合: Esc / Enter のみ処理
    if dialog.is_some() {
        return match &key {
            Key::Named(Named::Escape) => Some(Message::FileOpDialogClose),
            Key::Named(Named::Enter) => match dialog {
                Some(DialogState::Delete { .. }) => Some(Message::FileOpDeleteConfirm),
                Some(DialogState::OverwriteConfirm { .. }) => Some(Message::FileOpOverwriteConfirm),
                _ => None,
            },
            _ => None,
        };
    }

    if any_overlay {
        if let Key::Named(Named::Escape) = &key {
            return if app.jump_open {
                Some(Message::JumpBarClose)
            } else if app.path_input_open {
                Some(Message::PathInputClose)
            } else if app.filter_open {
                Some(Message::FilterClose)
            } else {
                Some(Message::DriveMenuClose)
            };
        }
    }

    if app.jump_open {
        let len = app.jump_results.len();
        return match key {
            Key::Named(Named::ArrowUp) => {
                Some(Message::JumpResultSelect(app.jump_selected.saturating_sub(1)))
            }
            Key::Named(Named::ArrowDown) => Some(Message::JumpResultSelect(
                (app.jump_selected + 1).min(len.saturating_sub(1)),
            )),
            _ => None,
        };
    }

    if app.filter_open {
        return match key {
            Key::Named(Named::ArrowUp) => Some(Message::MoveUp),
            Key::Named(Named::ArrowDown) => Some(Message::MoveDown),
            Key::Named(Named::Enter) => Some(Message::EnterSelected),
            _ => None,
        };
    }

    if app.path_input_open || app.drive_open {
        return None;
    }

    match key {
        Key::Named(Named::ArrowUp) if modifiers.shift() => Some(Message::MultiSelectRangeUp),
        Key::Named(Named::ArrowDown) if modifiers.shift() => Some(Message::MultiSelectRangeDown),
        Key::Named(Named::ArrowUp) => Some(Message::MoveUp),
        Key::Named(Named::ArrowDown) => Some(Message::MoveDown),
        Key::Named(Named::Enter) if modifiers.alt() => Some(Message::FilePropertiesOpen),
        Key::Named(Named::Enter) => Some(Message::EnterSelected),
        Key::Named(Named::Backspace) => Some(Message::GoParent),
        Key::Named(Named::Tab) => Some(Message::TabSwitch),
        Key::Named(Named::F2) => Some(Message::FileOpRenameOpen),
        Key::Named(Named::F5) => Some(Message::FileOpCopyToOther),
        Key::Named(Named::F6) => Some(Message::FileOpMoveToOther),
        Key::Named(Named::F7) if modifiers.shift() => Some(Message::FileOpNewFileOpen),
        Key::Named(Named::F7) => Some(Message::FileOpNewFolderOpen),
        Key::Named(Named::F8) => Some(Message::FileOpDeleteOpen),
        Key::Character(ref c) if c == "r" && modifiers.control() => Some(Message::Refresh),
        Key::Character(ref c) if c == "f" && modifiers.control() => Some(Message::SearchOpen),
        Key::Character(ref c) if c == "j" && modifiers.control() => Some(Message::JumpBarOpen),
        Key::Character(ref c) if c == "d" && modifiers.control() => Some(Message::DriveMenuOpen),
        Key::Character(ref c) if c == "l" && modifiers.control() => Some(Message::PathInputOpen),
        Key::Character(ref c) if c == "/" => Some(Message::FilterOpen),
        Key::Character(ref c) if c == "?" => Some(Message::HelpOpen),
        Key::Character(ref c) if c == "s" && modifiers.control() && modifiers.shift() => Some(Message::SortToggleDir),
        Key::Character(ref c) if c == "s" && modifiers.control() => Some(Message::SortCycle),
        Key::Character(ref c) if c == "h" && modifiers.control() => Some(Message::ToggleHidden),
        Key::Named(Named::ArrowLeft) if modifiers.alt() => Some(Message::GoBack),
        Key::Named(Named::ArrowRight) if modifiers.alt() => Some(Message::GoForward),
        Key::Named(Named::Delete) => Some(Message::TrashSelected),
        Key::Named(Named::Space) => Some(Message::MultiSelectToggle),
        Key::Character(ref c) if c == "a" && modifiers.control() => Some(Message::MultiSelectAll),
        Key::Character(ref c) if c == "c" && modifiers.control() && modifiers.shift() => Some(Message::CopyPathText),
        Key::Character(ref c) if c == "c" && modifiers.control() => Some(Message::ClipboardCopy),
        Key::Character(ref c) if c == "x" && modifiers.control() => Some(Message::ClipboardCut),
        Key::Character(ref c) if c == "v" && modifiers.control() => Some(Message::ClipboardPaste),
        Key::Character(ref c) if c == "t" && modifiers.control() => Some(Message::OpenTerminal),
        _ => None,
    }
}

