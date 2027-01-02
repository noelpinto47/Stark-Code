use crate::app::message::{Message, PtyHandle, WriterHandle};
use crate::app::state::{ProcessUsage, Shortcut};
use crate::packages::CompilationOutput;
use iced::futures::channel::mpsc::Sender;
use iced::futures::{SinkExt, StreamExt};
use iced::{Subscription, stream};
use portable_pty::{ChildKiller, CommandBuilder, NativePtySystem, PtySize, PtySystem};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::{Pid, ProcessesToUpdate, System};
use tokio::io::AsyncReadExt;

pub fn terminal_subscription(workspace_root: Option<PathBuf>) -> Subscription<Message> {
    Subscription::run_with(workspace_root, pty_stream)
}

pub fn terminal_input_subscription() -> Subscription<Message> {
    iced::event::listen_with(terminal_key_event)
}

/// Application-wide keyboard shortcuts that fire when no focused widget has
/// consumed the key event.
pub fn shortcut_subscription() -> Subscription<Message> {
    iced::event::listen_with(shortcut_key_event)
}

fn shortcut_key_event(
    event: iced::Event,
    status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    if status != iced::event::Status::Ignored {
        return None;
    }

    let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };

    if !modifiers.command() {
        return None;
    }

    let character = key.to_latin(physical_key)?.to_ascii_lowercase();
    let shortcut = match character {
        's' if modifiers.shift() => Shortcut::SaveAs,
        's' => Shortcut::Save,
        'o' => Shortcut::OpenFile,
        'n' => Shortcut::NewFile,
        'r' => Shortcut::RunJava,
        'w' => Shortcut::CloseTab,
        _ => return None,
    };
    Some(Message::Shortcut(shortcut))
}

fn terminal_key_event(
    event: iced::Event,
    status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    if status != iced::event::Status::Ignored {
        return None;
    }

    let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key,
        text,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };

    terminal_input_for_key(&key, text.as_deref(), modifiers).map(Message::TerminalInput)
}

fn terminal_input_for_key(
    key: &iced::keyboard::Key,
    text: Option<&str>,
    modifiers: iced::keyboard::Modifiers,
) -> Option<String> {
    use iced::keyboard::{Key, key::Named};

    let input = match key {
        Key::Named(Named::Enter) => "\r".to_string(),
        Key::Named(Named::Tab) => "\t".to_string(),
        Key::Named(Named::Space) => " ".to_string(),
        Key::Named(Named::Backspace) => "\x7f".to_string(),
        Key::Named(Named::Delete) => "\x1b[3~".to_string(),
        Key::Named(Named::ArrowUp) => "\x1b[A".to_string(),
        Key::Named(Named::ArrowDown) => "\x1b[B".to_string(),
        Key::Named(Named::ArrowRight) => "\x1b[C".to_string(),
        Key::Named(Named::ArrowLeft) => "\x1b[D".to_string(),
        Key::Named(Named::Home) => "\x1b[H".to_string(),
        Key::Named(Named::End) => "\x1b[F".to_string(),
        Key::Named(Named::Escape) => "\x1b".to_string(),
        Key::Character(character) if modifiers.control() => {
            let character = character.chars().next()?;
            if character == ' ' {
                "\0".to_string()
            } else if character.is_ascii_alphabetic() {
                char::from((character.to_ascii_uppercase() as u8) & 0x1f).to_string()
            } else {
                return None;
            }
        }
        Key::Character(_) if !modifiers.logo() && !modifiers.alt() => text?.to_owned(),
        _ => return None,
    };
    Some(input)
}

struct PtyShutdownGuard {
    killer: Box<dyn ChildKiller + Send + Sync>,
}

impl Drop for PtyShutdownGuard {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}

pub fn resource_usage_subscription() -> Subscription<Message> {
    Subscription::run(resource_usage_stream)
}

fn resource_usage_stream() -> iced::futures::stream::BoxStream<'static, Message> {
    stream::channel(10, |mut sender: Sender<Message>| async move {
        let mut system = System::new();
        let mut interval = tokio::time::interval(Duration::from_secs(2));
        loop {
            interval.tick().await;
            system.refresh_processes(ProcessesToUpdate::All, true);
            if sender
                .send(Message::ResourceUsageUpdated(application_processes(
                    &system,
                )))
                .await
                .is_err()
            {
                break;
            }
        }
    })
    .boxed()
}

fn application_processes(system: &System) -> Vec<ProcessUsage> {
    let Ok(root_pid) = sysinfo::get_current_pid() else {
        return Vec::new();
    };

    let mut children_by_parent: HashMap<Pid, Vec<Pid>> = HashMap::new();
    for (pid, process) in system.processes() {
        if let Some(parent) = process.parent() {
            children_by_parent.entry(parent).or_default().push(*pid);
        }
    }

    let mut pending = VecDeque::from([root_pid]);
    let mut process_ids = HashSet::from([root_pid]);
    while let Some(parent) = pending.pop_front() {
        if let Some(children) = children_by_parent.get(&parent) {
            for child in children {
                if process_ids.insert(*child) {
                    pending.push_back(*child);
                }
            }
        }
    }

    let mut processes = process_ids
        .into_iter()
        .filter_map(|pid| {
            let process = system.process(pid)?;
            Some(ProcessUsage {
                pid: pid.as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                cpu_percent: process.cpu_usage(),
                memory_bytes: process.memory(),
            })
        })
        .collect::<Vec<_>>();
    processes.sort_by(|left, right| {
        right
            .cpu_percent
            .total_cmp(&left.cpu_percent)
            .then_with(|| right.memory_bytes.cmp(&left.memory_bytes))
    });
    processes
}

pub fn sidebar_resize_subscription() -> Subscription<Message> {
    iced::event::listen_raw(sidebar_resize_event)
}

pub fn window_resize_subscription() -> Subscription<Message> {
    iced::event::listen_raw(window_resize_event)
}

fn sidebar_resize_event(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
            Some(Message::LayoutResizePointerMoved {
                x: position.x,
                y: position.y,
            })
        }
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
            Some(Message::LayoutResizeFinished)
        }
        iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::LayoutResizeFinished),
        iced::Event::Window(iced::window::Event::CloseRequested) => {
            Some(Message::WindowCloseRequested)
        }
        _ => None,
    }
}

fn window_resize_event(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Window(iced::window::Event::Opened { size, .. })
        | iced::Event::Window(iced::window::Event::Resized(size)) => Some(Message::WindowResized {
            width: size.width,
            height: size.height,
        }),
        _ => None,
    }
}

fn pty_stream(
    workspace_root: &Option<PathBuf>,
) -> iced::futures::stream::BoxStream<'static, Message> {
    let workspace_root = workspace_root.clone();
    stream::channel(100, |mut sender: Sender<Message>| async move {
        let (pty_arc, writer_arc, reader, _shutdown_guard, process_id) =
            tokio::task::spawn_blocking(move || {
                let pty_system = NativePtySystem::default();
                let pair = pty_system
                    .openpty(PtySize {
                        rows: 24,
                        cols: 80,
                        pixel_width: 0,
                        pixel_height: 0,
                    })
                    .expect("failed to open PTY");

                let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
                let command = shell_command(shell, workspace_root.as_deref());
                let child = pair
                    .slave
                    .spawn_command(command)
                    .expect("failed to spawn shell");
                let process_id = child.process_id();
                let shutdown_guard = PtyShutdownGuard {
                    killer: child.clone_killer(),
                };

                let writer = pair.master.take_writer().expect("writer");
                let reader = pair.master.try_clone_reader().expect("reader");
                let pty_arc = Arc::new(Mutex::new(pair.master));
                let writer_arc = Arc::new(Mutex::new(writer));
                (pty_arc, writer_arc, reader, shutdown_guard, process_id)
            })
            .await
            .expect("PTY spawn failed");

        if sender
            .send(Message::TerminalStarted(
                PtyHandle(pty_arc),
                WriterHandle(writer_arc),
                process_id,
            ))
            .await
            .is_err()
        {
            return;
        }

        let (output_sender, mut output_receiver) = tokio::sync::mpsc::channel(32);
        tokio::task::spawn_blocking(move || {
            let mut reader = reader;
            let mut buffer = [0u8; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(length) => {
                        if output_sender
                            .blocking_send(Message::TerminalBytes(buffer[..length].to_vec()))
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
        });

        while let Some(message) = output_receiver.recv().await {
            if sender.send(message).await.is_err() {
                break;
            }
        }

        std::future::pending::<()>().await;
    })
    .boxed()
}

pub fn java_process_stream(
    java: String,
    compilation: Arc<CompilationOutput>,
    main_class: String,
) -> iced::futures::stream::BoxStream<'static, Message> {
    stream::channel(100, |mut sender: Sender<Message>| async move {
        let mut child = match tokio::process::Command::new(java)
            .arg("-cp")
            .arg(&compilation.output_dir)
            .arg(main_class)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                let _ = sender
                    .send(Message::JavaProcessFinished(Err(error.to_string())))
                    .await;
                return;
            }
        };

        let Some(mut stdout) = child.stdout.take() else {
            let _ = sender
                .send(Message::JavaProcessFinished(Err(
                    "Java process stdout was unavailable".to_string(),
                )))
                .await;
            return;
        };
        let Some(mut stderr) = child.stderr.take() else {
            let _ = sender
                .send(Message::JavaProcessFinished(Err(
                    "Java process stderr was unavailable".to_string(),
                )))
                .await;
            return;
        };

        let mut stdout_done = false;
        let mut stderr_done = false;
        let mut read_error = None;
        let mut stdout_buffer = [0; 1024];
        let mut stderr_buffer = [0; 1024];
        while !stdout_done || !stderr_done {
            tokio::select! {
                result = stdout.read(&mut stdout_buffer), if !stdout_done => {
                    match result {
                        Ok(0) => stdout_done = true,
                        Ok(count) => {
                            let _ = sender
                                .send(Message::OutputBytes(stdout_buffer[..count].to_vec()))
                                .await;
                        }
                        Err(error) => {
                            read_error = Some(error.to_string());
                            stdout_done = true;
                        }
                    }
                }
                result = stderr.read(&mut stderr_buffer), if !stderr_done => {
                    match result {
                        Ok(0) => stderr_done = true,
                        Ok(count) => {
                            let _ = sender
                                .send(Message::OutputBytes(stderr_buffer[..count].to_vec()))
                                .await;
                        }
                        Err(error) => {
                            read_error = Some(error.to_string());
                            stderr_done = true;
                        }
                    }
                }
            }
        }

        let result = child
            .wait()
            .await
            .map(|status| status.code())
            .map_err(|error| error.to_string())
            .and_then(|code| read_error.map_or(Ok(code), Err));
        drop(compilation);
        let _ = sender.send(Message::JavaProcessFinished(result)).await;
    })
    .boxed()
}

fn shell_command(shell: String, workspace_root: Option<&Path>) -> CommandBuilder {
    let mut command = CommandBuilder::new(shell);
    if let Some(workspace_root) = workspace_root {
        command.cwd(workspace_root.as_os_str());
    }
    command
}

#[cfg(test)]
mod tests {
    use super::{
        PtyShutdownGuard, application_processes, java_process_stream, pty_stream, shell_command,
        shortcut_key_event, terminal_input_for_key,
    };
    use crate::app::message::Message;
    use crate::app::state::{AppState, Shortcut};
    use crate::app::update::update;
    use crate::packages::{JavaPackage, Package, compile_sources_with_java};
    use iced::futures::StreamExt;
    use iced::keyboard::{Key, Modifiers, key::Named};
    use portable_pty::{ChildKiller, NativePtySystem, PtySize, PtySystem};
    use std::fs;
    use std::io::{Read, Write};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use sysinfo::{ProcessesToUpdate, System};

    #[derive(Debug)]
    struct TestChildKiller(Arc<AtomicBool>);

    impl ChildKiller for TestChildKiller {
        fn kill(&mut self) -> std::io::Result<()> {
            self.0.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
            Box::new(Self(Arc::clone(&self.0)))
        }
    }

    #[test]
    fn pty_shutdown_guard_kills_shell_when_dropped() {
        let killed = Arc::new(AtomicBool::new(false));
        let guard = PtyShutdownGuard {
            killer: Box::new(TestChildKiller(Arc::clone(&killed))),
        };

        drop(guard);

        assert!(killed.load(Ordering::SeqCst));
    }

    #[test]
    fn terminal_command_uses_workspace_root_when_available() {
        let workspace_root = Path::new("/workspace/project");
        let command = shell_command("/bin/sh".to_string(), Some(workspace_root));

        assert_eq!(command.get_cwd().map(Path::new), Some(workspace_root));
    }

    #[test]
    fn terminal_key_input_sends_shell_controls_and_printable_text() {
        assert_eq!(
            terminal_input_for_key(&Key::Named(Named::Enter), None, Modifiers::empty()),
            Some("\r".to_string())
        );
        assert_eq!(
            terminal_input_for_key(&Key::Character("c".into()), None, Modifiers::CTRL),
            Some("\u{3}".to_string())
        );
        assert_eq!(
            terminal_input_for_key(&Key::Character("a".into()), Some("A"), Modifiers::SHIFT),
            Some("A".to_string())
        );
        assert_eq!(
            terminal_input_for_key(&Key::Named(Named::Space), None, Modifiers::empty()),
            Some(" ".to_string())
        );
        assert_eq!(
            terminal_input_for_key(&Key::Character("q".into()), Some("q"), Modifiers::LOGO),
            None
        );
    }

    #[test]
    fn resource_snapshot_includes_the_running_application_process() {
        let mut system = System::new();
        system.refresh_processes(ProcessesToUpdate::All, true);

        let processes = application_processes(&system);

        assert!(
            processes
                .iter()
                .any(|process| process.pid == std::process::id())
        );
    }

    #[test]
    fn embedded_shell_reports_a_real_pty_device() {
        let pty_system = NativePtySystem::default();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("open native PTY");
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let mut child = pair
            .slave
            .spawn_command(shell_command(shell, None))
            .expect("spawn shell on PTY");
        let mut writer = pair.master.take_writer().expect("take PTY writer");
        let mut reader = pair.master.try_clone_reader().expect("clone PTY reader");
        // Close our copy of the slave end so the master reader sees EOF once
        // the shell exits; otherwise this test blocks forever.
        drop(pair.slave);
        drop(pair.master);

        writer
            .write_all(b"tty\nexit\n")
            .expect("write shell commands");
        let mut output = Vec::new();
        let mut buffer = [0; 1024];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => output.extend_from_slice(&buffer[..count]),
            }
        }
        child.wait().expect("wait for shell to exit");

        let output = String::from_utf8_lossy(&output);
        assert!(output.contains("/dev/"), "shell output: {output}");
        assert!(!output.contains("not a tty"), "shell output: {output}");
    }

    #[tokio::test]
    async fn java_process_streams_output_before_the_process_exits() {
        let package = JavaPackage::default();
        let Some(java) = package.compiler_executable() else {
            return;
        };
        let source_dir = tempfile::tempdir().expect("create source directory");
        let source = source_dir.path().join("Main.java");
        fs::write(
            &source,
            "public class Main { public static void main(String[] args) throws Exception { System.out.println(\"first\"); Thread.sleep(1600L); System.err.println(\"second\"); } }\n",
        )
        .expect("write Java source");
        let compilation =
            compile_sources_with_java(&java, &[source], None).expect("compile Java source");
        assert!(compilation.status.success(), "{}", compilation.stderr);
        assert!(compilation.stdout.is_empty(), "{}", compilation.stdout);
        assert!(compilation.output_dir.join("Main.class").is_file());

        let mut output = java_process_stream(java, Arc::new(compilation), "Main".to_string());
        let started_at = Instant::now();
        let first = output.next().await.expect("first process output");
        assert!(
            matches!(first, Message::OutputBytes(ref bytes) if String::from_utf8_lossy(bytes).contains("first")),
            "{first:?}"
        );
        assert!(started_at.elapsed() < Duration::from_millis(1300));

        let mut app = AppState::default();
        let _ = update(&mut app, first);
        let remaining = output.collect::<Vec<_>>().await;
        assert!(remaining.iter().any(
            |message| matches!(message, Message::OutputBytes(bytes) if String::from_utf8_lossy(bytes).contains("second"))
        ));
        assert!(matches!(
            remaining.last(),
            Some(Message::JavaProcessFinished(Ok(Some(0))))
        ));
        for message in remaining {
            let _ = update(&mut app, message);
        }
        let contents = app.terminal_parser.screen().contents();
        assert!(String::from_utf8_lossy(&app.output).contains("first"));
        assert!(String::from_utf8_lossy(&app.output).contains("second"));
        assert!(String::from_utf8_lossy(&app.output).contains("Process exited with code 0"));
        assert!(contents.trim().is_empty());
    }

    #[tokio::test]
    async fn pty_output_updates_terminal_grid_for_commands_and_redraws() {
        let workspace_root = None;
        let mut terminal = pty_stream(&workspace_root);
        let started = tokio::time::timeout(Duration::from_secs(5), terminal.next())
            .await
            .expect("PTY startup timed out")
            .expect("PTY stream ended before startup");
        let Message::TerminalStarted(_, writer, _) = started else {
            panic!("expected PTY startup message, got {started:?}");
        };
        writer
            .0
            .lock()
            .expect("lock PTY writer")
            .write_all(
                b"printf 'GATE-MULTI-A\\nGATE-MULTI-B\\n'; printf 'GATE-PROGRESS 1'; sleep 0.2; printf '\\rGATE-PROGRESS 2\\n'; echo GATE-ENTER; tty; ls\n",
            )
            .expect("write shell sequence");

        let mut app = AppState::default();
        let completed = tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                let Some(message) = terminal.next().await else {
                    panic!("PTY output stream ended");
                };
                if let Message::TerminalBytes(bytes) = message {
                    let _ = update(&mut app, Message::TerminalBytes(bytes));
                    let contents = app.terminal_parser.screen().contents();
                    if contents.contains("GATE-MULTI-B")
                        && contents.contains("GATE-PROGRESS 2")
                        && contents.contains("GATE-ENTER")
                        && contents.contains("/dev/")
                    {
                        break contents;
                    }
                }
            }
        })
        .await
        .expect("shell output did not reach the terminal grid");

        assert!(completed.contains("GATE-MULTI-A"));
        assert!(completed.contains("GATE-MULTI-B"));
        assert!(
            !completed
                .lines()
                .any(|line| line.trim() == "GATE-PROGRESS 1")
        );
        assert!(completed.contains("GATE-PROGRESS 2"));
        assert!(completed.contains("GATE-ENTER"));
        assert!(completed.contains("/dev/"));
        assert!(completed.contains("GATE-MULTI-B"));
        writer
            .0
            .lock()
            .expect("lock PTY writer")
            .write_all(b"exit\n")
            .expect("close shell");
    }

    #[tokio::test]
    async fn panel_and_sidebar_resizes_update_pty_and_terminal_grid_dimensions() {
        let workspace_root = None;
        let mut terminal = pty_stream(&workspace_root);
        let started = tokio::time::timeout(Duration::from_secs(5), terminal.next())
            .await
            .expect("PTY startup timed out")
            .expect("PTY stream ended before startup");
        let mut app = AppState::default();
        app.sidebar_width = 184.0;
        app.panel_height = 166.0;
        let _ = update(
            &mut app,
            Message::WindowResized {
                width: 1200.0,
                height: 680.0,
            },
        );
        let _ = update(&mut app, started);

        let pty = app.terminal_pty.as_ref().expect("PTY is available").clone();
        let initial_size = pty
            .lock()
            .expect("lock PTY")
            .get_size()
            .expect("get PTY size");
        assert_eq!(initial_size.rows, app.terminal_rows);
        assert_eq!(initial_size.cols, app.terminal_cols);
        assert_eq!(
            app.terminal_parser.screen().size(),
            (app.terminal_rows, app.terminal_cols)
        );

        let _ = update(&mut app, Message::PanelResizeStarted);
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 0.0, y: 200.0 },
        );
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 0.0, y: -1000.0 },
        );
        let after_height_resize = pty
            .lock()
            .expect("lock PTY")
            .get_size()
            .expect("get PTY size");
        assert!(after_height_resize.rows > initial_size.rows);
        assert_eq!(after_height_resize.rows, app.terminal_rows);
        assert_eq!(app.terminal_parser.screen().size().0, app.terminal_rows);

        let long_line = "0123456789".repeat(20);
        let command = format!("while :; do printf 'WRAP-OUTPUT {long_line}\\n'; sleep 0.1; done\n");
        app.terminal_writer
            .as_ref()
            .expect("PTY writer is available")
            .lock()
            .expect("lock PTY writer")
            .write_all(command.as_bytes())
            .expect("start wrapping command");
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let Some(message) = terminal.next().await else {
                    panic!("PTY output stream ended");
                };
                if let Message::TerminalBytes(bytes) = message {
                    let _ = update(&mut app, Message::TerminalBytes(bytes));
                    if app
                        .terminal_parser
                        .screen()
                        .contents()
                        .matches("WRAP-OUTPUT")
                        .count()
                        >= 2
                    {
                        break;
                    }
                }
            }
        })
        .await
        .expect("wrapping command did not start");

        let old_columns = app.terminal_cols;
        let current_height = app.window_height;
        let _ = update(
            &mut app,
            Message::WindowResized {
                width: 900.0,
                height: current_height,
            },
        );
        let after_window_resize = pty
            .lock()
            .expect("lock PTY")
            .get_size()
            .expect("get PTY size");
        assert!(after_window_resize.cols < old_columns);
        assert_eq!(after_window_resize.cols, app.terminal_cols);
        assert_eq!(app.terminal_parser.screen().size().1, app.terminal_cols);
        app.terminal_writer
            .as_ref()
            .expect("PTY writer is available")
            .lock()
            .expect("lock PTY writer")
            .write_all(&[3])
            .expect("interrupt wrapping command");

        let _ = update(&mut app, Message::SidebarResizeStarted);
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 400.0, y: 0.0 },
        );
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 600.0, y: 0.0 },
        );
        let after_width_resize = pty
            .lock()
            .expect("lock PTY")
            .get_size()
            .expect("get PTY size");
        assert!(after_width_resize.cols < after_height_resize.cols);
        assert_eq!(after_width_resize.cols, app.terminal_cols);
        assert_eq!(app.terminal_parser.screen().size().1, app.terminal_cols);

        if let Some(writer) = &app.terminal_writer {
            writer
                .lock()
                .expect("lock PTY writer")
                .write_all(b"exit\n")
                .expect("close shell");
        }
    }

    #[test]
    fn shortcut_events_map_command_keys_and_ignore_other_events() {
        let key_event = |character: &'static str, modifiers: Modifiers| {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: Key::Character(character.into()),
                modified_key: Key::Character(character.into()),
                physical_key: iced::keyboard::key::Physical::Unidentified(
                    iced::keyboard::key::NativeCode::Unidentified,
                ),
                location: iced::keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            })
        };
        let with_status = |character, modifiers, status| {
            shortcut_key_event(
                key_event(character, modifiers),
                status,
                iced::window::Id::unique(),
            )
        };

        assert!(matches!(
            with_status("s", Modifiers::COMMAND, iced::event::Status::Ignored),
            Some(Message::Shortcut(Shortcut::Save))
        ));
        assert!(matches!(
            with_status(
                "S",
                Modifiers::COMMAND | Modifiers::SHIFT,
                iced::event::Status::Ignored
            ),
            Some(Message::Shortcut(Shortcut::SaveAs))
        ));
        assert!(matches!(
            with_status("w", Modifiers::COMMAND, iced::event::Status::Ignored),
            Some(Message::Shortcut(Shortcut::CloseTab))
        ));
        assert!(with_status("s", Modifiers::empty(), iced::event::Status::Ignored).is_none());
        assert!(with_status("s", Modifiers::COMMAND, iced::event::Status::Captured).is_none());
    }
}
