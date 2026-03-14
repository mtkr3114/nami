use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use iced::{
    event,
    keyboard::{key::Named, Event as KeyEvent, Key, Modifiers},
    widget::{column, pane_grid, row, scrollable, text, text_input},
    Element, Event, Subscription, Task,
};

use arboard;
use crate::fs::watch_sub;
use crate::git::status::{get_git_info, GitInfo};
use crate::jump::db::{JumpDb, JumpEntry};
use crate::message::Message;
use crate::session::store::{self as session, Session};
use crate::ui::{dialog, drive_menu, file_list, filter_bar, jump_bar, pane::PaneState, path_input, sidebar, status_bar};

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
        let git_info = panes.get(left_pane).and_then(|s| get_git_info(&s.current_dir));
        let available_drives = drive_menu::list_drives();

        (
            Self {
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
                git_info,
                other_git_info: None,
                dialog: None,
                filter_open: false,
                filter_value: String::new(),
                clipboard: None,
                window_size: (win_w, win_h),
                last_error: None,
            },
            Task::none(),
        )
    }

    /// 起動時のウィンドウサイズをセッションから取得（main.rs で使用）
    pub fn initial_window_size() -> iced::Size {
        session::load()
            .map(|s| iced::Size { width: s.window_width, height: s.window_height })
            .unwrap_or(iced::Size { width: 1280.0, height: 800.0 })
    }

    fn refresh_git(&mut self) {
        self.git_info = self.panes.get(self.active_pane)
            .and_then(|s| get_git_info(&s.current_dir));
        let active = self.active_pane;
        self.other_git_info = self.panes.iter()
            .find(|(p, _)| **p != active)
            .and_then(|(_, s)| get_git_info(&s.current_dir));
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
        if let Some(state) = self.panes.get_mut(self.active_pane) {
            state.navigate_to(path.clone());
        }
        self.jump_db.record(&path);
        self.jump_db.save();
        self.refresh_git();
        self.save_session();
        self.clear_error();
        self.scroll_to_selected()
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
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.last_error = Some(msg.into());
    }

    fn clear_error(&mut self) {
        self.last_error = None;
    }

    fn refresh_all_panes(&mut self) {
        let all: Vec<_> = self.panes.iter().map(|(p, _)| *p).collect();
        for p in all {
            if let Some(s) = self.panes.get_mut(p) {
                s.refresh();
            }
        }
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
                let file_path =
                    self.panes.get_mut(self.active_pane).and_then(|s| s.enter_selected());
                if let Some(file) = file_path {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "", &file.to_string_lossy()])
                        .spawn();
                } else {
                    let dir =
                        self.panes.get(self.active_pane).map(|s| s.current_dir.clone());
                    if let Some(dir) = dir {
                        self.jump_db.record(&dir);
                        self.jump_db.save();
                        self.refresh_git();
                        self.save_session();
                        return self.scroll_to_selected();
                    }
                }
            }
            Message::GoParent => {
                let dir = self.panes.get_mut(self.active_pane).map(|s| {
                    s.go_parent();
                    s.current_dir.clone()
                });
                if let Some(dir) = dir {
                    self.jump_db.record(&dir);
                    self.jump_db.save();
                    self.refresh_git();
                    self.save_session();
                    return self.scroll_to_selected();
                }
            }
            Message::Refresh => {
                self.refresh_all_panes();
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
                    self.refresh_git();
                }
            }
            Message::PaneClicked(pane) => {
                self.active_pane = pane;
                self.refresh_git();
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
                self.refresh_git();

                if is_double {
                    self.last_click = None;
                    return self.update(Message::EnterSelected);
                }
                self.last_click = Some((pane, index, now));
            }

            Message::Tick => {
                self.refresh_all_panes();
            }

            Message::RawKeyPress(key, modifiers) => {
                let msg = on_key(
                    key,
                    modifiers,
                    self.jump_open,
                    self.jump_selected,
                    self.jump_results.len(),
                    self.path_input_open,
                    self.drive_open,
                    self.dialog.as_ref(),
                    self.filter_open,
                );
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
                    self.refresh_all_panes();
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
                    self.refresh_all_panes();
                }
            }
            Message::FileOpCopyToOther => {
                if let Some(dst_dir) = self.other_pane_dir() {
                    let srcs = self.panes.get(self.active_pane)
                        .map(|s| s.effective_paths())
                        .unwrap_or_default();
                    let conflicts = check_conflicts(&srcs, &dst_dir);
                    if conflicts.is_empty() {
                        if let Some(e) = execute_copy_files(&srcs, &dst_dir) {
                            self.set_error(e);
                        } else {
                            self.clear_error();
                        }
                        self.refresh_all_panes();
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
                    let conflicts = check_conflicts(&srcs, &dst_dir);
                    if conflicts.is_empty() {
                        if let Some(e) = execute_move_files(&srcs, &dst_dir) {
                            self.set_error(e);
                        } else {
                            self.clear_error();
                        }
                        self.refresh_all_panes();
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
                        CopyMoveMode::Copy | CopyMoveMode::PasteCopy => execute_copy_files(&srcs, &dst_dir),
                        CopyMoveMode::Move => execute_move_files(&srcs, &dst_dir),
                        CopyMoveMode::PasteCut => {
                            self.clipboard = None;
                            execute_move_files(&srcs, &dst_dir)
                        }
                    };
                    if let Some(e) = err { self.set_error(e); } else { self.clear_error(); }
                    self.refresh_all_panes();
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
                    self.refresh_all_panes();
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

            // ── 隠しファイル ──
            Message::ToggleHidden => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.show_hidden = !s.show_hidden;
                    s.refresh();
                }
            }

            // ── 履歴ナビゲーション ──
            Message::GoBack => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.go_back();
                }
                self.refresh_git();
                self.save_session();
                return self.scroll_to_selected();
            }
            Message::GoForward => {
                if let Some(s) = self.panes.get_mut(self.active_pane) {
                    s.go_forward();
                }
                self.refresh_git();
                self.save_session();
                return self.scroll_to_selected();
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
                        let conflicts = check_conflicts(&srcs, &dst);
                        if conflicts.is_empty() {
                            let err = if is_cut {
                                self.clipboard = None;
                                execute_move_files(&srcs, &dst)
                            } else {
                                execute_copy_files(&srcs, &dst)
                            };
                            if let Some(e) = err { self.set_error(e); } else { self.clear_error(); }
                            self.refresh_all_panes();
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
                    self.refresh_all_panes();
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
                    self.refresh_all_panes();
                }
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

fn on_key(
    key: Key,
    modifiers: Modifiers,
    jump_open: bool,
    jump_selected: usize,
    jump_results_len: usize,
    path_input_open: bool,
    drive_open: bool,
    dialog: Option<&DialogState>,
    filter_open: bool,
) -> Option<Message> {
    let any_overlay = jump_open || path_input_open || drive_open || filter_open;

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
            return if jump_open {
                Some(Message::JumpBarClose)
            } else if path_input_open {
                Some(Message::PathInputClose)
            } else if filter_open {
                Some(Message::FilterClose)
            } else {
                Some(Message::DriveMenuClose)
            };
        }
    }

    if jump_open {
        return match key {
            Key::Named(Named::ArrowUp) => {
                Some(Message::JumpResultSelect(jump_selected.saturating_sub(1)))
            }
            Key::Named(Named::ArrowDown) => Some(Message::JumpResultSelect(
                (jump_selected + 1).min(jump_results_len.saturating_sub(1)),
            )),
            _ => None,
        };
    }

    if filter_open {
        return match key {
            Key::Named(Named::ArrowUp) => Some(Message::MoveUp),
            Key::Named(Named::ArrowDown) => Some(Message::MoveDown),
            Key::Named(Named::Enter) => Some(Message::EnterSelected),
            _ => None,
        };
    }

    if path_input_open || drive_open {
        return None;
    }

    match key {
        Key::Named(Named::ArrowUp) if modifiers.shift() => Some(Message::MultiSelectRangeUp),
        Key::Named(Named::ArrowDown) if modifiers.shift() => Some(Message::MultiSelectRangeDown),
        Key::Named(Named::ArrowUp) => Some(Message::MoveUp),
        Key::Named(Named::ArrowDown) => Some(Message::MoveDown),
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
        Key::Character(ref c) if c == "j" && modifiers.control() => Some(Message::JumpBarOpen),
        Key::Character(ref c) if c == "d" && modifiers.control() => Some(Message::DriveMenuOpen),
        Key::Character(ref c) if c == "l" && modifiers.control() => Some(Message::PathInputOpen),
        Key::Character(ref c) if c == "/" => Some(Message::FilterOpen),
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

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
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

fn check_conflicts(srcs: &[PathBuf], dst_dir: &Path) -> Vec<String> {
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

fn execute_copy_files(srcs: &[PathBuf], dst_dir: &Path) -> Option<String> {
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

fn execute_move_files(srcs: &[PathBuf], dst_dir: &Path) -> Option<String> {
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
