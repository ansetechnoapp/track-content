// Build from the single source tree while the current GUI remains open.
import { mkdir, readFile, writeFile, rename, copyFile, stat } from 'node:fs/promises';
import { createHash, randomUUID } from 'node:crypto';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runLocalCommand } from '../../../tools/local-process.mjs';
import { withResourceLease } from '../../../tools/resource-scheduler.mjs';

if (process.argv.slice(2).some((value) => !['--diagnostics','--activate'].includes(value))) throw new Error('Options : --diagnostics, --activate.');
const root = fileURLToPath(new URL('../../../', import.meta.url));
const desktop = path.join(root, 'native/track-content-desktop');
const args = ['build', '--locked', '--offline', '--jobs', '1', '--manifest-path', path.join(desktop, 'Cargo.toml'), '--bin', 'track-content-desktop-agent-update'];
if (process.argv.includes('--diagnostics')) args.push('--features', 'gui-diagnostics');
const resources = { memoryMiB: 3072, cpuThreads: 1, locks: ['cargo-target:native-track-content-desktop'] };
await withResourceLease(resources, async () => {
const result = await runLocalCommand('cargo', args, { cwd: root, resources, timeoutMs: 600000, maxStdoutBytes: 2 * 1024 * 1024 });
process.stderr.write(result.stderr);
if (result.code !== 0) { process.exitCode = result.code; }
else {
  const built = path.join(desktop, 'target/debug/track-content-desktop-agent-update.exe');
  const digest = createHash('sha256').update(await readFile(built)).digest('hex');
  const updates = path.join(desktop, 'target/agent-updates');
  const version = path.join(updates, digest);
  await mkdir(version, { recursive: true });
  const executable = path.join(version, 'track-content-desktop.exe');
  try { await copyFile(built, executable, 1); }
  catch (error) { if (error.code !== 'EEXIST') throw error; }
  if (createHash('sha256').update(await readFile(executable)).digest('hex') !== digest) throw new Error('Le binaire publié ne correspond pas au binaire compilé.');
  const record = { schema_version: 1, executable, sha256: digest, bytes: (await stat(executable)).size, built_at: new Date().toISOString(), diagnostics: process.argv.includes('--diagnostics'), restart_required_to_load_new_code: true, source_tree: root };
  if (process.argv.includes('--activate')) {
    const canonical = path.join(desktop, 'target/debug/track-content-desktop.exe');
    const staged = path.join(desktop, `target/debug/agent-activate-${randomUUID()}.exe`);
    await copyFile(executable, staged, 1);
    try { await rename(staged, canonical); record.default_activation = 'activated'; record.default_executable = canonical; }
    catch (error) {
      await import('node:fs/promises').then(({unlink}) => unlink(staged));
      if (!['EACCES','EPERM','EBUSY'].includes(error.code)) throw error;
      record.default_activation = 'blocked_by_open_executable'; record.activation_error = error.message;
    }
  }
  const temporary = path.join(updates, `${randomUUID()}.json`);
  await writeFile(temporary, JSON.stringify(record, null, 2), { flag: 'wx' });
  await rename(temporary, path.join(updates, 'latest.json'));
  process.stdout.write(`${JSON.stringify(record)}\n`);
}
});
