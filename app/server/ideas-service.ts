import type { ContentIdea, IdeaStatus } from "../domain/ideas";
import type { Platform } from "../domain/platform";
import { ClientRequestError } from "../domain/errors";
import { getLibraryChannel, getLibrarySeeds } from "../features/ideas/content-library";
import { listTrackedChannels } from "../lib/tracked-channels";
import { trackPublicProfile } from "../lib/platform-adapters";
import { tokenize, topTerms } from "./public-analysis-service";

type RuntimeEnv = { DB?: D1Database };
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;
const memoryIdeas = new Map<string, ContentIdea[]>();
let nextMemoryId = 1;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

export async function generateIdeas(ownerUserId: string, input: { query?: string; channelIds?: string[]; platform?: Platform; audience?: string; channelKey?: string }): Promise<ContentIdea[]> {
  const platform = input.platform || "youtube";
  const tracked = (await listTrackedChannels(ownerUserId)).filter((channel) => channel.platform === platform && (!input.channelIds?.length || input.channelIds.includes(channel.channelId)));
  if (!tracked.length) throw new ClientRequestError("Ajoutez au moins un profil de la plateforme sélectionnée à votre watchlist.", 422);
  const profiles = await Promise.all(tracked.slice(0, 10).map(async (channel) => {
    try { return await trackPublicProfile(channel.channelUrl, platform); } catch { return null; }
  }));
  const available = profiles.filter((profile): profile is NonNullable<typeof profile> => Boolean(profile));
  if (!available.length) throw new Error("Aucun profil public n’a pu être lu pour générer les idées.");
  const query = input.query?.trim() || "";
  const terms = topTerms(available.flatMap((profile) => profile.contents.flatMap((content) => tokenize(`${content.title} ${content.description}`))).concat(available.flatMap((profile) => profile.themes.flatMap(tokenize))), 12).map((item) => item.term);
  const candidates = [...new Set([...(query ? tokenize(query) : []), ...terms, ...available.flatMap((profile) => profile.themes.slice(0, 5))])].slice(0, 8);
  const line = input.channelKey ? getLibraryChannel(input.channelKey) : undefined;
  const ideas = candidates.slice(0, 5).map((term, index) => buildIdea(term, index, available, input.audience || line?.audience || "personnes qui veulent comprendre le sujet", query || term, platform, input.channelKey, line?.promise));
  await saveIdeas(ownerUserId, ideas);
  const persisted = await listIdeas(ownerUserId, platform);
  const generatedTitles = new Set(ideas.map((idea) => idea.title));
  return persisted.filter((idea) => generatedTitles.has(idea.title));
}

export async function listIdeas(ownerUserId: string, platform?: Platform): Promise<ContentIdea[]> {
  const db = await database();
  if (!db) {
    seedMemoryLibrary(ownerUserId, platform);
    return (memoryIdeas.get(ownerUserId) || []).filter((idea) => !platform || idea.platform === platform);
  }
  await ensureSchema(db);
  await seedDatabaseLibrary(db, ownerUserId, platform);
  const result = await db.prepare(`SELECT id, platform, title, idea_json as ideaJson, status, created_at as createdAt, updated_at as updatedAt
    FROM content_ideas WHERE owner_user_id = ? AND (? IS NULL OR platform = ?) ORDER BY updated_at DESC LIMIT 100`)
    .bind(ownerUserId, platform ?? null, platform ?? null).all<{ id: number; platform: Platform; title: string; ideaJson: string; status: IdeaStatus; createdAt: string; updatedAt: string }>();
  return result.results.flatMap((row) => { try { return [{ ...(JSON.parse(row.ideaJson) as ContentIdea), id: row.id, status: row.status, createdAt: row.createdAt, updatedAt: row.updatedAt }]; } catch { return []; } });
}

export async function updateIdeaStatus(ownerUserId: string, ideaId: number, status: IdeaStatus): Promise<ContentIdea | null> {
  const allowed: IdeaStatus[] = ["new", "to_test", "produced", "published", "discarded"];
  if (!allowed.includes(status)) throw new Error("Statut d’idée invalide.");
  const db = await database();
  if (!db) {
    const ideas = memoryIdeas.get(ownerUserId) || [];
    const current = ideas.find((idea) => idea.id === ideaId);
    if (!current) return null;
    const next = { ...current, status, updatedAt: new Date().toISOString() };
    memoryIdeas.set(ownerUserId, ideas.map((idea) => idea.id === ideaId ? next : idea));
    return next;
  }
  await ensureSchema(db);
  const updatedAt = new Date().toISOString();
  await db.prepare("UPDATE content_ideas SET status = ?, updated_at = ? WHERE owner_user_id = ? AND id = ?").bind(status, updatedAt, ownerUserId, ideaId).run();
  const rows = await listIdeas(ownerUserId);
  return rows.find((idea) => idea.id === ideaId) || null;
}

function buildIdea(term: string, index: number, profiles: Array<Awaited<ReturnType<typeof trackPublicProfile>>>, audience: string, query: string, platform: Platform, channelKey?: string, channelPromise?: string): ContentIdea {
  const sourceProfiles = profiles.filter((profile) => profile.themes.some((theme) => theme.toLocaleLowerCase().includes(term.toLocaleLowerCase())) || profile.contents.some((content) => content.title.toLocaleLowerCase().includes(term.toLocaleLowerCase())));
  const sourceVideos = sourceProfiles.flatMap((profile) => profile.contents.filter((content) => content.title.toLocaleLowerCase().includes(term.toLocaleLowerCase())).slice(0, 2));
  const format = index % 3 === 0 ? "Démonstration courte" : index % 3 === 1 ? "Comparatif pédagogique" : "Décryptage en 3 étapes";
  return {
    id: null,
    platform,
    channelKey,
    nicheId: channelKey ? getLibraryChannel(channelKey)?.nicheId : undefined,
    title: `Ce que personne ne vous explique sur ${term}`,
    angle: `Expliquer ${term} avec un cas concret, une limite et une méthode vérifiable.`,
    audience,
    promise: channelPromise || `À la fin, le public saura quoi faire avec ${term} et quelle erreur éviter.`,
    format,
    hook: `Vous voyez souvent « ${term} », mais savez-vous vraiment comment l’utiliser ?`,
    structure: ["Accroche et question", "Contexte concret", "Méthode ou démonstration", "Erreur à éviter", "Conclusion et prochaine action"],
    reason: `Le sujet apparaît dans ${sourceProfiles.length || 1} profil(s) observé(s), mais l’angle proposé ajoute un cas concret et une vérification.`,
    sourceProfileIds: sourceProfiles.map((profile) => profile.profileId),
    sourceVideoIds: sourceVideos.map((video) => video.id),
    keywords: [...new Set([term, ...tokenize(query)])].slice(0, 8),
    competition: sourceProfiles.length >= 4 ? "forte" : sourceProfiles.length >= 2 ? "modérée" : "faible",
    originalityRisk: sourceVideos.length ? "à vérifier" : "faible",
    status: "new",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  };
}

async function saveIdeas(ownerUserId: string, ideas: ContentIdea[]): Promise<void> {
  const db = await database();
  if (!db) {
    const current = memoryIdeas.get(ownerUserId) || [];
    memoryIdeas.set(ownerUserId, [...ideas.map((idea) => ({ ...idea, id: nextMemoryId++ })), ...current].slice(0, 100));
    return;
  }
  await ensureSchema(db);
  await db.batch(ideas.map((idea) => db.prepare(`INSERT INTO content_ideas (owner_user_id, platform, title, idea_json, status, created_at, updated_at)
    VALUES (?, ?, ?, ?, ?, ?, ?)`)
    .bind(ownerUserId, idea.platform, idea.title, JSON.stringify(idea), idea.status, idea.createdAt, idea.updatedAt)));
}

function seedMemoryLibrary(ownerUserId: string, platform?: Platform): void {
  const seeds = getLibrarySeeds(platform || "youtube");
  if (!seeds.length) return;
  const current = memoryIdeas.get(ownerUserId) || [];
  const existingKeys = new Set(current.map((idea) => idea.libraryKey).filter((key): key is string => Boolean(key)));
  const missing = seeds.filter((idea) => idea.libraryKey && !existingKeys.has(idea.libraryKey));
  if (missing.length) memoryIdeas.set(ownerUserId, [...missing.map((idea, index) => ({ ...idea, id: -(index + 1) })), ...current].slice(0, 100));
}

async function seedDatabaseLibrary(db: D1Database, ownerUserId: string, platform?: Platform): Promise<void> {
  const seedPlatform = platform || "youtube";
  const seeds = getLibrarySeeds(seedPlatform);
  if (!seeds.length) return;
  const existing = await db.prepare("SELECT idea_json as ideaJson FROM content_ideas WHERE owner_user_id = ? AND platform = ?")
    .bind(ownerUserId, seedPlatform)
    .all<{ ideaJson: string }>();
  const existingKeys = new Set(existing.results.flatMap((row) => {
    try {
      const idea = JSON.parse(row.ideaJson) as ContentIdea;
      return idea.libraryKey ? [idea.libraryKey] : [];
    } catch {
      return [];
    }
  }));
  const missing = seeds.filter((idea) => idea.libraryKey && !existingKeys.has(idea.libraryKey));
  if (!missing.length) return;
  await db.batch(missing.map((idea) => db.prepare(`INSERT INTO content_ideas (owner_user_id, platform, title, idea_json, status, created_at, updated_at)
    VALUES (?, ?, ?, ?, ?, ?, ?)`)
    .bind(ownerUserId, idea.platform, idea.title, JSON.stringify(idea), idea.status, idea.createdAt, idea.updatedAt)));
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS content_ideas (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT 'youtube',
      title TEXT NOT NULL,
      idea_json TEXT NOT NULL,
      status TEXT NOT NULL DEFAULT 'new',
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_content_ideas_owner_updated ON content_ideas (owner_user_id, updated_at DESC)`),
  ]);
}
