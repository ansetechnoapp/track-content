const W = 1080;
const H = 1920;
const C = {
  night: "#101720",
  deep: "#17232e",
  panel: "#1d2b37",
  panel2: "#243440",
  white: "#fff8ef",
  cream: "#e7dfd3",
  muted: "#9aa7aa",
  dim: "#687982",
  amber: "#ffb454",
  coral: "#f17f68",
  mint: "#b8d8c6",
  line: "rgba(231,223,211,.18)",
};
const clamp = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const mix = (a, b, p) => a + (b - a) * p;
const smooth = (x) => { const p = clamp(x); return p * p * (3 - 2 * p); };
const out = (x) => 1 - Math.pow(1 - clamp(x), 3);
const phase = (t, start, end, edge = 0.38) => smooth((t - start) / edge) * (1 - smooth((t - end + edge) / edge));
const breathe = (t, speed = 1) => 0.5 + 0.5 * Math.sin(t * speed);

function rounded(ctx, x, y, w, h, r, fill, stroke = null, lineWidth = 2) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
  ctx.fillStyle = fill;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.lineWidth = lineWidth;
    ctx.stroke();
  }
}

function text(ctx, value, x, y, size, color = C.white, weight = 600, align = "center", alpha = 1, family = "Arial") {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.font = `${weight} ${size}px "${family}"`;
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.fillStyle = color;
  ctx.fillText(value, x, y);
  ctx.restore();
}

function fitText(ctx, value, x, y, maxWidth, size, color, weight = 600, alpha = 1) {
  ctx.save();
  ctx.font = `${weight} ${size}px "Arial"`;
  const width = ctx.measureText(value).width;
  ctx.restore();
  text(ctx, value, x, y, Math.min(size, size * maxWidth / Math.max(1, width)), color, weight, "center", alpha);
}

function line(ctx, x1, y1, x2, y2, color = C.line, width = 2, alpha = 1) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
  ctx.stroke();
  ctx.restore();
}

function dot(ctx, x, y, r, color = C.amber, alpha = 1) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.shadowColor = color;
  ctx.shadowBlur = r * 5;
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function drawBackdrop(ctx, t, frame) {
  const glowX = 0.48 + 0.09 * Math.sin(t * 0.13);
  const glowY = 0.46 + 0.06 * Math.cos(t * 0.11);
  const bg = ctx.createRadialGradient(W * glowX, H * glowY, 10, W * 0.52, H * 0.52, H * 0.76);
  bg.addColorStop(0, "#202c37");
  bg.addColorStop(0.58, C.deep);
  bg.addColorStop(1, C.night);
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, W, H);

  ctx.save();
  ctx.strokeStyle = "rgba(222,231,227,.035)";
  ctx.lineWidth = 1;
  const drift = (t * 9) % 128;
  for (let x = -128 + drift; x < W + 128; x += 128) {
    ctx.beginPath(); ctx.moveTo(x, 180); ctx.lineTo(x - 160, H - 180); ctx.stroke();
  }
  for (let i = 0; i < 24; i += 1) {
    const seed = (i * 73.17 + 19.3) % 101;
    const x = (seed * 10.3 + 42) % W;
    const y = (i * 151.7 + t * (10 + i % 4 * 4)) % H;
    const r = 1.2 + (i % 3) * 0.6;
    dot(ctx, x, y, r, i % 5 === 0 ? C.mint : C.white, 0.16 + 0.18 * breathe(t + i, 1.5));
  }
  ctx.restore();

  // A continuous route keeps the frame alive between the narrative beats.
  ctx.save();
  ctx.beginPath();
  ctx.moveTo(58, 1420);
  ctx.bezierCurveTo(260, 1280, 290, 1510, 510, 1340);
  ctx.bezierCurveTo(720, 1170, 760, 1240, 1018, 910);
  ctx.strokeStyle = "rgba(255,180,84,.11)";
  ctx.lineWidth = 3;
  ctx.stroke();
  ctx.setLineDash([12, 18]);
  ctx.lineDashOffset = -t * 28;
  ctx.strokeStyle = "rgba(255,180,84,.22)";
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.restore();

  const p = clamp(t / 60);
  const px = mix(82, 1000, p);
  const py = 1395 - 490 * p + Math.sin(t * 0.55) * 42;
  dot(ctx, px, py, 7 + 2.2 * breathe(t, 2.3), C.amber, 0.9);
  ctx.save();
  ctx.strokeStyle = `rgba(255,180,84,${0.10 + 0.08 * breathe(t, 1.6)})`;
  ctx.lineWidth = 2;
  ctx.beginPath(); ctx.arc(px, py, 19 + 7 * breathe(t, 1.6), 0, Math.PI * 2); ctx.stroke();
  ctx.restore();

  // The frame number adds a sub-pixel shimmer without frame-order state.
  if (frame % 2 === 0) ctx.fillStyle = "rgba(255,248,239,.012)";
}

function header(ctx, t, alpha = 1) {
  const x = 78;
  text(ctx, "UNE MINUTE POUR COMMENCER", x, 104, 22, C.cream, 700, "left", alpha);
  line(ctx, x, 148, x + 190 + 24 * breathe(t, 0.75), 148, C.amber, 3, alpha * 0.72);
  text(ctx, "01 / 01", W - 78, 104, 19, C.muted, 600, "right", alpha * 0.75);
}

function pill(ctx, label, y, progress, t, tone = C.cream) {
  const p = out(progress);
  const x = mix(W + 170, W / 2, p);
  const alpha = clamp(progress * 1.8);
  const w = 570;
  rounded(ctx, x - w / 2, y - 39, w, 78, 39, "rgba(33,49,61,.93)", "rgba(231,223,211,.13)", 2);
  dot(ctx, x - w / 2 + 34 + 3 * Math.sin(t * 2), y, 6, C.amber, alpha);
  fitText(ctx, label, x + 14, y + 1, w - 95, 28, tone, 700, alpha);
}

function documentIcon(ctx, x, y, s, progress) {
  const p = out(progress);
  ctx.save(); ctx.translate(x, y); ctx.scale(p, p);
  rounded(ctx, -s * 0.31, -s * 0.40, s * 0.62, s * 0.80, s * 0.07, "#283945", "rgba(255,248,239,.6)", 3);
  line(ctx, -s * 0.18, -s * 0.17, s * 0.16, -s * 0.17, C.mint, 5, p);
  line(ctx, -s * 0.18, 0, s * 0.18, 0, C.cream, 5, p);
  line(ctx, -s * 0.18, s * 0.17, s * 0.08, s * 0.17, C.cream, 5, p * (0.7 + 0.3 * breathe(progress, 6)));
  ctx.restore();
}

function shoeIcon(ctx, x, y, s, progress) {
  const p = out(progress);
  ctx.save(); ctx.translate(x, y); ctx.scale(p, p);
  ctx.beginPath();
  ctx.moveTo(-s * 0.38, s * 0.12); ctx.lineTo(-s * 0.22, -s * 0.05);
  ctx.lineTo(-s * 0.05, -s * 0.30); ctx.lineTo(s * 0.10, -s * 0.24);
  ctx.lineTo(s * 0.18, -s * 0.04); ctx.lineTo(s * 0.37, s * 0.08);
  ctx.quadraticCurveTo(s * 0.43, s * 0.12, s * 0.39, s * 0.27);
  ctx.lineTo(-s * 0.25, s * 0.27); ctx.quadraticCurveTo(-s * 0.40, s * 0.25, -s * 0.38, s * 0.12);
  ctx.closePath(); ctx.fillStyle = "#283945"; ctx.fill(); ctx.strokeStyle = "rgba(255,248,239,.68)"; ctx.lineWidth = 3; ctx.stroke();
  line(ctx, -s * 0.06, -s * 0.18, s * 0.07, -s * 0.10, C.amber, 4, p);
  line(ctx, -s * 0.12, -s * 0.09, s * 0.02, -s * 0.02, C.amber, 4, p);
  ctx.restore();
}

function penIcon(ctx, x, y, s, progress, t) {
  const p = out(progress);
  ctx.save(); ctx.translate(x, y); ctx.rotate(-0.46 + 0.05 * Math.sin(t * 2)); ctx.scale(p, p);
  rounded(ctx, -s * 0.08, -s * 0.40, s * 0.16, s * 0.68, s * 0.07, C.amber);
  ctx.beginPath(); ctx.moveTo(-s * 0.08, s * 0.28); ctx.lineTo(s * 0.08, s * 0.28); ctx.lineTo(0, s * 0.44); ctx.closePath(); ctx.fillStyle = C.cream; ctx.fill();
  ctx.restore();
  line(ctx, x - s * 0.40, y + s * 0.45, x + s * 0.38 * p, y + s * 0.45, C.mint, 4, p * (0.8 + 0.2 * breathe(t, 5)));
}

function example(ctx, t, start, end, label, icon) {
  const a = phase(t, start, end, 0.28);
  if (a <= 0.005) return;
  const progress = out((t - start) / 0.45);
  const y = mix(1110, 1010, progress);
  rounded(ctx, 130, y - 205, 820, 430, 48, "rgba(28,42,53,.88)", "rgba(255,248,239,.16)", 2);
  ctx.save(); ctx.globalAlpha *= a;
  if (icon === "document") documentIcon(ctx, 540, y - 42, 170, progress);
  if (icon === "shoe") shoeIcon(ctx, 540, y - 42, 180, progress);
  if (icon === "pen") penIcon(ctx, 540, y - 42, 170, progress, t);
  text(ctx, label, 540, y + 142, 34, C.white, 700, "center", a);
  ctx.restore();
}

function ring(ctx, x, y, radius, progress, t) {
  ctx.save();
  ctx.lineWidth = 5;
  ctx.strokeStyle = "rgba(231,223,211,.14)";
  ctx.beginPath(); ctx.arc(x, y, radius, 0, Math.PI * 2); ctx.stroke();
  ctx.lineWidth = 9;
  ctx.lineCap = "round";
  ctx.strokeStyle = C.amber;
  ctx.shadowColor = C.amber;
  ctx.shadowBlur = 24;
  ctx.beginPath(); ctx.arc(x, y, radius, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * clamp(progress)); ctx.stroke();
  ctx.shadowBlur = 0;
  const angle = -Math.PI / 2 + Math.PI * 2 * clamp(progress);
  dot(ctx, x + Math.cos(angle) * radius, y + Math.sin(angle) * radius, 10 + 2 * breathe(t, 3), C.white);
  ctx.restore();
}

function portal(ctx, x, y, scale, t, alpha = 1) {
  const s = Math.max(0, scale);
  ctx.save(); ctx.globalAlpha *= alpha;
  ctx.translate(x, y); ctx.scale(s, s);
  ctx.shadowColor = C.amber; ctx.shadowBlur = 55 + 20 * breathe(t, 1.4);
  const fill = ctx.createLinearGradient(-150, 0, 170, 0);
  fill.addColorStop(0, "rgba(255,180,84,.08)");
  fill.addColorStop(0.55, "rgba(255,180,84,.42)");
  fill.addColorStop(1, "rgba(255,248,239,.12)");
  rounded(ctx, -150, -260, 300, 520, 148, fill, C.amber, 5);
  ctx.shadowBlur = 0;
  rounded(ctx, -104, -207, 208, 414, 105, "rgba(255,180,84,.06)", "rgba(255,248,239,.58)", 2);
  ctx.restore();
}

function sceneOne(ctx, t) {
  const a = 1 - smooth((t - 8.62) / 0.48);
  ctx.save(); ctx.globalAlpha *= a;
  header(ctx, t, a);
  const title = phase(t, 0, 5.22, 0.38);
  text(ctx, "TU ATTENDS", 540, 454 + 5 * Math.sin(t * 1.5), 88, C.white, 700, "center", title);
  fitText(ctx, "D'ÊTRE PRÊT ?", 540, 565, 850, 75, C.amber, 700, title);
  text(ctx, "PLUS D'ÉNERGIE", 540, 810, 29, C.cream, 700, "center", phase(t, 2.2, 3.35, 0.22));
  text(ctx, "PLUS DE TEMPS", 540, 910, 29, C.cream, 700, "center", phase(t, 3.35, 4.32, 0.2));
  text(ctx, "MOINS DE DOUTES", 540, 1010, 29, C.cream, 700, "center", phase(t, 4.32, 5.4, 0.2));
  text(ctx, "ATTENDRE QUE TOUT SOIT PARFAIT…", 540, 760, 32, C.cream, 700, "center", phase(t, 5.35, 7.16, 0.26));
  text(ctx, "C'EST RESTER IMMOBILE.", 540, 870, 34, C.coral, 700, "center", phase(t, 7.16, 8.68, 0.24));
  ctx.restore();
}

function sceneTwo(ctx, t) {
  const a = phase(t, 8.55, 19.55, 0.42);
  if (a <= 0.01) return;
  ctx.save(); ctx.globalAlpha *= a;
  header(ctx, t, a * 0.82);
  fitText(ctx, "NE CHANGE PAS TOUTE TA VIE.", 540, 492, 900, 39, C.muted, 700, phase(t, 8.82, 11.18, 0.26));
  fitText(ctx, "UNE SEULE CHOSE.", 540, 640, 870, 70, C.white, 700, phase(t, 11.35, 12.85, 0.24));
  example(ctx, t, 12.78, 14.1, "OUVRE LE DOCUMENT", "document");
  example(ctx, t, 14.12, 15.30, "METS TES CHAUSSURES", "shoe");
  example(ctx, t, 15.32, 16.88, "ÉCRIS LA PREMIÈRE PHRASE", "pen");
  text(ctx, "COMMENCE PETIT.", 540, 1008, 38, C.mint, 700, "center", phase(t, 16.9, 18.03, 0.22));
  text(ctx, "MAIS COMMENCE POUR DE VRAI.", 540, 1008, 36, C.white, 700, "center", phase(t, 18.03, 19.45, 0.22));
  ctx.restore();
}

function sceneThree(ctx, t) {
  const a = phase(t, 19.18, 27.98, 0.38);
  if (a <= 0.01) return;
  ctx.save(); ctx.globalAlpha *= a;
  header(ctx, t, a * 0.76);
  fitText(ctx, "NE NÉGOCIE PAS AVEC LE RÉSULTAT.", 540, 490, 940, 38, C.cream, 700, phase(t, 19.38, 22.52, 0.24));
  const p = clamp((t - 19.38) / 8.46);
  ring(ctx, 540, 920, 206, 0.32 + p * 0.65, t);
  text(ctx, "60", 540, 882, 132, C.white, 700, "center", a);
  text(ctx, "SECONDES", 540, 982, 27, C.muted, 700, "center", a);
  const labels = [
    [22.52, 23.55, "RESPIRE", C.mint],
    [23.55, 24.83, "LE PREMIER GESTE", C.amber],
    [24.83, 25.92, "PUIS LE SUIVANT", C.white],
    [25.92, 27.90, "MÊME LENTEMENT, TU AVANCES", C.mint],
  ];
  for (const [from, to, label, color] of labels) {
    const shown = phase(t, from, to, 0.32);
    rounded(ctx, 198, 1294, 684, 92, 46, "rgba(29,43,55,.9)", "rgba(255,248,239,.15)", 2);
    text(ctx, label, 540, 1340, 30, color, 700, "center", shown);
  }
  for (let i = 0; i < 5; i += 1) {
    const x = 300 + i * 120;
    dot(ctx, x, 1518, 6 + 3 * breathe(t + i * 0.3, 2), C.amber, phase(t, 19.6 + i * 1.35, 27.9, 0.25));
  }
  ctx.restore();
}

function sceneFour(ctx, t) {
  const a = phase(t, 27.62, 33.18, 0.36);
  if (a <= 0.01) return;
  ctx.save(); ctx.globalAlpha *= a;
  header(ctx, t, a * 0.73);
  fitText(ctx, "TU N'AS PAS BESOIN DE PROMETTRE", 540, 490, 950, 38, C.cream, 700, phase(t, 27.84, 29.15, 0.2));
  const six = phase(t, 29.02, 30.02, 0.18);
  const collapse = smooth((t - 29.74) / 0.7);
  const oldAlpha = six * (1 - smooth((t - 29.82) / 0.42));
  ctx.save(); ctx.translate(540, 860); ctx.scale(1 - collapse * 0.89, 1 - collapse * 0.89); ctx.globalAlpha *= oldAlpha;
  rounded(ctx, -260, -132, 520, 264, 46, "rgba(29,43,55,.92)", "rgba(255,248,239,.19)", 2);
  text(ctx, "6 MOIS", 0, 0, 82, C.muted, 700, "center", 1);
  ctx.restore();
  const one = out((t - 29.92) / 0.85);
  if (one > 0.01) {
    const s = 0.82 + 0.18 * one + 0.018 * Math.sin(t * 2.1);
    ctx.save(); ctx.translate(540, 870); ctx.scale(s, s); ctx.globalAlpha *= one;
    rounded(ctx, -288, -150, 576, 300, 50, "rgba(255,180,84,.1)", C.amber, 3);
    text(ctx, "1 MINUTE", 0, -10, 82, C.white, 700, "center", 1);
    text(ctx, "C'EST TOUT CE QU'IL TE FAUT", 0, 74, 22, C.cream, 700, "center", 1);
    ctx.restore();
  }
  fitText(ctx, "CHOISIS LE GESTE QUI VIENT.", 540, 1240, 880, 34, C.mint, 700, phase(t, 30.45, 33.12, 0.24));
  ctx.restore();
}

function sceneFive(ctx, t) {
  const a = phase(t, 32.78, 42.98, 0.3);
  if (a <= 0.01) return;
  ctx.save(); ctx.globalAlpha *= a;
  const glow = phase(t, 32.9, 42.95, 0.28);
  portal(ctx, 540, 970, 0.72 + 0.2 * smooth((t - 33) / 4) + 0.025 * Math.sin(t * 1.7), t, glow);
  fitText(ctx, "QUAND ELLE SERA PASSÉE…", 540, 470, 900, 40, C.cream, 700, phase(t, 33.0, 34.45, 0.2));
  fitText(ctx, "L'ATTENTE NE TE L'OFFRE PAS.", 540, 520, 900, 43, C.cream, 700, phase(t, 34.35, 36.62, 0.22));
  text(ctx, "UN DÉBUT.", 540, 570 + 3 * Math.sin(t * 1.4), 92, C.white, 700, "center", phase(t, 36.62, 37.5, 0.18));
  fitText(ctx, "RECOMMENCE DEMAIN.", 540, 520, 900, 52, C.mint, 700, phase(t, 37.48, 39.68, 0.24));
  fitText(ctx, "PAS PARCE QUE TU TE SENS PRÊT.", 540, 520, 920, 38, C.cream, 700, phase(t, 39.69, 41.28, 0.2));
  fitText(ctx, "PARCE QUE TU AS DÉJÀ COMMENCÉ.", 540, 520, 930, 38, C.white, 700, phase(t, 41.29, 42.98, 0.22));
  ctx.restore();
}

function sceneEnding(ctx, t) {
  const begin = 42.75;
  const p = smooth((t - begin) / 17.1);
  portal(ctx, 540, 1035, 0.82 + 0.16 * p + 0.025 * Math.sin(t * 1.2), t, phase(t, begin, 60.25, 0.32));
  const first = phase(t, 42.92, 47.82, 0.36);
  const second = phase(t, 47.86, 52.72, 0.34);
  const third = phase(t, 52.9, 55.32, 0.3);
  text(ctx, "TU AS DÉJÀ", 540, 490, 48, C.cream, 600, "center", first);
  text(ctx, "COMMENCÉ.", 540, 575 + 3 * Math.sin(t * 1.7), 78, C.white, 700, "center", first);
  text(ctx, "UNE MINUTE.", 540, 560, 84, C.white, 700, "center", second);
  text(ctx, "UN GESTE.", 540, 522, 64, C.cream, 700, "center", third);
  fitText(ctx, "COMMENCE MAINTENANT.", 540, 620, 920, 70, C.white, 700, phase(t, 55.45, 60.3, 0.42));

  const badge = phase(t, 46.0, 60.25, 0.65);
  const y = 1370;
  rounded(ctx, 244, y - 52, 592, 104, 52, "rgba(16,23,32,.58)", "rgba(255,180,84,.5)", 2);
  const d = (t * 0.25) % 1;
  dot(ctx, 275 + d * 530, y - 48, 6 + 2 * breathe(t, 3), C.amber, badge);
  text(ctx, "TA MINUTE COMMENCE ICI", 540, y, 24, C.cream, 700, "center", badge);
  const progress = (t * 0.18) % 1;
  ring(ctx, 540, 1538, 10 + progress * 62, 0.58 + 0.25 * breathe(t, 0.8), t);
}

export function renderFrame(ctx, frameIndex, timeSeconds, assets, config) {
  const t = clamp(timeSeconds, 0, 60);
  ctx.save();
  ctx.setTransform(config.width / W, 0, 0, config.height / H, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "source-over";
  ctx.clearRect(0, 0, W, H);
  drawBackdrop(ctx, t, frameIndex);
  sceneOne(ctx, t);
  sceneTwo(ctx, t);
  sceneThree(ctx, t);
  sceneFour(ctx, t);
  sceneFive(ctx, t);
  if (t >= 42.72) sceneEnding(ctx, t);
  ctx.restore();
}
