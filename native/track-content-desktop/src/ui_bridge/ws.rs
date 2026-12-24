//! WebSocket transport loop for bidirectional UI v2 RPC and real-time push events.

use super::handlers::{self, BridgeContext};
use super::protocol::{RpcRequest, RpcResponse};
pub use tc_core::events::EventHub;
#[cfg(windows)]
use std::io::{Cursor, Read, Write};
use std::net::TcpStream;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, TryRecvError},
};
#[cfg(windows)]
use std::thread;
#[cfg(windows)]
use std::time::{Duration, Instant};

#[cfg(windows)]
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);

/// Rejoue la requête HTTP déjà lue par le serveur avant de reprendre le flux TCP :
/// `tungstenite::accept` doit voir la demande d'upgrade depuis son premier octet.
#[cfg(windows)]
struct PrefixedStream {
    prefix: Cursor<Vec<u8>>,
    inner: TcpStream,
}

#[cfg(windows)]
impl PrefixedStream {
    fn inner_ref(&self) -> &TcpStream {
        &self.inner
    }
}

#[cfg(windows)]
impl Read for PrefixedStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match self.prefix.read(buffer)? {
            0 => self.inner.read(buffer),
            read => Ok(read),
        }
    }
}

#[cfg(windows)]
impl Write for PrefixedStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.inner.write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(windows)]
pub fn serve_websocket(
    stream: TcpStream,
    raw_head: Vec<u8>,
    context: Arc<BridgeContext>,
    hub: Arc<EventHub>,
    shutdown: Arc<AtomicBool>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    let mut handshake = tungstenite::accept(PrefixedStream {
        prefix: Cursor::new(raw_head),
        inner: stream,
    });
    let mut socket = loop {
        match handshake {
            Ok(socket) => break socket,
            Err(tungstenite::HandshakeError::Interrupted(pending)) if Instant::now() < deadline => {
                handshake = pending.handshake();
            }
            Err(_) => return,
        }
    };
    // Lecture courte une fois le 101 envoyé : la boucle doit aussi pousser réponses et événements.
    let _ = socket
        .get_ref()
        .inner_ref()
        .set_read_timeout(Some(Duration::from_millis(25)));
    let (_subscription, rx) = hub.subscribe_scoped();
    let (reply_tx, reply_rx) = mpsc::channel::<String>();

    while !shutdown.load(Ordering::Acquire) {
        // Drain completed async RPC replies first so slow calls never stall fast UI interactions.
        while let Ok(reply) = reply_rx.try_recv() {
            if socket
                .send(tungstenite::Message::Text(reply.into()))
                .is_err()
            {
                return;
            }
        }

        while let Ok(outbound) = rx.try_recv() {
            if socket
                .send(tungstenite::Message::Text(outbound.into()))
                .is_err()
            {
                return;
            }
        }

        match socket.read() {
            Ok(tungstenite::Message::Text(text)) => {
                let raw = text.to_string();
                let rpc_context = Arc::clone(&context);
                let rpc_hub = Arc::clone(&hub);
                let rpc_reply = reply_tx.clone();
                let spawn_res = thread::Builder::new()
                    .name("ui-v2-ws-rpc".to_owned())
                    .spawn(move || {
                        let response_text = process_text_frame(&raw, &rpc_context, &rpc_hub);
                        let _ = rpc_reply.send(response_text);
                    });
                if spawn_res.is_err() {
                    let response_text = process_text_frame(text.as_str(), &context, &hub);
                    if socket
                        .send(tungstenite::Message::Text(response_text.into()))
                        .is_err()
                    {
                        return;
                    }
                }
            }
            Ok(tungstenite::Message::Ping(payload)) => {
                if socket.send(tungstenite::Message::Pong(payload)).is_err() {
                    return;
                }
            }
            Ok(tungstenite::Message::Close(_)) => {
                let _ = socket.close(None);
                return;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(ref err))
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }

        loop {
            match rx.try_recv() {
                Ok(outbound) => {
                    if socket
                        .send(tungstenite::Message::Text(outbound.into()))
                        .is_err()
                    {
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }
    let _ = socket.close(None);
}

#[cfg(not(windows))]
pub fn serve_websocket(
    _stream: TcpStream,
    _raw_head: Vec<u8>,
    _context: Arc<BridgeContext>,
    _hub: Arc<EventHub>,
    _shutdown: Arc<AtomicBool>,
) {
}

pub fn process_text_frame(raw: &str, context: &BridgeContext, hub: &EventHub) -> String {
    let response = match serde_json::from_str::<RpcRequest>(raw) {
        Ok(request) => {
            let (resp, events) = handlers::dispatch(&request, context);
            for event in &events {
                hub.broadcast(event);
            }
            resp
        }
        Err(error) => RpcResponse::failure(
            "",
            "invalid_json",
            format!("Message JSON-RPC invalide : {error}"),
        ),
    };
    serde_json::to_string(&response).unwrap_or_else(|_| {
        r#"{"schema_version":1,"id":"","ok":false,"error":{"code":"encode_error","message":"Erreur de sérialisation"}}"#.to_owned()
    })
}
