(function (global) {
  "use strict";

  function first(object, camel, snake, fallback) {
    const value = object[camel] === undefined ? object[snake] : object[camel];
    return value === undefined ? fallback : value;
  }

  function normalizeComposition(source) {
    return {
      width: Number(source.width),
      height: Number(source.height),
      durationUs: Number(first(source, "durationUs", "duration_us", 0)),
      fpsNum: Number(first(source, "fpsNum", "fps_num", 30)),
      fpsDen: Number(first(source, "fpsDen", "fps_den", 1)),
      videoClips: (first(source, "videoClips", "video_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        assetId: first(clip, "assetId", "asset_id", ""),
        url: clip.url || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        sourceInUs: Number(first(clip, "sourceInUs", "source_in_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        sourceFpsNum: Number(first(clip, "sourceFpsNum", "source_fps_num", 0)),
        sourceFpsDen: Number(first(clip, "sourceFpsDen", "source_fps_den", 0)),
      })),
      textClips: (first(source, "textClips", "text_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        text: clip.text || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        fontSizePx: Number(first(clip, "fontSizePx", "font_size_px", 56)),
        color: clip.color || clip.color_hex || "#ffffff",
        xPercent: Number(first(clip, "xPercent", "x_percent", 50)),
        yPercent: Number(first(clip, "yPercent", "y_percent", 50)),
        alignment: clip.alignment || "center",
        bold: Boolean(clip.bold),
      })),
      audioClips: (first(source, "audioClips", "audio_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        assetId: first(clip, "assetId", "asset_id", ""),
        url: clip.url || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        sourceInUs: Number(first(clip, "sourceInUs", "source_in_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        gain: Number(clip.gain === undefined ? 1 : clip.gain),
        fadeInUs: Number(first(clip, "fadeInUs", "fade_in_us", 0)),
        fadeOutUs: Number(first(clip, "fadeOutUs", "fade_out_us", 0)),
      })),
    };
  }

  function activeAt(clips, timeUs) {
    return clips.find((clip) => timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs) || null;
  }

  function waitFor(target, eventName, timeoutMs, failure) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => finish(new Error(failure)), timeoutMs);
      function cleanup() {
        clearTimeout(timer);
        target.removeEventListener(eventName, onEvent);
        target.removeEventListener("error", onError);
      }
      function finish(error) {
        cleanup();
        if (error) reject(error);
        else resolve();
      }
      function onEvent() { finish(null); }
      function onError() {
        finish(new Error("La vidéo source n’a pas pu être décodée par la WebView intégrée."));
      }
      target.addEventListener(eventName, onEvent, { once: true });
      target.addEventListener("error", onError, { once: true });
    });
  }

  async function createCompositionRenderer(container, options) {
    const PIXI = global.PIXIStudio;
    if (!PIXI) throw new Error("Le bundle local PixiJS du Studio est indisponible.");

    const app = new PIXI.Application();
    await app.init({
      width: 1920,
      height: 1080,
      preference: "webgl",
      preferWebGLVersion: 2,
      powerPreference: "high-performance",
      antialias: true,
      autoStart: false,
      sharedTicker: false,
      preserveDrawingBuffer: true,
      backgroundColor: 0x080d0f,
      resolution: 1,
    });
    const gl = app.canvas.getContext("webgl2");
    if (!gl) {
      app.destroy(true);
      throw new Error("La surface de rendu n’a pas obtenu de contexte WebGL 2.");
    }

    app.ticker.stop();
    app.canvas.setAttribute("aria-label", "Aperçu du montage");
    app.canvas.style.display = "block";
    app.canvas.style.width = "100%";
    app.canvas.style.height = "100%";
    app.canvas.style.objectFit = "contain";
    app.canvas.style.background = "#080d0f";
    container.replaceChildren(app.canvas);

    const stage = new PIXI.Container();
    app.stage.addChild(stage);
    const video = document.createElement("video");
    video.playsInline = true;
    video.preload = "auto";
    video.crossOrigin = "anonymous";
    video.style.display = "none";
    document.body.appendChild(video);

    let composition = null;
    let videoTexture = null;
    let videoSprite = null;
    let activeVideoId = "";
    let videoLoadGeneration = 0;
    let lastTimeUs = 0;
    let textSprites = [];
    let disposed = false;
    let videoLoadPromise = null;
    let previewGeneration = 0;
    let previewShouldPlay = false;
    let pendingPreview = null;
    let previewDrainActive = false;
    let previewDrainPromise = Promise.resolve();

    function containVideo() {
      if (!composition || !videoSprite || video.videoWidth < 1 || video.videoHeight < 1) return;
      const scale = Math.min(composition.width / video.videoWidth, composition.height / video.videoHeight);
      videoSprite.width = video.videoWidth * scale;
      videoSprite.height = video.videoHeight * scale;
      videoSprite.position.set(
        (composition.width - videoSprite.width) / 2,
        (composition.height - videoSprite.height) / 2,
      );
    }

    function addVideoTexture() {
      if (!videoTexture && video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
        videoTexture = PIXI.Texture.from({ resource: video, autoPlay: false });
        video.pause();
        videoTexture.source.autoGenerateMipmaps = false;
        videoSprite = new PIXI.Sprite(videoTexture);
        videoSprite.visible = false;
        stage.addChildAt(videoSprite, 0);
      }
      containVideo();
    }

    function clearText() {
      for (const sprite of textSprites) sprite.destroy();
      textSprites = [];
    }

    function setComposition(source, timeUs = lastTimeUs) {
      const nextComposition = normalizeComposition(source);
      previewGeneration += 1;
      previewShouldPlay = false;
      pendingPreview = null;
      const currentClip = composition && activeAt(composition.videoClips, lastTimeUs);
      const nextTimeUs = Math.max(0, Math.min(nextComposition.durationUs, Number(timeUs) || 0));
      const nextClip = activeAt(nextComposition.videoClips, nextTimeUs);
      const preserveVideo = Boolean(currentClip && nextClip
        && currentClip.id === activeVideoId
        && nextClip.id === activeVideoId
        && currentClip.url === nextClip.url
        && currentClip.sourceInUs === nextClip.sourceInUs);
      composition = nextComposition;
      if (!Number.isInteger(composition.width) || !Number.isInteger(composition.height)
        || composition.width < 1 || composition.height < 1) {
        throw new Error("La résolution du montage est invalide.");
      }
      app.renderer.resize(composition.width, composition.height);
      if (!preserveVideo) {
        video.pause();
        activeVideoId = "";
        videoLoadGeneration += 1;
        videoLoadPromise = null;
        if (videoSprite) videoSprite.visible = false;
      }
      clearText();
      textSprites = composition.textClips.map((clip) => {
        const style = new PIXI.TextStyle({
          fontFamily: "Arial, sans-serif",
          fontSize: clip.fontSizePx,
          fontWeight: clip.bold ? "700" : "400",
          fill: clip.color,
          align: clip.alignment,
          wordWrap: true,
          wordWrapWidth: composition.width * 0.84,
          lineHeight: Math.round(clip.fontSizePx * 1.08),
          dropShadow: {
            color: "#000000",
            alpha: 0.45,
            blur: 5,
            distance: 2,
          },
        });
        const text = new PIXI.Text({ text: clip.text, style });
        text.anchor.set(clip.alignment === "left" ? 0 : clip.alignment === "right" ? 1 : 0.5, 0.5);
        text.position.set(composition.width * clip.xPercent / 100, composition.height * clip.yPercent / 100);
        text.visible = false;
        stage.addChild(text);
        return { clip, text };
      });
    }

    async function loadVideo(clip) {
      if (!clip || !clip.url) throw new Error("Le clip vidéo n’a pas d’URL média.");
      if (activeVideoId === clip.id && videoLoadPromise) {
        await videoLoadPromise;
        return;
      }
      if (activeVideoId === clip.id
        && video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA
        && videoTexture) {
        return;
      }
      const generation = ++videoLoadGeneration;
      activeVideoId = clip.id;
      if (videoSprite) videoSprite.visible = false;
      if (video.src !== clip.url) {
        video.pause();
        video.src = clip.url;
        video.load();
      }
      const ready = video.readyState >= HTMLMediaElement.HAVE_METADATA
        ? Promise.resolve()
        : waitFor(video, "loadedmetadata", 15000, "Le chargement de la vidéo source a dépassé 15 secondes.");
      videoLoadPromise = ready.then(async () => {
        if (disposed || generation !== videoLoadGeneration) return;
        if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) {
          await waitFor(video, "loadeddata", 15000, "La première image de la vidéo source n’a pas été décodée.");
        }
        if (disposed || generation !== videoLoadGeneration) return;
        addVideoTexture();
        containVideo();
        if (videoTexture) videoTexture.source.update();
      }).finally(() => {
        if (generation === videoLoadGeneration) videoLoadPromise = null;
      });
      await videoLoadPromise;
    }

    function updateText(timeUs) {
      for (const { clip, text } of textSprites) {
        const visible = Boolean(clip.text) && timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs;
        text.visible = visible;
        if (visible && text.text !== clip.text) text.text = clip.text;
      }
    }

    async function seekVideo(targetSeconds, beforeSeek) {
      if (video.seeking) {
        await waitFor(video, "seeked", 15000, "La recherche d’image vidéo a dépassé 15 secondes.");
      }
      if (Math.abs(video.currentTime - targetSeconds) > 0.0005) {
        const sought = waitFor(video, "seeked", 15000, "La recherche d’image vidéo a dépassé 15 secondes.");
        beforeSeek?.();
        video.currentTime = targetSeconds;
        await sought;
        return true;
      }
      return false;
    }

    function isCurrentPreview(request) {
      return !disposed
        && request.generation === previewGeneration
        && request.shouldPlay === previewShouldPlay;
    }

    function previewTargetSeconds(clip, timeUs) {
      return Math.max(0, (clip.sourceInUs + Math.max(0, timeUs - clip.startUs)) / 1000000);
    }

    function renderPreviewFrame(timeUs) {
      updateText(timeUs);
      if (videoTexture && video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
        videoTexture.source.update();
      }
      app.renderer.render(stage);
    }

    async function renderPreviewRequest(request) {
      const requestedTimeUs = request.shouldPlay ? lastTimeUs : request.timeUs;
      const clip = activeAt(composition.videoClips, requestedTimeUs);
      if (!clip) {
        if (!video.paused) video.pause();
        if (videoSprite) videoSprite.visible = false;
        if (isCurrentPreview(request)) renderPreviewFrame(requestedTimeUs);
        return;
      }

      if (!request.shouldPlay && !video.paused) video.pause();
      await loadVideo(clip);
      if (!isCurrentPreview(request)) return;

      const latestTimeUs = request.shouldPlay ? lastTimeUs : request.timeUs;
      const latestClip = activeAt(composition.videoClips, latestTimeUs);
      if (!latestClip || latestClip.id !== clip.id || latestClip.url !== clip.url) return;
      let target = previewTargetSeconds(clip, latestTimeUs);
      if (request.shouldPlay) {
        if (video.paused) {
          await seekVideo(target);
          if (!isCurrentPreview(request)) return;
          target = previewTargetSeconds(clip, lastTimeUs);
          if (Math.abs(video.currentTime - target) > 0.08) {
            await seekVideo(target);
            if (!isCurrentPreview(request)) return;
          }
          try {
            await video.play();
          } catch (error) {
            if (isCurrentPreview(request)) options.onError?.(error);
          }
        } else if (Math.abs(video.currentTime - target) > 0.22) {
          video.currentTime = target;
        }
      } else {
        if (!video.paused) video.pause();
        await seekVideo(target);
        if (!isCurrentPreview(request)) return;
        video.pause();
      }

      if (!isCurrentPreview(request)) return;
      if (videoTexture) videoTexture.source.update();
      containVideo();
      if (videoSprite) videoSprite.visible = true;
      renderPreviewFrame(request.shouldPlay ? lastTimeUs : request.timeUs);
    }

    function schedulePreviewDrain() {
      if (previewDrainActive) return previewDrainPromise;
      previewDrainActive = true;
      previewDrainPromise = (async () => {
        while (pendingPreview && !disposed) {
          const request = pendingPreview;
          pendingPreview = null;
          try {
            await renderPreviewRequest(request);
          } catch (error) {
            if (isCurrentPreview(request)) options.onError?.(error);
          }
        }
      })().finally(() => {
        previewDrainActive = false;
        if (pendingPreview && !disposed) return schedulePreviewDrain();
      });
      return previewDrainPromise;
    }

    function preview(timeUs, shouldPlay) {
      if (!composition || disposed) return Promise.resolve();
      lastTimeUs = Math.max(0, Math.min(composition.durationUs, Number(timeUs) || 0));
      const isPlaying = Boolean(shouldPlay);
      if (!isPlaying || !previewShouldPlay) previewGeneration += 1;
      previewShouldPlay = isPlaying;
      pendingPreview = {
        generation: previewGeneration,
        timeUs: lastTimeUs,
        shouldPlay: isPlaying,
      };
      updateText(lastTimeUs);
      return schedulePreviewDrain();
    }

    async function seekAndRender(timeUs) {
      if (!composition || disposed) throw new Error("Le moteur PixiJS n’a pas de montage chargé.");
      lastTimeUs = Math.max(0, Math.min(composition.durationUs, Number(timeUs) || 0));
      previewGeneration += 1;
      previewShouldPlay = false;
      pendingPreview = null;
      await previewDrainPromise.catch(() => {});
      if (disposed) throw new Error("Le moteur PixiJS a été fermé pendant le rendu.");
      const clip = activeAt(composition.videoClips, lastTimeUs);
      if (clip) {
        await loadVideo(clip);
        video.pause();
        const target = previewTargetSeconds(clip, lastTimeUs);
        let presentedFrame = null;
        const didSeek = await seekVideo(target, () => {
          if (typeof video.requestVideoFrameCallback !== "function") return;
          presentedFrame = new Promise((resolve, reject) => {
            let callbackId = null;
            const timer = setTimeout(() => {
              if (callbackId !== null) video.cancelVideoFrameCallback?.(callbackId);
              reject(new Error("La vidéo source n’a pas présenté l’image recherchée."));
            }, 10000);
            callbackId = video.requestVideoFrameCallback((_now, metadata) => {
              clearTimeout(timer);
              resolve(metadata.mediaTime);
            });
          });
        });
        if (didSeek && presentedFrame) {
          const mediaTime = await presentedFrame;
          const sourceFrameDuration = clip.sourceFpsNum > 0 && clip.sourceFpsDen > 0
            ? clip.sourceFpsDen / clip.sourceFpsNum
            : Number(options.sourceFrameDurationSeconds || (1 / 24));
          const halfFrame = 0.5 * sourceFrameDuration;
          if (Math.abs(mediaTime - target) > halfFrame + 0.006) {
            throw new Error("La vidéo source n’a pas décodé l’image demandée à la précision de la composition.");
          }
        }
        if (videoTexture) videoTexture.source.update();
        containVideo();
        videoSprite.visible = true;
      } else {
        if (videoSprite) videoSprite.visible = false;
        video.pause();
      }
      updateText(lastTimeUs);
      app.renderer.render(stage);
      return {
        canvas: app.canvas,
        mediaTimeSeconds: clip ? video.currentTime : null,
        width: composition.width,
        height: composition.height,
      };
    }

    return {
      app,
      canvas: app.canvas,
      video,
      pixiVersion: PIXI.VERSION,
      backend: "webgl2",
      get activeVideoId() { return activeVideoId; },
      setComposition,
      preview,
      seekAndRender,
      destroy() {
        disposed = true;
        previewGeneration += 1;
        previewShouldPlay = false;
        pendingPreview = null;
        videoLoadGeneration += 1;
        video.pause();
        video.removeAttribute("src");
        video.load();
        video.remove();
        clearText();
        app.destroy(true);
      },
    };
  }

  async function encodeComposition(renderer, source, uploadUrl, options) {
    if (!renderer || typeof VideoEncoder === "undefined" || typeof VideoFrame === "undefined") {
      throw new Error("VideoEncoder et VideoFrame WebCodecs doivent être disponibles dans WebView2.");
    }
    const composition = normalizeComposition(source);
    const fps = composition.fpsNum / composition.fpsDen;
    const frameCount = Math.ceil(composition.durationUs * fps / 1000000);
    if (!Number.isFinite(fps) || fps <= 0 || !Number.isSafeInteger(frameCount) || frameCount < 1 || frameCount > 36000) {
      throw new Error("Le montage doit durer entre une image et 10 minutes pour être exporté.");
    }
    const pixels = composition.width * composition.height;
    const codecLevel = pixels > 2073600
      ? (fps > 30 ? "34" : "33")
      : (fps > 30 ? "2a" : "28");
    const codec = "avc1.64" + codecLevel;
    const config = {
      codec,
      width: composition.width,
      height: composition.height,
      bitrate: Math.round(composition.width * composition.height * fps * 0.085),
      bitrateMode: "variable",
      framerate: fps,
      hardwareAcceleration: "prefer-hardware",
      latencyMode: "quality",
      avc: { format: "annexb" },
    };
    const supported = await VideoEncoder.isConfigSupported(config);
    if (!supported.supported) throw new Error("Cette WebView2 ne peut pas encoder la résolution du montage en H.264.");

    let sequence = 0;
    let bytesTotal = 0;
    let pendingBytes = 0;
    let pendingChunks = [];
    let uploadError = null;
    let uploadChain = Promise.resolve();
    const sendPending = () => {
      if (!pendingBytes) return;
      const payload = new Uint8Array(pendingBytes);
      let offset = 0;
      for (const chunk of pendingChunks) {
        payload.set(chunk, offset);
        offset += chunk.length;
      }
      const currentSequence = sequence++;
      pendingChunks = [];
      pendingBytes = 0;
      uploadChain = uploadChain.then(async () => {
        const response = await fetch(uploadUrl + "/chunk", {
          method: "POST",
          headers: { "Content-Type": "application/octet-stream", "X-Sequence": String(currentSequence) },
          body: payload,
        });
        if (!response.ok) throw new Error("Le flux vidéo temporaire a refusé un bloc H.264.");
      }).catch((error) => { uploadError = error; });
    };
    const encoder = new VideoEncoder({
      output(chunk) {
        const bytes = new Uint8Array(chunk.byteLength);
        chunk.copyTo(bytes);
        pendingChunks.push(bytes);
        pendingBytes += bytes.byteLength;
        bytesTotal += bytes.byteLength;
        if (pendingBytes >= 4 * 1024 * 1024) sendPending();
      },
      error(error) { uploadError = error; },
    });
    encoder.configure(supported.config);
    renderer.setComposition(composition);
    try {
      for (let frameIndex = 0; frameIndex < frameCount; frameIndex += 1) {
        if (options.shouldCancel?.()) throw new Error("Rendu annulé.");
        if (uploadError) throw uploadError;
        const timestamp = Math.round(frameIndex * 1000000 * composition.fpsDen / composition.fpsNum);
        const frameDuration = Math.round(1000000 * composition.fpsDen / composition.fpsNum);
        const rendered = await renderer.seekAndRender(timestamp);
        if (rendered.width !== composition.width || rendered.height !== composition.height) {
          throw new Error("PixiJS a rendu une image dont la résolution ne correspond pas au montage.");
        }
        const frame = new VideoFrame(rendered.canvas, { timestamp, duration: frameDuration });
        encoder.encode(frame, { keyFrame: frameIndex === 0 || frameIndex % Math.max(1, Math.round(fps * 5)) === 0 });
        frame.close();
        if (encoder.encodeQueueSize > 8) {
          await new Promise((resolve) => encoder.addEventListener("dequeue", resolve, { once: true }));
        }
        if (frameIndex % Math.max(1, Math.round(fps)) === 0 || frameIndex + 1 === frameCount) {
          options.onProgress?.(frameIndex + 1, frameCount);
          await new Promise((resolve) => setTimeout(resolve, 0));
        }
      }
      await encoder.flush();
      if (uploadError) throw uploadError;
      sendPending();
      await uploadChain;
      if (uploadError) throw uploadError;
      encoder.close();
      const response = await fetch(uploadUrl + "/complete", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ sequence, bytes: bytesTotal }),
      });
      if (!response.ok) throw new Error("Le flux H.264 reçu est incomplet; le rendu n’est pas validé.");
      return {
        codec,
        encoder: supported.config,
        frameCount,
        fpsNum: composition.fpsNum,
        fpsDen: composition.fpsDen,
        width: composition.width,
        height: composition.height,
        bytes: bytesTotal,
        pixiVersion: renderer.pixiVersion,
        backend: renderer.backend,
        hardwareAccelerationRequested: "prefer-hardware",
        hardwareAccelerationSelected: "non communiqué par WebCodecs",
      };
    } catch (error) {
      encoder.close();
      try {
        await fetch(uploadUrl + "/error", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ message: String(error?.message || error) }),
        });
      } catch { /* Le flux peut déjà avoir été annulé par le Studio. */ }
      throw error;
    }
  }

  global.TCCompositionRenderer = {
    createCompositionRenderer,
    encodeComposition,
    normalizeComposition,
  };
})(window);
