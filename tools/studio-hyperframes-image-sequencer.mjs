const MAX_COMPOSITION_DURATION_US = 6 * 60 * 60 * 1_000_000;
const MAX_COMPOSITION_ELEMENTS = 10_000;

export const IMAGE_SEQUENCER_LAYOUTS = Object.freeze([
  "full_bleed",
  "detail_pair",
  "collage_three",
  "split_compare",
  "filmstrip",
  "annotated_card",
  "timeline_axis",
  "proof_stats",
  "reveal_cta",
]);
export const RENDERED_IMAGE_SEQUENCER_LAYOUTS = Object.freeze([
  "full_bleed",
  "detail_pair",
  "collage_three",
  "split_compare",
  "filmstrip",
  "annotated_card",
  "timeline_axis",
]);

const pacingModes = new Set(["fixed_cadence", "equal_duration", "voice_sync", "marker_sync"]);
const safeId = /^[a-zA-Z0-9._-]{1,120}$/u;

function fail(message) {
  throw new Error(message);
}

function safeInteger(value, label, minimum = 0) {
  const number = Number(value);
  if (!Number.isSafeInteger(number) || number < minimum) fail(label + " est invalide.");
  return number;
}

function cell(slot, index) {
  if (!slot) return null;
  const assetId = slot.asset_id === null || slot.asset_id === undefined
    ? null
    : String(slot.asset_id);
  if (assetId !== null && !/^[a-zA-Z0-9._-]{1,100}$/u.test(assetId)) {
    fail("Un slot référence un identifiant de média invalide.");
  }
  const cropMode = slot.crop_mode ?? "cover";
  if (cropMode !== "cover" && cropMode !== "contain") {
    fail("Le mode de cadrage d’un slot n’est pas pris en charge.");
  }
  const label = String(slot.custom_label ?? "");
  if (label.length > 120) fail("Le libellé d’un slot dépasse 120 caractères.");
  return {
    slotId: String(slot.slot_id),
    index,
    assetId,
    cropMode,
    label,
  };
}

function defaultTrackFor(composition, trackId) {
  const tracks = Array.isArray(composition.tracks) ? composition.tracks : [];
  if (!tracks.length && (!trackId || trackId === "track-1")) {
    return { index: 0, visible: true, muted: false };
  }
  const matches = tracks
    .map((track, index) => ({ track, index }))
    .filter(({ track }) => String(track?.track_id ?? "") === trackId);
  if (matches.length !== 1) fail("Un séquenceur référence une piste absente ou dupliquée.");
  return {
    index: matches[0].index,
    visible: matches[0].track.visible !== false,
    muted: matches[0].track.muted === true,
  };
}

function layoutFrame(layout, slots, index, accentColor) {
  const take = (offset) => {
    const slot = slots[index + offset];
    return slot ? { ...slot, index: index + offset } : null;
  };
  const active = take(0);
  const progress = (index + 1) / slots.length;
  switch (layout) {
    case "full_bleed":
      return { layout, accentColor, active };
    case "detail_pair":
      return { layout, accentColor, hero: active, leftDetail: cell(slots[index - 1], index - 1), rightDetail: take(1) };
    case "collage_three":
      return { layout, accentColor, lead: active, upperRight: take(1), lowerRight: take(2) };
    case "split_compare":
      return { layout, accentColor, left: active, right: take(1) };
    case "filmstrip":
      return { layout, accentColor, hero: active, thumbnails: [cell(slots[index - 1], index - 1), active, take(1)] };
    case "annotated_card":
      return { layout, accentColor, active, annotation: active?.label || "DÉTAIL" };
    case "timeline_axis":
      return { layout, accentColor, active, progress, position: index + 1, total: slots.length };
    case "proof_stats":
      fail("Le layout proof_stats exige des valeurs statistiques explicites absentes du modèle.");
    case "reveal_cta":
      fail("Le layout reveal_cta exige un texte d’appel à l’action explicite absent du modèle.");
    default:
      fail("La mise en page du séquenceur n’est pas prise en charge.");
  }
}

/**
 * Projects stored slot durations into scene layers. This validates timeline structure and
 * references only; callers must still verify every referenced file and its SHA-256 before render.
 */
export function projectImageSequencers(composition, trackFor, disabledClipIds = new Set()) {
  const rawSequencers = composition?.image_sequencers;
  const sequencers = rawSequencers === undefined ? [] : rawSequencers;
  if (!Array.isArray(sequencers)) fail("La liste des séquenceurs d’images est invalide.");
  if (!sequencers.length) return [];
  const list = (key) => {
    const value = composition?.[key];
    if (value === undefined) return [];
    if (!Array.isArray(value)) fail("La liste " + key + " de la composition est invalide.");
    return value;
  };
  const clipLists = ["video_clips", "image_clips", "text_clips", "quiz_clips", "audio_clips"]
    .map(list);
  const assets = list("assets");
  const totalItems = sequencers.reduce((count, item) => count + 1 + (Array.isArray(item?.slots) ? item.slots.length : 0), 0);
  const existingCount = clipLists.reduce((count, items) => count + items.length, 0);
  if (totalItems + existingCount > MAX_COMPOSITION_ELEMENTS) {
    fail("La composition dépasse la limite de 10 000 clips et slots.");
  }
  const resolveTrack = trackFor || ((trackId) => defaultTrackFor(composition, trackId));
  const imageAssets = new Map();
  for (const asset of assets) {
    if (String(asset?.kind ?? "") !== "image") continue;
    const id = String(asset?.asset_id ?? "");
    imageAssets.set(id, (imageAssets.get(id) || 0) + 1);
  }

  const existingClipIds = new Set(
    clipLists.flat()
      .map((clip) => String(clip?.clip_id ?? ""))
      .filter(Boolean),
  );
  const instanceIds = new Set();
  const outputIds = new Set(existingClipIds);
  const layers = [];
  let generatedId = 0;
  for (const [instanceIndex, instance] of sequencers.entries()) {
    const instanceId = String(instance?.instance_id ?? "");
    const trackId = String(instance?.track_id ?? "");
    if (!safeId.test(instanceId) || instanceIds.has(instanceId) || existingClipIds.has(instanceId)) {
      fail("Les identifiants de séquenceur doivent être sûrs, uniques et distincts des clips.");
    }
    instanceIds.add(instanceId);
    if (!trackId || trackId.length > 120) fail("L’identifiant de piste du séquenceur est invalide.");
    const startUs = safeInteger(instance.start_us, "Le début du séquenceur");
    const durationUs = safeInteger(instance.duration_us, "La durée du séquenceur", 1);
    const endUs = startUs + durationUs;
    if (!Number.isSafeInteger(endUs) || endUs > MAX_COMPOSITION_DURATION_US) {
      fail("La plage temporelle du séquenceur dépasse six heures.");
    }
    const layout = String(instance.layout ?? "full_bleed");
    if (!IMAGE_SEQUENCER_LAYOUTS.includes(layout)) fail("La mise en page du séquenceur n’est pas prise en charge.");
    if (!pacingModes.has(String(instance.pacing_mode ?? "fixed_cadence"))) {
      fail("Le mode de pacing du séquenceur n’est pas pris en charge.");
    }
    const cadenceUs = safeInteger(instance.cadence_us ?? 500_000, "La cadence du séquenceur", 1);
    if (cadenceUs < 250_000 || cadenceUs > 3_000_000) fail("La cadence du séquenceur est hors limites.");
    if (String(instance.motion_style ?? "none") !== "none") {
      fail("Le mouvement du séquenceur n’est pas encore pris en charge par ce rendu.");
    }
    if (String(instance.transition_style ?? "none") !== "none") {
      fail("La transition du séquenceur n’est pas encore prise en charge par ce rendu.");
    }
    if (String(instance.effect_style ?? "none") !== "none") {
      fail("L’effet du séquenceur n’est pas encore pris en charge par ce rendu.");
    }
    const accentColor = String(instance.accent_color ?? "#EF476F");
    if (!/^#[0-9a-f]{6}$/iu.test(accentColor)) fail("La couleur d’accent du séquenceur est invalide.");
    if (!Array.isArray(instance.slots) || instance.slots.length < 1 || instance.slots.length > MAX_COMPOSITION_ELEMENTS) {
      fail("Un séquenceur rendu doit contenir entre un et 10 000 slots.");
    }
    const track = resolveTrack(trackId);
    const slotIds = new Set();
    let cursorUs = startUs;
    const slots = instance.slots.map((slot, index) => {
      const slotId = String(slot?.slot_id ?? "");
      if (!safeId.test(slotId) || slotIds.has(slotId) || Number(slot?.index) !== index) {
        fail("Les slots du séquenceur doivent avoir des identifiants uniques et un ordre continu.");
      }
      slotIds.add(slotId);
      const duration = safeInteger(slot?.duration_us, "La durée d’un slot", 1);
      cursorUs += duration;
      if (!Number.isSafeInteger(cursorUs) || cursorUs > endUs) fail("Les slots dépassent le conteneur du séquenceur.");
      const projected = cell(slot, index);
      if (projected.assetId !== null && imageAssets.get(projected.assetId) !== 1) {
        fail("Un slot référence une image absente, dupliquée ou de type incorrect.");
      }
      return { ...projected, startUs: cursorUs - duration, endUs: cursorUs };
    });
    if (cursorUs !== endUs) fail("La somme des slots doit correspondre à la durée du séquenceur.");

    for (const slot of slots) {
      while (outputIds.has("seq-frame-" + generatedId)) generatedId += 1;
      const clipId = "seq-frame-" + generatedId;
      generatedId += 1;
      outputIds.add(clipId);
      const frame = layoutFrame(layout, slots, slot.index, accentColor);
      const assetIds = [...new Set(Object.values(frame)
        .flatMap((value) => Array.isArray(value) ? value : [value])
        .filter((value) => value && typeof value === "object" && value.assetId)
        .map((value) => value.assetId))];
      layers.push({
        kind: "sequencer",
        clipId,
        instanceId,
        slotId: slot.slotId,
        slotIndex: slot.index,
        assetIds,
        frame,
        cropMode: slot.cropMode,
        startUs: slot.startUs,
        endUs: slot.endUs,
        trackIndex: track.index,
        visible: track.visible !== false && !disabledClipIds.has(instanceId),
        order: instanceIndex * MAX_COMPOSITION_ELEMENTS + slot.index,
        keyframes: [],
      });
    }
  }
  return layers;
}

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/gu, (character) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;",
  })[character]);
}

/** Static layout markup only. Motion, transitions, and effect styles are deliberately not applied here. */
export function renderImageSequencerMarkup(frame, assetUrl) {
  const accent = String(frame?.accentColor ?? "#EF476F");
  if (!/^#[0-9a-f]{6}$/iu.test(accent)) fail("La couleur d’accent du séquenceur est invalide.");
  const tile = (item, style = "") => {
    const cellStyle = "position:relative;width:100%;height:100%;min-width:0;min-height:0;overflow:hidden;background:#0b2030;" + style;
    if (!item?.assetId) return "<div class=\"sequence-cell sequence-empty\" style=\"" + cellStyle + "\"></div>";
    const fit = item.cropMode === "contain" ? "contain" : "cover";
    const label = item.label
      ? "<span style=\"position:absolute;left:4%;bottom:4%;padding:3px 7px;border-radius:5px;background:#08111fcc;color:#fff;font:700 12px Arial,sans-serif\">"
        + escapeHtml(item.label) + "</span>"
      : "";
    return "<div class=\"sequence-cell\" style=\"" + cellStyle + "\"><img alt=\"\" draggable=\"false\" src=\""
      + escapeHtml(assetUrl(item.assetId)) + "\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:"
      + fit + "\">" + label + "</div>";
  };
  switch (frame.layout) {
    case "full_bleed":
      return tile(frame.active, "position:absolute;inset:0;");
    case "detail_pair":
      return "<div style=\"position:absolute;inset:0;display:grid;grid-template-columns:1.75fr 1fr;grid-template-rows:1fr 1fr;gap:1.2%;padding:1.2%;background:#07111b\">"
        + tile(frame.hero, "grid-row:1 / span 2;") + tile(frame.leftDetail) + tile(frame.rightDetail) + "</div>";
    case "collage_three":
      return "<div style=\"position:absolute;inset:0;display:grid;grid-template-columns:1.55fr 1fr;grid-template-rows:1fr 1fr;gap:1%;padding:1%;background:#07111b\">"
        + tile(frame.lead, "grid-row:1 / span 2;") + tile(frame.upperRight) + tile(frame.lowerRight) + "</div>";
    case "split_compare":
      return "<div style=\"position:absolute;inset:0;display:grid;grid-template-columns:1fr 1fr;gap:1%;padding:1%;background:#07111b\">"
        + tile(frame.left) + tile(frame.right) + "</div>";
    case "filmstrip":
      return "<div style=\"position:absolute;inset:0;display:grid;grid-template-rows:1fr 23%;gap:1%;padding:1%;background:#07111b\">"
        + tile(frame.hero) + "<div style=\"display:grid;grid-template-columns:repeat(3,1fr);gap:1%\">"
        + frame.thumbnails.map((item) => tile(item)).join("") + "</div></div>";
    case "annotated_card":
      return "<div style=\"position:absolute;inset:0;display:grid;place-items:center;background:#07111b;padding:5%\"><div style=\"position:relative;width:88%;height:88%;border:3px solid "
        + accent + ";box-shadow:0 0 0 12px " + accent + "22;border-radius:18px;overflow:hidden\">"
        + tile(frame.active) + "<span style=\"position:absolute;top:4%;left:4%;padding:6px 10px;border-radius:999px;background:#07111be8;color:#fff;font:800 16px Arial,sans-serif\">"
        + escapeHtml(frame.annotation || "DÉTAIL") + "</span></div></div>";
    case "timeline_axis":
      return tile(frame.active, "position:absolute;inset:0;")
        + "<div style=\"position:absolute;left:5%;right:5%;bottom:6%;height:12px;border-radius:99px;background:#08111fcc;overflow:hidden;border:1px solid #ffffff77\"><div style=\"height:100%;width:"
        + Math.round(frame.progress * 100) + "%;background:" + accent + "\"></div></div>"
        + "<span style=\"position:absolute;right:5%;bottom:9%;padding:4px 8px;border-radius:5px;background:#08111fcc;color:#fff;font:700 13px Arial,sans-serif\">"
        + frame.position + " / " + frame.total + "</span>";
    case "proof_stats":
      fail("Le layout proof_stats attend des données statistiques explicites.");
    case "reveal_cta":
      fail("Le layout reveal_cta attend un texte d’appel à l’action explicite.");
    default:
      fail("La mise en page du séquenceur n’est pas prise en charge.");
  }
}
