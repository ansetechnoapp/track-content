import type { MotionTemplateDefinition, TemplateVideoDraft } from "../motion-template-catalog.ts";
import type { MotionHyperFramesSlot } from "./types.ts";
import { motionHyperFramesDurationFor } from "./timing.ts";

const FALLBACK_COLORS = ["#16212b", "#29233d", "#1d342f", "#3a2528", "#202a43"];

function escapeHtml(value: unknown): string {
  return String(value ?? "").replace(/[&<>"']/gu, (character) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[character] || character);
}

function color(value: string, fallback: string): string {
  return /^#[0-9a-f]{6}$/iu.test(value) ? value : fallback;
}

function assetUrl(mediaBaseUrl: string, assetId: string): string {
  if (!mediaBaseUrl || !assetId) return "";
  const baseUrl = typeof document === "undefined" ? "http://127.0.0.1" : document.baseURI;
  const url = new URL(mediaBaseUrl, baseUrl);
  url.pathname = `${url.pathname.replace(/\/$/u, "")}/${encodeURIComponent(assetId)}`;
  return url.toString();
}

function media(slot: MotionHyperFramesSlot, index: number): string {
  return slot.mediaUrl
    ? `<img class="motion-visual-media" data-motion-target="image" data-motion-index="${index}" src="${escapeHtml(slot.mediaUrl)}" alt="" style="object-fit:${slot.cropMode === "contain" ? "contain" : "cover"}" />`
    : `<div class="motion-visual-media motion-placeholder absolute inset-0 flex flex-col items-center justify-center text-center" data-layout-ignore data-motion-target="image" data-motion-index="${index}" style="background:linear-gradient(145deg,${FALLBACK_COLORS[index % FALLBACK_COLORS.length]},#080a12);font-family:Arial,sans-serif"><span class="motion-placeholder-shape" style="width:52%;height:30%;min-height:34px;border:2px solid rgba(255,255,255,.2);border-radius:30px;background:linear-gradient(135deg,rgba(239,71,111,.45),rgba(17,138,178,.2));transform:rotate(${(index % 3) - 1}deg)"></span><strong style="margin-top:18px;color:rgba(255,255,255,.78);font-size:24px;font-weight:700;letter-spacing:2px">IMAGE ${String(slot.index || index + 1).padStart(2, "0")}</strong><small style="margin-top:7px;color:rgba(255,255,255,.56);font-size:17px;letter-spacing:1.4px;text-transform:uppercase">Aperçu de structure</small></div>`;
}

function visualCard(slot: MotionHyperFramesSlot, index: number, className = ""): string {
  return `<div class="motion-visual relative min-w-0 overflow-hidden ${className}">${media(slot, index)}</div>`;
}

function neighbor(slots: MotionHyperFramesSlot[], index: number, offset: number, wrapNext = true): MotionHyperFramesSlot {
  if (offset > 0 && wrapNext && index + offset >= slots.length) return slots[0];
  return slots[Math.max(0, Math.min(slots.length - 1, index + offset))] || slots[0];
}

function effectOverlay(template: MotionTemplateDefinition, accent: string): string {
  const { effect, motionProfile: profile } = template;
  const x = 50 + profile.x * 29;
  const y = 50 + profile.y * 25;
  const pulse = .3 + Math.sin(profile.phase * Math.PI) * (.055 + profile.intensity * .025);
  const common = "motion-effect-overlay absolute inset-0";
  // `data-layout-allow-occlusion` se lit du côté du texte (ancêtre le plus proche), pas
  // du côté de la couche couvrante : un calque décoratif portant cet attribut ne waive
  // rien. Les textes volontairement sous les voiles globaux sont marqués à leur niveau.
  const overlayAttributes = ' aria-hidden="true"';
  switch (effect) {
    case "product-clean":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;background:linear-gradient(${116 + profile.x * 14}deg,rgba(255,255,255,.13),transparent ${28 + profile.intensity * 4}%,transparent 72%,rgba(255,255,255,.08))"></div>`;
    case "local-warm":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;background:radial-gradient(circle at ${x}% ${y}%,rgba(255,184,91,.27),transparent ${34 + profile.intensity * 4}%),linear-gradient(180deg,rgba(127,52,18,.08),rgba(83,29,8,.18));mix-blend-mode:screen"></div>`;
    case "tutorial-blueprint":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;opacity:.36;background-image:linear-gradient(rgba(127,205,255,.24) 1px,transparent 1px),linear-gradient(90deg,rgba(127,205,255,.24) 1px,transparent 1px);background-size:${64 + Math.round(profile.intensity * 12)}px ${64 + Math.round(profile.intensity * 12)}px;border:2px solid rgba(127,205,255,.34)"></div>`;
    case "transformation-flash":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;opacity:${pulse};background:linear-gradient(90deg,${accent}66,transparent 40%,rgba(126,225,255,.35));mix-blend-mode:screen"></div>`;
    case "data-grid":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;opacity:.38;background-image:linear-gradient(90deg,rgba(198,238,255,.22) 1px,transparent 1px),linear-gradient(rgba(198,238,255,.18) 1px,transparent 1px);background-size:90px 90px;box-shadow:inset 0 0 120px rgba(2,13,34,.66)"></div>`;
    case "testimonial-glow":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;background:radial-gradient(circle at ${x}% ${y}%,${accent}42,transparent 23%),radial-gradient(circle at ${100 - x}% ${100 - y}%,rgba(255,218,147,.28),transparent 26%);mix-blend-mode:screen"></div>`;
    case "travel-film":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;opacity:.42;background-image:repeating-radial-gradient(circle at 17% 21%,rgba(255,255,255,.19) 0 1px,transparent 1px 4px);background-size:7px 7px;box-shadow:inset 0 0 150px rgba(54,24,9,.5)"></div>`;
    case "estate-editorial":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;background:linear-gradient(115deg,rgba(255,255,255,.24),transparent 29%),radial-gradient(circle at 50% 35%,transparent 38%,rgba(17,29,43,.35) 100%)"></div>`;
    case "recipe-macro":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;background:radial-gradient(circle at 64% 42%,rgba(255,198,84,.24),transparent 34%),linear-gradient(0deg,rgba(116,31,7,.2),transparent 45%);mix-blend-mode:screen"></div>`;
    case "fitness-pulse":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;display:flex;align-items:center;justify-content:center;opacity:${pulse}"><span class="motion-fitness-ring" style="width:600px;height:600px;border:6px solid ${accent};border-radius:50%;transform:scale(${.7 + (Math.sin(profile.phase * Math.PI) + 1) * .12})"></span></div>`;
    case "launch-neon":
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;opacity:.48;background-image:linear-gradient(${accent}55 1px,transparent 1px),linear-gradient(90deg,rgba(70,233,255,.34) 1px,transparent 1px);background-size:78px 78px;box-shadow:inset 0 0 130px ${accent}70"></div>`;
    default:
      return `<div class="${common}"${overlayAttributes} style="pointer-events:none;background:linear-gradient(180deg,rgba(7,10,21,.32),transparent 42%,rgba(7,10,21,.5))"></div>`;
  }
}

function automationMarkup(template: MotionTemplateDefinition, draft: TemplateVideoDraft, accent: string): string {
  const mode = template.automation.mode;
  if (mode === "standard-story") return "";
  const label = escapeHtml(draft.automationText || draft.automationAnchor || "EFFET AUTOMATISÉ");
  const badge = `<div class="motion-automation-overlay absolute inset-0" data-layout-allow-occlusion data-automation-mode="${mode}" style="--motion-accent:${accent}"><div class="motion-automation-badge">${label}</div>`;
  switch (mode) {
    case "occlusion-portal":
      return `${badge}<div class="motion-auto-occlusion"></div><div class="motion-auto-orb"></div></div>`;
    case "material-reveal":
      return `${badge}${[0, 1, 2].map((index) => `<div class="motion-auto-material" data-auto-index="${index}"></div>`).join("")}</div>`;
    case "temporal-echo":
      return `${badge}${[0, 1, 2].slice(0, 1 + draft.automationVariant).map((index) => `<div class="motion-auto-echo" data-auto-index="${index}"></div>`).join("")}</div>`;
    case "visual-autopsy":
      return `${badge}<div class="motion-auto-autopsy"></div>${[0, 1, 2].map((index) => `<div class="motion-auto-box" data-auto-index="${index}"></div>`).join("")}</div>`;
    case "trajectory-map":
      return `${badge}<div class="motion-auto-trajectory"></div>${[0, 1, 2].map((index) => `<div class="motion-auto-node" data-auto-index="${index}"></div>`).join("")}</div>`;
    case "mirror-future":
      return `${badge}<div class="motion-auto-mirror-line"></div><div class="motion-auto-mirror-box"></div><span class="motion-auto-mirror-label"></span></div>`;
    case "causal-loop":
      return `${badge}<div class="motion-auto-loop"></div><div class="motion-auto-arrow"></div></div>`;
    case "surface-scan":
      return `${badge}<div class="motion-auto-scanline"></div><div class="motion-auto-grid"></div></div>`;
    case "radial-recompose":
      return `${badge}<div class="motion-auto-center"></div>${Array.from({ length: 8 }, (_, index) => `<div class="motion-auto-ray" data-auto-index="${index}"></div>`).join("")}</div>`;
    case "gravity-shift":
      return `${badge}<div class="motion-auto-axis"></div>${[0, 1, 2, 3].map((index) => `<div class="motion-auto-particle" data-auto-index="${index}"></div>`).join("")}</div>`;
    case "object-witness":
      return `${badge}<div class="motion-auto-witness"></div><div class="motion-auto-witness-line"></div><span class="motion-auto-witness-label">OBJET TÉMOIN · VERROUILLÉ</span></div>`;
    case "seam-stitch":
      return `${badge}<div class="motion-auto-seam"></div><div class="motion-auto-seam-cursor"></div></div>`;
    default:
      return `${badge}</div>`;
  }
}

function layoutContent(template: MotionTemplateDefinition, draft: TemplateVideoDraft, slot: MotionHyperFramesSlot, index: number, total: number, slots: MotionHyperFramesSlot[], backgroundVideoUrl: string): string {
  const caption = escapeHtml(slot.caption || draft.subtitle || slot.role || template.name);
  const role = escapeHtml(slot.role || "Visuel");
  const accent = color(draft.accent, template.defaultAccent);
  const position = `${String(index + 1).padStart(2, "0")} / ${String(total).padStart(2, "0")}`;
  const previous = neighbor(slots, index, -1);
  const next = neighbor(slots, index, 1, template.id !== "explainer-vertical-modular");
  const previousIndex = Math.max(0, index - 1);
  const nextIndex = (index + 1) % Math.max(1, total);

  if (template.id === "audio-centered-cards") {
    const background = backgroundVideoUrl
      ? ""
      : visualCard(slot, index, "h-full w-full");
    const cardCaption = escapeHtml(slot.caption || slot.role);
    return `<div class="motion-layout motion-audio-card grid place-items-center p-[7%]"><div class="motion-audio-background absolute inset-0">${background}<div class="motion-audio-bg-shade absolute inset-0" aria-hidden="true"></div></div><article class="motion-audio-copy relative z-10 grid w-[78%] min-h-[31%] content-center gap-0 rounded-[30px] border p-[5%_6%] text-white" data-layout-allow-occlusion style="--motion-accent:${accent}"><header class="flex items-center justify-between text-[18px] font-black uppercase tracking-[3px] text-[var(--motion-accent)]"><span>${role.slice(0, 24)}</span><span>${String(index + 1).padStart(2, "0")}</span></header><h1 class="mt-[22px] text-[60px] font-black leading-[1.04]">${cardCaption}</h1><div class="motion-waveform mt-[30px] flex h-[46px] items-end gap-[6px]" aria-hidden="true">${Array.from({ length: 28 }, (_, bar) => `<i data-wave-index="${bar}" data-wave-slot="${index}"></i>`).join("")}</div><small class="mt-[22px] uppercase tracking-[1.8px] text-white/60">Audio · texte · image / vidéo</small></article></div>`;
  }

  if (template.id === "explainer-vertical-modular") {
    const phase = index / Math.max(1, total - 1) < .18 ? "QUESTION" : index / Math.max(1, total - 1) < .48 ? "MÉCANISME" : index / Math.max(1, total - 1) < .78 ? "EXEMPLE" : "CONCLUSION";
    return `<div class="motion-layout motion-explainer grid grid-rows-[67%_6px_22%] gap-0 bg-[#081a2b] p-7"><div class="motion-explainer-outline absolute inset-[18px] rounded-[28px] border" data-layout-ignore style="border-color:${accent}55"></div><div class="motion-explainer-hero relative overflow-hidden rounded-[1.6rem] border-2" data-layout-allow-occlusion style="border-color:${accent}">${visualCard(slot, index, "h-full w-full")}<div class="motion-explainer-shade absolute inset-0" aria-hidden="true"></div><span class="absolute left-6 top-6 rounded-full px-4 py-2 text-xs font-black tracking-widest text-slate-950" style="background:${accent}">${phase}</span><span class="absolute right-6 top-6 rounded-full border border-white/40 bg-black/60 px-4 py-2 text-xs font-bold">${position}</span><div class="absolute inset-x-7 bottom-7"><small class="font-black tracking-[0.2em]" style="color:${accent}">${role}</small>${slot.caption ? `<h2 class="mt-2 text-3xl font-black text-white">${escapeHtml(slot.caption)}</h2>` : ""}</div></div><div class="motion-explainer-progress rounded-full bg-white/20" data-layout-ignore><i style="--progress:${((index + 1) / total) * 100}%;--motion-accent:${accent}"></i></div><div class="motion-explainer-neighbors grid grid-cols-[1fr_1.35fr_1fr] gap-2" data-layout-allow-occlusion>${[previous, slot, next].map((near, nearIndex) => `<div class="relative min-h-0 overflow-hidden rounded-xl border ${nearIndex === 1 ? "border-2" : "border"}" style="border-color:${nearIndex === 1 ? accent : "#ffffff38"}">${visualCard(near, near.index - 1, "h-full w-full")}<small class="absolute bottom-2 left-2 rounded bg-black/75 px-2 py-1 font-bold text-white">${nearIndex === 0 ? "AVANT" : nearIndex === 1 ? "ACTUEL" : "APRÈS"}</small></div>`).join("")}</div></div>`;
  }

  switch (template.layout) {
    case "detail-pair":
      return `<div class="motion-layout motion-detail grid grid-rows-[68%_32%] gap-[5px] bg-[#0b1018]">${visualCard(slot, index, "h-full w-full")}<div class="grid grid-cols-2 gap-[5px]">${visualCard(previous, previousIndex, "h-full w-full")}${visualCard(next, nextIndex, "h-full w-full")}</div></div>`;
    case "collage-three":
      return `<div class="motion-layout motion-collage grid grid-cols-[1.35fr_1fr] grid-rows-2 gap-2 bg-[#0b1018] p-[26px]"><div class="row-span-2 overflow-hidden rounded-[20px]">${visualCard(slot, index, "h-full w-full")}</div><div class="overflow-hidden rounded-[20px]">${visualCard(next, nextIndex, "h-full w-full")}</div><div class="overflow-hidden rounded-[20px]">${visualCard(previous, previousIndex, "h-full w-full")}</div></div>`;
    case "split-compare":
      return `<div class="motion-layout motion-split grid grid-cols-2 gap-[5px] bg-[#0b1018]">${visualCard(slot, index, "h-full w-full")}${visualCard(next, nextIndex, "h-full w-full")}</div>`;
    case "filmstrip":
      return `<div class="motion-layout motion-filmstrip grid grid-rows-[1fr_23%] gap-4 bg-[#0b1018] py-[5%]"><div class="relative min-h-0">${visualCard(slot, index, "h-full w-full")}</div><div class="grid grid-cols-3 gap-2 overflow-hidden px-[26px]">${[previous, slot, next].map((frame, frameIndex) => `<div class="motion-film-cell h-full overflow-hidden rounded-[14px]" style="border:${frameIndex === 1 ? `4px solid ${accent}` : "2px solid rgba(255,255,255,.18)"}">${visualCard(frame, frame.index - 1, "h-full w-full")}</div>`).join("")}</div></div>`;
    case "annotated-card":
      return `<div class="motion-layout motion-annotated bg-[#0b1018] p-[30px]"><div class="absolute inset-0 overflow-hidden rounded-[24px]">${visualCard(slot, index, "h-full w-full")}</div><span class="motion-focus-ring" data-layout-ignore aria-hidden="true"></span></div>`;
    case "timeline":
      return `<div class="motion-layout motion-timeline"><div class="absolute inset-0">${visualCard(slot, index, "h-full w-full")}</div><div class="motion-timeline-track absolute bottom-[112px] left-[70px] right-[70px]" data-layout-ignore><i style="--progress:${((index + 1) / total) * 100}%"></i></div></div>`;
    case "proof-stats":
      return `<div class="motion-layout motion-proof"><div class="absolute inset-0">${visualCard(slot, index, "h-full w-full")}</div><div class="motion-proof-stat" data-layout-allow-occlusion style="--motion-accent:${accent}">${String(Math.round(((index + 1) / total) * 100)).padStart(2, "0")} %</div></div>`;
    case "reveal-cta":
      return `<div class="motion-layout motion-reveal"><div class="absolute inset-0">${visualCard(slot, index, "h-full w-full")}</div><div class="motion-reveal-gradient absolute inset-0" aria-hidden="true" style="--motion-accent:${accent}"></div></div>`;
    case "full-bleed":
    default:
      return `<div class="motion-layout motion-full-bleed"><div class="absolute inset-0">${visualCard(slot, index, "h-full w-full")}</div></div>`;
  }
}

export function buildMotionTemplateMarkup(template: MotionTemplateDefinition, draft: TemplateVideoDraft, slots: MotionHyperFramesSlot[], durationSeconds: number, mediaBaseUrl: string, fps = 30): string {
  const accent = color(draft.accent, template.defaultAccent);
  const background = color(draft.background, template.defaultBackground);
  const backgroundVideoUrl = template.id === "audio-centered-cards" && draft.backgroundMode === "video"
    ? assetUrl(mediaBaseUrl, draft.backgroundVideoAssetId)
    : "";
  const loopDuration = draft.backgroundVideoDurationSeconds > 0
    ? motionHyperFramesDurationFor(draft.backgroundVideoDurationSeconds, fps)
    : durationSeconds;
  const backgroundVideoCount = backgroundVideoUrl && draft.backgroundVideoDurationSeconds > 0
    ? Math.max(1, Math.ceil(durationSeconds / loopDuration))
    : backgroundVideoUrl ? 1 : 0;
  const backgroundVideo = Array.from({ length: backgroundVideoCount }, (_, index) => {
    const start = draft.backgroundVideoDurationSeconds > 0 ? index * loopDuration : 0;
    const clipDuration = Math.min(loopDuration, durationSeconds - start);
    return `<video id="motion-background-video-${index}" class="clip motion-background-video" src="${escapeHtml(backgroundVideoUrl)}" data-start="${start.toFixed(4)}" data-duration="${clipDuration.toFixed(4)}" data-media-start="0" data-track-index="2" muted playsinline></video>`;
  }).join("");
  const scenes = slots.map((slot, index) => {
    const sceneDuration = slot.duration;
    const body = layoutContent(template, draft, slot, index, slots.length, slots, backgroundVideoUrl);
    const previousBody = index ? layoutContent(template, draft, slots[index - 1], index - 1, slots.length, slots, backgroundVideoUrl) : "";
    const captionText = slot.caption || draft.subtitle;
    const isAudioCard = template.id === "audio-centered-cards";
    const progressBars = Array.from({ length: Math.min(18, slots.length) }, (_, bar) => `<span class="motion-segment ${bar <= index % 18 ? "active" : ""}" style="--motion-accent:${accent}"></span>`).join("");
    const shade = `<div class="motion-global-vignette absolute inset-0" aria-hidden="true"></div>`;
    const overlay = effectOverlay(template, accent);
    const automation = automationMarkup(template, draft, accent);
    const titleOverlay = `<div class="motion-title-row absolute z-30 flex items-center justify-between" style="--motion-accent:${accent};left:${isAudioCard ? "6%" : "72px"};right:${isAudioCard ? "6%" : "72px"};top:${isAudioCard ? "5%" : "82px"}"><span>${isAudioCard ? "AUDIO / CARDS" : "TRACK / TEMPLATE"}</span><span class="motion-title-count">${String(index + 1).padStart(3, "0")} / ${slots.length}</span></div>`;
    const footer = `<div class="motion-global-footer absolute z-30" style="left:${isAudioCard ? "6%" : "72px"};right:${isAudioCard ? "6%" : "72px"};bottom:${isAudioCard ? "5%" : "88px"}">${!isAudioCard && draft.showSubtitles && captionText ? `<div class="motion-subtitle" style="--motion-accent:${accent}">${escapeHtml(captionText)}</div>` : ""}<div class="motion-segments">${progressBars}</div></div>`;
    const transitionPrevious = previousBody ? `<div class="motion-scene-layer motion-scene-previous absolute inset-0" data-layout-allow-overflow>${previousBody}</div>` : "";
    const transitionFlash = template.transition === "frame-flash" ? `<div class="motion-frame-flash absolute inset-0" data-layout-ignore aria-hidden="true"></div>` : "";
    const sceneBackground = backgroundVideoUrl ? "transparent" : background;
    return `<section id="motion-scene-${index}" class="clip motion-scene absolute inset-0 overflow-hidden" data-start="${slot.start.toFixed(4)}" data-duration="${sceneDuration.toFixed(4)}" data-track-index="1" data-scene-index="${index}" data-motion="${template.motion}" data-transition="${template.transition}" data-effect="${template.effect}" data-automation="${template.automation.mode}" style="--motion-accent:${accent};--motion-background:${sceneBackground}">${transitionPrevious}<div class="motion-scene-layer motion-scene-current absolute inset-0" data-layout-allow-overflow>${body}</div>${transitionFlash}${overlay}${automation}${shade}${titleOverlay}${footer}<div class="motion-global-percent absolute bottom-[22px] right-[28px] z-40">0%</div></section>`;
  }).join("");
  const voiceUrl = assetUrl(mediaBaseUrl, draft.voiceAssetId);
  const audio = voiceUrl
    ? `<audio id="motion-template-audio" src="${escapeHtml(voiceUrl)}" data-start="0" data-duration="${durationSeconds}" data-track-index="10" data-volume="1"></audio>`
    : "";
  return `${backgroundVideo}${audio}${scenes}`;
}

export { escapeHtml };
