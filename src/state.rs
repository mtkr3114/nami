use std::{
    path::PathBuf,
    time::{Instant, SystemTime},
};

use iced::{widget::pane_grid, Task};

use crate::fs::ops::SearchResult;
use crate::git::status::GitInfo;
use crate::jump::db::{JumpDb, JumpEntry};
use crate::message::Message;
use crate::session::store::{self as session, Session};
use crate::ui::{drive_menu, pane::PaneState};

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
    pub last_click: Option<(pane_grid::Pane, usize, Instant)>,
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
    pub progress_label: Option<String>,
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
            progress_label: None,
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

    pub(crate) fn close_overlays(&mut self) {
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

    pub(crate) fn set_error(&mut self, msg: impl Into<String>) {
        self.last_error = Some(msg.into());
    }

    pub(crate) fn clear_error(&mut self) {
        self.last_error = None;
    }
}
