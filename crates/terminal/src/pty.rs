use async_channel::Receiver;
use cmdgui_shared::{CliProfile, ShellKind};
use portable_pty::{ChildKiller, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};

use crate::shell::{build_cli_command, build_command};

const PTY_CHANNEL_CAPACITY: usize = 256;
const PTY_READ_BUFFER_BYTES: usize = 32 * 1024;

/// Events emitted from the background PTY reader thread.
#[derive(Debug)]
pub enum PtyEvent {
    Output(Vec<u8>),
    Exited,
}

/// Active pseudo-terminal session; kills the child process on drop.
pub struct PtySession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send>,
}

impl PtySession {
    /// Opens a native PTY, spawns the requested shell, and starts a background reader thread.
    #[allow(dead_code)]
    pub fn spawn(
        shell: ShellKind,
        cwd: Option<&str>,
        rows: u16,
        cols: u16,
    ) -> Result<(Self, Receiver<PtyEvent>), String> {
        Self::spawn_with_cli(shell, None, false, cwd, rows, cols)
    }

    /// Opens a native PTY, spawns either a `CliProfile` or the requested shell,
    /// and starts a bounded background reader thread.
    pub fn spawn_with_cli(
        shell: ShellKind,
        cli: Option<&CliProfile>,
        yolo_mode: bool,
        cwd: Option<&str>,
        rows: u16,
        cols: u16,
    ) -> Result<(Self, Receiver<PtyEvent>), String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(2),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|err| format!("Failed to open PTY: {err}"))?;

        let cmd = match cli {
            Some(profile) => build_cli_command(shell, profile, yolo_mode, cwd),
            None => build_command(shell, cwd),
        };
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|err| format!("Failed to spawn process: {err}"))?;

        let killer = child.clone_killer();
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| format!("Failed to open PTY writer: {err}"))?;
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| format!("Failed to open PTY reader: {err}"))?;

        drop(pair.slave);

        let (tx, rx) = async_channel::bounded(PTY_CHANNEL_CAPACITY);
        std::thread::spawn(move || {
            let mut buf = vec![0u8; PTY_READ_BUFFER_BYTES];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => {
                        let _ = tx.send_blocking(PtyEvent::Exited);
                        break;
                    }
                    Ok(n) => {
                        if tx.send_blocking(PtyEvent::Output(buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                }
            }
            let _ = child.wait();
        });

        Ok((
            Self {
                master: pair.master,
                writer,
                killer,
            },
            rx,
        ))
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.writer
            .write_all(bytes)
            .and_then(|()| self.writer.flush())
            .map_err(|err| format!("PTY write failed: {err}"))
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        let _ = self.master.resize(PtySize {
            rows: rows.max(1),
            cols: cols.max(2),
            pixel_width: 0,
            pixel_height: 0,
        });
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU16;
    use std::time::{Duration, Instant};

    #[test]
    fn pty_spawns_and_outputs_text() {
        let (mut session, rx) =
            PtySession::spawn(ShellKind::Cmd, None, 24, 80).expect("spawn cmd PTY");

        session
            .write_bytes(b"echo CMDGUI_PTY_OK\r\n")
            .expect("write echo");

        let mut parser = vt100::Parser::new(
            NonZeroU16::new(24).unwrap(),
            NonZeroU16::new(80).unwrap(),
            100,
        );
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut saw_marker = false;
        let mut raw_bytes = Vec::new();
        let mut exited = false;

        while Instant::now() < deadline {
            if let Ok(event) = rx.try_recv() {
                match event {
                    PtyEvent::Output(bytes) => {
                        raw_bytes.extend_from_slice(&bytes);
                        if bytes.windows(4).any(|w| w == b"\x1b[6n") {
                            let (r, c) = parser.screen().cursor_position();
                            let reply = format!("\x1b[{};{}R", r + 1, c + 1);
                            let _ = session.write_bytes(reply.as_bytes());
                        }
                        parser.process(&bytes);
                        if parser.screen().contents().contains("CMDGUI_PTY_OK") {
                            saw_marker = true;
                            break;
                        }
                    }
                    PtyEvent::Exited => {
                        exited = true;
                        break;
                    }
                }
            } else {
                std::thread::sleep(Duration::from_millis(25));
            }
        }

        assert!(
            saw_marker,
            "Expected CMDGUI_PTY_OK (exited={exited}, raw_len={}, raw={:?}) in screen contents, got:\n{}",
            raw_bytes.len(),
            String::from_utf8_lossy(&raw_bytes),
            parser.screen().contents()
        );
    }
}
