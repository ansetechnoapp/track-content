const W = 1080;
const H = 1920;
const CUTS = {
  hesitationEnd: 14.375,
  actionEnd: 27.746,
  breathEnd: 38.909,
  minuteEnd: 49.755,
  finish: 60,
};
const IDS = {
  hesitation: "pexels-cottonbro-4769547",
  writing: "pexels-cottonbro-4769553",
  desk: "pexels-cottonbro-4769541",
};
const TITLES = [
  { start: 0, end: CUTS.hesitationEnd, lines: ["TU PEUX", "COMMENCER MAINTENANT"] },
  { start: CUTS.hesitationEnd, end: CUTS.actionEnd, lines: ["UNE SEULE", "CHOSE À LA FOIS"] },
  { start: CUTS.actionEnd, end: CUTS.breathEnd, lines: ["RESPIRER.", "PUIS AVANCER."] },
  { start: CUTS.breathEnd, end: CUTS.minuteEnd, lines: ["CHOISIS", "CETTE MINUTE."] },
  { start: CUTS.minuteEnd, end: CUTS.finish, lines: ["TU AS DÉJÀ", "COMMENCÉ."] },
];

const clamp = (v, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, v));
const smooth = (v) => { const p = clamp(v); return p * p * (3 - 2 * p); };
const easeOut = (v) => 1 - Math.pow(1 - clamp(v), 3);

function findAsset(assets, id) {
  const asset = assets.find((candidate) => candidate.id === id);
  if (!asset || asset.type !== "video") throw new Error(`Plan vidéo absent : ${id}`);
  return asset;
}

function sourceTime(id, t, assets) {
  const asset = findAsset(assets, id);
  if (id === IDS.hesitation) {
    const progress = clamp(t / CUTS.hesitationEnd);
    return progress * Math.max(0.01, asset.durationSeconds - 0.045);
  }
  if (id === IDS.writing) {
    const progress = clamp((t - CUTS.hesitationEnd) / (CUTS.minuteEnd - CUTS.hesitationEnd));
    return progress * Math.max(0.01, asset.durationSeconds - 0.045);
  }
  const progress = clamp((t - CUTS.minuteEnd) / (CUTS.finish - CUTS.minuteEnd));
  return progress * Math.min(CUTS.finish - CUTS.minuteEnd, asset.durationSeconds - 0.045);
}

function drawFootage(ctx, asset, alpha, t, chapterProgress) {
  if (alpha <= 0.001) return;
  const video = asset.element;
  if (!video?.videoWidth || !video?.videoHeight) throw new Error(`Image vidéo indisponible : ${asset.id}`);
  const imageRatio = video.videoWidth / video.videoHeight;
  const canvasRatio = W / H;
  const baseScale = imageRatio > canvasRatio ? H / video.videoHeight : W / video.videoWidth;
  const scale = baseScale * (1.012 + 0.024 * easeOut(chapterProgress) + 0.006 * Math.sin(t * 0.46));
  const width = video.videoWidth * scale;
  const height = video.videoHeight * scale;
  const driftX = Math.sin(t * 0.12) * 8;
  const driftY = Math.sin(t * 0.17 + 0.5) * 13;

  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.beginPath();
  ctx.rect(0, 0, W, H);
  ctx.clip();
  ctx.drawImage(video, (W - width) / 2 + driftX, (H - height) / 2 + driftY, width, height);
  ctx.restore();
}

function drawGrade(ctx, t) {
  const warm = ctx.createLinearGradient(0, 0, W, H);
  warm.addColorStop(0, "rgba(24,20,17,0.115)");
  warm.addColorStop(0.54, "rgba(31,22,18,0.035)");
  warm.addColorStop(1, "rgba(33,23,18,0.12)");
  ctx.fillStyle = warm;
  ctx.fillRect(0, 0, W, H);

  const lower = ctx.createLinearGradient(0, H * 0.53, 0, H);
  lower.addColorStop(0, "rgba(15,17,16,0)");
  lower.addColorStop(0.63, "rgba(15,17,16,0.12)");
  lower.addColorStop(1, "rgba(15,17,16,0.40)");
  ctx.fillStyle = lower;
  ctx.fillRect(0, 0, W, H);

  const top = ctx.createLinearGradient(0, 0, 0, H * 0.48);
  top.addColorStop(0, "rgba(15,17,16,0.22)");
  top.addColorStop(0.68, "rgba(15,17,16,0.06)");
  top.addColorStop(1, "rgba(15,17,16,0)");
  ctx.fillStyle = top;
  ctx.fillRect(0, 0, W, H * 0.48);
}

function drawTitle(ctx, t) {
  const title = TITLES.find((candidate) => t >= candidate.start && t < candidate.end);
  if (!title) return;
  const enter = easeOut((t - title.start) / 0.72);
  const stay = 1 - smooth((t - (title.start + 4.9)) / 0.6);
  const alpha = clamp(enter * stay);
  if (alpha <= 0.002) return;

  const x = 78;
  const baseY = 470 + (1 - enter) * 19;
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.shadowColor = "rgba(8,10,9,0.40)";
  ctx.shadowBlur = 22;
  ctx.shadowOffsetY = 4;
  ctx.fillStyle = "#fff9ef";
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.lineJoin = "round";
  ctx.strokeStyle = "rgba(18,18,15,0.15)";
  ctx.lineWidth = 2;

  const fontSize = title.lines[1].length > 16 ? 65 : 72;
  ctx.font = `700 ${fontSize}px Arial`;
  const lineHeight = 88;
  title.lines.forEach((line, index) => {
    const y = baseY + index * lineHeight;
    ctx.strokeText(line, x, y, 900);
    ctx.fillText(line, x, y, 900);
  });
  ctx.restore();

  const accent = 82 + 150 * easeOut((t - title.start) / 0.48);
  ctx.save();
  ctx.globalAlpha *= alpha * 0.94;
  ctx.fillStyle = "#f4af66";
  ctx.beginPath();
  ctx.roundRect(x, baseY + 26, accent, 5, 2.5);
  ctx.fill();
  ctx.restore();
}

function formatRemaining(seconds) {
  const value = Math.max(0, Math.floor(CUTS.finish - seconds));
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}

function drawMinuteProgress(ctx, t) {
  const x = 78;
  const y = H - 122;
  const width = W - 156;
  const progress = clamp(t / CUTS.finish);

  ctx.save();
  ctx.fillStyle = "rgba(255,249,239,0.34)";
  ctx.font = "600 19px Arial";
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillText("UNE MINUTE", x, y - 34);
  ctx.textAlign = "right";
  ctx.fillText(formatRemaining(t), x + width, y - 34);

  ctx.fillStyle = "rgba(255,249,239,0.52)";
  ctx.beginPath();
  ctx.roundRect(x, y, width, 4, 2);
  ctx.fill();
  ctx.fillStyle = "#f4af66";
  ctx.beginPath();
  ctx.roundRect(x, y, Math.max(4, width * progress), 4, 2);
  ctx.fill();

  const markerX = x + width * progress;
  ctx.shadowColor = "rgba(244,175,102,0.6)";
  ctx.shadowBlur = 12;
  ctx.fillStyle = "#fff9ef";
  ctx.beginPath();
  ctx.arc(markerX, y + 2, 6, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function sceneProgress(id, t) {
  if (id === IDS.hesitation) return clamp(t / CUTS.hesitationEnd);
  if (id === IDS.writing) return clamp((t - CUTS.hesitationEnd) / (CUTS.minuteEnd - CUTS.hesitationEnd));
  return clamp((t - CUTS.minuteEnd) / (CUTS.finish - CUTS.minuteEnd));
}

export async function renderFrame(ctx, frameIndex, timeSeconds, assets, config) {
  ctx.setTransform(Number(config.width) / W, 0, 0, Number(config.height) / H, 0, 0);
  const t = clamp(timeSeconds, 0, CUTS.finish);
  const hesitation = findAsset(assets, IDS.hesitation);
  const writing = findAsset(assets, IDS.writing);
  const desk = findAsset(assets, IDS.desk);

  if (t < CUTS.hesitationEnd + 0.34) {
    const p = sceneProgress(IDS.hesitation, t);
    await hesitation.seek(sourceTime(IDS.hesitation, t, assets));
    drawFootage(ctx, hesitation, 1, t, p);
    if (t > CUTS.hesitationEnd - 0.34) {
      const mix = smooth((t - CUTS.hesitationEnd + 0.34) / 0.68);
      await writing.seek(sourceTime(IDS.writing, t, assets));
      drawFootage(ctx, writing, mix, t, 0);
    }
  } else if (t < CUTS.minuteEnd + 0.34) {
    const p = sceneProgress(IDS.writing, t);
    await writing.seek(sourceTime(IDS.writing, t, assets));
    drawFootage(ctx, writing, 1, t, p);
    if (t > CUTS.minuteEnd - 0.34) {
      const mix = smooth((t - CUTS.minuteEnd + 0.34) / 0.68);
      await desk.seek(sourceTime(IDS.desk, t, assets));
      drawFootage(ctx, desk, mix, t, 0);
    }
  } else {
    const p = sceneProgress(IDS.desk, t);
    await desk.seek(sourceTime(IDS.desk, t, assets));
    drawFootage(ctx, desk, 1, t, p);
  }

  drawGrade(ctx, t);
  drawTitle(ctx, t);
  drawMinuteProgress(ctx, t);

  const fadeIn = smooth(t / 0.48);
  const fadeOut = 1 - smooth((t - (CUTS.finish - 0.72)) / 0.72);
  const opacity = Math.min(fadeIn, fadeOut);
  if (opacity < 0.999) {
    ctx.save();
    ctx.globalAlpha = 1 - opacity;
    ctx.fillStyle = "#111412";
    ctx.fillRect(0, 0, W, H);
    ctx.restore();
  }
}
