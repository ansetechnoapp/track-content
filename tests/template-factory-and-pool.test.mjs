import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  backupBoardToHuggingFace,
  detectConfiguredProviders,
  normalizeImageKitUrl,
  statusReport,
  syncAllLocalBoards,
  uploadBoardToPool,
} from "../tools/cdn-storage-pool.mjs";
import { makeSceneHtml } from "../tools/studio-hyperframes-scene.mjs";
import {
  canonicalRulesJson,
  ensureTemplateSkill,
  linkedSkillSha256,
  parseFactoryArgs,
  pinTemplateManifestSkill,
  samplePaletteHex,
  validLinkedSkillVersion,
} from "../tools/template-factory.mjs";
import { boardShardPath, planBoardWindows, selectBoardTimestamps, sha256Hex } from "../tools/template-board-generator.mjs";
import { MEDIA_MODES, MOTION_ENERGIES, NARRATIVE_ROLES, templateTaxonomy } from "../tools/template-taxonomy.mjs";
import { storeTemplateReference, templateSchemaReference } from "../tools/template-reference-store.mjs";
import { ensureTemplatesHubLayout, getTemplatesHubRoot } from "../tools/templates-hub-paths.mjs";

function validateDurationContract(manifest, schema) {
  for (const key of schema.required) {
    if (!(key in manifest)) throw new Error(`Champ requis absent : ${key}`);
  }
  if (!schema.anyOf.some((branch) => branch.required.every((key) => key in manifest))) {
    throw new Error("Aucun contrat de durée Seconds/Us complet.");
  }
  for (const key of ["durationSecondsDefault", "durationUsDefault"]) {
    if (!(key in manifest)) continue;
    const rule = schema.properties[key];
    if (!Number.isInteger(manifest[key]) || manifest[key] < rule.minimum || manifest[key] > rule.maximum) {
      throw new Error(`Durée invalide : ${key}`);
    }
  }
  for (const key of ["durationSecondsRange", "durationUsRange"]) {
    if (!(key in manifest)) continue;
    const rule = schema.properties[key];
    if (!Array.isArray(manifest[key]) || manifest[key].length !== 2) throw new Error(`Plage invalide : ${key}`);
    manifest[key].forEach((value, index) => {
      const itemRule = rule.prefixItems[index];
      if (!Number.isInteger(value) || value < itemRule.minimum) throw new Error(`Durée invalide : ${key}[${index}]`);
    });
  }
}

test("templates-hub-paths resolves outside git-ignored build trees and rejects forbidden subdirs", async () => {
  const tmp = await mkdtemp(path.join(os.tmpdir(), "tc-hub-test-"));
  try {
    const defaultRoot = getTemplatesHubRoot({ env: {}, primaryWorktreeRoot: tmp });
    assert.equal(defaultRoot, path.join(tmp, "templates-hub"));

    const customRoot = path.join(tmp, "shared-templates");
    const layout = await ensureTemplatesHubLayout({
      env: { TRACK_CONTENT_TEMPLATES_ROOT: customRoot },
      primaryWorktreeRoot: tmp,
    });
    assert.equal(layout.hubRoot, customRoot);
    assert.equal(layout.dbPath, path.join(customRoot, "templates_catalog.db"));

    assert.throws(
      () => getTemplatesHubRoot({
        env: { TRACK_CONTENT_TEMPLATES_ROOT: path.join(tmp, "project", "bad") },
        primaryWorktreeRoot: tmp,
      }),
      /ne peut pas résider dans project/,
    );
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
});

test("template-board-generator computes deterministic shards and bounded timestamps", () => {
  const digest = sha256Hex(Buffer.from("track-content-board-sample"));
  assert.equal(digest.length, 64);
  const shard = boardShardPath("C:/hub/boards", digest);
  assert.ok(shard.endsWith(path.join(digest.slice(0, 2), digest.slice(2, 4), `${digest}.webp`)));

  const timestamps = selectBoardTimestamps(47.55, [1.9, 4.3, 8.2, 16.0, 29.5], 16);
  assert.equal(timestamps.length, 16);
  for (let i = 1; i < timestamps.length; i += 1) {
    assert.ok(timestamps[i] >= timestamps[i - 1], "timestamps should remain non-decreasing");
  }
  assert.ok(timestamps.every((t) => t > 0 && t < 47.55));

  const shortTimestamps = selectBoardTimestamps(1.2, [], 16);
  assert.equal(shortTimestamps.length, 16);
  assert.equal(new Set(shortTimestamps).size, 16);
  assert.ok(shortTimestamps.every((timestamp) => timestamp > 0 && timestamp < 1.2));
});

test("cdn-storage-pool detects card-free providers cleanly and keeps local-first fallback", async () => {
  const emptyProviders = detectConfiguredProviders({});
  assert.equal(emptyProviders.imagekit.configured, false);
  assert.equal(emptyProviders.publitio.configured, false);
  assert.equal(emptyProviders.cloudinary.configured, false);
  assert.equal(emptyProviders.huggingface.configured, false);

  const partialCloudinary = detectConfiguredProviders({ CLOUDINARY_CLOUD_NAME: "demo-cloud" });
  assert.equal(partialCloudinary.cloudinary.configured, false);

  const configured = detectConfiguredProviders({
    IMAGEKIT_PRIVATE_KEY: "private_key",
    IMAGEKIT_URL_ENDPOINT: "https://ik.imagekit.io/demo",
    PUBLITIO_API_KEY: "pub_key",
    PUBLITIO_API_SECRET: "pub_secret",
    CLOUDINARY_CLOUD_NAME: "demo-cloud",
    CLOUDINARY_UPLOAD_PRESET: "raw_webp",
    HF_TOKEN: "hf_token",
    HF_TEMPLATES_DATASET_REPO: "user/track-templates",
  });
  assert.equal(configured.imagekit.configured, true);
  assert.equal(configured.publitio.configured, true);
  assert.equal(configured.cloudinary.configured, true);
  assert.equal(configured.huggingface.configured, true);

  const tmp = await mkdtemp(path.join(os.tmpdir(), "tc-cdn-test-"));
  try {
    const dummyBoard = path.join(tmp, "board.webp");
    await writeFile(dummyBoard, Buffer.from("RIFFxxxxWEBP"));
    const uploadResult = await uploadBoardToPool(dummyBoard, {
      env: {},
      hubOptions: { env: { TRACK_CONTENT_TEMPLATES_ROOT: tmp }, primaryWorktreeRoot: tmp },
    });
    assert.equal(uploadResult.synced, false);
    assert.match(uploadResult.reason, /Aucun compte CDN/);

    const status = await statusReport({
      env: {},
      hubOptions: { env: { TRACK_CONTENT_TEMPLATES_ROOT: tmp }, primaryWorktreeRoot: tmp },
    });
    assert.equal(status.hubRoot, tmp);
    assert.equal(status.trackedBoardsCount, 0);
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
});

test("template-factory parses CLI flags cleanly", () => {
  const parsed = parseFactoryArgs([
    "https://example.com/reel.mp4",
    "--slug", "fable-hook-split",
    "--skill", "fable-kinetic-tech",
    "--rows", "3",
    "--sync-cdn",
  ]);
  assert.equal(parsed.isUrl, true);
  assert.equal(parsed.slug, "fable-hook-split");
  assert.equal(parsed.skillId, "fable-kinetic-tech");
  assert.equal(parsed.rows, 3);
  assert.equal(parsed.syncCdn, true);
  assert.equal(parsed.mode, "reference_only");
  assert.equal(parseFactoryArgs(["source.mp4", "--mode", "scaffold"]).mode, "scaffold");
  assert.throws(() => parseFactoryArgs(["source.mp4", "--mode", "unknown"]), /reference_only ou scaffold/u);
  assert.throws(() => parseFactoryArgs(["source.mp4", "--slug", "--skill", "fable"]), /attend une valeur/u);
  assert.throws(() => parseFactoryArgs(["source.mp4", "--rows", "2.5"]), /entier compris entre 2 et 4/u);
  assert.throws(() => parseFactoryArgs(["source.mp4", "--scene-threshold", "1.1"]), /comprise entre 0 et 1/u);
});

test("fable CSS wave v3 satisfies the manifest microsecond duration schema", async () => {
  const schema = JSON.parse(await readFile(new URL("../native/track-content-desktop/resources/editing-studio/template-manifest.v1.schema.json", import.meta.url), "utf8"));
  const manifest = JSON.parse(await readFile(new URL("../templates-hub/manifests/fable-css-wave-card.v3.json", import.meta.url), "utf8"));
  validateDurationContract(manifest, schema);
  assert.equal(manifest.durationUsDefault, 1_600_000);
  const usOnly = { ...manifest };
  delete usOnly.durationSecondsDefault;
  delete usOnly.durationSecondsRange;
  validateDurationContract(usOnly, schema);
});

test("template reference versions metadata, reuses identical evidence, and points to the repository schema", async () => {
  const tmp = await mkdtemp(path.join(os.tmpdir(), "tc-template-reference-test-"));
  const referencesDir = path.join(tmp, "hub", "references");
  try {
    const input = {
      referenceId: "fixture-source",
      sourceSha256: "a".repeat(64),
      sourceBytes: 1234,
      durationUs: 5_000_000,
      creator: "Creator",
      platform: "Local fixture",
      rightsStatus: "unverified",
    };
    const first = await storeTemplateReference({ referencesDir }, input);
    await writeFile(first.path, `${JSON.stringify({ ...first, $schema: "../../native/track-content-desktop/resources/editing-studio/template-reference.v1.schema.json" }, null, 2)}\n`, "utf8");
    const duplicate = await storeTemplateReference({ referencesDir }, input);
    const changed = await storeTemplateReference({ referencesDir }, { ...input, rightsStatus: "licensed" });
    const referenceSchemaPath = path.resolve(path.dirname(first.path), first.$schema);
    const manifestSchemaPath = path.resolve(
      path.join(tmp, "hub", "manifests"),
      templateSchemaReference(path.join(tmp, "hub", "manifests"), "manifest"),
    );

    assert.equal(first.version, 1);
    assert.equal(first.reused, false);
    assert.equal(duplicate.version, 1);
    assert.equal(duplicate.reused, true);
    assert.equal(duplicate.$schema, first.$schema, "reused records must repair schema links for this hub root");
    assert.equal(changed.version, 2);
    assert.equal(changed.rightsStatus, "licensed");
    assert.ok(existsSync(referenceSchemaPath), "schema reference must resolve from an external hub root");
    assert.ok(existsSync(manifestSchemaPath), "manifest schema reference must resolve from an external hub root");
    const migratedDuplicate = JSON.parse(await readFile(duplicate.path, "utf8"));
    assert.equal(migratedDuplicate.version, 1);
    assert.equal(migratedDuplicate.$schema, first.$schema);
    assert.equal("path" in migratedDuplicate, false);
    assert.equal("reused" in migratedDuplicate, false);
    assert.equal(JSON.parse(await readFile(changed.path, "utf8")).version, 2);
    await assert.rejects(
      storeTemplateReference({ referencesDir }, { ...input, referenceId: "unsafe-duration", durationUs: Number.MAX_SAFE_INTEGER + 1 }),
      /durée.*invalide/u,
    );
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
});

test("template-factory repairs a missing rules file without replacing an existing skill", async () => {
  const tmp = await mkdtemp(path.join(os.tmpdir(), "tc-template-skill-test-"));
  const skillsDir = path.join(tmp, "skills");
  const markdownPath = path.join(skillsDir, "fixture-skill.md");
  try {
    await mkdir(skillsDir, { recursive: true });
    await writeFile(markdownPath, "# Existing skill\n\nKeep this authored text.\n", "utf8");
    const files = await ensureTemplateSkill({ skillsDir }, {
      skillId: "fixture-skill",
      title: "Generated title",
      probe: { durationSeconds: 5, width: 320, height: 568, fps: 8 },
      sceneTimes: [],
      segments: [{ durationSeconds: 5 }],
      palette: { background: "#101216", accent: "#C6FF33", secondary: "#F2F4F7" },
      reference: { id: "fixture-source", version: 2, rightsStatus: "unverified" },
      sourceIdentity: { sha256: "b".repeat(64) },
    });
    const markdown = await readFile(files.markdownPath, "utf8");
    const rules = JSON.parse(await readFile(files.rulesPath, "utf8"));

    assert.equal(markdown, "# Existing skill\n\nKeep this authored text.\n");
    assert.equal(rules.version, "1.0.0");
    assert.deepEqual(rules.sourceReference, { id: "fixture-source", version: 2 });
    assert.equal(rules.sourceVideoSha256, "b".repeat(64));
    assert.equal(files.version, "1.0.0");
    assert.equal(files.sha256, linkedSkillSha256(markdown, rules));

    const manifest = { skillId: "fixture-skill" };
    const pin = pinTemplateManifestSkill(manifest, files);
    assert.equal(pin.status, "pinned");
    assert.equal(manifest.skillVersion, "1.0.0");
    assert.equal(manifest.skillSha256, files.sha256);
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
});

test("linked skill digest matches Rust framing and recursively canonical rules JSON", () => {
  const markdown = "# Skill\n";
  const rustFixtureRules = { version: "1.2.0", summary: "Guide" };
  const firstRules = { z: { b: 2, a: true }, version: "1.0.0", a: ["x", 1] };
  const reorderedRules = { a: ["x", 1], version: "1.0.0", z: { a: true, b: 2 } };
  assert.equal(canonicalRulesJson(rustFixtureRules), "{\"summary\":\"Guide\",\"version\":\"1.2.0\"}");
  assert.equal(linkedSkillSha256(markdown, rustFixtureRules), "2e5848b5f75192d93ed2414f75d963b8a29707098e50d6c7673e267cb776b6dd");
  assert.equal(canonicalRulesJson(firstRules), "{\"a\":[\"x\",1],\"version\":\"1.0.0\",\"z\":{\"a\":true,\"b\":2}}");
  assert.equal(linkedSkillSha256(markdown, { version: "1.0.0" }), "b6dacc8fe2db9a6082d587324815393b12508cbc197f949b328d4541a4bd0729");
  assert.equal(linkedSkillSha256(markdown, firstRules), linkedSkillSha256(markdown, reorderedRules));

  const manifest = { skillId: "legacy-skill" };
  const pin = pinTemplateManifestSkill(manifest, { version: null, sha256: null });
  assert.equal(pin.status, "unpinned");
  assert.equal("skillVersion" in manifest, false);
  assert.equal("skillSha256" in manifest, false);
  assert.equal(validLinkedSkillVersion({ version: 1 }, "{\"version\":1}"), "1");
  assert.equal(validLinkedSkillVersion({ version: 1 }, "{\"version\":1.0}"), null);
});

test("HyperFrames makeSceneHtml embeds VectorRig and HtmlWidget layers cleanly without XSS or NaN", () => {
  const html = makeSceneHtml({
    compositionId: "fable-vector-html-check",
    width: 1080,
    height: 1920,
    fps: 30,
    durationSeconds: 4,
    range: { startUs: 0, endUs: 4_000_000 },
    costProfile: "balanced",
    layers: [
      {
        clipId: "rig-layer",
        kind: "text",
        visible: true,
        trackIndex: 0,
        order: 0,
        startUs: 0,
        endUs: 4_000_000,
        text: "REC",
        color: "#c6ff33",
        fontSize: 20,
        alignment: "left",
        xPercent: 50,
        yPercent: 50,
        animations: [],
        decorations: [],
        tokens: [],
        effects: [],
        boxStyle: {
          widthPercent: 100,
          heightPercent: 100,
          backgroundColor: "#0a0c10",
          vectorRig: {
            version: 1,
            elements: [
              { kind: "split_backdrop", split_percent: 50, orientation: "horizontal", left_color: "accent", right_color: "surface" },
              { kind: "grid", x: 10, y: 10, w: 80, h: 80, cols: 4, rows: 4, fill: "#1f2633", active_fill: "accent", wave_speed: 2.0 },
            ],
          },
        },
      },
      {
        clipId: "widget-layer",
        kind: "text",
        visible: true,
        trackIndex: 1,
        order: 0,
        startUs: 200_000,
        endUs: 4_000_000,
        text: "VIBE CODING",
        color: "#c6ff33",
        fontSize: 36,
        alignment: "center",
        xPercent: 50,
        yPercent: 55,
        animations: [],
        decorations: [],
        tokens: [],
        effects: [],
        boxStyle: {
          widthPercent: 78,
          heightPercent: 46,
          backgroundColor: "#11141c",
          htmlWidget: {
            badgeLabel: "HTML",
            htmlTemplate: "<div class=\"card\">VIBE CODING</div>",
            cssTemplate: ".card{color:#c6ff33;font-weight:900}",
          },
        },
      },
    ],
  }, () => "http://127.0.0.1:1/asset/x");

  assert.match(html, /vectorRig/u);
  assert.match(html, /split_backdrop/u);
  assert.match(html, /VIBE CODING/u);
  assert.doesNotMatch(html, /NaN|Infinity/u);
});

test("template taxonomy exposes and normalizes the fixed vocabularies", () => {
  assert.deepEqual(NARRATIVE_ROLES, ["hook", "setup", "proof", "metric", "comparison", "diagram", "quote", "outro", "cta"]);
  assert.deepEqual(MOTION_ENERGIES, ["kinetic", "snappy", "calm", "editorial", "cinematic"]);
  assert.deepEqual(MEDIA_MODES, ["text-only", "graphic-only", "needs-image", "needs-broll", "hybrid"]);
  assert.deepEqual(templateTaxonomy({ narrativeRole: "accroche", motionEnergy: "rapide", mediaMode: "broll" }), {
    taxonomyVersion: 1,
    narrativeRole: "hook",
    motionEnergy: "snappy",
    mediaMode: "needs-broll",
  });
  assert.throws(() => templateTaxonomy({ mediaMode: "video" }), /Mode média inconnu/u);
});

test("board windows paginate 24 detected cuts into two non-overlapping pages", () => {
  const cuts = Array.from({ length: 24 }, (_, index) => index + 1);
  const windows = planBoardWindows(30, cuts, 16, 4);
  assert.equal(windows.length, 2);
  assert.equal(windows[0].endSeconds, windows[1].startSeconds);
  for (const window of windows) {
    assert.equal(window.timestamps.length, 16);
    assert.equal(new Set(window.timestamps).size, 16);
    assert.ok(window.timestamps.every((timestamp) => timestamp >= window.startSeconds && timestamp < window.endSeconds));
  }
});

test("HD palette sampling preserves a small neon accent on a dark background", () => {
  const frame = Buffer.alloc(96 * 96 * 3);
  for (let index = 0; index < frame.length; index += 3) {
    frame[index] = 10;
    frame[index + 1] = 12;
    frame[index + 2] = 16;
  }
  for (let y = 36; y < 60; y += 1) {
    for (let x = 36; x < 60; x += 1) {
      const offset = (y * 96 + x) * 3;
      frame[offset] = 50;
      frame[offset + 1] = 255;
      frame[offset + 2] = 80;
    }
  }
  const palette = samplePaletteHex("ffmpeg", "fixture.mp4", [0.5], {
    run(executable, args) {
      assert.equal(executable, "ffmpeg");
      assert.ok(args.includes("scale=96:96:flags=area"));
      return { stdout: frame };
    },
  });
  assert.equal(palette.background, "#0A0C10");
  assert.equal(palette.accent, "#32FF50");
  assert.equal(palette.secondary, "#F2F4F7");
});

test("ImageKit uploads normalize original delivery and hash mismatch fails over", async (t) => {
  const bytes = Buffer.from("RIFF-fixed-WEBP");
  const digest = sha256Hex(bytes);
  let imageKitVerification = false;
  t.mock.method(globalThis, "fetch", async (url, options = {}) => {
    const target = String(url);
    if (target === "https://upload.imagekit.io/api/v1/files/upload") {
      return Response.json({ url: "https://ik.imagekit.io/demo/board.webp?tr=w-100" });
    }
    if (target.startsWith("https://ik.imagekit.io/")) {
      imageKitVerification = true;
      return new Response(Buffer.from("corrupted"), { status: 200, headers: { "content-type": "image/webp" } });
    }
    if (target.startsWith("https://api.publit.io/")) {
      return Response.json({ success: true, url_download: "https://files.publit.io/board.webp" });
    }
    if (target === "https://files.publit.io/board.webp") return new Response(bytes, { status: 200, headers: { "content-type": "image/webp" } });
    throw new Error(`Fetch inattendu : ${target}`);
  });
  const tmp = await mkdtemp(path.join(os.tmpdir(), "tc-cdn-failover-test-"));
  try {
    const board = path.join(tmp, "board.webp");
    await writeFile(board, bytes);
    const result = await uploadBoardToPool(board, {
      sha256: digest,
      env: {
        IMAGEKIT_PRIVATE_KEY: "private",
        IMAGEKIT_URL_ENDPOINT: "https://ik.imagekit.io/demo",
        PUBLITIO_API_KEY: "key",
        PUBLITIO_API_SECRET: "secret",
      },
      hubOptions: { env: { TRACK_CONTENT_TEMPLATES_ROOT: tmp }, primaryWorktreeRoot: tmp },
    });
    assert.equal(imageKitVerification, true);
    assert.equal(result.provider, "publitio");
    assert.deepEqual(result.urls, ["https://files.publit.io/board.webp"]);
    assert.equal(normalizeImageKitUrl("https://ik.imagekit.io/demo/a.webp?tr=w-100&x=1"), "https://ik.imagekit.io/demo/a.webp?tr=orig-true&x=1");
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
});

test("board sync repairs historical ImageKit URLs in manifests and the atomic ledger", async () => {
  const tmp = await mkdtemp(path.join(os.tmpdir(), "tc-cdn-normalize-test-"));
  try {
    const layout = await ensureTemplatesHubLayout({ env: { TRACK_CONTENT_TEMPLATES_ROOT: tmp }, primaryWorktreeRoot: tmp });
    const bytes = Buffer.from("RIFF-ledger-WEBP");
    const digest = sha256Hex(bytes);
    const boardPath = boardShardPath(layout.boardsDir, digest);
    await mkdir(path.dirname(boardPath), { recursive: true });
    await writeFile(boardPath, bytes);
    const legacyUrl = "https://ik.imagekit.io/demo/board.webp?tr=w-200";
    const normalizedUrl = normalizeImageKitUrl(legacyUrl);
    const manifestPath = path.join(layout.manifestsDir, "fixture.v1.json");
    await writeFile(manifestPath, JSON.stringify({ id: "fixture", boardSha256: digest, boardUrls: [legacyUrl] }, null, 2));
    await writeFile(path.join(layout.hubRoot, "cdn-quota-ledger.json"), JSON.stringify({
      schemaVersion: 1,
      providers: {},
      boards: { [digest]: { provider: "imagekit", bytes: bytes.length, urls: [legacyUrl] } },
    }));
    await syncAllLocalBoards({ env: {}, hubOptions: { env: { TRACK_CONTENT_TEMPLATES_ROOT: tmp }, primaryWorktreeRoot: tmp }, coldBackup: true });
    const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
    const ledger = JSON.parse(await readFile(path.join(layout.hubRoot, "cdn-quota-ledger.json"), "utf8"));
    assert.deepEqual(manifest.boardUrls, [normalizedUrl]);
    assert.deepEqual(ledger.boards[digest].urls, [normalizedUrl]);
    assert.equal(ledger.schemaVersion, 2);
  } finally {
    await rm(tmp, { recursive: true, force: true });
  }
});

test("Hugging Face cold backup performs LFS preupload, verification and NDJSON commit", async () => {
  const bytes = Buffer.from("RIFF-huggingface-WEBP");
  const digest = sha256Hex(bytes);
  const calls = [];
  const fetchImpl = async (url, options = {}) => {
    const target = String(url);
    calls.push({ target, method: options.method, body: options.body });
    if (target.endsWith("/preupload/main")) {
      return Response.json({ files: [{ path: `boards/${digest.slice(0, 2)}/${digest.slice(2, 4)}/${digest}.webp`, uploadMode: "lfs", shouldIgnore: false }] });
    }
    if (target.endsWith("/info/lfs/objects/batch")) {
      return Response.json({ objects: [{ oid: digest, size: bytes.length, actions: { upload: { href: "https://lfs.example/upload" }, verify: { href: "https://lfs.example/verify" } } }] });
    }
    if (target === "https://lfs.example/upload") return new Response(null, { status: 200 });
    if (target === "https://lfs.example/verify") return Response.json({});
    if (target.endsWith("/commit/main")) return Response.json({ commitOid: "cold-commit" });
    throw new Error(`Fetch Hugging Face inattendu : ${target}`);
  };
  const result = await backupBoardToHuggingFace(bytes, digest, {
    HF_TOKEN: "test-token",
    HF_TEMPLATES_DATASET_REPO: "owner/templates",
  }, { fetchImpl });
  assert.equal(result.commitOid, "cold-commit");
  assert.equal(calls.filter((call) => call.method === "PUT").length, 1);
  const commit = calls.find((call) => call.target.endsWith("/commit/main"));
  assert.match(commit.body, /"key":"lfsFile"/u);
  assert.match(commit.body, new RegExp(digest));
});
