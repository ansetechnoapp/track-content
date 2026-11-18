(function (global) {
  "use strict";

  const MAX_ACTIVE_MOTION_ELEMENTS = 128;
  const MAX_ACTIVE_RENDER_NODES = 1024;
  const MAX_DEPTH_TEXT_LAYERS = 8;

  const own = (value, snake, camel, fallback) => {
    if (value?.[snake] !== undefined) return value[snake];
    if (value?.[camel] !== undefined) return value[camel];
    return fallback;
  };

  function colorValue(value, fallback = "#ffffff") {
    const color = String(value || fallback);
    return /^#[0-9a-f]{6}$/iu.test(color) ? color : fallback;
  }

  function limitsForProfile(profile) {
    const limits = {
      light: { profile: "light", maxActiveElements: 24, maxRenderNodes: 192, maxDepthTextLayers: 2 },
      balanced: { profile: "balanced", maxActiveElements: 64, maxRenderNodes: 512, maxDepthTextLayers: 4 },
      cinematic: {
        profile: "cinematic",
        maxActiveElements: MAX_ACTIVE_MOTION_ELEMENTS,
        maxRenderNodes: MAX_ACTIVE_RENDER_NODES,
        maxDepthTextLayers: MAX_DEPTH_TEXT_LAYERS,
      },
    }[String(profile || "balanced")];
    if (!limits) throw new Error("Le profil de coût du rendu motion est inconnu.");
    return limits;
  }

  function renderNodesForElement(element, limits = limitsForProfile("cinematic")) {
    const style = element?.style || {};
    const kind = style.kind || "accent";
    const requestedDepthLayers = Math.max(1, Math.min(
      MAX_DEPTH_TEXT_LAYERS,
      Math.ceil(Number(style.depth_px || style.depthPx || 0)),
    ));
    if (kind === "depth_text" && requestedDepthLayers > limits.maxDepthTextLayers) {
      throw new Error(`Le profil ${limits.profile} limite la profondeur typographique à ${limits.maxDepthTextLayers} couches; cet élément en demande ${requestedDepthLayers}.`);
    }
    const specific = kind === "badge" ? 1
      : kind === "checklist" ? (style.items || []).length * 3
        : kind === "depth_text" ? Math.min(limits.maxDepthTextLayers, requestedDepthLayers) + 1
          : 0;
    return 3 + specific;
  }

  function activeMotionRenderNodes(elements, limits = limitsForProfile("cinematic")) {
    if (elements.length > limits.maxActiveElements) {
      throw new Error(`Le profil ${limits.profile} limite le rendu motion à ${limits.maxActiveElements} éléments visibles simultanément.`);
    }
    const nodes = elements.reduce((total, element) => total + renderNodesForElement(element, limits), 0);
    if (nodes > limits.maxRenderNodes) {
      throw new Error(`Les éléments motion actifs dépassent le budget de ${limits.maxRenderNodes} objets PixiJS du profil ${limits.profile}.`);
    }
    return nodes;
  }

  function intervalFor(element, composition) {
    const anchor = element.anchor || {};
    const kind = anchor.kind || "clip";
    let startUs = null;
    let endUs = null;
    let target = null;
    let targetKind = "visual";

    if (kind === "clip") {
      const id = own(anchor, "clip_id", "clipId", "");
      target = [...(composition.videoClips || []), ...(composition.imageClips || []), ...(composition.textClips || []), ...(composition.quizClips || [])]
        .find((clip) => clip.id === id) || null;
      if (!target) {
        target = (composition.audioClips || []).find((clip) => clip.id === id) || null;
        if (target) targetKind = "audio";
      }
      if (target) {
        startUs = target.startUs;
        endUs = target.startUs + target.durationUs;
      }
    } else if (kind === "passage") {
      const id = own(anchor, "passage_id", "passageId", "");
      target = composition.textAudio.passages.find((passage) => passage.id === id) || null;
      if (target) {
        startUs = target.startUs;
        endUs = target.endUs;
      }
    } else if (kind === "token") {
      const id = own(anchor, "token_id", "tokenId", "");
      for (const passage of composition.textAudio.passages) {
        const token = passage.tokens.find((item) => item.id === id);
        if (token) {
          target = { passage, token };
          startUs = token.startUs;
          endUs = token.endUs;
          break;
        }
      }
    } else if (kind === "time") {
      startUs = Number(own(anchor, "start_us", "startUs", NaN));
      endUs = Number(own(anchor, "end_us", "endUs", NaN));
    }

    if (!Number.isFinite(startUs) || !Number.isFinite(endUs) || endUs <= startUs) return null;
    const offsetUs = Number(own(anchor, "offset_us", "offsetUs", 0)) || 0;
    return {
      startUs: startUs + offsetUs,
      endUs: endUs + offsetUs,
      kind,
      target,
      targetKind,
    };
  }

  function ease(kind, progress) {
    const t = Math.max(0, Math.min(1, progress));
    if (kind === "hold") return 0;
    if (kind === "cubic_bezier") return 1 - (1 - t) ** 3;
    return t;
  }

  function animatedValues(keyGroups, localTimeUs, fpsNum, fpsDen) {
    const result = {
      position_x: 0,
      position_y: 0,
      scale_x: 1,
      scale_y: 1,
      rotation_degrees: 0,
      opacity: 1,
      reveal_progress: 1,
    };
    const frame = Math.max(0, localTimeUs) * fpsNum / (1_000_000 * fpsDen);
    for (const [property, keys] of keyGroups) {
      if (!(property in result)) continue;
      if (frame <= Number(keys[0].frame)) {
        result[property] = Number(keys[0].value);
        continue;
      }
      const last = keys[keys.length - 1];
      if (frame >= Number(last.frame)) {
        result[property] = Number(last.value);
        continue;
      }
      for (let index = 0; index < keys.length - 1; index += 1) {
        const left = keys[index], right = keys[index + 1];
        const rightFrame = Number(right.frame);
        if (frame >= rightFrame) continue;
        const span = Math.max(1, rightFrame - Number(left.frame));
        const progress = (frame - Number(left.frame)) / span;
        const value = Number(left.value) + (Number(right.value) - Number(left.value))
          * ease(String(left.interpolation || "linear"), progress);
        result[property] = Number.isFinite(value) ? value : result[property];
        break;
      }
    }
    result.opacity = Math.max(0, Math.min(1, Number(result.opacity)));
    result.reveal_progress = Math.max(0, Math.min(1, Number(result.reveal_progress)));
    return result;
  }

  function toCompositionBounds(displayObject, stage) {
    if (!displayObject || displayObject.destroyed) return null;
    const bounds = displayObject.getBounds?.();
    if (!bounds || !Number.isFinite(bounds.x) || !Number.isFinite(bounds.y)
      || bounds.width <= 0 || bounds.height <= 0) return null;
    const corners = [
      stage.toLocal({ x: bounds.x, y: bounds.y }),
      stage.toLocal({ x: bounds.right, y: bounds.y }),
      stage.toLocal({ x: bounds.x, y: bounds.bottom }),
      stage.toLocal({ x: bounds.right, y: bounds.bottom }),
    ];
    const xs = corners.map((point) => point.x);
    const ys = corners.map((point) => point.y);
    const left = Math.min(...xs), top = Math.min(...ys);
    const right = Math.max(...xs), bottom = Math.max(...ys);
    return right > left && bottom > top
      ? { x: left, y: top, width: right - left, height: bottom - top }
      : null;
  }

  function create(PIXI, stage, getComposition, getTextRuntimes, videoRuntimes, imageSprites) {
    const runtimes = new Map();
    let sequence = 0;

    function targetBounds(interval) {
      if (!interval?.target) return null;
      const { kind, target } = interval;
      const composition = getComposition();
      if (composition?.nativeOverlaysRenderedNatively) {
        const targetTextClipId = kind === "token"
          ? target.passage.linkedClipIds?.[0]
          : kind === "passage" ? target.linkedClipIds?.[0]
            : target.id;
        const textClip = composition.textClips.find((clip) => clip.id === targetTextClipId);
        if (textClip) {
          return {
            x: composition.width * Number(textClip.xPercent ?? 50) / 100,
            y: composition.height * Number(textClip.yPercent ?? 50) / 100,
            width: 1,
            height: 1,
          };
        }
        if (target.id && (composition.quizClips || []).some((clip) => clip.id === target.id)) {
          const width = composition.height * 9 / 16;
          return {
            x: (composition.width - width) / 2,
            y: 0,
            width,
            height: composition.height,
          };
        }
      }
      let displayObject = null;
      if (kind === "token") {
        const textRuntime = getTextRuntimes().find((item) => item.clip.id === target.passage.linkedClipIds
          .find((clipId) => item.clip.id === clipId));
        displayObject = textRuntime?.tokenNodes.get(target.token.id)?.wrapper || null;
      } else if (kind === "passage") {
        const textRuntime = getTextRuntimes().find((item) => item.clip.id === target.linkedClipIds
          .find((clipId) => item.clip.id === clipId));
        displayObject = textRuntime?.wrapper || null;
      } else if (target.id) {
        const textRuntime = getTextRuntimes().find((item) => item.clip.id === target.id);
        if (textRuntime) displayObject = textRuntime.wrapper;
        if (!displayObject) displayObject = videoRuntimes.get(target.id)?.sprite || null;
        if (!displayObject) displayObject = imageSprites.get(target.id)?.sprite || null;
      }
      return toCompositionBounds(displayObject, stage);
    }

    function createRuntime(element, limits) {
      const style = element.style || {};
      const kind = style.kind || "accent";
      const root = new PIXI.Container();
      root.zIndex = 500_000 + sequence++;
      root.eventMode = "none";
      stage.addChild(root);
      const graphics = new PIXI.Graphics();
      const content = new PIXI.Container();
      root.addChild(graphics, content);
      const keyGroups = new Map();
      for (const key of element.keys || []) {
        const property = String(key.property || "");
        if (!keyGroups.has(property)) keyGroups.set(property, []);
        keyGroups.get(property).push(key);
      }
      for (const keys of keyGroups.values()) keys.sort((left, right) => Number(left.frame) - Number(right.frame));
      const runtime = { element, kind, style, root, graphics, content, textRows: [], keyGroups, costProfile: limits.profile };

      if (kind === "badge") {
        const text = new PIXI.Text({
          text: String(style.text || ""),
          style: new PIXI.TextStyle({
            fontFamily: "Arial, sans-serif",
            fontSize: Number(style.font_size_px || style.fontSizePx || 32),
            fontWeight: "700",
            fill: colorValue(style.text_color_hex || style.textColorHex),
            align: "center",
          }),
        });
        text.anchor.set(0.5, 0.5);
        content.addChild(text);
        runtime.badgeText = text;
      } else if (kind === "checklist") {
        const fontSize = Number(style.font_size_px || style.fontSizePx || 30);
        const marker = style.marker || "check";
        for (const [index, item] of (style.items || []).entries()) {
          const row = new PIXI.Container();
          const glyph = marker === "number" ? `${index + 1}.` : marker === "dot" ? "•" : (item.done === false ? "○" : "✓");
          const markerText = new PIXI.Text({
            text: glyph,
            style: new PIXI.TextStyle({ fontFamily: "Arial, sans-serif", fontSize, fontWeight: "700", fill: "#79d45b" }),
          });
          const labelText = new PIXI.Text({
            text: String(item.text || ""),
            style: new PIXI.TextStyle({ fontFamily: "Arial, sans-serif", fontSize, fill: colorValue(style.text_color_hex || style.textColorHex) }),
          });
          labelText.position.set(fontSize * 1.35, 0);
          row.addChild(markerText, labelText);
          row.position.y = index * (fontSize * 1.35 + Number(style.row_gap_px || style.rowGapPx || 4));
          content.addChild(row);
          runtime.textRows.push(row);
        }
      } else if (kind === "depth_text") {
        const depth = Math.max(0, Math.min(256, Number(style.depth_px || style.depthPx || 0)));
        const layers = Math.max(1, Math.min(limits.maxDepthTextLayers, Math.ceil(depth)));
        const textStyle = new PIXI.TextStyle({
          fontFamily: "Arial Black, Arial, sans-serif",
          fontSize: Number(style.font_size_px || style.fontSizePx || 56),
          fontWeight: "900",
          fill: colorValue(style.color_hex || style.color),
          align: "center",
        });
        const extrusion = colorValue(style.extrusion_color_hex || style.extrusionColorHex, "#223044");
        for (let index = layers; index > 0; index -= 1) {
          const side = new PIXI.Text({ text: String(style.text || ""), style: new PIXI.TextStyle({
            fontFamily: "Arial Black, Arial, sans-serif",
            fontSize: Number(style.font_size_px || style.fontSizePx || 56),
            fontWeight: "900",
            fill: extrusion,
            align: "center",
          }) });
          side.anchor.set(0.5, 0.5);
          side.position.set(index * depth / layers * 0.45, index * depth / layers * 0.72);
          content.addChild(side);
        }
        const front = new PIXI.Text({ text: String(style.text || ""), style: textStyle });
        front.anchor.set(0.5, 0.5);
        content.addChild(front);
        runtime.depthText = front;
      }
      return runtime;
    }

    function removeRuntime(runtime) {
      stage.removeChild(runtime.root);
      runtime.root.destroy({ children: true });
    }

    function draw(runtime, timeUs, interval, composition) {
      const { element, kind, style, root, graphics, content } = runtime;
      const bounds = targetBounds(interval);
      const centerX = bounds ? bounds.x + bounds.width / 2
        : interval.targetKind === "audio" ? composition.width / 2
          : composition.width * Number(element.xPercent ?? 50) / 100;
      const centerY = bounds ? bounds.y + bounds.height / 2
        : interval.targetKind === "audio" ? composition.height / 2
          : composition.height * Number(element.yPercent ?? 50) / 100;
      const animated = animatedValues(runtime.keyGroups, timeUs - interval.startUs, composition.fpsNum, composition.fpsDen);
      root.position.set(centerX + animated.position_x, centerY + animated.position_y);
      root.scale.set(animated.scale_x, animated.scale_y * Math.max(0.12, Math.abs(Math.cos(Number(style.rotation_x_deg || style.rotationXDeg || 0) * Math.PI / 180))));
      root.rotation = animated.rotation_degrees * Math.PI / 180;
      root.alpha = animated.opacity;
      if (root.skew && kind === "depth_text") {
        root.skew.set(
          Math.tan(Number(style.rotation_y_deg || style.rotationYDeg || 0) * Math.PI / 180) * 0.18,
          Math.tan(Number(style.rotation_x_deg || style.rotationXDeg || 0) * Math.PI / 180) * -0.12,
        );
      }
      const reveal = animated.reveal_progress;
      if (kind === "frame") {
        const width = bounds ? bounds.width + Number(style.padding_px || style.paddingPx || 0) * 2 : composition.width * 0.68;
        const height = bounds ? bounds.height + Number(style.padding_px || style.paddingPx || 0) * 2 : composition.height * 0.2;
        graphics.clear();
        const fill = style.fill_color_hex || style.fillColorHex;
        if (fill) graphics.roundRect(-width / 2, -height / 2, width, height, Number(style.radius_px || style.radiusPx || 0)).fill({ color: colorValue(fill), alpha: 0.14 * reveal });
        graphics.roundRect(-width / 2, -height / 2, width, height, Number(style.radius_px || style.radiusPx || 0))
          .stroke({ color: colorValue(style.color_hex || style.colorHex), width: Number(style.width_px || style.widthPx || 2), alpha: reveal });
      } else if (kind === "badge") {
        const text = runtime.badgeText;
        const padding = Number(style.padding_px || style.paddingPx || 12);
        const width = text.width + padding * 2;
        const height = text.height + padding * 1.2;
        const corner = style.corner || "top_right";
        const alignX = corner.endsWith("left") ? -1 : 1;
        const alignY = corner.startsWith("top") ? -1 : 1;
        const target = bounds || { x: 0, y: 0, width: composition.width, height: composition.height };
        root.position.set(
          (alignX < 0 ? target.x + width / 2 + 18 : target.x + target.width - width / 2 - 18) + animated.position_x,
          (alignY < 0 ? target.y + height / 2 + 18 : target.y + target.height - height / 2 - 18) + animated.position_y,
        );
        graphics.clear().roundRect(-width / 2, -height / 2, width, height, Number(style.radius_px || style.radiusPx || 14))
          .fill(colorValue(style.color_hex || style.colorHex));
        text.alpha = reveal;
      } else if (kind === "checklist") {
        const rowCount = runtime.textRows.length;
        const visibleRows = Math.max(0, Math.ceil(rowCount * reveal));
        runtime.textRows.forEach((row, index) => { row.visible = index < visibleRows; });
      } else if (kind === "accent") {
        const width = composition.width * Number(style.length_percent || style.lengthPercent || 20) / 100;
        const thickness = Number(style.thickness_px || style.thicknessPx || 4);
        const color = colorValue(style.color_hex || style.colorHex);
        const shape = style.shape || "line";
        graphics.clear();
        if (shape === "circle") graphics.circle(0, 0, width / 2).stroke({ color, width: thickness, alpha: reveal });
        else if (shape === "highlight") graphics.roundRect(-width / 2, -thickness * 1.5, width, thickness * 3, thickness)
          .fill({ color, alpha: 0.22 * reveal });
        else if (shape === "bracket") {
          const half = width / 2, height = Math.max(thickness * 4, bounds?.height * 0.6 || thickness * 5);
          const corner = Math.min(width, height) * 0.18;
          graphics.moveTo(-half + corner, -height / 2).lineTo(-half, -height / 2).lineTo(-half, -height / 2 + corner)
            .moveTo(half - corner, -height / 2).lineTo(half, -height / 2).lineTo(half, -height / 2 + corner)
            .moveTo(-half, height / 2 - corner).lineTo(-half, height / 2).lineTo(-half + corner, height / 2)
            .moveTo(half, height / 2 - corner).lineTo(half, height / 2).lineTo(half - corner, height / 2)
            .stroke({ color, width: thickness, alpha: reveal });
        } else graphics.moveTo(-width / 2, 0).lineTo(-width / 2 + width * reveal, 0).stroke({ color, width: thickness });
      } else if (kind === "depth_text") {
        content.alpha = reveal;
      }
    }

    function update(timeUs) {
      const composition = getComposition();
      if (!composition) return;
      const creative = composition.textAudio?.creative || {};
      const limits = limitsForProfile(creative.cost_profile ?? creative.costProfile ?? "balanced");
      const desired = new Map();
      for (const element of composition.textAudio.motionElements || []) {
        const interval = intervalFor(element, composition);
        if (!interval || timeUs < interval.startUs || timeUs >= interval.endUs) continue;
        desired.set(element.elementId, { element, interval });
      }
      activeMotionRenderNodes([...desired.values()].map(({ element }) => element), limits);
      for (const [id, runtime] of runtimes) {
        if (desired.has(id)) continue;
        runtimes.delete(id);
        removeRuntime(runtime);
      }
      for (const [id, entry] of desired) {
        let runtime = runtimes.get(id);
        if (!runtime || runtime.element !== entry.element || runtime.costProfile !== limits.profile) {
          if (runtime) removeRuntime(runtime);
          runtime = createRuntime(entry.element, limits);
          runtimes.set(id, runtime);
        }
        draw(runtime, timeUs, entry.interval, composition);
      }
      stage.sortChildren();
    }

    return {
      update,
      reset() {
        for (const runtime of runtimes.values()) removeRuntime(runtime);
        runtimes.clear();
      },
      destroy() { this.reset(); },
    };
  }

  global.StudioCreativeMotion = {
    create,
    intervalFor,
    activeMotionRenderNodes,
    limitsForProfile,
    renderNodesForElement,
  };
})(globalThis);
