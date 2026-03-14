#![allow(dead_code)] // Phase 5: Iced非同期統合時に使用予定

use std::{
    path::PathBuf,
    sync::mpsc,
    time::Duration,
};

use notify::{
    recommended_watcher, Event, EventKind, RecursiveMode, Result as NotifyResult, Watcher,
};

/// ディレクトリ変更を監視して変更パスを送信するチャネルを返す
pub fn watch_dir(path: PathBuf) -> Option<(mpsc::Receiver<PathBuf>, Box<dyn Watcher + Send>)> {
    let (tx, rx) = mpsc::channel();

    let mut watcher = recommended_watcher(move |res: NotifyResult<Event>| {
        if let Ok(event) = res {
            let is_fs_change = matches!(
                event.kind,
                EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(_)
            );
            if is_fs_change {
                if let Some(p) = event.paths.first() {
                    if let Some(parent) = p.parent() {
                        let _ = tx.send(parent.to_path_buf());
                    }
                }
            }
        }
    })
    .ok()?;

    watcher
        .watch(&path, RecursiveMode::NonRecursive)
        .ok()?;

    Some((rx, Box::new(watcher)))
}

/// Icedのsubscriptionから使いやすいよう、非同期チャンネル経由でイベントを流す
/// （notify は同期API なので mpsc + polling で橋渡し）
pub struct WatchState {
    pub watched_path: PathBuf,
    pub rx: mpsc::Receiver<PathBuf>,
    pub _watcher: Box<dyn Watcher + Send>,
}

impl WatchState {
    pub fn new(path: PathBuf) -> Option<Self> {
        let (rx, watcher) = watch_dir(path.clone())?;
        Some(Self { watched_path: path, rx, _watcher: watcher })
    }

    /// 変更が来ていれば true を返す（non-blocking）
    pub fn poll(&self) -> bool {
        self.rx.recv_timeout(Duration::from_millis(0)).is_ok()
    }
}
