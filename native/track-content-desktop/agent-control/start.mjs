import { spawn } from 'node:child_process';
import { native } from './core.mjs';

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export async function startDesktop(executable, { timeoutMs = 45_000, env = process.env } = {}) {
  const before = await native(executable, ['desktop', 'status'], { env });
  if (before.protocol !== 'track-content-desktop-live' || before.schema_version !== 1) {
    throw new Error('Binaire incompatible avec le canal Desktop live.');
  }
  if (before.sessions.length) {
    return { schema_version: 1, started: false, already_running: true, sessions: before.sessions };
  }

  const child = await new Promise((resolve, reject) => {
    const process = spawn(executable, [], {
      detached: true,
      env,
      stdio: 'ignore',
      windowsHide: false,
    });
    process.once('error', reject);
    process.once('spawn', () => resolve(process));
  });
  const pid = child.pid ?? null;
  child.unref();

  const deadline = Date.now() + timeoutMs;
  let lastError = null;
  while (Date.now() < deadline) {
    await delay(500);
    try {
      const status = await native(executable, ['desktop', 'status'], { env, timeoutMs: 5_000 });
      if (status.sessions?.length) {
        return {
          schema_version: 1,
          started: true,
          already_running: false,
          pid,
          session_ready: true,
          sessions: status.sessions,
        };
      }
      lastError = null;
    } catch (error) {
      lastError = error.message;
    }
  }
  return {
    schema_version: 1,
    started: true,
    already_running: false,
    pid,
    session_ready: false,
    message: 'La fenêtre est lancée, mais aucune session live n’a répondu en '
      + timeoutMs + ' ms.' + (lastError ? ' Dernière erreur : ' + lastError : ''),
  };
}
