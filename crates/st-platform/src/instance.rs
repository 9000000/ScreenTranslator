use interprocess::local_socket::{
    ListenerOptions, Stream,
    traits::{ListenerExt, Stream as _},
};
#[cfg(target_os = "windows")]
use interprocess::local_socket::{GenericNamespaced, ToNsName};
#[cfg(not(target_os = "windows"))]
use interprocess::local_socket::{GenericFilePath, ToFsName};
use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use tracing::{debug, warn};

const SOCKET_NAME: &str = "screen-translator-rust-ipc.sock";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcCommand {
    Capture,
    RepeatCapture,
    CaptureLocked,
    ShowLast,
    Clipboard,
    Settings,
    Quit,
}

impl IpcCommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Capture => "capture",
            Self::RepeatCapture => "repeat",
            Self::CaptureLocked => "locked",
            Self::ShowLast => "show_last",
            Self::Clipboard => "clipboard",
            Self::Settings => "settings",
            Self::Quit => "quit",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim() {
            "capture" => Some(Self::Capture),
            "repeat" => Some(Self::RepeatCapture),
            "locked" => Some(Self::CaptureLocked),
            "show_last" => Some(Self::ShowLast),
            "clipboard" => Some(Self::Clipboard),
            "settings" => Some(Self::Settings),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }
}

pub struct SingleInstance {
    rx: Receiver<IpcCommand>,
    pending: Arc<AtomicBool>,
}

impl SingleInstance {
    /// Tries to become the primary instance. If another instance is already running,
    /// forwards `cmd` (if any) to it and returns `None` so the caller can exit cleanly.
    pub fn acquire_or_send(cmd: Option<IpcCommand>) -> Option<Self> {
        // First test if an existing instance is listening
        if let Ok(mut stream) = connect_socket() {
            if let Some(c) = cmd {
                let _ = writeln!(stream, "{}", c.as_str());
                let _ = stream.flush();
            }
            return None;
        }

        // Remove stale unix socket file if present on non-Windows
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::fs::remove_file(unix_socket_path());
        }

        let pending = Arc::new(AtomicBool::new(false));
        let listener = match bind_socket() {
            Ok(l) => l,
            Err(e) => {
                warn!("IPC listener bind failed ({e}); continuing without IPC");
                let (_tx, rx) = mpsc::channel();
                return Some(Self { rx, pending });
            }
        };

        let (tx, rx) = mpsc::channel();
        let pending_bg = pending.clone();
        std::thread::Builder::new()
            .name("st-ipc-listener".into())
            .spawn(move || {
                for conn in listener.incoming().flatten() {
                    let mut reader = BufReader::new(conn);
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_ok() {
                        if let Some(cmd) = IpcCommand::from_str(&line) {
                            debug!("Received IPC command: {cmd:?}");
                            let _ = tx.send(cmd);
                            pending_bg.store(true, Ordering::Release);
                        }
                    }
                }
            })
            .ok();

        Some(Self { rx, pending })
    }

    pub fn pending_flag(&self) -> Arc<AtomicBool> {
        self.pending.clone()
    }

    pub fn poll_commands(&self) -> Vec<IpcCommand> {
        self.pending.store(false, Ordering::Release);
        let mut out = Vec::new();
        while let Ok(c) = self.rx.try_recv() {
            out.push(c);
        }
        out
    }
}

#[cfg(not(target_os = "windows"))]
fn unix_socket_path() -> String {
    format!("/tmp/{SOCKET_NAME}")
}

fn connect_socket() -> std::io::Result<Stream> {
    #[cfg(target_os = "windows")]
    {
        let name = SOCKET_NAME.to_ns_name::<GenericNamespaced>()?;
        Stream::connect(name)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let path = unix_socket_path();
        let name = path.to_fs_name::<GenericFilePath>()?;
        Stream::connect(name)
    }
}

fn bind_socket() -> std::io::Result<interprocess::local_socket::Listener> {
    #[cfg(target_os = "windows")]
    {
        let name = SOCKET_NAME.to_ns_name::<GenericNamespaced>()?;
        ListenerOptions::new().name(name).create_sync()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let path = unix_socket_path();
        let name = path.to_fs_name::<GenericFilePath>()?;
        ListenerOptions::new().name(name).create_sync()
    }
}
