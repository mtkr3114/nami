use std::path::PathBuf;

use iced::{
    widget::{button, container, row, text},
    Background, Color, Element, Length,
};

use crate::message::Message;

/// A: ~ Z: を試して存在するドライブを列挙
pub fn list_drives() -> Vec<PathBuf> {
    ('A'..='Z')
        .map(|c| PathBuf::from(format!("{}:\\", c)))
        .filter(|p| p.exists())
        .collect()
}

pub fn view(drives: &[PathBuf]) -> Element<'_, Message> {
    let buttons: Vec<Element<Message>> = drives
        .iter()
        .map(|drive| {
            let label = drive.to_string_lossy().into_owned();
            button(text(label.clone()).size(13))
                .on_press(Message::DriveSelected(drive.clone()))
                .padding([4, 10])
                .style(|_theme, _status| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.18, 0.18, 0.28))),
                    border: iced::Border {
                        color: Color::from_rgb(0.35, 0.35, 0.55),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    text_color: Color::from_rgb(0.85, 0.85, 1.0),
                    ..Default::default()
                })
                .into()
        })
        .collect();

    let close_btn = button(text("✕").size(12).color(Color::from_rgb(0.6, 0.6, 0.6)))
        .on_press(Message::DriveMenuClose)
        .padding([4, 8])
        .style(|_theme, _status| iced::widget::button::Style {
            background: None,
            ..Default::default()
        });

    let mut all: Vec<Element<Message>> = buttons;
    all.push(close_btn.into());

    container(row(all).spacing(6).width(Length::Fill))
        .width(Length::Fill)
        .padding([4, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.1, 0.1, 0.18))),
            border: iced::Border {
                color: Color::from_rgb(0.3, 0.3, 0.5),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}
