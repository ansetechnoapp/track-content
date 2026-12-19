import type { DockSide, ScreenId } from './types';

export interface StudioView {
  id: string;
  label: string;
  icon: string;
  detail: string;
}

/** Copie exacte des 10 `STUDIO_VIEWS` de `editing_studio_editor_ui.rs`. */
export const STUDIO_VIEWS: StudioView[] = [
  { id: 'montage_video', label: 'Montage vidéo', icon: 'production', detail: 'Rushs · coupes · titres · son' },
  { id: 'reference_comparison', label: 'Comparaison', icon: 'layout', detail: 'Montage · exemples 1–4' },
  { id: 'timeline', label: 'Motion & Vector', icon: 'timeline', detail: 'Motion · Vector · Courbes · Masques' },
  { id: 'text_audio_workshop', label: 'Texte', icon: 'text', detail: 'Script · passages · revue' },
  { id: 'audio_workshop', label: 'Audio', icon: 'mic', detail: 'Sources · mixage · ancres · pauses' },
  { id: 'script_visuals', label: 'Visuels', icon: 'media', detail: 'Recherche · correspondance · synchronisation' },
  { id: 'rhythm', label: 'Rythme', icon: 'timeline', detail: 'Habillage B-roll · teaser · séquenceur d’images' },
  { id: 'code_artefacts', label: 'Code & Artefacts', icon: 'terminal', detail: 'Code de fabrication & hygiène disque' },
  { id: 'frame_review', label: 'Frame & Design', icon: 'frame', detail: 'Atelier t · retouche · miniatures' },
  { id: 'video_review', label: 'Lecteur vidéo', icon: 'play', detail: 'Lecture · revue' },
];

export interface StudioViewPhase {
  id: 'prepare' | 'edit' | 'review' | 'clean';
  label: string;
  viewIds: readonly string[];
}

export const STUDIO_VIEW_PHASES: readonly StudioViewPhase[] = [
  { id: 'prepare', label: 'Préparer', viewIds: ['text_audio_workshop', 'audio_workshop', 'script_visuals', 'rhythm'] },
  { id: 'edit', label: 'Monter & Animer', viewIds: ['montage_video', 'timeline'] },
  { id: 'review', label: 'Contrôler', viewIds: ['reference_comparison', 'frame_review', 'video_review'] },
  { id: 'clean', label: 'Nettoyer', viewIds: ['code_artefacts'] },
];

export const RHYTHM_TABS = [
  { id: 'broll', label: 'Habillage B-roll' },
  { id: 'recap', label: 'Teaser / Récapitulatif' },
  { id: 'sequencer', label: 'Séquenceur d’images' },
] as const;

export const RECAP_STYLE_CATALOG = [
  { id: 'flash_zapping', label: 'Flash Zapping', intent: 'Plein écran, coupes brutales, léger punch-in alterné · jusqu’à 12 plans' },
  { id: 'filmstrip_slide', label: 'Pellicule', intent: 'Bande horizontale qui défile à travers ses perforures · jusqu’à 8 plans' },
  { id: 'grid_mosaic', label: 'Mosaïque', intent: 'Grille qui s’allume en rythme puis zoome sur la cellule centrale · jusqu’à 9 plans' },
  { id: 'investigation_cards', label: 'Cartes d’enquête', intent: 'Tirages inclinés qui tombent sur fond sombre, flash final · jusqu’à 6 plans' },
] as const;

export const SEQUENCER_LAYOUT_CATALOG = [
  { id: 'full_bleed', label: 'Plein écran', subtitle: '1 image dynamique', supported: true },
  { id: 'detail_pair', label: 'Hero + Détails', subtitle: 'Fenêtre N-1, N, N+1', supported: true },
  { id: 'collage_three', label: 'Mosaïque 3', subtitle: 'Grille asymétrique', supported: true },
  { id: 'split_compare', label: 'Split A/B', subtitle: 'Comparatif 50/50', supported: true },
  { id: 'filmstrip', label: 'Pellicule', subtitle: 'Image + 3 cellules', supported: true },
  { id: 'annotated_card', label: 'Carte annotée', subtitle: 'Focus & bordure', supported: true },
  { id: 'timeline_axis', label: 'Chronologie', subtitle: 'Barre de progression', supported: true },
  { id: 'proof_stats', label: 'Preuve chiffrée', subtitle: 'Pourcentage dynamique', supported: false },
  { id: 'reveal_cta', label: 'Révélation CTA', subtitle: 'Gradient d’accent', supported: false },
] as const;

/** Filtres exacts de la revue (`review_panel_ui`, `editing_studio_render_ui.rs`). */
export const VIDEO_REVIEW_FILTERS = [
  { id: 'all', label: 'Tous' },
  { id: 'needs_correction', label: 'À corriger' },
  { id: 'in_progress', label: 'En cours' },
  { id: 'to_verify', label: 'À vérifier' },
  { id: 'resolved', label: 'Résolus' },
] as const;

/** `status_label` — libellés exacts des statuts de commentaire. */
export const VIDEO_REVIEW_STATUS_LABELS: Record<string, string> = {
  needs_correction: 'À corriger',
  sent: 'Envoyé',
  in_progress: 'En cours',
  to_verify: 'À vérifier',
  resolved: 'Résolu',
  blocked: 'Bloqué',
  withdrawn: 'Retiré',
};

/** `version_state_label` — état d’une version dans la liste des rendus. */
export const VIDEO_REVIEW_VERSION_STATE = {
  available: 'Nouvelle version disponible',
  toVerify: 'À vérifier',
  corrections: 'Corrections demandées',
  presented: 'Présentée',
} as const;

/** Géométrie exacte de `video_review_layout` (`editing_studio_editor_ui.rs`). */
export const VIDEO_REVIEW_LAYOUT = {
  columnGap: 12,
  splitterWidth: 8,
  stageMinWidth: 250,
  panelMinWidth: 220,
  panelMaxWidth: 500,
  automaticPanelMin: 320,
  automaticPanelMax: 400,
  wideMinWidth: 1100,
  stackedStageMinHeight: 320,
  stackedStageMaxHeight: 560,
  stackedPanelMinHeight: 320,
  stackedPanelMaxHeight: 520,
} as const;

/** Seuil de bascule en deux colonnes : `VIDEO_REVIEW_STAGE_MIN_WIDTH + REVIEW_PANEL_MIN_WIDTH + splitter`.
 * Le séparateur de 8 px est le même que `panel_resize::SPLITTER_WIDTH`. */
export const VIDEO_REVIEW_COLUMNS_MIN_WIDTH =
  VIDEO_REVIEW_LAYOUT.stageMinWidth +
  VIDEO_REVIEW_LAYOUT.panelMinWidth +
  VIDEO_REVIEW_LAYOUT.splitterWidth;

/** Vues d'édition qui autorisent le bouton Exporter la timeline (`editing_studio_ui.rs`). */
export const EDITING_EXPORT_VIEWS = new Set<string>([
  'montage_video',
  'reference_comparison',
  'timeline',
  'text_audio_workshop',
  'audio_workshop',
  'rhythm',
  'code_artefacts',
  'frame_review',
]);

/**
 * Onglets gauches du montage : bibliothèques de création d'abord (`Médias` en
 * 1er comme onglet actif par défaut), puis structure/outliner (`Séquences`).
 * `Bibliothèque` reste accessible en pied de sidebar, en mode compact et dans
 * le menu Panneaux de la vue Timeline (évite le doublon d'onglet).
 */
export const COMPOSITION_PANELS = [
  'Médias',
  'Son',
  'Texte',
  'Légendes',
  'Transitions',
  'Effets',
  'Filtres',
  'Ajustement',
  'Modèles & Worlds',
  'Séquences',
  'Skills',
] as const;

export const COMPOSITION_LIBRARY_TAB = 'Bibliothèque';

export const COMPOSITION_TABS = [...COMPOSITION_PANELS, COMPOSITION_LIBRARY_TAB] as const;

/** Infobulles de la barre d'onglets gauche du montage. */
export const COMPOSITION_TAB_TOOLTIPS: Record<string, string> = {
  Médias: 'Médias et rushes de la composition',
  Son: 'Musiques, bruitages et voix off du projet',
  Texte: 'Ajouter un texte libre ou stylé sur la timeline',
  Légendes: 'Sous-titres et légendes synchronisées',
  Transitions: 'Transitions vidéo entre deux plans',
  Effets: 'Effets vidéo de la composition',
  Filtres: 'Filtres colorimétriques et looks',
  Ajustement: 'Réglages colorimétriques (exposition, contraste, saturation)',
  'Modèles & Worlds': 'Templates motion, titres, quiz et mondes réutilisables',
  Séquences: 'Ordre narratif des plans, séquences et calques du montage',
  Skills: 'Catalogue des skills de montage vidéo à demander à l’agent',
};

/** Infobulle dynamique de l'onglet Bibliothèque (`library_drawer_open`). */
export function libraryTabTooltip(open: boolean): string {
  return open ? 'Fermer la bibliothèque du projet' : 'Ouvrir la bibliothèque du projet';
}

/**
 * Barre compacte du montage (< 980 px), incluant Séquences.
 */
export interface CompositionCompactPane {
  id: string;
  label: string;
  tooltip: string;
  panel?: string;
}

export const COMPOSITION_COMPACT_PANES: CompositionCompactPane[] = [
  { id: 'media', label: 'Médias', tooltip: 'Choisir une source à glisser sur la timeline', panel: 'Médias' },
  { id: 'son', label: 'Son', tooltip: 'Musiques, bruitages et voix off', panel: 'Son' },
  { id: 'text', label: 'Texte', tooltip: 'Ajouter un texte et choisir un style', panel: 'Texte' },
  { id: 'captions', label: 'Légendes', tooltip: 'Sous-titres et légendes', panel: 'Légendes' },
  { id: 'transitions', label: 'Transitions', tooltip: 'Transitions entre plans', panel: 'Transitions' },
  { id: 'effects', label: 'Effets', tooltip: 'Ajouter et régler un effet vidéo', panel: 'Effets' },
  { id: 'filters', label: 'Filtres', tooltip: 'Filtres colorimétriques', panel: 'Filtres' },
  { id: 'adjustment', label: 'Ajustement', tooltip: 'Réglages colorimétriques', panel: 'Ajustement' },
  { id: 'templates', label: 'Modèles & Worlds', tooltip: 'Templates motion, titres, quiz et briques', panel: 'Modèles & Worlds' },
  { id: 'sequences', label: 'Séquences', tooltip: 'Ordre narratif des plans et séquences', panel: 'Séquences' },
  { id: 'skills', label: 'Skills', tooltip: 'Catalogue des skills motion design', panel: 'Skills' },
  { id: 'preview', label: 'Aperçu', tooltip: 'Prévisualiser le montage' },
  { id: 'inspector', label: 'Inspecteur', tooltip: 'Modifier les propriétés de la sélection' },
];

/** Largeurs de colonnes du montage — contrats de `panel_resize.rs`. */
export const MONTAGE_PANEL_RESIZE = {
  mediaMin: 260,
  mediaMax: 560,
  inspectorMin: 240,
  inspectorMax: 480,
  previewMin: 360,
  splittersWidth: 8,
  mediaRatio: 0.29,
  inspectorRatio: 0.25,
} as const;

/** Géométrie des tiroirs Timeline, miroir de `panel_resize.rs` et de la vue EGUI. */
export const TIMELINE_VIEW_LAYOUT = {
  timelineRatio: 0.52,
  timelineMinHeight: 248,
  timelineMaxHeight: 540,
  montageRatio: 0.42,
  montageMinHeight: 233,
  montageMaxHeight: 480,
  sideMin: 260,
  sideMax: 720,
  mediaRatio: 0.34,
  inspectorRatio: 0.31,
  previewMin: 320,
  splitterWidth: 8,
} as const;

export interface MontageWidths {
  media: number;
  inspector: number;
}

export type TimelineViewWidths = MontageWidths;

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

/**
 * Miroir de `panel_resize::resolve_montage_widths` : mêmes ratios, bornes et
 * priorité donnée à la largeur minimale de l'aperçu central.
 */
export function resolveMontageWidths(
  availableWidth: number,
  mediaOverride: number | null,
  inspectorOverride: number | null,
): MontageWidths {
  const r = MONTAGE_PANEL_RESIZE;
  const width = Math.max(0, availableWidth);
  const minNeeded = r.mediaMin + r.inspectorMin + r.previewMin + r.splittersWidth;
  if (width < minNeeded) {
    return {
      media: Math.min(width * r.mediaRatio, r.mediaMax),
      inspector: Math.min(width * r.inspectorRatio, r.inspectorMax),
    };
  }
  const maximumMedia = clamp(
    width - r.inspectorMin - r.splittersWidth - r.previewMin,
    r.mediaMin,
    r.mediaMax,
  );
  const automaticMedia = Math.min(
    clamp(width * r.mediaRatio, r.mediaMin, r.mediaMax),
    maximumMedia,
  );
  const media = clamp(mediaOverride ?? automaticMedia, r.mediaMin, maximumMedia);

  const maximumInspector = clamp(
    width - media - r.splittersWidth - r.previewMin,
    r.inspectorMin,
    r.inspectorMax,
  );
  const automaticInspector = Math.min(
    clamp(width * r.inspectorRatio, r.inspectorMin, r.inspectorMax),
    maximumInspector,
  );
  const inspector = clamp(inspectorOverride ?? automaticInspector, r.inspectorMin, maximumInspector);
  return { media, inspector };
}

export function resolveTimelineViewWidths(
  availableWidth: number,
  workspaceOpen: boolean,
  inspectorOpen: boolean,
  workspaceOverride: number | null,
  inspectorOverride: number | null,
): TimelineViewWidths {
  const layout = TIMELINE_VIEW_LAYOUT;
  const width = Math.max(0, availableWidth);
  const splitters = Number(workspaceOpen) + Number(inspectorOpen);
  if (splitters === 0) return { media: 0, inspector: 0 };

  const mediaMin = workspaceOpen ? layout.sideMin : 0;
  const inspectorMin = inspectorOpen ? layout.sideMin : 0;
  const required = mediaMin + inspectorMin + layout.previewMin + splitters * layout.splitterWidth;
  if (width < required) {
    return {
      media: workspaceOpen ? Math.min(width * layout.mediaRatio, layout.sideMax) : 0,
      inspector: inspectorOpen ? Math.min(width * layout.inspectorRatio, layout.sideMax) : 0,
    };
  }

  const mediaMax = workspaceOpen
    ? clamp(
        width - layout.previewMin - splitters * layout.splitterWidth - inspectorMin,
        layout.sideMin,
        layout.sideMax,
      )
    : 0;
  const media = workspaceOpen
    ? clamp(
        workspaceOverride ?? clamp(width * layout.mediaRatio, layout.sideMin, mediaMax),
        layout.sideMin,
        mediaMax,
      )
    : 0;
  const inspectorMax = inspectorOpen
    ? clamp(
        width - layout.previewMin - splitters * layout.splitterWidth - media,
        layout.sideMin,
        layout.sideMax,
      )
    : 0;
  const inspector = inspectorOpen
    ? clamp(
        inspectorOverride ?? clamp(width * layout.inspectorRatio, layout.sideMin, inspectorMax),
        layout.sideMin,
        inspectorMax,
      )
    : 0;
  return { media, inspector };
}

export function resolveTimelineHeight(
  availableHeight: number,
  override: number | null,
  mode: 'montage' | 'timeline',
): number {
  const layout = TIMELINE_VIEW_LAYOUT;
  const ratio = mode === 'timeline' ? layout.timelineRatio : layout.montageRatio;
  const configuredMin = mode === 'timeline' ? layout.timelineMinHeight : layout.montageMinHeight;
  const configuredMax = mode === 'timeline' ? layout.timelineMaxHeight : layout.montageMaxHeight;
  const max = Math.min(configuredMax, Math.max(availableHeight - 210, 160));
  const min = Math.min(configuredMin, max);
  return clamp(override ?? availableHeight * ratio, min, max);
}

export interface WorkPanelTab {
  id: string;
  label: string;
  desc: string;
}

export const WORK_PANEL_TABS: WorkPanelTab[] = [
  { id: 'home', label: 'Accueil', desc: 'Retrouver les vues et l’activité récente' },
  { id: 'governance', label: 'Gouvernance', desc: 'Trancher les décisions en attente et piloter les règles' },
  { id: 'browser', label: 'Navigateur', desc: 'Ouvrir le navigateur intégré' },
  { id: 'terminal', label: 'Terminal', desc: 'Accéder au shell système et aux services intégrés' },
  { id: 'journal', label: 'Journal', desc: 'Suivre le journal des services' },
  { id: 'ports', label: 'Ports', desc: 'Repérer les ports locaux actifs' },
  { id: 'dossier', label: 'Dossier & Prompts', desc: 'Consulter le plan, les prompts et le script éditorial' },
  { id: 'media_viewer', label: 'Visionneuse média', desc: 'Inspecter une vidéo, image ou audio locale' },
];

export const SCREEN_META: Record<ScreenId, { label: string; icon: string }> = {
  editing_studio: { label: 'Studio de montage', icon: 'play' },
  home: { label: 'Accueil agents', icon: 'home' },
  planner_canvas: { label: 'Planificateur actif', icon: 'node' },
  governance: { label: 'Gouvernance & Décisions', icon: 'bell' },
  skills_hub: { label: 'Hub Skills', icon: 'book' },
  agent_scripts: { label: 'Scripts agents', icon: 'scripts' },
  production: { label: 'Veille & Radar', icon: 'production' },
  settings: { label: 'Paramètres', icon: 'settings' },
  browser: { label: 'Navigateur', icon: 'browser' },
  motion: { label: 'Bibliothèque Motion', icon: 'timeline' },
  hyperframes_studio: { label: 'HyperFrames Studio', icon: 'play' },
  projects: { label: 'Projets & Médias', icon: 'folder' },
  import: { label: 'Importer les projets', icon: 'folder' },
};

export const SCREEN_ORDER: ScreenId[] = [
  'editing_studio',
  'home',
  'planner_canvas',
  'governance',
  'skills_hub',
  'agent_scripts',
  'production',
  'settings',
  'browser',
  'motion',
  'hyperframes_studio',
  'projects',
  'import',
];

export const MAIN_WORKSPACE_SCREENS: ScreenId[] = [
  'editing_studio',
  'home',
  'planner_canvas',
  'governance',
  'skills_hub',
  'production',
  'motion',
  'agent_scripts',
  'browser',
];

export const PRODUCTION_VIEW_SCREENS: ScreenId[] = [
  'hyperframes_studio',
];

export function isScreenId(value: string): value is ScreenId {
  return Object.hasOwn(SCREEN_META, value);
}

/** `shell_ui.rs` : ancrage droit fixe dans le Studio et HyperFrames Studio. */
export function isFixedRightDock(screen: ScreenId): boolean {
  return screen === 'editing_studio' || screen === 'hyperframes_studio';
}

export function screenMeta(screen: string): { label: string; icon: string } {
  return isScreenId(screen) ? SCREEN_META[screen] : { label: screen, icon: 'folder' };
}

/**
 * Reproduction exacte des 6 infobulles dynamiques de `shell_ui.rs::work_panel_dock_tooltip`.
 */
export function workPanelDockTooltip(
  screen: ScreenId,
  dock: DockSide,
  currentDock: DockSide,
  panelVisible: boolean,
): string {
  if (screen === 'editing_studio') {
    return dock === 'bottom'
      ? 'L’ancrage inférieur est désactivé dans le Studio de montage.'
      : 'Afficher ou masquer le panneau partagé à droite du Studio de montage.';
  }
  if (screen === 'hyperframes_studio') {
    return dock === 'bottom'
      ? 'L’ancrage inférieur est désactivé dans HyperFrames Studio.'
      : 'Afficher ou masquer le panneau partagé à droite de HyperFrames Studio.';
  }
  if (dock === 'right') {
    if (panelVisible && currentDock === 'right') {
      return 'Masquer le panneau droit en conservant son contenu ouvert.';
    }
    if (panelVisible && currentDock === 'bottom') {
      return 'Déplacer le panneau inférieur à droite.';
    }
    return 'Afficher le panneau à droite.';
  }
  if (panelVisible && currentDock === 'bottom') {
    return 'Masquer le panneau inférieur en conservant son contenu ouvert.';
  }
  if (panelVisible && currentDock === 'right') {
    return 'Déplacer le panneau droit vers le bas.';
  }
  return 'Afficher le panneau inférieur.';
}

/** Onglets de la colonne gauche de la Vue 4 (`text_audio_workbench_ui`). */
export const TEXT_AUDIO_TABS = ['Script', 'Texte', 'Sous-titres', 'Skills'] as const;

/** Onglets de la colonne gauche de la Vue 5 (`audio_workbench_ui`). */
export const AUDIO_LEFT_TABS = [
  'Sources',
  'Audacity',
  'Repères',
  'Skills',
  'Bibliothèque',
  'Voix',
] as const;

/** Libellés des paliers de ducking de la console Audio (Vue 5). */
export const AUDIO_DUCK_PRESET_LABELS = [
  'Discret −6 dB',
  'Standard −11 dB',
  'Fort −16 dB',
  'Couper l’atténuation',
] as const;

/** Cibles de loudness du rack MESURES & ÉCOUTE (Vue 5). */
export const AUDIO_LOUDNESS_TARGETS = [
  { id: 'youtube', label: 'YouTube', targetLufs: -14, maxTruePeak: -1 },
  { id: 'podcast', label: 'Podcast', targetLufs: -16, maxTruePeak: -1 },
  { id: 'ebu_r128', label: 'EBU R128', targetLufs: -23, maxTruePeak: -1 },
] as const;

/** Rangées fixes de la timeline Audio : Passages, Voix, Musique, Effets. */
export const AUDIO_ROW_SPECS = [
  { id: 'cues', label: 'Passages (repère)', height: 32 },
  { id: 'voice', label: 'Voix', height: 64, accent: '#50c8b4' },
  { id: 'music', label: 'Musique', height: 54, accent: '#8c78dc' },
  { id: 'effects', label: 'Effets sonores', height: 46, accent: '#dca03c' },
] as const;

/** Libellés exacts de `PassageReviewState::label()` (`text_audio.rs`). */
export const PASSAGE_REVIEW_LABELS: Record<
  'to_prepare' | 'in_progress' | 'needs_review' | 'reviewed',
  string
> = {
  to_prepare: 'À préparer',
  in_progress: 'En travail',
  needs_review: 'À revoir',
  reviewed: 'Revu',
};

/** `TextRole` — rôles typographiques du traitement texte. */
export const TEXT_ROLE_LABELS: Record<'narration' | 'subtitle' | 'graphic', string> = {
  narration: 'Narration',
  subtitle: 'Sous-titre',
  graphic: 'Graphique',
};

/** `TextRecipe::label()` (`text_audio.rs`). */
export const TEXT_RECIPE_LABELS: Record<
  'fade' | 'slide' | 'group_reveal' | 'word_reveal' | 'word_emphasis' | 'frame_reveal',
  string
> = {
  fade: 'Fondu',
  slide: 'Glissement',
  group_reveal: 'Par groupe',
  word_reveal: 'Mot à mot',
  word_emphasis: 'Emphase mot',
  frame_reveal: 'Cadre',
};

export const TEXT_ANIMATION_TARGET_LABELS: Record<'block' | 'group' | 'token', string> = {
  block: 'Bloc',
  group: 'Groupe',
  token: 'Mot',
};

/** `TextAnimationProperty` — propriétés animables d'un clip texte. */
export const ANIMATED_PROPERTY_LABELS: Record<
  | 'position_x'
  | 'position_y'
  | 'scale_x'
  | 'scale_y'
  | 'rotation_degrees'
  | 'opacity'
  | 'reveal_progress',
  string
> = {
  position_x: 'Position X',
  position_y: 'Position Y',
  scale_x: 'Échelle X',
  scale_y: 'Échelle Y',
  rotation_degrees: 'Rotation (°)',
  opacity: 'Opacité',
  reveal_progress: 'Progression révélation',
};

/** Courbes d'interpolation proposées par l'éditeur d'images clés. */
export const CURVE_KIND_LABELS: Record<'hold' | 'linear' | 'cubic_bezier', string> = {
  hold: 'Palier (hold)',
  linear: 'Linéaire',
  cubic_bezier: 'Bézier',
};

/** `CreativeCostProfile::label()` (`creative_system.rs`). */
export const CREATIVE_COST_PROFILE_LABELS: Record<'light' | 'balanced' | 'cinematic', string> = {
  light: 'Léger',
  balanced: 'Équilibré',
  cinematic: 'Cinématique',
};

/** Libellés des moteurs de rendu (`CompositionRenderEngine::label()`). */
export const RENDER_ENGINE_LABELS: Record<'pixi_webcodecs' | 'hyperframes', string> = {
  pixi_webcodecs: 'PixiJS / WebGL 2 / WebCodecs',
  hyperframes: 'HyperFrames',
};
