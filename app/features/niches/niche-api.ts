export type ReferenceMetrics = {
  name: string;
  handle: string;
  url: string;
  capturedAt: string;
  subscribers: string;
  subscriberCount: number | null;
  videoCount: number | null;
  postsLast30Days: number;
  averageDaysBetweenUploads: number | null;
  lastUploadAt: string | null;
  sampleSize: number;
  averageViews: number | null;
  medianViews: number | null;
  medianViewsPerSubscriber: number | null;
  likeRate: number | null;
  shortShare: number | null;
  themes: string[];
  latestVideoTitle: string | null;
};

export type ReferenceComparisonRow = {
  referenceId: string;
  ok: boolean;
  data?: ReferenceMetrics;
  error?: string;
};

export type ReferenceComparison = {
  capturedAt: string;
  requestedIds: string[];
  results: ReferenceComparisonRow[];
  sourceNote: string;
};

export async function fetchReferenceComparison(referenceIds: string[]): Promise<ReferenceComparison> {
  const response = await fetch("/api/niches/compare", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ referenceIds }),
    cache: "no-store",
  });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La comparaison est indisponible."));
  if (!isRecord(payload) || !Array.isArray(payload.results)) {
    throw new Error("La réponse de comparaison est incomplète.");
  }
  return payload as unknown as ReferenceComparison;
}

async function readJson(response: Response): Promise<unknown> {
  try {
    return await response.json();
  } catch {
    return null;
  }
}

function readError(payload: unknown, fallback: string): string {
  return isRecord(payload) && typeof payload.error === "string" ? payload.error : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object";
}
