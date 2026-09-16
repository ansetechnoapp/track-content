import { Easing, interpolate } from "remotion";
import type { GroupTransforms } from "./VectorizationTestSvg";

// Animation 5 s (150 frames à 30 fps) du personnage vectorisé.
// Chaque entrée cible un identifiant de groupe de cleaned/optimized.svg.
const CLAMP = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

// fenêtres en frames
const HEAD_TURN: [number, number] = [18, 51]; // 0,6-1,7 s : la tête se tourne
const ARM_RAISE: [number, number] = [51, 90]; // 1,7-3,0 s : le bras se lève
const BLINK: [number, number] = [90, 114]; // 3,0-3,8 s : double clignement
const ADVANCE: [number, number] = [114, 138]; // 3,8-4,6 s : avancée + zoom
const RETURN: [number, number] = [138, 150]; // 4,6-5,0 s : retour à la pose

// pivots en coordonnées SVG (cou et épaules)
const HEAD_PIVOT = { x: 540, y: 1150 };
const SHOULDER_RIGHT = { x: 700, y: 1060 };
const SHOULDER_LEFT = { x: 380, y: 1180 };
const CAMERA_CENTER = { x: 540, y: 1100 };
const EYE_CENTER = { x: 542, y: 946 };

export function vectorizationTestTransforms(frame: number): GroupTransforms {
  const ease = (p: number) =>
    interpolate(p, [0, 1], [0, 1], { ...CLAMP, easing: Easing.inOut(Easing.cubic) });
  const phase = (window: [number, number]) =>
    ease(interpolate(frame, window, [0, 1], CLAMP));

  const headP = phase(HEAD_TURN);
  const armP = phase(ARM_RAISE);
  const blinkP = interpolate(frame, BLINK, [0, 1], CLAMP);
  const advP = phase(ADVANCE);
  const retP = phase(RETURN);

  const headAngle = 4 * headP * (1 - retP);
  const armAngle = -10 * armP * (1 - retP);
  const blinkScale =
    blinkP > 0 ? 1 - 0.85 * Math.sin(blinkP * Math.PI * 4) ** 2 : 1;
  const advance = 26 * advP * (1 - retP);
  const bgShift = -advance * 0.3; // parallaxe : décor à 30 %, sens inverse
  const zoom = 1 + 0.035 * advP * (1 - retP); // léger zoom caméra

  // le téléphone suit la main droite : on applique au téléphone le déplacement
  // subi par la main lors de la rotation du bras autour de l'épaule.
  const armRad = (armAngle * Math.PI) / 180;
  const handX = SHOULDER_RIGHT.x;
  const handY = SHOULDER_RIGHT.y - 82;
  const rotatedX =
    SHOULDER_RIGHT.x +
    (handX - SHOULDER_RIGHT.x) * Math.cos(armRad) -
    (handY - SHOULDER_RIGHT.y) * Math.sin(armRad);
  const rotatedY =
    SHOULDER_RIGHT.y +
    (handX - SHOULDER_RIGHT.x) * Math.sin(armRad) +
    (handY - SHOULDER_RIGHT.y) * Math.cos(armRad);

  return {
    background: {
      translate: [bgShift, 0],
      scale: [zoom, zoom, CAMERA_CENTER.x, CAMERA_CENTER.y],
    },
    character: {
      translate: [advance, 0],
      scale: [zoom, zoom, CAMERA_CENTER.x, CAMERA_CENTER.y],
    },
    "character-head-group": {
      rotate: [headAngle, HEAD_PIVOT.x, HEAD_PIVOT.y],
    },
    "character-right-arm": {
      rotate: [armAngle, SHOULDER_RIGHT.x, SHOULDER_RIGHT.y],
    },
    "character-left-arm": {
      rotate: [armAngle * 0.3, SHOULDER_LEFT.x, SHOULDER_LEFT.y],
    },
    "character-eyes": {
      scale: [1, blinkScale, EYE_CENTER.x, EYE_CENTER.y],
    },
    "character-mouth": {
      rotate: [2.5 * headP, 540, 990],
    },
    "prop-phone": {
      translate: [rotatedX - handX, rotatedY - handY],
      scale: [zoom, zoom, CAMERA_CENTER.x, CAMERA_CENTER.y],
    },
  };
}
