import { getMocapFrameState, MOCAP_FLOOR_SCREEN_Y, MOCAP_HEIGHT, MOCAP_WIDTH, type MocapFrameState } from "./timing.ts";
import type { MocapData, ScreenPoint } from "./types.ts";

const INK = "#111111";
const FAR = "#4b5563";
const NEAR = "#171717";
const SKIN = "#fff8ee";
const YELLOW = "#ffd234";
const PAPER = "#f6f0e6";
const fmt = (value: number) => Number(value.toFixed(2));
function esc(value: string): string { return value.replace(/[&<>"']/gu, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&apos;" })[character] || character); }
function capsule(a: ScreenPoint, b: ScreenPoint, color: string, width: number): string {
  return `<g><line x1="${fmt(a.x)}" y1="${fmt(a.y)}" x2="${fmt(b.x)}" y2="${fmt(b.y)}" stroke="${INK}" stroke-width="${width + 15}" stroke-linecap="round" stroke-linejoin="round"/><line x1="${fmt(a.x)}" y1="${fmt(a.y)}" x2="${fmt(b.x)}" y2="${fmt(b.y)}" stroke="${color}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/></g>`;
}
function angle(a: ScreenPoint, b: ScreenPoint): number { return Math.atan2(b.y - a.y, b.x - a.x) * 180 / Math.PI; }
function character(state: MocapFrameState): string {
  const p = state.points;
  const upper = p.upperback; const thorax = p.thorax; const lower = p.lowerback;
  const accessory = state.preset.accessory === "tie"
    ? `<path d="M${fmt(thorax.x - 10)} ${fmt(thorax.y + 4)} L${fmt(thorax.x + 12)} ${fmt(thorax.y + 8)} L${fmt(lower.x + 7)} ${fmt(lower.y + 72)} L${fmt(lower.x - 11)} ${fmt(lower.y + 72)}Z" fill="${state.preset.accent}" stroke="${INK}" stroke-width="6" stroke-linejoin="round"/>`
    : state.preset.accessory === "scarf" ? `<path d="M${fmt(upper.x - 33)} ${fmt(upper.y - 25)} L${fmt(thorax.x + 18)} ${fmt(thorax.y + 16)} L${fmt(lower.x + 39)} ${fmt(lower.y + 33)}" fill="none" stroke="${state.preset.accent}" stroke-width="17" stroke-linecap="round"/>` : "";
  const faceExpression = state.impact > 0.15 ? "impact" : state.frame > 74 ? "worried" : "smile";
  const mouth = faceExpression === "impact" ? "M-28 25 Q0 3 28 25" : faceExpression === "worried" ? "M-22 27 Q0 13 22 27" : "M-25 17 Q0 40 25 17";
  const limbLines = [
    ["root", "rhipjoint", FAR, 31], ["rhipjoint", "rfemur", FAR, 37], ["rfemur", "rtibia", FAR, 32], ["rtibia", "rfoot", FAR, 26], ["rfoot", "rtoes", FAR, 22], ["thorax", "rclavicle", FAR, 29], ["rclavicle", "rhumerus", FAR, 33], ["rhumerus", "rradius", FAR, 27], ["rradius", "rwrist", FAR, 23], ["rwrist", "rhand", FAR, 19],
    ["root", "lowerback", NEAR, 74], ["lowerback", "upperback", NEAR, 80], ["upperback", "thorax", NEAR, 84], ["thorax", "lowerneck", NEAR, 57], ["lowerneck", "upperneck", NEAR, 42],
    ["root", "lhipjoint", NEAR, 33], ["lhipjoint", "lfemur", NEAR, 40], ["lfemur", "ltibia", NEAR, 34], ["ltibia", "lfoot", NEAR, 28], ["lfoot", "ltoes", NEAR, 23], ["thorax", "lclavicle", NEAR, 31], ["lclavicle", "lhumerus", NEAR, 36], ["lhumerus", "lradius", NEAR, 30], ["lradius", "lwrist", NEAR, 25], ["lwrist", "lhand", NEAR, 21],
  ] as const;
  const lines = limbLines.map(([a, b, color, width]) => capsule(p[a], p[b], color, width)).join("");
  const foot = (point: ScreenPoint, limbAngle: number, color: string) => `<ellipse cx="${fmt(point.x + Math.cos(limbAngle * Math.PI / 180) * 15)}" cy="${fmt(point.y + Math.sin(limbAngle * Math.PI / 180) * 15)}" rx="43" ry="17" transform="rotate(${fmt(limbAngle)} ${fmt(point.x)} ${fmt(point.y)})" fill="${color}" stroke="${INK}" stroke-width="10"/>`;
  const hand = (point: ScreenPoint, direction: number, color: string) => `<g transform="translate(${fmt(point.x)} ${fmt(point.y)}) rotate(${fmt(direction)})"><circle r="16" fill="${SKIN}" stroke="${INK}" stroke-width="9"/>${[[-12,-10],[-16,0],[-12,10]].map(([x,y]) => `<line x1="0" y1="0" x2="${x * (direction > 0 ? 1 : -1)}" y2="${y}" stroke="${color}" stroke-width="7" stroke-linecap="round"/>`).join("")}</g>`;
  const pulse = Math.sin(state.frame / 3) * state.impact * 5;
  return `<g transform="translate(0 ${fmt(pulse)})">${lines}${accessory}${foot(p.ltoes, angle(p.ltibia, p.lfoot), NEAR)}${foot(p.rtoes, angle(p.rtibia, p.rfoot), FAR)}${hand(p.lhand, angle(p.lradius, p.lwrist), NEAR)}${hand(p.rhand, angle(p.rradius, p.rwrist), FAR)}<g transform="translate(${fmt(state.headCenter.x)} ${fmt(state.headCenter.y)})"><circle r="70" fill="${SKIN}" stroke="${INK}" stroke-width="14"/><path d="M-42 -31 Q-24 -43 -8 -34 M8 -34 Q25 -43 42 -31" fill="none" stroke="${INK}" stroke-width="8" stroke-linecap="round"/><ellipse cx="-25" cy="-8" rx="11" ry="17" fill="${INK}"/><ellipse cx="25" cy="-8" rx="11" ry="17" fill="${INK}"/><path d="${mouth}" fill="none" stroke="${INK}" stroke-width="9" stroke-linecap="round"/><path d="M-40 -67 Q-35 -91 -20 -97 M-13 -69 Q-5 -94 13 -101 M15 -69 Q30 -91 42 -94" fill="none" stroke="${INK}" stroke-width="9" stroke-linecap="round"/></g></g>`;
}
function banana(state: MocapFrameState): string {
  return `<g transform="translate(${fmt(state.bananaX)} ${fmt(state.bananaY)}) rotate(${fmt(state.bananaRotation)})"><ellipse cx="0" cy="13" rx="76" ry="17" fill="#172033" opacity=".2"/><path d="M-40 1 C-18 39 18 39 43 0 C18 19 -14 17 -40 1Z" fill="${YELLOW}" stroke="${INK}" stroke-width="10" stroke-linejoin="round"/><path d="M-3 15 C-8 -10 -10 -32 -1 -48" fill="none" stroke="${YELLOW}" stroke-width="18" stroke-linecap="round"/><path d="M-3 15 C-8 -10 -10 -32 -1 -48" fill="none" stroke="${INK}" stroke-width="30" stroke-linecap="round" opacity=".98"/><path d="M-3 15 C-8 -10 -10 -32 -1 -48" fill="none" stroke="${YELLOW}" stroke-width="16" stroke-linecap="round"/><path d="M-7 -50 L8 -58" stroke="${INK}" stroke-width="9" stroke-linecap="round"/></g>`;
}
function renderSvg(data: MocapData, state: MocapFrameState): string {
  const floorY = MOCAP_FLOOR_SCREEN_Y;
  const floorStripes = Array.from({ length: 12 }, (_, index) => {
    const worldX = -18 + index * 5;
    const x = 300 + (worldX - state.cameraX) * state.scale;
    return `<line x1="${fmt(x)}" y1="${floorY + 42}" x2="${fmt(x - 55)}" y2="${MOCAP_HEIGHT}" stroke="#c2aa8d" stroke-width="3" opacity=".65"/>`;
  }).join("");
  const speed = state.speedOpacity <= 0 ? "" : `<g opacity="${fmt(state.speedOpacity)}" stroke="#5a7d95" stroke-linecap="round">${[0,1,2,3].map((index) => `<line x1="${fmt(Math.max(-40, state.points.root.x - 260 - index * 48))}" y1="${780 + index * 120}" x2="${fmt(Math.max(40, state.points.root.x - 75 - index * 34))}" y2="${780 + index * 120}" stroke-width="${10-index}"/>`).join("")}<line x1="${fmt(state.speedBananaX)}" y1="${floorY + 60}" x2="${fmt(state.points.root.x - 40)}" y2="${floorY + 60}" stroke-width="5"/></g>`;
  const dust = state.dust.map((particle) => `<circle cx="${fmt(particle.x)}" cy="${fmt(particle.y)}" r="${fmt(particle.radius)}" fill="${particle.fill}" opacity="${fmt(particle.opacity)}"/>`).join("");
  const sparkle = state.impact <= 0 ? "" : `<g transform="translate(${fmt(state.headCenter.x + 65)} ${fmt(state.headCenter.y - 95)}) rotate(${state.frame * 18})" opacity="${fmt(state.impact)}"><path d="M0 -34 L9 -10 L34 -10 L14 5 L22 31 L0 15 L-22 31 L-14 5 L-34 -10 L-9 -10Z" fill="${YELLOW}" stroke="${INK}" stroke-width="7"/></g>`;
  const scene = `<svg xmlns="http://www.w3.org/2000/svg" width="${MOCAP_WIDTH}" height="${MOCAP_HEIGHT}" viewBox="0 0 ${MOCAP_WIDTH} ${MOCAP_HEIGHT}" role="img" aria-label="Test de la peau de banane animé"><defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#edf8ff"/><stop offset=".72" stop-color="#f8f1e7"/><stop offset="1" stop-color="#e7d7c1"/></linearGradient><filter id="soft-shadow" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="16"/></filter></defs><rect width="1080" height="1920" fill="url(#sky)"/><circle cx="870" cy="315" r="170" fill="#fff4b8" opacity=".68"/><path d="M0 420 C220 360 350 430 540 390 C760 345 930 400 1080 340 L1080 0 L0 0Z" fill="#d9eff6" opacity=".62"/><g opacity=".35" stroke="#91b8c6" stroke-width="4"><path d="M80 1160 H260 M42 1210 H180 M865 1090 H1040 M930 1140 H1090"/></g><rect x="0" y="${floorY + 4}" width="1080" height="${MOCAP_HEIGHT - floorY}" fill="#dcc5a8"/><path d="M0 ${floorY + 4} H1080" stroke="${INK}" stroke-width="10"/>${floorStripes}<ellipse cx="${fmt((state.minX + state.maxX) / 2)}" cy="${floorY + 18}" rx="${fmt(state.shadowWidth / 2)}" ry="${fmt(44 + state.impact * 22)}" fill="#172033" opacity="${fmt(.2 + state.impact * .12)}" filter="url(#soft-shadow)"/>${speed}${banana(state)}<g>${dust}</g>${character(state)}${sparkle}</svg>`;
  const titleTransform = (1 - state.titleOpacity) * -25;
  const checkpoints = data.metadata.checkpoints.map((checkpoint, index) => `<span style="background:${state.checkpointProgress[index] ? state.captionAccent : "#d4d8dd"}"></span>`).join("");
  return `<section class="mocap-scene-frame"><div class="mocap-art">${scene}</div><div class="mocap-header"><div class="mocap-badge">MOUVEMENT RÉEL · MOCAP</div><div class="mocap-meta">5 S · 150 IMAGES</div></div><div class="mocap-title" style="opacity:${fmt(state.titleOpacity)};transform:translateY(${fmt(titleTransform)}px)"><div class="mocap-title-main">LE TEST SCIENTIFIQUE</div><div class="mocap-title-subtitle">de la peau de banane</div></div><div class="mocap-caption"><div class="mocap-caption-heading"><span class="mocap-caption-dot" style="background:${state.captionAccent}"></span><span class="mocap-caption-label">EXPÉRIENCE Nº 01</span></div><div class="mocap-caption-text">${esc(state.caption)}</div><div class="mocap-progress">${checkpoints}</div></div></section>`;
}

export function buildMocapFrames(data: MocapData, preset: MocapFrameState["preset"]): string[] {
  return data.frames.map((_, frame) => renderSvg(data, { ...getMocapFrameState(data, frame, preset) }));
}
