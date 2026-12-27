import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { desktopRoot } from "./desktop-root.mjs";

const REPOSITORY_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const TEMPLATE_SCHEMAS = Object.freeze({
  manifest: path.join(desktopRoot(REPOSITORY_ROOT), "resources/editing-studio/template-manifest.v1.schema.json"),
  reference: path.join(desktopRoot(REPOSITORY_ROOT), "resources/editing-studio/template-reference.v1.schema.json"),
});
const RIGHTS_STATUSES = new Set(["unverified", "licensed", "permission_granted", "public_domain", "restricted"]);

export function templateSchemaReference(documentDirectory, schemaKind) {
  const schemaPath = TEMPLATE_SCHEMAS[schemaKind];
  if (!schemaPath) throw new Error(`Type de schéma template inconnu : ${schemaKind}`);
  const relativePath = path.relative(path.resolve(documentDirectory), schemaPath);
  if (path.isAbsolute(relativePath)) return pathToFileURL(schemaPath).href;
  return relativePath
    .split(path.sep)
    .map((segment) => segment === "." || segment === ".." ? segment : encodeURIComponent(segment))
    .join("/");
}

export async function hashSourceVideo(filePath) {
  const hash = createHash("sha256");
  let bytes = 0;
  for await (const chunk of createReadStream(filePath)) {
    hash.update(chunk);
    bytes += chunk.length;
  }
  return { sha256: hash.digest("hex"), bytes };
}

export async function storeTemplateReference(layout, {
  referenceId,
  sourceSha256,
  sourceBytes,
  durationUs,
  creator,
  platform,
  discoveryPageUrl,
  originalPostUrl,
  sourceVideoUrl,
  rightsStatus = "unverified",
}) {
  const id = String(referenceId || `source-${sourceSha256.slice(0, 24)}`).trim();
  if (!/^[a-z0-9][a-z0-9-]{0,119}$/u.test(id)) {
    throw new Error("L’identifiant de fiche source doit être en kebab-case ASCII minuscule.");
  }
  if (!/^[a-f0-9]{64}$/u.test(sourceSha256) || !Number.isSafeInteger(sourceBytes) || sourceBytes < 1) {
    throw new Error("L’empreinte ou la taille du fichier source est invalide.");
  }
  if (!Number.isSafeInteger(durationUs) || durationUs < 1) {
    throw new Error("La durée du fichier source est invalide.");
  }
  if (!RIGHTS_STATUSES.has(rightsStatus)) {
    throw new Error(`Statut de droits inconnu : ${rightsStatus}`);
  }

  const optionalFields = {
    creator: cleanOptionalText(creator, "créateur", 200),
    platform: cleanOptionalText(platform, "plateforme", 80),
    discoveryPageUrl: cleanHttpsUrl(discoveryPageUrl, "page de découverte"),
    originalPostUrl: cleanHttpsUrl(originalPostUrl, "publication originale"),
    sourceVideoUrl: cleanHttpsUrl(sourceVideoUrl, "vidéo source"),
  };
  const base = {
    id,
    ...Object.fromEntries(Object.entries(optionalFields).filter(([, value]) => value !== undefined)),
    sourceVideoSha256: sourceSha256,
    sourceVideoBytes: sourceBytes,
    durationUs,
    rightsStatus,
    intendedUse: "visual_analysis_only",
  };
  const schemaReference = templateSchemaReference(layout.referencesDir, "reference");

  await mkdir(layout.referencesDir, { recursive: true });
  const prefix = `${id}.v`;
  const versions = (await readdir(layout.referencesDir))
    .map((filename) => {
      const match = filename.match(new RegExp(`^${id}\\.v([1-9][0-9]*)\\.json$`, "u"));
      return match ? Number(match[1]) : null;
    })
    .filter((version) => Number.isSafeInteger(version))
    .sort((a, b) => a - b);

  for (const version of versions) {
    const existingPath = path.join(layout.referencesDir, `${prefix}${version}.json`);
    const existing = await readReference(existingPath);
    if (canonicalReference(existing) === canonicalReference(base)) {
      return await ensureSchemaReference(existingPath, existing, schemaReference);
    }
  }

  let version = (versions.at(-1) || 0) + 1;
  while (true) {
    const record = {
      $schema: schemaReference,
      ...base,
      version,
    };
    const target = path.join(layout.referencesDir, `${prefix}${version}.json`);
    try {
      await writeFile(target, `${JSON.stringify(record, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
      return { ...record, path: target, reused: false };
    } catch (error) {
      if (error?.code !== "EEXIST") throw error;
      const existing = await readReference(target);
      if (canonicalReference(existing) === canonicalReference(base)) {
        return await ensureSchemaReference(target, existing, schemaReference);
      }
      version += 1;
    }
  }
}

async function ensureSchemaReference(filePath, record, schemaReference) {
  if (record.$schema !== schemaReference) {
    const persisted = Object.fromEntries(Object.entries(record).filter(([key]) => !["path", "reused"].includes(key)));
    const updated = { ...persisted, $schema: schemaReference };
    const temporaryPath = `${filePath}.${randomUUID()}.tmp`;
    try {
      await writeFile(temporaryPath, `${JSON.stringify(updated, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
      await rename(temporaryPath, filePath);
    } finally {
      await rm(temporaryPath, { force: true }).catch(() => {});
    }
    return { ...updated, path: filePath, reused: true };
  }
  return { ...record, path: filePath, reused: true };
}

function cleanOptionalText(value, label, maximum) {
  const cleaned = String(value || "").trim();
  if (!cleaned) return undefined;
  if (cleaned.length > maximum) throw new Error(`Le champ « ${label} » dépasse ${maximum} caractères.`);
  return cleaned;
}

function cleanHttpsUrl(value, label) {
  const cleaned = String(value || "").trim();
  if (!cleaned) return undefined;
  let parsed;
  try {
    parsed = new URL(cleaned);
  } catch {
    throw new Error(`L’URL de « ${label} » est invalide.`);
  }
  if (parsed.protocol !== "https:" || !parsed.hostname) {
    throw new Error(`L’URL de « ${label} » doit utiliser HTTPS.`);
  }
  return parsed.toString();
}

async function readReference(filePath) {
  return JSON.parse(await readFile(filePath, "utf8"));
}

function canonicalReference(value) {
  const content = Object.fromEntries(Object.entries(value).filter(([key]) => !["$schema", "version", "path", "reused"].includes(key)));
  return JSON.stringify(sortKeys(content));
}

function sortKeys(value) {
  if (Array.isArray(value)) return value.map(sortKeys);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, sortKeys(value[key])]));
  }
  return value;
}

