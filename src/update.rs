use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use iced::{
    keyboard::{key::Named, Key, Modifiers},
    widget::{pane_grid, scrollable, text_input},
    window, Point, Size, Task,
};

use futures::channel::oneshot;

use crate::config;
use crate::fs::{entry::read_dir, ops};
use crate::git::status::get_git_info;
use crate::message::Message;
use crate::state::{App, ClipboardOp, CopyMoveMode, DialogState};

impl App {
    /// 非同期で両ペインの git 情報を取得する Task を返す（Pf2）
    pub(crate) fn load_git_task(&self) -> Task<Message> {
        let active = self.active_pane;
        let active_dir = self.panes.get(active).map(|tp| tp.active().current_dir.clone());
        let other_dir = self.panes.iter()
            .find(|(p, _)| **p != active)
            .map(|(_, tp)| tp.active().current_dir.clone());

        Task::perform(
            async move {
                let g1 = if let Some(d) = active_dir {
                    let (tx, rx) = oneshot::channel();
                    std::thread::spawn(move || { let _ = tx.send(get_git_info(&d)); });
                    rx.await.ok().flatten()
                } else {
                    None
                };
                let g2 = if let Some(d) = other_dir {
                    let (tx, rx) = oneshot::channel();
                    std::thread::spawn(move || { let _ = tx.send(get_git_info(&d)); });
                    rx.await.ok().flatten()
                } else {
                    None
                };
                (g1, g2)
            },
            |pair| Message::GitLoaded(pair.0, pair.1),
        )
    }

    /// 指定ペインのディレクトリを同期で読み込み、エントリを直接適用する
    pub(crate) fn load_dir_sync(&mut self, pane: pane_grid::Pane) {
        if let Some(tp) = self.panes.get_mut(pane) {
            let state = tp.active_mut();
            let path = state.current_dir.clone();
            let show_hidden = state.show_hidden;
            let entries = read_dir(&path, show_hidden);
            state.set_entries(entries);
        }
    }

    /// 全ペインを同期で再読み込みする
    pub(crate) fn refresh_sync(&mut self) {
        let panes: Vec<pane_grid::Pane> = self.panes.iter().map(|(p, _)| *p).collect();
        for pane in panes {
            self.load_dir_sync(pane);
        }
    }

    pub(crate) fn scroll_to_selected(&self) -> Task<Message> {
        let Some(tp) = self.panes.get(self.active_pane) else {
            return Task::none();
        };
        let state = tp.active();
        scrollable::snap_to(
            scrollable::Id::new(state.scroll_key.clone()),
            scrollable::RelativeOffset { x: 0.0, y: state.scroll_ratio() },
        )
    }

    /// コピー・移動を別スレッドで実行し、完了時に CopyMoveDone を発行する（Pf3）
    fn start_copy_task(&mut self, srcs: Vec<PathBuf>, dst_dir: PathBuf, mode: CopyMoveMode) -> Task<Message> {
        let count = srcs.len();
        self.progress_label = Some(match mode {
            CopyMoveMode::Copy | CopyMoveMode::PasteCopy => format!("コピー中... ({} 件)", count),
            CopyMoveMode::Move | CopyMoveMode::PasteCut => format!("移動中... ({} 件)", count),
        });
        Task::perform(
            async move {
                let (tx, rx) = oneshot::channel::<Option<String>>();
                std::thread::spawn(move || {
                    let err = match mode {
                        CopyMoveMode::Copy | CopyMoveMode::PasteCopy => ops::execute_copy_files(&srcs, &dst_dir),
                        CopyMoveMode::Move | CopyMoveMode::PasteCut => ops::execute_move_files(&srcs, &dst_dir),
                    };
                    let _ = tx.send(err);
                });
                rx.await.ok().flatten()
            },
            Message::CopyMoveDone,
        )
    }

    pub(crate) fn navigate_active(&mut self, path: PathBuf) -> Task<Message> {
        self.jump_db.record(&path);
        self.jump_db.save();
        self.save_session();
        self.clear_error();
        let show_hidden = self.panes.get(self.active_pane).map(|tp| tp.active().show_hidden).unwrap_or(false);
        let entries = read_dir(&path, show_hidden);
        if let Some(tp) = self.panes.get_mut(self.active_pane) {
            let state = tp.active_mut();
            state.begin_navigate(path);
            state.set_entries(entries);
        }
        Task::batch([
            self.load_git_task(),
            self.scroll_to_selected(),
            self.disk_fetch_task(),
        ])
    }

    fn typeahead_jump(&mut self) {
        let query = self.typeahead_buf.to_lowercase();
        if query.is_empty() { return; }
        if let Some(tp) = self.panes.get_mut(self.active_pane) {
            let state = tp.active_mut();
            if let Some(idx) = state.entries.iter().position(|e| e.name.to_lowercase().starts_with(&query)) {
                state.selected = idx;
                state.selected_indices.clear();
                state.scroll_key = state.entries[idx].name.clone();
            }
        }
    }

    fn disk_fetch_task(&self) -> Task<Message> {
        let drive = self.panes.get(self.active_pane)
            .and_then(|tp| tp.active().current_dir.components().next())
            .map(|c| c.as_os_str().to_string_lossy().to_string());
        if let Some(drive_str) = drive {
            Task::perform(
                async move { fetch_disk_info(&drive_str) },
                |r| match r {
                    Some((free, total)) => Message::DiskInfoLoaded(free, total),
                    None => Message::DiskInfoLoaded(0, 0),
                },
            )
        } else {
            Task::none()
        }
    }

    /// フィルタ中の上下移動
    fn move_filtered(&mut self, up: bool) {
        let filter = self.filter_value.to_lowercase();
        let Some(tp) = self.panes.get_mut(self.active_pane) else { return };
        let state = tp.active_mut();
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
            .map(|(_, tp)| tp.active().current_dir.clone())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.handle_message(message)
    }

    fn handle_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::MoveUp => {
                if self.filter_open && !self.filter_value.is_empty() {
                    self.move_filtered(true);
                } else if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().move_up();
                }
                return self.scroll_to_selected();
            }
            Message::MoveDown => {
                if self.filter_open && !self.filter_value.is_empty() {
                    self.move_filtered(false);
                } else if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().move_down();
                }
                return self.scroll_to_selected();
            }
            Message::EnterSelected => {
                let action = self.panes.get(self.active_pane)
                    .and_then(|tp| tp.active().selected_entry_path());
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
                    .and_then(|tp| tp.active().current_dir.parent().map(|p| p.to_path_buf()));
                if let Some(parent) = parent {
                    return self.navigate_active(parent);
                }
            }
            Message::Refresh => {
                self.refresh_sync();
                return self.load_git_task();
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
                self.context_menu = None;
                self.active_pane = pane;
                return self.load_git_task();
            }
            Message::PaneResized(ev) => {
                self.panes.resize(ev.split, ev.ratio);
            }

            // ダブルクリック検出
            Message::FileSelected(pane, index) => {
                self.context_menu = None;
                let now = Instant::now();
                let is_double = self
                    .last_click
                    .map(|(lp, li, lt)| {
                        lp == pane
                            && li == index
                            && now.duration_since(lt) < Duration::from_millis(config::DOUBLE_CLICK_MS as u64)
                    })
                    .unwrap_or(false);

                self.active_pane = pane;
                if let Some(tp) = self.panes.get_mut(pane) {
                    tp.active_mut().selected = index;
                }

                if is_double {
                    self.last_click = None;
                    return self.update(Message::EnterSelected);
                }
                self.last_click = Some((pane, index, now));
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
                self.available_drives = crate::ui::drive_menu::list_drives();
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
                    .map(|tp| tp.active().current_dir.to_string_lossy().into_owned())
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
                let filter = self.filter_value.to_lowercase();
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    let state = tp.active_mut();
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
                // ダイアログではなくファイル行のインライン入力に切り替え
                let pane = self.active_pane;
                if let Some(tp) = self.panes.get(pane) {
                    let state = tp.active();
                    let idx = state.selected;
                    if let Some(entry) = state.entries.get(idx) {
                        let path = entry.path.clone();
                        let name = entry.name.clone();
                        self.context_menu = None;
                        self.inline_rename = Some((pane, idx, path, name));
                        return text_input::focus("inline-rename");
                    }
                }
            }
            Message::FileOpRenameChanged(v) => {
                if let Some((_, _, _, ref mut value)) = self.inline_rename {
                    *value = v;
                }
            }
            Message::FileOpRenameConfirm => {
                if let Some((_, _, original, value)) = self.inline_rename.take() {
                    if !value.is_empty() {
                        if let Some(parent) = original.parent() {
                            let dst = parent.join(&value);
                            if dst != original {
                                if let Err(e) = std::fs::rename(&original, &dst) {
                                    self.set_error(format!("名前変更に失敗: {}", e));
                                } else {
                                    self.clear_error();
                                }
                            }
                        }
                    }
                    self.refresh_sync(); return self.load_git_task();
                }
            }
            Message::FileOpCopyToOther => {
                if let Some(dst_dir) = self.other_pane_dir() {
                    let srcs = self.panes.get(self.active_pane)
                        .map(|tp| tp.active().effective_paths())
                        .unwrap_or_default();
                    let conflicts = ops::check_conflicts(&srcs, &dst_dir);
                    if conflicts.is_empty() {
                        return self.start_copy_task(srcs, dst_dir, CopyMoveMode::Copy);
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
                        .map(|tp| tp.active().effective_paths())
                        .unwrap_or_default();
                    let conflicts = ops::check_conflicts(&srcs, &dst_dir);
                    if conflicts.is_empty() {
                        return self.start_copy_task(srcs, dst_dir, CopyMoveMode::Move);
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
                    if matches!(mode, CopyMoveMode::PasteCut) {
                        self.clipboard = None;
                    }
                    return self.start_copy_task(srcs, dst_dir, mode);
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
                            .map(|tp| tp.active().current_dir.clone());
                        if let Some(dir) = cur {
                            if let Err(e) = std::fs::create_dir(dir.join(&value)) {
                                self.set_error(format!("フォルダ作成に失敗: {}", e));
                            } else {
                                self.clear_error();
                            }
                        }
                    }
                    self.refresh_sync(); return self.load_git_task();
                }
            }
            Message::FileOpDialogClose => {
                self.dialog = None;
                self.inline_rename = None;
            }

            // ── ソート ──
            Message::SortCycle => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    let s = tp.active_mut();
                    s.sort_key = s.sort_key.next();
                    s.sort_asc = true;
                    s.apply_sort();
                    s.selected = s.selected.min(s.entries.len().saturating_sub(1));
                }
            }
            Message::SortToggleDir => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    let s = tp.active_mut();
                    s.sort_asc = !s.sort_asc;
                    s.apply_sort();
                    s.selected = s.selected.min(s.entries.len().saturating_sub(1));
                }
            }
            Message::SortByColumn(pane, key) => {
                if let Some(tp) = self.panes.get_mut(pane) {
                    let s = tp.active_mut();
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
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().show_hidden ^= true;
                }
                let pane = self.active_pane;
                self.load_dir_sync(pane);
            }

            // ── 履歴ナビゲーション ──
            Message::GoBack => {
                let navigated = if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().begin_go_back()
                } else {
                    false
                };
                if navigated {
                    self.save_session();
                    let pane = self.active_pane;
                    self.load_dir_sync(pane);
                    return Task::batch([self.load_git_task(), self.scroll_to_selected(), self.disk_fetch_task()]);
                }
            }
            Message::GoForward => {
                let navigated = if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().begin_go_forward()
                } else {
                    false
                };
                if navigated {
                    self.save_session();
                    let pane = self.active_pane;
                    self.load_dir_sync(pane);
                    return Task::batch([self.load_git_task(), self.scroll_to_selected(), self.disk_fetch_task()]);
                }
            }

            // ── ウィンドウリサイズ ──
            Message::WindowResized(win_id, w, h) => {
                // メインウィンドウのリサイズのみ記録（ポップアップのサイズは無視）
                if Some(win_id) == self.main_window {
                    self.window_size = (w, h);
                    self.save_session();
                }
            }

            // ── 複数選択 ──
            Message::MultiSelectToggle => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().toggle_selection();
                }
            }
            Message::MultiSelectRangeUp => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().range_select(false);
                }
                return self.scroll_to_selected();
            }
            Message::MultiSelectRangeDown => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().range_select(true);
                }
                return self.scroll_to_selected();
            }
            Message::MultiSelectAll => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.active_mut().select_all();
                }
            }

            // ── クリップボード ──
            Message::ClipboardCopy => {
                if let Some(tp) = self.panes.get(self.active_pane) {
                    let paths = tp.active().effective_paths();
                    if !paths.is_empty() {
                        self.clipboard = Some(ClipboardOp::Copy(paths));
                    }
                }
            }
            Message::ClipboardCut => {
                if let Some(tp) = self.panes.get(self.active_pane) {
                    let paths = tp.active().effective_paths();
                    if !paths.is_empty() {
                        self.clipboard = Some(ClipboardOp::Cut(paths));
                    }
                }
            }
            Message::ClipboardPaste => {
                if let Some(dst) = self.panes.get(self.active_pane).map(|tp| tp.active().current_dir.clone()) {
                    let clipboard_info = match &self.clipboard {
                        Some(ClipboardOp::Copy(paths)) => Some((paths.clone(), CopyMoveMode::PasteCopy)),
                        Some(ClipboardOp::Cut(paths)) => Some((paths.clone(), CopyMoveMode::PasteCut)),
                        None => None,
                    };
                    if let Some((srcs, mode)) = clipboard_info {
                        let conflicts = ops::check_conflicts(&srcs, &dst);
                        if conflicts.is_empty() {
                            if matches!(mode, CopyMoveMode::PasteCut) {
                                self.clipboard = None;
                            }
                            return self.start_copy_task(srcs, dst, mode);
                        } else {
                            self.close_overlays();
                            self.dialog = Some(DialogState::OverwriteConfirm {
                                srcs, dst_dir: dst, conflict_names: conflicts, mode,
                            });
                        }
                    }
                }
            }
            Message::CopyPathText => {
                if let Some(tp) = self.panes.get(self.active_pane) {
                    let text = tp.active().effective_paths()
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
                    .map(|tp| tp.active().effective_paths())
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
                    self.refresh_sync(); return self.load_git_task();
                }
            }

            // ── ブックマーク ──
            Message::BookmarkToggle => {
                if let Some(dir) = self.panes.get(self.active_pane).map(|tp| tp.active().current_dir.clone()) {
                    self.bookmarks.toggle(&dir);
                    self.bookmarks.save();
                }
            }
            Message::BookmarkRemove(path) => {
                self.bookmarks.entries.retain(|p| p != &path);
                self.bookmarks.save();
            }

            // ── ターミナルをここで開く ──
            Message::OpenTerminal => {
                let dir = self.panes.get(self.active_pane)
                    .map(|tp| tp.active().current_dir.to_string_lossy().into_owned())
                    .unwrap_or_default();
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
                            .map(|tp| tp.active().current_dir.clone());
                        if let Some(dir) = cur {
                            if let Err(e) = std::fs::File::create(dir.join(&value)) {
                                self.set_error(format!("ファイル作成に失敗: {}", e));
                            } else {
                                self.clear_error();
                            }
                        }
                    }
                    self.refresh_sync(); return self.load_git_task();
                }
            }

            // ── ファイルプロパティ（Windows ネイティブダイアログ）──
            Message::FilePropertiesOpen => {
                if let Some(entry) = self.panes.get(self.active_pane)
                    .and_then(|tp| { let s = tp.active(); s.entries.get(s.selected) })
                {
                    let parent = entry.path.parent()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let name = entry.path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let cmd = format!(
                        r#"$sh = New-Object -ComObject Shell.Application; $sh.NameSpace('{}').ParseName('{}').InvokeVerbEx('Properties')"#,
                        parent.replace('\'', "''"),
                        name.replace('\'', "''"),
                    );
                    let _ = std::process::Command::new("powershell")
                        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &cmd])
                        .spawn();
                    self.context_menu = None;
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

            // ── 最近使ったディレクトリ (Ctrl+E) ──
            Message::RecentOpen => {
                self.close_overlays();
                self.recent_entries = self.jump_db.recent(config::RECENT_LIMIT)
                    .into_iter()
                    .map(|e| e.path.to_string_lossy().into_owned())
                    .collect();
                self.recent_open = true;
                self.recent_selected = 0;
            }
            Message::RecentClose => {
                self.recent_open = false;
                self.recent_selected = 0;
            }
            Message::RecentResultSelect(i) => {
                self.recent_selected = i;
            }
            Message::RecentConfirm => {
                let entries = self.jump_db.recent(config::RECENT_LIMIT);
                let path = entries.get(self.recent_selected).map(|e| e.path.clone());
                self.recent_open = false;
                self.recent_selected = 0;
                if let Some(path) = path {
                    return self.navigate_active(path);
                }
            }

            // ── テキストプレビュー (P) ──
            Message::FilePreviewOpen => {
                if let Some(tp) = self.panes.get(self.active_pane) {
                    let state = tp.active();
                    if let Some(entry) = state.entries.get(state.selected) {
                        if !entry.is_dir {
                            let path = entry.path.clone();
                            let name = entry.name.clone();
                            match std::fs::read(&path) {
                                Ok(bytes) => {
                                    let truncated = &bytes[..bytes.len().min(config::PREVIEW_MAX_BYTES)];
                                    let content = String::from_utf8_lossy(truncated).into_owned();
                                    self.close_overlays();
                                    self.preview = Some((name, content));
                                }
                                Err(e) => self.set_error(format!("プレビュー失敗: {}", e)),
                            }
                        }
                    }
                }
            }
            Message::FilePreviewClose => {
                self.preview = None;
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
                        .map(|tp| tp.active().current_dir.clone())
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
                        if let Some(tp) = self.panes.get_mut(self.active_pane) {
                            let state = tp.active_mut();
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

            // ── zip 圧縮・解凍（F10）──
            Message::ZipCompress => {
                let Some(tp) = self.panes.get(self.active_pane) else { return Task::none(); };
                let state = tp.active();
                let dst_dir = state.current_dir.clone();
                let paths = state.effective_paths();
                if paths.is_empty() { return Task::none(); }
                let zip_name = if paths.len() == 1 {
                    format!("{}.zip", paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into()))
                } else {
                    "archive.zip".to_string()
                };
                let dst = dst_dir.join(&zip_name);
                let path_list = paths.iter()
                    .map(|p| format!("'{}'", p.to_string_lossy().replace('\'', "''")))
                    .collect::<Vec<_>>()
                    .join(",");
                let script = format!(
                    "Compress-Archive -LiteralPath {} -DestinationPath '{}' -Force",
                    path_list,
                    dst.to_string_lossy().replace('\'', "''")
                );
                self.progress_label = Some(format!("zip圧縮中: {}", zip_name));
                return Task::perform(
                    async move {
                        let (tx, rx) = oneshot::channel::<Option<String>>();
                        std::thread::spawn(move || {
                            let out = std::process::Command::new("powershell")
                                .args(["-NoProfile", "-Command", &script])
                                .output();
                            let err = match out {
                                Ok(o) if o.status.success() => None,
                                Ok(o) => Some(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                                Err(e) => Some(e.to_string()),
                            };
                            let _ = tx.send(err);
                        });
                        rx.await.ok().flatten()
                    },
                    Message::ZipDone,
                );
            }
            Message::ZipExtract => {
                let Some(tp) = self.panes.get(self.active_pane) else { return Task::none(); };
                let entry = tp.active().entries.get(tp.active().selected).cloned();
                let Some(entry) = entry else { return Task::none(); };
                let base_name = entry.path.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "extracted".into());
                let parent = entry.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                // 連番で空きフォルダ名を探す
                let dst = {
                    let candidate = parent.join(&base_name);
                    if !candidate.exists() {
                        candidate
                    } else {
                        (1..).map(|n| parent.join(format!("{}_{}", base_name, n)))
                            .find(|p| !p.exists())
                            .unwrap()
                    }
                };
                let dst_name = dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(base_name);
                let src = entry.path.clone();
                let script = format!(
                    "Expand-Archive -LiteralPath '{}' -DestinationPath '{}'",
                    src.to_string_lossy().replace('\'', "''"),
                    dst.to_string_lossy().replace('\'', "''")
                );
                self.progress_label = Some(format!("zip解凍中: {}", dst_name));
                return Task::perform(
                    async move {
                        let (tx, rx) = oneshot::channel::<Option<String>>();
                        std::thread::spawn(move || {
                            let out = std::process::Command::new("powershell")
                                .args(["-NoProfile", "-Command", &script])
                                .output();
                            let err = match out {
                                Ok(o) if o.status.success() => None,
                                Ok(o) => Some(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                                Err(e) => Some(e.to_string()),
                            };
                            let _ = tx.send(err);
                        });
                        rx.await.ok().flatten()
                    },
                    Message::ZipDone,
                );
            }
            Message::ZipDone(err) => {
                self.progress_label = None;
                if let Some(e) = err { self.set_error(e); } else { self.clear_error(); }
                self.refresh_sync();
                return self.load_git_task();
            }

            // ── コピー・移動 非同期完了（Pf3）──
            Message::CopyMoveDone(err) => {
                self.progress_label = None;
                if let Some(e) = err { self.set_error(e); } else { self.clear_error(); }
                self.refresh_sync(); return self.load_git_task();
            }

            // ── 右クリックコンテキストメニュー（S4: マルチウィンドウポップアップ）──
            Message::CursorMoved(window_id, x, y) => {
                // ポップアップウィンドウ以外のイベントをメインウィンドウとして記録
                if self.context_menu_window != Some(window_id) {
                    self.main_window = Some(window_id);
                    self.cursor_pos = Point { x, y };
                }
            }
            Message::MousePressed(win_id) => {
                // メインウィンドウへのクリック → コンテキストメニューを閉じる
                if Some(win_id) == self.main_window {
                    if let Some(id) = self.context_menu_window.take() {
                        self.context_menu = None;
                        return window::close(id);
                    }
                }
            }
            Message::ContextMenuOpen(pane, file_idx) => {
                self.active_pane = pane;
                if let Some(idx) = file_idx {
                    if let Some(tp) = self.panes.get_mut(pane) {
                        tp.active_mut().selected = idx;
                    }
                }
                self.context_menu = Some((pane, file_idx));
                // メインウィンドウのスクリーン座標を取得 → ContextMenuGotPosition へ
                if let Some(main_id) = self.main_window {
                    return window::get_position(main_id)
                        .map(Message::ContextMenuGotPosition);
                }
            }
            Message::ContextMenuGotPosition(screen_pos) => {
                let Some((ctx_pane, file_idx)) = self.context_menu else {
                    return Task::none();
                };
                let has_file = file_idx.is_some();
                let has_clipboard = self.clipboard.is_some();
                let is_zip = file_idx
                    .and_then(|i| self.panes.get(ctx_pane)?.active().entries.get(i))
                    .map(|e| e.name.to_lowercase().ends_with(".zip"))
                    .unwrap_or(false);

                // メニュー高さ: padding_top(5) + font_size(13) + padding_bottom(5) = 23px/item
                // separator: 1px、コンテナ上下padding: 4×2 = 8px
                let item_count: f32 = if has_file {
                    let base = if has_clipboard { 9.0 } else { 8.0 };
                    base + 1.0 + if is_zip { 1.0 } else { 0.0 }
                } else {
                    if has_clipboard { 3.0 } else { 2.0 }
                };
                let sep_count: f32 = if has_file { 4.0 } else { if has_clipboard { 1.0 } else { 0.0 } };
                let menu_h = item_count * 24.0 + sep_count * 1.0 + 8.0;
                let menu_w = config::CONTEXT_MENU_WIDTH;

                // ウィンドウ端を考慮して位置を調整
                let (win_w, win_h) = self.window_size;
                let cx = self.cursor_pos.x;
                let cy = self.cursor_pos.y;
                let adj_x = if cx + menu_w > win_w { cx - menu_w } else { cx };
                let adj_y = if cy + menu_h > win_h { cy - menu_h } else { cy };

                let base_x = screen_pos.map(|p| p.x).unwrap_or(0.0);
                let base_y = screen_pos.map(|p| p.y).unwrap_or(0.0);

                let (popup_id, open_task) = window::open(window::Settings {
                    size: Size { width: menu_w, height: menu_h },
                    position: window::Position::Specific(Point {
                        x: base_x + adj_x,
                        y: base_y + adj_y,
                    }),
                    resizable: false,
                    decorations: false,
                    level: window::Level::AlwaysOnTop,
                    exit_on_close_request: false,
                    ..Default::default()
                });
                self.context_menu_window = Some(popup_id);
                return open_task.map(|_| Message::ContextMenuWindowOpened);
            }
            Message::ContextMenuWindowOpened => {
                // no-op: window::open Task の完了通知
            }
            Message::ContextMenuClose => {
                if let Some(id) = self.context_menu_window.take() {
                    self.context_menu = None;
                    return window::close(id);
                }
                self.context_menu = None;
            }
            Message::MainWindowOpened => {
                // 起動時にディスク空き容量を取得
                if let Some(tp) = self.panes.get(self.active_pane) {
                    let drive = tp.active().current_dir.components().next()
                        .map(|c| c.as_os_str().to_string_lossy().to_string());
                    if let Some(drive_str) = drive {
                        return Task::perform(
                            async move { fetch_disk_info(&drive_str) },
                            |r| match r {
                                Some((free, total)) => Message::DiskInfoLoaded(free, total),
                                None => Message::DiskInfoLoaded(0, 0),
                            },
                        );
                    }
                }
            }
            Message::AppQuit => {
                std::process::exit(0);
            }

            Message::ToggleSinglePane => {
                self.single_pane = !self.single_pane;
            }

            Message::PaneMirror => {
                let dir = self.panes.get(self.active_pane)
                    .map(|tp| tp.active().current_dir.clone());
                if let Some(dir) = dir {
                    let other = self.panes.iter()
                        .find(|(p, _)| **p != self.active_pane)
                        .map(|(p, _)| *p);
                    if let Some(pane) = other {
                        if let Some(tp) = self.panes.get_mut(pane) {
                            tp.active_mut().begin_navigate(dir.clone());
                        }
                        self.load_dir_sync(pane);
                    }
                }
            }

            // ── タブ操作 (F17) ──
            Message::NewTab(pane) => {
                if let Some(tp) = self.panes.get_mut(pane) {
                    let dir = tp.active().current_dir.clone();
                    tp.new_tab(dir);
                }
                let pane = self.active_pane;
                self.load_dir_sync(pane);
                return Task::batch([self.load_git_task(), self.scroll_to_selected()]);
            }
            Message::CloseTab(pane) => {
                if let Some(tp) = self.panes.get_mut(pane) {
                    tp.close_tab();
                }
                let pane = self.active_pane;
                self.load_dir_sync(pane);
                return Task::batch([self.load_git_task(), self.scroll_to_selected()]);
            }
            Message::SwitchTab(pane, idx) => {
                if let Some(tp) = self.panes.get_mut(pane) {
                    tp.switch_tab(idx);
                }
                self.active_pane = pane;
                let pane = self.active_pane;
                self.load_dir_sync(pane);
                return Task::batch([self.load_git_task(), self.scroll_to_selected()]);
            }
            Message::NextTab => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.next_tab();
                }
                let pane = self.active_pane;
                self.load_dir_sync(pane);
                return Task::batch([self.load_git_task(), self.scroll_to_selected()]);
            }
            Message::PrevTab => {
                if let Some(tp) = self.panes.get_mut(self.active_pane) {
                    tp.prev_tab();
                }
                let pane = self.active_pane;
                self.load_dir_sync(pane);
                return Task::batch([self.load_git_task(), self.scroll_to_selected()]);
            }

            // ── アドレスバー (F18) ──
            Message::AddressBarClick(pane) => {
                self.active_pane = pane;
                let val = self.panes.get(pane)
                    .map(|tp| tp.active().current_dir.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.address_editing = Some(pane);
                self.address_value = val;
                return text_input::focus("address-bar-input");
            }
            Message::AddressBarChanged(v) => {
                self.address_value = v.clone();
                self.address_completions = list_address_completions(&v);
                self.address_completion_selected = 0;
            }
            Message::AddressBarConfirm => {
                if let Some(_pane) = self.address_editing.take() {
                    let path = PathBuf::from(&self.address_value);
                    self.address_value.clear();
                    self.address_completions.clear();
                    self.address_completion_selected = 0;
                    if path.is_dir() {
                        return self.navigate_active(path);
                    } else {
                        self.set_error(format!("パスが存在しません: {}", path.display()));
                    }
                }
            }
            Message::AddressBarCancel => {
                self.address_editing = None;
                self.address_value.clear();
                self.address_completions.clear();
                self.address_completion_selected = 0;
            }
            Message::AddressBarCompletionNext => {
                if !self.address_completions.is_empty() {
                    self.address_completion_selected =
                        (self.address_completion_selected + 1) % self.address_completions.len();
                }
            }
            Message::AddressBarCompletionPrev => {
                if !self.address_completions.is_empty() {
                    let len = self.address_completions.len();
                    self.address_completion_selected =
                        if self.address_completion_selected == 0 { len - 1 } else { self.address_completion_selected - 1 };
                }
            }
            Message::AddressBarCompletionAccept => {
                if let Some(val) = self.address_completions.get(self.address_completion_selected).cloned() {
                    self.address_value = val.clone();
                    self.address_completions = list_address_completions(&val);
                    self.address_completion_selected = 0;
                    return text_input::focus("address-bar-input");
                }
            }
            Message::AddressBarCompletionSelect(i) => {
                self.address_completion_selected = i;
                if let Some(val) = self.address_completions.get(i).cloned() {
                    self.address_value = val.clone();
                    self.address_completions = list_address_completions(&val);
                    self.address_completion_selected = 0;
                    return text_input::focus("address-bar-input");
                }
            }

            Message::TypeAheadOpen => {
                self.typeahead_open = true;
                self.typeahead_buf.clear();
            }

            Message::TypeAheadClose => {
                self.typeahead_open = false;
                self.typeahead_buf.clear();
            }

            Message::TypeAhead(ch) => {
                self.typeahead_buf.push_str(&ch);
                self.typeahead_jump();
            }
            Message::TypeAheadBackspace => {
                self.typeahead_buf.pop();
                self.typeahead_jump();
            }

            Message::TitleBarDrag => {
                if let Some(id) = self.main_window {
                    return window::drag(id);
                }
            }

            Message::WindowMinimize => {
                if let Some(id) = self.main_window {
                    return window::minimize(id, true);
                }
            }

            Message::WindowToggleMaximize => {
                if let Some(id) = self.main_window {
                    return window::toggle_maximize(id);
                }
            }

            // ── 非同期ロード完了（Pf1/Pf2）──
            Message::DirLoaded(pane, dir, entries) => {
                if let Some(tp) = self.panes.get_mut(pane) {
                    let state = tp.active_mut();
                    if state.current_dir == dir {
                        state.set_entries(entries);
                    }
                }
                if pane == self.active_pane {
                    let drive = dir.components().next()
                        .map(|c| c.as_os_str().to_string_lossy().to_string());
                    if let Some(drive_str) = drive {
                        let task = Task::perform(
                            async move { fetch_disk_info(&drive_str) },
                            |r| match r {
                                Some((free, total)) => Message::DiskInfoLoaded(free, total),
                                None => Message::DiskInfoLoaded(0, 0),
                            },
                        );
                        return Task::batch([self.scroll_to_selected(), task]);
                    }
                    return self.scroll_to_selected();
                }
            }
            Message::DiskInfoLoaded(free, total) => {
                if total > 0 {
                    self.disk_info = Some((free, total));
                }
            }
            Message::GitLoaded(active_git, other_git) => {
                self.git_info = active_git;
                self.other_git_info = other_git;
            }

        }
        Task::none()
    }
}  // impl App

pub(crate) fn on_key(key: Key, modifiers: Modifiers, app: &App) -> Option<Message> {
    // コピー・移動中はキー操作を受け付けない
    if app.progress_label.is_some() {
        return None;
    }

    // コンテキストメニューが開いている場合: Esc のみ処理
    if app.context_menu.is_some() {
        return match key {
            Key::Named(Named::Escape) => Some(Message::ContextMenuClose),
            _ => None,
        };
    }

    // インラインリネーム中: Esc でキャンセル、Enter は text_input の on_submit で処理
    if app.inline_rename.is_some() {
        return match key {
            Key::Named(Named::Escape) => Some(Message::FileOpDialogClose),
            _ => None,
        };
    }

    // アドレスバー編集中: Enter/Esc/↓↑/Tab のみ処理（他はtext_inputが受け取る）
    if app.address_editing.is_some() {
        return match key {
            Key::Named(Named::Enter) => {
                if !app.address_completions.is_empty() {
                    Some(Message::AddressBarCompletionAccept)
                } else {
                    Some(Message::AddressBarConfirm)
                }
            }
            Key::Named(Named::Escape) => {
                if app.address_completions.is_empty() {
                    Some(Message::AddressBarCancel)
                } else {
                    Some(Message::AddressBarCancel)
                }
            }
            Key::Named(Named::ArrowDown) => Some(Message::AddressBarCompletionNext),
            Key::Named(Named::ArrowUp) => Some(Message::AddressBarCompletionPrev),
            Key::Named(Named::Tab) => Some(Message::AddressBarCompletionAccept),
            _ => None,
        };
    }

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

    // 最近使ったディレクトリが開いている場合
    if app.recent_open {
        let len = app.recent_entries.len();
        return match &key {
            Key::Named(Named::Escape) => Some(Message::RecentClose),
            Key::Named(Named::Enter) => Some(Message::RecentConfirm),
            Key::Named(Named::ArrowUp) => Some(Message::RecentResultSelect(
                app.recent_selected.saturating_sub(1),
            )),
            Key::Named(Named::ArrowDown) => Some(Message::RecentResultSelect(
                (app.recent_selected + 1).min(len.saturating_sub(1)),
            )),
            _ => None,
        };
    }

    // プレビューが開いている場合: Esc / P で閉じる
    if app.preview.is_some() {
        return match &key {
            Key::Named(Named::Escape) => Some(Message::FilePreviewClose),
            Key::Character(c) if c == "p" => Some(Message::FilePreviewClose),
            _ => None,
        };
    }

    // タイプ・アヘッドモード中: 文字入力でジャンプ、↑↓/Enter/BSは通常動作、Esc/F9で終了
    if app.typeahead_open {
        match &key {
            Key::Named(Named::Escape) => return Some(Message::TypeAheadClose),
            Key::Named(Named::F9) => return Some(Message::TypeAheadClose),
            Key::Named(Named::Backspace) if !modifiers.control() && !modifiers.alt() => {
                return Some(Message::TypeAheadBackspace);
            }
            // ↑↓/Enter/BS はモードを抜けずに通常処理へフォールスルー
            Key::Named(Named::ArrowUp | Named::ArrowDown | Named::Enter) => {}
            Key::Named(Named::Backspace) => {}
            Key::Character(c) if !modifiers.control() && !modifiers.alt() => {
                return Some(Message::TypeAhead(c.to_string()));
            }
            _ => {}
        }
    }

    // ダイアログが開いている場合: Esc / Enter のみ処理
    if dialog.is_some() {
        return match &key {
            Key::Named(Named::Escape) => Some(Message::FileOpDialogClose),
            Key::Named(Named::Enter) => match dialog {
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
        Key::Named(Named::F12) => Some(Message::ToggleSinglePane),
        Key::Character(ref c) if c == "r" && modifiers.control() => Some(Message::Refresh),
        Key::Character(ref c) if c == "f" && modifiers.control() => Some(Message::SearchOpen),
        Key::Character(ref c) if c == "j" && modifiers.control() => Some(Message::JumpBarOpen),
        Key::Character(ref c) if c == "d" && modifiers.control() => Some(Message::DriveMenuOpen),
        Key::Character(ref c) if c == "l" && modifiers.control() => Some(Message::PathInputOpen),
        Key::Character(ref c) if c == "/" => Some(Message::FilterOpen),
        Key::Character(ref c) if c == "?" => Some(Message::HelpOpen),
        Key::Character(ref c) if c == "p" => Some(Message::FilePreviewOpen),
        Key::Character(ref c) if c == "e" && modifiers.control() => Some(Message::RecentOpen),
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
        Key::Character(ref c) if c == "b" && modifiers.control() => Some(Message::BookmarkToggle),
        Key::Named(Named::F9) => Some(Message::TypeAheadOpen),
        Key::Character(ref c) if c == "m" && modifiers.control() => Some(Message::PaneMirror),
        Key::Character(ref c) if c == "n" && modifiers.control() => {
            Some(Message::NewTab(app.active_pane))
        }
        Key::Character(ref c) if c == "w" && modifiers.control() => {
            Some(Message::CloseTab(app.active_pane))
        }
        Key::Named(Named::Tab) if modifiers.control() && modifiers.shift() => Some(Message::PrevTab),
        Key::Named(Named::Tab) if modifiers.control() => Some(Message::NextTab),
        _ => None,
    }
}

fn fetch_disk_info(drive: &str) -> Option<(u64, u64)> {
    let letter = drive.trim_end_matches([':', '\\', '/']);
    let script = format!(
        "$d=[System.IO.DriveInfo]::new('{}');\"$($d.AvailableFreeSpace),$($d.TotalSize)\"",
        letter
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let s = s.trim();
    let mut parts = s.split(',');
    let free: u64 = parts.next()?.trim().parse().ok()?;
    let total: u64 = parts.next()?.trim().parse().ok()?;
    Some((free, total))
}

/// アドレスバー入力に基づいてサブディレクトリ候補を列挙する
pub(crate) fn list_address_completions(input: &str) -> Vec<String> {
    if input.is_empty() {
        return vec![];
    }
    let input_path = PathBuf::from(input);
    let (dir, prefix) = if input.ends_with('\\') || input.ends_with('/') {
        (input_path, String::new())
    } else {
        let prefix = input_path.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let parent = input_path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or(input_path.clone());
        (parent, prefix)
    };

    let Ok(rd) = std::fs::read_dir(&dir) else { return vec![]; };
    let mut results: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            if prefix.is_empty() {
                true
            } else {
                e.file_name().to_string_lossy().to_lowercase().starts_with(&prefix)
            }
        })
        .map(|e| {
            let mut p = e.path().to_string_lossy().into_owned();
            p.push('\\');
            p
        })
        .collect();
    results.sort();
    results.truncate(12);
    results
}
