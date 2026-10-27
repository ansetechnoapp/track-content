import { findExecutable, native, selectSession, submit } from '../native/track-content-desktop/agent-control/core.mjs';
import { randomUUID } from 'node:crypto';
import { readFile } from 'node:fs/promises';

const delay = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
function localUrl(value, protocols) {
  const url = new URL(value);
  if (!protocols.includes(url.protocol) || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname) || url.username || url.password) {
    throw new Error('Le rendu exige un endpoint local du Chromium intégré à Track Content.');
  }
  return url;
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

export async function desktopCanvasContext(projectId) {
  const executable = await findExecutable();
  const requestedSessionId = process.env.TRACK_CONTENT_DESKTOP_SESSION_ID;
  const session = requestedSessionId
    ? await selectSession(executable, requestedSessionId)
    : projectId
      ? await matchingProjectSession(executable, projectId)
      : await selectSession(executable);
  if (projectId && session.state?.project_id !== projectId && session.state?.studio?.project_id !== projectId) {
    throw new Error('La fenêtre Desktop sélectionnée n’affiche pas le projet du rendu.');
  }
  const toolsTargetId = session.state?.browser_workspaces?.tools_target_id || null;
  return {
    executable,
    sessionId: session.session_id,
    toolsTargetId,
  };
}

async function matchingProjectSession(executable, projectId) {
  const status = await native(executable, ['desktop', 'status']);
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
  // The editing_studio surface is the media player (/player), whose strict
  // CSP intentionally blocks the task-owned renderer iframe. Canvas rendering
  // therefore uses the integrated Outils web CEF surface only.
  for (const id of ['tools']) {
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

/** The app owns CEF. The job owns only an invisible local rendering iframe. */
export async function openDesktopCanvasPage(context, address, { allowNavigate = true } = {}) {
  localUrl(address, ['http:']);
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
  let page;
  const frameId = `track-content-canvas-${randomUUID()}`;
  try {
    const inventory = (await jsonAt(browser.endpoint, '/json/list')).filter((target) => target.type === 'page');
    if (inventory.length !== 1) throw new Error('La surface CEF du logiciel ne contient pas une page unique vérifiable.');
    const target = inventory[0];
    if (target.id !== context.toolsTargetId) {
      throw new Error('La cible CEF Outils web ne correspond pas à la fenêtre Desktop du projet.');
    }
    localUrl(target.url, ['http:']);
    page = await Connection.open(target.webSocketDebuggerUrl);
    // The renderer seeks media repeatedly. Enabling CDP Network here retains a
    // high-volume stream of range and upload events in the controller; server-side
    // asset diagnostics already record the HTTP status and byte ranges needed.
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
      description: `Surface CEF intégrée à Track Content Desktop (${browser.surface.id})`, targetId: target.id,
      diagnostics() {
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
            message: params.entry?.text?.replace(/token=[^&\s"']+/gu, "token=[redacted]").slice(0, 300),
          };
        }).filter((entry) => entry.route || entry.errorText || entry.blockedReason || entry.message);
      },
      assertAlive() { if (page.closed) throw new Error('La page de rendu du logiciel a été fermée.'); },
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
