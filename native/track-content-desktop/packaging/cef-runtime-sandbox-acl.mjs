import { execFile as execFileCallback } from 'node:child_process';
import { lstat, readdir } from 'node:fs/promises';
import { promisify } from 'node:util';
import path from 'node:path';

const execFile = promisify(execFileCallback);
const ALL_RESTRICTED_APPLICATION_PACKAGES = 'S-1-15-2-2';
const ACL_PATTERN = /(?:\*?S-1-15-2-2|ALL RESTRICTED APPLICATION PACKAGES).*?(?:\(I\))?\(RX\)/iu;

/** Allow CEF's LPAC children to read/execute only the packaged CEF runtime. */
export async function grantCefRuntimeSandboxReadAccess(directory) {
  if (process.platform !== 'win32') throw new Error('Les permissions LPAC CEF ne peuvent être préparées que sous Windows.');
  const runtime = path.resolve(directory);
  const helper = path.join(runtime, 'track-content-browser.exe');
  const [runtimeInfo, helperInfo] = await Promise.all([lstat(runtime), lstat(helper)]);
  if (!runtimeInfo.isDirectory() || runtimeInfo.isSymbolicLink() || !helperInfo.isFile() || helperInfo.isSymbolicLink()) {
    throw new Error('Le runtime CEF doit être un dossier réel contenant track-content-browser.exe.');
  }

  async function assertRegularTree(current) {
    for (const entry of await readdir(current, { withFileTypes: true })) {
      const child = path.join(current, entry.name);
      const childInfo = await lstat(child);
      if (childInfo.isSymbolicLink() || childInfo.nlink > 1) {
        throw new Error(`Le runtime CEF contient un lien ou un fichier partagé hors de sa portée : ${child}`);
      }
      if (entry.isDirectory() && childInfo.isDirectory()) await assertRegularTree(child);
      else if (!entry.isFile() || !childInfo.isFile()) {
        throw new Error(`Le runtime CEF contient une entrée spéciale non sûre : ${child}`);
      }
    }
  }
  await assertRegularTree(runtime);

  const systemRoot = process.env.SystemRoot || process.env.windir || 'C:\\Windows';
  const icacls = path.join(systemRoot, 'System32', 'icacls.exe');
  const ace = `*${ALL_RESTRICTED_APPLICATION_PACKAGES}:(OI)(CI)(RX)`;
  await execFile(icacls, [runtime, '/grant', ace, '/T', '/Q'], {
    windowsHide: true,
    timeout: 30_000,
    maxBuffer: 2 * 1024 * 1024,
  });
  const verification = await execFile(icacls, [helper], {
    windowsHide: true,
    timeout: 10_000,
    maxBuffer: 64 * 1024,
  });
  const output = `${verification.stdout || ''}\n${verification.stderr || ''}`;
  if (!ACL_PATTERN.test(output)) {
    throw new Error(`icacls n’a pas confirmé l’accès en lecture/exécution LPAC sur ${helper}.`);
  }
  return { runtime, sid: ALL_RESTRICTED_APPLICATION_PACKAGES, access: 'read-execute' };
}
