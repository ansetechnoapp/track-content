(function (global) {
  "use strict";

  function first(object, camel, snake, fallback) {
    const value = object[camel] === undefined ? object[snake] : object[camel];
    return value === undefined ? fallback : value;
  }

  function imageSequencerCollection(source) {
    const camel = source.imageSequencers;
    const snake = source.image_sequencers;
    if (camel !== undefined && snake !== undefined) {
      if (camel === snake) return camel;
      if (Array.isArray(camel) && Array.isArray(snake)) {
        if (camel.length === 0) return snake;
        if (snake.length === 0) return camel;
      }
      throw new Error("La composition fournit deux listes de séquenceurs d’images ambiguës.");
    }
    return camel === undefined ? (snake === undefined ? [] : snake) : camel;
  }

  const IMAGE_SEQUENCER_LAYOUTS = new Set([
    "full_bleed",
    "detail_pair",
    "collage_three",
    "split_compare",
    "filmstrip",
    "annotated_card",
    "timeline_axis",
  ]);
  const SEQUENCER_PACING_MODES = new Set(["fixed_cadence", "equal_duration", "voice_sync", "marker_sync"]);
  const MAX_SEQUENCER_DURATION_US = 6 * 60 * 60 * 1_000_000;

  function sequencerInteger(value, label, minimum = 0) {
    const number = Number(value);
    if (!Number.isSafeInteger(number) || number < minimum) throw new Error(`${label} du séquenceur invalide.`);
    return number;
  }

  function sequencerRect(x, y, width, height, extra = {}) {
    return { x, y, width, height, ...extra };
  }

  function sequencerCellRects(layout, width, height) {
    const shortSide = Math.min(width, height);
    if (layout === "full_bleed" || layout === "timeline_axis") {
      return { active: sequencerRect(0, 0, width, height) };
    }
    if (layout === "annotated_card") {
      const cardWidth = width * 0.88;
      const cardHeight = height * 0.88;
      return {
        active: sequencerRect((width - cardWidth) / 2, (height - cardHeight) / 2, cardWidth, cardHeight, { rounded: true }),
      };
    }
    const detail = layout === "detail_pair";
    const collage = layout === "collage_three";
    const filmstrip = layout === "filmstrip";
    const padding = shortSide * (detail ? 0.012 : (filmstrip || collage ? 0.01 : 0.01));
    const gap = padding;
    const innerWidth = Math.max(1, width - 2 * padding);
    const innerHeight = Math.max(1, height - 2 * padding);
    if (detail || collage) {
      const ratio = detail ? 1.75 : 1.55;
      const columnWidth = Math.max(1, innerWidth - gap) / (ratio + 1) * ratio;
      const rightWidth = Math.max(1, innerWidth - gap - columnWidth);
      const rowHeight = Math.max(1, innerHeight - gap) / 2;
      return detail ? {
        hero: sequencerRect(padding, padding, columnWidth, innerHeight),
        leftDetail: sequencerRect(padding + columnWidth + gap, padding, rightWidth, rowHeight),
        rightDetail: sequencerRect(padding + columnWidth + gap, padding + rowHeight + gap, rightWidth, rowHeight),
      } : {
        lead: sequencerRect(padding, padding, columnWidth, innerHeight),
        upperRight: sequencerRect(padding + columnWidth + gap, padding, rightWidth, rowHeight),
        lowerRight: sequencerRect(padding + columnWidth + gap, padding + rowHeight + gap, rightWidth, rowHeight),
      };
    }
    if (filmstrip) {
      const stripHeight = height * 0.23;
      const heroHeight = Math.max(1, innerHeight - gap - stripHeight);
      const thumbnailWidth = Math.max(1, (innerWidth - 2 * gap) / 3);
      const stripY = padding + heroHeight + gap;
      return {
        hero: sequencerRect(padding, padding, innerWidth, heroHeight),
        previousThumbnail: sequencerRect(padding, stripY, thumbnailWidth, stripHeight),
        activeThumbnail: sequencerRect(padding + thumbnailWidth + gap, stripY, thumbnailWidth, stripHeight),
        nextThumbnail: sequencerRect(padding + 2 * (thumbnailWidth + gap), stripY, thumbnailWidth, stripHeight),
      };
    }
    const columnWidth = Math.max(1, (innerWidth - gap) / 2);
    return {
      left: sequencerRect(padding, padding, columnWidth, innerHeight),
      right: sequencerRect(padding + columnWidth + gap, padding, columnWidth, innerHeight),
    };
  }

  function projectImageSequencerFrame(sequence, timeUs, width, height) {
    if (!sequence || !Number.isSafeInteger(Number(timeUs))) throw new Error("Le temps de projection du séquenceur est invalide.");
    if (sequence.visible === false) return null;
    const time = Number(timeUs);
    const startUs = sequence.startUs;
    const endUs = startUs + sequence.durationUs;
    if (time < startUs || time >= endUs) return null;
    const slots = sequence.slots;
    let low = 0;
    let high = slots.length;
    let activeIndex = -1;
    while (low < high) {
      const middle = low + Math.floor((high - low) / 2);
      const slot = slots[middle];
      if (time < slot.startUs) high = middle;
      else if (time >= slot.endUs) low = middle + 1;
      else {
        activeIndex = middle;
        break;
      }
    }
    if (activeIndex < 0) return null;
    const active = slots[activeIndex];
    const rects = sequencerCellRects(sequence.layout, width, height);
    const take = (index, role) => {
      const slot = slots[index] || null;
      const rect = rects[role];
      if (!rect) return null;
      return {
        role,
        slotId: slot?.id ?? null,
        slotIndex: slot?.index ?? null,
        assetId: slot?.assetId ?? null,
        url: slot?.url ?? "",
        cropMode: slot?.cropMode ?? "cover",
        label: slot?.label ?? "",
        ...rect,
      };
    };
    let cells;
    switch (sequence.layout) {
      case "full_bleed":
        cells = [take(activeIndex, "active")];
        break;
      case "detail_pair":
        cells = [take(activeIndex, "hero"), take(activeIndex - 1, "leftDetail"), take(activeIndex + 1, "rightDetail")];
        break;
      case "collage_three":
        cells = [take(activeIndex, "lead"), take(activeIndex + 1, "upperRight"), take(activeIndex + 2, "lowerRight")];
        break;
      case "split_compare":
        cells = [take(activeIndex, "left"), take(activeIndex + 1, "right")];
        break;
      case "filmstrip":
        cells = [
          take(activeIndex, "hero"),
          take(activeIndex - 1, "previousThumbnail"),
          take(activeIndex, "activeThumbnail"),
          take(activeIndex + 1, "nextThumbnail"),
        ];
        break;
      case "annotated_card":
        cells = [take(activeIndex, "active")];
        break;
      case "timeline_axis":
        cells = [take(activeIndex, "active")];
        break;
      default:
        throw new Error("La mise en page du séquenceur n’est pas prise en charge par PixiJS.");
    }
    return {
      instanceId: sequence.id,
      trackIndex: sequence.trackIndex,
      layout: sequence.layout,
      accentColor: sequence.accentColor,
      startUs,
      endUs,
      activeSlotIndex: activeIndex,
      activeSlotId: active.id,
      position: activeIndex + 1,
      total: slots.length,
      progress: Math.max(0, Math.min(1, (time - startUs) / sequence.durationUs)),
      annotation: active.label,
      frameKey: sequence.id + ":" + activeIndex,
      cells: cells.filter(Boolean),
    };
  }

  function isQuizPortraitFormat(width, height) {
    return Number.isSafeInteger(width) && Number.isSafeInteger(height)
      && width > 0 && height > 0 && width * 16 === height * 9;
  }

  function isQuizLandscapeFormat(width, height) {
    return Number.isSafeInteger(width) && Number.isSafeInteger(height)
      && width > 0 && height > 0 && width * 9 === height * 16;
  }

  function isQuizSupportedFormat(width, height) {
    return isQuizPortraitFormat(width, height) || isQuizLandscapeFormat(width, height);
  }

  function quizPortraitFormatError() {
    return "Le quiz nécessite une composition au format exact 9:16 vertical ou 16:9 paysage.";
  }

  function resolveQuizLayout(width, height) {
    if (!isQuizSupportedFormat(width, height)) throw new Error(quizPortraitFormatError());
    if (isQuizLandscapeFormat(width, height)) {
      const panelLeft = width * 0.52;
      const panelWidth = width * 0.43;
      const scale = Math.min(panelWidth / 928, height / 1080 * 0.9);
      return {
        orientation: "landscape",
        scale,
        mapX: (value) => panelLeft + (value - 76) * scale,
        mapY: (value) => value * height / 1920,
        clue: { x: width * 0.06, y: height * 0.2, width: width * 0.4, height: height * 0.58 },
        instructionX: panelLeft + panelWidth / 2,
        instructionY: height * 0.23,
        choiceY: (index) => height * (0.3 + index * 0.09),
        choiceHeight: height * 0.08,
        timerY: height * 0.62,
        bottomCardY: height * 0.7,
        bottomCardHeight: height * 0.14,
        ctaY: height * 0.92,
      };
    }

    const scale = Math.min(width / 1080, height / 1920);
    const offsetX = (width - 1080 * scale) / 2;
    const offsetY = (height - 1920 * scale) / 2;
    const mapX = (value) => offsetX + value * scale;
    const mapY = (value) => offsetY + value * scale;
    return {
      orientation: "portrait",
      scale,
      mapX,
      mapY,
      clue: { x: mapX(130), y: mapY(390), width: 820 * scale, height: 430 * scale },
      instructionX: mapX(540),
      instructionY: mapY(850),
      choiceY: (index) => mapY(930 + index * 124),
      choiceHeight: 108 * scale,
      timerY: mapY(1370),
      bottomCardY: mapY(1540),
      bottomCardHeight: 164 * scale,
      ctaY: mapY(1810),
    };
  }

  function resolveQuizAnswerGlowBounds(layout) {
    const scale = layout.scale;
    return {
      x: layout.mapX(68),
      y: layout.bottomCardY - 8 * scale,
      width: 944 * scale,
      height: layout.bottomCardHeight + 16 * scale,
    };
  }

  function drawQuizAnswerGlow(runtime) {
    const bounds = runtime.answerGlowBounds;
    runtime.answerGlow.clear().roundRect(
      bounds.x,
      bounds.y,
      bounds.width,
      bounds.height,
      34 * runtime.scale,
    ).stroke({ color: "#48d597", width: 14 * runtime.scale, alpha: 0.42 });
  }

  function resolveTextBoxContentOffsetX(widthPercent, alignment, compositionWidth) {
    const width = Number(widthPercent);
    const frameWidth = Number(compositionWidth);
    if (!Number.isFinite(width) || width <= 0 || width > 100
      || !Number.isFinite(frameWidth) || frameWidth <= 0) return 0;
    const halfWidth = frameWidth * width / 200;
    if (alignment === "left") return -halfWidth;
    if (alignment === "right") return halfWidth;
    return 0;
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

  const DEFAULT_BODY_RIG = { head: [50, 18], shoulders: [50, 34], pelvis: [50, 62] };

  function puppetEase(name, t) {
    const u = Math.max(0, Math.min(1, t));
    const curves = { smooth: [0.42, 0, 0.58, 1], snappy: [0.2, 0.9, 0.25, 1], expo_out: [0.16, 1, 0.3, 1], overshoot: [0.34, 1.56, 0.64, 1] };
    const curve = curves[name];
    if (!curve) return u;
    const bez = (s, a, b) => 3 * (1 - s) * (1 - s) * s * a + 3 * (1 - s) * s * s * b + s * s * s;
    let low = 0, high = 1;
    for (let index = 0; index < 18; index += 1) {
      const middle = (low + high) / 2;
      if (bez(middle, curve[0], curve[2]) < u) low = middle;
      else high = middle;
    }
    return bez((low + high) / 2, curve[1], curve[3]);
  }

  function evaluatePuppetDelta(composition, clipId, timeUs) {
    const source = composition.stageRigs[clipId];
    const rig = source && source.enabled !== false ? source : DEFAULT_BODY_RIG;
    const shoulders = rig.shoulders || DEFAULT_BODY_RIG.shoulders;
    const pelvis = rig.pelvis || DEFAULT_BODY_RIG.pelvis;
    const width = Math.max(1, composition.width);
    const height = Math.max(1, composition.height);
    let dx = 0, dy = 0, rot = 0, sx = 1, sy = 1;
    let ox = pelvis[0], oy = pelvis[1], has = false;
    for (const action of composition.stageActions) {
      if (action.targetClipId !== clipId) continue;
      const start = action.startUs;
      const duration = Math.max(1, action.durationUs);
      const end = start + duration;
      const intensity = Number.isFinite(action.intensity) ? action.intensity : 1;
      const rawProgress = Math.max(0, Math.min(1, (timeUs - start) / duration));
      if (action.kind === "head_tilt") {
        if (timeUs < start || timeUs > end) continue;
        const phase = Math.sin(rawProgress * 2 * Math.PI);
        rot += 4.5 * intensity * phase;
        dx += width * 0.004 * intensity * phase;
        ox = shoulders[0]; oy = shoulders[1]; has = true;
      } else if (action.kind === "breathing") {
        if (timeUs < start || timeUs > end) continue;
        const cycle = 0.5 * (1 - Math.cos(rawProgress * 2 * Math.PI));
        sy *= 1 + 0.018 * intensity * cycle;
        sx *= 1 - 0.006 * intensity * cycle;
        dy -= height * 0.004 * intensity * cycle;
        has = true;
      } else if (action.kind === "subtle_nod") {
        if (timeUs < start || timeUs > end) continue;
        const pulse = Math.max(0, Math.sin(rawProgress * 4 * Math.PI));
        dy += height * 0.009 * intensity * pulse;
        rot += 1.8 * intensity * pulse;
        ox = shoulders[0]; oy = shoulders[1]; has = true;
      } else if (action.kind === "lean_in") {
        if (timeUs < start) continue;
        const eased = puppetEase(action.easing, timeUs > end ? 1 : rawProgress);
        sx *= 1 + 0.06 * intensity * eased;
        sy *= 1 + 0.06 * intensity * eased;
        rot += 2 * intensity * eased;
        dy -= height * 0.012 * intensity * eased;
        has = true;
      }
    }
    return { dx, dy, rot, sx, sy, ox, oy, has };
  }

  function applyPuppetPivot(sprite, puppet) {
    if (!puppet.has) {
      if (sprite.__tcPuppetPivot) {
        sprite.pivot.set(0, 0);
        sprite.__tcPuppetPivot = null;
      }
      return;
    }
    const bounds = typeof sprite.getLocalBounds === "function" ? sprite.getLocalBounds() : null;
    const width = bounds ? Math.max(0, bounds.width) : 0;
    const height = bounds ? Math.max(0, bounds.height) : 0;
    if (width <= 0 || height <= 0) return;
    const pivotX = width * puppet.ox / 100;
    const pivotY = height * puppet.oy / 100;
    sprite.__tcPuppetPivot = [pivotX, pivotY];
    sprite.pivot.set(pivotX, pivotY);
    sprite.position.x += pivotX * sprite.scale.x;
    sprite.position.y += pivotY * sprite.scale.y;
  }

  function normalizeComposition(source, renderOptions = {}) {
    const videoPlaybackRates = first(source, "videoPlaybackRates", "video_playback_rates", {}) || {};
    const videoFitModes = first(source, "videoFitModes", "video_fit_modes", {}) || {};
    const visualFitModes = first(source, "visualFitModes", "visual_fit_modes", {}) || {};
    const canvasBackgroundModes = first(source, "canvasBackgroundModes", "canvas_background_modes", {}) || {};
    const canvasBackgroundColors = first(source, "canvasBackgroundColors", "canvas_background_colors", {}) || {};
    const sourceAudioMutedClipIds = new Set(
      first(source, "sourceAudioMutedClipIds", "source_audio_muted_clip_ids", []) || [],
    );
    const disabledClipIds = new Set(
      first(source, "disabledClipIds", "disabled_clip_ids", []) || [],
    );
    const sourceVisualVariations = first(source, "clipVisualVariations", "clip_visual_variations", {}) || {};
    if (typeof sourceVisualVariations !== "object" || Array.isArray(sourceVisualVariations)) {
      throw new Error("Les variations des clips vidéo de la composition sont invalides.");
    }
    const clipVisualVariations = {};
    for (const [clipId, variation] of Object.entries(sourceVisualVariations)) {
      if (!clipId || !variation || typeof variation !== "object" || Array.isArray(variation)) {
        throw new Error("Une variation de clip vidéo est invalide.");
      }
      const normalized = {};
      for (const key of ["flip_horizontal", "reframe_crop", "slow_zoom", "subtle_look"]) {
        if (variation[key] !== undefined && typeof variation[key] !== "boolean") {
          throw new Error("Une option de variation de clip vidéo doit être booléenne.");
        }
        normalized[key] = variation[key] === true;
      }
      clipVisualVariations[clipId] = normalized;
    }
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
        if (!clipId || !["grayscale", "sepia", "gaussian_blur", "drop_shadow", "glow", "color_adjust", "vignette"].includes(kind)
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
    const sourceBlendModes = first(source, "clipBlendModes", "clip_blend_modes", {}) || {};
    const clipBlendModes = {};
    for (const [clipId, mode] of Object.entries(sourceBlendModes)) {
      const m = String(mode || "normal");
      if (!clipId || !["normal", "add", "multiply", "screen", "darken", "lighten"].includes(m)) {
        throw new Error("Un mode de fusion de la composition est invalide.");
      }
      clipBlendModes[clipId] = m;
    }
    const sourceClipMasks = first(source, "clipMasks", "clip_masks", {}) || {};
    const clipMasks = {};
    for (const [clipId, mask] of Object.entries(sourceClipMasks)) {
      if (!clipId || !mask || typeof mask !== "object") continue;
      clipMasks[clipId] = {
        shape: String(first(mask, "shape", "shape", "rectangle")),
        xPercent: Number(first(mask, "xPercent", "x_percent", 50)),
        yPercent: Number(first(mask, "yPercent", "y_percent", 50)),
        widthPercent: Number(first(mask, "widthPercent", "width_percent", 80)),
        heightPercent: Number(first(mask, "heightPercent", "height_percent", 80)),
        cornerRadiusPx: Number(first(mask, "cornerRadiusPx", "corner_radius_px", 0)),
        featherPx: Number(first(mask, "featherPx", "feather_px", 0)),
        invert: Boolean(first(mask, "invert", "invert", false)),
      };
    }
    const sourceTransformGroups = first(source, "transformGroups", "transform_groups", []) || [];
    const transformGroups = Array.isArray(sourceTransformGroups)
      ? sourceTransformGroups.map((group) => ({
          groupId: String(first(group, "groupId", "group_id", "")),
          memberClipIds: (first(group, "memberClipIds", "member_clip_ids", []) || []).map(String),
        })).filter((g) => g.groupId)
      : [];
    const sourceTracks = first(source, "tracks", "tracks", []) || [];
    if (!Array.isArray(sourceTracks)) throw new Error("La liste des pistes de la composition est invalide.");
    const tracks = sourceTracks.map((track) => ({
      locked: Boolean(track.locked),
      visible: first(track, "visible", "visible", true) !== false,
      muted: first(track, "muted", "muted", false) === true,
    }));
    const soloTrackIdValue = first(renderOptions, "soloTrackId", "solo_track_id",
      first(source, "soloTrackId", "solo_track_id", ""));
    const soloTrackId = soloTrackIdValue === null || soloTrackIdValue === undefined || soloTrackIdValue === ""
      ? ""
      : String(soloTrackIdValue);
    const trackState = (clip) => {
      const trackIndex = Number(first(clip, "trackIndex", "track_index", 0));
      const track = tracks[trackIndex] || {};
      const disabled = disabledClipIds.has(first(clip, "id", "clip_id", ""));
      const sourceTrackId = String(first(clip, "trackId", "track_id", sourceTracks[trackIndex]?.track_id ?? ""));
      const soloHidden = Boolean(soloTrackId && sourceTrackId && sourceTrackId !== soloTrackId);
      return {
        trackIndex,
        visible: !disabled && !soloHidden
          && first(clip, "visible", "visible", track.visible ?? true) !== false,
        muted: disabled
          || soloHidden
          || first(clip, "muted", "muted", false) === true
          || track.muted === true,
      };
    };
    const rawSequencers = imageSequencerCollection(source);
    if (!Array.isArray(rawSequencers)) throw new Error("La liste des séquenceurs d’images est invalide.");
    if (rawSequencers.length > 10_000) throw new Error("La composition dépasse 10 000 séquenceurs d’images.");
    const sourceAssetsValue = first(source, "assets", "assets", undefined);
    if (sourceAssetsValue !== undefined && !Array.isArray(sourceAssetsValue)) {
      throw new Error("La liste des assets de la composition est invalide.");
    }
    const sourceAssets = Array.isArray(sourceAssetsValue) ? sourceAssetsValue : [];
    const assetsById = new Map();
    for (const asset of sourceAssets) {
      const assetId = String(first(asset, "assetId", "asset_id", ""));
      if (!assetId) continue;
      if (assetsById.has(assetId)) throw new Error("Un asset du séquenceur est dupliqué.");
      assetsById.set(assetId, asset);
    }
    const assetUrls = first(source, "assetUrls", "asset_urls", {});
    if (!assetUrls || typeof assetUrls !== "object" || Array.isArray(assetUrls)) {
      throw new Error("La table d’URLs des assets est invalide.");
    }
    const normalizedImageSequencers = [];
    let sequencerItemCount = rawSequencers.length;
    const instanceIds = new Set();
    for (const instance of rawSequencers) {
      if (!instance || typeof instance !== "object" || Array.isArray(instance)) {
        throw new Error("Une instance de séquenceur d’images est invalide.");
      }
      const id = String(first(instance, "instanceId", "instance_id", ""));
      const trackId = String(first(instance, "trackId", "track_id", ""));
      if (!id || id.length > 120 || instanceIds.has(id)) {
        throw new Error("Les identifiants des séquenceurs d’images doivent être uniques et non vides.");
      }
      instanceIds.add(id);
      const trackMatches = sourceTracks.map((track, index) => ({ track, index }))
        .filter(({ track }) => String(first(track, "trackId", "track_id", "")) === trackId);
      if (!trackId || trackMatches.length !== 1) {
        throw new Error("Un séquenceur d’images référence une piste absente ou dupliquée.");
      }
      const trackIndex = trackMatches[0].index;
      const track = tracks[trackIndex];
      const startUs = sequencerInteger(first(instance, "startUs", "start_us", undefined), "Le début");
      const durationUs = sequencerInteger(first(instance, "durationUs", "duration_us", undefined), "La durée", 1);
      const endUs = startUs + durationUs;
      if (!Number.isSafeInteger(endUs) || endUs > MAX_SEQUENCER_DURATION_US) {
        throw new Error("La plage du séquenceur dépasse six heures.");
      }
      const layout = String(first(instance, "layout", "layout", "full_bleed"));
      if (layout === "proof_stats") throw new Error("Le layout proof_stats exige des valeurs statistiques explicites.");
      if (layout === "reveal_cta") throw new Error("Le layout reveal_cta exige un texte d’appel à l’action explicite.");
      if (!IMAGE_SEQUENCER_LAYOUTS.has(layout)) throw new Error("La mise en page du séquenceur n’est pas prise en charge par PixiJS.");
      const pacingMode = String(first(instance, "pacingMode", "pacing_mode", "fixed_cadence"));
      if (!SEQUENCER_PACING_MODES.has(pacingMode)) throw new Error("Le mode de pacing du séquenceur n’est pas pris en charge.");
      const cadenceUs = sequencerInteger(first(instance, "cadenceUs", "cadence_us", 500_000), "La cadence", 1);
      if (cadenceUs < 250_000 || cadenceUs > 3_000_000) throw new Error("La cadence du séquenceur est hors limites.");
      for (const [style, fallback] of [["motionStyle", "none"], ["transitionStyle", "none"], ["effectStyle", "none"]]) {
        if (String(first(instance, style, style.replace(/[A-Z]/gu, (letter) => "_" + letter.toLowerCase()), fallback)) !== "none") {
          throw new Error("Les mouvements, transitions et effets du séquenceur ne sont pas pris en charge par PixiJS.");
        }
      }
      const accentColor = String(first(instance, "accentColor", "accent_color", "#EF476F"));
      if (!/^#[0-9a-f]{6}$/iu.test(accentColor)) throw new Error("La couleur d’accent du séquenceur est invalide.");
      const rawSlots = first(instance, "slots", "slots", []);
      if (!Array.isArray(rawSlots) || rawSlots.length < 1 || rawSlots.length > 10_000) {
        throw new Error("Un séquenceur Pixi doit contenir entre un et 10 000 slots.");
      }
      sequencerItemCount += rawSlots.length;
      if (sequencerItemCount > 10_000) throw new Error("La composition dépasse la limite de 10 000 clips et slots.");
      const slotIds = new Set();
      let cursorUs = startUs;
      const slots = rawSlots.map((slot, index) => {
        if (!slot || typeof slot !== "object" || Array.isArray(slot)) throw new Error("Un slot du séquenceur est invalide.");
        const slotId = String(first(slot, "slotId", "slot_id", ""));
        if (!slotId || slotId.length > 120 || slotIds.has(slotId)
          || Number(first(slot, "index", "index", -1)) !== index) {
          throw new Error("Les slots doivent avoir des identifiants uniques et un ordre continu.");
        }
        slotIds.add(slotId);
        const slotDurationUs = sequencerInteger(first(slot, "durationUs", "duration_us", undefined), "La durée du slot", 1);
        cursorUs += slotDurationUs;
        if (!Number.isSafeInteger(cursorUs) || cursorUs > endUs) throw new Error("Les slots dépassent le conteneur du séquenceur.");
        const rawAssetId = first(slot, "assetId", "asset_id", null);
        const assetId = rawAssetId === null || rawAssetId === undefined ? null : String(rawAssetId);
        const asset = assetId === null ? null : assetsById.get(assetId);
        if (assetId !== null && sourceAssetsValue !== undefined && (!asset || String(asset.kind) !== "image")) {
          throw new Error("Un slot du séquenceur référence une image absente ou non image.");
        }
        const rawLabel = first(slot, "customLabel", "custom_label", "");
        const label = String(rawLabel ?? "");
        if (label.length > 120) throw new Error("Le libellé d’un slot dépasse 120 caractères.");
        const cropMode = String(first(slot, "cropMode", "crop_mode", "cover"));
        if (cropMode !== "cover" && cropMode !== "contain") throw new Error("Le cadrage du slot n’est pas pris en charge.");
        const url = assetId === null ? "" : String(first(slot, "url", "url",
          asset?.url || assetUrls[assetId] || ""));
        return {
          id: slotId,
          index,
          assetId,
          label,
          durationUs: slotDurationUs,
          cropMode,
          url,
          startUs: cursorUs - slotDurationUs,
          endUs: cursorUs,
        };
      });
      if (cursorUs !== endUs) throw new Error("La somme des slots doit correspondre à la durée du séquenceur.");
      const disabled = disabledClipIds.has(id);
      const soloHidden = Boolean(soloTrackId && trackId !== soloTrackId);
      normalizedImageSequencers.push({
        id,
        trackId,
        trackIndex,
        startUs,
        durationUs,
        endUs,
        layout,
        pacingMode,
        cadenceUs,
        accentColor,
        slots,
        visible: !disabled && !soloHidden && track.visible !== false,
        muted: disabled || soloHidden || track.muted === true,
      });
    }
    const sourceStageActions = first(source, "stageActions", "stage_actions", []) || [];
    const stageActions = Array.isArray(sourceStageActions) ? sourceStageActions.map((action) => ({
      targetClipId: String(first(action, "targetClipId", "target_clip_id", "")),
      kind: String(action.kind || ""),
      startUs: Number(first(action, "startUs", "start_us", 0)),
      durationUs: Number(first(action, "durationUs", "duration_us", 1)),
      intensity: Number(action.intensity ?? 1),
      easing: String(action.easing || "smooth"),
    })).filter((action) => action.targetClipId && action.kind) : [];
    const sourceStageMeta = first(source, "clipStageMeta", "clip_stage_meta", {}) || {};
    const stageRigs = {};
    for (const [clipId, meta] of Object.entries(sourceStageMeta)) {
      const rig = meta?.body_rig || meta?.bodyRig;
      if (clipId && rig) stageRigs[clipId] = rig;
    }
    return {
      width: Number(source.width),
      height: Number(source.height),
      projectId: first(source, "projectId", "project_id", ""),
      compositionId: first(source, "compositionId", "composition_id", ""),
      revision: Number(source.revision || 0),
      updatedAtMs: Number(first(source, "updatedAtMs", "updated_at_ms", 0)),
      editRevision: Number(first(source, "editRevision", "edit_revision", 0)),
      nativeOverlaysRenderedNatively: first(source, "nativeOverlaysRenderedNatively", "native_overlays_rendered_natively", false) === true,
      durationUs: Number(first(source, "durationUs", "duration_us", 0)),
      fpsNum: Number(first(source, "fpsNum", "fps_num", 30)),
      fpsDen: Number(first(source, "fpsDen", "fps_den", 1)),
      videoFitModes,
      visualFitModes,
      canvasBackgroundModes,
      canvasBackgroundColors,
      clipVisualVariations,
      clipEffects,
      clipTransitions: first(source, "clipTransitions", "clip_transitions", []) || [],
      clipColorGrades: first(source, "clipColorGrades", "clip_color_grades", {}) || {},
      adjustmentLayers: first(source, "adjustmentLayers", "adjustment_layers", []) || [],
      clipBlendModes,
      clipMasks,
      stageActions,
      stageRigs,
      transformGroups,
      tracks,
      soloTrackId,
      imageSequencers: normalizedImageSequencers,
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
        visualVariations: clipVisualVariations[first(clip, "id", "clip_id", "")] || {},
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
        boxStyle: normalizeTextBoxStyle(clip),
      })),
      graphicClips: (first(source, "graphicClips", "graphic_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        label: String(clip.label || ""),
        color: first(clip, "color", "color_hex", "#ffffff"),
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        ...trackState(clip),
        xPercent: Number(first(clip, "xPercent", "x_percent", 50)),
        yPercent: Number(first(clip, "yPercent", "y_percent", 50)),
        boxStyle: normalizeTextBoxStyle(clip),
        isGraphic: true,
      })),
      quizClips: (first(source, "quizClips", "quiz_clips", []) || []).map((clip) => ({
        id: first(clip, "id", "clip_id", ""),
        startUs: Number(first(clip, "startUs", "start_us", 0)),
        durationUs: Number(first(clip, "durationUs", "duration_us", 0)),
        ...trackState(clip),
        draft: first(clip, "draft", "draft", {}),
        subject: first(
          clip,
          "subject",
          "subject",
          first(first(clip, "draft", "draft", {}), "title", "title", "QUIZ"),
        ),
        backgroundColor: first(clip, "backgroundColor", "background_color", "#0b2030"),
        accentColor: first(clip, "accentColor", "accent_color", "#65e6cf"),
        secondaryColor: first(clip, "secondaryColor", "secondary_color", "#ffd166"),
        clueAssetId: first(clip, "clueAssetId", "clue_asset_id", null),
        clueUrl: first(clip, "clueUrl", "clue_url", ""),
        ctaText: first(clip, "ctaText", "cta_text", "Tu avais bon ? Commente A, B ou C"),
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

  function normalizeTextBoxStyle(clip) {
    const source = first(clip, "boxStyle", "box_style", null);
    if (!source) return null;
    return {
      widthPercent: first(source, "widthPercent", "width_percent", null),
      heightPercent: first(source, "heightPercent", "height_percent", null),
      backgroundColor: first(source, "backgroundColor", "background_color_hex", null),
      borderColor: first(source, "borderColor", "border_color_hex", null),
      borderWidthPx: first(source, "borderWidthPx", "border_width_px", null),
      cornerRadiusPx: first(source, "cornerRadiusPx", "corner_radius_px", null),
      paddingXPx: first(source, "paddingXPx", "padding_x_px", null),
      paddingYPx: first(source, "paddingYPx", "padding_y_px", null),
      proceduralFlagPattern: first(source, "proceduralFlagPattern", "procedural_flag_pattern", null),
      proceduralPattern: first(source, "proceduralPattern", "procedural_pattern", null),
      vectorRig: first(source, "vectorRig", "vector_rig", null),
      htmlWidget: first(source, "htmlWidget", "html_widget", null),
    };
  }

  const motionPatterns = new Set([
    "paper_grain_backdrop", "angled_neon_badge", "terminal_window", "typewriter_code",
    "odometer_counter", "bezier_agent_tree", "node_step_card", "tilt_3d_card",
    "sphere_card_mosaic", "neural_network_mesh", "ember_campfire_glow",
    "singularity_rays_curve", "chronology_axis_bar",
  ]);
  const MOTION_BADGE_TILT_RADIANS = (-2.2 * Math.PI) / 180;

  function isMotionPattern(pattern) {
    return typeof pattern === "string" && motionPatterns.has(pattern);
  }

  function motionEaseOutCubic(value) {
    const inv = 1 - Math.min(1, Math.max(0, value));
    return 1 - inv * inv * inv;
  }

  // Même empreinte que le peintre natif : le grain et les braises se posent au même endroit.
  function motionNoise(index, salt) {
    const angle = (index % 4096) * 12.9898 + (salt % 4096) * 78.233;
    const value = Math.sin(angle) * 43758.5453;
    return value - Math.floor(value);
  }

  function motionRotate(cx, cy, x, y, angle) {
    if (!angle) return [x, y];
    const sin = Math.sin(angle);
    const cos = Math.cos(angle);
    const dx = x - cx;
    const dy = y - cy;
    return [cx + dx * cos - dy * sin, cy + dx * sin + dy * cos];
  }

  function motionAnimatedText(pattern, text, introProgress) {
    if (pattern === "odometer_counter") return motionOdometerText(text, introProgress);
    if (pattern === "typewriter_code") return motionTypewriterText(text, introProgress);
    return null;
  }

  function motionOdometerText(text, introProgress) {
    const chars = Array.from(String(text || ""));
    if (!chars.length) return null;
    const isDigit = (ch) => ch >= "0" && ch <= "9";
    if (!isDigit(chars[0]) || !isDigit(chars[chars.length - 1])) return null;
    const tokens = [];
    let digits = "";
    for (const ch of chars) {
      if (isDigit(ch)) {
        tokens.push(null);
        digits += ch;
      } else if (digits) {
        tokens.push(ch);
      }
    }
    if (digits.length < 2) return null;
    const target = Number(digits);
    if (!Number.isSafeInteger(target)) return null;
    const rendered = String(Math.round(target * motionEaseOutCubic(introProgress)));
    const offset = digits.length - rendered.length;
    let next = 0;
    let out = "";
    for (const token of tokens) {
      if (token === null) {
        out += next < offset ? "0" : rendered[next - offset] ?? "0";
        next += 1;
      } else {
        out += token;
      }
    }
    return out;
  }

  function motionTypewriterText(text, introProgress) {
    const graphemes = Array.from(String(text || ""));
    if (!graphemes.length) return null;
    const shown = Math.round(graphemes.length * Math.min(1, Math.max(0, introProgress)));
    return graphemes.slice(0, shown).join("") + (shown < graphemes.length ? "_" : "");
  }

  function paintMotionPrimitive(graphics, pattern, box, ink, progress, introProgress) {
    if (box.w <= 1 || box.h <= 1) return;
    const painters = {
      paper_grain_backdrop: paintMotionGrain,
      angled_neon_badge: paintMotionBadge,
      terminal_window: paintMotionTerminal,
      typewriter_code: paintMotionTypewriter,
      odometer_counter: paintMotionOdometer,
      bezier_agent_tree: paintMotionBezierTree,
      node_step_card: paintMotionNodeCard,
      tilt_3d_card: paintMotionTiltCard,
      sphere_card_mosaic: paintMotionSphere,
      neural_network_mesh: paintMotionMesh,
      ember_campfire_glow: paintMotionCampfire,
      singularity_rays_curve: paintMotionSingularity,
      chronology_axis_bar: paintMotionAxis,
    };
    const painter = painters[pattern];
    if (painter) painter(graphics, box, ink, progress, introProgress);
  }

  function motionPoly(graphics, points, fillColor, fillAlpha, strokeColor, strokeWidth, strokeAlpha) {
    graphics.poly(points.flat());
    if (fillColor) graphics.fill({ color: fillColor, alpha: fillAlpha ?? 1 });
    if (strokeColor && strokeWidth > 0) {
      graphics.stroke({ color: strokeColor, width: strokeWidth, alpha: strokeAlpha ?? 1 });
    }
  }

  function motionLine(graphics, from, to, color, width, alpha) {
    graphics.moveTo(from[0], from[1]).lineTo(to[0], to[1])
      .stroke({ color, width, alpha: alpha ?? 1 });
  }

  function paintMotionGrain(graphics, box, ink, progress, intro) {
    graphics.rect(box.x, box.y, box.w, box.h).fill(ink.surface);
    const columns = 14;
    const rows = 14;
    for (let row = 0; row < rows; row += 1) {
      for (let column = 0; column < columns; column += 1) {
        const index = row * columns + column;
        const speckle = motionNoise(index, 7);
        const gate = motionNoise(index, 13);
        if (gate < 0.62) continue;
        const size = (1 + speckle * 2) * Math.max(0.15, intro);
        graphics.rect(
          box.x + box.w * ((column + speckle) / columns),
          box.y + box.h * ((row + gate) / rows),
          size,
          size,
        ).fill({ color: "#ffffff", alpha: 0.05 + speckle * 0.07 });
      }
    }
    for (let ring = 0; ring < 4; ring += 1) {
      graphics.circle(box.x + box.w / 2, box.y + box.h / 2,
        Math.max(box.w, box.h) * (0.65 - ring * 0.12) * Math.max(0.2, intro))
        .stroke({ color: ink.accent, width: Math.max(0.6, ink.width * 0.8), alpha: 0.05 });
    }
  }

  function badgeCorners(box, inset) {
    const cx = box.x + box.w / 2;
    const cy = box.y + box.h / 2;
    const w = Math.max(1, box.w - inset);
    const h = Math.max(1, box.h - inset);
    return [[-w / 2, -h / 2], [w / 2, -h / 2], [w / 2, h / 2], [-w / 2, h / 2]]
      .map(([dx, dy]) => motionRotate(cx, cy, cx + dx, cy + dy, MOTION_BADGE_TILT_RADIANS));
  }

  function paintMotionBadge(graphics, box, ink, progress, intro) {
    motionPoly(graphics, badgeCorners(box, 0), ink.surface, 0.94, ink.border, ink.width * 1.4, 1);
    for (let glow = 1; glow <= 2; glow += 1) {
      motionPoly(graphics, badgeCorners(box, glow * 3.5), null, 0, ink.border,
        Math.max(0.6, ink.width * 0.9), 0.45 / glow);
    }
    const cx = box.x + box.w / 2;
    const cy = box.y + box.h / 2;
    motionLine(graphics,
      motionRotate(cx, cy, box.x, cy, MOTION_BADGE_TILT_RADIANS),
      motionRotate(cx, cy, box.x + box.w * 0.84, cy + box.h * 0.28, MOTION_BADGE_TILT_RADIANS),
      ink.border, Math.max(0.6, ink.width * 0.7), 0.7 * intro);
  }

  function paintMotionTerminal(graphics, box, ink, progress, intro) {
    const header = Math.max(12, box.h * 0.1);
    graphics.roundRect(box.x, box.y, box.w, box.h, box.r).fill(ink.surface);
    graphics.roundRect(box.x, box.y, box.w, header, Math.min(box.r, header / 2)).fill({ color: ink.accent, alpha: 0.12 });
    for (let dot = 0; dot < 3; dot += 1) {
      graphics.circle(box.x + header * (0.75 + dot * 0.85), box.y + header / 2, header * 0.16)
        .fill({ color: ink.accent, alpha: 0.45 + dot * 0.2 });
    }
    graphics.roundRect(box.x, box.y, box.w, box.h, box.r)
      .stroke({ color: ink.border, width: Math.max(0.6, ink.width * 1.2) });
    motionLine(graphics, [box.x + 2, box.y + box.h * intro], [box.x + box.w - 2, box.y + box.h * intro],
      ink.accent, Math.max(0.6, ink.width * 0.8), 0.18);
  }

  function paintMotionTypewriter(graphics, box, ink, progress, intro) {
    const gutterX = box.x + box.w * 0.02;
    motionLine(graphics, [gutterX, box.y], [gutterX, box.y + box.h], ink.accent,
      Math.max(0.6, ink.width * 0.8), 0.35);
    for (let line = 1; line < 6; line += 1) {
      const y = box.y + (box.h * line) / 6;
      motionLine(graphics, [gutterX - 3, y], [gutterX + 3, y], ink.accent,
        Math.max(0.5, ink.width * 0.7), 0.25);
    }
    motionLine(graphics, [box.x, box.y + box.h - 1], [box.x + box.w * intro, box.y + box.h - 1],
      ink.accent, Math.max(0.6, ink.width * 1.1), 0.55);
  }

  function paintMotionOdometer(graphics, box, ink, progress, intro) {
    const digits = (String(ink.text || "").match(/[0-9]/g) || []).length || 1;
    const cell = box.w / digits;
    for (let index = 0; index <= digits; index += 1) {
      const x = box.x + cell * index;
      const rolling = Math.min(1, Math.max(0, intro * digits - index));
      const half = box.h * (0.5 - 0.5 * rolling);
      motionLine(graphics, [x, box.y + box.h / 2 - half], [x, box.y + box.h / 2 + half],
        ink.accent, Math.max(0.5, ink.width * 0.8), 0.28 + 0.25 * rolling);
    }
    motionLine(graphics, [box.x, box.y + box.h], [box.x + box.w * intro, box.y + box.h],
      ink.accent, Math.max(0.8, ink.width * 1.6), 1);
  }

  function cubicAt(points, t) {
    const mt = 1 - t;
    const lerp = (a, b) => [a[0] * mt + b[0] * t, a[1] * mt + b[1] * t];
    const a = lerp(points[0], points[1]);
    const b = lerp(points[1], points[2]);
    const c = lerp(points[2], points[3]);
    const d = lerp(a, b);
    const e = lerp(b, c);
    return lerp(d, e);
  }

  function paintMotionBezierTree(graphics, box, ink, progress, intro) {
    const master = [box.x + box.w / 2, box.y + box.h * 0.08];
    const leaves = 6;
    for (let leaf = 0; leaf < leaves; leaf += 1) {
      const share = (leaf + 0.5) / leaves;
      const target = [box.x + box.w * share, box.y + box.h];
      const control = [
        master,
        [master[0], master[1] + box.h * 0.45],
        [target[0], target[1] - box.h * 0.45],
        target,
      ];
      const local = Math.min(1, Math.max(0, intro * 1.35 - share * 0.3));
      if (local <= 0) continue;
      let previous = control[0];
      for (let step = 1; step <= 18; step += 1) {
        const next = cubicAt(control, (step / 18) * local);
        motionLine(graphics, previous, next, ink.accent, Math.max(0.6, ink.width), 0.75);
        previous = next;
      }
      graphics.circle(target[0], target[1], box.h * 0.035).fill({ color: ink.accent, alpha: 0.9 * local });
    }
    graphics.circle(master[0], master[1], box.h * 0.06).fill(ink.accent);
    graphics.circle(master[0], master[1], box.h * (0.06 + 0.05 * intro))
      .stroke({ color: ink.accent, width: Math.max(0.6, ink.width), alpha: 0.4 * (1 - intro) });
  }

  function paintMotionNodeCard(graphics, box, ink, progress, intro) {
    graphics.roundRect(box.x, box.y, box.w, box.h, box.r).fill({ color: ink.surface, alpha: 0.85 });
    graphics.roundRect(box.x, box.y, box.w, box.h * 0.16, 0)
      .stroke({ color: ink.accent, width: Math.max(0.6, ink.width), alpha: 0.8 });
    const bullet = box.h * 0.24;
    graphics.rect(box.x - bullet * 1.8, box.y + box.h / 2 - bullet / 2, bullet, bullet)
      .fill({ color: ink.accent, alpha: intro });
    graphics.roundRect(box.x, box.y, box.w, box.h, box.r)
      .stroke({ color: ink.accent, width: Math.max(0.6, ink.width), alpha: 0.7 });
  }

  function paintMotionTiltCard(graphics, box, ink, progress, intro) {
    const sway = Math.sin(progress * Math.PI * 2) * 0.06;
    const corners = [
      [box.x + box.w * (0.06 + sway), box.y],
      [box.x + box.w, box.y + box.h * 0.1 * (1 - sway)],
      [box.x + box.w - box.w * (0.06 + sway), box.y + box.h],
      [box.x, box.y + box.h - box.h * 0.1 * (1 - sway)],
    ];
    const cx = box.x + box.w / 2;
    const cy = box.y + box.h / 2;
    motionPoly(graphics, corners.map(([x, y]) => {
      const [rx, ry] = motionRotate(cx, cy, x, y, sway * 0.4);
      return [rx + 6, ry + 10];
    }), "#000000", 0.45 * intro, null, 0, 1);
    motionPoly(graphics, corners, ink.accent, 0.08, ink.accent, Math.max(0.6, ink.width * 1.3), 0.85);
    for (let row = 1; row < 3; row += 1) {
      const t = row / 3;
      const from = [corners[0][0] + (corners[3][0] - corners[0][0]) * t, corners[0][1] + (corners[3][1] - corners[0][1]) * t];
      const to = [corners[1][0] + (corners[2][0] - corners[1][0]) * t, corners[1][1] + (corners[2][1] - corners[1][1]) * t];
      motionLine(graphics, from, to, ink.accent, Math.max(0.5, ink.width * 0.8), 0.22);
    }
  }

  function paintMotionSphere(graphics, box, ink, progress) {
    const cx = box.x + box.w / 2;
    const cy = box.y + box.h / 2;
    const radius = Math.min(box.w, box.h) * 0.46;
    const spin = progress * Math.PI * 2 * 0.6;
    graphics.circle(cx, cy, radius).stroke({ color: ink.accent, width: Math.max(0.6, ink.width * 0.9), alpha: 0.25 });
    for (let latIndex = 0; latIndex < 5; latIndex += 1) {
      const lat = ((-60 + latIndex * 30) * Math.PI) / 180;
      for (let lonIndex = 0; lonIndex < 12; lonIndex += 1) {
        const lon = (lonIndex * 30 * Math.PI) / 180 + spin;
        const depth = Math.cos(lat) * Math.cos(lon);
        if (depth <= 0.05) continue;
        const x = cx + Math.cos(lat) * Math.sin(lon) * radius;
        const y = cy - Math.sin(lat) * radius;
        const size = radius * 0.13 * (0.55 + 0.45 * depth);
        graphics.roundRect(x - size * 0.75, y - size / 2, size * 1.5, size, 2)
          .fill({ color: ink.accent, alpha: 0.15 + 0.55 * depth });
      }
    }
  }

  function paintMotionMesh(graphics, box, ink, progress, intro) {
    const layers = [3, 5, 5, 2];
    const positions = layers.map((count, layerIndex) => Array.from({ length: count },
      (_unused, node) => [
        box.x + box.w * ((layerIndex + 0.5) / layers.length),
        box.y + box.h * ((node + 0.5) / count),
      ]));
    for (let layerIndex = 0; layerIndex < positions.length - 1; layerIndex += 1) {
      const live = Math.min(1, Math.max(0, intro * 1.4 - layerIndex * 0.2));
      positions[layerIndex].forEach((from, fromIndex) => {
        positions[layerIndex + 1].forEach((to, toIndex) => {
          const seed = motionNoise(layerIndex * 31 + fromIndex * 7 + toIndex, 3);
          if (seed > live) return;
          const pulse = 0.18 + 0.5 * Math.abs(Math.sin(progress * 4 + seed * 6.28));
          motionLine(graphics, from, to, ink.accent, Math.max(0.5, ink.width * 0.7), pulse * live);
        });
      });
    }
    for (const layer of positions) {
      for (const node of layer) {
        graphics.circle(node[0], node[1], box.h * 0.022 + 1.5).fill(ink.accent);
      }
    }
  }

  function paintMotionCampfire(graphics, box, ink, progress, intro) {
    const base = [box.x + box.w / 2, box.y + box.h * 0.88];
    for (let ring = 0; ring < 6; ring += 1) {
      graphics.circle(base[0], base[1], box.h * (0.1 + ring * 0.11) * (0.6 + 0.4 * intro))
        .fill({ color: ring % 2 ? "#ffd166" : ink.accent, alpha: 0.1 });
    }
    for (let log = 0; log < 2; log += 1) {
      const tilt = log === 0 ? 0.35 : -0.35;
      const half = box.w * 0.18;
      const dx = Math.cos(tilt) * half;
      const dy = Math.sin(tilt) * half;
      motionLine(graphics, [base[0] - dx, base[1] - dy], [base[0] + dx, base[1] + dy],
        ink.surface, Math.max(1.5, ink.width * 3.4), 0.9);
    }
    for (let ember = 0; ember < 22; ember += 1) {
      const phase = motionNoise(ember, 21);
      const drift = motionNoise(ember, 29) - 0.5;
      const travel = ((progress * (0.35 + phase * 0.55) + phase) % 1 + 1) % 1;
      const x = base[0] + drift * box.w * 0.35 + Math.sin(travel * 22) * 6;
      const y = base[1] - travel * box.h * 0.95;
      const alpha = (1 - travel) * intro;
      graphics.circle(x, y, 1 + (1 - travel) * 2.2)
        .fill({ color: travel > 0.5 ? ink.accent : "#ffd166", alpha: alpha * 0.9 });
    }
  }

  function paintMotionSingularity(graphics, box, ink, progress, intro) {
    const cx = box.x + box.w / 2;
    const cy = box.y + box.h / 2;
    const reach = Math.max(box.w, box.h) * 0.5;
    for (let ring = 0; ring < 4; ring += 1) {
      graphics.circle(cx, cy, reach * (0.06 + ring * 0.05) * intro).fill({ color: ink.accent, alpha: 0.12 });
    }
    for (let ray = 0; ray < 28; ray += 1) {
      const angle = (ray / 28) * Math.PI * 2;
      const wobble = 0.55 + 0.45 * Math.abs(Math.sin(progress * 3 + ray));
      const inner = reach * 0.12;
      const outer = reach * (0.35 + 0.65 * wobble) * intro;
      motionLine(graphics,
        [cx + Math.cos(angle) * inner, cy + Math.sin(angle) * inner],
        [cx + Math.cos(angle) * outer, cy + Math.sin(angle) * outer],
        ink.accent, Math.max(0.5, ink.width * 0.8), 0.35 + 0.4 * wobble);
    }
    let previous = null;
    const steps = 40;
    for (let step = 0; step <= steps; step += 1) {
      const t = step / steps;
      const growth = (Math.exp(7 * t) - 1) / (Math.exp(7) - 1);
      const point = [box.x + box.w * t, box.y + box.h - box.h * growth * intro];
      if (previous && t <= progress) motionLine(graphics, previous, point, ink.accent, Math.max(0.8, ink.width * 1.6), 1);
      previous = point;
    }
  }

  function paintMotionAxis(graphics, box, ink, progress, intro) {
    const y = box.y + box.h / 2;
    const head = box.x + box.w * intro;
    motionLine(graphics, [box.x, y], [head, y], ink.accent, Math.max(0.8, ink.width * 1.6), 1);
    for (let tick = 0; tick < 11; tick += 1) {
      const x = box.x + box.w * (tick / 10);
      if (x > head) continue;
      const tall = tick % 5 === 0;
      const half = box.h * (tall ? 0.45 : 0.22);
      motionLine(graphics, [x, y - half], [x, y + half], ink.accent,
        Math.max(0.5, ink.width), tall ? 0.95 : 0.5);
      if (tall) graphics.circle(x, y, half * 0.35).fill({ color: ink.accent, alpha: 0.9 });
    }
    motionPoly(graphics, [[head, y - box.h * 0.4], [head + box.h * 0.5, y], [head, y + box.h * 0.4]],
      ink.accent, 1, null, 0, 1);
  }

  function rigEvalNumber(expr, progress, intro) {
    if (typeof expr === "number") return Number.isFinite(expr) ? expr : 0;
    if (!expr || typeof expr !== "object") return 0;
    const p = Math.min(1, Math.max(0, progress));
    const i = Math.min(1, Math.max(0, intro));
    if ("base" in expr) {
      const freq = Number(expr.freq ?? 1);
      const offset = Number(expr.phase_offset ?? expr.phaseOffset ?? 0);
      return Number(expr.base || 0) + Number(expr.amp || 0) * Math.sin(p * Math.PI * 2 * freq + offset);
    }
    const phase = expr.phase || "intro";
    const raw = phase === "progress" ? p : phase === "outro" ? Math.min(1, Math.max(0, (p - 0.72) / 0.28)) : i;
    const easing = expr.easing || "linear";
    let t = raw;
    if (easing === "ease_out") t = 1 - (1 - raw) ** 3;
    else if (easing === "snappy") t = 1 - (1 - raw) ** 4;
    else if (easing === "spring") t = raw >= 1 ? 1 : Math.min(1.15, Math.max(0, 1 - Math.exp(-6 * raw) * Math.cos(raw * 14)));
    return Number(expr.from || 0) + (Number(expr.to || 0) - Number(expr.from || 0)) * t;
  }

  function rigColor(token, ink, fallback) {
    if (!token) return fallback;
    const t = String(token).trim();
    if (t === "none") return null;
    if (t === "accent") return ink.accent;
    if (t === "surface") return ink.surface;
    if (t === "border") return ink.border;
    if (t === "text" || t === "secondary") return "#f2f4f7";
    return /^#[0-9a-f]{6}$/iu.test(t) ? t : fallback;
  }

  function blendRigColors(from, to, amount) {
    const left = String(from || "#000000").match(/^#([0-9a-f]{6})$/iu)?.[1];
    const right = String(to || "#000000").match(/^#([0-9a-f]{6})$/iu)?.[1];
    if (!left || !right) return amount >= 0.5 ? to : from;
    const t = Math.min(1, Math.max(0, Number(amount) || 0));
    const channel = (index) => {
      const a = parseInt(left.slice(index, index + 2), 16);
      const b = parseInt(right.slice(index, index + 2), 16);
      return Math.round(a + (b - a) * t).toString(16).padStart(2, "0");
    };
    return `#${channel(0)}${channel(2)}${channel(4)}`;
  }

  function rotatedRoundedRectPoints(cx, cy, width, height, radius, rotationDegrees) {
    const halfWidth = Math.max(0, width) * 0.5;
    const halfHeight = Math.max(0, height) * 0.5;
    const round = Math.min(Math.max(0, radius), halfWidth, halfHeight);
    const angle = rotationDegrees * Math.PI / 180;
    const sin = Math.sin(angle), cos = Math.cos(angle);
    const points = [];
    const corners = [
      [halfWidth - round, -halfHeight + round, -Math.PI / 2],
      [halfWidth - round, halfHeight - round, 0],
      [-halfWidth + round, halfHeight - round, Math.PI / 2],
      [-halfWidth + round, -halfHeight + round, Math.PI],
    ];
    for (const [cornerX, cornerY, startAngle] of corners) {
      for (let step = 0; step <= 4; step += 1) {
        const theta = startAngle + Math.PI / 2 * step / 4;
        const localX = cornerX + round * Math.cos(theta);
        const localY = cornerY + round * Math.sin(theta);
        points.push(cx + localX * cos - localY * sin, cy + localX * sin + localY * cos);
      }
    }
    return points;
  }

  function flattenSvgPath(d) {
    const tokens = String(d || "").match(/[a-zA-Z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/gu) || [];
    const subpaths = [];
    let current = null;
    let cx = 0, cy = 0, sx = 0, sy = 0;
    let lastCmd = "", lastCpX = 0, lastCpY = 0;
    let idx = 0;
    const isNum = (tok) => tok !== undefined && !/^[a-zA-Z]$/u.test(tok);
    const num = () => (idx < tokens.length && isNum(tokens[idx]) ? Number(tokens[idx++]) : 0);
    const pushPt = (x, y) => {
      if (!current) {
        current = { points: [], closed: false };
        subpaths.push(current);
      }
      current.points.push([x, y]);
    };
    const sampleCubic = (x0, y0, x1, y1, x2, y2, x3, y3) => {
      for (let step = 1; step <= 16; step += 1) {
        const t = step / 16, mt = 1 - t;
        pushPt(
          mt * mt * mt * x0 + 3 * mt * mt * t * x1 + 3 * mt * t * t * x2 + t * t * t * x3,
          mt * mt * mt * y0 + 3 * mt * mt * t * y1 + 3 * mt * t * t * y2 + t * t * t * y3,
        );
      }
    };
    const sampleQuad = (x0, y0, x1, y1, x2, y2) => {
      for (let step = 1; step <= 12; step += 1) {
        const t = step / 12, mt = 1 - t;
        pushPt(
          mt * mt * x0 + 2 * mt * t * x1 + t * t * x2,
          mt * mt * y0 + 2 * mt * t * y1 + t * t * y2,
        );
      }
    };
    while (idx < tokens.length) {
      const cmd = /^[a-zA-Z]$/u.test(tokens[idx]) ? tokens[idx++] : lastCmd;
      if (!cmd) break;
      const rel = cmd === cmd.toLowerCase();
      const upper = cmd.toUpperCase();
      if (upper === "M") {
        let first = true;
        while (idx < tokens.length && isNum(tokens[idx])) {
          const nx = num() + (rel ? cx : 0), ny = num() + (rel ? cy : 0);
          if (first) {
            current = { points: [[nx, ny]], closed: false };
            subpaths.push(current);
            sx = nx; sy = ny;
            first = false;
          } else {
            pushPt(nx, ny);
          }
          cx = nx; cy = ny;
        }
        lastCmd = rel ? "l" : "L";
      } else if (upper === "L") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          cx = num() + (rel ? cx : 0); cy = num() + (rel ? cy : 0);
          pushPt(cx, cy);
        }
        lastCmd = cmd;
      } else if (upper === "H") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          cx = num() + (rel ? cx : 0);
          pushPt(cx, cy);
        }
        lastCmd = cmd;
      } else if (upper === "V") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          cy = num() + (rel ? cy : 0);
          pushPt(cx, cy);
        }
        lastCmd = cmd;
      } else if (upper === "C") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          const x1 = num() + (rel ? cx : 0), y1 = num() + (rel ? cy : 0);
          const x2 = num() + (rel ? cx : 0), y2 = num() + (rel ? cy : 0);
          const x3 = num() + (rel ? cx : 0), y3 = num() + (rel ? cy : 0);
          sampleCubic(cx, cy, x1, y1, x2, y2, x3, y3);
          lastCpX = x2; lastCpY = y2; cx = x3; cy = y3;
        }
        lastCmd = cmd;
      } else if (upper === "S") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          const x1 = /[CcSs]/u.test(lastCmd) ? 2 * cx - lastCpX : cx;
          const y1 = /[CcSs]/u.test(lastCmd) ? 2 * cy - lastCpY : cy;
          const x2 = num() + (rel ? cx : 0), y2 = num() + (rel ? cy : 0);
          const x3 = num() + (rel ? cx : 0), y3 = num() + (rel ? cy : 0);
          sampleCubic(cx, cy, x1, y1, x2, y2, x3, y3);
          lastCpX = x2; lastCpY = y2; cx = x3; cy = y3;
          lastCmd = cmd;
        }
      } else if (upper === "Q") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          const x1 = num() + (rel ? cx : 0), y1 = num() + (rel ? cy : 0);
          const x2 = num() + (rel ? cx : 0), y2 = num() + (rel ? cy : 0);
          sampleQuad(cx, cy, x1, y1, x2, y2);
          lastCpX = x1; lastCpY = y1; cx = x2; cy = y2;
        }
        lastCmd = cmd;
      } else if (upper === "T") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          const x1 = /[QqTt]/u.test(lastCmd) ? 2 * cx - lastCpX : cx;
          const y1 = /[QqTt]/u.test(lastCmd) ? 2 * cy - lastCpY : cy;
          const x2 = num() + (rel ? cx : 0), y2 = num() + (rel ? cy : 0);
          sampleQuad(cx, cy, x1, y1, x2, y2);
          lastCpX = x1; lastCpY = y1; cx = x2; cy = y2;
          lastCmd = cmd;
        }
      } else if (upper === "A") {
        while (idx < tokens.length && isNum(tokens[idx])) {
          num(); num(); num(); num(); num();
          const ex = num() + (rel ? cx : 0), ey = num() + (rel ? cy : 0);
          pushPt(ex, ey);
          cx = ex; cy = ey;
        }
        lastCmd = cmd;
      } else if (upper === "Z") {
        if (current) {
          current.closed = true;
          if (current.points.length) pushPt(sx, sy);
        }
        cx = sx; cy = sy;
        lastCmd = cmd;
      } else {
        break;
      }
    }
    return subpaths;
  }

  function slicePathSubpaths(subpaths, trimStart, trimEnd) {
    const lo = Math.min(trimStart, trimEnd), hi = Math.max(trimStart, trimEnd);
    if (hi - lo <= 0.0001) return [];
    let totalLen = 0;
    const lengths = subpaths.map((sp) => {
      let len = 0;
      for (let i = 1; i < sp.points.length; i += 1) {
        len += Math.hypot(sp.points[i][0] - sp.points[i - 1][0], sp.points[i][1] - sp.points[i - 1][1]);
      }
      totalLen += len;
      return len;
    });
    if (totalLen <= 0.0001) return [];
    const targetStart = lo * totalLen, targetEnd = hi * totalLen;
    const out = [];
    let cursor = 0;
    for (let s = 0; s < subpaths.length; s += 1) {
      const sp = subpaths[s], spLen = lengths[s];
      if (cursor + spLen < targetStart || cursor > targetEnd || sp.points.length < 2) {
        cursor += spLen;
        continue;
      }
      const pts = [];
      let segStart = cursor;
      for (let i = 1; i < sp.points.length; i += 1) {
        const [ax, ay] = sp.points[i - 1], [bx, by] = sp.points[i];
        const segLen = Math.hypot(bx - ax, by - ay);
        const segEnd = segStart + segLen;
        if (segLen > 0.00001 && segEnd >= targetStart && segStart <= targetEnd) {
          const t0 = Math.max(0, (targetStart - segStart) / segLen);
          const t1 = Math.min(1, (targetEnd - segStart) / segLen);
          if (t1 >= t0) {
            const px0 = ax + (bx - ax) * t0, py0 = ay + (by - ay) * t0;
            const px1 = ax + (bx - ax) * t1, py1 = ay + (by - ay) * t1;
            if (!pts.length) pts.push([px0, py0]);
            pts.push([px1, py1]);
          }
        }
        segStart = segEnd;
      }
      if (pts.length >= 2) out.push(pts);
      cursor += spLen;
    }
    return out;
  }

  function paintVectorRig(graphics, rig, box, ink, progress, intro) {
    if (!rig || !Array.isArray(rig.elements) || box.w <= 1 || box.h <= 1) return;
    const scale = Math.min(3, Math.max(0.35, Math.sqrt(box.w * box.h) / 200));
    const mx = (pct) => box.x + box.w * (pct / 100);
    const my = (pct) => box.y + box.h * (pct / 100);
    for (const el of rig.elements) {
      switch (el.kind) {
        case "rect": {
          const alpha = Math.min(1, Math.max(0, rigEvalNumber(el.alpha ?? 1, progress, intro)));
          const x = mx(rigEvalNumber(el.x ?? 0, progress, intro));
          const y = my(rigEvalNumber(el.y ?? 0, progress, intro));
          const w = Math.max(0, box.w * rigEvalNumber(el.w, progress, intro) / 100);
          const h = Math.max(0, box.h * rigEvalNumber(el.h, progress, intro) / 100);
          const rx = Number(el.rx || 0) * scale;
          const fill = rigColor(el.fill, ink, null);
          const stroke = rigColor(el.stroke, ink, null);
          if (fill) graphics.roundRect(x, y, w, h, rx).fill({ color: fill, alpha });
          if (stroke && Number(el.stroke_width ?? 1.5) > 0) {
            graphics.roundRect(x, y, w, h, rx).stroke({ color: stroke, width: Math.max(0.6, Number(el.stroke_width ?? 1.5) * scale), alpha });
          }
          break;
        }
        case "circle": {
          const alpha = Math.min(1, Math.max(0, rigEvalNumber(el.alpha ?? 1, progress, intro)));
          const cx = mx(rigEvalNumber(el.cx, progress, intro));
          const cy = my(rigEvalNumber(el.cy, progress, intro));
          const r = Math.max(0, Math.min(box.w, box.h) * rigEvalNumber(el.r, progress, intro) / 100);
          const fill = rigColor(el.fill, ink, null);
          const stroke = rigColor(el.stroke, ink, null);
          if (fill) graphics.circle(cx, cy, r).fill({ color: fill, alpha });
          if (stroke && Number(el.stroke_width ?? 1.5) > 0) {
            graphics.circle(cx, cy, r).stroke({ color: stroke, width: Math.max(0.6, Number(el.stroke_width ?? 1.5) * scale), alpha });
          }
          break;
        }
        case "line": {
          const alpha = Math.min(1, Math.max(0, rigEvalNumber(el.alpha ?? 1, progress, intro)));
          const stroke = rigColor(el.stroke, ink, ink.border);
          if (stroke) {
            motionLine(graphics, [mx(rigEvalNumber(el.x1, progress, intro)), my(rigEvalNumber(el.y1, progress, intro))],
              [mx(rigEvalNumber(el.x2, progress, intro)), my(rigEvalNumber(el.y2, progress, intro))],
              stroke, Math.max(0.6, Number(el.stroke_width ?? 1.5) * scale), alpha);
          }
          break;
        }
        case "grid": {
          const cols = Math.max(1, Number(el.cols || 1));
          const rows = Math.max(1, Number(el.rows || 1));
          const gap = Number(el.gap ?? 2.5);
          const gx = mx(Number(el.x ?? 0));
          const gy = my(Number(el.y ?? 0));
          const gw = box.w * Number(el.w ?? 100) / 100;
          const gh = box.h * Number(el.h ?? 100) / 100;
          const cellW = (gw - gap * (cols - 1) * box.w / 100) / cols;
          const cellH = (gh - gap * (rows - 1) * box.h / 100) / rows;
          const stepX = cellW + gap * box.w / 100;
          const stepY = cellH + gap * box.h / 100;
          const baseCol = rigColor(el.fill, ink, ink.accent) || ink.accent;
          const waveCol = rigColor(el.wave_fill, ink, null);
          const centerCol = rigColor(el.center_fill, ink, null);
          const hiCol = rigColor(el.active_fill, ink, baseCol) || baseCol;
          const rx = Number(el.rx ?? 2) * scale;
          const waveSpeed = Number(el.wave_speed ?? 1);
          const explicitCenterSpan = el.center_band_size == null
            ? null
            : Math.max(1, Math.min(Math.min(cols, rows), Math.floor(Number(el.center_band_size) || 1)));
          const centerSpanX = explicitCenterSpan ?? (cols % 2 === 0 ? 2 : 1);
          const centerSpanY = explicitCenterSpan ?? (rows % 2 === 0 ? 2 : 1);
          const centerStartX = Math.floor((cols - centerSpanX) / 2);
          const centerStartY = Math.floor((rows - centerSpanY) / 2);
          const usesAlignedWaveCenter = el.center_band_size != null
            || el.wave_scale_min != null
            || Number(el.wave_rotation_degrees ?? 0) !== 0
            || Number(el.wave_phase_offset ?? 0) !== 0;
          const waveCenterX = usesAlignedWaveCenter ? (cols - 1) * 0.5 : cols * 0.5;
          const waveCenterY = usesAlignedWaveCenter ? (rows - 1) * 0.5 : rows * 0.5;
          const settleStart = el.settle_start == null ? null : Number(el.settle_start);
          const settleEnd = el.settle_end == null ? null : Number(el.settle_end);
          const settleT = settleStart === null || settleEnd === null
            ? 0 : Math.min(1, Math.max(0, (progress - settleStart) / (settleEnd - settleStart)));
          const settle = settleT * settleT * (3 - 2 * settleT);
          const settledColor = rigColor(el.settle_fill, ink, null) || waveCol || baseCol;
          const introScale = el.skip_intro === true ? 1 : motionEaseOutCubic(intro);
          for (let r = 0; r < rows; r += 1) {
            for (let c = 0; c < cols; c += 1) {
              const isCenter = el.active_col === c && el.active_row === r;
              const isCenterBand = c >= centerStartX && c < centerStartX + centerSpanX
                && r >= centerStartY && r < centerStartY + centerSpanY;
              const dist = Math.hypot(c - waveCenterX, r - waveCenterY);
              const phase = progress * Math.PI * 2 * waveSpeed - dist * 0.7 + Number(el.wave_phase_offset ?? 0);
              const wave = 0.55 + 0.45 * Math.sin(phase);
              const pulse = 0.5 - 0.5 * Math.cos(phase);
              const waveBlend = Math.min(1, Math.max(0, (wave - 0.25) / 0.65));
              const waveScaleMin = el.wave_scale_min == null ? null : Number(el.wave_scale_min);
              const s = waveScaleMin !== null && Number.isFinite(waveScaleMin)
                ? (1 - (1 - Math.min(1, Math.max(0, waveScaleMin))) * pulse) * introScale
                : isCenter ? 0.45 + 0.55 * wave : (0.65 + 0.35 * wave) * introScale;
              const settledScale = s * (1 - settle) + settle;
              const settledW = Math.max(1, cellW * settledScale);
              const settledH = Math.max(1, cellH * settledScale);
              const cx = gx + c * stepX + cellW * 0.5;
              const cy = gy + r * stepY + cellH * 0.5;
              const animatedCellCol = isCenter ? hiCol
                : isCenterBand && centerCol ? centerCol
                  : waveCol ? blendRigColors(baseCol, waveCol, waveBlend) : baseCol;
              const cellCol = blendRigColors(animatedCellCol, settledColor, settle);
              const rotation = Number(el.wave_rotation_degrees ?? 0) * pulse * (1 - settle);
              const cellShape = Math.abs(rotation) < 0.001
                ? graphics.roundRect(cx - settledW / 2, cy - settledH / 2, settledW, settledH, rx)
                : graphics.poly(rotatedRoundedRectPoints(cx, cy, settledW, settledH, rx, rotation));
              cellShape.fill({ color: cellCol, alpha: (0.35 + 0.65 * wave) * (1 - settle) + settle });
            }
          }
          break;
        }
        case "bars": {
          const n = Math.max(1, Number(el.count || 1));
          const bx = mx(Number(el.x ?? 0));
          const by = my(Number(el.y ?? 0));
          const bw = box.w * Number(el.w ?? 100) / 100;
          const bh = box.h * Number(el.h ?? 100) / 100;
          const gap = Number(el.gap ?? 2.5);
          const barCol = rigColor(el.fill, ink, ink.accent) || ink.accent;
          const trackCol = rigColor(el.track_fill, ink, ink.surface) || ink.surface;
          const rx = Number(el.rx ?? 2) * scale;
          const isWaveform = el.mode === "waveform";
          const vertical = el.orientation === "vertical" || isWaveform;
          const values = Array.isArray(el.values) ? el.values : [];
          for (let idx = 0; idx < n; idx += 1) {
            const target = Number(values[idx] ?? 0.65);
            const animVal = isWaveform
              ? Math.min(1, Math.max(0.08, 0.2 + 0.75 * Math.abs(Math.sin(progress * 18 + idx * 0.85)) * target))
              : Math.min(1, Math.max(0, target * motionEaseOutCubic(Math.min(1, Math.max(0, intro * 1.25 - idx * 0.08)))));
            if (vertical) {
              const gapPx = gap * box.w / 100;
              const slotW = Math.max(1, (bw - gapPx * Math.max(0, n - 1)) / n);
              const sx = bx + idx * (slotW + gapPx);
              const fh = Math.max(2, bh * animVal);
              const fy = isWaveform ? by + (bh - fh) * 0.5 : by + bh - fh;
              graphics.roundRect(sx, fy, slotW, fh, rx).fill(barCol);
            } else {
              const gapPx = gap * box.h / 100;
              const slotH = Math.max(1, (bh - gapPx * Math.max(0, n - 1)) / n);
              const sy = by + idx * (slotH + gapPx);
              graphics.roundRect(bx, sy, bw, slotH, rx).fill({ color: trackCol, alpha: 0.75 });
              graphics.roundRect(bx, sy, Math.max(2, bw * animVal), slotH, rx).fill(barCol);
            }
          }
          break;
        }
        case "nodes": {
          const n = Math.max(2, Number(el.count || 2));
          const nx = mx(Number(el.x ?? 0));
          const ny = my(Number(el.y ?? 0));
          const nw = box.w * Number(el.w ?? 100) / 100;
          const nh = box.h * Number(el.h ?? 100) / 100;
          const nodeFill = rigColor(el.fill, ink, ink.surface) || ink.surface;
          const nodeStroke = rigColor(el.stroke, ink, ink.border) || ink.border;
          const pulseCol = rigColor(el.accent, ink, ink.accent) || ink.accent;
          const rx = Number(el.node_rx ?? 2) * scale;
          const vertical = el.orientation !== "horizontal";
          const activePos = ((progress * Number(el.pulse_speed ?? 1)) % 1) * (n - 1);
          for (let idx = 0; idx < n; idx += 1) {
            const t = idx / (n - 1);
            const rect = vertical
              ? { w: nw * 0.82, h: (nh / n) * 0.62, cx: nx + nw * 0.5, cy: ny + ((nh / n) * 0.62) * 0.5 + t * (nh - (nh / n) * 0.62) }
              : { w: (nw / n) * 0.68, h: nh * 0.72, cx: nx + ((nw / n) * 0.68) * 0.5 + t * (nw - (nw / n) * 0.68), cy: ny + nh * 0.5 };
            if (idx + 1 < n) {
              const nextT = (idx + 1) / (n - 1);
              if (vertical) {
                const bh = (nh / n) * 0.62;
                motionLine(graphics, [rect.cx, rect.cy + bh * 0.5], [rect.cx, ny + bh * 0.5 + nextT * (nh - bh) - bh * 0.5], nodeStroke, 1.5 * scale, 0.55);
              } else {
                const bw = (nw / n) * 0.68;
                motionLine(graphics, [rect.cx + bw * 0.5, rect.cy], [nx + bw * 0.5 + nextT * (nw - bw) - bw * 0.5, rect.cy], nodeStroke, 1.5 * scale, 0.55);
              }
            }
            const isLit = Math.abs(activePos - idx) < 0.7;
            graphics.roundRect(rect.cx - rect.w / 2, rect.cy - rect.h / 2, rect.w, rect.h, rx)
              .fill(nodeFill)
              .stroke({ color: isLit ? pulseCol : nodeStroke, width: (isLit ? 2.2 : 1.1) * scale, alpha: isLit ? 1 : 0.5 });
          }
          break;
        }
        case "viewfinder": {
          const col = rigColor(el.stroke, ink, ink.accent) || ink.accent;
          const sw = Math.max(1, Number(el.stroke_width ?? 1.5) * scale);
          const cw = box.w * Number(el.corner_size ?? 7) / 100;
          const ch = box.h * Number(el.corner_size ?? 7) / 100;
          const padX = box.w * 0.04;
          const padY = box.h * 0.04;
          const l = box.x + padX, r = box.x + box.w - padX, t = box.y + padY, b = box.y + box.h - padY;
          const a = motionEaseOutCubic(intro);
          motionLine(graphics, [l, t], [l + cw, t], col, sw, a);
          motionLine(graphics, [l, t], [l, t + ch], col, sw, a);
          motionLine(graphics, [r, t], [r - cw, t], col, sw, a);
          motionLine(graphics, [r, t], [r, t + ch], col, sw, a);
          motionLine(graphics, [l, b], [l + cw, b], col, sw, a);
          motionLine(graphics, [l, b], [l, b - ch], col, sw, a);
          motionLine(graphics, [r, b], [r - cw, b], col, sw, a);
          motionLine(graphics, [r, b], [r, b - ch], col, sw, a);
          if (el.rec_dot !== false && Math.floor(progress * 6) % 2 === 0) {
            graphics.circle(l + cw * 0.5, t + ch * 0.45, Math.max(2.5, 4 * scale)).fill("#ef4444");
          }
          break;
        }
        case "split_backdrop": {
          const left = rigColor(el.left_color, ink, ink.accent) || ink.accent;
          const right = rigColor(el.right_color, ink, ink.surface) || ink.surface;
          const ratio = Math.min(0.95, Math.max(0.05, Number(el.split_percent ?? 50) / 100));
          if (el.orientation === "vertical") {
            const sy = box.h * ratio;
            graphics.rect(box.x, box.y, box.w, sy).fill(left);
            graphics.rect(box.x, box.y + sy, box.w, box.h - sy).fill(right);
          } else {
            const sx = box.w * ratio;
            graphics.rect(box.x, box.y, sx, box.h).fill(left);
            graphics.rect(box.x + sx, box.y, box.w - sx, box.h).fill(right);
          }
          break;
        }
        case "path": {
          const alpha = Math.min(1, Math.max(0, rigEvalNumber(el.alpha ?? 1, progress, intro)));
          const fill = rigColor(el.fill, ink, null);
          const stroke = rigColor(el.stroke, ink, null);
          const sw = Math.max(0.6, Number(el.stroke_width ?? 1.5) * scale);
          const vb = Array.isArray(el.view_box) && el.view_box.length === 4 ? el.view_box : [0, 0, 100, 100];
          const vw = Math.max(0.001, Number(vb[2]) || 100), vh = Math.max(0.001, Number(vb[3]) || 100);
          const mapX = (px) => box.x + ((px - (Number(vb[0]) || 0)) / vw) * box.w;
          const mapY = (py) => box.y + ((py - (Number(vb[1]) || 0)) / vh) * box.h;
          const subpaths = flattenSvgPath(el.d);
          if (fill) {
            for (const sp of subpaths) {
              if (sp.points.length < 3) continue;
              graphics.moveTo(mapX(sp.points[0][0]), mapY(sp.points[0][1]));
              for (let i = 1; i < sp.points.length; i += 1) {
                graphics.lineTo(mapX(sp.points[i][0]), mapY(sp.points[i][1]));
              }
              if (sp.closed) graphics.closePath();
              graphics.fill({ color: fill, alpha });
            }
          }
          if (stroke && Number(el.stroke_width ?? 1.5) > 0) {
            const ts = Math.min(1, Math.max(0, rigEvalNumber(el.trim_start ?? 0, progress, intro)));
            const te = Math.min(1, Math.max(0, rigEvalNumber(el.trim_end ?? 1, progress, intro)));
            const sliced = slicePathSubpaths(subpaths, ts, te);
            const cap = ["round", "butt", "square"].includes(el.line_cap) ? el.line_cap : "round";
            for (const pts of sliced) {
              graphics.moveTo(mapX(pts[0][0]), mapY(pts[0][1]));
              for (let i = 1; i < pts.length; i += 1) {
                graphics.lineTo(mapX(pts[i][0]), mapY(pts[i][1]));
              }
              graphics.stroke({ color: stroke, width: sw, alpha, cap, join: "round" });
            }
          }
          break;
        }
        default:
          break;
      }
    }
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
      if (clip.boxStyle) {
        visibleRuntimes.add(item);
        continue;
      }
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

  function cleanupClipAux(node) {
    if (!node) return;
    for (const key of ["__tcAuxShadow", "__tcAuxGlow", "__tcAuxVignette", "__tcAuxMask"]) {
      const gfx = node[key];
      if (!gfx) continue;
      if (key === "__tcAuxMask" && node.mask === gfx) node.mask = null;
      try { gfx.parent?.removeChild(gfx); gfx.destroy(); } catch {}
      node[key] = null;
    }
  }

  // visual_fx_ir.v1 — Self-contained IR evaluator for export parity
  const VISUAL_FX_IR_TRANSITION_KINDS = [
    "cross_dissolve",
    "dip_to_black",
    "dip_to_white",
    "slide_left",
    "slide_right",
    "wipe_left",
    "zoom_in",
    "blur_dissolve",
  ];
  const VISUAL_FX_IR_LUT_PRESETS = {
    doc_neutral: { contrast: 0.06, saturation: 0.04, highlights: 0.04 },
    warm_cinema: { exposure: 0.04, contrast: 0.18, saturation: 0.12, temperature: 0.28, shadows: -0.08, vignette: 0.22 },
    cold_tech: { contrast: 0.14, saturation: -0.1, temperature: -0.32, highlights: 0.1, vignette: 0.12 },
    noir_contrast: { exposure: -0.06, contrast: 0.42, saturation: -0.78, shadows: -0.22, vignette: 0.38 },
    teal_orange: { contrast: 0.22, saturation: 0.18, temperature: 0.16, highlights: 0.12, shadows: -0.14, vignette: 0.2 },
    vintage_press: { exposure: 0.03, contrast: 0.1, saturation: -0.34, temperature: 0.22, vignette: 0.28, fade: 0.18 },
    clean_bright: { exposure: 0.14, contrast: 0.08, saturation: 0.1, highlights: 0.16, shadows: 0.14 },
    bw_archive: { contrast: 0.28, saturation: -1.0, vignette: 0.24, fade: 0.12 },
  };

  function evaluateVisualFxGradeAtTime(comp, clipId, timeUs) {
    if (!comp) return null;
    const grades = comp.clipColorGrades || comp.clip_color_grades || {};
    const base = grades[clipId] || null;
    const layers = (comp.adjustmentLayers || comp.adjustment_layers || []).filter(
      (l) => l && l.enabled !== false && timeUs >= (l.start_us ?? l.startUs ?? 0) && timeUs < (l.start_us ?? l.startUs ?? 0) + (l.duration_us ?? l.durationUs ?? 0)
    );
    if (!base && layers.length === 0) return null;
    const acc = {
      exposure: 0,
      contrast: 0,
      saturation: 0,
      temperature: 0,
      highlights: 0,
      shadows: 0,
      vignette: 0,
      fade: 0,
    };
    if (base) {
      const k = Math.max(0, Math.min(1, Number(base.intensity ?? 1)));
      for (const key of Object.keys(acc)) acc[key] += Number(base[key] || 0) * k;
    }
    for (const layer of layers) {
      const g = layer.grade || {};
      const k = Math.max(0, Math.min(1, Number(g.intensity ?? 1)));
      for (const key of Object.keys(acc)) {
        if (key === "vignette" || key === "fade") {
          acc[key] = Math.max(acc[key], Number(g[key] || 0) * k);
        } else {
          acc[key] += Number(g[key] || 0) * k;
        }
      }
    }
    return acc;
  }

  function evaluateVisualFxTransitionAtTime(comp, clipId, timeUs) {
    if (!comp) return null;
    const transitions = comp.clipTransitions || comp.clip_transitions || [];
    for (const tr of transitions) {
      const fromId = tr.from_clip_id ?? tr.fromClipId;
      const toId = tr.to_clip_id ?? tr.toClipId;
      if (fromId !== clipId && toId !== clipId) continue;
      const kind = String(tr.kind || "cross_dissolve");
      if (!VISUAL_FX_IR_TRANSITION_KINDS.includes(kind)) continue;
      const dur = Math.max(200000, Number(tr.duration_us ?? tr.durationUs ?? 500000));
      const allClips = [...(comp.videoClips || comp.video_clips || []), ...(comp.imageClips || comp.image_clips || [])];
      const fromClip = allClips.find((c) => (c.id || c.clip_id) === fromId);
      const toClip = allClips.find((c) => (c.id || c.clip_id) === toId);
      if (!fromClip || !toClip) continue;
      const cutUs = (fromClip.startUs ?? fromClip.start_us ?? 0) + (fromClip.durationUs ?? fromClip.duration_us ?? 0);
      const half = dur / 2;
      if (timeUs < cutUs - half || timeUs > cutUs + half) continue;
      const p = Math.max(0, Math.min(1, (timeUs - (cutUs - half)) / dur));
      const isIncoming = toId === clipId;
      return { kind, progress: p, isIncoming };
    }
    return null;
  }

  function applyClipEffects(PIXI, sprite, clip, currentComposition, timeUs = 0) {
    const effects = currentComposition.clipEffects[clip.id] || [];
    const fxGrade = evaluateVisualFxGradeAtTime(currentComposition, clip.id, timeUs);
    const fxTr = evaluateVisualFxTransitionAtTime(currentComposition, clip.id, timeUs);
    const lookEnabled = currentComposition.clipVisualVariations?.[clip.id]?.subtle_look === true
      || clip.visualVariations?.subtle_look === true;
    const blendMode = ({
      normal: "normal",
      add: "add",
      multiply: "multiply",
      screen: "screen",
      darken: "min",
      lighten: "max",
    })[String(currentComposition.clipBlendModes?.[clip.id] || "normal")] || "normal";
    if (sprite.blendMode !== blendMode) sprite.blendMode = blendMode;
    if (fxTr) {
      const p = fxTr.progress;
      const inc = fxTr.isIncoming;
      if (fxTr.kind === "cross_dissolve") sprite.alpha *= inc ? p : 1 - p;
      else if (fxTr.kind === "dip_to_black" || fxTr.kind === "dip_to_white") {
        sprite.alpha *= inc ? (p >= 0.5 ? 1 : 0) : (p < 0.5 ? 1 : 0);
      } else if (fxTr.kind === "slide_left") {
        sprite.x += ((inc ? 1 - p : -p) * (currentComposition.width || 1920));
      } else if (fxTr.kind === "slide_right") {
        sprite.x += ((inc ? -(1 - p) : p) * (currentComposition.width || 1920));
      } else if (fxTr.kind === "zoom_in") {
        const s = inc ? 0.85 + 0.15 * p : 1 + 0.2 * p;
        sprite.scale.set(sprite.scale.x * s, sprite.scale.y * s);
        sprite.alpha *= inc ? p : 1 - p;
      } else if (fxTr.kind === "blur_dissolve") {
        sprite.alpha *= inc ? p : 1 - p;
      }
    }
    const maskSpec = currentComposition.clipMasks?.[clip.id] || null;
    const signature = [
      lookEnabled ? "look" : "",
      maskSpec ? JSON.stringify(maskSpec) : "",
      fxGrade ? JSON.stringify(fxGrade) : "",
      fxTr ? `${fxTr.kind}:${fxTr.progress.toFixed(2)}` : "",
      ...effects.map((effect) => `${effect.id}:${effect.kind}:${effect.intensity}:${effect.enabled}`),
    ].join("|");
    if (sprite.__tcEffectSignature === signature) return;
    for (const oldFilter of sprite.filters || []) oldFilter.destroy?.();
    const filters = [];
    if (fxGrade) {
      const cm = new PIXI.ColorMatrixFilter();
      if (Math.abs(fxGrade.exposure) > 0.01) cm.brightness(1 + fxGrade.exposure * 0.45, true);
      if (Math.abs(fxGrade.contrast) > 0.01) cm.contrast(fxGrade.contrast * 0.5, true);
      if (Math.abs(fxGrade.saturation) > 0.01) cm.saturate(fxGrade.saturation, true);
      filters.push(cm);
    }
    let dropShadowIntensity = 0;
    let glowIntensity = 0;
    let vignetteIntensity = 0;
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
      } else if (effect.kind === "color_adjust") {
        const filter = new PIXI.ColorMatrixFilter();
        filter.contrast(effect.intensity * 0.28, false);
        filter.saturate(effect.intensity * 0.35, true);
        filter.brightness(1 + effect.intensity * 0.06, true);
        filters.push(filter);
      } else if (effect.kind === "drop_shadow") {
        dropShadowIntensity = Math.max(dropShadowIntensity, effect.intensity);
      } else if (effect.kind === "glow") {
        glowIntensity = Math.max(glowIntensity, effect.intensity);
        const filter = new PIXI.ColorMatrixFilter();
        filter.brightness(1 + effect.intensity * 0.14, false);
        filters.push(filter);
      } else if (effect.kind === "vignette") {
        vignetteIntensity = Math.max(vignetteIntensity, effect.intensity);
      }
    }
    if (lookEnabled) {
      const filter = new PIXI.ColorMatrixFilter();
      filter.saturate(0.03, false);
      filter.contrast(0.04, true);
      filters.push(filter);
    }
    sprite.filters = filters.length ? filters : null;
    sprite.__tcAuxSpec = { dropShadowIntensity, glowIntensity, vignetteIntensity, maskSpec };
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
    const canvasColorBackgrounds = new Map();
    let lastTimeUs = 0;
    let renderWidth = 1920;
    let renderHeight = 1080;
    let textSprites = [];
    let quizRuntimes = [];
    const imageSprites = new Map();
    const sequencerRuntimes = new Map();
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

    function updateCanvasColorBackgrounds(timeUs) {
      const activeIds = new Set();
      const clips = [
        ...composition.videoClips,
        ...composition.imageClips,
        ...composition.quizClips,
      ];
      for (const clip of clips) {
        if (clip.visible === false
          || timeUs < clip.startUs
          || timeUs >= clip.startUs + clip.durationUs
          || composition.canvasBackgroundModes[clip.id] !== "solid_color") continue;
        activeIds.add(clip.id);
        let background = canvasColorBackgrounds.get(clip.id);
        if (!background) {
          background = new PIXI.Graphics();
          stage.addChild(background);
          canvasColorBackgrounds.set(clip.id, background);
        }
        const color = composition.canvasBackgroundColors[clip.id] || "#0b2030";
        background.clear()
          .rect(0, 0, composition.width, composition.height)
          .fill(color);
        background.zIndex = trackLayerZ(clip.trackIndex, 0);
        background.visible = true;
      }
      for (const [clipId, background] of canvasColorBackgrounds) {
        if (activeIds.has(clipId)) continue;
        background.visible = false;
        background.clear();
        stage.removeChild(background);
        background.destroy();
        canvasColorBackgrounds.delete(clipId);
      }
    }

    function fitVideo(runtime) {
      if (!composition || !runtime.sprite
        || runtime.video.videoWidth < 1 || runtime.video.videoHeight < 1) return;
      const fitMode = composition.canvasBackgroundModes[runtime.id] === "blur"
        ? "contain"
        : composition.videoFitModes[runtime.id] || composition.visualFitModes[runtime.id] || "contain";
      const fit = (sprite, mode) => {
        const scaleMethod = mode === "cover" ? Math.max : Math.min;
        const scale = scaleMethod(
          composition.width / runtime.video.videoWidth,
          composition.height / runtime.video.videoHeight,
        );
        sprite.width = runtime.video.videoWidth * scale;
        sprite.height = runtime.video.videoHeight * scale;
        sprite.anchor.set(0.5, 0.5);
        sprite.position.set(composition.width / 2, composition.height / 2);
      };
      fit(runtime.sprite, fitMode);
      if (composition.canvasBackgroundModes[runtime.id] === "blur") {
        if (!runtime.backgroundSprite && runtime.texture) {
          runtime.backgroundSprite = new PIXI.Sprite(runtime.texture);
          runtime.backgroundSprite.anchor.set(0.5, 0.5);
          runtime.backgroundSprite.alpha = 0.6;
          runtime.backgroundSprite.zIndex = -101;
          const blur = new PIXI.BlurFilter({ strength: 20, quality: 2, kernelSize: 5 });
          const brightness = new PIXI.ColorMatrixFilter();
          brightness.brightness(0.7, false);
          runtime.backgroundSprite.filters = [blur, brightness];
          stage.addChildAt(runtime.backgroundSprite, 0);
        }
        if (runtime.backgroundSprite) {
          fit(runtime.backgroundSprite, "cover");
          runtime.backgroundSprite.visible = true;
        }
      } else if (runtime.backgroundSprite) {
        runtime.backgroundSprite.visible = false;
      }
      runtime.baseTransform = { scaleX: runtime.sprite.scale.x, scaleY: runtime.sprite.scale.y };
    }

    function fitImage(sprite, texture, clipId, background = false) {
      if (!composition || !texture || texture.width < 1 || texture.height < 1) return;
      const backgroundMode = composition.canvasBackgroundModes[clipId] || "none";
      const configuredFit = composition.videoFitModes[clipId]
        || composition.visualFitModes[clipId]
        || "contain";
      const fitMode = background ? "cover" : backgroundMode === "blur" ? "contain" : configuredFit;
      const scaleMethod = fitMode === "cover" ? Math.max : Math.min;
      const scale = scaleMethod(composition.width / texture.width, composition.height / texture.height);
      sprite.width = texture.width * scale;
      sprite.height = texture.height * scale;
      sprite.anchor.set(0.5, 0.5);
      sprite.position.set(composition.width / 2, composition.height / 2);
      sprite.__tcBaseTransform = { scaleX: sprite.scale.x, scaleY: sprite.scale.y };
    }

    function resolveGroupTransform(clipId, timeUs) {
      const group = (composition.transformGroups || []).find((g) => g.memberClipIds.includes(clipId));
      if (!group) return null;
      const allClips = [
        ...composition.videoClips,
        ...composition.imageClips,
        ...composition.textClips,
        ...composition.graphicClips,
        ...composition.quizClips,
      ];
      let startUs = Infinity;
      for (const id of group.memberClipIds) {
        const found = allClips.find((item) => item.id === id);
        if (found) startUs = Math.min(startUs, found.startUs);
      }
      const groupClip = { id: group.groupId, startUs: Number.isFinite(startUs) ? startUs : 0 };
      return {
        px: evaluateProperty(composition, groupClip, "position_x", timeUs, 0),
        py: evaluateProperty(composition, groupClip, "position_y", timeUs, 0),
        sx: evaluateProperty(composition, groupClip, "scale_x", timeUs, 1),
        sy: evaluateProperty(composition, groupClip, "scale_y", timeUs, 1),
        r: evaluateProperty(composition, groupClip, "rotation_degrees", timeUs, 0),
        o: evaluateProperty(composition, groupClip, "opacity", timeUs, 1),
      };
    }

    function ensureAuxGraphic(sprite, key, zDelta, blurStrength = 0) {
      let gfx = sprite[key];
      if (!gfx) {
        gfx = new PIXI.Graphics();
        if (blurStrength > 0) {
          gfx.filters = [new PIXI.BlurFilter({ strength: blurStrength, quality: 2, kernelSize: 5 })];
        }
        stage.addChild(gfx);
        sprite[key] = gfx;
      }
      gfx.zIndex = (Number(sprite.zIndex) || 0) + zDelta;
      gfx.visible = sprite.visible;
      return gfx;
    }

    function removeAuxGraphic(sprite, key) {
      const gfx = sprite[key];
      if (!gfx) return;
      if (key === "__tcAuxMask" && sprite.mask === gfx) sprite.mask = null;
      try { gfx.parent?.removeChild(gfx); gfx.destroy(); } catch {}
      sprite[key] = null;
    }

    function syncClipAuxOverlays(sprite) {
      const spec = sprite.__tcAuxSpec;
      if (!spec || !sprite.visible) {
        removeAuxGraphic(sprite, "__tcAuxMask");
        removeAuxGraphic(sprite, "__tcAuxShadow");
        removeAuxGraphic(sprite, "__tcAuxGlow");
        removeAuxGraphic(sprite, "__tcAuxVignette");
        return;
      }
      if (spec.maskSpec) {
        const mask = spec.maskSpec;
        const maskGfx = ensureAuxGraphic(sprite, "__tcAuxMask", -0.02, mask.featherPx > 0 ? mask.featherPx * 0.5 : 0);
        const mx = (composition.width * Math.min(100, Math.max(0, mask.xPercent ?? 50))) / 100;
        const my = (composition.height * Math.min(100, Math.max(0, mask.yPercent ?? 50))) / 100;
        const mw = (composition.width * Math.min(100, Math.max(0.1, mask.widthPercent ?? 80))) / 100;
        const mh = (composition.height * Math.min(100, Math.max(0.1, mask.heightPercent ?? 80))) / 100;
        const rx = mx - mw / 2;
        const ry = my - mh / 2;
        maskGfx.clear();
        const drawMaskShape = (g) => {
          if (mask.shape === "ellipse") g.ellipse(mx, my, mw / 2, mh / 2);
          else if (mask.shape === "rounded_rect" && mask.cornerRadiusPx > 0) g.roundRect(rx, ry, mw, mh, mask.cornerRadiusPx);
          else g.rect(rx, ry, mw, mh);
        };
        if (mask.invert) {
          maskGfx.rect(0, 0, composition.width, composition.height);
          drawMaskShape(maskGfx);
          maskGfx.cut().fill("#ffffff");
        } else {
          drawMaskShape(maskGfx);
          maskGfx.fill("#ffffff");
        }
        sprite.mask = maskGfx;
      } else {
        removeAuxGraphic(sprite, "__tcAuxMask");
      }

      const bounds = sprite.getBounds?.();
      const bx = bounds ? bounds.x : sprite.position.x - 100;
      const by = bounds ? bounds.y : sprite.position.y - 40;
      const bw = bounds && bounds.width > 1 ? bounds.width : 200;
      const bh = bounds && bounds.height > 1 ? bounds.height : 80;

      if (spec.dropShadowIntensity > 0) {
        const i = spec.dropShadowIntensity;
        const shadowGfx = ensureAuxGraphic(sprite, "__tcAuxShadow", -0.04, i * 10);
        shadowGfx.clear().roundRect(bx, by + i * 14, bw, bh, 8).fill({ color: "#000000", alpha: Math.min(0.85, i * 0.65) * sprite.alpha });
      } else {
        removeAuxGraphic(sprite, "__tcAuxShadow");
      }

      if (spec.glowIntensity > 0) {
        const i = spec.glowIntensity;
        const glowGfx = ensureAuxGraphic(sprite, "__tcAuxGlow", -0.03, i * 12);
        glowGfx.blendMode = "add";
        glowGfx.clear().roundRect(bx - i * 8, by - i * 8, bw + i * 16, bh + i * 16, 12).fill({ color: "#ffffff", alpha: Math.min(0.65, i * 0.4) * sprite.alpha });
      } else {
        removeAuxGraphic(sprite, "__tcAuxGlow");
      }

      if (spec.vignetteIntensity > 0) {
        const i = spec.vignetteIntensity;
        const vigGfx = ensureAuxGraphic(sprite, "__tcAuxVignette", 0.02, 0);
        const pad = Math.min(bw, bh) * 0.18;
        vigGfx.clear()
          .rect(bx, by, bw, bh)
          .ellipse(bx + bw / 2, by + bh / 2, Math.max(1, bw / 2 - pad * 0.4), Math.max(1, bh / 2 - pad * 0.4))
          .cut()
          .fill({ color: "#000000", alpha: Math.min(0.82, i * 0.68) * sprite.alpha });
      } else {
        removeAuxGraphic(sprite, "__tcAuxVignette");
      }
    }

    function applyAnimatedTransform(sprite, clip, timeUs, baseX, baseY, baseScaleX, baseScaleY, variations = null) {
      const value = (property, fallback) => evaluateProperty(composition, clip, property, timeUs, fallback);
      const grp = resolveGroupTransform(clip.id, timeUs);
      const puppet = evaluatePuppetDelta(composition, clip.id, timeUs);
      sprite.position.set(
        baseX + value("position_x", 0) + (grp ? grp.px : 0) + puppet.dx,
        baseY + value("position_y", 0) + (grp ? grp.py : 0) + puppet.dy,
      );
      const progress = clip.durationUs > 0
        ? Math.min(1, Math.max(0, (timeUs - clip.startUs) / clip.durationUs))
        : 0;
      const cropScale = variations?.reframe_crop ? 1.04 : 1;
      const zoomScale = variations?.slow_zoom ? 1 + 0.05 * progress : 1;
      const horizontalSign = variations?.flip_horizontal ? -1 : 1;
      sprite.scale.set(
        baseScaleX * value("scale_x", 1) * cropScale * zoomScale * horizontalSign * (grp ? grp.sx : 1) * puppet.sx,
        baseScaleY * value("scale_y", 1) * cropScale * zoomScale * (grp ? grp.sy : 1) * puppet.sy,
      );
      sprite.rotation = (value("rotation_degrees", 0) + (grp ? grp.r : 0) + puppet.rot) * Math.PI / 180;
      sprite.alpha = Math.max(0, Math.min(1, value("opacity", 1) * (grp ? grp.o : 1)));
      applyPuppetPivot(sprite, puppet);
      syncClipAuxOverlays(sprite);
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
        cleanupClipAux(runtime.sprite);
        stage.removeChild(runtime.sprite);
        runtime.sprite.destroy({ texture: false, textureSource: false });
      }
      if (runtime.backgroundSprite) {
        stage.removeChild(runtime.backgroundSprite);
        runtime.backgroundSprite.destroy({ texture: false, textureSource: false });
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
        stage.addChild(runtime.sprite);
      }
      fitVideo(runtime);
    }

    function clearText() {
      for (const runtime of textSprites) {
        cleanupClipAux(runtime.wrapper);
        stage.removeChild(runtime.wrapper);
        runtime.wrapper.destroy({ children: true });
      }
      textSprites = [];
    }

    function quizVideoTiming(durationSeconds, fps) {
      const rate = Math.max(1, Number(fps) || 30);
      const exactFrames = Math.max(0, durationSeconds) * rate;
      const duration = Math.max(1, Math.round(exactFrames)) / rate;
      const frameCount = Math.max(1, Math.ceil(exactFrames));
      const extended = duration >= 8;
      const revealStart = extended ? Math.max(5.8, duration - 3.2) : Math.max(3.45, duration - 1.55);
      const revealEnd = Math.min(duration - 0.65, revealStart + 0.85);
      const explanationStart = Math.min(revealEnd - 0.15, revealStart + 0.58);
      const ctaStart = extended
        ? Math.max(explanationStart + 0.75, duration - 1.15)
        : Math.max(explanationStart + 0.3, duration - 0.55);
      return {
        duration,
        frameCount,
        fps: rate,
        introStart: 0,
        introEnd: 0.8,
        flagStart: 0.55,
        flagEnd: 1.35,
        optionsStart: 1.35,
        optionsEnd: extended ? 2.25 : 2.1,
        revealStart,
        revealEnd,
        explanationStart,
        explanationEnd: Math.min(duration - 0.3, explanationStart + 0.7),
        ctaStart,
        ctaEnd: Math.max(ctaStart + 0.2, duration - 0.15),
        timerStart: extended ? 2.25 : 2.1,
      };
    }

    function quizText(parent, value, x, y, size, color, options = {}) {
      const node = new PIXI.Text({
        text: String(value ?? ""),
        style: new PIXI.TextStyle({
          fontFamily: "Arial, Helvetica, sans-serif",
          fontSize: size,
          fontWeight: String(options.weight || 700),
          fill: color,
          align: options.align || "left",
          wordWrap: options.wrap !== false,
          wordWrapWidth: options.maxWidth || 900,
          lineHeight: options.lineHeight || Math.round(size * 1.08),
          letterSpacing: options.letterSpacing || 0,
        }),
      });
      node.anchor.set(options.anchorX ?? 0, options.anchorY ?? 0);
      node.position.set(x, y);
      parent.addChild(node);
      return node;
    }

    function drawQuizCard(graphic, x, y, width, height, fill, stroke, strokeWidth = 2, radius = 24) {
      graphic.clear();
      graphic.roundRect(x, y, width, height, radius).fill(fill);
      graphic.roundRect(x, y, width, height, radius).stroke({ color: stroke, width: strokeWidth });
    }

    function buildQuizRuntime(clip) {
      const layout = resolveQuizLayout(1080, 1920);
      const landscape = layout.orientation === "landscape";
      const draft = clip.draft || {};
      const options = Array.isArray(draft.options) ? draft.options.slice(0, 3) : [];
      while (options.length < 3) options.push(`Option ${String.fromCharCode(65 + options.length)}`);
      const correctIndex = Math.max(0, Math.min(2, Math.round(Number(draft.correctIndex ?? draft.correct_index) || 0)));
      const durationSeconds = Math.max(5, Math.min(15, Number(draft.durationSeconds ?? draft.duration_seconds) || clip.durationUs / 1_000_000));
      const timing = quizVideoTiming(durationSeconds, composition.fpsNum / Math.max(1, composition.fpsDen));
      const scale = layout.scale;
      const sx = layout.mapX;
      const sy = layout.mapY;
      const fitMode = composition.canvasBackgroundModes[clip.id] === "blur" ? "contain"
        : composition.videoFitModes[clip.id] || composition.visualFitModes[clip.id] || "contain";
      const fitScale = (fitMode === "cover" ? Math.max : Math.min)(
        composition.width / 1080,
        composition.height / 1920,
      );
      const root = new PIXI.Container();
      root.pivot.set(540, 960);
      root.position.set(composition.width / 2, composition.height / 2);
      root.scale.set(fitScale);
      root.zIndex = trackLayerZ(clip.trackIndex, 3);
      stage.addChild(root);
      const background = new PIXI.Graphics();
      background.rect(0, 0, 1080, 1920).fill(clip.backgroundColor);
      background.circle(landscape ? composition.width * 0.96 : sx(1070), landscape ? composition.height * 0.04 : sy(30), 360 * scale)
        .fill({ color: clip.accentColor, alpha: 0.075 });
      background.circle(landscape ? composition.width * 0.04 : sx(40), landscape ? composition.height * 0.96 : sy(1920), 310 * scale)
        .fill({ color: clip.secondaryColor, alpha: 0.07 });
      root.addChild(background);
      const grid = new PIXI.Graphics();
      if (landscape) {
        const gridStep = 72 * scale;
        for (let x = 0; x <= composition.width; x += gridStep) {
          grid.moveTo(x, 0).lineTo(x, composition.height)
            .stroke({ color: clip.accentColor, width: Math.max(1, scale), alpha: 0.1 });
        }
        for (let y = 0; y <= composition.height; y += gridStep) {
          grid.moveTo(0, y).lineTo(composition.width, y)
            .stroke({ color: clip.accentColor, width: Math.max(1, scale), alpha: 0.1 });
        }
      } else {
        for (let x = 0; x <= 1080; x += 72) {
          grid.moveTo(sx(x), sy(0)).lineTo(sx(x), sy(1920))
            .stroke({ color: clip.accentColor, width: Math.max(1, scale), alpha: 0.1 });
        }
        for (let y = 0; y <= 1920; y += 72) {
          grid.moveTo(sx(0), sy(y)).lineTo(sx(1080), sy(y))
            .stroke({ color: clip.accentColor, width: Math.max(1, scale), alpha: 0.1 });
        }
      }
      root.addChild(grid);

      const header = new PIXI.Container();
      root.addChild(header);
      const dot = new PIXI.Graphics().circle(sx(78), sy(91), 8 * scale).fill(clip.accentColor);
      header.addChild(dot);
      quizText(header, "QUIZ EXPRESS", sx(101), sy(78), 21 * scale, clip.accentColor, { weight: 900, letterSpacing: 2.2 * scale });
      const badge = new PIXI.Graphics();
      badge.roundRect(sx(850), sy(70), 154 * scale, 42 * scale, 21 * scale).fill({ color: clip.backgroundColor, alpha: 0.65 });
      badge.roundRect(sx(850), sy(70), 154 * scale, 42 * scale, 21 * scale).stroke({ color: "#f7fbff", alpha: 0.2, width: 1.5 * scale });
      header.addChild(badge);
      quizText(header, "01 / 01", sx(927), sy(79), 17 * scale, "#9ab0c4", { weight: 850, anchorX: 0.5, maxWidth: 140 * scale });

      const question = new PIXI.Container();
      root.addChild(question);
      quizText(question, clip.subject || "QUIZ", sx(76), sy(150), 18 * scale, clip.accentColor, { weight: 900, letterSpacing: 1.8 * scale });
      quizText(question, draft.question || "Quel pays correspond à ce drapeau ?", sx(76), sy(184), 61 * scale, "#f7fbff", {
        weight: 900,
        maxWidth: 928 * scale,
        lineHeight: 65 * scale,
      });

      const clue = new PIXI.Container();
      root.addChild(clue);
      const { x: clueX, y: clueY, width: clueWidth, height: clueHeight } = layout.clue;
      const clueMask = new PIXI.Graphics();
      clueMask.roundRect(clueX, clueY, clueWidth, clueHeight, 34 * scale).fill("#ffffff");
      const flagContent = new PIXI.Container();
      flagContent.mask = clueMask;
      // In Pixi v8 the graphics mask must be on the display list before its masked content.
      clue.addChild(clueMask, flagContent);
      flagContent.addChild(new PIXI.Graphics().rect(clueX, clueY, clueWidth, clueHeight).fill("#f7f7f2"));
      const proceduralFlag = new PIXI.Container();
      flagContent.addChild(proceduralFlag);
      const requestedFlagPattern = String(draft.countryId ?? draft.country_id ?? "ghana").toLowerCase();
      const flagPattern = ["ghana", "senegal", "nigeria"].includes(requestedFlagPattern)
        ? requestedFlagPattern
        : "none";
      if (flagPattern === "ghana") {
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX, clueY, clueWidth, clueHeight / 3).fill("#d64a51"));
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX, clueY + clueHeight / 3, clueWidth, clueHeight / 3).fill("#f3c84b"));
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX, clueY + clueHeight * 2 / 3, clueWidth, clueHeight / 3).fill("#3caa6d"));
      } else if (flagPattern === "senegal") {
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX, clueY, clueWidth / 3, clueHeight).fill("#158447"));
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX + clueWidth / 3, clueY, clueWidth / 3, clueHeight).fill("#f4d83d"));
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX + clueWidth * 2 / 3, clueY, clueWidth / 3, clueHeight).fill("#d9474f"));
      } else if (flagPattern === "nigeria") {
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX, clueY, clueWidth / 3, clueHeight).fill("#16834b"));
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX + clueWidth / 3, clueY, clueWidth / 3, clueHeight).fill("#f7f7ef"));
        proceduralFlag.addChild(new PIXI.Graphics().rect(clueX + clueWidth * 2 / 3, clueY, clueWidth / 3, clueHeight).fill("#16834b"));
      }
      if (flagPattern === "ghana" || flagPattern === "senegal") {
        const star = new PIXI.Graphics();
        const centerX = clueX + clueWidth / 2, centerY = clueY + clueHeight / 2;
        const outer = 54 * scale, inner = outer * 0.42, points = [];
        for (let index = 0; index < 10; index += 1) {
          const radius = index % 2 === 0 ? outer : inner;
          const angle = -Math.PI / 2 + index * Math.PI / 5;
          points.push(centerX + Math.cos(angle) * radius, centerY + Math.sin(angle) * radius);
        }
        star.poly(points).fill(flagPattern === "ghana" ? "#182033" : "#158447");
        proceduralFlag.addChild(star);
      }
      const flagOutline = new PIXI.Graphics();
      flagOutline.roundRect(clueX, clueY, clueWidth, clueHeight, 34 * scale).stroke({ color: clip.accentColor, alpha: 0.55, width: 3 * scale });
      clue.addChild(flagOutline);
      const revealOutline = new PIXI.Graphics();
      revealOutline.roundRect(clueX, clueY, clueWidth, clueHeight, 34 * scale).stroke({ color: "#48d597", width: 7 * scale });
      clue.addChild(revealOutline);
      quizText(clue, "INDICE VISUEL", clueX + 24 * scale, clueY + 22 * scale, 17 * scale, "#f7fbff", { weight: 900, letterSpacing: 1.5 * scale });

      const instruction = quizText(
        root,
        "Observe les couleurs et choisis une réponse",
        layout.instructionX,
        layout.instructionY,
        21 * scale,
        "#9ab0c4",
        { weight: 700, anchorX: 0.5, maxWidth: 920 * scale },
      );
      const choiceCards = [];
      for (let index = 0; index < 3; index += 1) {
        const card = new PIXI.Container();
        const cardX = sx(76);
        const cardY = layout.choiceY(index);
        const cardWidth = 928 * scale;
        const cardHeight = layout.choiceHeight;
        const cardBackground = new PIXI.Graphics();
        const cardShadow = new PIXI.Graphics();
        cardShadow.filters = [new PIXI.BlurFilter({ strength: 8, quality: 2, kernelSize: 5 })];
        card.addChild(cardShadow, cardBackground);
        const letterBack = new PIXI.Graphics().roundRect(cardX + 20 * scale, cardY + 24 * scale, 58 * scale, 58 * scale, 16 * scale).fill("#14263a");
        card.addChild(letterBack);
        quizText(card, String.fromCharCode(65 + index), cardX + 49 * scale, cardY + 39 * scale, 29 * scale, "#f7fbff", { weight: 900, anchorX: 0.5, maxWidth: 56 * scale });
        quizText(card, options[index], cardX + 106 * scale, cardY + 30 * scale, 31 * scale, "#f7fbff", { weight: 850, maxWidth: 710 * scale });
        const check = quizText(card, "", cardX + cardWidth - 42 * scale, cardY + 34 * scale, 34 * scale, "#48d597", { weight: 900, anchorX: 0.5, maxWidth: 48 * scale });
        card.pivot.set(cardX + cardWidth / 2, cardY + cardHeight / 2);
        card.position.set(card.pivot.x, card.pivot.y);
        root.addChild(card);
        choiceCards.push({ card, cardBackground, cardShadow, letterBack, check, index, x: cardX, y: cardY, width: cardWidth, height: cardHeight, pivotX: card.pivot.x, pivotY: card.pivot.y });
      }

      const timer = new PIXI.Container();
      root.addChild(timer);
      const timerX = sx(76);
      const timerY = layout.timerY;
      const timerWidth = 928 * scale;
      const timerTrack = new PIXI.Graphics().roundRect(timerX, timerY, timerWidth, 12 * scale, 6 * scale).fill({ color: "#ffffff", alpha: 0.12 });
      timer.addChild(timerTrack);
      const timerFill = new PIXI.Graphics();
      timer.addChild(timerFill);
      const countdown = quizText(timer, "03", timerX + timerWidth + 20 * scale, timerY - 10 * scale, 22 * scale, clip.accentColor, { weight: 900 });

      const waitCard = new PIXI.Container();
      const bottomCardY = layout.bottomCardY;
      const bottomCardHeight = layout.bottomCardHeight;
      const waitBackground = new PIXI.Graphics().roundRect(sx(76), bottomCardY, 928 * scale, bottomCardHeight, 26 * scale).fill({ color: "#101d2f", alpha: 0.82 });
      waitBackground.roundRect(sx(76), bottomCardY, 928 * scale, bottomCardHeight, 26 * scale).stroke({ color: "#f7fbff", alpha: 0.13, width: 2 * scale });
      waitCard.addChild(waitBackground);
      const waitTextY = landscape ? bottomCardY + bottomCardHeight * 0.4 : sy(1585);
      quizText(waitCard, "Ta réponse ?", sx(104), waitTextY, 22 * scale, "#9ab0c4", { weight: 700 });
      quizText(waitCard, "Le résultat arrive ensuite", sx(975), waitTextY, 20 * scale, clip.accentColor, { weight: 900, anchorX: 1, maxWidth: 480 * scale });
      root.addChild(waitCard);

      const answerCard = new PIXI.Container();
      const answerGlow = new PIXI.Graphics();
      answerGlow.filters = [new PIXI.BlurFilter({ strength: 16, quality: 2, kernelSize: 5 })];
      const answerGlowBounds = resolveQuizAnswerGlowBounds(layout);
      const answerBackground = new PIXI.Graphics().roundRect(sx(76), bottomCardY, 928 * scale, bottomCardHeight, 26 * scale).fill({ color: "#48d597", alpha: 0.08 });
      answerBackground.roundRect(sx(76), bottomCardY, 928 * scale, bottomCardHeight, 26 * scale).stroke({ color: "#48d597", width: 2 * scale });
      answerCard.addChild(answerGlow, answerBackground);
      const answerTitleY = landscape ? bottomCardY + bottomCardHeight * 0.16 : sy(1570);
      const explanationY = landscape ? bottomCardY + bottomCardHeight * 0.45 : sy(1610);
      quizText(answerCard, `BONNE RÉPONSE · ${options[correctIndex]}`.toUpperCase(), sx(104), answerTitleY, 20 * scale, "#48d597", { weight: 900, letterSpacing: 1.4 * scale, maxWidth: 850 * scale });
      const explanation = quizText(answerCard, draft.explanation || "La réponse correcte est révélée.", sx(104), explanationY, 23 * scale, "#f7fbff", { weight: 700, maxWidth: 850 * scale, lineHeight: 29 * scale });
      root.addChild(answerCard);

      clue.pivot.set(clueX + clueWidth / 2, clueY + clueHeight / 2);
      clue.position.set(clue.pivot.x, clue.pivot.y);

      const cta = new PIXI.Container();
      root.addChild(cta);
      const ctaY = layout.ctaY;
      const ctaTrack = new PIXI.Graphics().roundRect(sx(76), ctaY, 350 * scale, 7 * scale, 4 * scale).fill({ color: "#ffffff", alpha: 0.12 });
      const ctaFill = new PIXI.Graphics().roundRect(sx(76), ctaY, 1, 7 * scale, 4 * scale).fill(clip.accentColor);
      cta.addChild(ctaTrack, ctaFill);
      const ctaLabel = quizText(cta, clip.ctaText || "Tu avais bon ? Commente A, B ou C", sx(450), landscape ? ctaY - 23 * scale : sy(1790), 20 * scale, "#9ab0c4", { weight: 850, maxWidth: 560 * scale });

      const runtime = {
        clip, root, timing, fitScale, variant: String(draft.templateId ?? draft.template_id ?? "").includes("scanner")
          ? "scanner-reveal"
          : String(draft.templateId ?? draft.template_id ?? "").includes("scoreboard") ? "score-punch" : "mosaic-pop",
        header, question, clue, revealOutline, instruction, choiceCards, timer, timerFill, countdown,
        grid, waitCard, answerCard, answerGlow, answerGlowBounds, explanation, cta, ctaFill, ctaLabel, proceduralFlag,
        clueX, clueY, clueWidth, clueHeight, scale, options, correctIndex,
        clueMask, flagContent, clueLoadPromise: null, clueImage: null,
        clueBaseX: clue.pivot.x, clueBaseY: clue.pivot.y, timerX: sx(76), timerY: sy(1370),
        ctaX: sx(76), ctaY, ctaWidth: 350 * scale,
      };
      if (clip.clueUrl) {
        runtime.clueLoadPromise = PIXI.Assets.load(clip.clueUrl).then(
          (texture) => ({ texture }),
          (error) => ({ error }),
        );
      }
      return runtime;
    }

    async function loadQuizClue(runtime) {
      if (!runtime.clip.clueUrl || runtime.clueImage) return;
      const result = await runtime.clueLoadPromise;
      if (disposed || !quizRuntimes.includes(runtime)) return;
      const texture = result?.texture;
      if (result?.error || !texture || texture.destroyed || !texture.source
        || texture.source.destroyed || !(texture.width > 0) || !(texture.height > 0)) {
        throw new Error("L’image d’indice du Quiz n’a pas pu être chargée ou décodée.", {
          cause: result?.error,
        });
      }
      const image = new PIXI.Sprite(texture);
      image.anchor.set(0.5);
      image.scale.set(Math.min(runtime.clueWidth / texture.width, runtime.clueHeight / texture.height));
      image.position.set(
        runtime.clueX + runtime.clueWidth / 2,
        runtime.clueY + runtime.clueHeight / 2,
      );
      image.mask = runtime.clueMask;
      runtime.flagContent.addChild(image);
      runtime.proceduralFlag.visible = false;
      runtime.clueImage = image;
    }

    async function updateQuizClues(timeUs) {
      const currentComposition = composition;
      const active = quizRuntimes.filter((runtime) => !runtime.backgroundLayer
        && runtime.clip.visible !== false
        && timeUs >= runtime.clip.startUs
        && timeUs < runtime.clip.startUs + runtime.clip.durationUs
        && runtime.clip.clueUrl);
      await Promise.all(active.map(loadQuizClue));
      if (composition !== currentComposition || disposed) return;
    }

    function clearQuizRuntimes() {
      for (const runtime of quizRuntimes) {
        for (const object of [runtime.root, runtime.sprite]) {
          for (const filter of object?.filters || []) filter.destroy?.();
        }
        stage.removeChild(runtime.root);
        runtime.root.destroy({ children: true });
      }
      quizRuntimes = [];
    }

    function buildQuizBackgroundRuntime(clip) {
      const root = new PIXI.Container();
      root.zIndex = trackLayerZ(clip.trackIndex, 0);
      root.eventMode = "none";
      const fallback = new PIXI.Graphics()
        .rect(0, 0, composition.width, composition.height)
        .fill(clip.backgroundColor || "#0b2030");
      root.addChild(fallback);
      const sprite = new PIXI.Sprite();
      sprite.anchor.set(0.5);
      sprite.alpha = 0.6;
      sprite.visible = false;
      sprite.filters = [
        new PIXI.BlurFilter({ strength: 20, quality: 2, kernelSize: 5 }),
        (() => { const filter = new PIXI.ColorMatrixFilter(); filter.brightness(0.7, false); return filter; })(),
      ];
      root.addChild(sprite);
      stage.addChild(root);
      return { clip, root, fallback, sprite, sourceTexture: null, backgroundLayer: true };
    }

    function updateQuizBackgrounds(timeUs) {
      for (const runtime of quizRuntimes) {
        if (!runtime.backgroundLayer) continue;
        const { clip, root, fallback, sprite } = runtime;
        const visible = clip.visible !== false
          && timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs;
        root.visible = visible;
        if (!visible) continue;
        root.alpha = evaluateProperty(composition, clip, "opacity", timeUs, 1) * 0.6;
        root.position.set(
          composition.width / 2 + evaluateProperty(composition, clip, "position_x", timeUs, 0),
          composition.height / 2 + evaluateProperty(composition, clip, "position_y", timeUs, 0),
        );
        root.scale.set(
          evaluateProperty(composition, clip, "scale_x", timeUs, 1),
          evaluateProperty(composition, clip, "scale_y", timeUs, 1),
        );
        root.rotation = evaluateProperty(composition, clip, "rotation_degrees", timeUs, 0) * Math.PI / 180;
        const sourceClips = [
          ...composition.videoClips.map((item) => ({ ...item, sourceKind: "video" })),
          ...composition.imageClips.map((item) => ({ ...item, sourceKind: "image" })),
        ].filter((item) => item.visible !== false
          && item.trackIndex < clip.trackIndex
          && timeUs >= item.startUs
          && timeUs < item.startUs + item.durationUs)
          .sort((left, right) => right.trackIndex - left.trackIndex || right.startUs - left.startUs);
        let texture = null;
        for (const source of sourceClips) {
          texture = source.sourceKind === "video"
            ? videoRuntimes.get(source.id)?.texture || null
            : imageSprites.get(source.id)?.sprite?.texture || null;
          if (texture && !texture.destroyed && texture.width > 0 && texture.height > 0) break;
          texture = null;
        }
        runtime.sourceTexture = texture;
        if (!texture) {
          fallback.visible = true;
          sprite.visible = false;
          continue;
        }
        fallback.visible = false;
        sprite.texture = texture;
        const scale = Math.max(composition.width / texture.width, composition.height / texture.height);
        sprite.width = texture.width * scale;
        sprite.height = texture.height * scale;
        sprite.position.set(composition.width / 2, composition.height / 2);
        sprite.visible = true;
      }
    }

    function updateQuizzes(timeUs) {
      for (const runtime of quizRuntimes) {
        if (runtime.backgroundLayer) continue;
        const { clip, root, timing, scale, fitScale } = runtime;
        const localUs = timeUs - clip.startUs;
        const visible = clip.visible !== false && localUs >= 0 && localUs < clip.durationUs;
        root.visible = visible;
        if (!visible) continue;
        applyAnimatedTransform(root, clip, timeUs, composition.width / 2, composition.height / 2, fitScale, fitScale);
        const frame = Math.max(0, Math.min(timing.frameCount - 1, Math.round(Math.max(0, localUs / 1_000_000) * timing.fps)));
        const time = frame / timing.fps;
        const clamp = (value, minimum = 0, maximum = 1) => Math.min(maximum, Math.max(minimum, value));
        const ease = (value, start, end) => 1 - Math.pow(1 - clamp((value - start) / Math.max(0.001, end - start)), 3);
        const spring = (delay) => {
          const seconds = Math.max(0, frame - Math.round(timing.fps * delay)) / timing.fps;
          const stiffness = 145, mass = 0.8, damping = 15;
          const omega = Math.sqrt(stiffness / mass), zeta = damping / (2 * Math.sqrt(stiffness * mass));
          const damped = omega * Math.sqrt(Math.max(0.001, 1 - zeta * zeta));
          return clamp(1 - Math.exp(-zeta * omega * seconds) * (Math.cos(damped * seconds) + (zeta * omega / damped) * Math.sin(damped * seconds)), 0, 1.08);
        };
        const intro = ease(time, 0, 0.8), flagIn = ease(time, 0.55, 1.35);
        const options = ease(time, 1.35, timing.optionsEnd), reveal = ease(time, timing.revealStart, timing.revealEnd);
        const explanationIn = ease(time, timing.explanationStart, timing.explanationEnd);
        const ctaIn = ease(time, timing.ctaStart, timing.ctaEnd);
        const timerProgress = clamp((time - timing.timerStart) / Math.max(0.001, timing.revealStart - timing.timerStart));
        const count = Math.max(1, Math.min(3, 3 - Math.floor(timerProgress * 3)));
        const answerSpring = spring(timing.revealStart + 0.05);
        const optionsVisible = Math.max(options, reveal);
        const bottomVisible = Math.max(options, reveal, explanationIn, ctaIn);
        const revealShown = reveal > 0.05;
        runtime.header.alpha = intro;
        runtime.header.y = (1 - intro) * -18 * scale;
        runtime.question.alpha = intro;
        runtime.question.y = (1 - intro) * 28 * scale;
        runtime.clue.alpha = flagIn;
        runtime.clue.position.set(runtime.clueBaseX, runtime.clueBaseY + (1 - flagIn) * 24 * scale);
        runtime.clue.scale.set(0.96 + reveal * 0.04);
        runtime.revealOutline.alpha = reveal > 0.15 ? reveal : 0;
        runtime.instruction.alpha = Math.min(1, options * 1.4);
        runtime.grid.position.set((1 - intro) * 12 * scale, (1 - intro) * -12 * scale);
        runtime.timer.alpha = Math.max(options, 1 - reveal);
        runtime.timerFill.clear();
        const timerWidth = 928 * scale;
        const remainingWidth = timerWidth * (1 - timerProgress);
        const accent = runtime.clip.accentColor.replace("#", "");
        const secondary = runtime.clip.secondaryColor.replace("#", "");
        const from = [0, 2, 4].map((offset) => Number.parseInt(accent.slice(offset, offset + 2), 16));
        const to = [0, 2, 4].map((offset) => Number.parseInt(secondary.slice(offset, offset + 2), 16));
        const segments = 48;
        for (let segment = 0; segment < segments; segment += 1) {
          const x = timerWidth * segment / segments;
          const width = Math.min(timerWidth / segments + 0.5, remainingWidth - x);
          if (width <= 0) break;
          const mix = segment / (segments - 1);
          const rgb = from.map((channel, channelIndex) => Math.round(channel + (to[channelIndex] - channel) * mix));
          const color = (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
          runtime.timerFill.rect(runtime.timerX + x, runtime.timerY, width, 12 * scale)
            .fill({ color, alpha: 0.95 });
        }
        runtime.countdown.text = reveal > 0.05 ? "RÉPONSE" : String(count).padStart(2, "0");
        runtime.choiceCards.forEach((item, index) => {
          const delay = index * 0.1;
          const local = clamp((options - delay) / Math.max(0.01, 1 - delay));
          const isCorrect = index === runtime.correctIndex, revealed = reveal > 0.1;
          const wrong = revealed && !isCorrect;
          const correct = revealed && isCorrect;
          item.card.alpha = (wrong ? 0.52 : 1) * local;
          item.card.position.set(item.pivotX, item.pivotY + (1 - local) * (runtime.variant === "scanner-reveal" ? 42 : 26) * scale);
          item.card.scale.set(0.96 + local * 0.04);
          item.cardShadow.clear().roundRect(item.x, item.y + 9 * scale, item.width, item.height, 24 * scale)
            .fill({ color: "#000000", alpha: 0.28 });
          drawQuizCard(item.cardBackground, item.x, item.y, item.width, item.height,
            correct ? { color: "#48d597", alpha: 0.11 } : wrong ? { color: "#ff6f68", alpha: 0.04 } : "#101d2f",
            correct ? "#48d597" : wrong ? "#ff6f68" : "#f7fbff", correct ? 2.5 * scale : 2 * scale, 24 * scale);
          item.letterBack.clear().roundRect(item.x + 20 * scale, item.y + 24 * scale, 58 * scale, 58 * scale, 16 * scale)
            .fill(correct ? "#48d597" : wrong ? { color: "#ff6f68", alpha: 0.5 } : "#14263a");
          item.check.text = correct ? "✓" : "";
          item.check.style.fill = correct ? "#08111f" : "#f7fbff";
        });
        runtime.waitCard.visible = !revealShown;
        runtime.waitCard.alpha = bottomVisible * (revealShown ? 0 : 1);
        runtime.waitCard.y = (1 - bottomVisible) * 24 * scale;
        runtime.answerCard.visible = revealShown;
        runtime.answerCard.alpha = bottomVisible * (revealShown ? Math.max(reveal, explanationIn) : 0);
        runtime.answerCard.y = (1 - bottomVisible) * 24 * scale;
        drawQuizAnswerGlow(runtime);
        runtime.explanation.scale.set(0.97 + answerSpring * 0.03);
        runtime.cta.alpha = Math.max(ctaIn, reveal);
        runtime.ctaFill.clear().roundRect(runtime.ctaX, runtime.ctaY, runtime.ctaWidth * frame / Math.max(1, timing.frameCount - 1), 7 * scale, 4 * scale).fill(runtime.clip.accentColor);
        runtime.ctaLabel.alpha = Math.max(ctaIn, reveal);
      }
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
      const isGraphic = clip.isGraphic === true;
      const treatment = isGraphic
        ? null
        : composition.textAudio.treatments.find((item) => item.clipId === clip.id) || null;
      const maxWidth = composition.width * Math.max(0.2, Math.min(1, Number(treatment?.maxWidthPercent ?? 84) / 100));
      let plainTextNode = null;
      const shadow = treatment?.shadow;
      const style = isGraphic ? null : new PIXI.TextStyle({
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
      const linkedPassage = isGraphic
        ? null
        : composition.textAudio.passages.find((passage) => passage.linkedClipIds.includes(clip.id));
      let segments = [];
      let tokenCursor = 0;
      if (!isGraphic && linkedPassage?.tokens.length) {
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
      const textContent = new PIXI.Container();
      textContent.position.x = resolveTextBoxContentOffsetX(
        clip.boxStyle?.widthPercent,
        clip.alignment,
        composition.width,
      );
      content.addChild(textContent);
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
              textContent.addChild(prefixNode);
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
          textContent.addChild(tokenWrapper);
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
      } else if (!isGraphic) {
        const text = new PIXI.Text({ text: clip.text, style });
        text.anchor.set(clip.alignment === "left" ? 0 : clip.alignment === "right" ? 1 : 0.5, 0.5);
        textContent.addChild(text);
        plainTextNode = text;
      }

      const bounds = content.getLocalBounds();
      let procedural = null;
      const background = treatment?.background;
      const frame = treatment?.frame;
      const boxStyle = clip.boxStyle;
      if (background || frame || boxStyle) {
        const shape = new PIXI.Graphics();
        const paddingX = Number(boxStyle?.paddingXPx ?? background?.paddingXPx ?? frame?.paddingPx ?? (isGraphic ? 14 : 0));
        const paddingY = Number(boxStyle?.paddingYPx ?? background?.paddingYPx ?? frame?.paddingPx ?? (isGraphic ? 8 : 0));
        const explicitWidth = Number(boxStyle?.widthPercent);
        const explicitHeight = Number(boxStyle?.heightPercent);
        const width = Number.isFinite(explicitWidth) && explicitWidth > 0
          ? composition.width * explicitWidth / 100
          : bounds.width + paddingX * 2;
        const height = Number.isFinite(explicitHeight) && explicitHeight > 0
          ? composition.height * explicitHeight / 100
          : bounds.height + paddingY * 2;
        const x = Number.isFinite(explicitWidth) && explicitWidth > 0 ? -width / 2 : bounds.x - paddingX;
        const y = Number.isFinite(explicitHeight) && explicitHeight > 0 ? -height / 2 : bounds.y - paddingY;
        const radius = Number(boxStyle?.cornerRadiusPx ?? background?.radiusPx ?? frame?.radiusPx ?? 0);
        const flagPattern = boxStyle?.proceduralFlagPattern;
        const motionPattern = isMotionPattern(boxStyle?.proceduralPattern) ? boxStyle.proceduralPattern : null;
        const vectorRig = boxStyle?.vectorRig || null;
        if (flagPattern === "ghana") {
          shape.rect(x, y, width, height / 3).fill("#d64a51");
          shape.rect(x, y + height / 3, width, height / 3).fill("#f3c84b");
          shape.rect(x, y + height * 2 / 3, width, height / 3).fill("#3caa6d");
        } else if (flagPattern === "senegal") {
          shape.rect(x, y, width / 3, height).fill("#158447");
          shape.rect(x + width / 3, y, width / 3, height).fill("#f4d83d");
          shape.rect(x + width * 2 / 3, y, width / 3, height).fill("#d9474f");
        } else if (flagPattern === "nigeria") {
          shape.rect(x, y, width / 3, height).fill("#16834b");
          shape.rect(x + width / 3, y, width / 3, height).fill("#f7f7ef");
          shape.rect(x + width * 2 / 3, y, width / 3, height).fill("#16834b");
        } else if (motionPattern || vectorRig) {
          // Le motif procédural ou VectorRig peint lui-même son fond et sa bordure image par image.
        } else if (boxStyle?.backgroundColor || isGraphic) {
          shape.roundRect(x, y, width, height, radius).fill(boxStyle?.backgroundColor || clip.color);
        }
        if (background) shape.roundRect(x, y, width, height, radius).fill(background.colorHex);
        const borderColor = boxStyle?.borderColor || frame?.colorHex;
        const borderWidth = Number(boxStyle?.borderWidthPx ?? frame?.widthPx ?? 0);
        if (!motionPattern && !vectorRig && borderColor && borderWidth > 0) {
          shape.roundRect(x, y, width, height, radius).stroke({ color: borderColor, width: borderWidth });
        }
        if (flagPattern && flagPattern !== "nigeria") {
          const star = new PIXI.Graphics();
          const centerX = x + width / 2, centerY = y + height / 2;
          const outer = Math.min(width, height) * 0.18, inner = outer * 0.42;
          const points = [];
          for (let index = 0; index < 10; index += 1) {
            const radiusValue = index % 2 === 0 ? outer : inner;
            const angle = -Math.PI / 2 + index * Math.PI / 5;
            points.push(centerX + Math.cos(angle) * radiusValue, centerY + Math.sin(angle) * radiusValue);
          }
          star.poly(points).fill(flagPattern === "ghana" ? "#182033" : "#158447");
          content.addChildAt(star, 1);
        }
        if (frame) shape.roundRect(x, y, width, height, Number(frame.radiusPx || radius)).stroke({ color: frame.colorHex, width: Number(frame.widthPx || 1) });
        content.addChildAt(shape, 0);
        if (motionPattern || vectorRig) {
          const node = new PIXI.Graphics();
          content.addChildAt(node, 0);
          procedural = {
            pattern: motionPattern,
            vectorRig,
            node,
            box: { x, y, w: width, h: height, r: radius },
        ink: {
              accent: clip.color || "#ffffff",
              surface: boxStyle?.backgroundColor || "#0a0c10",
              border: boxStyle?.borderColor || clip.color || "#ffffff",
              width: Number(boxStyle?.borderWidthPx ?? 1.5),
          text: isGraphic ? "" : clip.text || "",
            },
          };
        }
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
        procedural,
        plainTextNode,
        originalText: clip.text,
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
              cleanupClipAux(loaded.sprite);
              stage.removeChild(loaded.sprite);
              loaded.sprite.destroy({ texture: false, textureSource: false });
              if (loaded.backgroundSprite) {
                stage.removeChild(loaded.backgroundSprite);
                loaded.backgroundSprite.destroy({ texture: false, textureSource: false });
              }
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

    function destroySequencerRuntime(instanceId) {
      const runtime = sequencerRuntimes.get(instanceId);
      if (!runtime) return;
      for (const [clipId, parent] of runtime.cellParents) {
        const record = imageSprites.get(clipId);
        if (record?.sprite) {
          try { parent.removeChild(record.sprite); } catch {}
        }
      }
      try {
        stage.removeChild(runtime.root);
        runtime.root.destroy({ children: true });
      } catch {}
      sequencerRuntimes.delete(instanceId);
    }

    function clearSequencerRuntimes() {
      for (const instanceId of [...sequencerRuntimes.keys()]) destroySequencerRuntime(instanceId);
    }

    function sequencerCellClipId(instanceId, role, slotId) {
      return "\u0000sequencer:" + encodeURIComponent(instanceId) + ":"
        + encodeURIComponent(role) + ":" + encodeURIComponent(slotId);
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
          return { sprite, backgroundSprite: null, texture };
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
      if (composition.canvasBackgroundModes[clip.id] === "blur" && !loaded.backgroundSprite) {
        const backgroundSprite = new PIXI.Sprite(loaded.texture);
        backgroundSprite.anchor.set(0.5, 0.5);
        backgroundSprite.visible = false;
        backgroundSprite.alpha = 0.6;
        backgroundSprite.zIndex = trackLayerZ(clip.trackIndex, 0);
        const blur = new PIXI.BlurFilter({ strength: 20, quality: 2, kernelSize: 5 });
        const brightness = new PIXI.ColorMatrixFilter();
        brightness.brightness(0.7, false);
        backgroundSprite.filters = [blur, brightness];
        stage.addChild(backgroundSprite);
        loaded.backgroundSprite = backgroundSprite;
      }
      record.backgroundSprite = loaded.backgroundSprite;
      loaded.sprite.zIndex = trackLayerZ(clip.trackIndex, 1);
      fitImage(loaded.sprite, loaded.texture, clip.id);
      if (loaded.backgroundSprite) {
        loaded.backgroundSprite.zIndex = trackLayerZ(clip.trackIndex, 0);
        fitImage(loaded.backgroundSprite, loaded.texture, clip.id, true);
      }
      return loaded;
    }

    function sequencerText(parent, value, x, y, fontSize, maxWidth, options = {}) {
      const node = new PIXI.Text({
        text: String(value ?? ""),
        style: new PIXI.TextStyle({
          fontFamily: "Arial, Helvetica, sans-serif",
          fontSize,
          fontWeight: String(options.weight || 700),
          fill: options.color || "#ffffff",
          align: options.align || "left",
          wordWrap: true,
          wordWrapWidth: Math.max(1, maxWidth),
          lineHeight: Math.round(fontSize * 1.08),
        }),
      });
      node.anchor.set(options.anchorX ?? 0, options.anchorY ?? 0);
      node.position.set(x, y);
      parent.addChild(node);
      return node;
    }

    function createSequencerRuntime(frame, loadedById) {
      const root = new PIXI.Container();
      root.zIndex = trackLayerZ(frame.trackIndex, 1.5);
      root.eventMode = "none";
      const cellParents = new Map();
      const clipIds = [];
      const width = composition.width;
      const height = composition.height;
      const shortSide = Math.min(width, height);
      if (frame.layout !== "full_bleed" && frame.layout !== "timeline_axis") {
        const backdrop = new PIXI.Graphics();
        backdrop.rect(0, 0, width, height).fill("#07111b");
        root.addChild(backdrop);
      }
      for (const cell of frame.cells) {
        const viewport = new PIXI.Container();
        viewport.position.set(cell.x, cell.y);
        const background = new PIXI.Graphics();
        if (cell.rounded) background.roundRect(0, 0, cell.width, cell.height, Math.min(18, shortSide * 0.018)).fill("#0b2030");
        else background.rect(0, 0, cell.width, cell.height).fill("#0b2030");
        viewport.addChild(background);

        const mask = new PIXI.Graphics();
        if (cell.rounded) mask.roundRect(0, 0, cell.width, cell.height, Math.min(18, shortSide * 0.018)).fill("#ffffff");
        else mask.rect(0, 0, cell.width, cell.height).fill("#ffffff");
        const content = new PIXI.Container();
        content.mask = mask;
        // Pixi v8 requires a mask to be on the display list before its masked content.
        viewport.addChild(mask, content);

        if (cell.assetId) {
          if (!cell.clipId) throw new Error("L’image du slot ne possède pas d’identifiant de rendu.");
          const loaded = loadedById.get(cell.clipId);
          if (!loaded?.sprite?.texture || loaded.sprite.texture.destroyed
            || !loaded.sprite.texture.width || !loaded.sprite.texture.height) {
            throw new Error(`L’image du slot ${cell.slotId} n’a pas fourni de texture utilisable.`);
          }
          const sprite = loaded.sprite;
          stage.removeChild(sprite);
          content.addChild(sprite);
          const scaleMethod = cell.cropMode === "cover" ? Math.max : Math.min;
          const scale = scaleMethod(cell.width / sprite.texture.width, cell.height / sprite.texture.height);
          sprite.scale.set(scale);
          sprite.position.set(cell.width / 2, cell.height / 2);
          sprite.visible = true;
          cellParents.set(cell.clipId, content);
          clipIds.push(cell.clipId);
        }

        if (cell.label) {
          const labelSize = Math.max(12, Math.min(16, shortSide * 0.018));
          const padX = Math.max(7, shortSide * 0.008);
          const padY = Math.max(3, shortSide * 0.004);
          const labelBg = new PIXI.Graphics();
          labelBg.roundRect(
            shortSide * 0.04,
            Math.max(0, cell.height - labelSize - 2 * padY - shortSide * 0.04),
            Math.min(cell.width * 0.72, Math.max(90, String(cell.label).length * labelSize * 0.65 + 2 * padX)),
            labelSize + 2 * padY,
            5,
          ).fill({ color: "#08111f", alpha: 0.82 });
          viewport.addChild(labelBg);
          sequencerText(
            viewport,
            cell.label,
            shortSide * 0.04 + padX,
            Math.max(0, cell.height - labelSize - padY - shortSide * 0.04),
            labelSize,
            cell.width * 0.66,
          );
        }
        root.addChild(viewport);
      }

      if (frame.layout === "annotated_card") {
        const card = frame.cells[0];
        const border = new PIXI.Graphics();
        border.roundRect(card.x, card.y, card.width, card.height, Math.min(18, shortSide * 0.018))
          .stroke({ color: frame.accentColor, width: Math.max(3, shortSide * 0.003) });
        root.addChild(border);
        if (frame.annotation) {
          const badgeX = card.x + card.width * 0.04;
          const badgeY = card.y + card.height * 0.04;
          const badgeWidth = Math.min(card.width * 0.6, Math.max(120, frame.annotation.length * shortSide * 0.014 + 24));
          const badgeHeight = Math.max(28, shortSide * 0.04);
          const badge = new PIXI.Graphics();
          badge.roundRect(badgeX, badgeY, badgeWidth, badgeHeight, badgeHeight / 2)
            .fill({ color: "#07111b", alpha: 0.9 });
          root.addChild(badge);
          sequencerText(root, frame.annotation, badgeX + 10, badgeY + badgeHeight * 0.16,
            Math.max(16, shortSide * 0.022), badgeWidth - 20, { weight: 800 });
        }
      }

      if (frame.layout === "timeline_axis") {
        const barX = width * 0.05;
        const barY = height * 0.94;
        const barWidth = width * 0.9;
        const barHeight = Math.max(8, shortSide * 0.012);
        const progressBar = new PIXI.Graphics();
        progressBar.roundRect(barX, barY, barWidth, barHeight, barHeight / 2)
          .fill({ color: "#08111f", alpha: 0.82 });
        progressBar.roundRect(barX + 1, barY + 1, Math.max(0, (barWidth - 2) * frame.progress), Math.max(1, barHeight - 2), barHeight / 2)
          .fill(frame.accentColor);
        root.addChild(progressBar);
        sequencerText(root, `${frame.position} / ${frame.total}`, width * 0.95, height * 0.88,
          Math.max(13, shortSide * 0.018), width * 0.35, { anchorX: 1, align: "right" });
      }

      stage.addChild(root);
      return { root, cellParents, clipIds, frameKey: frame.frameKey };
    }

    async function updateImages(timeUs) {
      const currentComposition = composition;
      const clips = currentComposition.imageClips
        .filter((clip) => clip.visible !== false
          && timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs)
        .sort((left, right) => right.trackIndex - left.trackIndex);

      const sequenceFrames = currentComposition.imageSequencers
        .map((sequencer) => projectImageSequencerFrame(
          sequencer, timeUs, currentComposition.width, currentComposition.height,
        ))
        .filter(Boolean);
      const sequenceClips = [];
      for (const frame of sequenceFrames) {
        for (const cell of frame.cells) {
          if (!cell.assetId) continue;
          if (!cell.url) throw new Error(`Le slot ${cell.slotId} ne possède pas d’URL d’image résolue.`);
          cell.clipId = sequencerCellClipId(frame.instanceId, cell.role, cell.slotId);
          sequenceClips.push({
            id: cell.clipId,
            assetId: cell.assetId,
            url: cell.url,
            startUs: frame.startUs,
            durationUs: frame.endUs - frame.startUs,
            trackIndex: frame.trackIndex,
            visible: true,
            sequencerCell: cell,
          });
        }
      }
      const framesById = new Map(sequenceFrames.map((frame) => [frame.instanceId, frame]));
      for (const [instanceId, runtime] of sequencerRuntimes) {
        const nextFrame = framesById.get(instanceId);
        if (!nextFrame || nextFrame.frameKey !== runtime.frameKey) destroySequencerRuntime(instanceId);
      }
      const keepIds = new Set([...clips.map((clip) => clip.id), ...sequenceClips.map((clip) => clip.id)]);
      clearImages(keepIds);
      const [loaded, loadedSequences] = await Promise.all([
        Promise.all(clips.map((clip) => loadImage(clip))),
        Promise.all(sequenceClips.map((clip) => loadImage(clip))),
      ]);
      if (composition !== currentComposition || disposed) return;
      for (let index = 0; index < loaded.length; index += 1) {
        const { sprite, backgroundSprite } = loaded[index];
        const clip = clips[index];
        sprite.visible = true;
        if (backgroundSprite) {
          backgroundSprite.visible = currentComposition.canvasBackgroundModes[clip.id] === "blur";
          backgroundSprite.alpha = 0.6;
        }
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
      const loadedById = new Map(sequenceClips.map((clip, index) => [clip.id, loadedSequences[index]]));
      for (const frame of sequenceFrames) {
        if (sequencerRuntimes.has(frame.instanceId)) continue;
        sequencerRuntimes.set(frame.instanceId, createSequencerRuntime(frame, loadedById));
      }
      stage.sortChildren();
    }

    function setComposition(source, timeUs = lastTimeUs, renderOptions = {}) {
      const nextComposition = normalizeComposition(source, renderOptions);
      for (const sequencer of nextComposition.imageSequencers) {
        for (const slot of sequencer.slots) {
          if (slot.assetId !== null && !slot.url.trim()) {
            throw new Error(`Le slot ${slot.id} du séquenceur ${sequencer.id} ne possède pas d’URL d’image résolue.`);
          }
        }
      }
      if (!Number.isInteger(nextComposition.width) || !Number.isInteger(nextComposition.height)
        || nextComposition.width < 1 || nextComposition.height < 1) {
        throw new Error("La résolution du montage est invalide.");
      }
      if (nextComposition.quizClips.length
        && !isQuizSupportedFormat(nextComposition.width, nextComposition.height)) {
        throw new Error(quizPortraitFormatError());
      }
      const outputWidth = renderOptions.width ?? nextComposition.width;
      const outputHeight = renderOptions.height ?? nextComposition.height;
      const expectedScale = Math.min(outputWidth / nextComposition.width, outputHeight / nextComposition.height);
      const outputScale = renderOptions.scale ?? expectedScale;
      if (!Number.isSafeInteger(outputWidth) || !Number.isSafeInteger(outputHeight)
        || outputWidth < 1 || outputHeight < 1
        || outputWidth > nextComposition.width || outputHeight > nextComposition.height
        || !Number.isFinite(outputScale) || outputScale <= 0 || outputScale > 1
        || Math.abs(outputScale - expectedScale) > 0.000001) {
        throw new Error("La résolution réduite du rendu est invalide.");
      }
      previewGeneration += 1;
      previewShouldPlay = false;
      pendingPreview = null;
      const nextTimeUs = Math.max(0, Math.min(nextComposition.durationUs, Number(timeUs) || 0));
      clearSequencerRuntimes();
      composition = nextComposition;
      creativeMotion?.reset();
      syncVideoRuntimes(composition.videoClips);
      for (const runtime of videoRuntimes.values()) {
        runtime.video.pause();
        if (runtime.sprite) runtime.sprite.visible = false;
        if (runtime.backgroundSprite) runtime.backgroundSprite.visible = false;
      }
      const imageKeepIds = new Set(composition.imageClips
        .filter((clip) => clip.visible !== false
          && nextTimeUs >= clip.startUs && nextTimeUs < clip.startUs + clip.durationUs)
        .map((clip) => clip.id));
      for (const sequencer of composition.imageSequencers) {
        const frame = projectImageSequencerFrame(
          sequencer, nextTimeUs, composition.width, composition.height,
        );
        if (!frame) continue;
        for (const cell of frame.cells) {
          if (!cell.assetId) continue;
          imageKeepIds.add(sequencerCellClipId(frame.instanceId, cell.role, cell.slotId));
        }
      }
      clearImages(imageKeepIds);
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
      clearQuizRuntimes();
      textSprites = composition.nativeOverlaysRenderedNatively
        ? []
        : [
            ...composition.textClips,
            ...composition.graphicClips.map((clip) => ({
              ...clip,
              text: "",
              fontSizePx: 0,
              alignment: "center",
              bold: false,
            })),
          ].map(buildTextRuntime);
      quizRuntimes = composition.nativeOverlaysRenderedNatively
        ? []
        : composition.quizClips.flatMap((clip) => composition.canvasBackgroundModes[clip.id] === "blur"
          ? [buildQuizBackgroundRuntime(clip), buildQuizRuntime(clip)]
          : [buildQuizRuntime(clip)]).filter(Boolean);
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
      if (runtime.texture) {
        fitVideo(runtime);
        return runtime;
      }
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
        clip.visualVariations,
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

    function updateProceduralMotion(runtime, clip, timeUs) {
      const { procedural, plainTextNode } = runtime;
      const elapsed = Math.max(0, timeUs - clip.startUs);
      const duration = Math.max(1, clip.durationUs);
      const progress = Math.min(1, Math.max(0, elapsed / duration));
      const introProgress = Math.min(1, Math.max(0, elapsed / Math.max(duration * 0.45, 400000)));
      procedural.node.clear();
      if (procedural.vectorRig) {
        paintVectorRig(procedural.node, procedural.vectorRig, procedural.box, procedural.ink, progress, introProgress);
      } else if (procedural.pattern) {
        paintMotionPrimitive(
          procedural.node,
          procedural.pattern,
          procedural.box,
          procedural.ink,
          progress,
          introProgress,
        );
      }
      if (!plainTextNode) return;
      if (procedural.pattern === "angled_neon_badge") plainTextNode.rotation = MOTION_BADGE_TILT_RADIANS;
      const animated = procedural.pattern ? motionAnimatedText(procedural.pattern, procedural.ink.text, introProgress) : null;
      if (animated !== null) plainTextNode.text = animated;
    }

    function updateText(timeUs) {
      const activeClips = textSprites.filter((r) => {
        const { clip } = r;
        return clip.visible !== false && (Boolean(clip.text) || Boolean(clip.boxStyle))
          && timeUs >= clip.startUs && timeUs < clip.startUs + clip.durationUs;
      });

      const visibleRuntimes = resolveVisibleTextClips(activeClips);

      for (const runtime of textSprites) {
        const { clip, wrapper, baseX, baseY, blockMask, blockBounds, tokenNodes } = runtime;
        const visible = visibleRuntimes.has(runtime);
        wrapper.visible = visible;
        if (!visible) {
          syncClipAuxOverlays(wrapper);
          continue;
        }
        applyClipEffects(PIXI, wrapper, clip, composition);
        applyAnimatedTransform(wrapper, clip, timeUs, baseX, baseY, 1, 1);
        const block = textAnimationValues(clip, timeUs, [{ kind: "block", id: null }]);
        wrapper.position.x += block.position_x;
        wrapper.position.y += block.position_y;
        wrapper.scale.x *= block.scale_x;
        wrapper.scale.y *= block.scale_y;
        wrapper.rotation += block.rotation_degrees * Math.PI / 180;
        wrapper.alpha *= block.opacity;
        applyRevealMask(runtime.content, blockMask, blockBounds, block.reveal_progress);
        if (runtime.procedural) updateProceduralMotion(runtime, clip, timeUs);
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
      await updateQuizClues(timeUs);
      const activeVideos = activeVideoClips(timeUs);
      updateText(timeUs);
      updateQuizzes(timeUs);
      for (const clip of activeVideos) {
        const runtime = videoRuntimes.get(clip.id);
        if (!runtime?.sprite) continue;
        runtime.sprite.visible = clip.visible !== false;
        runtime.sprite.zIndex = trackLayerZ(clip.trackIndex, 1);
        updateVideoTransform(runtime, clip, timeUs);
        if (runtime.backgroundSprite) {
          runtime.backgroundSprite.zIndex = trackLayerZ(clip.trackIndex, 0);
        }
        if (runtime.video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
          runtime.texture.source.update();
        }
      }
      updateQuizBackgrounds(timeUs);
      updateCanvasColorBackgrounds(timeUs);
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
          runtime.sprite.zIndex = trackLayerZ(clip.trackIndex, 1);
        }
        if (runtime.backgroundSprite) {
          runtime.backgroundSprite.zIndex = trackLayerZ(clip.trackIndex, 0);
        }
      }
      await updateImages(lastTimeUs);
      await updateQuizClues(lastTimeUs);
      for (const { clip, runtime } of loaded) updateVideoTransform(runtime, clip, lastTimeUs);
      updateQuizBackgrounds(lastTimeUs);
      updateText(lastTimeUs);
      updateQuizzes(lastTimeUs);
      updateCanvasColorBackgrounds(lastTimeUs);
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
        clearQuizRuntimes();
        clearSequencerRuntimes();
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
      throw new Error("VideoEncoder WebCodecs n’est pas disponible dans CanvasRenderer CEF windowless.");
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
      throw new Error("CanvasRenderer CEF windowless n’a pas pu vérifier son encodeur H.264 Annex B.", { cause: error });
    }
    if (!supported.supported || supported.config?.codec !== config.codec
      || supported.config?.width !== width || supported.config?.height !== height
      || supported.config?.avc?.format !== "annexb") {
      throw new Error(`CanvasRenderer CEF windowless ne peut pas encoder ${width} × ${height} à ${fps} i/s en H.264 Baseline Annex B (${config.codec}).`);
    }
    return supported.config;
  }

  async function encodeComposition(renderer, source, uploadUrl, options) {
    if (!renderer || typeof VideoEncoder === "undefined" || typeof VideoFrame === "undefined") {
      throw new Error("VideoEncoder H.264 et VideoFrame WebCodecs doivent être disponibles dans CanvasRenderer CEF windowless.");
    }
    const composition = normalizeComposition(source);
    if (composition.quizClips.length
      && !isQuizSupportedFormat(composition.width, composition.height)) {
      throw new Error(quizPortraitFormatError());
    }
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
    resolveQuizLayout,
    resolveQuizAnswerGlowBounds,
    drawQuizAnswerGlow,
    resolveTextBoxContentOffsetX,
    resolveStageWorldAndLights: function (composition, frame) {
      const world = composition && composition.stage_world ? composition.stage_world : null;
      const lights = composition && Array.isArray(composition.stage_lights) ? composition.stage_lights : [];
      const defaults = {
        doc_old_paper: { background_hex: "#efe6d5", gradient_hex: "#dfd2b8", vignette: 0.35 },
        tech_neon: { background_hex: "#090e1a", gradient_hex: "#111b33", vignette: 0.28 },
      };
      return { world: world || (world && defaults[world.world_id]) || null, lights, frame: frame || 0 };
    },
  };
})(window);
