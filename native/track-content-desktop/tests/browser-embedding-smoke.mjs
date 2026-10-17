// Real Windows GUI + embedded CEF. No external browser, user profile or Google login.
// Usage: node tests/browser-embedding-smoke.mjs <absolute-exe> <new-absolute-output>
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { createReadStream } from 'node:fs';
import { mkdir, readFile, rename, stat, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { findExecutable, native, selectSession, submit } from '../agent-control/core.mjs';
import { call, screenshot, targets } from '../agent-control/cdp.mjs';
import { withResourceLease, resourceLeaseEnvironment, registerResourceProcess } from '../../../tools/resource-scheduler.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const helper = fileURLToPath(new URL('./helpers/browser-window-probe.ps1', import.meta.url));
const [executableArgument, output] = process.argv.slice(2);
if (process.platform !== 'win32') throw new Error('This regression requires Windows and the real embedded CEF runtime.');
if (!path.isAbsolute(executableArgument || '') || !path.isAbsolute(output || '')) throw new Error('Provide absolute executable and new output directory paths.');
const executable = await findExecutable(executableArgument);
await mkdir(output); // Never overwrite an earlier run's evidence.
const profile = path.join(root, 'work/browser-embedding-fixtures', randomUUID());
const data = path.join(profile, 'LocalAppData/TrackContent/Desktop');
const probeDirectory = path.join(output, 'win32');
await mkdir(path.join(data, 'cef-browser'), { recursive: true });
await mkdir(probeDirectory);
const workSession = randomUUID();
await writeFile(path.join(data, 'cef-browser/browser-sessions.json'), JSON.stringify({
  schema_version: 1,
  sessions: [{ id: 'default', name: 'Personnel' }, { id: workSession, name: 'Travail' }],
}), { flag: 'wx' });

const report = {
  schema_version: 1, started_at: new Date().toISOString(), executable, profile,
  checks: [], phases: [], receipts: [], screenshots: [], builds: [], processes: [],
  scope: 'Real eframe app and hosted CEF on loopback, synthetic isolated profile. WinEvent notices are queued in the callback, then HWND state is inspected by the pump; event_received_at and observed_at distinguish those times. Also 200 ms HWND polling; taskbar eligibility is derived from Win32 style and owner. This does not authenticate Google, inspect its policies, or qualify media downloads.',
};
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const check = (name, passed, detail) => {
  report.checks.push({ name, passed: Boolean(passed), observed_at: new Date().toISOString(), ...(detail === undefined ? {} : { detail }) });
  assert.ok(passed, name);
};
let failure, probe, probeClosed, releaseProbe, application, applicationClosed, releaseApplication, sessionId, server;
let probeError = '', applicationError = '';
const deadline = Date.now() + 420_000;

async function until(description, callback, timeoutMs = 15_000, allowClosedApplication = false) {
  const end = Math.min(deadline, Date.now() + timeoutMs);
  let lastError;
  while (Date.now() < end) {
    try { const value = await callback(); if (value) return value; }
    catch (error) { lastError = error; }
    if (!allowClosedApplication && application && application.exitCode !== null) throw new Error(`Fixture GUI exited before ${description}: ${application.exitCode}. ${applicationError}`);
    if (probe && probe.exitCode !== null) throw new Error(`Win32 probe exited before ${description}: ${probe.exitCode}. ${probeError}`);
    await delay(125);
  }
  throw new Error(`Timed out waiting for ${description}${lastError ? `: ${lastError.message}` : ''}.`);
}

async function probeCommand(action, extra = {}) {
  const id = randomUUID();
  const temporary = path.join(probeDirectory, `${id}.tmp`);
  await writeFile(temporary, JSON.stringify({ id, action, ...extra }), { flag: 'wx' });
  await rename(temporary, path.join(probeDirectory, `${id}.request.json`));
  const result = await until(`Win32 ${action}`, async () => {
    try { return JSON.parse(await readFile(path.join(probeDirectory, `${id}.result.json`), 'utf8')); }
    catch (error) { if (error.code === 'ENOENT' || error instanceof SyntaxError) return undefined; throw error; }
  }, 12_000, true); // WM_CLOSE must not prevent the probe from collecting/cleaning after GUI exit.
  if (!result.ok) throw new Error(`Win32 ${action}: ${result.error}`);
  return result;
}

async function run(command) {
  const receipt = await submit(executable, { command }, { sessionId, agentId: 'browser-embedding-smoke' });
  report.receipts.push(receipt);
  return receipt.result.value;
}

async function state() { return (await selectSession(executable, sessionId)).state; }
async function cdpStatus() { return (await native(executable, ['browser', 'cdp'])).surfaces.find((entry) => entry.id === 'chrome_sites'); }
async function inventory() { return targets(executable, 'chrome_sites'); }
async function savedTabsSnapshot() {
  try { return JSON.parse(await readFile(path.join(data, 'cef-browser/browser-tabs.json'), 'utf8')); }
  catch (error) { return { error: error.message }; }
}
async function evaluate(targetId, expression) {
  const response = await call(executable, { surface: 'chrome_sites', target_id: targetId,
    method: 'Runtime.evaluate', params: { expression, returnByValue: true, awaitPromise: true } });
  return response.result.result.value;
}

async function recordPhase(name, capture = false) {
  await delay(225);
  const snapshot = await probeCommand('snapshot');
  const current = await state();
  const browser = await cdpStatus();
  const appRoots = snapshot.windows.filter((window) => window.pid === application.pid && !window.child);
  const hosted = snapshot.windows.filter((window) => window.class_name === 'Chrome_WidgetWin_1');
  report.phases.push({ name, observed_at: new Date().toISOString(), windows: snapshot.windows, state: current, browser });
  check(`${name}: no visible autonomous Chromium frame`, !hosted.some((window) => window.autonomous || window.taskbar_eligible), hosted);
  check(`${name}: every visible Chromium frame roots in this app`, hosted.filter((window) => window.visible).every((window) => appRoots.some((parent) => parent.hwnd === window.root)), hosted);
  if (capture) {
    check(`${name}: actual CEF HWND is visible`, hosted.some((window) => window.visible && window.child));
    let shot;
    let captureAttempt = 0;
    const paintDeadline = Date.now() + 8_000;
    do {
      captureAttempt += 1;
      shot = await probeCommand('capture', { path: path.join(output, `${name}-app-printwindow-${captureAttempt}.png`) });
      const desktopVerified = shot.capture.screen_path && shot.capture.hit_root_pid === application.pid
        && shot.capture.screen_fixture_green_pixels > 4_000;
      const appVerified = shot.capture.root_printed && shot.capture.fixture_green_pixels > 4_000;
      if (desktopVerified || appVerified) break;
      await delay(150);
    } while (Date.now() < paintDeadline);
    report.screenshots.push({ phase: name, kind: 'Win32 PrintWindow and foreground CEF frame capture when unobscured', ...shot.capture });
    if (shot.capture.screen_path && shot.capture.hit_root_pid === application.pid) {
      check(`${name}: actual desktop shows fixture pixels inside the hosted browser`,
        shot.capture.screen_fixture_green_pixels > 4_000, shot.capture);
    } else {
      check(`${name}: PrintWindow sees fixture pixels inside the hosted browser`,
        shot.capture.root_printed && shot.capture.fixture_green_pixels > 4_000, shot.capture);
    }
  }
}

async function pageAt(url) {
  return until(`hosted page ${url}`, async () => {
    const page = (await inventory()).targets.find((target) => target.url === url);
    if (!page) return undefined;
    const ready = await evaluate(page.id, "document.readyState==='complete' && !!document.querySelector('#fixture-green')");
    return ready && page;
  }, 20_000);
}

async function readAccount(page) {
  return evaluate(page.id, `(async()=>({cookie:await fetch('/whoami',{credentials:'include'}).then(r=>r.text()),documentCookie:document.cookie,localStorage:localStorage.getItem('account-marker')}))()`);
}

async function hashBuild(file) {
  const metadata = await stat(file);
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  report.builds.push({ path: file, bytes: metadata.size, modified_at: metadata.mtime.toISOString(), sha256: hash.digest('hex') });
}

async function launch() {
  applicationError = '';
  application = spawn(executable, [], { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], cwd: root });
  applicationClosed = once(application, 'close');
  application.stdout.resume();
  application.stderr.on('data', (chunk) => { applicationError = (applicationError + chunk.toString()).slice(-32_000); });
  releaseApplication = await registerResourceProcess(application.pid);
  await probeCommand('root', { pid: application.pid });
  const session = await until('live fixture session', async () => {
    const value = await selectSession(executable);
    return value.process_id === application.pid || value.pid === application.pid ? value : undefined;
  });
  sessionId = session.session_id;
  report.processes.push({ pid: application.pid, session_id: sessionId, started_at: new Date().toISOString() });
  process.stdout.write(`GUI fixture ready: PID ${application.pid}\n`);
}

async function closeNormally() {
  await probeCommand('close');
  const result = await Promise.race([applicationClosed, delay(10_000).then(() => undefined)]);
  check('fixture closes normally after WM_CLOSE', Array.isArray(result) && result[0] === 0, result);
  await releaseApplication(); releaseApplication = undefined;
  application = undefined; sessionId = undefined;
  await until('all closed fixture browser processes exit', async () => !(await probeCommand('snapshot')).processes.some((entry) => entry.alive), 8000);
}

try {
  await withResourceLease({ profile: 'native-cef-window-smoke', memoryMiB: 1536, cpuThreads: 2,
    locks: ['native:cef-window-check', 'native-gui-diagnostic'] }, async () => {
    Object.assign(process.env, resourceLeaseEnvironment(), {
      LOCALAPPDATA: path.join(profile, 'LocalAppData'), APPDATA: path.join(profile, 'Roaming'),
      TRACK_CONTENT_DESKTOP_DATA_DIR: data, TRACK_GUI_PROJECT_STATE: 'empty',
    });
    try {
      await hashBuild(executable);
      server = createServer((request, response) => {
        const url = new URL(request.url, 'http://127.0.0.1');
        if (url.pathname === '/set') {
          const tag = url.searchParams.get('tag');
          if (!['Personnel', 'Travail'].includes(tag)) { response.writeHead(400).end(); return; }
          response.writeHead(200, { 'Set-Cookie': `embedding_account=${tag}; HttpOnly; SameSite=Lax; Path=/; Max-Age=3600` });
          response.end('written'); return;
        }
        if (url.pathname === '/whoami') { response.writeHead(200, { 'Content-Type': 'text/plain' }); response.end(request.headers.cookie || ''); return; }
        response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
        response.end('<!doctype html><meta charset="utf-8"><title>Track Content embedding fixture</title><style>html,body{margin:0;background:#f4f6fa;color:#182435;font:18px sans-serif}main{padding:24px}#fixture-green{width:240px;height:180px;background:rgb(41,147,93)}input,button{font:inherit;padding:8px}</style><main><h1>Navigateur réellement intégré</h1><div id="fixture-green"></div><p>Fixture locale synthétique · aucun compte réel</p><input id="query"><button id="popup" onclick="window.open(\'/popup\',\'embedding-popup\',\'width=540,height=360\')">Ouvrir une page</button></main>');
      });
      server.listen(0, '127.0.0.1'); await once(server, 'listening');
      const origin = `http://127.0.0.1:${server.address().port}`;
      const url = `${origin}/fixture`;
      report.fixture_url = url;
      report.browser_session_ids = { personnel: 'default', travail: workSession };
      // Startup uses the same persistent tab contract as the app, with only
      // loopback content. No external homepage is needed by this fixture.
      await writeFile(path.join(data, 'cef-browser/browser-tabs.json'), JSON.stringify({
        schema_version: 2, pages: [{ url, session_id: 'default' }], active_index: 0,
      }), { flag: 'wx' });

      probe = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', helper,
        '-Directory', probeDirectory, '-TimeoutSeconds', '450'], { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
      probeClosed = once(probe, 'close');
      probe.stdout.resume(); probe.stderr.on('data', (chunk) => { probeError = (probeError + chunk.toString()).slice(-32_000); });
      releaseProbe = await registerResourceProcess(probe.pid);
      report.win_event_hook = await until('WinEvent hooks before GUI launch', async () => JSON.parse(await readFile(path.join(probeDirectory, 'ready.json'), 'utf8')), 15_000);
      await launch();
      await recordPhase('startup');
      await run({ action: 'navigate', destination: 'browser' });
      await until('browser profile catalog', async () => (await state()).browser_profiles.sessions.length === 2);
      await until('manual browser viewport ready', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return !runtime.controlled && runtime.state === 'running' && runtime.view_created
          && runtime.page_view_attached && runtime.viewport_visible && !runtime.restoring
          && runtime.pages.some((page) => page.title === 'Track Content embedding fixture');
      }, 45_000);
      await until('manual browser mode confirmed before media control', async () =>
        (await cdpStatus()).connection_status === 'manual_browser', 20_000);
      await recordPhase('manual', true);

      // The everyday flow is to sign in with the manual browser, then enable
      // media selection control without changing profiles or losing tabs.
      await run({ action: 'browser_mode', controlled: true });
      await until('controlled mode starts after manual sign-in', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return runtime.controlled && runtime.state === 'running' && runtime.ipc_connected
          && runtime.page_view_attached && !runtime.restoring && !runtime.tab_actions_locked;
      }, 45_000);
      await recordPhase('controlled', true);
      const initialRestored = await until('manual-started saved tab is available to media control', async () => {
        const pages = (await inventory()).targets.filter((target) => target.url === url);
        return pages.length === 1 && pages[0];
      }, 20_000);
      check('manual-started saved tab survives the controlled selection mode', initialRestored.url === url, initialRestored);
      let personnel = await pageAt(url);
      await evaluate(personnel.id, "fetch('/set?tag=Personnel',{credentials:'include'}).then(()=>{localStorage.setItem('account-marker','Personnel');return true})");
      await recordPhase('personnel', true);
      report.screenshots.push(await screenshot(executable, 'chrome_sites', path.join(output, 'personnel-cdp.png'), personnel.id));

      // A scripted click without a CDP user gesture can be blocked by Chromium's
      // popup policy. This grants gesture semantics to this one synthetic action;
      // it does not represent a physical mouse click or human authorization.
      report.popup_trigger = { method: 'Runtime.evaluate', user_gesture: true, physical_input: false };
      await call(executable, { surface: 'chrome_sites', target_id: personnel.id, method: 'Runtime.evaluate',
        params: { expression: "document.querySelector('#popup').click();true", returnByValue: true, userGesture: true } });
      const popup = await pageAt(`${origin}/popup`);
      report.screenshots.push(await screenshot(executable, 'chrome_sites', path.join(output, 'popup-cdp.png'), popup.id));
      await recordPhase('popup', true);
      await run({ action: 'browser_navigate_in_session', url, browser_session_id: workSession });
      const travail = await until('distinct Travail target', async () => {
        const candidates = (await inventory()).targets.filter((target) => target.url === url && target.id !== personnel.id);
        return candidates.length === 1 && candidates[0];
      });
      await evaluate(travail.id, "fetch('/set?tag=Travail',{credentials:'include'}).then(()=>{localStorage.setItem('account-marker','Travail');return true})");
      const firstPersonnel = await readAccount(personnel), firstTravail = await readAccount(travail);
      check('Personnel and Travail isolate same-origin HttpOnly cookie and localStorage',
        firstPersonnel.cookie === 'embedding_account=Personnel' && firstPersonnel.documentCookie === '' && firstPersonnel.localStorage === 'Personnel'
        && firstTravail.cookie === 'embedding_account=Travail' && firstTravail.documentCookie === '' && firstTravail.localStorage === 'Travail', { personnel: firstPersonnel, travail: firstTravail });
      report.screenshots.push(await screenshot(executable, 'chrome_sites', path.join(output, 'travail-cdp.png'), travail.id));
      await recordPhase('travail', true);

      // Exercise the existing native egui input route while the browser is hidden.
      await run({ action: 'navigate', destination: 'home' });
      await run({ action: 'panel', tab: 'agents' });
      const controls = await until('native composer rectangles', async () => {
        const value = (await state()).conversation_controls;
        return value?.request?.[2] > value?.request?.[0] && value.request[3] > value.request[1] && value;
      });
      const rect = controls.request;
      await run({ action: 'input', expected_destination: 'home', event: { type: 'click', x: (rect[0] + rect[2]) / 2, y: (rect[1] + rect[3]) / 2 } });
      await run({ action: 'input', expected_destination: 'home', event: { type: 'text', text: 'Fixture de contrôle de synchronisation.' } });
      check('native egui input remains responsive after CEF transitions', (await state()).conversation_controls.can_send);
      await recordPhase('home-hidden');
      await run({ action: 'navigate', destination: 'browser' });
      await until('browser visible after native workspace change', async () => (await cdpStatus()).embedding?.visible);
      const returnedPage = await pageAt(url);
      report.workspace_return_cdp = await evaluate(returnedPage.id,
        "({ready:document.readyState,text:document.body.innerText,green:!!document.querySelector('#fixture-green'),background:getComputedStyle(document.querySelector('#fixture-green')).backgroundColor})");
      await recordPhase('workspace-return', true);

      await probeCommand('minimize');
      await until('fixture app minimized', async () => (await probeCommand('minimized')).minimized);
      await recordPhase('minimized');
      await probeCommand('restore');
      await until('fixture app restored', async () => !(await probeCommand('minimized')).minimized);
      const restoredPage = await pageAt(url);
      report.restored_page_cdp = await evaluate(restoredPage.id,
        "({ready:document.readyState,green:!!document.querySelector('#fixture-green'),background:getComputedStyle(document.querySelector('#fixture-green')).backgroundColor})");
      await recordPhase('restored', true);
      const beforeClose = await state();
      report.before_relaunch = beforeClose.browser_profiles;
      await closeNormally();
      report.saved_tabs_after_close = await savedTabsSnapshot();

      // Same fixture profile and origin; no manually copied cookies or databases.
      await launch();
      await run({ action: 'browser_mode', controlled: true });
      await run({ action: 'navigate', destination: 'browser' });
      await until('controlled browser startup after relaunch', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return runtime.state === 'running' && runtime.controlled && runtime.ipc_connected
          && runtime.page_view_attached && !runtime.restoring && !runtime.tab_actions_locked;
      }, 45_000);
      report.saved_tabs_after_relaunch_startup = await savedTabsSnapshot();
      const restored = await until('restored persisted tabs after relaunch', async () => {
        const targetsNow = (await inventory()).targets;
        report.last_relaunch_targets = targetsNow.map(({ id, url: targetUrl, title, type }) => ({ id, url: targetUrl, title, type }));
        const pages = targetsNow.filter((target) => target.url === url);
        return pages.length === 2 && pages;
      }, 20_000);
      const accounts = await Promise.all(restored.map(readAccount));
      check('isolated sessions and persistent cookies survive GUI relaunch',
        accounts.some((entry) => entry.cookie === 'embedding_account=Personnel' && entry.localStorage === 'Personnel')
        && accounts.some((entry) => entry.cookie === 'embedding_account=Travail' && entry.localStorage === 'Travail'), accounts);
      const afterClose = (await state()).browser_profiles;
      check('active browser workspace survives GUI relaunch', afterClose.active_session_id === beforeClose.browser_profiles.active_session_id,
        { before: beforeClose.browser_profiles.active_session_id, after: afterClose.active_session_id });
      await recordPhase('relaunch', true);
      await closeNormally();
      await delay(500);
    } finally {
      // Graceful WM_CLOSE first, then only birth-time-verified fixture descendants.
      if (application?.exitCode === null) {
        await probeCommand('close').catch((error) => { report.cleanup_close_error = error.message; });
        await Promise.race([applicationClosed, delay(6000)]).catch(() => undefined);
      }
      if (probe?.exitCode === null) {
        const owned = await probeCommand('snapshot').catch(() => undefined);
        report.owned_processes = owned?.processes;
        const cleanup = await probeCommand('cleanup').catch((error) => ({ error: error.message }));
        report.cleanup = cleanup;
        await probeCommand('stop').catch(() => undefined);
        await Promise.race([probeClosed, delay(3000)]).catch(() => undefined);
        if (probe.exitCode === null) probe.kill();
      }
      if (application?.exitCode === null) application.kill(); // Exact ChildProcess handle spawned by this fixture.
      if (releaseApplication) await releaseApplication();
      if (releaseProbe) await releaseProbe();
      if (server) await new Promise((resolve) => server.close(resolve));
      report.probe_stderr = probeError;
      report.gui_stderr = applicationError;
    }
  }, { waitTimeoutMs: 30_000, onWaiting: () => process.stdout.write('Waiting for native GUI/CEF scheduler locks…\n') });
} catch (error) { failure = error; report.error = error.stack; if (error.receipt) report.failed_receipt = error.receipt; }

try {
  const owned = JSON.parse(await readFile(path.join(probeDirectory, 'owned-processes.json'), 'utf8'));
  const fixturePids = new Set(owned.map((entry) => entry.pid));
  const observations = (await readFile(path.join(probeDirectory, 'window-events.ndjson'), 'utf8')).trim().split('\n').filter(Boolean).map((line) => JSON.parse(line))
    .filter((entry) => fixturePids.has(entry.pid) || entry.ancestry.some((pid) => report.processes.some((process) => process.pid === pid)));
  const violations = observations.filter((entry) => entry.autonomous || entry.taskbar_eligible);
  report.window_monitor = { hooks_installed_before_launch: true, observation_count: observations.length,
    event_observation_count: observations.filter((entry) => entry.source.startsWith('WinEvent:')).length,
    violations, owned_processes: owned, retained_events: path.join(probeDirectory, 'window-events.ndjson') };
  report.window_monitor.callback_errors = (await readFile(path.join(probeDirectory, 'callback-errors.ndjson'), 'utf8')).trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
  const runtime = owned.find((entry) => path.basename(entry.executable).toLowerCase() === 'track-content-browser.exe');
  if (runtime) {
    await hashBuild(runtime.executable);
    await hashBuild(path.join(path.dirname(runtime.executable), 'track-content-browser.dll'));
  }
  check('WinEvent and polling monitor observed the fixture Chromium', observations.length > 0 && report.window_monitor.event_observation_count > 0);
  check('Win32 callbacks and deferred inspections completed without exceptions', report.window_monitor.callback_errors.length === 0, report.window_monitor.callback_errors);
  check('no visible autonomous/taskbar-eligible Chromium frame observed across the entire run', violations.length === 0, violations);
  check('normal shutdown leaves no fixture descendant to forcibly terminate', (report.cleanup?.killed_pids || []).length === 0, report.cleanup);
} catch (error) { failure ||= error; report.monitor_error = error.stack; }
report.completed_at = new Date().toISOString();
report.passed = !failure;
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2), { flag: 'wx' });
process.stdout.write(`${JSON.stringify({ ok: !failure, checks: report.checks.length, passed: report.checks.filter((entry) => entry.passed).length, report: path.join(output, 'report.json') })}\n`);
if (failure) { process.stderr.write(`${failure.stack}\n`); process.exitCode = 1; }
