import type { Snapshot } from "../../lib/snapshots";

const HISTORY_STORAGE_PREFIX = "track-content:snapshots:";
const MAX_LOCAL_SNAPSHOTS = 90;

export function readLocalHistory(channelId: string): Snapshot[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(`${HISTORY_STORAGE_PREFIX}${channelId}`);
    const parsed = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(parsed) ? parsed.filter(isSnapshot) : [];
  } catch {
    return [];
  }
}

export function writeLocalHistory(channelId: string, snapshots: Snapshot[]): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(`${HISTORY_STORAGE_PREFIX}${channelId}`, JSON.stringify(snapshots.slice(-MAX_LOCAL_SNAPSHOTS)));
  } catch {
    // Local storage can be disabled or full; the server history remains usable.
  }
}

export function mergeSnapshots(...groups: Snapshot[][]): Snapshot[] {
  const byDate = new Map<string, Snapshot>();
  for (const group of groups) for (const snapshot of group) byDate.set(snapshot.capturedAt, snapshot);
  return [...byDate.values()].sort((left, right) => left.capturedAt.localeCompare(right.capturedAt)).slice(-MAX_LOCAL_SNAPSHOTS);
}

function isSnapshot(value: unknown): value is Snapshot {
  if (!value || typeof value !== "object") return false;
  const snapshot = value as Partial<Snapshot>;
  return typeof snapshot.id === "number" && typeof snapshot.capturedAt === "string";
}
