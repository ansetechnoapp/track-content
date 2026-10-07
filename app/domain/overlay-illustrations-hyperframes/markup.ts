import type { OverlayBar, OverlayElements, OverlayHyperFramesProps, OverlaySceneData, OverlayStep } from "./types.ts";

export function escapeMarkup(value: unknown): string {
  return String(value ?? "").replace(/[&<>"']/gu, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[character] || character);
}

function safeColor(value: unknown, fallback: string): string {
  const candidate = String(value || "").trim();
  return /^#[\da-f]{3,8}$/iu.test(candidate) ? candidate : fallback;
}

function numberValue(elements: OverlayElements, key: string, fallback: number): number {
  const parsed = Number(elements[key]);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function textValue(elements: OverlayElements, key: string, fallback = ""): string {
  return String(elements[key] ?? fallback);
}

function positionClass(value = "bottom"): string {
  const allowed = new Set(["center", "bottom", "top", "top-left", "top-right", "bottom-left", "bottom-right"]);
  const normalized = allowed.has(value) ? value : "bottom";
  return `overlay-${normalized}`;
}

function card(content: string, accent: string, extraStyle = ""): string {
  const style = `--accent:${accent}${extraStyle ? `;${extraStyle}` : ""}`;
  return `<section class="overlay-card" style="${style}">${content}</section>`;
}

function counterMarkup(scene: OverlaySceneData): string {
  const el = scene.elements;
  const rings = [0, 1, 2].map((index) => `<i class="overlay-ring-pulse" data-ring="${index}" style="border-color:${index % 2 ? safeColor(scene.accent2, "#A78BFA") : safeColor(scene.accent, "#7CE7D2")}"></i>`).join("");
  const silhouettes = Array.from({ length: 5 }, (_, index) => `<svg class="overlay-small-person" data-person="${index}" viewBox="0 0 54 64" style="opacity:0;transform:scale(.001)"><circle cx="27" cy="16" r="12" fill="${safeColor(scene.ink, "#F8FAFC")}" opacity=".92"/><path d="M6 62 C6 42,48 42,48 62 Z" fill="${safeColor(scene.ink, "#F8FAFC")}" opacity=".92"/>${index === 4 ? `<path d="M14 6 L20 0 L27 5 L34 0 L40 6 L27 3 Z" fill="${safeColor(scene.accent, "#7CE7D2")}"/>` : ""}</svg>`).join("");
  return `<div class="overlay-counter" data-counter style="opacity:0;transform:scale(.001)"><div style="position:relative;width:190px;height:190px;margin-bottom:-34px">${rings}</div>${card(`<div class="overlay-font" style="font-size:30px;letter-spacing:6px;color:${safeColor(scene.accent2, "#A78BFA")};opacity:.9">${escapeMarkup(textValue(el, "kicker", "OBJECTIF"))}</div><div class="overlay-mono" data-count style="font-size:150px;font-weight:800;color:${safeColor(scene.ink, "#F8FAFC")};line-height:1.05">0</div><div class="overlay-font" style="font-size:40px;font-weight:700;color:${safeColor(scene.accent, "#7CE7D2")};letter-spacing:4px">${escapeMarkup(textValue(el, "unit", "UTILISATEURS"))}</div>`, safeColor(scene.accent, "#7CE7D2"), "text-align:center")}<div style="display:flex;gap:18px;align-items:flex-end">${silhouettes}</div></div>`;
}

function badgeMarkup(scene: OverlaySceneData): string {
  const el = scene.elements;
  const day = numberValue(el, "day", 20);
  const total = Math.max(1, numberValue(el, "totalDays", 90));
  const ticker = textValue(el, "ticker", "ACQUISITION UTILISATEUR");
  const cards = [2, 1, 0].map((index) => `<div data-stack="${index}" style="position:absolute;inset:0;border-radius:22px;border:3px solid ${safeColor(scene.accent2, "#A78BFA")};background:rgba(8,12,20,.5);transform:translate(${index * 14}px,${index * -12}px) rotate(${(index - 1) * 4}deg);opacity:${.5 - index * .12};display:flex;align-items:center;justify-content:center;font-family:"Segoe UI",Arial,sans-serif;font-size:30px;font-weight:800;letter-spacing:3px;color:${safeColor(scene.ink, "#F8FAFC")}">${index === 0 ? escapeMarkup(textValue(el, "stackLabel", "CHALLENGE 5K MRR")) : ""}</div>`).join("");
  return `<div data-badge-root style="display:flex;align-items:center;gap:40px;opacity:0;transform:rotate(-16deg)"><div style="position:relative;width:340px;height:220px">${cards}</div><div style="position:relative;width:220px;height:220px"><svg width="220" height="220" viewBox="0 0 220 220"><circle cx="110" cy="110" r="92" stroke="rgba(255,255,255,.18)" stroke-width="14" fill="rgba(8,12,20,.55)"/><circle data-ring-progress cx="110" cy="110" r="92" stroke="${safeColor(scene.accent, "#7CE7D2")}" stroke-width="14" fill="none" stroke-linecap="round" stroke-dasharray="578.053" stroke-dashoffset="578.053" transform="rotate(-90 110 110)"/></svg><div style="position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;font-family:Consolas,monospace;color:${safeColor(scene.ink, "#F8FAFC")}"><div style="font-size:26px;letter-spacing:3px;color:${safeColor(scene.accent2, "#A78BFA")}">JOUR</div><div style="font-size:64px;font-weight:800">${day}/${total}</div><div style="font-size:30px;font-weight:700;color:${safeColor(scene.accent, "#7CE7D2")}">${numberValue(el, "pct", 22)}%</div></div></div><div data-ticker-root class="overlay-font" style="font-size:34px;font-weight:800;letter-spacing:3px;color:${safeColor(scene.ink, "#F8FAFC")};background:linear-gradient(90deg,rgba(124,231,210,0) 0%,${safeColor(scene.accent, "#7CE7D2")}00 100%);border-radius:14px;padding:12px 26px;border:2px solid ${safeColor(scene.accent, "#7CE7D2")};min-height:40px"><span data-ticker></span><span data-caret>▌</span><span data-ticker-source hidden>${escapeMarkup(ticker)}</span></div></div>`;
}

function stairsMarkup(scene: OverlaySceneData): string {
  const el = scene.elements;
  const steps: OverlayStep[] = Array.isArray(el.steps) ? el.steps : [{ label: "5", tag: "gratuit" }, { label: "100", tag: "mixte" }, { label: "1000+", tag: "scalable" }];
  const parts = steps.map((step, index) => {
    const x = 90 + index * 320;
    const y = 450 - index * 130;
    return `<g data-step="${index}" data-x="${x}" data-y="${y}" opacity="0" transform="translate(${x},${y}) scale(.001)"><rect x="0" y="0" width="300" height="110" rx="18" fill="rgba(8,12,20,.6)" stroke="${index === 2 ? safeColor(scene.accent, "#7CE7D2") : safeColor(scene.accent2, "#A78BFA")}" stroke-width="6"/><text x="150" y="68" text-anchor="middle" font-family="Consolas,monospace" font-size="56" font-weight="800" fill="${safeColor(scene.ink, "#F8FAFC")}">${escapeMarkup(step.label)}</text><g transform="translate(130,-58)"><circle cx="20" cy="16" r="13" fill="${safeColor(scene.accent, "#7CE7D2")}"/><path d="M4 56 C4 34,36 34,36 56 Z" fill="${safeColor(scene.accent, "#7CE7D2")}"/></g>${step.tag ? `<g data-tag="${index}" opacity="0" transform="translate(60,124) scale(.001)"><rect width="180" height="40" rx="12" fill="${safeColor(scene.accent2, "#A78BFA")}" opacity=".92"/><text x="90" y="28" text-anchor="middle" font-family="Arial,sans-serif" font-size="24" font-weight="800" fill="#0B1220">${escapeMarkup(step.tag)}</text></g>` : ""}</g>`;
  }).join("");
  return `<svg class="overlay-stair-svg" viewBox="0 0 1100 640"><line data-base x1="60" y1="560" x2="1040" y2="560" stroke="${safeColor(scene.accent, "#7CE7D2")}" stroke-width="8" stroke-linecap="round" stroke-dasharray="980" stroke-dashoffset="980"/>${parts}<g data-flag opacity="0" transform="translate(1010,170) scale(.001)"><line x1="0" y1="0" x2="0" y2="110" stroke="${safeColor(scene.ink, "#F8FAFC")}" stroke-width="6" stroke-linecap="round"/><path data-flag-cloth d="M0 8 Q40 8 80 8 L80 58 Q40 58 0 58 Z" fill="${safeColor(scene.accent, "#7CE7D2")}"/><text x="40" y="42" text-anchor="middle" font-family="Consolas,monospace" font-size="26" font-weight="800" fill="#0B1220">${escapeMarkup(textValue(el, "flagLabel", "1000+"))}</text></g></svg>`;
}

function statusMarkup(scene: OverlaySceneData): string {
  const el = scene.elements;
  const dots = [0, 1, 2].map((index) => `<i data-status-dot="${index}" style="width:10px;height:10px;border-radius:50%;background:${safeColor(scene.accent2, "#A78BFA")};opacity:.4"></i>`).join("");
  return `<div data-status-root style="position:relative;transform:translateX(620px);opacity:0"><section class="overlay-card overlay-status-card" style="--accent:${safeColor(scene.accent, "#7CE7D2")};transform:rotate(2.48deg)"><div style="font-size:96px;line-height:1">📱</div><div data-badge style="margin:18px auto 0;display:inline-block;font-family:Arial,sans-serif;font-size:30px;font-weight:800;letter-spacing:2px;color:#0B1220;background:${safeColor(scene.accent, "#7CE7D2")};border-radius:12px;padding:10px 22px;transform:scale(.001);opacity:0">${escapeMarkup(textValue(el, "badge", "ENVOYÉ À APPLE"))}</div><div data-status style="margin-top:22px;font-family:Arial,sans-serif;font-size:26px;font-weight:700;color:${safeColor(scene.ink, "#F8FAFC")};border:2px solid ${safeColor(scene.accent2, "#A78BFA")};border-radius:999px;padding:12px 24px;display:inline-flex;align-items:center;gap:12px;transform:scale(.001);opacity:0">${escapeMarkup(textValue(el, "status", "EN ATTENTE DE VÉRIFICATION"))}<span class="overlay-ellipsis">${dots}</span></div></section><div data-clocks style="opacity:0;transform:scale(.001)"><div data-clock="0" style="position:absolute;left:-70px;top:-40px;font-size:54px">⏰</div><div data-clock="1" style="position:absolute;left:560px;top:40px;font-size:54px">⏰</div><div style="position:absolute;right:-36px;top:-54px;font-family:Consolas,monospace;font-size:44px;font-weight:800;color:${safeColor(scene.ink, "#F8FAFC")};background:rgba(8,12,20,.65);border:3px solid ${safeColor(scene.accent2, "#A78BFA")};border-radius:16px;padding:8px 18px">${escapeMarkup(textValue(el, "dayCounter", "J+5"))}</div></div></div>`;
}

function compareMarkup(scene: OverlaySceneData): string {
  const el = scene.elements;
  const bars: OverlayBar[] = Array.isArray(el.bars) ? el.bars : [];
  const maxValue = Number(el.maxValue) > 0 ? Number(el.maxValue) : Math.max(...bars.map((bar) => Number(bar.value) || 0), 1) * 1.18;
  const best = bars.length ? (Boolean(el.lowerIsBetter) ? Math.min(...bars.map((bar) => Number(bar.value) || 0)) : Math.max(...bars.map((bar) => Number(bar.value) || 0))) : 0;
  const rows = bars.map((bar, index) => {
    const value = Number(bar.value) || 0;
    const top = value === best;
    return `<div data-bar-row="${index}" data-value="${value}" data-top="${top}" style="display:flex;align-items:center;gap:18px;opacity:0"><div style="width:300px;font-family:Arial,sans-serif;font-size:26px;font-weight:700;color:${safeColor(scene.ink, "#F8FAFC")};text-align:right">${escapeMarkup(bar.label)}</div><div class="overlay-bar-track"><div data-bar-fill="${index}" class="overlay-bar-fill" style="background:${top ? safeColor(scene.accent, "#7CE7D2") : safeColor(scene.accent2, "#A78BFA")};opacity:${top ? 1 : .7}"></div></div><div data-bar-value="${index}" style="width:220px;font-family:Consolas,monospace;font-size:34px;font-weight:800;color:${top ? safeColor(scene.accent, "#7CE7D2") : safeColor(scene.ink, "#F8FAFC")}">0</div></div>`;
  }).join("");
  return `<div data-compare-root style="width:1220px;opacity:0;transform:translateX(-90px)">${card(`<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:24px"><div style="font-family:Arial,sans-serif;font-size:32px;font-weight:800;letter-spacing:4px;color:${safeColor(scene.accent2, "#A78BFA")}">${escapeMarkup(textValue(el, "title"))}</div>${el.delta ? `<div style="font-family:Consolas,monospace;font-size:28px;font-weight:800;color:#0B1220;background:${safeColor(scene.accent, "#7CE7D2")};border-radius:12px;padding:6px 18px">${escapeMarkup(el.delta)}</div>` : ""}</div><div style="display:flex;flex-direction:column;gap:20px">${rows}</div>`, safeColor(scene.accent, "#7CE7D2"), "width:100%")}</div>`;
}

function statMarkup(scene: OverlaySceneData): string {
  const el = scene.elements;
  const prefix = textValue(el, "prefix");
  const suffix = textValue(el, "suffix");
  return `<div data-stat-root style="opacity:0;transform:translateY(40px)">${card(`<div style="font-family:Arial,sans-serif;font-size:30px;font-weight:800;letter-spacing:5px;color:${safeColor(scene.accent2, "#A78BFA")};margin-bottom:10px">${escapeMarkup(textValue(el, "kicker"))}</div><div class="overlay-stat-number"><span style="font-family:Consolas,monospace;font-size:128px;font-weight:800;line-height:1;color:${safeColor(scene.accent, "#7CE7D2")}">${escapeMarkup(prefix)}</span><span data-stat-value style="font-family:Consolas,monospace;font-size:128px;font-weight:800;line-height:1;color:${safeColor(scene.ink, "#F8FAFC")}">0</span><span style="font-family:Consolas,monospace;font-size:56px;font-weight:800;color:${safeColor(scene.ink, "#F8FAFC")}">${escapeMarkup(textValue(el, "unit"))}</span>${suffix ? `<span style="font-family:Consolas,monospace;font-size:40px;font-weight:800;color:${safeColor(scene.accent, "#7CE7D2")}">${escapeMarkup(suffix)}</span>` : ""}</div><div data-underline style="margin-top:18px;height:6px;width:0;background:${safeColor(scene.accent, "#7CE7D2")};border-radius:3px;opacity:.85"></div>${el.caption ? `<div style="margin-top:16px;font-family:Arial,sans-serif;font-size:30px;font-weight:600;color:${safeColor(scene.ink, "#F8FAFC")};opacity:.85">${escapeMarkup(el.caption)}</div>` : ""}`, safeColor(scene.accent, "#7CE7D2"))}</div>`;
}

export function buildOverlaySceneMarkup(scene: OverlaySceneData): string {
  const content = scene.kind === "counter" ? counterMarkup(scene)
    : scene.kind === "badge" ? badgeMarkup(scene)
      : scene.kind === "stairs" ? stairsMarkup(scene)
        : scene.kind === "status-card" ? statusMarkup(scene)
          : scene.kind === "compare-bars" ? compareMarkup(scene)
            : statMarkup(scene);
  const position = positionClass(scene.position);
  return `<main id="overlay-stage" class="overlay-canvas ${position}" data-kind="${escapeMarkup(scene.kind)}">${content}</main>`;
}

export function buildOverlayMarkup(props: Pick<OverlayHyperFramesProps, "scene" | "width" | "height" | "fps">, durationFrames: number): string {
  return `<div id="root" data-composition-id="overlay-illustration" data-start="0" data-width="${props.width}" data-height="${props.height}" data-duration="${durationFrames / props.fps}" data-fps="${props.fps}">${buildOverlaySceneMarkup(props.scene)}</div>`;
}
