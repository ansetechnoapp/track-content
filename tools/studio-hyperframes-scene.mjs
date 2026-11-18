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
    duration, frameCount, fps: rate,
    introStart: 0, introEnd: 0.8, flagStart: 0.55, flagEnd: 1.35,
    optionsStart: 1.35, optionsEnd: extended ? 2.25 : 2.1,
    revealStart, revealEnd, explanationStart,
    explanationEnd: Math.min(duration - 0.3, explanationStart + 0.7),
    ctaStart, ctaEnd: Math.max(ctaStart + 0.2, duration - 0.15),
    timerStart: extended ? 2.25 : 2.1,
  };
}

function quizMarkup(layer, timing, htmlTrack, zIndex, assetUrl, dimensions, settings = {}) {
  const draft = layer.draft || {};
  const options = Array.isArray(draft.options) ? draft.options.slice(0, 3) : [];
  while (options.length < 3) options.push(`Option ${String.fromCharCode(65 + options.length)}`);
  const correctIndex = Math.max(0, Math.min(2, Math.round(Number(draft.correctIndex ?? draft.correct_index) || 0)));
  const templateId = String(draft.templateId ?? draft.template_id ?? "");
  const variant = templateId.includes("scanner") ? "scanner-reveal" : templateId.includes("scoreboard") ? "score-punch" : "mosaic-pop";
  const country = String(draft.countryId ?? draft.country_id ?? "ghana").toLowerCase();
  const flagBackground = country === "ghana"
    ? "linear-gradient(#d64a51 0 33.33%,#f3c84b 33.33% 66.66%,#3caa6d 66.66%)"
    : country === "senegal"
      ? "linear-gradient(90deg,#158447 0 33.33%,#f4d83d 33.33% 66.66%,#d9474f 66.66%)"
      : country === "nigeria"
        ? "linear-gradient(90deg,#16834b 0 33.33%,#f7f7ef 33.33% 66.66%,#16834b 66.66%)"
        : null;
  const star = country === "ghana" ? "#182033" : "#158447";
  const clue = layer.clueAssetId
    ? "<img class=\"qvh-clue-image\" src=\"" + escapeHtml(assetUrl(layer.clueAssetId))
      + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:contain;background:#f7f7f2\">"
    : flagBackground
      ? "<div class=\"qvh-flag\" style=\"position:absolute;inset:0;background:" + flagBackground + "\">"
        + (country === "ghana" || country === "senegal"
          ? "<span class=\"qvh-star\" style=\"background:" + star + "\"></span>"
          : "")
        + "<span class=\"qvh-sheen\"></span></div>"
      : "<div class=\"qvh-flag\" style=\"position:absolute;inset:0\"></div>";
  const cards = options.map((option, index) =>
    "<div class=\"qvh-choice\" data-qvh-choice=\"" + index + "\" style=\"opacity:0;transform:translateY(26px) scale(.96);border-color:#f7fbff25;background:#101d2f\">"
    + "<span class=\"qvh-choice-letter\" style=\"background:#14263a;color:#f7fbff\">" + String.fromCharCode(65 + index) + "</span>"
    + "<span class=\"qvh-choice-text\">" + escapeHtml(option) + "</span><span class=\"qvh-choice-check\"></span></div>").join("");
  const subject = escapeHtml(layer.subject || draft.title || "QUIZ");
  const question = escapeHtml(draft.question || "Quel pays correspond à ce drapeau ?");
  const explanation = escapeHtml(draft.explanation || "La réponse correcte est révélée.");
  const correctAnswer = escapeHtml(options[correctIndex] || options[0] || "Réponse").toUpperCase();
  const background = color(layer.backgroundColor, "Le fond du quiz");
  const accent = color(layer.accentColor, "L’accent du quiz");
  const secondary = color(layer.secondaryColor, "La couleur secondaire du quiz");
  const cta = escapeHtml(layer.ctaText || "Tu avais bon ? Commente A, B ou C");
  const fitMode = settings.fitMode === "cover" ? "cover" : "contain";
  const fitScale = (fitMode === "cover" ? Math.max : Math.min)(dimensions.width / 1080, dimensions.height / 1920);
  const transform = "translate(-50%,-50%) scale(" + fitScale + ")";
  const backgroundStyle = "";
  return "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip qvh-quiz\" data-start=\"" + timing.start
    + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-qvh-variant=\"" + variant
    + "\" data-qvh-duration=\"" + timing.duration + "\" data-qvh-fps=\"" + timing.fps + "\" data-qvh-correct=\"" + correctIndex
    + "\" style=\"position:absolute;left:50%;top:50%;width:1080px;height:1920px;transform:" + transform
    + ";transform-origin:center center;overflow:hidden;background:" + background + ";color:#f7fbff;z-index:" + zIndex
    + ";--qvh-accent:" + accent + ";--qvh-secondary:" + secondary + backgroundStyle + "\">"
    + "<div class=\"qvh-grid\" data-qvh-grid style=\"opacity:.12\"></div>"
    + "<div class=\"qvh-inner\">"
    + "<header data-qvh-header style=\"opacity:0;transform:translateY(-18px)\"><span class=\"qvh-brand\"><i></i>QUIZ EXPRESS</span><span class=\"qvh-counter\">01 / 01</span></header>"
    + "<section data-qvh-question style=\"opacity:0;transform:translateY(28px)\"><div class=\"qvh-subject\">" + subject
    + "</div><div class=\"qvh-title\">" + question + "</div></section>"
    + "<div class=\"qvh-clue\" data-qvh-clue style=\"opacity:0;transform:translateY(24px) scale(.96)\">" + clue
    + "<span class=\"qvh-clue-label\">INDICE VISUEL</span><span class=\"qvh-reveal-outline\" data-qvh-outline></span></div>"
    + "<div class=\"qvh-instruction\" data-qvh-instruction style=\"opacity:0\">Observe les couleurs et choisis une réponse</div>"
    + "<div class=\"qvh-options\" data-qvh-options style=\"opacity:0\">" + cards + "</div>"
    + "<div class=\"qvh-timer\" data-qvh-timer style=\"opacity:0\"><div class=\"qvh-meter\"><i data-qvh-timer-fill></i></div><b data-qvh-countdown>03</b></div>"
    + "<div class=\"qvh-bottom\"><div class=\"qvh-wait\" data-qvh-wait style=\"opacity:0;transform:translateY(24px)\"><span>Ta réponse ?</span><b>Le résultat arrive ensuite</b></div>"
    + "<div class=\"qvh-answer\" data-qvh-answer-card style=\"opacity:0;transform:translateY(24px)\"><div class=\"qvh-answer-title\">BONNE RÉPONSE · "
    + correctAnswer + "</div><div class=\"qvh-explanation\" data-qvh-explanation>" + explanation + "</div></div></div>"
    + "<footer class=\"qvh-cta\" data-qvh-cta style=\"opacity:0\"><div class=\"qvh-progress\"><i data-qvh-progress></i></div><span>" + cta + "</span></footer>"
    + "</div></div>";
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
  const boxStyle = layer.boxStyle || null;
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
  if (boxStyle) {
    if (boxStyle.widthPercent !== undefined && boxStyle.widthPercent !== null) {
      styles.push("width:" + number(boxStyle.widthPercent, 0.01, 100, "La largeur du cadre texte") + "%");
    }
    if (boxStyle.heightPercent !== undefined && boxStyle.heightPercent !== null) {
      styles.push("height:" + number(boxStyle.heightPercent, 0.01, 100, "La hauteur du cadre texte") + "%");
    }
    if (boxStyle.backgroundColor) styles.push("background:" + color(boxStyle.backgroundColor, "Le fond du cadre texte"));
    if (boxStyle.borderColor && Number(boxStyle.borderWidthPx) > 0) {
      styles.push("border:" + number(boxStyle.borderWidthPx, 0, 64, "La bordure du cadre texte") + "px solid "
        + color(boxStyle.borderColor, "La bordure du cadre texte"));
    }
    if (Number(boxStyle.paddingXPx) > 0 || Number(boxStyle.paddingYPx) > 0) {
      styles.push("padding:" + number(boxStyle.paddingYPx || 0, 0, 512, "Le retrait vertical du cadre texte") + "px "
        + number(boxStyle.paddingXPx || 0, 0, 512, "Le retrait horizontal du cadre texte") + "px");
    }
    if (Number(boxStyle.cornerRadiusPx) > 0) {
      styles.push("border-radius:" + number(boxStyle.cornerRadiusPx, 0, 512, "Le rayon du cadre texte") + "px");
    }
    if (boxStyle.proceduralFlagPattern) {
      const pattern = boxStyle.proceduralFlagPattern;
      const background = pattern === "ghana"
        ? "linear-gradient(#d64a51 0 33.33%,#f3c84b 33.33% 66.66%,#3caa6d 66.66%)"
        : pattern === "senegal"
          ? "linear-gradient(90deg,#158447 0 33.33%,#f4d83d 33.33% 66.66%,#d9474f 66.66%)"
          : "linear-gradient(90deg,#16834b 0 33.33%,#f7f7ef 33.33% 66.66%,#16834b 66.66%)";
      styles.push("background:" + background, "overflow:hidden");
    }
  }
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
  const hasQuiz = prepared.layers.some((layer) => layer.kind === "quiz");
  const portrait = Number(prepared.width) * 16 === Number(prepared.height) * 9;
  const landscape = Number(prepared.width) * 9 === Number(prepared.height) * 16;
  if (hasQuiz && !portrait && !landscape) {
    throw new Error("Un clip Quiz exige une composition au format exact 9:16 vertical ou 16:9 paysage.");
  }
  const landscapeStyles = "";
  const duration = prepared.durationSeconds;
  const sourceWidth = prepared.sourceWidth ?? prepared.width;
  const sourceHeight = prepared.sourceHeight ?? prepared.height;
  const canvasWidth = prepared.sourceWidth ?? prepared.width;
  const canvasHeight = prepared.sourceHeight ?? prepared.height;
  const renderScale = prepared.renderScale ?? 1;
  const offsetX = (prepared.width - sourceWidth * renderScale) / 2;
  const offsetY = (prepared.height - sourceHeight * renderScale) / 2;
  const maxDepthLayers = { light: 2, balanced: 4, cinematic: 8 }[prepared.costProfile];
  if (!maxDepthLayers) throw new Error("Le profil créatif du rendu est invalide.");
  const kindOrder = { video: 0, image: 1, text: 2, motion: 3, quiz: 4 };
  const sortedLayers = [...prepared.layers].filter((layer) => layer.visible).sort((left, right) =>
    left.trackIndex - right.trackIndex || kindOrder[left.kind] - kindOrder[right.kind] || left.order - right.order);
  const timelineLayers = [];
  const blurredLowerMediaBackdrop = (layer, htmlTrack, zIndex) => prepared.layers
    .filter((source) => (source.kind === "video" || source.kind === "image")
      && source.visible
      && source.trackIndex < layer.trackIndex
      && source.startUs < layer.endUs
      && source.endUs > layer.startUs)
    .sort((left, right) => left.trackIndex - right.trackIndex || left.startUs - right.startUs)
    .map((source) => {
      const startUs = Math.max(source.startUs, layer.startUs, prepared.range.startUs);
      const endUs = Math.min(source.endUs, layer.endUs, prepared.range.endUs);
      if (endUs <= startUs) return "";
      const timing = {
        start: seconds(startUs - prepared.range.startUs),
        duration: seconds(endUs - startUs),
      };
      const id = layer.clipId + "-blurred-lower-" + source.clipId;
      const mediaStart = source.sourceInUs
        + (startUs - source.startUs) * Number(source.playbackRate || 1);
      const style = "position:absolute;inset:0;width:100%;height:100%;object-fit:cover;"
        + "filter:blur(24px) brightness(.7);opacity:.6;transform:scale(1.04);z-index:" + zIndex;
      if (source.kind === "video") {
        return "<video id=\"" + escapeHtml(id) + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack
          + "\" data-media-start=\"" + seconds(mediaStart) + "\" data-volume=\"0\" src=\""
          + escapeHtml(assetUrl(source.assetId)) + "\" muted playsinline style=\"" + style + "\"></video>";
      }
      return "<img id=\"" + escapeHtml(id) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack
        + "\" src=\"" + escapeHtml(assetUrl(source.assetId)) + "\" alt=\"\" draggable=\"false\" style=\""
        + style + "\">";
    })
    .join("");
  const solidCanvasBackdrop = (layer, timing, htmlTrack, zIndex) => layer.canvasBackgroundMode === "solid_color"
    ? "<div class=\"clip\" data-start=\"" + timing.start + "\" data-duration=\"" + timing.duration
      + "\" data-track-index=\"" + htmlTrack + "\" style=\"position:absolute;inset:0;background:"
      + color(layer.canvasBackgroundColor, "Le fond de canevas") + ";z-index:" + zIndex + "\"></div>"
    : "";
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
    const videoLook = layer.visualVariations?.subtle_look ? "saturate(1.02) contrast(1.04)" : "";
    const videoFilter = [filter, videoLook].filter(Boolean).join(" ");
    if (layer.kind === "video") base.transform = "";
    if (layer.kind === "quiz") {
      const quizFitMode = layer.canvasBackgroundMode === "blur" ? "contain" : layer.fitMode;
      const quizScale = (quizFitMode === "cover" ? Math.max : Math.min)(canvasWidth / 1080, canvasHeight / 1920);
      base.transform = "translate(-50%,-50%) scale(" + quizScale + ")";
    }
    let html = "";
    let extraHtml = "";
    let quiz = null;
    if (layer.kind === "quiz") {
      const draft = layer.draft || {};
      const durationSeconds = Number(draft.durationSeconds ?? draft.duration_seconds);
      const quizTiming = quizVideoTiming(durationSeconds, prepared.fps);
      quiz = {
        variant: String(draft.templateId ?? draft.template_id ?? "").includes("scanner")
          ? "scanner-reveal"
          : String(draft.templateId ?? draft.template_id ?? "").includes("scoreboard") ? "score-punch" : "mosaic-pop",
        correctIndex: Math.max(0, Math.min(2, Math.round(Number(draft.correctIndex ?? draft.correct_index) || 0))),
        timing: quizTiming,
      };
      extraHtml = solidCanvasBackdrop(layer, timing, htmlTrack, zIndex);
      if (layer.canvasBackgroundMode === "blur") {
        extraHtml += blurredLowerMediaBackdrop(layer, htmlTrack, zIndex);
      }
      html = quizMarkup(layer, timing, htmlTrack, zIndex, assetUrl,
        { width: canvasWidth, height: canvasHeight },
        { fitMode: layer.canvasBackgroundMode === "blur" ? "contain" : layer.fitMode });
    } else if (layer.kind === "image") {
      const backgroundMode = layer.canvasBackgroundMode || "none";
      const fitMode = backgroundMode === "blur" ? "contain" : layer.fitMode === "cover" ? "cover" : "contain";
      extraHtml = solidCanvasBackdrop(layer, timing, htmlTrack, zIndex);
      if (backgroundMode === "blur") {
        extraHtml += "<img id=\"" + escapeHtml(layer.clipId + "-canvas-background") + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" src=\""
          + escapeHtml(assetUrl(layer.assetId)) + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:cover;filter:blur(24px) brightness(.7);opacity:.6;transform:scale(1.04);z-index:" + zIndex + "\">";
      }
      html = "<img id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" src=\""
        + escapeHtml(assetUrl(layer.assetId)) + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;left:50%;top:50%;"
        + "width:100%;height:100%;transform:translate(-50%,-50%);object-fit:" + fitMode + ";z-index:" + zIndex
        + (filter ? ";filter:" + filter : "") + "\">";
    } else if (layer.kind === "video") {
      const mediaStart = seconds(layer.sourceInUs + renderStartUs - layer.startUs);
      const backgroundMode = layer.canvasBackgroundMode || "none";
      const fitMode = backgroundMode === "blur" ? "contain" : layer.fitMode === "cover" ? "cover" : "contain";
      extraHtml = solidCanvasBackdrop(layer, timing, htmlTrack, zIndex);
      if (backgroundMode === "blur") {
        extraHtml += "<video id=\"" + escapeHtml(layer.clipId + "-canvas-background") + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-media-start=\"" + mediaStart
          + "\" data-volume=\"0\" src=\"" + escapeHtml(assetUrl(layer.assetId))
          + "\" muted playsinline style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:cover;filter:blur(24px) brightness(.7);opacity:.6;transform:scale(1.04);z-index:" + zIndex + "\"></video>";
      }
      html = "<div id=\"" + escapeHtml(timelineId) + "\" style=\"position:absolute;inset:0;z-index:" + zIndex + "\">"
        + "<video id=\"" + escapeHtml(layer.clipId) + "\" data-start=\"" + timing.start + "\" data-duration=\""
        + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-media-start=\"" + mediaStart
        + "\" data-volume=\"0\" src=\"" + escapeHtml(assetUrl(layer.assetId))
        + "\" muted playsinline style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:" + fitMode
        + (videoFilter ? ";filter:" + videoFilter : "") + "\"></video></div>";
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
      const flagPattern = layer.boxStyle?.proceduralFlagPattern;
      const flagStar = flagPattern && flagPattern !== "nigeria"
        ? "<span aria-hidden=\"true\" style=\"position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);font-size:clamp(32px,12vw,108px);line-height:1;color:"
          + (flagPattern === "ghana" ? "#182033" : "#158447") + ";text-shadow:0 4px 4px #0003\">★</span>"
        : "";
      const arrow = decorations.filter((item) => !(item.token_ids || []).length && item.kind === "arrow").map((item) =>
        "<span aria-hidden=\"true\" style=\"position:absolute;right:-.8em;top:-.5em;color:"
          + color(item.color_hex, "La couleur de la flèche") + ";font-size:"
          + number(item.thickness_px * 8, 4, 256, "La taille de la flèche") + "px\">↗</span>").join("");
      html = "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" style=\""
        + styles.join(";") + "\"><span>" + body + "</span>" + flagStar + arrow + "</div>";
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
      clipDurationSeconds: (layer.endUs - layer.startUs) / 1_000_000,
      clipProgressStart: (renderStartUs - layer.startUs) / 1_000_000,
      visualVariations: layer.kind === "video" ? (layer.visualVariations || {}) : null,
      keys: collectKeys(layer, prepared.fps),
      base,
      quiz,
    });
    return extraHtml + html;
  }).join("");
  const sceneState = JSON.stringify({ compositionId: prepared.compositionId, duration, layers: timelineLayers }).replace(/</gu, "\\u003c");
  const script = "(function(){const c=" + sceneState + ";let current=0;const nodes=new Map(c.layers.map(x=>[x.id,document.getElementById(x.id)]));"
    + "function ease(k,t){if(typeof k==='string')return k==='hold'?0:t;const v=k||{};if(v.kind==='hold')return 0;if(v.kind!=='cubic_bezier')return t;"
    + "const bez=(u,a,b)=>3*(1-u)*(1-u)*u*a+3*(1-u)*u*u*b+u*u*u;let lo=0,hi=1;for(let i=0;i<22;i++){const m=(lo+hi)/2;if(bez(m,v.x1,v.x2)<t)lo=m;else hi=m;}return bez((lo+hi)/2,v.y1,v.y2);}"
    + "function value(keys,frame,fallback){if(!keys||!keys.length)return fallback;if(frame<=keys[0].frame)return keys[0].value;const last=keys[keys.length-1];if(frame>=last.frame)return last.value;"
    + "for(let i=0;i<keys.length-1;i++){const a=keys[i],b=keys[i+1];if(frame<b.frame){const p=(frame-a.frame)/Math.max(1,b.frame-a.frame);const q=ease(a.interpolation,p);return a.value+(b.value-a.value)*q;}}return last.value;}"
    + "function quizClamp(v,min=0,max=1){return Math.min(max,Math.max(min,v));}"
    + "function quizEase(value,start,end){return 1-Math.pow(1-quizClamp((value-start)/Math.max(.001,end-start)),3);}"
    + "function quizSpring(frame,delay,fps){const seconds=Math.max(0,frame-Math.round(fps*delay))/fps,stiffness=145,mass=.8,damping=15,omega=Math.sqrt(stiffness/mass),zeta=damping/(2*Math.sqrt(stiffness*mass)),damped=omega*Math.sqrt(Math.max(.001,1-zeta*zeta));return quizClamp(1-Math.exp(-zeta*omega*seconds)*(Math.cos(damped*seconds)+(zeta*omega/damped)*Math.sin(damped*seconds)),0,1.08);}"
    + "function updateQuiz(root,q,seconds){const t=q.timing,frame=Math.max(0,Math.min(t.frameCount-1,Math.round(seconds*t.fps))),time=frame/t.fps;"
    + "const intro=quizEase(time,t.introStart,t.introEnd),flagIn=quizEase(time,t.flagStart,t.flagEnd),options=quizEase(time,t.optionsStart,t.optionsEnd),reveal=quizEase(time,t.revealStart,t.revealEnd),explanationIn=quizEase(time,t.explanationStart,t.explanationEnd),ctaIn=quizEase(time,t.ctaStart,t.ctaEnd);"
    + "const timerProgress=quizClamp((time-t.timerStart)/Math.max(.001,t.revealStart-t.timerStart)),count=Math.max(1,Math.min(3,3-Math.floor(timerProgress*3))),answerSpring=quizSpring(frame,t.revealStart+.05,t.fps),optionsVisible=Math.max(options,reveal),bottomVisible=Math.max(options,reveal,explanationIn,ctaIn),revealShown=reveal>.05;"
    + "const find=(s)=>root.querySelector(s),header=find('[data-qvh-header]'),question=find('[data-qvh-question]'),clue=find('[data-qvh-clue]'),outline=find('[data-qvh-outline]'),instruction=find('[data-qvh-instruction]'),optionsWrap=find('[data-qvh-options]'),timer=find('[data-qvh-timer]'),timerFill=find('[data-qvh-timer-fill]'),countdown=find('[data-qvh-countdown]'),wait=find('[data-qvh-wait]'),answer=find('[data-qvh-answer-card]'),explanation=find('[data-qvh-explanation]'),cta=find('[data-qvh-cta]'),progress=find('[data-qvh-progress]'),grid=find('[data-qvh-grid]');"
    + "header.style.opacity=String(intro);header.style.transform='translateY('+((1-intro)*-18)+'px)';question.style.opacity=String(intro);question.style.transform='translateY('+((1-intro)*28)+'px)';clue.style.opacity=String(flagIn);clue.style.transform='translateY('+((1-flagIn)*24)+'px) scale('+(0.96+reveal*.04)+')';outline.style.opacity=reveal>.15?String(reveal):'0';instruction.style.opacity=String(Math.min(1,options*1.4));optionsWrap.style.opacity=String(optionsVisible);timer.style.opacity=String(Math.max(options,1-reveal));timerFill.style.width=((1-timerProgress)*100)+'%';countdown.textContent=reveal>.05?'RÉPONSE':'0'+count;"
    + "root.querySelectorAll('[data-qvh-choice]').forEach((card,index)=>{const delay=index*.1,local=quizClamp((options-delay)/Math.max(.01,1-delay)),correct=index===q.correctIndex,revealed=reveal>.1,wrong=revealed&&!correct;let transform;if(q.variant==='scanner-reveal')transform='translateX('+((1-local)*42)+'px)';else if(q.variant==='score-punch')transform='translateY('+((1-local)*30)+'px) scale('+(0.96+local*.04)+')';else transform='translateY('+((1-local)*26)+'px) scale('+(0.96+local*.04)+')';card.style.opacity=String((wrong?.52:1)*local);card.style.transform=transform;card.style.borderColor=correct&&revealed?'#48d597':wrong?'#ff6f6866':'#f7fbff25';card.style.background=correct&&revealed?'#48d5971c':wrong?'#ff6f680a':'#101d2f';const letter=card.querySelector('.qvh-choice-letter'),check=card.querySelector('.qvh-choice-check');letter.style.background=correct&&revealed?'#48d597':wrong?'#ff6f6888':'#14263a';letter.style.color=correct&&revealed?'#08111f':'#f7fbff';check.textContent=correct&&revealed?'✓':'';});"
    + "wait.style.display=revealShown?'none':'flex';answer.style.display=revealShown?'block':'none';wait.style.opacity=String(bottomVisible*(revealShown?0:1));wait.style.transform='translateY('+((1-bottomVisible)*24)+'px)';answer.style.opacity=String(bottomVisible*(revealShown?Math.max(reveal,explanationIn):0));answer.style.transform='translateY('+((1-bottomVisible)*24)+'px)';explanation.style.transform='scale('+(0.97+answerSpring*.03)+')';cta.style.opacity=String(Math.max(ctaIn,reveal));progress.style.width=(frame/Math.max(1,t.frameCount-1)*100)+'%';grid.style.transform='translate('+((1-intro)*12)+'px,'+((1-intro)*-12)+'px)';}"
    + "function apply(v){current=Math.max(0,Math.min(c.duration,Number(v)||0));for(const x of c.layers){const n=nodes.get(x.id);if(!n)continue;const frame=Math.max(0,(current-x.start)*x.fps+x.frameOffset);"
    + "const k=x.keys||{},b=x.base,v=x.visualVariations||{},progress=x.clipDurationSeconds>0?Math.min(1,Math.max(0,(x.clipProgressStart+current-x.start)/x.clipDurationSeconds)):0,variationScale=(v.reframe_crop?1.04:1)*(v.slow_zoom?1+.05*progress:1);const px=value(k.position_x,frame,b.x||0),py=value(k.position_y,frame,b.y||0);const sx=value(k.scale_x,frame,b.scaleX||1)*variationScale*(v.flip_horizontal?-1:1),sy=value(k.scale_y,frame,b.scaleY||1)*variationScale;"
    + "const r=value(k.rotation_degrees,frame,b.rotation||0),o=value(k.opacity,frame,b.opacity===undefined?1:b.opacity);"
    + "const anchor=b.transform===undefined?'translate(-50%,-50%)':(b.transform||'');if(k.opacity)n.style.opacity=String(Math.max(0,Math.min(1,o)));"
    + "n.style.transform=(anchor?anchor+' ':'')+'translate('+px+'px,'+py+'px) scale('+sx+','+sy+') rotate('+r+'deg)';if(x.quiz)updateQuiz(n,x.quiz,current-x.start+x.frameOffset/x.fps);"
    + "for(const w of b.words||[]){const t=document.getElementById(w.id);if(!t)continue;const active=current>=w.start&&current<w.end;"
    + "if(w.reveal)t.style.opacity=current>=w.start?'1':'0';if(w.emphasize)t.style.transform=active?'scale(1.06)':'scale(1)';"
    + "if(active){for(const d of w.decorations){t.style.color=d.color;if(d.kind==='underline'){t.style.textDecoration='underline';t.style.textDecorationColor=d.color;t.style.textDecorationThickness=d.thickness+'px';}}}"
    + "else{t.style.removeProperty('color');t.style.removeProperty('text-decoration');t.style.removeProperty('text-decoration-color');t.style.removeProperty('text-decoration-thickness');}}}}"
    + "const tl={duration:function(){return c.duration;},totalDuration:function(){return c.duration;},time:function(v){if(arguments.length){apply(v);return this;}return current;},"
    + "seek:function(v){apply(v);return this;},progress:function(v){if(arguments.length){apply(Number(v)*c.duration);return this;}return c.duration?current/c.duration:0;},play:function(){return this;},pause:function(){return this;},paused:function(){return true;}};"
    + "window.__timelines=window.__timelines||{};window.__timelines[c.compositionId]=tl;apply(0);})();";
  const origin = assetUrl("__origin__").split("/asset/")[0];
  const html = "<!doctype html><html lang=\"fr\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width="
    + prepared.width + ",height=" + prepared.height + ",initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';"
    + "script-src 'self' 'unsafe-inline';style-src 'self' 'unsafe-inline';img-src 'self' data: " + escapeHtml(origin) + ";media-src 'self' "
    + escapeHtml(origin) + ";font-src 'self' data:;connect-src 'self' " + escapeHtml(origin) + ";object-src 'none';base-uri 'none'\">"
    + "<style>*{box-sizing:border-box}html,body{margin:0;width:" + prepared.width + "px;height:" + prepared.height
    + "px;overflow:hidden}body{position:relative;background:#080d0f}#root{position:absolute;left:" + offsetX + "px;top:"
    + offsetY + "px;width:" + sourceWidth + "px;height:" + sourceHeight + "px;overflow:hidden;transform:scale(" + renderScale
    + ");transform-origin:0 0;contain:layout paint size}img,video{display:block}.qvh-quiz{font-family:Arial,Helvetica,sans-serif}.qvh-grid{position:absolute;inset:0;opacity:.12;background-image:linear-gradient(var(--qvh-accent) 1px,transparent 1px),linear-gradient(90deg,var(--qvh-accent) 1px,transparent 1px);background-size:72px 72px}.qvh-inner{position:absolute;inset:3.6% 7% 3.2%}.qvh-inner header{position:absolute;left:0;right:0;top:0;display:flex;align-items:center;justify-content:space-between}.qvh-brand{display:flex;align-items:center;gap:12px;color:var(--qvh-accent);font-size:clamp(12px,1.95vw,21px);font-weight:950;letter-spacing:2.2px}.qvh-brand i{width:14px;height:14px;border-radius:50%;background:var(--qvh-accent);box-shadow:0 0 0 7px color-mix(in srgb,var(--qvh-accent) 12%,transparent)}.qvh-counter{border:1px solid #f7fbff33;border-radius:999px;padding:8px 16px;color:#9ab0c4;font-size:clamp(10px,1.58vw,17px);font-weight:850}.qvh-inner section{position:absolute;left:0;right:0;top:5.3%}.qvh-subject{color:var(--qvh-accent);font-size:clamp(11px,1.67vw,18px);font-weight:900;letter-spacing:1.8px}.qvh-title{margin-top:14px;font-size:clamp(28px,5.65vw,61px);font-weight:950;line-height:1.03;letter-spacing:-2.2px}.qvh-clue{position:absolute;left:5.8%;top:20.3%;width:88.4%;height:22.4%;overflow:hidden;border:2px solid color-mix(in srgb,var(--qvh-accent) 55%,transparent);border-radius:34px;background:#f7f7f2;box-shadow:0 26px 70px #0005,0 0 0 10px color-mix(in srgb,var(--qvh-accent) 5%,transparent)}.qvh-flag{width:100%;height:100%;overflow:hidden}.qvh-star{position:absolute;left:50%;top:50%;width:13.2%;aspect-ratio:1;transform:translate(-50%,-50%);clip-path:polygon(50% 0%,61% 35%,98% 35%,68% 56%,79% 92%,50% 70%,21% 92%,32% 56%,2% 35%,39% 35%);filter:drop-shadow(0 4px 4px #0003)}.qvh-sheen{position:absolute;inset:0;background:linear-gradient(120deg,#ffffff3d,transparent 38%,#0002)}.qvh-clue-label{position:absolute;left:24px;top:22px;border-radius:999px;background:#08111fcc;padding:10px 15px;color:#f7fbff;font-size:clamp(10px,1.58vw,17px);font-weight:900;letter-spacing:1.5px}.qvh-reveal-outline{position:absolute;inset:0;border:6px solid #48d597;border-radius:34px;box-shadow:inset 0 0 34px #48d59766;opacity:0}.qvh-instruction{position:absolute;top:44.2%;width:100%;text-align:center;color:#9ab0c4;font-size:clamp(12px,1.95vw,21px);font-weight:750}.qvh-options{position:absolute;left:0;right:0;top:48.4%;display:grid;gap:.8%}.qvh-choice{height:5.65vh;min-height:34px;display:flex;align-items:center;gap:20px;border:2px solid #f7fbff25;border-radius:24px;padding:0 24px;box-shadow:0 10px 24px #0002}.qvh-choice-letter{width:58px;height:58px;flex:0 0 58px;border-radius:16px;display:grid;place-items:center;font-size:29px;font-weight:950}.qvh-choice-text{flex:1;font-size:clamp(17px,2.87vw,31px);font-weight:850;letter-spacing:-.4px}.qvh-choice-check{width:42px;text-align:right;font-size:34px;font-weight:950;color:#48d597}.qvh-timer{position:absolute;left:0;right:0;top:71.4%;display:flex;align-items:center;gap:18px}.qvh-meter{height:12px;flex:1;overflow:hidden;border-radius:999px;background:#ffffff1a}.qvh-meter i{display:block;width:0;height:100%;border-radius:inherit;background:linear-gradient(90deg,var(--qvh-accent),var(--qvh-secondary))}.qvh-timer b{color:var(--qvh-accent);font-size:22px}.qvh-bottom{position:absolute;left:0;right:0;top:80.2%;min-height:8.6%}.qvh-wait,.qvh-answer{height:100%;border:2px solid #f7fbff20;border-radius:26px;padding:22px 26px;background:#101d2fcc;display:flex;align-items:center;justify-content:space-between}.qvh-wait{color:#9ab0c4;font-size:22px;font-weight:750}.qvh-wait b{color:var(--qvh-accent);font-size:20px}.qvh-answer{display:block;border-color:#48d597;background:#48d59712;box-shadow:0 0 0 8px #48d5970b}.qvh-answer-title{color:#48d597;font-size:20px;font-weight:950;letter-spacing:1.6px}.qvh-explanation{margin-top:10px;color:#f7fbff;font-size:clamp(14px,2.13vw,23px);font-weight:700;line-height:1.25}.qvh-cta{position:absolute;left:0;right:0;top:93.4%;display:flex;align-items:center;gap:14px;color:#9ab0c4;font-size:clamp(12px,1.85vw,20px);font-weight:850}.qvh-progress{height:7px;flex:1;overflow:hidden;border-radius:999px;background:#ffffff1a}.qvh-progress i{display:block;width:0;height:100%;background:var(--qvh-accent)}</style></head><body>"
    + "<div id=\"root\" data-composition-id=\"" + escapeHtml(prepared.compositionId) + "\" data-start=\"0\" data-width=\""
    + prepared.width + "\" data-height=\"" + prepared.height + "\" data-duration=\"" + duration + "\">" + markup
    + "</div><script>" + script + "</script></body></html>";
  const portraitSizingStyles = "<style>.qvh-quiz{container-type:size}.qvh-brand{font-size:clamp(12px,1.95cqw,21px)}.qvh-counter{font-size:clamp(10px,1.58cqw,17px)}.qvh-subject{font-size:clamp(11px,1.67cqw,18px)}.qvh-title{font-size:clamp(28px,5.65cqw,61px)}.qvh-clue-label{font-size:clamp(10px,1.58cqw,17px)}.qvh-instruction{font-size:clamp(12px,1.95cqw,21px)}.qvh-choice{height:5.65cqh}.qvh-choice-text{font-size:clamp(17px,2.87cqw,31px)}.qvh-explanation{font-size:clamp(14px,2.13cqw,23px)}.qvh-cta{font-size:clamp(12px,1.85cqw,20px)}.qvh-meter i{width:100%}.qvh-answer{box-shadow:0 0 0 8px #48d59718,0 0 26px #48d5973d}</style>";
  return html.replace("</head>", portraitSizingStyles + landscapeStyles + "</head>");
}
