// Real CEF multi-session fixture. Uses only loopback content and a temporary profile.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import path from 'node:path';
import { once } from 'node:events';
import { createHash, randomUUID } from 'node:crypto';
import { findExecutable } from '../agent-control/core.mjs';
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from '../../../tools/resource-scheduler.mjs';

const output = path.resolve(process.argv[2] || '');
if (!path.isAbsolute(output) || !output.startsWith(path.resolve('work') + path.sep)) {
  throw new Error('Fournir un dossier absolu neuf sous work/.');
}
await mkdir(output, { recursive: true });
const root = path.join(output, 'profile');
await mkdir(root, { recursive: true });
const local = path.join(root, 'LocalAppData');
const appData = path.join(local, 'TrackContent', 'Desktop');
const browserData = path.join(appData, 'cef-browser');
let sessionId = randomUUID();
const checks = [];
const report = { schema_version: 1, output, profile_root: root, session_id: sessionId, checks, phases: [], snapshot_seeded_by_fixture: false };
const check = (name, passed, detail) => {
  checks.push({ name, passed: Boolean(passed), ...(detail ? { detail } : {}) });
  assert.ok(passed, name);
};

const server = createServer((request, response) => {
  const url = new URL(request.url || '/', 'http://127.0.0.1');
  if (url.pathname === '/set') {
    const tag = url.searchParams.get('tag') || '';
    response.writeHead(204, { 'Set-Cookie': `account=${encodeURIComponent(tag)}; Path=/; HttpOnly; SameSite=Lax; Max-Age=604800`, 'Cache-Control': 'no-store' });
    response.end();
    return;
  }
  if (url.pathname === '/whoami') {
    response.writeHead(200, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' });
    response.end(JSON.stringify({ cookie: request.headers.cookie || '' }));
    return;
  }
  if (url.pathname === '/popup') {
    response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    response.end('<!doctype html><meta charset="utf-8"><title>Session popup</title><h1>Nouvel onglet du même contexte</h1>');
    return;
  }
  response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
  response.end(`<!doctype html><meta charset="utf-8"><title>Fixture sessions Chromium</title>
    <h1>Fixture locale de sessions Chromium</h1>
    <a id="popup" href="/popup" target="_blank" rel="opener">Ouvrir une page secondaire</a>`);
});

await mkdir(browserData, { recursive: true });
const catalogPath = path.join(browserData, 'browser-sessions.json');
let catalog;
try {
  catalog = JSON.parse(await readFile(catalogPath, 'utf8'));
  sessionId = catalog.sessions.find((session) => session.id !== 'default')?.id;
  if (!sessionId) throw new Error('Le profil fixture existant ne contient pas de session Travail.');
} catch (error) {
  if (error.code !== 'ENOENT') throw error;
  catalog = { schema_version: 1, sessions: [
    { id: 'default', name: 'Personnel' },
    { id: sessionId, name: 'Travail' },
  ] };
  await writeFile(catalogPath, `${JSON.stringify(catalog, null, 2)}\n`, { flag: 'wx' });
}
const fixturePort = Number(process.env.TRACK_BROWSER_FIXTURE_PORT || 43821);
server.listen(fixturePort, '127.0.0.1');
await once(server, 'listening');
const url = `http://127.0.0.1:${server.address().port}/`;
report.fixture_url = url;
await writeFile(path.join(output, 'fixture.html'), '<!doctype html><meta charset="utf-8"><h1>Fixture locale de sessions Chromium</h1>\n');
await writeFile(path.join(output, 'fixture.json'), JSON.stringify({ schema_version: 1, url, session_id: sessionId, service: 'local-loopback' }, null, 2));
if (process.env.TRACK_BROWSER_FIXTURE_SEED_RESTORE === '1') {
  const snapshotPath = path.join(browserData, 'browser-tabs.json');
  try { await readFile(snapshotPath); }
  catch (error) {
    if (error.code !== 'ENOENT') throw error;
    await writeFile(snapshotPath, `${JSON.stringify({
      schema_version: 2,
      pages: [
        { url, session_id: 'default' },
        { url, session_id: sessionId },
      ],
      active_index: 1,
    }, null, 2)}\n`, { flag: 'wx' });
    report.snapshot_seeded_by_fixture = true;
  }
}

const executable = await findExecutable(process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE);
const baseEnv = {
  ...process.env,
  LOCALAPPDATA: local,
  APPDATA: path.join(root, 'Roaming'),
  TRACK_CONTENT_DESKTOP_DATA_DIR: appData,
  TRACK_GUI_PROJECT_STATE: 'empty',
  TRACK_GUI_SNAPSHOT_DELAY_MS: '30000',
};
await mkdir(baseEnv.APPDATA, { recursive: true });

try {
  await withResourceLease(
    { profile: 'browser-multi-session-fixture', memoryMiB: 2048, cpuThreads: 2, locks: ['native-gui-diagnostic'] },
    async () => {
      const env = { ...baseEnv, ...resourceLeaseEnvironment() };
      const first = await launchPhase(1, executable, env, output, report);
      const [firstCode] = await first.closed;
      report.phases.push({ phase: 1, pid: first.pid, exit_code: firstCode, stderr: first.stderr() });
      const restartedExecutable = await findExecutable();
      const second = await launchPhase(2, restartedExecutable, env, output, report);
      const [secondCode] = await second.closed;
      report.phases.push({ phase: 2, pid: second.pid, exit_code: secondCode, stderr: second.stderr() });
    },
    { waitTimeoutMs: 180000 },
  );
} catch (error) {
  report.error = error.message;
  report.stack = error.stack;
} finally {
  await new Promise((resolve) => server.close(resolve));
  await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2));
}

process.stdout.write(`${JSON.stringify({ report: path.join(output, 'report.json'), fixture_url: url, session_id: sessionId, phases: report.phases.length, checks: checks.length })}\n`);
if (report.error) process.exitCode = 1;

async function launchPhase(phase, executablePath, childEnv, destination, sharedReport) {
  const executableSha256 = createHash('sha256').update(await readFile(executablePath)).digest('hex');
  const child = spawn(executablePath, [], { env: childEnv, windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
  const release = await registerResourceProcess(child.pid);
  let stderr = '';
  child.stderr.on('data', (chunk) => { stderr = `${stderr}${chunk.toString()}`.slice(-16000); });
  child.once('close', () => { void release(); });
  const closed = once(child, 'close');
  await writeFile(path.join(destination, `phase-${phase}.json`), JSON.stringify({ pid: child.pid, executable: executablePath, executable_sha256: executableSha256, started_at: new Date().toISOString() }, null, 2));
  sharedReport.phases_started ||= [];
  sharedReport.phases_started.push({ phase, pid: child.pid, executable: executablePath, executable_sha256: executableSha256, started_at: new Date().toISOString() });
  process.stdout.write(`${JSON.stringify({ event: 'fixture_window_opened', phase, pid: child.pid, executable: executablePath, profile: childEnv.TRACK_CONTENT_DESKTOP_DATA_DIR })}\n`);
  return { pid: child.pid, closed, stderr: () => stderr };
}

