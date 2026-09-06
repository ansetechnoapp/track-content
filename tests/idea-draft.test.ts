import assert from "node:assert/strict";
import test from "node:test";
import {
  createIdeaDraft,
  DRAFT_FILE_LIMIT,
  ideaDraftToMarkdown,
  markdownToIdeaDraft,
  parseIdeaDraft,
  renderSafeMarkdown,
} from "../app/domain/idea-draft.ts";
import { parseImportedDrafts } from "../app/server/idea-draft-service.ts";

test("idea draft model keeps typed fields and local attachment metadata safe", () => {
  const draft = parseIdeaDraft({
    draftId: "draft-test",
    title: "Une idée",
    status: "pret_pour_angle",
    tags: ["maison", "maison", ""],
    customFields: [
      { id: "field-check", label: "Validé", type: "checkbox", value: true },
      { id: "field-list", label: "Suite", type: "checklist", value: [{ label: "Tester", done: false }] },
    ],
    attachments: [{ id: "attachment-test", name: "capture.png", mime: "image/png", size: 120, localKey: "local-key", createdAt: "2026-09-05" }],
  });
  assert.deepEqual(draft.tags, ["maison"]);
  assert.equal(draft.customFields[0].value, true);
  assert.equal(draft.attachments[0].size <= DRAFT_FILE_LIMIT, true);
  assert.equal(draft.status, "pret_pour_angle");
  assert.throws(() => parseIdeaDraft({ draftId: "draft-too-large", attachments: [{ id: "file", name: "x", size: DRAFT_FILE_LIMIT + 1 }] }), /25 Mo/);
});

test("idea draft markdown round-trips the visible title and body", () => {
  const draft = createIdeaDraft("video");
  const source = parseIdeaDraft({
    ...draft,
    title: "Titre exporté",
    description: "Résumé",
    bodyMarkdown: "## Une piste\n\n- Un détail",
    sources: [{ id: "source-1", title: "Référence", url: "https://example.com/ref", platform: "Web", role: "exemple", note: "Contexte" }],
    customFields: [{ id: "field-1", label: "Priorité", type: "select", value: "Haute", options: ["Haute", "Basse"], showOnCard: true }],
  });
  const markdown = ideaDraftToMarkdown(source);
  const imported = markdownToIdeaDraft(markdown);
  assert.equal(imported.title, source.title);
  assert.equal(imported.description, source.description);
  assert.match(imported.bodyMarkdown, /Une piste/);
  assert.equal(imported.sources[0]?.url, source.sources[0].url);
  assert.equal(imported.customFields[0]?.label, source.customFields[0].label);
});

test("grouped Markdown imports back as separate draft cards", () => {
  const first = ideaDraftToMarkdown({ ...createIdeaDraft("blank"), title: "Première", bodyMarkdown: "Texte A" });
  const second = ideaDraftToMarkdown({ ...createIdeaDraft("blank"), title: "Deuxième", bodyMarkdown: "Texte B" });
  const imported = parseImportedDrafts("md", `${first}\n\n---\n\n${second}`);
  assert.deepEqual(imported.map((draft) => draft.title), ["Première", "Deuxième"]);
});

test("safe markdown escapes raw tags and only keeps http links", () => {
  const rendered = renderSafeMarkdown("<script>alert(1)</script>\n\n[voir](javascript:alert(1))\n\n**fort**");
  assert.doesNotMatch(rendered, /<script>/);
  assert.doesNotMatch(rendered, /javascript:/);
  assert.match(rendered, /<strong>fort<\/strong>/);
});
