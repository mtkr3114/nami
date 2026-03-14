use iced::{
    widget::{container, row, text, text_input},
    Background, Color, Element, Length,
};

use crate::message::Message;

pub fn view(value: &str, hit: usize, total: usize) -> Element<'_, Message> {
    let label = text("/ ").size(14).color(Color::from_rgb(0.7, 0.9, 0.7));
    let input = text_input("フィルタ...", value)
        .id("filter-input")
        .on_input(Message::FilterChanged)
        .on_submit(Message::FilterClose)
        .padding([4, 8])
        .size(14);
    let count_str = if value.is_empty() {
        format!("{} items", total)
    } else {
        format!("{} / {}", hit, total)
    };
    let count_label = text(count_str).size(12).color(Color::from_rgb(0.5, 0.8, 0.5));

    container(
        row![label, input, count_label]
            .spacing(8)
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
