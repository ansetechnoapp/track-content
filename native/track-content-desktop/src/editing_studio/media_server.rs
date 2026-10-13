use std::{
    collections::HashMap,
    fs::File,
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
}

pub struct MediaServer {
    address: SocketAddr,
    root: PathBuf,
    media: Arc<Mutex<HashMap<String, RegisteredMedia>>>,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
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
        let stopped = Arc::new(AtomicBool::new(false));
        let thread_media = Arc::clone(&media);
        let thread_stopped = Arc::clone(&stopped);
        let thread_root = root.clone();
        let worker = thread::Builder::new()
            .name("editing-studio-media".into())
            .spawn(move || {
                while !thread_stopped.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                            let media = Arc::clone(&thread_media);
                            let root = thread_root.clone();
                            let _ = thread::Builder::new()
                                .name("editing-studio-range".into())
                                .spawn(move || serve_request(&mut stream, &root, &media));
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
        let path = path
            .canonicalize()
            .map_err(|error| format!("La version vidéo ne peut pas être ouverte : {error}"))?;
        if !path.is_file() || !path.starts_with(&self.root) {
            return Err("Le lecteur n’ouvre que des vidéos publiées dans le dossier Desktop contrôlé du Studio.".into());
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
                },
            );
        Ok(token)
    }

    pub fn media_url(&self, token: &str) -> String {
        format!("http://{}/media/{}", self.address, token)
    }

    pub fn clear_media(&self) {
        if let Ok(mut entries) = self.media.lock() {
            entries.clear();
        }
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
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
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
            }
        }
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
        "HTTP/1.1 {status}\r\nContent-Type: video/mp4\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n"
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
    r#"<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; media-src http://127.0.0.1:*; connect-src http://127.0.0.1:*"><style>html,body{margin:0;width:100%;height:100%;overflow:hidden;background:#080d0f}video{width:100%;height:100%;object-fit:contain;background:#080d0f}</style></head><body><video id="video" playsinline preload="metadata"></video><script>
const video=document.getElementById('video');let revision=0;let generation=0;let frameCount=0;let lastPost=0;
function post(message){message.generation=generation;try{window.chrome.webview.postMessage(JSON.stringify(message))}catch(_){}}
function scheduleFrameCallback(){const expected=revision;video.requestVideoFrameCallback((now,meta)=>{if(expected!==revision){scheduleFrameCallback();return}frameCount=meta.presentedFrames||frameCount+1;const current=performance.now();if(current-lastPost>32){post({type:'presented',mediaTime:meta.mediaTime,presentedFrames:frameCount});lastPost=current}scheduleFrameCallback()})}
if(video.requestVideoFrameCallback)scheduleFrameCallback();else{const tick=(expected)=>{if(expected!==revision)return;if(!video.paused){frameCount++;post({type:'presented',mediaTime:video.currentTime,presentedFrames:frameCount});requestAnimationFrame(()=>tick(expected))}};video.addEventListener('play',()=>tick(revision))}
video.addEventListener('ended',()=>post({type:'ended',mediaTime:video.currentTime,presentedFrames:frameCount}));video.addEventListener('playing',()=>post({type:'playing'}));video.addEventListener('pause',()=>post({type:'paused'}));video.addEventListener('error',()=>post({type:'error',code:video.error?.code||0}));video.addEventListener('loadedmetadata',()=>post({type:'metadata',duration:video.duration,videoWidth:video.videoWidth,videoHeight:video.videoHeight}));
window.tcSetSource=(url,time,nextGeneration)=>{revision++;generation=nextGeneration;video.pause();video.src=url;video.load();const expected=revision;if(Number.isFinite(time)&&time>0){video.addEventListener('loadedmetadata',()=>{if(expected===revision)video.currentTime=time},{once:true})}};
window.tcClearSource=(nextGeneration)=>{revision++;generation=nextGeneration;video.pause();video.removeAttribute('src');video.load()};
window.tcCommand=(name,value)=>{switch(name){case'play':video.play().catch(()=>post({type:'error',code:video.error?.code||0}));break;case'pause':video.pause();break;case'seek':video.currentTime=Math.max(0,Math.min(video.duration||0,value));break;case'mute':video.muted=Boolean(value);break;case'volume':video.volume=Math.max(0,Math.min(1,value));break;case'fit':video.style.objectFit='contain';video.style.width='100%';video.style.height='100%';video.style.maxWidth='none';video.style.maxHeight='none';break;case'actual':video.style.objectFit='none';video.style.width='auto';video.style.height='auto';video.style.maxWidth='100%';video.style.maxHeight='100%';break;case'stop':video.pause();video.currentTime=0;break}};
</script></body></html>"#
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
