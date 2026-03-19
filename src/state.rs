use std::{
    path::PathBuf,
    time::Instant,
};

use iced::{widget::pane_grid, window, Point, Size, Task};

use crate::bookmark::BookmarkDb;
use crate::fs::ops::SearchResult;
use crate::git::status::GitInfo;
use crate::jump::db::{JumpDb, JumpEntry};
use crate::message::Message;
use crate::session::store::{self as session, Session};
use crate::ui::{drive_menu, pane::TabPane};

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
    pub panes: pane_grid::State<TabPane>,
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
    pub bookmarks: BookmarkDb,
    pub clipboard: Option<ClipboardOp>,
    pub window_size: (f32, f32),
    pub last_error: Option<String>,
    pub progress_label: Option<String>,
    pub cursor_pos: Point,
    /// メインウィンドウの ID（daemon 起動時に window::open で取得）
    pub main_window: Option<window::Id>,
    /// 右クリックコンテキストメニューポップアップウィンドウの ID
    pub context_menu_window: Option<window::Id>,
    /// 右クリックメニュー: (ペイン, ファイルindex)
    pub context_menu: Option<(pane_grid::Pane, Option<usize>)>,
    /// インラインリネーム: (ペイン, エントリindex, 元のパス, 現在の入力値)
    pub inline_rename: Option<(pane_grid::Pane, usize, PathBuf, String)>,
    /// テキストプレビュー: (ファイル名, 内容)
    pub preview: Option<(String, String)>,
    /// 最近使ったディレクトリ (Ctrl+E)
    pub recent_open: bool,
    pub recent_selected: usize,
    pub recent_entries: Vec<String>,  // RecentOpen 時に一度だけ計算してキャッシュ
    /// シングル/デュアルペイン切り替え
    pub single_pane: bool,
    /// タイプ・アヘッド選択
    pub typeahead_open: bool,
    pub typeahead_buf: String,
    /// ディスク空き容量 (free, total)
    pub disk_info: Option<(u64, u64)>,
    /// アドレスバー編集中のペインと入力値
    pub address_editing: Option<pane_grid::Pane>,
    pub address_value: String,
    /// アドレスバー補完候補
    pub address_completions: Vec<String>,
    pub address_completion_selected: usize,
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\"));
        let saved = session::load();
        let (left_dir, right_dir, win_w, win_h) = saved
            .as_ref()
            .map(|s| (s.left_dir.clone(), s.right_dir.clone(), s.window_width, s.window_height))
            .unwrap_or_else(|| (home.clone(), home, 1280.0, 800.0));

        let left_tab_pane = if let Some(s) = &saved {
            if s.left_tabs.len() > 1 {
                let mut tp = TabPane::new(s.left_tabs[0].clone());
                for dir in s.left_tabs.iter().skip(1) {
                    tp.new_tab(dir.clone());
                }
                tp.switch_tab(s.left_active_tab);
                tp
            } else {
                TabPane::new(left_dir)
            }
        } else {
            TabPane::new(left_dir)
        };

        let right_tab_pane = if let Some(s) = &saved {
            if s.right_tabs.len() > 1 {
                let mut tp = TabPane::new(s.right_tabs[0].clone());
                for dir in s.right_tabs.iter().skip(1) {
                    tp.new_tab(dir.clone());
                }
                tp.switch_tab(s.right_active_tab);
                tp
            } else {
                TabPane::new(right_dir)
            }
        } else {
            TabPane::new(right_dir)
        };

        let (mut panes, left_pane) = pane_grid::State::new(left_tab_pane);
        let _right = panes
            .split(pane_grid::Axis::Vertical, left_pane, right_tab_pane)
            .map(|(p, _)| p);

        let jump_db = JumpDb::load();
        let bookmarks = BookmarkDb::load();
        let available_drives = drive_menu::list_drives();

        // daemon モード: メインウィンドウを自分で開く
        let size = Size { width: win_w, height: win_h };
        let icon = iced::window::icon::from_file_data(
            include_bytes!("../nami.ico"),
            None,
        ).ok();
        let (main_window_id, open_task) = window::open(window::Settings {
            size,
            exit_on_close_request: false,
            decorations: false,
            icon,
            ..Default::default()
        });

        let app = Self {
            panes,
            active_pane: left_pane,
            last_click: None,
            jump_open: false,
            jump_query: String::new(),
            jump_results: vec![],
            jump_selected: 0,
            jump_db,
            bookmarks,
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
            cursor_pos: Point::ORIGIN,
            main_window: Some(main_window_id),
            context_menu_window: None,
            context_menu: None,
            inline_rename: None,
            preview: None,
            recent_open: false,
            recent_selected: 0,
            recent_entries: Vec::new(),
            single_pane: false,
            typeahead_open: false,
            typeahead_buf: String::new(),
            disk_info: None,
            address_editing: None,
            address_value: String::new(),
            address_completions: Vec::new(),
            address_completion_selected: 0,
        };
        let init_task = Task::batch([
            open_task.map(|_| Message::MainWindowOpened),
            app.load_git_task(),
        ]);
        (app, init_task)
    }

    pub fn save_session(&self) {
        let pane_list: Vec<&TabPane> = self.panes.iter().map(|(_, tp)| tp).collect();
        let (w, h) = self.window_size;
        let (left_tp, right_tp) = match pane_list.as_slice() {
            [l, r, ..] => (*l, *r),
            [l] => (*l, *l),
            [] => return,
        };
        let left_tabs: Vec<PathBuf> = left_tp.tabs.iter().map(|s| s.current_dir.clone()).collect();
        let right_tabs: Vec<PathBuf> = right_tp.tabs.iter().map(|s| s.current_dir.clone()).collect();
        let mut session = Session::new(
            left_tp.active().current_dir.clone(),
            right_tp.active().current_dir.clone(),
        );
        session.left_tabs = left_tabs;
        session.left_active_tab = left_tp.active_tab;
        session.right_tabs = right_tabs;
        session.right_active_tab = right_tp.active_tab;
        session::save(&session.with_size(w, h));
    }

    pub(crate) fn close_overlays(&mut self) {
        self.context_menu = None;
        self.inline_rename = None;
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
        self.preview = None;
        self.recent_open = false;
        self.recent_selected = 0;
        self.recent_entries.clear();
        self.address_editing = None;
        self.address_value.clear();
        self.address_completions.clear();
        self.address_completion_selected = 0;
    }

    pub(crate) fn set_error(&mut self, msg: impl Into<String>) {
        self.last_error = Some(msg.into());
    }

    pub(crate) fn clear_error(&mut self) {
        self.last_error = None;
    }
}
