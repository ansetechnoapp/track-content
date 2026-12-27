import assert from "node:assert/strict";
import test from "node:test";

process.env.ALLOW_MEMORY_D1_FALLBACK = "1";

import {
  linkNicheToChannel,
  listChannelNicheLinks,
  listNicheDefinitions,
  normalizeNicheId,
  normalizeNicheRole,
  normalizeSharePct,
  setChannelNiches,
  unlinkNicheFromChannel,
  upsertNicheDefinition,
} from "../app/lib/channel-niches";

test("normalizers sanitize ids, roles and sharePct", () => {
  assert.equal(normalizeNicheId("IA & Création Vidéo!"), "ia-creation-video");
  assert.equal(normalizeNicheId("  KapAnime — Reviews  "), "kapanime-reviews");
  assert.throws(() => normalizeNicheId("!!!"));

  assert.equal(normalizeNicheRole("core"), "core");
  assert.equal(normalizeNicheRole("cœur"), "core");
  assert.equal(normalizeNicheRole("adjacent"), "adjacent");
  assert.equal(normalizeNicheRole("expérimentation"), "experiment");
  assert.equal(normalizeNicheRole("unknown"), "core");

  assert.equal(normalizeSharePct(undefined), 0);
  assert.equal(normalizeSharePct(45.4), 45);
  assert.throws(() => normalizeSharePct(-1));
  assert.throws(() => normalizeSharePct(101));
});

test("multi-niche linking, primary promotion, sharePct cap and unlink auto-promotion", async () => {
  const owner = `test-owner-${Date.now()}`;
  const channelId = "UC_TEST_MULTI_NICHE";

  const first = await linkNicheToChannel(owner, channelId, {
    nicheId: "ia-creation",
    role: "core",
    sharePct: 50,
  });
  assert.equal(first.length, 1);
  assert.equal(first[0].isPrimary, true);

  const second = await linkNicheToChannel(owner, channelId, {
    nicheId: "tech-future",
    role: "adjacent",
    sharePct: 30,
  });
  assert.equal(second.length, 2);
  assert.equal(second.find((l) => l.nicheId === "ia-creation")?.isPrimary, true);

  const promoted = await linkNicheToChannel(owner, channelId, {
    nicheId: "business-creator",
    role: "experiment",
    sharePct: 20,
    isPrimary: true,
  });
  assert.equal(promoted.length, 3);
  assert.equal(promoted.filter((l) => l.isPrimary).length, 1);
  assert.equal(promoted[0].nicheId, "business-creator");

  await assert.rejects(
    () =>
      linkNicheToChannel(owner, channelId, {
        nicheId: "code-maths",
        role: "experiment",
        sharePct: 10,
      }),
    /100 %/,
  );

  const afterUnlink = await unlinkNicheFromChannel(owner, channelId, "business-creator");
  assert.equal(afterUnlink.length, 2);
  assert.equal(afterUnlink.filter((l) => l.isPrimary).length, 1);
  assert.equal(afterUnlink[0].nicheId, "ia-creation");

  const replaced = await setChannelNiches(owner, channelId, [
    { nicheId: "code-maths", role: "core", sharePct: 60 },
    { nicheId: "tech-future", role: "adjacent", sharePct: 40 },
  ]);
  assert.equal(replaced.length, 2);
  assert.equal(replaced[0].nicheId, "code-maths");
  assert.equal(replaced[0].isPrimary, true);

  const allLinks = await listChannelNicheLinks(owner);
  assert.equal(allLinks.length, 2);
});

test("custom and desktop niche definitions merge with builtins", async () => {
  const owner = `test-defs-${Date.now()}`;
  const created = await upsertNicheDefinition(owner, {
    label: "KapAnime — Reviews d'Épisodes",
    description: "Analyses rapides des épisodes marquants.",
    promise: "Décrypter chaque tournant narratif.",
    pillars: ["Reviews", "Anime", "Manga"],
    editorialFit: 92,
    source: "desktop",
  });
  assert.equal(created.id, "kapanime-reviews-d-episodes");
  assert.equal(created.source, "desktop");

  const catalog = await listNicheDefinitions(owner);
  assert.ok(catalog.some((n) => n.id === "ia-creation" && n.source === "builtin"));
  assert.ok(catalog.some((n) => n.id === created.id && n.source === "desktop"));
});
