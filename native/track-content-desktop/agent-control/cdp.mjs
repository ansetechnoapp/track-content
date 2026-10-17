import { native } from './core.mjs';
import { writeFile } from 'node:fs/promises';
import path from 'node:path';

function loopbackUrl(value, protocols) {
  const url = new URL(value);
  if (!protocols.includes(url.protocol) || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname) || url.username || url.password) throw new Error('Endpoint CDP loopback requis.');
  return url;
}

export async function targets(executable, surface) {
  const status = await native(executable, ['browser', 'cdp']);
  const entry = status.surfaces.find((value) => value.id === surface);
  if (entry?.connection_status === 'manual_browser') {
    const error = new Error('Navigateur en mode manuel : terminer la vérification humaine ou la connexion dans la page. Le pilotage reste suspendu jusqu’à sa reprise explicite après cette étape.');
    error.code = 'BROWSER_MANUAL_HANDOFF';
    throw error;
  }
  if (!entry?.endpoint || !['available', 'recorded_endpoint_process_verified'].includes(entry.connection_status)) throw new Error(`Surface ${surface} sans endpoint CDP actif. Ouvrir la surface et, pour Sites, utiliser browser_mode controlled:true.`);
  const endpoint = loopbackUrl(entry.endpoint, ['http:']);
  const response = await fetch(new URL('/json/list', endpoint), { signal: AbortSignal.timeout(5000) });
  if (!response.ok) throw new Error(`Découverte CDP : HTTP ${response.status}.`);
  const text = await response.text(); if (Buffer.byteLength(text) > 1024 * 1024) throw new Error('Inventaire CDP trop grand.');
  const list = JSON.parse(text);
  if (!Array.isArray(list)) throw new Error('Inventaire CDP invalide.');
  return { schema_version: 1, surface, targets: list.filter((target) => target.type === 'page').map(({ id, title, url, webSocketDebuggerUrl }) => ({ id, title, url, webSocketDebuggerUrl })) };
}

export async function connectPage(executable, surface, targetId, inventory) {
  const pages = inventory || await targets(executable, surface);
  if (pages.surface !== surface) throw new Error('Inventaire CDP d’une autre surface.');
  const candidates = targetId ? pages.targets.filter((target) => target.id === targetId) : pages.targets;
  if (candidates.length !== 1) throw new Error('Choisir explicitement target_id depuis targets; aucune page unique.');
  const target = candidates[0], endpoint = loopbackUrl(target.webSocketDebuggerUrl, ['ws:']);
  const socket = new WebSocket(endpoint);
  const pending = new Map();
  let nextId = 0, closed = false, openResolve, openReject;
  const ready = new Promise((resolve, reject) => { openResolve = resolve; openReject = reject; });
  const fail = (error) => {
    if (closed) return;
    closed = true;
    clearTimeout(openTimer);
    openReject(error);
    for (const entry of pending.values()) { clearTimeout(entry.timer); entry.reject(error); }
    pending.clear();
    socket.close();
  };
  const openTimer = setTimeout(() => fail(new Error('Connexion CDP sans réponse après 15 s.')), 15_000);
  socket.addEventListener('open', () => { clearTimeout(openTimer); openResolve(); });
  socket.addEventListener('error', () => fail(new Error('Connexion WebSocket CDP interrompue.')));
  socket.addEventListener('close', () => fail(new Error('La page CDP a fermé la connexion; redécouvrir les onglets avant de reprendre.')));
  socket.addEventListener('message', (event) => {
    try {
      if (typeof event.data !== 'string' || Buffer.byteLength(event.data) > 32 * 1024 * 1024) throw new Error('Réponse CDP illisible ou trop grande.');
      const message = JSON.parse(event.data);
      const entry = pending.get(message.id);
      if (!entry) return;
      pending.delete(message.id); clearTimeout(entry.timer);
      if (message.error) entry.reject(new Error(`CDP ${message.error.code} : ${message.error.message}`));
      else if (message.result?.exceptionDetails) entry.reject(new Error(`JavaScript CDP : ${(message.result.exceptionDetails.exception?.description || message.result.exceptionDetails.text || 'exception').slice(0, 2000)}`));
      else entry.resolve(message.result);
    } catch (error) { fail(error); }
  });
  await ready;
  return {
    target,
    send(method, params = {}) {
      if (!/^[A-Za-z][A-Za-z0-9]*\.[A-Za-z][A-Za-z0-9]*$/.test(method || '') || !params || typeof params !== 'object' || Array.isArray(params)) return Promise.reject(new Error('Méthode ou paramètres CDP invalides.'));
      if (closed) return Promise.reject(new Error('Connexion CDP fermée; redécouvrir les onglets.'));
      return new Promise((resolve, reject) => {
        const id = ++nextId;
        const timer = setTimeout(() => fail(new Error('Délai CDP dépassé (15 s); vérifier la page avant de réessayer une mutation.')), 15_000);
        pending.set(id, { resolve, reject, timer });
        try { socket.send(JSON.stringify({ id, method, params })); }
        catch (error) { fail(error); }
      });
    },
    close() { fail(new Error('Connexion CDP terminée.')); },
  };
}

export async function call(executable, request) {
  if (Object.keys(request).some((key) => !['surface', 'target_id', 'method', 'params'].includes(key)) || typeof request.surface !== 'string' || !/^[A-Za-z][A-Za-z0-9]*\.[A-Za-z][A-Za-z0-9]*$/.test(request.method || '')) throw new Error('Demande CDP : surface, target_id facultatif, method et params objet.');
  if (request.params !== undefined && (!request.params || typeof request.params !== 'object' || Array.isArray(request.params))) throw new Error('params doit être un objet.');
  const page = await connectPage(executable, request.surface, request.target_id);
  try {
    const result = await page.send(request.method, request.params || {});
    return { schema_version: 1, surface: request.surface, target_id: page.target.id, method: request.method, result };
  } finally { page.close(); }
}

export async function screenshot(executable, surface, output, targetId) {
  if (!path.isAbsolute(output) || path.extname(output).toLowerCase() !== '.png') throw new Error('Une destination PNG absolue est requise.');
  const response = await call(executable, { surface, ...(targetId ? { target_id: targetId } : {}), method: 'Page.captureScreenshot', params: { format: 'png' } });
  const bytes = Buffer.from(response.result.data, 'base64');
  if (!bytes.length) throw new Error('Capture CDP vide.');
  await writeFile(output, bytes, { flag: 'wx' });
  return { schema_version: 1, surface, output, bytes: bytes.length };
}
