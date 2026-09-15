import test from "node:test";
import assert from "node:assert/strict";
import { COMPILATION_TEMPLATES, clampCompilationTemplate } from "../app/domain/compilation.ts";

test("les modèles de compilation sont distincts et directement réutilisables", () => {
  assert.equal(COMPILATION_TEMPLATES.length, 3);
  assert.equal(new Set(COMPILATION_TEMPLATES.map((template) => template.id)).size, 3);
  assert.equal(new Set(COMPILATION_TEMPLATES.map((template) => template.rhythm)).size, 3);
  assert.equal(COMPILATION_TEMPLATES.every((template) => template.clipSeconds >= 0.6 && template.clipSeconds <= 4), true);
});

test("un modèle sauvegardé reste simple, borné et sérialisable", () => {
  const template = clampCompilationTemplate({
    version: 1,
    id: "my-compilation",
    name: "  Mon modèle  ",
    kind: "custom",
    clipSeconds: 99,
    rhythm: "build",
    transition: "flash",
  });
  assert.equal(template.name, "Mon modèle");
  assert.equal(template.clipSeconds, 4);
  assert.equal(template.rhythm, "build");
  assert.equal(template.transition, "flash");
  assert.doesNotThrow(() => JSON.stringify(template));
});
