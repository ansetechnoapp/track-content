import assert from 'node:assert/strict';
import { execFile as execFileCallback } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdir, rm, writeFile } from 'node:fs/promises';
import test from 'node:test';
import { promisify } from 'node:util';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { grantCefRuntimeSandboxReadAccess } from './cef-runtime-sandbox-acl.mjs';

const execFile = promisify(execFileCallback);
const root = path.resolve(fileURLToPath(new URL('../../../', import.meta.url)));
const workRoot = path.join(root, 'work');

test('CEF runtime grants restricted app packages read and execute access only inside its payload', {
  skip: process.platform !== 'win32',
}, async () => {
  const directory = path.join(workRoot, `cef-runtime-acl-${randomUUID()}`);
  const nested = path.join(directory, 'locales');
  await mkdir(nested, { recursive: true });
  await writeFile(path.join(directory, 'track-content-browser.exe'), 'fixture');
  await writeFile(path.join(nested, 'en-US.pak'), 'fixture');
  try {
    const result = await grantCefRuntimeSandboxReadAccess(directory);
    assert.deepEqual(result, { runtime: directory, sid: 'S-1-15-2-2', access: 'read-execute' });
    const systemRoot = process.env.SystemRoot || process.env.windir || 'C:\\Windows';
    for (const file of [path.join(directory, 'track-content-browser.exe'), path.join(nested, 'en-US.pak')]) {
      const acl = await execFile(path.join(systemRoot, 'System32', 'icacls.exe'), [file], {
        windowsHide: true,
        timeout: 10_000,
        maxBuffer: 64 * 1024,
      });
      assert.match(`${acl.stdout}\n${acl.stderr}`, /(?:\*?S-1-15-2-2|ALL RESTRICTED APPLICATION PACKAGES).*?(?:\(I\))?\(RX\)/iu);
    }
  } finally {
    const relative = path.relative(workRoot, directory);
    assert.ok(relative && relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative));
    await rm(directory, { recursive: true, force: true });
  }
});
