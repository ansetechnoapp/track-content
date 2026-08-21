import type { VideoAnalysisReport } from "../domain/insights";
import type { Platform } from "../domain/platform";
import { fetchPublicContent } from "../lib/platform-adapters";
import { tokenize, topTerms } from "./public-analysis-service";

type RuntimeEnv = { DB?: D1Database };
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;
const memoryReports = new Map<string, VideoAnalysisReport>();

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}
export async function analyzePublicVideo(ownerUserId: string, rawUrl: string): Promise<VideoAnalysisReport> {
  const video = await fetchPublicContent(rawUrl);
  const transcriptText = video.captions.map((segment) => segment.text).join(" ");
  const transcriptStatus = video.captions.length ? "captions disponibles" : "mode local requis";
  const structure = buildStructure(video.captions, video.description);
  const report: VideoAnalysisReport = {
    platform: video.platform,
    videoId: video.id,
    videoUrl: video.url,
    title: video.title,
    description: video.description,
    publishedAt: video.publishedAt,
    durationSeconds: video.durationSeconds,
    thumbnail: video.thumbnail || "",
    views: video.views,
    likes: video.likes,
    channelName: video.channelName ?? null,
    transcriptStatus,
    transcriptExcerpt: transcriptText ? transcriptText.slice(0, 700) : null,
    structure,
    patterns: buildPatterns(video.title, video.description, transcriptText, video.durationSeconds),
    inspiration: buildInspiration(video.title, video.durationSeconds, transcriptText, structure),
    caution: "Ce rapport décrit des mécanismes éditoriaux publics. Il ne recommande pas de copier le script, la voix, les images ou la musique de la vidéo.",
    createdAt: new Date().toISOString(),
    audience: inferAudience(`${video.title} ${video.description}`),
    promise: inferPromise(video.title, video.description),
    format: video.isShort ? "Format court vertical" : "Format long ou standard",
    pace: inferPace(transcriptText, video.durationSeconds),
    hashtags: video.hashtags,
    adaptationPlan: buildAdaptationPlan(video.title, video.platform),
  };
  await saveReport(ownerUserId, report);
  return report;
}

export async function getVideoReport(ownerUserId: string, videoId: string, platform: Platform = "youtube"): Promise<VideoAnalysisReport | null> {
  const memoryReport = memoryReports.get(`${ownerUserId}:${platform}:${videoId}`);
  if (memoryReport) return memoryReport;
  const db = await database();
  if (!db) return null;
  await ensureSchema(db);
  const row = await db.prepare(`SELECT report_json as reportJson FROM video_analysis_reports
    WHERE owner_user_id = ? AND platform = ? AND video_id = ? ORDER BY updated_at DESC LIMIT 1`)
    .bind(ownerUserId, platform, videoId).first<{ reportJson: string }>();
  if (!row) return null;
  try { return JSON.parse(row.reportJson) as VideoAnalysisReport; } catch { return null; }
}

function buildStructure(captions: Array<{ startSeconds: number; text: string }>, description: string): VideoAnalysisReport["structure"] {
  if (!captions.length) return [{ label: "Métadonnées", detail: "La vidéo est accessible, mais aucune transcription publique n’a été trouvée." }, ...(description ? [{ label: "Description", detail: "La description publique peut servir à reconstruire la promesse et les liens de la vidéo." }] : [])];
  const last = captions.at(-1)?.startSeconds || 90;
  const intro = captions.filter((segment) => segment.startSeconds <= Math.min(90, last / 3)).map((segment) => segment.text).join(" ").slice(0, 260);
  const middle = captions.filter((segment) => segment.startSeconds > last / 3 && segment.startSeconds < last - 45).map((segment) => segment.text).join(" ").slice(0, 260);
  const ending = captions.filter((segment) => segment.startSeconds >= Math.max(0, last - 60)).map((segment) => segment.text).join(" ").slice(0, 260);
  return [
    { label: "Accroche", detail: captions[0].text.slice(0, 260), timestamp: formatTime(captions[0].startSeconds) },
    { label: "Introduction", detail: intro || "Introduction non détectée.", timestamp: "00:00" },
    { label: "Développement", detail: middle || "Développement non segmentable avec les sous-titres disponibles." },
    { label: "Fin et appel à l’action", detail: ending || "Appel à l’action non détecté." },
  ];
}

function buildPatterns(title: string, description: string, transcript: string, durationSeconds: number | null): string[] {
  const patterns: string[] = [];
  if (title.includes("?")) patterns.push("Le titre utilise une question comme promesse d’ouverture.");
  if (/\d/.test(title)) patterns.push("Le titre contient un nombre ou une liste potentielle.");
  if (/comment|pourquoi|voici|test|comparatif|meilleur|erreur|astuce/i.test(title)) patterns.push("Le titre annonce une méthode, un test, une comparaison ou une résolution de problème.");
  if (/abonne|like|comment|description|lien|regarde|partage/i.test(`${description} ${transcript}`)) patterns.push("Un appel à l’action ou une orientation vers la description apparaît dans le texte public.");
  if (durationSeconds !== null) patterns.push(`Le format dure environ ${formatDuration(durationSeconds)}, à comparer aux formats voisins.`);
  const terms = topTerms(tokenize(`${title} ${description} ${transcript}`), 5).map((item) => item.term);
  if (terms.length) patterns.push(`Vocabulaire central détecté : ${terms.join(", ")}.`);
  return patterns.slice(0, 6);
}

function buildInspiration(title: string, durationSeconds: number | null, transcript: string, structure: VideoAnalysisReport["structure"]): string[] {
  const ideas = [
    `Reprendre la question générale de « ${title.slice(0, 80)} » avec un exemple, une audience et une conclusion propres.`,
    "Tester une accroche courte suivie d’une démonstration ou d’un résultat visible.",
    structure.length >= 3 ? "Organiser la vidéo en accroche, développement et conclusion identifiable." : "Construire un plan en trois parties avant l’enregistrement.",
  ];
  if (durationSeconds !== null && durationSeconds > 600) ideas.push("Extraire une version courte avec une seule idée forte, sans copier les formulations originales.");
  if (transcript) ideas.push("Comparer les mots-clés de la transcription avec ceux de votre propre niche avant de choisir un sujet.");
  return ideas.slice(0, 5);
}

function buildAdaptationPlan(title: string, platform: Platform): string[] {
  return [
    `Choisir un sujet voisin de « ${title.slice(0, 70)} » sans reprendre son expression exacte.`,
    "Remplacer l’exemple, les preuves, la narration et les assets par des éléments détenus ou autorisés.",
    platform === "tiktok" ? "Adapter la promesse à une séquence verticale courte et vérifiable." : "Adapter la structure à votre audience et à vos propres preuves.",
    "Relire les faits et vérifier les droits avant tout montage.",
  ];
}

function inferAudience(text: string): string {
  if (/débutant|commencer|apprendre|expliquer/i.test(text)) return "Débutants qui cherchent une explication guidée";
  if (/pro|avancé|expert|stratégie/i.test(text)) return "Public déjà familier du sujet";
  return "Public intéressé par le sujet de la vidéo";
}

function inferPromise(title: string, description: string): string {
  return (title || description).replace(/\s+/g, " ").trim().slice(0, 180) || "Promesse publique non détectée.";
}

function inferPace(transcript: string, durationSeconds: number | null): string {
  if (!transcript || !durationSeconds) return "Rythme non mesurable sans transcription complète.";
  const wordsPerMinute = tokenize(transcript).length / (durationSeconds / 60);
  return wordsPerMinute > 170 ? "rapide" : wordsPerMinute < 100 ? "posé" : "modéré";
}

function formatTime(seconds: number): string { const minutes = Math.floor(seconds / 60); return `${minutes.toString().padStart(2, "0")}:${Math.floor(seconds % 60).toString().padStart(2, "0")}`; }
function formatDuration(seconds: number): string { if (seconds < 60) return `${seconds}s`; const minutes = Math.floor(seconds / 60); return seconds >= 3600 ? `${Math.floor(minutes / 60)}h${minutes % 60}m` : `${minutes} min`; }

async function ensureSchema(db: D1Database): Promise<void> {
  await db.prepare(`CREATE TABLE IF NOT EXISTS video_analysis_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT, owner_user_id TEXT NOT NULL, platform TEXT NOT NULL DEFAULT 'youtube', video_id TEXT NOT NULL,
    video_url TEXT NOT NULL, transcript_status TEXT NOT NULL, report_json TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
  )`).run();
  const columns = await db.prepare("PRAGMA table_info(video_analysis_reports)").all<{ name: string }>();
  if (!columns.results.some((column) => column.name === "platform")) await db.prepare("ALTER TABLE video_analysis_reports ADD COLUMN platform TEXT NOT NULL DEFAULT 'youtube'").run();
}

async function saveReport(ownerUserId: string, report: VideoAnalysisReport): Promise<void> {
  const platform = report.platform || "youtube";
  memoryReports.set(`${ownerUserId}:${platform}:${report.videoId}`, report);
  const db = await database();
  if (!db) return;
  await ensureSchema(db);
  await db.prepare(`INSERT INTO video_analysis_reports
    (owner_user_id, platform, video_id, video_url, transcript_status, report_json, created_at, updated_at)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?)`)
    .bind(ownerUserId, platform, report.videoId, report.videoUrl, report.transcriptStatus, JSON.stringify(report), report.createdAt, report.createdAt).run();
}
