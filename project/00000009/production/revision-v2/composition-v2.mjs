const W = 1080;
const H = 1920;
const C = {
  night: "#101720",
  deep: "#17232e",
  wall: "#22313b",
  wallLight: "#2d3d45",
  ink: "#17232e",
  paper: "#f1e9dc",
  white: "#fff8ef",
  cream: "#e7dfd3",
  muted: "#a5b0ad",
  amber: "#ffb454",
  coral: "#f17f68",
  mint: "#b8d8c6",
  blue: "#526f7c",
  shirt: "#5b777d",
  pants: "#344751",
};

const clamp = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const mix = (a, b, p) => a + (b - a) * p;
const smooth = (x) => { const p = clamp(x); return p * p * (3 - 2 * p); };
const out = (x) => 1 - Math.pow(1 - clamp(x), 3);
const breath = (t, rate = 1) => 0.5 + 0.5 * Math.sin(t * rate);
const segment = (t, start, end, fade = 0.58) => smooth((t - start) / fade) * (1 - smooth((t - end + fade) / fade));

function rounded(ctx, x, y, w, h, radius, fill, stroke = null, lineWidth = 2) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, radius);
  ctx.fillStyle = fill;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.lineWidth = lineWidth;
    ctx.stroke();
  }
}

function text(ctx, value, x, y, size, color = C.white, weight = 600, align = "center", alpha = 1) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.font = `${weight} ${size}px Arial`;
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.fillStyle = color;
  ctx.fillText(value, x, y);
  ctx.restore();
}

function line(ctx, x1, y1, x2, y2, color = C.cream, width = 3, alpha = 1) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x2, y2);
  ctx.stroke();
  ctx.restore();
}

function ellipse(ctx, x, y, rx, ry, fill, alpha = 1, stroke = null, width = 2) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.beginPath();
  ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.lineWidth = width;
    ctx.stroke();
  }
  ctx.restore();
}

function glow(ctx, x, y, radius, color, strength = 0.3) {
  const g = ctx.createRadialGradient(x, y, 2, x, y, radius);
  g.addColorStop(0, color);
  g.addColorStop(1, "rgba(16,23,32,0)");
  ctx.save();
  ctx.globalAlpha *= strength;
  ctx.fillStyle = g;
  ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
  ctx.restore();
}

function background(ctx, t, frame) {
  const p = clamp(t / 60);
  const top = ctx.createLinearGradient(0, 0, 0, H);
  top.addColorStop(0, C.night);
  top.addColorStop(0.64, C.deep);
  top.addColorStop(1, "#1b2a30");
  ctx.fillStyle = top;
  ctx.fillRect(0, 0, W, H);

  glow(ctx, mix(300, 820, p), mix(510, 245, p), 640, "#f4a663", 0.12 + 0.08 * p);
  ctx.save();
  ctx.strokeStyle = "rgba(231,223,211,.035)";
  ctx.lineWidth = 1;
  const drift = (t * 4) % 180;
  for (let x = -160 + drift; x < W + 180; x += 180) {
    ctx.beginPath();
    ctx.moveTo(x, 190);
    ctx.lineTo(x - 130, H - 120);
    ctx.stroke();
  }
  for (let i = 0; i < 17; i += 1) {
    const x = (i * 239 + 80) % W;
    const y = (i * 317 + t * (6 + i % 3 * 2)) % H;
    ellipse(ctx, x, y, 2.1, 2.1, i % 3 === 0 ? C.amber : C.white, 0.11 + 0.12 * breath(t + i, 1.5));
  }
  ctx.restore();

  // The thin animated trace persists between scenes without replacing their imagery.
  const u = p;
  ctx.save();
  ctx.beginPath();
  ctx.moveTo(42, 1690);
  ctx.bezierCurveTo(265, 1615, 310, 1765, 492, 1640);
  ctx.bezierCurveTo(684, 1510, 796, 1620, 1038, 1436);
  ctx.setLineDash([7, 22]);
  ctx.lineDashOffset = -t * 18;
  ctx.strokeStyle = "rgba(255,180,84,.22)";
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.restore();
  if (frame % 2 === 0) ctx.fillStyle = "rgba(255,248,239,.01)";
}

function windowFrame(ctx, x, y, w, h, t, dawn = 0) {
  rounded(ctx, x - 14, y - 14, w + 28, h + 28, 22, "#18242b", "rgba(241,233,220,.28)", 5);
  const sky = ctx.createLinearGradient(0, y, 0, y + h);
  sky.addColorStop(0, mixColor("#1a2732", "#e18c68", dawn));
  sky.addColorStop(0.68, mixColor("#354c57", "#f6c48f", dawn));
  sky.addColorStop(1, mixColor("#40515a", "#f1d6ac", dawn));
  ctx.fillStyle = sky;
  ctx.fillRect(x, y, w, h);

  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, w, h);
  ctx.clip();
  const sunX = x + w * (0.22 + 0.62 * dawn);
  const sunY = y + h * (0.22 + 0.22 * dawn);
  glow(ctx, sunX, sunY, 220, "#ffe0a5", 0.18 + 0.3 * dawn);
  for (let i = 0; i < 9; i += 1) {
    const bw = 52 + (i % 3) * 24;
    const bx = x + i * (w / 8) - 10;
    const bh = h * (0.18 + ((i * 17) % 33) / 100);
    ctx.fillStyle = mixColor("#263742", "#a88373", dawn * 0.55);
    ctx.fillRect(bx, y + h - bh, bw, bh + 30);
    for (let wy = y + h - bh + 18; wy < y + h - 10; wy += 32) {
      ctx.fillStyle = `rgba(255,214,155,${0.05 + dawn * 0.12})`;
      ctx.fillRect(bx + 12, wy, 7, 10);
      ctx.fillRect(bx + 29, wy, 7, 10);
    }
  }
  ctx.restore();

  ctx.save();
  ctx.strokeStyle = "rgba(241,233,220,.35)";
  ctx.lineWidth = 8;
  ctx.beginPath();
  ctx.moveTo(x + w * 0.5, y);
  ctx.lineTo(x + w * 0.5, y + h);
  ctx.moveTo(x, y + h * 0.52);
  ctx.lineTo(x + w, y + h * 0.52);
  ctx.stroke();
  ctx.restore();
}

function mixColor(a, b, p) {
  const parse = (v) => [1, 3, 5].map((i) => Number.parseInt(v.slice(i, i + 2), 16));
  const ca = parse(a);
  const cb = parse(b);
  const pc = clamp(p);
  return `rgb(${ca.map((v, i) => Math.round(mix(v, cb[i], pc))).join(",")})`;
}

function desk(ctx, x, y, w, t) {
  const top = ctx.createLinearGradient(x, y, x + w, y + 115);
  top.addColorStop(0, "#8b6954");
  top.addColorStop(0.54, "#a77c5d");
  top.addColorStop(1, "#644c42");
  ctx.beginPath();
  ctx.moveTo(x, y);
  ctx.lineTo(x + w, y - 20);
  ctx.lineTo(x + w - 30, y + 98);
  ctx.lineTo(x + 16, y + 116);
  ctx.closePath();
  ctx.fillStyle = top;
  ctx.fill();
  ctx.strokeStyle = "rgba(255,223,178,.25)";
  ctx.lineWidth = 4;
  ctx.stroke();
  const legShift = 6 * Math.sin(t * 0.35);
  line(ctx, x + 68, y + 108, x + 54, 1600 + legShift, "#463b38", 20);
  line(ctx, x + w - 74, y + 98, x + w - 68, 1595 - legShift, "#463b38", 20);
}

function laptop(ctx, x, y, scale, t, typing = 0) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(scale, scale);
  rounded(ctx, -228, -270, 456, 292, 20, "#273944", "rgba(241,233,220,.45)", 5);
  const screen = ctx.createLinearGradient(-210, -250, 210, 20);
  screen.addColorStop(0, "#d5e0dc");
  screen.addColorStop(1, "#edf0e9");
  rounded(ctx, -210, -250, 420, 252, 10, screen);
  rounded(ctx, -136, -188, 272, 162, 3, "#f8f4eb");
  line(ctx, -108, -156, 95, -156, "#c7d2cc", 6);
  line(ctx, -108, -125, 73, -125, "#d5ded8", 5);
  line(ctx, -108, -94, 36 + typing * 82, -94, C.coral, 5, 0.5 + 0.5 * breath(t, 6));
  const caretX = -108 + typing * 82;
  line(ctx, caretX, -110, caretX, -79, C.coral, 3, 0.75 + 0.2 * breath(t, 9));
  ctx.beginPath();
  ctx.moveTo(-258, 9);
  ctx.lineTo(258, 9);
  ctx.lineTo(204, 62);
  ctx.lineTo(-204, 62);
  ctx.closePath();
  ctx.fillStyle = "#77837e";
  ctx.fill();
  ctx.strokeStyle = "rgba(241,233,220,.46)";
  ctx.lineWidth = 4;
  ctx.stroke();
  rounded(ctx, -56, 17, 112, 21, 7, "#55646a");
  ctx.restore();
}

function shoe(ctx, x, y, scale, angle = 0, color = C.coral) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  ctx.scale(scale, scale);
  ctx.beginPath();
  ctx.moveTo(-144, 17);
  ctx.quadraticCurveTo(-124, -7, -92, -16);
  ctx.lineTo(-38, -93);
  ctx.quadraticCurveTo(-17, -113, 7, -94);
  ctx.lineTo(40, -34);
  ctx.quadraticCurveTo(78, -16, 123, -6);
  ctx.quadraticCurveTo(158, 6, 146, 43);
  ctx.quadraticCurveTo(136, 62, 105, 62);
  ctx.lineTo(-111, 62);
  ctx.quadraticCurveTo(-153, 57, -144, 17);
  ctx.closePath();
  ctx.fillStyle = color;
  ctx.fill();
  ctx.strokeStyle = "rgba(255,248,239,.68)";
  ctx.lineWidth = 5;
  ctx.stroke();
  line(ctx, -104, 45, 116, 42, C.cream, 7);
  line(ctx, -27, -65, 6, -43, C.white, 6);
  line(ctx, -45, -44, -10, -22, C.white, 6);
  line(ctx, -59, -26, -30, -4, C.white, 6);
  ctx.restore();
}

function notebook(ctx, x, y, scale, t, progress = 0) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(-0.06 + 0.018 * Math.sin(t * 1.2));
  ctx.scale(scale, scale);
  rounded(ctx, -282, -216, 564, 432, 24, "#a77c5d", "rgba(255,248,239,.55)", 4);
  rounded(ctx, -258, -194, 516, 388, 10, C.paper);
  line(ctx, -5, -194, -5, 194, "#d0c3b0", 4);
  for (let i = 0; i < 7; i += 1) {
    const p = clamp(progress * 7 - i);
    const x1 = -210;
    const y1 = -130 + i * 43;
    const x2 = mix(x1, 190, p);
    line(ctx, x1, y1, x2, y1, i === 0 ? C.coral : "#b5c2ba", 7, 0.82);
  }
  for (let i = 0; i < 5; i += 1) ellipse(ctx, -235, -150 + i * 70, 6, 6, "#a77c5d", 0.65);
  ctx.restore();
}

function personSitting(ctx, x, y, scale, t, writeProgress = 0) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(scale, scale);
  // Hips and legs.
  ellipse(ctx, 8, 102, 112, 76, C.pants, 1);
  ctx.beginPath();
  ctx.moveTo(-50, 122);
  ctx.quadraticCurveTo(-2, 175, 64, 202);
  ctx.lineTo(172, 206);
  ctx.quadraticCurveTo(202, 236, 182, 253);
  ctx.lineTo(27, 252);
  ctx.quadraticCurveTo(-20, 238, -102, 186);
  ctx.closePath();
  ctx.fillStyle = "#3b505a";
  ctx.fill();
  line(ctx, 89, 213, 169, 213, C.amber, 5, 0.75);
  // Torso, neck, head and hair.
  ctx.beginPath();
  ctx.moveTo(-92, 30);
  ctx.quadraticCurveTo(-125, -55, -83, -142);
  ctx.quadraticCurveTo(-45, -208, 48, -165);
  ctx.quadraticCurveTo(100, -129, 95, -37);
  ctx.lineTo(80, 58);
  ctx.quadraticCurveTo(-6, 86, -92, 30);
  ctx.closePath();
  const shirt = ctx.createLinearGradient(-100, -120, 90, 90);
  shirt.addColorStop(0, "#7e9a91");
  shirt.addColorStop(1, C.shirt);
  ctx.fillStyle = shirt;
  ctx.fill();
  ctx.fillStyle = "#bd8b70";
  ctx.fillRect(-16, -200, 37, 43);
  ellipse(ctx, -5, -247, 77, 86, "#c98f73");
  ctx.beginPath();
  ctx.moveTo(-83, -248);
  ctx.quadraticCurveTo(-92, -345, -5, -343);
  ctx.quadraticCurveTo(67, -348, 79, -280);
  ctx.quadraticCurveTo(31, -306, -1, -280);
  ctx.quadraticCurveTo(-37, -256, -83, -248);
  ctx.closePath();
  ctx.fillStyle = "#2b2e34";
  ctx.fill();
  ellipse(ctx, 28, -248, 4, 5, "#352c2a");
  line(ctx, 38, -224, 55, -227, "#925f53", 3, 0.7);
  // Arms move between hesitation and writing.
  const shoulderY = -93;
  const handX = mix(84, 294, writeProgress);
  const handY = mix(-45, 69, writeProgress) + Math.sin(t * 2.4) * 5;
  ctx.beginPath();
  ctx.moveTo(55, shoulderY);
  ctx.quadraticCurveTo(121, -71, 127, -18);
  ctx.lineTo(handX, handY - 20);
  ctx.lineTo(handX + 28, handY + 5);
  ctx.quadraticCurveTo(136, 62, 78, 36);
  ctx.closePath();
  ctx.fillStyle = "#c98f73";
  ctx.fill();
  ellipse(ctx, handX + 7, handY, 22, 17, "#d6a080");
  // Resting hand and a small wrist seam.
  line(ctx, -70, -72, -48, -58, C.coral, 5, 0.62 + 0.2 * breath(t, 1.7));
  ctx.restore();
}

function roomScene(ctx, t, alpha) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  const dawn = smooth((t - 7) / 9) * 0.36;
  windowFrame(ctx, 590, 210, 380, 450, t, dawn);
  // Wall, floor and framed art.
  ctx.fillStyle = "rgba(40,55,63,.52)";
  ctx.fillRect(0, 660, W, 960);
  ctx.fillStyle = "rgba(13,20,25,.48)";
  ctx.fillRect(0, 1500, W, 420);
  line(ctx, 0, 1503, W, 1490, "rgba(241,233,220,.18)", 5);
  rounded(ctx, 97, 312, 252, 245, 9, "#16232b", "rgba(241,233,220,.28)", 5);
  rounded(ctx, 114, 330, 218, 209, 3, "#3a5157");
  line(ctx, 141, 500, 303, 359, "rgba(255,180,84,.63)", 8);
  line(ctx, 141, 480, 295, 480, "rgba(241,233,220,.45)", 4);
  // Desk, chair and lamp.
  desk(ctx, 70, 1120, 900, t);
  rounded(ctx, 124, 1193, 113, 220, 36, "#293841", "rgba(241,233,220,.16)", 3);
  line(ctx, 182, 1402, 182, 1565, "#293841", 21);
  line(ctx, 118, 1562, 245, 1562, "#293841", 21);
  laptop(ctx, 558, 1013, 0.77, t, 0);
  // Lamp swings slightly and keeps an amber pool over the empty page.
  ctx.save();
  ctx.translate(861, 868);
  ctx.rotate(0.03 * Math.sin(t * 0.42));
  line(ctx, 0, 30, -27, -89, "#73827f", 18);
  line(ctx, -27, -89, -108, -168, "#73827f", 17);
  ctx.beginPath();
  ctx.moveTo(-156, -163);
  ctx.lineTo(-91, -207);
  ctx.lineTo(-45, -152);
  ctx.closePath();
  ctx.fillStyle = C.amber;
  ctx.fill();
  ctx.restore();
  glow(ctx, 732, 1018, 280, C.amber, 0.12 + 0.08 * breath(t, 1));
  personSitting(ctx, 294, 1140, 1.02, t, 0.03 * smooth((t - 10) / 5));
  shoe(ctx, 828, 1470, 0.64, 0.02, "#627880");
  shoe(ctx, 932, 1503, 0.57, -0.11, C.coral);
  // Wall clock: its hand advances to make waiting visible.
  ellipse(ctx, 443, 404, 66, 66, "#22313a", 1, "rgba(241,233,220,.48)", 5);
  ellipse(ctx, 443, 404, 4, 4, C.cream);
  const hour = t * 0.32;
  line(ctx, 443, 404, 443 + 27 * Math.sin(hour), 404 - 27 * Math.cos(hour), C.cream, 5);
  line(ctx, 443, 404, 443 + 43 * Math.sin(hour * 6.2), 404 - 43 * Math.cos(hour * 6.2), C.coral, 3, 0.8);
  text(ctx, "LE BON MOMENT", 540, 1830, 22, C.muted, 600, "center", segment(t, 5, 12));
  ctx.restore();
}

function closeUpAction(ctx, t, alpha) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  // A full-frame tabletop replaces the empty wall with a tangible writing space.
  const table = ctx.createLinearGradient(120, 0, 930, H);
  table.addColorStop(0, "#a77d60");
  table.addColorStop(0.48, "#725847");
  table.addColorStop(1, "#3b4140");
  ctx.fillStyle = table;
  ctx.fillRect(0, 0, W, H);
  glow(ctx, 480, 770, 710, "#ffd39b", 0.13);
  // Fine moving grain gives the broad surface life without competing with the hand.
  ctx.save();
  ctx.strokeStyle = "rgba(255,226,186,.075)";
  ctx.lineWidth = 2;
  const grain = (t * 5) % 180;
  for (let y = -180 + grain; y < H + 180; y += 180) {
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.bezierCurveTo(310, y - 24, 690, y + 20, W, y - 8);
    ctx.stroke();
  }
  ctx.restore();

  // A small cup and its slow steam establish a lived-in desk around the page.
  const steam = 0.5 + 0.5 * Math.sin(t * 1.4);
  ellipse(ctx, 845, 408, 104, 89, "rgba(16,23,32,.24)");
  ctx.save();
  ctx.lineWidth = 15;
  ctx.strokeStyle = "#d9c5a5";
  ctx.beginPath();
  ctx.ellipse(912, 390, 44, 47, 0, -Math.PI * 0.43, Math.PI * 0.43);
  ctx.stroke();
  const cup = ctx.createLinearGradient(780, 330, 890, 466);
  cup.addColorStop(0, "#f4e7d2");
  cup.addColorStop(1, "#bba58b");
  rounded(ctx, 765, 335, 125, 132, 22, cup, "rgba(255,248,239,.42)", 4);
  ellipse(ctx, 827, 341, 60, 22, "#563d31");
  for (let i = 0; i < 3; i += 1) {
    ctx.beginPath();
    ctx.moveTo(800 + i * 25, 306);
    ctx.bezierCurveTo(783 + i * 25, 284 - 7 * steam, 823 + i * 25, 270 + 5 * steam, 805 + i * 25, 245);
    ctx.strokeStyle = `rgba(255,239,214,${0.24 + 0.2 * steam})`;
    ctx.lineWidth = 4;
    ctx.stroke();
  }
  ctx.restore();

  const progress = smooth((t - 14.3) / 10.8);
  ctx.save();
  ctx.translate(540 + 16 * Math.sin(t * 0.25), 970);
  ctx.rotate(-0.04);
  notebook(ctx, 0, 0, 1.34, t, progress);
  ctx.restore();
  // The hand writes across the first ruled line, making the action readable at a glance.
  ctx.save();
  const hx = mix(805, 548, progress) + 8 * Math.sin(t * 3.2);
  const hy = 718 + 9 * Math.sin(t * 1.8);
  ctx.translate(hx, hy);
  ctx.rotate(-0.54 + 0.02 * Math.sin(t * 1.2));
  rounded(ctx, -19, -162, 38, 268, 17, C.coral, "rgba(255,248,239,.7)", 3);
  ctx.beginPath();
  ctx.moveTo(-16, 104);
  ctx.lineTo(16, 104);
  ctx.lineTo(0, 142);
  ctx.closePath();
  ctx.fillStyle = C.cream;
  ctx.fill();
  ellipse(ctx, 18, 97, 59, 36, "#d6a080");
  ctx.restore();
  // The shoe leads from the written intention to the next physical step.
  shoe(ctx, 866, 1510, 0.84, -0.04, "#627f85");
  const shoeGlow = segment(t, 17.4, 23.6, 0.5);
  glow(ctx, 874, 1500, 190, C.coral, 0.22 * shoeGlow);
  // A dotted path connects the line being written to the waiting shoe.
  ctx.save();
  ctx.beginPath();
  ctx.moveTo(540, 1290);
  ctx.bezierCurveTo(650, 1365, 726, 1332, 826, 1450);
  ctx.setLineDash([9, 17]);
  ctx.lineDashOffset = -t * 26;
  ctx.strokeStyle = "rgba(255,180,84,.8)";
  ctx.lineWidth = 4;
  ctx.stroke();
  ctx.restore();
  text(ctx, "UN SEUL GESTE", 540, 178, 30, C.cream, 700, "center", segment(t, 16, 24));
  ctx.restore();
}

function breathingScene(ctx, t, alpha) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  // Side-view figure, with breath visible in shoulders and ribcage.
  const b = breath(t * 0.7, 1.05);
  ellipse(ctx, 540, 1520, 308, 72, "rgba(11,18,23,.54)");
  ctx.beginPath();
  ctx.moveTo(260, 1470);
  ctx.quadraticCurveTo(290, 1220, 344, 943);
  ctx.quadraticCurveTo(372, 770, 505, 732);
  ctx.quadraticCurveTo(657, 690, 765, 824);
  ctx.quadraticCurveTo(833, 948, 817, 1210);
  ctx.lineTo(852, 1470);
  ctx.closePath();
  const torso = ctx.createLinearGradient(280, 810, 810, 1490);
  torso.addColorStop(0, "#78928d");
  torso.addColorStop(0.5, C.shirt);
  torso.addColorStop(1, "#314853");
  ctx.fillStyle = torso;
  ctx.fill();
  ctx.strokeStyle = "rgba(241,233,220,.38)";
  ctx.lineWidth = 5;
  ctx.stroke();
  // Head and hair silhouette.
  ellipse(ctx, 555, 635, 132, 150, "#c98f73");
  ctx.beginPath();
  ctx.moveTo(432, 655);
  ctx.quadraticCurveTo(415, 482, 561, 465);
  ctx.quadraticCurveTo(706, 473, 688, 637);
  ctx.quadraticCurveTo(628, 574, 560, 601);
  ctx.quadraticCurveTo(492, 629, 432, 655);
  ctx.closePath();
  ctx.fillStyle = "#292f35";
  ctx.fill();
  // Rib and breath arcs expand/contract with the inhale.
  for (let i = 0; i < 4; i += 1) {
    const r = 74 + i * 34 + b * 18;
    ctx.save();
    ctx.strokeStyle = i % 2 ? "rgba(184,216,198,.62)" : "rgba(255,180,84,.58)";
    ctx.lineWidth = 5 - i * 0.55;
    ctx.beginPath();
    ctx.ellipse(538, 1045, r * 1.45, r, 0, Math.PI * 1.08, Math.PI * 1.92);
    ctx.stroke();
    ctx.restore();
  }
  glow(ctx, 538, 1048, 260, C.mint, 0.16 + b * 0.1);
  // Feet settle against the floor, while one paper mark appears near the frame edge.
  shoe(ctx, 388, 1500, 0.68, 0.05, "#526d76");
  shoe(ctx, 694, 1502, 0.68, -0.03, C.coral);
  line(ctx, 195, 1370, 302 + smooth((t - 32) / 5) * 75, 1338, C.amber, 7, 0.9);
  text(ctx, "RESPIRER", 540, 256, 25, C.muted, 700, "center", segment(t, 30, 36.6));
  ctx.restore();
}

function calendarScene(ctx, t, alpha) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  // A stack of dated pages folds into one reachable note.
  const p = smooth((t - 38) / 10.5);
  const cx = 540;
  const cy = 975;
  for (let i = 5; i >= 0; i -= 1) {
    const offset = i * (1 - p) * 23;
    const angle = (i - 2.5) * 0.055 * (1 - p) + (p > 0.3 ? (i - 2.5) * 0.01 : 0);
    ctx.save();
    ctx.translate(cx + (i - 2.5) * 14 * (1 - p), cy + offset);
    ctx.rotate(angle);
    rounded(ctx, -298, -365, 596, 730, 34, i === 0 ? C.paper : "#d0c6b8", "rgba(255,248,239,.52)", 4);
    rounded(ctx, -247, -318, 494, 120, 24, i === 0 ? C.coral : "#8c9a91");
    // Calendar squares and their shadows carry the idea of months without text blocks.
    for (let row = 0; row < 4; row += 1) {
      for (let col = 0; col < 5; col += 1) {
        const selected = row === 2 && col === 2;
        const size = 34 + (selected ? p * 12 : 0);
        const x = -198 + col * 94;
        const y = -122 + row * 92;
        rounded(ctx, x - size / 2, y - size / 2, size, size, 9,
          selected ? mixColor("#81928c", C.amber, p) : "#bbc4bc", null);
      }
    }
    ctx.restore();
  }
  const handP = out((t - 43.3) / 5.2);
  ctx.save();
  ctx.translate(mix(915, 675, handP), mix(1115, 1005, handP));
  ctx.rotate(-0.24);
  ctx.beginPath();
  ctx.moveTo(-30, 132);
  ctx.quadraticCurveTo(-18, 39, -3, -25);
  ctx.quadraticCurveTo(8, -81, 34, -71);
  ctx.quadraticCurveTo(60, -57, 39, 15);
  ctx.quadraticCurveTo(94, 43, 76, 71);
  ctx.quadraticCurveTo(64, 104, -30, 132);
  ctx.closePath();
  ctx.fillStyle = "#ca9475";
  ctx.fill();
  ctx.restore();
  rounded(ctx, 420, 1000, 240, 165, 24, "rgba(255,180,84,.15)", C.amber, 4);
  text(ctx, "1 MIN", 540, 1076, 52, C.white, 700, "center", 0.78 + 0.22 * p);
  text(ctx, "LE PROCHAIN GESTE", 540, 274, 24, C.muted, 700, "center", segment(t, 43, 49.5));
  ctx.restore();
}

function doorway(ctx, x, y, scale, t, dawn = 0) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(scale, scale);
  const g = ctx.createLinearGradient(-190, 0, 190, 0);
  g.addColorStop(0, mixColor("#2b3d46", "#915f54", dawn));
  g.addColorStop(0.7, mixColor("#536a70", "#ffc888", dawn));
  g.addColorStop(1, mixColor("#314650", "#fce5b8", dawn));
  rounded(ctx, -210, -430, 420, 860, 190, g, "rgba(241,233,220,.74)", 6);
  rounded(ctx, -158, -372, 316, 744, 148, "rgba(16,23,32,.42)", "rgba(255,180,84,.85)", 5);
  glow(ctx, 60, 10, 370, "#ffe0a5", 0.3 + 0.35 * dawn);
  ctx.restore();
}

function walkScene(ctx, t, alpha) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  const p = smooth((t - 50) / 10);
  const dawn = smooth((t - 49) / 10);
  // Room opens onto an illustrated path and a brighter horizon.
  ctx.fillStyle = mixColor("#19252d", "#6d7470", dawn * 0.52);
  ctx.fillRect(0, 230, W, 1420);
  glow(ctx, 546, 810, 680, "#ffd091", 0.18 + 0.25 * dawn);
  doorway(ctx, 550, 850, 0.93 + 0.09 * Math.sin(t * 0.7), t, dawn);
  // Path perspective lines pull the eye through the doorway.
  ctx.beginPath();
  ctx.moveTo(80, 1660);
  ctx.bezierCurveTo(325, 1370, 740, 1380, 1000, 1630);
  ctx.strokeStyle = "rgba(255,180,84,.42)";
  ctx.lineWidth = 7;
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(322, 1760);
  ctx.quadraticCurveTo(478, 1380, 531, 1115);
  ctx.strokeStyle = "rgba(255,248,239,.55)";
  ctx.lineWidth = 4;
  ctx.setLineDash([14, 18]);
  ctx.lineDashOffset = -t * 35;
  ctx.stroke();
  ctx.setLineDash([]);
  // Walking figure: torso and arms bob in a readable forward stride.
  const x = mix(420, 560, p);
  const stride = Math.sin(t * 3.7);
  ellipse(ctx, x, 1510, 114, 37, "rgba(10,16,20,.44)");
  ctx.beginPath();
  ctx.moveTo(x - 79, 1142);
  ctx.quadraticCurveTo(x - 130, 1005, x - 67, 941);
  ctx.quadraticCurveTo(x + 65, 900, x + 90, 1056);
  ctx.lineTo(x + 62, 1255);
  ctx.lineTo(x - 67, 1255);
  ctx.closePath();
  ctx.fillStyle = C.shirt;
  ctx.fill();
  ellipse(ctx, x, 887, 67, 79, "#c98f73");
  ctx.beginPath();
  ctx.moveTo(x - 66, 882);
  ctx.quadraticCurveTo(x - 66, 770, x + 13, 790);
  ctx.quadraticCurveTo(x + 72, 797, x + 69, 867);
  ctx.quadraticCurveTo(x + 11, 841, x - 66, 882);
  ctx.closePath();
  ctx.fillStyle = "#292f35";
  ctx.fill();
  line(ctx, x - 41, 1220, x - 87 + 57 * stride, 1455, "#344751", 36);
  line(ctx, x + 40, 1220, x + 102 - 57 * stride, 1452, "#344751", 36);
  shoe(ctx, x - 111 + 64 * stride, 1477, 0.48, 0.07, C.coral);
  shoe(ctx, x + 117 - 64 * stride, 1473, 0.48, -0.08, "#607d84");
  // Light moves across the threshold as the person takes the first step.
  const beam = ctx.createLinearGradient(0, 700, 1080, 1500);
  beam.addColorStop(0, "rgba(255,219,160,0)");
  beam.addColorStop(0.52, `rgba(255,219,160,${0.04 + dawn * 0.11})`);
  beam.addColorStop(1, "rgba(255,219,160,0)");
  ctx.fillStyle = beam;
  ctx.fillRect(0, 620, W, 980);
  text(ctx, "TU AS COMMENCÉ", 540, 322, 29, C.cream, 700, "center", segment(t, 53, 56.6));
  text(ctx, "COMMENCE MAINTENANT", 540, 1775, 27, C.white, 700, "center", segment(t, 56, 60.5, 0.5));
  ctx.restore();
}

function smallFrameMark(ctx, t) {
  const p = clamp(t / 60);
  rounded(ctx, 73, 105, 126, 46, 23, "rgba(16,23,32,.48)", "rgba(231,223,211,.16)", 2);
  text(ctx, "01 / 01", 136, 128, 16, C.muted, 600, "center", 0.7);
  line(ctx, 73, 168, 73 + 164 * p, 168, C.amber, 3, 0.7);
}

export function renderFrame(ctx, frameIndex, timeSeconds, assets, config) {
  const t = clamp(timeSeconds, 0, 60);
  ctx.save();
  ctx.setTransform(config.width / W, 0, 0, config.height / H, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "source-over";
  ctx.clearRect(0, 0, W, H);
  background(ctx, t, frameIndex);

  // Crossfades start at each approved narration paragraph's final WordBoundary cue.
  const scenes = [
    [-0.5, 14.875, roomScene],
    [14.375, 28.246, closeUpAction],
    [27.746, 39.409, breathingScene],
    [38.909, 50.255, calendarScene],
    [49.755, 60.5, walkScene],
  ];
  for (const [start, end, draw] of scenes) {
    const a = segment(t, start, end, 0.5);
    if (a > 0.004) draw(ctx, t, a);
  }
  smallFrameMark(ctx, t);
  ctx.restore();
}
