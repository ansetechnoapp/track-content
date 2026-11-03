(() => {
  "use strict";

  const params = new URLSearchParams(location.search);
  const token = params.get("token") || "";
  const status = document.querySelector("#status");
  const title = document.querySelector("#title");
  const progress = document.querySelector("#progress");
  const errorBox = document.querySelector("#error");
  const preview = document.querySelector("#preview");
  const stageElement = document.querySelector("#stage");
  let app = null;

  async function api(path, options = {}) {
    const response = await fetch(`${path}${path.includes("?") ? "&" : "?"}token=${encodeURIComponent(token)}`, {
      ...options,
      headers: { ...(options.headers || {}), ...(options.body instanceof Blob ? {} : { "Content-Type": "application/json" }) },
    });
    const text = await response.text();
    let payload;
    try { payload = text ? JSON.parse(text) : {}; } catch { payload = { message: text }; }
    if (!response.ok) throw new Error(payload.error || payload.message || `Réponse locale ${response.status}.`);
    return payload;
  }

  async function postProgress(fields) {
    try { await api("/progress", { method: "POST", body: JSON.stringify(fields) }); } catch { /* the final server receipt remains authoritative */ }
  }

  function smoothstep(value) {
    const t = Math.max(0, Math.min(1, value));
    return t * t * (3 - 2 * t);
  }

  function lerp(a, b, t) { return Number(a || 0) + (Number(b || 0) - Number(a || 0)) * t; }

  function drawParticles(graphics, type, timeInScene, width, height) {
    graphics.clear();
    if (!type) return;
    const count = type === "pumice" ? 7 : type === "lapilli" ? 13 : 8;
    for (let index = 0; index < count; index += 1) {
      const x = (index * 131 + 37) % width;
      if (type === "dust") {
        const life = Math.min(1, timeInScene / 0.45);
        const y = height * 0.28 + index * 11 - timeInScene * (15 + (index % 3) * 5);
        const radius = 1 + (index % 3) * 0.45;
        graphics.circle(x + Math.sin(index * 1.7 + timeInScene * 2) * 4, y, radius)
          .fill({ color: 0xd9c9af, alpha: Math.max(0, 0.26 * (1 - life)) });
      } else {
        const speed = type === "pumice" ? 38 : 29;
        const y = -8 + ((timeInScene * speed + index * 43) % (height + 20));
        const radius = (type === "pumice" ? 1.3 : 1.8) + (index % 3) * 0.55;
        const alpha = type === "pumice" ? 0.62 : 0.48;
        graphics.circle(x + Math.sin(index * 2.1) * 5, y, radius)
          .fill({ color: 0xe9ddc7, alpha });
      }
    }
  }

  function loadTexture(url) {
    return new Promise((resolve, reject) => {
      const image = new Image();
      image.crossOrigin = "anonymous";
      image.decoding = "async";
      let settled = false;
      const timer = setTimeout(() => finish(new Error("Le chargement d’une image de la planche a dépassé 60 secondes.")), 60_000);
      function finish(error, texture = null) {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        image.removeEventListener("load", onLoad);
        image.removeEventListener("error", onError);
        if (error) reject(error);
        else resolve(texture);
      }
      function onLoad() {
        if (image.naturalWidth < 1 || image.naturalHeight < 1) return finish(new Error("Une image de la planche est vide."));
        try {
          const texture = PIXIStudio.Texture.from(image);
          if (!texture?.width || !texture?.height) return finish(new Error("Pixi n’a pas créé de texture valide pour une image."));
          finish(null, texture);
        } catch (error) {
          finish(error instanceof Error ? error : new Error(String(error)));
        }
      }
      function onError() { finish(new Error("Une image locale de la planche n’a pas pu être décodée.")); }
      image.addEventListener("load", onLoad, { once: true });
      image.addEventListener("error", onError, { once: true });
      image.src = url;
      if (image.complete && image.naturalWidth > 0) onLoad();
    });
  }

  async function render() {
    if (!token) throw new Error("Jeton de rendu local manquant.");
    const boot = await api("/bootstrap");
    const manifest = boot.manifest;
    const width = manifest.output.width;
    const height = manifest.output.height;
    const outputWidth = boot.renderWidth;
    const outputHeight = boot.renderHeight;
    const renderScale = boot.renderScale;
    const fps = manifest.output.fps;
    const totalFrames = Math.round(manifest.output.durationSeconds * fps);
    title.textContent = manifest.name;

    if (!window.PIXIStudio) throw new Error("Le bundle PixiJS local ne s’est pas chargé.");
    if (!window.VideoEncoder || !window.VideoFrame) throw new Error("Ce navigateur ne fournit pas WebCodecs VideoEncoder.");

    app = new PIXIStudio.Application();
    await app.init({
      width: outputWidth, height: outputHeight, preference: "webgl", preferWebGLVersion: 2,
      powerPreference: "high-performance", antialias: true,
      autoStart: false, sharedTicker: false, preserveDrawingBuffer: true,
      backgroundColor: 0x080d0f, resolution: 1,
    });
    if (app.canvas.width !== outputWidth || app.canvas.height !== outputHeight) {
      throw new Error("Le canvas PixiJS ne correspond pas aux dimensions réduites préparées avant l’encodage.");
    }
    const gl = app.canvas.getContext("webgl2");
    if (!gl) throw new Error("PixiJS n’a pas obtenu de contexte WebGL 2 dans ce navigateur.");
    app.ticker.stop();
    app.canvas.setAttribute("aria-label", "Aperçu animé");
    app.canvas.style.width = "100%";
    app.canvas.style.height = "100%";
    stageElement.replaceChildren(app.canvas);

    const stage = new PIXIStudio.Container();
    const background = new PIXIStudio.Sprite(PIXIStudio.Texture.EMPTY);
    background.anchor.set(0.5);
    background.position.set(width / 2, height / 2);
    const overlay = new PIXIStudio.Sprite(PIXIStudio.Texture.EMPTY);
    overlay.anchor.set(0.5);
    overlay.position.set(width / 2, height / 2);
    overlay.width = width;
    overlay.height = height;
    const particleLayer = new PIXIStudio.Graphics();
    stage.scale.set(renderScale);
    stage.position.set(
      (outputWidth - width * renderScale) / 2,
      (outputHeight - height * renderScale) / 2,
    );
    stage.addChild(background, particleLayer, overlay);
    app.stage.addChild(stage);

    let loadedAssets = 0;
    const totalAssets = manifest.scenes.reduce((count, scene) => count + 1 + (scene.overlayUrl ? 1 : 0), 0);
    function assetLoaded() {
      loadedAssets += 1;
      progress.value = loadedAssets / totalAssets;
      status.textContent = `Préchargement des images · ${loadedAssets} / ${totalAssets}`;
    }
    status.textContent = `Préchargement des images · 0 / ${totalAssets}`;
    const scenes = await Promise.all(manifest.scenes.map(async (scene) => {
      const texture = await loadTexture(scene.imageUrl);
      if (!texture?.width || !texture?.height) throw new Error(`L’image de la scène ${scene.order} n’a pas été chargée correctement.`);
      assetLoaded();
      const coverScale = Math.max(width / texture.width, height / texture.height);
      const captionTexture = scene.overlayUrl ? await loadTexture(scene.overlayUrl) : null;
      if (scene.overlayUrl && (!captionTexture?.width || !captionTexture?.height)) throw new Error(`Le bandeau de la scène ${scene.order} n’a pas été chargé correctement.`);
      if (captionTexture) assetLoaded();
      return { ...scene, texture, captionTexture, coverScale };
    }));
    progress.value = 0;

    const requestedConfigs = ["avc1.42001E", "avc1.4D401E", "avc1.64001E"].map((codec) => ({
      codec, width: outputWidth, height: outputHeight, bitrate: 1_500_000, framerate: fps,
      hardwareAcceleration: "prefer-hardware", avc: { format: "annexb" },
    }));
    let encoderConfig = null;
    for (const candidate of requestedConfigs) {
      try {
        const support = await VideoEncoder.isConfigSupported(candidate);
        if (support.supported) { encoderConfig = support.config; break; }
      } catch { /* try the next standards-based H.264 profile */ }
    }
    if (!encoderConfig) throw new Error("Aucun profil H.264 Annex B compatible n’est disponible dans VideoEncoder.");

    await api("/preflight", { method: "POST", body: JSON.stringify({
      ok: true, pixiVersion: PIXIStudio.VERSION, webglVersion: 2,
      renderer: gl.getParameter(gl.RENDERER) || "inconnu",
      encoder: encoderConfig.codec, width: app.canvas.width, height: app.canvas.height, fps, totalFrames,
      hardwareAccelerationRequested: encoderConfig.hardwareAcceleration || "default",
    }) });

    const chunks = [];
    let chunkBytes = 0;
    let encoderError = null;
    const encoder = new VideoEncoder({
      output(chunk) {
        const bytes = new Uint8Array(chunk.byteLength);
        chunk.copyTo(bytes);
        chunks.push(bytes);
        chunkBytes += bytes.byteLength;
      },
      error(error) { encoderError = error; },
    });
    encoder.configure(encoderConfig);
    status.textContent = `Rendu PixiJS · ${encoderConfig.codec} · 0 / ${totalFrames} images`;
    progress.value = 0;
    const frameDurationUs = Math.round(1_000_000 / fps);

    for (let frameIndex = 0; frameIndex < totalFrames; frameIndex += 1) {
      if (encoderError) throw encoderError;
      const timeSeconds = frameIndex / fps;
      const scene = scenes.find((entry) => timeSeconds >= entry.startSeconds
        && timeSeconds < entry.startSeconds + entry.durationSeconds) || scenes.at(-1);
      const localSeconds = Math.max(0, Math.min(scene.durationSeconds, timeSeconds - scene.startSeconds));
      const eased = smoothstep(localSeconds / scene.durationSeconds);
      const motion = scene.motion || {};
      const zoom = lerp(motion.zoomStart ?? 1, motion.zoomEnd ?? 1, eased);
      let panX = lerp(motion.panXStart ?? 0, motion.panXEnd ?? 0, eased);
      let panY = lerp(motion.panYStart ?? 0, motion.panYEnd ?? 0, eased);
      if (motion.shakePixels && localSeconds < motion.shakeSeconds) {
        const damping = 1 - localSeconds / motion.shakeSeconds;
        panX += Math.sin(localSeconds * Math.PI * 2 * 8) * motion.shakePixels * damping;
        panY += Math.cos(localSeconds * Math.PI * 2 * 6) * motion.shakePixels * 0.42 * damping;
      }

      background.texture = scene.texture;
      background.scale.set(scene.coverScale * zoom);
      background.position.set(width / 2 + panX, height / 2 + panY);
      overlay.texture = scene.captionTexture || PIXIStudio.Texture.EMPTY;
      overlay.visible = Boolean(scene.captionTexture);
      overlay.width = width;
      overlay.height = height;
      overlay.position.set(width / 2, height / 2);
      drawParticles(particleLayer, scene.particles, localSeconds, width, height);
      app.renderer.render(stage);

      const timestamp = Math.round(frameIndex * 1_000_000 / fps);
      const videoFrame = new VideoFrame(app.canvas, { timestamp, duration: frameDurationUs });
      encoder.encode(videoFrame, { keyFrame: frameIndex % (fps * 2) === 0 });
      videoFrame.close();

      if (encoder.encodeQueueSize > 8) {
        await new Promise((resolve) => encoder.addEventListener("dequeue", resolve, { once: true }));
      }
      if (frameIndex % 30 === 0 || frameIndex === totalFrames - 1) {
        const fraction = (frameIndex + 1) / totalFrames;
        progress.value = fraction;
        status.textContent = `Rendu PixiJS · ${encoderConfig.codec} · ${frameIndex + 1} / ${totalFrames} images`;
        await postProgress({ frameIndex: frameIndex + 1, totalFrames, progress: fraction });
      }
      if (frameIndex % 60 === 59) await new Promise((resolve) => setTimeout(resolve, 0));
    }

    await encoder.flush();
    encoder.close();
    if (encoderError) throw encoderError;
    if (chunks.length === 0 || chunkBytes < 1) throw new Error("VideoEncoder n’a renvoyé aucune donnée H.264.");
    status.textContent = "Assemblage du MP4 et vérification…";
    const raw = new Blob(chunks, { type: "application/octet-stream" });
    const result = await api("/upload", { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: raw });
    status.textContent = `Aperçu prêt · ${result.durationSeconds} s · ${result.resolution}`;
    const previewResponse = await fetch(`/preview.mp4?token=${encodeURIComponent(token)}`, { cache: "no-store" });
    if (!previewResponse.ok) throw new Error("Le fichier MP4 vérifié n’a pas pu être chargé dans le lecteur.");
    const previewBlob = await previewResponse.blob();
    if (previewBlob.size < 1) throw new Error("Le fichier MP4 vérifié est vide dans le lecteur.");
    const previewUrl = URL.createObjectURL(previewBlob);
    preview.src = previewUrl;
    stageElement.style.display = "none";
    progress.style.display = "none";
    preview.style.display = "block";
    preview.style.marginTop = "0";
    preview.addEventListener("loadeddata", () => {
      void api("/preview-loaded", { method: "POST", body: JSON.stringify({ loaded: true }) });
    }, { once: true });
    preview.load();
    await preview.play().catch(() => {});
  }

  render().catch(async (error) => {
    const message = error instanceof Error ? error.message : String(error);
    status.textContent = "Le rendu a échoué.";
    errorBox.textContent = message;
    try { await api("/preflight", { method: "POST", body: JSON.stringify({ ok: false, error: message }) }); } catch { /* server may already have timed out */ }
  });
})();
