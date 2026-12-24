// Profil jetable, projet synthétique et collecteur d'erreurs communs aux scénarios e2e UI v2.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';
import { acquireUiBridge, findDesktopExecutable } from '../../../../tools/ui-v2-capture/bridge-session.mjs';
import { launchHeadlessBrowser } from '../../../../tools/ui-v2-capture/cdp-client.mjs';

export const REPO_ROOT = path.resolve(fileURLToPath(new URL('../../../..', import.meta.url)));
export const PROJECT_ID = 'e2e-fixture';
const FOLDER_ID = '00000001';

function createIsolatedProfile() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'tc-e2e-'));
  const data = path.join(root, 'TrackContent', 'Desktop');
  const registry = path.join(root, 'project');
  const media = path.join(root, 'medias');
  for (const dir of [data, path.join(registry, FOLDER_ID), media]) fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(registry, 'AGENTS.md'), '# Registre synthétique e2e\n');
  fs.writeFileSync(path.join(registry, 'Index.md'), '# Projets synthétiques\n');
  fs.writeFileSync(path.join(registry, FOLDER_ID, 'Info.md'), [
    '# Projet synthétique',
    '',
    `- Identifiant local du dossier : \`${FOLDER_ID}\``,
    '- Titre exact du projet : `Fixture e2e`',
    `- Identifiant Studio (\`projectId\`) : \`${PROJECT_ID}\``,
    '',
  ].join('\n'));
  const env = {
    TRACK_CONTENT_DESKTOP_DATA_DIR: data,
    TRACK_CONTENT_PROJECT_ROOT: registry,
    TRACK_CONTENT_MEDIA_ROOT: media,
  };
  // À la création de la base seulement : sinon une ancienne base réelle sous LOCALAPPDATA y serait
  // migrée. Pas au-delà : l'Edge du moteur Motion Craft ne démarre plus avec un profil Windows déplacé.
  const firstRunEnv = {
    ...env,
    USERPROFILE: root,
    HOME: root,
    LOCALAPPDATA: path.join(root, 'LocalAppData'),
    APPDATA: path.join(root, 'Roaming'),
  };
  return { root, data, env, firstRunEnv };
}

/** Le binaire crée le schéma, puis on inscrit un projet actif vide. */
async function seedProject(executable, profile) {
  execFileSync(executable, ['projects', 'list'], { cwd: REPO_ROOT, env: { ...process.env, ...profile.firstRunEnv }, stdio: 'pipe' });
  const db = new DatabaseSync(path.join(profile.data, 'track-content.db'));
  const now = Date.now();
  db.prepare("INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?,'Fixture e2e',1,'native',?,?)")
    .run(PROJECT_ID, now, now);
  db.prepare("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,'Fixture e2e',?,'native',?)")
    .run(PROJECT_ID, JSON.stringify({ media: [] }), now);
  db.prepare("INSERT OR REPLACE INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms) VALUES(?,?,'Fixture e2e',NULL,0,'missing',NULL,NULL,?,?)")
    .run(FOLDER_ID, PROJECT_ID, '0'.repeat(64), now);
  db.prepare("INSERT OR REPLACE INTO app_settings(setting_key,value_json,updated_at_ms) VALUES('active_project_id',?,?)")
    .run(JSON.stringify(PROJECT_ID), now);
  db.close();
}

/** Collecte tout ce qu'un utilisateur ne verrait pas forcément : exceptions, console, réseau, RPC. */
function watchErrors(cdp) {
  const errors = [];
  const methods = new Map();
  const text = (args) => args.map((a) => a.description ?? a.value ?? a.type).join(' ').slice(0, 600);
  cdp.on('Runtime.exceptionThrown', ({ exceptionDetails: d }) => {
    errors.push(`exception: ${(d.exception?.description || d.text || '').slice(0, 600)}`);
  });
  cdp.on('Runtime.consoleAPICalled', ({ type, args }) => {
    if (type === 'error' || type === 'assert') errors.push(`console.${type}: ${text(args)}`);
  });
  cdp.on('Log.entryAdded', ({ entry }) => {
    if (entry.level === 'error') errors.push(`${entry.source}: ${entry.text} ${entry.url ?? ''}`.trim());
  });
  cdp.on('Network.webSocketFrameSent', ({ response }) => {
    try {
      const frame = JSON.parse(response.payloadData);
      if (frame.id && frame.method) methods.set(frame.id, frame.method);
    } catch { /* trame non JSON */ }
  });
  cdp.on('Network.webSocketFrameReceived', ({ response }) => {
    try {
      const frame = JSON.parse(response.payloadData);
      if (frame.id && frame.ok === false) {
        errors.push(`rpc ${methods.get(frame.id) ?? frame.id}: ${frame.error?.message ?? 'erreur sans message'}`);
      }
    } catch { /* trame non JSON */ }
  });
  return errors;
}

/** Bruit attendu, motif par motif. Ajouter une entrée exige de dire pourquoi ce n'est pas un bug. */
export const EXPECTED_ERRORS = [
  // Projet neuf sans plan actif : PlannerReviewPolicyBar intercepte et garde ses valeurs par défaut.
  /^rpc active_planner\.review_policy\.get: Aucun plan actif ne correspond à ce projet\.$/,
];

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Profil jetable + pont + Edge headless, prêts à piloter. Toujours appeler `close()`.
 * `rpc` et `cli` préparent les données; les gestes testés passent par la page.
 */
export async function startSession(t, { width = 1600, height = 1000 } = {}) {
  // Copie à côté de l'original (même `ui-v2/dist`) : ne verrouille pas le binaire que Cargo réécrit.
  const built = findDesktopExecutable(REPO_ROOT, process.env.TRACK_E2E_EXECUTABLE);
  const executable = path.join(path.dirname(built), `tc-e2e-${process.pid}-${Date.now()}.exe`);
  fs.copyFileSync(built, executable);
  t.diagnostic(`binaire ${path.basename(built)} du ${fs.statSync(built).mtime.toLocaleString('fr-FR')}`);
  const profile = createIsolatedProfile();
  let bridge;
  let browser;
  const close = async () => {
    await browser?.close();
    await bridge?.close();
    fs.rmSync(profile.root, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
    fs.rmSync(executable, { force: true, maxRetries: 10, retryDelay: 300 });
  };
  try {
    await seedProject(executable, profile);
    // preferLive: false — ne jamais se rattacher à la session ouverte de l'utilisateur.
    bridge = await acquireUiBridge({ repoRoot: REPO_ROOT, executable, preferLive: false, env: profile.env });
    // La scène vivante Motion Craft est une iframe sandboxée : la garder dans le processus de la
    // page, sinon ses erreurs n'atteignent pas le collecteur.
    browser = await launchHeadlessBrowser({ width, height, disableFeatures: ['IsolateSandboxedIframes'] });
  } catch (error) {
    await close();
    throw error;
  }
  const { cdp } = browser;
  const errors = watchErrors(cdp);
  const contexts = [];
  cdp.on('Runtime.executionContextCreated', ({ context }) => contexts.push(context));

  const rpc = async (method, params = {}) => {
    const response = await fetch(`http://127.0.0.1:${bridge.port}/api/rpc`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Ui-Token': bridge.token },
      body: JSON.stringify({ id: `e2e-${Date.now()}`, method, params }),
    });
    const envelope = await response.json();
    assert.equal(envelope.ok, true, `${method} : ${envelope.error?.message}`);
    return envelope.result;
  };

  /** Commande agent. `request` (objet) est écrit dans un fichier passé en dernier argument. */
  const cli = (args, request) => {
    const full = [...args];
    if (request) {
      const file = path.join(profile.root, `request-${Date.now()}.json`);
      fs.writeFileSync(file, JSON.stringify(request));
      full.push(file);
    }
    const out = execFileSync(executable, ['--compact', ...full], {
      cwd: REPO_ROOT, env: { ...process.env, ...profile.env }, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
    });
    return JSON.parse(out.slice(out.indexOf('{')));
  };

  const waitFor = async (expression, label, timeoutMs = 15_000) => {
    const until = Date.now() + timeoutMs;
    let value;
    while (Date.now() < until) {
      value = await cdp.evaluate(expression);
      if (value) return value;
      await sleep(100);
    }
    assert.fail(`${label} (attendu en ${timeoutMs} ms)\n${errors.join('\n')}`);
  };

  const ready = async () => {
    await waitFor('Boolean(window.__TC_CAPTURE__)', 'UI v2 non démarrée', 30_000);
    assert.equal(await cdp.evaluate('window.__TC_CAPTURE__.ready(20000)'), true, 'UI v2 jamais prête');
  };

  /** Charge l'application; à appeler après avoir préparé les données. */
  const load = async () => {
    // BUG CONNU (2026-12-24) : sur une base neuve, des appels simultanés rejouent le même `ALTER TABLE`
    // (`duplicate column name: review_policy_json`, niche_forge/store.rs et active_planner/store.rs).
    // On migre ici en série, comme sur une base déjà utilisée. À retirer une fois le bug corrigé.
    await rpc('niche_forge.summary');
    await rpc('active_planner.status');
    await cdp.send('Log.enable');
    await cdp.send('Network.enable');
    await cdp.send('Page.navigate', { url: bridge.entryUrl });
    await ready();
  };
  const reload = async () => {
    await cdp.send('Page.reload');
    await sleep(500);
    await ready();
  };

  const show = (state) => cdp.evaluate(
    `window.__TC_CAPTURE__.applyState(${JSON.stringify({ settleMs: 600, keepToasts: true, ...state })})`,
  );

  /** Souris réelle : les gestes (glisser, clic) passent par les mêmes événements que ceux d'un utilisateur. */
  const mouse = (type, x, y, extra = {}) => cdp.send('Input.dispatchMouseEvent', {
    type, x, y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1, ...extra,
  });
  const click = async (x, y) => {
    await mouse('mousePressed', x, y);
    await mouse('mouseReleased', x, y);
  };

  /** Ce que l'application native écrit au démarrage : sans ce reçu, la CLI ne prévient pas l'interface. */
  const announceBridge = () => {
    const receipt = { schema_version: 1, pid: bridge.pid, port: bridge.port, token: bridge.token, entry_url: bridge.entryUrl };
    fs.writeFileSync(path.join(profile.data, 'ui-v2-session.json'), JSON.stringify(receipt));
  };

  const assertNoErrors = () => {
    const found = errors.splice(0).filter((error) => !EXPECTED_ERRORS.some((pattern) => pattern.test(error)));
    assert.equal(found.length, 0, `\n${[...new Set(found)].join('\n')}`);
  };

  return {
    profile, bridge, cdp, errors, contexts, rpc, cli, waitFor, load, reload, show, mouse, click, announceBridge, assertNoErrors, close,
  };
}
