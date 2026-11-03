//! Authenticated private loopback connection; no page or credential bridge.
use crate::{
    host,
    protocol::{Command, Config, Event, MAX_MESSAGE},
};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::mpsc,
    time::{Duration, Instant},
};

const CONNECT_RETRY_WINDOW: Duration = Duration::from_secs(5);
const CONNECT_ATTEMPT_TIMEOUT: Duration = Duration::from_millis(250);
const CONNECT_RETRY_DELAY: Duration = Duration::from_millis(100);

pub fn start(config: &Config) -> mpsc::Sender<Event> {
    let (events, receive) = mpsc::channel();
    let config = config.clone();
    std::thread::spawn(move || {
        if let Err(error) = communicate(config, receive) {
            eprintln!("Browser IPC: {error}");
        }
        host::peer_closed();
    });
    events
}

fn communicate(config: Config, events: mpsc::Receiver<Event>) -> Result<(), String> {
    let address = SocketAddr::from(([127, 0, 0, 1], config.port));
    let mut socket = connect_with_retry(&address)?;
    socket
        .set_read_timeout(Some(Duration::from_millis(30)))
        .map_err(|e| e.to_string())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| e.to_string())?;
    eprintln!(
        "Browser IPC: sending authenticated Hello (pid={}, schema={}).",
        std::process::id(),
        crate::protocol::PROTOCOL_VERSION
    );
    write(
        &mut socket,
        &Event::Hello {
            schema_version: crate::protocol::PROTOCOL_VERSION,
            token: config.token,
            process_id: std::process::id(),
        },
    )?;
    eprintln!("Browser IPC: authenticated Hello sent; awaiting Desktop commands.");
    let mut buffer = Vec::new();
    let mut bytes = [0; 4096];
    let mut pending = VecDeque::new();
    loop {
        // CEF's task runner does not exist until Initialize returns. Retain bounds
        // and navigation received while it creates its Chrome context.
        if host::initialized() {
            for command in pending.drain(..) {
                host::post(command);
            }
        }
        for event in events.try_iter().take(128) {
            write(&mut socket, &event)?;
        }
        match socket.read(&mut bytes) {
            Ok(0) => return Ok(()),
            Ok(size) => {
                buffer.extend_from_slice(&bytes[..size]);
                while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                    if end > MAX_MESSAGE {
                        return Err("Message navigateur trop grand.".into());
                    }
                    let message: Command =
                        serde_json::from_slice(&buffer[..end]).map_err(|e| e.to_string())?;
                    buffer.drain(..=end);
                    pending.push_back(message);
                    if pending.len() > 128 {
                        return Err("Trop de commandes CEF en attente.".into());
                    }
                }
                if buffer.len() > MAX_MESSAGE {
                    return Err("Message navigateur trop grand.".into());
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn connect_with_retry(address: &SocketAddr) -> Result<TcpStream, String> {
    let deadline = Instant::now() + CONNECT_RETRY_WINDOW;
    let mut last_error = None;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(format!(
                "Connexion au logiciel impossible après 5 secondes : {}",
                last_error.unwrap_or_else(|| "délai dépassé".to_owned())
            ));
        }
        match TcpStream::connect_timeout(address, CONNECT_ATTEMPT_TIMEOUT.min(remaining)) {
            Ok(socket) => return Ok(socket),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::ConnectionRefused
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                last_error = Some(error.to_string());
            }
            Err(error) => {
                return Err(format!("Connexion au logiciel impossible : {error}"));
            }
        }
        std::thread::sleep(CONNECT_RETRY_DELAY.min(remaining));
    }
}

fn write(socket: &mut TcpStream, event: &Event) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(event).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_MESSAGE {
        return Err("Événement navigateur trop grand.".into());
    }
    bytes.push(b'\n');
    socket.write_all(&bytes).map_err(|e| e.to_string())
}
