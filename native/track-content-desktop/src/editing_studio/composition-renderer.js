(function (global) {
  "use strict";

  function first(object, camel, snake, fallback) {
    const value = object[camel] === undefined ? object[snake] : object[camel];
    return value === undefined ? fallback : value;
  }

  function cubicBezier(t, p1, p2) {
    const inverse = 1 - t;
    return 3 * inverse * inverse * t * p1 + 3 * inverse * t * t * p2 + t * t * t;
  }

  function interpolationProgress(interpolation, progress) {
    const t = Math.max(0, Math.min(1, progress));
    const kind = interpolation?.kind || "linear";
    if (kind === "hold") return 0;
    if (kind !== "cubic_bezier") return t;
    const x1 = Number(interpolation.x1), y1 = Number(interpolation.y1);
    const x2 = Number(interpolation.x2), y2 = Number(interpolation.y2);
    if (![x1, y1, x2, y2].every(Number.isFinite)) return t;
    let low = 0, high = 1;
    for (let index = 0; index < 24; index += 1) {
      const middle = (low + high) / 2;
      if (cubicBezier(middle, x1, x2) < t) low = middle;
      else high = middle;
    }
    return cubicBezier((low + high) / 2, y1, y2);
  }

  function evaluateProperty(composition, clip, property, timeUs, fallback) {
    const keys = composition.keyframes
      .filter((key) => key.clipId === clip.id && key.property === property)
      .sort((left, right) => left.frame - right.frame);
    if (keys.length === 0) return fallback;
    const localTimeUs = Math.max(0, Number(timeUs) - clip.startUs);
    const frame = localTimeUs * composition.fpsNum / (1_000_000 * composition.fpsDen);
    if (frame <= keys[0].frame) return keys[0].value;
    if (frame >= keys[keys.length - 1].frame) return keys[keys.length - 1].value;
    for (let index = 0; index < keys.length - 1; index += 1) {
      const left = keys[index], right = keys[index + 1];
      if (frame < right.frame) {
        const progress = (frame - left.frame) / Math.max(1, right.frame - left.frame);
        const eased = interpolationProgress(left.interpolation, progress);
        return left.value + (right.value - left.value) * eased;
      }
    }
    return keys[keys.length - 1].value;
  }

  function videoSourceAudioMuted(clip) {
    return clip.muted === true || clip.sourceAudioMuted === true;
  }

  function normalizeComposition(source) {
    const videoPlaybackRates = first(source, "videoPlaybackRates", "video_playback_rates", {}) || {};
    const videoFitModes = first(source, "videoFitModes", "video_fit_modes", {}) || {};
    const sourceAudioMutedClipIds = new Set(
      first(source, "sourceAudioMutedClipIds", "source_audio_muted_clip_ids", []) || [],
    );
    const sourceClipEffects = first(source, "clipEffects", "clip_effects", {}) || {};
    if (typeof sourceClipEffects !== "object" || Array.isArray(sourceClipEffects)) {
      throw new Error("Les effets vidéo de la composition sont invalides.");
    }
    const clipEffects = {};
    for (const [clipId, effects] of Object.entries(sourceClipEffects)) {
      if (!Array.isArray(effects) || effects.length > 16) {
        throw new Error("La pile d’effets d’un clip est invalide.");
      }
      clipEffects[clipId] = effects.map((effect) => {
        const kind = first(effect, "kind", "kind", "");
        const intensity = Number(effect.intensity);
        if (!clipId || !["grayscale", "sepia", "gaussian_blur"].includes(kind)
          || !Number.isFinite(intensity) || intensity < 0 || intensity > 1) {
          throw new Error("Un effet vidéo contient une valeur invalide.");
        }
        return {
          id: first(effect, "id", "effect_id", ""),
          kind,
          intensity,
          enabled: first(effect, "enabled", "enabled", true) !== false,
        };
      });
    }
    const tracks = (first(source, "tracks", "tracks", []) || []).map((track) => ({
      locked: Boolean(track.locked),
      visible: first(track, "visible", "visible", true) !== false,
      muted: first(track, "muted", "muted", false) === true,
    }));
    const trackState = (clip) => {
      const trackIndex = Number(first(clip, "trackIndex", "track_index", 0));
      const track = tracks[trackIndex] || {};
      return {
        trackIndex,
        visible: first(clip, "visible", "visible", track.visible ?? true) !== false,
        muted: first(clip, "muted", "muted", false) === true
          || track.muted === true,
      };
    };
    return {
      width: Number(source.width),
      height: Number(source.height),
      projectId: first(source, "projectId", "project_id", ""),
      compositionId: first(source, "compositionId", "composition_id", ""),
      revision: Number(source.revision || 0),
      updatedAtMs: Number(first(source, "updatedAtMs", "updated_at_ms", 0)),
      editRevision: Number(first(source, "editRevision", "edit_revision", 0)),
      durationUs: Number(first(source, "durationUs", "duration_us", 0)),
      fpsNum: Number(first(source, "fpsNum", "fps_num", 30)),
      fpsDen: Number(first(source, "fpsDen", "fps_den", 1)),
      videoFitModes,
      clipEffects,
      tracks,
      textAudio: normalizeTextAudio(first(source, "textAudio", "text_audio", {})),
      keyframes: (source.keyframes || []).map((key) => ({
        id: first(key, "id", "keyframe_id", ""),
        clipId: first(key, "clipId", "clip_id", ""),
        property: key.property || "",
        frame: Number(key.frame || 0),
        value: Number(key.value),
        interpolation: key.interpolation || { kind: "linear" },
      })),
      videoClips: (first(source, "videoClips", "video_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        assetId: first(clip, "assetId", "asset_id", ""),
        url: clip.url || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        sourceInUs: Number(first(clip, "sourceInUs", "source_in_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        playbackRate: Number(first(clip, "playbackRate", "playback_rate", videoPlaybackRates[first(clip, "id", "clip_id", "")] ?? 1)),
        sourceAudioMuted: first(clip, "sourceAudioMuted", "source_audio_muted", false) === true
          || sourceAudioMutedClipIds.has(first(clip, "id", "clip_id", "")),
        ...trackState(clip),
        sourceFpsNum: Number(first(clip, "sourceFpsNum", "source_fps_num", 0)),
        sourceFpsDen: Number(first(clip, "sourceFpsDen", "source_fps_den", 0)),
      })),
      textClips: (first(source, "textClips", "text_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        text: clip.text || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        ...trackState(clip),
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
        kind: clip.kind || "effect",
        url: clip.url || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        sourceInUs: Number(first(clip, "sourceInUs", "source_in_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        ...trackState(clip),
        gain: Number(clip.gain === undefined ? 1 : clip.gain),
        fadeInUs: Number(first(clip, "fadeInUs", "fade_in_us", 0)),
        fadeOutUs: Number(first(clip, "fadeOutUs", "fade_out_us", 0)),
      })),
      imageClips: (first(source, "imageClips", "image_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        assetId: first(clip, "assetId", "asset_id", ""),
        url: clip.url || "",
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        ...trackState(clip),
      })),
    };
  }

  function normalizeTextAudio(source) {
    return {
      passages: (source.passages || []).map((passage) => ({
        id: first(passage, "id", "passage_id", ""),
        text: passage.text || "",
        startUs: Number(first(passage, "startUs", "start_us", 0)),
        endUs: Number(first(passage, "endUs", "end_us", 0)),
        linkedClipIds: first(passage, "linkedClipIds", "linked_clip_ids", []) || [],
        tokens: (passage.tokens || []).map((token) => ({
          id: first(token, "id", "token_id", ""),
          text: token.text || "",
          startUs: Number(first(token, "startUs", "start_us", 0)),
          endUs: Number(first(token, "endUs", "end_us", 0)),
          groupId: first(token, "groupId", "group_id", null),
        })),
      })),
      treatments: (source.treatments || []).map((treatment) => ({
        clipId: first(treatment, "clipId", "clip_id", ""),
        role: treatment.role || "graphic",
        fontFamily: first(treatment, "fontFamily", "font_family", null),
        fontWeight: Number(first(treatment, "fontWeight", "font_weight", 700)),
        lineHeight: Number(first(treatment, "lineHeight", "line_height", 1)),
        letterSpacingPx: Number(first(treatment, "letterSpacingPx", "letter_spacing_px", 0)),
        maxWidthPercent: Number(first(treatment, "maxWidthPercent", "max_width_percent", 100)),
        wrap: first(treatment, "wrap", "wrap", true) !== false,
        outline: treatment.outline ? {
          colorHex: first(treatment.outline, "colorHex", "color_hex", "#000000"),
          widthPx: Number(first(treatment.outline, "widthPx", "width_px", 0)),
        } : null,
        shadow: treatment.shadow ? {
          colorHex: first(treatment.shadow, "colorHex", "color_hex", "#000000"),
          blurPx: Number(first(treatment.shadow, "blurPx", "blur_px", 0)),
          offsetXPx: Number(first(treatment.shadow, "offsetXPx", "offset_x_px", 0)),
          offsetYPx: Number(first(treatment.shadow, "offsetYPx", "offset_y_px", 0)),
        } : null,
        background: treatment.background ? {
          colorHex: first(treatment.background, "colorHex", "color_hex", "#000000"),
          paddingXPx: Number(first(treatment.background, "paddingXPx", "padding_x_px", 0)),
          paddingYPx: Number(first(treatment.background, "paddingYPx", "padding_y_px", 0)),
          radiusPx: Number(first(treatment.background, "radiusPx", "radius_px", 0)),
        } : null,
        frame: treatment.frame ? {
          colorHex: first(treatment.frame, "colorHex", "color_hex", "#ffffff"),
          widthPx: Number(first(treatment.frame, "widthPx", "width_px", 1)),
          paddingPx: Number(first(treatment.frame, "paddingPx", "padding_px", 0)),
          radiusPx: Number(first(treatment.frame, "radiusPx", "radius_px", 0)),
        } : null,
      })),
      decorations: (source.decorations || []).map((decoration) => ({
        id: first(decoration, "id", "decoration_id", ""),
        clipId: first(decoration, "clipId", "clip_id", ""),
        kind: decoration.kind || "underline",
        tokenIds: first(decoration, "tokenIds", "token_ids", []) || [],
        color: first(decoration, "color", "color_hex", "#ffffff"),
        thicknessPx: Number(first(decoration, "thicknessPx", "thickness_px", 2)),
        offsetPx: Number(first(decoration, "offsetPx", "offset_px", 0)),
      })),
      animations: (source.animations || []).map((animation) => ({
        id: first(animation, "id", "animation_id", ""),
        clipId: first(animation, "clipId", "clip_id", ""),
        target: animation.target || "block",
        targetId: first(animation, "targetId", "target_id", null),
        recipe: animation.recipe || null,
        keys: (animation.keys || []).map((key) => ({
          property: key.property || "",
          frame: Number(key.frame || 0),
          value: Number(key.value),
          interpolation: typeof key.interpolation === "string"
            ? key.interpolation === "cubic_bezier"
              ? { kind: key.interpolation, x1: 0.25, y1: 0.1, x2: 0.25, y2: 1 }
              : { kind: key.interpolation }
            : key.interpolation || { kind: "linear" },
        })),
      })),
      audio: (source.audio || []).map((treatment) => ({
        clipId: first(treatment, "clipId", "clip_id", ""),
        envelope: (treatment.envelope || []).map((point) => ({
          timeUs: Number(first(point, "timeUs", "time_us", 0)),
          gain: Number(point.gain),
        })).sort((left, right) => left.timeUs - right.timeUs),
        anchor: treatment.anchor || null,
        ducking: treatment.ducking ? {
          voiceClipIds: first(treatment.ducking, "voiceClipIds", "voice_clip_ids", []) || [],
          targetGain: Number(first(treatment.ducking, "targetGain", "target_gain", 1)),
          attackUs: Number(first(treatment.ducking, "attackUs", "attack_us", 0)),
          releaseUs: Number(first(treatment.ducking, "releaseUs", "release_us", 0)),
        } : null,
      })),
      creative: first(source, "creative", "creative", {}) || {},
      motionElements: (first(source, "motionElements", "motion_elements", []) || []).map((element) => ({
        ...element,
        elementId: first(element, "elementId", "element_id", ""),
        xPercent: Number(first(element, "xPercent", "x_percent", 50)),
        yPercent: Number(first(element, "yPercent", "y_percent", 50)),
        anchor: element.anchor || {},
        style: element.style || {},
        keys: (element.keys || []).map((key) => ({
          property: key.property || "",
          frame: Number(key.frame || 0),
          value: Number(key.value),
          interpolation: key.interpolation || "linear",
        })),
      })),
    };
  }

  function activeVideoClipsAt(clips, timeUs) {
    return clips
      .filter((clip) => timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs)
      .sort((left, right) => left.trackIndex - right.trackIndex);
  }

  function resolveVisibleTextClips(activeClips) {
    const visibleRuntimes = new Set();
    const trackOwner = new Map();
    const sortedActive = [...activeClips].sort((a, b) => {
      const startB = Number(b.clip ? b.clip.startUs : b.startUs) || 0;
      const startA = Number(a.clip ? a.clip.startUs : a.startUs) || 0;
      return startB - startA;
    });
    for (const item of sortedActive) {
      const clip = item.clip || item;
      const trackKey = clip.trackIndex ?? 0;
      if (!trackOwner.has(trackKey)) {
        trackOwner.set(trackKey, item);
        visibleRuntimes.add(item);
      }
    }
    return visibleRuntimes;
  }

  function trackLayerZ(trackIndex, typeOrder) {
    return Math.max(0, Number(trackIndex) || 0) * 4 + typeOrder;
  }

  function measureTokenPrefixWidth(PIXI, prefixText, tokenText, style, tokenWidth) {
    if (!prefixText) return 0;
    const measurement = new PIXI.Text({ text: `${prefixText}${tokenText}`, style });
    try {
      const width = measurement.width - tokenWidth;
      return Number.isFinite(width) ? Math.max(0, width) : 0;
    } finally {
      measurement.destroy();
    }
  }

  function applyClipEffects(PIXI, sprite, clip, currentComposition) {
    const effects = currentComposition.clipEffects[clip.id] || [];
    const signature = effects
      .map((effect) => `${effect.id}:${effect.kind}:${effect.intensity}:${effect.enabled}`)
      .join("|");
    if (sprite.__tcEffectSignature === signature) return;
    for (const oldFilter of sprite.filters || []) oldFilter.destroy?.();
    const filters = [];
    for (const effect of effects) {
      if (!effect.enabled || effect.intensity <= 0) continue;
      if (effect.kind === "grayscale") {
        const filter = new PIXI.ColorMatrixFilter();
        filter.grayscale(effect.intensity, false);
        filters.push(filter);
      } else if (effect.kind === "sepia") {
        const filter = new PIXI.ColorMatrixFilter();
        const identity = [...filter.matrix];
        filter.sepia(false);
        const sepia = [...filter.matrix];
        filter.matrix = sepia.map((value, index) =>
          identity[index] + (value - identity[index]) * effect.intensity,
        );
        filters.push(filter);
      } else if (effect.kind === "gaussian_blur") {
        filters.push(new PIXI.BlurFilter({
          strength: effect.intensity * 12,
          quality: 2,
          kernelSize: 5,
        }));
      }
    }
    sprite.filters = filters.length ? filters : null;
    sprite.__tcEffectSignature = signature;
  }

  function mediaSourceDescription(target) {
    try {
      const source = new URL(target.currentSrc || target.src);
      return `${source.origin}${source.pathname}`;
    } catch { return "source inconnue"; }
  }

  const MEDIA_EVENT_IDLE_TIMEOUT_MS = 45_000;

  function waitFor(target, eventName, timeoutMs, failure) {
    return new Promise((resolve, reject) => {
      let timer = null;
      function isSatisfied() {
        if (eventName === "loadedmetadata") {
          return target.readyState >= HTMLMediaElement.HAVE_METADATA;
        }
        if (eventName === "loadeddata") {
          return target.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA;
        }
        return false;
      }
      function onTimeout() {
        if (isSatisfied()) {
          finish(null);
          return;
        }
        const mediaState = typeof target.networkState === "number"
          ? ` (networkState=${target.networkState}, readyState=${target.readyState}, mediaError=${target.error?.code || 0}, source=${mediaSourceDescription(target)})`
          : "";
        finish(new Error(`${failure} (aucune progression depuis ${Math.round(timeoutMs / 1000)} s)${mediaState}`));
      }
      function armTimeout() {
        clearTimeout(timer);
        timer = setTimeout(onTimeout, timeoutMs);
      }
      function cleanup() {
        clearTimeout(timer);
        target.removeEventListener(eventName, onEvent);
        target.removeEventListener("error", onError);
        target.removeEventListener("progress", onProgress);
      }
      function finish(error) {
        cleanup();
        if (error) reject(error);
        else resolve();
      }
      function onEvent() { finish(null); }
      function onProgress() {
        if (isSatisfied()) finish(null);
        else armTimeout();
      }
      function onError() {
        finish(new Error(`La vidéo source n’a pas pu être chargée ou décodée par la surface de rendu intégrée (networkState=${target.networkState}, readyState=${target.readyState}, mediaError=${target.error?.code || 0}, source=${mediaSourceDescription(target)}).`));
      }
      target.addEventListener(eventName, onEvent, { once: true });
      target.addEventListener("error", onError, { once: true });
      target.addEventListener("progress", onProgress);
      if (isSatisfied()) finish(null);
      else armTimeout();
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
    stage.sortableChildren = true;
    app.stage.addChild(stage);
    let composition = null;
    const videoRuntimes = new Map();
    let lastTimeUs = 0;
    let renderWidth = 1920;
    let renderHeight = 1080;
    let textSprites = [];
    const imageSprites = new Map();
    const imageAssetOperations = new Map();
    const pendingImageReleases = new Map();
    const creativeMotion = global.StudioCreativeMotion?.create(
      PIXI,
      stage,
      () => composition,
      () => textSprites,
      videoRuntimes,
      imageSprites,
    ) || null;
    let disposed = false;
    let previewGeneration = 0;
    let previewShouldPlay = false;
    let pendingPreview = null;
    let previewDrainActive = false;
    let previewDrainPromise = Promise.resolve();

    function fitVideo(runtime) {
      if (!composition || !runtime.sprite
        || runtime.video.videoWidth < 1 || runtime.video.videoHeight < 1) return;
      const scaleMethod = composition.videoFitModes[runtime.id] === "cover" ? Math.max : Math.min;
      const scale = scaleMethod(
        composition.width / runtime.video.videoWidth,
        composition.height / runtime.video.videoHeight,
      );
      runtime.sprite.width = runtime.video.videoWidth * scale;
      runtime.sprite.height = runtime.video.videoHeight * scale;
      runtime.sprite.anchor.set(0.5, 0.5);
      runtime.sprite.position.set(composition.width / 2, composition.height / 2);
      runtime.baseTransform = { scaleX: runtime.sprite.scale.x, scaleY: runtime.sprite.scale.y };
    }

    function containImage(sprite, texture) {
      if (!composition || !texture || texture.width < 1 || texture.height < 1) return;
      const scale = Math.min(composition.width / texture.width, composition.height / texture.height);
      sprite.width = texture.width * scale;
      sprite.height = texture.height * scale;
      sprite.anchor.set(0.5, 0.5);
      sprite.position.set(composition.width / 2, composition.height / 2);
      sprite.__tcBaseTransform = { scaleX: sprite.scale.x, scaleY: sprite.scale.y };
    }

    function applyAnimatedTransform(sprite, clip, timeUs, baseX, baseY, baseScaleX, baseScaleY) {
      const value = (property, fallback) => evaluateProperty(composition, clip, property, timeUs, fallback);
      sprite.position.set(baseX + value("position_x", 0), baseY + value("position_y", 0));
      sprite.scale.set(
        baseScaleX * value("scale_x", 1),
        baseScaleY * value("scale_y", 1),
      );
      sprite.rotation = value("rotation_degrees", 0) * Math.PI / 180;
      sprite.alpha = value("opacity", 1);
    }

    function createVideoRuntime(clip) {
      const video = document.createElement("video");
      video.playsInline = true;
      video.preload = "auto";
      video.muted = videoSourceAudioMuted(clip);
      video.defaultMuted = video.muted;
      try {
        if (new URL(clip.url, document.baseURI).origin !== location.origin) video.crossOrigin = "anonymous";
      } catch { video.crossOrigin = "anonymous"; }
      video.style.display = "none";
      document.body.appendChild(video);
      const runtime = {
        id: clip.id,
        url: clip.url,
        video,
        texture: null,
        sprite: null,
        baseTransform: null,
        loadPromise: null,
      };
      options.onVideoRuntime?.(clip.id, video);
      video.src = clip.url;
      video.load();
      return runtime;
    }

    function removeVideoRuntime(runtime) {
      runtime.video.pause();
      options.onVideoRuntimeRemoved?.(runtime.id, runtime.video);
      if (runtime.sprite) {
        stage.removeChild(runtime.sprite);
        runtime.sprite.destroy({ texture: false, textureSource: false });
      }
      runtime.texture?.destroy(true);
      runtime.video.removeAttribute("src");
      runtime.video.load();
      runtime.video.remove();
    }

    function syncVideoRuntimes(clips) {
      const clipUrls = new Map(clips.map((clip) => [clip.id, clip.url]));
      for (const [clipId, runtime] of videoRuntimes) {
        if (clipUrls.get(clipId) === runtime.url) continue;
        videoRuntimes.delete(clipId);
        removeVideoRuntime(runtime);
      }
    }

    function activeVideoClips(timeUs) {
      return activeVideoClipsAt(composition.videoClips, timeUs);
    }

    function evictInactiveVideoRuntimes(activeIds) {
      for (const [clipId, runtime] of videoRuntimes) {
        if (activeIds.has(clipId)) continue;
        videoRuntimes.delete(clipId);
        removeVideoRuntime(runtime);
      }
    }

    function addVideoTexture(runtime) {
      if (!runtime.texture && runtime.video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
        runtime.texture = PIXI.Texture.from({ resource: runtime.video, autoPlay: false });
        runtime.video.pause();
        runtime.texture.source.autoGenerateMipmaps = false;
        runtime.sprite = new PIXI.Sprite(runtime.texture);
        runtime.sprite.anchor.set(0.5, 0.5);
        runtime.sprite.visible = false;
        runtime.sprite.zIndex = -100;
        stage.addChildAt(runtime.sprite, 0);
      }
      fitVideo(runtime);
    }

    function clearText() {
      for (const runtime of textSprites) {
        stage.removeChild(runtime.wrapper);
        runtime.wrapper.destroy({ children: true });
      }
      textSprites = [];
    }

    function evaluateTextAnimation(animation, clip, property, timeUs, fallback) {
      const keys = animation.keys.filter((key) => key.property === property)
        .sort((left, right) => left.frame - right.frame);
      if (!keys.length) return fallback;
      let animationStartUs = clip.startUs;
      if (animation.target === "token" || animation.target === "group") {
        const passage = composition.textAudio.passages.find((item) => item.linkedClipIds.includes(clip.id)
          && item.tokens.some((token) => animation.target === "token"
            ? token.id === animation.targetId
            : token.groupId === animation.targetId));
        if (passage) {
          const targets = passage.tokens.filter((token) => animation.target === "token"
            ? token.id === animation.targetId
            : token.groupId === animation.targetId);
          animationStartUs = Math.min(...targets.map((token) => token.startUs));
        }
      }
      const frame = Math.max(0, Number(timeUs) - animationStartUs)
        * composition.fpsNum / (1_000_000 * composition.fpsDen);
      if (frame <= keys[0].frame) return keys[0].value;
      if (frame >= keys[keys.length - 1].frame) return keys[keys.length - 1].value;
      for (let index = 0; index < keys.length - 1; index += 1) {
        const left = keys[index], right = keys[index + 1];
        if (frame < right.frame) {
          const progress = (frame - left.frame) / Math.max(1, right.frame - left.frame);
          return left.value + (right.value - left.value) * interpolationProgress(left.interpolation, progress);
        }
      }
      return keys[keys.length - 1].value;
    }

    function textAnimationValues(clip, timeUs, targets) {
      const result = { position_x: 0, position_y: 0, scale_x: 1, scale_y: 1, rotation_degrees: 0, opacity: 1, reveal_progress: 1 };
      const animations = composition.textAudio.animations.filter((animation) => animation.clipId === clip.id
        && targets.some((target) => animation.target === target.kind && animation.targetId === target.id));
      for (const animation of animations) {
        for (const property of Object.keys(result)) {
          const value = evaluateTextAnimation(animation, clip, property, timeUs, property.startsWith("scale_") ? 1 : property === "opacity" || property === "reveal_progress" ? 1 : 0);
          if (property.startsWith("scale_")) result[property] *= value;
          else if (property === "opacity" || property === "reveal_progress") result[property] *= value;
          else result[property] += value;
        }
      }
      result.opacity = Math.max(0, Math.min(1, result.opacity));
      result.reveal_progress = Math.max(0, Math.min(1, result.reveal_progress));
      return result;
    }

    function drawRevealMask(mask, bounds, progress) {
      mask.clear();
      const width = Math.max(0, bounds.width * Math.max(0, Math.min(1, progress)));
      if (width > 0 && bounds.height > 0) {
        mask.rect(bounds.x, bounds.y, width, bounds.height).fill(0xffffff);
      }
      mask.renderable = false;
    }

    function applyRevealMask(content, mask, bounds, progress) {
      const revealProgress = Math.max(0, Math.min(1, Number(progress)));
      if (revealProgress >= 1) {
        content.mask = null;
        mask.clear();
        return;
      }
      content.mask = mask;
      drawRevealMask(mask, bounds, revealProgress);
    }

    function buildTextRuntime(clip) {
      const treatment = composition.textAudio.treatments.find((item) => item.clipId === clip.id) || null;
      const maxWidth = composition.width * Math.max(0.2, Math.min(1, Number(treatment?.maxWidthPercent ?? 84) / 100));
      const shadow = treatment?.shadow;
      const style = new PIXI.TextStyle({
        fontFamily: treatment?.fontFamily || "Arial, sans-serif",
        fontSize: clip.fontSizePx,
        fontWeight: String(treatment?.fontWeight || (clip.bold ? 700 : 400)),
        fill: clip.color,
        align: clip.alignment,
        wordWrap: treatment?.wrap !== false,
        wordWrapWidth: maxWidth,
        lineHeight: Math.round(clip.fontSizePx * Number(treatment?.lineHeight ?? 1.08)),
        letterSpacing: Number(treatment?.letterSpacingPx || 0),
        stroke: treatment?.outline ? { color: treatment.outline.colorHex, width: treatment.outline.widthPx } : undefined,
        dropShadow: shadow ? {
          color: shadow.colorHex || "#000000",
          alpha: 0.45,
          blur: Math.max(0, Number(shadow.blurPx || 0)),
          distance: Math.hypot(Number(shadow.offsetXPx || 0), Number(shadow.offsetYPx || 0)),
        } : null,
      });
      const linkedPassage = composition.textAudio.passages.find((passage) => passage.linkedClipIds.includes(clip.id));
      let segments = [];
      let tokenCursor = 0;
      if (linkedPassage?.tokens.length) {
        for (const token of linkedPassage.tokens) {
          const tokenText = token.text;
          if (!tokenText) continue;
          const found = clip.text.indexOf(tokenText, tokenCursor);
          if (found < 0) { segments = []; break; }
          const end = found + tokenText.length;
          segments.push({ token, prefix: clip.text.slice(tokenCursor, found), text: tokenText });
          tokenCursor = end;
        }
        if (segments.length && tokenCursor < clip.text.length) {
          segments.push({ token: null, prefix: "", text: clip.text.slice(tokenCursor) });
        }
      }

      const wrapper = new PIXI.Container();
      const content = new PIXI.Container();
      const blockMask = new PIXI.Graphics();
      blockMask.renderable = false;
      wrapper.addChild(content, blockMask);
      wrapper.zIndex = trackLayerZ(clip.trackIndex, 2);
      stage.addChild(wrapper);

      const tokenNodes = new Map();
      if (segments.length) {
        const measured = [];
        const prefixStyle = new PIXI.TextStyle({ ...style, wordWrap: false });
        const emptyRow = () => ({ items: [], width: 0, height: Math.max(clip.fontSizePx, style.lineHeight) });
        for (const segment of segments) {
          const prefixLines = (segment.prefix || "").split(/\r\n|\r|\n/u);
          for (const line of prefixLines.slice(0, -1)) {
            if (line) {
              const prefixNode = new PIXI.Text({
                text: line,
                style: new PIXI.TextStyle({ ...style, wordWrap: treatment?.wrap !== false, wordWrapWidth: maxWidth }),
              });
              content.addChild(prefixNode);
              measured.push({
                kind: "static",
                node: prefixNode,
                width: prefixNode.width,
                height: prefixNode.height,
                lineBreakAfter: true,
                layoutX: 0,
              });
            } else {
              measured.push({ kind: "line_break" });
            }
          }

          const node = new PIXI.Text({ text: segment.text, style: prefixStyle });
          const tokenWrapper = new PIXI.Container();
          const tokenContent = new PIXI.Container();
          const mask = new PIXI.Graphics();
          mask.renderable = false;
          const prefixText = prefixLines.at(-1) || "";
          const prefixNode = prefixText
            ? new PIXI.Text({ text: prefixText, style: prefixStyle })
            : null;
          // PixiJS reports a zero width for a Text object containing only spaces.
          // Measure the separator with the following word so its advance is retained.
          const prefixWidth = prefixNode
            ? measureTokenPrefixWidth(PIXI, prefixText, segment.text, prefixStyle, node.width)
            : 0;
          if (prefixNode) {
            prefixNode.position.set(-prefixWidth, 0);
            tokenContent.addChild(prefixNode);
          }
          tokenContent.addChild(node);
          tokenWrapper.addChild(tokenContent, mask);
          content.addChild(tokenWrapper);
          measured.push({
            ...segment,
            kind: "token",
            node,
            wrapper: tokenWrapper,
            content: tokenContent,
            mask,
            width: prefixWidth + node.width,
            height: Math.max(node.height, prefixNode?.height || 0),
            prefixWidth,
            layoutX: 0,
          });
        }
        const rows = [];
        let row = emptyRow();
        for (const item of measured) {
          if (item.kind === "line_break") {
            rows.push(row);
            row = emptyRow();
            continue;
          }
          if (row.width > 0 && row.width + item.width > maxWidth && treatment?.wrap !== false) {
            rows.push(row);
            row = emptyRow();
          }
          item.layoutX = item.kind === "token" ? row.width + item.prefixWidth : row.width;
          row.items.push(item);
          row.width += item.width;
          row.height = Math.max(row.height, item.height);
          if (item.lineBreakAfter) {
            rows.push(row);
            row = emptyRow();
          }
        }
        if (row.items.length || !rows.length) rows.push(row);
        const fullHeight = rows.reduce((sum, current) => sum + current.height, 0);
        let y = -fullHeight / 2;
        for (const current of rows) {
          let x = clip.alignment === "left" ? 0 : clip.alignment === "right" ? -current.width : -current.width / 2;
          for (const item of current.items) {
            if (item.kind === "static") {
              item.node.position.set(x + item.layoutX, y);
              continue;
            }
            item.baseX = x + item.layoutX;
            item.baseY = y;
            item.wrapper.position.set(item.baseX, y);
            const bounds = item.content.getLocalBounds();
            applyRevealMask(item.content, item.mask, bounds, 1);
            if (item.token) {
              item.token.bounds = bounds;
              tokenNodes.set(item.token.id, item);
            }
          }
          y += current.height;
        }
      } else {
        const text = new PIXI.Text({ text: clip.text, style });
        text.anchor.set(clip.alignment === "left" ? 0 : clip.alignment === "right" ? 1 : 0.5, 0.5);
        content.addChild(text);
      }

      const bounds = content.getLocalBounds();
      const background = treatment?.background;
      const frame = treatment?.frame;
      if (background || frame) {
        const shape = new PIXI.Graphics();
        const paddingX = Number(background?.paddingXPx ?? frame?.paddingPx ?? 0);
        const paddingY = Number(background?.paddingYPx ?? frame?.paddingPx ?? 0);
        const x = bounds.x - paddingX;
        const y = bounds.y - paddingY;
        const width = bounds.width + paddingX * 2;
        const height = bounds.height + paddingY * 2;
        const radius = Number(background?.radiusPx ?? frame?.radiusPx ?? 0);
        if (background) shape.roundRect(x, y, width, height, radius).fill(background.colorHex);
        if (frame) shape.roundRect(x, y, width, height, Number(frame.radiusPx || radius)).stroke({ color: frame.colorHex, width: Number(frame.widthPx || 1) });
        content.addChildAt(shape, 0);
      }
      for (const decoration of composition.textAudio.decorations.filter((item) => item.clipId === clip.id)) {
        for (const tokenId of decoration.tokenIds) {
          const item = tokenNodes.get(tokenId);
          if (!item) continue;
          const bounds = item.node.getLocalBounds();
          const graphic = new PIXI.Graphics();
          if (decoration.kind === "underline") {
            const y = bounds.bottom + Number(decoration.offsetPx || 0);
            graphic.moveTo(bounds.left, y).lineTo(bounds.right, y).stroke({ color: decoration.color, width: Math.max(1, decoration.thicknessPx) });
          } else {
            const originX = bounds.centerX;
            const originY = bounds.top - Number(decoration.offsetPx || 8);
            graphic.moveTo(originX, originY - 12).lineTo(originX, originY).lineTo(originX - 5, originY - 6).moveTo(originX, originY).lineTo(originX + 5, originY - 6).stroke({ color: decoration.color, width: Math.max(1, decoration.thicknessPx) });
          }
          item.content.addChild(graphic);
        }
      }
      return {
        clip,
        wrapper,
        content,
        blockMask,
        blockBounds: content.getLocalBounds(),
        tokenNodes,
        treatment,
        baseX: composition.width * clip.xPercent / 100,
        baseY: composition.height * clip.yPercent / 100,
      };
    }

    function imageAssetOperationKey(url) {
      try { return new URL(url, document.baseURI).href; } catch { return String(url); }
    }

    function serializeImageAssetOperation(url, operation) {
      // Pixi can keep a loading texture alive until unload finishes; a new load must wait in the same URL queue.
      const key = imageAssetOperationKey(url);
      const previous = imageAssetOperations.get(key) || Promise.resolve();
      const current = previous.catch(() => {}).then(operation);
      imageAssetOperations.set(key, current);
      current.then(
        () => { if (imageAssetOperations.get(key) === current) imageAssetOperations.delete(key); },
        () => { if (imageAssetOperations.get(key) === current) imageAssetOperations.delete(key); },
      );
      return current;
    }

    function clearImages(keepIds = new Set()) {
      const releases = new Map();
      for (const [clipId, record] of imageSprites) {
        if (keepIds.has(clipId)) continue;
        imageSprites.delete(clipId);
        const key = imageAssetOperationKey(record.url);
        let release = releases.get(key);
        if (!release) {
          release = { url: record.url, records: [] };
          releases.set(key, release);
        }
        release.records.push(record);
        pendingImageReleases.set(key, (pendingImageReleases.get(key) || 0) + 1);
      }
      for (const [key, release] of releases) {
        serializeImageAssetOperation(release.url, async () => {
          const loadedRecords = await Promise.all(release.records.map((record) =>
            record.promise.catch(() => null),
          ));
          for (const loaded of loadedRecords) {
            if (!loaded?.sprite) continue;
            try {
              stage.removeChild(loaded.sprite);
              loaded.sprite.destroy({ texture: false, textureSource: false });
            } catch {}
          }
          const pendingReleases = Math.max(0,
            (pendingImageReleases.get(key) || 0) - release.records.length,
          );
          if (pendingReleases === 0) pendingImageReleases.delete(key);
          else pendingImageReleases.set(key, pendingReleases);
          const stillUsed = [...imageSprites.values()].some((activeRecord) =>
            imageAssetOperationKey(activeRecord.url) === key,
          );
          if (!stillUsed && pendingReleases === 0) await PIXI.Assets.unload?.(release.url);
        }).catch(() => {});
      }
    }

    async function loadImage(clip) {
      let record = imageSprites.get(clip.id);
      if (record && record.url !== clip.url) {
        clearImages(new Set([...imageSprites.keys()].filter((id) => id !== clip.id)));
        record = null;
      }
      if (!record) {
        record = { url: clip.url, promise: null };
        const currentRecord = record;
        const promise = serializeImageAssetOperation(clip.url, () => PIXI.Assets.load(clip.url)).then((texture) => {
          if (!texture) {
            throw new Error(`Pixi n’a fourni aucune texture image pour le clip ${clip.id}.`);
          }
          if (texture.destroyed || !texture.source || texture.source.destroyed) {
            throw new Error(`L’image du clip ${clip.id} n’a pas fourni de texture utilisable.`);
          }
          const sprite = new PIXI.Sprite(texture);
          sprite.anchor.set(0.5, 0.5);
          sprite.visible = false;
          sprite.zIndex = trackLayerZ(clip.trackIndex, 1);
          stage.addChild(sprite);
          return { sprite, texture };
        });
        record.promise = promise.catch((error) => {
          if (imageSprites.get(clip.id) === currentRecord) {
            imageSprites.delete(clip.id);
            const key = imageAssetOperationKey(clip.url);
            serializeImageAssetOperation(clip.url, async () => {
              const stillUsed = [...imageSprites.values()].some((activeRecord) =>
                imageAssetOperationKey(activeRecord.url) === key,
              );
              const pendingReleases = pendingImageReleases.get(key) || 0;
              if (!stillUsed && pendingReleases === 0) await PIXI.Assets.unload?.(clip.url);
            }).catch(() => {});
          }
          throw error;
        });
        imageSprites.set(clip.id, record);
      }
      const loaded = await record.promise;
      record.sprite = loaded.sprite;
      loaded.sprite.zIndex = trackLayerZ(clip.trackIndex, 1);
      containImage(loaded.sprite, loaded.texture);
      return loaded;
    }

    async function updateImages(timeUs) {
      const currentComposition = composition;
      const clips = currentComposition.imageClips
        .filter((clip) => clip.visible !== false
          && timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs)
        .sort((left, right) => right.trackIndex - left.trackIndex);
      clearImages(new Set(clips.map((clip) => clip.id)));
      const loaded = await Promise.all(clips.map((clip) => loadImage(clip)));
      if (composition !== currentComposition || disposed) return;
      for (let index = 0; index < loaded.length; index += 1) {
        const { sprite } = loaded[index];
        const clip = clips[index];
        sprite.visible = true;
        applyClipEffects(PIXI, sprite, clip, currentComposition);
        const base = sprite.__tcBaseTransform || { scaleX: 1, scaleY: 1 };
        applyAnimatedTransform(
          sprite,
          clip,
          timeUs,
          currentComposition.width / 2,
          currentComposition.height / 2,
          base.scaleX,
          base.scaleY,
        );
      }
      stage.sortChildren();
    }

    function setComposition(source, timeUs = lastTimeUs, renderOptions = {}) {
      const nextComposition = normalizeComposition(source);
      previewGeneration += 1;
      previewShouldPlay = false;
      pendingPreview = null;
      const nextTimeUs = Math.max(0, Math.min(nextComposition.durationUs, Number(timeUs) || 0));
      composition = nextComposition;
      creativeMotion?.reset();
      syncVideoRuntimes(composition.videoClips);
      for (const runtime of videoRuntimes.values()) {
        runtime.video.pause();
        if (runtime.sprite) runtime.sprite.visible = false;
      }
      clearImages(new Set(composition.imageClips
        .filter((clip) => clip.visible !== false
          && nextTimeUs >= clip.startUs && nextTimeUs < clip.startUs + clip.durationUs)
        .map((clip) => clip.id)));
      if (!Number.isInteger(composition.width) || !Number.isInteger(composition.height)
        || composition.width < 1 || composition.height < 1) {
        throw new Error("La résolution du montage est invalide.");
      }
      const outputWidth = renderOptions.width ?? composition.width;
      const outputHeight = renderOptions.height ?? composition.height;
      const expectedScale = Math.min(outputWidth / composition.width, outputHeight / composition.height);
      const outputScale = renderOptions.scale ?? expectedScale;
      if (!Number.isSafeInteger(outputWidth) || !Number.isSafeInteger(outputHeight)
        || outputWidth < 1 || outputHeight < 1
        || outputWidth > composition.width || outputHeight > composition.height
        || !Number.isFinite(outputScale) || outputScale <= 0 || outputScale > 1
        || Math.abs(outputScale - expectedScale) > 0.000001) {
        throw new Error("La résolution réduite du rendu est invalide.");
      }
      renderWidth = outputWidth;
      renderHeight = outputHeight;
      app.renderer.resize(renderWidth, renderHeight);
      if (typeof stage.scale?.set === "function") stage.scale.set(outputScale);
      else if (outputScale !== 1) throw new Error("Le stage PixiJS ne peut pas appliquer l’échelle de prévisualisation.");
      const offsetX = (renderWidth - composition.width * outputScale) / 2;
      const offsetY = (renderHeight - composition.height * outputScale) / 2;
      if (typeof stage.position?.set === "function") stage.position.set(offsetX, offsetY);
      else if (offsetX !== 0 || offsetY !== 0) throw new Error("Le stage PixiJS ne peut pas centrer la prévisualisation.");
      clearText();
      textSprites = composition.textClips.map(buildTextRuntime);
    }

    async function loadVideo(clip) {
      if (!clip || !clip.url) throw new Error("Le clip vidéo n’a pas d’URL média.");
      let runtime = videoRuntimes.get(clip.id);
      if (runtime && runtime.url !== clip.url) {
        videoRuntimes.delete(clip.id);
        removeVideoRuntime(runtime);
        runtime = null;
      }
      if (!runtime) {
        runtime = createVideoRuntime(clip);
        videoRuntimes.set(clip.id, runtime);
      }
      if (runtime.texture) return runtime;
      if (!runtime.loadPromise) {
        const ready = runtime.video.readyState >= HTMLMediaElement.HAVE_METADATA
          ? Promise.resolve()
          : runtime.video.error
            ? Promise.reject(new Error(`La vidéo source a échoué avant la fin du chargement (networkState=${runtime.video.networkState}, readyState=${runtime.video.readyState}, mediaError=${runtime.video.error.code || 0}, source=${mediaSourceDescription(runtime.video)}).`))
            : waitFor(runtime.video, "loadedmetadata", MEDIA_EVENT_IDLE_TIMEOUT_MS, "Le chargement de la vidéo source a échoué.");
        runtime.loadPromise = ready.then(async () => {
          if (disposed || videoRuntimes.get(clip.id) !== runtime) return;
          if (runtime.video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) {
            await waitFor(runtime.video, "loadeddata", MEDIA_EVENT_IDLE_TIMEOUT_MS, "La première image de la vidéo source n’a pas été décodée.");
          }
          if (disposed || videoRuntimes.get(clip.id) !== runtime) return;
          addVideoTexture(runtime);
          fitVideo(runtime);
          if (runtime.texture) runtime.texture.source.update();
        }).finally(() => {
          runtime.loadPromise = null;
        });
      }
      await runtime.loadPromise;
      return runtime;
    }

    function updateVideoTransform(runtime, clip, timeUs) {
      if (!runtime?.sprite || !clip || !runtime.baseTransform) return;
      applyClipEffects(PIXI, runtime.sprite, clip, composition);
      applyAnimatedTransform(
        runtime.sprite,
        clip,
        timeUs,
        composition.width / 2,
        composition.height / 2,
        runtime.baseTransform.scaleX,
        runtime.baseTransform.scaleY,
      );
    }

    async function seekVideo(runtime, targetSeconds, beforeSeek) {
      const video = runtime.video;
      if (video.seeking) {
        await waitFor(video, "seeked", MEDIA_EVENT_IDLE_TIMEOUT_MS, "La recherche d’image vidéo n’a pas abouti.");
      }
      if (Math.abs(video.currentTime - targetSeconds) > 0.0005) {
        const sought = waitFor(video, "seeked", MEDIA_EVENT_IDLE_TIMEOUT_MS, "La recherche d’image vidéo n’a pas abouti.");
        beforeSeek?.(video);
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
      return Math.max(0, (clip.sourceInUs + Math.round(Math.max(0, timeUs - clip.startUs) * clip.playbackRate)) / 1000000);
    }

    function updateText(timeUs) {
      const activeClips = textSprites.filter((r) => {
        const { clip } = r;
        return clip.visible !== false && Boolean(clip.text)
          && timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs;
      });

      const visibleRuntimes = resolveVisibleTextClips(activeClips);

      for (const runtime of textSprites) {
        const { clip, wrapper, baseX, baseY, blockMask, blockBounds, tokenNodes } = runtime;
        const visible = visibleRuntimes.has(runtime);
        wrapper.visible = visible;
        if (!visible) continue;
        applyAnimatedTransform(wrapper, clip, timeUs, baseX, baseY, 1, 1);
        const block = textAnimationValues(clip, timeUs, [{ kind: "block", id: null }]);
        wrapper.position.x += block.position_x;
        wrapper.position.y += block.position_y;
        wrapper.scale.x *= block.scale_x;
        wrapper.scale.y *= block.scale_y;
        wrapper.rotation += block.rotation_degrees * Math.PI / 180;
        wrapper.alpha *= block.opacity;
        applyRevealMask(runtime.content, blockMask, blockBounds, block.reveal_progress);
        for (const [tokenId, item] of tokenNodes) {
          const targets = [{ kind: "token", id: tokenId }];
          if (item.token.groupId) targets.unshift({ kind: "group", id: item.token.groupId });
          const local = textAnimationValues(clip, timeUs, targets);
          item.wrapper.position.set(item.baseX + local.position_x, item.baseY + local.position_y);
          item.wrapper.scale.set(local.scale_x, local.scale_y);
          item.wrapper.rotation = local.rotation_degrees * Math.PI / 180;
          item.wrapper.alpha = local.opacity;
          applyRevealMask(item.content, item.mask, item.node.getLocalBounds(), local.reveal_progress);
        }
      }
    }

    async function renderPreviewFrame(timeUs) {
      await updateImages(timeUs);
      const activeVideos = activeVideoClips(timeUs);
      updateText(timeUs);
      for (const clip of activeVideos) {
        const runtime = videoRuntimes.get(clip.id);
        if (!runtime?.sprite) continue;
        runtime.sprite.visible = clip.visible !== false;
        runtime.sprite.zIndex = trackLayerZ(clip.trackIndex, 0);
        updateVideoTransform(runtime, clip, timeUs);
        if (runtime.video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
          runtime.texture.source.update();
        }
      }
      stage.sortChildren();
      creativeMotion?.update(timeUs);
      app.renderer.render(stage);
    }

    async function renderPreviewRequest(request) {
      const requestedTimeUs = request.shouldPlay ? lastTimeUs : request.timeUs;
      const clips = activeVideoClips(requestedTimeUs);
      const activeIds = new Set(clips.map((clip) => clip.id));
      evictInactiveVideoRuntimes(activeIds);
      if (!clips.length) {
        if (isCurrentPreview(request)) await renderPreviewFrame(requestedTimeUs);
        return;
      }

      const loaded = await Promise.all(clips.map(async (clip) => ({ clip, runtime: await loadVideo(clip) })));
      if (!isCurrentPreview(request)) return;

      const latestTimeUs = request.shouldPlay ? lastTimeUs : request.timeUs;
      const latestIds = new Set(activeVideoClips(latestTimeUs).map((clip) => clip.id));
      if (loaded.length !== latestIds.size || loaded.some(({ clip }) => !latestIds.has(clip.id))) return;
      await Promise.all(loaded.map(async ({ clip, runtime }) => {
        const video = runtime.video;
        video.playbackRate = clip.playbackRate;
        video.muted = videoSourceAudioMuted(clip);
        if ("preservesPitch" in video) video.preservesPitch = true;
        const target = previewTargetSeconds(clip, latestTimeUs);
        if (request.shouldPlay) {
          if (video.paused) {
            await seekVideo(runtime, target);
            if (!isCurrentPreview(request)) return;
            const latestTarget = previewTargetSeconds(clip, lastTimeUs);
            if (Math.abs(video.currentTime - latestTarget) > 0.08) {
              await seekVideo(runtime, latestTarget);
              if (!isCurrentPreview(request)) return;
            }
            try {
              await video.play();
            } catch (error) {
              if (isCurrentPreview(request)) options.onError?.(error);
            }
          } else if (Math.abs(video.currentTime - target) > 0.08) {
            video.currentTime = target;
          }
        } else {
          video.pause();
          await seekVideo(runtime, target);
          if (isCurrentPreview(request)) video.pause();
        }
        if (!isCurrentPreview(request)) return;
        if (runtime.texture) runtime.texture.source.update();
        fitVideo(runtime);
        if (runtime.sprite) runtime.sprite.visible = clip.visible !== false;
      }));
      if (!isCurrentPreview(request)) return;
      await renderPreviewFrame(request.shouldPlay ? lastTimeUs : request.timeUs);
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
      const clips = activeVideoClips(lastTimeUs);
      const activeIds = new Set(clips.map((clip) => clip.id));
      evictInactiveVideoRuntimes(activeIds);
      const loaded = await Promise.all(clips.map(async (clip) => ({ clip, runtime: await loadVideo(clip) })));
      for (const { clip, runtime } of loaded) {
        const video = runtime.video;
        video.playbackRate = clip.playbackRate;
        if ("preservesPitch" in video) video.preservesPitch = true;
        video.pause();
        const target = previewTargetSeconds(clip, lastTimeUs);
        await seekVideo(runtime, target);
        if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) {
          await waitFor(video, "loadeddata", MEDIA_EVENT_IDLE_TIMEOUT_MS, "La vidéo source n’a pas décodé l’image recherchée.");
        }
        if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) {
          throw new Error("La vidéo source ne contient pas d’image décodée après la recherche.");
        }
        const sourceFrameDuration = clip.sourceFpsNum > 0 && clip.sourceFpsDen > 0
          ? clip.sourceFpsDen / clip.sourceFpsNum
          : Number(options.sourceFrameDurationSeconds || (1 / 24));
        const halfFrame = 0.5 * sourceFrameDuration;
        if (Math.abs(video.currentTime - target) > halfFrame + 0.006) {
          throw new Error("La vidéo source n’a pas décodé l’image demandée à la précision de la composition.");
        }
        if (runtime.texture) runtime.texture.source.update();
        fitVideo(runtime);
        if (runtime.sprite) {
          runtime.sprite.visible = clip.visible !== false;
          runtime.sprite.zIndex = trackLayerZ(clip.trackIndex, 0);
        }
      }
      await updateImages(lastTimeUs);
      for (const { clip, runtime } of loaded) updateVideoTransform(runtime, clip, lastTimeUs);
      updateText(lastTimeUs);
      creativeMotion?.update(lastTimeUs);
      stage.sortChildren();
      app.renderer.render(stage);
      const topmostClip = clips.at(-1);
      const topmostRuntime = topmostClip ? videoRuntimes.get(topmostClip.id) : null;
      return {
        canvas: app.canvas,
        mediaTimeSeconds: topmostRuntime?.video.currentTime ?? null,
        width: renderWidth,
        height: renderHeight,
      };
    }

    return {
      app,
      canvas: app.canvas,
      get video() {
        const clip = activeVideoClips(lastTimeUs).at(-1);
        return clip ? videoRuntimes.get(clip.id)?.video || null : null;
      },
      pixiVersion: PIXI.VERSION,
      backend: "webgl2",
      get activeVideoId() { return activeVideoClips(lastTimeUs).at(-1)?.id || ""; },
      setComposition,
      preview,
      seekAndRender,
      destroy() {
        disposed = true;
        previewGeneration += 1;
        previewShouldPlay = false;
        pendingPreview = null;
        for (const runtime of videoRuntimes.values()) removeVideoRuntime(runtime);
        videoRuntimes.clear();
        creativeMotion?.destroy();
        clearText();
        clearImages();
        app.destroy(true);
      },
    };
  }

  function baselineH264Codec(width, height, fps) {
    if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height)
      || width < 2 || height < 2 || width % 2 !== 0 || height % 2 !== 0
      || !Number.isFinite(fps) || fps <= 0) {
      throw new Error("Les dimensions ou la cadence ne permettent pas de configurer H.264 Baseline.");
    }
    const frameMacroblocks = Math.ceil(width / 16) * Math.ceil(height / 16);
    const macroblocksPerSecond = Math.ceil(frameMacroblocks * fps);
    const levels = [
      { idc: 30, maxFrameMacroblocks: 1620, maxMacroblocksPerSecond: 40_500 },
      { idc: 31, maxFrameMacroblocks: 3600, maxMacroblocksPerSecond: 108_000 },
      { idc: 32, maxFrameMacroblocks: 5120, maxMacroblocksPerSecond: 216_000 },
      { idc: 40, maxFrameMacroblocks: 8192, maxMacroblocksPerSecond: 245_760 },
      { idc: 41, maxFrameMacroblocks: 8192, maxMacroblocksPerSecond: 245_760 },
      { idc: 42, maxFrameMacroblocks: 8704, maxMacroblocksPerSecond: 522_240 },
      { idc: 50, maxFrameMacroblocks: 22_080, maxMacroblocksPerSecond: 589_824 },
      { idc: 51, maxFrameMacroblocks: 36_864, maxMacroblocksPerSecond: 983_040 },
      { idc: 52, maxFrameMacroblocks: 36_864, maxMacroblocksPerSecond: 2_073_600 },
    ];
    const level = levels.find((candidate) => frameMacroblocks <= candidate.maxFrameMacroblocks
      && macroblocksPerSecond <= candidate.maxMacroblocksPerSecond);
    if (!level) throw new Error("La résolution et la cadence dépassent le niveau H.264 Baseline maximal pris en charge.");
    return `avc1.4200${level.idc.toString(16).padStart(2, "0")}`;
  }

  async function probeH264Encoder(width, height, fps) {
    if (typeof VideoEncoder === "undefined") {
      throw new Error("VideoEncoder WebCodecs n’est pas disponible dans la surface CEF Outils web.");
    }
    const config = {
      codec: baselineH264Codec(width, height, fps),
      width,
      height,
      bitrate: Math.round(width * height * fps * 0.24),
      bitrateMode: "variable",
      framerate: fps,
      hardwareAcceleration: "prefer-hardware",
      latencyMode: "realtime",
      avc: { format: "annexb" },
    };
    let supported;
    try {
      supported = await VideoEncoder.isConfigSupported(config);
    } catch (error) {
      throw new Error("La surface CEF Outils web n’a pas pu vérifier son encodeur H.264 Annex B.", { cause: error });
    }
    if (!supported.supported || supported.config?.codec !== config.codec
      || supported.config?.width !== width || supported.config?.height !== height
      || supported.config?.avc?.format !== "annexb") {
      throw new Error(`La surface CEF Outils web ne peut pas encoder ${width} × ${height} à ${fps} i/s en H.264 Baseline Annex B (${config.codec}).`);
    }
    return supported.config;
  }

  async function encodeComposition(renderer, source, uploadUrl, options) {
    if (!renderer || typeof VideoEncoder === "undefined" || typeof VideoFrame === "undefined") {
      throw new Error("VideoEncoder H.264 et VideoFrame WebCodecs doivent être disponibles dans la surface CEF Outils web.");
    }
    const composition = normalizeComposition(source);
    const fps = composition.fpsNum / composition.fpsDen;
    const requestedStartUs = Number.isSafeInteger(options.startUs) ? options.startUs : 0;
    const requestedEndUs = Number.isSafeInteger(options.endUs) ? options.endUs : composition.durationUs;
    const frameStart = Math.floor(requestedStartUs * composition.fpsNum / (1000000 * composition.fpsDen));
    const frameEnd = Math.ceil(requestedEndUs * composition.fpsNum / (1000000 * composition.fpsDen));
    const frameCount = frameEnd - frameStart;
    if (!Number.isFinite(fps) || fps <= 0 || !Number.isSafeInteger(frameCount) || frameCount < 1 || frameCount > 36000) {
      throw new Error("Le montage doit durer entre une image et 10 minutes pour être exporté.");
    }
    const outputWidth = options.outputWidth ?? composition.width;
    const outputHeight = options.outputHeight ?? composition.height;
    const outputScale = options.renderScale
      ?? Math.min(outputWidth / composition.width, outputHeight / composition.height);
    const actualStartUs = Math.round(frameStart * 1000000 * composition.fpsDen / composition.fpsNum);
    const actualEndUs = Math.round(frameEnd * 1000000 * composition.fpsDen / composition.fpsNum);
    renderer.setComposition(composition, actualStartUs, {
      width: outputWidth,
      height: outputHeight,
      scale: outputScale,
    });
    if (renderer.canvas.width !== outputWidth || renderer.canvas.height !== outputHeight) {
      throw new Error("Le canvas PixiJS ne correspond pas aux dimensions WebCodecs prévues.");
    }
    const encoderConfig = options.encoderConfig || await probeH264Encoder(outputWidth, outputHeight, fps);
    if (encoderConfig.codec !== baselineH264Codec(outputWidth, outputHeight, fps)
      || encoderConfig.width !== outputWidth || encoderConfig.height !== outputHeight
      || encoderConfig.avc?.format !== "annexb") {
      throw new Error("La configuration WebCodecs H.264 ne correspond pas aux dimensions préparées.");
    }

    let sequence = 0;
    let bytesTotal = 0;
    let pendingBytes = 0;
    let pendingChunks = [];
    let uploadError = null;
    let uploadChain = Promise.resolve();
    let expectedOutputFrame = 0;
    const beginUpload = await fetch(uploadUrl + "/start", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        codec: "h264_annexb",
        profile: encoderConfig.codec,
        width: outputWidth,
        height: outputHeight,
        fpsNum: composition.fpsNum,
        fpsDen: composition.fpsDen,
        frameCount,
      }),
    });
    if (!beginUpload.ok) throw new Error("Le flux H.264 Annex B temporaire n’a pas pu être initialisé.");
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
        if (uploadError) return;
        const frameIndex = Math.round(chunk.timestamp * composition.fpsNum / (1000000 * composition.fpsDen));
        if (!Number.isSafeInteger(frameIndex) || frameIndex !== expectedOutputFrame || frameIndex >= frameCount) {
          uploadError = new Error("WebCodecs a renvoyé une image H.264 hors ordre ou dupliquée.");
          return;
        }
        expectedOutputFrame += 1;
        const bytes = new Uint8Array(chunk.byteLength);
        chunk.copyTo(bytes);
        pendingChunks.push(bytes);
        pendingBytes += bytes.byteLength;
        bytesTotal += bytes.byteLength;
        if (pendingBytes >= 4 * 1024 * 1024) sendPending();
      },
      error(error) { uploadError = error; },
    });
    encoder.configure(encoderConfig);
    try {
      for (let frameIndex = 0; frameIndex < frameCount; frameIndex += 1) {
        if (options.shouldCancel?.()) throw new Error("Rendu annulé.");
        if (uploadError) throw uploadError;
        const timestamp = Math.round(frameIndex * 1000000 * composition.fpsDen / composition.fpsNum);
        const frameDuration = Math.round(1000000 * composition.fpsDen / composition.fpsNum);
        const sourceTime = Math.round((frameStart + frameIndex) * 1000000 * composition.fpsDen / composition.fpsNum);
        const traceFrame = frameIndex < 2 || (frameIndex + 1) % Math.max(1, Math.round(fps * 30)) === 0;
        if (traceFrame) await options.onFrameStage?.(frameIndex + 1, "seek_started");
        const rendered = await renderer.seekAndRender(sourceTime);
        if (traceFrame) await options.onFrameStage?.(frameIndex + 1, "seek_completed");
        if (rendered.width !== outputWidth || rendered.height !== outputHeight) {
          throw new Error("PixiJS a rendu une image dont la résolution ne correspond pas au montage.");
        }
        const frame = new VideoFrame(rendered.canvas, { timestamp, duration: frameDuration });
        encoder.encode(frame, { keyFrame: frameIndex === 0 || frameIndex % Math.max(1, Math.round(fps * 5)) === 0 });
        frame.close();
        if (traceFrame) await options.onFrameStage?.(frameIndex + 1, "encoded");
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
      if (expectedOutputFrame !== frameCount) throw new Error("WebCodecs n’a pas encodé toutes les images prévues en H.264.");
      sendPending();
      await uploadChain;
      if (uploadError) throw uploadError;
      encoder.close();
      const response = await fetch(uploadUrl + "/complete", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ sequence, bytes: bytesTotal, frames: expectedOutputFrame }),
      });
      if (!response.ok) throw new Error("Le flux H.264 reçu est incomplet; le rendu n’est pas validé.");
      return {
        codec: "h264",
        bitstreamFormat: "annexb",
        encoder: encoderConfig,
        frameCount,
        fpsNum: composition.fpsNum,
        fpsDen: composition.fpsDen,
        width: outputWidth,
        height: outputHeight,
        startUs: actualStartUs,
        endUs: actualEndUs,
        bytes: bytesTotal,
        pixiVersion: renderer.pixiVersion,
        backend: renderer.backend,
        hardwareAccelerationRequested: encoderConfig.hardwareAcceleration || "no-preference",
        hardwareAccelerationSelected: "non communiqué par WebCodecs",
      };
    } catch (error) {
      encoder.close();
      throw error;
    }
  }

  global.TCCompositionRenderer = {
    createCompositionRenderer,
    encodeComposition,
    baselineH264Codec,
    probeH264Encoder,
    evaluateProperty,
    normalizeComposition,
    activeVideoClipsAt,
    resolveVisibleTextClips,
    videoSourceAudioMuted,
    measureTokenPrefixWidth,
  };
})(window);
