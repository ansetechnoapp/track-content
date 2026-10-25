"use client";

import type { ReactNode } from "react";
import type { ContentProductionProject } from "../domain/content-production";
import { TOOL_IDS } from "../domain/tool-catalog.ts";
import type { StudioEnvironment, StudioTool } from "../features/studio/studio-session";

export type EnvironmentMeta = {
  label: string;
  eyebrow: string;
  title: string;
  description: string;
  color: string;
};

export const ENVIRONMENTS: Array<{ key: StudioEnvironment; meta: EnvironmentMeta }> = [
  {
    key: "inbox",
    meta: {
      label: "Brouillons",
      eyebrow: "00 · CAPTURER",
      title: "Écrire avant de choisir le bon angle.",
      description: "Pensées libres, sources et textes longs avant la structuration de l’idée.",
      color: "violet",
    },
  },
  {
    key: "idea",
    meta: {
      label: "Idée",
      eyebrow: "01 · COMPRENDRE",
      title: "Faire émerger le bon angle.",
      description: "Sources, observations, variantes et origine éditoriale du projet.",
      color: "violet",
    },
  },
  {
    key: "production",
    meta: {
      label: "Production",
      eyebrow: "02 · CONSTRUIRE",
      title: "Du premier angle à la publication.",
      description: "Brief, scènes, prompts, assets, validations et préparation CapCut.",
      color: "lime",
    },
  },
  {
    key: "operations",
    meta: {
      label: "Opérations",
      eyebrow: "03 · VÉRIFIER",
      title: "Transformer les essais en décisions.",
      description: "Générations manuelles, imports, comparaisons, apprentissages et sauvegardes.",
      color: "blue",
    },
  },
  {
    key: "atlas",
    meta: {
      label: "Atlas",
      eyebrow: "04 · RELIER",
      title: "Voir toute la chaîne sur le canvas.",
      description: "Relations entre idée, sources, images, prompts, clips et publication.",
      color: "purple",
    },
  },
];

const TOOL_OPTION_DETAILS: Record<StudioTool, { label: string; detail: string }> = {
  speech: { label: "Paroles et transcription", detail: "Nettoyer et relire une transcription" },
  captures: { label: "Capture vidéo source", detail: "Importer et documenter une source" },
  voice: { label: "Nettoyage voix off", detail: "Préparer une narration claire" },
  audio: { label: "Pipeline audio Audacity", detail: "Prises Audacity → variantes → CapCut" },
  capcut: { label: "Transitions CapCut", detail: "Auditer et appliquer les transitions" },
  reuse: { label: "Convertir les légendes CapCut", detail: "Créer une copie avec des textes standards" },
  comparison: { label: "Assembler Vidéo A + Vidéo B", detail: "Préparer un montage à partir de deux vidéos" },
  motion: { label: "Motion", detail: "Créer des séquences et overlays animés" },
  "motion-hyperframes": { label: "Motion HyperFrames · historique", detail: "Reprendre une réalisation Motion HyperFrames existante" },
  "dynamic-text": { label: "Texte dynamique", detail: "Créer des textes synchronisés et animés" },
  "quiz-video": { label: "Quiz vidéo", detail: "Créer un quiz spécifique et animé" },
  "frame-animation": { label: "Animation des captures CapCut", detail: "Capturer les plans, créer un MP4 et l’insérer" },
  "visual-variation": { label: "Variations visuelles", detail: "Miroir horizontal surveillé et filtres MP4" },
  compilation: { label: "Compilation rapide", detail: "Assembler plusieurs plans avec un template réutilisable" },
  hyperframes: { label: "HyperFrames · historique", detail: "Reprendre une composition HTML vidéo existante" },
  vectorize: { label: "Vectoriser une illustration", detail: "Image plate → SVG groupé → animation 5 s → MP4" },
  scripts: { label: "Scripts agents", detail: "Tâches, workflows et templates exécutés localement" },
  dossiers: { label: "Dossiers et prompts", detail: "Lire le plan, copier les prompts et noter tes retours" },
  media: { label: "Classification des médias", detail: "Origine par média, traitements et résumé calculé" },
};

export const TOOL_OPTIONS: Array<{ key: StudioTool; label: string; detail: string }> = TOOL_IDS.map((key) => ({
  key,
  ...TOOL_OPTION_DETAILS[key],
}));

export function isHistoricalTool(key: StudioTool): boolean {
  return key === "hyperframes" || key === "motion-hyperframes";
}

export const CURRENT_TOOL_OPTIONS = TOOL_OPTIONS.filter((item) => !isHistoricalTool(item.key));
export const HISTORICAL_TOOL_OPTIONS = TOOL_OPTIONS.filter((item) => isHistoricalTool(item.key));

export function isToolsDashboardSearch(search: URLSearchParams): boolean {
  const requestedTool = search.get("tool");
  const normalizedTool = requestedTool === "export" ? "reuse" : requestedTool;
  return !normalizedTool || (normalizedTool !== "analyse-cto" && !TOOL_OPTIONS.some((item) => item.key === normalizedTool));
}

export type SidebarStatusTone = "local" | "saving" | "offline" | "conflict" | "remote";

export type SidebarStatus = {
  title: string;
  detail: string;
  tone: SidebarStatusTone;
};

function hasUnresolvedRemoteComparisonSource(project: ContentProductionProject | undefined): boolean {
  const comparison = project?.comparison;
  if (!comparison?.enabled) return false;
  return [comparison.sourceA, comparison.sourceB].some((source) =>
    /^https?:\/\//i.test(source.canonicalUrl.trim()) && !source.localPath.trim(),
  );
}

export function sidebarStatus(project: ContentProductionProject | undefined, phase: string): SidebarStatus {
  if (!project) {
    return {
      title: "Local · sans projet",
      detail: "Sélectionnez un projet pour commencer",
      tone: "local",
    };
  }
  if (hasUnresolvedRemoteComparisonSource(project)) {
    return {
      title: "Source distante détectée",
      detail: "Vérification requise avant utilisation",
      tone: "remote",
    };
  }
  if (phase === "saving") {
    return {
      title: "Sauvegarde en cours",
      detail: "Les modifications restent locales",
      tone: "saving",
    };
  }
  if (phase === "offline") {
    return {
      title: "Traitement local",
      detail: "Hors ligne · brouillon conservé",
      tone: "offline",
    };
  }
  if (phase === "conflict") {
    return {
      title: "Synchronisation à vérifier",
      detail: "Le brouillon local est conservé",
      tone: "conflict",
    };
  }
  return {
    title: "Médias locaux · projet actif",
    detail: "Médias traités localement",
    tone: "local",
  };
}

export function environmentMeta(environment: StudioEnvironment): EnvironmentMeta {
  return ENVIRONMENTS.find((item) => item.key === environment)?.meta || {
    label: "Outils",
    eyebrow: "OUTILS",
    title: "Outils",
    description: "Modules complémentaires du même espace de travail.",
    color: "slate",
  };
}

type StudioPageHeaderProps = {
  meta: EnvironmentMeta;
  completedStages: number;
  totalStages: number;
  assetCount: number;
  inbox?: boolean;
};

export function StudioPageHeader({
  meta,
  completedStages,
  totalStages,
  assetCount,
  inbox = false,
}: StudioPageHeaderProps) {
  const progressClass = completedStages === 0
    ? "is-empty"
    : completedStages === totalStages && totalStages > 0
      ? "is-complete"
      : "is-progress";

  return (
    <header className={`studio-environment-header studio-header-${meta.color}`}>
      <div>
        <span>{meta.eyebrow}</span>
        <h1>{meta.title}</h1>
        <p>{meta.description}</p>
      </div>
      {inbox ? <div className="studio-context-summary is-progress studio-context-summary-inbox">
        <span>ESPACE DE CAPTURE</span>
        <strong>Cartes globales · projets facultatifs</strong>
        <small>Texte et fichiers gardés localement</small>
      </div> : <div className={`studio-context-summary ${progressClass}`}>
        <span>PROGRESSION DU PROJET</span>
        <strong>{completedStages}/{totalStages} étapes validées</strong>
        <small>{assetCount} assets · étapes métier réelles</small>
      </div>}
    </header>
  );
}

export function StudioToolHeader({ children }: { children: ReactNode }) {
  return <div className="studio-tool-header">{children}</div>;
}
