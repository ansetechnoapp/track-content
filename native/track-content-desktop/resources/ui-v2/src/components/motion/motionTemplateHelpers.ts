export type TemplateRecord = Record<string, unknown>;

export type MotionSlot = {
  id: string;
  index: number;
  role: string;
  caption: string;
  mediaId: string;
  mediaName: string;
  width: number;
  height: number;
  aspectRatio: number;
  cropMode: string;
};

export type MotionDraft = {
  version: number;
  templateId: string;
  title: string;
  durationSeconds: number;
  format: string;
  imageMode: string;
  backgroundMode: string;
  backgroundVideoAssetId: string;
  backgroundVideoName: string;
  backgroundVideoDurationSeconds: number;
  showSubtitles: boolean;
  subtitle: string;
  accent: string;
  background: string;
  slots: MotionSlot[];
  voiceAssetId: string;
  voiceName: string;
  automationText: string;
  automationAnchor: string;
  automationVariant: number;
  updatedAt: string;
};

export type LocalPreflightResult = {
  ready: boolean;
  blockers: string[];
  warnings: string[];
  supplied: number;
  expected: number;
};

export function cloneDraft(value: Record<string, unknown> | null): MotionDraft | null {
  return value ? (JSON.parse(JSON.stringify(value)) as MotionDraft) : null;
}

export function asRecord(value: unknown): TemplateRecord {
  return value && typeof value === 'object' ? (value as TemplateRecord) : {};
}

export function stringAt(value: unknown, key: string, fallback = '—'): string {
  const result = asRecord(value)[key];
  return typeof result === 'string' && result.length > 0 ? result : fallback;
}

export function numberAt(value: unknown, key: string, fallback = 0): number {
  const result = asRecord(value)[key];
  return typeof result === 'number' && Number.isFinite(result) ? result : fallback;
}

export function stringsAt(value: unknown, key: string): string[] {
  const result = asRecord(value)[key];
  return Array.isArray(result) ? result.filter((item): item is string => typeof item === 'string') : [];
}

export function displayArtifact(artifact: Record<string, unknown>, key: string): string {
  const value = artifact[key];
  return typeof value === 'string' ? value : '';
}

export function makeMotionSlot(templateId: string, index: number, role: string): MotionSlot {
  return {
    id: `${templateId}-slot-${String(index).padStart(3, '0')}-${Math.random().toString(36).slice(2, 7)}`,
    index,
    role,
    caption: '',
    mediaId: '',
    mediaName: '',
    width: 0,
    height: 0,
    aspectRatio: 0,
    cropMode: 'cover',
  };
}

export function reindexSlots(slots: MotionSlot[]): MotionSlot[] {
  return slots.map((slot, index) => ({ ...slot, index: index + 1 }));
}

export function evaluateLocalPreflight(
  current: MotionDraft | null,
  activeTemplate: unknown,
): LocalPreflightResult {
  if (!current) {
    return {
      ready: false,
      blockers: ['Le brouillon n’a pas pu être chargé.'],
      warnings: [],
      supplied: 0,
      expected: 0,
    };
  }
  const blockers: string[] = [];
  const warnings: string[] = [];
  const slots = Array.isArray(current.slots) ? current.slots : [];
  const supplied = slots.filter((slot) => Boolean(slot.mediaId)).length;
  const expected = Math.max(1, current.durationSeconds * 2);
  const videoReady =
    current.backgroundMode === 'video' &&
    Boolean(current.backgroundVideoAssetId) &&
    current.backgroundVideoDurationSeconds > 0;
  const roles = stringsAt(activeTemplate, 'imageRoles');

  if (current.version !== 5) blockers.push('Version du brouillon incompatible avec le catalogue Motion.');
  if (!Number.isInteger(current.durationSeconds) || current.durationSeconds < 5 || current.durationSeconds > 180) {
    blockers.push('La durée doit être comprise entre 5 et 180 secondes.');
  }
  if (!['9:16', '16:9'].includes(current.format)) blockers.push('Format vidéo Motion invalide.');
  if (!['fixed-cadence', 'provided-images'].includes(current.imageMode)) blockers.push('Mode d’images Motion invalide.');
  if (!['image-series', 'video'].includes(current.backgroundMode)) blockers.push('Mode de fond Motion invalide.');
  if (!current.title.trim() || current.title.length > 160) blockers.push('Le titre doit contenir de 1 à 160 caractères.');
  if (current.subtitle.length > 600 || current.automationText.length > 180 || current.automationAnchor.length > 180) {
    blockers.push('Un texte du brouillon dépasse la longueur autorisée.');
  }
  if (!Number.isInteger(current.automationVariant) || current.automationVariant < 1 || current.automationVariant > 3) {
    blockers.push('La variante doit être comprise entre 1 et 3.');
  }
  if (!/^#[0-9a-fA-F]{6}$/.test(current.accent) || !/^#[0-9a-fA-F]{6}$/.test(current.background)) {
    blockers.push('Les couleurs doivent être au format #RRGGBB.');
  }
  if (slots.length < 1 || slots.length > 360) blockers.push('Le storyboard doit contenir de 1 à 360 emplacements.');
  slots.forEach((slot, index) => {
    if (slot.index !== index + 1) blockers.push('Les emplacements image doivent être ordonnés sans trou.');
    if (!slot.role.trim() || slot.caption.length > 240 || slot.mediaName.length > 180 || slot.mediaId.length > 180) {
      blockers.push(`Le contenu de l’emplacement image ${index + 1} est invalide.`);
    }
    if (!['cover', 'contain'].includes(slot.cropMode)) blockers.push(`Mode de recadrage invalide pour l’image ${index + 1}.`);
    if (roles.length && !roles.includes(slot.role)) blockers.push(`Rôle invalide pour l’image ${index + 1}.`);
  });
  if (current.imageMode === 'fixed-cadence' && slots.length !== expected) {
    blockers.push(`Le mode storyboard fixe requiert ${expected} images pour ${current.durationSeconds} secondes.`);
  }
  if (current.backgroundMode === 'video' && !videoReady) blockers.push('Fournissez une vidéo de fond vérifiée et sa durée.');
  if (!videoReady && supplied === 0) blockers.push('Fournissez au moins une image pour le rendu.');
  if (current.imageMode === 'fixed-cadence' && !videoReady && supplied !== expected) {
    blockers.push(`${Math.max(0, expected - supplied)} image(s) manquante(s) pour le storyboard de ${current.durationSeconds} secondes.`);
  }
  if (current.templateId === 'audio-centered-cards' && !current.voiceAssetId) {
    blockers.push('Ajoutez un fichier audio ou une narration pour ce template.');
  }
  if (current.templateId === 'audio-centered-cards' && !slots.some((slot) => slot.caption.trim())) {
    blockers.push('Ajoutez un texte sur au moins une carte audio.');
  }
  if (current.showSubtitles && !current.subtitle.trim()) warnings.push('Le sous-titre est activé mais aucun texte n’est renseigné.');
  if (current.imageMode === 'provided-images' && supplied > 0 && supplied < slots.length) {
    warnings.push(`${slots.length - supplied} emplacement(s) image vide(s) seront remplacés par le traitement du template.`);
  }
  return {
    ready: blockers.length === 0,
    blockers: [...new Set(blockers)],
    warnings,
    supplied,
    expected: videoReady ? 0 : current.imageMode === 'provided-images' ? supplied : expected,
  };
}

export function buildAutomationRecipe(
  draft: MotionDraft,
  activeTemplate: unknown,
): Record<string, unknown> {
  return {
    version: 1,
    templateId: draft.templateId,
    templateName: stringAt(activeTemplate, 'name', draft.templateId),
    title: draft.title,
    format: draft.format,
    automation: asRecord(activeTemplate).automation ?? null,
    pipeline: asRecord(activeTemplate).pipeline ?? null,
    values: {
      text: draft.automationText,
      anchor: draft.automationAnchor,
      variant: draft.automationVariant,
    },
    sourceManifest: 'motion-template-manifest.json',
    generatedAt: new Date().toISOString(),
  };
}
