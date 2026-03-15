use std::path::PathBuf;

use futures::channel::oneshot;
use iced::{stream, Subscription};
use iced::futures::SinkExt;
use notify::Watcher;

use crate::config;
use crate::message::Message;

/// 指定ディレクトリを監視し、変更があれば Message::Refresh を発行する Subscription。
/// dirs が変わると ID が変わり Iced が自動的に Subscription を再起動する。
pub fn watch(dirs: Vec<PathBuf>) -> Subscription<Message> {
    let id = dirs
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("|");

    Subscription::run_with_id(
        id,
        stream::channel(32, |mut output| async move {
            let (tx, rx) = std::sync::mpsc::channel::<()>();

            let mut watcher = match notify::recommended_watcher(
                move |ev: notify::Result<notify::Event>| {
                    if ev.is_ok() {
                        let _ = tx.send(());
                    }
                },
            ) {
                Ok(w) => w,
                Err(_) => return,
            };

            for dir in &dirs {
                let _ = watcher.watch(dir, notify::RecursiveMode::NonRecursive);
            }

            let mut pending = false;
            loop {
                // バッファに溜まったイベントをすべて消費
                while rx.try_recv().is_ok() {
                    pending = true;
                }

                if pending {
                    let _ = output.send(Message::Refresh).await;
                    pending = false;
                    // デバウンス: 待機してから次のイベントを拾う
                    let (tx, rx) = oneshot::channel::<()>();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(config::WATCH_DEBOUNCE_MS));
                        let _ = tx.send(());
                    });
                    let _ = rx.await;
                } else {
                    let (tx, rx) = oneshot::channel::<()>();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        let _ = tx.send(());
                    });
                    let _ = rx.await;
                }
            }
        }),
    )
}
