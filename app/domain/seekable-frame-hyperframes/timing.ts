export function boundedFrame(frame: number, frameCount: number): number {
  return Math.max(0, Math.min(frameCount - 1, Math.floor(frame + 0.00001)));
}

export function frameSequenceDuration(frameCount: number, fps: number): number {
  if (!Number.isInteger(frameCount) || frameCount < 1) throw new Error("Une composition HyperFrames doit contenir au moins une image.");
  if (!Number.isFinite(fps) || fps < 1) throw new Error("La cadence HyperFrames doit être positive.");
  return frameCount / fps;
}
