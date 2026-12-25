import assert from "node:assert/strict";
import { access, readdir, readFile } from "node:fs/promises";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import test from "node:test";

const execFileAsync = promisify(execFile);

async function source(file) {
  if (file === "tools/agent-script-registry.mjs") {
    const dir = new URL("../tools/registry/", import.meta.url);
    const parts = [
      await readFile(new URL(`../${file}`, import.meta.url), "utf8"),
      ...(await Promise.all((await readdir(dir)).filter((f) => f.endsWith(".mjs") || f.endsWith(".json")).map((f) => readFile(new URL(f, dir), "utf8")))),
    ];
    return parts.join("\n");
  }
  return readFile(new URL(`../${file}`, import.meta.url), "utf8");
}

function section(markdown, heading) {
  const start = markdown.indexOf(heading);
  if (start < 0) return "";
  const end = markdown.indexOf("\n## ", start + heading.length);
  return markdown.slice(start, end < 0 ? undefined : end);
}

test("la normalisation du type est une commande du registre des agents", async () => {
  const { stdout } = await execFileAsync(process.execPath, [
    "tools/agent-script-manager.mjs",
    "plan",
    "project.type-reconcile",
    "--input",
    "localProjectId=00000003",
    "--input",
    "contentType=Tutoriel",
  ], { windowsHide: true });
  const plan = JSON.parse(stdout);
  assert.equal(plan.id, "project.type-reconcile");
  assert.equal(plan.risk, "write");
  assert.deepEqual(plan.resolvedInputs, { localProjectId: "00000003", contentType: "Tutoriel" });
  assert.match(plan.commandPreview, /project-content-type-reconcile\.mjs apply --folder <localProjectId> --type <contentType>/);
  await access(new URL("../tools/project-content-type-reconcile.mjs", import.meta.url));
});

test("le gestionnaire calcule le type comme une vue et contrôle sa dérive", async () => {
  const [manager, registry, packageJson] = await Promise.all([
    source("tools/project-dossier-manager.mjs"),
    source("tools/agent-script-registry.mjs"),
    source("package.json"),
  ]);
  assert.match(manager, /contentType: value\("Type de contenu"\)/);
  assert.match(manager, /function typeDirectoryRows/);
  assert.match(manager, /## Répertoire par type/);
  assert.match(manager, /le type de contenu diffère entre Info\.md/);
  assert.match(manager, /Type de contenu \| `projectId` Studio/);
  assert.match(registry, /"?id"?:\s*"project\.type-reconcile"/);
  assert.match(packageJson, /"project:type-reconcile": "node tools\/project-content-type-reconcile\.mjs"/);
});

test("la vue d'Index.md est contrôlée par l'audit et se régénère par commande", async () => {
  const [manager, indexText, registry] = await Promise.all([
    source("tools/project-dossier-manager.mjs"),
    source("project/Index.md"),
    source("tools/agent-script-registry.mjs"),
  ]);
  // Une vue obsolète doit bloquer l'audit sans empêcher create de la réparer.
  assert.match(manager, /const VIEW_STALE_PREFIX = "Index\.md : les vues générées ";/);
  assert.match(manager, /if \(stripRegistreDate\(expectedIndex\) !== stripRegistreDate\(index\.text\)\)/);
  assert.match(manager, /\|\| isViewStaleError\(error\)/);
  assert.match(manager, /async function refreshIndex\(\)/);
  assert.match(manager, /options\.command === "index"\) return withResourceLease\(PROJECT_INDEX_WRITE_RESOURCES, refreshIndex\)/);
  assert.match(registry, /"?id"?:\s*"project\.dossier-index"/);
  // La prose qui vit dans une zone générée doit venir du générateur, sinon la
  // prochaine régénération la détruit et l'audit crie faux.
  const intro = "Vue générée à partir de la colonne « Type de contenu » ci-dessus; elle n’implique aucun déplacement de dossier.";
  assert.ok(manager.includes(`"${intro}\\n\\n| Type de contenu`), "La phrase d’introduction du répertoire doit être émise par updateIndex.");
  assert.ok(section(indexText, "## Répertoire par type").startsWith(`## Répertoire par type\n\n${intro}`), "project/Index.md doit porter exactement la phrase générée.");
});

test("le registre reste plat : aucun dossier de type et une vue cohérente", async () => {
  const [indexText, entries] = await Promise.all([
    source("project/Index.md"),
    readdir(new URL("../project", import.meta.url), { withFileTypes: true }),
  ]);
  for (const entry of entries.filter((candidate) => candidate.isDirectory())) {
    assert.match(entry.name, /^\d{8,}$|^espace-editorial$/, `Le dossier « ${entry.name} » n'a rien à faire à la racine du registre; les types ne créent pas de dossiers.`);
  }

  const folders = section(indexText, "## Dossiers locaux").match(/\[(\d{8,})\]\(\.\/\1\/Info\.md\)/g) || [];
  const directory = section(indexText, "## Répertoire par type");
  assert.ok(folders.length, "La table des dossiers locaux doit référencer chaque dossier.");
  for (const reference of folders) assert.ok(directory.includes(reference), `${reference} doit aussi apparaître dans le répertoire par type.`);
});

test("le service et l'interface exposent le type sans déplacer les dossiers", async () => {
  const [server, panel] = await Promise.all([
    source("tools/project-dossier-server.mjs"),
    source("app/components/project-dossier-panel.tsx"),
  ]);
  assert.match(server, /contentType: dossierType\(info\)/);
  assert.match(server, /contentType: dossierType\(files\["Info\.md"\]\)/);
  assert.match(panel, /function groupByType/);
  assert.match(panel, /UNCLASSIFIED_TYPE_LABEL/);
  assert.match(panel, /Par type/);
  // Le type n'est jamais utilisé pour construire un chemin de dossier.
  assert.doesNotMatch(server, /path\.resolve\(PROJECT_ROOT, [^\n]*contentType/);
  assert.doesNotMatch(panel, /fetch\([^\n]*\$\{[^\n]*contentType/);
});
