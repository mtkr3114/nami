# nami — 開発リファレンス

GPU加速デュアルペインファイルエクスプローラー（Windows専用）。
Rust 2021 + Iced 0.13（wgpu / DirectX 12）で構築。

---

## ディレクトリ構造

```
src/
├── main.rs               # エントリポイント。初期ウィンドウサイズをセッションから取得
├── app.rs                # App構造体・update・view・subscription・キー処理
├── message.rs            # Message enum（全イベントの定義）
├── fs/
│   ├── mod.rs
│   ├── entry.rs          # FileEntry構造体・read_dir()・hidden判定
│   └── watch_sub.rs      # notify + tokio でファイル変更を Subscription に変換
├── git/
│   ├── mod.rs
│   └── status.rs         # GitInfo（ブランチ名・ファイルステータス）取得
├── jump/
│   ├── mod.rs
│   └── db.rs             # JumpDb（頻度学習ナビ）・%LOCALAPPDATA%\nami\jump.json
├── session/
│   ├── mod.rs
│   └── store.rs          # Session（左右dir・ウィンドウサイズ）・%LOCALAPPDATA%\nami\session.json
└── ui/
    ├── mod.rs
    ├── pane.rs           # PaneState・ナビゲーション・ソート・履歴・複数選択
    ├── file_list.rs      # ファイルリスト描画（サイズ・日付列・カット表示）
    ├── sidebar.rs        # 左サイドバー（よく使う場所・ドライブ一覧）
    ├── dialog.rs         # ファイル操作ダイアログ（Rename/Delete/NewFolder/NewFile）
    ├── status_bar.rs     # 下部ステータスバー（パス・git・ソート・ヒント）
    ├── jump_bar.rs       # Ctrl+J ジャンプバーオーバーレイ
    ├── path_input.rs     # Ctrl+L パス直接入力オーバーレイ
    ├── drive_menu.rs     # Ctrl+D ドライブ選択オーバーレイ
    └── filter_bar.rs     # / ファイルフィルタオーバーレイ
```

---

## 主要な型

### `App`（src/app.rs）

```rust
pub struct App {
    pub panes: pane_grid::State<PaneState>,  // 左右ペイン
    pub active_pane: pane_grid::Pane,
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
    pub dialog: Option<DialogState>,         // ファイル操作ダイアログ
    pub filter_open: bool,
    pub filter_value: String,
    pub clipboard: Option<ClipboardOp>,      // Copy/Cut
    pub window_size: (f32, f32),
}
```

### `DialogState`（src/app.rs）

```rust
pub enum DialogState {
    Delete { targets: Vec<PathBuf> },
    NewFolder { value: String },
    NewFile { value: String },
    OverwriteConfirm { srcs, dst_dir, conflict_names, mode },
}
```

### `PaneState`（src/ui/pane.rs）

```rust
pub struct PaneState {
    pub current_dir: PathBuf,
    pub entries: Vec<FileEntry>,
    pub selected: usize,
    pub scroll_key: String,
    pub sort_key: SortKey,
    pub sort_asc: bool,
    pub show_hidden: bool,
    pub history: Vec<PathBuf>,
    pub history_pos: usize,
    pub selected_indices: HashSet<usize>,  // 複数選択
    pub anchor: Option<usize>,             // Shift選択の起点
}
```

重要メソッド：
- `navigate_to(path)` — 履歴に追記してディレクトリ移動
- `go_back() / go_forward()` — 履歴ナビ
- `effective_paths()` — 複数選択があればそれ、なければカーソル位置を返す
- `refresh()` — 現在ディレクトリを再読み込み

### `FileEntry`（src/fs/entry.rs）

```rust
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}
```

### `ClipboardOp`（src/app.rs）

```rust
pub enum ClipboardOp {
    Copy(Vec<PathBuf>),
    Cut(Vec<PathBuf>),  // 貼り付け後クリア
}
```

---

## キーハンドリングの流れ

```
event_listener() → Message::RawKeyPress(key, modifiers)
    → App::update() → on_key() → 各 Message に変換
```

`on_key()`（src/app.rs 末尾）がオーバーレイ状態（jump/path_input/drive/dialog/filter）を
見て適切な Message を返す。ダイアログが開いているときは Esc のみ処理。

---

## Subscription

```rust
pub fn subscription(&self) -> Subscription<Message> {
    Subscription::batch([
        event::listen_with(event_listener),  // キー・ウィンドウイベント
        watch_sub::watch(dirs),              // ファイルシステム監視
    ])
}
```

`watch_sub::watch` は `notify::recommended_watcher` を `std::sync::mpsc` 経由で
Iced の async stream に橋渡しし、500ms デバウンス後に `Message::Refresh` を発行する。

---

## View の構成

```
column [
    row [sidebar(150px固定), pane_grid(残り幅)],
    // 以下はオーバーレイ（開いている場合のみ push）
    path_input?,
    drive_menu?,
    jump_bar?,
    filter_bar?,
    dialog?,
    status_bar,  // 常に最下部
]
```

オーバーレイは column の末尾に積まれ、CSS の z-index 相当を模倣している。

---

## フォントに関する注意

`Yu Gothic UI` フォントを使用。BMP 外の Unicode 記号（U+2B00以降）は表示されない。
使えるアイコン例：`● ■ □ ▶ ▷ ◆ ↓ ≡ ♪`（U+25A0〜U+25FF 周辺）

---

## データ永続化

| データ | パス |
|--------|------|
| セッション（左右dir・ウィンドウサイズ） | `%LOCALAPPDATA%\nami\session.json` |
| ジャンプDB（頻度学習） | `%LOCALAPPDATA%\nami\jump.json` |

---

## 依存クレート

| クレート | 用途 |
|---------|------|
| `iced 0.13` (features: advanced) | UI フレームワーク（wgpu/DirectX12） |
| `notify 6` | ファイルシステム監視 |
| `git2 0.19` | Git ブランチ・ファイルステータス取得 |
| `dirs 5` | ホーム・デスクトップ等の標準ディレクトリ取得 |
| `trash 3` | ゴミ箱送付（Delete キー） |
| `arboard 3` | OS クリップボード（Ctrl+Shift+C でパスをテキストコピー） |
| `tokio 1` (features: time) | watch_sub の非同期ループ用 |
| `serde / serde_json` | セッション・ジャンプDB の JSON 永続化 |

---

## 実装済み機能一覧

- デュアルペイン（リサイズ可能）
- キーボードナビゲーション（↑↓/Enter/BS/Tab/Alt+←→）
- マウスクリック + ダブルクリックでファイルを開く
- 頻度学習ジャンプ（Ctrl+J）
- パス直接入力（Ctrl+L）
- ドライブ選択（Ctrl+D）
- ファイルフィルタ（/）
- ソート切り替え（Ctrl+S / Ctrl+Shift+S）
- 隠しファイル表示切り替え（Ctrl+H）
- 履歴ナビ（Alt+←/→）
- Git 統合（ブランチ名・ファイルステータス M/A/D/?）
- 自動リフレッシュ（notify ウォッチャー）
- セッション復元（ディレクトリ・ウィンドウサイズ）
- 複数選択（Space/Shift+↑↓/Ctrl+A）
- 内部クリップボード（Ctrl+C/X/V）・クロスドライブ対応
- パステキストコピー（Ctrl+Shift+C）
- ゴミ箱送付（Delete）
- 完全削除（F8 + 確認ダイアログ）
- ファイル操作（F2:リネーム/F5:コピー/F6:移動/F7:新規フォルダ/Shift+F7:新規ファイル）
- ターミナルをここで開く（Ctrl+T、Windows Terminal 優先・PowerShell フォールバック）
- ファイルサイズ・更新日時表示（ファイルリスト右端）
- サイドバー（よく使う場所・ドライブ一覧）

---

## 新機能を追加する手順

1. **`src/message.rs`** に `Message` variant を追加
2. **`src/app.rs`** の `on_key()` にキーバインドを追加
3. **`src/app.rs`** の `update()` に `Message::XXX => { ... }` ハンドラを追加
4. 必要なら **`src/ui/`** に描画コードを追加し、`view()` に組み込む

新しいオーバーレイを作る場合は既存の `path_input.rs` や `dialog.rs` を参考にする。
`close_overlays()` に新しい状態のリセットも追記すること。

---

## 開発プロセス — 課題管理（厳守）

課題・バグ・改善案は必ず **`.local/ISSUES.md`** で管理する。
このファイルは `.gitignore` により追跡されない（ローカル専用）。

### 起票ルール

- バグ・UX問題・構造的問題・新機能・パフォーマンス改善のいずれかに分類して記載する
- 各項目には ID（B/U/S/F/Pf/P + 連番）・ステータス・タイトル・深刻さ/優先度・概要を含める
- **新しい問題を発見したときは、作業を始める前に必ず起票すること**

### ステータス管理ルール

- `[ ]` 未着手 / `[~]` 進行中 / `[x]` 完了
- 実装が完了したら **必ずその場で** ステータスを `[x]` に更新し、完了済みテーブルに移動する
- 完了済みテーブルには完了日（YYYY-MM-DD）と実装内容の要約を記載する
- **作業完了後に ISSUES.md を更新しないまま次の作業に進むことは禁止**
