use crate::app::message::{Message, PtyHandle, WriterHandle};
use iced::futures::{SinkExt, StreamExt};
use iced::futures::channel::mpsc::Sender;
use iced::{Subscription, stream};
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub fn terminal_subscription(workspace_root: Option<PathBuf>) -> Subscription<Message> {
    Subscription::run_with(workspace_root, pty_stream)
}

fn pty_stream(
    workspace_root: &Option<PathBuf>,
) -> iced::futures::stream::BoxStream<'static, Message> {
    let workspace_root = workspace_root.clone();
    stream::channel(100, |mut sender: Sender<Message>| async move {
        let (pty_arc, writer_arc, reader) = tokio::task::spawn_blocking(move || {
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
            pair.slave
                .spawn_command(command)
                .expect("failed to spawn shell");

            let writer = pair.master.take_writer().expect("writer");
            let reader = pair.master.try_clone_reader().expect("reader");
            let pty_arc = Arc::new(Mutex::new(pair.master));
            let writer_arc = Arc::new(Mutex::new(writer));
            (pty_arc, writer_arc, reader)
        })
        .await
        .expect("PTY spawn failed");

        let _ = sender
            .send(Message::TerminalStarted(
                PtyHandle(pty_arc),
                WriterHandle(writer_arc),
            ))
            .await;

        let reader = Arc::new(Mutex::new(reader));
        loop {
            let reader = Arc::clone(&reader);
            let result = tokio::task::spawn_blocking(move || {
                let mut buf = [0u8; 1024];
                let mut r = reader.lock().unwrap();
                r.read(&mut buf).map(|n| (n, buf))
            })
            .await;

            match result {
                Ok(Ok((0, _))) | Err(_) => break,
                Ok(Ok((n, buf))) => {
                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = sender.send(Message::TerminalOutput(s)).await;
                }
                Ok(Err(_)) => break,
            }
        }

        std::future::pending::<()>().await;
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
    use super::shell_command;
    use std::path::Path;

    #[test]
    fn terminal_command_uses_workspace_root_when_available() {
        let workspace_root = Path::new("/workspace/project");
        let command = shell_command("/bin/sh".to_string(), Some(workspace_root));

        assert_eq!(
            command.get_cwd().map(|cwd| Path::new(cwd)),
            Some(workspace_root)
        );
    }
}
