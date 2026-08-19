import type { VideoAnalysisReport } from "../domain/insights";
import { fetchPublicVideo } from "../lib/youtube-video";
import { tokenize, topTerms } from "./public-analysis-service";

type RuntimeEnv = { DB?: D1Database };
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;
const memoryReports = new Map<string, VideoAnalysisReport>();

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

export async function analyzePublicVideo(ownerUserId: string, rawUrl: string): Promise<VideoAnalysisReport> {
  const video = await fetchPublicVideo(rawUrl);
  const transcriptText = video.captions.map((segment) => segment.text).join(" ");
  const transcriptStatus = video.captions.length ? "captions disponibles" : "mode local requis";
  const structure = buildStructure(video.captions, video.description);
  const patterns = buildPatterns(video.title, video.description, transcriptText, video.durationSeconds);
  const report: VideoAnalysisReport = {
    videoId: video.videoId,
    videoUrl: video.url,
    title: video.title,
    description: video.description,
    publishedAt: video.publishedAt,
    durationSeconds: video.durationSeconds,
    thumbnail: video.thumbnail,
    views: video.views,
    likes: video.likes,
    channelName: video.channelName,
    transcriptStatus,
    transcriptExcerpt: transcriptText ? transcriptText.slice(0, 700) : null,
    structure,
    patterns,
    inspiration: buildInspiration(video.title, video.durationSeconds, transcriptText, structure),
    caution: "Ce rapport décrit des mécanismes éditoriaux publics. Il ne recommande pas de copier le script, la voix, les images ou la musique de la vidéo.",
    createdAt: new Date().toISOString(),
  };
  await saveReport(ownerUserId, report);
  return report;
}

export async function getVideoReport(ownerUserId: string, videoId: string): Promise<VideoAnalysisReport | null> {
  const memoryReport = memoryReports.get(`${ownerUserId}:${videoId}`);
  if (memoryReport) return memoryReport;
  const db = await database();
  if (!db) return null;
  await ensureSchema(db);
  const row = await db.prepare(`SELECT report_json as reportJson FROM video_analysis_reports WHERE owner_user_id = ? AND video_id = ? ORDER BY updated_at DESC LIMIT 1`)
    .bind(ownerUserId, videoId)
    .first<{ reportJson: string }>();
  if (!row) return null;
  try { return JSON.parse(row.reportJson) as VideoAnalysisReport; } catch { return null; }
}

function buildStructure(captions: Array<{ startSeconds: number; text: string }>, description: string): VideoAnalysisReport["structure"] {
  if (!captions.length) {
    return [
      { label: "Métadonnées", detail: "La vidéo est accessible, mais aucune transcription publique n’a été trouvée." },
      ...(description ? [{ label: "Description", detail: "La description publique peut servir à reconstruire les promesses et liens de la vidéo." }] : []),
    ];
  }
  const first = captions[0];
  const intro = captions.filter((segment) => segment.startSeconds <= 90).map((segment) => segment.text).join(" ").slice(0, 260);
  const middle = captions.filter((segment) => segment.startSeconds > 90 && segment.startSeconds < (captions.at(-1)?.startSeconds || 90) - 45).map((segment) => segment.text).join(" ").slice(0, 260);
  const ending = captions.filter((segment) => segment.startSeconds >= Math.max(0, (captions.at(-1)?.startSeconds || 0) - 60)).map((segment) => segment.text).join(" ").slice(0, 260);
  return [
    { label: "Accroche", detail: first.text.slice(0, 260), timestamp: formatTime(first.startSeconds) },
    { label: "Introduction", detail: intro || "Introduction non détectée.", timestamp: "00:00" },
    { label: "Développement", detail: middle || "Développement non segmentable avec les sous-titres disponibles." },
    { label: "Fin et appel à l’action", detail: ending || "Appel à l’action non détecté." },
  ];
}

function buildPatterns(title: string, description: string, transcript: string, durationSeconds: number | null): string[] {
  const patterns: string[] = [];
  if (title.includes("?")) patterns.push("Le titre utilise une question comme promesse d’ouverture.");
  if (/\d/.test(title)) patterns.push("Le titre contient un nombre ou une liste potentielle.");
  if (/comment|pourquoi|voici|test|comparatif|meilleur|erreur|astuce/i.test(title)) patterns.push("Le titre annonce explicitement une méthode, un test, une comparaison ou une résolution de problème.");
  if (/abonne|like|comment|description|lien|regarde|partage/i.test(`${description} ${transcript}`)) patterns.push("Un appel à l’action ou une orientation vers la description apparaît dans le texte public.");
  if (durationSeconds !== null) patterns.push(`Le format dure environ ${formatDuration(durationSeconds)}, à comparer aux formats voisins de la chaîne.`);
  const terms = topTerms(tokenize(`${title} ${description} ${transcript}`), 5).map((item) => item.term);
  if (terms.length) patterns.push(`Vocabulaire central détecté : ${terms.join(", ")}.`);
  return patterns.slice(0, 6);
}

function buildInspiration(title: string, durationSeconds: number | null, transcript: string, structure: VideoAnalysisReport["structure"]): string[] {
  const ideas = [
    `Reprendre la promesse générale « ${title.slice(0, 80)} » avec un exemple, une audience et une conclusion propres.`,
    "Tester une accroche courte suivie d’une démonstration ou d’un résultat visible.",
    structure.length >= 3 ? "Organiser la vidéo en accroche, développement et conclusion identifiable." : "Construire un plan en trois parties avant l’enregistrement.",
  ];
  if (durationSeconds !== null && durationSeconds > 600) ideas.push("Extraire une version courte avec une seule idée forte, sans copier les formulations originales.");
  if (transcript) ideas.push("Comparer les mots-clés du transcript avec ceux de votre propre niche avant de choisir un sujet.");
  return ideas.slice(0, 5);
}

function formatTime(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  const remaining = Math.floor(seconds % 60).toString().padStart(2, "0");
  return `${minutes.toString().padStart(2, "0")}:${remaining}`;
}

function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  return seconds >= 3600 ? `${Math.floor(minutes / 60)}h${minutes % 60}m` : `${minutes} min`;
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.prepare(`CREATE TABLE IF NOT EXISTS video_analysis_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_user_id TEXT NOT NULL,
    video_id TEXT NOT NULL,
    video_url TEXT NOT NULL,
    transcript_status TEXT NOT NULL,
    report_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
  )`).run();
}

async function saveReport(ownerUserId: string, report: VideoAnalysisReport): Promise<void> {
  memoryReports.set(`${ownerUserId}:${report.videoId}`, report);
  const db = await database();
  if (!db) return;
  await ensureSchema(db);
  await db.prepare(`INSERT INTO video_analysis_reports
    (owner_user_id, video_id, video_url, transcript_status, report_json, created_at, updated_at)
    VALUES (?, ?, ?, ?, ?, ?, ?)`)
    .bind(ownerUserId, report.videoId, report.videoUrl, report.transcriptStatus, JSON.stringify(report), report.createdAt, report.createdAt)
    .run();
}
