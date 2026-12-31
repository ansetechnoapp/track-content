/**
 * Bus de Glisser-Déposer Universel (`application/x-tc-entity`) — Lot 3 + Lot 1 (Revue).
 *
 * - Compatible 100 % avec les 9 MIME historiques (`application/x-tc-*`) : tout objet déjà
 *   glissable dans le Studio est automatiquement promu en `TcDragEntity` au dépôt dans le Chat.
 * - Pont pointeur sortant pour les timelines `<canvas>` (0 octet ajouté à `StudioTimelineStrip.svelte`).
 * - File de mise en attente au démarrage à froid : aucun dépôt perdu même avant le 1er montage du Chat.
 */

export const TC_ENTITY_MIME = 'application/x-tc-entity';

/** Plafond aligné sur `compose_turn_prompt_with_brief` (`entities.iter().take(12)`). */
export const MAX_CHAT_ENTITIES_PER_TURN = 12;

export type TcEntityKind =
  | 'clip'
  | 'time_range'
  | 'script_passage'
  | 'review_comment'
  | 'media_asset'
  | 'storyboard_plan'
  | 'radar_video'
  | 'frame_capture'
  | 'plan_step'
  | 'skill'
  | 'project_file';

export interface TcDragEntity {
  kind: TcEntityKind;
  id: string;
  label: string;
  token: string;
  detail?: string;
  path?: string;
  startUs?: number;
  endUs?: number;
  projectId?: string;
  compositionId?: string;
  meta?: Record<string, unknown>;
}

export interface CanvasPointerDragSnapshot {
  entity: TcDragEntity;
  clientX: number;
  clientY: number;
  overChatDropzone: boolean;
}

const PREFIX_BY_KIND: Record<TcEntityKind, string> = {
  clip: 'clip',
  time_range: 'range',
  script_passage: 'passage',
  review_comment: 'review',
  media_asset: 'media',
  storyboard_plan: 'plan',
  radar_video: 'radar',
  frame_capture: 'frame',
  plan_step: 'step',
  skill: 'skill',
  project_file: 'file',
};

export function entityKindShortLabel(kind: TcEntityKind): string {
  switch (kind) {
    case 'clip':
      return 'Clip';
    case 'time_range':
      return 'Plage';
    case 'script_passage':
      return 'Passage';
    case 'review_comment':
      return 'Remarque';
    case 'media_asset':
      return 'Média';
    case 'storyboard_plan':
      return 'Plan';
    case 'radar_video':
      return 'Veille';
    case 'frame_capture':
      return 'Capture';
    case 'plan_step':
      return 'Étape';
    case 'skill':
      return 'Skill';
    case 'project_file':
      return 'Fichier';
  }
}

export function buildEntityToken(kind: TcEntityKind, id: string): string {
  const cleanId =
    id
      .trim()
      .replace(/[^a-zA-Z0-9._:-]/g, '_')
      .slice(0, 32) || 'item';
  return `[@${PREFIX_BY_KIND[kind]}:${cleanId}]`;
}

export function createDragEntity(
  input: Omit<TcDragEntity, 'token'> & { token?: string },
): TcDragEntity {
  return {
    ...input,
    token: input.token && input.token.trim() ? input.token : buildEntityToken(input.kind, input.id),
  };
}

/**
 * Inscrit l'entité canonique sur `DataTransfer` en parallèle des MIME existants
 * (sans jamais écraser les MIME spécifiques à la timeline).
 */
export function setDragEntity(dt: DataTransfer | null, entity: TcDragEntity): void {
  if (!dt) return;
  try {
    dt.setData(TC_ENTITY_MIME, JSON.stringify(entity));
    if (!dt.getData('text/plain')) {
      dt.setData('text/plain', entity.token);
    }
  } catch {
    // WebView2 peut ignorer certains types selon le contexte de drag.
  }
}

export function hasDragEntityPayload(dt: DataTransfer | null): boolean {
  if (!dt) return false;
  const types = Array.from(dt.types ?? []);
  return (
    types.includes(TC_ENTITY_MIME) ||
    types.includes('Files') ||
    types.some((t) => t.startsWith('application/x-tc-'))
  );
}

/**
 * Extrait un `TcDragEntity` depuis `application/x-tc-entity` ou met automatiquement à niveau
 * l'un des 9 MIME Studio historiques (`application/x-tc-*`).
 */
export function readDragEntity(dt: DataTransfer | null): TcDragEntity | null {
  if (!dt) return null;
  const rawCanonical = dt.getData(TC_ENTITY_MIME);
  if (rawCanonical) {
    try {
      const parsed = JSON.parse(rawCanonical) as Partial<TcDragEntity>;
      if (parsed && parsed.kind && parsed.id && parsed.label) {
        return createDragEntity({
          kind: parsed.kind,
          id: String(parsed.id),
          label: String(parsed.label),
          token: parsed.token,
          detail: parsed.detail,
          path: parsed.path,
          startUs: parsed.startUs,
          endUs: parsed.endUs,
          projectId: parsed.projectId,
          compositionId: parsed.compositionId,
          meta: parsed.meta,
        });
      }
    } catch {
      // fallback sur MIME historiques
    }
  }

  const rawMedia = dt.getData('application/x-tc-media');
  if (rawMedia) {
    try {
      const m = JSON.parse(rawMedia) as {
        assetId?: string;
        sourcePath?: string;
        name?: string;
        kind?: string;
      };
      const id = m.assetId || m.sourcePath || 'media';
      const label = m.name || (m.sourcePath ? m.sourcePath.split(/[\\/]/).pop() : '') || id;
      return createDragEntity({
        kind: 'media_asset',
        id,
        label,
        path: m.sourcePath,
        detail: m.kind ? `Média ${m.kind}` : 'Média projet',
      });
    } catch {
      // ignore
    }
  }

  const rawVisual = dt.getData('application/x-tc-visual-candidate');
  if (rawVisual) {
    try {
      const v = JSON.parse(rawVisual) as {
        candidateId?: string;
        label?: string;
        kind?: string;
        localPath?: string;
      };
      return createDragEntity({
        kind: 'media_asset',
        id: v.candidateId || 'visuel',
        label: v.label || 'Visuel candidat',
        path: v.localPath,
        detail: v.kind ? `Candidat ${v.kind}` : 'Candidat visuel',
      });
    } catch {
      // ignore
    }
  }

  const rawCatalog = dt.getData('application/x-tc-catalog-item');
  if (rawCatalog) {
    try {
      const item = JSON.parse(rawCatalog) as { id?: string; title?: string; domain?: string };
      return createDragEntity({
        kind: 'skill',
        id: item.id || 'item',
        label: item.title || item.id || 'Élément catalogue',
        detail: item.domain ? `Catalogue · ${item.domain}` : 'Catalogue Studio',
      });
    } catch {
      // ignore
    }
  }

  for (const [mime, kind, prefix] of [
    ['application/x-tc-effect', 'skill', 'Effet'],
    ['application/x-tc-text-preset', 'skill', 'Style texte'],
    ['application/x-tc-transition', 'skill', 'Transition'],
    ['application/x-tc-grade', 'skill', 'LUT / Grade'],
    ['application/x-tc-template', 'skill', 'Modèle'],
    ['application/x-tc-brick', 'skill', 'Brique'],
  ] as const) {
    const val = dt.getData(mime);
    if (val) {
      return createDragEntity({
        kind,
        id: val.slice(0, 48),
        label: `${prefix} · ${val.slice(0, 32)}`,
        detail: prefix,
      });
    }
  }

  if (dt.files && dt.files.length > 0) {
    const file = dt.files[0];
    return createDragEntity({
      kind: 'project_file',
      id: file.name,
      label: file.name,
      detail: `${Math.max(1, Math.round(file.size / 1024))} Ko`,
    });
  }
  return null;
}

// ── Pont pointeur sortant pour les timelines `<canvas>` & envoi direct ───────

export type EntitySendOptions = {
  openPanel?: boolean;
  mode?: 'conseil' | 'studio';
  promptText?: string;
};

type EntityAttachHandler = (entity: TcDragEntity, opts?: EntitySendOptions) => void;
type PointerGhostListener = (snap: CanvasPointerDragSnapshot | null) => void;
type OpenChatPillHandler = () => void;

let chatEntityHandler: EntityAttachHandler | null = null;
let openChatPillHandler: OpenChatPillHandler | null = null;
const pendingChatQueue: Array<{ entity: TcDragEntity; opts?: EntitySendOptions }> = [];
const pointerGhostListeners = new Set<PointerGhostListener>();

let activeCanvasDrag: CanvasPointerDragSnapshot | null = null;
let pillHoverTimer: ReturnType<typeof setTimeout> | null = null;
let cancelGuardBound = false;

function notifyPointerGhost(): void {
  for (const fn of pointerGhostListeners) {
    fn(activeCanvasDrag);
  }
}

function clearPillHoverTimer(): void {
  if (pillHoverTimer !== null) {
    clearTimeout(pillHoverTimer);
    pillHoverTimer = null;
  }
}

function onGlobalWindowBlur(): void {
  cancelCanvasPointerDrag();
}

function onGlobalPointerCancel(): void {
  cancelCanvasPointerDrag();
}

function onGlobalKeydown(ev: KeyboardEvent): void {
  if (ev.key === 'Escape' && activeCanvasDrag) cancelCanvasPointerDrag();
}

function bindGlobalCancelGuardOnce(): void {
  if (cancelGuardBound || typeof window === 'undefined') return;
  cancelGuardBound = true;
  window.addEventListener('blur', onGlobalWindowBlur);
  window.addEventListener('pointercancel', onGlobalPointerCancel);
  window.addEventListener('keydown', onGlobalKeydown);
}

/** Détache proprement les listeners globaux `window` (HMR / démontage / tests). */
export function disposeCanvasPointerDragListeners(): void {
  clearPillHoverTimer();
  if (!cancelGuardBound || typeof window === 'undefined') return;
  window.removeEventListener('blur', onGlobalWindowBlur);
  window.removeEventListener('pointercancel', onGlobalPointerCancel);
  window.removeEventListener('keydown', onGlobalKeydown);
  cancelGuardBound = false;
}

function requestOpenChatPanel(): void {
  if (openChatPillHandler) {
    openChatPillHandler();
  } else if (typeof window !== 'undefined') {
    window.dispatchEvent(new CustomEvent('tc:open-chat-panel'));
  }
}

export function registerChatEntityHandler(
  onAttach: EntityAttachHandler,
  onOpenChatFromPill?: OpenChatPillHandler,
): () => void {
  chatEntityHandler = onAttach;
  if (onOpenChatFromPill) openChatPillHandler = onOpenChatFromPill;
  while (pendingChatQueue.length > 0) {
    const queued = pendingChatQueue.shift();
    if (queued) onAttach(queued.entity, queued.opts);
  }
  return () => {
    if (chatEntityHandler === onAttach) chatEntityHandler = null;
  };
}

export function subscribeCanvasPointerDrag(fn: PointerGhostListener): () => void {
  pointerGhostListeners.add(fn);
  fn(activeCanvasDrag);
  return () => {
    pointerGhostListeners.delete(fn);
  };
}

export function sendEntityToChat(
  entity: TcDragEntity,
  opts?: EntitySendOptions,
): void {
  const effectiveOpts: EntitySendOptions = { openPanel: true, ...opts };
  if (chatEntityHandler) {
    chatEntityHandler(entity, effectiveOpts);
    return;
  }
  pendingChatQueue.push({ entity, opts: effectiveOpts });
  if (effectiveOpts.openPanel !== false) {
    requestOpenChatPanel();
  }
}

function hitDropzoneAt(clientX: number, clientY: number): 'chat' | 'copilot-pill' | null {
  if (typeof document === 'undefined') return null;
  const el = document.elementFromPoint(clientX, clientY) as HTMLElement | null;
  if (!el) return null;
  if (el.closest('[data-tc-dropzone="chat"]')) return 'chat';
  if (el.closest('[data-tc-dropzone="copilot-pill"]')) return 'copilot-pill';
  return null;
}

export function hasActiveCanvasPointerDrag(): boolean {
  return activeCanvasDrag !== null;
}

export function beginCanvasPointerDrag(entity: TcDragEntity, clientX: number, clientY: number): void {
  bindGlobalCancelGuardOnce();
  clearPillHoverTimer();
  activeCanvasDrag = { entity, clientX, clientY, overChatDropzone: false };
  notifyPointerGhost();
}

export function updateCanvasPointerDrag(clientX: number, clientY: number): boolean {
  if (!activeCanvasDrag) return false;
  const hit = hitDropzoneAt(clientX, clientY);
  if (hit === 'copilot-pill') {
    if (pillHoverTimer === null) {
      pillHoverTimer = setTimeout(() => {
        pillHoverTimer = null;
        requestOpenChatPanel();
      }, 250);
    }
  } else {
    clearPillHoverTimer();
  }
  const overChat = hit === 'chat' || hit === 'copilot-pill';
  activeCanvasDrag = {
    ...activeCanvasDrag,
    clientX,
    clientY,
    overChatDropzone: overChat,
  };
  notifyPointerGhost();
  return overChat;
}

/**
 * Termine un drag pointeur depuis la timeline `<canvas>`.
 * Retourne `true` si l'objet a été déposé dans le Chat (la timeline doit alors annuler le move).
 */
export function finishCanvasPointerDrag(clientX: number, clientY: number): boolean {
  clearPillHoverTimer();
  const current = activeCanvasDrag;
  activeCanvasDrag = null;
  notifyPointerGhost();
  if (!current) return false;
  const hit = hitDropzoneAt(clientX, clientY);
  if (hit === 'chat' || hit === 'copilot-pill' || current.overChatDropzone) {
    sendEntityToChat(current.entity, { openPanel: true });
    return true;
  }
  return false;
}

export function cancelCanvasPointerDrag(): void {
  clearPillHoverTimer();
  if (!activeCanvasDrag) return;
  activeCanvasDrag = null;
  notifyPointerGhost();
}
