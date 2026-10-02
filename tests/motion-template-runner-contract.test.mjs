import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { normalizeRequest, validateDraft } from "../tools/motion-template-desktop-runner.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CATALOG_PATH = path.join(ROOT, "native", "track-content-desktop", "resources", "motion-template-catalog.v1.json");

function requestFor(draft) {
  return {
    format: "track-content-motion-template-request-v1",
    schema_version: 1,
    request_id: "3e8daacb-19b8-4ccf-9f70-5be778fd9c46",
    project_id: "motion-test-project",
    expected_revision: 1,
    quality: "preview",
    draft,
  };
}

test("motion template runner accepts only its versioned, closed request", () => {
  const request = requestFor({ slots: [{}] });
  assert.equal(normalizeRequest(request).format, "track-content-motion-template-request-v1");
  assert.throws(() => normalizeRequest({ ...request, shell: "whoami" }), /champ inconnu/);
  assert.throws(() => normalizeRequest(request, "another-project"), /projectId approuvé/);
  assert.throws(() => normalizeRequest({ ...request, request_id: "not-a-uuid" }), /UUID v4/);
});

test("motion template runner accepts project-bound media and rejects incomplete storyboards", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-motion-template-"));
  try {
    const catalog = JSON.parse(await readFile(CATALOG_PATH, "utf8"));
    const template = catalog.templates[0];
    const assetId = "media-01234567-89ab-4cde-8123-456789abcdef";
    const mediaRoot = path.join(root, "motion-media");
    await mkdir(mediaRoot, { recursive: true });
    const bytes = Buffer.from("verified test fixture media");
    const projectIdHash = createHash("sha256").update("motion-test-project").digest("hex").slice(0, 32);
    await writeFile(path.join(mediaRoot, `${assetId}.bin`), bytes);
    await writeFile(path.join(mediaRoot, `${assetId}.json`), JSON.stringify({
      assetId, projectIdHash, fileName: "scene.png", mimeType: "image/png", width: 1920, height: 1080,
      sha256: createHash("sha256").update(bytes).digest("hex"), sizeBytes: bytes.length,
    }));
    const draft = {
      version: catalog.template_version,
      templateId: template.id,
      title: "Essai Motion",
      durationSeconds: 5,
      format: "9:16",
      imageMode: "provided-images",
      backgroundMode: "image-series",
      backgroundVideoAssetId: "",
      backgroundVideoName: "",
      backgroundVideoDurationSeconds: 0,
      showSubtitles: true,
      subtitle: "",
      accent: "#FFFFFF",
      background: "#101820",
      slots: [{ id: `${template.id}-slot-001`, index: 1, role: template.imageRoles[0], caption: "Plan", mediaId: assetId, mediaName: "scene.png", width: 1920, height: 1080, aspectRatio: 16 / 9, cropMode: "cover" }],
      voiceAssetId: "",
      voiceName: "",
      automationText: "",
      automationAnchor: "",
      automationVariant: 1,
      updatedAt: "unix-ms:0",
    };
    const normalized = normalizeRequest(requestFor(draft));
    const ready = await validateDraft(normalized, root);
    assert.equal(ready.template.id, template.id);
    assert.equal(ready.imageAssets.length, 1);

    const missing = structuredClone(draft);
    missing.slots[0].mediaId = "";
    await assert.rejects(validateDraft({ ...normalized, draft: missing }, root), /au moins une image/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
