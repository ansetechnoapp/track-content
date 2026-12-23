/** Client JSON-RPC du pont local : WebSocket prioritaire, repli HTTP local. */

export interface RpcEnvelope<T = unknown> {
  schema_version: number;
  id: string;
  ok: boolean;
  result?: T;
  error?: { code: string; message: string };
}

export interface PushEnvelope {
  schema_version: number;
  event: string;
  payload: unknown;
}

export type BridgeConnection = 'connecting' | 'online' | 'offline';

type PendingCall = {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
  timer: number;
};

const WS_CALL_TIMEOUT_MS = 25_000;
const LONG_CALL_TIMEOUT_MS = 180_000;
const OPEN_WAIT_TIMEOUT_MS = 3_000;
const PING_INTERVAL_MS = 30_000;
const PING_TIMEOUT_MS = 10_000;
const RECONNECT_DELAY_MS = 1_200;

const LONG_METHODS = new Set([
  'studio.media.pick_import',
  'studio.visuals.pick_local_media',
  'studio.comparison.pick_import',
  'studio.code_artefacts.scan',
  'studio.motion.craft.render',
  'studio.motion.craft.update_clip',
  'studio.motion.craft.fast_preview',
  'home.artifact_export',
  'scripts.pick_path',
  'scripts.diagnostics',
  'scripts.runs',
  'scripts.plan',
  'scripts.approve_and_run',
  'drive.sync_now',
  'work_panel.terminal.exec',
  'work_panel.pick_media_file',
]);

export class BridgeClient {
  private readonly token: string;
  private readonly wsUrl: string;
  private readonly rpcUrl: string;
  private socket: WebSocket | null = null;
  private pending = new Map<string, PendingCall>();
  private listeners = new Set<(event: string, payload: unknown) => void>();
  private statusListeners = new Set<(status: BridgeConnection) => void>();
  private seq = 0;
  private status: BridgeConnection = 'connecting';
  private reconnectTimer: number | null = null;
  private reconnectListeners = new Set<() => void>();
  private hasBeenOnline = false;
  private pingTimer: number | null = null;

  constructor() {
    const params = new URLSearchParams(window.location.search);
    this.token = params.get('token') ?? '';
    this.wsUrl = params.get('ws') ?? `ws://${window.location.host}/ws`;
    this.rpcUrl = params.get('rpc') ?? `${window.location.origin}/api/rpc`;
  }

  get connection(): BridgeConnection {
    return this.status;
  }

  mediaUrl(localPath: string, cacheKey?: string | number | null): string {
    if (!localPath) return '';
    const baseOrigin = this.rpcUrl.replace(/\/api\/rpc(?:\?.*)?$/, '');
    const versionParam =
      cacheKey !== undefined && cacheKey !== null && String(cacheKey).length > 0
        ? `&v=${encodeURIComponent(String(cacheKey))}`
        : '';
    return `${baseOrigin}/api/media?path=${encodeURIComponent(localPath)}&token=${encodeURIComponent(this.token)}${versionParam}`;
  }

  /** Modèle d'URL loopback (`/api/media?path=__PATH__&token=...`) pour les scènes HTML vivantes (MC4). */
  mediaUrlTemplate(): string {
    const baseOrigin = this.rpcUrl.replace(/\/api\/rpc(?:\?.*)?$/, '');
    return `${baseOrigin}/api/media?path=__PATH__&token=${encodeURIComponent(this.token)}`;
  }

  async uploadDroppedMedia<T = unknown>(
    file: File,
    opts: {
      projectId: string;
      compositionId: string;
      startUs?: number;
      trackId?: string;
      createTrack?: boolean;
      insertOnTimeline?: boolean;
    },
  ): Promise<T> {
    const baseOrigin = this.rpcUrl.replace(/\/api\/rpc(?:\?.*)?$/, '');
    const qs = new URLSearchParams({
      projectId: opts.projectId,
      compositionId: opts.compositionId,
      filename: file.name || 'media.bin',
      startUs: String(Math.max(0, Math.round(opts.startUs ?? 0))),
      insertOnTimeline: opts.insertOnTimeline === false ? '0' : '1',
    });
    if (opts.trackId) qs.set('trackId', opts.trackId);
    if (opts.createTrack) qs.set('createTrack', '1');

    let response: Response;
    try {
      response = await fetch(`${baseOrigin}/api/media-drop?${qs.toString()}`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/octet-stream',
          'X-Ui-Token': this.token,
        },
        body: file,
      });
    } catch (error) {
      throw new Error(
        `Import du fichier déposé impossible : ${error instanceof Error ? error.message : 'réseau'}`,
      );
    }
    const envelope = (await response.json()) as RpcEnvelope<T>;
    if (!envelope.ok) {
      throw new Error(envelope.error?.message ?? 'Import du fichier déposé refusé.');
    }
    return envelope.result as T;
  }

  onStatus(handler: (status: BridgeConnection) => void): () => void {
    this.statusListeners.add(handler);
    handler(this.status);
    return () => this.statusListeners.delete(handler);
  }

  private setStatus(next: BridgeConnection): void {
    if (this.status === next) return;
    this.status = next;
    for (const handler of this.statusListeners) handler(next);
  }

  /** Appelé quand le WebSocket revient en ligne après une coupure (jamais à la première connexion). */
  onReconnect(handler: () => void): () => void {
    this.reconnectListeners.add(handler);
    return () => this.reconnectListeners.delete(handler);
  }

  connect(): void {
    if (this.socket && this.socket.readyState <= WebSocket.OPEN) return;
    this.setStatus('connecting');
    let socket: WebSocket;
    try {
      socket = new WebSocket(`${this.wsUrl}?token=${encodeURIComponent(this.token)}`);
    } catch {
      this.setStatus('offline');
      this.scheduleReconnect();
      return;
    }
    socket.onopen = () => {
      const reconnected = this.hasBeenOnline;
      this.hasBeenOnline = true;
      this.setStatus('online');
      this.startPing(socket);
      if (reconnected) for (const handler of this.reconnectListeners) handler();
    };
    socket.onmessage = (event) => this.handleFrame(String(event.data));
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.stopPing();
      this.failPending('Connexion au pont Rust interrompue.');
      this.setStatus('offline');
      this.scheduleReconnect();
    };
    socket.onerror = () => {
      if (socket.readyState !== WebSocket.OPEN) this.setStatus('offline');
    };
    this.socket = socket;
  }

  /** Ping tant que ce socket est ouvert et la fenêtre visible ; sans réponse, on le remplace. */
  private startPing(socket: WebSocket): void {
    this.stopPing();
    this.pingTimer = window.setInterval(() => {
      if (document.visibilityState !== 'visible' || socket.readyState !== WebSocket.OPEN) return;
      const id = this.nextId();
      const timer = window.setTimeout(() => {
        this.pending.delete(id);
        this.dropSocket(socket);
      }, PING_TIMEOUT_MS);
      this.pending.set(id, { resolve: () => undefined, reject: () => undefined, timer });
      socket.send(JSON.stringify({ id, method: 'system.ping', params: {} }));
    }, PING_INTERVAL_MS);
  }

  private stopPing(): void {
    if (this.pingTimer === null) return;
    window.clearInterval(this.pingTimer);
    this.pingTimer = null;
  }

  /** Un socket mort peut ne jamais émettre `close` : on le détache sans l'attendre. */
  private dropSocket(socket: WebSocket): void {
    if (this.socket !== socket) return;
    this.socket = null;
    this.stopPing();
    socket.close();
    this.failPending('Connexion au pont Rust interrompue.');
    this.setStatus('offline');
    this.scheduleReconnect();
  }

  private scheduleReconnect(): void {
    if (this.reconnectTimer !== null) return;
    this.reconnectTimer = window.setTimeout(() => {
      this.reconnectTimer = null;
      this.connect();
    }, RECONNECT_DELAY_MS);
  }

  private handleFrame(raw: string): void {
    let message: Partial<RpcEnvelope & PushEnvelope>;
    try {
      message = JSON.parse(raw) as Partial<RpcEnvelope & PushEnvelope>;
    } catch {
      return;
    }
    if (typeof message.id === 'string') {
      const entry = this.pending.get(message.id);
      if (!entry) return;
      this.pending.delete(message.id);
      window.clearTimeout(entry.timer);
      if (message.ok) entry.resolve(message.result);
      else entry.reject(new Error(message.error?.message ?? 'Erreur RPC'));
      return;
    }
    if (typeof message.event === 'string') {
      for (const listener of this.listeners) listener(message.event, message.payload);
    }
  }

  private failPending(reason: string): void {
    for (const [id, entry] of this.pending) {
      window.clearTimeout(entry.timer);
      entry.reject(new Error(reason));
      this.pending.delete(id);
    }
  }

  onEvent(handler: (event: string, payload: unknown) => void): () => void {
    this.listeners.add(handler);
    return () => this.listeners.delete(handler);
  }

  private waitForOpen(): Promise<boolean> {
    if (this.socket?.readyState === WebSocket.OPEN) return Promise.resolve(true);
    if (!this.socket || this.socket.readyState === WebSocket.CLOSED) return Promise.resolve(false);
    return new Promise((resolve) => {
      const socket = this.socket!;
      const timer = window.setTimeout(() => {
        socket.removeEventListener('open', onOpen);
        resolve(false);
      }, OPEN_WAIT_TIMEOUT_MS);
      function onOpen(): void {
        window.clearTimeout(timer);
        socket.removeEventListener('open', onOpen);
        resolve(true);
      }
      socket.addEventListener('open', onOpen);
    });
  }

  async call<T = unknown>(
    method: string,
    params: Record<string, unknown> = {},
  ): Promise<T> {
    const payload = JSON.stringify({ id: this.nextId(), method, params });
    const canUseSocket = await this.waitForOpen();
    if (canUseSocket && this.socket?.readyState === WebSocket.OPEN) {
      const message = JSON.parse(payload) as { id: string };
      const timeoutMs = LONG_METHODS.has(method) ? LONG_CALL_TIMEOUT_MS : WS_CALL_TIMEOUT_MS;
      return await new Promise<T>((resolve, reject) => {
        const timer = window.setTimeout(() => {
          this.pending.delete(message.id);
          reject(new Error(`Délai dépassé pour « ${method} ».`));
        }, timeoutMs);
        this.pending.set(message.id, {
          resolve: resolve as (value: unknown) => void,
          reject,
          timer,
        });
        this.socket!.send(payload);
      });
    }
    return await this.callHttp<T>(payload, method);
  }

  private async callHttp<T>(payload: string, method: string): Promise<T> {
    let response: Response;
    try {
      response = await fetch(this.rpcUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Ui-Token': this.token },
        body: payload,
      });
    } catch (error) {
      throw new Error(
        `Pont Rust injoignable (${method}) : ${error instanceof Error ? error.message : 'réseau'}`,
      );
    }
    const envelope = (await response.json()) as RpcEnvelope<T>;
    if (!envelope.ok) throw new Error(envelope.error?.message ?? 'Erreur RPC HTTP');
    return envelope.result as T;
  }

  private nextId(): string {
    this.seq += 1;
    return `r-${this.seq}-${Date.now()}`;
  }
}

export const bridge = new BridgeClient();

export function rpc<T = unknown>(
  method: string,
  params: Record<string, unknown> = {},
): Promise<T> {
  return bridge.call<T>(method, params);
}
