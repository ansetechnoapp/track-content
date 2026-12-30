//! Transport IPC dédié Desktop <-> runtime CEF (`track-content-browser.exe`).
//!
//! Après la poignée de main authentifiée (`Event::Hello`), la socket TCP est scindée
//! via `TcpStream::try_clone()` en un thread écrivain bloquant (`commands.recv()`,
//! latence 0 ms sur `Command::Bounds` / `ActivatePage` / `Close`) et une boucle
//! lectrice bloquante qui réveille immédiatement la boucle hôte `tao` via `HostWakeup`
//! dès réception d'un événement CEF (zéro boucle de polling à 60 Hz côté hôte).

use super::protocol::{Command, Event, MAX_MESSAGE, PROTOCOL_VERSION};
use crate::host_window::HostWakeup;
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const STARTUP_IPC_TIMEOUT: Duration = Duration::from_secs(90);
/// Timeout de garde uniquement pour revérifier `alive` si un processus enfant se
/// figeait sans fermer sa socket TCP ; la lecture bloquante se réveille à 0 ms dès
/// qu'un octet arrive.
const READER_ALIVE_CHECK_TIMEOUT: Duration = Duration::from_secs(2);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

pub(super) fn authenticated_hello_matches(
    schema_version: u32,
    received_token: &str,
    process_id: u32,
    expected_token: &str,
    expected_pid: u32,
) -> bool {
    schema_version == PROTOCOL_VERSION
        && received_token == expected_token
        && process_id == expected_pid
}

pub(super) fn configure_ipc_socket(
    socket: &TcpStream,
    read_timeout: Duration,
    write_timeout: Duration,
) -> Result<(), String> {
    // On Windows, accepted sockets can inherit non-blocking mode from their listener.
    // Reset it so socket timeouts work instead of making reads spin on WouldBlock.
    socket
        .set_nonblocking(false)
        .map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(read_timeout))
        .map_err(|error| error.to_string())?;
    socket
        .set_write_timeout(Some(write_timeout))
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn write_command(socket: &mut TcpStream, command: &Command) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(command).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_MESSAGE {
        return Err("Commande CEF trop grande.".into());
    }
    bytes.push(b'\n');
    socket.write_all(&bytes).map_err(|e| e.to_string())
}

struct WriterContext {
    alive: Arc<AtomicBool>,
    close_sent: Arc<AtomicBool>,
    events: mpsc::SyncSender<Event>,
    wakeup: HostWakeup,
}

fn run_writer(
    mut socket: TcpStream,
    pending: Vec<Command>,
    close_already_queued: bool,
    commands: mpsc::Receiver<Command>,
    ctx: WriterContext,
) {
    for command in pending {
        let is_close = matches!(command, Command::Close);
        if is_close {
            ctx.close_sent.store(true, Ordering::Release);
        }
        if let Err(error) = write_command(&mut socket, &command) {
            if ctx.alive.load(Ordering::Acquire) && !is_close {
                let _ = ctx.events.send(Event::Error {
                    message: format!("Envoi de commande CEF interrompu : {error}"),
                });
                ctx.wakeup.request_repaint();
            }
            return;
        }
    }
    if close_already_queued {
        return;
    }
    loop {
        match commands.recv() {
            Ok(Command::Close) => {
                ctx.close_sent.store(true, Ordering::Release);
                let _ = write_command(&mut socket, &Command::Close);
                break;
            }
            Ok(command) => {
                if let Err(error) = write_command(&mut socket, &command) {
                    if ctx.alive.load(Ordering::Acquire)
                        && !ctx.close_sent.load(Ordering::Acquire)
                    {
                        let _ = ctx.events.send(Event::Error {
                            message: format!("Envoi de commande CEF interrompu : {error}"),
                        });
                        ctx.wakeup.request_repaint();
                    }
                    break;
                }
            }
            Err(_) => {
                ctx.close_sent.store(true, Ordering::Release);
                let _ = write_command(&mut socket, &Command::Close);
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn communicate(
    listener: TcpListener,
    token: String,
    expected_pid: Arc<AtomicU32>,
    alive: Arc<AtomicBool>,
    ipc_connected: Arc<AtomicBool>,
    commands: mpsc::Receiver<Command>,
    events: &mpsc::SyncSender<Event>,
    wakeup: &HostWakeup,
) -> Result<(), String> {
    let mut started = None;
    let mut pending = Vec::new();
    let mut close_requested = false;
    let mut commands_disconnected = false;
    let mut socket = loop {
        if !alive.load(Ordering::Acquire) {
            return Ok(());
        }
        if !commands_disconnected {
            match commands.try_recv() {
                Ok(Command::Close) => {
                    close_requested = true;
                    pending.clear();
                }
                Ok(command) if !close_requested => {
                    if pending.len() >= 16 {
                        return Err("Trop de commandes au démarrage CEF.".into());
                    }
                    pending.push(command);
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    commands_disconnected = true;
                    close_requested = true;
                    pending.clear();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let pid = expected_pid.load(Ordering::Acquire);
        if pid == 0 {
            if close_requested {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(15));
            continue;
        }
        let started = started.get_or_insert_with(Instant::now);
        match listener.accept() {
            Ok((mut candidate, _)) => {
                configure_ipc_socket(
                    &candidate,
                    Duration::from_secs(2),
                    Duration::from_secs(2),
                )?;
                let mut hello = Vec::new();
                let mut byte = [0];
                while hello.len() <= MAX_MESSAGE {
                    if !matches!(candidate.read(&mut byte), Ok(1)) {
                        break;
                    }
                    if byte[0] == b'\n' {
                        break;
                    }
                    hello.push(byte[0]);
                }
                let candidate_addr = candidate.peer_addr().ok();
                match serde_json::from_slice::<Event>(&hello) {
                    Ok(Event::Hello {
                        schema_version,
                        token: proof,
                        process_id,
                    }) => {
                        let schema_matches = schema_version == PROTOCOL_VERSION;
                        let token_matches = proof == token;
                        let pid_matches = process_id == pid;
                        if authenticated_hello_matches(
                            schema_version,
                            &proof,
                            process_id,
                            &token,
                            pid,
                        ) {
                            eprintln!(
                                "Browser IPC: authenticated Hello accepted from {candidate_addr:?} (pid={process_id}, schema={schema_version})."
                            );
                            ipc_connected.store(true, Ordering::Release);
                            wakeup.request_repaint();
                            if close_requested {
                                pending.clear();
                                pending.push(Command::Close);
                            }
                            break candidate;
                        }
                        eprintln!(
                            "Browser IPC: rejected Hello from {candidate_addr:?} (schema={schema_version}, schema_matches={schema_matches}, pid={process_id}, expected_pid={pid}, pid_matches={pid_matches}, token_matches={token_matches})."
                        );
                    }
                    Ok(_) => eprintln!(
                        "Browser IPC: rejected non-Hello message from {candidate_addr:?} during handshake."
                    ),
                    Err(error) => eprintln!(
                        "Browser IPC: rejected malformed Hello from {candidate_addr:?}: {error}"
                    ),
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.to_string()),
        }
        if started.elapsed() > STARTUP_IPC_TIMEOUT {
            return Err(
                "Le composant Chromium n’a pas établi le canal IPC avec le logiciel dans les 90 secondes."
                    .into(),
            );
        }
        thread::sleep(Duration::from_millis(15));
    };

    configure_ipc_socket(&socket, READER_ALIVE_CHECK_TIMEOUT, WRITE_TIMEOUT)?;
    let _ = socket.set_nodelay(true);
    let write_socket = socket
        .try_clone()
        .map_err(|error| format!("Duplication de la socket IPC CEF impossible : {error}"))?;
    let close_sent = Arc::new(AtomicBool::new(close_requested));
    let writer_ctx = WriterContext {
        alive: Arc::clone(&alive),
        close_sent: Arc::clone(&close_sent),
        events: events.clone(),
        wakeup: wakeup.clone(),
    };
    thread::Builder::new()
        .name("flow-cef-tx".into())
        .spawn(move || {
            run_writer(
                write_socket,
                pending,
                close_requested,
                commands,
                writer_ctx,
            );
        })
        .map_err(|error| format!("Impossible de démarrer l’écrivain IPC CEF : {error}"))?;

    let mut buffer = Vec::new();
    let mut bytes = [0; 4096];
    loop {
        match socket.read(&mut bytes) {
            Ok(0) => {
                let _ = events.send(Event::Closed);
                wakeup.request_repaint();
                return Ok(());
            }
            Ok(size) => {
                buffer.extend_from_slice(&bytes[..size]);
                let mut delivered = false;
                while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                    if end > MAX_MESSAGE {
                        let _ = socket.shutdown(Shutdown::Both);
                        return Err("Événement CEF trop grand.".into());
                    }
                    let event =
                        serde_json::from_slice(&buffer[..end]).map_err(|e| e.to_string())?;
                    buffer.drain(..=end);
                    events.send(event).map_err(|e| e.to_string())?;
                    delivered = true;
                }
                if delivered {
                    wakeup.request_repaint();
                }
                if buffer.len() > MAX_MESSAGE {
                    let _ = socket.shutdown(Shutdown::Both);
                    return Err("Événement CEF trop grand.".into());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
                if !alive.load(Ordering::Acquire) {
                    let _ = events.send(Event::Closed);
                    wakeup.request_repaint();
                    return Ok(());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => {
                if !alive.load(Ordering::Acquire) || close_sent.load(Ordering::Acquire) {
                    let _ = events.send(Event::Closed);
                    wakeup.request_repaint();
                    return Ok(());
                }
                return Err(format!("Connexion CEF interrompue : {e}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{authenticated_hello_matches, communicate, configure_ipc_socket};
    use super::super::protocol::{Command, Event, PROTOCOL_VERSION};
    use crate::host_window::HostWakeup;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
            mpsc,
        },
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn authenticated_hello_requires_matching_schema_token_and_pid() {
        let token = "private-test-token";
        let pid = 42;
        assert!(authenticated_hello_matches(
            PROTOCOL_VERSION,
            token,
            pid,
            token,
            pid
        ));
        assert!(!authenticated_hello_matches(
            PROTOCOL_VERSION + 1,
            token,
            pid,
            token,
            pid
        ));
        assert!(!authenticated_hello_matches(
            PROTOCOL_VERSION,
            "wrong-token",
            pid,
            token,
            pid
        ));
        assert!(!authenticated_hello_matches(
            PROTOCOL_VERSION,
            token,
            pid + 1,
            token,
            pid
        ));
    }

    #[test]
    fn accepted_ipc_socket_is_blocking_and_respects_read_timeout() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let client =
            TcpStream::connect(listener.local_addr().expect("listener address")).expect("connect");
        let (mut candidate, _) = loop {
            match listener.accept() {
                Ok(connection) => break connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("accept client: {error}"),
            }
        };
        configure_ipc_socket(
            &candidate,
            Duration::from_millis(45),
            Duration::from_secs(2),
        )
        .expect("configure accepted socket");

        let mut buffer = [0; 1];
        let started = Instant::now();
        let error = candidate
            .read(&mut buffer)
            .expect_err("read should time out while the client is idle");

        assert!(
            matches!(
                error.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ),
            "unexpected read error: {error}"
        );
        assert!(started.elapsed() >= Duration::from_millis(25));
        drop(client);
    }

    #[test]
    fn close_before_authenticated_hello_waits_for_handshake() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let address = listener.local_addr().expect("listener address");
        let token = "test-auth-token".to_owned();
        let expected_pid = Arc::new(AtomicU32::new(42));
        let alive = Arc::new(AtomicBool::new(true));
        let ipc_connected = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let worker_finished = Arc::clone(&finished);
        let (commands, command_receiver) = mpsc::sync_channel(8);
        let (events, _event_receiver) = mpsc::sync_channel(8);
        let worker = thread::spawn(move || {
            let result = communicate(
                listener,
                token.clone(),
                expected_pid,
                alive,
                ipc_connected,
                command_receiver,
                &events,
                &HostWakeup::noop(),
            );
            worker_finished.store(true, Ordering::Release);
            result
        });

        commands
            .send(Command::Navigate {
                page_id: 1,
                url: "https://example.com/".to_owned(),
            })
            .expect("queue navigation");
        commands.send(Command::Close).expect("queue close");
        thread::sleep(Duration::from_millis(120));
        assert!(
            !finished.load(Ordering::Acquire),
            "transport must keep listening until the authenticated hello arrives"
        );

        let mut socket = TcpStream::connect(address).expect("connect child socket");
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set socket read timeout");
        let hello = serde_json::to_vec(&Event::Hello {
            schema_version: PROTOCOL_VERSION,
            token: "test-auth-token".to_owned(),
            process_id: 42,
        })
        .expect("encode hello");
        socket.write_all(&hello).expect("write hello");
        socket.write_all(b"\n").expect("terminate hello");

        let mut response = Vec::new();
        BufReader::new(socket)
            .read_until(b'\n', &mut response)
            .expect("read deferred close");
        assert!(matches!(
            serde_json::from_slice::<Command>(&response[..response.len() - 1]),
            Ok(Command::Close)
        ));
        assert!(worker.join().expect("join transport").is_ok());
    }

    #[test]
    fn split_transport_wakes_host_on_events_and_sends_commands_without_read_stall() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let address = listener.local_addr().expect("listener address");
        let token = "wakeup-test-token".to_owned();
        let expected_pid = Arc::new(AtomicU32::new(77));
        let alive = Arc::new(AtomicBool::new(true));
        let ipc_connected = Arc::new(AtomicBool::new(false));
        let wakeups = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&wakeups);
        let host_wakeup = HostWakeup::from_callback(move || {
            observed.fetch_add(1, Ordering::SeqCst);
        });
        let (commands, command_receiver) = mpsc::sync_channel(8);
        let (events, event_receiver) = mpsc::sync_channel(8);
        let worker = thread::spawn(move || {
            communicate(
                listener,
                token,
                expected_pid,
                alive,
                ipc_connected,
                command_receiver,
                &events,
                &host_wakeup,
            )
        });

        let mut client = TcpStream::connect(address).expect("connect child");
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set read timeout");
        let hello = serde_json::to_vec(&Event::Hello {
            schema_version: PROTOCOL_VERSION,
            token: "wakeup-test-token".to_owned(),
            process_id: 77,
        })
        .expect("encode hello");
        client.write_all(&hello).expect("write hello");
        client.write_all(b"\n").expect("newline");

        // Send a command while the child is idle: dedicated writer must deliver immediately.
        let started = Instant::now();
        commands
            .send(Command::FocusAddress)
            .expect("send focus address");
        let mut line = Vec::new();
        let mut reader = BufReader::new(client.try_clone().expect("clone client"));
        reader
            .read_until(b'\n', &mut line)
            .expect("read command from split writer");
        assert!(matches!(
            serde_json::from_slice::<Command>(&line[..line.len() - 1]),
            Ok(Command::FocusAddress)
        ));
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "command delivery should not wait on reader timeout"
        );

        let before_event = wakeups.load(Ordering::SeqCst);
        let shortcut = serde_json::to_vec(&Event::ShellShortcut {
            shortcut: "command_palette".to_owned(),
        })
        .expect("encode shortcut");
        client.write_all(&shortcut).expect("write event");
        client.write_all(b"\n").expect("newline");

        let received = event_receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("receive event");
        assert!(matches!(
            received,
            Event::ShellShortcut { ref shortcut } if shortcut == "command_palette"
        ));
        assert!(
            wakeups.load(Ordering::SeqCst) > before_event,
            "incoming CEF event must trigger HostWakeup"
        );

        drop(reader);
        drop(client);
        assert!(worker.join().expect("join transport").is_ok());
    }
}
