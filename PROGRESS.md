# shizen 開発進捗

## 機能要件
- [x] 計画策定
- [x] Phase 1: スケルトン + 基本2ペイン表示
- [x] Phase 2: ファイル操作 + セッション
- [x] Phase 3: Jumpバー（z相当）
- [x] Phase 4: Git統合
- [x] Phase 5: ファイル監視準備 + 仕上げ

## Phase 1: スケルトン + 基本2ペイン表示 ✅
- [x] Cargo.toml セットアップ（iced 0.13 / git2 / notify / serde / dirs）
- [x] main.rs / app.rs 骨格（Iced Application）
- [x] PaneGrid 2ペインレイアウト（左右分割）
- [x] ファイルリスト描画（ディレクトリ先頭・名前順ソート）
- [x] キーボードナビゲーション（↑↓/Enter/Backspace/Tab）

## Phase 2: ファイル操作 + セッション ✅
- [x] ディレクトリ移動（Enter/Backspace）
- [x] セッション保存・復元（serde_json: %APPDATA%/shizen/session.json）
- [x] 親ディレクトリへ戻る

## Phase 3: Jumpバー（z相当） ✅
- [x] Ctrl+J でJumpバー起動
- [x] frecencyスコアDB実装（訪問回数×時間減衰: 1h/1d/1w/older）
- [x] 訪問履歴の記録・ランキング表示（%APPDATA%/shizen/jump.json）
- [x] Esc で閉じる、↑↓で候補選択、Enter で移動

## Phase 4: Git統合 ✅
- [x] git2でリポジトリ自動検出（親ディレクトリを再帰探索）
- [x] ファイルリストにgitステータスバッジ（M/A/D/R/!/? 色分け）
- [x] ステータスバーにブランチ名表示

## Phase 5: ファイル監視準備 ✅
- [x] notify クレートで WatchState 実装（将来のIced非同期統合用）
- [x] Ctrl+R で手動リフレッシュ（両ペイン）
- [x] 自動リフレッシュ（Tick メッセージ）のスケルトン完備

## 備考
- iced::time::every が 0.13.1 で未公開のため、自動リフレッシュは Ctrl+R
- fs/watcher.rs は将来の非同期統合時に使用予定

## キーバインド
| キー | 動作 |
|---|---|
| ↑/↓ | ファイル選択移動 |
| Enter | ディレクトリ開く / ファイルを既定アプリで開く |
| Backspace | 親ディレクトリへ |
| Tab | アクティブペイン切り替え |
| Ctrl+J | Jumpバー起動 |
| Ctrl+R | 現在ディレクトリ更新 |
| Esc | Jumpバー閉じる |
