import { Easing, interpolate } from "remotion";
import type { GroupTransforms } from "./VectorizationTestSvg";

// Animation générique 5 s (150 frames, 30 fps) de l'outil /tools?tool=vectorize.
// Elle cible les trois couches produites par tools/vectorize_pipeline.py :
// background / character / prop. Chorégraphie sobre et réelle : parallaxe,
// avancée du personnage, respiration, zoom caméra léger, retour à la pose initiale.
const CLAMP = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

const ADVANCE: [number, number] = [18, 78]; // 0,6-2,6 s : le personnage avance
const BREATHE: [number, number] = [78, 114]; // 2,6-3,8 s : respiration + zoom
const RETURN: [number, number] = [114, 150]; // 3,8-5,0 s : retour pose initiale

const CAMERA_CENTER = { x: 540, y: 1100 };

export function vectorizeTransforms(frame: number): GroupTransforms {
  const ease = (p: number) =>
    interpolate(p, [0, 1], [0, 1], { ...CLAMP, easing: Easing.inOut(Easing.cubic) });
  const phase = (window: [number, number]) =>
    ease(interpolate(frame, window, [0, 1], CLAMP));

  const advanceP = phase(ADVANCE);
  const breatheP = phase(BREATHE);
  const returnP = phase(RETURN);

  const amount = 30 * advanceP * (1 - returnP);
  const breathing = Math.sin(breatheP * Math.PI * 2) * 4 * (1 - returnP);
  const zoom = 1 + 0.03 * Math.max(advanceP, breatheP) * (1 - returnP);
  const bgShift = -amount * 0.3; // parallaxe : le décor suit à 30 %

  return {
    background: {
      translate: [bgShift, 0],
      scale: [zoom, zoom, CAMERA_CENTER.x, CAMERA_CENTER.y],
    },
    character: {
      translate: [amount, breathing],
      scale: [zoom, zoom, CAMERA_CENTER.x, CAMERA_CENTER.y],
    },
    prop: {
      translate: [amount, breathing],
      scale: [zoom, zoom, CAMERA_CENTER.x, CAMERA_CENTER.y],
    },
  };
}
