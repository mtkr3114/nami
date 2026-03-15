use iced::{
    widget::{button, column, container, text, Space},
    Background, Color, Element, Length,
};

use crate::message::Message;
use crate::state::App;

/// ポップアップウィンドウ全体として描画するコンテキストメニュー
pub fn view_popup(app: &App) -> Element<'_, Message> {
    let (pane, file_idx) = match app.context_menu {
        Some(v) => v,
        None => return Space::new(Length::Fill, Length::Fill).into(),
    };
    let has_file = file_idx.is_some();
    let has_clipboard = app.clipboard.is_some();
    let is_zip = file_idx
        .and_then(|i| app.panes.get(pane)?.entries.get(i))
        .map(|e| e.name.to_lowercase().ends_with(".zip"))
        .unwrap_or(false);

    let mut items: Vec<Element<Message>> = vec![];

    if has_file {
        items.push(menu_item("開く", Message::EnterSelected));
        items.push(menu_item("名前変更 (F2)", Message::FileOpRenameOpen));
        items.push(separator());
        items.push(menu_item("コピー (Ctrl+C)", Message::ClipboardCopy));
        items.push(menu_item("カット (Ctrl+X)", Message::ClipboardCut));
        if has_clipboard {
            items.push(menu_item("貼り付け (Ctrl+V)", Message::ClipboardPaste));
        }
        items.push(separator());
        items.push(menu_item("ゴミ箱へ送る (Del)", Message::TrashSelected));
        items.push(menu_item("完全削除 (F8)", Message::FileOpDeleteOpen));
        items.push(separator());
        items.push(menu_item("プロパティ (Alt+Enter)", Message::FilePropertiesOpen));
        items.push(separator());
        items.push(menu_item("zip圧縮", Message::ZipCompress));
        if is_zip {
            items.push(menu_item("zip解凍", Message::ZipExtract));
        }
    } else {
        // 背景右クリック
        items.push(menu_item("新規フォルダ (F7)", Message::FileOpNewFolderOpen));
        items.push(menu_item("新規ファイル (Shift+F7)", Message::FileOpNewFileOpen));
        if has_clipboard {
            items.push(separator());
            items.push(menu_item("貼り付け (Ctrl+V)", Message::ClipboardPaste));
        }
    }

    container(column(items).spacing(0))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([4, 0])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.13, 0.13, 0.18))),
            border: iced::Border {
                color: Color::from_rgb(0.35, 0.35, 0.5),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn menu_item(label: &str, msg: Message) -> Element<'_, Message> {
    button(
        text(label)
            .size(13)
            .color(Color::from_rgb(0.88, 0.88, 0.92)),
    )
    .on_press(msg)
    .width(Length::Fill)
    .padding([5, 14])
    .style(|_t, status| iced::widget::button::Style {
        background: Some(Background::Color(
            if matches!(status, iced::widget::button::Status::Hovered) {
                Color::from_rgb(0.2, 0.35, 0.65)
            } else {
                Color::TRANSPARENT
            },
        )),
        border: iced::Border::default(),
        ..Default::default()
    })
    .into()
}

fn separator<'a>() -> Element<'a, Message> {
    container(Space::with_height(1))
        .width(Length::Fill)
        .padding([0, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.28, 0.28, 0.38))),
            ..Default::default()
        })
        .into()
}
