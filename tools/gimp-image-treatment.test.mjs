import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, symlink, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { loadManifest } from "./gimp-image-treatment.mjs";

const LOCAL_PROJECT_ID = "00000013";
const PROJECT_ID = "projet-f51d50ce-4c24-470f-b11e-9aeceff8e95f";

function tinyPng() {
  const bytes = Buffer.alloc(26);
  Buffer.from("89504e470d0a1a0a", "hex").copy(bytes, 0);
  bytes.write("IHDR", 12, "ascii");
  bytes.writeUInt32BE(1, 16);
  bytes.writeUInt32BE(1, 20);
  bytes[25] = 6;
  return bytes;
}

async function createFixture(t) {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-gimp-test-"));
  t.after(() => rm(root, { recursive: true, force: true }));

  const projectRoot = path.join(root, "project");
  const projectDirectory = path.join(projectRoot, LOCAL_PROJECT_ID);
  const production = path.join(projectDirectory, "production");
  const mediaRoot = path.join(root, "medias");
  const secondaryWorktreeRoot = path.join(root, "secondary-worktree");
  const images = path.join(mediaRoot, LOCAL_PROJECT_ID, "01_sources", "images");
  await Promise.all([
    mkdir(production, { recursive: true }),
    mkdir(images, { recursive: true }),
    mkdir(secondaryWorktreeRoot, { recursive: true }),
  ]);
  await Promise.all([
    writeFile(path.join(projectDirectory, "Info.md"), `Identifiant Studio : \`${PROJECT_ID}\`\n`),
    writeFile(path.join(projectDirectory, "plan.md"), "Plan de production de test.\n"),
    writeFile(path.join(production, "storyboard.md"), "Beat documentaire de test.\n"),
    writeFile(path.join(images, "frame-01.png"), tinyPng()),
  ]);

  const manifest = {
    format: "track-content-gimp-image-treatment",
    schemaVersion: 1,
    localProjectId: LOCAL_PROJECT_ID,
    projectId: PROJECT_ID,
    outputDirectory: "storyboard-pass-01",
    context: {
      documentsRead: ["Info.md", "plan.md", "production/storyboard.md"],
      summary: "La séquence montre une action de test et prépare le regard vers le prochain beat.",
      visualDirection: "Palette chaude et lumière douce.",
      styleContinuity: "La texture et les valeurs restent cohérentes avec les scènes voisines.",
    },
    assets: [{
      id: "frame-01",
      sceneId: "scene-01",
      source: "frame-01.png",
      assetClass: "illustration",
      storyFunction: "Introduire le premier beat de démonstration.",
      visualFocus: "Le sujet au centre de l’image.",
      protectedDetails: ["Le visage de la personne"],
      signature: {
        strategy: "preserve",
        name: "préserver la source",
        rationale: "L’image fonctionne déjà pour le beat et doit garder ses détails intacts.",
        effects: [],
      },
    }],
  };
  const manifestFile = path.join(production, "gimp-image-treatment-manifest.json");
  await writeFile(manifestFile, `${JSON.stringify(manifest, null, 2)}\n`);

  return {
    root,
    projectRoot,
    projectDirectory,
    production,
    mediaRoot,
    images,
    manifest,
    manifestFile,
    args: {
      localProjectId: LOCAL_PROJECT_ID,
      projectId: PROJECT_ID,
      manifestPath: path.relative(root, manifestFile),
    },
    options: {
      env: {
        TRACK_CONTENT_PROJECT_ROOT: projectRoot,
        TRACK_CONTENT_MEDIA_ROOT: mediaRoot,
      },
      cwd: secondaryWorktreeRoot,
      primaryWorktreeRoot: secondaryWorktreeRoot,
    },
  };
}

async function saveManifest(fixture) {
  await writeFile(fixture.manifestFile, `${JSON.stringify(fixture.manifest, null, 2)}\n`);
}

test("resolves GIMP sources and outputs into their canonical project and media roots", async (t) => {
  const fixture = await createFixture(t);
  const loaded = await loadManifest(fixture.args, fixture.options);

  assert.equal(loaded.projectRoot, fixture.projectDirectory);
  assert.equal(loaded.assets[0].sourceAbsolute, path.join(fixture.images, "frame-01.png"));
  assert.equal(loaded.assets[0].sourceRelative, `medias/${LOCAL_PROJECT_ID}/01_sources/images/frame-01.png`);
  assert.equal(loaded.outputAbsolute, path.join(fixture.mediaRoot, LOCAL_PROJECT_ID, "02_generations", "retouches_gimp", "storyboard-pass-01"));
  assert.equal(loaded.outputRelative, `medias/${LOCAL_PROJECT_ID}/02_generations/retouches_gimp/storyboard-pass-01`);
  assert.equal(loaded.reportAbsolute, path.join(fixture.production, "gimp-image-treatment", "storyboard-pass-01"));
  assert.equal(loaded.reportRelative, "production/gimp-image-treatment/storyboard-pass-01");
  assert.equal(loaded.contextDocumentFingerprints.length, 3);
  assert.ok(loaded.contextDocumentFingerprints.every((item) => /^[a-f0-9]{64}$/.test(item.sha256)));
});

test("rejects source paths that try to leave the shared image-source category", async (t) => {
  const fixture = await createFixture(t);
  fixture.manifest.assets[0].source = "../../../../project/00000013/Info.md";
  await saveManifest(fixture);

  await assert.rejects(loadManifest(fixture.args, fixture.options), /sortir de son dossier autorisé/);
});

test("rejects report and media destinations with path traversal or unsafe names", async (t) => {
  const fixture = await createFixture(t);
  fixture.manifest.outputDirectory = "../outside";
  await saveManifest(fixture);

  await assert.rejects(loadManifest(fixture.args, fixture.options), /nom de run simple/);
});

test("rejects a configured media root under public/", async (t) => {
  const fixture = await createFixture(t);
  const forbiddenMediaRoot = path.join(fixture.root, "public", "medias");
  await mkdir(path.join(forbiddenMediaRoot, LOCAL_PROJECT_ID, "01_sources", "images"), { recursive: true });
  fixture.options.env.TRACK_CONTENT_MEDIA_ROOT = forbiddenMediaRoot;

  await assert.rejects(loadManifest(fixture.args, fixture.options), /public\//);
});

test("rejects a relative TRACK_CONTENT_MEDIA_ROOT override", async (t) => {
  const fixture = await createFixture(t);
  fixture.options.env.TRACK_CONTENT_MEDIA_ROOT = ".\\medias";

  await assert.rejects(loadManifest(fixture.args, fixture.options), /chemin absolu/);
});

test("requires the manifest to stay under the canonical project's production directory", async (t) => {
  const fixture = await createFixture(t);
  fixture.args.manifestPath = `project/${LOCAL_PROJECT_ID}/Info.md`;

  await assert.rejects(loadManifest(fixture.args, fixture.options), /manifeste doit se trouver sous production/);
});

test("rejects a source symlink that crosses from medias into the project", async (t) => {
  const fixture = await createFixture(t);
  await writeFile(path.join(fixture.production, "frame-escape.png"), tinyPng());
  try {
    await symlink(fixture.production, path.join(fixture.images, "escape"), process.platform === "win32" ? "junction" : "dir");
  } catch (error) {
    if (["EPERM", "EACCES", "ENOSYS", "ENOTSUP"].includes(error?.code)) {
      t.skip(`Création de lien symbolique indisponible : ${error.code}`);
      return;
    }
    throw error;
  }
  fixture.manifest.assets[0].source = "escape/frame-escape.png";
  await saveManifest(fixture);

  await assert.rejects(loadManifest(fixture.args, fixture.options), /lien symbolique/);
});

test("rejects an output category symlink that crosses from medias into the project", async (t) => {
  const fixture = await createFixture(t);
  const mediaProjectDirectory = path.join(fixture.mediaRoot, LOCAL_PROJECT_ID);
  try {
    await symlink(fixture.production, path.join(mediaProjectDirectory, "02_generations"), process.platform === "win32" ? "junction" : "dir");
  } catch (error) {
    if (["EPERM", "EACCES", "ENOSYS", "ENOTSUP"].includes(error?.code)) {
      t.skip(`Création de lien symbolique indisponible : ${error.code}`);
      return;
    }
    throw error;
  }

  await assert.rejects(loadManifest(fixture.args, fixture.options), /lien symbolique/);
});

test("rejects a report directory symlink that crosses from project into medias", async (t) => {
  const fixture = await createFixture(t);
  try {
    await symlink(fixture.mediaRoot, path.join(fixture.production, "gimp-image-treatment"), process.platform === "win32" ? "junction" : "dir");
  } catch (error) {
    if (["EPERM", "EACCES", "ENOSYS", "ENOTSUP"].includes(error?.code)) {
      t.skip(`Création de lien symbolique indisponible : ${error.code}`);
      return;
    }
    throw error;
  }

  await assert.rejects(loadManifest(fixture.args, fixture.options), /lien symbolique/);
});

test("rejects a project identity that disagrees with Info.md", async (t) => {
  const fixture = await createFixture(t);
  await writeFile(path.join(fixture.projectDirectory, "Info.md"), "Identifiant Studio : `projet-00000000-0000-0000-0000-000000000000`\n");

  await assert.rejects(loadManifest(fixture.args, fixture.options), /Info\.md/);
});
