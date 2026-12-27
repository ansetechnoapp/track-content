#!/usr/bin/env node
/**
 * Unified agent/operator CLI for managing Channel <-> Multi-Niche links
 * across Track Content Desktop (via `track-content-desktop.exe`) and
 * Track Content Web /v1 (via HTTP `/api/niches` & `/api/channels/:id/niches`).
 *
 * Strictly zero direct SQLite/D1 writes.
 */
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..");

function resolveDesktopBin() {
  const fromEnv = process.env.TRACK_CONTENT_DESKTOP_BIN?.trim();
  if (fromEnv && existsSync(fromEnv)) return fromEnv;
  const debugBin = path.join(
    REPO_ROOT,
    "native",
    "track-content-desktop",
    "target",
    "debug",
    process.platform === "win32" ? "track-content-desktop.exe" : "track-content-desktop",
  );
  if (existsSync(debugBin)) return debugBin;
  const releaseBin = path.join(
    REPO_ROOT,
    "native",
    "track-content-desktop",
    "target",
    "release",
    process.platform === "win32" ? "track-content-desktop.exe" : "track-content-desktop",
  );
  if (existsSync(releaseBin)) return releaseBin;
  throw new Error(
    "Binaire track-content-desktop introuvable. Compiler ou définir TRACK_CONTENT_DESKTOP_BIN.",
  );
}

function runDesktopJson(args) {
  const bin = resolveDesktopBin();
  const stdout = execFileSync(bin, ["--compact", ...args], {
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  });
  const trimmed = stdout.trim();
  if (!trimmed) return null;
  return JSON.parse(trimmed);
}

function readOption(args, name) {
  const idx = args.indexOf(name);
  if (idx === -1) return null;
  const value = args[idx + 1];
  if (!value || value.startsWith("--")) {
    throw new Error(`Valeur requise après ${name}`);
  }
  return value;
}

function printUsage() {
  console.log(`Usage:
  node tools/channel-niche-manager.mjs list [channel-ref]
  node tools/channel-niche-manager.mjs link <channel-ref> <niche-ref> [--role core|adjacent|experiment] [--share-pct N] [--primary|--not-primary] [--notes "..."] [--no-sync-identity]
  node tools/channel-niche-manager.mjs unlink <channel-ref> <niche-ref>
  node tools/channel-niche-manager.mjs sync-web [--web-url http://127.0.0.1:3100]`);
}

async function syncWeb(args) {
  const webUrl = (readOption(args, "--web-url") || process.env.TRACK_CONTENT_WEB_URL || "http://127.0.0.1:3100").replace(/\/+$/, "");
  const channelListPayload = runDesktopJson(["workspace", "channel", "list"]);
  const channels = Array.isArray(channelListPayload?.channels) ? channelListPayload.channels : [];
  const nichesPayload = runDesktopJson(["workspace", "channel", "niches"]);
  const links = Array.isArray(nichesPayload?.links) ? nichesPayload.links : [];

  const byId = new Map(channels.map((ch) => [ch.channelId || ch.id, ch]));
  const nicheIds = new Set(links.map((link) => link.nicheId));
  const nichesToSync = [...nicheIds].map((id) => byId.get(id)).filter(Boolean);

  const authHeaders = { "Content-Type": "application/json", Origin: webUrl };
  const token = process.env.TRACK_CONTENT_WEB_TOKEN?.trim();
  if (token) {
    authHeaders.Authorization = `Bearer ${token}`;
  }

  let syncedNiches = 0;
  for (const niche of nichesToSync) {
    const nicheSlug = niche.slug || niche.channelId || niche.id;
    const res = await fetch(`${webUrl}/api/niches`, {
      method: "POST",
      headers: authHeaders,
      body: JSON.stringify({
        id: nicheSlug,
        label: niche.name,
        description: niche.nicheTopic || "",
        promise: niche.nicheTopic || "",
        source: "desktop",
      }),
    });
    if (!res.ok) {
      const body = await res.text().catch(() => "");
      throw new Error(`POST ${webUrl}/api/niches (${nicheSlug}) -> HTTP ${res.status}: ${body}`);
    }
    syncedNiches += 1;
  }

  const linksByParent = new Map();
  for (const link of links) {
    const parent = byId.get(link.channelId);
    const niche = byId.get(link.nicheId);
    if (!parent || !niche) continue;
    const key = parent.channelId || parent.id;
    if (!linksByParent.has(key)) linksByParent.set(key, { parent, items: [] });
    linksByParent.get(key).items.push({
      nicheId: niche.slug || niche.channelId || niche.id,
      role: link.role || "core",
      sharePct: typeof link.sharePct === "number" ? link.sharePct : 0,
      isPrimary: Boolean(link.isPrimary),
      notes: link.notes || "",
    });
  }

  let syncedChannels = 0;
  for (const { parent, items } of linksByParent.values()) {
    const webChannelId = parent.externalChannelId || parent.slug || parent.channelId || parent.id;
    const platform = parent.platform === "tiktok" ? "tiktok" : "youtube";
    const res = await fetch(
      `${webUrl}/api/channels/${encodeURIComponent(webChannelId)}/niches?platform=${platform}`,
      {
        method: "PUT",
        headers: authHeaders,
        body: JSON.stringify({ links: items }),
      },
    );
    if (!res.ok) {
      const body = await res.text().catch(() => "");
      throw new Error(`PUT ${webUrl}/api/channels/${webChannelId}/niches -> HTTP ${res.status}: ${body}`);
    }
    syncedChannels += 1;
  }

  console.log(JSON.stringify({ ok: true, webUrl, syncedNiches, syncedChannels }, null, 2));
}

async function main() {
  const [, , command, ...rest] = process.argv;
  if (!command || command === "--help" || command === "-h") {
    printUsage();
    return;
  }

  if (command === "list") {
    const channelRef = rest[0] && !rest[0].startsWith("--") ? rest[0] : null;
    const payload = runDesktopJson(
      channelRef
        ? ["workspace", "channel", "niches", channelRef]
        : ["workspace", "channel", "niches"],
    );
    console.log(JSON.stringify(payload, null, 2));
    return;
  }

  if (command === "link") {
    const [channelRef, nicheRef, ...flags] = rest;
    if (!channelRef || !nicheRef) {
      throw new Error("Usage : link <channel-ref> <niche-ref> [options]");
    }
    const payload = runDesktopJson(["workspace", "channel", "link-niche", channelRef, nicheRef, ...flags]);
    console.log(JSON.stringify(payload, null, 2));
    return;
  }

  if (command === "unlink") {
    const [channelRef, nicheRef] = rest;
    if (!channelRef || !nicheRef) {
      throw new Error("Usage : unlink <channel-ref> <niche-ref>");
    }
    const payload = runDesktopJson(["workspace", "channel", "unlink-niche", channelRef, nicheRef]);
    console.log(JSON.stringify(payload, null, 2));
    return;
  }

  if (command === "sync-web") {
    await syncWeb(rest);
    return;
  }

  throw new Error(`Commande inconnue : ${command}`);
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
});
