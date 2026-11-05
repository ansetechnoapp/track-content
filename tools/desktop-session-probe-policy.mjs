export const DESKTOP_SESSION_PROBE_TIMEOUT_MS = 10_000;

export function desktopSessionProbeTimeoutMs(remainingMs = DESKTOP_SESSION_PROBE_TIMEOUT_MS) {
  if (!Number.isFinite(remainingMs)) return DESKTOP_SESSION_PROBE_TIMEOUT_MS;
  return Math.max(1, Math.min(DESKTOP_SESSION_PROBE_TIMEOUT_MS, Math.trunc(remainingMs)));
}
