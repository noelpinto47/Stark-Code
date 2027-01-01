use iced::{
    Background, Border, Color, Length, Shadow,
    widget::{container, scrollable, text},
};

use crate::{app::message::Message, app::state::AppState, theme};

const PANEL_BG: Color = theme::SURFACE;
const TEXT_COLOR: Color = theme::TEXT;
const TEXT_MUTED: Color = theme::TEXT_MUTED;

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let screen = app.terminal_parser.screen();
    let output: iced::Element<'_, Message> =
        if app.terminal_pty.is_none() && screen.contents().trim().is_empty() {
            container(text("Terminal session ready").size(12).color(TEXT_MUTED))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_y(Length::Fill)
                .into()
        } else {
            scrollable(
                text(terminal_contents_with_cursor(screen))
                    .size(12)
                    .font(iced::Font::with_name("Source Code Pro"))
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(TEXT_COLOR),
            )
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
        };

    container(output)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([7, 14])
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(PANEL_BG)),
            border: Border::default(),
            shadow: Shadow::default(),
            ..Default::default()
        })
}

fn terminal_contents_with_cursor(screen: &vt100::Screen) -> String {
    let (_, columns) = screen.size();
    let (cursor_row, cursor_column) = screen.cursor_position();
    let mut rows = screen.rows(0, columns).collect::<Vec<_>>();
    if let Some(row) = rows.get_mut(cursor_row as usize) {
        let mut characters = row.chars().collect::<Vec<_>>();
        let cursor_column = cursor_column as usize;
        if characters.len() < cursor_column {
            characters.resize(cursor_column, ' ');
        }
        if cursor_column == characters.len() {
            characters.push('█');
        } else {
            characters[cursor_column] = '█';
        }
        *row = characters.into_iter().collect();
    }
    rows.join("\n").trim_end_matches('\n').to_owned()
}

#[cfg(test)]
mod tests {
    use super::terminal_contents_with_cursor;

    #[test]
    fn terminal_cursor_is_rendered_at_the_shell_prompt() {
        let mut parser = vt100::Parser::new(4, 12, 0);
        parser.process(b"$ ");

        assert_eq!(terminal_contents_with_cursor(parser.screen()), "$ █");
    }
}
