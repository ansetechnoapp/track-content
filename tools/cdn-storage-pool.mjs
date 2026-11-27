#!/usr/bin/env node
/**
 * Pool Multi-CDN gratuit sans carte bancaire pour les Pêle-mêles WebP + sauvegarde froide.
 *
 * Priorité automatique par quota gratuit vérifié :
 * 1) ImageKit.io  (3 Go stockage, 20 Go/mois bande passante, sans CB)
 * 2) Publitio     (5 Go stockage, 10 Go/mois bande passante, sans CB)
 * 3) Cloudinary   (25 crédits partagés, sans CB — envoi WebP déjà prêt, 0 transformation URL)
 *
 * Fonctionne en mode local-first si aucune variable CDN n'est renseignée dans `.env`.
 */

import { createHash, randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { readdir, readFile, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { ensureTemplatesHubLayout, TEMPLATES_HUB_LOCK_NAME } from "./templates-hub-paths.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";

const SHARD_SOFT_CAPS_BYTES = Object.freeze({
  imagekit: Math.round(2.7 * 1024 ** 3),
  publitio: Math.round(4.5 * 1024 ** 3),
  cloudinary: Math.round(800 * 1024 ** 2),
});
const RESOURCES = Object.freeze({ profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [TEMPLATES_HUB_LOCK_NAME] });
const HF_ENDPOINT = "https://huggingface.co";

export function detectConfiguredProviders(env = process.env) {
  const imagekitReady = Boolean(
    String(env.IMAGEKIT_PRIVATE_KEY || "").trim()
    && String(env.IMAGEKIT_URL_ENDPOINT || "").trim(),
  );
  const publitioReady = Boolean(
    String(env.PUBLITIO_API_KEY || "").trim()
    && String(env.PUBLITIO_API_SECRET || "").trim(),
  );
  const cloudinaryReady = Boolean(
    String(env.CLOUDINARY_CLOUD_NAME || "").trim()
    && (
      String(env.CLOUDINARY_UPLOAD_PRESET || "").trim()
      || (String(env.CLOUDINARY_API_KEY || "").trim() && String(env.CLOUDINARY_API_SECRET || "").trim())
    ),
  );
  const huggingFaceReady = Boolean(
    String(env.HF_TOKEN || "").trim()
    && String(env.HF_TEMPLATES_DATASET_REPO || "").trim(),
  );
  return {
    imagekit: { configured: imagekitReady, softCapBytes: SHARD_SOFT_CAPS_BYTES.imagekit },
    publitio: { configured: publitioReady, softCapBytes: SHARD_SOFT_CAPS_BYTES.publitio },
    cloudinary: { configured: cloudinaryReady, softCapBytes: SHARD_SOFT_CAPS_BYTES.cloudinary },
    huggingface: { configured: huggingFaceReady },
  };
}

async function loadQuotaLedger(hubRoot) {
  const ledgerPath = path.join(hubRoot, "cdn-quota-ledger.json");
  if (!existsSync(ledgerPath)) {
    return {
      path: ledgerPath,
      data: {
        schemaVersion: 2,
        providers: {
          imagekit: { uploadedBytes: 0, filesCount: 0 },
          publitio: { uploadedBytes: 0, filesCount: 0 },
          cloudinary: { uploadedBytes: 0, filesCount: 0 },
        },
        boards: {},
      },
    };
  }
  const data = JSON.parse(await readFile(ledgerPath, "utf8"));
  data.schemaVersion = 2;
  data.providers ||= {};
  data.boards ||= {};
  return { path: ledgerPath, data };
}

async function saveQuotaLedger(ledgerPath, data) {
  const temporary = `${ledgerPath}.${randomUUID()}.pending`;
  await writeFile(temporary, JSON.stringify(data, null, 2) + "\n", { encoding: "utf8", flag: "wx" });
  await rename(temporary, ledgerPath);
}

function chooseOrderedProviders(providersStatus, ledgerData) {
  const ordered = [];
  for (const name of ["imagekit", "publitio", "cloudinary"]) {
    if (!providersStatus[name]?.configured) continue;
    const used = Number(ledgerData.providers?.[name]?.uploadedBytes || 0);
    if (used < providersStatus[name].softCapBytes) ordered.push(name);
  }
  return ordered;
}

export function normalizeImageKitUrl(rawUrl) {
  const url = new URL(String(rawUrl));
  url.searchParams.set("tr", "orig-true");
  return url.toString();
}

function isImageKitUrl(rawUrl) {
  try {
    const hostname = new URL(String(rawUrl)).hostname.toLowerCase();
    return hostname === "imagekit.io" || hostname.endsWith(".imagekit.io") || hostname.endsWith(".ik.imagekit.io");
  } catch {
    return false;
  }
}

export async function uploadToImageKit(fileBuffer, fileName, env) {
  const privateKey = String(env.IMAGEKIT_PRIVATE_KEY).trim();
  const form = new FormData();
  form.append("file", new Blob([fileBuffer], { type: "image/webp" }), fileName);
  form.append("fileName", fileName);
  form.append("folder", "/track-content-boards");
  form.append("useUniqueFileName", "false");

  const response = await fetch("https://upload.imagekit.io/api/v1/files/upload", {
    method: "POST",
    headers: {
      Authorization: "Basic " + Buffer.from(`${privateKey}:`).toString("base64"),
    },
    body: form,
  });
  const payload = await response.json().catch(() => ({}));
  if (!response.ok || !payload.url) {
    throw new Error(`ImageKit upload échoué (${response.status}) : ${payload.message || "réponse invalide"}`);
  }
  return normalizeImageKitUrl(payload.url);
}

export async function uploadToPublitio(fileBuffer, publicId, env) {
  const apiKey = String(env.PUBLITIO_API_KEY).trim();
  const apiSecret = String(env.PUBLITIO_API_SECRET).trim();
  const timestamp = String(Math.floor(Date.now() / 1000));
  const nonce = String(Math.floor(10_000_000 + Math.random() * 89_999_999));
  const signature = createHash("sha1").update(`${timestamp}${nonce}${apiSecret}`).digest("hex");

  const query = new URLSearchParams({
    api_key: apiKey,
    api_timestamp: timestamp,
    api_nonce: nonce,
    api_signature: signature,
    public_id: publicId,
    privacy: "1",
  });
  const form = new FormData();
  form.append("file", new Blob([fileBuffer], { type: "image/webp" }), `${publicId}.webp`);

  const response = await fetch(`https://api.publit.io/v1/files/create?${query.toString()}`, {
    method: "POST",
    body: form,
  });
  const payload = await response.json().catch(() => ({}));
  const url = payload.url_preview || payload.url_download || payload.url_short;
  if (!response.ok || payload.success === false || !url) {
    throw new Error(`Publitio upload échoué (${response.status}) : ${payload.error?.message || "réponse invalide"}`);
  }
  return String(url);
}

export async function uploadToCloudinary(fileBuffer, publicId, env) {
  const cloudName = String(env.CLOUDINARY_CLOUD_NAME).trim();
  const apiKey = String(env.CLOUDINARY_API_KEY || "").trim();
  const apiSecret = String(env.CLOUDINARY_API_SECRET || "").trim();
  const preset = String(env.CLOUDINARY_UPLOAD_PRESET || "").trim();
  const form = new FormData();
  form.append("file", new Blob([fileBuffer], { type: "image/webp" }), `${publicId}.webp`);
  form.append("public_id", `track-content-boards/${publicId}`);

  if (apiKey && apiSecret) {
    const timestamp = String(Math.floor(Date.now() / 1000));
    const params = { public_id: `track-content-boards/${publicId}`, timestamp };
    if (preset) params.upload_preset = preset;
    const toSign = Object.keys(params)
      .sort()
      .map((key) => `${key}=${params[key]}`)
      .join("&") + apiSecret;
    const signature = createHash("sha1").update(toSign).digest("hex");
    if (preset) form.append("upload_preset", preset);
    form.append("api_key", apiKey);
    form.append("api_timestamp", timestamp);
    form.append("signature", signature);
  } else {
    form.append("upload_preset", preset);
  }

  const response = await fetch(`https://api.cloudinary.com/v1_1/${encodeURIComponent(cloudName)}/image/upload`, {
    method: "POST",
    body: form,
  });
  const payload = await response.json().catch(() => ({}));
  if (!response.ok || !payload.secure_url) {
    throw new Error(`Cloudinary upload échoué (${response.status}) : ${payload.error?.message || "réponse invalide"}`);
  }
  return String(payload.secure_url);
}

export async function verifyRemoteBoardHash(url, bytes, digest, { fetchImpl = fetch } = {}) {
  const response = await fetchImpl(String(url), { redirect: "follow" });
  if (!response.ok) throw new Error(`Vérification CDN refusée (${response.status}).`);
  const remoteBytes = Buffer.from(await response.arrayBuffer());
  const remoteDigest = createHash("sha256").update(remoteBytes).digest("hex");
  if (remoteDigest !== String(digest).toLowerCase()) {
    throw new Error(`Intégrité CDN invalide : SHA-256 ${remoteDigest} au lieu de ${digest}.`);
  }
  if (remoteBytes.length !== bytes.length) throw new Error("La taille du WebP distant diffère du fichier local.");
  const contentType = String(response.headers.get("content-type") || "").toLowerCase();
  if (contentType && !contentType.startsWith("image/webp")) throw new Error(`Type CDN inattendu : ${contentType}.`);
}

async function responseJson(response, label) {
  const payload = await response.json().catch(() => ({}));
  if (!response.ok) {
    throw new Error(`${label} refusé (${response.status}) : ${payload.error || payload.message || "réponse invalide"}`);
  }
  return payload;
}

export async function backupBoardToHuggingFace(bytes, digest, env = process.env, { fetchImpl = fetch } = {}) {
  const token = String(env.HF_TOKEN || "").trim();
  const repoId = String(env.HF_TEMPLATES_DATASET_REPO || "").trim();
  if (!token || !/^[A-Za-z0-9][A-Za-z0-9._-]*\/[A-Za-z0-9][A-Za-z0-9._-]*$/u.test(repoId)) {
    throw new Error("HF_TOKEN et HF_TEMPLATES_DATASET_REPO (owner/repo) sont requis pour la sauvegarde froide.");
  }
  const sha256 = String(digest).toLowerCase();
  if (!/^[0-9a-f]{64}$/u.test(sha256)) throw new Error("Empreinte SHA-256 Hugging Face invalide.");
  const pathInRepo = `boards/${sha256.slice(0, 2)}/${sha256.slice(2, 4)}/${sha256}.webp`;
  const headers = { Authorization: `Bearer ${token}` };
  const preupload = await responseJson(await fetchImpl(`${HF_ENDPOINT}/api/datasets/${repoId}/preupload/main`, {
    method: "POST",
    headers: { ...headers, "Content-Type": "application/json" },
    body: JSON.stringify({ files: [{ path: pathInRepo, sample: bytes.subarray(0, 512).toString("base64"), size: bytes.length }] }),
  }), "Préupload Hugging Face");
  const file = preupload.files?.find((entry) => entry.path === pathInRepo);
  if (!file || !["regular", "lfs"].includes(file.uploadMode)) throw new Error("Mode d’upload Hugging Face invalide.");
  if (file.shouldIgnore) throw new Error("Le dépôt Hugging Face ignore ce chemin via .gitignore.");

  let commitItem;
  if (file.uploadMode === "regular") {
    commitItem = { key: "file", value: { path: pathInRepo, encoding: "base64", content: bytes.toString("base64") } };
  } else {
    const lfsHeaders = { ...headers, Accept: "application/vnd.git-lfs+json", "Content-Type": "application/vnd.git-lfs+json" };
    const batch = await responseJson(await fetchImpl(`${HF_ENDPOINT}/datasets/${repoId}.git/info/lfs/objects/batch`, {
      method: "POST",
      headers: lfsHeaders,
      body: JSON.stringify({ operation: "upload", transfers: ["basic"], objects: [{ oid: sha256, size: bytes.length }], hash_algo: "sha256" }),
    }), "Batch LFS Hugging Face");
    const object = batch.objects?.find((entry) => entry.oid === sha256);
    if (!object) throw new Error("Objet LFS Hugging Face absent de la réponse.");
    if (object.error) throw new Error(`LFS Hugging Face : ${object.error.message || "erreur inconnue"}`);
    if (object.actions?.upload?.href) {
      const uploadResponse = await fetchImpl(object.actions.upload.href, { method: "PUT", body: bytes });
      if (!uploadResponse.ok) throw new Error(`Upload LFS Hugging Face refusé (${uploadResponse.status}).`);
      if (object.actions.verify?.href) {
        const verifyResponse = await fetchImpl(object.actions.verify.href, {
          method: "POST",
          headers: lfsHeaders,
          body: JSON.stringify({ oid: sha256, size: bytes.length }),
        });
        if (!verifyResponse.ok) throw new Error(`Vérification LFS Hugging Face refusée (${verifyResponse.status}).`);
      }
    }
    commitItem = { key: "lfsFile", value: { path: pathInRepo, algo: "sha256", oid: sha256, size: bytes.length } };
  }

  const ndjson = [
    { key: "header", value: { summary: `Backup template board ${sha256}`, description: "Track Content cold backup" } },
    commitItem,
  ].map((item) => JSON.stringify(item)).join("\n") + "\n";
  const commit = await responseJson(await fetchImpl(`${HF_ENDPOINT}/api/datasets/${repoId}/commit/main`, {
    method: "POST",
    headers: { ...headers, "Content-Type": "application/x-ndjson" },
    body: ndjson,
  }), "Commit Hugging Face");
  if (!commit.commitOid) throw new Error("Commit Hugging Face sans commitOid.");
  return { provider: "huggingface", repoId, path: pathInRepo, commitOid: commit.commitOid };
}

async function runColdBackup(bytes, digest, env, enabled) {
  if (!enabled || !detectConfiguredProviders(env).huggingface.configured) return null;
  try {
    return { status: "uploaded", ...await backupBoardToHuggingFace(bytes, digest, env) };
  } catch (error) {
    return { status: "failed", error: error instanceof Error ? error.message : String(error) };
  }
}

export async function uploadBoardToPool(webpPath, {
  sha256 = null,
  env = process.env,
  hubOptions = {},
  verifyHash = true,
  coldBackup = false,
} = {}) {
  return withResourceLease(RESOURCES, () => uploadBoardToPoolUnlocked(webpPath, { sha256, env, hubOptions, verifyHash, coldBackup }));
}

async function uploadBoardToPoolUnlocked(webpPath, { sha256, env, hubOptions, verifyHash, coldBackup }) {
  const layout = await ensureTemplatesHubLayout(hubOptions);
  const bytes = await readFile(webpPath);
  const digest = (sha256 || createHash("sha256").update(bytes).digest("hex")).toLowerCase();
  if (!/^[0-9a-f]{64}$/u.test(digest)) throw new Error("Empreinte SHA-256 du pêle-mêle invalide.");
  const { path: ledgerPath, data: ledger } = await loadQuotaLedger(layout.hubRoot);
  const existing = ledger.boards?.[digest];
  if (existing?.urls?.length) {
    const urls = existing.urls.map((url) => (isImageKitUrl(url) ? normalizeImageKitUrl(url) : url));
    const changed = urls.some((url, index) => url !== existing.urls[index]);
    if (changed) {
      existing.urls = urls;
      await saveQuotaLedger(ledgerPath, ledger);
    }
    const backup = await runColdBackup(bytes, digest, env, coldBackup);
    if (backup) {
      existing.coldBackup = backup;
      await saveQuotaLedger(ledgerPath, ledger);
    }
    return { sha256: digest, synced: true, provider: existing.provider, urls, cachedInLedger: true, coldBackup: backup || existing.coldBackup || null };
  }

  const backup = await runColdBackup(bytes, digest, env, coldBackup);
  const providersStatus = detectConfiguredProviders(env);
  const candidates = chooseOrderedProviders(providersStatus, ledger);
  if (!candidates.length) {
    if (backup) {
      ledger.boards[digest] = { provider: "local_only", bytes: bytes.length, urls: [], coldBackup: backup, updatedAt: new Date().toISOString() };
      await saveQuotaLedger(ledgerPath, ledger);
    }
    return {
      sha256: digest,
      synced: false,
      provider: "local_only",
      urls: [],
      coldBackup: backup,
      reason: backup?.status === "uploaded"
        ? "Aucun CDN configuré ; pêle-mêle local avec sauvegarde froide Hugging Face."
        : "Aucun compte CDN (ImageKit/Publitio/Cloudinary) configuré dans .env : pêle-mêle conservé en local.",
    };
  }

  const fileName = `${digest}.webp`;
  let provider = null;
  let url = null;
  const errors = [];
  for (const candidate of candidates) {
    try {
      if (candidate === "imagekit") url = await uploadToImageKit(bytes, fileName, env);
      else if (candidate === "publitio") url = await uploadToPublitio(bytes, digest, env);
      else url = await uploadToCloudinary(bytes, digest, env);
      if (verifyHash) await verifyRemoteBoardHash(url, bytes, digest);
      provider = candidate;
      break;
    } catch (error) {
      errors.push(`${candidate}: ${error instanceof Error ? error.message : String(error)}`);
      url = null;
    }
  }
  if (!provider || !url) throw new Error(`Tous les CDN du pool ont échoué : ${errors.join(" | ")}`);

  ledger.providers[provider] = ledger.providers[provider] || { uploadedBytes: 0, filesCount: 0 };
  ledger.providers[provider].uploadedBytes += bytes.length;
  ledger.providers[provider].filesCount += 1;
  ledger.boards[digest] = {
    provider,
    bytes: bytes.length,
    urls: [url],
    uploadedAt: new Date().toISOString(),
    ...(backup ? { coldBackup: backup } : {}),
  };
  await saveQuotaLedger(ledgerPath, ledger);
  return { sha256: digest, synced: true, provider, urls: [url], cachedInLedger: false, coldBackup: backup };
}

async function listJsonFilesRecursive(dir, depth = 0) {
  if (depth > 4 || !existsSync(dir)) return [];
  const entries = await readdir(dir, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) files.push(...await listJsonFilesRecursive(full, depth + 1));
    else if (entry.name.endsWith(".json")) files.push(full);
  }
  return files;
}

export async function syncAllLocalBoards({ env = process.env, hubOptions = {}, coldBackup = false } = {}) {
  return withResourceLease(RESOURCES, async () => {
    const layout = await ensureTemplatesHubLayout(hubOptions);
    const { path: ledgerPath, data: ledger } = await loadQuotaLedger(layout.hubRoot);
    let ledgerChanged = false;
    for (const entry of Object.values(ledger.boards)) {
      if (!Array.isArray(entry.urls)) continue;
      const normalized = entry.urls.map((url) => (isImageKitUrl(url) ? normalizeImageKitUrl(url) : url));
      if (normalized.some((url, index) => url !== entry.urls[index])) {
        entry.urls = normalized;
        ledgerChanged = true;
      }
    }
    if (ledgerChanged) await saveQuotaLedger(ledgerPath, ledger);

    const manifestFiles = [
      ...await listJsonFilesRecursive(layout.manifestsDir),
      ...await listJsonFilesRecursive(layout.bricksDir),
    ];
    const results = [];
    for (const file of manifestFiles) {
      const manifest = JSON.parse(await readFile(file, "utf8"));
      const sha = String(manifest.boardSha256 || "").toLowerCase();
      if (!/^[0-9a-f]{64}$/u.test(sha)) continue;
      const localBoard = path.join(layout.boardsDir, sha.slice(0, 2), sha.slice(2, 4), `${sha}.webp`);
      if (!existsSync(localBoard)) continue;
      const originalUrls = Array.isArray(manifest.boardUrls) ? manifest.boardUrls : [];
      const normalizedUrls = originalUrls.map((url) => (isImageKitUrl(url) ? normalizeImageKitUrl(url) : url));
      let uploaded = null;
      if (!normalizedUrls.length) uploaded = await uploadBoardToPool(localBoard, { sha256: sha, env, hubOptions, coldBackup });
      else if (coldBackup) {
        const bytes = await readFile(localBoard);
        const backup = await runColdBackup(bytes, sha, env, true);
        const entry = ledger.boards[sha] ||= { provider: "external", bytes: bytes.length, urls: normalizedUrls };
        entry.urls = normalizedUrls;
        if (backup) entry.coldBackup = backup;
        await saveQuotaLedger(ledgerPath, ledger);
      }
      if (normalizedUrls.some((url, index) => url !== originalUrls[index])) {
        manifest.boardUrls = normalizedUrls;
        await writeFile(file, JSON.stringify(manifest, null, 2) + "\n", "utf8");
      } else if (uploaded?.synced && uploaded.urls.length) {
        manifest.boardUrls = uploaded.urls;
        await writeFile(file, JSON.stringify(manifest, null, 2) + "\n", "utf8");
      }
      results.push({ templateId: manifest.id, ...(uploaded || { sha256: sha, synced: true, urls: normalizedUrls, cachedInLedger: true }) });
    }
    return results;
  });
}

export async function statusReport({ env = process.env, hubOptions = {} } = {}) {
  const layout = await ensureTemplatesHubLayout(hubOptions);
  const providers = detectConfiguredProviders(env);
  const { data: ledger } = await loadQuotaLedger(layout.hubRoot);
  return {
    hubRoot: layout.hubRoot,
    providers,
    ledger: ledger.providers,
    trackedBoardsCount: Object.keys(ledger.boards || {}).length,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  initializeWorktreeRuntime();
  const action = process.argv[2] || "status";
  const coldBackup = process.argv.includes("--cold-backup") || action === "sync";
  if (action === "status") {
    console.log(JSON.stringify(await statusReport(), null, 2));
  } else if (action === "upload") {
    const target = process.argv[3];
    if (!target) throw new Error("Utilisation : node tools/cdn-storage-pool.mjs upload <chemin.webp> [--cold-backup]");
    console.log(JSON.stringify(await uploadBoardToPool(path.resolve(target), { coldBackup }), null, 2));
  } else if (action === "sync") {
    console.log(JSON.stringify(await syncAllLocalBoards({ coldBackup }), null, 2));
  } else {
    throw new Error(`Action inconnue : ${action} (attendu : status | upload | sync).`);
  }
}
