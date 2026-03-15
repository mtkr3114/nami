use std::path::{Path, PathBuf};

use iced::{
    widget::{button, column, container, row, scrollable, text},
    Background, Color, Element, Length,
};

use crate::config;
use crate::message::Message;

struct SidebarItem {
    label: String,
    icon: &'static str,
    path: Option<PathBuf>,
}

fn sidebar_items() -> Vec<SidebarItem> {
    vec![
        SidebarItem { label: "ホーム".into(),       icon: "●", path: dirs::home_dir() },
        SidebarItem { label: "デスクトップ".into(), icon: "■", path: dirs::desktop_dir() },
        SidebarItem { label: "ダウンロード".into(), icon: "↓", path: dirs::download_dir() },
        SidebarItem { label: "ドキュメント".into(), icon: "≡", path: dirs::document_dir() },
        SidebarItem { label: "ピクチャ".into(),     icon: "□", path: dirs::picture_dir() },
        SidebarItem { label: "ミュージック".into(), icon: "♪", path: dirs::audio_dir() },
        SidebarItem { label: "ビデオ".into(),       icon: "▷", path: dirs::video_dir() },
    ]
}

fn drive_items() -> Vec<SidebarItem> {
    ('A'..='Z')
        .filter_map(|c| {
            let p = PathBuf::from(format!("{}:\\", c));
            if p.exists() {
                Some(SidebarItem {
                    label: format!("{}:", c),
                    icon: "◆",
                    path: Some(p),
                })
            } else {
                None
            }
        })
        .collect()
}

pub fn view<'a>(active_dir: Option<&'a Path>, bookmarks: &'a [PathBuf]) -> Element<'a, Message> {
    let section_label = |s: &'static str| -> Element<'_, Message> {
        container(text(s).size(10).color(Color::from_rgb(0.45, 0.45, 0.55)))
            .padding(iced::Padding { top: 6.0, right: 8.0, bottom: 2.0, left: 8.0 })
            .into()
    };

    let make_btn = |item: SidebarItem| -> Element<'_, Message> {
        let is_active = item.path.as_ref().zip(active_dir).map(|(p, a)| p.as_path() == a).unwrap_or(false);
        let bg = if is_active {
            Color::from_rgb(0.15, 0.25, 0.5)
        } else {
            Color::TRANSPARENT
        };
        let text_color = if is_active {
            Color::from_rgb(0.85, 0.92, 1.0)
        } else {
            Color::from_rgb(0.75, 0.75, 0.85)
        };
        let label = format!("{} {}", item.icon, item.label);
        match item.path {
            Some(path) => button(text(label).size(13).color(text_color))
                .on_press(Message::SidebarNavigate(path))
                .width(Length::Fill)
                .padding([4, 10])
                .style(move |_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(bg)),
                    border: iced::Border::default(),
                    ..Default::default()
                })
                .into(),
            None => container(text(label).size(13).color(Color::from_rgb(0.4, 0.4, 0.4)))
                .padding([4, 10])
                .into(),
        }
    };

    let mut items: Vec<Element<Message>> = vec![section_label("よく使う場所")];
    for item in sidebar_items() {
        items.push(make_btn(item));
    }

    if !bookmarks.is_empty() {
        items.push(section_label("ブックマーク"));
        for path in bookmarks {
            let label = path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned());
            let is_active = active_dir.map(|a| a == path.as_path()).unwrap_or(false);
            let bg = if is_active { Color::from_rgb(0.15, 0.25, 0.5) } else { Color::TRANSPARENT };
            let text_color = if is_active { Color::from_rgb(0.85, 0.92, 1.0) } else { Color::from_rgb(0.75, 0.75, 0.85) };
            let nav_path = path.clone();
            let rm_path = path.clone();
            let nav_btn = button(text(format!("◆ {}", label)).size(13).color(text_color))
                .on_press(Message::SidebarNavigate(nav_path))
                .width(Length::Fill)
                .padding([4, 6])
                .style(move |_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(bg)),
                    border: iced::Border::default(),
                    ..Default::default()
                });
            let rm_btn = button(text("×").size(12).color(Color::from_rgb(0.5, 0.5, 0.6)))
                .on_press(Message::BookmarkRemove(rm_path))
                .padding([4, 4])
                .style(|_t, status| iced::widget::button::Style {
                    background: Some(Background::Color(
                        if matches!(status, iced::widget::button::Status::Hovered) {
                            Color::from_rgb(0.35, 0.12, 0.12)
                        } else {
                            Color::TRANSPARENT
                        }
                    )),
                    border: iced::Border::default(),
                    ..Default::default()
                });
            items.push(row![nav_btn, rm_btn].into());
        }
    }

    items.push(section_label("ドライブ"));
    for item in drive_items() {
        items.push(make_btn(item));
    }

    let content = scrollable(column(items).width(Length::Fill).spacing(1))
        .height(Length::Fill);

    container(content)
        .width(config::SIDEBAR_WIDTH)
        .height(Length::Fill)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.07, 0.07, 0.12))),
            border: iced::Border {
                color: Color::from_rgb(0.18, 0.18, 0.28),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}
