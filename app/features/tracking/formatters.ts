const compact = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });
const integer = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
const date = new Intl.DateTimeFormat("fr-FR", { day: "2-digit", month: "short", year: "numeric" });

export function formatCompact(value: number | null): string {
  return value === null ? "—" : compact.format(value);
}

export function formatInteger(value: number | null): string {
  return value === null ? "—" : integer.format(value);
}

export function formatDate(value: string | null): string {
  if (!value) return "—";
  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? "—" : date.format(parsed);
}

export function formatAge(value: string): string {
  const timestamp = new Date(value).getTime();
  if (!Number.isFinite(timestamp)) return "date inconnue";
  const days = Math.max(0, Math.floor((Date.now() - timestamp) / 86400000));
  return days === 0 ? "aujourd’hui" : `il y a ${days} jour${days > 1 ? "s" : ""}`;
}

export function formatSubscribers(value: string): string {
  return value.replace(/\s*(subscribers|abonnés?)\s*/i, "").trim() || "—";
}

export function formatDuration(seconds: number | null): string {
  if (seconds === null) return "";
  const minutes = Math.floor(seconds / 60);
  const remaining = seconds % 60;
  return `${minutes}:${String(remaining).padStart(2, "0")}`;
}
