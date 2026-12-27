import type { Platform } from "../domain/platform";
import { nicheCandidates } from "../features/niches/niche-analysis";
import { resolveOptionalD1Database } from "../server/d1-runtime";

export type NicheLinkRole = "core" | "adjacent" | "experiment";
export type NicheDefinitionSource = "builtin" | "custom" | "desktop";

export type NicheDefinition = {
  id: string;
  label: string;
  description: string;
  promise: string;
  pillars: string[];
  editorialFit: number;
  source: NicheDefinitionSource;
  updatedAt: string | null;
};

export type ChannelNicheLink = {
  ownerUserId: string;
  platform: Platform;
  channelId: string;
  nicheId: string;
  role: NicheLinkRole;
  sharePct: number;
  isPrimary: boolean;
  notes: string;
  createdAt: string;
  updatedAt: string;
};

export type NicheDefinitionInput = {
  id?: string;
  label: string;
  description?: string;
  promise?: string;
  pillars?: string[];
  editorialFit?: number;
  source?: "custom" | "desktop";
};

export type ChannelNicheLinkInput = {
  nicheId: string;
  role?: NicheLinkRole;
  sharePct?: number;
  isPrimary?: boolean;
  notes?: string;
};

type NicheDefinitionRow = {
  ownerUserId: string;
  nicheId: string;
  label: string;
  description: string;
  promise: string;
  pillarsJson: string;
  editorialFit: number;
  source: string;
  createdAt: string;
  updatedAt: string;
};

type ChannelNicheLinkRow = {
  ownerUserId: string;
  platform: string;
  channelId: string;
  nicheId: string;
  role: string;
  sharePct: number;
  isPrimary: number;
  notes: string;
  createdAt: string;
  updatedAt: string;
};

const VALID_ROLES = new Set<NicheLinkRole>(["core", "adjacent", "experiment"]);
const VALID_SOURCES = new Set<NicheDefinitionSource>(["builtin", "custom", "desktop"]);

const memoryDefinitions = new Map<string, NicheDefinition & { ownerUserId: string; createdAt: string }>();
const memoryLinks = new Map<string, ChannelNicheLink>();

function definitionKey(ownerUserId: string, nicheId: string): string {
  return `${ownerUserId}:${nicheId}`;
}

function linkKey(ownerUserId: string, platform: Platform, channelId: string, nicheId: string): string {
  return `${ownerUserId}:${platform}:${channelId}:${nicheId}`;
}

export function normalizePlatform(value: unknown): Platform {
  return value === "tiktok" ? "tiktok" : "youtube";
}

export function normalizeNicheId(raw: string): string {
  const cleaned = raw
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 64);
  if (!cleaned) {
    throw new Error("Identifiant de niche invalide.");
  }
  return cleaned;
}

export function normalizeNicheRole(value: unknown): NicheLinkRole {
  if (typeof value === "string" && VALID_ROLES.has(value as NicheLinkRole)) {
    return value as NicheLinkRole;
  }
  if (value === "coeur" || value === "cœur") return "core";
  if (value === "experimentation" || value === "expérimentation") return "experiment";
  return "core";
}

export function normalizeSharePct(value: unknown): number {
  if (value === undefined || value === null || value === "") return 0;
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) {
    throw new Error("La part éditoriale (sharePct) doit être un nombre.");
  }
  const rounded = Math.round(parsed);
  if (rounded < 0 || rounded > 100) {
    throw new Error("La part éditoriale (sharePct) doit être comprise entre 0 et 100.");
  }
  return rounded;
}

function parsePillars(raw: string): string[] {
  try {
    const parsed = JSON.parse(raw) as unknown;
    return Array.isArray(parsed)
      ? parsed.filter((item): item is string => typeof item === "string" && item.trim().length > 0).slice(0, 12)
      : [];
  } catch {
    return [];
  }
}

function definitionFromRow(row: NicheDefinitionRow): NicheDefinition {
  const source: NicheDefinitionSource = VALID_SOURCES.has(row.source as NicheDefinitionSource)
    ? (row.source as NicheDefinitionSource)
    : "custom";
  return {
    id: row.nicheId,
    label: row.label,
    description: row.description,
    promise: row.promise,
    pillars: parsePillars(row.pillarsJson),
    editorialFit: Math.min(100, Math.max(0, Number(row.editorialFit) || 0)),
    source,
    updatedAt: row.updatedAt || null,
  };
}

function linkFromRow(row: ChannelNicheLinkRow): ChannelNicheLink {
  return {
    ownerUserId: row.ownerUserId,
    platform: normalizePlatform(row.platform),
    channelId: row.channelId,
    nicheId: row.nicheId,
    role: normalizeNicheRole(row.role),
    sharePct: Math.min(100, Math.max(0, Math.round(Number(row.sharePct) || 0))),
    isPrimary: row.isPrimary === 1,
    notes: row.notes || "",
    createdAt: row.createdAt,
    updatedAt: row.updatedAt,
  };
}

function builtinDefinitions(): NicheDefinition[] {
  return nicheCandidates.map((item) => ({
    id: item.id,
    label: item.label,
    description: item.description,
    promise: item.promise,
    pillars: [...item.pillars],
    editorialFit: item.editorialFit,
    source: "builtin" as const,
    updatedAt: null,
  }));
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS niche_definitions_v1 (
      owner_user_id TEXT NOT NULL,
      niche_id TEXT NOT NULL,
      label TEXT NOT NULL,
      description TEXT NOT NULL DEFAULT '',
      promise TEXT NOT NULL DEFAULT '',
      pillars_json TEXT NOT NULL DEFAULT '[]',
      editorial_fit INTEGER NOT NULL DEFAULT 70,
      source TEXT NOT NULL DEFAULT 'custom',
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      PRIMARY KEY (owner_user_id, niche_id)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_niche_definitions_v1_owner_updated
      ON niche_definitions_v1 (owner_user_id, updated_at)`),
    db.prepare(`CREATE TABLE IF NOT EXISTS channel_niche_links_v1 (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT 'youtube',
      channel_id TEXT NOT NULL,
      niche_id TEXT NOT NULL,
      role TEXT NOT NULL DEFAULT 'core',
      share_pct INTEGER NOT NULL DEFAULT 0,
      is_primary INTEGER NOT NULL DEFAULT 0,
      notes TEXT NOT NULL DEFAULT '',
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      UNIQUE (owner_user_id, platform, channel_id, niche_id)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_channel_niche_links_v1_owner_channel
      ON channel_niche_links_v1 (owner_user_id, platform, channel_id)`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_channel_niche_links_v1_owner_niche
      ON channel_niche_links_v1 (owner_user_id, niche_id)`),
  ]);
}

export async function listNicheDefinitions(ownerUserId: string): Promise<NicheDefinition[]> {
  const merged = new Map<string, NicheDefinition>();
  for (const builtin of builtinDefinitions()) {
    merged.set(builtin.id, builtin);
  }
  const db = await resolveOptionalD1Database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`SELECT owner_user_id as ownerUserId, niche_id as nicheId,
      label, description, promise, pillars_json as pillarsJson, editorial_fit as editorialFit,
      source, created_at as createdAt, updated_at as updatedAt
      FROM niche_definitions_v1 WHERE owner_user_id = ? ORDER BY updated_at DESC, niche_id ASC`)
      .bind(ownerUserId)
      .all<NicheDefinitionRow>();
    for (const row of result.results) {
      merged.set(row.nicheId, definitionFromRow(row));
    }
    return [...merged.values()];
  }
  for (const item of memoryDefinitions.values()) {
    if (item.ownerUserId === ownerUserId) {
      merged.set(item.id, {
        id: item.id,
        label: item.label,
        description: item.description,
        promise: item.promise,
        pillars: [...item.pillars],
        editorialFit: item.editorialFit,
        source: item.source,
        updatedAt: item.updatedAt,
      });
    }
  }
  return [...merged.values()];
}

export async function upsertNicheDefinition(
  ownerUserId: string,
  input: NicheDefinitionInput,
): Promise<NicheDefinition> {
  const label = input.label.trim();
  if (!label) {
    throw new Error("Le nom de la niche est requis.");
  }
  const id = normalizeNicheId(input.id?.trim() || label);
  const description = (input.description || "").trim().slice(0, 600);
  const promise = (input.promise || "").trim().slice(0, 400);
  const pillars = Array.isArray(input.pillars)
    ? input.pillars.map((item) => item.trim()).filter(Boolean).slice(0, 12)
    : [];
  const editorialFit = input.editorialFit === undefined
    ? 75
    : Math.min(100, Math.max(0, Math.round(Number(input.editorialFit) || 0)));
  const source: "custom" | "desktop" = input.source === "desktop" ? "desktop" : "custom";
  const now = new Date().toISOString();

  const db = await resolveOptionalD1Database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`INSERT INTO niche_definitions_v1
      (owner_user_id, niche_id, label, description, promise, pillars_json, editorial_fit, source, created_at, updated_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT (owner_user_id, niche_id) DO UPDATE SET
        label = excluded.label,
        description = excluded.description,
        promise = excluded.promise,
        pillars_json = excluded.pillars_json,
        editorial_fit = excluded.editorial_fit,
        source = excluded.source,
        updated_at = excluded.updated_at`)
      .bind(ownerUserId, id, label, description, promise, JSON.stringify(pillars), editorialFit, source, now, now)
      .run();
    const row = await db.prepare(`SELECT owner_user_id as ownerUserId, niche_id as nicheId,
      label, description, promise, pillars_json as pillarsJson, editorial_fit as editorialFit,
      source, created_at as createdAt, updated_at as updatedAt
      FROM niche_definitions_v1 WHERE owner_user_id = ? AND niche_id = ?`)
      .bind(ownerUserId, id)
      .first<NicheDefinitionRow>();
    if (row) return definitionFromRow(row);
  }

  const existing = memoryDefinitions.get(definitionKey(ownerUserId, id));
  const record: NicheDefinition & { ownerUserId: string; createdAt: string } = {
    ownerUserId,
    id,
    label,
    description,
    promise,
    pillars,
    editorialFit,
    source,
    createdAt: existing?.createdAt ?? now,
    updatedAt: now,
  };
  memoryDefinitions.set(definitionKey(ownerUserId, id), record);
  return {
    id: record.id,
    label: record.label,
    description: record.description,
    promise: record.promise,
    pillars: [...record.pillars],
    editorialFit: record.editorialFit,
    source: record.source,
    updatedAt: record.updatedAt,
  };
}

function sortLinks(links: ChannelNicheLink[]): ChannelNicheLink[] {
  return [...links].sort((a, b) => {
    if (a.isPrimary !== b.isPrimary) return a.isPrimary ? -1 : 1;
    if (a.sharePct !== b.sharePct) return b.sharePct - a.sharePct;
    return a.createdAt.localeCompare(b.createdAt) || a.nicheId.localeCompare(b.nicheId);
  });
}

export async function listChannelNicheLinks(
  ownerUserId: string,
  filter?: { channelId?: string; platform?: Platform; nicheId?: string },
): Promise<ChannelNicheLink[]> {
  const channelId = filter?.channelId?.trim() || null;
  const platform = filter?.platform ? normalizePlatform(filter.platform) : null;
  const nicheId = filter?.nicheId?.trim() ? normalizeNicheId(filter.nicheId) : null;

  const db = await resolveOptionalD1Database();
  if (db) {
    await ensureSchema(db);
    const clauses = ["owner_user_id = ?"];
    const binds: Array<string> = [ownerUserId];
    if (channelId) {
      clauses.push("channel_id = ?");
      binds.push(channelId);
    }
    if (platform) {
      clauses.push("platform = ?");
      binds.push(platform);
    }
    if (nicheId) {
      clauses.push("niche_id = ?");
      binds.push(nicheId);
    }
    const result = await db.prepare(`SELECT owner_user_id as ownerUserId, platform,
      channel_id as channelId, niche_id as nicheId, role, share_pct as sharePct,
      is_primary as isPrimary, notes, created_at as createdAt, updated_at as updatedAt
      FROM channel_niche_links_v1 WHERE ${clauses.join(" AND ")}`)
      .bind(...binds)
      .all<ChannelNicheLinkRow>();
    return sortLinks(result.results.map(linkFromRow));
  }

  return sortLinks(
    [...memoryLinks.values()].filter((link) => {
      if (link.ownerUserId !== ownerUserId) return false;
      if (channelId && link.channelId !== channelId) return false;
      if (platform && link.platform !== platform) return false;
      if (nicheId && link.nicheId !== nicheId) return false;
      return true;
    }),
  );
}

function assertShareSumWithinLimit(links: Array<{ nicheId: string; sharePct: number }>): void {
  const total = links.reduce((sum, item) => sum + item.sharePct, 0);
  if (total > 100) {
    throw new Error(`La somme des parts éditoriales (${total} %) dépasse 100 %.`);
  }
}

export async function linkNicheToChannel(
  ownerUserId: string,
  channelIdRaw: string,
  input: ChannelNicheLinkInput,
  platformRaw: Platform = "youtube",
): Promise<ChannelNicheLink[]> {
  const channelId = channelIdRaw.trim();
  if (!channelId) {
    throw new Error("Identifiant de chaîne requis.");
  }
  const platform = normalizePlatform(platformRaw);
  const nicheId = normalizeNicheId(input.nicheId);
  const role = normalizeNicheRole(input.role);
  const sharePct = normalizeSharePct(input.sharePct);
  const notes = (input.notes || "").trim().slice(0, 400);

  const existing = await listChannelNicheLinks(ownerUserId, { channelId, platform });
  const withoutCurrent = existing.filter((item) => item.nicheId !== nicheId);
  const current = existing.find((item) => item.nicheId === nicheId);
  assertShareSumWithinLimit([...withoutCurrent, { nicheId, sharePct }]);

  const shouldBePrimary = input.isPrimary === true || withoutCurrent.length === 0 || (input.isPrimary !== false && current?.isPrimary === true);
  const now = new Date().toISOString();

  const db = await resolveOptionalD1Database();
  if (db) {
    await ensureSchema(db);
    if (shouldBePrimary) {
      await db.prepare(`UPDATE channel_niche_links_v1 SET is_primary = 0, updated_at = ?
        WHERE owner_user_id = ? AND platform = ? AND channel_id = ? AND niche_id != ?`)
        .bind(now, ownerUserId, platform, channelId, nicheId)
        .run();
    }
    await db.prepare(`INSERT INTO channel_niche_links_v1
      (owner_user_id, platform, channel_id, niche_id, role, share_pct, is_primary, notes, created_at, updated_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT (owner_user_id, platform, channel_id, niche_id) DO UPDATE SET
        role = excluded.role,
        share_pct = excluded.share_pct,
        is_primary = excluded.is_primary,
        notes = excluded.notes,
        updated_at = excluded.updated_at`)
      .bind(ownerUserId, platform, channelId, nicheId, role, sharePct, shouldBePrimary ? 1 : 0, notes, now, now)
      .run();

    const updated = await listChannelNicheLinks(ownerUserId, { channelId, platform });
    if (updated.length > 0 && !updated.some((item) => item.isPrimary)) {
      const promote = updated[0];
      await db.prepare(`UPDATE channel_niche_links_v1 SET is_primary = 1, updated_at = ?
        WHERE owner_user_id = ? AND platform = ? AND channel_id = ? AND niche_id = ?`)
        .bind(now, ownerUserId, platform, channelId, promote.nicheId)
        .run();
      return listChannelNicheLinks(ownerUserId, { channelId, platform });
    }
    return updated;
  }

  if (shouldBePrimary) {
    for (const item of withoutCurrent) {
      memoryLinks.set(linkKey(ownerUserId, platform, channelId, item.nicheId), {
        ...item,
        isPrimary: false,
        updatedAt: now,
      });
    }
  }
  memoryLinks.set(linkKey(ownerUserId, platform, channelId, nicheId), {
    ownerUserId,
    platform,
    channelId,
    nicheId,
    role,
    sharePct,
    isPrimary: shouldBePrimary,
    notes,
    createdAt: current?.createdAt ?? now,
    updatedAt: now,
  });
  const next = await listChannelNicheLinks(ownerUserId, { channelId, platform });
  if (next.length > 0 && !next.some((item) => item.isPrimary)) {
    const promote = next[0];
    memoryLinks.set(linkKey(ownerUserId, platform, channelId, promote.nicheId), {
      ...promote,
      isPrimary: true,
      updatedAt: now,
    });
    return listChannelNicheLinks(ownerUserId, { channelId, platform });
  }
  return next;
}

export async function unlinkNicheFromChannel(
  ownerUserId: string,
  channelIdRaw: string,
  nicheIdRaw: string,
  platformRaw: Platform = "youtube",
): Promise<ChannelNicheLink[]> {
  const channelId = channelIdRaw.trim();
  const platform = normalizePlatform(platformRaw);
  const nicheId = normalizeNicheId(nicheIdRaw);
  const now = new Date().toISOString();

  const db = await resolveOptionalD1Database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`DELETE FROM channel_niche_links_v1
      WHERE owner_user_id = ? AND platform = ? AND channel_id = ? AND niche_id = ?`)
      .bind(ownerUserId, platform, channelId, nicheId)
      .run();
    const remaining = await listChannelNicheLinks(ownerUserId, { channelId, platform });
    if (remaining.length > 0 && !remaining.some((item) => item.isPrimary)) {
      const promote = remaining[0];
      await db.prepare(`UPDATE channel_niche_links_v1 SET is_primary = 1, updated_at = ?
        WHERE owner_user_id = ? AND platform = ? AND channel_id = ? AND niche_id = ?`)
        .bind(now, ownerUserId, platform, channelId, promote.nicheId)
        .run();
      return listChannelNicheLinks(ownerUserId, { channelId, platform });
    }
    return remaining;
  }

  memoryLinks.delete(linkKey(ownerUserId, platform, channelId, nicheId));
  const remaining = await listChannelNicheLinks(ownerUserId, { channelId, platform });
  if (remaining.length > 0 && !remaining.some((item) => item.isPrimary)) {
    const promote = remaining[0];
    memoryLinks.set(linkKey(ownerUserId, platform, channelId, promote.nicheId), {
      ...promote,
      isPrimary: true,
      updatedAt: now,
    });
    return listChannelNicheLinks(ownerUserId, { channelId, platform });
  }
  return remaining;
}

export async function setChannelNiches(
  ownerUserId: string,
  channelIdRaw: string,
  items: ChannelNicheLinkInput[],
  platformRaw: Platform = "youtube",
): Promise<ChannelNicheLink[]> {
  const channelId = channelIdRaw.trim();
  if (!channelId) {
    throw new Error("Identifiant de chaîne requis.");
  }
  const platform = normalizePlatform(platformRaw);
  const deduped = new Map<string, { nicheId: string; role: NicheLinkRole; sharePct: number; isPrimary: boolean; notes: string }>();
  for (const item of items) {
    const nicheId = normalizeNicheId(item.nicheId);
    deduped.set(nicheId, {
      nicheId,
      role: normalizeNicheRole(item.role),
      sharePct: normalizeSharePct(item.sharePct),
      isPrimary: item.isPrimary === true,
      notes: (item.notes || "").trim().slice(0, 400),
    });
  }
  const normalized = [...deduped.values()];
  assertShareSumWithinLimit(normalized);

  if (normalized.length > 0) {
    const firstPrimaryIndex = normalized.findIndex((item) => item.isPrimary);
    const chosenIndex = firstPrimaryIndex >= 0 ? firstPrimaryIndex : 0;
    normalized.forEach((item, index) => {
      item.isPrimary = index === chosenIndex;
    });
  }

  const now = new Date().toISOString();
  const db = await resolveOptionalD1Database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`DELETE FROM channel_niche_links_v1
      WHERE owner_user_id = ? AND platform = ? AND channel_id = ?`)
      .bind(ownerUserId, platform, channelId)
      .run();
    for (const item of normalized) {
      await db.prepare(`INSERT INTO channel_niche_links_v1
        (owner_user_id, platform, channel_id, niche_id, role, share_pct, is_primary, notes, created_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`)
        .bind(ownerUserId, platform, channelId, item.nicheId, item.role, item.sharePct, item.isPrimary ? 1 : 0, item.notes, now, now)
        .run();
    }
    return listChannelNicheLinks(ownerUserId, { channelId, platform });
  }

  for (const [key, link] of [...memoryLinks.entries()]) {
    if (link.ownerUserId === ownerUserId && link.platform === platform && link.channelId === channelId) {
      memoryLinks.delete(key);
    }
  }
  for (const item of normalized) {
    memoryLinks.set(linkKey(ownerUserId, platform, channelId, item.nicheId), {
      ownerUserId,
      platform,
      channelId,
      nicheId: item.nicheId,
      role: item.role,
      sharePct: item.sharePct,
      isPrimary: item.isPrimary,
      notes: item.notes,
      createdAt: now,
      updatedAt: now,
    });
  }
  return listChannelNicheLinks(ownerUserId, { channelId, platform });
}
