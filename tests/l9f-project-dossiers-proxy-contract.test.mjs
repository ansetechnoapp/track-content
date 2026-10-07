import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { projectDossierMatchesOwnerProject, readProjectDossierIdentity } from "../app/server/project-dossier-identity.ts";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (file) => readFile(path.join(root, file), "utf8");

function projectFixture(overrides = {}) {
  return {
    projectId: "studio-a",
    title: "Projet A",
    capcutDrafts: [{ draftId: "draft-a", label: "Projet A" }],
    ...overrides,
  };
}

test("l’identité d’un dossier est extraite des lignes canoniques Info.md", () => {
  const identity = readProjectDossierIdentity([
    "- Identifiant Studio (`projectId`) : `studio-a`",
    "- Identifiant CapCut (`draftId`) : `draft-a`",
  ].join("\n"));
  assert.deepEqual(identity, { projectId: "studio-a", draftId: "draft-a" });
  assert.equal(readProjectDossierIdentity("- Titre exact du projet : `Projet A`"), null);
});

test("la portée du dossier exige le projet propriétaire et le draft associé", () => {
  assert.equal(projectDossierMatchesOwnerProject({ projectId: "studio-a", draftId: "draft-a" }, projectFixture()), true);
  assert.equal(projectDossierMatchesOwnerProject({ projectId: "studio-b", draftId: "draft-a" }, projectFixture()), false);
  assert.equal(projectDossierMatchesOwnerProject({ projectId: "studio-a", draftId: "draft-b" }, projectFixture()), false);
  assert.equal(projectDossierMatchesOwnerProject({ projectId: "studio-a", draftId: "" }, projectFixture()), true);
  assert.equal(projectDossierMatchesOwnerProject({ projectId: "studio-a", draftId: "draft-a" }, null), false);
});

test("la route Dossiers authentifie, filtre par owner, borne l’écriture et garde le reçu de conflit", async () => {
  const route = await read("app/api/project-dossiers/[[...segments]]/route.ts");
  const service = await read("tools/project-dossier-server.mjs");
  const panel = await read("app/components/project-dossier-panel.tsx");

  assert.match(panel, /PROJECT_DOSSIER_API = "\/api\/project-dossiers"/);
  assert.doesNotMatch(panel, /http:\/\/127\.0\.0\.1:8790/);
  assert.match(route, /await requireRequestUser\(\)/);
  assert.match(route, /listContentProductionProjects\(user\.userId, \{ includeArchived: true \}\)/);
  assert.match(route, /Le service Dossiers doit exposer les identifiants Studio et CapCut/);
  assert.match(route, /projectDossierMatchesOwnerProject/);
  assert.match(route, /assertDossierWriteOrigin\(request\)/);
  assert.match(route, /if \(!origin \|\| origin !== new URL\(request\.url\)\.origin\)/);
  assert.match(route, /MAX_DOSSIER_REQUEST_BYTES = 104_096/);
  assert.match(route, /Origin: new URL\(request\.url\)\.origin/);
  assert.match(route, /method: "PUT"/);
  assert.match(service, /projectId: info\.match\(\/\^- Identifiant Studio/);
  assert.match(service, /draftId: info\.match\(\/\^- Identifiant CapCut/);
});
