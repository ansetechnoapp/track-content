import { findExecutable, native, selectSession, submit } from '../native/track-content-desktop/agent-control/core.mjs';
import { randomUUID, timingSafeEqual } from 'node:crypto';
import { appendFile, readFile } from 'node:fs/promises';

const delay = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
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
const OFFSCREEN_RENDER_TARGET_URL = 'about:blank#track-content-offscreen-renderer-v1';
const CANVAS_RENDERER_LEASE_TTL_MS = 120_000;
const CANVAS_RENDERER_LEASE_RENEW_MS = 30_000;

export async function writeCanvasRendererDiagnostic(stage, detail = {}) {
  const destination = process.env.TRACK_CONTENT_RENDER_DEBUG_LOG;
  if (!destination) return;
  const safeDetail = Object.fromEntries(Object.entries(detail).map(([key, value]) => [
    key,
    typeof value === 'string'
      ? value.replace(/token=[^&\s]+/giu, 'token=[redacted]').slice(0, 300)
      : value,
  ]));
  await appendFile(destination, `${JSON.stringify({ at: new Date().toISOString(), stage, ...safeDetail })}\n`).catch(() => {});
}

export function desktopCanvasRenderMode(env = process.env) {
  const requested = String(env.TRACK_CONTENT_CEF_RENDER_MODE || '').trim().toLowerCase();
  if (!requested || requested === 'cef_osr') return 'cef_osr';
  if (requested === 'tools_iframe' || requested === 'legacy') return 'tools_iframe';
  throw new Error('TRACK_CONTENT_CEF_RENDER_MODE accepte uniquement « tools_iframe » ou « cef_osr ».');
}
function localUrl(value, protocols) {
  const url = new URL(value);
  if (!protocols.includes(url.protocol) || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname) || url.username || url.password) {
    throw new Error('Le rendu exige un endpoint local du Chromium intégré à Track Content.');
  }
  return url;
}

/** @typedef {{ token: string, projectId: string, runId: string, renderer: 'canvas-webcodecs', action: 'render' | 'export-frame' }} CanvasRendererIdentity */
const CANVAS_RENDER_MODES = new Set(['tools_iframe', 'cef_osr']);
const CANVAS_RENDER_ACTIONS = new Set(['render', 'export-frame']);
const CANVAS_RENDER_COOKIE_NAME = 'tc_canvas_renderer';
export const CANVAS_RENDER_CONTENT_SECURITY_POLICY = [
  "default-src 'self'",
  "script-src 'self'",
  "connect-src 'self'",
  "img-src 'self' data: blob:",
  "media-src 'self' blob:",
  "font-src 'self' data:",
  "style-src 'self' 'unsafe-inline'",
  "object-src 'none'",
  "frame-src 'none'",
  "base-uri 'none'",
  "form-action 'none'",
].join('; ');

function validateCanvasRendererIdentity(identity) {
  if (!identity || !/^[a-f0-9]{48}$/u.test(identity.token || '')
    || typeof identity.projectId !== 'string' || !/^[\w-]{1,120}$/u.test(identity.projectId)
    || typeof identity.runId !== 'string' || !/^[A-Za-z0-9_.-]{1,160}$/u.test(identity.runId)
    || identity.renderer !== 'canvas-webcodecs' || !CANVAS_RENDER_ACTIONS.has(identity.action)) {
    throw new Error('L’identité du moteur Canvas est invalide.');
  }
  return identity;
}

function canvasRendererClaims(identity, mode = 'cef_osr') {
  validateCanvasRendererIdentity(identity);
  if (!CANVAS_RENDER_MODES.has(mode)) throw new Error(`Mode de rendu CEF inconnu : ${mode}.`);
  const claims = new URLSearchParams([
    ['token', identity.token],
    ['projectId', identity.projectId],
    ['runId', identity.runId],
    ['renderer', identity.renderer],
    ['action', identity.action],
    ['renderMode', mode],
  ]);
  if (mode === 'cef_osr') claims.set('tcRenderer', '1');
  return claims;
}

function buildCanvasRenderAddress(address, identity, mode) {
  const url = localUrl(address, ['http:']);
  if (url.pathname !== '/') throw new Error('La page Canvas locale doit être servie à la racine.');
  url.search = canvasRendererClaims(identity, mode).toString();
  url.hash = '';
  return url.href;
}

export function offscreenRenderAddress(address, identity) {
  return buildCanvasRenderAddress(address, identity, 'cef_osr');
}

export function canvasRenderClaimsMatch(requestUrl, identity, mode = 'cef_osr') {
  let url;
  try { url = requestUrl instanceof URL ? requestUrl : new URL(String(requestUrl), 'http://127.0.0.1'); }
  catch { return false; }
  if (url.pathname !== '/') return false;
  const expected = canvasRendererClaims(identity, mode);
  const actualEntries = [...url.searchParams.entries()];
  if (actualEntries.length !== expected.size) return false;
  return actualEntries.every(([key, value]) =>
    expected.has(key) && url.searchParams.getAll(key).length === 1 && expected.get(key) === value);
}

export function isOffscreenRendererTargetAddress(address, expectedRunId) {
  let url;
  try { url = address instanceof URL ? new URL(address.href) : new URL(String(address)); }
  catch { return false; }
  if (url.protocol !== 'http:' || url.hostname !== '127.0.0.1' || !url.port
    || url.pathname !== '/' || url.username || url.password || url.hash) return false;

  const entries = [...url.searchParams.entries()];
  const claims = new Map(entries);
  const commonKeys = ['token', 'projectId', 'runId', 'renderMode', 'tcRenderer'];
  const canvasKeys = [...commonKeys, 'renderer', 'action'];
  const studioKeys = [...commonKeys, 'compositionId', 'revision'];
  const knownKeys = [...new Set([...canvasKeys, ...studioKeys])];
  if (entries.length !== 7 || claims.size !== 7
    || knownKeys.some((key) => url.searchParams.getAll(key).length > 1)) return false;

  const commonClaimsAreValid = /^[a-f0-9]{48}$/iu.test(claims.get('token') || '')
    && /^[\w.-]{1,128}$/u.test(claims.get('projectId') || '')
    && /^[A-Za-z0-9_.-]{1,160}$/u.test(claims.get('runId') || '')
    && (expectedRunId === undefined || claims.get('runId') === expectedRunId)
    && claims.get('renderMode') === 'cef_osr'
    && claims.get('tcRenderer') === '1';
  if (!commonClaimsAreValid) return false;
  if (claims.has('renderer') || claims.has('action')) {
    return claims.size === canvasKeys.length
      && canvasKeys.every((key) => url.searchParams.getAll(key).length === 1)
      && claims.get('renderer') === 'canvas-webcodecs'
      && CANVAS_RENDER_ACTIONS.has(claims.get('action'));
  }
  if (!(claims.size === studioKeys.length
    && studioKeys.every((key) => url.searchParams.getAll(key).length === 1)
    && /^[\w.-]{1,128}$/u.test(claims.get('compositionId') || '')
    && /^[1-9][0-9]{0,19}$/u.test(claims.get('revision') || ''))) return false;
  try {
    const revision = BigInt(claims.get('revision'));
    return revision <= 18_446_744_073_709_551_615n;
  } catch { return false; }
}

function canvasRenderCookieName(identity) {
  validateCanvasRendererIdentity(identity);
  return CANVAS_RENDER_COOKIE_NAME;
}

export function canvasRenderSessionCookie(identity) {
  const token = validateCanvasRendererIdentity(identity).token;
  return `${canvasRenderCookieName(identity)}=${token}; Path=/; Max-Age=5400; HttpOnly; SameSite=Strict`;
}

export function canvasRenderCookieMatches(cookieHeader, identity) {
  const expectedName = canvasRenderCookieName(identity);
  const expectedValue = Buffer.from(identity.token, 'ascii');
  return String(cookieHeader || '').split(';').some((cookie) => {
    const separator = cookie.indexOf('=');
    if (separator < 1 || cookie.slice(0, separator).trim() !== expectedName) return false;
    const value = Buffer.from(cookie.slice(separator + 1).trim(), 'ascii');
    return value.length === expectedValue.length && timingSafeEqual(value, expectedValue);
  });
}

export function canvasRenderRequestAuthorized(requestUrl, cookieHeader, identity, mode = 'cef_osr') {
  let url;
  try { url = requestUrl instanceof URL ? requestUrl : new URL(String(requestUrl), 'http://127.0.0.1'); }
  catch { return false; }
  return url.pathname === '/'
    ? canvasRenderClaimsMatch(url, identity, mode)
    : canvasRenderCookieMatches(cookieHeader, identity);
}

export function resolveCanvasPageMode(context, requestedMode) {
  const mode = requestedMode ?? context?.renderMode ?? desktopCanvasRenderMode();
  if (!CANVAS_RENDER_MODES.has(mode)) throw new Error(`Mode de rendu CEF inconnu : ${mode}.`);
  return mode;
}

export function compactCdpDiagnosticEvent(message) {
  if (!message || typeof message.method !== 'string') return null;
  const params = message.params || {};
  const safeUrl = (value) => {
    try {
      const url = new URL(value);
      const pathname = url.pathname.replace(/(\/render-upload\/)\w{48}(?=\/|$)/u, '$1[redacted]');
      return `${url.origin}${pathname}`;
    } catch { return ''; }
  };
  if (message.method === 'Network.requestWillBeSent') {
    return { method: message.method, params: {
      requestId: String(params.requestId || ''), request: { url: safeUrl(params.request?.url) },
    } };
  }
  if (message.method === 'Network.responseReceived') {
    return { method: message.method, params: {
      requestId: String(params.requestId || ''), response: {
        url: safeUrl(params.response?.url), status: Number(params.response?.status || 0),
      },
    } };
  }
  if (message.method === 'Network.loadingFailed') {
    return { method: message.method, params: {
      requestId: String(params.requestId || ''),
      errorText: String(params.errorText || '').slice(0, 200),
      blockedReason: String(params.blockedReason || '').slice(0, 100),
    } };
  }
  if (message.method === 'Log.entryAdded') {
    return { method: message.method, params: { entry: {
      url: safeUrl(params.entry?.url),
      text: String(params.entry?.text || '').replace(/token=[^&\s"']+/gu, 'token=[redacted]').slice(0, 300),
      level: String(params.entry?.level || '').slice(0, 30),
      source: { type: String(params.entry?.source?.type || '').slice(0, 50) },
    } } };
  }
  return null;
}

export async function desktopCanvasContext(projectId, requestedRenderMode = desktopCanvasRenderMode(), ownerRunId) {
  const executable = await findExecutable();
  const renderMode = requestedRenderMode;
  if (!['tools_iframe', 'cef_osr'].includes(renderMode)) throw new Error(`Mode de rendu CEF inconnu : ${renderMode}.`);
  const requestedSessionId = process.env.TRACK_CONTENT_DESKTOP_SESSION_ID;
  let session = await retryTransientDatabaseBusy(() => requestedSessionId
    ? selectSession(executable, requestedSessionId)
    : projectId
      ? matchingProjectSession(executable, projectId)
      : selectSession(executable));
  if (projectId && session.state?.project_id !== projectId && session.state?.studio?.project_id !== projectId) {
    throw new Error('La fenêtre Desktop sélectionnée n’affiche pas le projet du rendu.');
  }
  const toolsTargetId = session.state?.browser_workspaces?.tools_target_id || null;
  let canvasRendererTargetId = session.state?.browser_workspaces?.canvas_renderer_target_id || null;
  let rendererLeaseId = null;
  let releaseRendererLease = async () => {};
  let quarantineRenderer = async () => {};
  let authorizeRendererAddress = async () => {};
  let assertRendererLease = () => {};
  if (renderMode === 'cef_osr') {
    if (!projectId) throw new Error('CanvasRenderer natif exige le projectId exact.');
    if (typeof ownerRunId !== 'string' || !/^[A-Za-z0-9_.-]{1,160}$/u.test(ownerRunId)) {
      throw new Error('CanvasRenderer natif exige le runId exact du rendu propriétaire.');
    }
    const sessionId = session.session_id;
    rendererLeaseId = randomUUID();
    const leaseCommand = (action, includeExpectedProject = false, fields = {}) => ({
      ...(includeExpectedProject ? { expected_project_id: projectId } : {}),
      session_id: sessionId,
      command: { action, project_id: projectId, lease_id: rendererLeaseId, owner_run_id: ownerRunId, ...fields },
    });
    const submitLeaseCommand = (action, includeExpectedProject = false, fields = {}) => submit(
      executable,
      leaseCommand(action, includeExpectedProject, fields),
      { sessionId, timeoutMs: 15_000 },
    );

    try {
      await submitLeaseCommand('canvas_renderer_acquire', true);
    } catch (error) {
      await submitLeaseCommand('canvas_renderer_release').catch(() => {});
      throw error;
    }
    let released = false;
    let renewalError = null;
    let lastRenewedAt = Date.now();
    let renewalInFlight = null;
    const renew = () => {
      if (released || renewalInFlight) return renewalInFlight;
      const startedAt = Date.now();
      void writeCanvasRendererDiagnostic("canvas_renderer_lease_renew_started", {
        owner_run_id: ownerRunId,
        age_ms: startedAt - lastRenewedAt,
      });
      renewalInFlight = submitLeaseCommand('canvas_renderer_acquire')
        .then(() => {
          lastRenewedAt = Date.now();
          void writeCanvasRendererDiagnostic("canvas_renderer_lease_renew_completed", {
            owner_run_id: ownerRunId,
            elapsed_ms: lastRenewedAt - startedAt,
          });
        })
        .catch((error) => {
          renewalError ||= error;
          void writeCanvasRendererDiagnostic("canvas_renderer_lease_renew_failed", {
            owner_run_id: ownerRunId,
            elapsed_ms: Date.now() - startedAt,
            error: error instanceof Error ? error.message : String(error),
          });
        })
        .finally(() => { renewalInFlight = null; });
      return renewalInFlight;
    };
    const renewalTimer = setInterval(() => { void renew(); }, CANVAS_RENDERER_LEASE_RENEW_MS);
    renewalTimer.unref?.();
    releaseRendererLease = async () => {
      if (released) return;
      released = true;
      clearInterval(renewalTimer);
      await renewalInFlight?.catch(() => {});
      await submitLeaseCommand('canvas_renderer_release');
    };
    quarantineRenderer = async () => {
      if (released) return;
      released = true;
      clearInterval(renewalTimer);
      await renewalInFlight?.catch(() => {});
      await submitLeaseCommand('canvas_renderer_quarantine');
    };
    assertRendererLease = () => {
      if (renewalError) throw new Error(`Le bail exclusif CanvasRenderer a échoué : ${renewalError.message}`);
      if (Date.now() - lastRenewedAt >= CANVAS_RENDERER_LEASE_TTL_MS) {
        throw new Error('Le bail exclusif CanvasRenderer a expiré; le rendu est interrompu.');
      }
    };
    authorizeRendererAddress = async (address) => {
      assertRendererLease();
      if (!isOffscreenRendererTargetAddress(address, ownerRunId)) {
        throw new Error('L’URL à autoriser ne correspond pas à la route CEF locale du run propriétaire.');
      }
      await submitLeaseCommand('canvas_renderer_authorize', false, { url: address });
      assertRendererLease();
    };

    try {
      const deadline = Date.now() + 60_000;
      while (!canvasRendererTargetId && Date.now() < deadline) {
        assertRendererLease();
        await delay(200);
        session = await retryTransientDatabaseBusy(() => selectSession(executable, sessionId));
        if (session.state?.project_id !== projectId && session.state?.studio?.project_id !== projectId) {
          throw new Error('La fenêtre Desktop a changé de projet pendant la préparation du moteur natif.');
        }
        canvasRendererTargetId = session.state?.browser_workspaces?.canvas_renderer_target_id || null;
        const error = session.state?.browser_workspaces?.canvas_renderer_error;
        if (error) throw new Error(`Le moteur de rendu natif CEF a échoué : ${error}`);
      }
      assertRendererLease();
      if (!canvasRendererTargetId) {
        throw new Error('Le Desktop n’a pas démarré CanvasRenderer dans le délai de 60 secondes.');
      }
    } catch (error) {
      try { await releaseRendererLease(); }
      catch (releaseError) { throw new Error(`${error.message}; libération du bail CanvasRenderer impossible : ${releaseError.message}`, { cause: error }); }
      throw error;
    }
  }
  return {
    executable,
    sessionId: session.session_id,
    renderMode,
    rendererLeaseId,
    assertRendererLease,
    releaseRendererLease,
    authorizeRendererAddress,
    quarantineRenderer,
    toolsTargetId,
    canvasRendererTargetId,
    rendererHostTargetId: renderMode === 'cef_osr' ? canvasRendererTargetId : toolsTargetId,
  };
}

async function matchingProjectSession(executable, projectId) {
  const status = await retryTransientDatabaseBusy(() => native(executable, ['desktop', 'status']));
  if (status.protocol !== 'track-content-desktop-live' || status.schema_version !== 1) {
    throw new Error('Binaire incompatible avec le canal Desktop live.');
  }
  const matches = (status.sessions || []).filter((session) =>
    session.state?.project_id === projectId || session.state?.studio?.project_id === projectId);
  if (matches.length !== 1) {
    throw new Error(matches.length
      ? 'Plusieurs fenêtres Desktop affichent ce projet; une cible CEF unique ne peut pas être choisie.'
      : 'Aucune fenêtre Desktop ouverte ne correspond au projet du rendu.');
  }
  if (matches[0].state?.live_contract_revision !== 1) {
    throw new Error('Cette fenêtre utilise une version précédente du pont; relancer le binaire courant avant de la piloter.');
  }
  return matches[0];
}

async function discovery(context) {
  const result = await native(context.executable, ['browser', 'cdp']);
  const surfaceId = context.renderMode === 'cef_osr' ? 'canvas_renderer' : 'tools';
  for (const id of [surfaceId]) {
    const surface = result.surfaces?.find((candidate) => candidate.id === id);
    if (surface?.endpoint && ['available', 'recorded_endpoint_process_verified'].includes(surface.connection_status)) {
      return { endpoint: localUrl(surface.endpoint, ['http:']), surface };
    }
    // Older CLI builds waited for TCP EOF and misreported a live keep-alive endpoint.
    // Verify the exact nonce from the app-owned profile before using that endpoint.
    if (!surface?.endpoint_file) continue;
    try {
      const record = await readFile(surface.endpoint_file, 'utf8');
      if (record.length > 512) continue;
      const [port, nonce] = record.trim().split(/\r?\n/u);
      if (!/^\d{1,5}$/u.test(port) || Number(port) < 1 || Number(port) > 65535 || !nonce?.startsWith('/devtools/browser/')) continue;
      const endpoint = localUrl(`http://127.0.0.1:${port}`, ['http:']);
      const version = await jsonAt(endpoint, '/json/version');
      const socket = localUrl(version.webSocketDebuggerUrl, ['ws:']);
      if (socket.pathname === nonce && socket.port === port) return { endpoint, surface };
    } catch { /* A stale profile is not a running browser. */ }
  }
  return null;
}

async function jsonAt(endpoint, route) {
  const response = await fetch(new URL(route, endpoint), { signal: AbortSignal.timeout(5_000), cache: 'no-store' });
  if (!response.ok) throw new Error(`Chromium intégré : HTTP ${response.status} pendant ${route}.`);
  const body = await response.text();
  if (Buffer.byteLength(body) > 2 * 1024 * 1024) throw new Error('Inventaire Chromium intégré trop grand.');
  return JSON.parse(body);
}

class Connection {
  constructor(socket) {
    this.socket = socket;
    this.pending = new Map();
    this.events = [];
    this.sequence = 0;
    this.closed = false;
    socket.addEventListener('close', () => this.fail(new Error('Le contexte de rendu intégré a été fermé.')));
    socket.addEventListener('error', () => this.fail(new Error('Le canal du Chromium intégré a été interrompu.')));
    socket.addEventListener('message', ({ data }) => {
      if (typeof data !== 'string') return;
      // Chromium can attach the full binary upload to Network.requestWillBeSent.
      // Large event packets are diagnostic-only; skip them before JSON.parse.
      if (data.length > 64 * 1024 && data.startsWith('{"method":')) return;
      try {
        const message = JSON.parse(data);
        if (message.method) {
          const diagnostic = compactCdpDiagnosticEvent(message);
          if (diagnostic && this.events.length < 256) this.events.push(diagnostic);
          return;
        }
        const request = this.pending.get(message.id);
        if (!request) return;
        clearTimeout(request.timer);
        this.pending.delete(message.id);
        message.error ? request.reject(new Error(`CDP ${message.error.code} : ${message.error.message}`)) : request.resolve(message.result);
      } catch (error) { this.fail(error); }
    });
  }
  static async open(endpoint) {
    const socket = new WebSocket(localUrl(endpoint, ['ws:']));
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => { socket.close(); reject(new Error('Connexion au Chromium intégré expirée.')); }, 5_000);
      socket.addEventListener('open', () => { clearTimeout(timer); resolve(); }, { once: true });
      socket.addEventListener('error', () => { clearTimeout(timer); reject(new Error('Connexion au Chromium intégré impossible.')); }, { once: true });
    });
    return new Connection(socket);
  }
  call(method, params = {}) {
    if (this.closed) return Promise.reject(new Error('Le canal Chromium intégré est fermé.'));
    const id = ++this.sequence;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.pending.delete(id); reject(new Error(`Délai du Chromium intégré dépassé : ${method}.`)); }, 15_000);
      this.pending.set(id, { resolve, reject, timer });
      try { this.socket.send(JSON.stringify({ id, method, params })); }
      catch (error) { clearTimeout(timer); this.pending.delete(id); reject(error); }
    });
  }
  fail(error) {
    this.closed = true;
    for (const request of this.pending.values()) { clearTimeout(request.timer); request.reject(error); }
    this.pending.clear();
  }
  close() { this.fail(new Error('Contexte de rendu terminé.')); this.socket.close(); }
}

/** Follow the selected Desktop context unless a caller explicitly overrides its mode. */
export async function openDesktopCanvasPage(context, address, options = {}) {
  const { mode: requestedMode, allowNavigate = true, offscreenIdentity } = options;
  const mode = resolveCanvasPageMode(context, requestedMode);
  const renderAddress = offscreenIdentity
    ? mode === 'cef_osr'
      ? offscreenRenderAddress(address, offscreenIdentity)
      : buildCanvasRenderAddress(address, offscreenIdentity, mode)
    : localUrl(address, ['http:']).href;
  if (mode === 'tools_iframe') return openDesktopCanvasIframe(context, renderAddress, { allowNavigate });
  return openDesktopCanvasOsr(context, renderAddress);
}

async function openDesktopCanvasIframe(context, address, { allowNavigate }) {
  if (!context.toolsTargetId) throw new Error('La cible CEF Outils web de la fenêtre sélectionnée n’est pas confirmée.');
  const options = { sessionId: context.sessionId, agentId: 'canvas-renderer' };
  let browser = await discovery(context);
  if (!browser) {
    if (!allowNavigate) throw new Error('La surface Outils web CEF n’est pas déjà disponible; le rendu Studio ne change pas la page active.');
    await submit(context.executable, { command: { action: 'navigate', destination: 'tools' } }, options);
    const deadline = Date.now() + 20_000;
    while (!(browser = await discovery(context))) {
      if (Date.now() > deadline) throw new Error('Le navigateur intégré n’a pas publié son endpoint vérifié dans les 20 secondes.');
      await delay(300);
    }
  }
  const frameId = `track-content-canvas-${randomUUID()}`;
  let page;
  try {
    const inventory = (await jsonAt(browser.endpoint, '/json/list')).filter((target) => target.type === 'page');
    const target = inventory.find((candidate) => candidate.id === context.toolsTargetId);
    if (!target) throw new Error('La cible CEF Outils web ne correspond pas à la fenêtre Desktop du projet.');
    localUrl(target.url, ['http:']);
    page = await Connection.open(target.webSocketDebuggerUrl, 60_000);
    await page.call('Log.enable');
    const capabilities = await page.call('Runtime.evaluate', {
      expression: '({h264:document.createElement("video").canPlayType("video/mp4; codecs=avc1.640028"),encoder:typeof VideoEncoder!=="undefined"})',
      returnByValue: true,
    });
    if (!capabilities.result?.value?.h264 || !capabilities.result?.value?.encoder) {
      throw new Error('La surface CEF intégrée doit prendre en charge H.264 et WebCodecs avant le rendu.');
    }
    page.events.length = 0;
    const injected = await page.call('Runtime.evaluate', {
      expression: `(()=>{const frame=document.createElement("iframe");frame.id=${JSON.stringify(frameId)};frame.src=${JSON.stringify(address)};frame.setAttribute("aria-hidden","true");frame.style.cssText="position:fixed;left:-10000px;top:0;width:1080px;height:1920px;opacity:0;pointer-events:none;border:0";document.body.appendChild(frame);return frame.id;})()`,
      returnByValue: true,
    });
    if (injected.exceptionDetails || injected.result?.value !== frameId) throw new Error('La page temporaire de rendu n’a pas été créée dans le logiciel.');
    return {
      description: `Surface CEF Outils web avec iframe (${browser.surface.id})`,
      targetId: target.id,
      rendererHostTargetId: context.toolsTargetId,
      renderMode: 'tools_iframe',
      diagnostics: () => pageDiagnostics(page),
      assertAlive() {
        context.assertRendererLease();
        if (page.closed) throw new Error('La page de rendu du logiciel a été fermée.');
      },
      async close() {
        try {
          if (!page.closed) await page.call('Runtime.evaluate', { expression: `document.getElementById(${JSON.stringify(frameId)})?.remove()` });
          if (!page.closed) await page.call('Log.disable').catch(() => {});
        } finally { page.close(); }
      },
    };
  } catch (error) {
    page?.close();
    throw error;
  }
}

/** The app owns CEF; OSR uses a separate windowless page when explicitly opted in. */
async function openDesktopCanvasOsr(context, address) {
  const startedAt = Date.now();
  const diagnostic = (stage, detail) => writeCanvasRendererDiagnostic(stage, {
    elapsed_ms: Date.now() - startedAt,
    ...detail,
  });
  await diagnostic('osr_open_started', { host_target_id: context.canvasRendererTargetId || null });
  if (!context.canvasRendererTargetId) throw new Error('La cible CEF du moteur de rendu natif n’est pas confirmée.');
  const renderAddress = new URL(address);
  renderAddress.searchParams.set('tcRenderer', '1');
  const pageAddress = renderAddress.href;
  let browser = await discovery(context);
  const discoveryDeadline = Date.now() + 10_000;
  while (!browser && Date.now() < discoveryDeadline) {
    await delay(100);
    browser = await discovery(context);
  }
  if (!browser) throw new Error('Le runtime CEF natif du moteur de rendu n’est pas prêt.');
  await diagnostic('osr_cdp_discovered', { surface: browser.surface.id });
  if (browser.surface.id !== 'canvas_renderer') throw new Error('Le rendu natif a trouvé une surface CEF différente de CanvasRenderer.');
  let page;
  try {
    const inventory = (await jsonAt(browser.endpoint, '/json/list')).filter((target) => target.type === 'page');
    const rendererHost = inventory.find((target) => target.id === context.canvasRendererTargetId);
    if (!rendererHost) throw new Error('La cible hôte CEF ne correspond pas à la fenêtre Desktop du projet.');
    const findRenderTargets = (targets) => targets.filter((target) => {
      if (target.id === context.canvasRendererTargetId) return false;
      if (target.url === OFFSCREEN_RENDER_TARGET_URL) return true;
      return isOffscreenRendererTargetAddress(target.url);
    });
    let renderTargets = findRenderTargets(inventory);
    const targetDeadline = Date.now() + 5_000;
    while (renderTargets.length === 0 && Date.now() < targetDeadline) {
      await delay(100);
      renderTargets = findRenderTargets((await jsonAt(browser.endpoint, '/json/list')).filter((target) => target.type === 'page'));
    }
    if (renderTargets.length !== 1) {
      throw new Error('La cible CEF windowless du moteur de rendu est absente ou ambiguë; aucun rendu dans la page Outils ne sera tenté.');
    }
    const target = renderTargets[0];
    await diagnostic('osr_target_selected', { target_id: target.id, host_target_id: context.canvasRendererTargetId, url: target.url });
    page = await Connection.open(target.webSocketDebuggerUrl);
    await diagnostic('osr_cdp_connected', { target_id: target.id });
    // Native CEF leaves exactly one hidden blank target at rest. Confirm its
    // URL from the browser target inventory before taking the lease; do not
    // Runtime.evaluate against a hidden renderer because it may never service
    // that command. Once authorized, navigate immediately so CEF's load
    // handler sees the authorized URL and keeps the renderer awake.
    if (target.url !== OFFSCREEN_RENDER_TARGET_URL) {
      throw new Error('La cible CEF windowless n’est pas revenue au slot vide avant le nouveau bail.');
    }
    await diagnostic('osr_idle_slot_confirmed', { target_id: target.id, url: target.url, visibility: 'hidden-by-native-policy' });
    await diagnostic('osr_authorization_started', { target_id: target.id });
    await context.authorizeRendererAddress(pageAddress);
    await diagnostic('osr_authorization_completed', { target_id: target.id });
    await diagnostic('osr_navigation_started', { target_id: target.id });
    const navigation = await page.call('Page.navigate', { url: pageAddress });
    if (navigation.errorText) throw new Error(`CEF n’a pas pu charger la page locale de rendu : ${navigation.errorText}`);
    await diagnostic('osr_navigation_accepted', { target_id: target.id });
    const deadline = Date.now() + 20_000;
    let loaded = null;
    while (Date.now() < deadline) {
      const state = await page.call('Runtime.evaluate', {
        expression: '({href:location.href,readyState:document.readyState,visibilityState:document.visibilityState})',
        returnByValue: true,
      });
      loaded = state.result?.value;
      if (!state.exceptionDetails && loaded?.href === pageAddress && loaded.readyState === 'complete') break;
      await delay(100);
    }
    if (loaded?.href !== pageAddress || loaded.readyState !== 'complete') {
      throw new Error('La page locale n’a pas terminé son chargement dans la cible windowless.');
    }
    await diagnostic('osr_document_loaded', { target_id: target.id, ready_state: loaded.readyState, visibility: loaded.visibilityState });
    if (loaded.visibilityState !== 'visible') {
      throw new Error('La cible CEF windowless est masquée; l’export est arrêté avant l’encodage.');
    }
    const capabilities = await page.call('Runtime.evaluate', {
      expression: '({h264:document.createElement("video").canPlayType("video/mp4; codecs=avc1.640028"),encoder:typeof VideoEncoder!=="undefined"})',
      returnByValue: true,
    });
    if (!capabilities.result?.value?.h264 || !capabilities.result?.value?.encoder) {
      throw new Error('La cible CEF windowless doit prendre en charge H.264 et WebCodecs avant le rendu.');
    }
    await diagnostic('osr_capabilities_verified', { target_id: target.id, h264: Boolean(capabilities.result?.value?.h264), webcodecs: Boolean(capabilities.result?.value?.encoder) });
    page.events.length = 0;
    return {
      description: `Cible CEF windowless native Track Content Desktop (${browser.surface.id})`,
      targetId: target.id,
      rendererHostTargetId: context.canvasRendererTargetId,
      renderMode: 'cef_osr',
      visibilityState: loaded.visibilityState,
      diagnostics: () => pageDiagnostics(page),
      assertAlive() {
        context.assertRendererLease();
        if (page.closed) throw new Error('La page de rendu du logiciel a été fermée.');
      },
      async close() {
        try {
          // Navigation and idle reset are owned by native CEF. The render
          // lease does not need optional CDP domains enabled or disabled.
        } finally { page.close(); }
      },
    };
  } catch (error) {
    await diagnostic('osr_open_failed', { error: error instanceof Error ? error.message : String(error) });
    let cleanupError = null;
    if (page && !page.closed) {
      try { await resetOffscreenTarget(page); }
      catch (failure) { cleanupError = failure; }
      page.close();
    }
    if (cleanupError) {
      try { await context.quarantineRenderer(); }
      catch (quarantineError) {
        throw new Error(`${error.message}; le nettoyage CEF a échoué (${cleanupError.message}), puis la mise en quarantaine a échoué (${quarantineError.message}); le bail expirera et fermera le moteur.`, { cause: error });
      }
      throw new Error(`${error.message}; le nettoyage CEF a échoué (${cleanupError.message}); CanvasRenderer a été mis en quarantaine.`, { cause: error });
    }
    throw error;
  }
}

async function resetOffscreenTarget(page) {
  await page.call('Page.stopLoading').catch(() => {});
  const reset = await page.call('Page.navigate', { url: OFFSCREEN_RENDER_TARGET_URL });
  if (reset.errorText) throw new Error('La cible windowless n’a pas pu revenir au slot vide.');
  const deadline = Date.now() + 5_000;
  let state = null;
  while (Date.now() < deadline) {
    const result = await page.call('Runtime.evaluate', {
      expression: '({href:location.href,readyState:document.readyState,visibilityState:document.visibilityState})',
      returnByValue: true,
    });
    state = result.result?.value;
    if (!result.exceptionDetails && state?.href === OFFSCREEN_RENDER_TARGET_URL
      && state.readyState === 'complete' && state.visibilityState === 'hidden') return;
    await delay(100);
  }
  throw new Error('La cible windowless n’a pas confirmé son slot vide caché après le rendu.');
}

function pageDiagnostics(page) {
  const requestPaths = new Map();
  for (const event of page.events) {
    if (event.method !== 'Network.requestWillBeSent') continue;
    try { requestPaths.set(event.params.requestId, new URL(event.params.request.url).pathname); } catch { /* Ignore non-URL requests. */ }
  }
  return page.events.filter((event) => [
    'Network.loadingFailed', 'Network.responseReceived', 'Log.entryAdded',
  ].includes(event.method)).map((event) => {
    const params = event.params || {};
    const requestUrl = params.request?.url || params.response?.url || '';
    let route = '';
    try { route = requestPaths.get(params.requestId) || new URL(requestUrl || params.entry?.url || '').pathname; } catch { /* No URL in log entry. */ }
    return {
      method: event.method,
      route: route.startsWith('/asset/') || route.startsWith('/render-upload/') ? route : undefined,
      errorText: params.errorText,
      blockedReason: params.blockedReason,
      status: params.response?.status,
      source: params.source?.type || undefined,
      message: params.entry?.text?.replace(/token=[^&\s"']+/gu, 'token=[redacted]').slice(0, 300),
    };
  }).filter((entry) => entry.route || entry.errorText || entry.blockedReason || entry.message);
}
