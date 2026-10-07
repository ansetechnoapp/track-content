import type { GroupTransforms } from "./types.ts";

/** Five-second character motion used by the original Vectorize tool. */
export function vectorizeTransforms(frame: number): GroupTransforms {
  const clamp = (value: number, min = 0, max = 1) => Math.min(max, Math.max(min, value));
  const cubicInOut = (value: number) => value < 0.5 ? 4 * value ** 3 : 1 - ((-2 * value + 2) ** 3) / 2;
  const phase = (start: number, end: number) => cubicInOut(clamp((frame - start) / (end - start)));
  const advance = phase(18, 78);
  const breathe = phase(78, 114);
  const returnProgress = phase(114, 150);
  const amount = 30 * advance * (1 - returnProgress);
  const breathing = Math.sin(breathe * Math.PI * 2) * 4 * (1 - returnProgress);
  const zoom = 1 + 0.03 * Math.max(advance, breathe) * (1 - returnProgress);
  const backgroundShift = -amount * 0.3;
  const cameraX = 540;
  const cameraY = 1100;
  return {
    background: { translate: [backgroundShift, 0], scale: [zoom, zoom, cameraX, cameraY] },
    character: { translate: [amount, breathing], scale: [zoom, zoom, cameraX, cameraY] },
    prop: { translate: [amount, breathing], scale: [zoom, zoom, cameraX, cameraY] },
  };
}

/** Five-second turn, gesture, blink, and camera move from the vectorization test. */
export function vectorizationTestTransforms(frame: number): GroupTransforms {
  const clamp = (value: number, min = 0, max = 1) => Math.min(max, Math.max(min, value));
  const cubicInOut = (value: number) => value < 0.5 ? 4 * value ** 3 : 1 - ((-2 * value + 2) ** 3) / 2;
  const phase = (start: number, end: number) => cubicInOut(clamp((frame - start) / (end - start)));
  const headProgress = phase(18, 51);
  const armProgress = phase(51, 90);
  const blinkProgress = clamp((frame - 90) / (114 - 90));
  const advanceProgress = phase(114, 138);
  const returnProgress = phase(138, 150);
  const headAngle = 4 * headProgress * (1 - returnProgress);
  const armAngle = -10 * armProgress * (1 - returnProgress);
  const blinkScale = blinkProgress > 0 ? 1 - 0.85 * Math.sin(blinkProgress * Math.PI * 4) ** 2 : 1;
  const advance = 26 * advanceProgress * (1 - returnProgress);
  const zoom = 1 + 0.035 * advanceProgress * (1 - returnProgress);
  const cameraX = 540;
  const cameraY = 1100;
  const shoulderX = 700;
  const shoulderY = 1060;
  const armRadians = (armAngle * Math.PI) / 180;
  const handX = shoulderX;
  const handY = shoulderY - 82;
  const rotatedX = shoulderX + (handX - shoulderX) * Math.cos(armRadians) - (handY - shoulderY) * Math.sin(armRadians);
  const rotatedY = shoulderY + (handX - shoulderX) * Math.sin(armRadians) + (handY - shoulderY) * Math.cos(armRadians);
  return {
    background: { translate: [-advance * 0.3, 0], scale: [zoom, zoom, cameraX, cameraY] },
    character: { translate: [advance, 0], scale: [zoom, zoom, cameraX, cameraY] },
    "character-head-group": { rotate: [headAngle, 540, 1150] },
    "character-right-arm": { rotate: [armAngle, shoulderX, shoulderY] },
    "character-left-arm": { rotate: [armAngle * 0.3, 380, 1180] },
    "character-eyes": { scale: [1, blinkScale, 542, 946] },
    "character-mouth": { rotate: [2.5 * headProgress, 540, 990] },
    "prop-phone": {
      translate: [rotatedX - handX, rotatedY - handY],
      scale: [zoom, zoom, cameraX, cameraY],
    },
  };
}
