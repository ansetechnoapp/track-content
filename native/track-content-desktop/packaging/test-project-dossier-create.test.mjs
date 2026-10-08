import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";

const packageRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT || "";
const packageRunnerPath = path.join(packageRoot, "tools", "project-dossier-desktop-runner.mjs");

test("packaged runner refuses direct project/ creation without mutating the Dossier registry or CapCut draft", {
  skip: !packageRoot || !process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE || !process.env.LOCALAPPDATA,
}, async () => {
  const localAppData = process.env.LOCALAPPDATA;
  const dataRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || path.join(localAppData, "TrackContent", "Desktop");
  const dossierRoot = path.join(dataRoot, "project-dossiers");
  const indexPath = path.join(dossierRoot, "_registry", "Index.md");
  await mkdir(path.dirname(indexPath), { recursive: true });
  await writeFile(indexPath, "# Index importé\n\n- Dernier identifiant attribué : `00000000`\n", { encoding: "utf8", flag: "wx" })
    .catch((error) => { if (error.code !== "EEXIST") throw error; });

  const title = "Création native Desktop smoke";
  const draftId = "PACKAGE-CREATE-SMOKE-DRAFT";
  const capcutRoot = path.join(localAppData, "CapCut", "User Data", "Projects", "com.lveditor.draft");
  const draftPath = path.join(capcutRoot, "project-create-smoke");
  await mkdir(draftPath, { recursive: true });
  await writeFile(path.join(draftPath, "draft_meta_info.json"), JSON.stringify({ draft_id: draftId, draft_name: title }), "utf8");
  await writeFile(path.join(draftPath, "draft_content.json"), JSON.stringify({ id: draftId, name: title, version: 360000, fps: 30, tracks: [], materials: { videos: [] } }), "utf8");

  const [{ withResourceLease, resourceLeaseEnvironment }, runner] = await Promise.all([
    import(pathToFileURL(path.join(packageRoot, "tools", "resource-scheduler.mjs")).href),
    import(pathToFileURL(packageRunnerPath).href),
  ]);
  const resources = { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write", "project-write", "project-dossier-index"] };
  const envNames = [
    "TRACK_AGENT_DESKTOP_APPROVAL_ID", "TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID", "TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID",
    "TRACK_AGENT_SCRIPT_ID", "TRACK_AGENT_SCRIPT_PROJECT_ID", "TRACK_AGENT_SCRIPT_RUN_ID", "TRACK_CONTENT_RESOURCE_LEASE",
    "TRACK_CONTENT_DESKTOP_EXECUTABLE",
  ];
  const previous = new Map(envNames.map((name) => [name, process.env[name]]));
  process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE = path.join(packageRoot, "native", "track-content-desktop", "track-content-desktop.exe");
  process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = "desktop.project-dossier-create";
  process.env.TRACK_AGENT_SCRIPT_ID = "desktop.project-dossier-create";
  process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID = "desktop-global";
  process.env.TRACK_AGENT_SCRIPT_PROJECT_ID = "desktop-global";

  const indexBefore = await readFile(indexPath, "utf8");
  const draftContentPath = path.join(draftPath, "draft_content.json");
  const draftMetaPath = path.join(draftPath, "draft_meta_info.json");
  const draftContentBefore = await readFile(draftContentPath, "utf8");
  const draftMetaBefore = await readFile(draftMetaPath, "utf8");
  try {
    await withResourceLease(resources, async () => {
      Object.assign(process.env, resourceLeaseEnvironment());
      process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID = "package-create-approval-1";
      process.env.TRACK_AGENT_SCRIPT_RUN_ID = "package-create-run-1";
      await assert.rejects(
        runner.createNativeProjectDossier({ title, metadata: { subject: "Sujet fourni par le test isolé" } }),
        /projects preview-create <title>/,
      );
    });
    assert.equal(await readFile(indexPath, "utf8"), indexBefore, "l’Index Dossiers ne doit pas changer");
    await assert.rejects(readFile(path.join(dossierRoot, "00000001", "Info.md"), "utf8"), { code: "ENOENT" });
    assert.equal(await readFile(draftContentPath, "utf8"), draftContentBefore, "le brouillon CapCut ne doit pas changer");
    assert.equal(await readFile(draftMetaPath, "utf8"), draftMetaBefore, "les métadonnées CapCut ne doivent pas changer");
  } finally {
    for (const name of envNames) {
      const value = previous.get(name);
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  }
});
