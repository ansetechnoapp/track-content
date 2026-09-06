import { ProductionError, record, safeId } from "./production-workflow.ts";

export const DRAFT_FILE_LIMIT = 25 * 1024 * 1024;

export type DraftStatus =
  | "brut"
  | "a_developper"
  | "a_mettre_au_propre"
  | "pret_pour_angle"
  | "transformee"
  | "archivee";

export type DraftSourceRole =
  | "declencheur"
  | "exemple"
  | "contre_exemple"
  | "a_verifier";

export type DraftSource = {
  id: string;
  title: string;
  url: string;
  platform: string;
  role: DraftSourceRole;
  note: string;
};

export type DraftCustomFieldType =
  | "text"
  | "url"
  | "select"
  | "date"
  | "checkbox"
  | "tags"
  | "checklist";

export type DraftChecklistItem = { label: string; done: boolean };

export type DraftCustomField = {
  id: string;
  label: string;
  type: DraftCustomFieldType;
  value: string | boolean | string[] | DraftChecklistItem[];
  options?: string[];
  showOnCard: boolean;
};

export type DraftAttachmentMeta = {
  id: string;
  name: string;
  mime: string;
  size: number;
  localKey: string;
  createdAt: string;
};

export type IdeaDraft = {
  schemaVersion: 1;
  draftId: string;
  title: string;
  description: string;
  bodyMarkdown: string;
  status: DraftStatus;
  tags: string[];
  sources: DraftSource[];
  customFields: DraftCustomField[];
  attachments: DraftAttachmentMeta[];
  projectIds: string[];
  promotedIdeaId: string | null;
  mergedIntoDraftId: string | null;
  pinned: boolean;
  position: number;
  revision: number;
  createdAt: string;
  updatedAt: string;
  archivedAt: string | null;
  deletedAt: string | null;
};

const statuses: DraftStatus[] = [
  "brut",
  "a_developper",
  "a_mettre_au_propre",
  "pret_pour_angle",
  "transformee",
  "archivee",
];
const sourceRoles: DraftSourceRole[] = [
  "declencheur",
  "exemple",
  "contre_exemple",
  "a_verifier",
];
const fieldTypes: DraftCustomFieldType[] = [
  "text",
  "url",
  "select",
  "date",
  "checkbox",
  "tags",
  "checklist",
];
const text = (value: unknown, fallback = "", max = 20000): string =>
  typeof value === "string" ? value.slice(0, max) : fallback;
const list = (value: unknown, max = 50, itemMax = 120): string[] =>
  Array.isArray(value)
    ? value
        .filter((item): item is string => typeof item === "string")
        .map((item) => item.trim().slice(0, itemMax))
        .filter(Boolean)
        .filter((item, index, values) => values.indexOf(item) === index)
        .slice(0, max)
    : [];
const nullableDate = (value: unknown): string | null =>
  typeof value === "string" && value ? value.slice(0, 40) : null;
const validUrl = (value: unknown): string => {
  if (typeof value !== "string" || !value.trim()) return "";
  try {
    const url = new URL(value.trim());
    return url.protocol === "http:" || url.protocol === "https:"
      ? url.toString().slice(0, 4000)
      : "";
  } catch {
    return "";
  }
};

function parseSource(value: unknown, index: number): DraftSource {
  if (!record(value)) throw new ProductionError("Source de brouillon invalide.");
  const role = sourceRoles.includes(value.role as DraftSourceRole)
    ? (value.role as DraftSourceRole)
    : "a_verifier";
  return {
    id: safeId(value.id ?? `source-${index + 1}`),
    title: text(value.title, "Source sans titre", 500),
    url: validUrl(value.url),
    platform: text(value.platform, "Autre", 100),
    role,
    note: text(value.note, "", 5000),
  };
}

function parseField(value: unknown, index: number): DraftCustomField {
  if (!record(value)) throw new ProductionError("Champ personnalisé invalide.");
  const type = fieldTypes.includes(value.type as DraftCustomFieldType)
    ? (value.type as DraftCustomFieldType)
    : "text";
  let fieldValue: DraftCustomField["value"] = "";
  if (type === "checkbox") fieldValue = value.value === true;
  else if (type === "tags") fieldValue = list(value.value, 30, 80);
  else if (type === "checklist") {
    fieldValue = Array.isArray(value.value)
      ? value.value
          .filter(record)
          .map((item) => ({ label: text(item.label, "Élément", 240), done: item.done === true }))
          .filter((item) => item.label)
          .slice(0, 100)
      : [];
  } else if (typeof value.value === "string") {
    fieldValue = type === "url" ? validUrl(value.value) : text(value.value, "", 20000);
  }
  return {
    id: safeId(value.id ?? `field-${index + 1}`),
    label: text(value.label, "Champ", 160),
    type,
    value: fieldValue,
    options: type === "select" ? list(value.options, 100, 160) : undefined,
    showOnCard: value.showOnCard !== false,
  };
}

export function parseIdeaDraft(value: unknown): IdeaDraft {
  if (!record(value)) throw new ProductionError("Brouillon illisible.");
  const draftId = safeId(value.draftId ?? value.id ?? `draft-${crypto.randomUUID()}`);
  const status = statuses.includes(value.status as DraftStatus)
    ? (value.status as DraftStatus)
    : "brut";
  const attachmentValues = Array.isArray(value.attachments) ? value.attachments.filter(record) : [];
  const attachments = attachmentValues
    .map((item, index) => ({
      id: safeId(item.id ?? `attachment-${index + 1}`),
      name: text(item.name, "Fichier", 240),
      mime: text(item.mime, "application/octet-stream", 180),
      size: Number.isSafeInteger(item.size) && Number(item.size) >= 0 ? Number(item.size) : 0,
      localKey: text(item.localKey, `${draftId}:${index + 1}`, 300),
      createdAt: text(item.createdAt, new Date().toISOString(), 40),
    }))
    .slice(0, 100);
  if (attachments.some((item) => item.size > DRAFT_FILE_LIMIT)) throw new ProductionError("Chaque pièce jointe doit peser 25 Mo maximum.", 413);
  const position = Number.isFinite(Number(value.position)) ? Number(value.position) : Date.now();
  const revision = Number.isSafeInteger(value.revision) && Number(value.revision) >= 0 ? Number(value.revision) : 0;
  return {
    schemaVersion: 1,
    draftId,
    title: text(value.title, "Sans titre", 500),
    description: text(value.description, "", 3000),
    bodyMarkdown: text(value.bodyMarkdown, "", 200000),
    status,
    tags: list(value.tags, 50, 80),
    sources: Array.isArray(value.sources) ? value.sources.filter(Boolean).map(parseSource).slice(0, 100) : [],
    customFields: Array.isArray(value.customFields) ? value.customFields.filter(Boolean).map(parseField).slice(0, 100) : [],
    attachments,
    projectIds: list(value.projectIds, 30, 150),
    promotedIdeaId: typeof value.promotedIdeaId === "string" ? value.promotedIdeaId.slice(0, 150) : null,
    mergedIntoDraftId: typeof value.mergedIntoDraftId === "string" ? value.mergedIntoDraftId.slice(0, 150) : null,
    pinned: value.pinned === true,
    position,
    revision,
    createdAt: text(value.createdAt, new Date().toISOString(), 40),
    updatedAt: text(value.updatedAt, new Date().toISOString(), 40),
    archivedAt: nullableDate(value.archivedAt),
    deletedAt: nullableDate(value.deletedAt),
  };
}

export function createIdeaDraft(template: "blank" | "video" | "observation" | "source" = "blank"): IdeaDraft {
  const now = new Date().toISOString();
  const presets = {
    blank: { title: "Nouvelle carte", description: "", bodyMarkdown: "" },
    video: { title: "Nouvelle idée vidéo", description: "", bodyMarkdown: "## Intuition\n\n" },
    observation: { title: "Nouvelle observation", description: "Ce que j’ai remarqué", bodyMarkdown: "## Observation\n\n" },
    source: { title: "Source à examiner", description: "Pourquoi cette source mérite une vérification", bodyMarkdown: "## Ce que je veux vérifier\n\n" },
  } as const;
  return parseIdeaDraft({
    schemaVersion: 1,
    draftId: `draft-${crypto.randomUUID()}`,
    ...presets[template],
    status: "brut",
    tags: [],
    sources: [],
    customFields: [],
    attachments: [],
    projectIds: [],
    promotedIdeaId: null,
    mergedIntoDraftId: null,
    pinned: false,
    position: Date.now(),
    revision: 0,
    createdAt: now,
    updatedAt: now,
    archivedAt: null,
    deletedAt: null,
  });
}

function inlineMarkdown(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\[([^\]]+)\]\((?!https?:\/\/)[^)]+\)/g, "$1")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, (_match, label: string, rawUrl: string) => {
      const url = validUrl(rawUrl);
      if (!url) return label;
      const safeHref = url.replace(/&/g, "&amp;").replace(/"/g, "&quot;");
      return `<a href="${safeHref}" target="_blank" rel="noreferrer">${label}</a>`;
    });
}

function editableInlineToMarkdown(node: Node): string {
  if (node.nodeType === 3) return node.textContent?.replace(/\u00a0/g, " ") || "";
  if (node.nodeType !== 1) return "";
  const element = node as HTMLElement;
  const content = Array.from(element.childNodes).map(editableInlineToMarkdown).join("");
  const tag = element.tagName.toLowerCase();
  if (tag === "br") return "\n";
  if (tag === "strong" || tag === "b") return content ? `**${content}**` : "";
  if (tag === "code") return content ? `\`${content.replace(/`/g, "")}\`` : "";
  if (tag === "a") {
    const href = validUrl(element.getAttribute("href"));
    return href && content ? `[${content.replace(/]/g, "\\]")}](${href})` : content;
  }
  return content;
}

function editableBlockToMarkdown(node: Node): string[] {
  if (node.nodeType === 3) {
    const text = node.textContent?.replace(/\u00a0/g, " ") || "";
    return text ? [text] : [];
  }
  if (node.nodeType !== 1) return [];
  const element = node as HTMLElement;
  const tag = element.tagName.toLowerCase();
  if (element.classList.contains("md-spacer") && !element.textContent?.trim()) return [""];
  if (tag === "ul") {
    return Array.from(element.children).flatMap((child) => {
      const content = editableInlineToMarkdown(child).trim();
      return content ? [`- ${content}`] : ["-"];
    });
  }
  if (tag === "li") {
    const content = editableInlineToMarkdown(element).trim();
    return content ? [`- ${content}`] : ["-"];
  }
  const content = editableInlineToMarkdown(element).trim();
  if (tag === "h2") return [content ? `# ${content}` : "#"];
  if (tag === "h3") return [content ? `## ${content}` : "##"];
  if (tag === "h4") return [content ? `### ${content}` : "###"];
  if (tag === "blockquote") return content ? content.split(/\n/).map((line) => `> ${line}`.trimEnd()) : ["> "];
  if (["p", "div", "section", "article"].includes(tag)) {
    const nestedBlocks = Array.from(element.children).filter((child) => ["h2", "h3", "h4", "p", "ul", "blockquote"].includes(child.tagName.toLowerCase()));
    if (nestedBlocks.length) return nestedBlocks.flatMap(editableBlockToMarkdown);
    return [content];
  }
  return content ? [content] : [];
}

export function editableHtmlToMarkdown(root: HTMLElement): string {
  return Array.from(root.childNodes)
    .flatMap(editableBlockToMarkdown)
    .join("\n")
    .replace(/[ \t]+\n/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim()
    .slice(0, 200000);
}

export function ideaDraftToMarkdown(draft: IdeaDraft): string {
  const frontmatter = [
    "---",
    `draftId: ${draft.draftId}`,
    `title: ${JSON.stringify(draft.title)}`,
    `description: ${JSON.stringify(draft.description)}`,
    `status: ${draft.status}`,
    `tags: ${JSON.stringify(draft.tags)}`,
    `projectIds: ${JSON.stringify(draft.projectIds)}`,
    `customFields: ${JSON.stringify(draft.customFields)}`,
    `attachments: ${JSON.stringify(draft.attachments)}`,
    `createdAt: ${draft.createdAt}`,
    `updatedAt: ${draft.updatedAt}`,
    "---",
  ].join("\n");
  const sources = draft.sources.length
    ? `\n## Sources\n\n${draft.sources.map((source) => `- ${source.title}${source.url ? ` — ${source.url}` : ""} (${source.role})\n  ${source.note}` ).join("\n")}`
    : "";
  return `${frontmatter}\n\n# ${draft.title}\n\n${draft.description ? `${draft.description}\n\n` : ""}${draft.bodyMarkdown}${sources}\n`;
}

export function markdownToIdeaDraft(markdown: string, fallbackId?: string): IdeaDraft {
  const raw = markdown.slice(0, 200000);
  const front = raw.match(/^---\n([\s\S]*?)\n---\n?/);
  const fields: Record<string, string> = {};
  if (front) {
    for (const line of front[1].split("\n")) {
      const match = line.match(/^([a-zA-Z][\w-]*):\s*(.*)$/);
      if (match) fields[match[1]] = match[2];
    }
  }
  const body = (front ? raw.slice(front[0].length) : raw).replace(/^\n+/, "");
  const heading = body.match(/^#\s+(.+)$/m);
  const title = (() => {
    if (fields.title) {
      try { return JSON.parse(fields.title) as string; } catch { return fields.title; }
    }
    return heading?.[1]?.trim() || body.split("\n").find((line) => line.trim())?.trim() || "Brouillon importé";
  })();
  const description = (() => {
    if (fields.description) {
      try { return JSON.parse(fields.description) as string; } catch { return fields.description; }
    }
    return "";
  })();
  let bodyMarkdown = body.replace(/^#\s+.+\n?/, "").replace(/^\n+/, "").trim();
  if (description && bodyMarkdown.startsWith(description.trim())) {
    bodyMarkdown = bodyMarkdown.slice(description.trim().length).replace(/^\n+/, "").trim();
  }
  let tags: string[] = [];
  let projectIds: string[] = [];
  let customFields: DraftCustomField[] = [];
  let attachments: DraftAttachmentMeta[] = [];
  try { tags = list(JSON.parse(fields.tags || "[]")); } catch { /* keep empty */ }
  try { projectIds = list(JSON.parse(fields.projectIds || "[]")); } catch { /* keep empty */ }
  try { customFields = Array.isArray(JSON.parse(fields.customFields || "[]")) ? JSON.parse(fields.customFields || "[]") : []; } catch { /* keep empty */ }
  try { attachments = Array.isArray(JSON.parse(fields.attachments || "[]")) ? JSON.parse(fields.attachments || "[]") : []; } catch { /* keep empty */ }

  const sourceMarker = /\n## Sources\n\n/;
  const [bodyWithoutSources, sourceMarkdown = ""] = bodyMarkdown.split(sourceMarker, 2);
  const sources = sourceMarkdown
    .split(/\n(?=- )/)
    .map((chunk, index) => {
      const lines = chunk.trim().split(/\r?\n/);
      const header = lines.shift()?.replace(/^-\s+/, "").trim() || "";
      const match = header.match(/^(.*?)(?:\s+—\s+(https?:\/\/\S+))?\s+\((declencheur|exemple|contre_exemple|a_verifier)\)$/);
      if (!match) return null;
      const role = sourceRoles.includes(match[3] as DraftSourceRole)
        ? (match[3] as DraftSourceRole)
        : "a_verifier";
      return {
        id: `source-${index + 1}`,
        title: match[1],
        url: match[2] || "",
        platform: "Autre",
        role,
        note: lines.join("\n").replace(/^\s{2}/gm, "").trim(),
      } satisfies DraftSource;
    })
    .filter((source): source is DraftSource => Boolean(source));
  return createImportedDraft({
    draftId: fields.draftId || fallbackId || `draft-${crypto.randomUUID()}`,
    title,
    description,
    bodyMarkdown: bodyWithoutSources.trim(),
    status: fields.status,
    tags,
    projectIds,
    customFields,
    attachments,
    sources,
    createdAt: fields.createdAt,
    updatedAt: fields.updatedAt,
  });
}

function createImportedDraft(value: Record<string, unknown>): IdeaDraft {
  const now = new Date().toISOString();
  return parseIdeaDraft({
    ...value,
    schemaVersion: 1,
    draftId: typeof value.draftId === "string" && value.draftId ? value.draftId : `draft-${crypto.randomUUID()}`,
    revision: 0,
    createdAt: value.createdAt || now,
    updatedAt: now,
    archivedAt: null,
    deletedAt: null,
    promotedIdeaId: null,
    mergedIntoDraftId: null,
    pinned: false,
    position: Date.now(),
    sources: Array.isArray(value.sources) ? value.sources : [],
    customFields: Array.isArray(value.customFields) ? value.customFields : [],
    attachments: Array.isArray(value.attachments) ? value.attachments : [],
  });
}

export function renderSafeMarkdown(markdown: string): string {
  const lines = markdown.slice(0, 200000).split(/\r?\n/);
  const output: string[] = [];
  let listOpen = false;
  for (const rawLine of lines) {
    const line = rawLine.trimEnd();
    if (/^\s*[-*]\s+/.test(line)) {
      if (!listOpen) { output.push("<ul>"); listOpen = true; }
      output.push(`<li>${inlineMarkdown(line.replace(/^\s*[-*]\s+/, ""))}</li>`);
      continue;
    }
    if (listOpen) { output.push("</ul>"); listOpen = false; }
    if (!line.trim()) { output.push("<div class=\"md-spacer\"></div>"); continue; }
    if (/^###\s+/.test(line)) output.push(`<h4>${inlineMarkdown(line.replace(/^###\s+/, ""))}</h4>`);
    else if (/^##\s+/.test(line)) output.push(`<h3>${inlineMarkdown(line.replace(/^##\s+/, ""))}</h3>`);
    else if (/^#\s+/.test(line)) output.push(`<h2>${inlineMarkdown(line.replace(/^#\s+/, ""))}</h2>`);
    else if (/^>\s?/.test(line)) output.push(`<blockquote>${inlineMarkdown(line.replace(/^>\s?/, ""))}</blockquote>`);
    else output.push(`<p>${inlineMarkdown(line)}</p>`);
  }
  if (listOpen) output.push("</ul>");
  return output.join("");
}
