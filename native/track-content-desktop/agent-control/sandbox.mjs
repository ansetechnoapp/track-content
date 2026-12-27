// Copie d'essai du logiciel : données et médias jetables, sans toucher au vrai profil.
import { spawn } from 'node:child_process';
import { mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { startDesktop } from './start.mjs';

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
export const sandboxRoot = () => path.join(os.tmpdir(), 'track-content-sandbox');

export function sandboxPaths(name = 'essai') {
  if (!/^[a-z0-9][a-z0-9-]{0,39}$/.test(name)) {
    throw new Error('Nom d’essai attendu : minuscules, chiffres et tirets, 40 caractères au plus.');
  }
  const directory = path.join(sandboxRoot(), name);
  return {
    name,
    directory,
    record: path.join(directory, 'sandbox.json'),
    env: {
      TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(directory, 'TrackContent', 'Desktop'),
      TRACK_CONTENT_MEDIA_ROOT: path.join(directory, 'media'),
    },
  };
}

function run(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    const output = [];
    child.stdout.on('data', (chunk) => output.push(chunk));
    child.once('error', reject);
    child.once('close', (code) => resolve({ code, stdout: Buffer.concat(output).toString('utf8').trim() }));
  });
}

// Windows réattribue les numéros de processus : l'heure de démarrage lève le doute.
async function startedAt(pid) {
  const { stdout } = await run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
    `$p = Get-Process -Id ${Number(pid)} -ErrorAction SilentlyContinue; if ($p) { $p.StartTime.ToUniversalTime().Ticks }`]);
  return stdout || null;
}

export async function startSandbox(executable, name) {
  const sandbox = sandboxPaths(name);
  await mkdir(sandbox.env.TRACK_CONTENT_DESKTOP_DATA_DIR, { recursive: true });
  await mkdir(sandbox.env.TRACK_CONTENT_MEDIA_ROOT, { recursive: true });
  const started = await startDesktop(executable, { env: { ...process.env, ...sandbox.env } });
  if (started.started) {
    const record = { schema_version: 1, executable, pid: started.pid, process_started: await startedAt(started.pid) };
    await writeFile(sandbox.record, JSON.stringify(record), 'utf8');
  }
  return {
    ...started,
    sandbox: sandbox.name,
    env: sandbox.env,
    next: `Ajouter --sandbox ${sandbox.name} à chaque commande; finir par sandbox-stop ${sandbox.name}.`,
  };
}

export async function listSandboxes() {
  const names = await readdir(sandboxRoot()).catch(() => []);
  const sandboxes = [];
  for (const name of names) {
    const record = JSON.parse(await readFile(sandboxPaths(name).record, 'utf8').catch(() => 'null'));
    const running = Boolean(record) && (await startedAt(record.pid)) === record.process_started;
    sandboxes.push({ name, directory: sandboxPaths(name).directory, pid: record?.pid ?? null, running });
  }
  return { schema_version: 1, sandboxes };
}

export async function stopSandbox(name, { keep = false } = {}) {
  const sandbox = sandboxPaths(name);
  const record = JSON.parse(await readFile(sandbox.record, 'utf8').catch(() => {
    throw new Error(`Aucun essai nommé ${sandbox.name}; voir sandbox-list.`);
  }));
  const running = async () => record.process_started !== null && (await startedAt(record.pid)) === record.process_started;
  let forced = false;
  if (await running()) {
    await run('taskkill.exe', ['/PID', String(record.pid)]);
    for (let turn = 0; turn < 40 && await running(); turn += 1) await delay(500);
    if (await running()) {
      forced = true;
      await run('taskkill.exe', ['/PID', String(record.pid), '/T', '/F']);
    }
  }
  if (!keep) await rm(sandbox.directory, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  return { schema_version: 1, sandbox: sandbox.name, stopped: !(await running()), forced, data_deleted: !keep };
}
