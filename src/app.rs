use std::path::PathBuf;

use iced::{
    event,
    keyboard::{Event as KeyEvent},
    mouse::Event as MouseEvent,
    widget::{column, container, pane_grid, row, text},
    Color, Element, Event, Length, Subscription,
    window,
};

use crate::fs::watch_sub;
use crate::message::Message;
use crate::state::{App, ClipboardOp};
use crate::ui::{context_menu, dialog, drive_menu, file_list, filter_bar, help, jump_bar, path_input, preview, recent, search_bar, sidebar, status_bar, title_bar};

fn event_listener(
    ev: Event,
    _status: event::Status,
    win: window::Id,
) -> Option<Message> {
    match ev {
        Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, .. }) => {
            Some(Message::RawKeyPress(key, modifiers))
        }
        Event::Window(iced::window::Event::Resized(size)) => {
            Some(Message::WindowResized(win, size.width, size.height))
        }
        Event::Mouse(MouseEvent::CursorMoved { position }) => {
            Some(Message::CursorMoved(win, position.x, position.y))
        }
        Event::Mouse(MouseEvent::ButtonPressed(_)) => {
            Some(Message::MousePressed(win))
        }
        Event::Window(iced::window::Event::CloseRequested) => {
            Some(Message::AppQuit)
        }
        _ => None,
    }
}

impl App {
    /// daemon モード: window::Id を受け取り、ポップアップかメインかで描画を分岐
    pub fn view(&self, window: window::Id) -> Element<'_, Message> {
        if Some(window) == self.context_menu_window {
            return context_menu::view_popup(self);
        }
        self.view_main()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let active_dir_path = self.panes.get(self.active_pane).map(|s| s.current_dir.as_path());
        let side = sidebar::view(active_dir_path, &self.bookmarks.entries);

        let main_row = if self.single_pane {
            // シングルペイン: アクティブペインのみ表示
            let pane = self.active_pane;
            if let Some(state) = self.panes.get(pane) {
                let dir_str = state.current_dir.to_string_lossy().into_owned();
                let filter = if self.filter_open { Some(self.filter_value.as_str()) } else { None };
                let cut_paths: &[PathBuf] = match &self.clipboard {
                    Some(ClipboardOp::Cut(paths)) => paths.as_slice(),
                    _ => &[],
                };
                let inline_rename = self.inline_rename.as_ref()
                    .filter(|(p, _, _, _)| *p == pane)
                    .map(|(_, idx, _, val)| (*idx, val.as_str()));
                let pane_title = container(text(dir_str).size(12).color(Color::WHITE))
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(iced::Background::Color(Color::from_rgb(0.15, 0.15, 0.15))),
                        ..Default::default()
                    });
                let content = column![
                    pane_title,
                    file_list::view(state, true, pane, self.git_info.as_ref(), filter, cut_paths, inline_rename),
                ].height(Length::Fill);
                row![side, content].height(Length::Fill)
            } else {
                row![side].height(Length::Fill)
            }
        } else {
            // デュアルペイン
            let grid = pane_grid(&self.panes, |pane, state, _maximized| {
                let is_active = pane == self.active_pane;
                let dir_str = state.current_dir.to_string_lossy().into_owned();
                let title_bar = pane_grid::TitleBar::new(text(dir_str).size(12)).padding(6);
                let git = if is_active { self.git_info.as_ref() } else { self.other_git_info.as_ref() };
                let filter = if is_active && self.filter_open { Some(self.filter_value.as_str()) } else { None };
                let cut_paths: &[PathBuf] = match &self.clipboard {
                    Some(ClipboardOp::Cut(paths)) => paths.as_slice(),
                    _ => &[],
                };
                let inline_rename = self.inline_rename.as_ref()
                    .filter(|(p, _, _, _)| *p == pane)
                    .map(|(_, idx, _, val)| (*idx, val.as_str()));
                pane_grid::Content::new(file_list::view(state, is_active, pane, git, filter, cut_paths, inline_rename))
                    .title_bar(title_bar)
            })
            .on_click(Message::PaneClicked)
            .on_resize(10, Message::PaneResized);
            row![side, grid].height(Length::Fill)
        };

        let status = status_bar::view(self);

        let mut col: Vec<Element<Message>> = vec![title_bar::view(), main_row.into()];
        if self.path_input_open {
            col.push(path_input::view(&self.path_input_value));
        }
        if self.drive_open {
            col.push(drive_menu::view(&self.available_drives));
        }
        if self.jump_open {
            col.push(jump_bar::view(&self.jump_query, &self.jump_results, self.jump_selected));
        }
        if self.filter_open {
            let (hit, total) = self.panes.get(self.active_pane)
                .map(|s| {
                    let total = s.entries.len();
                    let hit = if self.filter_value.is_empty() {
                        total
                    } else {
                        let f = self.filter_value.to_lowercase();
                        s.entries.iter().filter(|e| e.name.to_lowercase().contains(&f)).count()
                    };
                    (hit, total)
                })
                .unwrap_or((0, 0));
            col.push(filter_bar::view(&self.filter_value, hit, total));
        }
        if self.search_open {
            col.push(search_bar::view(&self.search_query, &self.search_results, self.search_selected));
        }
        if self.help_open {
            col.push(help::view());
        }
        if let Some(dlg) = &self.dialog {
            col.push(dialog::view(dlg));
        }
        if self.recent_open {
            col.push(recent::view(self.recent_entries.clone(), self.recent_selected));
        }
        if let Some((filename, content)) = &self.preview {
            col.push(preview::view(filename, content));
        }
        col.push(status);

        column(col).into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let dirs: Vec<PathBuf> = self.panes.iter()
            .map(|(_, s)| s.current_dir.clone())
            .collect();
        Subscription::batch([
            event::listen_with(event_listener),
            watch_sub::watch(dirs),
        ])
    }
}
