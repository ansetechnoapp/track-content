import assert from "node:assert/strict";
import { mkdtemp, rm, stat } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { makePreflight, normalizeRequest, outputEstimate } from "../tools/dynamic-text-render-runner.mjs";
import { resolveRemotionBrowserOptions } from "../tools/remotion-runtime.mjs";

function request() {
  return {
    schema_version: 1,
    request_id: "f9ebc0d4-4b7c-4ed9-95fc-345c814ff4b8",
    project_id: "project-demo-1",
    quality: "preview",
    draft: {
      version: 1,
      templateId: "clean-captions",
      title: "Titre de test",
      text: "Bonjour monde",
      durationSeconds: 3,
      cues: [
        { id: "cue-0001", text: "Bonjour", startUs: 0, durationUs: 1_500_000, role: "important", emphasis: true },
        { id: "cue-0002", text: "monde", startUs: 1_500_000, durationUs: 1_500_000, role: "cta", emphasis: true },
      ],
      showProgress: true,
      accentColor: "#c9f467",
      backgroundColor: "#111827",
      updatedAt: "2026-09-30T12:00:00.000Z",
    },
    template: {
      id: "clean-captions",
      version: 1,
      name: "Sous-titre propre",
      description: "Lecture stable.",
      useCase: "Voix off.",
      safeZone: "lower",
      maxLines: 2,
      fontSize: 54,
      fontWeight: 700,
      letterSpacing: 0,
      primaryColor: "#ffffff",
      accentColor: "#c9f467",
      backgroundColor: "#111827",
      enterEffect: "fade-up",
      activeEffect: "highlight-word",
      capcutEditable: true,
      tags: ["sous-titre"],
    },
  };
}

test("le renderer accepte une demande native v1 exacte et lie son projet approuvé", () => {
  const value = request();
  assert.equal(normalizeRequest(value, "project-demo-1"), value);
  assert.throws(() => normalizeRequest(value, "other-project"), /project_id ne correspond pas/);
});

test("le renderer refuse les champs inconnus et les cues hors durée", () => {
  const extra = request();
  extra.shell = "refusé";
  assert.throws(() => normalizeRequest(extra), /champ inconnu/);

  const outOfRange = request();
  outOfRange.draft.cues[1].durationUs += 1;
  assert.throws(() => normalizeRequest(outOfRange), /cue 2/);
});

test("le budget disque reste une estimation conservatrice par qualité et durée", () => {
  assert.equal(outputEstimate("preview", 3), 1026);
  assert.ok(outputEstimate("final", 30) > outputEstimate("preview", 30));
});

test("le renderer natif utilise Chromium embarqué et échoue fermé si son chemin manque", () => {
  const browserExecutable = "C:\\Track Content Desktop\\runtime\\hyperframes\\chrome\\chrome-headless-shell.exe";
  assert.deepEqual(resolveRemotionBrowserOptions({ TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH: browserExecutable }), {
    browserExecutable,
    chromeMode: "headless-shell",
  });
  assert.throws(() => resolveRemotionBrowserOptions({ TRACK_CONTENT_DESKTOP_RUNTIME_DIR: "C:\\Track Content Desktop\\runtime" }), /Runtime Desktop incomplet.*absent/);
  assert.deepEqual(resolveRemotionBrowserOptions({}), {});
});

test("le vrai précontrôle vérifie le runtime sans créer le dossier du rendu", async () => {
  const dataRoot = await mkdtemp(path.join(os.tmpdir(), "track-content-dynamic-text-preflight-"));
  try {
    const receipt = await makePreflight(request(), dataRoot);
    assert.equal(receipt.ready, true);
    assert.equal(receipt.format, "track-content-dynamic-text-preflight-v1");
    assert.equal(receipt.capabilities.packages["@remotion/renderer"], "4.0.524");
    await assert.rejects(stat(receipt.outputDir), { code: "ENOENT" });
  } finally {
    await rm(dataRoot, { recursive: true, force: true });
  }
});
