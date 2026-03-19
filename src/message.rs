use std::path::PathBuf;

use iced::{
    keyboard::{Key, Modifiers},
    widget::pane_grid,
};

use crate::fs::entry::FileEntry;
use crate::git::status::GitInfo;
use crate::ui::pane::SortKey;

#[derive(Debug, Clone)]
pub enum Message {
    // キーボードナビゲーション
    MoveUp,
    MoveDown,
    EnterSelected,
    GoParent,
    Refresh,
    TabSwitch,

    // ペイン操作
    PaneClicked(pane_grid::Pane),
    PaneResized(pane_grid::ResizeEvent),

    // マウスでファイル選択（ダブルクリック検出込み）
    FileSelected(pane_grid::Pane, usize),

    // Jumpバー (Ctrl+J)
    JumpBarOpen,
    JumpBarClose,
    JumpQueryChanged(String),
    JumpResultSelect(usize),
    JumpConfirm,

    // ドライブメニュー (Ctrl+D)
    DriveMenuOpen,
    DriveMenuClose,
    DriveSelected(PathBuf),

    // サイドバーナビゲーション
    SidebarNavigate(PathBuf),

    // ファイル操作（F2/F5/F6/F7/F8）
    FileOpRenameOpen,
    FileOpRenameChanged(String),
    FileOpRenameConfirm,
    FileOpCopyToOther,
    FileOpMoveToOther,
    FileOpNewFolderOpen,
    FileOpNewFolderChanged(String),
    FileOpNewFolderConfirm,
    FileOpDialogClose,
    FileOpOverwriteConfirm,

    // パス直接入力 (Ctrl+L)
    PathInputOpen,
    PathInputClose,
    PathInputChanged(String),
    PathInputConfirm,

    // ファイルフィルタ (/)
    FilterOpen,
    FilterChanged(String),
    FilterClose,

    // ソート (Ctrl+S / Ctrl+Shift+S / 列ヘッダクリック)
    SortCycle,
    SortToggleDir,
    SortByColumn(pane_grid::Pane, SortKey),

    // 隠しファイル表示切り替え (Ctrl+H)
    ToggleHidden,

    // 履歴ナビゲーション (Alt+←/→)
    GoBack,
    GoForward,

    // ゴミ箱送付 (Delete)
    TrashSelected,

    // ヘルプ画面 (?)
    HelpOpen,
    HelpClose,

    // 再帰ファイル検索 (Ctrl+F)
    SearchOpen,
    SearchClose,
    SearchQueryChanged(String),
    SearchResultSelect(usize),
    SearchConfirm,

    // ファイルプロパティ (Alt+Enter)
    FilePropertiesOpen,

    // ターミナルをここで開く (Ctrl+T)
    OpenTerminal,

    // テキストプレビュー (P)
    FilePreviewOpen,
    FilePreviewClose,

    // zip 圧縮・解凍 (F10)
    ZipCompress,
    ZipExtract,
    ZipDone(Option<String>),

    // 最近使ったディレクトリ (Ctrl+E)
    RecentOpen,
    RecentClose,
    RecentResultSelect(usize),
    RecentConfirm,

    // ブックマーク (Ctrl+B)
    BookmarkToggle,
    BookmarkRemove(PathBuf),

    // 新規ファイル作成 (Shift+F7)
    FileOpNewFileOpen,
    FileOpNewFileChanged(String),
    FileOpNewFileConfirm,

    // 複数選択 (Space / Shift+↑↓ / Ctrl+A)
    MultiSelectToggle,
    MultiSelectRangeUp,
    MultiSelectRangeDown,
    MultiSelectAll,

    // クリップボード (Ctrl+C/X/V / Ctrl+Shift+C)
    ClipboardCopy,
    ClipboardCut,
    ClipboardPaste,
    CopyPathText,

    // ウィンドウリサイズ
    WindowResized(iced::window::Id, f32, f32),

    // 生キーイベント（subscriptionでstateを渡せないためupdateで振り分け）
    RawKeyPress(Key, Modifiers),

    // 非同期ロード完了
    DirLoaded(pane_grid::Pane, PathBuf, Vec<FileEntry>),
    GitLoaded(Option<GitInfo>, Option<GitInfo>),

    // コピー・移動の非同期完了（Pf3）
    CopyMoveDone(Option<String>),

    // 右クリックコンテキストメニュー（S4: マルチウィンドウポップアップ）
    CursorMoved(iced::window::Id, f32, f32),
    MousePressed(iced::window::Id),
    ContextMenuOpen(pane_grid::Pane, Option<usize>),
    ContextMenuGotPosition(Option<iced::Point>),  // window::get_position の結果
    ContextMenuWindowOpened,                       // no-op: window::open Task の完了
    ContextMenuClose,
    MainWindowOpened,  // no-op: 起動時の main window 開放完了
    AppQuit,
    TitleBarDrag,
    WindowMinimize,
    WindowToggleMaximize,
    ToggleSinglePane,
    PaneMirror,
    TypeAheadOpen,
    TypeAheadClose,
    TypeAhead(String),
    TypeAheadBackspace,

    // タブ操作 (F17)
    NewTab(pane_grid::Pane),
    CloseTab(pane_grid::Pane),
    SwitchTab(pane_grid::Pane, usize),
    NextTab,
    PrevTab,

    // アドレスバー (F18)
    AddressBarClick(pane_grid::Pane),
    AddressBarChanged(String),
    AddressBarConfirm,
    AddressBarCancel,
    AddressBarCompletionNext,
    AddressBarCompletionPrev,
    AddressBarCompletionAccept,
    AddressBarCompletionSelect(usize),

    // ディスク空き容量 (F16)
    DiskInfoLoaded(u64, u64),  // (free, total)
}
