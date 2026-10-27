(() => {
  "use strict";

  const token = new URLSearchParams(location.search).get("token") || "";
  const status = document.getElementById("status");
  let cancelRequested = false;
  let cancelPoll = null;

  async function api(route, options = {}) {
    const separator = route.includes("?") ? "&" : "?";
    const response = await fetch(`${route}${separator}token=${encodeURIComponent(token)}`, {
      ...options,
      headers: {
        ...(options.headers || {}),
        ...(options.body instanceof Uint8Array ? {} : { "Content-Type": "application/json" }),
      },
    });
    if (!response.ok) {
      const message = await response.text();
      throw new Error(message || `Le serveur local a répondu ${response.status}.`);
    }
    if (response.status === 204) return {};
    return response.json();
  }

  async function reportError(error) {
    const message = String(error?.message || error).slice(0, 1000);
    status.textContent = `Erreur : ${message}`;
    try { await api("/error", { method: "POST", body: JSON.stringify({ message }) }); } catch { /* Le runner vérifiera sa propre annulation. */ }
  }

  async function render() {
    if (!token) throw new Error("Jeton local du rendu absent.");
    if (!window.PIXIStudio || !window.TCCompositionRenderer) throw new Error("Les bundles PixiJS du Studio ne sont pas chargés.");
    if (typeof VideoEncoder === "undefined" || typeof VideoFrame === "undefined") throw new Error("WebCodecs VideoEncoder n’est pas disponible dans la surface CEF.");

    const bootstrap = await api("/bootstrap");
    const renderer = await window.TCCompositionRenderer.createCompositionRenderer(document.getElementById("stage"), {
      onVideoRuntime(clipId, video) {
        const report = (event) => {
          let sourcePath = "";
          try { sourcePath = new URL(video.currentSrc || video.src).pathname; } catch { /* Source is not assigned yet. */ }
          void api("/media-probe", { method: "POST", body: JSON.stringify({
            kind: "video-event", clipId, event, sourcePath,
            networkState: video.networkState, readyState: video.readyState, mediaError: video.error?.code || 0,
          }) }).catch(() => {});
        };
        for (const event of ["loadstart", "loadedmetadata", "progress", "stalled", "error", "abort"]) {
          video.addEventListener(event, () => report(event), { once: true });
        }
        setTimeout(() => report("state-after-1s"), 1000);
      },
      onError: (error) => { void reportError(error); },
    });
    if (renderer.backend !== "webgl2") throw new Error("Le renderer PixiJS n’utilise pas WebGL 2 dans la surface CEF.");

    await api("/preflight", {
      method: "POST",
      body: JSON.stringify({
        ok: true,
        surface: "tools_cef",
        pixiVersion: renderer.pixiVersion,
        backend: renderer.backend,
        webglVersion: 2,
        width: bootstrap.manifest.width,
        height: bootstrap.manifest.height,
        fpsNum: bootstrap.manifest.fps_num,
        fpsDen: bootstrap.manifest.fps_den,
      }),
    });

    const firstVideo = bootstrap.manifest.video_clips?.[0];
    if (firstVideo?.url) {
      const source = new URL(firstVideo.url);
      let probe;
      try {
        const response = await fetch(source.href, {
          method: "GET",
          headers: { Range: "bytes=0-1" },
          mode: "cors",
          credentials: "omit",
          cache: "no-store",
        });
        const bytes = await response.arrayBuffer();
        probe = {
          ok: response.ok,
          status: response.status,
          bytes: bytes.byteLength,
          sourceOrigin: source.origin,
          sourcePath: source.pathname,
          contentType: response.headers.get("content-type"),
          contentRange: response.headers.get("content-range"),
        };
      } catch (error) {
        probe = { ok: false, sourceOrigin: source.origin, sourcePath: source.pathname, error: String(error?.message || error).slice(0, 300) };
      }
      await api("/media-probe", { method: "POST", body: JSON.stringify(probe) });
      if (!probe.ok) throw new Error(`L’accès CORS au premier média a échoué (${probe.status || probe.error || "réponse invalide"}).`);
    }

    cancelPoll = setInterval(() => {
      void api("/cancel").then((result) => { cancelRequested = result.cancelled === true; }).catch(() => {});
    }, 150);

    status.textContent = "Rendu PixiJS · WebGL 2 · WebCodecs VP8";
    const receipt = await window.TCCompositionRenderer.encodeComposition(
      renderer,
      bootstrap.manifest,
      `/render-upload/${encodeURIComponent(token)}`,
      {
        startUs: bootstrap.startUs,
        endUs: bootstrap.endUs,
        shouldCancel: () => cancelRequested,
        onProgress: (frame, frames) => {
          status.textContent = `Rendu PixiJS · image ${frame} / ${frames}`;
          void api("/progress", { method: "POST", body: JSON.stringify({ frame, frames }) }).catch(() => {});
        },
      },
    );
    clearInterval(cancelPoll);
    cancelPoll = null;
    await api("/renderer-result", { method: "POST", body: JSON.stringify({ ...receipt, surface: "tools_cef" }) });
    status.textContent = "Rendu terminé.";
  }

  void render().catch((error) => {
    if (cancelPoll) clearInterval(cancelPoll);
    void reportError(error);
  });
})();
