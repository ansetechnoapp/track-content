import type { MediaOriginSummary, MediaTreatment } from "./content-media.ts";
import type { ProductionStageId } from "./content-production.ts";

/**
 * Catalogue de règles adaptatives versionné.
 * Règles codées et testées — non configurables depuis l'interface (v4.1).
 */
export const WORKFLOW_RULES_VERSION = 1;

export type WorkflowRequirements = {
  stages: Record<ProductionStageId, boolean>;
  voice: "required" | "optional" | "hidden";
};

/** Traitements d'assemblage : CapCut, qualité et publication, génération inutile. */
const ASSEMBLY_TREATMENTS = new Set<MediaTreatment>([
  "montage-improvement",
  "compilation",
  "mashup",
  "template-reusable",
  "satisfying-loop",
  "before-after",
]);

/** Traitements narratifs : le script est requis, la voix dépend du traitement. */
const NARRATIVE_TREATMENTS = new Set<MediaTreatment>([
  "reuse-adaptation",
  "narrative-adaptation",
  "immersive-text",
  "reaction",
  "listicle",
  "quote-cards",
]);

const VOICE_REQUIRED_TREATMENTS = new Set<MediaTreatment>(["voiceover-addition", "ai-voicing"]);

const GENERATION_STAGES: ProductionStageId[] = ["prompts", "images", "animation"];
const STAGE_IDS: ProductionStageId[] = [
  "idea",
  "niche",
  "type",
  "rights",
  "brief",
  "script",
  "prompts",
  "images",
  "animation",
  "voice",
  "capcut",
  "quality",
  "publication",
];

export function isAssemblyTreatment(treatment: MediaTreatment): boolean {
  return ASSEMBLY_TREATMENTS.has(treatment);
}

function conservativeRequirements(): WorkflowRequirements {
  return {
    // Workflow conservateur complet : tout est requis, y compris la génération.
    stages: Object.fromEntries(STAGE_IDS.map((id) => [id, true])) as Record<ProductionStageId, boolean>,
    voice: "optional",
  };
}

/** Règle par traitement : les étapes réellement nécessaires selon la classification. */
export function workflowRequirementsForTreatment(treatment: MediaTreatment): WorkflowRequirements {
  const stages = Object.fromEntries(STAGE_IDS.map((id) => [id, false])) as Record<ProductionStageId, boolean>;
  if (ASSEMBLY_TREATMENTS.has(treatment)) {
    // Assemblage : privilégier CapCut, qualité et publication ; masquer les
    // étapes de génération devenues inutiles.
    for (const id of ["capcut", "quality", "publication"] as ProductionStageId[]) stages[id] = true;
    return { stages, voice: "hidden" };
  }
  if (treatment === "derivative-generation") {
    // Génération dérivée : prompts, images, animation, CapCut, qualité et publication.
    for (const id of [...GENERATION_STAGES, "capcut", "quality", "publication"] as ProductionStageId[]) stages[id] = true;
    return { stages, voice: "optional" };
  }
  if (NARRATIVE_TREATMENTS.has(treatment)) {
    // Narratif / texte / réaction / liste : script requis.
    stages.script = true;
    for (const id of ["capcut", "quality", "publication"] as ProductionStageId[]) stages[id] = true;
    if (treatment !== "immersive-text") stages.voice = true;
    return { stages, voice: treatment === "immersive-text" ? "hidden" : "optional" };
  }
  if (VOICE_REQUIRED_TREATMENTS.has(treatment)) {
    stages.script = true;
    stages.voice = true;
    for (const id of ["capcut", "quality", "publication"] as ProductionStageId[]) stages[id] = true;
    return { stages, voice: "required" };
  }
  // `other` : workflow conservateur complet.
  return conservativeRequirements();
}

/**
 * Union des besoins de tous les médias du projet. Les médias non classés et les
 * traitements `other` conservent le workflow conservateur complet.
 */
export function unionWorkflowRequirements(
  treatments: readonly MediaTreatment[],
  allMediaClassified: boolean,
): WorkflowRequirements {
  if (!allMediaClassified || !treatments.length) return conservativeRequirements();
  const stages = Object.fromEntries(STAGE_IDS.map((id) => [id, false])) as Record<ProductionStageId, boolean>;
  let voice: WorkflowRequirements["voice"] = "hidden";
  for (const treatment of treatments) {
    const rule = workflowRequirementsForTreatment(treatment);
    for (const id of STAGE_IDS) stages[id] = stages[id] || rule.stages[id];
    if (rule.voice === "required") voice = "required";
    else if (rule.voice === "optional" && voice !== "required") voice = "optional";
  }
  return { stages, voice };
}

/** Adaptation du workflow affiché à partir du résumé calculé du projet. */
export function workflowDisplayFromSummary(
  summary: MediaOriginSummary,
  classifiedMediaCount: number,
): { label: string; detail: string; generationVisible: boolean } {
  if (summary === "unclassified" || !classifiedMediaCount) {
    return {
      label: "Workflow conservateur",
      detail: "Aucun média classé : les 13 étapes restent visibles, génération incluse.",
      generationVisible: true,
    };
  }
  if (summary === "original") {
    return {
      label: "Workflow adapté · original",
      detail: "Génération visible : le contenu original se produit depuis les prompts du projet.",
      generationVisible: true,
    };
  }
  return {
    label: summary === "hybrid" ? "Workflow adapté · hybride" : "Workflow adapté · réutilisé",
    detail: "Les étapes de génération inutiles sont masquées selon les traitements déclarés.",
    generationVisible: true,
  };
}
