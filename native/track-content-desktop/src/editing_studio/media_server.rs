use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use super::media::hash_file;

const MAX_HTTP_HEADER_BYTES: usize = 16 * 1024;
const MAX_CAPTURE_PNG_BYTES: usize = 64 * 1024 * 1024;
const CAPTURE_REQUEST_TTL: Duration = Duration::from_secs(60);
const MEDIA_WRITE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
struct RegisteredMedia {
    path: PathBuf,
    size: u64,
    modified: Option<std::time::SystemTime>,
    content_type: String,
}

pub struct MediaServer {
    address: SocketAddr,
    root: PathBuf,
    media: Arc<Mutex<HashMap<String, RegisteredMedia>>>,
    captures: Arc<Mutex<HashMap<String, PendingCapture>>>,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

struct PendingCapture {
    sender: Sender<Result<Vec<u8>, String>>,
    expires_at: Instant,
}

#[derive(Clone)]
pub struct MediaRegistrationHandle {
    address: SocketAddr,
    root: PathBuf,
    media: Arc<Mutex<HashMap<String, RegisteredMedia>>>,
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
        let captures = Arc::new(Mutex::new(HashMap::new()));
        let stopped = Arc::new(AtomicBool::new(false));
        let thread_media = Arc::clone(&media);
        let thread_captures = Arc::clone(&captures);
        let thread_stopped = Arc::clone(&stopped);
        let thread_root = root.clone();
        let worker = thread::Builder::new()
            .name("editing-studio-media".into())
            .spawn(move || {
                while !thread_stopped.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                            let media = Arc::clone(&thread_media);
                            let captures = Arc::clone(&thread_captures);
                            let root = thread_root.clone();
                            let _ = thread::Builder::new()
                                .name("editing-studio-range".into())
                                .spawn(move || {
                                    serve_request(&mut stream, &root, &media, &captures)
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
            captures,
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
        registered_media_url(self.address, &self.media, token)
    }

    pub fn clear_media(&self) {
        if let Ok(mut entries) = self.media.lock() {
            entries.clear();
        }
    }

    pub fn retain_media_tokens(&self, retained: &std::collections::HashSet<String>) {
        if let Ok(mut entries) = self.media.lock() {
            entries.retain(|token, _| retained.contains(token));
        }
    }

    #[cfg(test)]
    pub(super) fn registered_media_count(&self) -> usize {
        self.media
            .lock()
            .expect("media registry remains available during tests")
            .len()
    }

    pub fn request_frame_capture(
        &self,
    ) -> Result<(String, Receiver<Result<Vec<u8>, String>>), String> {
        let capture_id = uuid::Uuid::new_v4().to_string();
        let (sender, receiver) = mpsc::channel();
        let mut captures = self
            .captures
            .lock()
            .map_err(|_| "Le registre d’images du lecteur est indisponible.".to_owned())?;
        captures.retain(|_, request| request.expires_at > Instant::now());
        captures.insert(
            capture_id.clone(),
            PendingCapture {
                sender,
                expires_at: Instant::now() + CAPTURE_REQUEST_TTL,
            },
        );
        Ok((capture_id, receiver))
    }

    pub fn cancel_frame_capture(&self, capture_id: &str) {
        if let Ok(mut captures) = self.captures.lock() {
            captures.remove(capture_id);
        }
    }
}

impl MediaRegistrationHandle {
    pub fn register(&self, path: &Path, expected_sha: &str) -> Result<String, String> {
        let prepared = self.prepare(path, expected_sha)?;
        self.publish(prepared)
    }

    pub fn prepare(&self, path: &Path, expected_sha: &str) -> Result<PreparedMedia, String> {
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
        Ok(PreparedMedia(RegisteredMedia {
            path,
            size: metadata.len(),
            modified: metadata.modified().ok(),
            content_type,
        }))
    }

    pub fn publish(&self, prepared: PreparedMedia) -> Result<String, String> {
        let token = uuid::Uuid::new_v4().to_string();
        self.media
            .lock()
            .map_err(|_| "Le registre temporaire des vidéos est indisponible.".to_owned())?
            .insert(token.clone(), prepared.0);
        Ok(token)
    }

    pub fn media_url(&self, token: &str) -> String {
        registered_media_url(self.address, &self.media, token)
    }
}

fn registered_media_url(
    address: SocketAddr,
    media: &Mutex<HashMap<String, RegisteredMedia>>,
    token: &str,
) -> String {
    let extension = media.lock().ok().and_then(|entries| {
        entries.get(token).and_then(|registered| {
            if registered.content_type == "application/octet-stream" {
                return None;
            }
            registered
                .path
                .extension()
                .and_then(|extension| extension.to_str())
                .filter(|extension| {
                    !extension.is_empty()
                        && extension.len() <= 16
                        && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
                })
                .map(str::to_ascii_lowercase)
        })
    });
    match extension {
        Some(extension) => format!("http://{address}/media/{token}.{extension}"),
        None => format!("http://{address}/media/{token}"),
    }
}

pub struct PreparedMedia(RegisteredMedia);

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
    captures: &Mutex<HashMap<String, PendingCapture>>,
) {
    // The listener is nonblocking for its accept loop. On Windows, accepted
    // sockets can inherit that mode; make each response socket blocking so
    // write_all cannot stop with WSAEWOULDBLOCK after the TCP send buffer fills.
    if stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(MEDIA_WRITE_TIMEOUT));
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
    let mut content_type = None;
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
                content_length = value.trim().parse::<usize>().ok();
            } else if name.eq_ignore_ascii_case("content-type") {
                content_type = Some(value.trim().to_ascii_lowercase());
            }
        }
    }
    if method == "POST"
        && let Some(capture_id) = capture_request_id(target)
    {
        receive_frame_capture(
            stream,
            &mut reader,
            capture_id,
            content_length,
            content_type.as_deref(),
            captures,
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
        "/creative-motion-renderer.js" => Some((
            "text/javascript; charset=utf-8",
            include_str!("creative-motion-renderer.js"),
        )),
        "/composition-renderer.js" => Some((
            "text/javascript; charset=utf-8",
            include_str!("composition-renderer.js"),
        )),
        _ => None,
    } {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            body.len()
        );
        if stream.write_all(head.as_bytes()).is_ok() && method == "GET" {
            let _ = stream.write_all(body.as_bytes());
        }
        return;
    }
    let Some(media_path) = target.strip_prefix("/media/") else {
        respond_empty(stream, 404, "Not Found");
        return;
    };
    let (token, requested_extension) = match media_path.rsplit_once('.') {
        Some((token, extension)) if !token.is_empty() && !extension.is_empty() => {
            (token, Some(extension))
        }
        Some(_) => {
            respond_empty(stream, 404, "Not Found");
            return;
        }
        None => (media_path, None),
    };
    if token.contains('/')
        || token.contains('.')
        || token.contains('?')
        || token.contains('#')
        || requested_extension.is_some_and(|extension| {
            extension.len() > 16 || !extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
    {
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
    if let Some(extension) = requested_extension {
        let registered_extension = registered
            .path
            .extension()
            .and_then(|extension| extension.to_str());
        if !registered_extension.is_some_and(|registered_extension| {
            registered_extension.eq_ignore_ascii_case(extension)
        }) {
            respond_empty(stream, 404, "Not Found");
            return;
        }
    }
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
            Ok(0) => break,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
            Ok(count) => {
                if stream.write_all(&buffer[..count]).is_err() {
                    break;
                }
            }
        }
    }
}

fn capture_request_id(target: &str) -> Option<&str> {
    let id = target.strip_prefix("/capture/")?;
    (!id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
    .then_some(id)
}

fn receive_frame_capture(
    stream: &mut TcpStream,
    reader: &mut BufReader<TcpStream>,
    capture_id: &str,
    content_length: Option<usize>,
    content_type: Option<&str>,
    captures: &Mutex<HashMap<String, PendingCapture>>,
) {
    let Some(length) = content_length.filter(|length| *length > 0) else {
        respond_empty(stream, 411, "Length Required");
        return;
    };
    if length > MAX_CAPTURE_PNG_BYTES {
        respond_empty(stream, 413, "Payload Too Large");
        return;
    }
    let mut bytes = vec![0; length];
    if reader.read_exact(&mut bytes).is_err() {
        respond_empty(stream, 400, "Bad Request");
        return;
    }
    let result = match content_type.unwrap_or_default() {
        "image/png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Ok(bytes),
        "image/png" => Err("Le moteur du Studio a produit une image PNG invalide.".into()),
        "application/json" => serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|value| value.get("error")?.as_str().map(str::to_owned))
            .map_or_else(
                || Err("La capture de l’image du montage a échoué.".into()),
                Err,
            ),
        _ => Err("Le lecteur a envoyé un format d’image non pris en charge.".into()),
    };
    let request = captures.lock().ok().and_then(|mut captures| {
        let request = captures.remove(capture_id)?;
        (request.expires_at > Instant::now()).then_some(request)
    });
    let Some(request) = request else {
        respond_empty(stream, 410, "Gone");
        return;
    };
    let _ = request.sender.send(result);
    respond_empty(stream, 204, "No Content");
}

// Keep import validation, the file picker, MIME and FFprobe codecs coupled here.
#[derive(Clone, Copy)]
pub(super) struct ImageMediaFormat {
    pub(super) extensions: &'static [&'static str],
    pub(super) content_type: &'static str,
    pub(super) ffprobe_codecs: &'static [&'static str],
}

const IMAGE_MEDIA_FORMATS: &[ImageMediaFormat] = &[
    ImageMediaFormat {
        extensions: &["jpg", "jpeg"],
        content_type: "image/jpeg",
        ffprobe_codecs: &["mjpeg"],
    },
    ImageMediaFormat {
        extensions: &["png"],
        content_type: "image/png",
        ffprobe_codecs: &["png"],
    },
    ImageMediaFormat {
        extensions: &["webp"],
        content_type: "image/webp",
        ffprobe_codecs: &["webp"],
    },
];

pub(super) fn image_media_format(extension: &str) -> Option<&'static ImageMediaFormat> {
    IMAGE_MEDIA_FORMATS.iter().find(|format| {
        format
            .extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
    })
}

pub(super) fn supported_image_extensions() -> Vec<&'static str> {
    IMAGE_MEDIA_FORMATS
        .iter()
        .flat_map(|format| format.extensions.iter().copied())
        .collect()
}

fn media_content_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    if let Some(image_format) = image_media_format(extension) {
        return image_format.content_type;
    }
    match extension.to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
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
    use super::{MediaServer, parse_range, player_document};
    use std::{
        fs,
        io::{Read, Write},
        net::TcpStream,
        time::Duration,
    };

    #[test]
    fn byte_ranges_are_bounded_and_support_suffixes() {
        assert_eq!(parse_range("bytes=4-7", 10), Ok(Some((4, 7))));
        assert_eq!(parse_range("bytes=7-", 10), Ok(Some((7, 9))));
        assert_eq!(parse_range("bytes=-3", 10), Ok(Some((7, 9))));
        assert!(parse_range("bytes=10-", 10).is_err());
        assert!(parse_range("bytes=1-2,4-5", 10).is_err());
    }

    #[test]
    fn prepared_media_survives_pruning_before_publication() {
        let root =
            std::env::temp_dir().join(format!("studio-media-prepare-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("source.mp4");
        fs::write(&path, b"0123456789").unwrap();
        let server = MediaServer::start(&root).unwrap();
        let registration = server.registration_handle();
        let prepared = registration
            .prepare(&path, &super::hash_file(&path).unwrap())
            .unwrap();
        server.retain_media_tokens(&Default::default());
        let token = registration.publish(prepared).unwrap();
        let mut stream =
            TcpStream::connect_timeout(&server.address, Duration::from_secs(2)).unwrap();
        write!(stream, "GET /media/{token} HTTP/1.1\r\nHost: localhost\r\nRange: bytes=0-3\r\nConnection: close\r\n\r\n").unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 206 Partial Content"));
        assert!(response.ends_with("0123"));
        drop(server);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn loopback_media_server_preserves_and_validates_supported_image_extensions() {
        let root = std::env::temp_dir().join(format!(
            "studio-image-extension-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).expect("create temporary media root");
        let server = MediaServer::start(&root).expect("start local media server");
        assert_eq!(
            super::supported_image_extensions(),
            vec!["jpg", "jpeg", "png", "webp"]
        );

        for (source_extension, url_extension, content_type) in [
            ("JPG", "jpg", "image/jpeg"),
            ("jpeg", "jpeg", "image/jpeg"),
            ("PNG", "png", "image/png"),
            ("WebP", "webp", "image/webp"),
        ] {
            let path = root.join(format!("image.{source_extension}"));
            fs::write(&path, b"image-bytes").expect("write image fixture");
            let token = server
                .register(&path, &super::hash_file(&path).expect("hash image fixture"))
                .expect("register image fixture");
            let url = server.media_url(&token);
            assert_eq!(
                url,
                format!("http://{}/media/{token}.{url_extension}", server.address)
            );

            let response = get_response(&server, &format!("/media/{token}.{url_extension}"));
            assert!(response.starts_with("HTTP/1.1 200 OK"));
            assert!(response.contains(&format!("Content-Type: {content_type}\r\n")));
            assert!(response.ends_with("image-bytes"));

            let legacy_response = get_response(&server, &format!("/media/{token}"));
            assert!(legacy_response.starts_with("HTTP/1.1 200 OK"));

            let mismatched_extension = if url_extension == "png" { "jpg" } else { "png" };
            let mismatch_response =
                get_response(&server, &format!("/media/{token}.{mismatched_extension}"));
            assert!(mismatch_response.starts_with("HTTP/1.1 404 Not Found"));
        }

        drop(server);
        let _ = fs::remove_dir_all(root);
    }

    fn get_response(server: &MediaServer, path: &str) -> String {
        let mut stream = TcpStream::connect_timeout(&server.address, Duration::from_secs(2))
            .expect("connect to loopback media server");
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .expect("write media request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("read media response");
        response
    }

    #[test]
    fn open_ended_video_range_streams_the_complete_file() {
        let root =
            std::env::temp_dir().join(format!("studio-media-full-range-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("source.mp4");
        let contents = vec![0x5a; 3_313_210];
        fs::write(&path, &contents).unwrap();
        let server = MediaServer::start(&root).unwrap();
        let token = server
            .register(&path, &super::hash_file(&path).unwrap())
            .unwrap();
        let mut stream =
            TcpStream::connect_timeout(&server.address, Duration::from_secs(2)).unwrap();
        write!(stream, "GET /media/{token} HTTP/1.1\r\nHost: localhost\r\nRange: bytes=0-\r\nConnection: close\r\n\r\n").unwrap();
        // Hold off reading so the sender must exercise TCP backpressure on
        // Windows before it can complete this multi-megabyte response.
        std::thread::sleep(Duration::from_millis(50));
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let header_end = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("response headers are terminated")
            + 4;
        let headers = std::str::from_utf8(&response[..header_end]).unwrap();
        assert!(headers.starts_with("HTTP/1.1 206 Partial Content"));
        assert!(headers.contains(&format!("Content-Length: {}\r\n", contents.len())));
        assert!(headers.contains(&format!(
            "Content-Range: bytes 0-{}/{}\r\n",
            contents.len() - 1,
            contents.len()
        )));
        let body = &response[header_end..];
        assert_eq!(
            body.len(),
            contents.len(),
            "complete video response body was truncated"
        );
        assert!(body.iter().all(|byte| *byte == 0x5a));
        drop(server);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn player_serves_the_motion_renderer_before_the_composition_renderer() {
        let document = player_document();
        let pixi_index = document
            .find("src=\"/pixi.js\"")
            .expect("Pixi bundle is loaded");
        let motion_index = document
            .find("src=\"/creative-motion-renderer.js\"")
            .expect("motion renderer is loaded");
        let composition_index = document
            .find("src=\"/composition-renderer.js\"")
            .expect("composition renderer is loaded");
        assert!(pixi_index < motion_index && motion_index < composition_index);
        assert!(include_str!("creative-motion-renderer.js").contains("StudioCreativeMotion"));
    }

    #[test]
    fn loopback_media_server_serves_the_motion_renderer_route() {
        let root = std::env::temp_dir().join(format!(
            "studio-motion-script-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).expect("create temporary media root");
        let server = MediaServer::start(&root).expect("start local media server");
        let mut stream = TcpStream::connect_timeout(&server.address, Duration::from_secs(2))
            .expect("connect to loopback server");
        write!(
            stream,
            "GET /creative-motion-renderer.js HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .expect("write motion bundle request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("read motion bundle response");
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Cache-Control: no-cache\r\n"));
        assert!(response.contains("global.StudioCreativeMotion"));
        drop(server);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn loopback_capture_endpoint_returns_the_png_for_its_pending_request() {
        let root =
            std::env::temp_dir().join(format!("studio-capture-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create temporary media root");
        let server = MediaServer::start(&root).expect("start local media server");
        let (capture_id, receiver) = server
            .request_frame_capture()
            .expect("register pending capture");
        let png = b"\x89PNG\r\n\x1a\nunit-test-image";
        let mut stream = TcpStream::connect_timeout(&server.address, Duration::from_secs(2))
            .expect("connect to loopback server");
        write!(
            stream,
            "POST /capture/{capture_id} HTTP/1.1\r\nHost: localhost\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            png.len()
        )
        .expect("write capture request headers");
        stream.write_all(png).expect("write PNG body");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("read capture response");
        assert!(response.starts_with("HTTP/1.1 204 No Content"));
        assert_eq!(
            receiver
                .recv_timeout(Duration::from_secs(2))
                .expect("capture result arrives"),
            Ok(png.to_vec())
        );
        drop(server);
        let _ = fs::remove_dir_all(root);
    }
}
