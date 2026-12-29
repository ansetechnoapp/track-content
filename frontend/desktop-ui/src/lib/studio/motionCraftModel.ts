/** Modèle pur LiveScene v1 : types, catalogue des composants et transformations sans état (aucune rune). */

export type JsonObj = Record<string, unknown>;

export interface LiveElementComputedStyle {
  color: string;
  bgColor: string;
  fontSizePx: number;
  borderRadiusPx: number;
  textAlign: string;
  opacity: number;
}

export interface LiveElementOverride {
  dx?: number;
  dy?: number;
  scale?: number;
  scaleX?: number;
  scaleY?: number;
  rotationDeg?: number;
  opacity?: number;
  hidden?: boolean;
  locked?: boolean;
  color?: string;
  bgColor?: string;
  fontSizePx?: number;
  fontFamily?: string;
  fontWeight?: string;
  textAlign?: string;
  borderRadiusPx?: number;
  zIndex?: number;
  text?: string;
  imagePath?: string;
  imageUrl?: string;
  startSec?: number;
  durationSec?: number;
  enterPreset?: string;
  exitPreset?: string;
}

export interface LiveAddedElement extends LiveElementOverride {
  id: string;
  kind: 'text' | 'badge' | 'image' | 'arrow';
  label?: string;
  xPct?: number;
  yPct?: number;
  widthPx?: number;
  heightPx?: number;
}

export interface LiveSceneOverrides {
  elements: Record<string, LiveElementOverride>;
  added: LiveAddedElement[];
  /** Retouches humaines dont l'élément a disparu lors d'une régénération : conservées, jamais appliquées. */
  orphanedElements?: Record<string, LiveElementOverride>;
}

export interface LiveSceneLayerInfo {
  id: string;
  label: string;
  kind: string;
  isAdded: boolean;
  order: number;
  startSec: number;
  durationSec: number;
  hidden: boolean;
  locked: boolean;
  text: string;
  textPath: string | null;
  numPath: string | null;
  rect: { x: number; y: number; w: number; h: number };
  computedStyle?: LiveElementComputedStyle;
  override: LiveElementOverride;
}

export interface LiveSceneIndexItem {
  clipId: string;
  trackId: string;
  startUs: number;
  durationUs: number;
  component: string;
  linkedSfxClipIds: string[];
  updatedAtMs: number;
  /** Recette modifiée depuis la dernière cuisson : le MP4 sur disque est périmé. */
  mp4Dirty: boolean;
}

export interface CachedSceneBundle {
  clipId: string;
  compositionId: string | null;
  compositionRevision: number | null;
  component: string;
  durationSec: number;
  sourceInSec?: number;
  sceneDurationSec?: number;
  width: number;
  height: number;
  params: JsonObj;
  overrides: LiveSceneOverrides;
  html: string;
  htmlStale?: boolean;
  mp4Dirty?: boolean;
  linkedSfxClipIds: string[];
}

export const MOTION_CRAFT_COMPONENTS = [
  { id: 'kinetic_stat_hero', label: 'Compteur Statistique Héro' },
  { id: 'proportional_bar_duel', label: 'Duel de Barres Proportionnelles' },
  { id: 'workflow_pipeline_flow', label: 'Schéma Pipeline (ByteByteGo)' },
  { id: 'ui_zoom_spotlight', label: 'Zoom & Feutre sur Capture UI' },
  { id: 'clean_typo_punch', label: 'Typographie Pure / B-Roll' },
  { id: 'stacked_ui_cards', label: 'Cartes UI Inclinées (CodeHead)' },
  { id: 'split_verdict_matrix', label: 'Matrice Verdict Comparatif' },
  { id: 'chapter_card_clean', label: 'Carte de Chapitre Épurée' },
  { id: 'custom_html', label: 'Scène Libre HTML / SVG / GSAP' },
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

export function normalizeOverrides(raw: unknown): LiveSceneOverrides {
  const out: LiveSceneOverrides = { elements: {}, added: [] };
  if (raw && typeof raw === 'object') {
    const obj = raw as Record<string, unknown>;
    if (obj.orphanedElements && typeof obj.orphanedElements === 'object' && !Array.isArray(obj.orphanedElements)) {
      const orphans = JSON.parse(JSON.stringify(obj.orphanedElements)) as Record<string, LiveElementOverride>;
      if (Object.keys(orphans).length > 0) out.orphanedElements = orphans;
    }
    if (obj.elements && typeof obj.elements === 'object' && !Array.isArray(obj.elements)) {
      out.elements = JSON.parse(JSON.stringify(obj.elements)) as Record<string, LiveElementOverride>;
    }
    if (Array.isArray(obj.added)) {
      out.added = JSON.parse(JSON.stringify(obj.added)) as LiveAddedElement[];
    }
  }
  return out;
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
    case 'custom_html':
      return {
        html: '<div data-tc-id="hero" data-tc-label="Titre Libre" data-tc-kind="text" style="font-size:78px;font-weight:900;text-align:center;">Scène HTML / GSAP Libre</div>',
        css: '',
        script: 'if (gsap) gsap.from("[data-tc-id=hero]", { y: 36, opacity: 0, duration: 0.6, ease: "power3.out" });',
        useGsap: true,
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

export function revDiffers(a: number | null, b: number | null): boolean {
  return a !== null && b !== null && a !== b;
}

/** Retire les blocs optionnels vides avant l'envoi au moteur. */
export function sanitizeSceneParams(raw: JsonObj): JsonObj {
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

/** Reporte la couche de retouches sur l'arbre des calques, sans attendre la réponse de l'iframe. */
export function mergeLayersWithOverrides(
  layers: LiveSceneLayerInfo[],
  ov: LiveSceneOverrides,
  sceneDurationSec: number,
): LiveSceneLayerInfo[] {
  const next: LiveSceneLayerInfo[] = [];
  const seenIds = new Set<string>();

  for (const layer of layers) {
    const added = layer.isAdded ? ov.added.find((a) => a.id === layer.id) : undefined;
    if (layer.isAdded && !added) continue;
    const src: LiveElementOverride = added ?? ov.elements[layer.id] ?? {};
    seenIds.add(layer.id);
    next.push({
      ...layer,
      label: added?.label || layer.label,
      startSec: typeof src.startSec === 'number' ? src.startSec : layer.startSec,
      durationSec: typeof src.durationSec === 'number' ? src.durationSec : layer.durationSec,
      hidden: Boolean(src.hidden),
      locked: Boolean(src.locked),
      text: typeof src.text === 'string' ? src.text : layer.text,
      override: { ...src },
    });
  }

  for (const added of ov.added) {
    if (seenIds.has(added.id)) continue;
    next.push({
      id: added.id,
      label: added.label || added.kind,
      kind: added.kind,
      isAdded: true,
      order: next.length,
      startSec: typeof added.startSec === 'number' ? added.startSec : 0,
      durationSec: typeof added.durationSec === 'number' ? added.durationSec : sceneDurationSec,
      hidden: Boolean(added.hidden),
      locked: Boolean(added.locked),
      text: String(added.text ?? ''),
      textPath: null,
      numPath: null,
      rect: { x: 0, y: 0, w: 0, h: 0 },
      override: { ...added },
    });
  }
  return next;
}
