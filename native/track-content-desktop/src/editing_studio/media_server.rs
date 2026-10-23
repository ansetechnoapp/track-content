use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use super::media::hash_file;

const MAX_HTTP_HEADER_BYTES: usize = 16 * 1024;

#[derive(Clone)]
struct RegisteredMedia {
    path: PathBuf,
    size: u64,
    modified: Option<std::time::SystemTime>,
    content_type: String,
}

const MAX_RENDER_UPLOAD_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_RENDER_CHUNK_BYTES: u64 = 8 * 1024 * 1024;

struct RenderUploadState {
    path: PathBuf,
    next_sequence: u64,
    bytes: u64,
    completed: bool,
    error: Option<String>,
}

pub struct MediaServer {
    address: SocketAddr,
    root: PathBuf,
    media: Arc<Mutex<HashMap<String, RegisteredMedia>>>,
    render_uploads: Arc<Mutex<HashMap<String, Arc<Mutex<RenderUploadState>>>>>,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct MediaRegistrationHandle {
    address: SocketAddr,
    root: PathBuf,
    media: Arc<Mutex<HashMap<String, RegisteredMedia>>>,
}

#[derive(Clone)]
pub struct RenderUploadHandle {
    token: String,
    url: String,
    state: Arc<Mutex<RenderUploadState>>,
}

#[derive(Clone, Debug)]
pub struct RenderUploadSnapshot {
    pub bytes: u64,
    pub completed: bool,
    pub error: Option<String>,
}

impl MediaServer {
    pub fn start(root: &Path) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|error| {
            format!("Le dossier Desktop du Studio n’est pas accessible : {error}")
        })?;
        let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))
            .map_err(|error| {
                format!("Impossible de démarrer le serveur vidéo local du Studio : {error}")
            })?;
        listener.set_nonblocking(true).map_err(|error| {
            format!("Impossible de protéger l’écoute locale du lecteur : {error}")
        })?;
        let address = listener.local_addr().map_err(|error| error.to_string())?;
        let media = Arc::new(Mutex::new(HashMap::new()));
        let render_uploads = Arc::new(Mutex::new(HashMap::new()));
        let stopped = Arc::new(AtomicBool::new(false));
        let thread_media = Arc::clone(&media);
        let thread_render_uploads = Arc::clone(&render_uploads);
        let thread_stopped = Arc::clone(&stopped);
        let thread_root = root.clone();
        let worker = thread::Builder::new()
            .name("editing-studio-media".into())
            .spawn(move || {
                while !thread_stopped.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                            let media = Arc::clone(&thread_media);
                            let render_uploads = Arc::clone(&thread_render_uploads);
                            let root = thread_root.clone();
                            let _ = thread::Builder::new()
                                .name("editing-studio-range".into())
                                .spawn(move || {
                                    serve_request(&mut stream, &root, &media, &render_uploads)
                                });
                        }
                        Ok((_stream, _peer)) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(20))
                        }
                        Err(_) => thread::sleep(Duration::from_millis(100)),
                    }
                }
            })
            .map_err(|error| format!("Impossible de lancer le lecteur vidéo local : {error}"))?;
        Ok(Self {
            address,
            root,
            media,
            render_uploads,
            stopped,
            worker: Some(worker),
        })
    }

    pub fn base_url(&self) -> String {
        format!("http://{}/player", self.address)
    }
    pub fn address_for_internal_use(&self) -> SocketAddr {
        self.address
    }

    pub fn register(&self, path: &Path, expected_sha: &str) -> Result<String, String> {
        self.registration_handle().register(path, expected_sha)
    }

    pub fn registration_handle(&self) -> MediaRegistrationHandle {
        MediaRegistrationHandle {
            address: self.address,
            root: self.root.clone(),
            media: Arc::clone(&self.media),
        }
    }

    pub fn media_url(&self, token: &str) -> String {
        format!("http://{}/media/{}", self.address, token)
    }

    pub fn clear_media(&self) {
        if let Ok(mut entries) = self.media.lock() {
            entries.clear();
        }
    }

    pub fn begin_render_upload(&self, path: &Path) -> Result<RenderUploadHandle, String> {
        let parent = path
            .parent()
            .ok_or("Le dossier temporaire du rendu est absent.")?;
        std::fs::create_dir_all(parent).map_err(|error| {
            format!("Impossible de créer le dossier temporaire du rendu : {error}")
        })?;
        let parent = parent.canonicalize().map_err(|error| {
            format!("Le dossier temporaire du rendu est inaccessible : {error}")
        })?;
        if !parent.starts_with(&self.root) {
            return Err("Le flux du rendu doit rester dans le dossier Desktop du Studio.".into());
        }
        let path = parent.join(
            path.file_name()
                .ok_or("Le nom du fichier temporaire du rendu est absent.")?,
        );
        let _file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                format!("Impossible de réserver le flux vidéo temporaire : {error}")
            })?;
        let token = uuid::Uuid::new_v4().to_string();
        let state = Arc::new(Mutex::new(RenderUploadState {
            path,
            next_sequence: 0,
            bytes: 0,
            completed: false,
            error: None,
        }));
        self.render_uploads
            .lock()
            .map_err(|_| "Le registre temporaire des flux de rendu est indisponible.".to_owned())?
            .insert(token.clone(), Arc::clone(&state));
        Ok(RenderUploadHandle {
            token: token.clone(),
            url: format!("http://{}/render-upload/{token}", self.address),
            state,
        })
    }

    pub fn remove_render_upload(&self, handle: &RenderUploadHandle, remove_file: bool) {
        if let Ok(mut uploads) = self.render_uploads.lock() {
            uploads.remove(&handle.token);
        }
        if remove_file {
            let _ = std::fs::remove_file(&handle.path());
        }
    }
}

impl RenderUploadHandle {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn path(&self) -> PathBuf {
        self.state
            .lock()
            .map(|state| state.path.clone())
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> RenderUploadSnapshot {
        self.state
            .lock()
            .map(|state| RenderUploadSnapshot {
                bytes: state.bytes,
                completed: state.completed,
                error: state.error.clone(),
            })
            .unwrap_or_else(|_| RenderUploadSnapshot {
                bytes: 0,
                completed: false,
                error: Some("Le flux temporaire du rendu est indisponible.".into()),
            })
    }
}

impl MediaRegistrationHandle {
    pub fn register(&self, path: &Path, expected_sha: &str) -> Result<String, String> {
        let path = path
            .canonicalize()
            .map_err(|error| format!("La version vidéo ne peut pas être ouverte : {error}"))?;
        if !path.is_file() || !path.starts_with(&self.root) {
            return Err("Le lecteur n’ouvre que des médias publiés dans le dossier Desktop contrôlé du Studio.".into());
        }
        let actual = hash_file(&path)?;
        if !actual.eq_ignore_ascii_case(expected_sha) {
            return Err(
                "Le rendu a changé depuis son enregistrement; le lecteur a refusé de l’ouvrir."
                    .into(),
            );
        }
        let metadata = std::fs::metadata(&path)
            .map_err(|error| format!("Impossible de vérifier la taille du rendu : {error}"))?;
        let content_type = media_content_type(&path).to_owned();
        let token = uuid::Uuid::new_v4().to_string();
        self.media
            .lock()
            .map_err(|_| "Le registre temporaire des vidéos est indisponible.".to_owned())?
            .insert(
                token.clone(),
                RegisteredMedia {
                    path,
                    size: metadata.len(),
                    modified: metadata.modified().ok(),
                    content_type,
                },
            );
        Ok(token)
    }

    pub fn media_url(&self, token: &str) -> String {
        format!("http://{}/media/{}", self.address, token)
    }
}

impl Drop for MediaServer {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(100));
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn serve_request(
    stream: &mut TcpStream,
    root: &Path,
    media: &Mutex<HashMap<String, RegisteredMedia>>,
    render_uploads: &Mutex<HashMap<String, Arc<Mutex<RenderUploadState>>>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut reader = match stream.try_clone() {
        Ok(clone) => BufReader::new(clone),
        Err(_) => return,
    };
    let mut first = String::new();
    if reader
        .read_line(&mut first)
        .ok()
        .filter(|n| *n <= MAX_HTTP_HEADER_BYTES)
        .is_none_or(|n| n == 0)
    {
        return;
    }
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let mut range = None;
    let mut content_length = None;
    let mut sequence = None;
    let mut total_header = first.len();
    let mut line = String::new();
    loop {
        line.clear();
        let Ok(count) = reader.read_line(&mut line) else {
            return;
        };
        if count == 0 {
            break;
        }
        total_header += count;
        if total_header > MAX_HTTP_HEADER_BYTES {
            respond_empty(stream, 431, "Request Header Fields Too Large");
            return;
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                range = Some(value.trim().to_owned());
            } else if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse::<u64>().ok();
            } else if name.eq_ignore_ascii_case("x-sequence") {
                sequence = value.trim().parse::<u64>().ok();
            }
        }
    }
    if method == "POST" {
        serve_render_upload(
            stream,
            &mut reader,
            target,
            content_length,
            sequence,
            render_uploads,
        );
        return;
    }
    if method != "GET" && method != "HEAD" {
        respond_empty(stream, 405, "Method Not Allowed");
        return;
    }
    if target == "/player" || target == "/player/" {
        let page = player_document();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            page.len()
        );
        if stream.write_all(head.as_bytes()).is_ok() && method == "GET" {
            let _ = stream.write_all(page.as_bytes());
        }
        return;
    }
    if let Some((content_type, body)) = match target {
        "/pixi.js" => Some((
            "text/javascript; charset=utf-8",
            include_str!("pixi-studio.bundle.js"),
        )),
        "/composition-renderer.js" => Some((
            "text/javascript; charset=utf-8",
            include_str!("composition-renderer.js"),
        )),
        _ => None,
    } {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: public, max-age=31536000, immutable\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            body.len()
        );
        if stream.write_all(head.as_bytes()).is_ok() && method == "GET" {
            let _ = stream.write_all(body.as_bytes());
        }
        return;
    }
    let Some(token) = target.strip_prefix("/media/") else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    if token.contains('/') || token.contains('?') || token.contains('#') {
        respond_empty(stream, 404, "Not Found");
        return;
    }
    let registered = media
        .lock()
        .ok()
        .and_then(|entries| entries.get(token).cloned());
    let Some(registered) = registered else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    if !registered.path.starts_with(root) {
        respond_empty(stream, 410, "Gone");
        return;
    }
    let mut file = match File::open(&registered.path) {
        Ok(file) => file,
        Err(_) => {
            respond_empty(stream, 404, "Not Found");
            return;
        }
    };
    let Ok(meta) = file.metadata() else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    let size = meta.len();
    if size != registered.size || meta.modified().ok() != registered.modified {
        respond_empty(stream, 410, "Gone");
        return;
    }
    let parsed = match range.as_deref() {
        Some(value) => parse_range(value, size),
        None => Ok(None),
    };
    let (start, end, partial) = match parsed {
        Ok(Some((a, b))) => (a, b, true),
        Ok(None) => (0, size.saturating_sub(1), false),
        Err(()) => {
            let _ = write!(
                stream,
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            return;
        }
    };
    let length = if size == 0 {
        0
    } else {
        end.saturating_sub(start).saturating_add(1)
    };
    let status = if partial {
        "206 Partial Content"
    } else {
        "200 OK"
    };
    let mut headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        registered.content_type
    );
    if partial {
        headers.push_str(&format!("Content-Range: bytes {start}-{end}/{size}\r\n"));
    }
    headers.push_str("\r\n");
    if stream.write_all(headers.as_bytes()).is_err() || method == "HEAD" || length == 0 {
        return;
    }
    if file.seek(SeekFrom::Start(start)).is_err() {
        return;
    }
    let mut limited = file.take(length);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        match limited.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                if stream.write_all(&buffer[..count]).is_err() {
                    break;
                }
            }
        }
    }
}

fn serve_render_upload(
    stream: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    target: &str,
    content_length: Option<u64>,
    sequence: Option<u64>,
    uploads: &Mutex<HashMap<String, Arc<Mutex<RenderUploadState>>>>,
) {
    let Some(rest) = target.strip_prefix("/render-upload/") else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    let mut parts = rest.split('/');
    let Some(token) = parts.next() else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    if uuid::Uuid::parse_str(token).is_err() {
        respond_empty(stream, 404, "Not Found");
        return;
    }
    let Some(action) = parts.next() else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    if parts.next().is_some() {
        respond_empty(stream, 404, "Not Found");
        return;
    }
    let Some(state) = uploads
        .lock()
        .ok()
        .and_then(|entries| entries.get(token).cloned())
    else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    let Some(length) = content_length else {
        respond_empty(stream, 411, "Length Required");
        return;
    };
    let limit = if action == "chunk" {
        MAX_RENDER_CHUNK_BYTES
    } else {
        4096
    };
    if length > limit {
        respond_empty(stream, 413, "Payload Too Large");
        return;
    }
    let mut body = vec![0_u8; length as usize];
    if reader.read_exact(&mut body).is_err() {
        respond_empty(stream, 400, "Bad Request");
        return;
    }

    let Ok(mut state) = state.lock() else {
        respond_empty(stream, 503, "Service Unavailable");
        return;
    };
    if state.completed || state.error.is_some() {
        respond_empty(stream, 409, "Conflict");
        return;
    }
    match action {
        "chunk" => {
            let Some(sequence) = sequence else {
                respond_empty(stream, 400, "Bad Request");
                return;
            };
            if sequence != state.next_sequence
                || state.bytes.saturating_add(length) > MAX_RENDER_UPLOAD_BYTES
            {
                respond_empty(stream, 409, "Conflict");
                return;
            }
            let result = OpenOptions::new()
                .write(true)
                .append(true)
                .open(&state.path)
                .and_then(|mut file| file.write_all(&body));
            if result.is_err() {
                state.error = Some("Impossible d’écrire le flux vidéo temporaire.".into());
                respond_empty(stream, 507, "Insufficient Storage");
                return;
            }
            state.bytes += length;
            state.next_sequence += 1;
            respond_empty(stream, 204, "No Content");
        }
        "complete" => {
            let Some(value) = serde_json::from_slice::<serde_json::Value>(&body).ok() else {
                respond_empty(stream, 400, "Bad Request");
                return;
            };
            let requested_sequence = value.get("sequence").and_then(serde_json::Value::as_u64);
            let requested_bytes = value.get("bytes").and_then(serde_json::Value::as_u64);
            let file = OpenOptions::new().write(true).open(&state.path);
            let synced = file.and_then(|file| file.sync_all()).is_ok();
            if requested_sequence != Some(state.next_sequence)
                || requested_bytes != Some(state.bytes)
                || state.bytes == 0
                || !synced
            {
                state.error = Some("Le flux H.264 reçu est incomplet ou incohérent.".into());
                respond_empty(stream, 400, "Bad Request");
                return;
            }
            state.completed = true;
            respond_empty(stream, 204, "No Content");
        }
        "error" => {
            let message = serde_json::from_slice::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "Le rendu WebCodecs s’est interrompu.".into());
            state.error = Some(message.chars().take(600).collect());
            respond_empty(stream, 204, "No Content");
        }
        _ => respond_empty(stream, 404, "Not Found"),
    }
}

fn media_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "mp4" | "m4v" => "video/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "oga" | "ogg" => "audio/ogg",
        "opus" => "audio/ogg; codecs=opus",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

fn parse_range(value: &str, size: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(range) = value.strip_prefix("bytes=") else {
        return Err(());
    };
    if range.contains(',') {
        return Err(());
    }
    let Some((start, end)) = range.split_once('-') else {
        return Err(());
    };
    if start.is_empty() {
        let suffix = end.parse::<u64>().map_err(|_| ())?;
        if suffix == 0 || size == 0 {
            return Err(());
        }
        return Ok(Some((size.saturating_sub(suffix), size - 1)));
    }
    let start = start.parse::<u64>().map_err(|_| ())?;
    if start >= size {
        return Err(());
    }
    let end = if end.is_empty() {
        size - 1
    } else {
        end.parse::<u64>().map_err(|_| ())?.min(size - 1)
    };
    if end < start {
        return Err(());
    }
    Ok(Some((start, end)))
}

fn respond_empty(stream: &mut TcpStream, status: u16, label: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status} {label}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
}

fn player_document() -> &'static str {
    include_str!("player.html")
}
#[cfg(test)]
mod tests {
    use super::parse_range;
    #[test]
    fn byte_ranges_are_bounded_and_support_suffixes() {
        assert_eq!(parse_range("bytes=4-7", 10), Ok(Some((4, 7))));
        assert_eq!(parse_range("bytes=7-", 10), Ok(Some((7, 9))));
        assert_eq!(parse_range("bytes=-3", 10), Ok(Some((7, 9))));
        assert!(parse_range("bytes=10-", 10).is_err());
        assert!(parse_range("bytes=1-2,4-5", 10).is_err());
    }
}
