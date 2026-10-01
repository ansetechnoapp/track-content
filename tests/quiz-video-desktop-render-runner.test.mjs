import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { parseArgs, preflightDesktopQuiz, readDesktopDraftJson, resolveDesktopDataRoot, validateRequest } from "../tools/quiz-video-desktop-render-runner.mjs";

const draft = {
  version: 1,
  templateId: "africa-flags-mosaic",
  countryId: "ghana",
  title: "Quiz Ghana",
  hook: "Tu reconnais ce drapeau ?",
  question: "Quel pays correspond à ce drapeau ?",
  options: ["Ghana", "Éthiopie", "Sénégal"],
  correctIndex: 0,
  explanation: "Le Ghana possède une étoile noire sur la bande jaune.",
  durationSeconds: 9,
  updatedAt: "2026-09-30T00:00:00Z",
};
const template = {
  id: "africa-flags-mosaic",
  version: 1,
  subject: "africa-flags",
  subjectLabel: "DRAPEAUX D’AFRIQUE",
  name: "Mosaïque éclat",
  description: "Construction par tuiles.",
  animationVariant: "mosaic-pop",
  backgroundColor: "#12182d",
  accentColor: "#f8c84e",
  secondaryColor: "#ee5b4d",
  tags: ["drapeaux", "Afrique"],
};
const request = (overrides = {}) => JSON.stringify({
  schemaVersion: 1,
  projectId: "project-1",
  draft,
  template,
  ...overrides,
});

test("parses only the declared quality and the versioned quiz payload", () => {
  const parsed = parseArgs(["--project-id", "project-1", "--quality", "preview", "--draft-json", request()]);
  assert.equal(parsed.quality, "preview");
  assert.equal(validateRequest(parsed.draftJson, parsed.projectId).draft.options.length, 3);
  assert.equal(parseArgs(["--preflight-only", "--project-id", "project-1", "--quality", "final", "--draft-json", request()]).preflightOnly, true);
  assert.equal(parseArgs(["--preflight-only", "--", "--project-id", "project-1", "--quality", "preview", "--draft-json-file", "quiz.json"]).draftJsonFile, "quiz.json");
});

test("rejects shell-like unknown switches, mismatched project ids and unknown payload fields", () => {
  assert.throws(() => parseArgs(["--project-id", "project-1", "--quality", "preview", "--shell", "echo hi"]), /Option refusée/);
  assert.throws(() => validateRequest(request(), "different-project"), /projectId ne correspond/);
  assert.throws(() => validateRequest(request({ unexpected: true }), "project-1"), /champs inconnus ou manquants/);
  assert.throws(() => validateRequest(request({ draft: { ...draft, version: 2 } }), "project-1"), /version du brouillon/);
  assert.throws(() => validateRequest(request({ template: { ...template, animationVariant: "score-punch" } }), "project-1"), /template ne respecte pas/);
});

test("refuses incomplete quiz data and unknown country or template ids", () => {
  const incomplete = { ...draft, options: ["Ghana", "Éthiopie"] };
  assert.throws(() => validateRequest(request({ draft: incomplete }), "project-1"), /exactement trois réponses/);
  assert.throws(() => validateRequest(request({ draft: { ...draft, countryId: "unknown" } }), "project-1"), /pays cible.*inconnu/i);
  assert.throws(() => validateRequest(request({ draft: { ...draft, templateId: "unknown" } }), "project-1"), /template.*inconnu/i);
});

test("preflight rejects an invalid draft before checking render dependencies", async () => {
  const result = await preflightDesktopQuiz({ projectId: "project-1", quality: "preview", draftJson: "{}" });
  assert.equal(result.ready, false);
  assert.equal(result.checks[0].id, "quiz");
  assert.match(result.blockers[0], /champs inconnus ou manquants/);
});

test("Desktop output stays aligned with SQLite and rejects a mismatched data-root override", () => {
  const localAppData = "C:\\Users\\Test\\AppData\\Local";
  const expected = "C:\\Users\\Test\\AppData\\Local\\TrackContent\\Desktop";
  assert.deepEqual(resolveDesktopDataRoot({ LOCALAPPDATA: localAppData }), { path: expected, ready: true, reason: expected });
  assert.equal(resolveDesktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: expected }).ready, true);
  assert.equal(resolveDesktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Temp\\Other" }).ready, false);
  assert.equal(resolveDesktopDataRoot({}).ready, false);
});

test("CLI reads a renderer request only from the Desktop agent-inputs folder", async () => {
  const temporaryRoot = await mkdtemp(path.join(os.tmpdir(), "track-quiz-preflight-"));
  const inputRoot = path.join(temporaryRoot, "agent-inputs");
  await mkdir(inputRoot);
  const requestPath = path.join(inputRoot, "quiz.json");
  await writeFile(requestPath, `\uFEFF${request()}`, "utf8");
  try {
    assert.equal(await readDesktopDraftJson(requestPath, temporaryRoot), request());
    await assert.rejects(readDesktopDraftJson(path.join(temporaryRoot, "outside.json"), temporaryRoot));
  } finally {
    await rm(temporaryRoot, { recursive: true, force: true });
  }
});
