// Façade de compatibilité `agent-control.mjs browser-ensure` :
// - En production (aucun mock injecté), délègue directement à la CLI Rust native
//   `track-content-desktop browser ensure` (source de vérité unique, incluant `--restart`).
// - Conserve les helpers exportés et le chemin injectable pour `tests/browser-ensure.test.mjs`.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { native, selectSession, submit } from './core.mjs';
import { targets } from './cdp.mjs';
import { startDesktop } from './start.mjs';

const DEFAULT_TIMEOUT_MS = 90_000;
const MIN_TIMEOUT_MS = 15_000;
const MAX_TIMEOUT_MS = 180_000;
const DEFAULT_PROFILE_NAME = 'Personnel';
const DEFAULT_WAKE_URL = 'https://www.google.com/';

const defaultDelay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export function parseTimeoutMs(value, fallback = DEFAULT_TIMEOUT_MS) {
  if (value === undefined || value === null || value === '') return fallback;
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed) || parsed < MIN_TIMEOUT_MS || parsed > MAX_TIMEOUT_MS) {
    throw new Error(`--timeout-ms doit être compris entre ${MIN_TIMEOUT_MS} et ${MAX_TIMEOUT_MS}.`);
  }
  return parsed;
}

export function normalizeTargetUrl(rawUrl) {
  if (!rawUrl) return null;
  const parsed = new URL(rawUrl);
  if (!['http:', 'https:'].includes(parsed.protocol) || parsed.username || parsed.password) {
    throw new Error('URL HTTP/HTTPS sans identifiants intégrés requise.');
  }
  return parsed.toString();
}

function buildNativeEnsureArgs(options = {}) {
  const args = ['browser', 'ensure'];
  const url = normalizeTargetUrl(options.url);
  if (url) args.push('--url', url);
  if (options.browserProfile) args.push('--session', String(options.browserProfile));
  if (options.sessionId) args.push('--window-session-id', String(options.sessionId));
  if (options.background) args.push('--background');
  if (options.reveal) args.push('--reveal');
  if (options.force) args.push('--force');
  if (options.restart) args.push('--restart');
  args.push('--timeout-ms', String(parseTimeoutMs(options.timeoutMs)));
  return args;
}

function adaptNativeEnsureResult(executable, raw, requestedUrl) {
  if (!raw || typeof raw !== 'object') {
    throw new Error('Réponse vide de `browser ensure` natif.');
  }
  if (!raw.ok) {
    return {
      schema_version: 1,
      ok: false,
      status: raw.status === 'human_verification_required' ? 'manual_handoff' : raw.status || 'error',
      human_gate: raw.gate || null,
      session_id: raw.session_id || null,
      message: raw.message || 'Le navigateur demande une intervention humaine.',
    };
  }
  const activeTarget = raw.active_target || null;
  const redirectedToLogin = Boolean(
    requestedUrl &&
      activeTarget?.url &&
      (() => {
        try {
          return new URL(activeTarget.url).hostname === 'accounts.google.com';
        } catch {
          return false;
        }
      })(),
  );
  return {
    schema_version: 1,
    ok: true,
    status: redirectedToLogin ? 'login_required' : raw.status || 'ready',
    action_taken: raw.action_taken || 'reused',
    forced_recovery: raw.forced_recovery ?? null,
    executable,
    session_id: raw.session_id || null,
    browser_profile: raw.browser_session_id
      ? { id: raw.browser_session_id, name: raw.browser_session_id }
      : null,
    cdp_endpoint: raw.endpoint || null,
    targets_count: raw.targets_count ?? (Array.isArray(raw.targets) ? raw.targets.length : 0),
    matched_target: activeTarget
      ? { id: activeTarget.id, title: activeTarget.title, url: activeTarget.url }
      : null,
    targets: Array.isArray(raw.targets)
      ? raw.targets.map((t) => ({ id: t.id, title: t.title, url: t.url }))
      : [],
  };
}

function execPowerShell(script, timeoutMs = 10_000) {
  return new Promise((resolve, reject) => {
    const child = spawn(
      'powershell.exe',
      ['-NoProfile', '-NonInteractive', '-Command', script],
      { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] },
    );
    const out = [];
    const err = [];
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error('Délai dépassé lors de la requête processus Windows.'));
    }, timeoutMs);
    child.stdout.on('data', (chunk) => out.push(chunk));
    child.stderr.on('data', (chunk) => err.push(chunk));
    child.on('error', (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on('close', (code) => {
      clearTimeout(timer);
      if (code !== 0) {
        return reject(new Error(Buffer.concat(err).toString('utf8').trim() || `PowerShell code ${code}`));
      }
      resolve(Buffer.concat(out).toString('utf8').trim());
    });
  });
}

function isTrackContentExecutablePath(executablePath, expectedDesktopExe) {
  if (!executablePath) return false;
  const normalized = path.resolve(executablePath).toLowerCase();
  if (expectedDesktopExe && normalized === path.resolve(expectedDesktopExe).toLowerCase()) {
    return true;
  }
  const parentDir = path.dirname(normalized);
  return (
    parentDir.includes('track_content') ||
    parentDir.includes('track-content') ||
    parentDir.includes('trackcontent')
  );
}

export async function listTrackContentProcesses(expectedDesktopExe = null) {
  if (process.platform !== 'win32') return [];
  const raw = await execPowerShell(
    "Get-CimInstance Win32_Process -Filter \"Name='track-content-desktop.exe' OR Name='track-content-browser.exe'\" | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath | ConvertTo-Json -Compress",
  );
  if (!raw) return [];
  const parsed = JSON.parse(raw);
  const rows = Array.isArray(parsed) ? parsed : [parsed];
  return rows
    .filter((row) => Number.isSafeInteger(Number(row?.ProcessId)))
    .map((row) => ({
      pid: Number(row.ProcessId),
      parent_pid: Number(row.ParentProcessId || 0),
      name: String(row.Name || '').toLowerCase(),
      executable_path: row.ExecutablePath ? String(row.ExecutablePath) : null,
    }))
    .filter((row) => isTrackContentExecutablePath(row.executable_path, expectedDesktopExe));
}

function runTaskkill(pid) {
  return new Promise((resolve) => {
    const child = spawn('taskkill.exe', ['/PID', String(pid), '/T', '/F'], {
      windowsHide: true,
      stdio: 'ignore',
    });
    child.on('error', () => resolve(false));
    child.on('close', (code) => resolve(code === 0));
  });
}

export async function stopTrackContentProcessesForced(processes, deps = {}) {
  const listFn = deps.listProcesses || listTrackContentProcesses;
  const wait = deps.delay || defaultDelay;
  const killPid = deps.killPid || runTaskkill;
  const closeMainWindow =
    deps.closeMainWindow ||
    (async (pids) => {
      if (!pids.length || process.platform !== 'win32') return;
      await execPowerShell(
        `Get-Process -Id ${pids.join(',')} -ErrorAction SilentlyContinue | ForEach-Object { if ($_.MainWindowHandle -ne 0) { $_.CloseMainWindow() | Out-Null } }`,
      ).catch(() => {});
    });

  if (!processes.length) return { closed_pids: [], forced_pids: [] };
  const verifiedPids = new Set(processes.map((item) => item.pid));
  const desktopPids = processes.filter((p) => p.name === 'track-content-desktop.exe').map((p) => p.pid);
  await closeMainWindow(desktopPids);

  const closedPids = [];
  const forcedPids = [];
  const gracefulDeadline = Date.now() + 3_500;
  let remaining = processes;
  while (Date.now() < gracefulDeadline) {
    await wait(250);
    remaining = (await listFn()).filter((item) => verifiedPids.has(item.pid));
    if (!remaining.length) {
      return { closed_pids: desktopPids, forced_pids: [] };
    }
  }

  for (const proc of remaining) {
    await killPid(proc.pid);
    forcedPids.push(proc.pid);
  }
  const killDeadline = Date.now() + 5_000;
  while (Date.now() < killDeadline) {
    await wait(250);
    const stillAlive = (await listFn()).filter((item) => verifiedPids.has(item.pid));
    if (!stillAlive.length) {
      return { closed_pids: closedPids, forced_pids: forcedPids };
    }
  }
  throw new Error(
    `Impossible d’arrêter proprement certains processus Track Content (${remaining.map((p) => p.pid).join(', ')}).`,
  );
}

export function resolveBrowserProfile(browserProfiles, requestedName) {
  const sessions = browserProfiles?.sessions;
  if (!Array.isArray(sessions) || !sessions.length) {
    if (!requestedName || String(requestedName).trim().toLowerCase() === 'personnel' || String(requestedName).trim().toLowerCase() === 'default') {
      return { id: 'default', name: DEFAULT_PROFILE_NAME };
    }
    return null;
  }
  if (!requestedName) {
    return (
      sessions.find((s) => s.id === browserProfiles.active_session_id) ||
      sessions.find((s) => s.name === DEFAULT_PROFILE_NAME) ||
      sessions[0]
    );
  }
  const wanted = String(requestedName).trim().toLowerCase();
  const match = sessions.find(
    (s) => String(s.id || '').toLowerCase() === wanted || String(s.name || '').trim().toLowerCase() === wanted,
  );
  if (!match) {
    throw new Error(`Profil navigateur « ${requestedName} » introuvable dans browser_profiles.`);
  }
  return match;
}

export function detectActiveHumanGate(sessionState) {
  const browser = sessionState?.browser;
  const pages = Array.isArray(browser?.pages) ? browser.pages : [];
  const activePage = pages.find((p) => p?.id === browser?.activePageId) || null;
  const urlStr = activePage?.url || browser?.flow?.requested_url || '';
  const titleStr = String(activePage?.title || '').trim().replace(/[.…!]+$/, '').trim().toLowerCase();
  if (urlStr) {
    try {
      const parsed = new URL(urlStr);
      if (parsed.protocol === 'http:' || parsed.protocol === 'https:') {
        if (parsed.hostname === 'accounts.google.com') return 'google_login';
        if (parsed.pathname.startsWith('/cdn-cgi/challenge-platform/')) return 'security_challenge';
      }
    } catch {
      // ignore invalid URL
    }
  }
  if (
    ['just a moment', 'un instant', 'checking your browser', 'performing security verification', 'attention required! | cloudflare'].includes(titleStr)
  ) {
    return 'security_challenge';
  }
  return null;
}

export function extractBrowserProfiles(sessionState) {
  if (sessionState?.browser_profiles?.runtime) {
    return sessionState.browser_profiles;
  }
  const browser = sessionState?.browser;
  if (!browser) return null;
  const flow = browser.flow || {};
  const hasSession = flow.has_session === true;
  const closing = flow.closing === true;
  const pendingOpen = flow.pending_open === true;
  const state = closing ? 'closing' : hasSession ? 'running' : pendingOpen ? 'starting' : 'stopped';
  return {
    active_session_id: browser.activeSessionId || null,
    sessions: Array.isArray(browser.sessions) ? browser.sessions : [],
    runtime: {
      state,
      process_alive: hasSession,
      ipc_connected: hasSession,
      view_created: flow.nativeNavigationReady === true || flow.navigationReady === true || hasSession,
      controlled: flow.controlled === true,
      pending_open: pendingOpen,
      requested_url: flow.requested_url || '',
      error: flow.presentationError || null,
      closing_error: null,
      presentation_error: flow.presentationError || null,
    },
  };
}

function isCefReady(browserProfiles, cdpSurface, cdpInventory) {
  const runtime = browserProfiles?.runtime;
  if (!runtime || runtime.process_alive !== true || runtime.state !== 'running') return false;
  if (runtime.ipc_connected === false || runtime.view_created === false) return false;
  if (runtime.controlled === false) return false;
  if (!['available', 'recorded_endpoint_process_verified'].includes(cdpSurface?.connection_status)) {
    return false;
  }
  return Array.isArray(cdpInventory?.targets) && cdpInventory.targets.length > 0;
}

function matchTargetForUrl(inventory, requestedUrl) {
  if (!requestedUrl || !Array.isArray(inventory?.targets)) return null;
  const wanted = new URL(requestedUrl);
  const candidates = inventory.targets.filter((target) => {
    try {
      const actual = new URL(target.url);
      if (actual.hostname === wanted.hostname) return true;
      if (wanted.hostname.endsWith('.google') && actual.hostname === 'accounts.google.com') return true;
      return false;
    } catch {
      return false;
    }
  });
  return candidates[0] || null;
}

async function readCefInventorySafe(execNative, execTargets, executable) {
  const cdpStatus = await execNative(executable, ['browser', 'cdp']).catch(() => null);
  const surface = cdpStatus?.surfaces?.find((item) => item.id === 'chrome_sites') || null;
  let inventory = null;
  if (surface && ['available', 'recorded_endpoint_process_verified'].includes(surface.connection_status)) {
    inventory = await execTargets(executable, 'chrome_sites').catch(() => null);
  }
  return { surface, inventory };
}

export async function ensureBrowser(executable, options = {}, dependencies = {}) {
  // Chemin production : délégation directe à `track-content-desktop browser ensure` (Rust).
  if (!dependencies || Object.keys(dependencies).length === 0) {
    const requestedUrl = normalizeTargetUrl(options.url);
    const raw = await native(executable, buildNativeEnsureArgs(options));
    return adaptNativeEnsureResult(executable, raw, requestedUrl);
  }

  // Chemin testable injectable conservé pour `tests/browser-ensure.test.mjs`.
  const wait = dependencies.delay || defaultDelay;
  const execNative = dependencies.native || native;
  const execSelectSession = dependencies.selectSession || selectSession;
  const execSubmit = dependencies.submit || submit;
  const execTargets = dependencies.targets || targets;
  const execStartDesktop = dependencies.startDesktop || startDesktop;
  const listProcesses = dependencies.listProcesses || ((exe) => listTrackContentProcesses(exe));
  const stopProcesses =
    dependencies.stopProcesses ||
    ((procs) =>
      stopTrackContentProcessesForced(procs, {
        listProcesses: () => listProcesses(executable),
        delay: wait,
        killPid: dependencies.killPid,
        closeMainWindow: dependencies.closeMainWindow,
      }));

  const force = Boolean(options.force);
  const forceRestart = Boolean(options.restart);
  const timeoutMs = parseTimeoutMs(options.timeoutMs);
  const requestedUrl = normalizeTargetUrl(options.url);
  const submitOptions = {
    ...(options.agentId ? { agentId: options.agentId } : {}),
    ...(options.sessionId ? { sessionId: options.sessionId } : {}),
  };
  const deadline = Date.now() + timeoutMs;

  let actionTaken = 'reused';
  let forcedRecoveryReport = null;

  const forceStopAndWaitForSessionPurge = async (knownProcs) => {
    const procsToStop = knownProcs?.length ? knownProcs : await listProcesses(executable);
    const killedSet = new Set(procsToStop.map((p) => p.pid));
    forcedRecoveryReport = await stopProcesses(procsToStop);
    actionTaken = 'forced_restart';
    const purgeDeadline = Date.now() + 8_000;
    let latestStatus = { sessions: [] };
    while (Date.now() < purgeDeadline) {
      latestStatus = await execNative(executable, ['desktop', 'status']).catch(() => ({ sessions: [] }));
      const stillGhost = (latestStatus?.sessions || []).some(
        (s) => !s.process_id || killedSet.has(Number(s.process_id)),
      );
      if (!stillGhost) break;
      await wait(400);
    }
    return latestStatus;
  };

  const attemptEnsure = async (allowForceRetry) => {
    let status = null;
    let statusError = null;
    try {
      status = await execNative(executable, ['desktop', 'status']);
      if (status.protocol !== 'track-content-desktop-live' || status.schema_version !== 1) {
        throw new Error('Binaire incompatible avec le canal Desktop live.');
      }
    } catch (error) {
      if (!force && !forceRestart) throw error;
      statusError = error;
    }

    const activeSessions = Array.isArray(status?.sessions) ? status.sessions : [];
    const { surface: initialSurface } = status
      ? await readCefInventorySafe(execNative, execTargets, executable)
      : { surface: null };

    const hasExplicitSession = Boolean(options.sessionId);
    const chosenExisting = hasExplicitSession
      ? activeSessions.find((s) => s.session_id === options.sessionId) || null
      : activeSessions.length === 1
        ? activeSessions[0]
        : null;
    const existingProfiles = extractBrowserProfiles(chosenExisting?.state);
    const existingRuntime = existingProfiles?.runtime;

    const cefUnhealthyOrStuck =
      Boolean(chosenExisting) &&
      (existingRuntime?.state === 'closing' ||
        Boolean(existingRuntime?.error) ||
        Boolean(existingRuntime?.closing_error) ||
        Boolean(existingRuntime?.presentation_error) ||
        (existingRuntime?.state === 'running' &&
          ['browser_not_running', 'endpoint_unavailable', 'runtime_protocol_mismatch'].includes(
            initialSurface?.connection_status,
          )));

    let procs = [];
    if (force || forceRestart || activeSessions.length !== 1 || cefUnhealthyOrStuck) {
      procs = await listProcesses(executable);
    }

    const desktopHungOrDuplicate =
      (activeSessions.length === 0 && procs.some((p) => p.name === 'track-content-desktop.exe' || p.name === 'track-content-browser.exe')) ||
      (activeSessions.length > 1 && !hasExplicitSession);

    if ((desktopHungOrDuplicate || forceRestart || (force && cefUnhealthyOrStuck)) && !force && !forceRestart) {
      if (activeSessions.length > 1 && !hasExplicitSession) {
        throw new Error(
          'Plusieurs fenêtres Track Content Desktop sont ouvertes. Utiliser --session-id ou relancer avec --force.',
        );
      }
      if (desktopHungOrDuplicate) {
        throw new Error(
          'Un processus Track Content Desktop/Browser est déjà actif mais ne répond pas sur le canal live. Relancer avec --force pour forcer une relance propre.',
        );
      }
    }

    if (forceRestart || (force && (Boolean(statusError) || desktopHungOrDuplicate || cefUnhealthyOrStuck))) {
      status = await forceStopAndWaitForSessionPurge(procs);
    }

    if (!Array.isArray(status.sessions) || status.sessions.length === 0) {
      const started = await execStartDesktop(executable, {
        timeoutMs: Math.min(45_000, Math.max(15_000, deadline - Date.now())),
      });
      if (!started.session_ready) {
        throw new Error(started.message || 'Le binaire Desktop s’est lancé sans ouvrir de session live.');
      }
      if (actionTaken === 'reused') actionTaken = 'started_desktop_and_browser';
    }

    let session = await execSelectSession(executable, options.sessionId);
    const profiles = extractBrowserProfiles(session.state);
    const targetProfile = resolveBrowserProfile(profiles, options.browserProfile);
    let runtime = profiles?.runtime;

    const currentSurfaceCheck = await readCefInventorySafe(execNative, execTargets, executable);
    if (runtime?.controlled === false || currentSurfaceCheck.surface?.connection_status === 'manual_browser') {
      const humanGate = detectActiveHumanGate(session.state);
      if (humanGate && !force) {
        return {
          schema_version: 1,
          ok: false,
          status: 'manual_handoff',
          human_gate: humanGate,
          session_id: session.session_id,
          browser_profile: targetProfile ? { id: targetProfile.id, name: targetProfile.name } : null,
          message: 'Une vérification humaine ou une connexion est active dans le navigateur. Terminez l’étape ou relancez avec --force.',
          human_action: {
            kind: 'manual_browser',
            resume: ['node', 'backend/desktop/agent-control.mjs', 'browser-ensure'],
          },
        };
      }
      await execSubmit(
        executable,
        { session_id: session.session_id, command: { action: 'browser_mode', controlled: true } },
        submitOptions,
      );
      if (actionTaken === 'reused') actionTaken = 'resumed_controlled';
    }

    if (targetProfile && profiles?.active_session_id !== targetProfile.id && runtime?.state === 'running') {
      await execSubmit(
        executable,
        {
          session_id: session.session_id,
          command: { action: 'browser_control', operation: { action: 'switch_session', session_id: targetProfile.id } },
        },
        submitOptions,
      );
    }

    const currentCef = await readCefInventorySafe(execNative, execTargets, executable);
    const alreadyHealthy = isCefReady(profiles, currentCef.surface, currentCef.inventory);
    const existingTargetMatch = matchTargetForUrl(currentCef.inventory, requestedUrl);

    if (!alreadyHealthy || (requestedUrl && !existingTargetMatch)) {
      if (actionTaken === 'reused') actionTaken = 'started_browser';
      const wakeUrl = requestedUrl || DEFAULT_WAKE_URL;
      const cefRunning = runtime?.state === 'running' && runtime?.process_alive === true;
      const canTargetSession = Boolean(
        cefRunning && targetProfile && Array.isArray(profiles?.sessions) && profiles.sessions.length > 0,
      );
      const navCommand = canTargetSession
        ? { action: 'browser_navigate_in_session', url: wakeUrl, browser_session_id: targetProfile.id }
        : { action: 'browser_navigate', url: wakeUrl };
      await execSubmit(executable, { session_id: session.session_id, command: navCommand }, submitOptions);
    }

    let lastSurface = null;
    let lastInventory = null;
    while (Date.now() < deadline) {
      session = await execSelectSession(executable, session.session_id);
      const latestProfiles = extractBrowserProfiles(session.state);
      const cefState = await readCefInventorySafe(execNative, execTargets, executable);
      lastSurface = cefState.surface;
      lastInventory = cefState.inventory;

      if (lastSurface?.connection_status === 'manual_browser' && !force) {
        const humanGate = detectActiveHumanGate(session.state);
        if (humanGate) {
          return {
            schema_version: 1,
            ok: false,
            status: 'manual_handoff',
            human_gate: humanGate,
            session_id: session.session_id,
            browser_profile: targetProfile ? { id: targetProfile.id, name: targetProfile.name } : null,
            message: 'Le navigateur a détecté une vérification humaine ou une connexion pendant le démarrage.',
          };
        }
      }

      if (isCefReady(latestProfiles, lastSurface, lastInventory)) {
        if (targetProfile && latestProfiles?.active_session_id !== targetProfile.id) {
          await execSubmit(
            executable,
            {
              session_id: session.session_id,
              command: { action: 'browser_control', operation: { action: 'switch_session', session_id: targetProfile.id } },
            },
            submitOptions,
          ).catch(() => {});
        }
        const matched = matchTargetForUrl(lastInventory, requestedUrl);
        if (!requestedUrl || matched) {
          const redirectedToLogin =
            matched &&
            (() => {
              try {
                return new URL(matched.url).hostname === 'accounts.google.com';
              } catch {
                return false;
              }
            })();
          return {
            schema_version: 1,
            ok: true,
            status: redirectedToLogin ? 'login_required' : 'ready',
            action_taken: actionTaken,
            forced_recovery: forcedRecoveryReport,
            executable,
            session_id: session.session_id,
            browser_profile: targetProfile ? { id: targetProfile.id, name: targetProfile.name } : null,
            cdp_endpoint: lastSurface.endpoint,
            targets_count: lastInventory.targets.length,
            matched_target: matched ? { id: matched.id, title: matched.title, url: matched.url } : null,
            targets: lastInventory.targets.map((t) => ({ id: t.id, title: t.title, url: t.url })),
          };
        }
      }

      const latestRuntime = latestProfiles?.runtime;
      const stoppedWithFailure =
        latestRuntime?.state === 'stopped' &&
        !latestRuntime?.pending_open &&
        (Boolean(latestRuntime?.error) || Boolean(latestRuntime?.closing_error));
      const stuckInError =
        latestRuntime?.state === 'closing' ||
        Boolean(latestRuntime?.presentation_error) ||
        stoppedWithFailure;
      if (stuckInError && allowForceRetry && force && Date.now() + 10_000 < deadline) {
        await forceStopAndWaitForSessionPurge();
        return attemptEnsure(false);
      }

      await wait(500);
    }

    if (force) {
      throw new Error(
        `Le navigateur CEF n’a pas atteint l’état prêt en ${timeoutMs} ms même après relance forcée (${lastSurface?.connection_status || 'inconnu'}).`,
      );
    }
    throw new Error(
      `Le navigateur CEF n’a pas atteint l’état prêt en ${timeoutMs} ms (${lastSurface?.connection_status || 'inconnu'}). Relancer avec --force si une fenêtre ou un helper CEF est bloqué.`,
    );
  };

  return attemptEnsure(true);
}
