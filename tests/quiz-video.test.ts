import assert from "node:assert/strict";
import test from "node:test";
import {
  createQuizVideoDraft,
  getQuizVideoCountry,
  getQuizVideoTemplate,
  quizVideoManifest,
  quizVideoPrompt,
  QUIZ_VIDEO_COUNTRIES,
  QUIZ_VIDEO_DEFAULT_DURATION_SECONDS,
  QUIZ_VIDEO_KEYFRAMES,
  QUIZ_VIDEO_TEMPLATES,
  runQuizVideoPreflight,
  switchQuizVideoCountry,
} from "../app/domain/quiz-video.ts";
import {
  quizVideoReducer,
  quizVideoSnapshotChanged,
  quizVideoSnapshotHydrated,
  selectQuizVideoSnapshot,
} from "../app/store/quiz-slice.ts";

test("quiz video exposes three subject-specific animation variants and nine keyframes", () => {
  assert.equal(QUIZ_VIDEO_TEMPLATES.length, 3);
  assert.equal(new Set(QUIZ_VIDEO_TEMPLATES.map((template) => template.animationVariant)).size, 3);
  assert.equal(QUIZ_VIDEO_COUNTRIES.length, 3);
  assert.deepEqual(QUIZ_VIDEO_COUNTRIES.map((country) => country.flagPattern), ["ghana", "senegal", "nigeria"]);
  assert.equal(QUIZ_VIDEO_KEYFRAMES.length, 9);
  assert.equal(QUIZ_VIDEO_KEYFRAMES.at(-1)?.label, "Explication + CTA");
});

test("the demo quiz is export-ready and its manifest keeps the answer explicit", () => {
  const draft = createQuizVideoDraft();
  const template = getQuizVideoTemplate(draft.templateId);
  const preflight = runQuizVideoPreflight(draft);
  assert.equal(preflight.ready, true);
  const manifest = quizVideoManifest(draft);
  assert.equal(manifest.tool, "quiz-video");
  assert.equal(manifest.countryId, "ghana");
  assert.equal(manifest.flagPattern, "ghana");
  assert.equal(draft.durationSeconds, QUIZ_VIDEO_DEFAULT_DURATION_SECONDS);
  assert.equal(draft.durationSeconds, 9);
  assert.equal((manifest.options as Array<{ correct: boolean }>).filter((option) => option.correct).length, 1);
  assert.match(quizVideoPrompt(draft, template), /une seule question principale/i);
  assert.match(quizVideoPrompt(draft, template), /nom du pays écrit dans l’indice/i);
  assert.match(quizVideoPrompt(draft, template), /morphing/i);
});

test("changing the country replaces the flag identity and its default copy without changing the template", () => {
  const draft = createQuizVideoDraft("africa-flags-scanner");
  const switched = switchQuizVideoCountry(draft, "senegal");
  assert.equal(switched.templateId, "africa-flags-scanner");
  assert.equal(switched.countryId, "senegal");
  assert.equal(getQuizVideoCountry(switched.countryId).flagPattern, "senegal");
  assert.equal(switched.options[0], "Sénégal");
  assert.match(switched.explanation, /étoile verte/i);
  assert.match(quizVideoPrompt(switched, getQuizVideoTemplate(switched.templateId)), /Pays cible : « Sénégal »/i);
});

test("quiz draft persistence remains isolated by project", () => {
  let state = quizVideoReducer(undefined, quizVideoSnapshotHydrated({ projectId: "project-a" }));
  state = quizVideoReducer(state, quizVideoSnapshotHydrated({ projectId: "project-b" }));
  const changed = createQuizVideoDraft();
  changed.question = "Quelle est la capitale du Ghana ?";
  state = quizVideoReducer(state, quizVideoSnapshotChanged({ projectId: "project-a", snapshot: { version: 1, draft: changed } }));
  assert.equal(selectQuizVideoSnapshot({ quizVideo: state }, "project-a")?.draft.question, "Quelle est la capitale du Ghana ?");
  assert.notEqual(selectQuizVideoSnapshot({ quizVideo: state }, "project-b")?.draft.question, "Quelle est la capitale du Ghana ?");
});
