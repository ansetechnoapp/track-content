// Index Edge de Track Content : manifeste du Coffre servi depuis Cloudflare D1.
// Aucune dépendance. Bindings : DB (D1), EDGE_ADMIN_TOKEN (secret), EDGE_READ_TOKEN (secret facultatif).

const SCHEMA_VERSION = 1;
const MAX_BODY_BYTES = 8 * 1024 * 1024;
const SLUG = /^[a-z0-9_-]{2,80}$/;
const encoder = new TextEncoder();

function json(status, body, headers = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
      ...headers,
    },
  });
}

async function sha256(text) {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", encoder.encode(text)));
}

// Comparer deux empreintes de 32 octets : ni la longueur ni le contenu du secret ne fuit par le temps.
async function sameSecret(received, expected) {
  const [a, b] = await Promise.all([sha256(received), sha256(expected)]);
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
  return diff === 0;
}

async function isAuthorized(request, secrets) {
  const received = (request.headers.get("Authorization") ?? "").replace(/^Bearer /, "");
  let allowed = false;
  for (const secret of secrets.filter(Boolean)) {
    allowed = (await sameSecret(received, secret)) || allowed;
  }
  return allowed;
}

// Cloudflare peut rendre un ETag faible (W/"…") en compressant la réponse.
function etagMatches(header, etag) {
  return (header ?? "")
    .split(",")
    .map((value) => value.trim().replace(/^W\//, ""))
    .includes(etag);
}

const readMeta = (db) =>
  db.prepare("SELECT key, value FROM vault_meta WHERE key IN ('etag', 'updated_at')");

function metaOf(result) {
  return Object.fromEntries(result.results.map((row) => [row.key, row.value]));
}

async function getManifest(request, env) {
  if (env.EDGE_READ_TOKEN && !(await isAuthorized(request, [env.EDGE_READ_TOKEN, env.EDGE_ADMIN_TOKEN]))) {
    return json(401, { ok: false, error: "unauthorized" });
  }
  const current = metaOf(await readMeta(env.DB).all());
  if (!current.etag) return json(404, { ok: false, error: "manifest_absent" });
  if (etagMatches(request.headers.get("If-None-Match"), current.etag)) {
    return new Response(null, {
      status: 304,
      headers: { ETag: current.etag, "Cache-Control": "private, max-age=60" },
    });
  }
  // Lus dans la même transaction : l'ETag correspond toujours aux actifs renvoyés.
  const [meta, rows] = await env.DB.batch([
    readMeta(env.DB),
    env.DB.prepare("SELECT entry_json FROM vault_assets ORDER BY slug"),
  ]);
  const { etag, updated_at: updatedAt } = metaOf(meta);
  const assets = rows.results.map((row) => JSON.parse(row.entry_json));
  return json(
    200,
    { schemaVersion: SCHEMA_VERSION, updatedAt, assets },
    { ETag: etag, "Cache-Control": "private, max-age=60" },
  );
}

function invalidAsset(assets) {
  const seen = new Set();
  for (const asset of assets) {
    if (asset === null || typeof asset !== "object" || !SLUG.test(asset.slug ?? "")) return "slug_invalide";
    if (seen.has(asset.slug)) return `slug_en_double:${asset.slug}`;
    seen.add(asset.slug);
    for (const field of ["domain", "category", "title"]) {
      if (typeof asset[field] !== "string") return `${field}_absent:${asset.slug}`;
    }
  }
  return null;
}

async function postManifest(request, env) {
  if (!env.EDGE_ADMIN_TOKEN) return json(503, { ok: false, error: "admin_token_not_configured" });
  if (!(await isAuthorized(request, [env.EDGE_ADMIN_TOKEN]))) {
    return json(401, { ok: false, error: "unauthorized" });
  }
  if (Number(request.headers.get("Content-Length") ?? 0) > MAX_BODY_BYTES) {
    return json(413, { ok: false, error: "manifest_too_large" });
  }
  const text = await request.text();
  if (encoder.encode(text).length > MAX_BODY_BYTES) {
    return json(413, { ok: false, error: "manifest_too_large" });
  }
  let body;
  try {
    body = JSON.parse(text);
  } catch {
    return json(400, { ok: false, error: "json_invalide" });
  }
  if (body?.schemaVersion !== SCHEMA_VERSION || !Array.isArray(body.assets)) {
    return json(400, { ok: false, error: "manifeste_invalide" });
  }
  const problem = invalidAsset(body.assets);
  if (problem) return json(400, { ok: false, error: problem });

  const updatedAt =
    typeof body.updatedAt === "string" && body.updatedAt ? body.updatedAt : new Date().toISOString();
  const assets = [...body.assets].sort((a, b) => (a.slug < b.slug ? -1 : 1));
  const digest = await sha256(JSON.stringify({ updatedAt, assets }));
  const etag = `"${Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("")}"`;

  const insertAsset = env.DB.prepare(
    "INSERT INTO vault_assets (slug, domain, category, title, subtitle, entry_json, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
  );
  const upsertMeta = env.DB.prepare(
    "INSERT INTO vault_meta (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
  );
  // batch() est une transaction : une erreur laisse l'ancien manifeste intact.
  await env.DB.batch([
    env.DB.prepare("DELETE FROM vault_assets"),
    ...assets.map((asset) =>
      insertAsset.bind(
        asset.slug,
        asset.domain,
        asset.category,
        asset.title,
        typeof asset.subtitle === "string" ? asset.subtitle : "",
        JSON.stringify(asset),
        updatedAt,
      ),
    ),
    upsertMeta.bind("etag", etag),
    upsertMeta.bind("updated_at", updatedAt),
  ]);
  return json(200, { ok: true, assetCount: assets.length, etag, updatedAt });
}

export default {
  async fetch(request, env) {
    const { pathname } = new URL(request.url);
    try {
      if (pathname === "/v1/health" && request.method === "GET") {
        return json(200, { ok: true, service: "tc-catalog-edge", schemaVersion: SCHEMA_VERSION });
      }
      if (pathname === "/v1/manifest") {
        if (request.method === "GET") return await getManifest(request, env);
        if (request.method === "POST") return await postManifest(request, env);
        return json(405, { ok: false, error: "method_not_allowed" }, { Allow: "GET, POST" });
      }
      return json(404, { ok: false, error: "not_found" });
    } catch (error) {
      // Cas courants : schéma D1 non créé, ou quota gratuit du jour atteint.
      console.error("tc-catalog-edge", error?.message);
      return json(503, { ok: false, error: "d1_unavailable" });
    }
  },
};
