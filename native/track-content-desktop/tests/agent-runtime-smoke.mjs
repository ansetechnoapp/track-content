// Actual Windows GUI + external CLI + local CEF page, using an isolated data profile.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtemp, mkdir, readFile, copyFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { once } from 'node:events';
import { findExecutable, native, selectSession, submit } from '../agent-control/core.mjs';
import { call, targets, screenshot } from '../agent-control/cdp.mjs';
import { withResourceLease, resourceLeaseEnvironment, registerResourceProcess } from '../../../tools/resource-scheduler.mjs';

const executable = await findExecutable(process.argv[2]);
const output = process.argv[3];
const dock = process.argv[4] || 'right';
const mode = process.argv[5] || 'full';
if (!path.isAbsolute(output || '') || !['right', 'bottom'].includes(dock) || !['full', 'capture-only'].includes(mode)) throw new Error('Binaire, dossier de sortie absolu neuf, dock right|bottom, mode full|capture-only.');
await mkdir(output); // Never replace evidence from a previous run.
const profile = await mkdtemp(path.join(os.tmpdir(), 'track-agent-live-'));
const local = path.join(profile, 'LocalAppData'), data = path.join(local, 'TrackContent/Desktop');
await mkdir(data, { recursive: true });
const checks = [], receipts = [];
const check = (name, condition) => { checks.push({ name, passed: Boolean(condition) }); assert.ok(condition, name); };
const report = { schema_version: 1, executable, dock, profile, checks, receipts };
let failure;

try {
  await withResourceLease({ profile: 'native-agent-live-smoke', memoryMiB: 2048, cpuThreads: 2, locks: ['native-gui-diagnostic'] }, async () => {
    Object.assign(process.env, resourceLeaseEnvironment(), { LOCALAPPDATA: local, APPDATA: path.join(profile, 'Roaming'), TRACK_CONTENT_DESKTOP_DATA_DIR: data, TRACK_GUI_PROJECT_STATE: 'empty', TRACK_GUI_SNAPSHOT_DELAY_MS: '30000' });
    await native(executable, ['operations', 'agent-smoke-fixture']);
    const server = createServer((_request, response) => {
      response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      response.end('<!doctype html><meta charset="utf-8"><title>Agent runtime fixture</title><style>html,body{background:#f4f6fa;color:#182435;color-scheme:light;font:16px sans-serif}body{padding:24px}input{font:inherit;padding:8px}#result{color:#167047}</style><h1>Page locale de contrôle</h1><label>Recherche <input id="query"></label><p id="result">En attente</p>');
    });
    server.listen(0, '127.0.0.1'); await once(server, 'listening');
    const url = `http://127.0.0.1:${server.address().port}/`;
    const child = spawn(executable, ['--gui-snapshot', `work-panel-agents-${dock}`, path.join(output, 'window.png'), '1280', '820'], { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], env: process.env });
    const closed = once(child, 'close'); const release = await registerResourceProcess(child.pid);
    let stderr = ''; child.stderr.on('data', (chunk) => { stderr = (stderr + chunk.toString()).slice(-16000); }); child.stdout.resume();
    try {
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
      const [exit] = await closed;
      report.gui_exit_code = exit;
      report.stderr = stderr;
      check('GUI closes normally after its capture', exit === 0);
      const status = await native(executable, ['desktop', 'status']);
      check('closed GUI is no longer advertised as live', !status.running);
      report.session_id = session.session_id;
      report.scope = mode === 'capture-only'
        ? 'Real eframe window and agent snapshot over the local Desktop protocol; no CEF browser or production data changed.'
        : 'Real eframe window and CEF on loopback; agent commands use the local Desktop protocol; no external authentication or production data changed.';
    } finally {
      if (child.exitCode === null) { await closed; }
      report.gui_exit_code = child.exitCode;
      report.stderr = stderr;
      await release(); await new Promise((resolve) => server.close(resolve));
    }
  });
} catch (error) { failure = error; report.error = error.message; report.receipt = error.receipt; }
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2));
process.stdout.write(`${JSON.stringify({ ok: !failure, checks: checks.length, passed: checks.filter((check) => check.passed).length, report: path.join(output, 'report.json') })}\n`);
if (failure) { process.stderr.write(`${failure.stack}\n`); process.exitCode = 1; }
