export interface LiveCamera25dPreview {
  enabled: boolean;
  panX: number;
  panY: number;
  zoom: number;
  tiltDeg: number;
  trackDepths: Record<string, number>;
}

export interface Camera25dPreset {
  id: string;
  label: string;
  panX: number;
  panY: number;
  zoom: number;
  tiltDeg: number;
}

export const CAMERA_25D_PRESETS: Camera25dPreset[] = [
  { id: 'dolly_in', label: 'Dolly In', panX: 0, panY: 0, zoom: 1.18, tiltDeg: 0 },
  { id: 'pan_right', label: 'Travelling →', panX: -120, panY: 0, zoom: 1.08, tiltDeg: 0 },
  { id: 'tilt_reveal', label: 'Élévation', panX: 0, panY: -80, zoom: 1.1, tiltDeg: 2.5 },
  { id: 'parallax_subtle', label: 'Parallaxe', panX: -60, panY: 0, zoom: 1.06, tiltDeg: 0 },
];

export function applyCamera25dTransform(
  base: { posX: number; posY: number; scaleX: number; scaleY: number; rotationDeg: number },
  trackId: string,
  cam: LiveCamera25dPreview | null,
): { posX: number; posY: number; scaleX: number; scaleY: number; rotationDeg: number } {
  if (!cam || !cam.enabled) return base;
  const rawDepth = cam.trackDepths[trackId] ?? 0;
  const depth = Math.max(-1, Math.min(1, rawDepth));
  const parallax = 1 + depth * 0.65;
  const zoomFactor = Math.max(0.25, Math.min(4, Math.pow(cam.zoom, 1 + depth * 0.35)));
  return {
    posX: base.posX + cam.panX * parallax,
    posY: base.posY + cam.panY * parallax,
    scaleX: Math.max(0.05, Math.min(20, base.scaleX * zoomFactor)),
    scaleY: Math.max(0.05, Math.min(20, base.scaleY * zoomFactor)),
    rotationDeg: base.rotationDeg + cam.tiltDeg * (1 + depth * 0.25),
  };
}

export function parseAndCheckMotionScenePatch(
  rawText: string,
): { ok: true; patch: Record<string, unknown> } | { ok: false; error: string } {
  const trimmed = rawText.trim();
  if (!trimmed) {
    return { ok: false, error: 'Le JSON patch est vide.' };
  }
  try {
    const parsed = JSON.parse(trimmed) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return { ok: false, error: 'Le patch doit être un objet JSON.' };
    }
    const obj = parsed as Record<string, unknown>;
    if (obj.schema_version !== 'motion-scene-patch.v1') {
      return {
        ok: false,
        error: "schema_version invalide (attendu : 'motion-scene-patch.v1').",
      };
    }
    return { ok: true, patch: obj };
  } catch (err) {
    return {
      ok: false,
      error: `JSON invalide : ${err instanceof Error ? err.message : String(err)}`,
    };
  }
}
