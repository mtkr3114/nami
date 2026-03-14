use iced::{
    widget::{button, column, container, row, text, text_input},
    Background, Color, Element, Length,
};

use crate::app::DialogState;
use crate::message::Message;

pub fn view(state: &DialogState) -> Element<'_, Message> {
    let content: Element<Message> = match state {
        DialogState::Rename { value, .. } => {
            let input = text_input("新しい名前...", value)
                .id("dialog-input")
                .on_input(Message::FileOpRenameChanged)
                .on_submit(Message::FileOpRenameConfirm)
                .padding(8)
                .size(14);
            column![
                text("名前の変更").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                input,
                hint_text("Enter:確定  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }

        DialogState::Delete { target } => {
            let name = target.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| target.to_string_lossy().into_owned());
            let msg = format!("\"{}\" を削除しますか？", name);
            let confirm_btn = button(text("削除").size(13).color(Color::from_rgb(1.0, 0.4, 0.4)))
                .on_press(Message::FileOpDeleteConfirm)
                .padding([4, 14])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.35, 0.1, 0.1))),
                    border: iced::Border {
                        color: Color::from_rgb(0.7, 0.2, 0.2),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            let cancel_btn = button(text("キャンセル").size(13).color(Color::from_rgb(0.7, 0.7, 0.7)))
                .on_press(Message::FileOpDialogClose)
                .padding([4, 14])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.2, 0.2, 0.25))),
                    border: iced::Border {
                        color: Color::from_rgb(0.4, 0.4, 0.5),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            column![
                text(msg).size(13).color(Color::from_rgb(1.0, 0.75, 0.75)),
                row![confirm_btn, cancel_btn].spacing(10),
                hint_text("Enter:削除  Esc:キャンセル"),
            ]
            .spacing(8)
            .into()
        }

        DialogState::NewFolder { value } => {
            let input = text_input("フォルダ名...", value)
                .id("dialog-input")
                .on_input(Message::FileOpNewFolderChanged)
                .on_submit(Message::FileOpNewFolderConfirm)
                .padding(8)
                .size(14);
            column![
                text("新規フォルダ").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                input,
                hint_text("Enter:作成  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }

        DialogState::NewFile { value } => {
            let input = text_input("ファイル名...", value)
                .id("dialog-input")
                .on_input(Message::FileOpNewFileChanged)
                .on_submit(Message::FileOpNewFileConfirm)
                .padding(8)
                .size(14);
            column![
                text("新規ファイル").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                input,
                hint_text("Enter:作成  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }
    };

    container(content)
        .width(Length::Fill)
        .padding([6, 12])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.08, 0.1, 0.18))),
            border: iced::Border {
                color: Color::from_rgb(0.4, 0.5, 0.9),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn hint_text(s: &str) -> iced::widget::Text<'_> {
    text(s).size(11).color(Color::from_rgb(0.45, 0.45, 0.55))
}
