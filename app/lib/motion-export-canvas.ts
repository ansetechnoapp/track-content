export type MotionCanvasSequence = {
  key: string;
  title: string;
  family: string;
  description: string;
};

export type MotionCanvasPalette = { background: string };
export type MotionCanvasAnimationMode = "smooth" | "spring" | "snappy" | "glitch" | "reveal";
export type MotionCanvasBackgroundMode = "gradient" | "solid" | "transparent";

export function drawExportFrame(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  progress: number,
  sequence: MotionCanvasSequence,
  values: Record<string, string>,
  palette: MotionCanvasPalette,
  accent: string,
  secondary: string,
  font: string,
  backgroundMode: MotionCanvasBackgroundMode,
  backgroundColor: string,
  animationMode: MotionCanvasAnimationMode,
  intensity: number,
  transparent: boolean,
) {
  context.clearRect(0, 0, width, height);
  if (backgroundMode !== "transparent" && !transparent) {
    context.fillStyle = backgroundColor;
    context.fillRect(0, 0, width, height);
    const glow = context.createRadialGradient(width * .72, height * .32, 0, width * .72, height * .32, width * .55);
    glow.addColorStop(0, `${secondary}66`);
    glow.addColorStop(1, `${palette.background}00`);
    context.fillStyle = glow;
    context.fillRect(0, 0, width, height);
  }
  if (sequence.key === "house-5s-pro") {
    drawHouseExportFrame(context, width, height, progress, values, accent, secondary, font, intensity);
    return;
  }
  const eased = animationMode === "snappy" ? Math.min(1, progress * 1.7) : animationMode === "spring" ? Math.min(1, progress * 1.2) : progress;
  const scale = .86 + eased * .14;
  context.save();
  context.translate(width / 2, height / 2);
  context.scale(scale, scale);
  context.globalAlpha = Math.min(1, .35 + progress * 1.2);
  context.textAlign = "center";
  context.fillStyle = accent;
  context.font = `800 ${Math.max(14, width * .018)}px ${font}`;
  context.fillText(values.eyebrow || sequence.family.toUpperCase(), 0, -height * .18);
  context.fillStyle = "#f8fafc";
  context.font = `800 ${Math.max(34, width * .085)}px ${font}`;
  const headline = values.headline || sequence.title;
  context.fillText(headline.slice(0, 24), 0, height * .03);
  context.fillStyle = "#b6bbc9";
  context.font = `500 ${Math.max(13, width * .022)}px ${font}`;
  context.fillText((values.support || sequence.description).slice(0, 48), 0, height * .14);
  context.restore();
  context.globalAlpha = .72;
  context.strokeStyle = secondary;
  context.lineWidth = Math.max(2, width * .004);
  context.beginPath();
  context.arc(width * .5, height * .5, Math.min(width, height) * (.26 + intensity / 1000), -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * progress);
  context.stroke();
  context.globalAlpha = 1;
}

export function drawHouseVideoFrame(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  progress: number,
  video: HTMLVideoElement,
  accent: string,
  secondary: string,
  font: string,
) {
  context.clearRect(0, 0, width, height);
  if (video.readyState >= 2 && video.videoWidth && video.videoHeight) {
    const scale = Math.max(width / video.videoWidth, height / video.videoHeight);
    const sourceWidth = width / scale;
    const sourceHeight = height / scale;
    const sourceX = (video.videoWidth - sourceWidth) / 2;
    const sourceY = (video.videoHeight - sourceHeight) / 2;
    context.drawImage(video, sourceX, sourceY, sourceWidth, sourceHeight, 0, 0, width, height);
  } else {
    context.fillStyle = "#0b1727";
    context.fillRect(0, 0, width, height);
  }
  drawHouseVideoOverlayFrame(context, width, height, progress, accent, secondary, font, false);
}

export function drawHouseVideoOverlayFrame(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  progress: number,
  accent: string,
  secondary: string,
  font: string,
  clearCanvas = true,
) {
  if (clearCanvas) context.clearRect(0, 0, width, height);

  const topScrim = context.createLinearGradient(0, 0, 0, height * .32);
  topScrim.addColorStop(0, "rgba(5, 16, 32, 1)");
  topScrim.addColorStop(.53125, "rgba(5, 16, 32, .98)");
  topScrim.addColorStop(.75, "rgba(5, 16, 32, .86)");
  topScrim.addColorStop(1, "rgba(5, 16, 32, 0)");
  context.fillStyle = topScrim;
  context.fillRect(0, 0, width, height * .32);

  const bottomScrim = context.createLinearGradient(0, height, 0, 0);
  bottomScrim.addColorStop(0, "rgba(5, 16, 32, 1)");
  bottomScrim.addColorStop(.07, "rgba(5, 16, 32, .98)");
  bottomScrim.addColorStop(.25, "rgba(5, 16, 32, .86)");
  bottomScrim.addColorStop(.38, "rgba(5, 16, 32, 0)");
  context.fillStyle = bottomScrim;
  context.fillRect(0, height * .62, width, height * .38);

  const easeOut = (value: number) => 1 - Math.pow(1 - Math.min(1, Math.max(0, value)), 3);
  const topIn = easeOut((progress - .04) / .16);
  const topOut = 1 - easeOut((progress - .48) / .1);
  const topAlpha = Math.min(topIn, topOut);
  const bottomAlpha = easeOut((progress - .52) / .16);
  const drawQuestion = (lines: string[], y: number, alpha: number, offsetY: number, size: number) => {
    if (alpha <= 0) return;
    context.save();
    context.globalAlpha = Math.min(1, alpha);
    context.textAlign = "center";
    context.textBaseline = "middle";
    context.fillStyle = "#ffffff";
    context.shadowColor = "rgba(0, 0, 0, .3)";
    context.shadowBlur = Math.max(3, width * .008);
    context.font = `850 ${size}px ${font}`;
    lines.forEach((line, index) => context.fillText(line, width / 2, y + offsetY + index * size * 1.08));
    context.restore();
  };
  drawQuestion(["Laquelle choisiriez-vous", "pour vivre ?"], height * .075, topAlpha, (1 - topIn) * -height * .025, Math.max(20, width * .044));
  drawQuestion(["Combien pensez-vous que", "ces constructions valent ?"], height * .87, bottomAlpha, (1 - bottomAlpha) * height * .03, Math.max(18, width * .037));

  context.save();
  context.globalAlpha = .82;
  context.fillStyle = accent;
  context.fillRect(width * .08, height * .205, width * .18 * topAlpha, Math.max(3, width * .006));
  context.fillStyle = secondary;
  context.fillRect(width * .08, height * .79, width * .18 * bottomAlpha, Math.max(3, width * .006));
  context.restore();
}

export function drawHouseExportFrame(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  progress: number,
  values: Record<string, string>,
  accent: string,
  secondary: string,
  font: string,
  intensity: number,
) {
  const ease = progress < .5 ? 2 * progress * progress : 1 - Math.pow(-2 * progress + 2, 2) / 2;
  const homeX = width * (.17 + ease * .38);
  const personX = width * (.82 - ease * .29);
  const baseline = height * .42;
  context.save();
  context.globalAlpha = .2;
  context.strokeStyle = secondary;
  context.lineWidth = Math.max(2, width * .003);
  context.setLineDash([width * .012, width * .01]);
  context.beginPath();
  context.moveTo(width * .11, baseline + height * .07);
  context.lineTo(width * .86, baseline + height * .07);
  context.stroke();
  context.setLineDash([]);

  context.globalAlpha = Math.min(1, .25 + progress * 1.2);
  context.strokeStyle = accent;
  context.lineWidth = Math.max(2, width * .006);
  context.beginPath();
  context.arc(homeX, baseline, width * .105, 0, Math.PI * 2);
  context.stroke();
  context.fillStyle = "#f8fafc";
  context.font = `800 ${Math.max(42, width * .14)}px ${font}`;
  context.textAlign = "center";
  context.fillText("⌂", homeX, baseline + height * .045);
  context.font = `800 ${Math.max(12, width * .018)}px ${font}`;
  context.fillStyle = accent;
  context.fillText("MAISON", homeX, baseline + height * .14);

  context.font = `800 ${Math.max(28, width * .085)}px "Segoe UI Emoji", ${font}`;
  context.fillStyle = secondary;
  context.fillText(values.character || "👩", personX, baseline + height * .06);
  context.font = `800 ${Math.max(11, width * .017)}px ${font}`;
  context.fillStyle = secondary;
  context.fillText("VISITE", personX, baseline + height * .14);

  const textProgress = Math.min(1, Math.max(0, (progress - .34) / .25));
  context.globalAlpha = textProgress;
  context.textAlign = "left";
  context.fillStyle = "#f8fafc";
  context.font = `850 ${Math.max(28, width * .075)}px ${font}`;
  const headlineParts = (values.headline || "UNE MAISON / QUI BOUGE.").split("/").map((part) => part.trim()).filter(Boolean);
  context.fillText((headlineParts[0] || "UNE MAISON").slice(0, 22), width * .1, height * .62 + (1 - textProgress) * height * .04);
  context.fillStyle = secondary;
  context.fillText((headlineParts[1] || "QUI BOUGE.").slice(0, 22), width * .1, height * .7 + (1 - textProgress) * height * .04);
  context.font = `500 ${Math.max(13, width * .022)}px ${font}`;
  context.fillStyle = "#cbd1df";
  context.fillText((values.support || "De l'idée à la visite").slice(0, 42), width * .1, height * .77);
  context.globalAlpha = Math.min(1, .35 + progress);
  context.font = `800 ${Math.max(12, width * .018)}px ${font}`;
  context.fillStyle = accent;
  context.fillText((values.eyebrow || "PROJET MAISON").slice(0, 26), width * .1, height * .16);
  context.globalAlpha = .75;
  context.strokeStyle = secondary;
  context.lineWidth = Math.max(2, width * .004);
  context.beginPath();
  context.arc(width * .1, height * .86, Math.min(width, height) * (.025 + intensity / 3500), -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * progress);
  context.stroke();
  context.restore();
}
