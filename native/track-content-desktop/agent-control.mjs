#!/usr/bin/env node
// Local control only. Business execution remains in the shared registry/scheduler.
import { findExecutable, native, readJson, selectSession, submit, watch } from './agent-control/core.mjs';
import { call, targets, screenshot } from './agent-control/cdp.mjs';
import { runBrollCommand } from './agent-control/broll-commands.mjs';
import { inspectFlow } from './agent-control/flow-commands.mjs';
import { buildFlowBatchPlan } from './agent-control/flow-batch-plan.mjs';

const options = {}, args = [];
for (let index = 2; index < process.argv.length; index++) {
  const argument = process.argv[index];
  if (argument === '--once') { options.once = true; continue; }
  if (argument === '--summary') { options.summary = true; continue; }
  const key = { '--executable': 'executable', '--agent-id': 'agentId', '--session-id': 'sessionId', '--window-session-id': 'sessionId', '--orientation': 'orientation', '--resolution': 'resolution', '--browser-profile': 'browserProfile', '--limit': 'limit', '--scrolls': 'scrolls', '--output': 'output' }[argument];
  if (key) { const value = process.argv[++index]; if (!value) { options.parseError = `Valeur manquante : ${argument}.`; break; } options[key] = value; }
  else args.push(argument);
}

async function run() {
  if (options.parseError) throw new Error(options.parseError);
  const [action, ...values] = args;
  if (action === 'flow-batch-plan') {
    if (values.length !== 1) throw new Error('flow-batch-plan <lot.json>.');
    return buildFlowBatchPlan(await readJson(values[0]));
  }
  const executable = await findExecutable(options.executable);
  const command = (command) => submit(executable, { command }, options);
  switch (action) {
    case 'status': case 'capabilities': if (values.length) break; return native(executable, ['desktop', action]);
    case 'call': if (values.length !== 1) break; return submit(executable, await readJson(values[0]), options);
    case 'result': if (values.length !== 1) break; return native(executable, ['desktop', 'result', values[0]]);
    case 'cancel': if (values.length !== 1) break; return native(executable, ['desktop', 'cancel', values[0]]);
    case 'navigate': if (values.length !== 1) break; return command({ action: 'navigate', destination: values[0] });
    case 'panel': if (values.length !== 1) break; return command({ action: 'panel', tab: values[0] });
    case 'select-project': if (values.length !== 1) break; return command({ action: 'select_project', project_id: values[0] });
    case 'studio': if (values.length < 1 || values.length > 2) break; return command({ action: 'studio_reveal', project_id: values[0], view: values[1] || 'design' });
    case 'browser': if (values.length !== 1) break; return command({ action: 'browser_navigate', url: values[0] });
    case 'flow-inspect': if (values.length > 1) break; return inspectFlow(executable, values[0], options);
    case 'broll-catalog': case 'broll-search': case 'broll-open': case 'broll-results':
    case 'broll-inspect': case 'broll-collect': case 'broll-resume':
      return runBrollCommand(executable, action, values, options);
    case 'browser-mode': if (values.length !== 1 || !['controlled', 'manual'].includes(values[0])) break; return command({ action: 'browser_mode', controlled: values[0] === 'controlled' });
    case 'message': if (values.length !== 1) break; return command({ action: 'message', text: values[0] });
    case 'refresh': if (values.length) break; return command({ action: 'refresh' });
    case 'snapshot': if (values.length) break; return command({ action: 'snapshot' });
    case 'watch': if (values.length > 1) break; return watch(executable, options, Number(values[0] || 0));
    case 'targets': if (values.length !== 1) break; return targets(executable, values[0]);
    case 'cdp': if (values.length !== 1) break; return call(executable, await readJson(values[0]));
    case 'screenshot': if (![2,3].includes(values.length)) break; return screenshot(executable, ...values);
    case undefined: case 'help': return { schema_version: 1, commands: ['status', 'capabilities', 'call <request.json>', 'result <request_id>', 'cancel <request_id>', 'navigate <destination>', 'panel <tab>', 'select-project <project_id>', 'studio <project_id> [design|frame|video|montage_video|timeline|text_audio_workbench|audio_workbench|audio_tts|audio_tts_generate|audio_tts_approve|audio_tts_insert|audio_tts_close]', 'browser <url>', 'broll-search <pexels|pixabay|mixkit|coverr|openverse> <query> [--orientation horizontal|vertical|square] [--resolution 4k]', 'broll-catalog', 'broll-results <site> [target_id]', 'broll-collect <site> [target_id] [--scrolls 0..5]', 'broll-open <site> <observed_asset_url>', 'broll-inspect <site> [target_id]', 'broll-resume <site> [target_id]', 'flow-inspect [target_id] [--browser-profile Personnel] [--output new.json] [--summary]', 'flow-batch-plan <lot.json>', 'browser-mode controlled|manual', 'message <text>', 'refresh', 'snapshot', 'watch [after_event_id] [--once]', 'targets <surface>', 'cdp <request.json>', 'screenshot <surface> <absolute.png>'], options: ['--agent-id', '--session-id|--window-session-id', '--browser-profile', '--orientation', '--resolution', '--limit', '--scrolls', '--output <new.json>', '--summary', '--executable'], guide: 'native/track-content-desktop/docs/agent-first/live-control.md' };
  }
  throw new Error('Arguments invalides; consulter agent-control.mjs help.');
}
try { process.stdout.write(`${JSON.stringify(await run())}\n`); }
catch (error) { process.stderr.write(`${JSON.stringify({ schema_version: 1, ok: false, error: error.message, code: error.code, candidates: error.candidates, receipt: error.receipt })}\n`); process.exitCode = 1; }
