import { renderFrame } from "/composition.js";

const configElement = document.getElementById("config");
const config = JSON.parse(configElement.textContent);

async function post(path, body, contentType = "text/plain") {
  const response = await fetch(path, { method: "POST", headers: { "Content-Type": contentType }, body });
  if (!response.ok) throw new Error(await response.text());
  return response;
}

async function loadAsset(descriptor, index) {
  if (descriptor.type === "image") {
    const response = await fetch(`/asset/${index}`);
    if (!response.ok) throw new Error(`Image locale indisponible : ${descriptor.id}`);
    return { id: descriptor.id, type: descriptor.type, image: await createImageBitmap(await response.blob()) };
  }

  const video = document.createElement("video");
  video.muted = true;
  video.playsInline = true;
  video.preload = "auto";
  video.src = `/asset/${index}`;
  await new Promise((resolve, reject) => {
    let metadataReady = false;
    let frameReady = false;
    const complete = () => { if (metadataReady && frameReady) resolve(); };
    video.addEventListener("loadedmetadata", () => {
      if (!Number.isFinite(video.duration) || video.duration <= 0) {
        reject(new Error(`Durée vidéo locale invalide : ${descriptor.id}`));
        return;
      }
      metadataReady = true;
      complete();
    }, { once: true });
    video.addEventListener("loadeddata", () => { frameReady = true; complete(); }, { once: true });
    video.addEventListener("error", () => reject(new Error(`Vidéo locale illisible : ${descriptor.id}`)), { once: true });
    video.load();
  });

  return {
    id: descriptor.id,
    type: "video",
    element: video,
    durationSeconds: video.duration,
    async seek(seconds) {
      const time = Math.max(0, Math.min(video.duration - 0.001, seconds));
      if (video.readyState >= 2 && Math.abs(video.currentTime - time) < 1 / (config.fps * 2)) return video;
      await new Promise((resolve, reject) => {
        video.addEventListener("seeked", resolve, { once: true });
        video.addEventListener("error", () => reject(new Error(`Échec de lecture vidéo : ${descriptor.id}`)), { once: true });
        video.currentTime = time;
      });
      return video;
    },
  };
}

async function encode() {
  if (typeof renderFrame !== "function") throw new Error("La composition doit exporter renderFrame(ctx, frameIndex, timeSeconds, assets, config).");
  if (!("VideoEncoder" in window) || !("VideoFrame" in window)) throw new Error("VideoEncoder/VideoFrame WebCodecs indisponible.");
  const assets = await Promise.all(config.assets.map(loadAsset));
  const canvas = document.getElementById("c");
  const context = canvas.getContext("2d", { alpha: false, colorSpace: "srgb" });
  if (!context) throw new Error("Canvas 2D sRGB indisponible.");

  if (Number.isInteger(config.styleFrameIndex)) {
    const frameIndex = config.styleFrameIndex;
    if (frameIndex < 0 || frameIndex >= config.frames) throw new Error("L’index de frame de conception est hors de la composition.");
    const timeSeconds = frameIndex / config.fps;
    await Promise.all(assets.filter((asset) => asset.type === "video").map((asset) => asset.seek(timeSeconds)));
    await renderFrame(context, frameIndex, timeSeconds, assets, config);
    const png = await new Promise((resolve, reject) => canvas.toBlob((blob) => blob ? resolve(blob) : reject(new Error("Impossible d’encoder la frame en PNG.")), "image/png"));
    await post("/styleframe", await png.arrayBuffer(), "image/png");
    document.body.dataset.status = "complete";
    return;
  }

  const encoderConfig = {
    codec: "avc1.640028",
    width: config.width,
    height: config.height,
    bitrate: config.bitrate,
    bitrateMode: "variable",
    framerate: config.fps,
    hardwareAcceleration: "prefer-hardware",
    latencyMode: "quality",
    avc: { format: "annexb" },
  };
  const supported = await VideoEncoder.isConfigSupported(encoderConfig);
  if (!supported.supported) throw new Error("Configuration H.264 WebCodecs non prise en charge.");

  const chunks = [];
  let totalBytes = 0;
  let encoderError = null;
  const encoder = new VideoEncoder({
    output(chunk) {
      const bytes = new Uint8Array(chunk.byteLength);
      chunk.copyTo(bytes);
      chunks.push(bytes);
      totalBytes += bytes.byteLength;
    },
    error(error) { encoderError = error; },
  });
  encoder.configure(supported.config);

  for (let frameIndex = 0; frameIndex < config.frames; frameIndex += 1) {
    await renderFrame(context, frameIndex, frameIndex / config.fps, assets, config);
    const frame = new VideoFrame(canvas, {
      timestamp: Math.round(frameIndex * 1_000_000 / config.fps),
      duration: Math.round(1_000_000 / config.fps),
    });
    encoder.encode(frame, { keyFrame: frameIndex === 0 || frameIndex % Math.max(1, config.fps * 5) === 0 });
    frame.close();
    if (encoderError) throw encoderError;
    if (encoder.encodeQueueSize > 8) await new Promise((resolve) => encoder.addEventListener("dequeue", resolve, { once: true }));
    if (frameIndex % config.fps === 0) {
      await post("/progress", `${frameIndex + 1}/${config.frames}`);
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
  }

  await encoder.flush();
  if (encoderError) throw encoderError;
  encoder.close();
  const result = new Uint8Array(totalBytes);
  let offset = 0;
  for (const chunk of chunks) { result.set(chunk, offset); offset += chunk.length; }
  await post("/upload", result, "application/octet-stream");
  document.body.dataset.status = "complete";
}

encode().catch(async (error) => {
  document.body.dataset.status = "failed";
  document.body.dataset.error = String(error?.stack || error);
  try { await post("/error", document.body.dataset.error); } catch { /* The runner may already be closing the local server. */ }
});
