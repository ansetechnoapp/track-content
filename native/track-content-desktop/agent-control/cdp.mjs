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
  if (!entry?.endpoint || !['available', 'recorded_endpoint_process_verified'].includes(entry.connection_status)) throw new Error(`Surface ${surface} sans endpoint CDP actif. Ouvrir la surface et, pour Sites, utiliser browser_mode controlled:true.`);
  const endpoint = loopbackUrl(entry.endpoint, ['http:']);
  const response = await fetch(new URL('/json/list', endpoint), { signal: AbortSignal.timeout(5000) });
  if (!response.ok) throw new Error(`Découverte CDP : HTTP ${response.status}.`);
  const text = await response.text(); if (Buffer.byteLength(text) > 1024 * 1024) throw new Error('Inventaire CDP trop grand.');
  const list = JSON.parse(text);
  if (!Array.isArray(list)) throw new Error('Inventaire CDP invalide.');
  return { schema_version: 1, surface, targets: list.filter((target) => target.type === 'page').map(({ id, title, url, webSocketDebuggerUrl }) => ({ id, title, url, webSocketDebuggerUrl })) };
}

export async function call(executable, request) {
  if (Object.keys(request).some((key) => !['surface', 'target_id', 'method', 'params'].includes(key)) || typeof request.surface !== 'string' || !/^[A-Za-z][A-Za-z0-9]*\.[A-Za-z][A-Za-z0-9]*$/.test(request.method || '')) throw new Error('Demande CDP : surface, target_id facultatif, method et params objet.');
  if (request.params !== undefined && (!request.params || typeof request.params !== 'object' || Array.isArray(request.params))) throw new Error('params doit être un objet.');
  const inventory = await targets(executable, request.surface);
  const candidates = request.target_id ? inventory.targets.filter((target) => target.id === request.target_id) : inventory.targets;
  if (candidates.length !== 1) throw new Error('Choisir explicitement target_id depuis targets; aucune page unique.');
  const target = candidates[0], endpoint = loopbackUrl(target.webSocketDebuggerUrl, ['ws:']);
  const result = await new Promise((resolve, reject) => {
    const socket = new WebSocket(endpoint); let settled = false;
    const finish = (error, value) => { if (settled) return; settled = true; clearTimeout(timer); socket.close(); error ? reject(error) : resolve(value); };
    const timer = setTimeout(() => finish(new Error('Délai CDP dépassé (15 s); vérifier la page avant de réessayer une mutation.')), 15_000);
    socket.addEventListener('open', () => socket.send(JSON.stringify({ id: 1, method: request.method, params: request.params || {} })));
    socket.addEventListener('error', () => finish(new Error('Connexion WebSocket CDP interrompue.')));
    socket.addEventListener('close', () => { if (!settled) finish(new Error('La page CDP a fermé la connexion.')); });
    socket.addEventListener('message', (event) => {
      try {
        if (typeof event.data !== 'string' || Buffer.byteLength(event.data) > 32 * 1024 * 1024) throw new Error('Réponse CDP illisible ou trop grande.');
        const message = JSON.parse(event.data);
        if (message.id === 1) finish(message.error ? new Error(`CDP ${message.error.code} : ${message.error.message}`) : null, message.result);
      } catch (error) { finish(error); }
    });
  });
  if (result?.exceptionDetails) {
    throw new Error(`JavaScript CDP : ${(result.exceptionDetails.exception?.description || result.exceptionDetails.text || 'exception').slice(0, 2000)}`);
  }
  return { schema_version: 1, surface: request.surface, target_id: target.id, method: request.method, result };
}

export async function screenshot(executable, surface, output, targetId) {
  if (!path.isAbsolute(output) || path.extname(output).toLowerCase() !== '.png') throw new Error('Une destination PNG absolue est requise.');
  const response = await call(executable, { surface, ...(targetId ? { target_id: targetId } : {}), method: 'Page.captureScreenshot', params: { format: 'png' } });
  const bytes = Buffer.from(response.result.data, 'base64');
  if (!bytes.length) throw new Error('Capture CDP vide.');
  await writeFile(output, bytes, { flag: 'wx' });
  return { schema_version: 1, surface, output, bytes: bytes.length };
}
