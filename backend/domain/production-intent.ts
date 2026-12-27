import {
  MEDIA_TREATMENTS,
  MEDIA_TREATMENT_LABELS,
  type AiSourceDetail,
  type ContentMediaRecord,
  type ExistingSourceDetail,
  type MediaTreatment,
} from "./content-media.ts";

export const PRODUCTION_INTENT_VERSION = 1 as const;

export const PRODUCTION_OBJECTIVES = [
  "rework-existing",
  "assemble-multiple",
  "adapt-story",
  "create-with-ai",
  "combine-reused-created",
  "derive-from-reference",
  "custom",
] as const;

export type ProductionObjective = (typeof PRODUCTION_OBJECTIVES)[number];

export const PRODUCTION_OBJECTIVE_LABELS: Record<ProductionObjective, string> = {
  "rework-existing": "Retravailler un contenu existant",
  "assemble-multiple": "Assembler plusieurs contenus",
  "adapt-story": "Adapter une histoire",
  "create-with-ai": "Créer un contenu avec l’IA",
  "combine-reused-created": "Combiner du contenu réutilisé et des éléments créés pour ce projet",
  "derive-from-reference": "Dériver un contenu depuis une référence",
  custom: "Personnalisé",
};

export const EXISTING_SOURCE_LABELS: Record<ExistingSourceDetail, string> = {
  brut: "Source brute",
  reposte: "Contenu reposté",
  compilation: "Compilation existante",
  "spiral-hypnose": "Spirale / hypnose",
  histoire: "Histoire existante",
};

export const AI_SOURCE_LABELS: Record<AiSourceDetail, string> = {
  "trouvee-ailleurs": "Contenu IA trouvé ailleurs",
  "creee-par-toi": "Élément IA à créer pour ce projet",
};

export type ProductionIntentOperation = {
  id: string;
  treatment: MediaTreatment;
  note: string;
};

export type ProductionIntent = {
  version: typeof PRODUCTION_INTENT_VERSION;
  objective: ProductionObjective;
  customObjective: string;
  sources: {
    status: "unknown" | "specified";
    existingDetails: ExistingSourceDetail[];
    aiDetails: AiSourceDetail[];
  };
  /** Ordered operations are independent of the project's classified media catalog. */
  operations: ProductionIntentOperation[];
  targetDurationSeconds: number | null;
};

export type ProductionPlanStep = {
  id: string;
  title: string;
  detail: string;
  owner: "project" | "capcut";
  status: "ready" | "needs-input" | "manual" | "script";
  scriptId?: string;
};

export type ProductionPlanScript = {
  id: string;
  name: string;
  type: "task" | "workflow" | "template" | "utility";
  role: "diagnostic" | "plan-only";
  detail: string;
};

export type ProductionPlan = {
  version: 1;
  objective: string;
  output: string[];
  missingInputs: string[];
  availableScripts: ProductionPlanScript[];
  steps: ProductionPlanStep[];
};

const OBJECTIVE_REQUIRED_OPERATIONS: Record<ProductionObjective, readonly MediaTreatment[]> = {
  "rework-existing": ["montage-improvement", "reuse-adaptation"],
  "assemble-multiple": ["compilation"],
  "adapt-story": ["narrative-adaptation"],
  "create-with-ai": ["derivative-generation"],
  "combine-reused-created": ["mashup", "derivative-generation"],
  "derive-from-reference": ["derivative-generation"],
  custom: [],
};

export function requiredOperationsForObjective(objective: ProductionObjective): readonly MediaTreatment[] {
  return OBJECTIVE_REQUIRED_OPERATIONS[objective];
}

function withObjectiveRequirements(intent: ProductionIntent): ProductionIntent {
  const present = new Set(intent.operations.map((operation) => operation.treatment));
  const usedIds = new Set(intent.operations.map((operation) => operation.id));
  const missing = requiredOperationsForObjective(intent.objective).filter((treatment) => !present.has(treatment));
  if (!missing.length) return intent;
  const requiredOperations = missing.map((treatment, index) => {
    const baseId = `required-${intent.objective}-${index + 1}`;
    let id = baseId;
    let suffix = 2;
    while (usedIds.has(id)) id = `${baseId}-${suffix++}`;
    usedIds.add(id);
    return { id, treatment, note: "" };
  });
  return { ...intent, operations: [...requiredOperations, ...intent.operations] };
}

export function isProductionObjective(value: unknown): value is ProductionObjective {
  return typeof value === "string" && (PRODUCTION_OBJECTIVES as readonly string[]).includes(value);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function cleanText(value: unknown, max: number): string {
  return typeof value === "string" ? value.trim().slice(0, max) : "";
}

function uniqueValues<T extends string>(values: unknown, allowed: readonly T[]): T[] | null {
  if (!Array.isArray(values)) return null;
  const result: T[] = [];
  for (const value of values) {
    if (typeof value !== "string" || !allowed.includes(value as T)) return null;
    if (!result.includes(value as T)) result.push(value as T);
  }
  return result;
}

const OPERATION_ID_PATTERN = /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,99}$/;

/** Invalid intent is dropped as a unit; the project's independent media remain untouched. */
export function parseProductionIntent(value: unknown): ProductionIntent | null {
  if (!isRecord(value) || value.version !== PRODUCTION_INTENT_VERSION || !isProductionObjective(value.objective)) return null;
  const customObjective = cleanText(value.customObjective, 500);
  if (value.objective === "custom" && !customObjective) return null;
  if (!isRecord(value.sources)) return null;
  if (value.sources.status !== "unknown" && value.sources.status !== "specified") return null;
  const existingDetails = uniqueValues(value.sources.existingDetails, ["brut", "reposte", "compilation", "spiral-hypnose", "histoire"] as const);
  const aiDetails = uniqueValues(value.sources.aiDetails, ["trouvee-ailleurs", "creee-par-toi"] as const);
  if (!existingDetails || !aiDetails) return null;
  if (value.sources.status === "unknown" && (existingDetails.length || aiDetails.length)) return null;
  if (value.sources.status === "specified" && !existingDetails.length && !aiDetails.length) return null;
  if (!Array.isArray(value.operations) || value.operations.length > 30) return null;

  const seenIds = new Set<string>();
  const seenTreatments = new Set<MediaTreatment>();
  const operations: ProductionIntentOperation[] = [];
  for (const raw of value.operations) {
    if (!isRecord(raw) || typeof raw.treatment !== "string" || !(MEDIA_TREATMENTS as readonly string[]).includes(raw.treatment)) return null;
    const treatment = raw.treatment as MediaTreatment;
    const id = cleanText(raw.id, 100);
    const note = cleanText(raw.note, 500);
    if (!OPERATION_ID_PATTERN.test(id) || seenIds.has(id) || seenTreatments.has(treatment)) return null;
    if (treatment === "other" && !note) return null;
    seenIds.add(id);
    seenTreatments.add(treatment);
    operations.push({ id, treatment, note });
  }

  const duration = value.targetDurationSeconds;
  if (duration !== null && (!Number.isSafeInteger(duration) || Number(duration) < 1 || Number(duration) > 86_400)) return null;
  return withObjectiveRequirements({
    version: PRODUCTION_INTENT_VERSION,
    objective: value.objective,
    customObjective,
    sources: { status: value.sources.status, existingDetails, aiDetails },
    operations,
    targetDurationSeconds: duration as number | null,
  });
}

export function createProductionIntent(input: ProductionIntent): ProductionIntent {
  const parsed = parseProductionIntent(input);
  if (!parsed) throw new Error("L’intention de production est invalide ou incomplète.");
  return parsed;
}

const OPERATION_GUIDANCE: Record<MediaTreatment, { title: string; detail: string; owner: "project" | "capcut" }> = {
  "montage-improvement": { title: "Améliorer le montage", detail: "Choisir les meilleurs passages, régler le rythme et contrôler chaque raccord dans CapCut.", owner: "capcut" },
  compilation: { title: "Assembler la compilation", detail: "Sélectionner puis ordonner les contenus dans une nouvelle piste de la timeline CapCut.", owner: "capcut" },
  "reuse-adaptation": { title: "Définir l’adaptation", detail: "Préciser l’angle éditorial et les passages à conserver avant de construire la nouvelle timeline CapCut.", owner: "project" },
  "narrative-adaptation": { title: "Construire l’adaptation narrative", detail: "Écrire la progression de l’histoire et associer chaque partie aux sources prévues.", owner: "project" },
  "immersive-text": { title: "Préparer le texte immersif", detail: "Rédiger et relire les textes, puis les positionner manuellement dans CapCut.", owner: "capcut" },
  reaction: { title: "Préparer la réaction", detail: "Définir les interventions et leur ordre, puis assembler les prises et les sources dans CapCut.", owner: "capcut" },
  mashup: { title: "Combiner les éléments", detail: "Préparer l’ordre des sources réutilisées et des éléments créés, puis les assembler dans CapCut.", owner: "capcut" },
  "template-reusable": { title: "Définir le template", detail: "Définir une structure réutilisable puis la reproduire manuellement dans CapCut.", owner: "capcut" },
  "satisfying-loop": { title: "Construire la boucle", detail: "Choisir les points d’entrée et de sortie, puis vérifier le raccord de boucle dans CapCut.", owner: "capcut" },
  "before-after": { title: "Aligner avant / après", detail: "Associer les états comparables puis régler leur rythme et leur alignement dans CapCut.", owner: "capcut" },
  listicle: { title: "Structurer la liste", detail: "Ordonner les points, préparer leurs transitions et les monter dans CapCut.", owner: "project" },
  "quote-cards": { title: "Préparer les cartes", detail: "Sélectionner et relire les citations puis créer et rythmer leurs cartons dans CapCut.", owner: "capcut" },
  "derivative-generation": { title: "Préparer les éléments à créer", detail: "Définir les éléments et prompts manquants; les générations puis l’assemblage final restent des actions explicites.", owner: "project" },
  "voiceover-addition": { title: "Ajouter la voix off", detail: "Préparer et relire la narration, puis synchroniser la piste audio dans CapCut.", owner: "capcut" },
  "ai-voicing": { title: "Préparer la voix IA", detail: "Produire ou importer la voix avec un outil déjà disponible, puis la synchroniser dans CapCut.", owner: "project" },
  other: { title: "Autre opération", detail: "Décrire et réaliser manuellement l’opération demandée.", owner: "project" },
};

/** Only these two existing registry entries are useful to this plan, with narrowly stated scopes. */
const SCRIPT_CAPABILITIES: readonly ProductionPlanScript[] = [
  { id: "video.preflight", name: "Préflight montage vidéo", type: "workflow", role: "diagnostic", detail: "Vérifie l’environnement local; ne réalise aucun traitement éditorial ni montage." },
  { id: "video.vertical-baseline", name: "Template de préparation verticale", type: "template", role: "plan-only", detail: "Prépare un blueprint et une checklist; ne produit pas de média ni de montage." },
];

export function createProductionPlan(input: {
  intent: ProductionIntent;
  format: string;
  channel: string;
  referenceUrl?: string;
  media?: readonly ContentMediaRecord[];
  registeredScriptIds?: readonly string[];
}): ProductionPlan {
  const intent = createProductionIntent(input.intent);
  const media = input.media || [];
  const classifiedMedia = media.filter((record) => record.classification === "classified" && record.segments.length > 0);
  const classifiedCount = classifiedMedia.length;
  const knownMediaLabels = classifiedMedia.slice(0, 4).map((record) => record.label).filter(Boolean);
  const catalogNote = classifiedCount
    ? `${classifiedCount} média${classifiedCount > 1 ? "s classés" : " classé"} au catalogue${knownMediaLabels.length ? ` : ${knownMediaLabels.join(", ")}${classifiedCount > knownMediaLabels.length ? "…" : ""}` : ""}.`
    : "Aucun média n’est encore classé dans le catalogue.";
  const missingInputs: string[] = [];
  if (intent.sources.status === "unknown") {
    missingInputs.push(classifiedCount
      ? `Confirmer les sources prévues (${classifiedCount} média${classifiedCount > 1 ? "s" : ""} déjà classé${classifiedCount > 1 ? "s" : ""} dans le projet).`
      : "Préciser les sources prévues lorsque les médias seront connus.");
  }
  if (!input.format.trim()) missingInputs.push("Choisir le format de sortie dans les informations éditoriales du projet.");
  if (!input.channel.trim()) missingInputs.push("Préciser le canal de publication dans les informations éditoriales du projet.");
  if (intent.objective === "derive-from-reference" && !input.referenceUrl?.trim()) {
    missingInputs.push("Renseigner la référence dans le champ éditorial « Référence » du projet.");
  }
  const registered = new Set(input.registeredScriptIds || SCRIPT_CAPABILITIES.map((script) => script.id));
  const vertical = /9\s*:\s*16|vertical/i.test(input.format);
  const availableScripts = SCRIPT_CAPABILITIES.filter((script) => registered.has(script.id) && (script.id !== "video.vertical-baseline" || vertical));
  const steps: ProductionPlanStep[] = [{
    id: "sources",
    title: "Confirmer les sources",
    detail: intent.sources.status === "unknown"
      ? classifiedCount
        ? `${catalogNote} Confirmer le rôle de ces médias dans ce plan.`
        : "Les sources prévues ne sont pas encore connues. Cette intention reste enregistrée sans classer ni créer de média."
      : [
          ...intent.sources.existingDetails.map((detail) => EXISTING_SOURCE_LABELS[detail]),
          ...intent.sources.aiDetails.map((detail) => AI_SOURCE_LABELS[detail]),
        ].join(" · ") + ` ${catalogNote}`,
    owner: "project",
    status: intent.sources.status === "unknown" ? "needs-input" : "ready",
  }];

  if (intent.objective === "derive-from-reference") {
    const referenceUrl = input.referenceUrl?.trim() || "";
    steps.push({
      id: "reference",
      title: "Consulter la référence",
      detail: referenceUrl ? `Référence enregistrée dans le projet : ${referenceUrl}` : "Aucune référence n’est encore renseignée dans le champ éditorial du projet.",
      owner: "project",
      status: referenceUrl ? "ready" : "needs-input",
    });
  }

  intent.operations.forEach((operation, index) => {
    const guidance = OPERATION_GUIDANCE[operation.treatment];
    const customDetail = operation.treatment === "other" ? operation.note : operation.note ? `${guidance.detail} Note : ${operation.note}` : guidance.detail;
    steps.push({
      id: operation.id,
      title: `${index + 1}. ${operation.treatment === "other" ? operation.note : (MEDIA_TREATMENT_LABELS[operation.treatment] || guidance.title)}`,
      detail: operation.treatment === "other" ? customDetail : guidance.detail,
      owner: guidance.owner,
      status: "manual",
    });
  });

  const output = [input.format.trim() || "Format à préciser", input.channel.trim() || "Canal à préciser"];
  if (intent.targetDurationSeconds !== null) output.push(`${intent.targetDurationSeconds} secondes`);
  const hasOutput = Boolean(input.format.trim() && input.channel.trim());
  steps.push({
    id: "output",
    title: "Régler la sortie",
    detail: hasOutput
      ? `Conserver le format « ${output[0]} » et le canal « ${output[1]} » déjà inscrits au projet${intent.targetDurationSeconds === null ? "; aucune durée cible n’est fixée." : `; durée cible : ${intent.targetDurationSeconds} s.`}`
      : `Compléter les champs éditoriaux du projet : format « ${output[0]} », canal « ${output[1]} »${intent.targetDurationSeconds === null ? "; aucune durée cible n’est fixée." : `; durée cible : ${intent.targetDurationSeconds} s.`}`,
    owner: "project",
    status: hasOutput ? "ready" : "needs-input",
  });
  steps.push({
    id: "capcut-final",
    title: "Assembler, contrôler et exporter dans CapCut",
    detail: "Étape manuelle CapCut. Créer les pistes nécessaires sans écraser les pistes existantes, vérifier le format et lancer l’export depuis CapCut.",
    owner: "capcut",
    status: "manual",
  });

  return {
    version: 1,
    objective: intent.objective === "custom" ? intent.customObjective : PRODUCTION_OBJECTIVE_LABELS[intent.objective],
    output,
    missingInputs,
    availableScripts,
    steps,
  };
}
