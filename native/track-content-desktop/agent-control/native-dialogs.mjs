// Boîtes de dialogue Windows ouvertes par le logiciel : invisibles pour CDP et le pont.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { selectSession } from './core.mjs';

const script = fileURLToPath(new URL('./native-dialogs.ps1', import.meta.url));

export async function nativeDialogs(executable, options, { hwnd, button } = {}) {
  const session = await selectSession(executable, options.sessionId);
  const args = ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', script,
    '-RootProcessId', String(session.process_id)];
  if (hwnd !== undefined) {
    if (!/^\d+$/.test(hwnd) || !button) throw new Error('dialog-click attend <hwnd> <libellé exact du bouton>.');
    args.push('-Hwnd', hwnd, '-Button', button);
    if (options.text) args.push('-Text', options.text);
  }
  return new Promise((resolve, reject) => {
    const child = spawn('powershell.exe', args, { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    const output = [], errors = [];
    child.stdout.on('data', (chunk) => output.push(chunk));
    child.stderr.on('data', (chunk) => errors.push(chunk));
    child.once('error', reject);
    child.once('close', (code) => {
      const text = Buffer.concat(output).toString('utf8').trim();
      try {
        const result = JSON.parse(text);
        if (result.error) reject(new Error(result.error)); else resolve(result);
      } catch { reject(new Error(`Lecture des boîtes impossible (${code}) : ${text || Buffer.concat(errors)}`)); }
    });
  });
}
