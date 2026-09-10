import assert from "node:assert/strict";
import test from "node:test";
import { failureMessage } from "../app/features/production/failure-message.ts";

test("failureMessage conserve le message des erreurs sérialisées par Redux", () => {
  assert.equal(
    failureMessage({ name: "Error", message: "Le projet Studio est en conflit." }, "fallback"),
    "Le projet Studio est en conflit.",
  );
});

test("failureMessage lit un message imbriqué sans afficher [object Object]", () => {
  assert.equal(
    failureMessage({ payload: { data: { error: "CapCut est ouvert." } } }, "fallback"),
    "CapCut est ouvert.",
  );
});

test("failureMessage utilise le fallback si aucune information exploitable n’existe", () => {
  assert.equal(failureMessage({ status: 503 }, "Sauvegarde indisponible."), "Sauvegarde indisponible.");
});
