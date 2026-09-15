export type CompilationTemplateId = "quick-cuts" | "dynamic-pulse" | "clean-cards" | "custom";

export type CompilationTemplate = {
  version: 1;
  id: string;
  name: string;
  kind: CompilationTemplateId;
  clipSeconds: number;
  rhythm: "steady" | "alternating" | "build";
  transition: "cut" | "flash" | "border";
};

export type CompilationSegment = {
  mediaId: string;
  sourceName: string;
  sourceStart: number;
  sourceDuration: number;
  targetStart: number;
  targetDuration: number;
};

export const COMPILATION_TEMPLATES: CompilationTemplate[] = [
  {
    version: 1,
    id: "quick-cuts",
    name: "Coupes rapides",
    kind: "quick-cuts",
    clipSeconds: 1.15,
    rhythm: "alternating",
    transition: "cut",
  },
  {
    version: 1,
    id: "dynamic-pulse",
    name: "Rythme dynamique",
    kind: "dynamic-pulse",
    clipSeconds: 1.65,
    rhythm: "build",
    transition: "flash",
  },
  {
    version: 1,
    id: "clean-cards",
    name: "Cartes propres",
    kind: "clean-cards",
    clipSeconds: 2.25,
    rhythm: "steady",
    transition: "border",
  },
];

export function clampCompilationTemplate(template: CompilationTemplate): CompilationTemplate {
  const candidate = template || ({} as CompilationTemplate);
  const source = COMPILATION_TEMPLATES.find((item) => item.id === candidate.id);
  return {
    version: 1,
    id: String(candidate.id || source?.id || "custom").slice(0, 80),
    name: String(candidate.name || source?.name || "Mon template").trim().slice(0, 80) || "Mon template",
    kind: ["quick-cuts", "dynamic-pulse", "clean-cards", "custom"].includes(candidate.kind) ? candidate.kind : "custom",
    clipSeconds: Math.min(4, Math.max(0.6, Number(candidate.clipSeconds) || source?.clipSeconds || 1.5)),
    rhythm: ["steady", "alternating", "build"].includes(candidate.rhythm) ? candidate.rhythm : "steady",
    transition: ["cut", "flash", "border"].includes(candidate.transition) ? candidate.transition : "cut",
  };
}

