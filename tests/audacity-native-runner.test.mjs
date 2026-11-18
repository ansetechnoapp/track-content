import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { spawn, spawnSync } from "node:child_process";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { getAudacityLinkAt, parseAudacityArgs, persistAudacityLinkAt, persistAudacityWatcherStateAt, verifyAudacityCapcutTargetAt, verifyDesktopProjectAt } from "../tools/audacity-native-runner.mjs";
import { buildAgentScriptCommandPlan, getAgentScript, validateAgentScriptInputs } from "../tools/agent-script-registry.mjs";

async function withDesktopDatabase(callback) {
  const dataDir = await mkdtemp(path.join(tmpdir(), "track-content-audacity-desktop-"));
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
  database.exec(`
    CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL, current_revision INTEGER NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links (project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL UNIQUE, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
    CREATE TABLE audacity_links (
      project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL, project_title TEXT NOT NULL, project_path TEXT NOT NULL,
      path_key TEXT NOT NULL UNIQUE, fingerprint TEXT NOT NULL, app_version TEXT NOT NULL,
      selected_track_id TEXT NOT NULL, selected_track_name TEXT NOT NULL, watcher_enabled INTEGER NOT NULL DEFAULT 0,
      linked_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL
    );
    CREATE TABLE operations (
      operation_id TEXT PRIMARY KEY, project_id TEXT NOT NULL, draft_id TEXT, tool_id TEXT NOT NULL, status TEXT NOT NULL,
      settings_json TEXT NOT NULL, inputs_json TEXT NOT NULL, outputs_json TEXT NOT NULL, error TEXT,
      created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, completed_at_ms INTEGER, duration_ms INTEGER
    );
    INSERT INTO projects VALUES ('project-a', 'Projet A', 3, NULL), ('project-b', 'Projet A', 1, NULL), ('project-archived', 'Archive', 1, 1);
    INSERT INTO capcut_links VALUES ('project-a', 'draft-a', 'Projet A', 'Projet A'), ('project-b', 'draft-b', 'Projet A', 'Projet A');
  `);
  database.close();
  try { await callback(dataDir); }
  finally { await rm(dataDir, { recursive: true, force: true }); }
}

test("Audacity runner accepts only registered actions and explicit project files", () => {
  const context = parseAudacityArgs(["--action", "info", "--project-id", "project-a", "--project-title", "Projet A", "--project-path", "C:/Audio/Projet A.aup3", "--app-version", "4.x"]);
  assert.deepEqual(context, {
    action: "info", projectId: "project-a", projectTitle: "Projet A", projectPath: "C:/Audio/Projet A.aup3", appVersion: "4.x", fingerprint: "",
    trackId: "", trackName: "", replaceExisting: "false", expectedCurrentFingerprint: "",
    runId: "", variantProfile: "", audioApproved: "false", transcriptionApproved: "false", draftId: "",
  });
  assert.throws(() => parseAudacityArgs(["--action", "write", "--project-id", "project-a", "--project-title", "Projet A"]), /Action Audacity attendue/);
  assert.throws(() => parseAudacityArgs(["--action", "health", "--project-id", "project-a", "--project-title", "Projet A", "--shell", "node"]), /Argument Audacity inconnu/);
  assert.throws(() => parseAudacityArgs(["--action", "projects", "--project-id", "project-a", "--project-title", "Projet A", "--fingerprint", "a".repeat(64)]), /paramètres de fichier/);
  assert.deepEqual(parseAudacityArgs([
    "--action", "preflight", "--project-id", "project-a", "--project-title", "Projet A",
    "--project-path", "C:/Audio/Projet A.aup3", "--app-version", "4.x", "--fingerprint", "a".repeat(64),
  ]).fingerprint, "a".repeat(64));
  assert.throws(() => parseAudacityArgs(["--action", "info", "--project-id", "project-a", "--project-title", "Projet A"]), /chemin du projet/);
  assert.throws(() => parseAudacityArgs(["--action", "info", "--project-id", "project-a", "--project-title", "Projet A", "--project-path", "C:/Audio/Projet A.aup3", "--app-version", "5.x"]), /3\.7\.x ou 4\.x/);
  assert.throws(() => parseAudacityArgs(["--action", "info", "--project-id", "project-a", "--project-title", "Projet A", "--project-path", "C:/Audio/Projet A.aup3"]), /version Audacity est requise/);
  assert.deepEqual(parseAudacityArgs([
    "--action", "link-save", "--project-id", "project-a", "--project-title", "Projet A",
    "--project-path", "C:/Audio/Projet A.aup3", "--app-version", "4.x", "--track-id", "track-1",
    "--track-name", "Voix", "--replace-existing", "false",
  ]).trackName, "Voix");
  assert.throws(() => parseAudacityArgs([
    "--action", "link-save", "--project-id", "project-a", "--project-title", "Projet A",
    "--project-path", "C:/Audio/Projet A.aup3", "--app-version", "4.x",
  ]), /track-id et un track-name/u);
  assert.throws(() => parseAudacityArgs([
    "--action", "link-status", "--project-id", "project-a", "--project-title", "Projet A", "--project-path", "C:/Audio/Projet A.aup3",
  ]), /paramètres de fichier/u);
  assert.equal(parseAudacityArgs(["--action", "watch-status", "--project-id", "project-a", "--project-title", "Projet A"]).action, "watch-status");
  assert.throws(() => parseAudacityArgs(["--action", "watch-start", "--project-id", "project-a", "--project-title", "Projet A", "--track-name", "Voix"]), /paramètres de liaison/u);
  const files = parseAudacityArgs(["--action", "run-files", "--project-id", "project-a", "--project-title", "Projet A", "--run-id", "run-1"]);
  assert.equal(files.runId, "run-1");
  const approval = parseAudacityArgs([
    "--action", "run-approve", "--project-id", "project-a", "--project-title", "Projet A", "--run-id", "run-1",
    "--variant-profile", "claire", "--audio-approved", "true", "--transcription-approved", "false",
  ]);
  assert.equal(approval.variantProfile, "claire");
  assert.equal(approval.audioApproved, "true");
  const apply = parseAudacityArgs([
    "--action", "capcut-preflight", "--project-id", "project-a", "--project-title", "Projet A", "--run-id", "run-1",
    "--variant-profile", "naturelle", "--draft-id", "draft-a",
  ]);
  assert.equal(apply.draftId, "draft-a");
  assert.throws(() => parseAudacityArgs(["--action", "run-files", "--project-id", "project-a", "--project-title", "Projet A"]), /--run-id est obligatoire/u);
  assert.throws(() => parseAudacityArgs([
    "--action", "run-approve", "--project-id", "project-a", "--project-title", "Projet A", "--run-id", "run-1",
    "--variant-profile", "inventee", "--audio-approved", "true",
  ]), /variante audio connue/u);
  assert.equal(parseAudacityArgs([
    "--action", "capcut-apply", "--project-id", "project-a", "--project-title", "Projet A", "--run-id", "run-1",
    "--variant-profile", "naturelle", "--draft-id", "draft-b",
  ]).draftId, "draft-b", "la correspondance au lien persisté doit être vérifiée contre la base Desktop au préflight");
});

test("confirmed Audacity link persists exact identity, one-to-one path and a SQLite operation idempotently", async () => {
  await withDesktopDatabase(async (dataDir) => {
    const projectPath = path.join(dataDir, "Projet A.aup3");
    const context = {
      projectId: "project-a", projectTitle: "Projet A", expectedRevision: 3,
      projectPath, appVersion: "4.x", trackId: "track-1", trackName: "Voix",
      replaceExisting: "false", expectedCurrentFingerprint: "",
    };
    const fingerprint = "b".repeat(64);
    const preflight = {
      projectPath, title: "Projet A", fingerprint, appVersion: "4.x",
      capabilities: { scriptPipeAvailable: true },
    };
    const projectInfo = {
      projectPath, title: "Projet A", fingerprint, appVersion: "4.x",
      tracks: [{ trackId: "track-1", name: "Voix" }],
    };
    const first = persistAudacityLinkAt(dataDir, context, preflight, projectInfo);
    assert.equal(first.saved, true);
    assert.equal(first.link.draftId, "draft-a");
    assert.equal(first.link.selectedTrackName, "Voix");
    assert.equal(first.link.watcherEnabled, false);
    assert.equal(getAudacityLinkAt(dataDir, "project-a", "Projet A").link.selectedTrackId, "track-1");

    const second = persistAudacityLinkAt(dataDir, context, preflight, projectInfo);
    assert.equal(second.saved, false);
    assert.equal(second.alreadyLinked, true);
    const database = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
    try {
      assert.equal(database.prepare("SELECT COUNT(*) AS count FROM operations WHERE tool_id='audio'").get().count, 1);
    } finally { database.close(); }

    assert.throws(() => persistAudacityLinkAt(dataDir, { ...context, projectId: "project-b", expectedRevision: 1 }, preflight, projectInfo), /déjà lié au projet Desktop/u);
    assert.throws(() => persistAudacityLinkAt(dataDir, context, preflight, { ...projectInfo, tracks: [{ trackId: "another", name: "Voix" }] }), /piste sélectionnée n’est pas unique/u);
    assert.throws(() => persistAudacityLinkAt(dataDir, { ...context, projectTitle: "Projet similaire" }, { ...preflight, title: "Projet similaire" }, { ...projectInfo, title: "Projet similaire" }), /exactement le même titre/u);

    const replacementPath = path.join(dataDir, "Projet A remplace.aup3");
    const replacementFingerprint = "c".repeat(64);
    const replacementPreflight = { ...preflight, projectPath: replacementPath, fingerprint: replacementFingerprint };
    const replacementInfo = { ...projectInfo, projectPath: replacementPath, fingerprint: replacementFingerprint };
    assert.throws(() => persistAudacityLinkAt(dataDir, { ...context, projectPath: replacementPath }, replacementPreflight, replacementInfo), /confirme explicitement Remplacer/u);
    const replaced = persistAudacityLinkAt(dataDir, {
      ...context, projectPath: replacementPath, replaceExisting: "true", expectedCurrentFingerprint: fingerprint,
    }, replacementPreflight, replacementInfo);
    assert.equal(replaced.saved, true);
    assert.equal(replaced.link.projectPath, replacementPath);
    assert.equal(replaced.link.fingerprint, replacementFingerprint);
    const afterReplacement = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
    try { assert.equal(afterReplacement.prepare("SELECT COUNT(*) AS count FROM operations WHERE tool_id='audio'").get().count, 2); }
    finally { afterReplacement.close(); }
  });
});

test("Audacity preflight is tied to a current Desktop project and exact title", async () => {
  await withDesktopDatabase(async (dataDir) => {
    assert.deepEqual(verifyDesktopProjectAt(dataDir, "project-a", "Projet A"), {
      projectId: "project-a", projectTitle: "Projet A", expectedRevision: 3,
    });
    assert.throws(() => verifyDesktopProjectAt(dataDir, "project-a", "Projet similaire"), /exactement/);
    assert.throws(() => verifyDesktopProjectAt(dataDir, "project-archived", "Archive"), /archivé/);
  });
});

test("Audacity CapCut actions require the currently linked draft and exact Studio/CapCut titles", async () => {
  await withDesktopDatabase(async (dataDir) => {
    const audacityLink = { projectId: "project-a", projectTitle: "Projet A", draftId: "draft-a" };
    const context = { projectId: "project-a", projectTitle: "Projet A", draftId: "draft-a" };
    assert.deepEqual(verifyAudacityCapcutTargetAt(dataDir, context, audacityLink), context);
    assert.throws(() => verifyAudacityCapcutTargetAt(dataDir, { ...context, draftId: "draft-b" }, audacityLink), /draftId courant ne correspond plus/u);
    assert.throws(() => verifyAudacityCapcutTargetAt(dataDir, context, { ...audacityLink, projectTitle: "Autre" }), /ne correspond plus au projet Desktop/u);
    const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
    try { database.prepare("UPDATE capcut_links SET capcut_title='Titre différent' WHERE project_id='project-a'").run(); }
    finally { database.close(); }
    assert.throws(() => verifyAudacityCapcutTargetAt(dataDir, context, audacityLink), /titre Studio et le titre CapCut/u);
  });
});

test("watcher state is tied to the existing exact Audacity link and logged atomically", async () => {
  await withDesktopDatabase(async (dataDir) => {
    const projectPath = path.join(dataDir, "Projet A.aup3");
    const pathKey = path.normalize(path.resolve(projectPath)).replaceAll("/", path.sep).toLowerCase();
    const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
    database.prepare(`INSERT INTO audacity_links
      (project_id,draft_id,project_title,project_path,path_key,fingerprint,app_version,selected_track_id,selected_track_name,watcher_enabled,linked_at_ms,updated_at_ms)
      VALUES(?,?,?,?,?,?,?,?,?,0,1,1)`).run("project-a", "draft-a", "Projet A", projectPath, pathKey, "a".repeat(64), "4.x", "track-1", "Voix");
    database.close();
    const context = { projectId: "project-a", projectTitle: "Projet A", expectedRevision: 3 };
    const watcher = {
      watcherId: "watcher-project-a", projectId: "project-a", projectPath, title: "Projet A", appVersion: "4.x",
      selectedTrackId: "track-1", selectedTrackName: "Voix", watcherEnabled: true, state: "idle",
    };
    const enabled = persistAudacityWatcherStateAt(dataDir, context, watcher, true);
    assert.equal(enabled.saved, true);
    assert.equal(enabled.watcherEnabled, true);
    assert.equal(persistAudacityWatcherStateAt(dataDir, context, watcher, true).alreadyInState, true);
    assert.throws(() => persistAudacityWatcherStateAt(dataDir, { ...context, expectedRevision: 2 }, watcher, false), /changé, est absent/u);
    assert.throws(() => persistAudacityWatcherStateAt(dataDir, context, { ...watcher, selectedTrackName: "Voix similaire" }, false), /ne correspond pas au fichier/u);
    assert.throws(() => persistAudacityWatcherStateAt(dataDir, { ...context, projectTitle: "Titre similaire" }, { ...watcher, title: "Titre similaire" }, false), /exactement identiques/u);
    const paused = persistAudacityWatcherStateAt(dataDir, context, { ...watcher, watcherEnabled: false, state: "paused" }, false);
    assert.equal(paused.saved, true);
    assert.equal(paused.watcherEnabled, false);
    const verify = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
    try {
      assert.equal(verify.prepare("SELECT watcher_enabled FROM audacity_links WHERE project_id='project-a'").get().watcher_enabled, 0);
      assert.equal(verify.prepare("SELECT COUNT(*) AS count FROM operations WHERE tool_id='audio'").get().count, 2);
    } finally { verify.close(); }
  });
});

test("Audacity commands are registered as read-only GUI actions against the active Desktop project", () => {
  const projectContext = { projectId: "project-a", projectTitle: "Projet A" };
  for (const id of ["audacity.health", "audacity.projects"]) {
    const script = getAgentScript(id);
    assert.ok(script);
    assert.equal(script.risk, "read");
    assert.deepEqual(validateAgentScriptInputs(script, projectContext), projectContext);
  }
  const info = getAgentScript("audacity.project-info");
  assert.ok(info);
  const infoInputs = validateAgentScriptInputs(info, { ...projectContext, projectPath: "C:/Audio/Projet A.aup3", appVersion: "3.7.x" });
  assert.deepEqual(infoInputs, { ...projectContext, projectPath: "C:/Audio/Projet A.aup3", appVersion: "3.7.x", fingerprint: "" });
  const infoFingerprint = "b".repeat(64);
  const infoArgs = buildAgentScriptCommandPlan(info, validateAgentScriptInputs(info, {
    ...projectContext, projectPath: "C:/Audio/Projet A.aup3", appVersion: "3.7.x", fingerprint: infoFingerprint,
  }))[0].args;
  assert.equal(infoArgs.filter((arg) => arg === "--fingerprint").length, 1);
  assert.equal(infoArgs.at(-1), infoFingerprint);
  const preflight = getAgentScript("audacity.link-preflight");
  assert.ok(preflight);
  const preflightInputs = validateAgentScriptInputs(preflight, { ...projectContext, projectPath: "C:/Audio/Projet A.aup3", appVersion: "3.7.x" });
  assert.equal(preflightInputs.fingerprint, "");
  assert.ok(preflight.resources.locks.includes("audacity-pipe"));
  const commands = buildAgentScriptCommandPlan(preflight, preflightInputs);
  assert.ok(!commands.flatMap((command) => command.args).includes("--fingerprint"));
  const fingerprint = "a".repeat(64);
  const verifiedInputs = validateAgentScriptInputs(preflight, {
    ...projectContext, projectPath: "C:/Audio/Projet A.aup3", appVersion: "3.7.x", fingerprint,
  });
  const verifiedArgs = buildAgentScriptCommandPlan(preflight, verifiedInputs)[0].args;
  assert.equal(verifiedArgs.filter((arg) => arg === "--fingerprint").length, 1);
  assert.equal(verifiedArgs.at(-1), fingerprint);
});

test("Audacity link persistence is Desktop-approved and its status remains read-only", () => {
  const projectContext = { projectId: "project-a", projectTitle: "Projet A" };
  const status = getAgentScript("audacity.link-status");
  assert.ok(status);
  assert.equal(status.risk, "read");
  assert.deepEqual(validateAgentScriptInputs(status, projectContext), projectContext);

  const save = getAgentScript("audacity.link-save");
  assert.ok(save);
  assert.equal(save.risk, "write");
  assert.equal(save.desktopApprovalOnly, true);
  const inputs = validateAgentScriptInputs(save, {
    ...projectContext, projectPath: "C:/Audio/Projet A.aup3", appVersion: "4.x",
    trackId: "track-1", trackName: "Voix", replaceExisting: "false",
  });
  const args = buildAgentScriptCommandPlan(save, inputs)[0].args;
  assert.ok(args.includes("--action") && args.includes("link-save"));
  assert.ok(args.includes("--track-id") && args.includes("track-1"));
  assert.ok(!args.includes("--fingerprint"));
});

test("watch status is read-only while watcher start and stop require fresh Desktop approval", () => {
  const projectContext = { projectId: "project-a", projectTitle: "Projet A" };
  const status = getAgentScript("audacity.watch-status");
  assert.ok(status);
  assert.equal(status.risk, "read");
  assert.deepEqual(validateAgentScriptInputs(status, projectContext), projectContext);
  for (const [id, action] of [["audacity.watch-start", "watch-start"], ["audacity.watch-stop", "watch-stop"]]) {
    const script = getAgentScript(id);
    assert.ok(script);
    assert.equal(script.risk, "write");
    assert.equal(script.desktopApprovalOnly, true);
    assert.deepEqual(validateAgentScriptInputs(script, projectContext), projectContext);
    assert.ok(buildAgentScriptCommandPlan(script, projectContext)[0].args.includes(action));
  }
});

test("Audacity run files are read-only while approval and CapCut write are Desktop-approved", () => {
  const projectContext = { projectId: "project-a", projectTitle: "Projet A" };
  const files = getAgentScript("audacity.run-files");
  assert.ok(files);
  assert.equal(files.risk, "read");
  assert.ok(buildAgentScriptCommandPlan(files, validateAgentScriptInputs(files, { ...projectContext, runId: "run-1" }))[0].args.includes("run-1"));

  const approval = getAgentScript("audacity.run-approve");
  assert.ok(approval);
  assert.equal(approval.risk, "write");
  assert.equal(approval.desktopApprovalOnly, true);
  const approvalInputs = validateAgentScriptInputs(approval, {
    ...projectContext, runId: "run-1", variantProfile: "claire", audioApproved: "true", transcriptionApproved: "false",
  });
  const approvalArgs = buildAgentScriptCommandPlan(approval, approvalInputs)[0].args;
  assert.ok(approvalArgs.includes("claire") && approvalArgs.includes("true") && approvalArgs.includes("false"));

  const draftId = "draft-a";
  for (const [id, expectedAction] of [["audacity.capcut-preflight", "capcut-preflight"], ["audacity.capcut-apply", "capcut-apply"]]) {
    const script = getAgentScript(id);
    assert.ok(script);
    const inputs = validateAgentScriptInputs(script, { ...projectContext, draftId, runId: "run-1", variantProfile: "naturelle" });
    const args = buildAgentScriptCommandPlan(script, inputs)[0].args;
    assert.ok(args.includes(expectedAction));
    assert.ok(args.includes("--draft-id") && args.includes(draftId));
    assert.equal(Boolean(script.desktopApprovalOnly), expectedAction === "capcut-apply");
  }
});

test("Audacity link-save runner refuses a direct terminal start without Desktop approval", () => {
  const args = [
    "--action", "link-save", "--project-id", "project-a", "--project-title", "Projet A",
    "--project-path", "C:/Audio/Projet A.aup3", "--app-version", "4.x",
    "--track-id", "track-1", "--track-name", "Voix", "--replace-existing", "false",
  ];
  const result = spawnSync(process.execPath, [path.resolve("tools/audacity-native-runner.mjs"), ...args], {
    encoding: "utf8",
    windowsHide: true,
    env: {
      ...process.env,
      TRACK_AGENT_SCRIPT_RUN_ID: "",
      TRACK_AGENT_SCRIPT_PROJECT_ID: "",
      TRACK_AGENT_SCRIPT_ID: "",
      TRACK_AGENT_DESKTOP_APPROVAL_ID: "",
      TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "",
      TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "",
    },
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /après une approbation liée au projet/u);
});

test("Audacity watch start and stop refuse direct terminal calls without Desktop approval", () => {
  for (const action of ["watch-start", "watch-stop"]) {
    const result = spawnSync(process.execPath, [path.resolve("tools/audacity-native-runner.mjs"),
      "--action", action, "--project-id", "project-a", "--project-title", "Projet A"], {
      encoding: "utf8", windowsHide: true,
      env: {
        ...process.env,
        TRACK_AGENT_SCRIPT_RUN_ID: "",
        TRACK_AGENT_SCRIPT_PROJECT_ID: "",
        TRACK_AGENT_SCRIPT_ID: "",
        TRACK_AGENT_DESKTOP_APPROVAL_ID: "",
        TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "",
        TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "",
      },
    });
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /après une approbation liée au projet/u);
  }
});

test("Audacity approval and CapCut apply refuse direct terminal calls without Desktop approval", () => {
  const actions = [
    ["run-approve", ["--run-id", "run-1", "--variant-profile", "naturelle", "--audio-approved", "true", "--transcription-approved", "false"]],
    ["capcut-apply", ["--run-id", "run-1", "--variant-profile", "naturelle", "--draft-id", "draft-a"]],
  ];
  for (const [action, extra] of actions) {
    const result = spawnSync(process.execPath, [path.resolve("tools/audacity-native-runner.mjs"),
      "--action", action, "--project-id", "project-a", "--project-title", "Projet A", ...extra], {
      encoding: "utf8", windowsHide: true,
      env: {
        ...process.env,
        TRACK_AGENT_SCRIPT_RUN_ID: "", TRACK_AGENT_SCRIPT_PROJECT_ID: "", TRACK_AGENT_SCRIPT_ID: "",
        TRACK_AGENT_DESKTOP_APPROVAL_ID: "", TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "", TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "",
      },
    });
    assert.notEqual(result.status, 0, `${action} ne doit pas contourner la confirmation native`);
    assert.match(result.stderr, /après une approbation liée au projet/u);
  }
});

test("persistent Audacity service requires its bearer token and stops cleanly", { timeout: 15_000 }, async () => {
  const dataDir = path.join(await mkdtemp(path.join(tmpdir(), "track-content-audacity-service-")), "TrackContent", "Desktop");
  await mkdir(dataDir, { recursive: true });
  const portServer = createServer();
  let child;
  try {
    const port = await new Promise((resolve, reject) => {
      function tryPort(candidate) {
        const srv = createServer();
        srv.once("error", () => tryPort(candidate + 1));
        srv.listen(candidate, "127.0.0.1", () => {
          srv.close((error) => error ? reject(error) : resolve(candidate));
        });
      }
      tryPort(9200 + Math.floor(Math.random() * 500));
    });
    const token = "audacity-service-test-token";
    child = spawn(process.execPath, [path.resolve("tools/speech-removal-server.mjs")], {
      windowsHide: true,
      stdio: "ignore",
      env: {
        ...process.env,
        TRACK_SPEECH_PORT: String(port),
        TRACK_SPEECH_NATIVE_WORKER: "1",
        TRACK_AUDACITY_PIPELINE_SERVICE: "1",
        TRACK_AUDACITY_PIPELINE_TOKEN: token,
        TRACK_CONTENT_DESKTOP_DATA_DIR: dataDir,
      },
    });
    const exit = new Promise((resolve) => child.once("exit", (code) => resolve(code)));
    const baseUrl = `http://127.0.0.1:${port}`;
    let statusResponse = null;
    for (let attempt = 0; attempt < 50; attempt += 1) {
      try {
        statusResponse = await fetch(`${baseUrl}/api/native/audacity/service-status`, { signal: AbortSignal.timeout(1000) });
        break;
      } catch { await new Promise((resolve) => setTimeout(resolve, 100)); }
    }
    assert.ok(statusResponse, "le service doit ouvrir son port dans le délai prévu");
    assert.equal(statusResponse.status, 403, "le service ne doit pas accepter une requête sans jeton");
    await statusResponse.text();
    const authorized = await fetch(`${baseUrl}/api/native/audacity/service-status`, {
      headers: { Authorization: `Bearer ${token}` }, signal: AbortSignal.timeout(1000),
    });
    assert.equal(authorized.status, 200);
    assert.deepEqual((await authorized.json()).watchers, []);
    const unauthorizedStop = await fetch(`${baseUrl}/api/native/audacity/service-stop`, {
      method: "POST", headers: { Authorization: "Bearer wrong-token", "Content-Type": "application/json" }, body: "{}",
      signal: AbortSignal.timeout(1000),
    });
    assert.equal(unauthorizedStop.status, 403, "un jeton erroné ne doit pas arrêter le service");
    await unauthorizedStop.text();
    const stopped = await fetch(`${baseUrl}/api/native/audacity/service-stop`, {
      method: "POST", headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" }, body: "{}",
      signal: AbortSignal.timeout(2000),
    });
    assert.equal(stopped.status, 200);
    assert.equal((await stopped.json()).stopping, true);
    let stopTimeout;
    const exitCode = await Promise.race([exit, new Promise((resolve) => { stopTimeout = setTimeout(() => resolve("timeout"), 4000); })]);
    clearTimeout(stopTimeout);
    assert.equal(exitCode, 0);
  } finally {
    if (child && child.exitCode === null) child.kill();
    await new Promise((resolve) => portServer.close(() => resolve()));
    await rm(dataDir, { recursive: true, force: true });
  }
});
