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
const RECONNECT_DELAY_MS = 1_200;

const LONG_METHODS = new Set([
  'studio.media.pick_import',
  'studio.visuals.pick_local_media',
  'studio.comparison.pick_import',
  'studio.code_artefacts.scan',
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
    socket.onopen = () => this.setStatus('online');
    socket.onmessage = (event) => this.handleFrame(String(event.data));
    socket.onclose = () => {
      if (this.socket === socket) this.socket = null;
      this.failPending('Connexion au pont Rust interrompue.');
      this.setStatus('offline');
      this.scheduleReconnect();
    };
    socket.onerror = () => {
      if (socket.readyState !== WebSocket.OPEN) this.setStatus('offline');
    };
    this.socket = socket;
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
