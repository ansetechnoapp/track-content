import { STICKMAN_DEMO_PARTICLES, STICKMAN_DEMO_SCENES } from "./data.ts";
import { stickmanDemoDurationSeconds, stickmanSceneStartSeconds } from "./timing.ts";
import { STICKMAN_DEMO_HYPERFRAMES } from "./types.ts";

function esc(value: string): string {
  return value.replace(/[&<>"']/gu, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char] ?? char);
}

function particles(): string {
  return STICKMAN_DEMO_PARTICLES.map((particle, index) => `<i class="stickman-particle" data-particle="${index}" style="left:${particle.x}px;top:${particle.y}px;width:${particle.size}px;height:${particle.size}px;background:${particle.color}"></i>`).join("");
}

function stickmanMarkup(id: string, opacity = 1, label = ""): string {
  return `<div class="stickman-character" data-stickman="${id}" data-opacity="${opacity}" data-layout-allow-overflow="true" style="left:540px;top:1030px;opacity:${opacity}"><svg viewBox="0 0 100 140" width="360" height="500" role="img" aria-label="stickman"><g fill="none"><line data-limb="leftUpper"/><line data-limb="leftLower"/><line data-limb="rightUpper"/><line data-limb="rightLower"/><line data-limb="leftThigh"/><line data-limb="leftShin"/><line data-limb="rightThigh"/><line data-limb="rightShin"/><line data-limb="body"/><circle data-joint="handL" r="2.8"/><circle data-joint="handR" r="2.8"/><circle data-joint="elbowL" r="2.4"/><circle data-joint="elbowR" r="2.4"/><circle data-joint="kneeL" r="2.6"/><circle data-joint="kneeR" r="2.6"/><circle data-joint="ankleL" r="2"/><circle data-joint="ankleR" r="2"/><path data-foot="left"/><path data-foot="right"/></g><circle data-head r="13" fill="#f4c7a1"/><g data-eyes-sleep><path d="M44 19 l4 2 M56 21 l4 -2"/></g><g data-eyes-open><circle cx="46" cy="20" r="1.8"/><circle cx="55" cy="20" r="1.8"/></g><circle data-mouth-shock cx="50.5" cy="28" r="3.2" fill="none"/><path data-mouth-sleep d="M47 28 Q50 30 53 28"/><path data-mouth-smile d="M44 26 Q50 31 56 26"/><path data-mouth-laugh d="M43 25 Q50 34 57 25"/></svg>${label ? `<div class="stickman-label" data-layout-allow-occlusion="true">${esc(label)}</div>` : ""}</div>`;
}

function desk(showList: boolean): string {
  return `<svg class="desk-svg" viewBox="0 0 1080 500" width="1080" height="500" aria-hidden="true"><ellipse cx="540" cy="385" rx="410" ry="38" fill="rgba(0,0,0,.26)"/><rect x="130" y="275" width="820" height="36" rx="16" fill="#4b3b66" stroke="var(--accent)" stroke-width="3"/><path d="M190 312 L220 420 M890 312 L860 420" stroke="#b59ad9" stroke-width="16" stroke-linecap="round"/><rect x="420" y="190" width="238" height="80" rx="12" fill="#12182d" stroke="#8ab4ff" stroke-width="4"/><rect x="441" y="207" width="196" height="48" rx="6" fill="#254c68"/><path d="M390 276 H688" stroke="#8ab4ff" stroke-width="8" stroke-linecap="round"/><rect x="742" y="221" width="64" height="55" rx="9" fill="#f9a8d4"/><path data-steam d="M766 205 Q774 190 782 205" stroke="#fff" stroke-width="3" opacity=".55"/>${showList ? `<g transform="translate(190 90) rotate(-4)"><rect width="180" height="190" rx="12" fill="#fff7d6"/><text x="18" y="31" fill="#372c51" font-family="Arial" font-size="16" font-weight="800">MA LISTE</text>${[0, 1, 2, 3, 4].map((index) => `<g><rect x="18" y="${52 + index * 26}" width="14" height="14" rx="3" fill="${index < 2 ? "var(--accent)" : "none"}" stroke="#372c51" stroke-width="2"/><path d="M42 ${62 + index * 26} H${145 - index * 9}" stroke="#372c51" stroke-width="5" stroke-linecap="round" opacity="${index < 2 ? ".45" : ".9"}"/></g>`).join("")}</g>` : ""}</svg>`;
}

function sceneArt(index: number): string {
  if (index === 0) return `<div class="hero-title">NOUVELLE<br><span>VERSION DE MOI</span></div><div class="hero-subtitle">Un plan simple. Une énergie immense.</div><div class="motivation-track"><div data-motivation></div></div><div class="motivation-label">MOTIVATION : 100%</div>`;
  if (index === 1) return `${desk(true)}<div class="task-label">TÂCHE 1 / 47</div>`;
  if (index === 2) return `${desk(false)}<div class="task-card"><div class="task-eyebrow">VIDÉO UTILE</div><div class="task-title">Comment gagner du temps</div><div class="task-meta">Durée · 47 minutes</div></div><div class="play-mark" data-play data-layout-allow-occlusion="true">▶</div>`;
  if (index === 3) return `<svg class="couch-svg" viewBox="0 0 820 430" width="820" height="430" aria-hidden="true"><ellipse cx="410" cy="370" rx="330" ry="30" fill="rgba(0,0,0,.28)"/><rect x="80" y="126" width="660" height="220" rx="54" fill="#7d477d" stroke="var(--accent)" stroke-width="5"/><rect x="38" y="74" width="150" height="250" rx="52" fill="#9a5b8e" stroke="var(--accent)" stroke-width="5"/><rect x="630" y="74" width="150" height="250" rx="52" fill="#9a5b8e" stroke="var(--accent)" stroke-width="5"/><path d="M135 155 H685 M155 222 H665" stroke="#d69ac4" stroke-width="8" opacity=".35" stroke-linecap="round"/><path d="M170 346 L148 393 M650 346 L674 393" stroke="#d69ac4" stroke-width="14" stroke-linecap="round"/></svg><div class="clock-mode">MODE ÉCONOMIE D’ÉNERGIE</div><div class="clock-shell"><div class="clock" data-clock><div class="clock-minute" data-clock-minute></div><div class="clock-second" data-clock-second></div><div class="clock-pin"></div></div><div class="clock-caption">5 MINUTES</div></div>`;
  if (index === 4) return `${[0, 1, 2].map((item) => `<div class="dream-z" data-dream-z="${item}" data-layout-allow-overlap="true">Z</div>`).join("")}<div class="dream-title">DANS LE MULTIVERS PRODUCTIF</div><div class="dream-track"></div><div class="dream-jobs">PDG · SPORTIF · CHEF · ASTRONAUTE</div>`;
  if (index === 5) return `<div class="reality-card"><div class="reality-eyebrow">HEURE OFFICIELLE</div><div class="reality-time">17:03</div><div class="reality-detail">La journée reste techniquement ouverte.</div></div><div class="oops">OUPS.</div>`;
  if (index === 6) return `${desk(false)}<div class="drawer"><div class="drawer-title">TIROIR</div><div class="drawer-label">NE PAS OUVRIR</div></div>${Array.from({ length: 7 }, (_, paper) => `<div class="paper-sheet" data-paper="${paper}"><div class="paper-line"></div><div class="paper-line paper-line-short"></div><div class="paper-line paper-line-medium"></div></div>`).join("")}<div class="mission" data-layout-allow-occlusion="true">MISSION : SURVIVRE AU RANGEMENT</div>`;
  return `<div class="calendar"><div class="calendar-head">CALENDRIER DE LA PRODUCTIVITÉ</div><div class="calendar-days">${Array.from({ length: 14 }, (_, day) => `<div class="calendar-day ${day === 12 ? "calendar-tomorrow" : ""}">${day === 12 ? "DEMAIN" : day + 1}</div>`).join("")}</div></div><div class="hero-sofa"></div><div class="hero-head"><div class="hero-eye hero-eye-left"></div><div class="hero-eye hero-eye-right"></div><div class="hero-mouth"></div></div><div class="next-up">À SUIVRE…</div>`;
}

function sceneMarkup(index: number): string {
  const scene = STICKMAN_DEMO_SCENES[index];
  const start = stickmanSceneStartSeconds(index);
  const duration = scene.end - scene.start;
  const main = index === 7 ? "" : stickmanMarkup(`main-${index}`, 1, index === 4 ? "MOI · VERSION HÉROÏQUE" : "");
  const doubles = index === 4 ? `${stickmanMarkup("dream-left", 0.25)}${stickmanMarkup("dream-right", 0.25)}` : "";
  const fx = index === 1
    ? `${[0, 1, 2, 3].map((item) => `<div class="fx-streak" data-streak="${item}"></div>`).join("")}<div class="fx-plus" data-plus data-layout-allow-occlusion="true">+1</div>`
    : index === 2 ? `<div class="fx-circle" data-pulse-circle></div><div class="fx-bar"><div data-time-bar></div></div>`
      : index === 3 ? `${[0, 1, 2].map((item) => `<div class="sleep-z" data-sleep-z="${item}">Z</div>`).join("")}<div class="breathing">RESPIRATION : <span data-bpm></span> BPM</div>`
        : index === 4 ? `${[0, 1, 2, 3, 4].map((item) => `<div class="fx-streak dream-streak" data-dream-streak="${item}"></div>`).join("")}<div class="woohoo" data-woohoo>WOUHOU !</div>`
          : index === 5 ? `${[0, 1, 2, 3, 4, 5].map((item) => `<div class="fx-tick" data-tick="${item}"></div>`).join("")}`
            : index === 6 ? `<div class="crack" data-crack>CRAC !</div>` : "";
  return `<section class="stickman-scene clip absolute inset-0 h-full w-full overflow-hidden ${index ? "hidden" : ""}" data-scene="${index}" data-start="${start}" data-duration="${duration}" style="--accent:${scene.accent};--scene-bg:${scene.bg};">
    <div class="stickman-backdrop" data-backdrop></div><div class="stickman-grid" data-grid></div>${particles()}
    <div class="stickman-header"><span>STICKMAN LAB · 001</span><span class="scene-count" style="color:${scene.accent}">${String(index + 1).padStart(2, "0")} / 08</span></div><div class="stickman-progress"><div class="stickman-progress-fill" data-progress></div></div>
    ${sceneArt(index)}${fx}${main}${doubles}
    <div class="stickman-speech" data-speech><div class="stickman-speech-label">${esc(scene.label)}</div><div class="stickman-speech-title">${esc(scene.title)}</div><div class="stickman-speech-detail">${esc(scene.detail)}</div></div>
    <div class="stickman-footer">PROTOYPE AUTOMATISÉ · ANIMATION VECTORIELLE · 60 S</div>
  </section>`;
}

export function buildStickmanDemoMarkup(): string {
  const scenes = STICKMAN_DEMO_SCENES.map((_, index) => sceneMarkup(index)).join("");
  return `<main id="stickman-stage" class="clip stickman-stage relative h-full w-full overflow-hidden" data-composition-id="${STICKMAN_DEMO_HYPERFRAMES.compositionId}" data-start="0" data-duration="${stickmanDemoDurationSeconds()}" data-width="${STICKMAN_DEMO_HYPERFRAMES.width}" data-height="${STICKMAN_DEMO_HYPERFRAMES.height}" data-fps="${STICKMAN_DEMO_HYPERFRAMES.fps}">${scenes}</main>`;
}
