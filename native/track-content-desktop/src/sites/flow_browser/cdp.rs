//! CDP transport restricted to the dedicated browser's loopback endpoint.
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

pub(super) fn endpoint(profile: &Path) -> Result<String, String> {
    let mut contents = String::new();
    std::fs::File::open(profile.join("DevToolsActivePort"))
        .map_err(|_| "Le contrôle du navigateur attend son démarrage.".to_owned())?
        .take(4097)
        .read_to_string(&mut contents)
        .map_err(|_| "Le point de contrôle du navigateur est illisible.".to_owned())?;
    if contents.len() > 4096 {
        return Err("Point de contrôle du navigateur trop long.".to_owned());
    }
    let mut lines = contents.lines();
    let port = lines
        .next()
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .ok_or("Port de contrôle du navigateur invalide.")?;
    let path = lines
        .next()
        .filter(|path| {
            path.starts_with("/devtools/browser/")
                && path
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-'))
        })
        .ok_or("Chemin de contrôle du navigateur invalide.")?;
    Ok(format!("ws://127.0.0.1:{port}{path}"))
}

pub(super) struct Client {
    socket: WebSocket<TcpStream>,
    next_id: u64,
    events: VecDeque<Value>,
    #[allow(clippy::type_complexity)]
    observer: Option<Box<dyn FnMut(&mut Value) -> Result<(), String> + Send>>,
}

impl Client {
    pub fn connect(endpoint: &str) -> Result<Self, String> {
        let url = url::Url::parse(endpoint).map_err(|_| "Adresse CDP invalide.")?;
        if url.scheme() != "ws"
            || url.host_str() != Some("127.0.0.1")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Le contrôle Chrome exige un point local dédié.".to_owned());
        }
        let address =
            SocketAddr::from((Ipv4Addr::LOCALHOST, url.port().ok_or("Port CDP absent.")?));
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
            .map_err(|_| "Le navigateur ne répond pas au contrôle local.".to_owned())?;
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|error| error.to_string())?;
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .map_err(|error| error.to_string())?;
        let (socket, _) = tungstenite::client(endpoint, stream)
            .map_err(|_| "Connexion au navigateur refusée.".to_owned())?;
        Ok(Self {
            socket,
            next_id: 1,
            events: VecDeque::new(),
            observer: None,
        })
    }

    pub fn observe_events(
        &mut self,
        observer: impl FnMut(&mut Value) -> Result<(), String> + Send + 'static,
    ) {
        self.observer = Some(Box::new(observer));
    }

    fn receive(&mut self) -> Result<Option<Value>, String> {
        match self.socket.read() {
            Ok(Message::Text(text)) => {
                let mut value: Value = serde_json::from_str(&text)
                    .map_err(|_| "Réponse du navigateur illisible.".to_owned())?;
                if value.get("method").is_some()
                    && let Some(observer) = &mut self.observer
                {
                    observer(&mut value)?;
                }
                Ok(Some(value))
            }
            Ok(Message::Close(_)) => Err("Le contrôle du navigateur a été fermé.".to_owned()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(_) => Err("Le navigateur a interrompu le contrôle local.".to_owned()),
        }
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.call_in_session(method, params, None)
    }

    pub fn call_in_session(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let mut request = json!({"id":id,"method":method,"params":params});
        if let Some(session) = session {
            request["sessionId"] = json!(session);
        }
        self.socket
            .send(Message::Text(request.to_string().into()))
            .map_err(|_| "Commande du navigateur interrompue.".to_owned())?;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(30) {
            if let Some(response) = self.receive()? {
                if response.get("id").and_then(Value::as_u64) == Some(id) {
                    if response.get("error").is_some() {
                        // Do not echo URL-bearing protocol errors or page content.
                        return Err(format!("Le navigateur a refusé la commande {method}."));
                    }
                    return Ok(response["result"].clone());
                }
                if response.get("method").is_some() {
                    if self.events.len() >= 512 {
                        return Err(
                            "Trop d’événements Chrome en attente; import suspendu.".to_owned()
                        );
                    }
                    self.events.push_back(response);
                }
            }
        }
        Err(format!("Le navigateur ne répond pas à {method}."))
    }

    pub fn next_event(&mut self) -> Result<Option<Value>, String> {
        if let Some(event) = self.events.pop_front() {
            return Ok(Some(event));
        }
        Ok(self
            .receive()?
            .filter(|value| value.get("method").is_some()))
    }
}
