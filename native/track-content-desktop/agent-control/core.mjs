import { spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { access, mkdir, open, readFile, stat, unlink, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const desktopRoot = fileURLToPath(new URL('../', import.meta.url));
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const PROJECT_CONTEXT_POLICY = Object.freeze({
  navigate: 'global',
  select_project: 'explicit-project',
  studio_reveal: 'explicit-project',
  studio_timeline: 'explicit-project',
  studio_preview: 'explicit-project',
  studio_proposal_preview: 'explicit-project',
  studio_assemble_broll: 'explicit-project',
  studio_render_control: 'explicit-project',
  canvas_renderer_acquire: 'explicit-project',
  canvas_renderer_authorize: 'explicit-project',
  canvas_renderer_quarantine: 'explicit-project',
  canvas_renderer_release: 'explicit-project',
  panel: 'global',
  browser_control: 'global',
  browser_navigate: 'global',
  browser_navigate_in_session: 'explicit-browser-session',
  browser_mode: 'global',
  refresh: 'global',
  snapshot: 'global',
  input: 'current-project',
  message: 'global',
});

export function withExpectedProjectContext(input, sessionState) {
  if (!input || typeof input !== 'object' || Array.isArray(input)) throw new Error('Une demande JSON objet est requise.');
  const action = input.command?.action;
  // A message is deliberately global; its optional project_id labels that event.
  // Studio/project selection and browser-session commands already carry an
  // explicit target. Only native input acts on the currently displayed UI.
  const policy = Object.hasOwn(PROJECT_CONTEXT_POLICY, action) ? PROJECT_CONTEXT_POLICY[action] : undefined;
  if (!policy) throw new Error('Commande Desktop sans politique de contexte connue.');
  if (policy !== 'current-project') return input;

  if (Object.prototype.hasOwnProperty.call(input, 'expected_project_id')) {
    if (input.expected_project_id === null || input.expected_project_id === undefined) {
      throw new Error('Une commande input contextuelle ne peut pas désactiver expected_project_id.');
    }
    if (typeof input.expected_project_id !== 'string') throw new Error('expected_project_id doit être une chaîne.');
    return input;
  }

  if (!sessionState || typeof sessionState !== 'object' || Array.isArray(sessionState)
      || !Object.prototype.hasOwnProperty.call(sessionState, 'project_id')) {
    throw new Error('Contexte projet absent du snapshot de session; commande input refusée.');
  }
  const projectId = sessionState.project_id;
  if (projectId === null || projectId === '') return { ...input, expected_project_id: '' };
  if (typeof projectId !== 'string' || !projectId.trim()) {
    throw new Error('Contexte projet invalide dans le snapshot de session; commande input refusée.');
  }
  return { ...input, expected_project_id: projectId };
}

export function unconfirmedSessionEffectError(receipt) {
  if (!receipt || receipt.session_live !== false || !['queued', 'running'].includes(receipt.status)) return null;
  const requestLabel = receipt.request_id ? ` ${receipt.request_id}` : '';
  const error = new Error(
    `Session Desktop non confirmée; la commande${requestLabel} reste ${receipt.status} et son effet est indéterminé. Vérifier le reçu, les événements et l’état avant toute reprise.`,
  );
  error.receipt = receipt;
  return error;
}

// Lue dans le moteur lui-même : une constante recopiée ici a déjà bloqué tout le pilotage.
export async function cefProtocolVersion() {
  const source = await readFile(path.join(desktopRoot, 'browser-runtime/src/protocol.rs'), 'utf8');
  const version = Number(/PROTOCOL_VERSION: u32 = (\d+);/.exec(source)?.[1]);
  if (!Number.isInteger(version)) throw new Error('Version du protocole CEF introuvable dans browser-runtime/src/protocol.rs.');
  return version;
}

export async function findExecutable(explicit) {
  const injected = process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE || process.env.TRACK_CONTENT_DESKTOP_EXE;
  let update;
  if (!explicit && !injected) {
    try {
      const updates = path.join(desktopRoot, 'target/agent-updates');
      const record = JSON.parse(await readFile(path.join(updates, 'latest.json'), 'utf8'));
      const relative = path.relative(path.join(desktopRoot, 'target/agent-updates'), record.executable);
      if (record.schema_version !== 2 || record.protocol_version !== 5
          || !/^[0-9a-f]{64}$/.test(record.bundle_id || '')
          || path.basename(path.dirname(record.executable)) !== record.bundle_id
          || !relative || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)
          || path.basename(record.executable) !== 'track-content-desktop.exe') {
        throw new Error('Pointeur de bundle Desktop invalide ou incompatible.');
      }
      const bundleDirectory = path.dirname(record.executable);
      const bundlePath = path.join(bundleDirectory, 'bundle.json');
      const runtimePath = path.join(bundleDirectory, 'runtime/cef/154.0.34/runtime.json');
      if (path.resolve(record.bundle_manifest) !== path.resolve(bundlePath)
          || path.resolve(record.runtime_manifest) !== path.resolve(runtimePath)) {
        throw new Error('Les chemins du bundle Desktop ne correspondent pas à son manifeste.');
      }
      const [bundleBytes, runtimeBytes] = await Promise.all([readFile(bundlePath), readFile(runtimePath)]);
      const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
      const bundle = JSON.parse(bundleBytes.toString('utf8'));
      const runtime = JSON.parse(runtimeBytes.toString('utf8'));
      const expectedCefProtocol = await cefProtocolVersion();
      const staleCefProtocol = Number.isInteger(runtime.protocol_version) && runtime.protocol_version < expectedCefProtocol;
      if (bundle.schema_version !== 1 || bundle.protocol_version !== 5
          || bundle.bundle_id !== record.bundle_id
          || bundle.executable?.name !== 'track-content-desktop.exe'
          || bundle.executable?.sha256 !== record.sha256
          || bundle.runtime?.path !== 'runtime/cef/154.0.34/runtime.json'
          || bundle.runtime?.sha256 !== record.runtime_manifest_sha256
          || hash(bundleBytes) !== record.bundle_manifest_sha256
          || hash(runtimeBytes) !== record.runtime_manifest_sha256
          || runtime.schema_version !== 2 || (!staleCefProtocol && runtime.protocol_version !== expectedCefProtocol)
          || runtime.cef !== '154.0.34' || runtime.chromium !== '154.0.8037.98'
          || runtime.proprietary_codecs !== true || runtime.ffmpeg_branding !== 'Chrome'
          || !String(runtime.cef_distribution || '').startsWith('cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal')
          || !runtime.files?.['track-content-browser.exe']
          || !runtime.files?.['track-content-browser.dll']
          || !runtime.files?.['libcef.dll']) {
        throw new Error('Le manifeste Desktop et le manifeste CEF ne forment pas un bundle compatible.');
      }
      if (!staleCefProtocol) {
        await Promise.all([
          access(record.executable),
          access(path.join(bundleDirectory, 'runtime/cef/154.0.34/track-content-browser.exe')),
          access(path.join(bundleDirectory, 'runtime/cef/154.0.34/track-content-browser.dll')),
          access(path.join(bundleDirectory, 'runtime/cef/154.0.34/libcef.dll')),
        ]);
        update = record.executable;
      }
    } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  const debugExecutable = path.join(desktopRoot, 'target/debug/track-content-desktop.exe');
  let orderedUpdateAndDebug = [update, debugExecutable].filter(Boolean);
  if (update) {
    try {
      const [updateStat, debugStat] = await Promise.all([stat(update), stat(debugExecutable)]);
      if (debugStat.mtimeMs > updateStat.mtimeMs) {
        orderedUpdateAndDebug = [debugExecutable, update];
      }
    } catch { /* Keep default order when debug binary is absent. */ }
  }
  const candidates = explicit ? [explicit] : [injected,
    ...orderedUpdateAndDebug,
    path.join(desktopRoot, 'track-content-desktop.exe'),
    path.join(desktopRoot, '../../track-content-desktop.exe'),
    process.env.LOCALAPPDATA && path.join(process.env.LOCALAPPDATA, 'Programs/TrackContentDesktop/track-content-desktop.exe')].filter(Boolean);
  for (const candidate of candidates) {
    if (!path.isAbsolute(candidate)) throw new Error('Le chemin du binaire Desktop doit être absolu.');
    try { await access(candidate); return candidate; } catch { /* Try the next known layout. */ }
  }
  throw new Error('Binaire Desktop absent; compiler dans le dépôt ou fournir --executable <chemin absolu>.');
}

export async function native(executable, args, { timeoutMs = 40_000, env = process.env } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(executable, ['--compact', ...args], { env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    const output = [], errors = []; let bytes = 0, errorBytes = 0, failure;
    const stop = (error) => { failure ||= error; child.kill(); };
    const timer = setTimeout(() => stop(new Error('La commande CLI a dépassé son délai.')), timeoutMs);
    child.stdout.on('data', (chunk) => { bytes += chunk.length; if (bytes > 4 * 1024 * 1024) stop(new Error('Sortie CLI supérieure à 4 Mio.')); else output.push(chunk); });
    child.stderr.on('data', (chunk) => { errorBytes += chunk.length; if (errorBytes > 512 * 1024) stop(new Error('Diagnostic CLI supérieur à 512 Kio.')); else errors.push(chunk); });
    child.on('error', (error) => { clearTimeout(timer); reject(error); });
    child.on('close', (code) => {
      clearTimeout(timer);
      if (failure) return reject(failure);
      const stdout = Buffer.concat(output).toString('utf8'), stderr = Buffer.concat(errors).toString('utf8');
      if (code !== 0) {
        let detail = stderr.trim(); try { detail = JSON.parse(detail).error?.message || detail; } catch { /* Keep the original diagnostic. */ }
        return reject(new Error(detail || `CLI interrompue (${code}).`));
      }
      try { resolve(JSON.parse(stdout)); } catch (error) { reject(new Error(`Réponse CLI JSON illisible : ${error.message}`)); }
    });
  });
}

export async function selectSession(executable, requested) {
  const status = await retryTransientDatabaseBusy(() => native(executable, ['desktop', 'status']));
  if (status.protocol !== 'track-content-desktop-live' || status.schema_version !== 1) throw new Error('Binaire incompatible avec le canal Desktop live.');
  if (requested) {
    const session = status.sessions.find((value) => value.session_id === requested);
    if (!session) throw new Error('Session Desktop absente ou expirée.');
    if (session.state.live_contract_revision !== 1) throw new Error('Cette fenêtre utilise une version précédente du pont; relancer le binaire courant avant de la piloter.');
    return session;
  }
  if (status.sessions.length !== 1) throw new Error(status.sessions.length ? 'Plusieurs fenêtres sont ouvertes; fournir --session-id.' : 'Aucune fenêtre Desktop accessible. Ouvrir le binaire courant.');
  if (status.sessions[0].state.live_contract_revision !== 1) throw new Error('Cette fenêtre utilise une version précédente du pont; relancer le binaire courant avant de la piloter.');
  return status.sessions[0];
}

async function retryTransientDatabaseBusy(operation, timeoutMs = 15_000) {
  const deadline = Date.now() + timeoutMs;
  let waitMs = 100;
  while (true) {
    try { return await operation(); }
    catch (error) {
      if (!/database is (?:locked|busy)/iu.test(error?.message || '') || Date.now() >= deadline) throw error;
      await delay(waitMs);
      waitMs = Math.min(waitMs * 2, 1_000);
    }
  }
}

export async function readJson(file) {
  const handle = await open(file, 'r');
  try {
    const buffer = Buffer.alloc(128 * 1024 + 1); let offset = 0;
    while (offset < buffer.length) {
      const { bytesRead } = await handle.read(buffer, offset, buffer.length - offset, null);
      if (!bytesRead) break; offset += bytesRead;
    }
    if (offset > 128 * 1024) throw new Error('Demande JSON supérieure à 128 Kio.');
    return JSON.parse(buffer.subarray(0, offset).toString('utf8').replace(/^\uFEFF/, ''));
  } finally { await handle.close(); }
}

export function defaultAgentCommandTimeoutMs(input) {
  const action = input?.command?.action;
  return ['studio_preview', 'studio_proposal_preview', 'studio_assemble_broll'].includes(action) ? 180_000 : 15_000;
}

export async function submit(executable, input, options = {}) {
  if (!input || typeof input !== 'object' || Array.isArray(input)) throw new Error('Une demande JSON objet est requise.');
  const timeoutMs = Number(options.timeoutMs ?? defaultAgentCommandTimeoutMs(input));
  const maxTimeoutMs = ['studio_preview', 'studio_proposal_preview', 'studio_assemble_broll'].includes(input.command?.action) ? 180_000 : 60_000;
  if (!Number.isSafeInteger(timeoutMs) || timeoutMs < 1_000 || timeoutMs > maxTimeoutMs) {
    throw new Error(`timeoutMs doit être compris entre 1000 et ${maxTimeoutMs}.`);
  }
  const session = await selectSession(executable, input.session_id || options.sessionId);
  if (input.command?.action === 'studio_reveal' && !session.state.studio) {
    throw new Error('Cette fenêtre doit charger la mise à jour Studio avant sa révélation pilotée; les dépôts métier restent disponibles.');
  }
  const contextualInput = withExpectedProjectContext(input, session.state);
  const request = {
    schema_version: 1,
    request_id: randomUUID(),
    timeout_ms: timeoutMs,
    agent_id: options.agentId || 'local-agent',
    ...contextualInput,
    session_id: session.session_id,
  };
  const dataRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || (process.env.USERPROFILE && path.join(process.env.USERPROFILE, '.track-content/TrackContent/Desktop'));
  if (!dataRoot || !path.isAbsolute(dataRoot)) throw new Error('Profil Desktop local introuvable.');
  const directory = path.join(dataRoot, 'agent-requests'); await mkdir(directory, { recursive: true });
  const temporary = path.join(directory, `${randomUUID()}.json`);
  let receipt, primaryError;
  try {
    await writeFile(temporary, JSON.stringify(request), { flag: 'wx', mode: 0o600 });
    receipt = await native(executable, ['desktop', 'command', temporary]);
  } catch (error) { primaryError = error; throw error; }
  finally { await unlink(temporary).catch((error) => { if (error.code !== 'ENOENT') throw new Error(`${primaryError ? `${primaryError.message}; ` : ''}Nettoyage du fichier de commande ${temporary} : ${error.message}`, { cause: primaryError || error }); }); }
  const deadline = Date.now() + timeoutMs + 2_000;
  while (['queued', 'running'].includes(receipt.status)) {
    const sessionError = unconfirmedSessionEffectError(receipt);
    if (sessionError) throw sessionError;
    if (Date.now() > deadline) {
      const error = new Error(`Commande ${request.request_id} sans accusé final; relire desktop result avant toute reprise.`);
      error.receipt = receipt; throw error;
    }
    await delay(200); receipt = await native(executable, ['desktop', 'result', request.request_id]);
  }
  if (receipt.status !== 'completed') { const error = new Error(receipt.result?.error || 'Commande refusée.'); error.receipt = receipt; throw error; }
  return receipt;
}

export async function watch(executable, options, after = 0, emit = (value) => process.stdout.write(`${JSON.stringify(value)}\n`)) {
  if (!Number.isSafeInteger(after) || after < 0) throw new Error('Curseur d’événements invalide.');
  const session = await selectSession(executable, options.sessionId);
  for (;;) {
    const page = await native(executable, ['desktop', 'events', session.session_id, String(after), '30000']);
    for (const event of page.events) emit({ schema_version: 1, session_id: session.session_id, ...event });
    after = page.next_event_id;
    if (!page.session_live || options.once) return { session_id: session.session_id, next_event_id: after, session_live: page.session_live };
  }
}
