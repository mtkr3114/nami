use iced::{
    widget::{container, row, text, text_input},
    Background, Color, Element, Length,
};

use crate::message::Message;

pub fn view(value: &str) -> Element<'_, Message> {
    let label = text("/ ").size(14).color(Color::from_rgb(0.7, 0.9, 0.7));
    let input = text_input("フィルタ...", value)
        .id("filter-input")
        .on_input(Message::FilterChanged)
        .on_submit(Message::FilterClose)
        .padding([4, 8])
        .size(14);

    container(
        row![label, input]
            .spacing(4)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([4, 12])
    .style(|_theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.06, 0.1, 0.06))),
        border: iced::Border {
            color: Color::from_rgb(0.3, 0.7, 0.3),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}
