// Actual Windows GUI + external CLI + local CEF page, using an isolated data profile.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { mkdtemp, mkdir, readFile, copyFile, writeFile, rename } from 'node:fs/promises';
import { createServer } from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { once } from 'node:events';
import { fileURLToPath } from 'node:url';
import { findExecutable, native, selectSession, submit } from '../agent-control/core.mjs';
import { call, targets, screenshot } from '../agent-control/cdp.mjs';
import { withResourceLease, resourceLeaseEnvironment, registerResourceProcess } from '../../../tools/resource-scheduler.mjs';

const executable = await findExecutable(process.argv[2]);
const output = process.argv[3];
const dock = process.argv[4] || 'right';
const mode = process.argv[5] || 'full';
const helper = fileURLToPath(new URL('./helpers/browser-window-probe.ps1', import.meta.url));
if (!path.isAbsolute(output || '') || !['right', 'bottom'].includes(dock) || !['full', 'capture-only'].includes(mode)) throw new Error('Binaire, dossier de sortie absolu neuf, dock right|bottom, mode full|capture-only.');
await mkdir(output); // Never replace evidence from a previous run.
const probeDirectory = path.join(output, 'win32');
await mkdir(probeDirectory);
const profile = await mkdtemp(path.join(os.tmpdir(), 'track-agent-live-'));
const local = path.join(profile, 'LocalAppData'), data = path.join(local, 'TrackContent/Desktop');
await mkdir(data, { recursive: true });
const checks = [], receipts = [];
const check = (name, condition) => { checks.push({ name, passed: Boolean(condition) }); assert.ok(condition, name); };
const report = { schema_version: 1, executable, dock, profile, checks, receipts };
let failure;

async function waitFor(description, callback, timeoutMs = 10_000) {
  const deadline = Date.now() + timeoutMs;
  let lastError;
  while (Date.now() < deadline) {
    try {
      const value = await callback();
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`Timed out waiting for ${description}${lastError ? `: ${lastError.message}` : ''}.`);
}

async function waitForPromise(promise, timeoutMs) {
  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => resolve(undefined), timeoutMs);
    promise.then((value) => {
      clearTimeout(timeout);
      resolve(value);
    }, (error) => {
      clearTimeout(timeout);
      reject(error);
    });
  });
}

async function probeCommand(action, extra = {}) {
  const id = randomUUID();
  const temporary = path.join(probeDirectory, `${id}.tmp`);
  await writeFile(temporary, JSON.stringify({ id, action, ...extra }), { flag: 'wx' });
  await rename(temporary, path.join(probeDirectory, `${id}.request.json`));
  const result = await waitFor(`Win32 ${action}`, async () => {
    try { return JSON.parse(await readFile(path.join(probeDirectory, `${id}.result.json`), 'utf8')); }
    catch (error) { if (error.code === 'ENOENT' || error instanceof SyntaxError) return undefined; throw error; }
  }, 12_000);
  if (!result.ok) throw new Error(`Win32 ${action}: ${result.error}`);
  return result;
}

function cefProcessesForRoot(snapshot, rootPid) {
  const processesByPid = new Map(snapshot.processes.map((entry) => [entry.pid, entry]));
  const descendsFromRoot = (entry) => {
    const visited = new Set();
    let current = entry;
    while (current && !visited.has(current.pid)) {
      if (current.pid === rootPid) return true;
      visited.add(current.pid);
      current = processesByPid.get(current.parent_pid);
    }
    return false;
  };
  return snapshot.processes.filter((entry) =>
    path.basename(entry.executable).toLowerCase() === 'track-content-browser.exe'
      && descendsFromRoot(entry));
}

function chromeWindowsForRoot(snapshot, rootPid) {
  return snapshot.windows.filter((entry) => entry.class_name === 'Chrome_WidgetWin_1'
    && entry.ancestry?.includes(rootPid));
}

try {
  const locks = ['native-gui-diagnostic', ...(mode === 'full' ? ['native:cef-window-check'] : [])];
  await withResourceLease({ profile: 'native-agent-live-smoke', memoryMiB: 2048, cpuThreads: 2, locks }, async () => {
    Object.assign(process.env, resourceLeaseEnvironment(), {
      LOCALAPPDATA: local,
      APPDATA: path.join(profile, 'Roaming'),
      TRACK_CONTENT_DESKTOP_DATA_DIR: data,
      TRACK_GUI_PROJECT_STATE: 'empty',
      TRACK_GUI_SNAPSHOT_DELAY_MS: '3000',
      TRACK_GUI_SNAPSHOT_KEEP_OPEN: '1',
    });
    await native(executable, ['operations', 'agent-smoke-fixture']);
    const server = createServer((_request, response) => {
      response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      response.end('<!doctype html><meta charset="utf-8"><title>Agent runtime fixture</title><style>html,body{background:#f4f6fa;color:#182435;color-scheme:light;font:16px sans-serif}body{padding:24px}input{font:inherit;padding:8px}#result{color:#167047}</style><h1>Page locale de contrôle</h1><label>Recherche <input id="query"></label><p id="result">En attente</p>');
    });
    server.listen(0, '127.0.0.1'); await once(server, 'listening');
    const url = `http://127.0.0.1:${server.address().port}/`;
    const probe = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', helper,
      '-Directory', probeDirectory, '-TimeoutSeconds', '600'], { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    const probeClosed = once(probe, 'close');
    const releaseProbe = await registerResourceProcess(probe.pid);
    let probeStderr = '';
    probe.stdout.resume();
    probe.stderr.on('data', (chunk) => { probeStderr = (probeStderr + chunk.toString()).slice(-16000); });
    const child = spawn(executable, ['--gui-snapshot', `work-panel-agents-${dock}`, path.join(output, 'window.png'), '1280', '820'], { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], env: process.env });
    const closed = once(child, 'close'); const release = await registerResourceProcess(child.pid);
    let stderr = ''; child.stderr.on('data', (chunk) => { stderr = (stderr + chunk.toString()).slice(-16000); }); child.stdout.resume();
    let probeReady = false;
    try {
      report.win_event_hook = await waitFor('Win32 event hooks before GUI launch', async () => {
        try {
          const ready = JSON.parse(await readFile(path.join(probeDirectory, 'ready.json'), 'utf8'));
          probeReady = true;
          return ready;
        } catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
      }, 15_000);
      await probeCommand('root', { pid: child.pid });
      let session;
      const deadline = Date.now() + 12000;
      while (Date.now() < deadline) {
        try {
          session = await selectSession(executable);
          if (session.state.live_contract_revision === 1 && session.state.panel?.visible) break;
        } catch { /* Window startup, not readiness inferred from PID. */ }
        if (child.exitCode !== null) break;
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
      if ((!session || !session.state.panel?.visible) && /Commande native inconnue ou paramètres invalides/u.test(stderr)) {
        throw new Error('Binaire de capture sans la fonctionnalité gui-diagnostics; le reconstruire avec --features gui-diagnostics.');
      }
      check('live session and visible native panel', session?.state.live_contract_revision === 1 && session.state.panel?.visible);
      const initialSnapshot = await probeCommand('snapshot');
      check('Desktop GUI starts without an implicit Sites CEF process',
        cefProcessesForRoot(initialSnapshot, child.pid).length === 0);
      report.initial_native_snapshot = initialSnapshot;
      const nativeCapture = await waitFor('native GUI snapshot file', async () => {
        try {
          const bytes = await readFile(path.join(output, 'window.png'));
          return bytes.length > 1000 && bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])) ? bytes : undefined;
        } catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
      }, 10_000);
      check('native GUI screenshot was captured before the agent scenario', nativeCapture.length > 1000);
      report.native_gui_capture_sha256 = createHash('sha256').update(nativeCapture).digest('hex');
      const options = { sessionId: session.session_id, agentId: 'smoke-agent' };
      const run = async (command, extra = {}) => { const receipt = await submit(executable, { command, ...extra }, options); receipts.push(receipt); return receipt.result.value; };
      await run({ action: 'message', text: 'Message de test synthétique reçu depuis un agent externe.', reveal: true });
      const settings = await run({ action: 'navigate', destination: 'settings' });
      check('actual settings navigation', settings.state.screen === 'settings');
      await run({ action: 'navigate', destination: 'home' });
      let rejected;
      try { await run({ action: 'message', text: 'Ce message ne doit pas apparaître.' }, { expected_project_id: 'wrong-project' }); } catch (error) { rejected = error.receipt; }
      check('project context conflict fails without publishing', rejected?.status === 'failed');
      const events = await native(executable, ['desktop', 'events', session.session_id, '0']);
      check('agent message is durably attributed', events.events.some((event) => event.kind === 'agent.message' && event.payload.text.includes('Message de test synthétique') && event.payload.agent_id === 'smoke-agent'));
      check('rejected message is absent', !events.events.some((event) => event.kind === 'agent.message' && event.payload.text === 'Ce message ne doit pas apparaître.'));
      const png = await run({ action: 'snapshot' });
      const nativeBytes = await readFile(png.path);
      check('native capture has matching SHA-256', createHash('sha256').update(nativeBytes).digest('hex') === png.sha256);
      await copyFile(png.path, path.join(output, 'conversation.png'));
      if (mode === 'full') {
        await run({ action: 'browser_navigate', url });
        let inventory;
        const browserDeadline = Date.now() + 10000;
        while (Date.now() < browserDeadline) {
          try { inventory = await targets(executable, 'chrome_sites'); if (inventory.targets.some((target) => target.url === url)) break; } catch { /* Wait for verified CDP discovery. */ }
          await new Promise((resolve) => setTimeout(resolve, 150));
        }
        const page = inventory?.targets.find((target) => target.url === url);
        check('integrated CEF page has a verified CDP target', Boolean(page));
        const afterHeadlessNavigation = (await selectSession(executable, session.session_id)).state;
        const headlessRuntime = afterHeadlessNavigation.browser_profiles?.runtime;
        check('agent browser navigation preserves Home and keeps CEF hidden',
          afterHeadlessNavigation.screen === 'home' && headlessRuntime?.process_alive
            && headlessRuntime.view_created && !headlessRuntime.viewport_visible
            && headlessRuntime.presentation_phase === 'hidden',
          { screen: afterHeadlessNavigation.screen, runtime: headlessRuntime });
        const hiddenSnapshot = await probeCommand('snapshot');
        const browserWindows = chromeWindowsForRoot(hiddenSnapshot, child.pid);
        report.headless_native_visibility = {
          runtime_process_id: headlessRuntime?.process_id,
          cef_processes: cefProcessesForRoot(hiddenSnapshot, child.pid),
          chrome_windows: browserWindows,
        };
        check('agent CDP page has no visible native Chrome_WidgetWin_1 HWND',
          browserWindows.every((window) => !window.visible), report.headless_native_visibility);
        const readyDeadline = Date.now() + 8000;
        let documentReady = false;
        while (Date.now() < readyDeadline) {
          const probe = await call(executable, { surface: 'chrome_sites', target_id: page.id, method: 'Runtime.evaluate', params: { expression: "({ready:!!document.getElementById('query'),state:document.readyState,html:document.documentElement.outerHTML.slice(0,1000)})", returnByValue: true } });
          report.browser_document_probe = probe;
          if (probe.result.result.value?.ready) { documentReady = true; break; }
          await new Promise((resolve) => setTimeout(resolve, 150));
        }
        check('actual document is ready before form mutation', documentReady);
        const evaluated = await call(executable, { surface: 'chrome_sites', target_id: page.id, method: 'Runtime.evaluate', params: { expression: "document.getElementById('query').value='test agent'; document.getElementById('result').textContent='Contrôle réussi'; document.getElementById('query').value", returnByValue: true } });
        report.browser_evaluation = evaluated;
        check('external agent changes DOM and form value', evaluated.result.result.value === 'test agent');
        const browserPng = await screenshot(executable, 'chrome_sites', path.join(output, 'browser.png'), page.id);
        check('browser screenshot is nonempty', browserPng.bytes > 1000);
        await run({ action: 'message', text: 'Contrôle du navigateur terminé · fixture locale synthétique.', reveal: true, links: [{ label: 'Revoir la page de test', url }] });
      }
      await probeCommand('close');
      const closeResult = await waitForPromise(closed, 10_000);
      if (!closeResult) throw new Error('GUI did not close after the Win32 close request.');
      const [exit] = closeResult;
      report.gui_exit_code = exit;
      report.stderr = stderr;
      check('GUI closes normally after its capture', exit === 0);
      const status = await native(executable, ['desktop', 'status']);
      check('closed GUI is no longer advertised as live', !status.running);
      const shutdownSnapshot = await waitFor('CEF subprocess cleanup after Desktop shutdown', async () => {
        const snapshot = await probeCommand('snapshot');
        const remaining = cefProcessesForRoot(snapshot, child.pid).filter((entry) => entry.alive);
        return remaining.length === 0 ? snapshot : undefined;
      }, 15_000);
      report.shutdown_native_snapshot = shutdownSnapshot;
      check('CEF browser process exits with its Desktop owner',
        cefProcessesForRoot(shutdownSnapshot, child.pid).every((entry) => !entry.alive));
      report.session_id = session.session_id;
      report.scope = mode === 'capture-only'
        ? 'Real eframe window and agent snapshot over the local Desktop protocol; no CEF browser or production data changed.'
        : 'Real eframe window and CEF on loopback; agent commands use the local Desktop protocol; no external authentication or production data changed.';
    } finally {
      if (child.exitCode === null) {
        if (probeReady && probe.exitCode === null) {
          await probeCommand('close').catch(() => undefined);
        }
        let closeResult = await waitForPromise(closed, 3000);
        if (!closeResult && probeReady && probe.exitCode === null) {
          await probeCommand('cleanup').catch(() => undefined);
          closeResult = await waitForPromise(closed, 3000);
        }
        if (!closeResult && child.exitCode === null) {
          child.kill();
          await waitForPromise(closed, 3000);
        }
      }
      report.gui_exit_code = child.exitCode;
      report.stderr = stderr;
      if (probe.exitCode === null) {
        if (probeReady) await probeCommand('stop').catch(() => undefined);
        const probeExit = await waitForPromise(probeClosed, 3000);
        if (!probeExit && probe.exitCode === null) {
          probe.kill();
          await waitForPromise(probeClosed, 3000);
        }
      }
      await releaseProbe();
      await release();
      const serverClosed = new Promise((resolve) => server.close(resolve));
      server.closeAllConnections?.();
      await waitForPromise(serverClosed, 3000);
    }
  });
} catch (error) { failure = error; report.error = error.message; report.receipt = error.receipt; }
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2));
process.stdout.write(`${JSON.stringify({ ok: !failure, checks: checks.length, passed: checks.filter((check) => check.passed).length, report: path.join(output, 'report.json') })}\n`);
if (failure) { process.stderr.write(`${failure.stack}\n`); process.exitCode = 1; }
