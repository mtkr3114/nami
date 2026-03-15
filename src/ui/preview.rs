use iced::{
    widget::{column, container, scrollable, text},
    Background, Color, Element, Length,
};

use crate::message::Message;

pub fn view<'a>(filename: &'a str, content: &'a str) -> Element<'a, Message> {
    let header = text(format!("プレビュー: {}", filename))
        .size(13)
        .color(Color::from_rgb(0.7, 0.85, 1.0));

    let body = text(content)
        .size(13)
        .color(Color::from_rgb(0.88, 0.88, 0.88))
        .font(iced::Font::MONOSPACE);

    let hint = text("Esc / P:閉じる")
        .size(11)
        .color(Color::from_rgb(0.4, 0.4, 0.5));

    container(
        column![
            header,
            scrollable(
                container(body)
                    .width(Length::Fill)
                    .padding([4, 0])
            )
            .height(Length::Fixed(400.0))
            .width(Length::Fill),
            hint,
        ]
        .spacing(6)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([8, 14])
    .style(|_theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.06, 0.08, 0.14))),
        border: iced::Border {
            color: Color::from_rgb(0.4, 0.5, 0.9),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}
