function escapeHtml(value) {
  return String(value).replace(/[&<>"']/gu, (character) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;",
  })[character]);
}

function color(value, label) {
  const result = String(value || "");
  if (!/^#[0-9a-f]{6}$/iu.test(result)) throw new Error(label + " doit être une couleur hexadécimale.");
  return result;
}

function number(value, min, max, label) {
  const result = Number(value);
  if (!Number.isFinite(result) || result < min || result > max) throw new Error(label + " est hors limites.");
  return Number(result.toFixed(3));
}

function seconds(microseconds) {
  return Number((microseconds / 1_000_000).toFixed(6));
}

function collectKeys(layer, fps) {
  const keys = [];
  for (const key of layer.keyframes || []) {
    keys.push({ property: String(key.property), frame: Number(key.frame), value: Number(key.value), interpolation: key.interpolation || { kind: "linear" } });
  }
  for (const animation of layer.animations || []) {
    for (const key of animation.keys || []) {
      keys.push({ property: String(key.property), frame: Number(key.frame), value: Number(key.value), interpolation: key.interpolation || "linear" });
    }
    if ((animation.keys || []).length || !animation.recipe) continue;
    if (["word_reveal", "word_emphasis", "group_reveal"].includes(String(animation.recipe))) continue;
    const lastFrame = Math.max(1, Math.min(Math.round(fps * 0.45), Math.floor((layer.endUs - layer.startUs) * fps / 1_000_000) - 1));
    const recipe = String(animation.recipe);
    const add = (property, frame, value) => keys.push({ property, frame, value, interpolation: "linear" });
    if (["fade", "group_reveal", "word_reveal", "frame_reveal"].includes(recipe)) {
      add("opacity", 0, 0);
      add("opacity", lastFrame, 1);
    } else if (recipe === "slide") {
      add("opacity", 0, 0);
      add("opacity", lastFrame, 1);
      add("position_y", 0, 28);
      add("position_y", lastFrame, 0);
    } else if (recipe === "word_emphasis") {
      add("scale_x", 0, 0.94);
      add("scale_y", 0, 0.94);
      add("scale_x", lastFrame, 1);
      add("scale_y", lastFrame, 1);
    }
  }
  const grouped = new Map();
  for (const key of keys) {
    const property = key.property === "reveal_progress" ? "opacity" : key.property;
    if (!new Set(["position_x", "position_y", "scale_x", "scale_y", "rotation_degrees", "opacity"]).has(property)
      || !Number.isSafeInteger(key.frame) || key.frame < 0 || !Number.isFinite(key.value)) {
      throw new Error("Une propriété d’image clé n’est pas prise en charge par HyperFrames.");
    }
    const entries = grouped.get(property) || [];
    entries.push({ frame: key.frame, value: key.value, interpolation: key.interpolation });
    grouped.set(property, entries);
  }
  for (const entries of grouped.values()) entries.sort((left, right) => left.frame - right.frame);
  return Object.fromEntries(grouped);
}

function textStyle(layer, zIndex) {
  const treatment = layer.treatment || {};
  const styles = [
    "position:absolute",
    "left:" + number(layer.xPercent, 0, 100, "La position X du texte") + "%",
    "top:" + number(layer.yPercent, 0, 100, "La position Y du texte") + "%",
    "transform:translate(-50%,-50%)",
    "max-width:" + number(treatment.max_width_percent ?? 94, 1, 100, "La largeur du texte") + "%",
    "white-space:" + (treatment.wrap === false ? "pre" : "pre-wrap"),
    "font-size:" + number(layer.fontSize, 1, 1_024, "La taille du texte") + "px",
    "font-weight:" + number(treatment.font_weight ?? (layer.bold ? 700 : 400), 100, 900, "La graisse typographique"),
    "line-height:" + number(treatment.line_height ?? 1.15, 0.5, 3, "La hauteur de ligne"),
    "letter-spacing:" + number(treatment.letter_spacing_px ?? 0, -100, 100, "L’espacement typographique") + "px",
    "color:" + color(layer.color, "La couleur du texte"),
    "text-align:" + layer.alignment,
    "font-family:Arial,sans-serif",
    "z-index:" + zIndex,
  ];
  if (treatment.font_family) {
    const family = String(treatment.font_family);
    if (!/^[A-Za-z0-9 _,-]{1,80}$/u.test(family)) throw new Error("La police doit être installée localement et utiliser un nom simple.");
    styles[styles.indexOf("font-family:Arial,sans-serif")] = "font-family:" + family;
  }
  if (treatment.outline) styles.push("-webkit-text-stroke:" + number(treatment.outline.width_px, 0, 64, "Le contour") + "px "
    + color(treatment.outline.color_hex, "La couleur du contour"));
  if (treatment.shadow) styles.push("text-shadow:" + number(treatment.shadow.offset_x_px, -512, 512, "L’ombre X") + "px "
    + number(treatment.shadow.offset_y_px, -512, 512, "L’ombre Y") + "px "
    + number(treatment.shadow.blur_px, 0, 512, "Le flou de l’ombre") + "px " + color(treatment.shadow.color_hex, "La couleur de l’ombre"));
  if (treatment.background) styles.push("background:" + color(treatment.background.color_hex, "Le fond du texte"),
    "padding:" + number(treatment.background.padding_y_px, 0, 512, "La marge verticale du fond") + "px "
      + number(treatment.background.padding_x_px, 0, 512, "La marge horizontale du fond") + "px",
    "border-radius:" + number(treatment.background.radius_px, 0, 512, "Le rayon du fond") + "px");
  if (treatment.frame) styles.push("border:" + number(treatment.frame.width_px, 0, 128, "L’épaisseur du cadre") + "px solid "
    + color(treatment.frame.color_hex, "La couleur du cadre"),
  "padding:" + number(treatment.frame.padding_px, 0, 512, "La marge du cadre") + "px",
  "border-radius:" + number(treatment.frame.radius_px, 0, 512, "Le rayon du cadre") + "px");
  const staticDecoration = (layer.decorations || []).find((item) => !(item.token_ids || []).length && item.kind === "underline");
  if (staticDecoration) styles.push("text-decoration:underline", "text-decoration-color:" + color(staticDecoration.color_hex, "Le soulignement"),
    "text-decoration-thickness:" + number(staticDecoration.thickness_px, 0.5, 128, "L’épaisseur du soulignement") + "px",
    "text-underline-offset:" + number(staticDecoration.offset_px, -512, 512, "Le décalage du soulignement") + "px");
  return styles;
}

function motionMarkup(layer, timing, trackIndex, zIndex, maxDepthLayers) {
  const style = layer.style || {};
  const x = number(layer.xPercent, 0, 100, "La position X du motion design");
  const y = number(layer.yPercent, 0, 100, "La position Y du motion design");
  const styles = ["position:absolute", "left:" + x + "%", "top:" + y + "%", "transform:translate(-50%,-50%)", "z-index:" + zIndex];
  let content = "";
  let baseTransform = "";
  if (style.kind === "frame") {
    styles.push("min-width:40%", "min-height:8%", "padding:" + number(style.padding_px, 0, 512, "La marge du cadre") + "px",
      "border:" + number(style.width_px, 0.5, 128, "L’épaisseur du cadre") + "px solid " + color(style.color_hex, "La couleur du cadre"),
      "border-radius:" + number(style.radius_px, 0, 512, "Le rayon du cadre") + "px");
    if (style.fill_color_hex) styles.push("background:" + color(style.fill_color_hex, "Le fond du cadre"));
    content = escapeHtml(layer.label);
  } else if (style.kind === "badge") {
    const corners = { top_left: ["left:0", "top:0"], top_right: ["right:0", "top:0"], bottom_left: ["left:0", "bottom:0"], bottom_right: ["right:0", "bottom:0"] };
    if (!corners[style.corner]) throw new Error("L’angle du badge est invalide.");
    styles.splice(1, 2, ...corners[style.corner]);
    styles.push("transform:none", "display:inline-flex", "align-items:center", "justify-content:center",
      "background:" + color(style.color_hex, "La couleur du badge"), "color:" + color(style.text_color_hex, "Le texte du badge"),
      "font-size:" + number(style.font_size_px, 1, 1_024, "La taille du badge") + "px",
      "padding:" + number(style.padding_px, 0, 512, "La marge du badge") + "px",
      "border-radius:" + number(style.radius_px, 0, 512, "Le rayon du badge") + "px", "font-family:Arial,sans-serif", "font-weight:700");
    baseTransform = "";
    content = escapeHtml(style.text);
  } else if (style.kind === "checklist") {
    const textColor = color(style.text_color_hex, "La checklist");
    const marker = style.marker === "check" ? "✓" : style.marker === "number" ? "#" : "•";
    content = "<div style=\"display:flex;flex-direction:column;gap:" + number(style.row_gap_px, 0, 512, "L’espacement de checklist")
      + "px;color:" + textColor + ";font-size:" + number(style.font_size_px, 1, 1_024, "La taille de checklist") + "px;font-family:Arial,sans-serif\">"
      + (style.items || []).map((item, index) => "<div style=\"display:flex;gap:.6em;align-items:baseline\"><span style=\"color:"
        + (item.done ? "#55D6A1" : textColor) + "\">" + (style.marker === "number" ? index + 1 : marker)
        + "</span><span>" + escapeHtml(item.text) + "</span></div>").join("") + "</div>";
  } else if (style.kind === "accent") {
    const accentColor = color(style.color_hex, "L’accent graphique");
    const thickness = number(style.thickness_px, 0.5, 128, "L’épaisseur de l’accent");
    const length = number(style.length_percent, 1, 100, "La longueur de l’accent");
    styles.push("width:" + length + "%", "height:0");
    if (style.shape === "circle") styles.push("height:" + length + "%", "border:" + thickness + "px solid " + accentColor, "border-radius:50%");
    else if (style.shape === "highlight") styles.push("height:1.1em", "background:" + accentColor, "opacity:.35");
    else if (style.shape === "bracket") styles.push("height:1.2em", "border-left:" + thickness + "px solid " + accentColor, "border-right:" + thickness + "px solid " + accentColor);
    else if (style.shape === "line") styles.push("border-top:" + thickness + "px solid " + accentColor);
    else throw new Error("La forme de l’accent est invalide.");
  } else if (style.kind === "depth_text") {
    const extrusion = color(style.extrusion_color_hex, "L’extrusion typographique");
    const layers = Math.min(maxDepthLayers, Math.ceil(number(style.depth_px, 0, 128, "La profondeur typographique")));
    const shadows = Array.from({ length: layers }, (_, index) => (index + 1) + "px " + (index + 1) + "px 0 " + extrusion).join(",");
    styles.push("font-family:Arial,sans-serif", "font-size:" + number(style.font_size_px, 1, 1_024, "La taille de la typographie en profondeur") + "px",
      "font-weight:800", "color:" + color(style.color_hex, "La couleur de la typographie en profondeur"),
      "perspective:" + number(style.perspective_px, 1, 10_000, "La perspective") + "px");
    baseTransform = "translate(-50%,-50%) rotateX(" + number(style.rotation_x_deg, -360, 360, "La rotation X") + "deg) rotateY("
      + number(style.rotation_y_deg, -360, 360, "La rotation Y") + "deg)";
    if (shadows) styles.push("text-shadow:" + shadows);
    content = escapeHtml(style.text);
  } else throw new Error("Le type d’élément créatif n’est pas pris en charge par HyperFrames.");
  return {
    html: "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
      + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + trackIndex
      + "\" style=\"" + styles.join(";") + "\">" + content + "</div>",
    baseTransform,
  };
}

export function makeSceneHtml(prepared, assetUrl) {
  const duration = prepared.durationSeconds;
  const sourceWidth = prepared.sourceWidth ?? prepared.width;
  const sourceHeight = prepared.sourceHeight ?? prepared.height;
  const renderScale = prepared.renderScale ?? 1;
  const offsetX = (prepared.width - sourceWidth * renderScale) / 2;
  const offsetY = (prepared.height - sourceHeight * renderScale) / 2;
  const maxDepthLayers = { light: 2, balanced: 4, cinematic: 8 }[prepared.costProfile];
  if (!maxDepthLayers) throw new Error("Le profil créatif du rendu est invalide.");
  const kindOrder = { video: 0, image: 1, text: 2, motion: 3 };
  const sortedLayers = [...prepared.layers].filter((layer) => layer.visible).sort((left, right) =>
    left.trackIndex - right.trackIndex || kindOrder[left.kind] - kindOrder[right.kind] || left.order - right.order);
  const timelineLayers = [];
  const cssFilterForEffects = (effects) => (effects || [])
    .filter((effect) => effect.enabled !== false && Number(effect.intensity) > 0)
    .map((effect) => {
      const intensity = Number(effect.intensity);
      if (effect.kind === "grayscale") return `grayscale(${(intensity * 100).toFixed(2)}%)`;
      if (effect.kind === "sepia") return `sepia(${(intensity * 100).toFixed(2)}%)`;
      if (effect.kind === "gaussian_blur") return `blur(${(intensity * 12).toFixed(2)}px)`;
      return "";
    })
    .filter(Boolean)
    .join(" ");
  let trackIndex = 0;
  const markup = sortedLayers.map((layer) => {
    const renderStartUs = Math.max(layer.startUs, prepared.range.startUs);
    const renderEndUs = Math.min(layer.endUs, prepared.range.endUs);
    if (renderEndUs <= renderStartUs) return "";
    const timing = { start: seconds(renderStartUs - prepared.range.startUs), duration: seconds(renderEndUs - renderStartUs) };
    const htmlTrack = trackIndex++;
    const zIndex = htmlTrack;
    const timelineId = layer.kind === "video" ? layer.clipId + "-motion-wrapper" : layer.clipId;
    const base = { x: 0, y: 0, scaleX: 1, scaleY: 1, rotation: 0, opacity: 1 };
    const filter = cssFilterForEffects(layer.effects);
    if (layer.kind === "video") base.transform = "";
    let html = "";
    if (layer.kind === "image") {
      html = "<img id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" src=\""
        + escapeHtml(assetUrl(layer.assetId)) + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;left:50%;top:50%;"
        + "width:100%;height:100%;object-fit:contain;z-index:" + zIndex
        + (filter ? ";filter:" + filter : "") + "\">";
    } else if (layer.kind === "video") {
      const mediaStart = seconds(layer.sourceInUs + renderStartUs - layer.startUs);
      const fitMode = layer.fitMode === "cover" ? "cover" : "contain";
      html = "<div id=\"" + escapeHtml(timelineId) + "\" style=\"position:absolute;inset:0;z-index:" + zIndex + "\">"
        + "<video id=\"" + escapeHtml(layer.clipId) + "\" data-start=\"" + timing.start + "\" data-duration=\""
        + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-media-start=\"" + mediaStart
        + "\" data-volume=\"0\" src=\"" + escapeHtml(assetUrl(layer.assetId))
        + "\" muted playsinline style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:" + fitMode
        + (filter ? ";filter:" + filter : "") + "\"></video></div>";
    } else if (layer.kind === "text") {
      const tokenCount = String(layer.text).match(/\S+/gu)?.length || 0;
      const tokens = (layer.tokens || []).slice(0, tokenCount);
      const decorations = layer.decorations || [];
      const words = tokens.map((token, index) => ({
        id: layer.clipId + "-word-" + index,
        start: seconds(Math.max(layer.animations.some((animation) => animation.recipe === "group_reveal") && token.group_id
          ? Math.min(...tokens.filter((candidate) => candidate.group_id === token.group_id).map((candidate) => candidate.start_us))
          : token.start_us, prepared.range.startUs) - prepared.range.startUs),
        end: seconds(Math.min(token.end_us, prepared.range.endUs) - prepared.range.startUs),
        reveal: layer.animations.some((animation) => ["word_reveal", "group_reveal"].includes(animation.recipe)),
        emphasize: layer.animations.some((animation) => animation.recipe === "word_emphasis"),
        decorations: decorations.filter((item) => (item.token_ids || []).includes(token.token_id)).map((item) => ({
          kind: item.kind,
          color: color(item.color_hex, "La décoration de mot"),
          thickness: number(item.thickness_px, 0.5, 128, "L’épaisseur de décoration"),
        })),
      }));
      const chunks = String(layer.text).match(/\s+|\S+/gu) || [];
      let wordIndex = 0;
      const body = chunks.map((chunk) => {
        if (/^\s+$/u.test(chunk)) return escapeHtml(chunk);
        const word = words[wordIndex];
        const output = word ? "<span id=\"" + escapeHtml(word.id) + "\" style=\"display:inline-block\">" + escapeHtml(chunk) + "</span>" : escapeHtml(chunk);
        wordIndex += 1;
        return output;
      }).join("");
      const styles = textStyle(layer, zIndex);
      const arrow = decorations.filter((item) => !(item.token_ids || []).length && item.kind === "arrow").map((item) =>
        "<span aria-hidden=\"true\" style=\"position:absolute;right:-.8em;top:-.5em;color:"
          + color(item.color_hex, "La couleur de la flèche") + ";font-size:"
          + number(item.thickness_px * 8, 4, 256, "La taille de la flèche") + "px\">↗</span>").join("");
      html = "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" style=\""
        + styles.join(";") + "\"><span>" + body + "</span>" + arrow + "</div>";
      base.words = words;
    } else {
      const motion = motionMarkup(layer, timing, htmlTrack, zIndex, maxDepthLayers);
      html = motion.html;
      base.transform = motion.baseTransform;
    }
    const frameOffset = Math.max(0, (renderStartUs - layer.startUs) * prepared.fps / 1_000_000);
    timelineLayers.push({
      id: timelineId,
      start: timing.start,
      fps: prepared.fps,
      frameOffset,
      keys: collectKeys(layer, prepared.fps),
      base,
    });
    return html;
  }).join("");
  const sceneState = JSON.stringify({ compositionId: prepared.compositionId, duration, layers: timelineLayers }).replace(/</gu, "\\u003c");
  const script = "(function(){const c=" + sceneState + ";let current=0;const nodes=new Map(c.layers.map(x=>[x.id,document.getElementById(x.id)]));"
    + "function ease(k,t){if(typeof k==='string')return k==='hold'?0:t;const v=k||{};if(v.kind==='hold')return 0;if(v.kind!=='cubic_bezier')return t;"
    + "const bez=(u,a,b)=>3*(1-u)*(1-u)*u*a+3*(1-u)*u*u*b+u*u*u;let lo=0,hi=1;for(let i=0;i<22;i++){const m=(lo+hi)/2;if(bez(m,v.x1,v.x2)<t)lo=m;else hi=m;}return bez((lo+hi)/2,v.y1,v.y2);}"
    + "function value(keys,frame,fallback){if(!keys||!keys.length)return fallback;if(frame<=keys[0].frame)return keys[0].value;const last=keys[keys.length-1];if(frame>=last.frame)return last.value;"
    + "for(let i=0;i<keys.length-1;i++){const a=keys[i],b=keys[i+1];if(frame<b.frame){const p=(frame-a.frame)/Math.max(1,b.frame-a.frame);const q=ease(a.interpolation,p);return a.value+(b.value-a.value)*q;}}return last.value;}"
    + "function apply(v){current=Math.max(0,Math.min(c.duration,Number(v)||0));for(const x of c.layers){const n=nodes.get(x.id);if(!n)continue;const frame=Math.max(0,(current-x.start)*x.fps+x.frameOffset);"
    + "const k=x.keys||{},b=x.base;const px=value(k.position_x,frame,b.x||0),py=value(k.position_y,frame,b.y||0);const sx=value(k.scale_x,frame,b.scaleX||1),sy=value(k.scale_y,frame,b.scaleY||1);"
    + "const r=value(k.rotation_degrees,frame,b.rotation||0),o=value(k.opacity,frame,b.opacity===undefined?1:b.opacity);"
    + "const anchor=b.transform===undefined?'translate(-50%,-50%)':(b.transform||'');if(k.opacity)n.style.opacity=String(Math.max(0,Math.min(1,o)));"
    + "n.style.transform=(anchor?anchor+' ':'')+'translate('+px+'px,'+py+'px) scale('+sx+','+sy+') rotate('+r+'deg)';"
    + "for(const w of b.words||[]){const t=document.getElementById(w.id);if(!t)continue;const active=current>=w.start&&current<w.end;"
    + "if(w.reveal)t.style.opacity=current>=w.start?'1':'0';if(w.emphasize)t.style.transform=active?'scale(1.06)':'scale(1)';"
    + "if(active){for(const d of w.decorations){t.style.color=d.color;if(d.kind==='underline'){t.style.textDecoration='underline';t.style.textDecorationColor=d.color;t.style.textDecorationThickness=d.thickness+'px';}}}"
    + "else{t.style.removeProperty('color');t.style.removeProperty('text-decoration');t.style.removeProperty('text-decoration-color');t.style.removeProperty('text-decoration-thickness');}}}}"
    + "const tl={duration:function(){return c.duration;},totalDuration:function(){return c.duration;},time:function(v){if(arguments.length){apply(v);return this;}return current;},"
    + "seek:function(v){apply(v);return this;},progress:function(v){if(arguments.length){apply(Number(v)*c.duration);return this;}return c.duration?current/c.duration:0;},play:function(){return this;},pause:function(){return this;},paused:function(){return true;}};"
    + "window.__timelines=window.__timelines||{};window.__timelines[c.compositionId]=tl;apply(0);})();";
  const origin = assetUrl("__origin__").split("/asset/")[0];
  return "<!doctype html><html lang=\"fr\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width="
    + prepared.width + ",height=" + prepared.height + ",initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';"
    + "script-src 'self' 'unsafe-inline';style-src 'self' 'unsafe-inline';img-src 'self' data: " + escapeHtml(origin) + ";media-src 'self' "
    + escapeHtml(origin) + ";font-src 'self' data:;connect-src 'self' " + escapeHtml(origin) + ";object-src 'none';base-uri 'none'\">"
    + "<style>*{box-sizing:border-box}html,body{margin:0;width:" + prepared.width + "px;height:" + prepared.height
    + "px;overflow:hidden}body{position:relative;background:#080d0f}#root{position:absolute;left:" + offsetX + "px;top:"
    + offsetY + "px;width:" + sourceWidth + "px;height:" + sourceHeight + "px;overflow:hidden;transform:scale(" + renderScale
    + ");transform-origin:0 0;contain:layout paint size}img,video{display:block}</style></head><body>"
    + "<div id=\"root\" data-composition-id=\"" + escapeHtml(prepared.compositionId) + "\" data-start=\"0\" data-width=\""
    + prepared.width + "\" data-height=\"" + prepared.height + "\" data-duration=\"" + duration + "\">" + markup
    + "</div><script>" + script + "</script></body></html>";
}
