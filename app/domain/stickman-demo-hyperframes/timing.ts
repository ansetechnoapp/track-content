import { STICKMAN_DEMO_SCENES } from "./data.ts";
import { STICKMAN_DEMO_HYPERFRAMES, type StickmanPoint, type StickmanPose } from "./types.ts";

export function stickmanClamp(value: number, min = 0, max = 1): number {
  return Math.min(max, Math.max(min, value));
}

export function stickmanLerp(left: number, right: number, amount: number): number {
  return left + (right - left) * amount;
}

export function stickmanSpring(frame: number, fps: number, damping: number, stiffness: number, mass: number): number {
  const time = Math.max(0, frame) / Math.max(1, fps);
  const omega0 = Math.sqrt(stiffness / mass);
  const zeta = damping / (2 * Math.sqrt(stiffness * mass));
  if (zeta >= 1) {
    const root = Math.sqrt(zeta * zeta - 1);
    const r1 = -omega0 * (zeta - root);
    const r2 = -omega0 * (zeta + root);
    return 1 + (r2 * Math.exp(r1 * time) - r1 * Math.exp(r2 * time)) / (r1 - r2);
  }
  const omegaD = omega0 * Math.sqrt(1 - zeta * zeta);
  return 1 - Math.exp(-zeta * omega0 * time) * (Math.cos(omegaD * time) + (zeta / Math.sqrt(1 - zeta * zeta)) * Math.sin(omegaD * time));
}

export function stickmanInterpolateKeyframes(local: number, input: number[], output: number[], easing: "linear" | "in-out-cubic" | "out-cubic" = "linear"): number {
  if (input.length !== output.length || input.length < 2) throw new Error("Les points d’interpolation Stickman sont invalides.");
  let index = 0;
  while (index < input.length - 2 && local > input[index + 1]) index++;
  const progress = stickmanClamp((local - input[index]) / (input[index + 1] - input[index]));
  const eased = easing === "in-out-cubic"
    ? progress < 0.5 ? 4 * progress ** 3 : 1 - ((-2 * progress + 2) ** 3) / 2
    : easing === "out-cubic" ? 1 - (1 - progress) ** 3 : progress;
  return stickmanLerp(output[index], output[index + 1], eased);
}

export function stickmanPoint(x: number, y: number): StickmanPoint {
  return { x, y };
}

export function stickmanPoseForScene(sceneIndex: number, local: number, frame: number): StickmanPose {
  const scene = STICKMAN_DEMO_SCENES[sceneIndex];
  const t = local / Math.max(0.01, scene.end - scene.start);
  const breathe = Math.sin(frame / 18) * 1.4;
  const walk = Math.sin(frame / 5.1);
  const pose: StickmanPose = {
    head: stickmanPoint(50, 20), neck: stickmanPoint(50, 38), shoulder: stickmanPoint(50, 44),
    elbowL: stickmanPoint(35, 61), handL: stickmanPoint(28, 78), elbowR: stickmanPoint(65, 61), handR: stickmanPoint(72, 78),
    hip: stickmanPoint(50, 82), kneeL: stickmanPoint(40, 106), ankleL: stickmanPoint(36, 132), kneeR: stickmanPoint(60, 106), ankleR: stickmanPoint(66, 132),
    rotation: 0,
    expression: sceneIndex === 3 ? "sleep" : sceneIndex === 5 ? "shock" : sceneIndex === 4 ? "laugh" : "smile",
  };
  if (sceneIndex === 0) {
    pose.handL = stickmanPoint(29, 59 + Math.sin(frame / 12) * 3); pose.handR = stickmanPoint(71, 59 - Math.sin(frame / 12) * 3);
    pose.elbowL = stickmanPoint(34, 49); pose.elbowR = stickmanPoint(66, 49); pose.head.y += breathe;
  }
  if (sceneIndex === 1) {
    pose.elbowL = stickmanPoint(32, 52); pose.handL = stickmanPoint(23, 66 + walk * 3);
    pose.elbowR = stickmanPoint(67, 55); pose.handR = stickmanPoint(77, 48);
    pose.kneeL = stickmanPoint(38 + walk * 7, 106); pose.ankleL = stickmanPoint(33 + walk * 10, 132);
    pose.kneeR = stickmanPoint(62 - walk * 7, 106); pose.ankleR = stickmanPoint(68 - walk * 10, 132); pose.head.y += breathe;
  }
  if (sceneIndex === 2) {
    pose.elbowL = stickmanPoint(31, 54); pose.handL = stickmanPoint(23, 68);
    pose.elbowR = stickmanPoint(64, 54); pose.handR = stickmanPoint(76, 70 + Math.sin(frame / 4) * 2);
    pose.head.y += breathe; pose.rotation = Math.sin(frame / 24) * 1.5;
  }
  if (sceneIndex === 3) {
    pose.rotation = -18 + Math.sin(frame / 18) * 2;
    pose.head = stickmanPoint(51, 21); pose.neck = stickmanPoint(51, 39); pose.shoulder = stickmanPoint(51, 44); pose.hip = stickmanPoint(48, 82);
    pose.elbowL = stickmanPoint(35, 56); pose.handL = stickmanPoint(28, 68); pose.elbowR = stickmanPoint(66, 58); pose.handR = stickmanPoint(74, 71);
    pose.kneeL = stickmanPoint(41, 106); pose.ankleL = stickmanPoint(37, 132); pose.kneeR = stickmanPoint(60, 106); pose.ankleR = stickmanPoint(67, 132);
  }
  if (sceneIndex === 4) {
    pose.head.y += Math.sin(frame / 8) * 2; pose.shoulder.y += Math.sin(frame / 8) * 2;
    pose.elbowL = stickmanPoint(26, 47 + walk * 6); pose.handL = stickmanPoint(17, 36 + walk * 7);
    pose.elbowR = stickmanPoint(73, 57 - walk * 6); pose.handR = stickmanPoint(85, 68 - walk * 7);
    pose.kneeL = stickmanPoint(35 + walk * 7, 101); pose.ankleL = stickmanPoint(24 + walk * 12, 127);
    pose.kneeR = stickmanPoint(67 - walk * 7, 108); pose.ankleR = stickmanPoint(79 - walk * 12, 132); pose.rotation = walk * 4;
  }
  if (sceneIndex === 5) {
    const shock = stickmanClamp(t * 1.5); pose.head.y -= shock * 3;
    pose.elbowL = stickmanPoint(25, 35); pose.handL = stickmanPoint(14, 18); pose.elbowR = stickmanPoint(75, 35); pose.handR = stickmanPoint(86, 18);
    pose.kneeL = stickmanPoint(37, 108); pose.ankleL = stickmanPoint(31, 133); pose.kneeR = stickmanPoint(63, 108); pose.ankleR = stickmanPoint(69, 133);
    pose.rotation = Math.sin(frame / 3) * (1 - t) * 4;
  }
  if (sceneIndex === 6) {
    pose.head.y = 27; pose.neck.y = 43; pose.shoulder.y = 48; pose.hip.y = 84;
    pose.elbowL = stickmanPoint(32, 69); pose.handL = stickmanPoint(22, 89); pose.elbowR = stickmanPoint(68, 65); pose.handR = stickmanPoint(80, 85);
    pose.kneeL = stickmanPoint(36, 108); pose.ankleL = stickmanPoint(30, 132); pose.kneeR = stickmanPoint(64, 108); pose.ankleR = stickmanPoint(72, 132); pose.rotation = Math.sin(frame / 14) * 2;
  }
  if (sceneIndex === 7) {
    pose.head.y = 25; pose.neck.y = 45; pose.shoulder.y = 51; pose.hip.y = 86;
    pose.elbowL = stickmanPoint(33, 65); pose.handL = stickmanPoint(23, 81); pose.elbowR = stickmanPoint(67, 65); pose.handR = stickmanPoint(77, 81);
    pose.kneeL = stickmanPoint(40, 108); pose.ankleL = stickmanPoint(35, 132); pose.kneeR = stickmanPoint(60, 108); pose.ankleR = stickmanPoint(65, 132); pose.rotation = Math.sin(frame / 20) * 1.2;
  }
  return pose;
}

export function stickmanFrameState(frame: number) {
  const fps = STICKMAN_DEMO_HYPERFRAMES.fps;
  const boundedFrame = stickmanClamp(frame, 0, STICKMAN_DEMO_HYPERFRAMES.frameCount - 1);
  const time = boundedFrame / fps;
  let sceneIndex = STICKMAN_DEMO_SCENES.findIndex((scene) => time >= scene.start && time < scene.end);
  if (sceneIndex < 0) sceneIndex = 0;
  const scene = STICKMAN_DEMO_SCENES[sceneIndex];
  const local = time - scene.start;
  const entrance = stickmanSpring(Math.max(0, boundedFrame - scene.start * fps), fps, 18, 110, 0.6);
  const characterX = sceneIndex === 0 ? stickmanLerp(260, 540, stickmanClamp(entrance))
    : sceneIndex === 1 ? stickmanInterpolateKeyframes(local, [0, 1.4, 5.6, 8], [-170, 440, 600, 1180], "in-out-cubic")
      : sceneIndex === 2 ? 540 + Math.sin(local * 2.3) * 52
        : sceneIndex === 4 ? stickmanInterpolateKeyframes(local, [0, 3.5, 8.5], [150, 900, 540], "in-out-cubic")
          : sceneIndex === 6 ? 540 + Math.sin(local * 3.6) * 35 : 540;
  const characterY = sceneIndex === 3 ? 900 + Math.sin(local * 2.2) * 10
    : sceneIndex === 5 ? stickmanInterpolateKeyframes(local, [0, 0.8, 1.8, 3.4, 8], [1180, 910, 1050, 970, 1020], "out-cubic")
      : sceneIndex === 4 ? 1005 - Math.abs(Math.sin(local * Math.PI * 1.7)) * 70 : 1030 + Math.sin(boundedFrame / 10) * 10;
  const characterScale = sceneIndex === 0 ? stickmanLerp(0.9, 1.25, entrance) : sceneIndex === 4 ? 1.34 : sceneIndex === 5 ? 1.28 : 1.22;
  return { frame: boundedFrame, sceneIndex, scene, local, entrance, pose: stickmanPoseForScene(sceneIndex, local, boundedFrame), characterX, characterY, characterScale };
}

export function stickmanDemoDurationSeconds(): number {
  return STICKMAN_DEMO_HYPERFRAMES.frameCount / STICKMAN_DEMO_HYPERFRAMES.fps;
}

export function stickmanFrameAtSeconds(seconds: number): number {
  const safeSeconds = Number.isFinite(seconds) ? Math.max(0, seconds) : 0;
  return Math.min(STICKMAN_DEMO_HYPERFRAMES.frameCount - 1, Math.max(0, Math.floor(safeSeconds * STICKMAN_DEMO_HYPERFRAMES.fps + 0.00001)));
}

export function stickmanSceneStartSeconds(sceneIndex: number): number {
  const scene = STICKMAN_DEMO_SCENES[sceneIndex];
  if (!scene) throw new Error("La scène Stickman demandée n’existe pas.");
  return scene.start;
}
