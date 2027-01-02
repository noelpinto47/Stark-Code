use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{button, container, row, scrollable, text},
};

use crate::{
    app::{message::Message, state::AppState},
    models::file_tree::FileNode,
    theme,
};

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
            let lines = terminal_contents_with_cursor(screen)
                .lines()
                .map(|line| terminal_line(app, line))
                .collect::<Vec<_>>();
            scrollable(iced::widget::Column::with_children(lines).spacing(0))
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

fn terminal_line(app: &AppState, line: &str) -> iced::Element<'static, Message> {
    let Some(frame) = parse_stack_frame(line) else {
        return terminal_text(line.to_string()).into();
    };
    let Some(path) = resolve_stack_frame_path(app, &frame) else {
        return terminal_text(line.to_string()).into();
    };
    row![
        terminal_text(frame.prefix),
        button(terminal_link_text(frame.location))
            .on_press(Message::JumpToLocation {
                path,
                line: frame.line,
                column: 1,
            })
            .padding(0)
            .style(|_theme, status| iced::widget::button::Style {
                background: (status == iced::widget::button::Status::Hovered)
                    .then_some(Background::Color(Color::from_rgb8(48, 48, 54))),
                text_color: theme::ACCENT,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: false,
            }),
        terminal_text(frame.suffix),
    ]
    .spacing(0)
    .align_y(alignment::Vertical::Center)
    .into()
}

fn terminal_text(value: String) -> iced::widget::Text<'static> {
    text(value)
        .size(12)
        .font(iced::Font::with_name("Source Code Pro"))
        .wrapping(iced::widget::text::Wrapping::None)
        .color(TEXT_COLOR)
}

fn terminal_link_text(value: String) -> iced::widget::Text<'static> {
    text(value)
        .size(12)
        .font(iced::Font::with_name("Source Code Pro"))
        .wrapping(iced::widget::text::Wrapping::None)
        .color(theme::ACCENT)
}

struct StackFrame {
    prefix: String,
    location: String,
    suffix: String,
    qualified_method: String,
    file_name: String,
    line: usize,
}

fn parse_stack_frame(line: &str) -> Option<StackFrame> {
    let visible_line = line.trim_end_matches(' ');
    let frame_start = visible_line.trim_start_matches([' ', '\t']);
    let prefix_length = visible_line.len() - frame_start.len();
    if prefix_length == 0 {
        return None;
    }
    let frame = frame_start.strip_prefix("at ")?;
    let (qualified_method, location_with_close) = frame.split_once('(')?;
    let location = location_with_close.strip_suffix(')')?;
    if location.contains(['(', ')']) {
        return None;
    }

    let method_parts = qualified_method.split('.').collect::<Vec<_>>();
    let method = method_parts.last()?;
    if method_parts.len() < 2
        || method_parts[..method_parts.len() - 1]
            .iter()
            .any(|part| !valid_java_identifier(part))
        || (!valid_java_identifier(method) && !matches!(*method, "<init>" | "<clinit>"))
    {
        return None;
    }
    let (file_name, line_number) = location.rsplit_once(':')?;
    let frame_line = line_number.parse::<usize>().ok().filter(|line| *line > 0)?;
    let file_stem = file_name.strip_suffix(".java")?;
    if file_stem.is_empty()
        || file_name.contains(['/', '\\'])
        || file_name.contains(':')
        || !valid_java_identifier(file_stem)
    {
        return None;
    }

    let location_start = prefix_length + 3 + qualified_method.len() + 1;
    Some(StackFrame {
        prefix: visible_line[..location_start].to_string(),
        location: file_name.to_string() + ":" + line_number,
        suffix: visible_line[location_start + location.len()..].to_string()
            + &line[visible_line.len()..],
        qualified_method: qualified_method.to_string(),
        file_name: file_name.to_string(),
        line: frame_line,
    })
}

fn valid_java_identifier(identifier: &str) -> bool {
    let mut characters = identifier.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_' || first == '$')
        && characters
            .all(|character| character.is_alphanumeric() || character == '_' || character == '$')
}

fn resolve_stack_frame_path(app: &AppState, frame: &StackFrame) -> Option<std::path::PathBuf> {
    let method_parts = frame.qualified_method.split('.').collect::<Vec<_>>();
    let package_parts = &method_parts[..method_parts.len() - 2];
    let mut candidates = Vec::new();
    collect_file_paths(&app.file_tree, &mut candidates);
    candidates.extend(app.open_tabs.iter().filter_map(|tab| tab.path.clone()));
    candidates.sort();
    candidates.dedup();
    let matches = candidates.into_iter().filter(|path| {
        if app
            .workspace_root
            .as_ref()
            .is_some_and(|root| !path.starts_with(root))
            || path.file_name().and_then(|name| name.to_str()) != Some(frame.file_name.as_str())
        {
            return false;
        }
        let directories = path
            .parent()
            .into_iter()
            .flat_map(std::path::Path::components)
            .filter_map(|component| component.as_os_str().to_str())
            .collect::<Vec<_>>();
        directories.ends_with(package_parts)
    });
    let mut matches = matches;
    let path = matches.next()?;
    matches.next().is_none().then_some(path)
}

fn collect_file_paths(nodes: &[FileNode], paths: &mut Vec<std::path::PathBuf>) {
    for node in nodes {
        match node {
            FileNode::File { path, .. } => paths.push(path.clone()),
            FileNode::Folder { children, .. } => collect_file_paths(children, paths),
        }
    }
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
    use super::{parse_stack_frame, resolve_stack_frame_path, terminal_contents_with_cursor};
    use crate::{app::state::AppState, models::file_tree::FileNode};
    use std::path::PathBuf;

    #[test]
    fn terminal_cursor_is_rendered_at_the_shell_prompt() {
        let mut parser = vt100::Parser::new(4, 12, 0);
        parser.process(b"$ ");

        assert_eq!(terminal_contents_with_cursor(parser.screen()), "$ █");
    }

    #[test]
    fn only_complete_java_stack_frames_are_recognized() {
        let frame = parse_stack_frame("    at com.example.Main.run(Main.java:27)")
            .expect("recognize Java stack frame");
        assert_eq!(frame.file_name, "Main.java");
        assert_eq!(frame.line, 27);

        assert!(parse_stack_frame("at com.example.Main.run(Native Method)").is_none());
        assert!(parse_stack_frame("at com.example.Main.run(Main.java:27)").is_none());
        assert!(parse_stack_frame("at com.example.Main.run(Main.java:27) extra").is_none());
        assert!(parse_stack_frame("Main.java:27").is_none());
        assert!(parse_stack_frame("    at com.example.Main.run(Main.java:0)").is_none());
    }

    #[test]
    fn stack_frames_resolve_only_to_matching_project_sources() {
        let directory = tempfile::tempdir().expect("create project directory");
        let path = directory.path().join("src/main/java/com/example/Main.java");
        std::fs::create_dir_all(path.parent().expect("source parent"))
            .expect("create source directories");
        std::fs::write(&path, "class Main {}").expect("write project source");

        let mut app = AppState::default();
        app.workspace_root = Some(directory.path().to_path_buf());
        app.file_tree = vec![FileNode::File {
            name: "Main.java".to_string(),
            path: path.clone(),
        }];
        let frame = parse_stack_frame("    at com.example.Main.run(Main.java:27)")
            .expect("recognize Java stack frame");

        assert_eq!(resolve_stack_frame_path(&app, &frame), Some(path));

        app.file_tree = vec![FileNode::File {
            name: "Other.java".to_string(),
            path: PathBuf::from("Other.java"),
        }];
        assert_eq!(resolve_stack_frame_path(&app, &frame), None);
    }
}
