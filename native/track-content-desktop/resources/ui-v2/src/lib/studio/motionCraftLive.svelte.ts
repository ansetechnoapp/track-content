/** Store unifié Motion Craft (Lot MC4.1) : source unique de vérité partagée
 *  entre le lecteur vivant interactif (`PreviewMotionCraftLiveLayer`) et l'Inspecteur (`InspectorMotionCraftTab`). */

import { bridge } from '../ipc';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';
import { workspaceLeases } from '../workspaceLeases.svelte';

export type JsonObj = Record<string, unknown>;

export const MOTION_CRAFT_COMPONENTS = [
  { id: 'kinetic_stat_hero', label: 'Compteur Statistique Héro' },
  { id: 'proportional_bar_duel', label: 'Duel de Barres Proportionnelles' },
  { id: 'workflow_pipeline_flow', label: 'Schéma Pipeline (ByteByteGo)' },
  { id: 'ui_zoom_spotlight', label: 'Zoom & Feutre sur Capture UI' },
  { id: 'clean_typo_punch', label: 'Typographie Pure / B-Roll' },
  { id: 'stacked_ui_cards', label: 'Cartes UI Inclinées (CodeHead)' },
  { id: 'split_verdict_matrix', label: 'Matrice Verdict Comparatif' },
  { id: 'chapter_card_clean', label: 'Carte de Chapitre Épurée' },
] as const;

export const MOTION_CRAFT_PREFIXES = MOTION_CRAFT_COMPONENTS.map((c) => `${c.id}_`);

export function isMotionCraftHaystack(haystack: string): boolean {
  const low = haystack.replace(/\\/g, '/').toLowerCase();
  return (
    low.includes('/motion_craft/') ||
    low.includes('/motion-craft-cache/') ||
    MOTION_CRAFT_PREFIXES.some((p) => low.includes(p))
  );
}

export function defaultParamsForComponent(compId: string): JsonObj {
  switch (compId) {
    case 'kinetic_stat_hero':
      return {
        eyebrow: 'BENCHLAB',
        targetValue: 10000,
        unitLabel: 'UNITÉS / MOIS',
        sourceDate: '23.12.2026',
        brands: [{ name: 'Zapier' }, { name: 'Make' }, { name: 'n8n' }],
      };
    case 'proportional_bar_duel':
      return {
        sourceTag: 'TARIFS AFFICHÉS',
        title: 'Comparatif 10 000 unités',
        items: [
          { name: 'Zapier', value: 129, displayValue: '129 $', revealAtSec: 0.4 },
          { name: 'n8n', value: 50, displayValue: '50 €', revealAtSec: 1.4 },
          { name: 'Make', value: 16, displayValue: '16 $', revealAtSec: 2.2 },
        ],
      };
    case 'workflow_pipeline_flow':
      return {
        title: 'Un même workflow de 5 étapes',
        nodes: [
          { label: 'Webhook', sublabel: 'Déclencheur' },
          { label: 'Filtre', sublabel: 'Condition' },
          { label: 'IA / LLM', sublabel: 'Traitement' },
          { label: 'CRM', sublabel: 'Mise à jour' },
          { label: 'Slack', sublabel: 'Alerte' },
        ],
        counters: [
          { name: 'n8n', unit: 'exécution', mode: 'fixed_one' },
          { name: 'Zapier', unit: 'tâches', mode: 'per_step' },
        ],
        conclusionBanner: 'EXÉCUTION ≠ TÂCHE ≠ CRÉDIT',
      };
    case 'ui_zoom_spotlight':
      return {
        slides: [
          {
            imagePath: '',
            label: 'Capture tarifaire officielle',
            sourceDate: '23.12.2026',
            zoomScale: 1.65,
            highlightStyle: 'hand_drawn',
            handNote: '×5 ici !',
            targetRectPx: { x: 400, y: 280, w: 220, h: 80 },
          },
        ],
      };
    case 'stacked_ui_cards':
      return {
        eyebrow: '3 MODÈLES',
        title: 'Chaque plateforme compte autrement',
        cards: [
          { name: 'Make', title: 'Facturé par opération', badge: 'CRÉDITS', metric: '16 $', detail: '1 module = 1 crédit' },
          { name: 'Zapier', title: 'Facturé par action', badge: 'TÂCHES', metric: '129 $', detail: '1 action = 1 tâche' },
          { name: 'n8n', title: 'Facturé par workflow', badge: 'EXÉCUTIONS', metric: '50 €', detail: '1 run = 1 exécution' },
        ],
      };
    case 'split_verdict_matrix':
      return {
        title: 'Verdict comparatif',
        featureHeader: 'Critère',
        columns: [{ name: 'n8n' }, { name: 'Make' }, { name: 'Zapier' }],
        rows: [
          { feature: 'Auto-hébergeable', cells: [{ status: 'yes' }, { status: 'no' }, { status: 'no' }] },
          { feature: '1 run = 1 unité', cells: [{ status: 'yes' }, { status: 'no', text: '5 crédits' }, { status: 'no', text: '5 tâches' }] },
        ],
      };
    case 'chapter_card_clean':
      return {
        chapterLabel: 'CHAPITRE',
        chapterNumber: '01',
        title: 'Le vrai coût en production',
        subtitle: 'Mesuré sur des workflows réels',
      };
    default:
      return {
        kicker: 'BENCHLAB',
        lines: ['Première ligne', 'Deuxième ligne'],
        accentWord: 'ligne',
      };
  }
}

export function setNestedValue(root: JsonObj, dottedPath: string, value: unknown): JsonObj {
  const cloned = JSON.parse(JSON.stringify(root)) as JsonObj;
  const parts = dottedPath.split('.').filter(Boolean);
  if (parts.length === 0) return cloned;
  let cursor: unknown = cloned;
  for (let i = 0; i < parts.length - 1; i += 1) {
    const part = parts[i];
    const nextIsIdx = /^\d+$/.test(parts[i + 1]);
    if (Array.isArray(cursor)) {
      const idx = Number(part);
      if (!cursor[idx] || typeof cursor[idx] !== 'object') {
        cursor[idx] = nextIsIdx ? [] : {};
      }
      cursor = cursor[idx];
    } else if (cursor && typeof cursor === 'object') {
      const obj = cursor as JsonObj;
      if (!obj[part] || typeof obj[part] !== 'object') {
        obj[part] = nextIsIdx ? [] : {};
      }
      cursor = obj[part];
    }
  }
  const last = parts[parts.length - 1];
  if (Array.isArray(cursor)) {
    cursor[Number(last)] = value;
  } else if (cursor && typeof cursor === 'object') {
    (cursor as JsonObj)[last] = value;
  }
  return cloned;
}

class MotionCraftLiveStore {
  clipId = $state<string | null>(null);
  compositionId = $state<string | null>(null);
  hasRecipe = $state<boolean>(false);
  component = $state<string>('clean_typo_punch');
  durationSec = $state<number>(3.0);
  originalDurationSec = $state<number>(3.0);
  sceneWidth = $state<number>(1920);
  sceneHeight = $state<number>(1080);
  params = $state<JsonObj>({});
  liveHtml = $state<string | null>(null);
  selectedBoxId = $state<string | null>(null);
  mp4Dirty = $state<boolean>(false);
  loading = $state<boolean>(false);
  saving = $state<boolean>(false);
  baking = $state<boolean>(false);
  unpacking = $state<boolean>(false);
  loadError = $state<string | null>(null);
  statusMessage = $state<string | null>(null);
  dismissedClipId = $state<string | null>(null);
  paramsVersion = $state<number>(0);

  private loadSeq = 0;
  private saveTimer: number | null = null;
  private htmlTimer: number | null = null;

  get hasBoxOffsets(): boolean {
    const offs = this.params.boxOffsets as JsonObj | undefined;
    return Boolean(offs && typeof offs === 'object' && Object.keys(offs).length > 0);
  }

  reset(): void {
    if (this.saveTimer !== null) window.clearTimeout(this.saveTimer);
    if (this.htmlTimer !== null) window.clearTimeout(this.htmlTimer);
    this.saveTimer = null;
    this.htmlTimer = null;
    this.clipId = null;
    this.compositionId = null;
    this.hasRecipe = false;
    this.liveHtml = null;
    this.selectedBoxId = null;
    this.mp4Dirty = false;
    this.loadError = null;
    this.statusMessage = null;
    this.dismissedClipId = null;
  }

  async loadClip(targetClipId: string, initialTimeSec = 0, force = false): Promise<void> {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId || null;
    if (!pid || !targetClipId) return;
    if (!force && this.clipId === targetClipId && this.compositionId === cid && this.liveHtml) {
      return;
    }

    const seq = ++this.loadSeq;
    this.loading = true;
    this.loadError = null;
    this.statusMessage = null;
    if (this.clipId !== targetClipId) {
      this.selectedBoxId = null;
    }
    this.clipId = targetClipId;
    this.compositionId = cid;

    const clipRef = studio.allClips.find((c) => c.clipId === targetClipId);
    const clipDurSec = Number(((clipRef?.durationUs ?? 3_000_000) / 1_000_000).toFixed(3));

    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.preview_html', {
        projectId: pid,
        compositionId: cid || undefined,
        clipId: targetClipId,
        initialTimeSec: Math.max(0, initialTimeSec),
        mediaUrlTemplate: bridge.mediaUrlTemplate(),
      });
      if (seq !== this.loadSeq) return;
      if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
        this.hasRecipe = true;
        this.component = String(res.component ?? 'clean_typo_punch');
        this.durationSec = Number(res.durationSec ?? clipDurSec);
        this.originalDurationSec = clipDurSec;
        this.sceneWidth = Number(res.width ?? studio.activeComp?.width ?? 1920);
        this.sceneHeight = Number(res.height ?? studio.activeComp?.height ?? 1080);
        this.params =
          res.params && typeof res.params === 'object'
            ? (JSON.parse(JSON.stringify(res.params)) as JsonObj)
            : {};
        this.liveHtml = res.html;
        this.mp4Dirty = Boolean(res.mp4Dirty);
        this.paramsVersion += 1;
      } else {
        this.hasRecipe = false;
        this.liveHtml = null;
        this.mp4Dirty = false;
        const lowLabel = (clipRef?.label ?? '').toLowerCase();
        const guessed =
          MOTION_CRAFT_COMPONENTS.find((c) => lowLabel.includes(c.id))?.id ?? 'clean_typo_punch';
        this.component = guessed;
        this.durationSec = clipDurSec;
        this.originalDurationSec = clipDurSec;
        this.params = defaultParamsForComponent(guessed);
        this.paramsVersion += 1;
      }
    } catch (err) {
      if (seq !== this.loadSeq) return;
      this.loadError = err instanceof Error ? err.message : String(err);
      this.liveHtml = null;
    } finally {
      if (seq === this.loadSeq) this.loading = false;
    }
  }

  private sanitizeParams(raw: JsonObj): JsonObj {
    const clean = JSON.parse(JSON.stringify(raw)) as JsonObj;
    const bd = clean.backdrop as JsonObj | undefined;
    if (bd && (!bd.mediaPath || String(bd.mediaPath).trim() === '')) {
      delete clean.backdrop;
    }
    const sp = clean.speakerOverlay as JsonObj | undefined;
    if (sp && (sp.enabled === false || !sp.name || String(sp.name).trim() === '')) {
      delete clean.speakerOverlay;
    }
    return clean;
  }

  private scheduleSaveRecipe(): void {
    if (this.saveTimer !== null) window.clearTimeout(this.saveTimer);
    const targetClipId = this.clipId;
    if (!targetClipId) return;
    this.saveTimer = window.setTimeout(() => {
      this.saveTimer = null;
      void this.saveRecipeNow(targetClipId);
    }, 240);
  }

  private scheduleHtmlRefresh(initialTimeSec: number): void {
    if (this.htmlTimer !== null) window.clearTimeout(this.htmlTimer);
    const targetClipId = this.clipId;
    if (!targetClipId) return;
    this.htmlTimer = window.setTimeout(() => {
      this.htmlTimer = null;
      void this.refreshLiveHtmlNow(targetClipId, initialTimeSec);
    }, 120);
  }

  async saveRecipeNow(targetClipId?: string): Promise<void> {
    const cidClip = targetClipId ?? this.clipId;
    const pid = app.activeProject.projectId;
    const compId = studio.activeCompId;
    if (!pid || !cidClip) return;
    this.saving = true;
    try {
      workspaceLeases.touchHumanActivity(pid, 'timeline_all', compId || '*');
      await bridge.call('studio.motion.craft.save_recipe', {
        projectId: pid,
        compositionId: compId || undefined,
        clipId: cidClip,
        component: this.component,
        durationSec: Math.max(0.8, Math.min(20, Number(this.durationSec) || 3)),
        params: this.sanitizeParams(this.params),
      });
      this.hasRecipe = true;
      this.mp4Dirty = true;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Sauvegarde recette impossible.');
    } finally {
      this.saving = false;
    }
  }

  async refreshLiveHtmlNow(targetClipId: string, initialTimeSec: number): Promise<void> {
    const pid = app.activeProject.projectId;
    const compId = studio.activeCompId;
    if (!pid || !targetClipId || this.clipId !== targetClipId) return;
    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.preview_html', {
        projectId: pid,
        compositionId: compId || undefined,
        clipId: targetClipId,
        component: this.component,
        durationSec: Math.max(0.8, Math.min(20, Number(this.durationSec) || 3)),
        params: this.sanitizeParams(this.params),
        initialTimeSec: Math.max(0, initialTimeSec),
        mediaUrlTemplate: bridge.mediaUrlTemplate(),
      });
      if (this.clipId !== targetClipId) return;
      if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
        this.liveHtml = res.html;
      }
    } catch {
      // ignore transient preview errors while typing
    }
  }

  /** Appelé depuis l'onglet Scène de l'Inspecteur : met à jour le store + rafraîchit le lecteur EN DIRECT. */
  setParamsFromInspector(nextParams: JsonObj, localTimeSec = 0): void {
    this.params = JSON.parse(JSON.stringify(nextParams)) as JsonObj;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.statusMessage = null;
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
      this.scheduleHtmlRefresh(localTimeSec);
    }
  }

  setComponentFromInspector(nextComp: string, localTimeSec = 0): void {
    this.component = nextComp;
    if (!this.hasRecipe) {
      this.params = defaultParamsForComponent(nextComp);
    }
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
      this.scheduleHtmlRefresh(localTimeSec);
    }
  }

  setDurationFromInspector(nextDuration: number): void {
    this.durationSec = Math.max(0.8, Math.min(20, Number(nextDuration) || 3));
    this.mp4Dirty = true;
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
    }
  }

  /** Appelé depuis l'iframe du lecteur : met à jour le store (donc l'Inspecteur instantanément) + sauvegarde auto. */
  applyCanvasPatch(data: Record<string, unknown>): void {
    const kind = String(data.kind ?? '');
    let next = JSON.parse(JSON.stringify(this.params)) as JsonObj;
    if (kind === 'boxOffset' && typeof data.boxId === 'string') {
      const offsets = { ...((next.boxOffsets as JsonObj | undefined) ?? {}) };
      offsets[data.boxId] = {
        dx: Number(data.dx ?? 0),
        dy: Number(data.dy ?? 0),
        scale: Number(data.scale ?? 1),
      };
      next.boxOffsets = offsets;
    } else if (kind === 'slideTargetRect' && typeof data.slideIndex === 'number') {
      const slides = Array.isArray(next.slides) ? [...(next.slides as JsonObj[])] : [];
      const idx = data.slideIndex;
      if (slides[idx] && typeof slides[idx] === 'object') {
        slides[idx] = { ...slides[idx], targetRectPx: data.targetRectPx };
        next.slides = slides;
      }
    } else if (kind === 'text' && typeof data.path === 'string') {
      next = setNestedValue(next, data.path, String(data.value ?? ''));
    } else if (kind === 'number' && typeof data.path === 'string') {
      const num = Number(data.value);
      if (Number.isFinite(num)) {
        next = setNestedValue(next, data.path, num);
      } else {
        return;
      }
    } else {
      return;
    }
    this.params = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.statusMessage = null;
    this.scheduleSaveRecipe();
  }

  resetBoxOffsets(localTimeSec = 0): void {
    const next = JSON.parse(JSON.stringify(this.params)) as JsonObj;
    delete next.boxOffsets;
    this.params = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.scheduleSaveRecipe();
    this.scheduleHtmlRefresh(localTimeSec);
  }

  async bakeMp4(opts?: { syncSfx?: boolean; forceRerender?: boolean; localTimeSec?: number }): Promise<boolean> {
    if (!this.clipId || this.baking) return false;
    if (this.saveTimer !== null) {
      window.clearTimeout(this.saveTimer);
      this.saveTimer = null;
    }
    this.baking = true;
    this.statusMessage = null;
    const targetClipId = this.clipId;
    try {
      const pid = app.activeProject.projectId;
      if (pid) {
        workspaceLeases.touchHumanActivity(pid, 'timeline_all', studio.activeCompId || '*');
      }
      // Ne renvoyer durationSec que si l'utilisateur l'a réellement modifiée (zéro trou noir timeline)
      const durChanged = Math.abs(this.durationSec - this.originalDurationSec) >= 0.05;
      const payload: Record<string, unknown> = {
        clipId: targetClipId,
        component: this.component,
        params: this.sanitizeParams(this.params),
        syncSfx: opts?.syncSfx ?? true,
        forceRerender: opts?.forceRerender ?? false,
      };
      if (durChanged) {
        payload.durationSec = Math.max(0.8, Math.min(20, Number(this.durationSec) || 3));
      }
      const res = (await studio.mutate('studio.motion.craft.update_clip', payload)) as Record<
        string,
        unknown
      > | null;
      if (res?.ok) {
        this.hasRecipe = true;
        this.mp4Dirty = false;
        this.originalDurationSec = this.durationSec;
        this.statusMessage = 'Scène synchronisée et prête pour l’export.';
        await this.refreshLiveHtmlNow(targetClipId, opts?.localTimeSec ?? 0);
        return true;
      }
      return false;
    } finally {
      this.baking = false;
    }
  }

  async unpackToNativeLayers(keepSourceClip = false): Promise<boolean> {
    if (!this.clipId || this.unpacking) return false;
    if (this.saveTimer !== null) {
      window.clearTimeout(this.saveTimer);
      this.saveTimer = null;
      await this.saveRecipeNow(this.clipId);
    }
    this.unpacking = true;
    this.statusMessage = null;
    const targetClipId = this.clipId;
    try {
      const pid = app.activeProject.projectId;
      if (pid) {
        workspaceLeases.touchHumanActivity(pid, 'timeline_all', studio.activeCompId || '*');
      }
      const res = (await studio.mutate('studio.motion.craft.unpack_layers', {
        clipId: targetClipId,
        keepSourceClip,
        groupLayers: false,
      })) as Record<string, unknown> | null;
      if (res?.ok) {
        const created = Array.isArray(res.createdClipIds) ? (res.createdClipIds as string[]) : [];
        this.reset();
        if (created.length > 0) {
          studio.selectClip(created[0]);
        } else {
          studio.selectClip(null);
        }
        app.notify(
          'success',
          `Scène éclatée en ${created.length} calques indépendants sur des pistes dédiées.`,
        );
        return true;
      }
      return false;
    } finally {
      this.unpacking = false;
    }
  }
}

export const motionCraftLive = new MotionCraftLiveStore();
