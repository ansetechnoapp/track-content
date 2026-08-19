import type { LinkItem } from "../domain/channel.ts";

export type ChannelMetadata = {
  title?: string;
  description?: string;
  rssUrl?: string;
  externalId?: string;
  keywords?: string;
  ownerUrls?: string[];
  avatar?: { thumbnails?: Array<{ url?: string }> };
  channelUrl?: string;
  vanityChannelUrl?: string;
};

export type AboutViewModel = {
  description?: string;
  country?: string;
  subscriberCountText?: string;
  viewCountText?: string;
  joinedDateText?: { content?: string };
  canonicalChannelUrl?: string;
  channelId?: string;
  videoCountText?: string;
};

export type RssEntry = {
  id: string;
  title: string;
  url: string;
  publishedAt: string;
  updatedAt: string | null;
  description: string;
  thumbnail: string;
  views: number | null;
  likes: number | null;
};

export function parseRssEntries(xml: string): RssEntry[] {
  const entries: RssEntry[] = [];
  const entryRegex = /<entry>([\s\S]*?)<\/entry>/gi;
  for (const match of xml.matchAll(entryRegex)) {
    const body = match[1];
    const id = xmlTag(body, "yt:videoId") || matchString(body, /yt:video:([^<]+)/i);
    if (!id) continue;
    const title = cleanText(xmlTag(body, "title"));
    const description = cleanText(xmlTag(body, "media:description"));
    const href = matchString(body, /<link\s+rel="alternate"\s+href="([^"]+)"/i) || `https://www.youtube.com/watch?v=${id}`;
    const publishedAt = xmlTag(body, "published");
    const updatedAt = xmlTag(body, "updated") || null;
    const thumbnail = matchString(body, /<media:thumbnail\s+url="([^"]+)"/i) || `https://i.ytimg.com/vi/${id}/hqdefault.jpg`;
    const views = parseHumanNumber(matchString(body, /<media:statistics\s+views="([^"]+)"/i) || "");
    const likes = parseHumanNumber(matchString(body, /<media:starRating\s+count="([^"]+)"/i) || "");
    if (!title || !publishedAt) continue;
    entries.push({ id, title, url: href, publishedAt, updatedAt, description, thumbnail, views, likes });
  }
  return entries;
}

export function collectLinks(description: string, entries: RssEntry[], metadata?: ChannelMetadata): LinkItem[] {
  const results: LinkItem[] = [];
  const add = (label: string, url: string, source: string) => {
    const normalized = url.trim().replace(/[),.;]+$/, "");
    if (!normalized || results.some((link) => link.url === normalized)) return;
    results.push({ label, url: normalized, source });
  };

  for (const url of [...(metadata?.ownerUrls || []), metadata?.vanityChannelUrl || ""]) {
    if (url) add("Chaîne YouTube", url.replace(/^http:/, "https:"), "Métadonnée publique");
  }
  const texts = [{ text: description, source: "Description de la chaîne" }, ...entries.slice(0, 6).map((entry) => ({ text: entry.description, source: "Description vidéo" }))];
  for (const item of texts) {
    for (const match of item.text.matchAll(/https?:\/\/[^\s<>"']+/gi)) {
      const url = match[0];
      if (/youtube\.com|youtu\.be|google\.com\/accounts/i.test(url)) continue;
      add(hostLabel(url), url, item.source);
    }
    for (const match of item.text.matchAll(/[\w.+-]+@[\w-]+\.[\w.-]+/g)) add("E-mail public", `mailto:${match[0]}`, item.source);
    for (const match of item.text.matchAll(/(?:\+?\d[\d\s().-]{7,}\d)/g)) {
      const phone = match[0].replace(/[^+\d]/g, "");
      if (phone.length >= 8) add("Téléphone public", `tel:${phone}`, item.source);
    }
  }
  return results.slice(0, 12);
}

export function inferThemes(text: string): string[] {
  const normalized = text.toLocaleLowerCase();
  const candidates: Array<[string, string[]]> = [
    ["Tutoriels IA vidéo", ["ai video", "aivideo", "ai-generated", "video tutorials", "ai animation"]],
    ["Shorts viraux", ["viral", "youtube shorts", "short-form", "shorts"]],
    ["Workflows de création", ["workflow", "prompt", "content creation", "content-creation"]],
    ["Production & transformations", ["factory", "processing", "car wrapping", "transformation"]],
    ["Marketing d’affiliation", ["affiliation", "affiliate"]],
    ["Business en ligne", ["business en ligne", "business", "revenus passifs", "internet"]],
    ["YouTube Automation", ["youtube automation", "faceless", "chaîne youtube"]],
    ["Intelligence artificielle", ["intelligence artificielle", " ia ", "chatgpt", "contenus ia"]],
    ["Monétisation", ["monétisation", "monetisation", "monétisé", "monetized"]],
    ["Entrepreneuriat", ["entrepreneuriat", "entrepreneur", "rentable"]],
    ["Création de contenu", ["création de contenu", "creator", "créateurs", "contenu"]],
  ];
  return candidates
    .map(([label, words]) => ({ label, score: words.reduce((score, word) => score + (normalized.includes(word) ? 1 : 0), 0) }))
    .filter((item) => item.score > 0)
    .sort((a, b) => b.score - a.score)
    .slice(0, 6)
    .map((item) => item.label);
}

export function readObjectAfterKey<T>(html: string, key: string): T | null {
  const start = html.indexOf(key);
  if (start < 0) return null;
  const objectStart = html.indexOf("{", start + key.length);
  if (objectStart < 0) return null;
  const objectEnd = findBalancedObjectEnd(html, objectStart);
  if (objectEnd < 0) return null;
  try {
    return JSON.parse(html.slice(objectStart, objectEnd + 1)) as T;
  } catch {
    return null;
  }
}

export function parseKeywords(raw: string): string[] {
  return [...raw.matchAll(/"([^"]+)"|([^\s]+)/g)].map((match) => cleanText(match[1] || match[2])).filter(Boolean);
}

export function parseHumanNumber(raw: string): number | null {
  const value = cleanText(raw).replace(/views?|subscribers?|likes?/gi, "").trim();
  if (!value) return null;
  const match = value.replace(/\s/g, "").match(/^([\d.,]+)([KMB])?/i);
  if (!match) return null;
  let numberText = match[1];
  if (numberText.includes(",") && numberText.includes(".")) numberText = numberText.replace(/,/g, "");
  else if (numberText.includes(",")) {
    const parts = numberText.split(",");
    numberText = parts.at(-1)?.length === 3 ? parts.join("") : parts.join(".");
  }
  const number = Number(numberText);
  if (!Number.isFinite(number)) return null;
  const multiplier = match[2]?.toUpperCase() === "K" ? 1e3 : match[2]?.toUpperCase() === "M" ? 1e6 : match[2]?.toUpperCase() === "B" ? 1e9 : 1;
  return Math.round(number * multiplier);
}

export function parseFirstNumber(text: string): number | null {
  const match = cleanText(text).match(/[\d.,]+/);
  return match ? parseHumanNumber(match[0]) : null;
}

export function average(values: Array<number | null>): number | null {
  const usable = values.filter((value): value is number => value !== null && Number.isFinite(value));
  return usable.length ? Math.round(usable.reduce((sum, value) => sum + value, 0) / usable.length) : null;
}

export function averageIntervalDays(sortedDatesDescending: number[]): number | null {
  if (sortedDatesDescending.length < 2) return null;
  const gaps = sortedDatesDescending.slice(1).map((date, index) => Math.abs(sortedDatesDescending[index] - date) / 86400000);
  return Math.round((gaps.reduce((sum, gap) => sum + gap, 0) / gaps.length) * 10) / 10;
}

export function formatPostingFrequency(last30Days: number, averageDays: number | null, sampleSize: number): string {
  if (last30Days === 0 && sampleSize === 0) return "Aucune publication récente";
  if (last30Days === 1) return "Environ 1 vidéo / 30 jours";
  if (last30Days > 1) return `Environ ${last30Days} vidéos / 30 jours`;
  return averageDays ? `Environ 1 vidéo tous les ${averageDays} jours` : "Cadence à préciser";
}

export function parseJoinedDate(text: string): string {
  const timestamp = Date.parse(text.replace(/^Joined\s+/i, ""));
  return Number.isFinite(timestamp) ? new Date(timestamp).toISOString() : text || "Non indiquée";
}

export function extractHandle(url: string): string {
  const match = url.match(/@[^/?#]+/);
  return match?.[0] || "Chaîne YouTube";
}

export function cleanText(value: string): string {
  return decodeXml(value).replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim();
}

function xmlTag(body: string, tag: string): string {
  const match = body.match(new RegExp(`<${escapeRegExp(tag)}(?:\\s[^>]*)?>([\\s\\S]*?)<\\/${escapeRegExp(tag)}>`, "i"));
  return match ? decodeXml(match[1]) : "";
}

function decodeXml(value: string): string {
  return value
    .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, "$1")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&#(\d+);/g, (_, code) => String.fromCodePoint(Number(code)));
}

function findBalancedObjectEnd(text: string, start: number): number {
  let depth = 0;
  let inString = false;
  let escaped = false;
  for (let index = start; index < text.length; index += 1) {
    const char = text[index];
    if (inString) {
      if (escaped) escaped = false;
      else if (char === "\\") escaped = true;
      else if (char === '"') inString = false;
      continue;
    }
    if (char === '"') inString = true;
    else if (char === "{") depth += 1;
    else if (char === "}" && --depth === 0) return index;
  }
  return -1;
}

function matchString(text: string, pattern: RegExp): string {
  return text.match(pattern)?.[1] || "";
}

function hostLabel(url: string): string {
  try { return new URL(url).hostname.replace(/^www\./, ""); } catch { return "Lien externe"; }
}

function escapeRegExp(value: string): string { return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"); }
