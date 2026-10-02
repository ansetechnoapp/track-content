import assert from "node:assert/strict";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";

const packageRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT || "";
const packageRunnerPath = path.join(packageRoot, "tools", "project-dossier-desktop-runner.mjs");

test("packaged runner creates and resumes a linked project from an isolated CapCut fixture", {
  skip: !packageRoot || !process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE || !process.env.LOCALAPPDATA,
}, async () => {
  const localAppData = process.env.LOCALAPPDATA;
  const dataRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || path.join(localAppData, "TrackContent", "Desktop");
  const dossierRoot = path.join(localAppData, "TrackContent", "Desktop", "project-dossiers");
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

  const [{ withResourceLease, resourceLeaseEnvironment }, { runLocalCommand }, runner] = await Promise.all([
    import(pathToFileURL(path.join(packageRoot, "tools", "resource-scheduler.mjs")).href),
    import(pathToFileURL(path.join(packageRoot, "tools", "local-process.mjs")).href),
    import(pathToFileURL(packageRunnerPath).href),
  ]);
  const projectId = runner.projectIdForTitle(title);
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

  const messages = [];
  const originalLog = console.log;
  try {
    await withResourceLease(resources, async () => {
      Object.assign(process.env, resourceLeaseEnvironment());
      const runAction = async (runNumber) => {
        process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID = `package-create-approval-${runNumber}`;
        process.env.TRACK_AGENT_SCRIPT_RUN_ID = `package-create-run-${runNumber}`;
        console.log = (...values) => messages.push(values.join(" "));
        try { await runner.createNativeProjectDossier({ title, metadata: { subject: "Sujet fourni par le test isolé" } }); }
        finally { console.log = originalLog; }
        return JSON.parse(messages.at(-1));
      };

      const created = await runAction(1);
      assert.equal(created.format, "track-content-project-create-result-v1");
      assert.equal(created.project.project_id, projectId);
      assert.equal(created.project.draft_id, draftId);
      const folderId = created.folder.folder_id;
      assert.equal(folderId, "00000001");

      const folder = path.join(dossierRoot, folderId);
      const info = await readFile(path.join(folder, "Info.md"), "utf8");
      assert.match(info, new RegExp(projectId));
      assert.match(info, new RegExp(draftId));
      for (const document of ["Info.md", "plan.md", "Prompts.md", "users.md"]) {
        assert.ok((await readFile(path.join(folder, document), "utf8")) !== undefined, `${document} doit être créé`);
      }
      const index = await readFile(path.join(dossierRoot, "Index.md"), "utf8");
      assert.match(index, /Dernier identifiant attribué : `00000001`/);

      const operationsResult = await runLocalCommand(process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE, ["operations", projectId], {
        cwd: packageRoot,
        resources,
      });
      assert.equal(operationsResult.code, 0, operationsResult.stderr);
      const operations = JSON.parse(operationsResult.stdout).operations;
      assert.ok(operations.some((operation) => operation.operation_id === `project-create-${projectId}` && operation.status === "completed"));
      assert.ok(operations.some((operation) => operation.operation_id === `project-create-folder-${projectId}` && operation.status === "completed"));

      const resumed = await runAction(2);
      assert.equal(resumed.status, "already-complete");
      assert.equal(resumed.folder_id, folderId);
      assert.equal((await readFile(path.join(folder, "Info.md"), "utf8")), info, "la reprise ne remplace pas le dossier existant");
    });
  } finally {
    console.log = originalLog;
    for (const name of envNames) {
      const value = previous.get(name);
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  }
});
