import assert from 'node:assert/strict';
import { execFile as execFileCallback, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { copyFile, mkdir, mkdtemp, open, readFile, readdir, rm, symlink, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { promisify } from 'node:util';
import { purgeOldBundles } from './agent-update-retention.mjs';

const execFile = promisify(execFileCallback);
const windowsOnly = { skip: process.platform !== 'win32' };
const START_MENU_SHORTCUT = 'Microsoft/Windows/Start Menu/Programs/Track Content Desktop.lnk';
const bundleId = (name) => createHash('sha256').update(name).digest('hex');

async function fixture(t, names, latest) {
  const root = await mkdtemp(path.join(os.tmpdir(), 'agent-update-retention-'));
  t.after(() => rm(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }));
  const env = {
    APPDATA: path.join(root, 'Roaming'),
    LOCALAPPDATA: path.join(root, 'Local'),
    USERPROFILE: path.join(root, 'profile'),
  };
  const updatesRoot = path.join(root, 'agent-updates');
  const bundle = (name) => path.join(updatesRoot, bundleId(name));
  for (const name of names) {
    await mkdir(path.join(bundle(name), 'runtime/cef'), { recursive: true });
    await writeFile(path.join(bundle(name), 'track-content-desktop.exe'), name);
    await writeFile(path.join(bundle(name), 'runtime/cef/libcef.dll'), name);
  }
  await writeFile(path.join(updatesRoot, 'latest.json'), JSON.stringify({ bundle_id: bundleId(latest) }));
  return {
    root, env, updatesRoot, bundle,
    purge: () => purgeOldBundles({ updatesRoot, env }),
    remaining: async () => (await readdir(updatesRoot)).filter((name) => name !== 'latest.json').sort(),
  };
}

/** Real shortcuts, written through the same Windows API as Activate-DesktopShortcut.ps1. */
async function createShortcuts(shortcuts) {
  const quote = (value) => `'${value.replaceAll("'", "''")}'`;
  const commands = ['$ErrorActionPreference = "Stop"', '$shell = New-Object -ComObject WScript.Shell'];
  for (const [file, target] of shortcuts) {
    await mkdir(path.dirname(file), { recursive: true });
    commands.push(`$link = $shell.CreateShortcut(${quote(file)}); $link.TargetPath = ${quote(target)}; $link.Save()`);
  }
  await execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', commands.join('; ')], {
    windowsHide: true,
    timeout: 30_000,
  });
}

test('garde la dernière copie et celles des raccourcis, supprime les autres', windowsOnly, async (t) => {
  const f = await fixture(t, ['ancienne-1', 'ancienne-2', 'menu', 'epingle', 'bureau', 'derniere'], 'derniere');
  const links = {
    menu: path.join(f.env.APPDATA, START_MENU_SHORTCUT),
    epingle: path.join(f.env.APPDATA, 'Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar/Track Content.lnk'),
    bureau: path.join(f.env.USERPROFILE, 'Desktop/Track Content.lnk'),
  };
  await createShortcuts(Object.entries(links).map(([name, file]) => [file, path.join(f.bundle(name), 'track-content-desktop.exe')]));

  const report = await f.purge();

  assert.deepEqual(await f.remaining(), ['menu', 'epingle', 'bureau', 'derniere'].map(bundleId).sort());
  assert.deepEqual(report.removed.sort(), ['ancienne-1', 'ancienne-2'].map(bundleId).sort());
  assert.deepEqual(report.postponed, []);
  assert.deepEqual(
    Object.fromEntries(report.kept.map(({ bundle_id, reason }) => [bundle_id, reason])),
    Object.fromEntries([['derniere', 'latest.json'], ...Object.entries(links)].map(([name, reason]) => [bundleId(name), reason])),
  );
  assert.equal(await readFile(path.join(f.bundle('menu'), 'runtime/cef/libcef.dll'), 'utf8'), 'menu');
});

test('reconnaît un raccourci qui ne garde son chemin qu’en UTF-16', windowsOnly, async (t) => {
  const f = await fixture(t, ['decalage-0', 'decalage-1', 'derniere'], 'derniere');
  const desktop = path.join(f.env.USERPROFILE, 'Desktop');
  await mkdir(desktop, { recursive: true });
  for (const offset of [0, 1]) {
    const target = Buffer.from(path.join(f.bundle(`decalage-${offset}`), 'track-content-desktop.exe'), 'utf16le');
    await writeFile(path.join(desktop, `${offset}.lnk`), Buffer.concat([Buffer.alloc(offset), target]));
  }
  assert.deepEqual((await f.purge()).removed, []);
  assert.deepEqual(await f.remaining(), ['decalage-0', 'decalage-1', 'derniere'].map(bundleId).sort());
});

test('laisse intacte une copie en cours d’exécution, puis la supprime une fois fermée', windowsOnly, async (t) => {
  const f = await fixture(t, ['ouverte', 'derniere'], 'derniere');
  const executable = path.join(f.bundle('ouverte'), 'track-content-desktop.exe');
  await copyFile(process.execPath, executable);
  const program = spawn(executable, ['-e', 'console.log("ready"); setInterval(() => {}, 1000)'], {
    stdio: ['ignore', 'pipe', 'inherit'],
    windowsHide: true,
  });
  const closed = once(program, 'close');
  try {
    await once(program.stdout, 'data');
    const files = await readdir(f.bundle('ouverte'), { recursive: true });
    assert.deepEqual(await f.purge(), {
      kept: [{ bundle_id: bundleId('derniere'), reason: 'latest.json' }],
      removed: [],
      postponed: [{ bundle_id: bundleId('ouverte'), reason: 'EBUSY' }],
    });
    assert.deepEqual(await readdir(f.bundle('ouverte'), { recursive: true }), files);
  } finally {
    program.kill();
    await closed;
  }

  assert.deepEqual((await f.purge()).removed, [bundleId('ouverte')]);
  assert.deepEqual(await f.remaining(), [bundleId('derniere')]);
});

test('ne commence pas à supprimer une copie dont un fichier est ouvert', windowsOnly, async (t) => {
  const f = await fixture(t, ['lue', 'derniere'], 'derniere');
  const handle = await open(path.join(f.bundle('lue'), 'runtime/cef/libcef.dll'));
  try {
    assert.deepEqual((await f.purge()).postponed.map(({ bundle_id }) => bundle_id), [bundleId('lue')]);
    assert.deepEqual((await readdir(f.bundle('lue'))).sort(), ['runtime', 'track-content-desktop.exe']);
  } finally {
    await handle.close();
  }
});

test('ne touche ni aux runtimes nommés, ni aux jonctions, ni à ce qu’elles désignent', windowsOnly, async (t) => {
  const f = await fixture(t, ['ancienne', 'derniere'], 'derniere');
  const outside = path.join(f.root, 'dehors');
  await mkdir(outside);
  await writeFile(path.join(outside, 'precieux.txt'), 'à garder');
  await mkdir(path.join(f.updatesRoot, 'site-content-favorites-r2'));
  await symlink(outside, f.bundle('jonction'), 'junction');
  await symlink(outside, path.join(f.bundle('ancienne'), 'lien'), 'junction');

  assert.deepEqual((await f.purge()).removed, [bundleId('ancienne')]);
  assert.deepEqual(await f.remaining(), [bundleId('derniere'), bundleId('jonction'), 'site-content-favorites-r2'].sort());
  assert.deepEqual(await readdir(outside), ['precieux.txt']);
});

test('ne supprime rien si une application empaquetée a sa propre copie du raccourci', windowsOnly, async (t) => {
  const f = await fixture(t, ['ancienne', 'derniere'], 'derniere');
  const redirected = path.join(f.env.LOCALAPPDATA, 'Packages/OpenAI.Codex_test/LocalCache/Roaming', START_MENU_SHORTCUT);
  await mkdir(path.dirname(redirected), { recursive: true });
  await writeFile(redirected, 'copie privée');

  await assert.rejects(f.purge(), /copie privée du raccourci/u);
  assert.deepEqual(await f.remaining(), ['ancienne', 'derniere'].map(bundleId).sort());
});

test('ne supprime rien si latest.json est absent ou désigne une copie absente', windowsOnly, async (t) => {
  const f = await fixture(t, ['ancienne', 'autre'], 'absente');
  await assert.rejects(f.purge(), /aucune copie présente/u);
  await rm(path.join(f.updatesRoot, 'latest.json'));
  await assert.rejects(f.purge(), { code: 'ENOENT' });
  assert.deepEqual(await f.remaining(), ['ancienne', 'autre'].map(bundleId).sort());
});

test('termine une purge interrompue', windowsOnly, async (t) => {
  const f = await fixture(t, ['derniere'], 'derniere');
  await mkdir(path.join(f.updatesRoot, `.purge-${bundleId('ancienne')}`, 'runtime'), { recursive: true });
  assert.deepEqual((await f.purge()).removed, [bundleId('ancienne')]);
  assert.deepEqual(await f.remaining(), [bundleId('derniere')]);
});
