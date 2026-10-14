#!/usr/bin/env node
// Local control only. Business execution remains in the shared registry/scheduler.
import { findExecutable, native, readJson, submit, watch } from './agent-control/core.mjs';
import { call, targets, screenshot } from './agent-control/cdp.mjs';

const options = {}, args = [];
for (let index = 2; index < process.argv.length; index++) {
  const argument = process.argv[index];
  if (argument === '--once') { options.once = true; continue; }
  const key = { '--executable': 'executable', '--agent-id': 'agentId', '--session-id': 'sessionId' }[argument];
  if (key) { const value = process.argv[++index]; if (!value) { options.parseError = `Valeur manquante : ${argument}.`; break; } options[key] = value; }
  else args.push(argument);
}

async function run() {
  if (options.parseError) throw new Error(options.parseError);
  const executable = await findExecutable(options.executable);
  const [action, ...values] = args;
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
    case 'browser-mode': if (values.length !== 1 || !['controlled', 'manual'].includes(values[0])) break; return command({ action: 'browser_mode', controlled: values[0] === 'controlled' });
    case 'message': if (values.length !== 1) break; return command({ action: 'message', text: values[0] });
    case 'refresh': if (values.length) break; return command({ action: 'refresh' });
    case 'snapshot': if (values.length) break; return command({ action: 'snapshot' });
    case 'watch': if (values.length > 1) break; return watch(executable, options, Number(values[0] || 0));
    case 'targets': if (values.length !== 1) break; return targets(executable, values[0]);
    case 'cdp': if (values.length !== 1) break; return call(executable, await readJson(values[0]));
    case 'screenshot': if (![2,3].includes(values.length)) break; return screenshot(executable, ...values);
    case undefined: case 'help': return { schema_version: 1, commands: ['status', 'capabilities', 'call <request.json>', 'result <request_id>', 'cancel <request_id>', 'navigate <destination>', 'panel <tab>', 'select-project <project_id>', 'studio <project_id> [design|frame|video|timeline]', 'browser <url>', 'browser-mode controlled|manual', 'message <text>', 'refresh', 'snapshot', 'watch [after_event_id] [--once]', 'targets <surface>', 'cdp <request.json>', 'screenshot <surface> <absolute.png>'], options: ['--agent-id', '--session-id', '--executable'], guide: 'native/track-content-desktop/docs/agent-first/live-control.md' };
  }
  throw new Error('Arguments invalides; consulter agent-control.mjs help.');
}
try { process.stdout.write(`${JSON.stringify(await run())}\n`); }
catch (error) { process.stderr.write(`${JSON.stringify({ schema_version: 1, ok: false, error: error.message, receipt: error.receipt })}\n`); process.exitCode = 1; }
