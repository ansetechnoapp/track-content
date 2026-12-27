import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { desktopRelative, desktopRoot } from "../desktop-root.mjs";

function candidateSessionFiles(repoRoot) {
  const candidates = [];
  if (process.env.TRACK_CONTENT_DESKTOP_DATA_DIR) {
    candidates.push(path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, 'ui-v2-session.json'));
  }
  const home = os.homedir();
  candidates.push(path.join(home, '.track-content', 'TrackContentDesktop', 'ui-v2-session.json'));
  const localAppData = process.env.LOCALAPPDATA;
  if (localAppData) {
    candidates.push(path.join(localAppData, 'TrackContentDesktop', 'ui-v2-session.json'));
  }
  candidates.push(path.join(repoRoot, 'work', 'ui-v2-session.json'));
  return candidates;
}

async function isBridgeAlive(entryUrl) {
  try {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 1500);
    const res = await fetch(entryUrl, { signal: controller.signal });
    clearTimeout(timer);
    return res.ok;
  } catch {
    return false;
  }
}

export async function discoverLiveBridge(repoRoot) {
  for (const file of candidateSessionFiles(repoRoot)) {
    if (!fs.existsSync(file)) continue;
    try {
      const data = JSON.parse(fs.readFileSync(file, 'utf8'));
      if (data?.entry_url && (await isBridgeAlive(data.entry_url))) {
        return {
          mode: 'live-session',
          pid: data.pid,
          port: data.port,
          token: data.token,
          entryUrl: data.entry_url,
          async close() {},
        };
      }
    } catch {
      // stale or malformed receipt
    }
  }
  return null;
}

export function findDesktopExecutable(repoRoot, explicitExe) {
  if (explicitExe) {
    if (!fs.existsSync(explicitExe)) {
      throw new Error(`Exécutable Desktop introuvable : ${explicitExe}`);
    }
    return explicitExe;
  }
  const targetDir = path.join(desktopRoot(repoRoot), 'target');
  const candidates = [
    path.join(targetDir, 'debug', 'track-content-desktop-agent-update.exe'),
    path.join(targetDir, 'debug', 'track-content-desktop.exe'),
    path.join(targetDir, 'release', 'track-content-desktop.exe'),
  ];
  const existing = candidates
    .filter((p) => fs.existsSync(p))
    .map((p) => ({ path: p, mtimeMs: fs.statSync(p).mtimeMs }))
    .sort((a, b) => b.mtimeMs - a.mtimeMs);

  if (existing.length === 0) {
    throw new Error(
      `Aucun binaire Track Content Desktop trouvé. Compilez avec : cargo build --manifest-path ${desktopRelative(repoRoot)}/Cargo.toml --bin track-content-desktop-agent-update`,
    );
  }
  return existing[0].path;
}

/** `env` s'ajoute à l'environnement du pont lancé ici; il est sans effet sur une session live réutilisée. */
export async function acquireUiBridge({ repoRoot, executable, preferLive = true, devUrl = null, env = null } = {}) {
  if (preferLive && !devUrl) {
    const live = await discoverLiveBridge(repoRoot);
    if (live) return live;
  }

  const exe = findDesktopExecutable(repoRoot, executable);
  const args = ['--ui-bridge-only'];
  if (devUrl) args.push(`--ui-v2-dev-url=${devUrl}`);

  const child = spawn(exe, args, {
    cwd: repoRoot,
    env: env ? { ...process.env, ...env } : process.env,
    stdio: ['pipe', 'pipe', 'pipe'],
    windowsHide: true,
  });

  let stderrBuf = '';
  child.stderr.on('data', (chunk) => {
    stderrBuf += chunk.toString('utf8');
  });

  const info = await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      reject(new Error(`Timeout démarrage pont UI v2 (${exe}).\n${stderrBuf}`));
    }, 20_000);

    const rl = readline.createInterface({ input: child.stdout });
    rl.on('line', (line) => {
      const trimmed = line.trim();
      if (!trimmed.startsWith('{')) return;
      try {
        const parsed = JSON.parse(trimmed);
        if (parsed.ok && parsed.entry_url) {
          clearTimeout(timeout);
          rl.close();
          resolve(parsed);
        }
      } catch {
        // ignore non-JSON log lines
      }
    });

    child.once('exit', (code) => {
      clearTimeout(timeout);
      rl.close();
      reject(new Error(`Le pont UI v2 s’est arrêté prématurément (code ${code}).\n${stderrBuf}`));
    });
  });

  return {
    mode: 'bridge-only',
    executable: exe,
    pid: info.pid,
    port: info.port,
    token: info.token,
    entryUrl: info.entry_url,
    async close() {
      try {
        child.stdin.end();
      } catch {
        // ignore
      }
      await new Promise((resolve) => {
        const timer = setTimeout(() => {
          try {
            child.kill();
          } catch {
            // ignore
          }
          resolve();
        }, 1500);
        child.once('exit', () => {
          clearTimeout(timer);
          resolve();
        });
      });
    },
  };
}
