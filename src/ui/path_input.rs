use iced::{
    widget::{container, text_input},
    Background, Color, Element,
};

use crate::message::Message;

pub fn view(value: &str) -> Element<'_, Message> {
    let input = text_input("パスを入力... (Enter:移動  Esc:閉じる  例: C:\\Users)", value)
        .id("path-input")
        .on_input(Message::PathInputChanged)
        .on_submit(Message::PathInputConfirm)
        .padding(8)
        .size(14);

    container(input)
        .width(iced::Length::Fill)
        .padding([4, 8])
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
