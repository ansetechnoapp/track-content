import { CODEX_TRAINING_HYPERFRAMES } from "./types.ts";

export function codexTrainingDurationSeconds(): number {
  return CODEX_TRAINING_HYPERFRAMES.frameCount / CODEX_TRAINING_HYPERFRAMES.fps;
}

export function codexTrainingSceneStartFrame(sceneIndex: number): number {
  if (!Number.isInteger(sceneIndex) || sceneIndex < 0 || sceneIndex >= CODEX_TRAINING_HYPERFRAMES.sceneFrames.length) {
    throw new Error("La scène de formation Codex demandée n’existe pas.");
  }
  return CODEX_TRAINING_HYPERFRAMES.sceneFrames.slice(0, sceneIndex).reduce((sum, frames) => sum + frames, 0);
}

export function codexClamp(value: number, min = 0, max = 1): number {
  return Math.min(max, Math.max(min, value));
}

export function codexInterpolate(frame: number, inputStart: number, inputEnd: number, outputStart: number, outputEnd: number): number {
  const progress = inputEnd === inputStart ? Number(frame >= inputEnd) : codexClamp((frame - inputStart) / (inputEnd - inputStart));
  return outputStart + (outputEnd - outputStart) * progress;
}

/** Deterministic damped spring matching the source composition's frame-based entrances. */
export function codexSpring(frame: number, fps = CODEX_TRAINING_HYPERFRAMES.fps, damping = 17, stiffness = 125, mass = 0.8): number {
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

export function codexReveal(frame: number, delay = 0, damping = 17, stiffness = 125, mass = 0.8): { opacity: number; y: number; scale: number } {
  const value = codexSpring(frame - delay, CODEX_TRAINING_HYPERFRAMES.fps, damping, stiffness, mass);
  return {
    opacity: codexInterpolate(value, 0, 1, 0.15, 1),
    y: codexInterpolate(value, 0, 1, 42, 0),
    scale: codexInterpolate(value, 0, 1, 0.94, 1),
  };
}
