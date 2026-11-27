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

import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { ensureTemplatesHubLayout } from "./templates-hub-paths.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const SHARD_SOFT_CAPS_BYTES = Object.freeze({
  imagekit: Math.round(2.7 * 1024 ** 3),
  publitio: Math.round(4.5 * 1024 ** 3),
  cloudinary: Math.round(800 * 1024 ** 2),
});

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
        schemaVersion: 1,
        providers: {
          imagekit: { uploadedBytes: 0, filesCount: 0 },
          publitio: { uploadedBytes: 0, filesCount: 0 },
          cloudinary: { uploadedBytes: 0, filesCount: 0 },
        },
        boards: {},
      },
    };
  }
  const parsed = JSON.parse(await readFile(ledgerPath, "utf8"));
  return { path: ledgerPath, data: parsed };
}

async function saveQuotaLedger(ledgerPath, data) {
  await writeFile(ledgerPath, JSON.stringify(data, null, 2) + "\n", "utf8");
}

function chooseOrderedProviders(providersStatus, ledgerData) {
  const ordered = [];
  for (const name of ["imagekit", "publitio", "cloudinary"]) {
    if (!providersStatus[name]?.configured) continue;
    const used = Number(ledgerData.providers?.[name]?.uploadedBytes || 0);
    if (used < providersStatus[name].softCapBytes) {
      ordered.push(name);
    }
  }
  return ordered;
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
  return String(payload.url);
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

  // Si API key + secret sont présents, signer la requête (évite l'erreur 400 des presets signés par défaut).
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
    form.append("timestamp", timestamp);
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
  // URL brute sans aucune transformation pour préserver les 25 crédits mensuels gratuits.
  return String(payload.secure_url);
}

export async function uploadBoardToPool(webpPath, { sha256 = null, env = process.env, hubOptions = {} } = {}) {
  const layout = await ensureTemplatesHubLayout(hubOptions);
  const bytes = await readFile(webpPath);
  const digest = sha256 || createHash("sha256").update(bytes).digest("hex");
  const { path: ledgerPath, data: ledger } = await loadQuotaLedger(layout.hubRoot);
  const existing = ledger.boards?.[digest];
  if (existing?.urls?.length) {
    return { sha256: digest, synced: true, provider: existing.provider, urls: existing.urls, cachedInLedger: true };
  }

  const providersStatus = detectConfiguredProviders(env);
  const candidates = chooseOrderedProviders(providersStatus, ledger);
  if (!candidates.length) {
    return {
      sha256: digest,
      synced: false,
      provider: "local_only",
      urls: [],
      reason: "Aucun compte CDN (ImageKit/Publitio/Cloudinary) configuré dans .env : pêle-mêle conservé en local.",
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
      provider = candidate;
      break;
    } catch (error) {
      errors.push(`${candidate}: ${error instanceof Error ? error.message : String(error)}`);
    }
  }
  if (!provider || !url) {
    throw new Error(`Tous les CDN du pool ont échoué : ${errors.join(" | ")}`);
  }

  ledger.providers[provider] = ledger.providers[provider] || { uploadedBytes: 0, filesCount: 0 };
  ledger.providers[provider].uploadedBytes += bytes.length;
  ledger.providers[provider].filesCount += 1;
  ledger.boards[digest] = {
    provider,
    bytes: bytes.length,
    urls: [url],
    uploadedAt: new Date().toISOString(),
  };
  await saveQuotaLedger(ledgerPath, ledger);
  return { sha256: digest, synced: true, provider, urls: [url], cachedInLedger: false };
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

export async function syncAllLocalBoards({ env = process.env, hubOptions = {} } = {}) {
  const layout = await ensureTemplatesHubLayout(hubOptions);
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
    if (Array.isArray(manifest.boardUrls) && manifest.boardUrls.length > 0) continue;

    const uploaded = await uploadBoardToPool(localBoard, { sha256: sha, env, hubOptions });
    if (uploaded.synced && uploaded.urls.length) {
      manifest.boardUrls = uploaded.urls;
      await writeFile(file, JSON.stringify(manifest, null, 2) + "\n", "utf8");
    }
    results.push({ templateId: manifest.id, ...uploaded });
  }
  return results;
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
  if (action === "status") {
    console.log(JSON.stringify(await statusReport(), null, 2));
  } else if (action === "upload") {
    const target = process.argv[3];
    if (!target) throw new Error("Utilisation : node tools/cdn-storage-pool.mjs upload <chemin.webp>");
    console.log(JSON.stringify(await uploadBoardToPool(path.resolve(target)), null, 2));
  } else if (action === "sync") {
    console.log(JSON.stringify(await syncAllLocalBoards(), null, 2));
  } else {
    throw new Error(`Action inconnue : ${action} (attendu : status | upload | sync).`);
  }
}
