// Delete superseded Desktop bundles once Build-AgentUpdate.mjs has published a new one.
import { access, open, readFile, readdir, rename, rm } from 'node:fs/promises';
import path from 'node:path';

const BUNDLE_NAME = /^[0-9a-f]{64}$/;
const DOOMED_PREFIX = '.purge-';
const START_MENU = 'Microsoft/Windows/Start Menu';
const MAIN_SHORTCUT = `${START_MENU}/Programs/Track Content Desktop.lnk`;

const ifMissing = (fallback) => (error) => {
  if (error.code === 'ENOENT') return fallback;
  throw error;
};

async function directoryNames(directory) {
  const entries = await readdir(directory, { withFileTypes: true });
  return entries.filter((entry) => entry.isDirectory()).map((entry) => entry.name);
}

/**
 * Packaged apps such as Codex read and write a private copy of AppData. When the
 * shortcut exists there, the real one may open another bundle that we cannot see.
 */
async function assertShortcutNotRedirected(localAppData) {
  const packages = path.join(localAppData, 'Packages');
  for (const name of await readdir(packages).catch(ifMissing([]))) {
    const redirected = path.join(packages, name, 'LocalCache/Roaming', MAIN_SHORTCUT);
    if (await access(redirected).then(() => true, ifMissing(false))) {
      throw new Error(`Une copie privée du raccourci peut masquer le vrai; la contrôler puis la retirer : ${redirected}`);
    }
  }
}

/** Shortcuts the user can open: Start menu, taskbar pins and desktop. */
async function readShortcuts({ APPDATA, USERPROFILE }) {
  const places = [
    { directory: path.join(APPDATA, START_MENU), recursive: true },
    { directory: path.join(APPDATA, 'Microsoft/Internet Explorer/Quick Launch'), recursive: true },
    { directory: path.join(USERPROFILE, 'Desktop'), recursive: false },
  ];
  const shortcuts = [];
  for (const { directory, recursive } of places) {
    const entries = await readdir(directory, { recursive, withFileTypes: true }).catch(ifMissing([]));
    for (const entry of entries) {
      if (!entry.isFile() || !entry.name.toLowerCase().endsWith('.lnk')) continue;
      const file = path.join(entry.parentPath, entry.name);
      const bytes = await readFile(file);
      // A .lnk stores its target as ANSI and as UTF-16 text, at an even or odd offset.
      const text = [bytes.toString('latin1'), bytes.toString('utf16le'), bytes.toString('utf16le', 1)]
        .join('\n').toLowerCase();
      shortcuts.push({ file, text });
    }
  }
  return shortcuts;
}

/** Windows refuses write access to a running program, but lets its folder be renamed. */
async function assertNotRunning(bundle) {
  for (const entry of await readdir(bundle, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.toLowerCase().endsWith('.exe')) continue;
    const handle = await open(path.join(entry.parentPath, entry.name), 'r+');
    await handle.close();
  }
}

/**
 * Keep the bundle named by latest.json and those a shortcut opens; delete the others.
 * A bundle in use stays intact until the next publication. Throws before deleting
 * anything when the bundles to keep cannot be identified.
 */
export async function purgeOldBundles({ updatesRoot, env = process.env }) {
  const bundles = (await directoryNames(updatesRoot)).filter((name) => BUNDLE_NAME.test(name));
  const latest = JSON.parse(await readFile(path.join(updatesRoot, 'latest.json'), 'utf8')).bundle_id;
  if (!bundles.includes(latest)) throw new Error('latest.json ne désigne aucune copie présente.');
  await assertShortcutNotRedirected(env.LOCALAPPDATA);
  const shortcuts = await readShortcuts(env);

  const report = { kept: [], removed: [], postponed: [] };
  const postpone = (bundleId, error) => {
    report.postponed.push({ bundle_id: bundleId, reason: error.code ?? error.message });
  };

  for (const bundleId of bundles) {
    const reason = bundleId === latest
      ? 'latest.json'
      : shortcuts.find(({ text }) => text.includes(bundleId))?.file;
    if (reason) {
      report.kept.push({ bundle_id: bundleId, reason });
      continue;
    }
    try {
      const bundle = path.join(updatesRoot, bundleId);
      await assertNotRunning(bundle);
      // Rename first: an interrupted deletion must not leave a partial bundle under a valid name.
      await rename(bundle, path.join(updatesRoot, `${DOOMED_PREFIX}${bundleId}`));
    } catch (error) {
      postpone(bundleId, error);
    }
  }

  // Listing again also finishes a purge that was interrupted earlier.
  for (const name of await directoryNames(updatesRoot)) {
    if (!name.startsWith(DOOMED_PREFIX)) continue;
    const bundleId = name.slice(DOOMED_PREFIX.length);
    try {
      await rm(path.join(updatesRoot, name), { recursive: true, maxRetries: 3, retryDelay: 200 });
      report.removed.push(bundleId);
    } catch (error) {
      postpone(bundleId, error);
    }
  }
  return report;
}
