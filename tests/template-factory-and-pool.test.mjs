import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { detectConfiguredProviders, statusReport, uploadBoardToPool } from "../tools/cdn-storage-pool.mjs";
import { makeSceneHtml } from "../tools/studio-hyperframes-scene.mjs";
import {
  canonicalRulesJson,
  ensureTemplateSkill,
  linkedSkillSha256,
  parseFactoryArgs,
  pinTemplateManifestSkill,
  validLinkedSkillVersion,
} from "../tools/template-factory.mjs";
import { boardShardPath, selectBoardTimestamps, sha256Hex } from "../tools/template-board-generator.mjs";
import { storeTemplateReference, templateSchemaReference } from "../tools/template-reference-store.mjs";
import { ensureTemplatesHubLayout, getTemplatesHubRoot } from "../tools/templates-hub-paths.mjs";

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
  assert.throws(() => parseFactoryArgs(["source.mp4", "--slug", "--skill", "fable"]), /attend une valeur/u);
  assert.throws(() => parseFactoryArgs(["source.mp4", "--rows", "2.5"]), /entier compris entre 2 et 4/u);
  assert.throws(() => parseFactoryArgs(["source.mp4", "--scene-threshold", "1.1"]), /comprise entre 0 et 1/u);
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
