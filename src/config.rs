/// ダブルクリック判定の時間閾値（ミリ秒）
pub const DOUBLE_CLICK_MS: u128 = 400;

/// ファイルシステム監視のデバウンス時間（ミリ秒）
pub const WATCH_DEBOUNCE_MS: u64 = 500;

/// テキストプレビューの最大読み込みバイト数
pub const PREVIEW_MAX_BYTES: usize = 4096;

/// ジャンプDBの最大エントリ数
pub const JUMP_MAX_ENTRIES: usize = 1000;

/// ジャンプのクエリ結果表示件数上限
pub const JUMP_QUERY_LIMIT: usize = 10;

/// 最近使ったディレクトリの表示件数上限
pub const RECENT_LIMIT: usize = 15;

/// サイドバーの幅（ピクセル）
pub const SIDEBAR_WIDTH: f32 = 150.0;

/// 右クリックコンテキストメニューの幅（ピクセル）
pub const CONTEXT_MENU_WIDTH: f32 = 210.0;

/// カスタムタイトルバーの高さ（ピクセル）
pub const TITLE_BAR_HEIGHT: f32 = 32.0;
