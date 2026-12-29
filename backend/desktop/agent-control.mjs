#!/usr/bin/env node
// Local control only. Business execution remains in the shared registry/scheduler.
import path from 'node:path';
import { findExecutable, native, readJson, selectSession, submit, watch } from './agent-control/core.mjs';
import { call, targets, screenshot } from './agent-control/cdp.mjs';
import { runBrollCommand } from './agent-control/broll-commands.mjs';
import { inspectFlow } from './agent-control/flow-commands.mjs';
import { buildFlowBatchPlan, buildFlowJobFromRouting } from './agent-control/flow-batch-plan.mjs';
import { collectFlowOutputs } from './agent-control/flow-collect.mjs';
import { ensureBrowser } from './agent-control/browser-ensure.mjs';
import { startDesktop } from './agent-control/start.mjs';
import { listSandboxes, sandboxPaths, startSandbox, stopSandbox } from './agent-control/sandbox.mjs';
import { nativeDialogs } from './agent-control/native-dialogs.mjs';
import { captureWebProof } from './agent-control/web-proof-capture.mjs';

const options = {}, args = [];
for (let index = 2; index < process.argv.length; index++) {
  const argument = process.argv[index];
  if (argument === 'cli' && !args.length) { args.push(...process.argv.slice(index)); break; }
  if (argument === '--keep') { options.keep = true; continue; }
  if (argument === '--once') { options.once = true; continue; }
  if (argument === '--summary') { options.summary = true; continue; }
  if (argument === '--force') { options.force = true; continue; }
  if (argument === '--restart') { options.restart = true; continue; }
  const key = { '--executable': 'executable', '--agent-id': 'agentId', '--session-id': 'sessionId', '--window-session-id': 'sessionId', '--orientation': 'orientation', '--resolution': 'resolution', '--browser-profile': 'browserProfile', '--limit': 'limit', '--scrolls': 'scrolls', '--output': 'output', '--data-dir': 'dataDir', '--sandbox': 'sandbox', '--text': 'text', '--from-routing': 'fromRouting', '--flow-url': 'flowUrl', '--job-id': 'jobId', '--aspect-ratio': 'aspectRatio', '--direction': 'direction', '--job': 'job', '--folder-id': 'folderId', '--project-id': 'folderId', '--files': 'files', '--expected-revision': 'expectedRevision', '--url': 'url', '--timeout-ms': 'timeoutMs' }[argument];
  if (key) { const value = process.argv[++index]; if (!value) { options.parseError = `Valeur manquante : ${argument}.`; break; } options[key] = value; }
  else args.push(argument);
}

function inputEvent(values) {
  const [kind, ...rest] = values;
  const coordinate = (raw, label) => {
    const value = Number(raw);
    if (!Number.isFinite(value) || value < 0) throw new Error(label + ' doit être un nombre positif.');
    return value;
  };
  if (kind === 'click' && rest.length === 2) {
    return { type: 'click', x: coordinate(rest[0], 'x'), y: coordinate(rest[1], 'y') };
  }
  if (kind === 'pointer' && rest.length === 3) {
    const [phase, x, y] = rest;
    if (!['move', 'down', 'up'].includes(phase)) {
      throw new Error('phase doit être move, down ou up.');
    }
    return { type: 'pointer', phase, x: coordinate(x, 'x'), y: coordinate(y, 'y') };
  }
  if (kind === 'text' && rest.length === 1 && rest[0].length) {
    return { type: 'text', text: rest[0] };
  }
  if (kind === 'key' && rest.length >= 1 && rest[0].length) {
    const [key, ...requestedModifiers] = rest;
    const modifiers = { ctrl: false, shift: false, alt: false };
    for (const modifier of requestedModifiers) {
      if (!Object.hasOwn(modifiers, modifier)) {
        throw new Error('Modificateur inconnu; utiliser ctrl, shift ou alt.');
      }
      modifiers[modifier] = true;
    }
    return { type: 'key', key, modifiers };
  }
  if (kind === 'scroll' && rest.length === 3) {
    const deltaY = Number(rest[2]);
    if (!Number.isFinite(deltaY)) throw new Error('delta_y doit être un nombre fini.');
    return {
      type: 'scroll',
      x: coordinate(rest[0], 'x'),
      y: coordinate(rest[1], 'y'),
      delta_x: 0,
      delta_y: deltaY,
    };
  }
  if (kind === 'move' && rest.length === 2) {
    return { type: 'pointer', phase: 'move', x: coordinate(rest[0], 'x'), y: coordinate(rest[1], 'y') };
  }
  throw new Error('input attend click <x> <y>, pointer <move|down|up> <x> <y>, text <texte>, key <touche> [ctrl] [shift] [alt], scroll <x> <y> <delta_y> ou move <x> <y>.');
}

async function run() {
  if (options.parseError) throw new Error(options.parseError);
  if (options.dataDir) {
    const dataDir = path.resolve(options.dataDir);
    if (!path.isAbsolute(options.dataDir)
      || path.basename(dataDir) !== 'Desktop'
      || path.basename(path.dirname(dataDir)) !== 'TrackContent') {
      throw new Error('--data-dir doit être absolu et finir par TrackContent/Desktop.');
    }
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataDir;
  }
  if (options.sandbox) {
    if (options.dataDir) throw new Error('Choisir --sandbox ou --data-dir, pas les deux.');
    Object.assign(process.env, sandboxPaths(options.sandbox).env);
  }
  const [action, ...values] = args;
  if (action === 'sandbox-list' && !values.length) return listSandboxes();
  if (action === 'sandbox-stop' && values.length <= 1) return stopSandbox(values[0], { keep: options.keep });
  if (action === 'flow-batch-plan') {
    if (options.fromRouting) {
      if (!options.flowUrl || !options.direction) {
        throw new Error('flow-batch-plan --from-routing exige --flow-url <url> et --direction <style>.');
      }
      const routing = await readJson(options.fromRouting);
      return buildFlowJobFromRouting(routing, {
        jobId: options.jobId,
        flowProjectUrl: options.flowUrl,
        aspectRatio: options.aspectRatio || '16:9',
        globalDirection: options.direction,
      });
    }
    if (values.length !== 1) throw new Error('flow-batch-plan <lot.json>.');
    return buildFlowBatchPlan(await readJson(values[0]));
  }
  if (action === 'flow-collect') {
    if (!options.job || !options.folderId || !options.files) {
      throw new Error('flow-collect exige --job <lot.json> --folder-id <folderId> --files <f1,f2,...>.');
    }
    const job = await readJson(options.job);
    const files = String(options.files).split(',').map((f) => f.trim()).filter(Boolean);
    const collected = await collectFlowOutputs({
      job,
      folderId: options.folderId,
      files,
      expectedRevision: Number(options.expectedRevision || 1),
    });
    if (options.output) {
      const { writeFile } = await import('node:fs/promises');
      await writeFile(path.resolve(options.output), JSON.stringify(collected.importRequest, null, 2) + '\n', 'utf8');
    }
    return {
      schema_version: 1,
      ok: true,
      receipt_path: collected.receiptPath,
      collected_count: collected.receipt.collected_count,
      import_output: options.output || null,
      import_request: collected.importRequest,
    };
  }
  const executable = await findExecutable(options.executable);
  const command = (command) => submit(executable, { command }, options);
  switch (action) {
    case 'start': if (values.length) break; return startDesktop(executable);
    case 'sandbox-start': if (values.length > 1) break; return startSandbox(executable, values[0]);
    case 'cli': if (!values.length) break; return native(executable, values, { timeoutMs: 600_000 });
    case 'dialogs': if (values.length) break; return nativeDialogs(executable, options);
    case 'dialog-click': if (values.length !== 2) break; return nativeDialogs(executable, options, { hwnd: values[0], button: values[1] });
    case 'status': case 'capabilities': if (values.length) break; return native(executable, ['desktop', action]);
    case 'inspect': if (values.length) break; return native(executable, ['desktop', 'inspect']);
    case 'call': if (values.length !== 1) break; return submit(executable, await readJson(values[0]), options);
    case 'result': if (values.length !== 1) break; return native(executable, ['desktop', 'result', values[0]]);
    case 'cancel': if (values.length !== 1) break; return native(executable, ['desktop', 'cancel', values[0]]);
    case 'navigate': if (values.length !== 1) break; return command({ action: 'navigate', destination: values[0] });
    case 'panel': if (values.length !== 1) break; return command({ action: 'panel', tab: values[0] });
    case 'select-project': if (values.length !== 1) break; return command({ action: 'select_project', project_id: values[0] });
    case 'studio': if (values.length < 1 || values.length > 2) break; return command({ action: 'studio_reveal', project_id: values[0], view: values[1] || 'design' });
    case 'quiz-apply': if (values.length !== 1) break; return native(executable, ['editing-studio', 'quiz', 'apply', values[0]], { timeoutMs: 60_000 });
    case 'template-list': if (values.length) break; return native(executable, ['editing-studio', 'template', 'list']);
    case 'template-apply': if (values.length !== 1) break; return native(executable, ['editing-studio', 'template', 'apply', values[0]], { timeoutMs: 60_000 });
    case 'browser': if (values.length !== 1) break; return command({ action: 'browser_navigate', url: values[0] });
    case 'browser-ensure': if (values.length > 1) break; return ensureBrowser(executable, { ...options, url: options.url || values[0] });
    case 'capture-web-proof': if (values.length) break; return captureWebProof(executable, options);
    case 'flow-inspect': if (values.length > 1) break; return inspectFlow(executable, values[0], options);
    case 'broll-catalog': case 'broll-search': case 'broll-open': case 'broll-results':
    case 'broll-inspect': case 'broll-collect': case 'broll-resume':
      return runBrollCommand(executable, action, values, options);
    case 'browser-mode': if (values.length !== 1 || !['controlled', 'manual'].includes(values[0])) break; return command({ action: 'browser_mode', controlled: values[0] === 'controlled' });
    case 'message': if (values.length !== 1) break; return command({ action: 'message', text: values[0] });
    case 'input': {
      const session = await selectSession(executable, options.sessionId);
      const expectedDestination = session.state.destination;
      if (typeof expectedDestination !== 'string' || !expectedDestination) {
        throw new Error('Destination native absente de la session Desktop; entrée refusée.');
      }
      return command({ action: 'input', expected_destination: expectedDestination, event: inputEvent(values) });
    }
    case 'refresh': if (values.length) break; return command({ action: 'refresh' });
    case 'snapshot': if (values.length) break; return command({ action: 'snapshot' });
    case 'watch': if (values.length > 1) break; return watch(executable, options, Number(values[0] || 0));
    case 'targets': if (values.length !== 1) break; return targets(executable, values[0]);
    case 'cdp': if (values.length !== 1) break; return call(executable, await readJson(values[0]));
    case 'screenshot': if (![2,3].includes(values.length)) break; return screenshot(executable, ...values);
    case undefined: case 'help': return { schema_version: 1, commands: ['start', 'sandbox-start [nom]', 'sandbox-list', 'sandbox-stop [nom] [--keep]', 'cli <commande du logiciel…>', 'dialogs', 'dialog-click <hwnd> <bouton> [--text <valeur>]', 'browser-ensure [url] [--force] [--restart] [--browser-profile <name>] [--timeout-ms <ms>]', 'capture-web-proof --url <https://...> --folder-id <folderId> [--timeout-ms <2000..15000>]', 'status', 'inspect', 'capabilities', 'call <request.json>', 'result <request_id>', 'cancel <request_id>', 'navigate <destination>', 'panel <tab>', 'select-project <project_id>', 'studio <project_id> [design|frame|video|montage_video|comparison|timeline|text|text_audio_workbench|audio|audio_workbench|audio_tts|script_visuals|rhythm|code_artefacts|audio_tts_voice:<id>]', 'quiz-apply <request.json>', 'template-list', 'template-apply <request.json>', 'input click <x> <y>|pointer <move|down|up> <x> <y>|text <text>|key <key> [ctrl] [shift] [alt]|scroll <x> <y> <delta_y>|move <x> <y>', 'browser <url>', 'broll-search <pexels|pixabay|mixkit|coverr|openverse> <query> [--orientation horizontal|vertical|square] [--resolution 4k]', 'broll-catalog', 'broll-results <site> [target_id]', 'broll-collect <site> [target_id] [--scrolls 0..5]', 'broll-open <site> <observed_asset_url>', 'broll-inspect <site> [target_id]', 'broll-resume <site> [target_id]', 'flow-inspect [target_id] [--browser-profile Personnel] [--output new.json] [--summary]', 'flow-batch-plan <lot.json> | --from-routing <routing.json> --flow-url <url> --direction <style>', 'flow-collect --job <lot.json> --folder-id <id> --files <f1,f2> [--expected-revision <rev>] [--output <import.json>]', 'browser-mode controlled|manual', 'message <text>', 'refresh', 'snapshot', 'watch [after_event_id] [--once]', 'targets <surface>', 'cdp <request.json>', 'screenshot <surface> <absolute.png>'], options: ['--sandbox <nom>', '--agent-id', '--session-id|--window-session-id', '--browser-profile', '--orientation', '--resolution', '--limit', '--scrolls', '--output <new.json>', '--summary', '--force', '--restart', '--url <http(s)://...>', '--timeout-ms <15000..180000>', '--data-dir <absolute TrackContent/Desktop path>', '--executable', '--from-routing', '--flow-url', '--job-id', '--aspect-ratio', '--direction', '--job', '--folder-id', '--project-id', '--files', '--expected-revision'], guide: 'backend/desktop/docs/agent-first/live-control.md' };
  }
  throw new Error('Arguments invalides; consulter agent-control.mjs help.');
}
try { process.stdout.write(`${JSON.stringify(await run())}\n`); }
catch (error) { process.stderr.write(`${JSON.stringify({ schema_version: 1, ok: false, error: error.message, code: error.code, candidates: error.candidates, receipt: error.receipt })}\n`); process.exitCode = 1; }
