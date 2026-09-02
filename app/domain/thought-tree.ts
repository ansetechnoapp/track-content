import { ProductionError, record, safeId } from "./production-workflow.ts";
export type ThoughtSource = {
  id: string;
  title: string;
  platform: string;
  channel: string;
  url: string;
  status: string;
  note: string;
  image: string | null;
};
export type Thought = { id: string; text: string; createdAt: string };
export type ThoughtVariant = {
  id: string;
  title: string;
  angle: string;
  audience: string;
  effort: string;
  difference: string;
  selected: boolean;
};
export type ThoughtTree = {
  ideaId: string;
  schemaVersion: 1;
  revision: number;
  updatedAt: string;
  ideaTitle: string;
  ideaQuestion: string;
  niche: string;
  audience: string;
  destination: string;
  status: string;
  thoughts: Thought[];
  sources: ThoughtSource[];
  observations: string[];
  hypotheses: string[];
  variants: ThoughtVariant[];
};

export const initialThoughtTree: ThoughtTree = {
  ideaId: "renovation-thought",
  schemaVersion: 1,
  revision: 0,
  updatedAt: "2026-08-31T00:00:00.000Z",
  ideaTitle: "La maison oubliée reprend vie",
  ideaQuestion:
    "Comment faire ressentir une transformation progressive sans copier la référence ?",
  niche: "Transformation visuelle · rénovation",
  audience: "Personnes attirées par les avant / après et les récits de lieux",
  destination: "Ma chaîne à définir",
  status: "À explorer",
  thoughts: [
    {
      id: "thought-1",
      text: "J’aime la sensation de visite et l’attente de la révélation finale.",
      createdAt: "2026-08-31",
    },
  ],
  sources: [
    {
      id: "source-1",
      title: "Référence TikTok fournie dans le projet",
      platform: "TikTok",
      channel: "Compte non identifié",
      url: "",
      status: "Source partielle",
      note: "Vidéo verticale observée : visite subjective, progression visuelle et révélation. Le compte source reste à retrouver.",
      image: null,
    },
  ],
  observations: [
    "Format vertical et progression par étapes.",
    "La présence humaine donne une échelle et une sensation de visite.",
    "Le texte observé est incrusté dans les pixels, sans piste séparée.",
  ],
  hypotheses: [
    "L’attente du résultat final pourrait soutenir l’attention.",
    "Des gestes lents et crédibles peuvent rendre la transformation plus convaincante.",
  ],
  variants: [
    {
      id: "variant-a",
      title: "Récit de la maison",
      angle: "La maison devient le fil conducteur de son propre changement.",
      audience: "Curieux · récit visuel",
      effort: "Moyen",
      difference:
        "Sujet, personnages, images et narration entièrement originaux.",
      selected: true,
    },
    {
      id: "variant-b",
      title: "Gestes de rénovation",
      angle:
        "Chaque scène montre une action précise avant de passer à la suivante.",
      audience: "Bricolage · avant / après",
      effort: "Moyen",
      difference:
        "On étudie un mécanisme de progression sans reprendre la scène source.",
      selected: false,
    },
    {
      id: "variant-c",
      title: "Carnet de chantier",
      angle:
        "Les choix et difficultés deviennent une série de décisions courtes.",
      audience: "Coulisses · apprentissage",
      effort: "Élevé",
      difference:
        "Le contenu ajoute un apprentissage et un point de vue personnel.",
      selected: false,
    },
  ],
};

export function parseThoughtTree(value: unknown): ThoughtTree {
  if (
    !record(value) ||
    typeof value.ideaTitle !== "string" ||
    !Array.isArray(value.thoughts) ||
    !Array.isArray(value.sources) ||
    !Array.isArray(value.variants)
  )
    throw new ProductionError(
      "Arbre de pensée illisible. Le document original est conservé.",
    );
  if (value.schemaVersion !== undefined && value.schemaVersion !== 1)
    throw new ProductionError(
      "Cette version de l’arbre n’est pas prise en charge.",
    );
  const text = (v: unknown, fallback = "") =>
    typeof v === "string" ? v.slice(0, 20000) : fallback;
  const strings = (v: unknown) =>
    Array.isArray(v)
      ? v.filter((s): s is string => typeof s === "string").slice(0, 10000)
      : [];
  const url = (v: unknown) =>
    typeof v === "string" && /^https?:\/\//.test(v) ? v : "";
  const ids = (values: unknown[]) => {
    const seen = new Set<string>();
    return values.map((v) => {
      if (!record(v)) throw new ProductionError("Entrée de l’arbre invalide.");
      const id = safeId(v.id);
      if (seen.has(id))
        throw new ProductionError("Identifiant dupliqué dans l’arbre.");
      seen.add(id);
      return v;
    });
  };
  const variants = ids(value.variants).map((v) => ({
    id: String(v.id),
    title: text(v.title),
    angle: text(v.angle),
    audience: text(v.audience),
    effort: text(v.effort),
    difference: text(v.difference),
    selected: v.selected === true,
  }));
  if (variants.filter((v) => v.selected).length > 1)
    throw new ProductionError("Choisis une seule variante active.");
  return {
    schemaVersion: 1,
    ideaId: safeId(value.ideaId ?? "renovation-thought"),
    revision:
      Number.isSafeInteger(value.revision) && Number(value.revision) >= 0
        ? Number(value.revision)
        : 0,
    updatedAt: text(value.updatedAt, "2026-08-31T00:00:00.000Z"),
    ideaTitle: text(value.ideaTitle),
    ideaQuestion: text(value.ideaQuestion),
    niche: text(value.niche),
    audience: text(value.audience),
    destination: text(value.destination),
    status: text(value.status, "À explorer"),
    thoughts: ids(value.thoughts).map((v) => ({
      id: String(v.id),
      text: text(v.text),
      createdAt: text(v.createdAt),
    })),
    sources: ids(value.sources).map((v) => ({
      id: String(v.id),
      title: text(v.title),
      platform: text(v.platform),
      channel: text(v.channel),
      url: url(v.url),
      status: text(v.status),
      note: text(v.note),
      image:
        typeof v.image === "string" &&
        v.image.startsWith("/") &&
        !v.image.startsWith("//") && !v.image.includes("\\")
          ? v.image
          : null,
    })),
    observations: strings(value.observations),
    hypotheses: strings(value.hypotheses),
    variants,
  };
}

export function newThoughtTree(id: string): ThoughtTree {
  return {
    ...initialThoughtTree,
    ideaId: safeId(id),
    ideaTitle: "Nouvelle idée",
    ideaQuestion: "",
    niche: "",
    audience: "",
    destination: "",
    thoughts: [],
    sources: [],
    observations: [],
    hypotheses: [],
    variants: [
      {
        id: "variant-1",
        title: "Premier angle",
        angle: "",
        audience: "",
        effort: "À estimer",
        difference: "",
        selected: true,
      },
    ],
    updatedAt: new Date().toISOString(),
  };
}
