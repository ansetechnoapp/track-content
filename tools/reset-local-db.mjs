#!/usr/bin/env node
/**
 * Réinitialisation locale de Track Content · D1 Miniflare uniquement.
 *
 * 1. Vérifie que la cible est bien la base Miniflare locale du dépôt.
 * 2. Supprime les lignes des tables Track Content locales.
 * 3. Conserve le schéma et les métadonnées de migration.
 * 4. Vérifie que les tables sont vides.
 * 5. Ne touche ni au D1 distant, ni à CapCut, ni à work/.
 *
 * Option : --caches pour vider aussi les caches applicatifs navigateur
 * (instructions copiables depuis l'interface /tools, jamais de suppression
 * arbitraire du stockage d'autres applications).
 */
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";

const REPO_ROOT = process.cwd();
const D1_DIR = path.join(REPO_ROOT, ".wrangler", "state", "v3", "d1", "miniflare-D1DatabaseObject");

/** Tables métier Track Content vidées par le reset (schéma conservé). */
const TRACK_CONTENT_TABLES = [
  "content_production_projects",
  "content_media_projection",
  "production_document_history",
  "production_write_receipts",
  "content_ideas",
  "idea_drafts",
  "studio_projects",
  "tracked_channels_v2",
  "channel_snapshots_v2",
  "observed_videos",
  "video_metric_snapshots",
  "change_events",
  "research_queries",
  "content_ideas_seq",
  "video_analysis_reports",
];

function fail(message) {
  console.error(`[db:reset:local] ${message}`);
  process.exit(1);
}

/** Garde-fou principal : refuse toute base hors du dépôt courant. */
function resolveLocalD1File() {
  if (!existsSync(D1_DIR)) {
    fail(`Le dossier D1 Miniflare local est introuvable : ${D1_DIR}. Lance d'abord le serveur local (pnpm dev).`);
  }
  const candidates = [];
  for (const entry of readdirSafe(D1_DIR)) {
    if (!entry.endsWith(".sqlite") || entry === "metadata.sqlite") continue;
    const fullPath = path.join(D1_DIR, entry);
    const stat = statSync(fullPath);
    if (!stat.isFile()) continue;
    // Un vrai fichier de base Miniflare contient les tables métier.
    candidates.push(fullPath);
  }
  if (!candidates.length) fail("Aucune base .sqlite trouvée dans le dossier D1 Miniflare local.");
  const withTables = candidates.filter((file) => {
    try {
      const sqlite = new DatabaseSync(file, { readOnly: true });
      const tables = sqlite.prepare("SELECT name FROM sqlite_master WHERE type='table'").all().map((row) => row.name);
      sqlite.close();
      return tables.some((table) => TRACK_CONTENT_TABLES.includes(table));
    } catch {
      return false;
    }
  });
  if (withTables.length !== 1) {
    fail(`Impossible d'identifier la base locale sans ambiguïté (${withTables.length} candidate(s)). Refus d'agir.`);
  }
  const resolved = path.resolve(withTables[0]);
  if (!resolved.startsWith(path.resolve(REPO_ROOT) + path.sep)) {
    fail("La base candidate est hors du dépôt : opération annulée.");
  }
  return resolved;
}

function readdirSafe(directory) {
  try {
    return readdirSync(directory);
  } catch {
    return [];
  }
}

function tableExists(sqlite, name) {
  return Boolean(sqlite.prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?").get(name));
}

function sha256(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

const databaseFile = resolveLocalD1File();
console.log(`[db:reset:local] Base locale identifiée : ${databaseFile}`);
console.log(`[db:reset:local] Empreinte avant reset : ${sha256(databaseFile).slice(0, 16)}`);

const sqlite = new DatabaseSync(databaseFile);
sqlite.exec("BEGIN");
try {
  let deletedRows = 0;
  for (const table of TRACK_CONTENT_TABLES) {
    if (!tableExists(sqlite, table)) continue;
    const count = sqlite.prepare(`SELECT count(*) AS n FROM "${table}"`).get().n;
    if (!count) continue;
    sqlite.prepare(`DELETE FROM "${table}"`).run();
    deletedRows += Number(count);
    console.log(`[db:reset:local] ${table} : ${count} ligne(s) supprimée(s).`);
  }
  // Les tables de migration drizzle (d1_migrations, __drizzle_migrations)
  // et tout le schéma restent volontairement intacts.
  sqlite.exec("COMMIT");
  console.log(`[db:reset:local] ${deletedRows} ligne(s) supprimée(s) au total.`);
} catch (error) {
  sqlite.exec("ROLLBACK");
  sqlite.close();
  fail(`Reset annulé (transaction annulée, aucune perte partielle) : ${error instanceof Error ? error.message : String(error)}`);
}

// Vérification : les tables doivent être vides, le schéma intact.
const remaining = TRACK_CONTENT_TABLES.filter((table) => tableExists(sqlite, table))
  .map((table) => ({ table, count: sqlite.prepare(`SELECT count(*) AS n FROM "${table}"`).get().n }))
  .filter((entry) => entry.count > 0);
const tablesKept = TRACK_CONTENT_TABLES.filter((table) => tableExists(sqlite, table)).length;
sqlite.close();

if (remaining.length) {
  fail(`Des tables ne sont pas vides après le reset : ${remaining.map((entry) => `${entry.table}=${entry.count}`).join(", ")}`);
}
console.log(`[db:reset:local] Vérification : ${tablesKept} table(s) Track Content vides, schéma conservé.`);
console.log("[db:reset:local] Aucun effet sur le D1 distant, les projets CapCut ou work/.");
console.log("[db:reset:local] Caches navigateur : ouvre /tools et utilise le bouton « Réinitialiser les caches locaux » pour effacer IndexedDB, localStorage et sessionStorage applicatifs.");
