use std::{
    collections::VecDeque,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

const DEFAULT_RING_FRAMES: usize = 15;
const MAX_RECYCLED_FRAME_BUFFERS: usize = 3;
pub(crate) const MAX_PREVIEW_LONG_EDGE: u32 = 1920;

#[derive(Clone, Debug)]
pub(crate) struct DecodedFrame {
    pub(crate) pts_us: i64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba_data: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct VideoTrackRingBuffer {
    frames: Mutex<VecDeque<DecodedFrame>>,
    free_buffers: Mutex<Vec<Vec<u8>>>,
    max_frames: usize,
}

impl VideoTrackRingBuffer {
    pub(crate) fn new(max_frames: usize) -> Self {
        Self {
            frames: Mutex::new(VecDeque::with_capacity(max_frames.max(1))),
            free_buffers: Mutex::new(Vec::with_capacity(MAX_RECYCLED_FRAME_BUFFERS)),
            max_frames: max_frames.max(1),
        }
    }

    pub(crate) fn push_latest(&self, frame: DecodedFrame) {
        let Ok(mut frames) = self.frames.lock() else {
            return;
        };
        while frames.len() >= self.max_frames {
            if let Some(frame) = frames.pop_front() {
                self.recycle_bytes(frame.rgba_data);
            }
        }
        frames.push_back(frame);
    }

    fn acquire_buffer(&self, length: usize) -> Vec<u8> {
        let mut buffer = self
            .free_buffers
            .lock()
            .ok()
            .and_then(|mut buffers| buffers.pop())
            .unwrap_or_default();
        buffer.resize(length, 0);
        buffer
    }

    pub(crate) fn recycle_frame(&self, frame: DecodedFrame) {
        self.recycle_bytes(frame.rgba_data);
    }

    fn recycle_bytes(&self, buffer: Vec<u8>) {
        if let Ok(mut buffers) = self.free_buffers.lock()
            && buffers.len() < MAX_RECYCLED_FRAME_BUFFERS
        {
            buffers.push(buffer);
        }
    }

    pub(crate) fn pop_latest_at_or_before(&self, time_us: i64) -> Option<DecodedFrame> {
        let mut frames = self.frames.lock().ok()?;
        let mut latest = None;
        while frames.front().is_some_and(|frame| frame.pts_us <= time_us) {
            if let Some(frame) = frames.pop_front() {
                if let Some(previous) = latest.replace(frame) {
                    self.recycle_bytes(previous.rgba_data);
                }
            }
        }
        latest
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.frames.lock().map_or(0, |frames| frames.len())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct VideoDecodeRequest {
    pub(crate) ffmpeg: PathBuf,
    pub(crate) asset_path: PathBuf,
    pub(crate) source_in_us: i64,
    pub(crate) start_timeline_us: i64,
    pub(crate) duration_us: i64,
    pub(crate) playback_rate: f64,
    pub(crate) fps_num: u32,
    pub(crate) fps_den: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) realtime: bool,
    pub(crate) single_frame: bool,
    pub(crate) subtle_look: bool,
}

pub(crate) fn preview_dimensions(width: u32, height: u32) -> (u32, u32) {
    let long_edge = width.max(height);
    if long_edge <= MAX_PREVIEW_LONG_EDGE || long_edge == 0 {
        return (width, height);
    }
    let scale = MAX_PREVIEW_LONG_EDGE as f64 / long_edge as f64;
    let scaled = |value: u32| ((value as f64 * scale).round() as u32).max(2) & !1;
    (scaled(width), scaled(height))
}

pub(crate) fn preview_dimensions_capped(
    width: u32,
    height: u32,
    max_long_edge: u32,
) -> (u32, u32) {
    let cap = max_long_edge.clamp(240, MAX_PREVIEW_LONG_EDGE);
    let long_edge = width.max(height);
    if long_edge <= cap || long_edge == 0 {
        return (width, height);
    }
    let scale = cap as f64 / long_edge as f64;
    let scaled = |value: u32| ((value as f64 * scale).round() as u32).max(2) & !1;
    (scaled(width), scaled(height))
}

pub(crate) struct AsyncClipDecoder {
    pub(crate) ring: Arc<VideoTrackRingBuffer>,
    pub(crate) realtime: bool,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    error_rx: mpsc::Receiver<String>,
}

struct DecodeAttempt {
    produced: usize,
    error: Option<String>,
}

impl AsyncClipDecoder {
    pub(crate) fn spawn(clip_id: String, request: VideoDecodeRequest) -> Result<Self, String> {
        let dimensions = frame_dimensions(request.width, request.height)?;
        let fps_num = request.fps_num.max(1);
        let fps_den = request.fps_den.max(1);
        let frame_duration_us = (u64::from(fps_den) * 1_000_000 / u64::from(fps_num)).max(1) as i64;
        let ring = Arc::new(VideoTrackRingBuffer::new(DEFAULT_RING_FRAMES));
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(Mutex::new(None));
        let worker_ring = ring.clone();
        let worker_stop = stop.clone();
        let worker_child = child.clone();
        let (error_tx, error_rx) = mpsc::channel();
        let thread_clip_id = clip_id.clone();
        let hardware_decode =
            cfg!(windows) && !prefers_software_decode_for_alpha(&request.asset_path);
        let realtime = request.realtime;
        thread::Builder::new()
            .name(format!("studio-video-decode-{thread_clip_id}"))
            .spawn(move || {
                let mut attempt = run_decoder_attempt(
                    &request,
                    dimensions,
                    frame_duration_us,
                    hardware_decode,
                    &worker_stop,
                    &worker_child,
                    &worker_ring,
                );
                if attempt.produced == 0 && hardware_decode && !worker_stop.load(Ordering::Acquire)
                {
                    attempt = run_decoder_attempt(
                        &request,
                        dimensions,
                        frame_duration_us,
                        false,
                        &worker_stop,
                        &worker_child,
                        &worker_ring,
                    );
                }
                if !worker_stop.load(Ordering::Acquire)
                    && let Some(error) = attempt.error
                {
                    let _ = error_tx.send(error);
                }
                let _ = thread_clip_id;
            })
            .map_err(|error| format!("Impossible de démarrer le décodeur vidéo : {error}"))?;
        Ok(Self {
            ring,
            realtime,
            stop,
            child,
            error_rx,
        })
    }

    pub(crate) fn take_error(&self) -> Option<String> {
        self.error_rx.try_recv().ok()
    }
}

impl Drop for AsyncClipDecoder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Ok(mut child) = self.child.lock()
            && let Some(child) = child.as_mut()
        {
            let _ = child.kill();
        }
    }
}

fn run_decoder_attempt(
    request: &VideoDecodeRequest,
    (width, height, bytes_per_frame): (u32, u32, usize),
    frame_duration_us: i64,
    hardware_decode: bool,
    stop: &AtomicBool,
    child_slot: &Mutex<Option<Child>>,
    ring: &VideoTrackRingBuffer,
) -> DecodeAttempt {
    let mut command = crate::system_command::background_command(&request.ffmpeg);
    command.arg("-hide_banner").arg("-loglevel").arg("error");
    if hardware_decode {
        command.arg("-hwaccel").arg("d3d11va");
    }
    if request.realtime && !request.single_frame {
        command.arg("-re");
    }
    command
        .arg("-threads")
        .arg("2")
        .arg("-filter_threads")
        .arg("2")
        .arg("-ss")
        .arg(seconds_arg(request.source_in_us))
        .arg("-i")
        .arg(&request.asset_path)
        .arg("-an")
        .arg("-sn")
        .arg("-dn");
    let rate = if request.playback_rate.is_finite() {
        request.playback_rate.clamp(0.1, 8.0)
    } else {
        1.0
    };
    let fps = format!("{}/{}", request.fps_num.max(1), request.fps_den.max(1));
    let filters = preview_filter_chain(request, width, height, rate, &fps);
    command
        .arg("-vf")
        .arg(filters)
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("-f")
        .arg("rawvideo");
    if request.single_frame {
        command.arg("-frames:v").arg("1");
    } else {
        command.arg("-t").arg(seconds_arg(request.duration_us));
    }
    command
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return DecodeAttempt {
                produced: 0,
                error: Some(format!("Impossible de lancer FFmpeg : {error}")),
            };
        }
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return DecodeAttempt {
            produced: 0,
            error: Some("FFmpeg n’a pas ouvert le flux vidéo de sortie.".to_owned()),
        };
    };
    let stderr = child.stderr.take();
    let stderr_reader = thread::spawn(move || {
        let mut output = Vec::new();
        if let Some(stderr) = stderr {
            let _ = stderr.take(64 * 1024).read_to_end(&mut output);
        }
        String::from_utf8_lossy(&output).trim().to_owned()
    });
    if let Ok(mut slot) = child_slot.lock() {
        *slot = Some(child);
    } else {
        let _ = child.kill();
        let _ = child.wait();
        drop(stdout);
        let _ = stderr_reader.join();
        return DecodeAttempt {
            produced: 0,
            error: Some("Le verrou du décodeur vidéo est indisponible.".to_owned()),
        };
    }

    let mut produced = 0usize;
    let mut frame_index = 0i64;
    let mut bytes = ring.acquire_buffer(bytes_per_frame);
    while !stop.load(Ordering::Acquire) {
        match stdout.read_exact(&mut bytes) {
            Ok(()) => {
                let pts_us = request
                    .start_timeline_us
                    .saturating_add(frame_index.saturating_mul(frame_duration_us));
                ring.push_latest(DecodedFrame {
                    pts_us,
                    width,
                    height,
                    rgba_data: std::mem::replace(&mut bytes, ring.acquire_buffer(bytes_per_frame)),
                });
                produced = produced.saturating_add(1);
                frame_index = frame_index.saturating_add(1);
                if request.single_frame {
                    break;
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    ring.recycle_bytes(bytes);
    drop(stdout);

    let status = if let Ok(mut slot) = child_slot.lock()
        && let Some(mut child) = slot.take()
    {
        if stop.load(Ordering::Acquire) {
            let _ = child.kill();
        }
        child.wait().ok()
    } else {
        None
    };
    let stderr = stderr_reader.join().unwrap_or_default();
    let error = if stop.load(Ordering::Acquire) {
        None
    } else {
        match status {
            Some(status) if !status.success() => Some(if stderr.is_empty() {
                format!("FFmpeg a quitté avec le statut {status}.")
            } else {
                stderr
            }),
            _ if produced == 0 => Some(if stderr.is_empty() {
                "FFmpeg n’a fourni aucune image vidéo à cette position.".to_owned()
            } else {
                stderr
            }),
            _ => None,
        }
    };
    DecodeAttempt { produced, error }
}

fn preview_filter_chain(
    request: &VideoDecodeRequest,
    width: u32,
    height: u32,
    rate: f64,
    fps: &str,
) -> String {
    let mut filters = vec![
        format!("setpts=PTS/{rate:.6}"),
        format!("fps={fps}"),
        format!("scale={width}:{height}:flags=bilinear"),
    ];
    if request.subtle_look {
        filters.push(
            "hue=s=1.02,colorlevels=rimin=0.01923:rimax=0.98077:gimin=0.01923:gimax=0.98077:bimin=0.01923:bimax=0.98077"
                .to_owned(),
        );
    }
    filters.push("format=rgba".to_owned());
    filters.join(",")
}

fn frame_dimensions(width: u32, height: u32) -> Result<(u32, u32, usize), String> {
    if width == 0 || height == 0 || width > 7680 || height > 4320 {
        return Err(format!("Dimensions vidéo invalides : {width} × {height}."));
    }
    let bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .ok_or_else(|| "La taille de frame vidéo dépasse la capacité mémoire.".to_owned())?;
    Ok((width, height, bytes))
}

fn seconds_arg(time_us: i64) -> String {
    format!("{:.6}", time_us.max(0) as f64 / 1_000_000.0)
}

fn prefers_software_decode_for_alpha(asset_path: &Path) -> bool {
    asset_path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("webm"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        DecodedFrame, VideoTrackRingBuffer, frame_dimensions, prefers_software_decode_for_alpha,
    };

    fn frame(pts_us: i64) -> DecodedFrame {
        DecodedFrame {
            pts_us,
            width: 1,
            height: 1,
            rgba_data: vec![0; 4],
        }
    }

    #[test]
    fn bounded_ring_drops_oldest_frames_and_keeps_newest() {
        let ring = VideoTrackRingBuffer::new(3);
        for pts in [0, 10, 20, 30] {
            ring.push_latest(frame(pts));
        }

        assert_eq!(ring.len(), 3);
        assert_eq!(
            ring.pop_latest_at_or_before(20).map(|frame| frame.pts_us),
            Some(20)
        );
        assert_eq!(
            ring.pop_latest_at_or_before(30).map(|frame| frame.pts_us),
            Some(30)
        );
        assert!(ring.pop_latest_at_or_before(30).is_none());
    }

    #[test]
    fn rejects_zero_or_excessive_video_dimensions_before_allocating() {
        assert!(frame_dimensions(0, 1080).is_err());
        assert!(frame_dimensions(7680, 4320).is_ok());
        assert!(frame_dimensions(7681, 4320).is_err());
    }

    #[test]
    fn alpha_webm_uses_the_software_video_decoder() {
        assert!(prefers_software_decode_for_alpha(Path::new("scene.webm")));
        assert!(prefers_software_decode_for_alpha(Path::new("SCENE.WEBM")));
        assert!(!prefers_software_decode_for_alpha(Path::new("scene.mp4")));
    }

    #[test]
    fn subtle_preview_look_is_part_of_the_decoder_filter_chain_only_when_enabled() {
        let mut request = super::VideoDecodeRequest {
            ffmpeg: Path::new("ffmpeg").into(),
            asset_path: Path::new("video.mp4").into(),
            source_in_us: 0,
            start_timeline_us: 0,
            duration_us: 1_000_000,
            playback_rate: 1.0,
            fps_num: 30,
            fps_den: 1,
            width: 1280,
            height: 720,
            realtime: true,
            single_frame: false,
            subtle_look: false,
        };
        assert_eq!(
            super::preview_filter_chain(&request, 1280, 720, 1.0, "30/1"),
            "setpts=PTS/1.000000,fps=30/1,scale=1280:720:flags=bilinear,format=rgba"
        );
        request.subtle_look = true;
        assert_eq!(
            super::preview_filter_chain(&request, 1280, 720, 1.0, "30/1"),
            "setpts=PTS/1.000000,fps=30/1,scale=1280:720:flags=bilinear,hue=s=1.02,colorlevels=rimin=0.01923:rimax=0.98077:gimin=0.01923:gimax=0.98077:bimin=0.01923:bimax=0.98077,format=rgba"
        );
    }
}
