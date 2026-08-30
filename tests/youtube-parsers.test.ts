import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import {
  cleanText,
  collectLinks,
  inferThemes,
  parseHumanNumber,
  parseRssEntries,
  readObjectAfterKey,
} from "../app/lib/youtube-parsers.ts";
import { normalizeChannelUrl } from "../app/domain/youtube-url.ts";
import type { ChannelMetadata } from "../app/lib/youtube-parsers.ts";

const feed = await readFile(new URL("./fixtures/youtube-feed.xml", import.meta.url), "utf8");
const about = await readFile(new URL("./fixtures/youtube-about.html", import.meta.url), "utf8");

test("parses public RSS entries and localized counters", () => {
  const entries = parseRssEntries(feed);
  assert.equal(entries.length, 2);
  assert.equal(entries[0].id, "abc123");
  assert.equal(entries[0].title, "AI & création de contenu");
  assert.equal(entries[0].views, 1234);
  assert.equal(entries[0].likes, 56);
  assert.equal(entries[1].thumbnail, "https://i.ytimg.com/vi/short456/hqdefault.jpg");
  assert.equal(parseHumanNumber("45.2K subscribers"), 45200);
  assert.equal(parseHumanNumber("2,1M views"), 2100000);
  assert.equal(parseHumanNumber("compteur masqué"), null);
});

test("extracts balanced YouTube metadata without evaluating page scripts", () => {
  const metadata = readObjectAfterKey<ChannelMetadata>(about, '"channelMetadataRenderer":');
  assert.equal(metadata?.externalId, "UCfixture");
  assert.equal(metadata?.title, "Flow Ai");
  assert.equal(metadata?.vanityChannelUrl, "https://www.youtube.com/@fixture");
});

test("normalizes text, links and editorial themes", () => {
  assert.equal(cleanText("<p>Bonjour &amp; monde</p>"), "Bonjour & monde");
  const entries = parseRssEntries(feed);
  const links = collectLinks("Contact test@example.com https://example.org/guide", entries);
  assert.equal(links[0]?.label, "example.org");
  assert.equal(links[1]?.label, "E-mail public");
  assert.deepEqual(inferThemes("AI video viral workflow content creation").sort(), [
    "Tutoriels IA vidéo",
    "Shorts viraux",
    "Workflows de création",
  ].sort());
});

test("normalizes channel handles and rejects video URLs", () => {
  assert.equal(normalizeChannelUrl("@fixture"), "https://www.youtube.com/@fixture/about");
  assert.equal(
    normalizeChannelUrl("https://youtube.com/channel/UCfixture/about?si=demo"),
    "https://www.youtube.com/channel/UCfixture/about",
  );
  assert.throws(() => normalizeChannelUrl("https://www.youtube.com/watch?v=abc123"), /pas celle d’une vidéo/);
  assert.throws(() => normalizeChannelUrl("https://example.com/@fixture"), /URL de chaîne YouTube/);
});
