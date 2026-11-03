// Une minute pour commencer — v5. Transferred Canvas 2D source, not yet ported to PixiJS 8/WebGL 2.
// 7 scenes mapped to Whisper timecodes. Duration: 39.9 s at 60 fps (2394 frames).
// B-roll: 4769547 (0–12.04 s · window), 4769553 (12.04–32.68 s · writing), 4769541 (32.68–39.9 s · desk).
// Every second has animated action — no static frames.
const W = 1080, H = 1920;
const C = { paper: '#F2E9D9', ink: '#202824', orange: '#C87832', muted: '#A9AA97', white: '#FFF9EC', green: '#60766B' };
// TIMES[i] = scene start in seconds. 8 values for 7 scenes.
const TIMES = [0, 5.64, 12.04, 15.66, 22.0, 26.64, 32.68, 39.9];
const SCENES = [
  { name: "L'attente",   layout: 'film',  title: ["L'ATTENTE",   "PARFAITE ?"],   caption: "Tu attends d'avoir envie, le bon moment, l'énergie parfaite." },
  { name: "La vérité",   layout: 'ink',   title: ["LA VÉRITÉ",    "BRUTALE."],     caption: "Ton cerveau n'est pas conçu pour te donner envie avant d'avoir bougé." },
  { name: "Le moteur",   layout: 'paper', title: ["PAS LE",       "MOTEUR."],      caption: "La motivation n'est pas le moteur — c'est l'échappement." },
  { name: "La machine",  layout: 'film',  title: ["LA MACHINE",   "LANCÉE."],      caption: "Si tu attends d'être prêt, tu ne commenceras jamais." },
  { name: "La montagne", layout: 'ink',   title: ["UN GESTE",     "SUFFIT."],      caption: "Réduis l'effort à l'absurde — écris une seule phrase." },
  { name: "Les gestes",  layout: 'paper', title: ["60 SECONDES",  "D'ACTION."],    caption: "Ouvre un dossier, chausse tes baskets, 60 secondes." },
  { name: "L'inertie",   layout: 'film',  title: ["BRISER",       "L'INERTIE."],   caption: "Fais ce geste minuscule maintenant — le reste suivra." },
];

const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
const mix = (a, b, p) => a + (b - a) * p;
const prog = (t, a, d = 1) => clamp((t - a) / d);
const smooth = p => { p = clamp(p); return p * p * (3 - 2 * p); };
const out = p => 1 - Math.pow(1 - clamp(p), 3);
const PI = Math.PI, TAU = PI * 2;

// ── Drawing primitives ────────────────────────────────────────────────────────
function rect(c, x, y, w, h, fill, r = 0) {
  c.fillStyle = fill; c.beginPath(); c.roundRect(x, y, Math.max(.01, w), Math.max(.01, h), r); c.fill();
}
function line(c, pts, p = 1, color = C.ink, width = 5) {
  c.save(); c.strokeStyle = color; c.lineWidth = width; c.lineCap = 'round'; c.lineJoin = 'round';
  let total = 0; for (let i = 1; i < pts.length; i++) total += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
  let left = total * clamp(p); c.beginPath(); c.moveTo(...pts[0]);
  for (let i = 1; i < pts.length && left > 0; i++) { let a = pts[i - 1], b = pts[i], d = Math.hypot(b[0] - a[0], b[1] - a[1]); let f = Math.min(1, left / (d || 1)); c.lineTo(mix(a[0], b[0], f), mix(a[1], b[1], f)); left -= d; }
  c.stroke(); c.restore();
}
function circle(c, x, y, r, p = 1, color = C.orange, width = 8, start = -PI / 2) {
  c.save(); c.lineWidth = width; c.strokeStyle = color; c.lineCap = 'round'; c.beginPath(); c.arc(x, y, Math.max(.1, r), start, start + TAU * clamp(p)); c.stroke(); c.restore();
}
function text(c, s, x, y, size = 60, color = C.ink, font = 'Impact', max = 920, align = 'left') {
  c.save(); c.fillStyle = color; c.textBaseline = 'alphabetic'; c.textAlign = align; c.font = `${font === 'Arial' ? '700 ' : ''}${size}px "${font}"`;
  const measured = c.measureText(s).width; if (measured > max) { size *= max / measured; c.font = `${font === 'Arial' ? '700 ' : ''}${size}px "${font}"`; }
  c.fillText(s, x, y); c.restore();
}
function label(c, s, x, y, color = C.ink, max = 800) { text(c, s, x, y, 28, color, 'Arial', max); }
function arrow(c, x1, y1, x2, y2, p = 1, color = C.orange) {
  line(c, [[x1, y1], [x2, y2]], p, color, 7);
  if (p > .85) { const a = Math.atan2(y2 - y1, x2 - x1); line(c, [[x2 - 23 * Math.cos(a - .55), y2 - 23 * Math.sin(a - .55)], [x2, y2], [x2 - 23 * Math.cos(a + .55), y2 - 23 * Math.sin(a + .55)]], prog(p, .85, .15), color, 7); }
}
function paper(c, x, y, w, h, angle = 0, fill = C.paper) {
  c.save(); c.translate(x, y); c.rotate(angle); c.shadowColor = '#00000036'; c.shadowBlur = 24; c.shadowOffsetY = 15;
  rect(c, -w / 2, -h / 2, w, h, fill, 3); c.shadowColor = 'transparent'; c.restore();
}
function battery(c, x, y, p) {
  rect(c, x - 79, y - 43, 158, 86, C.ink, 8); rect(c, x + 80, y - 18, 13, 36, C.ink, 3); rect(c, x - 70, y - 34, 140 * clamp(p), 68, C.orange, 3);
}
function drawClock(c, x, y, r, t, color = C.ink) {
  circle(c, x, y, r, prog(t, 0, .65), color, 6);
  for (let i = 0; i < 12; i++) { const a = i * TAU / 12; line(c, [[x + Math.sin(a) * (r - 14), y - Math.cos(a) * (r - 14)], [x + Math.sin(a) * (r - 4), y - Math.cos(a) * (r - 4)]], prog(t, .1 + i * .035, .25), color, 3); }
  let a = -PI / 2 + out(prog(t, .3, 1.6)) * TAU; line(c, [[x, y], [x + Math.cos(a) * r * .65, y + Math.sin(a) * r * .65]], 1, C.orange, 7);
}
function thought(c, x, y, t, color) {
  for (let i = 0; i < 3; i++) { const q = out(prog(t, .16 * i, .8)); circle(c, x + (i - 1) * 35, y - 12 - Math.sin(q * PI) * 20, 27, .85, color, 4); }
  circle(c, x - 50, y + 45, 10, 1, color, 4);
}
function shoe(c, x, y, scale = 1, angle = 0, fill = C.orange) {
  c.save(); c.translate(x, y); c.rotate(angle); c.scale(scale, scale); c.fillStyle = fill; c.strokeStyle = C.ink; c.lineWidth = 5; c.lineJoin = 'round';
  c.beginPath(); c.moveTo(-142, 18); c.lineTo(-118, -65); c.lineTo(-53, -47); c.lineTo(12, -1); c.quadraticCurveTo(32, 25, 100, 28); c.quadraticCurveTo(150, 28, 148, 67); c.lineTo(-145, 67); c.closePath(); c.fill(); c.stroke();
  line(c, [[-135, 49], [136, 49]], 1, C.paper, 7); for (let i = 0; i < 4; i++) line(c, [[-62 + i * 21, -32 + i * 11], [-89 + i * 21, -11 + i * 11]], 1, C.paper, 7); c.restore();
}
function document(c, x, y, scale, t, words = 'PREMIÈRE PHRASE') {
  c.save(); c.translate(x, y); c.scale(scale, scale); paper(c, 0, 0, 390, 430, -.025); rect(c, -172, -190, 344, 48, C.ink); label(c, words, -152, -157, C.paper, 300);
  for (let i = 0; i < 5; i++) { let p = out(prog(t, .25 + i * .27, .75)); line(c, [[-145, -100 + i * 52], [mix(-145, 135, p), -100 + i * 52]], 1, i === 0 ? C.orange : '#788173', i === 0 ? 9 : 4); }
  let p = prog(t, 1.6, .8); if (p > 0) { c.save(); c.globalAlpha *= clamp(p); c.strokeStyle = C.orange; c.lineWidth = 9; c.lineCap = 'round'; c.beginPath(); c.moveTo(86, 124); c.lineTo(106, 148); c.lineTo(148, 96); c.stroke(); c.restore(); } c.restore();
}
function cube(c, x, y, size, angle) {
  const verts = [[-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1], [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]].map(([a, b, d]) => {
    const xx = a * Math.cos(angle) + d * Math.sin(angle), zz = -a * Math.sin(angle) + d * Math.cos(angle); const yy = b * .94 - zz * .34, z = b * .34 + zz * .94; const p = 700 / (700 + z * size); return { x: x + xx * size * p, y: y + yy * size * p, z };
  });
  const faces = [{ v: [0, 1, 2, 3], f: C.orange }, { v: [4, 7, 6, 5], f: '#CB7C39' }, { v: [0, 4, 5, 1], f: '#F4BA77' }, { v: [3, 2, 6, 7], f: '#8F522C' }, { v: [1, 5, 6, 2], f: '#AE6632' }, { v: [0, 3, 7, 4], f: '#E49B56' }];
  faces.sort((a, b) => b.v.reduce((s, i) => s + verts[i].z, 0) - a.v.reduce((s, i) => s + verts[i].z, 0));
  for (const face of faces) { c.fillStyle = face.f; c.strokeStyle = C.ink; c.lineWidth = 3; c.beginPath(); face.v.forEach((i, k) => k ? c.lineTo(verts[i].x, verts[i].y) : c.moveTo(verts[i].x, verts[i].y)); c.closePath(); c.fill(); c.stroke(); }
}

// ── Footage helper ─────────────────────────────────────────────────────────────
async function footage(c, assets, t, x, y, w, h) {
  // B-roll switch: window (0–12.04 s), writing (12.04–32.68 s), desk (32.68–39.9 s)
  let k = t < 12.04 ? 0 : t < 32.68 ? 1 : 2;
  const ids = ['pexels-cottonbro-4769547', 'pexels-cottonbro-4769553', 'pexels-cottonbro-4769541'];
  const a = assets.find(a => a.id === ids[k]); if (!a?.element) throw new Error('Plan filmé absent : ' + ids[k]);
  const starts = [0, 12.04, 32.68], ends = [12.04, 32.68, 39.9];
  const p = clamp((t - starts[k]) / (ends[k] - starts[k]));
  await a.seek(p * Math.min(a.durationSeconds - .05, a.durationSeconds - .05));
  const v = a.element, scale = Math.max(w / v.videoWidth, h / v.videoHeight) * (1 + .025 * p);
  const vw = v.videoWidth * scale, vh = v.videoHeight * scale;
  c.save(); c.beginPath(); c.rect(x, y, w, h); c.clip(); c.drawImage(v, x + (w - vw) / 2, y + (h - vh) * .42, vw, vh); c.restore();
}

// ── Base layout ────────────────────────────────────────────────────────────────
async function base(c, i, t, assets) {
  const s = SCENES[i], u = t - TIMES[i], light = s.layout === 'paper';
  rect(c, 0, 0, W, H, light ? C.paper : C.ink);
  if (s.layout === 'film') {
    await footage(c, assets, t, 0, 0, W, H);
    const g = c.createLinearGradient(0, 0, 0, H); g.addColorStop(0, '#101A16D9'); g.addColorStop(.38, '#101A1659'); g.addColorStop(1, '#101A16E8'); c.fillStyle = g; c.fillRect(0, 0, W, H);
    paper(c, 540, 1315, 970, 760, -.012 + out(prog(u, 0, .7)) * .012);
  } else if (light) {
    c.save(); c.translate(845, 472); c.rotate(.035); rect(c, -175, -330, 350, 660, C.ink); await footage(c, assets, t, -166, -321, 332, 642); c.restore();
    line(c, [[80, 850], [1000, 850]], out(prog(u, .2, .9)), C.ink, 2);
  } else {
    c.save(); c.globalAlpha = .65; await footage(c, assets, t, 80, 1530, 920, 245); c.restore();
    line(c, [[80, 1500], [1000, 1500]], out(prog(u, .1, .9)), C.orange, 3);
  }
  const ink = light ? C.ink : C.paper;
  label(c, `${String(i + 1).padStart(2, '0')}  /  UNE MINUTE POUR COMMENCER`, 80, 104, ink, 920);
  const max = light ? 555 : 920, size = light ? 112 : 136, y = light ? 330 : 340;
  for (let j = 0; j < s.title.length; j++) {
    const p = out(prog(u, j * .14, .65)); c.save(); c.beginPath(); c.rect(74, y - 145 + j * (size + 16), max + 20, 160); c.clip(); c.globalAlpha = p;
    text(c, s.title[j], 80, y + j * (size + 16) + (1 - p) * 145, size, j === 1 ? C.orange : ink, 'Impact', max); c.restore();
  }
  const capY = light ? 738 : 735; const words = s.caption.split(' '); let lines = [''];
  for (const word of words) { const last = lines.length - 1; if ((lines[last] + ' ' + word).length > (light ? 29 : 48)) lines.push(word); else lines[last] += (lines[last] ? ' ' : '') + word; }
  for (let j = 0; j < lines.length; j++) { c.save(); c.globalAlpha = out(prog(u, .5 + j * .1, .5)); text(c, lines[j], 80, capY + j * 46, 34, ink, 'Arial', light ? 540 : 900); c.restore(); }
  // Progress bar: proportional to current time
  line(c, [[80, 1880], [80 + 920 * (t / 39.9), 1880]], 1, C.orange, 5);
  // Scene dots
  for (let n = 0; n < 7; n++) { c.fillStyle = n <= i ? C.orange : (light ? '#20282444' : '#F2E9D944'); c.beginPath(); c.arc(80 + n * 36, 1825, 5, 0, TAU); c.fill(); }
  // Film grain
  c.save(); c.globalAlpha = .11; for (let n = 0; n < 110; n++) { const xx = (n * 173 + 41) % 1080, yy = (n * 317 + 90) % 1920; c.fillStyle = light ? C.ink : C.paper; c.fillRect(xx, yy, 1, 2); } c.restore();
  return { u, ink: s.layout === 'ink' ? C.paper : C.ink, y: s.layout === 'ink' ? 1120 : 1290 };
}

// ── Scene 0 — L'ATTENTE (0–5.64 s) ───────────────────────────────────────────
// Battery empty + clock spinning + text "ATTENDRE" crumbling
function scene0_attente(c, u, k) {
  const labels = ['ÉNERGIE', 'TEMPS', 'DOUTES'];
  for (let n = 0; n < 3; n++) {
    const p = out(prog(u, .4 + n * .75, .75)), x = (n - 1) * 285;
    c.save(); c.translate(x, (1 - p) * 160); c.globalAlpha = p;
    if (n === 0) battery(c, 0, -60, prog(u, 1.5, 1.4) * .12); // nearly empty
    if (n === 1) drawClock(c, 0, -60, 75, u - 1.5, k);
    if (n === 2) thought(c, 0, -65, u - 2.5, k);
    text(c, labels[n], 0, 100, 41, k, 'Impact', 255, 'center'); c.restore();
  }
  // "ATTENDRE" with crumbling effect
  const crumble = smooth(prog(u, 3.0, 2.0));
  c.save(); c.globalAlpha = 1 - crumble * .7;
  c.translate(0, crumble * 30);
  text(c, 'ATTENDRE', 0, 270, 72, C.orange, 'Impact', 680, 'center');
  c.restore();
  // Bracket line
  const bp = out(prog(u, 3.5, 1.4));
  line(c, [[-380, 160], [-380, 210], [0, 210], [380, 210], [380, 160]], bp, k, 4);
}

// ── Scene 1 — LA VÉRITÉ BRUTALE (5.64–12.04 s) ────────────────────────────────
// Brain impulse schema + "BRUTALE" typographic explosion
function scene1_verite(c, u, k) {
  // Neuron / impulse diagram
  const imp = out(prog(u, .5, 1.5));
  // Draw axon path
  line(c, [[-330, -80], [-200, -80], [-100, -40], [0, -80], [100, -80], [200, -40], [330, -80]], imp, k, 6);
  // Impulse dot traveling
  const dotP = smooth(prog(u, 1.0, 2.5));
  const dotX = mix(-330, 330, dotP);
  c.save(); c.fillStyle = C.orange; c.beginPath(); c.arc(dotX, mix(-80, mix(-80, -40, smooth(prog(dotP, .3, .4))), 1), 18, 0, TAU); c.fill(); c.restore();
  // "CERVEAU" label
  c.save(); c.globalAlpha = out(prog(u, 1.0, .8)); label(c, 'CERVEAU — BIOLOGIE', -320, -130, k, 640); c.restore();
  // "BRUTALE" explosion
  const brutP = out(prog(u, 3.0, 1.2));
  c.save();
  c.translate(0, 80);
  c.scale(mix(.5, 1, brutP), mix(.5, 1, brutP));
  c.globalAlpha = brutP;
  text(c, 'BRUTALE', 0, 0, 148, C.orange, 'Impact', 880, 'center');
  c.restore();
  // Subtitle
  const subP = out(prog(u, 4.5, 1.5));
  c.save(); c.globalAlpha = subP;
  text(c, 'LA VÉRITÉ BIOLOGIQUE', 0, 250, 44, k, 'Impact', 820, 'center');
  c.restore();
  // Strikethrough on "attente"
  const strikeP = prog(u, 2.0, 1.0);
  line(c, [[-220, -200], [220, -165]], strikeP, C.orange, 8);
  c.save(); c.globalAlpha = out(prog(u, 1.5, .8)); text(c, 'ATTENTE', 0, -165, 52, k, 'Impact', 420, 'center'); c.restore();
}

// ── Scene 2 — PAS LE MOTEUR (12.04–15.66 s) ───────────────────────────────────
// Paper layout + animated timeline arrow: Action → Motivation (not inverse) + exhaust circle
function scene2_moteur(c, u, k) {
  // Timeline: Action → Motivation
  const arrowP = out(prog(u, .3, 1.8));
  // Action box
  const actP = out(prog(u, .2, .8));
  c.save(); c.globalAlpha = actP;
  paper(c, -230, -80, 320, 110, -.02);
  text(c, 'ACTION', -230, -67, 54, C.ink, 'Impact', 280, 'center');
  c.restore();
  // Arrow from Action → Motivation
  arrow(c, -60, -80, 60, -80, arrowP, C.orange);
  // Motivation box
  const motP = out(prog(u, 1.5, .8));
  c.save(); c.globalAlpha = motP;
  paper(c, 230, -80, 320, 110, .02, C.orange);
  text(c, 'MOTIVATION', 230, -67, 44, C.ink, 'Impact', 290, 'center');
  c.restore();
  // NOT the inverse label
  c.save(); c.globalAlpha = out(prog(u, 2.0, .7));
  text(c, 'PAS L\'INVERSE', 0, 80, 48, k, 'Impact', 640, 'center');
  c.restore();
  // Exhaust circle (like engine exhaust)
  const exP = out(prog(u, 2.5, 1.2));
  circle(c, 230, -80, 85, exP, C.orange, 10);
  // Animated spiral
  const spiralP = prog(u, 2.8, .8);
  for (let i = 0; i < 8; i++) {
    const a = i * TAU / 8 + spiralP * TAU;
    const r = 85 + spiralP * 30;
    c.save(); c.globalAlpha = exP * (1 - spiralP) * .6;
    c.fillStyle = C.orange; c.beginPath(); c.arc(230 + Math.cos(a) * r, -80 + Math.sin(a) * r, 6, 0, TAU); c.fill();
    c.restore();
  }
  // Conclusion
  c.save(); c.globalAlpha = out(prog(u, 3.0, .6));
  text(c, 'BOUGE D\'ABORD', 0, 200, 58, C.orange, 'Impact', 780, 'center');
  c.restore();
}

// ── Scene 3 — LA MACHINE LANCÉE (15.66–22.0 s) ────────────────────────────────
// B-roll full + progress line lighting bottom→top + "JAMAIS PRÊT" strikethrough
function scene3_machine(c, u, k) {
  // Progress line lighting from bottom to top
  const lineP = out(prog(u, .5, 3.0));
  const lineY = mix(280, -280, lineP);
  c.save(); c.globalAlpha = .85;
  line(c, [[-8, 280], [-8, lineY]], 1, C.orange, 16);
  // Glow effect
  c.shadowColor = C.orange; c.shadowBlur = 30;
  c.fillStyle = C.orange; c.beginPath(); c.arc(-8, lineY, 12, 0, TAU); c.fill();
  c.shadowColor = 'transparent';
  c.restore();
  // "JAMAIS PRÊT" with strikethrough
  c.save(); c.globalAlpha = out(prog(u, 1.0, .8));
  text(c, 'JAMAIS PRÊT', 0, -200, 78, k, 'Impact', 740, 'center');
  c.restore();
  const strikeP = prog(u, 2.0, 1.0);
  line(c, [[-290, -228], [290, -185]], strikeP, C.orange, 12);
  // "COMMENCE MAINTENANT"
  c.save(); c.globalAlpha = out(prog(u, 3.0, 1.2));
  text(c, 'COMMENCE', 0, 80, 86, k, 'Impact', 820, 'center');
  text(c, 'MAINTENANT', 0, 200, 86, C.orange, 'Impact', 820, 'center');
  c.restore();
  // Pulsing circle around "MAINTENANT"
  const pulseP = prog(u, 3.5, 2.0);
  const pulseR = 220 + Math.sin(pulseP * TAU * 2) * 15;
  c.save(); c.globalAlpha = out(prog(u, 3.5, .8)) * (.5 + .5 * Math.sin(pulseP * TAU * 2));
  circle(c, 0, 145, pulseR, 1, C.orange, 5);
  c.restore();
}

// ── Scene 4 — UN GESTE SUFFIT (22.0–26.64 s) ─────────────────────────────────
// Ink layout + 3D cube fragmenting into small cubes + reduction tracé
function scene4_montagne(c, u, k) {
  const split = out(prog(u, 1.2, 1.5)), gather = out(prog(u, 3.2, 1.1));
  if (split < .995) cube(c, 0, 0, 190 * (1 - split), .25 + out(prog(u, .1, 1.6)) * .5);
  for (let n = 0; n < 6; n++) {
    let a = n * TAU / 6;
    let x = Math.cos(a) * 255 * split, y = Math.sin(a) * 170 * split;
    const is = n === 0;
    x = mix(x, is ? 0 : Math.sign(x || 1) * 560, gather);
    y = mix(y, is ? 40 : y, gather);
    const size = 68 * split * (is ? mix(1, 1.4, gather) : 1 - gather);
    if (size > .2) cube(c, x, y, size, .25 + out(prog(u, .1, 1.4)) * .5 + n * .11);
  }
  // "MONTAGNE" with slash
  c.save(); c.globalAlpha = out(prog(u, .5, .8));
  text(c, 'MONTAGNE', 0, -265, 76, k, 'Impact', 720, 'center');
  c.restore();
  line(c, [[-230, -305], [235, -258]], prog(u, 1.8, .7), C.orange, 12);
  // Reduction arrow
  const redP = out(prog(u, 2.5, 1.0));
  c.save(); c.globalAlpha = redP;
  text(c, 'RÉDUIS', 0, 290, 86, C.orange, 'Impact', 640, 'center');
  c.restore();
  arrow(c, -240, 330, 240, 330, redP, k);
}

// ── Scene 5 — 60 SECONDES (26.64–32.68 s) ────────────────────────────────────
// Paper layout + 3 animated split-screen actions (pen, cursor, shoes) + countdown 60s
function scene5_gestes(c, u, k) {
  // 3-panel split actions
  const panels = [
    { label: 'PHRASE', icon: 'pen' },
    { label: 'DOSSIER', icon: 'folder' },
    { label: 'BASKETS', icon: 'shoe' },
  ];
  for (let n = 0; n < 3; n++) {
    const p = out(prog(u, n * .6, .8));
    const px = (n - 1) * 295, py = -180;
    c.save(); c.translate(px, (1 - p) * 120); c.globalAlpha = p;
    // Panel bg
    rect(c, -125, py - 80, 250, 200, n === 1 ? C.orange : C.ink, 8);
    // Icon
    if (panels[n].icon === 'pen') {
      // Pen drawing a line
      const penP = smooth(prog(u, .3 + n * .5, 1.5));
      c.save(); c.translate(-20, py); c.rotate(-.55); c.fillStyle = C.paper; c.strokeStyle = C.paper; c.lineWidth = 4;
      c.fillRect(-6, -55, 12, 70); c.beginPath(); c.moveTo(-6, 15); c.lineTo(0, 32); c.lineTo(6, 15); c.fillStyle = C.orange; c.fill(); c.restore();
      line(c, [[-90, py + 65], [mix(-90, 80, penP), py + 65]], 1, C.paper, 5);
    } else if (panels[n].icon === 'folder') {
      // Folder opening
      const folP = out(prog(u, .8 + n * .4, 1.0));
      c.save(); c.translate(0, py + 10); c.fillStyle = C.paper; c.strokeStyle = C.paper; c.lineWidth = 3;
      c.fillRect(-60, -30, 120, 70); c.fillRect(-60, -50, 55, 25); c.restore();
      c.save(); c.globalAlpha = folP; c.translate(0, py + 10);
      c.fillStyle = C.orange; c.fillRect(-40, -20, 80, 50); c.restore();
    } else {
      // Shoe
      const shoeP = out(prog(u, 1.2 + n * .3, .8));
      shoe(c, 0, py + 20, .5 * shoeP, -.05, n === 1 ? C.ink : C.orange);
    }
    text(c, panels[n].label, 0, py + 135, 34, n === 1 ? C.ink : C.paper, 'Impact', 220, 'center');
    c.restore();
  }
  // Countdown circle — 60 s
  const countP = out(prog(u, 1.5, 2.0));
  const countR = 155;
  circle(c, 0, 160, countR, countP, C.orange, 18);
  c.save(); c.globalAlpha = countP;
  text(c, '60', 0, 230, 230, k, 'Impact', 340, 'center');
  c.restore();
  // Ticks
  for (let n = 0; n < 12; n++) {
    const a = n * TAU / 12; const p = prog(u, 1.5 + n * .1, .4);
    line(c, [[Math.sin(a) * (countR + 20), 160 - Math.cos(a) * (countR + 20)], [Math.sin(a) * (countR + 38), 160 - Math.cos(a) * (countR + 38)]], p, k, 4);
  }
  // "SECONDES" label
  c.save(); c.globalAlpha = out(prog(u, 4.5, .8));
  text(c, "D'ACTION", 0, 380, 52, C.orange, 'Impact', 600, 'center');
  c.restore();
}

// ── Scene 6 — BRISER L'INERTIE (32.68–39.9 s) ────────────────────────────────
// B-roll full + expanding shockwave + "BRISE L'INERTIE" finale + fade out
function scene6_inertie(c, u, k) {
  const dur = 39.9 - 32.68; // 7.22 s
  // Shockwave rings expanding outward
  for (let ring = 0; ring < 4; ring++) {
    const delay = ring * .5;
    const rP = out(prog(u, delay, 2.5));
    const r = rP * 420;
    c.save(); c.globalAlpha = (1 - rP) * .7;
    c.strokeStyle = C.orange; c.lineWidth = 8 - ring * 1.5; c.beginPath(); c.arc(0, -40, r, 0, TAU); c.stroke();
    c.restore();
  }
  // "BRISE" entrance
  const briseP = out(prog(u, .8, 1.0));
  c.save();
  c.translate(0, (1 - briseP) * 100);
  c.globalAlpha = briseP;
  text(c, 'BRISE', 0, -160, 148, k, 'Impact', 880, 'center');
  c.restore();
  // "L'INERTIE" entrance
  const inertP = out(prog(u, 1.5, 1.0));
  c.save();
  c.translate(0, (1 - inertP) * 100);
  c.globalAlpha = inertP;
  text(c, "L'INERTIE", 0, 20, 148, C.orange, 'Impact', 880, 'center');
  c.restore();
  // Underline
  line(c, [[-410, 55], [410, 55]], prog(u, 2.2, .8), C.orange, 12);
  // "LE RESTE SUIVRA" conclusion
  const resteP = out(prog(u, 3.5, 1.2));
  c.save(); c.globalAlpha = resteP;
  text(c, 'LE RESTE SUIVRA.', 0, 220, 58, k, 'Impact', 880, 'center');
  c.restore();
  // Orbiting particles
  for (let n = 0; n < 6; n++) {
    const a = n * TAU / 6 + u * .8;
    const orbitR = 280 + Math.sin(u + n) * 20;
    const pP = out(prog(u, 2.0 + n * .15, .8));
    c.save(); c.globalAlpha = pP * .9;
    c.fillStyle = n % 2 === 0 ? C.orange : k;
    c.beginPath(); c.arc(Math.cos(a) * orbitR, -40 + Math.sin(a) * orbitR * .35, 10, 0, TAU); c.fill();
    c.restore();
  }
}

const DRAW = [scene0_attente, scene1_verite, scene2_moteur, scene3_machine, scene4_montagne, scene5_gestes, scene6_inertie];

async function drawScene(c, i, t, assets) {
  const b = await base(c, i, t, assets);
  c.save(); c.translate(540, b.y);
  const p = out(prog(b.u, 0, .5)); c.globalAlpha = p; c.translate(0, (1 - p) * 70);
  DRAW[i](c, b.u, b.ink);
  c.restore();
}

export async function renderFrame(c, frameIndex, timeSeconds, assets, config) {
  const t = clamp(timeSeconds, 0, 39.8999);
  // Find current scene index
  let i = 0;
  for (let n = 1; n < TIMES.length - 1; n++) { if (t >= TIMES[n]) i = n; }
  i = Math.min(6, i);
  const scale = Math.min(config.width / W, config.height / H);
  const offsetX = (config.width - W * scale) / 2;
  const offsetY = (config.height - H * scale) / 2;
  c.reset(); c.setTransform(scale, 0, 0, scale, offsetX, offsetY);
  const u = t - TIMES[i];
  // Scene transition: diagonal wipe
  if (i > 0 && u < .48) {
    await drawScene(c, i - 1, TIMES[i] - .001, assets);
    const p = smooth(u / .48), edge = mix(-180, 1260, p);
    c.save(); c.beginPath(); c.moveTo(0, 0); c.lineTo(edge + 150, 0); c.lineTo(edge - 150, H); c.lineTo(0, H); c.closePath(); c.clip();
    await drawScene(c, i, t, assets); c.restore();
    c.fillStyle = C.orange; c.beginPath(); c.moveTo(edge + 130, 0); c.lineTo(edge + 155, 0); c.lineTo(edge - 145, H); c.lineTo(edge - 170, H); c.closePath(); c.fill();
  } else {
    await drawScene(c, i, t, assets);
  }
  // Fade out at end
  const fade = 1 - smooth(prog(t, 39.3, .6));
  if (fade < 1) { c.globalAlpha = 1 - fade; rect(c, 0, 0, W, H, C.ink); c.globalAlpha = 1; }
}
